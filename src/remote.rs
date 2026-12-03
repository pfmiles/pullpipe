//! Remote role (D-01/D-03/D-05/D-09, T5, MUX-01): the fixed-interval re-dial
//! loop keeps ONE durable yamux session established on the local side (physical
//! dial → control hello, D-09); every inbound data stream re-encodes the M0
//! pipeline — read the validated data hello, resolve the target ONLY here
//! through the injectable resolver seam, dial under the D-03 timeout — and a
//! spawned pump splices the stream leg to the target socket (task-per-stream,
//! MUX-03). Per-stream failures reset only that stream; session death returns
//! control to the fixed rhythm; Ctrl-C exits.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::audit::{AuditEntry, AuditWriter, EVENT_FLOW, rfc3339_ms};
use crate::cli::{RemoteArgs, TargetAddr};
use crate::config::ConfigError;
use crate::crypto::{AnyTransport, EnvelopeKey, NoopTransport, handshake_xxpsk0};
use crate::hello::{HelloRole, read_data_hello};
use crate::keys::{self, CorruptStatics, PersistenceGate, Statics};
use crate::pairing::{psk_from_code, relay_hash_of, write_pairing_hello};
use crate::pump::{CloseReason, configure_tcp, pump};
use crate::session::{self, SessionConfig, SessionStream};

/// Injectable resolver seam (D-09): the ONLY dial path in the codebase — local.rs
/// never imports any resolver type, so target resolution is remote-side by
/// construction (T5). Native async fn in trait (RPITIT, stable on Rust 1.85),
/// monomorphized through generic parameters only — no #[async_trait], no dyn, no
/// BoxFuture (Example 3, locked). The auto-trait-bound lint is intentionally
/// allowed: the seam is never boxed nor spawned across threads, only
/// monomorphized at the call sites.
#[allow(async_fn_in_trait)]
pub trait TargetResolver {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>>;
}

/// Production resolver: the getaddrinfo path wrapped verbatim (tokio::net::lookup_host).
pub struct GetAddrInfo;

impl TargetResolver for GetAddrInfo {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        Ok(tokio::net::lookup_host((host, port)).await?.collect())
    }
}

/// D-05's "≈2 s": one dial attempt per interval, no backoff, no jitter, no
/// heartbeat (all Phase 4 territory).
pub const REDIAL_INTERVAL: Duration = Duration::from_secs(2);

/// WR-02: an upper bound on the two ready-leg awaits (connect + hello read) of
/// one dial attempt. 15 s is comfortably above READY_WAIT (1 s) + LAN connect
/// latency, so a healthy flow is never clipped, while a stalling peer (TCP
/// handshake done, then silence) or a blackholed route can no longer freeze
/// the re-dial loop forever: on expiry the attempt fails, the ready half is
/// reset, and the loop falls through to the fixed REDIAL_INTERVAL tick — the
/// D-05 2 s rhythm survives every failure mode.
const READY_OP_TIMEOUT: Duration = Duration::from_secs(15);

/// Fixed-interval re-dial (D-01/D-05): one session attempt per iteration; a
/// completed session serves inbound streams until it dies (D-02's bounded wait
/// absorbs the re-dial window), a failed attempt logs one line and keeps the
/// same 2 s rhythm.
pub async fn redial_loop<R: TargetResolver>(
    connect: TargetAddr,
    dial_timeout: Option<Duration>,
    resolver: &R,
    key: EnvelopeKey,
    pair_code: Option<String>,
    audit: Option<Arc<AuditWriter>>,
) {
    // Direct mode never touches statics, but the shared attempt signature
    // takes the R-04-02/R-04-04 persistence gate; a throwaway instance is
    // never stepped (the relay branch is only entered with pair_code/statics).
    let mut gate = PersistenceGate::default();
    loop {
        if let Err(e) = establish_and_serve(
            &connect,
            dial_timeout,
            resolver,
            &key,
            pair_code.as_deref(),
            None,
            &mut gate,
            audit.clone(),
        )
        .await
        {
            tracing::info!("dial {connect} failed: {e} (redial in {REDIAL_INTERVAL:?})");
        }
        // Fixed rhythm (D-05 / Example 5 verbatim): the interval sleeps after
        // every attempt — a healthy session serves until it dies, and a failed
        // one keeps the same 2 s pace without backoff/jitter.
        tokio::time::sleep(REDIAL_INTERVAL).await;
    }
}

/// One session attempt (Example 5 re-encoded over yamux — RESEARCH Pattern 5):
/// dial the local end under the WR-02 bound, configure, build the session
/// (control hello first, D-09), then serve every inbound data stream until
/// the session dies. Session death is NOT an error: one INFO line and the
/// fixed-rhythm redial (D-02/D-05, no backoff, no jitter).
// The parameter count is the plan-mandated seam shape (dial inputs + envelope
// identity + persistence gate + the SEC-03 audit writer); a parameter-object
// refactor would churn the two fixture-visible loop signatures for no gain.
#[allow(clippy::too_many_arguments)]
async fn establish_and_serve<R: TargetResolver>(
    local: &TargetAddr,
    dial_timeout: Option<Duration>,
    resolver: &R,
    key: &EnvelopeKey,
    pair_code: Option<&str>,
    statics_dir: Option<&std::path::Path>,
    persist_gate: &mut PersistenceGate,
    audit: Option<Arc<AuditWriter>>,
) -> anyhow::Result<()> {
    let sock = match tokio::time::timeout(
        READY_OP_TIMEOUT,
        TcpStream::connect((local.host.as_str(), local.port)),
    )
    .await
    {
        Ok(Ok(sock)) => sock,
        Ok(Err(e)) => anyhow::bail!("ready dial to {local} failed: {e}"),
        Err(_) => anyhow::bail!("ready dial to {local} timed out"),
    };
    configure_tcp(&sock)?;
    // D-04-04 seam ownership: configure and capture the peer BEFORE the
    // transport wrap — the session seam consumes only a generic byte stream.
    let peer = sock.peer_addr().ok();
    // D-04-04 role rule: the LOCAL role speaks the first Noise message in
    // BOTH modes — so the remote side always answers as the RESPONDER. The
    // handshake joins the WR-02 ready-leg bound (the same 15 s ceiling as the
    // connect): a stalling peer can never freeze the fixed redial rhythm.
    // Relay-mode branch (D-04-01/RELY-03): `connect` names the relay. The
    // match key and handshake mirror the LOCAL maintainer's selection —
    // statics load: reconnect_slot_key + KK responder; otherwise the one-time
    // code hash + XXpsk0 responder (and the fresh statics save for the next
    // KK). The hello is FLUSHED before the first Noise byte (Pitfall 5).
    if pair_code.is_some() || statics_dir.is_some() {
        let mut sock = sock;
        let (hash, envelope) = pending_identity_remote(local, pair_code, statics_dir)?;
        write_pairing_hello(&mut sock, HelloRole::Remote, &hash)
            .await
            .map_err(|e| anyhow::anyhow!("pairing hello write failed: {e}"))?;
        sock.flush()
            .await
            .map_err(|e| anyhow::anyhow!("pairing hello flush failed: {e}"))?;
        let (wrapped, material) = match envelope {
            RemoteEnvelope::Kk(statics) => {
                let transport = tokio::time::timeout(
                    READY_OP_TIMEOUT,
                    crate::crypto::handshake_kk(
                        sock,
                        &statics.own_secret,
                        &statics.own_public,
                        &statics.peer_static,
                        false,
                    ),
                )
                .await
                .map_err(|_| anyhow::anyhow!("kk handshake with {local} timed out"))?
                .map_err(|e| anyhow::anyhow!("kk handshake with {local} failed: {e}"))?;
                (AnyTransport::Encrypted(Box::new(transport)), None)
            }
            RemoteEnvelope::First(psk, corrupt_bundle) => {
                let fc = tokio::time::timeout(
                    READY_OP_TIMEOUT,
                    crate::crypto::handshake_xxpsk0(sock, &psk, false),
                )
                .await
                .map_err(|_| anyhow::anyhow!("noise handshake with {local} timed out"))?
                .map_err(|e| anyhow::anyhow!("noise handshake with {local} failed: {e}"))?;
                let material = Some((
                    Statics {
                        own_secret: *fc.own_secret,
                        own_public: fc.own_public,
                        peer_static: fc.peer_static,
                    },
                    corrupt_bundle,
                ));
                (AnyTransport::Encrypted(Box::new(fc.transport)), material)
            }
        };
        if let (Some(dir), Some((material, corrupt_bundle))) = (statics_dir, material) {
            // R-04-04: a corrupt persisted bundle is served in ephemeral
            // first-contact mode — the save is suppressed (create_new can
            // only fail AlreadyExists) and the operator is warned ONCE per
            // process run. The healthy Missing→save→KK path is unchanged.
            let (save, offending) = persist_gate.step(corrupt_bundle.as_ref());
            if let Some(problem) = offending {
                tracing::warn!(
                    "relay statics for {local} are corrupt ({}) — every redial re-pairs under a fresh identity until the damaged file is removed; to restore persisted reconnects run: rm {}",
                    problem.detail,
                    problem.secret.display()
                );
            }
            if save {
                tracing::info!(
                    "relay re-pair completed — statics persist for future KK reconnects"
                );
                if let Err(e) = keys::save_statics(dir, &local.to_string(), 2, &material) {
                    anyhow::bail!("statics persistence failed: {e}");
                }
            }
        }
        return serve_session(wrapped, peer, local, dial_timeout, resolver, audit).await;
    }
    let wrapped = match key {
        EnvelopeKey::Psk(psk) => {
            match tokio::time::timeout(READY_OP_TIMEOUT, handshake_xxpsk0(sock, psk, false)).await {
                Ok(Ok(fc)) => AnyTransport::Encrypted(Box::new(fc.transport)),
                Ok(Err(e)) => anyhow::bail!("noise handshake with {local} failed: {e}"),
                Err(_) => anyhow::bail!("noise handshake with {local} timed out"),
            }
        }
        EnvelopeKey::Plaintext => AnyTransport::Plain(NoopTransport::new(sock)),
    };
    serve_session(wrapped, peer, local, dial_timeout, resolver, audit).await
}

enum RemoteEnvelope {
    Kk(Statics),
    First(zeroize::Zeroizing<[u8; 32]>, Option<CorruptStatics>),
}

fn pending_identity_remote(
    relay: &TargetAddr,
    code: Option<&str>,
    statics_dir: Option<&std::path::Path>,
) -> anyhow::Result<([u8; 16], RemoteEnvelope)> {
    let mut corrupt_bundle = None;
    if let Some(dir) = statics_dir {
        match keys::probe_statics(dir, &relay.to_string(), 2) {
            keys::StaticsState::Loaded(statics) => {
                let hash = keys::reconnect_slot_key(
                    &relay.to_string(),
                    &statics.own_public,
                    &statics.peer_static,
                );
                return Ok((hash, RemoteEnvelope::Kk(statics)));
            }
            // R-04-04: a corrupt slot-2 bundle — same treatment as the local
            // maintainer: serve in ephemeral first-contact mode and let the
            // caller's persistence gate warn once and suppress the save.
            keys::StaticsState::Corrupt(problem) => {
                corrupt_bundle = Some(problem);
            }
            keys::StaticsState::Missing => {}
        }
    }
    let code = code.ok_or_else(|| match &corrupt_bundle {
        // A CORRUPT bundle + no code is the one code-less case that can NEVER
        // reconnect without operator action — the error must name the remedy
        // (rerun with --pair-code to re-pair, or remove the boundary file),
        // mirroring the maintainer side's one-shot WARN.
        Some(problem) => anyhow::anyhow!(
            "relay statics for {relay} are corrupt ({}); rerun with --pair-code to re-pair, or remove {} to restore persisted reconnects",
            problem.detail,
            problem.secret.display()
        ),
        None => {
            anyhow::anyhow!("no persisted statics and no pairing code — reconnect is impossible")
        }
    })?;
    Ok((
        relay_hash_of(code),
        RemoteEnvelope::First(psk_from_code(code), corrupt_bundle),
    ))
}

/// Shared session-serving tail: build the session over the wrapped stream,
/// then serve every inbound data stream until the session dies (D-02/D-05).
async fn serve_session<R: TargetResolver>(
    wrapped: AnyTransport<
        tokio::net::TcpStream,
        crate::crypto::NoopTransport<tokio::net::TcpStream>,
    >,
    peer: std::option::Option<std::net::SocketAddr>,
    local: &TargetAddr,
    dial_timeout: std::option::Option<Duration>,
    resolver: &R,
    audit: Option<Arc<AuditWriter>>,
) -> anyhow::Result<()> {
    let session = session::establish(
        wrapped,
        peer,
        session::yamux_config(),
        SessionConfig::production(),
    )
    .await
    .map_err(|e| anyhow::anyhow!("session establishment with {local} failed: {e}"))?;
    // D-05-02: the audit "source" is the tunnel peer address seen at accept —
    // direct mode: the local machine's dialed address; relay mode: the relay's
    // address (the data hello carries no client-addr field; the locked wire
    // contract stays closed). Mirrors session::peer_label.
    let peer_label = peer
        .map(|p| p.to_string())
        .unwrap_or_else(|| "unknown peer".to_string());
    while let Some(stream) = session.next_inbound_stream().await {
        let stream = session.wrap_inbound_stream(stream);
        // Task-per-stream (MUX-03): the per-flow pump spawned like the local
        // side, so concurrent flows forward independently; the resolver seam
        // stays inside setup_flow, borrowed inline (never across the spawn).
        match setup_flow(stream, dial_timeout, resolver).await {
            Ok((stream, target_sock, target_str)) => {
                tokio::spawn(run_flow(
                    stream,
                    target_sock,
                    target_str,
                    audit.clone(),
                    peer_label.clone(),
                    Instant::now(),
                ));
            }
            Err(e) => {
                // The stream was dropped without `poll_close` → yamux RST →
                // the local pump resets that client (D-04 chain); the session
                // survives (MUX-03 fail-fast).
                tracing::info!("inbound stream setup failed: {e:#}");
            }
        }
    }
    // Session death (drive task poisoned, every adapter erroring) is the
    // registry channel closing — one INFO line, then the fixed rhythm.
    tracing::info!("session with {local} lost; redial in {REDIAL_INTERVAL:?} (D-05)");
    Ok(())
}

/// One inbound data stream's setup (Example 5 stage-chain at M1 seams): read
/// and validate the data hello under the WR-02 bound, re-parse the target
/// (WR-05 — `read_data_hello` already validated the same string, but any
/// divergence between the parsers must still kill only this stream), resolve
/// under the shared WR-07 budget, dial under the D-03 `--dial-timeout`, and
/// configure the target socket (TRSP-04). Every failure drops the stream
/// without `poll_close` (yamux RST) and bails — never a session-level reset.
async fn setup_flow<R: TargetResolver>(
    mut stream: SessionStream,
    dial_timeout: Option<Duration>,
    resolver: &R,
) -> anyhow::Result<(SessionStream, TcpStream, String)> {
    let target_str =
        match tokio::time::timeout(READY_OP_TIMEOUT, read_data_hello(&mut stream)).await {
            Ok(Ok(Some(target))) => target,
            Ok(Ok(None)) => {
                anyhow::bail!("hello rejected (bad version/length/encoding or invalid target)");
            }
            Ok(Err(e)) => anyhow::bail!("hello read failed: {e}"),
            Err(_) => anyhow::bail!("hello read timed out"),
        };
    let target = match TargetAddr::parse_str(&target_str) {
        Ok(t) => t,
        Err(e) => return Err(anyhow::anyhow!("invalid target in hello: {e}")),
    };
    // WR-07: the resolve await is bounded — a stalling DNS resolver can no
    // longer freeze this stream's setup outwaiting the --dial-timeout budget
    // that gates the connect immediately after.
    let resolve_budget = dial_timeout.unwrap_or(READY_OP_TIMEOUT);
    let addrs =
        match tokio::time::timeout(resolve_budget, resolver.resolve(&target.host, target.port))
            .await
        {
            Ok(Ok(addrs)) => addrs,
            Ok(Err(e)) => return Err(anyhow::anyhow!("resolve {target_str} failed: {e}")),
            Err(_) => {
                return Err(anyhow::anyhow!(
                    "resolve {target_str} failed: resolve timeout"
                ));
            }
        };
    let target_sock = match dial_timeout {
        Some(d) => match tokio::time::timeout(d, TcpStream::connect(addrs.as_slice())).await {
            Ok(connect) => match connect {
                Ok(sock) => sock,
                Err(e) => return Err(anyhow::anyhow!("target dial for {target_str} failed: {e}")),
            },
            Err(_) => return Err(anyhow::anyhow!("dial timeout for target {target_str}")),
        },
        None => match TcpStream::connect(addrs.as_slice()).await {
            Ok(sock) => sock,
            Err(e) => return Err(anyhow::anyhow!("target dial for {target_str} failed: {e}")),
        },
    };
    if let Err(e) = configure_tcp(&target_sock) {
        return Err(anyhow::anyhow!("failed to configure target socket: {e}"));
    }
    Ok((stream, target_sock, target_str))
}

/// The per-stream pump task: splice the session stream leg to the target with
/// the D-06 close lines — IN-04 discipline: graceful close prints byte counts,
/// error close prints the reason only (no fabricated `0 -> 0` after real
/// traffic). SEC-03/D-05-01: when an audit writer is attached, the SAME
/// PumpReport becomes one JSONL record (schema fixed in `crate::audit`; the
/// error arm records the pump's honest 0/0 counts with the real reason —
/// never a fabricated byte figure).
async fn run_flow(
    stream: SessionStream,
    target_sock: TcpStream,
    target_str: String,
    audit: Option<Arc<AuditWriter>>,
    peer_label: String,
    started: Instant,
) {
    let report = pump(stream, target_sock).await;
    match report.reason {
        CloseReason::Graceful => tracing::info!(
            "flow {target_str} closed: {} -> {} bytes, reason {:?}",
            report.client_to_target,
            report.target_to_client,
            report.reason
        ),
        _ => tracing::info!(
            "flow {target_str} closed with error, reason {:?}",
            report.reason
        ),
    }
    if let Some(writer) = audit {
        let close_reason = match report.reason {
            CloseReason::Graceful => "Graceful".to_string(),
            CloseReason::ResetByPeer(kind) => format!("ResetByPeer({kind:?})"),
            CloseReason::Io(kind) => format!("Io({kind:?})"),
        };
        let entry = AuditEntry {
            ts: rfc3339_ms(std::time::SystemTime::now()),
            event: EVENT_FLOW,
            source: peer_label,
            target: target_str,
            bytes_up: report.client_to_target,
            bytes_down: report.target_to_client,
            close_reason,
            duration_ms: started.elapsed().as_millis() as u64,
        };
        if let Err(e) = writer.record(&entry) {
            tracing::error!("audit record write failed: {e}");
        }
    }
}

/// Run the fixed-interval re-dial loop until Ctrl-C. D-03's CLI flag binds
/// through the pure timeout_from_flag: 0 runs the plain-connect branch (OS
/// default connect timeout, no wrap), n wraps the target dial in
/// tokio::time::timeout(n) via the Option<Duration> plumbing redial_loop
/// consumes.
pub async fn run(args: RemoteArgs) -> Result<(), ConfigError> {
    let dial_timeout = timeout_from_flag(args.dial_timeout);
    // SEC-03 / D-05-03 / D-05-12: resolve the audit writer UP FRONT — default
    // state-dir path, --audit-file override, --no-audit opt-out — and FAIL
    // FAST on an unwritable path (the trust record must never silently
    // vanish).
    let audit = if args.no_audit {
        None
    } else {
        let path = args
            .audit_file
            .clone()
            .unwrap_or_else(crate::audit::default_audit_file);
        let writer = crate::audit::AuditWriter::open(&path).map_err(|e| {
            ConfigError::Runtime(format!("cannot open audit log {}: {e}", path.display()))
        })?;
        tracing::info!("audit log: {}", writer.path().display());
        Some(Arc::new(writer))
    };
    // Relay mode (pair_code) needs NO direct-mode keyfile — the PSK derives
    // from the code; the keyfile branch below (CRYP-04 encrypted-by-default,
    // auto-generated 0600, --no-encrypt warned bypass) is direct-mode only,
    // resolved lazily by direct_key.
    fn direct_key(args: &RemoteArgs) -> Result<EnvelopeKey, ConfigError> {
        if args.no_encrypt {
            tracing::warn!(
                "--no-encrypt: traffic is UNENCRYPTED (debugging only — CRYP-04 disabled)"
            );
            return Ok(EnvelopeKey::Plaintext);
        }
        let key_path = args.key_file.clone().unwrap_or_else(keys::default_keyfile);
        let psk = keys::ensure_keyfile(&key_path).map_err(|e| {
            ConfigError::Runtime(format!(
                "cannot ensure direct-mode keyfile {}: {e}",
                key_path.display()
            ))
        })?;
        Ok(EnvelopeKey::Psk(psk))
    }
    let code = args.pair_code.clone();
    // RELY-03 / CI run 47109947588: relay-mode selection must be
    // statics-aware. A restarted remote WITHOUT --pair-code must still run
    // the relay re-dial loop — the persisted slot-2 statics answer KK
    // ("reconnect without re-pairing"). The old code-only selection silently
    // routed that restart into DIRECT mode: the remote then speaks Noise
    // responder semantics (zero bytes first) over what is actually a relay
    // dial, the relay's 10 s pairing-hello read times out and rejects every
    // attempt, and recovery stalls forever (the soak-chaos kill-9 leg's 90 s
    // budget). CORRUPT statics select relay mode too so each failed attempt
    // logs the actionable remedy instead of silently mis-dialing the relay.
    let direct = !relay_mode(
        code.as_deref(),
        &keys::probe_statics(&keys::keys_dir(), &args.connect.to_string(), 2),
    );
    let key = if direct {
        direct_key(&args)?
    } else {
        EnvelopeKey::Plaintext // unused on the relay arm
    };
    tokio::select! {
        _ = async {
            if !direct {
                relay_redial_loop(
                    args.connect,
                    dial_timeout,
                    &GetAddrInfo,
                    code,
                    keys::keys_dir(),
                    REDIAL_INTERVAL,
                    audit,
                )
                .await;
            } else {
                redial_loop(args.connect, dial_timeout, &GetAddrInfo, key, None, audit).await;
            }
        } => {}
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received signal, shutting down");
        }
    }
    Ok(())
}

/// RELY-03 relay-mode redial loop (D-04-11): the SAME fixed-rhythm loop shape
/// as direct mode, re-targeted at the relay — per-retry mode selection (KK on
/// persisted statics / XXpsk0 first contact), persisting first-run statics to
/// `statics_dir` so the next retry reconnects with NO pairing code. `redial`
/// is injectable for fixtures; production passes REDIAL_INTERVAL verbatim.
pub async fn relay_redial_loop<R: TargetResolver>(
    connect: TargetAddr,
    dial_timeout: Option<Duration>,
    resolver: &R,
    pair_code: Option<String>,
    statics_dir: std::path::PathBuf,
    redial: Duration,
    audit: Option<Arc<AuditWriter>>,
) {
    // R-04-04: the corrupt-bundle gate lives for the whole process run so the
    // actionable WARN fires exactly once and save attempts are suppressed on
    // every corrupt cycle.
    let mut persist_gate = PersistenceGate::default();
    loop {
        if let Err(e) = establish_and_serve(
            &connect,
            dial_timeout,
            resolver,
            &EnvelopeKey::Plaintext,
            pair_code.as_deref(),
            Some(&statics_dir),
            &mut persist_gate,
            audit.clone(),
        )
        .await
        {
            tracing::info!("dial {connect} failed: {e} (redial in {redial:?})");
        }
        // Fixed rhythm (D-05 verbatim): the interval sleeps after EVERY
        // attempt — a healthy session serves until it dies, and a failed one
        // keeps the same pace without backoff/jitter.
        tokio::time::sleep(redial).await;
    }
}

/// Pure D-03 flag→plumbing binding, extracted so both legs are behavior-tested
/// (dial_timeout_binding): 0 ⇒ None (no timeout wrap — the OS default connect
/// timeout applies), n ⇒ Some(Duration::from_secs(n)) fed into redial_loop's
/// timeout wrap. run() itself is not unit-testable; this fn is.
pub fn timeout_from_flag(secs: u64) -> Option<Duration> {
    if secs == 0 {
        None
    } else {
        Some(Duration::from_secs(secs))
    }
}

/// RELY-03 mode selection (pure, unit-tested — CI run 47109947588): the remote
/// runs the relay re-dial loop when a pairing code is supplied OR a persisted
/// slot-2 identity exists for this connect target — a code-less restart of a
/// paired remote reconnects via KK, "reconnect without re-pairing". A CORRUPT
/// bundle also selects relay mode: falling through to direct mode would
/// silently mis-dial the relay as a direct local (the exact stall the soak
/// kill-9 leg hit), whereas the relay loop's per-attempt failure line carries
/// the actionable remedy (rerun with --pair-code, or remove the named file).
pub fn relay_mode(code: Option<&str>, slot2: &keys::StaticsState) -> bool {
    code.is_some() || !matches!(slot2, keys::StaticsState::Missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pullpipe-remote-fixture-{nanos}"));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    /// R-04-04: the slot-2 wiring carries the corrupt notice out of
    /// `pending_identity_remote` — a MISSING bundle stays a clean first
    /// contact, a CORRUPT one rides the notice naming the boundary file, so
    /// the caller's persistence gate can skip the save (create_new can only
    /// fail AlreadyExists) and warn the operator exactly once.
    #[test]
    fn pending_identity_remote_carries_the_corrupt_notice_for_slot_2() {
        let dir = temp_dir();
        let relay = TargetAddr::parse_str("relay.example:9000").expect("parses");
        // Empty dir: a clean first contact — no notice.
        let (_hash, envelope) = pending_identity_remote(&relay, Some("12345678"), Some(&dir))
            .expect("first contact selects");
        match envelope {
            RemoteEnvelope::First(_, corrupt) => {
                assert!(
                    corrupt.is_none(),
                    "a missing bundle must not carry a corrupt notice"
                );
            }
            _ => panic!("an empty keys dir must select first contact"),
        }
        // CORRUPT 31-byte slot-2 secret: first contact WITH the notice,
        // naming the slot-2 boundary file.
        let secret = dir.join(format!(
            "{}.sec",
            keys::blake2_hex_name(&relay.to_string(), 2, "own-secret")
        ));
        std::fs::write(&secret, [0x5Cu8; 31]).expect("corrupt secret written");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o600))
                .expect("chmod");
        }
        let (_hash, envelope) = pending_identity_remote(&relay, Some("12345678"), Some(&dir))
            .expect("corrupt first contact selects");
        match envelope {
            RemoteEnvelope::First(_, Some(problem)) => {
                assert_eq!(
                    problem.secret, secret,
                    "the notice must name the slot-2 boundary file"
                );
                assert!(
                    problem.detail.contains("96"),
                    "the notice must carry the size cause: {}",
                    problem.detail
                );
            }
            _ => panic!("a corrupt bundle must carry its notice on first contact"),
        }
    }

    /// RELY-03 mode-selection regression (CI run 47109947588): a code-less
    /// restart of a paired remote must select the relay re-dial loop when
    /// slot-2 statics exist (Loaded OR Corrupt — corrupt must fail loudly per
    /// attempt with the remedy, never silently mis-dial the relay as a direct
    /// local), and direct mode only when there is neither a code nor any
    /// persisted identity. This is the statics-aware selection the soak-chaos
    /// kill-9 leg depends on for its no-`--pair-code` respawn.
    #[test]
    fn relay_mode_selects_relay_on_persisted_statics_without_code() {
        let relay = TargetAddr::parse_str("relay.example:9000").expect("parses");
        // MISSING: direct mode without a code; relay mode with one.
        let missing_dir = temp_dir();
        let missing = keys::probe_statics(&missing_dir, &relay.to_string(), 2);
        assert!(matches!(missing, keys::StaticsState::Missing));
        assert!(
            !relay_mode(None, &missing),
            "no code + no statics = direct mode"
        );
        assert!(
            relay_mode(Some("12345678"), &missing),
            "a code forces relay mode"
        );
        // LOADED: relay mode even without a code (KK reconnect).
        let loaded_dir = temp_dir();
        keys::save_statics(
            &loaded_dir,
            &relay.to_string(),
            2,
            &keys::Statics {
                own_secret: [7u8; 32],
                own_public: [8u8; 32],
                peer_static: [9u8; 32],
            },
        )
        .expect("statics save");
        let loaded = keys::probe_statics(&loaded_dir, &relay.to_string(), 2);
        assert!(matches!(loaded, keys::StaticsState::Loaded(_)));
        assert!(
            relay_mode(None, &loaded),
            "persisted statics must force relay mode"
        );
        // CORRUPT: relay mode without a code, and the per-attempt error must
        // carry the actionable remedy (rerun --pair-code / remove the file).
        let corrupt_dir = temp_dir();
        let secret = corrupt_dir.join(format!(
            "{}.sec",
            keys::blake2_hex_name(&relay.to_string(), 2, "own-secret")
        ));
        std::fs::write(&secret, [0x5Cu8; 31]).expect("corrupt secret written");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o600))
                .expect("chmod");
        }
        let corrupt = keys::probe_statics(&corrupt_dir, &relay.to_string(), 2);
        assert!(matches!(corrupt, keys::StaticsState::Corrupt(_)));
        assert!(
            relay_mode(None, &corrupt),
            "corrupt statics must not fall into direct mode"
        );
        let err = pending_identity_remote(&relay, None, Some(&corrupt_dir))
            .err()
            .expect("corrupt + no code must fail loudly, per attempt");
        let msg = err.to_string();
        assert!(
            msg.contains("--pair-code") && msg.contains("remove "),
            "the remedy must ride the error: {msg}"
        );
    }
}
