//! TRSP-01 + BLOCKER-1 in-process dual-role harness (direct_m0). One process runs
//! the production local role (L1 listener with the REAL production classifier), a
//! fixture-only L2 ready-feeder listener (always-Ready closure — Pattern 4: in a
//! single-host process the production peer-IP classifier cannot distinguish the
//! remote's own loopback ready dial), and an echo target E, plus the injected
//! recording resolver seam (D-09) — no spawn of the binary. Windows-safe by
//! construction (Pitfall 6): ephemeral 127.0.0.1 binds, bounded deadline polling,
//! no shell assumptions, abort-based cleanup.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use pullpipe::cli::TargetAddr;
use pullpipe::local::{AcceptKind, feeder, serve};
use pullpipe::remote::{TargetResolver, redial_loop};

mod direct_m0 {
    use super::*;

    /// The target that crosses the hello verbatim and resolves only in the remote
    /// world through the injected resolver.
    const TARGET: &str = "db.internal:5432";
    /// Distinctive prefix/suffix payload: byte-identity asserts direction and
    /// content fidelity (non-palindromic, markers at both ends).
    const PAYLOAD: &[u8] = b"PULLPIPE-ECHO-PREFIX|0123456789abcdef0123456789|PULLPIPE-ECHO-SUFFIX";

    /// Ephemeral 127.0.0.1 bind; the listener stays owned for the whole test, so no
    /// reserve-then-drop TOCTOU exists (security_policy.rs:80-85 shape).
    async fn bind() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral 127.0.0.1 bind must succeed");
        let addr = listener
            .local_addr()
            .expect("bound listener has a local addr");
        (listener, addr)
    }

    /// Injected TargetResolver (D-09 seam): fixed "host:port" → SocketAddr map;
    /// records every (host, port) it was asked to resolve for the 02-03 dual-hosts
    /// assertion.
    #[derive(Clone)]
    struct FixedResolver {
        map: HashMap<String, SocketAddr>,
        asked: Arc<Mutex<Vec<(String, u16)>>>,
    }

    impl FixedResolver {
        fn new(map: HashMap<String, SocketAddr>) -> (Self, Arc<Mutex<Vec<(String, u16)>>>) {
            let asked = Arc::new(Mutex::new(Vec::new()));
            (
                Self {
                    map,
                    asked: asked.clone(),
                },
                asked,
            )
        }
    }

    impl TargetResolver for FixedResolver {
        async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
            self.asked.lock().unwrap().push((host.to_string(), port));
            match self.map.get(&format!("{host}:{port}")) {
                Some(&addr) => Ok(vec![addr]),
                None => Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("no fixture mapping for {host}:{port}"),
                )),
            }
        }
    }

    /// One-shot echo worker: accepts connections and copies read bytes straight
    /// back until the peer closes. Everything lives in one task, so a single abort
    /// on cleanup cannot leave strays.
    fn spawn_echo(listener: TcpListener) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 1024];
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
            }
        })
    }

    /// The shared in-process wiring: L1 (production classifier) → client handoff
    /// channel → serve's bounded-wait take of the pooled ready connection → hello
    /// → injected remote resolve → echo target → byte-identical echo. Returns the
    /// echoed bytes; echoes of half-sized payloads are rejected at cargo-test time.
    async fn run_echo_flow() -> Vec<u8> {
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

        // L1's feeder gets the PRODUCTION classifier so every in-process client
        // rides the real Client branch. L2's feeder gets an always-Ready closure
        // that also flags readiness (the production classifier would classify the
        // remote's own loopback ready dial as Client — Pattern 4's L2 workaround).
        let ready_landed = Arc::new(AtomicBool::new(false));
        let l2_flag = ready_landed.clone();
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
            l2_flag.store(true, Ordering::SeqCst);
            AcceptKind::Ready
        }));

        let serve_handle = tokio::spawn(serve(
            client_rx,
            ready_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        // The remote redial loop owns the injected resolver (kept by reference,
        // exactly the production shape) and dials L2 as its "local" end.
        let mut fixture_map = HashMap::new();
        fixture_map.insert(TARGET.to_string(), echo_addr);
        let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let redial_handle = tokio::spawn(async move {
            let (resolver, _asked) = FixedResolver::new(fixture_map);
            redial_loop(remote_connect, None, &resolver).await;
        });

        // Bounded deadline polling for the remote's first ready dial landing on L2
        // (security_policy.rs:117-148 shape): only then does the client arm, so the
        // D-02 bounded window is not what this test exercises.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while !ready_landed.load(Ordering::SeqCst) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "remote ready dial never landed on L2 within 10 s"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        // A real loopback client connects to L1 and round-trips the payload.
        let mut client = TcpStream::connect(l1_addr)
            .await
            .expect("client connects to L1");
        let echoed = tokio::time::timeout(Duration::from_secs(15), async {
            client.write_all(PAYLOAD).await?;
            let mut got = vec![0u8; PAYLOAD.len()];
            client.read_exact(&mut got).await?;
            Ok::<Vec<u8>, io::Error>(got)
        })
        .await
        .expect("echo round-trip must complete within 15 s")
        .expect("echo round-trip io must not fail");

        // Cleanup: abort all background tasks so the test cannot hang.
        for handle in [feed_l1, feed_l2, serve_handle, redial_handle, echo_handle] {
            handle.abort();
        }
        echoed
    }

    /// TRSP-01: one end-to-end flow through every Phase-2 layer — the production
    /// classifier's Client branch (L1 feeder) → client handoff channel → serve's
    /// bounded-wait take of the pooled ready connection → versioned hello →
    /// injected remote resolve → target dial → pump — proven by a byte-identical
    /// echo of a distinctive prefix/suffix payload.
    #[tokio::test]
    async fn echo_pipe() {
        let echoed = run_echo_flow().await;
        assert_eq!(
            echoed, PAYLOAD,
            "echo_pipe: client bytes must round-trip byte-identically through every layer"
        );
    }

    /// BLOCKER-1 planned coverage — the production classifier's Client branch.
    /// Leg 1 (unit, zero sockets, zero content reads) locks the rule structurally;
    /// leg 2 (in-process) re-runs the shared wiring so a real loopback client's
    /// flow is proven to cross the production Client branch to the byte-identical
    /// echo — CI green can no longer hide a broken production branch.
    #[tokio::test]
    async fn production_client_routing() {
        // Leg 1 — unit: peer-IP classification only (Pattern 4 / Pitfall 4).
        assert!(matches!(
            pullpipe::local::classify(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            AcceptKind::Client
        ));
        assert!(matches!(
            pullpipe::local::classify(IpAddr::V6(Ipv6Addr::LOCALHOST)),
            AcceptKind::Client
        ));
        assert!(matches!(
            pullpipe::local::classify(IpAddr::V4(Ipv4Addr::new(10, 20, 30, 40))),
            AcceptKind::Ready
        ));

        // Leg 2 — in-process: the real Client route end to end.
        let echoed = run_echo_flow().await;
        assert_eq!(
            echoed, PAYLOAD,
            "production_client_routing: the production Client branch must deliver the echo byte-identically"
        );
    }
}
