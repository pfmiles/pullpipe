//! MUX-01/MUX-02/MUX-03 fixture suite (mux_m1), built on the 03-01 session
//! seams: every happy path rides the PRODUCTION entry points — the session-pair
//! factory drives `session::accept_ready` (Mode::Server, the local role) and
//! `session::establish` (Mode::Client, the remote role) over real 127.0.0.1
//! socket pairs with injectable `SessionConfig` timings and a caller-supplied
//! `yamux::Config` override; the per-stream pipeline re-encodes the production
//! remote shape (data hello -> injected resolver -> dial -> pump). The
//! rejection legs drive a raw yamux client ONLY to inject wire bytes the
//! production code can never emit — never a duplicated mux. Windows-safe by
//! construction (Pitfall 6): ephemeral 127.0.0.1 binds, deadline-guarded
//! waits, no shell assumptions, no cfg branches, abort-based cleanup.

use std::collections::HashMap;
use std::io::{self, Write as _};
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use futures::future::poll_fn;
use socket2::SockRef;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_util::compat::{FuturesAsyncReadCompatExt, TokioAsyncReadCompatExt};
use yamux::{Connection, Mode};

use pullpipe::cli::TargetAddr;
use pullpipe::hello::{
    CONTROL_HELLO_VERSION, HelloRole, ROLE_LOCAL, read_data_hello, write_control_hello,
    write_data_hello,
};
use pullpipe::local::{AcceptKind, feeder, serve, session_acceptor};
use pullpipe::pump::{CloseReason, configure_tcp, pump};
use pullpipe::remote::TargetResolver;
use pullpipe::session::{self, SessionConfig, SessionHandle, SessionStream};

mod mux_m1 {
    use super::*;

    /// The target that crosses the data hello verbatim and resolves only in the
    /// fixture remote's world through the injected resolver (direct_m0 donor).
    const TARGET: &str = "db.internal:5432";
    const TARGET_HOST: &str = "db.internal";
    const TARGET_PORT: u16 = 5432;

    /// Distinctive prefix/suffix payload: byte-identity asserts direction and
    /// content fidelity (non-palindromic, markers at both ends).
    const PAYLOAD: &[u8] =
        b"PULLPIPE-MUX-ECHO-PREFIX|0123456789abcdef0123456789|PULLPIPE-MUX-ECHO-SUFFIX";

    /// Ephemeral 127.0.0.1 bind; the listener stays owned for the whole test, so
    /// no reserve-then-drop TOCTOU exists (security_policy.rs:80-85 shape).
    async fn bind() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral 127.0.0.1 bind must succeed");
        let addr = listener
            .local_addr()
            .expect("bound listener has a local addr");
        (listener, addr)
    }

    /// Injected TargetResolver (D-09 seam, direct_m0 donor shape): fixed
    /// "host:port" -> SocketAddr map plus an asked-log for the resolve-count
    /// assertions this plan's fixtures make.
    #[derive(Clone)]
    struct FixedResolver {
        map: Arc<Mutex<HashMap<String, SocketAddr>>>,
        asked: Arc<Mutex<Vec<(String, u16)>>>,
    }

    type AskedLog = Arc<Mutex<Vec<(String, u16)>>>;

    impl FixedResolver {
        fn new(map: HashMap<String, SocketAddr>) -> (Self, AskedLog) {
            let asked = Arc::new(Mutex::new(Vec::new()));
            (
                Self {
                    map: Arc::new(Mutex::new(map)),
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

    /// One-shot echo worker (direct_m0 donor): accepts connections and copies
    /// read bytes straight back until the peer closes. Everything lives in one
    /// task, so a single abort on cleanup cannot leave strays.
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

    /// The shared session-pair factory: one ephemeral listener, one physical
    /// dial, the production `accept_ready` on the accepted socket (Mode::Server
    /// — the local role that OPENS data streams, D-08) and the production
    /// `establish` on the dialed socket (Mode::Client — the remote role that
    /// receives them), both under the caller's yamux Config override and
    /// injectable timings. Returns both handles plus the abort list every
    /// fixture background task registers into.
    struct Pair {
        local: Arc<SessionHandle>,
        remote: Arc<SessionHandle>,
        aborts: Vec<tokio::task::JoinHandle<()>>,
    }

    impl Pair {
        fn abort_all(&self) {
            for handle in &self.aborts {
                handle.abort();
            }
        }
    }

    async fn session_pair(cfg: yamux::Config, timings: SessionConfig, name: &str) -> Pair {
        let (listener, addr) = bind().await;
        let dialed = TcpStream::connect(addr)
            .await
            .expect("session pair physical dial must connect");
        let (accepted, _peer) = listener
            .accept()
            .await
            .expect("session pair physical accept must land");
        drop(listener);
        let handshake = async {
            tokio::join!(
                session::accept_ready(accepted, cfg.clone(), timings),
                session::establish(dialed, cfg, timings),
            )
        };
        let (local, remote) = tokio::time::timeout(Duration::from_secs(10), handshake)
            .await
            .unwrap_or_else(|_| {
                panic!("{name}: the bidirectional control hello must complete within 10 s")
            });
        let local =
            Arc::new(local.unwrap_or_else(|e| panic!("{name}: accept_ready must complete: {e}")));
        let remote =
            Arc::new(remote.unwrap_or_else(|e| panic!("{name}: establish must complete: {e}")));
        Pair {
            local,
            remote,
            aborts: Vec::new(),
        }
    }

    /// Fixture remote per-stream pipeline (the production remote.rs shape
    /// re-encoded at the fixture level, RESEARCH Validation Architecture):
    /// inbound stream -> validated data hello -> resolver seam -> bounded
    /// dial -> spawned pump with the IN-04 close lines. Task-per-stream
    /// (MUX-03): every flow forwards concurrently; a per-stream failure kills
    /// only that stream.
    async fn serve_data_streams(remote: Arc<SessionHandle>, resolver: FixedResolver) {
        while let Some(stream) = remote.next_inbound_stream().await {
            let stream = remote.wrap_inbound_stream(stream);
            let resolver = resolver.clone();
            tokio::spawn(run_flow(stream, resolver));
        }
    }

    async fn run_flow(mut stream: SessionStream, resolver: FixedResolver) {
        let target_str = match read_data_hello(&mut stream).await {
            Ok(Some(target)) => target,
            // Every rejection drops the stream without poll_close -> yamux RST
            // -> the local pump resets that client (the D-04 chain); the
            // session survives (MUX-03 fail-fast).
            Ok(None) | Err(_) => return,
        };
        let target = match TargetAddr::parse_str(&target_str) {
            Ok(t) => t,
            Err(_) => return,
        };
        let addrs = match resolver.resolve(&target.host, target.port).await {
            Ok(addrs) => addrs,
            Err(_) => return,
        };
        let target_sock = match TcpStream::connect(addrs.as_slice()).await {
            Ok(sock) => sock,
            Err(_) => return,
        };
        if configure_tcp(&target_sock).is_err() {
            return;
        }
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
    }

    /// One data flow through the whole pipeline: open a stream on the local
    /// handle, write the data hello, write the payload, read the echo back.
    /// The fixture remote serves the stream concurrently via the production
    /// seam shape above (the resolver map carries the echo target address).
    async fn data_flow(
        local: &SessionHandle,
        remote: Arc<SessionHandle>,
        resolver: FixedResolver,
        payload: &[u8],
    ) -> Vec<u8> {
        let server = tokio::spawn(serve_data_streams(remote, resolver));
        let echoed = tokio::time::timeout(Duration::from_secs(15), async {
            let mut stream = local.open_stream().await?;
            write_data_hello(&mut stream, TARGET).await?;
            stream.write_all(payload).await?;
            let mut got = vec![0u8; payload.len()];
            stream.read_exact(&mut got).await?;
            Ok::<Vec<u8>, io::Error>(got)
        })
        .await
        .expect("data flow must complete within 15 s")
        .expect("data flow io must not fail");
        server.abort();
        echoed
    }

    /// Process-wide tracing capture (INFO fan-out): the rejection legs assert
    /// WHICH production line the teardown surfaced — the drive task's yamux
    /// error line vs the control-hello mismatch line. One subscriber per
    /// process; concurrent fixtures only append, never read each other out.
    fn log_capture() -> Arc<Mutex<Vec<u8>>> {
        use std::sync::OnceLock;

        #[derive(Clone)]
        struct CaptureWriter(Arc<Mutex<Vec<u8>>>);
        impl io::Write for CaptureWriter {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        static CAPTURE: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
        CAPTURE
            .get_or_init(|| {
                let buf = Arc::new(Mutex::new(Vec::new()));
                let ret = buf.clone();
                let writer = {
                    let buf = buf.clone();
                    move || CaptureWriter(buf.clone())
                };
                let _ = tracing_subscriber::fmt()
                    .with_max_level(tracing::Level::INFO)
                    .with_writer(writer)
                    .try_init();
                ret
            })
            .clone()
    }

    /// Legs (a)/(b) of the strict-first control hello (D-09, T-3-02): the
    /// client writes the given raw 2-byte head on its control stream and then
    /// goes silent. `read_control_hello`'s `read_exact` head check rejects it —
    /// version byte FIRST, then the unknown role byte — `accept_ready` returns
    /// one precise diagnostic, and NO data stream is ever served: the client
    /// observes only the teardown (a closed connection), never an inbound
    /// stream.
    async fn assert_bad_hello_rejected(name: &'static str, hello: [u8; 2]) {
        let cfg = session::yamux_config();
        let cfg2 = cfg.clone();
        let (listener, addr) = bind().await;
        let client_task = tokio::spawn(async move {
            let sock = TcpStream::connect(addr)
                .await
                .expect("rejection client connects");
            let mut conn = Connection::new(sock.compat(), cfg, Mode::Client);
            let control = poll_fn(|cx| conn.poll_new_outbound(cx))
                .await
                .unwrap_or_else(|e| panic!("{name}: control stream open must succeed: {e}"));
            let mut control = control.compat();
            control
                .write_all(&hello)
                .await
                .expect("bad control hello write");
            // Silence + observe ONLY the teardown: the first inbound event
            // after the rejection must be the teardown — never a stream. The
            // deadline guards a hung poll — the fixture must fail fast, never
            // hang.
            let observed = tokio::time::timeout(
                Duration::from_secs(10),
                poll_fn(|cx| Pin::new(&mut conn).poll_next_inbound(cx)),
            )
            .await
            .unwrap_or_else(|_| {
                panic!("{name}: the teardown observation must resolve within 10 s")
            });
            if let Some(Ok(_stream)) = observed {
                panic!(
                    "{name}: the session must never serve a data stream after a bad control hello"
                );
            }
        });
        let accept_task = tokio::spawn(async move {
            let (sock, _peer) = listener.accept().await.expect("rejection accept");
            session::accept_ready(sock, cfg2, SessionConfig::production()).await
        });
        let outcome = tokio::time::timeout(Duration::from_secs(10), accept_task)
            .await
            .unwrap_or_else(|_| panic!("{name}: accept_ready must resolve within 10 s"))
            .expect("rejection accept task must not panic");
        match outcome {
            Ok(_session) => panic!("{name}: accept_ready must reject the bad control hello"),
            Err(e) => {
                assert_eq!(
                    e.kind(),
                    io::ErrorKind::InvalidData,
                    "{name}: the strict 2-byte head check must reject with the precise diagnostic"
                );
                let msg = format!("{e}");
                assert!(
                    msg.contains("control hello rejected"),
                    "{name}: the diagnostic must name the control-hello rejection, got: {msg}"
                );
            }
        }
        tokio::time::timeout(Duration::from_secs(10), client_task)
            .await
            .unwrap_or_else(|_| {
                panic!("{name}: client teardown observation must resolve within 10 s")
            })
            .expect("rejection client task must not panic");
    }

    /// Leg (c) of D-09/A3 — the negative control: a VALID `[1][ROLE_REMOTE]`
    /// head plus a stray third byte. The control head is a fixed 2 bytes with
    /// no length field, so `read_exact(2)` consumes `[1][role]` and the stray
    /// byte does NOT — and must NOT — credit the hello chain: `accept_ready`
    /// completes the handshake, and the teardown comes LATER, from the drive
    /// task's yamux frame path (the byte sits at frame-header position; when
    /// the peer vanishes the decoder surfaces an UnexpectedEof frame error
    /// instead of the clean close it would see without the byte). The
    /// observable is therefore the "yamux connection error" line, never the
    /// control-hello mismatch line — and no data stream is ever served.
    async fn assert_stray_byte_not_credited() {
        let cfg = session::yamux_config();
        let cfg2 = cfg.clone();
        let (listener, addr) = bind().await;
        let client_task = tokio::spawn(async move {
            let sock = TcpStream::connect(addr)
                .await
                .expect("stray-byte client connects");
            // A socket2 duplicate of the same fd: writes interleave AFTER the
            // yamux frames already flushed on the wire — the stray byte lands
            // at the FRAME layer, where only yamux can see it.
            let mut stray = SockRef::from(&sock)
                .try_clone()
                .expect("socket duplicate for the stray byte");
            let mut conn = Connection::new(sock.compat(), cfg, Mode::Client);
            let control = poll_fn(|cx| conn.poll_new_outbound(cx))
                .await
                .expect("stray-byte control stream open");
            let mut control = control.compat();
            write_control_hello(&mut control, HelloRole::Remote)
                .await
                .expect("valid control hello write");
            // Drive the connection a bounded number of polls so the hello
            // frame is flushed BEFORE the stray byte hits the wire.
            for _ in 0..8 {
                poll_fn(|cx| {
                    let _ = Pin::new(&mut conn).poll_next_inbound(cx);
                    Poll::Ready(())
                })
                .await;
            }
            stray.write_all(&[0xFF]).expect("stray third byte write");
            // Silence first: the stray byte parks the peer's frame decoder at
            // header offset 1 (waiting for the rest of a header that never
            // comes), so the accept-side handshake completes deterministically
            // BEFORE the teardown — then vanish. The close at header offset 1
            // surfaces as a frame error, exactly the drive-task path this leg
            // pins down.
            tokio::time::sleep(Duration::from_millis(500)).await;
            drop(conn);
        });
        let accept_task = tokio::spawn(async move {
            let (sock, _peer) = listener.accept().await.expect("stray accept");
            session::accept_ready(sock, cfg2, SessionConfig::production()).await
        });
        let cap = log_capture();
        let before = cap.lock().unwrap().len();
        let handle = tokio::time::timeout(Duration::from_secs(10), accept_task)
            .await
            .unwrap_or_else(|_| panic!("stray-byte leg: accept_ready must resolve within 10 s"))
            .expect("stray accept task must not panic")
            .expect("stray-byte leg: the valid [1][role] head must be ACCEPTED — the stray third byte is invisible to the fixed 2-byte control head (D-09/A3)");
        // The teardown, from the drive task's yamux error path — never the
        // hello mismatch line (accept_ready already returned Ok above).
        tokio::time::timeout(Duration::from_secs(10), handle.wait_death())
            .await
            .unwrap_or_else(|_| panic!("stray-byte leg: the session must tear down within 10 s"));
        assert!(
            !handle.is_alive(),
            "stray-byte leg: the drive task must poison the session after the frame error"
        );
        assert!(
            handle.next_inbound_stream().await.is_none(),
            "stray-byte leg: no data stream may ever be served"
        );
        let new_lines = String::from_utf8_lossy(&cap.lock().unwrap()[before..]).into_owned();
        assert!(
            new_lines.contains("yamux connection error"),
            "stray-byte leg: the observable teardown must be the drive task's yamux error line, never the control-hello mismatch — got: {new_lines}"
        );
        tokio::time::timeout(Duration::from_secs(10), client_task)
            .await
            .unwrap_or_else(|_| panic!("stray-byte leg: client task must resolve within 10 s"))
            .expect("stray client task must not panic");
    }

    /// MUX-01 protocol level (T-3-02/T-3-03 under test): the strict
    /// bidirectional `[1][role]` control hello completes over stream id 1
    /// before any data stream, one data stream round-trips a distinct payload
    /// byte-identically through hello -> resolver -> dial -> pump with exactly
    /// one target resolution, and the three rejection legs prove the strict
    /// first-hello validation: bad version and bad role each tear the session
    /// with NO data stream served, while a stray third byte is not credited to
    /// the hello chain at all (D-09/A3).
    #[tokio::test]
    async fn control_hello_and_data_stream() {
        // Main leg: the production session pair completing IS the wire proof of
        // the bidirectional control hello (establish only returns after reading
        // [1][ROLE_LOCAL], accept_ready only after [1][ROLE_REMOTE]).
        let pair = session_pair(
            session::yamux_config(),
            SessionConfig::production(),
            "control_hello_and_data_stream",
        )
        .await;
        assert!(
            pair.local.is_alive() && pair.remote.is_alive(),
            "control_hello_and_data_stream: the bidirectional [1][role] control hello exchange completes before any data stream"
        );
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);
        let mut map = HashMap::new();
        map.insert(TARGET.to_string(), echo_addr);
        let (resolver, asked) = FixedResolver::new(map);
        let got = data_flow(&pair.local, pair.remote.clone(), resolver, PAYLOAD).await;
        assert_eq!(
            got, PAYLOAD,
            "control_hello_and_data_stream: the data stream must round-trip the payload byte-identically through hello -> resolver -> dial -> pump"
        );
        assert_eq!(
            *asked.lock().unwrap(),
            vec![(TARGET_HOST.to_string(), TARGET_PORT)],
            "control_hello_and_data_stream: the fixed resolver must record exactly one ask for db.internal:5432"
        );
        echo_handle.abort();
        pair.abort_all();
        drop(pair);

        // Rejection leg (a): version byte 2 — the version check runs FIRST.
        assert_bad_hello_rejected("control_hello_and_data_stream(a)", [2, ROLE_LOCAL]).await;
        // Rejection leg (b): role byte 99 — an unpublished role byte.
        assert_bad_hello_rejected(
            "control_hello_and_data_stream(b)",
            [CONTROL_HELLO_VERSION, 99],
        )
        .await;
        // Rejection leg (c): valid head + stray third byte — NOT credited to
        // the hello chain; the teardown is the drive task's frame path.
        assert_stray_byte_not_credited().await;
    }

    /// Deterministic per-index payload: a unique token per flow so the MUX-03
    /// byte-identity assertions are per-client.
    fn concurrent_payload(i: usize) -> Vec<u8> {
        let head = format!("CONCURRENT-{i}|MUX-M1|");
        let mut payload = head.into_bytes();
        payload.extend(std::iter::repeat_n(b'A' + i as u8, 256));
        payload
    }

    /// Deadline-poll helper (direct_m0's wait-for shape, 10 s ceiling).
    async fn wait_until(counter: &AtomicUsize, min: usize, name: &str) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while counter.load(Ordering::SeqCst) < min {
            assert!(
                tokio::time::Instant::now() < deadline,
                "{name}: deadline expired (10 s) — the signal never reached {min}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// MUX-03 under test (T-3-05): four concurrent clients, each on its own
    /// socket through the production feeder/session-acceptor/serve harness,
    /// round-trip DISTINCT payloads byte-identically over exactly ONE physical
    /// session connection and close Graceful; plus the cap-overflow leg — a
    /// cap-3 session (control stream + 2 data streams fill the yamux cap)
    /// through the production serve hit path resets ONLY the third accept
    /// while the two in-flight flows still complete and the session + serve
    /// loop survive (RESEARCH Pitfall 3 closed opener-side).
    #[tokio::test]
    async fn concurrent_accepts() {
        // — main leg: the production-shaped harness with 4 concurrent clients —
        let (l1, l1_addr) = bind().await;
        let (l2, l2_addr) = bind().await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (session_tx, session_rx) = mpsc::channel::<Arc<SessionHandle>>(1);
        // capacity 4: the fixture's own client handoff buffer so four truly
        // concurrent connects are never bounced by the WR-03 overflow arm —
        // the production serve/bounded-wait semantics are untouched.
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(4);

        let dial_landed = Arc::new(AtomicUsize::new(0));
        let l2_count = dial_landed.clone();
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
        let acceptor = tokio::spawn(session_acceptor(ready_rx, session_tx));
        let serve_handle = tokio::spawn(serve(
            client_rx,
            session_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        // The fixture remote: production establish + the per-stream pipeline;
        // fixed-rhythm re-dial when the session dies (the direct_m0 L2 shape).
        let mut fixture_map = HashMap::new();
        fixture_map.insert(TARGET.to_string(), echo_addr);
        let (resolver, asked) = FixedResolver::new(fixture_map);
        let l2_target = TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses");
        let remote_handle = tokio::spawn(async move {
            loop {
                if let Ok(sock) =
                    TcpStream::connect((l2_target.host.as_str(), l2_target.port)).await
                {
                    if configure_tcp(&sock).is_err() {
                        continue;
                    }
                    if let Ok(session) = session::establish(
                        sock,
                        session::yamux_config(),
                        SessionConfig::production(),
                    )
                    .await
                    {
                        serve_data_streams(Arc::new(session), resolver.clone()).await;
                    }
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        });

        // One physical session dial, then all four clients connect, write, and
        // read concurrently — the join! interleaves them for real.
        wait_until(&dial_landed, 1, "concurrent_accepts").await;
        let run_client = |i: usize| {
            let payload = concurrent_payload(i);
            async move {
                let mut client = TcpStream::connect(l1_addr)
                    .await
                    .expect("concurrent client connects to L1");
                client
                    .write_all(&payload)
                    .await
                    .expect("concurrent client sends its payload");
                let mut got = vec![0u8; payload.len()];
                client
                    .read_exact(&mut got)
                    .await
                    .expect("concurrent client reads its echo back");
                // Flow end: the client's own shutdown(WR) propagates FIN through
                // the whole pump chain (T1) and the partner EOF closes the read
                // side — the observable Graceful close.
                client
                    .shutdown()
                    .await
                    .expect("concurrent client shutdown(WR)");
                let mut one = [0u8; 1];
                let n = client
                    .read(&mut one)
                    .await
                    .expect("concurrent client reads past its echo");
                assert_eq!(
                    n, 0,
                    "concurrent_accepts: flow {i} must close Graceful — Ok(0) right after its byte-identical echo, never a reset"
                );
                got
            }
        };
        let (g0, g1, g2, g3) = tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(run_client(0), run_client(1), run_client(2), run_client(3))
        })
        .await
        .expect("all four concurrent flows must complete within 20 s");
        assert_eq!(
            g0,
            concurrent_payload(0),
            "concurrent_accepts: flow 0 must round-trip byte-identically"
        );
        assert_eq!(
            g1,
            concurrent_payload(1),
            "concurrent_accepts: flow 1 must round-trip byte-identically"
        );
        assert_eq!(
            g2,
            concurrent_payload(2),
            "concurrent_accepts: flow 2 must round-trip byte-identically"
        );
        assert_eq!(
            g3,
            concurrent_payload(3),
            "concurrent_accepts: flow 3 must round-trip byte-identically"
        );
        assert_eq!(
            dial_landed.load(Ordering::SeqCst),
            1,
            "concurrent_accepts: exactly ONE physical session connection carries all four flows (MUX-01)"
        );
        assert_eq!(
            asked.lock().unwrap().len(),
            4,
            "concurrent_accepts: one remote-side resolution per flow"
        );
        assert!(
            !serve_handle.is_finished(),
            "concurrent_accepts: the serve loop survives four concurrent flows"
        );

        for handle in [
            feed_l1,
            feed_l2,
            acceptor,
            serve_handle,
            remote_handle,
            echo_handle,
        ] {
            handle.abort();
        }

        // — overflow leg: a cap-3 session pair through the PRODUCTION serve hit
        //   path. yamux counts EVERY open stream against the cap (the control
        //   stream included — connection.rs `streams.len() >= max_num_streams`),
        //   so cap 3 = control + 2 data streams; the 768 KiB connection
        //   receive-window override honors the >= 256 KiB x 3 invariant. The
        //   THIRD accept is reset while the two in-flight flows complete and
        //   the session + serve loop survive (Pitfall 3 closed opener-side;
        //   the plan's "2-stream-cap" factory reads cap-3 once the control
        //   stream's slot is counted).
        let mut cap3 = session::yamux_config();
        cap3.set_max_num_streams(3);
        cap3.set_max_connection_receive_window(Some(768 * 1024));
        // The session-level data cap (2) rides the injectable SessionConfig;
        // the yamux cap (3) keeps exactly one slot for the control stream —
        // the opener-side gate refuses BEFORE poll_new_outbound because yamux
        // converts an outbound overshoot into a connection cleanup.
        let timings3 = SessionConfig {
            max_data_streams: 2,
            ..SessionConfig::production()
        };
        let pair = session_pair(cap3, timings3, "concurrent_accepts overflow").await;
        let (l3, l3_addr) = bind().await;
        let (echo2, echo2_addr) = bind().await;
        let echo2_handle = spawn_echo(echo2);
        let mut map2 = HashMap::new();
        map2.insert(TARGET.to_string(), echo2_addr);
        let (resolver2, asked2) = FixedResolver::new(map2);
        let server2 = tokio::spawn(serve_data_streams(pair.remote.clone(), resolver2));

        let (client_tx3, client_rx3) = mpsc::channel::<(TcpStream, SocketAddr)>(3);
        let (session_tx3, session_rx3) = mpsc::channel::<Arc<SessionHandle>>(3);
        let serve2 = tokio::spawn(serve(
            client_rx3,
            session_rx3,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));

        // Three real client pairs; the sequential seeds keep the bounded
        // channels deterministic (no WR-03 resets, no ordering ambiguity).
        let raw_pair = || async {
            let client = TcpStream::connect(l3_addr)
                .await
                .expect("overflow client connects");
            let (accepted, peer) = l3.accept().await.expect("overflow client accepted");
            (client, accepted, peer)
        };
        let (c1, s1, p1) = raw_pair().await;
        let (c2, s2, p2) = raw_pair().await;
        let (c3, s3, p3) = raw_pair().await;
        for (sock, peer, _idx) in [
            (s1, p1, "overflow client 1"),
            (s2, p2, "overflow client 2"),
            (s3, p3, "overflow client 3"),
        ] {
            let _ = _idx;
            session_tx3
                .send(pair.local.clone())
                .await
                .expect("overflow session seed");
            client_tx3
                .send((sock, peer))
                .await
                .expect("overflow client seed");
        }

        // The two in-flight flows complete byte-identically on the session…
        let roundtrip = |mut client: TcpStream, payload: Vec<u8>| async move {
            client
                .write_all(&payload)
                .await
                .expect("overflow flow client writes");
            let mut got = vec![0u8; payload.len()];
            client
                .read_exact(&mut got)
                .await
                .expect("overflow flow client reads its echo");
            got
        };
        let pa = concurrent_payload(4);
        let pb = concurrent_payload(5);
        let (ra, rb) = tokio::time::timeout(Duration::from_secs(15), async {
            tokio::join!(roundtrip(c1, pa.clone()), roundtrip(c2, pb.clone()))
        })
        .await
        .expect("the two in-flight overflow flows must complete within 15 s");
        assert_eq!(
            ra, pa,
            "concurrent_accepts overflow: in-flight flow A completes byte-identically"
        );
        assert_eq!(
            rb, pb,
            "concurrent_accepts overflow: in-flight flow B completes byte-identically"
        );

        // …while the THIRD accept reads a real reset (the WR-06 read shape):
        // nothing may flow, and graceful Ok(0) would re-open the D-02 failure.
        let mut c3 = c3;
        let mut buf = [0u8; 128];
        match tokio::time::timeout(Duration::from_secs(8), c3.read(&mut buf)).await {
            Ok(Ok(0)) => panic!(
                "concurrent_accepts overflow: the third accept ended gracefully (Ok(0)) — the cap overflow must RESET the excess accept, never close it"
            ),
            Ok(Ok(n)) => panic!(
                "concurrent_accepts overflow: the third accept received {n} unexpected bytes — nothing may flow"
            ),
            Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Ok(Err(e)) => panic!(
                "concurrent_accepts overflow: the third accept must observe ErrorKind::ConnectionReset, got {e:?}"
            ),
            Err(_) => panic!(
                "concurrent_accepts overflow: the third accept read never resolved within 8 s — the cap gate never fired"
            ),
        }

        // The session and the production serve loop both survive the flood.
        assert!(
            pair.local.is_alive() && pair.remote.is_alive(),
            "concurrent_accepts overflow: the session drive tasks must survive the overflow"
        );
        assert!(
            !serve2.is_finished(),
            "concurrent_accepts overflow: the serve loop must survive the overflow"
        );
        assert_eq!(
            asked2.lock().unwrap().len(),
            2,
            "concurrent_accepts overflow: the two surviving flows resolve once each — the third accept never reached the remote"
        );

        for handle in [server2, serve2, echo2_handle] {
            handle.abort();
        }
        pair.abort_all();
    }
}
