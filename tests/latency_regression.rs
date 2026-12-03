//! Latency regression (D-05-09, success criterion 4): the tunneled path's
//! median round-trip stays within 2.5× of a direct loopback baseline, and the
//! T1 (half-close) / T5 (remote-side resolution) semantics hold through the
//! same production session machinery. Portable and deterministic: no root, no
//! tc, no spawn-heavy legs, no #[ignore] — this suite runs in the 3-OS matrix
//! and locally, and MUST stay green everywhere (D-05-13).

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use pullpipe::cli::TargetAddr;
use pullpipe::local::{AcceptKind, feeder, serve, session_acceptor};
use pullpipe::remote::{TargetResolver, redial_loop};

/// The tunnel hostname the fixture resolves remote-side only (T5): it never
/// resolves locally — the FixedResolver below is the ONLY resolution path.
const TUNNEL_TARGET_HOST: &str = "echo.internal";

fn temp_keyfile() -> zeroize::Zeroizing<[u8; 32]> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("pullpipe-latency-fixture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join(format!("pullpipe-latency-{}-{seq}.key", std::process::id()));
    pullpipe::keys::ensure_keyfile(&path).expect("keyfile provisions")
}

/// Injected resolver (D-09): maps the tunnel hostname to the echo listener and
/// records every asked host for the T5 assertion.
#[derive(Clone)]
struct FixedResolver {
    echo: SocketAddr,
    asked: Arc<Mutex<Vec<String>>>,
}

impl TargetResolver for FixedResolver {
    async fn resolve(&self, host: &str, _port: u16) -> io::Result<Vec<SocketAddr>> {
        self.asked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(host.to_string());
        Ok(vec![self.echo])
    }
}

async fn spawn_echo() -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("echo bind");
    let addr = listener.local_addr().expect("echo addr");
    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    match sock.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if sock.write_all(&buf[..n]).await.is_err() {
                                break;
                            }
                        }
                    }
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    (addr, handle)
}

/// The in-process direct-mode assembly (direct_m0 shape) with the fixed
/// resolver seam: L1 accepts the client, L2 receives the remote's ready dial.
struct Fixture {
    l1_addr: SocketAddr,
    asked: Arc<Mutex<Vec<String>>>,
    _handles: Vec<tokio::task::JoinHandle<()>>,
}

async fn spawn_fixture(
    echo_addr: SocketAddr,
    psk: zeroize::Zeroizing<[u8; 32]>,
) -> Fixture {
    let asked = Arc::new(Mutex::new(Vec::new()));

    let l1 = TcpListener::bind("127.0.0.1:0").await.expect("l1 bind");
    let l1_addr = l1.local_addr().expect("l1 addr");
    let l2 = TcpListener::bind("127.0.0.1:0").await.expect("l2 bind");
    let l2_addr = l2.local_addr().expect("l2 addr");

    let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
    let (session_tx, session_rx) = mpsc::channel::<Arc<pullpipe::session::SessionHandle>>(1);
    let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

    let dial_landed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let l2_count = dial_landed.clone();
    let client_tx2 = client_tx.clone();
    let feed_l1 = tokio::spawn(feeder(
        l1,
        ready_tx.clone(),
        client_tx,
        pullpipe::local::classify,
    ));
    let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
        l2_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        AcceptKind::Ready
    }));
    let acceptor = tokio::spawn(session_acceptor(
        ready_rx,
        session_tx,
        pullpipe::crypto::EnvelopeKey::Psk(psk.clone()),
    ));
    let serve_handle = tokio::spawn(serve(
        client_rx,
        session_rx,
        TargetAddr::parse_str(&format!("{TUNNEL_TARGET_HOST}:{}", echo_addr.port()))
            .expect("target parses"),
    ));
    let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
        .expect("fixture connect parses");
    let asked_r = asked.clone();
    let redial_handle = tokio::spawn(async move {
        let resolver = FixedResolver {
            echo: echo_addr,
            asked: asked_r,
        };
        redial_loop(
            remote_connect,
            None,
            &resolver,
            pullpipe::crypto::EnvelopeKey::Psk(psk),
            None,
            None,
        )
        .await;
    });

    Fixture {
        l1_addr,
        asked,
        _handles: vec![feed_l1, feed_l2, acceptor, serve_handle, redial_handle],
    }
}

/// Bounded connect-retry until one round trip works — the ready pool's
/// bounded-wait discipline (D-02).
async fn wait_ready(l1_addr: SocketAddr) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let probe: io::Result<()> = async {
            let mut client = TcpStream::connect(l1_addr).await?;
            client.write_all(b"p").await?;
            let mut b = [0u8; 1];
            client.read_exact(&mut b).await?;
            Ok(())
        }
        .await;
        if probe.is_ok() {
            return;
        }
        if Instant::now() > deadline {
            panic!("tunnel never became ready within 20 s");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// One timed round trip on an open client connection.
async fn round_trip(client: &mut TcpStream) -> Duration {
    let start = Instant::now();
    client.write_all(&[0x5Au8]).await.expect("write");
    let mut b = [0u8; 1];
    client.read_exact(&mut b).await.expect("read");
    let elapsed = start.elapsed();
    assert_eq!(b[0], 0x5A, "echo must be byte-identical");
    elapsed
}

/// D-05-09 core: median tunnel RTT ≤ 2.5× the median direct baseline, with a
/// 1 ms floor on the baseline (integer math, deterministic).
#[tokio::test]
async fn tunnel_p50_within_ratio_of_direct_baseline() {
    // DIRECT baseline: 50 warmup + 200 measured round trips on loopback.
    let (addr, echo) = spawn_echo().await;
    let mut direct = TcpStream::connect(addr).await.expect("baseline connect");
    for _ in 0..50 {
        round_trip(&mut direct).await;
    }
    let mut samples = Vec::with_capacity(200);
    for _ in 0..200 {
        samples.push(round_trip(&mut direct).await);
    }
    let baseline = median(&mut samples);
    let floor = baseline.max(Duration::from_millis(1));

    // TUNNELED path: same echo target through the production session stack.
    let psk = temp_keyfile();
    let psk_copy = psk;
    let (echo_addr2, echo2) = spawn_echo().await;
    let fx = spawn_fixture(echo_addr2, psk_copy).await;
    wait_ready(fx.l1_addr).await;

    let mut client = TcpStream::connect(fx.l1_addr).await.expect("tunnel connect");
    for _ in 0..50 {
        round_trip(&mut client).await;
    }
    let mut tunnel_samples = Vec::with_capacity(200);
    for _ in 0..200 {
        tunnel_samples.push(round_trip(&mut client).await);
    }
    let tunnel = median(&mut tunnel_samples);

    // Gate: tunnel <= baseline_floor * 5 / 2 (2.5×), integer microseconds.
    assert!(
        tunnel.as_micros() * 2 <= floor.as_micros() * 5,
        "tunnel p50 {tunnel:?} exceeds 2.5× the direct baseline {baseline:?} (floor {floor:?})"
    );

    // T5: the tunnel target resolved REMOTE-side through the resolver seam —
    // the hostname crossed the hello and was resolved only by the fixture.
    let asked = fx.asked.lock().unwrap_or_else(|e| e.into_inner());
    assert!(
        asked.iter().any(|h| h == TUNNEL_TARGET_HOST),
        "the target must resolve remote-side per flow (T5), asked: {asked:?}"
    );

    echo.abort();
    echo2.abort();
    for h in fx._handles {
        h.abort();
    }
}

/// T1 through the tunnel: after shutdown(WR) the client still receives the
/// server's remaining response bytes, and one side's EOF never kills the
/// reverse direction (half-close propagates per direction).
#[tokio::test]
async fn half_close_propagates_through_the_tunnel() {
    let psk = temp_keyfile();
    let (echo_addr, echo) = spawn_echo().await;
    let fx = spawn_fixture(echo_addr, psk).await;
    wait_ready(fx.l1_addr).await;

    // The echo server loops until the client's FIN, so the only way the
    // client reads its full payload back is per-direction half-close: WR
    // shutdown flows to the target while the reverse data leg stays open.
    let payload = vec![0xABu8; 64 * 1024];
    let mut client = TcpStream::connect(fx.l1_addr).await.expect("connect");
    client.write_all(&payload).await.expect("write all");
    client.shutdown().await.expect("shutdown(WR)");
    let mut got = Vec::with_capacity(payload.len());
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        match tokio::time::timeout(Duration::from_secs(15), client.read(&mut buf)).await {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
            Ok(Ok(n)) => got.extend_from_slice(&buf[..n]),
        }
    }
    assert_eq!(
        got, payload,
        "the client must receive the server's full response AFTER its own half-close (T1)"
    );

    echo.abort();
    for h in fx._handles {
        h.abort();
    }
}

fn median(samples: &mut [Duration]) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}
