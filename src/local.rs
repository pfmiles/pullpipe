//! Local role (D-01/D-02/D-05, T6 groundwork, MUX-01): bind mapping #0,
//! classify every accept on the one listener and route both kinds to defined
//! terminating handlers — Client ⇒ the handoff channel into serve's
//! bounded-wait path, Ready ⇒ the session-acceptor glue that upgrades each
//! physical dial into ONE durable session over the production `accept_ready`
//! path and re-publishes its handle until the session dies. Serve hands each
//! client a freshness-tested session (WR-06), opens a data stream, writes the
//! M1 data hello, and spawns the pump over the stream adapter. The listener
//! stays decoupled from flow lifetime: per-flow errors never exit the loop,
//! and Ctrl-C exits cleanly.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::cli::TargetAddr;
use crate::config::{Config, ConfigError};
use crate::crypto::{AnyTransport, EnvelopeKey, NoopTransport, handshake_xxpsk0};
use crate::hello::HelloRole;
use crate::hello::write_data_hello;
use crate::keys;
use crate::pairing::{psk_from_code, relay_hash_of, write_pairing_hello};
use crate::pump::{CloseReason, configure_tcp, pump, reset};
use crate::session::{self, SessionConfig, SessionHandle};

/// D-02's "≈1 s": the bounded window a client accept waits for a ready connection
/// before the accept is reset (RESEARCH Example 4).
pub const READY_WAIT: Duration = Duration::from_millis(1_000);

/// Single-listener classification (Pattern 4 / Pitfall 4). Structural only — the
/// peer IP is the one zero-side-effect signal at the TCP layer; never content or
/// timing probing (reading client bytes kills T1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcceptKind {
    Ready,
    Client,
}

/// The PRODUCTION classification rule as a named, testable fn: loopback ⇒ Client,
/// anything else ⇒ Ready (fixture-covered by tests/direct_m0.rs).
pub fn classify(peer: IpAddr) -> AcceptKind {
    if peer.is_loopback() {
        AcceptKind::Client
    } else {
        AcceptKind::Ready
    }
}

/// The SINGLE accept loop on the listener (Pattern 4: feeder accepts, serve
/// consumes — nothing else accepts on this listener). Ready ⇒ try_send into the
/// pool; a full pool resets the extra dial with one INFO line (newest never
/// replaces, D-01's same-time ceiling). Client ⇒ try_send into the handoff
/// channel; a full client queue resets the overflow newcomer (the same D-01
/// ceiling, WR-03) so the accept loop never parks on a blocked send — no accept
/// is ever frozen out of the loop (BLOCKER-1 completion).
pub async fn feeder(
    listener: TcpListener,
    ready_tx: mpsc::Sender<TcpStream>,
    client_tx: mpsc::Sender<(TcpStream, SocketAddr)>,
    classify: impl Fn(IpAddr) -> AcceptKind,
) {
    loop {
        // WR-04: a single accept error is not fatal, but a persistent storm
        // (EMFILE fd exhaustion can last minutes) must not hot-spin the core
        // with zero diagnostics — log once per failure and yield briefly.
        let Ok((sock, peer)) = listener.accept().await else {
            tracing::warn!("listener.accept failed; backing off briefly before retrying");
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        match classify(peer.ip()) {
            AcceptKind::Ready => {
                // try_reserve keeps ownership of the socket: a full pool (capacity 1)
                // resets the newcomer instead of parking or replacing (D-01 ceiling).
                match ready_tx.try_reserve() {
                    Ok(permit) => permit.send(sock),
                    Err(_) => {
                        reset(&sock);
                        tracing::info!("ready pool full; reset extra dial from {peer}");
                    }
                }
            }
            AcceptKind::Client => {
                // try_reserve, never send().await (WR-03): a full client queue
                // (capacity 1) resets the overflow newcomer with one INFO line,
                // the same ownership-keeping pattern as the ready pool arm.
                // Blocking here would freeze listener.accept(), so a ready dial
                // landing mid-window would sit in the OS backlog and serve's
                // READY_WAIT would expire on a client the remote was actually
                // ready to serve — D-02's spurious reset.
                match client_tx.try_reserve() {
                    Ok(permit) => permit.send((sock, peer)),
                    Err(_) => {
                        reset(&sock);
                        tracing::info!("client queue full; reset accept from {peer}");
                    }
                }
            }
        }
    }
}

/// The session registry glue (D-02/D-05): each Ready physical dial becomes ONE
/// durable session via the production `accept_ready` path, and the handle is
/// re-published to serve for every client until the session dies — a torn
/// session logs one INFO line and the loop returns to accepting the next
/// (fixed-rhythm redial) dial. The pooled send parks on the bounded channel
/// (bounded mpsc + pause, Shared Pattern 7); the death wake is the drive
/// task's watch, not a busy poll.
///
/// WR-02-shaped bound for the one-shot relay attach: connect + hello + the
/// XXpsk0 initiator all finish inside this window or the attach fails cleanly.
const ATTACH_TIMEOUT: Duration = Duration::from_secs(15);

/// One-shot relay attach (D-04-01 both-dial topology): the local role DIALS
/// the relay, registers with the pairing hello (LOCAL role byte + the
/// code-derived hash), FLUSHES before the first Noise byte (Pitfall 5 — the
/// relay reads exactly 22 bytes, so nothing may race past them), runs the
/// XXpsk0 INITIATOR on the argon2id-derived PSK (role rule: local initiates
/// in BOTH modes), and returns the established session. 04-05 replaces the
/// one-shot call with the maintainer loop; the shape stays identical.
pub async fn attach_relay_once(relay: TargetAddr, code: &str) -> anyhow::Result<SessionHandle> {
    let sock = tokio::time::timeout(
        ATTACH_TIMEOUT,
        TcpStream::connect((relay.host.as_str(), relay.port)),
    )
    .await
    .map_err(|_| anyhow::anyhow!("relay dial to {relay} timed out"))?
    .map_err(|e| anyhow::anyhow!("relay dial to {relay} failed: {e}"))?;
    configure_tcp(&sock).map_err(|e| anyhow::anyhow!("relay socket configure failed: {e}"))?;
    let peer = sock
        .peer_addr()
        .map(|p| p.to_string())
        .unwrap_or_else(|_| "unknown peer".into());
    let peer_addr: Option<SocketAddr> = sock.peer_addr().ok();
    let mut sock = sock;
    write_pairing_hello(&mut sock, HelloRole::Local, &relay_hash_of(code))
        .await
        .map_err(|e| anyhow::anyhow!("pairing hello write failed: {e}"))?;
    sock.flush()
        .await
        .map_err(|e| anyhow::anyhow!("pairing hello flush failed: {e}"))?;
    let psk = psk_from_code(code);
    let fc = tokio::time::timeout(
        ATTACH_TIMEOUT,
        crate::crypto::handshake_xxpsk0(sock, &psk, true),
    )
    .await
    .map_err(|_| anyhow::anyhow!("noise handshake with {peer} timed out"))?
    .map_err(|e| anyhow::anyhow!("noise handshake with {peer} failed: {e}"))?;
    session::accept_ready(
        fc.transport,
        peer_addr,
        session::yamux_config(),
        SessionConfig::production(),
    )
    .await
    .map_err(|e| anyhow::anyhow!("session establishment with {relay} failed: {e}"))
}

pub async fn session_acceptor(
    mut ready_rx: mpsc::Receiver<TcpStream>,
    session_tx: mpsc::Sender<Arc<SessionHandle>>,
    key: EnvelopeKey,
) {
    while let Some(sock) = ready_rx.recv().await {
        // D-04-04 seam ownership: the acceptor owns the raw socket — configure
        // it (the single nodelay home) and capture the peer label BEFORE any
        // transport wrap; `accept_ready` below only consumes a generic byte
        // stream and the pre-captured address.
        if let Err(e) = configure_tcp(&sock) {
            reset(&sock);
            tracing::info!("ready dial configuration failed: {e}");
            continue;
        }
        let peer = sock
            .peer_addr()
            .map(|p| p.to_string())
            .unwrap_or_else(|_| "unknown peer".into());
        let peer_addr = sock.peer_addr().ok();
        // D-04-04 role rule: the LOCAL role speaks the first Noise message in
        // BOTH modes — initiator over this direct accept, and over the relay
        // splice in relay mode. CRYP-04: encrypted by default — the wrapped
        // stream below is the ONLY path into the session seam; a failed
        // handshake fails this dial closed (no plaintext fallback exists).
        // The handshake await is bounded (D-02 discipline): a silent dial must
        // consume at most one READY_WAIT of the acceptor loop, never stall it.
        let wrapped = match &key {
            EnvelopeKey::Psk(psk) => {
                match tokio::time::timeout(READY_WAIT, handshake_xxpsk0(sock, psk, true)).await {
                    Ok(Ok(fc)) => AnyTransport::Encrypted(Box::new(fc.transport)),
                    Ok(Err(e)) => {
                        tracing::info!("noise handshake with {peer} failed: {e}");
                        continue;
                    }
                    Err(_) => {
                        tracing::info!("noise handshake with {peer} timed out");
                        continue;
                    }
                }
            }
            EnvelopeKey::Plaintext => AnyTransport::Plain(NoopTransport::new(sock)),
        };
        let session = match session::accept_ready(
            wrapped,
            peer_addr,
            session::yamux_config(),
            SessionConfig::production(),
        )
        .await
        {
            Ok(session) => Arc::new(session),
            Err(e) => {
                tracing::info!("session from {peer} failed: {e}");
                continue;
            }
        };
        loop {
            tokio::select! {
                biased;
                sent = session_tx.send(session.clone()) => {
                    if sent.is_err() {
                        // serve has gone away — the process is shutting down.
                        return;
                    }
                    if !session.is_alive() {
                        break;
                    }
                }
                _ = session.wait_death() => {
                    break;
                }
            }
        }
        tracing::info!("session from {peer} lost; awaiting the next dial");
    }
}

/// The bounded-wait serve loop (D-02/D-05/MUX-01), which NEVER accepts: every
/// (client, peer) pair arrives pre-classified through the client channel, so
/// no unclassified accept can slip past the classifier. Hit ⇒ the D-05
/// freshness gate on the pooled session (WR-06: stale ⇒ treat as miss, one
/// atomic read, zero accept-time probing) ⇒ open one data stream ⇒ write the
/// M1 data hello ⇒ log the D-06 open line ⇒ spawn the flow whose non-Graceful
/// close logs the D-04 local failure line — a flow error never exits this
/// loop. Miss ⇒ reset the accept with one INFO line and keep serving.
pub async fn serve(
    mut client_rx: mpsc::Receiver<(TcpStream, SocketAddr)>,
    mut session_rx: mpsc::Receiver<Arc<SessionHandle>>,
    target: TargetAddr,
) {
    while let Some((sock, peer)) = client_rx.recv().await {
        if configure_tcp(&sock).is_err() {
            reset(&sock);
            continue;
        }
        // WR-01: a session that died while its handle was still parked in the
        // capacity-1 registry must not reset a client that a fresh re-dialed
        // session could have served. Skip dead handles within the same
        // READY_WAIT budget (deadline-shared re-recv), then fall through to
        // the existing miss path — with no fresh handle following, the budget
        // expires and the reset lands exactly as bounded (D-02).
        let deadline = tokio::time::Instant::now() + READY_WAIT;
        let session = loop {
            match tokio::time::timeout_at(deadline, session_rx.recv()).await {
                // Dead handle: skip within the budget — the next publish (the
                // re-dialed live session) may still arrive before the deadline.
                Ok(Some(s)) if !s.is_alive() => continue,
                other => break other,
            }
        };
        match session {
            Ok(Some(session)) => {
                if !session.is_fresh(tokio::time::Instant::now()) {
                    reset(&sock);
                    tracing::info!(
                        "stale session at accept (no traffic within the heartbeat window); reset accept from {peer}"
                    );
                    continue;
                }
                // The opener-side cap gate, BEFORE `open_stream` (Pitfall 3):
                // yamux's `max_num_streams` counts EVERY open stream — the control stream included — and treats an outbound overshoot as a full connection cleanup, so an over-cap accept is refused right here against the session's own configured data ceiling (production 15) with ONE INFO line naming the cap; the session and all in-flight flows survive.
                if session.live_streams() >= session.max_data_streams() {
                    reset(&sock);
                    tracing::info!(
                        "flow {peer} -> {target} rejected: session stream cap {} reached",
                        session.max_data_streams()
                    );
                    continue;
                }
                let mut stream = match session.open_stream().await {
                    Ok(stream) => stream,
                    Err(e) => {
                        // Cap overflow resets only this accept; the session
                        // survives (RESEARCH Pitfall 3).
                        reset(&sock);
                        tracing::info!("cannot open data stream for {peer} -> {target}: {e}");
                        continue;
                    }
                };
                if write_data_hello(&mut stream, &target.to_string())
                    .await
                    .is_err()
                {
                    // `stream` drops without poll_close → yamux RST → the
                    // remote sees the torn stream (D-01); the client is reset
                    // directly here.
                    reset(&sock);
                    continue;
                }
                tracing::info!("flow {peer} -> {target} opened");
                let target_str = target.to_string();
                tokio::spawn(async move {
                    let report = pump(sock, stream).await;
                    if !matches!(report.reason, CloseReason::Graceful) {
                        tracing::info!("flow {peer} -> {target_str} failed: {:?}", report.reason);
                    }
                });
            }
            _ => {
                reset(&sock);
                tracing::info!("no ready remote within {READY_WAIT:?}; reset accept from {peer}");
            }
        }
    }
}

/// Bind mapping #0 (D-03: single-mapping execution) and hold until Ctrl-C: the
/// feeder classifies on the listener, the session-acceptor glue upgrades each
/// Ready dial into a durable session, and serve pairs client and session
/// connections. Both spawned handles are held and aborted when run() returns
/// so no stray task survives past process exit.
pub async fn run(config: Config) -> Result<(), ConfigError> {
    let mapping = config
        .mappings
        .first()
        .ok_or_else(|| ConfigError::Usage("no mappings to execute".into()))?;
    if config.mappings.len() > 1 {
        tracing::info!(
            "configured with {} mappings; executing mapping 1",
            config.mappings.len()
        );
    }
    let listener = TcpListener::bind(mapping.listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {}: {e}", mapping.listen)))?;
    tracing::info!("listening on {} -> {}", mapping.listen, mapping.target);
    // Relay mode (pair_code + relay addr) needs NO direct-mode keyfile — the
    // PSK derives from the code. The direct-mode keyfile (CRYP-04 / D-04-07:
    // encrypted by default, auto-generated 0600, --key-file overrides,
    // --no-encrypt is the explicit warned bypass) is built lazily below.
    fn direct_key(config: &Config) -> Result<EnvelopeKey, ConfigError> {
        if config.no_encrypt {
            tracing::warn!(
                "--no-encrypt: traffic is UNENCRYPTED (debugging only — CRYP-04 disabled)"
            );
            return Ok(EnvelopeKey::Plaintext);
        }
        let key_path = config
            .key_file
            .clone()
            .unwrap_or_else(keys::default_keyfile);
        let psk = keys::ensure_keyfile(&key_path).map_err(|e| {
            ConfigError::Runtime(format!(
                "cannot ensure direct-mode keyfile {}: {e}",
                key_path.display()
            ))
        })?;
        Ok(EnvelopeKey::Psk(psk))
    }
    let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
    let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);
    let (session_tx, session_rx) = mpsc::channel::<Arc<SessionHandle>>(1);
    let feed = tokio::spawn(feeder(listener, ready_tx, client_tx, classify));
    let code_relay = match (config.pair_code.clone(), config.relay.clone()) {
        (Some(code), Some(relay)) => Some((code, relay)),
        _ => None,
    };
    let acceptor = match code_relay {
        // Relay mode (D-04-01): the pool is fed by the one-shot relay attach
        // instead of the inbound accept feeder (the maintainer loop lands in
        // 04-05; this proves the first-contact shape end to end).
        Some((code, relay)) => tokio::spawn(async move {
            match attach_relay_once(relay, &code).await {
                Ok(session) => {
                    let session = Arc::new(session);
                    loop {
                        tokio::select! {
                            biased;
                            sent = session_tx.send(session.clone()) => {
                                if sent.is_err() {
                                    return;
                                }
                                if !session.is_alive() {
                                    break;
                                }
                            }
                            _ = session.wait_death() => break,
                        }
                    }
                }
                Err(e) => tracing::info!("relay attach failed: {e:#}"),
            }
        }),
        None => {
            let key = direct_key(&config)?;
            tokio::spawn(session_acceptor(ready_rx, session_tx, key))
        }
    };
    tokio::select! {
        _ = serve(client_rx, session_rx, mapping.target.clone()) => {}
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received signal, shutting down");
        }
    }
    feed.abort();
    acceptor.abort();
    Ok(())
}
