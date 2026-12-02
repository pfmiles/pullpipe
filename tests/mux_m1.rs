//! MUX-01..04/WR-06 fixture suite (mux_m1), built on the 03-01 session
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
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use futures::future::poll_fn;
use socket2::SockRef;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{FuturesAsyncReadCompatExt, TokioAsyncReadCompatExt};
use yamux::{Connection, Mode};

use pullpipe::cli::TargetAddr;
use pullpipe::hello::{
    CONTROL_HELLO_VERSION, HelloRole, ROLE_LOCAL, read_control_hello, read_data_hello,
    write_control_hello, write_data_hello,
};
use pullpipe::local::{AcceptKind, READY_WAIT, feeder, serve, session_acceptor};
use pullpipe::pump::{CloseReason, configure_tcp, pump};
use pullpipe::remote::TargetResolver;
use pullpipe::session::{self, HEARTBEAT_INTERVAL, SessionConfig, SessionHandle, SessionStream};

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

    /// CRYP-04 provisioning for the production-glue fixture: one unique 32-byte
    /// temp keyfile read through the production `read_direct_psk` — both roles
    /// of `concurrent_accepts` derive the SAME PSK from the ONE file.
    fn temp_psk() -> zeroize::Zeroizing<[u8; 32]> {
        static KEY_SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = KEY_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("pullpipe-mux-fixture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp key dir must exist");
        let path = dir.join(format!("pullpipe-mux-{}.key", seq));
        let mut bytes = [0u8; 32];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = (i as u8)
                .wrapping_mul(37)
                .wrapping_add(seq as u8)
                .wrapping_add(1);
        }
        std::fs::write(&path, bytes).expect("temp keyfile write must succeed");
        pullpipe::crypto::read_direct_psk(&path).expect("temp keyfile must hold 32 bytes")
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
        let accepted_peer = accepted.peer_addr().ok();
        let dialed_peer = dialed.peer_addr().ok();
        let handshake = async {
            tokio::join!(
                session::accept_ready(accepted, accepted_peer, cfg.clone(), timings),
                session::establish(dialed, dialed_peer, cfg, timings),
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
                // The stray-byte leg's assertion reads this buffer: if another
                // test installs a process-wide subscriber first, `try_init`
                // fails and the capture stays empty FOREVER — the rejection
                // leg would then fail with no observable log lines. That must
                // be loud, never silent (the TEMP-DEBUG regression this
                // guards).
                tracing_subscriber::fmt()
                    .with_max_level(tracing::Level::INFO)
                    .with_writer(writer)
                    .try_init()
                    .unwrap_or_else(|e| {
                        panic!(
                            "mux_m1::log_capture: another tracing subscriber already holds the process-wide slot ({e}) — remove competing init calls so the rejection legs can observe production log lines"
                        )
                    });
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
            let peer = sock.peer_addr().ok();
            session::accept_ready(sock, peer, cfg2, SessionConfig::production()).await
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
            // Deterministic handshake-completion observation (IN-03): drive
            // the connection by hand while polling the control stream — the
            // blind fixed 500 ms sleep this replaces chased the same signal
            // and raced a slow/loaded machine, where the accept side could
            // still be mid-handshake when the client vanished and the leg
            // panicked on a machine irregularity instead of the code defect
            // it pins. The reply's arrival is the exact proof the handshake
            // COMPLETED.
            let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
            let reply = loop {
                if let Ok(Ok(hello)) = tokio::time::timeout(
                    Duration::from_millis(10),
                    read_control_hello(&mut control),
                )
                .await
                {
                    break hello;
                }
                poll_fn(|cx| {
                    let _ = Pin::new(&mut conn).poll_next_inbound(cx);
                    Poll::Ready(())
                })
                .await;
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "stray-byte leg: the accept-side handshake reply must land within 10 s"
                );
            };
            assert_eq!(
                reply,
                Some(HelloRole::Local),
                "stray-byte leg: the accept side must reply [1][ROLE_LOCAL] first — the stray byte may only follow a COMPLETED handshake"
            );
            // The accept side has provably finished its handshake and the
            // client -> server byte stream sits at a frame boundary: inject
            // the stray byte so it parks the peer's frame decoder at header
            // offset 1 (waiting for the rest of a header that never comes),
            // then vanish. The close at header offset 1 surfaces as an
            // UnexpectedEof frame error, exactly the drive-task path this leg
            // pins down.
            stray.write_all(&[0xFF]).expect("stray third byte write");
            drop(conn);
        });
        let accept_task = tokio::spawn(async move {
            let (sock, _peer) = listener.accept().await.expect("stray accept");
            let peer = sock.peer_addr().ok();
            session::accept_ready(sock, peer, cfg2, SessionConfig::production()).await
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
        // CRYP-04: the production session-acceptor glue opens every ready dial
        // with the Noise INITIATOR (encrypted by default) — one temp keyfile
        // supplies both roles' PSK; the remote counterpart below answers as the
        // RESPONDER (D-04-04 role rule). Everything downstream — the MUX-03
        // concurrency assertions — is byte-identical.
        let psk = temp_psk();
        let psk_remote = psk.clone();
        let acceptor = tokio::spawn(session_acceptor(ready_rx, session_tx, psk));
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
                    let peer = sock.peer_addr().ok();
                    // The responder half of the encrypted envelope (role rule:
                    // local speaks first in both modes).
                    match pullpipe::crypto::handshake_xxpsk0(sock, &psk_remote, false).await {
                        Ok(wrapped) => {
                            if let Ok(session) = session::establish(
                                wrapped,
                                peer,
                                session::yamux_config(),
                                SessionConfig::production(),
                            )
                            .await
                            {
                                serve_data_streams(Arc::new(session), resolver.clone()).await;
                            }
                        }
                        Err(_) => {} // failed handshake → fixed-rhythm re-dial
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

    /// Raw stream echo worker (fixture-internal, no hello): reads a chunk and
    /// writes it straight back until a clean EOF, then half-closes its own
    /// write side — the graceful stream-close shape the t4 fixtures end on.
    async fn echo_stream(mut s: SessionStream) {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match s.read(&mut buf).await {
                Ok(0) => {
                    let _ = s.shutdown().await;
                    break;
                }
                Ok(n) => {
                    if s.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }

    /// MUX-02 / T4 / T-3-06 under test (D-06/D-07): the writer of stream A
    /// blocks at the peer's receive-window budget while its reader never
    /// reads — zero explicit queues, zero stall timers — while a sibling
    /// stream on the SAME session round-trips byte-identically; resuming the
    /// reader lets the full 2 MiB drain cleanly, proving the block was
    /// window-bound credit exhaustion, not a broken stream. The cap-3 yamux
    /// config (control + 2 data streams) carries the 768 KiB connection
    /// receive window (the >= 256 KiB x 3 invariant) and the session data cap
    /// 2.
    #[tokio::test]
    async fn t4_slow_consumer_bounded() {
        let mut cfg = session::yamux_config();
        cfg.set_max_num_streams(3);
        cfg.set_max_connection_receive_window(Some(768 * 1024));
        let timings = SessionConfig {
            max_data_streams: 2,
            ..SessionConfig::production()
        };
        let pair = session_pair(cfg, timings, "t4_slow_consumer_bounded").await;

        // The fixture remote: stream A = the STALLED consumer (held unread
        // until the resume signal), stream B = a live echo.
        let (resume_tx, resume_rx) = oneshot::channel::<()>();
        let received_a = Arc::new(AtomicUsize::new(0));
        let remote_task = tokio::spawn({
            let remote = pair.remote.clone();
            let received_a = received_a.clone();
            async move {
                let a = remote
                    .next_inbound_stream()
                    .await
                    .expect("t4 stream A arrives");
                let b = remote
                    .next_inbound_stream()
                    .await
                    .expect("t4 stream B arrives");
                let a = remote.wrap_inbound_stream(a);
                let b = remote.wrap_inbound_stream(b);
                let b_task = tokio::spawn(echo_stream(b));
                // A: stalled — never read until the resume signal fires.
                let mut a = a;
                let resume = resume_rx;
                let _ = resume.await;
                let mut buf = vec![0u8; 512 * 1024];
                // The first 512 KiB (two chunks) resume read: new bytes flow
                // through exactly BECAUSE the reader moved (the window-bound,
                // not broken-stream proof).
                a.read_exact(&mut buf[..512 * 1024])
                    .await
                    .expect("t4 resume read must deliver 512 KiB");
                received_a.fetch_add(512 * 1024, Ordering::SeqCst);
                // Drain the rest — D-07: a stall is not a fault, no abort may
                // fire, the stream finishes cleanly.
                loop {
                    match a.read(&mut buf).await {
                        Ok(0) => {
                            let _ = a.shutdown().await;
                            break;
                        }
                        Ok(n) => {
                            received_a.fetch_add(n, Ordering::SeqCst);
                        }
                        Err(e) => panic!(
                            "t4_slow_consumer_bounded: stream A must drain cleanly after the resume (D-07: no artificial aborts), got {e:?}"
                        ),
                    }
                }
                b_task.await.ok();
            }
        });

        // Leg A client: 2 MiB — far beyond any possible advertised window
        // budget (the 768 KiB connection cap + 256 KiB base credit), so the
        // write MUST block while the consumer is stalled.
        let mut a = pair.local.open_stream().await.expect("t4 stream A opens");
        let mut writer = tokio::spawn(async move {
            let blob = vec![0xA5u8; 2 * 1024 * 1024];
            a.write_all(&blob)
                .await
                .expect("t4 stream A write completes after the resume");
            a.shutdown().await.expect("t4 stream A shutdown");
            let mut one = [0u8; 1];
            match a.read(&mut one).await {
                Ok(0) => {}
                Ok(n) => panic!("t4_slow_consumer_bounded: unexpected {n} bytes at A EOF"),
                Err(e) => panic!(
                    "t4_slow_consumer_bounded: stream A must close Graceful after the full transfer, got {e:?}"
                ),
            }
        });
        let blocked = tokio::time::timeout(Duration::from_secs(3), &mut writer).await;
        assert!(
            blocked.is_err(),
            "t4_slow_consumer_bounded: the stalled writer must BLOCK at the window budget (D-06) — 2 MiB completed with a never-reading consumer, flow control is not bounding memory"
        );

        // Leg B: D-06 isolation — the stalled consumer never stalls its
        // siblings: a second stream on the SAME session round-trips
        // byte-identically right now.
        let mut b = pair.local.open_stream().await.expect("t4 stream B opens");
        let payload_b = b"T4-SIBLING|0123456789abcdef|ISOLATED";
        let sibling = tokio::time::timeout(Duration::from_secs(10), async {
            b.write_all(payload_b).await?;
            let mut got = vec![0u8; payload_b.len()];
            b.read_exact(&mut got).await?;
            b.shutdown().await?;
            let mut one = [0u8; 1];
            match b.read(&mut one).await {
                Ok(0) => {}
                Ok(n) => {
                    return Err(io::Error::new(
                        io::ErrorKind::Other,
                        format!("unexpected {n} bytes at B EOF"),
                    ));
                }
                Err(e) => return Err(e),
            }
            Ok::<Vec<u8>, io::Error>(got)
        })
        .await
        .expect(
            "t4 sibling flow must finish within 10 s while A is stalled (D-06 stream independence)",
        )
        .expect("t4 sibling flow io");
        assert_eq!(
            sibling, payload_b,
            "t4_slow_consumer_bounded: the sibling stream must round-trip byte-identically while stream A is stall-blocked"
        );

        // Resume: the reader reads, the credit refills, the writer unblocks and
        // the WHOLE 2 MiB drains (D-07: the stall resumes cleanly, it was never
        // an abort).
        resume_tx.send(()).expect("t4 resume fires");
        let writer_done = tokio::time::timeout(Duration::from_secs(10), &mut writer)
            .await
            .expect("t4: the resumed writer must complete within 10 s");
        writer_done.expect("t4 writer task must not panic");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while received_a.load(Ordering::SeqCst) < 2 * 1024 * 1024 {
            assert!(
                tokio::time::Instant::now() < deadline,
                "t4: the full 2 MiB must drain within 10 s of the resume"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(
            received_a.load(Ordering::SeqCst),
            2 * 1024 * 1024,
            "t4_slow_consumer_bounded: exactly the full 2 MiB drains — bytes-in-flight were only ever the window budget (D-06)"
        );
        assert!(
            pair.local.is_alive() && pair.remote.is_alive(),
            "t4_slow_consumer_bounded: the session survives a stalled consumer (no stall timers, D-07)"
        );
        remote_task.abort();
        pair.abort_all();
    }

    /// T1 through the mux (the pump_m0::t1_halfclose shape on a session): the
    /// client writes its request, half-closes the write direction, and STILL
    /// reads the echo's full remaining response to Ok(0) EOF while the local
    /// pump reports Graceful — FIN propagates per direction through the two
    /// stream legs and the two pump hops.
    #[tokio::test]
    async fn half_close_through_mux() {
        let pair = session_pair(
            session::yamux_config(),
            SessionConfig::production(),
            "half_close_through_mux",
        )
        .await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);
        let mut map = HashMap::new();
        map.insert(TARGET.to_string(), echo_addr);
        let (resolver, _asked) = FixedResolver::new(map);
        let server = tokio::spawn(serve_data_streams(pair.remote.clone(), resolver));

        // The local side: open + data hello, then the production serve-shaped
        // pump over a real client socket pair.
        let mut stream = pair
            .local
            .open_stream()
            .await
            .expect("half-close stream opens");
        write_data_hello(&mut stream, TARGET)
            .await
            .expect("data hello write");
        let (cl, cl_addr) = bind().await;
        let client = TcpStream::connect(cl_addr)
            .await
            .expect("half-close client connects");
        let (accepted, _) = cl.accept().await.expect("half-close client accepted");
        if configure_tcp(&accepted).is_err() {
            panic!("half-close client socket configure");
        }
        let pump_task = tokio::spawn(pump(accepted, stream));

        let mut client = client;
        client
            .write_all(PAYLOAD)
            .await
            .expect("half-close client writes the request");
        client
            .shutdown()
            .await
            .expect("half-close client shutdown(WR)");
        let mut got = vec![0u8; PAYLOAD.len()];
        client
            .read_exact(&mut got)
            .await
            .expect("half-close client still reads the full echo after shutdown(WR)");
        assert_eq!(
            got, PAYLOAD,
            "half_close_through_mux: the client must still receive the remaining response bytes after its shutdown(WR) — T1 through the mux"
        );
        let mut one = [0u8; 1];
        let n = client
            .read(&mut one)
            .await
            .expect("half-close client final read");
        assert_eq!(
            n, 0,
            "half_close_through_mux: the client must see Ok(0) EOF after the response"
        );
        let report = pump_task.await.expect("local pump finishes");
        assert_eq!(
            report.reason,
            CloseReason::Graceful,
            "half_close_through_mux: the local pump report must be Graceful (the twice-verified T1 chain, now on a session)"
        );
        server.abort();
        echo_handle.abort();
        pair.abort_all();
    }

    /// One-shot echo: reads one chunk and answers, then closes GRACEFULLY
    /// (plain drop, FIN — no linger armed) — the fin_vs_rst graceful leg's
    /// target shape.
    fn spawn_echo_once(listener: TcpListener) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let mut buf = [0u8; 1024];
            match sock.read(&mut buf).await {
                Ok(n) if n > 0 => {
                    let _ = sock.write_all(&buf[..n]).await;
                }
                _ => {}
            }
            // drop => graceful FIN, nothing pending (the pump_m0 t2 shape).
        })
    }

    /// T2 + D-01 distinction at the mux layer (the pump_m0::t2_fin_vs_rst
    /// contract on a session): a graceful target close surfaces as Ok(0) EOF
    /// through the whole chain, while a remote-side drop of the stream
    /// WITHOUT poll_close (yamux RST) surfaces as ErrorKind::ConnectionReset —
    /// never Ok(0) — at the client.
    #[tokio::test]
    async fn fin_vs_rst_through_mux() {
        // Leg 1 (graceful): the one-shot echo answers then closes cleanly —
        // the client reads its response then Ok(0).
        let pair = session_pair(
            session::yamux_config(),
            SessionConfig::production(),
            "fin_vs_rst_through_mux graceful",
        )
        .await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo_once(echo);
        let mut map = HashMap::new();
        map.insert(TARGET.to_string(), echo_addr);
        let (resolver, _asked) = FixedResolver::new(map);
        let server = tokio::spawn(serve_data_streams(pair.remote.clone(), resolver));

        let mut stream = pair
            .local
            .open_stream()
            .await
            .expect("graceful-leg stream opens");
        write_data_hello(&mut stream, TARGET)
            .await
            .expect("graceful-leg data hello");
        let (cl, cl_addr) = bind().await;
        let client = TcpStream::connect(cl_addr)
            .await
            .expect("graceful-leg client connects");
        let (accepted, _) = cl.accept().await.expect("graceful-leg client accepted");
        if configure_tcp(&accepted).is_err() {
            panic!("graceful-leg client configure");
        }
        let pump_task = tokio::spawn(pump(accepted, stream));

        let mut client = client;
        client
            .write_all(PAYLOAD)
            .await
            .expect("graceful-leg client writes");
        // The graceful target close: after the echo the client reads Ok(0).
        client
            .shutdown()
            .await
            .expect("graceful-leg client shutdown(WR)");
        let mut got = vec![0u8; PAYLOAD.len()];
        client
            .read_exact(&mut got)
            .await
            .expect("graceful-leg client reads the echo");
        assert_eq!(
            got, PAYLOAD,
            "fin_vs_rst_through_mux: graceful leg must deliver the echo byte-identically"
        );
        let mut one = [0u8; 1];
        let n = client
            .read(&mut one)
            .await
            .expect("graceful-leg client final read");
        assert_eq!(
            n, 0,
            "fin_vs_rst_through_mux: a graceful target close must surface as Ok(0) EOF at the client"
        );
        let report = pump_task.await.expect("graceful-leg pump finishes");
        assert_eq!(
            report.reason,
            CloseReason::Graceful,
            "fin_vs_rst_through_mux: graceful leg pump report must be Graceful"
        );
        server.abort();
        echo_handle.abort();
        pair.abort_all();

        // Leg 2 (reset): the remote takes the inbound stream and drops it
        // without poll_close => a real yamux RST frame => the client read is
        // ErrorKind::ConnectionReset, NEVER Ok(0).
        let pair2 = session_pair(
            session::yamux_config(),
            SessionConfig::production(),
            "fin_vs_rst_through_mux reset",
        )
        .await;
        let remote_drop = tokio::spawn({
            let remote = pair2.remote.clone();
            async move {
                let stream = remote
                    .next_inbound_stream()
                    .await
                    .expect("reset-leg stream arrives");
                let stream = remote.wrap_inbound_stream(stream);
                drop(stream); // no poll_close => yamux RST (D-01/T2)
            }
        });
        let mut stream = pair2
            .local
            .open_stream()
            .await
            .expect("reset-leg stream opens");
        // A flow means bytes on the wire: the write carries the SYN frame to
        // the remote (yamux piggybacks SYN on the first frame), which then
        // resets the stream mid-flow.
        stream
            .write_all(b"RESET-LEG")
            .await
            .expect("reset-leg client writes");
        let mut buf = [0u8; 128];
        let observed = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buf))
            .await
            .expect("reset-leg read must resolve within 10 s");
        match observed {
            Ok(0) => panic!(
                "fin_vs_rst_through_mux: a stream RESET must never surface as graceful EOF (Ok(0))"
            ),
            Ok(n) => panic!(
                "fin_vs_rst_through_mux: reset leg received {n} unexpected bytes — nothing may flow"
            ),
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Err(e) => panic!(
                "fin_vs_rst_through_mux: the reset leg must observe ErrorKind::ConnectionReset, got {e:?}"
            ),
        }
        assert!(
            pair2.local.is_alive() && pair2.remote.is_alive(),
            "fin_vs_rst_through_mux: a per-stream RST must never tear the session (MUX-03)"
        );
        remote_drop.abort();
        pair2.abort_all();
    }

    /// Silent-death fixture remote's sink leg: reads an inbound data stream and
    /// discards the bytes. Every read replenishes the stream's receive window,
    /// and the resulting yamux WindowUpdate frames are the traffic that keeps
    /// the LOCAL's inbound-freshness stamp young (D-05 counts any traffic) —
    /// the fixture needs the session to be unambiguously healthy until the
    /// injector detonates. Draining also lets the local's 1 MiB writes
    /// complete, so both flows are parked mid-transfer in their read stage
    /// when the death lands (a window-starved write stage is equally valid —
    /// the flows accept ConnectionReset from either, D-01).
    async fn discard_inbound_stream(stream: yamux::Stream) {
        let mut stream = stream.compat();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match stream.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
        }
    }

    /// The silent-death injector (RESEARCH Wave-0 shape, the 03-02 pattern now
    /// shared by every death-class fixture): a fixture-owned raw yamux client
    /// whose connection state the fixture FORGETS on the inject signal — no
    /// FIN, no RST, complete wire silence (NAT-reap simulation; process exit
    /// reaps the fds; production seams can never emit corpse-silence, so the
    /// remote is hand-rolled). The remote completes the control hello, then
    /// drains every inbound data stream until the signal — the reads replenish
    /// credit and the resulting window-update frames keep the local's
    /// inbound-freshness stamp young (D-05 counts any traffic) — so the
    /// injector is the sole death cause and the 3-miss deadline measures the
    /// real D-01/D-03 latency, never a premature false kill.
    fn spawn_silent_death_remote(
        name: &'static str,
        dialed: TcpStream,
        cfg: yamux::Config,
    ) -> (tokio::task::JoinHandle<()>, oneshot::Sender<()>) {
        let (inject_tx, inject_rx) = oneshot::channel::<()>();
        let remote_task = tokio::spawn(async move {
            let mut conn = Connection::new(dialed.compat(), cfg, Mode::Client);
            let control = poll_fn(|cx| conn.poll_new_outbound(cx))
                .await
                .unwrap_or_else(|e| panic!("{name}: control open must succeed: {e}"));
            let mut control = control.compat();
            write_control_hello(&mut control, HelloRole::Remote)
                .await
                .unwrap_or_else(|e| panic!("{name}: control hello write: {e}"));
            // Drive the connection by hand until the local's [1][ROLE_LOCAL]
            // reply lands on the control stream: nothing reaches the wire
            // unless the connection is polled, and the local's heartbeat is
            // already counting silent windows — if the handshake merely
            // parked here the local would declare a healthy remote dead.
            // Data streams may arrive as soon as the local finished its OWN
            // accept side (id 2+); each is drained immediately so the inbound
            // window updates keep the local's heartbeat satisfied until the
            // injector detonates.
            let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
            let mut role = None;
            let mut kept = Vec::new();
            while role.is_none() {
                match poll_fn(|cx| Pin::new(&mut conn).poll_next_inbound(cx)).await {
                    Some(Ok(stream)) => {
                        tokio::spawn(discard_inbound_stream(stream));
                    }
                    Some(Err(e)) => {
                        panic!("{name} remote failed amid the handshake: {e:?}")
                    }
                    None => panic!("{name} remote closed amid the handshake"),
                }
                if let Ok(Ok(read)) = tokio::time::timeout(
                    Duration::from_millis(10),
                    read_control_hello(&mut control),
                )
                .await
                {
                    role = Some(read);
                }
                assert!(
                    tokio::time::Instant::now() < deadline,
                    "{name}: the control reply must arrive within 5 s"
                );
            }
            assert_eq!(
                role,
                Some(Some(HelloRole::Local)),
                "{name}: the local must reply [1][ROLE_LOCAL]"
            );
            kept.push(control.into_inner());
            // Healthy phase: every arriving data stream is drained (the
            // window-update traffic IS the liveness), the control stream is
            // held in session-long custody. The local may only judge this
            // remote dead once its inbound traffic actually stops — the
            // exact moment the injector fires — so a teardown before then
            // means the drain broke and must surface loudly, never be
            // masked into a fake pass.
            let mut inject = std::pin::pin!(inject_rx);
            loop {
                tokio::select! {
                    _ = &mut inject => break,
                    inbound = poll_fn(|cx| Pin::new(&mut conn).poll_next_inbound(cx)) => {
                        match inbound {
                            Some(Ok(stream)) => {
                                tokio::spawn(discard_inbound_stream(stream));
                            }
                            Some(Err(e)) => panic!("{name} remote failed prematurely: {e:?}"),
                            None => panic!("{name} remote closed prematurely"),
                        }
                    }
                }
            }
            // Silent death (NAT reap): the connection state is forgotten —
            // no FIN, no RST, no more polling, no more heartbeat pings —
            // process exit reaps the fds (RESEARCH Wave-0 injector). The
            // drain tasks' eventual stream drops queue ResetStream
            // commands, but a forgotten connection never polls again, so
            // NOTHING ever reaches the wire: the corpse is byte-silent by
            // construction.
            std::mem::forget(conn);
            std::mem::forget(kept);
            futures::future::pending::<()>().await
        });
        (remote_task, inject_tx)
    }

    /// D-01 under test: a silently killed session (NAT-reap simulation — the
    /// fixture remote forgets its connection state: no FIN, no RST, complete
    /// wire silence) surfaces to EVERY in-flight flow as
    /// Err(ErrorKind::ConnectionReset) within the injected heartbeat window
    /// (3 x 50 ms + slack) — panicking on any Ok(0) graceful EOF and on any
    /// unexpected bytes, and the session is declared dead. The remote is a
    /// fixture-owned raw yamux client because production seams can never emit
    /// corpse-silence; the local rides the production accept_ready with the
    /// fast injectable timings.
    #[tokio::test]
    async fn session_death_resets_all() {
        let cfg = session::yamux_config();
        let timings = SessionConfig {
            hb_interval: Duration::from_millis(50),
            dead_after: Duration::from_millis(150),
            ..SessionConfig::production()
        };
        let (listener, addr) = bind().await;
        let dialed = TcpStream::connect(addr).await.expect("death fixture dial");
        let (accepted, _) = listener.accept().await.expect("death fixture accept");
        drop(listener);

        let (remote_task, inject_tx) =
            spawn_silent_death_remote("death fixture", dialed, cfg.clone());

        // The local side: the production accept_ready with the fast heartbeat.
        let accepted_peer = accepted.peer_addr().ok();
        let local = Arc::new(
            tokio::time::timeout(
                Duration::from_secs(10),
                session::accept_ready(accepted, accepted_peer, cfg, timings),
            )
            .await
            .expect("death fixture: accept_ready must resolve within 10 s")
            .expect("death fixture: accept_ready must complete the control handshake"),
        );

        // Two in-flight flows mid-transfer on the ONE session.
        let written = Arc::new(AtomicUsize::new(0));
        let run_flow = |local: Arc<SessionHandle>, token: u8, written: Arc<AtomicUsize>| {
            tokio::spawn(async move {
                let payload = vec![0x5Cu8; 1024 * 1024]; // 1 MiB per flow
                let mut s = local
                    .open_stream()
                    .await
                    .expect("death fixture flow stream opens");
                match s.write_all(&payload).await {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {
                        written.fetch_add(1, Ordering::SeqCst);
                        return; // death during the write leg is equally valid
                    }
                    Err(e) => panic!(
                        "session_death_resets_all: flow {token} write must complete or surface ConnectionReset, got {e:?}"
                    ),
                }
                written.fetch_add(1, Ordering::SeqCst);
                // Mid-transfer: the dead peer never answers — D-01 requires a
                // reset to surface, NEVER a graceful Ok(0).
                let mut buf = [0u8; 64];
                match s.read(&mut buf).await {
                    Ok(0) => panic!(
                        "session_death_resets_all: flow {token} saw graceful EOF (Ok(0)) — a silently killed session must surface Err(ConnectionReset), never a graceful close (D-01)"
                    ),
                    Ok(n) => panic!(
                        "session_death_resets_all: flow {token} received {n} unexpected bytes"
                    ),
                    Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                    Err(e) => panic!(
                        "session_death_resets_all: flow {token} must observe ErrorKind::ConnectionReset, got {e:?}"
                    ),
                }
            })
        };
        let f1 = run_flow(local.clone(), 1, written.clone());
        let f2 = run_flow(local.clone(), 2, written.clone());

        // Let the flows reach mid-transfer (capped: a window-starved write is
        // equally mid-transfer), then detonate the silent death.
        let _ = tokio::time::timeout(
            Duration::from_secs(2),
            wait_until(&written, 2, "session_death_resets_all"),
        )
        .await;
        let inject_at = tokio::time::Instant::now();
        inject_tx.send(()).expect("death injector fires");
        let (r1, r2) =
            tokio::time::timeout(Duration::from_secs(10), async { tokio::join!(f1, f2) })
                .await
                .expect("both flows must observe the death within the deadline");
        let elapsed = inject_at.elapsed();
        let slack = Duration::from_secs(2);
        assert!(
            elapsed <= 3 * timings.hb_interval + slack,
            "session_death_resets_all: the death must surface within 3 heartbeat windows (150 ms) + slack, took {elapsed:?}"
        );
        r1.expect("flow 1 must not panic");
        r2.expect("flow 2 must not panic");
        assert!(
            !local.is_alive(),
            "session_death_resets_all: the heartbeat must declare the silent session dead"
        );
        remote_task.abort();
    }

    /// WR-06 / D-05 under test (the locked direct_m0:414-481 miss-shape on a
    /// session): a session that flowed real traffic, then lost its peer
    /// silently (the injector), rides the heartbeat past the dead-window and
    /// can therefore NEVER be handed to an accept — the production serve path
    /// resets the client exactly like the D-02 miss (Err(ConnectionReset)
    /// within READY_WAIT + 3 s slack; Ok(0) PANICS; unexpected bytes panic;
    /// the serve loop survives). The accept-time gate is the single
    /// atomic-read freshness stamp — ZERO accept-time probing (the locked
    /// D-05 shape). Control leg: an established, un-killed session serves an
    /// accept immediately (the handshake self-proved freshness and live
    /// traffic keeps the stamp young — freshness is never falsely rejected).
    /// All timing is injected (50 ms / 150 ms): the fixture runs in
    /// milliseconds, never a real 45 s.
    #[tokio::test]
    async fn stale_session_never_reaches_client() {
        // — stale leg: flow-in, kill silently, let the heartbeat stale the
        //   session, then drive a client accept through the PRODUCTION serve
        //   gate with the stale session registered —
        let cfg = session::yamux_config();
        let timings = SessionConfig {
            hb_interval: Duration::from_millis(50),
            dead_after: Duration::from_millis(150),
            ..SessionConfig::production()
        };
        let (listener, addr) = bind().await;
        let dialed = TcpStream::connect(addr).await.expect("stale fixture dial");
        let (accepted, _) = listener.accept().await.expect("stale fixture accept");
        drop(listener);
        let (remote_task, inject_tx) =
            spawn_silent_death_remote("stale_session_never_reaches_client", dialed, cfg.clone());
        let accepted_peer = accepted.peer_addr().ok();
        let local = Arc::new(
            tokio::time::timeout(
                Duration::from_secs(10),
                session::accept_ready(accepted, accepted_peer, cfg, timings),
            )
            .await
            .expect("stale fixture: accept_ready must resolve within 10 s")
            .expect("stale fixture: accept_ready must complete the control handshake"),
        );
        // Flow-in: one data stream proves the session serves traffic while it
        // is live (WR-06 targets a session that WAS live).
        let mut flow = local
            .open_stream()
            .await
            .expect("stale fixture: flow-in stream opens");
        write_data_hello(&mut flow, TARGET)
            .await
            .expect("stale fixture: flow-in data hello");
        flow.write_all(b"WR-06-FLOW-IN|0123456789")
            .await
            .expect("stale fixture: flow-in bytes cross the live session");

        // Silent death; the injected heartbeat runs the session stale — the
        // death is declared by the local drive task's inbound-freshness gate
        // within the bounded 3-window shape.
        let inject_at = tokio::time::Instant::now();
        inject_tx.send(()).expect("stale fixture injector fires");
        tokio::time::timeout(
            3 * timings.hb_interval + Duration::from_secs(2),
            local.wait_death(),
        )
        .await
        .expect("stale fixture: the heartbeat must declare the silent session dead within 3 windows + slack");
        assert!(
            inject_at.elapsed() <= 3 * timings.hb_interval + Duration::from_secs(2),
            "stale_session_never_reaches_client: death must be declared within 3 heartbeat windows (150 ms) + slack, took {:?}",
            inject_at.elapsed()
        );
        assert!(
            !local.is_alive(),
            "stale_session_never_reaches_client: the 3-miss inbound-freshness gate must poison the session"
        );
        // Settle past the full dead_after window so the accept-time stamp read
        // is unambiguously stale (the WR-06 race window is that one read).
        tokio::time::sleep(timings.dead_after + Duration::from_millis(100)).await;
        assert!(
            !local.is_fresh(tokio::time::Instant::now()),
            "stale_session_never_reaches_client: the shared stamp must read stale once the heartbeat dead-window has passed (D-05 one-way gate)"
        );

        // The production-shaped serve path with the STALE session registered.
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);
        let (session_tx, session_rx) = mpsc::channel::<Arc<SessionHandle>>(1);
        let serve_handle = tokio::spawn(serve(
            client_rx,
            session_rx,
            TargetAddr::parse_str(TARGET).expect("fixture target parses"),
        ));
        let (l1, l1_addr) = bind().await;
        session_tx
            .send(local.clone())
            .await
            .expect("stale session seed into the serve registry");
        let client = TcpStream::connect(l1_addr)
            .await
            .expect("stale-leg client connects to L1");
        let (c_sock, c_peer) = l1.accept().await.expect("stale-leg client accepted");
        client_tx
            .send((c_sock, c_peer))
            .await
            .expect("stale-leg client handoff");

        // The locked WR-06 assertion shape (direct_m0:426-450 donor): the
        // client MUST observe the D-02 miss path — a reset, never a graceful
        // close, never bytes, within READY_WAIT + 3 s slack.
        let mut client = client;
        let read_start = tokio::time::Instant::now();
        let mut buf = [0u8; 128];
        let capped = tokio::time::timeout(Duration::from_secs(8), client.read(&mut buf)).await;
        match capped {
            Ok(Ok(0)) => panic!(
                "stale_session_never_reaches_client: the stale-session accept was closed gracefully (Ok(0)) — WR-06: the D-05 gate must RESET the accept, never close it"
            ),
            Ok(Ok(n)) => panic!(
                "stale_session_never_reaches_client: the stale-session accept received {n} unexpected bytes — an expired-heartbeat session must never serve a flow"
            ),
            Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Ok(Err(e)) => panic!(
                "stale_session_never_reaches_client: the stale-session accept must observe ErrorKind::ConnectionReset (the D-02 miss path), got {e:?}"
            ),
            Err(_) => panic!(
                "stale_session_never_reaches_client: the client read never resolved within 8 s — the D-05 stale gate never fired"
            ),
        }
        assert!(
            read_start.elapsed() <= READY_WAIT + Duration::from_secs(3),
            "stale_session_never_reaches_client: the reset arrived after {:?}, beyond READY_WAIT (1 s) + 3 s slack — WR-06 is not bounded",
            read_start.elapsed()
        );
        assert!(
            !serve_handle.is_finished(),
            "stale_session_never_reaches_client: the serve loop must survive the stale-session reset (the D-02 miss shape)"
        );

        // — control leg (freshness sanity): an established, un-killed session
        //   serves an accept immediately — the handshake self-proved freshness
        //   and live traffic keeps the stamp young; a fresh session is never
        //   falsely rejected. A full byte-identical echo rides the gate.
        let pair = session_pair(
            session::yamux_config(),
            SessionConfig::production(),
            "stale_session_never_reaches_client control",
        )
        .await;
        let (echo, echo_addr) = bind().await;
        let echo_handle = spawn_echo(echo);
        let mut map = HashMap::new();
        map.insert(TARGET.to_string(), echo_addr);
        let (resolver, asked) = FixedResolver::new(map);
        let server = tokio::spawn(serve_data_streams(pair.remote.clone(), resolver));
        session_tx
            .send(pair.local.clone())
            .await
            .expect("fresh session seed into the serve registry");
        let client2 = TcpStream::connect(l1_addr)
            .await
            .expect("control-leg client connects to L1");
        let (c2, p2) = l1.accept().await.expect("control-leg client accepted");
        client_tx
            .send((c2, p2))
            .await
            .expect("control-leg client handoff");
        let echoed = tokio::time::timeout(Duration::from_secs(20), async {
            let mut client = client2;
            client
                .write_all(PAYLOAD)
                .await
                .expect("control-leg client sends the payload");
            let mut got = vec![0u8; PAYLOAD.len()];
            client
                .read_exact(&mut got)
                .await
                .expect("control-leg client reads its echo back");
            client
                .shutdown()
                .await
                .expect("control-leg client shutdown(WR)");
            let mut one = [0u8; 1];
            let n = client
                .read(&mut one)
                .await
                .expect("control-leg client reads past its echo");
            assert_eq!(
                n, 0,
                "stale_session_never_reaches_client: the FRESH session's flow must close Graceful — Ok(0) right after its byte-identical echo, never a reset"
            );
            got
        })
        .await
        .expect("control leg: the fresh-session accept must complete within 20 s");
        assert_eq!(
            echoed, PAYLOAD,
            "stale_session_never_reaches_client: the fresh session must serve the accept immediately and byte-identically — freshness is never falsely rejected (control leg)"
        );
        assert_eq!(
            *asked.lock().unwrap(),
            vec![(TARGET_HOST.to_string(), TARGET_PORT)],
            "stale_session_never_reaches_client: control leg resolves exactly once"
        );
        assert!(
            !serve_handle.is_finished(),
            "stale_session_never_reaches_client: the serve loop survives both legs"
        );

        for handle in [remote_task, server, echo_handle, serve_handle] {
            handle.abort();
        }
        pair.abort_all();
        drop(l1);
        drop(flow);
        drop(local);
        drop(pair);
    }

    /// MUX-04 under test (D-03/D-04), leg by leg. Idle leg: a session pair at
    /// the PRODUCTION heartbeat cadence exchanges NO data for more than four
    /// full heartbeat windows and survives — the peer's yamux-native pings
    /// keep the inbound-freshness stamp young over total silence. Death leg:
    /// with the injected fast heartbeat the injector kills the remote
    /// silently and the 3-miss inbound-freshness gate poison-flags the
    /// session within the bounded dead_after window (~3 x hb_interval), every
    /// flow thereafter surfacing Err(ConnectionReset) (D-01).
    #[tokio::test]
    async fn heartbeat_dead_peer() {
        // — idle leg (production cadence, > 4 silent heartbeat windows of
        //   zero data traffic): the peer's yamux ping/pong traffic refreshes
        //   the stamp — D-03/D-04 idle survival. The production cadence is
        //   the honest injected profile here: yamux 0.14.1's internal RTT
        //   sampler paces its PINGs at one per 10 s (rtt.rs PING_INTERVAL,
        //   single-in-flight), so sub-second windows carry zero pings and can
        //   never demonstrate ping-refreshed survival with un-trafficked
        //   silence — at 15 s windows every silent window contains at least
        //   one refresh, exactly the production membrane. The fast injected
        //   50 ms profile is the death-leg/WR-06 profile; idle survival is
        //   production-paced by the pinned dependency's physics.
        let pair = session_pair(
            session::yamux_config(),
            SessionConfig::production(),
            "heartbeat_dead_peer idle",
        )
        .await;
        let idle_start = tokio::time::Instant::now();
        tokio::time::sleep(4 * HEARTBEAT_INTERVAL + Duration::from_secs(5)).await;
        assert!(
            idle_start.elapsed() > 4 * HEARTBEAT_INTERVAL,
            "heartbeat_dead_peer: the idle leg must span more than four full heartbeat windows ({:?}), took {:?}",
            HEARTBEAT_INTERVAL,
            idle_start.elapsed()
        );
        assert!(
            pair.local.is_alive() && pair.remote.is_alive(),
            "heartbeat_dead_peer: an idle session must survive > 4 silent heartbeat windows — the peer's yamux-native pings refresh the inbound-freshness stamp (D-03/D-04 idle survival)"
        );
        assert!(
            pair.local.is_fresh(tokio::time::Instant::now()),
            "heartbeat_dead_peer: the shared stamp must read FRESH after the idle spell — survival is ping-refreshed liveness, never a false stale read"
        );
        pair.abort_all();
        drop(pair);

        // — death leg (injected 50 ms / 150 ms): silent death is detected
        //   within the bounded 3-miss window (3 x hb_interval ≈ dead_after),
        //   the session is poisoned, and every flow thereafter errors
        //   ConnectionReset (the D-01 chain re-affirmed) —
        let cfg = session::yamux_config();
        let timings = SessionConfig {
            hb_interval: Duration::from_millis(50),
            dead_after: Duration::from_millis(150),
            ..SessionConfig::production()
        };
        let (listener, addr) = bind().await;
        let dialed = TcpStream::connect(addr)
            .await
            .expect("heartbeat death leg dial");
        let (accepted, _) = listener.accept().await.expect("heartbeat death leg accept");
        drop(listener);
        let (remote_task, inject_tx) =
            spawn_silent_death_remote("heartbeat_dead_peer", dialed, cfg.clone());
        let accepted_peer = accepted.peer_addr().ok();
        let local = Arc::new(
            tokio::time::timeout(
                Duration::from_secs(10),
                session::accept_ready(accepted, accepted_peer, cfg, timings),
            )
            .await
            .expect("heartbeat_dead_peer: accept_ready must resolve within 10 s")
            .expect("heartbeat_dead_peer: accept_ready must complete the control handshake"),
        );
        // One live flow: bytes cross the healthy session so the death is the
        // flow's own observation, not an idle coincidence.
        let mut flow = local
            .open_stream()
            .await
            .expect("heartbeat_dead_peer: death-leg stream opens");
        tokio::time::timeout(
            Duration::from_secs(5),
            flow.write_all(b"HEARTBEAT-DEATH-LEG|0123456789"),
        )
        .await
        .expect("heartbeat_dead_peer: death-leg bytes cross the live session within 5 s")
        .expect("heartbeat_dead_peer: death-leg write must not fail");

        let inject_at = tokio::time::Instant::now();
        inject_tx.send(()).expect("heartbeat death injector fires");
        // Deadline-poll the poison observable: the 3-miss gate must flip
        // within 3 hb windows (≈ dead_after) + slack.
        tokio::time::timeout(
            3 * timings.hb_interval + Duration::from_secs(2),
            local.wait_death(),
        )
        .await
        .expect("heartbeat_dead_peer: the 3-miss inbound-freshness gate must declare the silent session dead within 3 windows + slack");
        assert!(
            inject_at.elapsed() <= 3 * timings.hb_interval + Duration::from_secs(2),
            "heartbeat_dead_peer: silent death detected after {:?}, beyond the bounded 3-miss window ({} ms) + slack",
            inject_at.elapsed(),
            3 * timings.hb_interval.as_millis(),
        );
        assert!(
            !local.is_alive(),
            "heartbeat_dead_peer: the poison flag must flip — the session is declared dead (MUX-04 bounded detection)"
        );
        // D-01 chain re-affirmed: every flow thereafter errors ConnectionReset —
        // the parked flow's next poll AND any new open both refuse, never a
        // graceful Ok(0).
        let mut buf = [0u8; 64];
        let observed = tokio::time::timeout(Duration::from_secs(5), flow.read(&mut buf))
            .await
            .expect("heartbeat_dead_peer: the dead flow's read must resolve within 5 s");
        match observed {
            Ok(0) => panic!(
                "heartbeat_dead_peer: the flow on a silently dead session saw graceful EOF (Ok(0)) — D-01 requires Err(ConnectionReset), never a graceful close"
            ),
            Ok(n) => panic!("heartbeat_dead_peer: the dead flow read {n} unexpected bytes"),
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Err(e) => panic!(
                "heartbeat_dead_peer: the dead flow must observe ErrorKind::ConnectionReset, got {e:?}"
            ),
        }
        let refused = local.open_stream().await;
        assert!(
            matches!(&refused, Err(e) if e.kind() == io::ErrorKind::ConnectionReset),
            "heartbeat_dead_peer: open_stream on a poisoned session must refuse with ConnectionReset (D-01), got {:?}",
            refused.map(|_| ())
        );
        remote_task.abort();
        drop(local);
    }
}
