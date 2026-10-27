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
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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
    /// records every (host, port) it was asked to resolve for the dual-hosts
    /// assertion. The map is shared-mutable (Arc<Mutex>) so a test can swap a
    /// target mapping mid-flight (dial_fail's flow 1 refusal → flow 2 echo)
    /// while the redial loop keeps resolving through the same handle — the
    /// 02-01 `new` call sites are unchanged in shape.
    #[derive(Clone)]
    struct FixedResolver {
        map: Arc<Mutex<HashMap<String, SocketAddr>>>,
        asked: Arc<Mutex<Vec<(String, u16)>>>,
    }

    /// The asked-log handle: every (host, port) the injected resolver was
    /// asked to resolve (aliased to keep clippy's type_complexity at bay).
    type AskedLog = Arc<Mutex<Vec<(String, u16)>>>;

    impl FixedResolver {
        fn new(map: HashMap<String, SocketAddr>) -> (Self, AskedLog) {
            Self::new_shared(Arc::new(Mutex::new(map)))
        }

        /// Same harness as `new`, over a map Arc the test keeps: a mid-flight
        /// target swap (dial_fail's post-failure re-dial resolves the same
        /// shared map) is one lock away.
        fn new_shared(map: Arc<Mutex<HashMap<String, SocketAddr>>>) -> (Self, AskedLog) {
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
            match self.map.lock().unwrap().get(&format!("{host}:{port}")) {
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

    /// Bounded wait-for-ready poll (tests/security_policy.rs:117-148 shape):
    /// spins on the L2 accept counter until at least `min` ready dials have
    /// landed, panicking with `name` on a 10 s deadline expiry (≫ REDIAL_INTERVAL
    /// 2000 ms + READY_WAIT 1000 ms — a correct implementation always refills
    /// inside it). Mandatory timing, not cosmetic: flow 1 consumes the capacity-1
    /// pool slot, the redial loop sleeps REDIAL_INTERVAL before re-dialing into
    /// L2, and D-02's bounded wait resets a connect arriving in that gap after
    /// READY_WAIT (1000 ms < 2000 ms) — an immediate second connect would be
    /// reset even on a CORRECT implementation.
    async fn wait_for_ready_count(ready_count: &AtomicUsize, min: usize, name: &str) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while ready_count.load(Ordering::SeqCst) < min {
            assert!(
                tokio::time::Instant::now() < deadline,
                "{name}: wait-for-ready deadline expired (10 s) — the D-05 redial never repopulated the ready pool, so the next flow cannot be tested"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// TRSP-03 / D-04 / criterion 5: when the remote's target dial is refused,
    /// the client observes ErrorKind::ConnectionReset — the D-04 semantic chain
    /// (remote resets the ready half → the local pump's error path resets the
    /// client half), observably NOT a graceful close — and the listener
    /// immediately keeps serving the next flow. Flow 1's reset read and flow 2's
    /// byte-identity read are plain D-07 reads: flow 2 directly follows the
    /// satisfied wait-for-ready poll.
    #[tokio::test]
    async fn dial_fail_resets_client_keeps_listener() {
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);

        // Deterministic refusal: an ephemeral port reserved and released, so the
        // remote's target dial fails with ConnectionRefused on every OS.
        let (refuse, refused_addr) = bind().await;
        drop(refuse);

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

        let ready_count = Arc::new(AtomicUsize::new(0));
        let l2_count = ready_count.clone();
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
            l2_count.fetch_add(1, Ordering::SeqCst);
            AcceptKind::Ready
        }));

        let serve_handle = tokio::spawn(serve(
            client_rx,
            ready_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        // The redial loop owns the SAME shared resolver map as the test, so the
        // target mapping can be swapped between flow 1 (refused port) and flow 2
        // (live echo endpoint).
        let mut fixture_map = HashMap::new();
        fixture_map.insert(TARGET.to_string(), refused_addr);
        let shared_map = Arc::new(Mutex::new(fixture_map));
        let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let map_for_remote = Arc::clone(&shared_map);
        let redial_handle = tokio::spawn(async move {
            let (resolver, _asked) = FixedResolver::new_shared(map_for_remote);
            redial_loop(remote_connect, None, &resolver).await;
        });

        wait_for_ready_count(&ready_count, 1, "dial_fail_resets_client_keeps_listener").await;

        // Flow 1: the target dial is refused → the client read must be a real
        // ConnectionReset (D-04), never Ok(0) — reset is observably NOT a
        // graceful close, and no bytes may flow.
        let mut client1 = TcpStream::connect(l1_addr)
            .await
            .expect("flow 1 client connects to L1");
        let mut buf = [0u8; 128];
        match client1.read(&mut buf).await {
            Ok(0) => panic!(
                "dial_fail_resets_client_keeps_listener: flow 1 ended gracefully (Ok(0)) — a refused target dial must surface as a Reset, never a graceful close"
            ),
            Ok(n) => panic!(
                "dial_fail_resets_client_keeps_listener: flow 1 received {n} bytes — nothing may flow when the target dial failed"
            ),
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Err(e) => panic!(
                "dial_fail_resets_client_keeps_listener: flow 1 must observe ErrorKind::ConnectionReset (D-04 chain), got {e:?}"
            ),
        }

        // Swap the resolver to the live echo endpoint, then poll a bounded
        // deadline for the post-failure ready connection (the remote re-dials on
        // the D-05 REDIAL_INTERVAL after the failed attempt).
        shared_map
            .lock()
            .unwrap()
            .insert(TARGET.to_string(), echo_addr);
        wait_for_ready_count(&ready_count, 2, "dial_fail_resets_client_keeps_listener").await;

        // The serve task is still running: the listener keeps serving after a
        // flow failure, never exited.
        assert!(
            !serve_handle.is_finished(),
            "dial_fail_resets_client_keeps_listener: the serve task exited after flow 1 failed — the listener must outlive flow failures"
        );

        // Flow 2: byte-identical round-trip — the listener kept serving.
        let mut client2 = TcpStream::connect(l1_addr)
            .await
            .expect("flow 2 client connects to L1");
        client2
            .write_all(PAYLOAD)
            .await
            .expect("flow 2 client sends the payload");
        let mut got = vec![0u8; PAYLOAD.len()];
        client2
            .read_exact(&mut got)
            .await
            .expect("flow 2 client reads its echo back");
        assert_eq!(
            got, PAYLOAD,
            "dial_fail_resets_client_keeps_listener: flow 2 must round-trip byte-identically — the listener kept serving"
        );

        for handle in [feed_l1, feed_l2, serve_handle, redial_handle, echo_handle] {
            handle.abort();
        }
    }

    /// D-02: with the ready pool empty (no L2 ready feeder and no redial loop),
    /// a client accept is reset within READY_WAIT + a fixed 3 s slack instead of
    /// hanging, and the serve loop survives — then a late-started L2 + redial
    /// serves a healthy second flow (the listener is alive through the miss
    /// path, T6 groundwork). The client-side read rides a
    /// tokio::time::timeout(8 s) cap OUTSIDE the D-07 assertion: the inner
    /// resolved read is still asserted as Err(ErrorKind::ConnectionReset) within
    /// READY_WAIT + 3 s slack (Instant deadline, security_policy.rs:117-148
    /// shape); the wrapper only terminates a broken run — it never accepts a
    /// non-reset outcome, and a correct D-02 chain always resolves the inner
    /// read so the wrapper never fires (8 s = 4 s margin above the 1 s
    /// READY_WAIT + 3 s slack ceiling).
    #[tokio::test]
    async fn bounded_wait_reset() {
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

        // NO L2 ready feeder and NO redial_loop yet: the ready pool stays empty,
        // and the client must traverse the production Client branch to reach the
        // miss path at all.
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));

        let serve_handle = tokio::spawn(serve(
            client_rx,
            ready_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        // The D-02 bounded-wait miss: the client connects, serve waits
        // READY_WAIT (1000 ms) for a ready connection that will never come,
        // then resets the accept.
        let mut client1 = TcpStream::connect(l1_addr)
            .await
            .expect("miss-path client connects to L1");
        let read_start = tokio::time::Instant::now();
        let mut buf = [0u8; 128];
        let capped = tokio::time::timeout(Duration::from_secs(8), client1.read(&mut buf)).await;
        match capped {
            Ok(read) => {
                match read {
                    Ok(0) => panic!(
                        "bounded_wait_reset: the miss-path client was closed gracefully (Ok(0)) — the D-02 miss must reset the accept, never close it"
                    ),
                    Ok(n) => panic!(
                        "bounded_wait_reset: the miss-path client received {n} unexpected bytes"
                    ),
                    Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                    Err(e) => panic!(
                        "bounded_wait_reset: the miss-path client must observe ErrorKind::ConnectionReset (D-02 reset), got {e:?}"
                    ),
                }
                let slack = Duration::from_millis(1_000) + Duration::from_secs(3);
                assert!(
                    read_start.elapsed() <= slack,
                    "bounded_wait_reset: the reset arrived after {:?}, beyond READY_WAIT (1 s) + 3 s slack — the D-02 bounded wait is not bounded",
                    read_start.elapsed()
                );
            }
            Err(_) => panic!(
                "bounded_wait_reset: the client read never resolved within 8 s — the D-02 reset chain is broken"
            ),
        }

        // The serve loop is still polling afterwards (the listener is decoupled
        // from flow lifetime, T6 groundwork).
        assert!(
            !serve_handle.is_finished(),
            "bounded_wait_reset: the serve task exited on the D-02 miss path — the loop must survive the reset"
        );

        // A healthy second flow still round-trips: start the L2 feeder + redial
        // loop late and prove the listener serves them.
        let ready_count = Arc::new(AtomicUsize::new(0));
        let l2_count = ready_count.clone();
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
            l2_count.fetch_add(1, Ordering::SeqCst);
            AcceptKind::Ready
        }));

        let mut fixture_map = HashMap::new();
        fixture_map.insert(TARGET.to_string(), echo_addr);
        let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let redial_handle = tokio::spawn(async move {
            let (resolver, _asked) = FixedResolver::new(fixture_map);
            redial_loop(remote_connect, None, &resolver).await;
        });

        wait_for_ready_count(&ready_count, 1, "bounded_wait_reset").await;

        let mut client2 = TcpStream::connect(l1_addr)
            .await
            .expect("second-flow client connects to L1");
        client2
            .write_all(PAYLOAD)
            .await
            .expect("second-flow client sends the payload");
        let mut got = vec![0u8; PAYLOAD.len()];
        client2
            .read_exact(&mut got)
            .await
            .expect("second-flow client reads its echo back");
        assert_eq!(
            got, PAYLOAD,
            "bounded_wait_reset: the second flow must round-trip byte-identically — the listener survived the miss path"
        );

        for handle in [feed_l1, feed_l2, serve_handle, redial_handle, echo_handle] {
            handle.abort();
        }
    }

    /// D-01/D-05: after one flow ends (the client closes — flow end = connection
    /// end) the remote re-dials on the fixed REDIAL_INTERVAL and the next client
    /// flow is served immediately — readiness is restored automatically without
    /// ever touching the listener.
    #[tokio::test]
    async fn redial_keeps_ready() {
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

        let ready_count = Arc::new(AtomicUsize::new(0));
        let l2_count = ready_count.clone();
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
            l2_count.fetch_add(1, Ordering::SeqCst);
            AcceptKind::Ready
        }));

        let serve_handle = tokio::spawn(serve(
            client_rx,
            ready_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        let mut fixture_map = HashMap::new();
        fixture_map.insert(TARGET.to_string(), echo_addr);
        let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let redial_handle = tokio::spawn(async move {
            let (resolver, _asked) = FixedResolver::new(fixture_map);
            redial_loop(remote_connect, None, &resolver).await;
        });

        wait_for_ready_count(&ready_count, 1, "redial_keeps_ready").await;

        // Flow 1: byte-identical round-trip, then the client closes — flow end =
        // connection end.
        let mut client1 = TcpStream::connect(l1_addr)
            .await
            .expect("flow 1 client connects to L1");
        client1
            .write_all(PAYLOAD)
            .await
            .expect("flow 1 client sends the payload");
        let mut got = vec![0u8; PAYLOAD.len()];
        client1
            .read_exact(&mut got)
            .await
            .expect("flow 1 client reads its echo back");
        assert_eq!(
            got, PAYLOAD,
            "redial_keeps_ready: flow 1 must round-trip byte-identically"
        );
        drop(client1); // the client close ends the flow; the ready slot is consumed

        // Poll a bounded deadline for the NEXT ready connection: the remote
        // re-dials on the fixed REDIAL_INTERVAL after the completed flow (D-05).
        wait_for_ready_count(&ready_count, 2, "redial_keeps_ready").await;
        assert!(
            !serve_handle.is_finished(),
            "redial_keeps_ready: the serve task must never exit — readiness is restored by the re-dial, never by touching the listener"
        );

        // Flow 2: served immediately — the automatic re-dial kept the pool
        // ready.
        let mut client2 = TcpStream::connect(l1_addr)
            .await
            .expect("flow 2 client connects to L1");
        client2
            .write_all(PAYLOAD)
            .await
            .expect("flow 2 client sends the payload");
        let mut got2 = vec![0u8; PAYLOAD.len()];
        client2
            .read_exact(&mut got2)
            .await
            .expect("flow 2 client reads its echo back");
        assert_eq!(
            got2, PAYLOAD,
            "redial_keeps_ready: flow 2 must be served immediately by the re-dialed ready connection"
        );

        for handle in [feed_l1, feed_l2, serve_handle, redial_handle, echo_handle] {
            handle.abort();
        }
    }

    /// TRSP-05 dual-hosts target: the RFC 2606 reserved `.invalid` TLD —
    /// unresolvable on all three OSes, zero system-hosts editing (Pitfall 2's
    /// correction: never 127.0.0.2, whose macOS EADDRNOTAVAIL is empirical).
    const INVALID_TARGET: &str = "corp-db.invalid:5432";
    const INVALID_HOST: &str = "corp-db.invalid";
    const INVALID_PORT: u16 = 5432;

    /// TRSP-05 / D-09 / Pitfall 2: the target string crosses the hello VERBATIM
    /// and is resolved and dialed ONLY on the remote side. The injected
    /// recording resolver maps exactly ("corp-db.invalid", 5432) →
    /// 127.0.0.1:<echo-port> (an address that exists only in the remote's
    /// world), bytes flow to it, and the local world provably cannot resolve
    /// the name (async lookup_host must fail — a local dial would die
    /// instantly). Resolution/dialing is remote-only by proof, not by comment.
    #[tokio::test]
    async fn remote_only_resolution() {
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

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
            TargetAddr::parse_str(INVALID_TARGET).expect("fixture target parses"),
        ));

        // The recording resolver is built in the test scope so the asked-vector
        // stays assertable while the redial loop holds a clone of the same
        // handle (FixedResolver is Clone).
        let mut fixture_map = HashMap::new();
        fixture_map.insert(INVALID_TARGET.to_string(), echo_addr);
        let (resolver, asked) = FixedResolver::new(fixture_map);
        let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let redial_handle = tokio::spawn(async move {
            redial_loop(remote_connect, None, &resolver).await;
        });

        // Wait for the first ready dial, then one byte-identical round-trip.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while !ready_landed.load(Ordering::SeqCst) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "remote_only_resolution: remote ready dial never landed on L2 within 10 s"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        let mut client = TcpStream::connect(l1_addr)
            .await
            .expect("client connects to L1");
        client
            .write_all(PAYLOAD)
            .await
            .expect("client sends the payload");
        let mut got = vec![0u8; PAYLOAD.len()];
        client
            .read_exact(&mut got)
            .await
            .expect("client reads its echo back");
        assert_eq!(
            got, PAYLOAD,
            "remote_only_resolution: bytes must flow to the address only remote-side knowledge could reach"
        );

        // (a) the hello carried the target string VERBATIM: the resolver's
        // recorded request is exactly ("corp-db.invalid", 5432) — one flow, one
        // resolution, zero rewrites.
        let recorded = asked.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![(INVALID_HOST.to_string(), INVALID_PORT)],
            "remote_only_resolution: the hello must carry the target VERBATIM across the boundary"
        );

        // (c) the local world cannot resolve the name: tokio-style async
        // resolution (lookup_host) must fail — a local dial would die instantly,
        // which is precisely what "resolution happens remotely only" means.
        // Resolution runs on the runtime's blocking pool, so the current-thread
        // worker is never stalled by a slow getaddrinfo (IN-02), and the 5 s cap
        // turns a degraded-resolver hang into the same "unresolvable" pass.
        if let Ok(Ok(addrs)) = tokio::time::timeout(
            Duration::from_secs(5),
            tokio::net::lookup_host((INVALID_HOST, INVALID_PORT)),
        )
        .await
        {
            let resolved: Vec<SocketAddr> = addrs.collect();
            panic!(
                "remote_only_resolution: the local world resolved {INVALID_HOST} to {resolved:?} — a local dial would succeed, so remote-only resolution is unproven"
            );
        }

        for handle in [feed_l1, feed_l2, serve_handle, redial_handle, echo_handle] {
            handle.abort();
        }
    }

    /// One dial_timeout_applies leg: L1 production-classify feeder + serve, L2
    /// always-Ready feeder, wait-for-ready, and the redial loop with the given
    /// dial_timeout and target mapping, then one client whose read must observe
    /// ErrorKind::ConnectionReset (the D-04 chain — the failure surfaces at the
    /// CLIENT socket). `enforce_ceiling` arms the Some(1 s) leg's two caps: the
    /// 8 s tokio::time::timeout OUTSIDE the D-07 assertion (a broken chain
    /// panics at 8 s instead of hanging the suite) plus the 5 s client-side
    /// Instant ceiling; the None leg's plain-connect path runs unwrapped (no
    /// wrap, no panic — an instantly-refused port surfaces the same reset shape
    /// promptly).
    async fn run_dial_timeout_leg(
        dial_timeout: Option<Duration>,
        target_sock: SocketAddr,
        enforce_ceiling: bool,
    ) {
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

        let ready_count = Arc::new(AtomicUsize::new(0));
        let l2_count = ready_count.clone();
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
            l2_count.fetch_add(1, Ordering::SeqCst);
            AcceptKind::Ready
        }));

        let serve_handle = tokio::spawn(serve(
            client_rx,
            ready_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        let mut fixture_map = HashMap::new();
        fixture_map.insert(TARGET.to_string(), target_sock);
        let remote_connect = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let redial_handle = tokio::spawn(async move {
            let (resolver, _asked) = FixedResolver::new(fixture_map);
            redial_loop(remote_connect, dial_timeout, &resolver).await;
        });

        wait_for_ready_count(&ready_count, 1, "dial_timeout_applies").await;

        let mut client = TcpStream::connect(l1_addr)
            .await
            .expect("client connects to L1");
        let read_start = tokio::time::Instant::now();
        let mut buf = [0u8; 128];
        if enforce_ceiling {
            // The 8 s Nyquist cap OUTSIDE the D-07 assertion: a correct chain
            // always resolves the inner read (1 s timeout + RST propagation),
            // so the wrapper never fires; Elapsed panics — a broken D-04/D-02
            // chain fails at 8 s instead of hanging until the CI job timeout.
            let capped = tokio::time::timeout(Duration::from_secs(8), client.read(&mut buf)).await;
            match capped {
                Ok(read) => {
                    match read {
                        Ok(0) => panic!(
                            "dial_timeout_applies: client was closed gracefully (Ok(0)) — the timed-out dial must surface as a Reset (D-04)"
                        ),
                        Ok(n) => {
                            panic!("dial_timeout_applies: client received {n} unexpected bytes")
                        }
                        Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                        Err(e) => panic!(
                            "dial_timeout_applies: client must observe ErrorKind::ConnectionReset (D-04 chain), got {e:?}"
                        ),
                    }
                    assert!(
                        read_start.elapsed() <= Duration::from_secs(5),
                        "dial_timeout_applies: the reset arrived after {:?}, beyond the fixed 5 s client-side ceiling — the 1 s timeout failed to bound the dial",
                        read_start.elapsed()
                    );
                }
                Err(_) => panic!(
                    "dial_timeout_applies: the client read never resolved within 8 s — the D-04 reset chain never completed (the Elapsed path fails the fixture fast instead of hanging)"
                ),
            }
        } else {
            // None leg: plain-connect path, no wrap, no panic — the instantly-
            // refused port surfaces the same ConnectionReset shape promptly
            // through the D-04 chain.
            match client.read(&mut buf).await {
                Ok(0) => panic!(
                    "dial_timeout_applies: None leg — client was closed gracefully (Ok(0)); the refused target dial must surface as a Reset"
                ),
                Ok(n) => {
                    panic!("dial_timeout_applies: None leg — client received {n} unexpected bytes")
                }
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                Err(e) => panic!(
                    "dial_timeout_applies: None leg — client must observe ErrorKind::ConnectionReset (D-04 chain), got {e:?}"
                ),
            }
        }

        // redial_loop never returns: abort it explicitly so every passing path
        // completes (on the Elapsed-panic path the #[tokio::test] runtime
        // teardown drops the spawned task, so the suite still terminates —
        // failing fast, never hanging).
        for handle in [feed_l1, feed_l2, serve_handle, redial_handle] {
            handle.abort();
        }
    }

    /// D-03 behavioral half, bounded with a named observable: with the redial
    /// loop spawned at dial_timeout = Some(1 s) and a TEST-NET non-routable
    /// target (192.0.2.1:45678, RFC 5737 — never bound, never reachable), the
    /// LOCAL client's read observes Err(ErrorKind::ConnectionReset) within a
    /// fixed 5 s ceiling — the D-04 chain completing (the 1 s timeout kills the
    /// dial, the remote resets the ready half, the local pump's error path
    /// resets the client half), measured client-side with an Instant deadline
    /// and wrapped caps as prescribed — and the None leg completes with the same
    /// reset shape against an instantly-refused port (plain-connect path, no
    /// wrap, no panic; the 0⇒None/n⇒Some mapping itself is locked at unit level
    /// by 02-02's dial_timeout_binding).
    #[tokio::test]
    async fn dial_timeout_applies() {
        // Some(1 s) leg: TEST-NET non-routable — the connect attempt is always
        // cancelled at 1 s by the shipped timeout wrapper.
        let test_net = SocketAddr::from((Ipv4Addr::new(192, 0, 2, 1), 45678));
        run_dial_timeout_leg(Some(Duration::from_secs(1)), test_net, true).await;

        // None leg: an instantly-refused reserved-then-dropped port (task 1's
        // deterministic refusal, never a blackhole) — the plain-connect branch
        // executes end-to-end without the timeout wrapper.
        let (refuse, refused_addr) = bind().await;
        drop(refuse);
        run_dial_timeout_leg(None, refused_addr, false).await;
    }
}
