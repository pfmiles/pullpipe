//! Local role (D-01/D-02, T6 groundwork): bind mapping #0, classify every accept
//! on the one listener and route both kinds to defined terminating handlers —
//! Client ⇒ the handoff channel into serve's bounded-wait path, Ready ⇒ pool-insert
//! (capacity 1; full pool resets the newcomer). The listener stays decoupled from
//! flow lifetime: per-flow errors never exit the loop, and Ctrl-C exits cleanly.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::cli::TargetAddr;
use crate::config::{Config, ConfigError};
use crate::pump::{CloseReason, configure_tcp, pump, reset, write_hello};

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

/// The bounded-wait serve loop (D-02), which NEVER accepts: every (client, peer)
/// pair arrives pre-classified through the client channel, so no unclassified
/// accept can slip past the classifier. Hit ⇒ configure both sockets, write the
/// hello, log the D-06 open line, then spawn the flow whose non-Graceful close
/// logs the D-04 local failure line — a flow error never exits this loop. Miss ⇒
/// reset the accept with one INFO line and keep serving.
pub async fn serve(
    mut client_rx: mpsc::Receiver<(TcpStream, SocketAddr)>,
    mut ready_rx: mpsc::Receiver<TcpStream>,
    target: TargetAddr,
) {
    while let Some((sock, peer)) = client_rx.recv().await {
        if configure_tcp(&sock).is_err() {
            reset(&sock);
            continue;
        }
        match tokio::time::timeout(READY_WAIT, ready_rx.recv()).await {
            Ok(Some(mut ready)) => {
                if configure_tcp(&ready).is_err() {
                    reset(&ready);
                    reset(&sock);
                    continue;
                }
                if write_hello(&mut ready, &target.to_string()).await.is_err() {
                    reset(&ready);
                    reset(&sock);
                    continue;
                }
                tracing::info!("flow {peer} -> {target} opened");
                let target_str = target.to_string();
                tokio::spawn(async move {
                    let report = pump(sock, ready).await;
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
/// feeder classifies on the listener while serve pairs ready and client
/// connections. The feeder JoinHandle is held and aborted when run() returns so no
/// stray task survives past process exit.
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
    let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
    let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);
    let feed = tokio::spawn(feeder(listener, ready_tx, client_tx, classify));
    tokio::select! {
        _ = serve(client_rx, ready_rx, mapping.target.clone()) => {}
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received signal, shutting down");
        }
    }
    feed.abort();
    Ok(())
}
