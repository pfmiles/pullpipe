//! Relay role (RELY-01/RELY-02, D-04-01/02/03/10): the accept-only pairing data
//! plane. Every accepted connection opens with the fixed 22-byte pairing hello
//! (parse-before-allocate — magic/role/fmt validated before any payload copy);
//! equal code hashes with COMPLEMENTARY role bytes pair exactly once and
//! byte-splice over the unchanged pump; every other outcome routes through ONE
//! shared rejection routine. The relay stores hashes plus transient accounting
//! only — it never dials outbound (the accept loop is the only socket source)
//! and this module subtree shares NO cryptographic path. The dumbness invariant
//! is machine-checked twice: the in-test self-scan below and the CI grep gate.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use subtle::ConstantTimeEq;
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

use crate::cli::RelayArgs;
use crate::config::ConfigError;
use crate::hello::HelloRole;
use crate::pairing::{PairingHello, read_pairing_hello};
use crate::pump::{configure_tcp, pump};

/// D-04-10 locked pending-slot TTL: an unmatched slot survives 15 minutes,
/// swept lazily on activity and by the periodic timer arm.
pub const PAIRING_TTL: Duration = Duration::from_secs(15 * 60);

/// Injectable relay membranes (RESEARCH Pattern 3): every clock and cap the
/// data plane consults is a field, so the anti-abuse fixtures run at
/// millisecond scale while `production()` carries the D-04-10 locked values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayConfig {
    /// Bounded wait for one pairing hello (production: 10 s).
    pub hello_timeout: Duration,
    /// Pending-slot TTL (production: `PAIRING_TTL`, 15 min).
    pub ttl: Duration,
    /// Max unmatched pending slots per source IP (production: 4).
    pub max_pending_per_ip: usize,
    /// Accepted-connection cap per source IP per minute (production: 10).
    pub max_conn_per_ip_per_min: u32,
    /// The identical fixed delay every pairing outcome sleeps before its
    /// frame — the constant-time feedback membrane (D-04-10).
    pub feedback_delay: Duration,
}

impl RelayConfig {
    /// The production membrane: D-04-10's locked constants.
    pub fn production() -> Self {
        Self {
            hello_timeout: Duration::from_secs(10),
            ttl: PAIRING_TTL,
            max_pending_per_ip: 4,
            max_conn_per_ip_per_min: 10,
            feedback_delay: Duration::from_millis(300),
        }
    }

    /// The periodic sweep cadence, derived: min(ttl/4, 60 s) — a minute in
    /// production, a fraction of the (short) fixture TTL in tests.
    fn sweep_interval(&self) -> Duration {
        (self.ttl / 4).min(Duration::from_secs(60))
    }
}

/// One pending registration: the hash-keyed slot plus the transient data the
/// relay needs to pair it — the role, the TTL arrival time, the caller's
/// socket (moved in until a match or expiry), and the source IP for the
/// per-IP pending accounting. Nothing else is stored — no keys, no content.
struct PendingSlot {
    role: HelloRole,
    inserted: Instant,
    sock: TcpStream,
    ip: IpAddr,
}

/// A consumed pairing: a hash that already matched is recorded single-use
/// (D-04-10) so a replay can never splice again. The marker is TTL-bounded
/// and swept with the same cadence as pending slots.
struct ConsumedPairing {
    inserted: Instant,
}

/// The hash-only pairing registry. Slot candidates are compared in constant
/// time (`subtle::ConstantTimeEq` on the 16-byte hash) and every failure arm
/// funnels through the single shared rejection so the relay never reveals
/// WHICH failure occurred (RELY-02).
struct PairingRegistry {
    cfg: RelayConfig,
    slots: Vec<([u8; 16], PendingSlot)>,
    consumed: HashMap<[u8; 16], ConsumedPairing>,
    pending_per_ip: HashMap<IpAddr, usize>,
    conn_window: HashMap<IpAddr, VecDeque<Instant>>,
}

impl PairingRegistry {
    fn new(cfg: RelayConfig) -> Self {
        Self {
            cfg,
            slots: Vec::new(),
            consumed: HashMap::new(),
            pending_per_ip: HashMap::new(),
            conn_window: HashMap::new(),
        }
    }

    /// Drop every expired pending slot and consumed marker. Returns the
    /// expired pending sockets so the caller can hand each the uniform
    /// expiration rejection frame (TTL expiry is a pairing failure like any
    /// other).
    fn sweep_expired(&mut self) -> Vec<TcpStream> {
        let now = Instant::now();
        let mut expired_socks = Vec::new();
        let mut i = 0;
        while i < self.slots.len() {
            let expired = now.saturating_duration_since(self.slots[i].1.inserted) >= self.cfg.ttl;
            if expired {
                let (_, slot) = self.slots.swap_remove(i);
                self.decrement_pending(slot.ip);
                expired_socks.push(slot.sock);
            } else {
                i += 1;
            }
        }
        self.consumed
            .retain(|_, c| now.saturating_duration_since(c.inserted) < self.cfg.ttl);
        expired_socks
    }

    fn decrement_pending(&mut self, ip: IpAddr) {
        if let Some(n) = self.pending_per_ip.get_mut(&ip) {
            *n = n.saturating_sub(1);
        }
    }

    /// Register one validated hello. The incoming socket is MOVED into the
    /// registry only on `Registered`; the other arms hand it back (paired with
    /// the held socket on a same-role collision, since BOTH sides receive the
    /// identical rejection — RELY-01 role law). Returns any expired pending
    /// sockets the lazy sweep removed, for the caller to hand the uniform
    /// expiration frame.
    fn register(
        &mut self,
        ip: IpAddr,
        hello: &PairingHello,
        sock: TcpStream,
    ) -> (RegisterOutcome, Vec<TcpStream>) {
        let expired = self.sweep_expired();
        let now = Instant::now();

        // Acceptance window first (rejected BEFORE any registration).
        let window = self.conn_window.entry(ip).or_default();
        window.push_back(now);
        window.retain(|t| now.saturating_duration_since(*t) < Duration::from_secs(60));
        if window.len() as u32 > self.cfg.max_conn_per_ip_per_min {
            return (RegisterOutcome::Rejected(sock), expired);
        }

        // Constant-time hash scan over the pending candidates.
        for idx in 0..self.slots.len() {
            if bool::from(hello.hash.ct_eq(&self.slots[idx].0)) {
                let complementary = matches!(
                    (self.slots[idx].1.role, hello.role),
                    (HelloRole::Local, HelloRole::Remote) | (HelloRole::Remote, HelloRole::Local)
                );
                if complementary {
                    let (_, other) = self.slots.swap_remove(idx);
                    self.decrement_pending(other.ip);
                    self.consumed
                        .insert(hello.hash, ConsumedPairing { inserted: now });
                    return (
                        RegisterOutcome::Matched {
                            own: sock,
                            other: other.sock,
                        },
                        expired,
                    );
                }
                // Same role: never splice — BOTH sides get the identical
                // rejection and the held slot is released.
                let (_, other) = self.slots.swap_remove(idx);
                self.decrement_pending(other.ip);
                return (
                    RegisterOutcome::RejectedPair {
                        own: sock,
                        held: other.sock,
                    },
                    expired,
                );
            }
        }

        // A consumed hash (already paired once) is single-use: reject, never
        // re-register (D-04-10).
        if self
            .consumed
            .get(&hello.hash)
            .is_some_and(|c| now.saturating_duration_since(c.inserted) < self.cfg.ttl)
        {
            return (RegisterOutcome::Rejected(sock), expired);
        }

        // Per-IP pending cap: a would-be (cap+1)th pending registers nothing.
        let pending = self.pending_per_ip.entry(ip).or_default();
        if *pending >= self.cfg.max_pending_per_ip {
            return (RegisterOutcome::Rejected(sock), expired);
        }

        *pending += 1;
        self.slots.push((
            hello.hash,
            PendingSlot {
                role: hello.role,
                inserted: now,
                sock,
                ip,
            },
        ));
        (RegisterOutcome::Registered, expired)
    }
}

/// The registration decision. Every non-Registered arm feeds the shared
/// rejection; `Matched` splices after the SAME feedback delay the rejections
/// use, so matched/unmatched timing is indistinguishable (RELY-02).
enum RegisterOutcome {
    Registered,
    Matched { own: TcpStream, other: TcpStream },
    Rejected(TcpStream),
    RejectedPair { own: TcpStream, held: TcpStream },
}

/// The ONE rejection routine every pairing failure arm reaches: the identical
/// 1-byte frame (`0x00`) after the identical fixed delay, then close — the
/// relay never states WHY. One INFO line per rejection, same text for every
/// arm.
async fn reject(mut sock: TcpStream, cfg: RelayConfig) {
    tokio::time::sleep(cfg.feedback_delay).await;
    let _ = sock.write_all(&[0x00]).await;
    tracing::info!("pairing failed");
}

/// Reject both sockets of a same-role collision with the identical frame and
/// delay — neither side ever learns which of them arrived first.
async fn reject_pair(own: TcpStream, held: TcpStream, cfg: RelayConfig) {
    tokio::time::sleep(cfg.feedback_delay).await;
    let mut own = own;
    let mut held = held;
    let _ = own.write_all(&[0x00]).await;
    let _ = held.write_all(&[0x00]).await;
    tracing::info!("pairing failed");
}

/// One accepted connection's full lifetime: bounded hello read → registry
/// decision → splice / rejection. Spawned per connection; the registry owns
/// pending sockets, so a registered connection's task ends exactly here
/// (deferred: a closed-but-unexpired pending socket is released at TTL sweep).
async fn handle_connection(
    mut sock: TcpStream,
    ip: IpAddr,
    registry: Arc<Mutex<PairingRegistry>>,
    cfg: RelayConfig,
) {
    let hello = match tokio::time::timeout(cfg.hello_timeout, read_pairing_hello(&mut sock)).await {
        Ok(Ok(Some(hello))) => hello,
        // Malformed hellos are pairing failures like any other: identical
        // frame, identical delay, zero allocation on the rejection path.
        Ok(Ok(None)) | Ok(Err(_)) | Err(_) => {
            reject(sock, cfg).await;
            return;
        }
    };
    let (outcome, expired) = {
        let mut reg = registry.lock().expect("registry lock");
        reg.register(ip, &hello, sock)
    };
    // Lazy-swept expiry sockets get the uniform expiration frame (RELY-02:
    // TTL expiry is a pairing failure like any other).
    for gone in expired {
        tokio::spawn(reject(gone, cfg));
    }
    match outcome {
        RegisterOutcome::Registered => {
            // The socket now lives in the registry until a match or expiry.
        }
        RegisterOutcome::Matched { own, other } => {
            // Success sleeps the SAME delay before splicing (RELY-02).
            tokio::time::sleep(cfg.feedback_delay).await;
            tracing::info!("splice established");
            let report = pump(own, other).await;
            tracing::info!("splice closed: reason {:?}", report.reason);
        }
        RegisterOutcome::Rejected(sock) => reject(sock, cfg).await,
        RegisterOutcome::RejectedPair { own, held } => reject_pair(own, held, cfg).await,
    }
}

/// The relay data plane over a caller-owned listener: one accept loop, the
/// periodic TTL sweep arm, per-connection tasks. Never dials outbound; the
/// listener stays owned for the process (splice lifetime is decoupled — T6
/// groundwork).
pub async fn serve_relay(listener: TcpListener, cfg: RelayConfig) {
    let registry = Arc::new(Mutex::new(PairingRegistry::new(cfg)));
    let mut sweep = tokio::time::interval(cfg.sweep_interval());
    sweep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = sweep.tick() => {
                // Timer arm: expired slots leave the registry and each gets the
                // uniform expiry frame (best-effort; the socket may be gone).
                let expired = registry.lock().expect("registry lock").sweep_expired();
                for sock in expired {
                    tokio::spawn(reject(sock, cfg));
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((sock, peer)) => {
                        if let Err(e) = configure_tcp(&sock) {
                            tracing::info!("accepted socket configuration failed: {e}");
                            continue;
                        }
                        let ip = peer.ip();
                        tokio::spawn(handle_connection(sock, ip, registry.clone(), cfg));
                    }
                    Err(e) => {
                        tracing::warn!("listener.accept failed; backing off briefly before retrying: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        }
    }
}

/// Policy-validate, bind mapping #0 of `--listen`, log the banner, then run
/// the data plane until Ctrl-C.
pub async fn run(args: RelayArgs) -> Result<(), ConfigError> {
    let listen = *args.listen.first().ok_or_else(|| {
        ConfigError::Usage("relay requires at least one `--listen` address".into())
    })?;
    if args.listen.len() > 1 {
        tracing::info!(
            "configured with {} mappings; executing mapping 1",
            args.listen.len()
        );
    }
    args.validate()?;
    let listener = TcpListener::bind(listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {listen}: {e}")))?;
    tracing::info!("relay listening on {listen}");
    tokio::select! {
        _ = serve_relay(listener, RelayConfig::production()) => {}
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received signal, shutting down");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// RELY-01 structural self-scan (policy.rs guard shape): the relay subtree
    /// must never import a crypto crate symbol or an outbound-dial primitive.
    /// Needles are concatenated so this guard's own source cannot smuggle the
    /// tokens into the file it scans.
    #[test]
    fn relay_stays_dumb() {
        let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/relay.rs"))
            .expect("relay source readable");
        let n1 = ["sn", "ow"].concat();
        let n2 = ["ar", "gon"].concat();
        let n3 = ["no", "ise"].concat();
        let n4 = ["cha", "cha"].concat();
        let n5 = ["TcpStream::", "connect"].concat();
        let n6 = ["look", "up_host"].concat();
        for needle in [&n1, &n2, &n3, &n4, &n5, &n6] {
            assert!(
                !src.contains(needle),
                "relay.rs must stay dumb — forbidden token '{needle}' found (RELY-01 structural boundary)"
            );
        }
    }
}
