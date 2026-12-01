//! Remote role (D-01/D-03/D-05/D-09, T5): the fixed-interval re-dial loop keeps a
//! ready connection pooled on the local side; each flow's hello carries the target
//! string which is resolved and dialed ONLY here, through the injectable resolver
//! seam, under the D-03 timeout. Target-dial failures reset the ready half so the
//! local pump's error path resets the client (D-04), and Ctrl-C exits.

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::TcpStream;

use crate::cli::{RemoteArgs, TargetAddr};
use crate::config::ConfigError;
use crate::pump::{CloseReason, configure_tcp, pump, read_hello, reset};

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

/// Fixed-interval re-dial (D-01/D-05): one dial attempt per iteration; after a
/// completed flow the loop sleeps the fixed interval before the next ready dial
/// (the D-02 bounded wait absorbs that window), a failed attempt logs one line and
/// keeps the same 2 s rhythm.
pub async fn redial_loop<R: TargetResolver>(
    connect: TargetAddr,
    dial_timeout: Option<Duration>,
    resolver: &R,
) {
    loop {
        if let Err(e) = dial_ready_and_serve(&connect, dial_timeout, resolver).await {
            tracing::info!("dial {connect} failed: {e} (redial in {REDIAL_INTERVAL:?})");
        }
        // Fixed rhythm (D-05 / Example 5 verbatim): the interval sleeps after every
        // attempt — a completed flow ends the ready state until the next dial lands
        // (D-02's bounded wait absorbs exactly that window), and a failed one keeps
        // the same 2 s pace without backoff/jitter.
        tokio::time::sleep(REDIAL_INTERVAL).await;
    }
}

/// One ready-dial attempt (Example 5): dial the local end, configure, read and
/// validate the hello, resolve the target via the seam under the WR-07 bound,
/// dial it under the D-03 timeout, then pump until close with the D-06 close
/// line. The two ready-leg awaits (ready connect + hello read) are bounded by
/// READY_OP_TIMEOUT (WR-02) so a stalling peer costs at most one attempt,
/// never the loop. Every target-stage failure resets the ready half so the
/// local pump propagates the RST to the client (D-04); the single INFO report
/// per failed attempt is redial_loop's D-05 line (IN-03 — the reason, target
/// string included, rides the anyhow context chain, so no double report).
async fn dial_ready_and_serve<R: TargetResolver>(
    local: &TargetAddr,
    dial_timeout: Option<Duration>,
    resolver: &R,
) -> anyhow::Result<()> {
    let mut ready = match tokio::time::timeout(
        READY_OP_TIMEOUT,
        TcpStream::connect((local.host.as_str(), local.port)),
    )
    .await
    {
        Ok(Ok(sock)) => sock,
        Ok(Err(e)) => anyhow::bail!("ready dial to {local} failed: {e}"),
        Err(_) => anyhow::bail!("ready dial to {local} timed out"),
    };
    configure_tcp(&ready)?;
    let target_str = match tokio::time::timeout(READY_OP_TIMEOUT, read_hello(&mut ready)).await {
        Ok(Ok(Some(target))) => target,
        Ok(Ok(None)) => {
            reset(&ready);
            anyhow::bail!("hello rejected (bad version/length/encoding or invalid target)");
        }
        Ok(Err(e)) => {
            reset(&ready);
            anyhow::bail!("hello read failed: {e}");
        }
        Err(_) => {
            reset(&ready);
            anyhow::bail!("hello read timed out");
        }
    };
    // From here on every failure is a target-stage failure: reset the ready half
    // (D-08) and log the target + reason (D-04) — the hello re-parse included
    // (WR-05): read_hello already validated the same string, but any future
    // divergence between the two parsers must still emit the D-04 RST chain,
    // never a graceful close.
    let target = match TargetAddr::parse_str(&target_str) {
        Ok(t) => t,
        Err(e) => {
            reset(&ready);
            return Err(anyhow::anyhow!("invalid target in hello: {e}"));
        }
    };
    // WR-07: the resolve await is bounded — a stalling DNS resolver can no
    // longer freeze this attempt (and with it the D-05 rhythm) or outwait the
    // --dial-timeout budget that gates the connect immediately after. With a
    // configured timeout the resolve shares that same budget; with 0 (OS
    // default connect) the internal READY_OP_TIMEOUT liveness cap applies,
    // mirroring the two ready-leg bounds above (WR-02 family) — this is a
    // liveness cap on the resolve step, not a change to D-03's dial semantics.
    let resolve_budget = dial_timeout.unwrap_or(READY_OP_TIMEOUT);
    let addrs =
        match tokio::time::timeout(resolve_budget, resolver.resolve(&target.host, target.port))
            .await
        {
            Ok(Ok(addrs)) => addrs,
            Ok(Err(e)) => {
                reset(&ready);
                return Err(anyhow::anyhow!("resolve {target_str} failed: {e}"));
            }
            Err(_) => {
                reset(&ready);
                return Err(anyhow::anyhow!(
                    "resolve {target_str} failed: resolve timeout"
                ));
            }
        };
    let target_sock = match dial_timeout {
        Some(d) => match tokio::time::timeout(d, TcpStream::connect(addrs.as_slice())).await {
            Ok(connect) => match connect {
                Ok(sock) => sock,
                Err(e) => {
                    reset(&ready);
                    return Err(anyhow::anyhow!("target dial for {target_str} failed: {e}"));
                }
            },
            Err(_) => {
                reset(&ready);
                return Err(anyhow::anyhow!("dial timeout for target {target_str}"));
            }
        },
        None => match TcpStream::connect(addrs.as_slice()).await {
            Ok(sock) => sock,
            Err(e) => {
                reset(&ready);
                return Err(anyhow::anyhow!("target dial for {target_str} failed: {e}"));
            }
        },
    };
    if let Err(e) = configure_tcp(&target_sock) {
        reset(&ready);
        return Err(anyhow::anyhow!("failed to configure target socket: {e}"));
    }
    let report = pump(ready, target_sock).await;
    // IN-04: on the error path copy_bidirectional reports no partial counts, so
    // the D-06 close line must not fabricate "0 -> 0 bytes" after real traffic
    // flowed — graceful close keeps its byte accounting, error close names the
    // reason only.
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
    Ok(())
}

/// Run the fixed-interval re-dial loop until Ctrl-C. D-03's CLI flag binds
/// through the pure timeout_from_flag: 0 runs the plain-connect branch (OS
/// default connect timeout, no wrap), n wraps the target dial in
/// tokio::time::timeout(n) via the Option<Duration> plumbing redial_loop
/// consumes.
pub async fn run(args: RemoteArgs) -> Result<(), ConfigError> {
    let dial_timeout = timeout_from_flag(args.dial_timeout);
    tokio::select! {
        _ = redial_loop(args.connect, dial_timeout, &GetAddrInfo) => {}
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received signal, shutting down");
        }
    }
    Ok(())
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
