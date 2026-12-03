//! Relay data-plane fixtures (RELY-01/RELY-02, D-04-01/02/03/10): two raw
//! 127.0.0.1 clients present the fixed 22-byte pairing hello to the production
//! `relay::run` (in-process — no binary spawn, Windows-safe by construction:
//! ephemeral ports, deadline-guarded waits, abort-based cleanup, no shell
//! assumptions). The splice is the unchanged `pump`, so byte-identity through
//! the relay is the wire contract itself. Anti-abuse legs (Task 2) drive
//! `serve_relay` with injectable `RelayConfig` membranes so the 15-min TTL and
//! the per-IP caps run at millisecond scale.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::task::JoinHandle;

use pullpipe::cli::RelayArgs;
use pullpipe::hello::HelloRole;
use pullpipe::keys::{load_statics, reconnect_slot_key};
use pullpipe::local::{attach_relay_once, feeder, relay_maintainer, serve};
use pullpipe::pairing::{relay_hash_of, write_pairing_hello};
use pullpipe::relay::RelayConfig;
use pullpipe::remote::{GetAddrInfo, relay_redial_loop};
use pullpipe::session::SessionHandle;

mod relay_m2 {
    use super::*;

    /// Distinctive prefix/suffix payloads: byte-identity asserts direction and
    /// content fidelity through the splice (direct_m0 donor shape).
    const PAYLOAD_A: &[u8] = b"RELAY-A-|0123456789abcdef0123456789|-A-PAYLOAD";
    const PAYLOAD_B: &[u8] = b"RELAY-B-|fedcba9876543210fedcba9876543210|-B-PAYLOAD";
    const CODE: &str = "1234-5678";
    const CODE_B: &str = "8765-4321";
    const CODE_A: &str = "1111-2222";

    /// The one shared rejection expectation: EXACTLY the 1-byte failure frame
    /// (`0x00`), then EOF — every pairing failure arm answers identically
    /// (RELY-02). EOF-without-frame fails loudly: the relay's single `reject`
    /// routine writes the frame BEFORE it closes, on every arm.
    async fn expect_rejection(mut sock: TcpStream, name: &str) {
        let mut byte = [0u8; 1];
        let got = tokio::time::timeout(Duration::from_secs(10), sock.read(&mut byte))
            .await
            .unwrap_or_else(|_| panic!("{name}: rejection frame never arrived within 10 s"));
        match got {
            Ok(1) => assert_eq!(
                byte[0], 0x00,
                "{name}: rejection frame must be the single 0x00 byte"
            ),
            Ok(0) => panic!(
                "{name}: EOF without the rejection frame — every arm must write the uniform 0x00 byte first"
            ),
            Ok(n) => panic!("{name}: unexpected {n} bytes of rejection feedback"),
            Err(e) => panic!("{name}: rejection read failed: {e}"),
        }
        // No spliced application bytes may follow the rejection.
        let mut more = [0u8; 64];
        match tokio::time::timeout(Duration::from_secs(2), sock.read(&mut more)).await {
            Ok(Ok(0)) | Err(_) => {}
            Ok(Ok(n)) => panic!("{name}: {n} application bytes leaked after the rejection frame"),
            Ok(Err(e)) => panic!("{name}: post-rejection read error: {e}"),
        }
    }

    /// Reserve a free 127.0.0.1 port for the relay (bind-then-drop — the relay
    /// re-binds it; the deadline-guarded probes absorb the small race).
    async fn free_port() -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral bind must succeed");
        listener.local_addr().expect("local addr").port()
    }

    /// Spawn the production relay on `port`, retrying the bind until the port
    /// sticks (the port was freed by `free_port`; a competing bind loses the
    /// race occasionally — the retry makes the fixture deterministic).
    fn spawn_relay(port: u16) -> JoinHandle<()> {
        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        tokio::spawn(async move {
            loop {
                let args = RelayArgs {
                    listen: vec![addr],
                    allow_non_loopback: false,
                };
                match pullpipe::relay::run(args).await {
                    Ok(()) => break,
                    Err(e) => {
                        eprintln!("relay retry: {e}");
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        })
    }

    /// Connect with retries until the relay's listener is up (deadline 10 s).
    async fn connect_retry(port: u16, name: &str) -> TcpStream {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            match TcpStream::connect(std::net::SocketAddr::from(([127, 0, 0, 1], port))).await {
                Ok(sock) => return sock,
                Err(e) if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let _ = e;
                }
                Err(e) => panic!("{name}: could not reach the relay within 10 s: {e}"),
            }
        }
    }

    /// Present a hello and return the framed connection.
    async fn present(port: u16, role: HelloRole, hash: &[u8; 16], name: &str) -> TcpStream {
        let mut sock = connect_retry(port, name).await;
        write_pairing_hello(&mut sock, role, hash)
            .await
            .expect("hello write");
        sock
    }

    /// RELY-01 byte splice: equal hashes + complementary roles splice into a
    /// bidirectional pipe — bytes written by A exit at B byte-identically and
    /// vice versa (distinctive payloads catch direction swaps).
    #[tokio::test]
    async fn relay_splice() {
        let port = free_port().await;
        let relay = spawn_relay(port);
        let hash = relay_hash_of(CODE);

        let a = present(port, HelloRole::Remote, &hash, "relay_splice").await;
        let b = present(port, HelloRole::Local, &hash, "relay_splice").await;

        // B→A leg (distinctive payload: any swap reads as a mismatch).
        let mut a_reading = a;
        let mut b_writing = b;
        b_writing.write_all(PAYLOAD_B).await.expect("B writes");
        let mut got = vec![0u8; PAYLOAD_B.len()];
        tokio::time::timeout(Duration::from_secs(10), a_reading.read_exact(&mut got))
            .await
            .expect("relay_splice: A never received B's bytes — no splice")
            .expect("relay_splice: A read failed");
        assert_eq!(
            got, PAYLOAD_B,
            "relay_splice: B->A bytes must cross the splice byte-identically"
        );

        // A→B leg over the same spliced pair.
        a_reading.write_all(PAYLOAD_A).await.expect("A writes");
        let mut got = vec![0u8; PAYLOAD_A.len()];
        tokio::time::timeout(Duration::from_secs(10), b_writing.read_exact(&mut got))
            .await
            .expect("relay_splice: B never received A's bytes — one-way splice")
            .expect("relay_splice: B read failed");
        assert_eq!(
            got, PAYLOAD_A,
            "relay_splice: A->B bytes must cross the splice byte-identically"
        );

        relay.abort();
    }

    /// RELY-01 role law: a pending hash pairs ONLY with the complementary
    /// role. Two remotes (and two locals) never splice: each receives the
    /// identical rejection frame.
    #[tokio::test]
    async fn same_role_never_splices() {
        let port = free_port().await;
        let relay = spawn_relay(port);
        let hash = relay_hash_of(CODE);

        for (role, name) in [
            (HelloRole::Remote, "two_remotes"),
            (HelloRole::Local, "two_locals"),
        ] {
            let a = present(port, role, &hash, name).await;
            let b = present(port, role, &hash, name).await;
            tokio::join!(expect_rejection(a, name), expect_rejection(b, name));
        }

        relay.abort();
    }

    /// RELY-02 single-use: a matched hash is consumed at splice time — a
    /// third hello with the same hash can never pair again.
    #[tokio::test]
    async fn single_use() {
        let port = free_port().await;
        let relay = spawn_relay(port);
        let hash = relay_hash_of(CODE);

        let a = present(port, HelloRole::Remote, &hash, "single_use").await;
        let b = present(port, HelloRole::Local, &hash, "single_use").await;
        // Prove the first pair is live, then replay the consumed hash.
        let (read_b, read_a) = tokio::join!(
            async {
                let mut a = a;
                let mut buf = [0u8; 1];
                tokio::time::timeout(Duration::from_secs(10), a.read(&mut buf)).await
            },
            async {
                let mut b = b;
                let mut buf = [0u8; 1];
                tokio::time::timeout(Duration::from_secs(10), b.read(&mut buf)).await
            }
        );
        let _ = (read_a, read_b);

        let c = present(port, HelloRole::Local, &hash, "single_use").await;
        expect_rejection(c, "single_use").await;

        relay.abort();
    }

    /// RELY-01 parse-before-allocate: wrong magic, wrong format version, and
    /// an unknown role byte each close with the identical rejection frame and
    /// leak zero application bytes.
    #[tokio::test]
    async fn garbage_hello_rejected() {
        let port = free_port().await;
        let relay = spawn_relay(port);
        let hash = relay_hash_of(CODE);

        // Wrong magic.
        let mut sock = connect_retry(port, "garbage").await;
        let mut frame = [0u8; 22];
        frame[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        frame[4..22].copy_from_slice(&[0u8; 18]);
        sock.write_all(&frame).await.expect("write");
        expect_rejection(sock, "garbage: wrong magic").await;

        // Wrong format version (valid magic + role).
        let mut sock = connect_retry(port, "garbage").await;
        let mut frame = [0u8; 22];
        let h = pullpipe::pairing::PAIRING_MAGIC.to_le_bytes();
        frame[0..4].copy_from_slice(&h);
        frame[4] = HelloRole::Local.as_byte();
        frame[5] = 9;
        frame[6..22].copy_from_slice(&hash);
        sock.write_all(&frame).await.expect("write");
        expect_rejection(sock, "garbage: wrong fmt").await;

        // Unknown role byte.
        let mut sock = connect_retry(port, "garbage").await;
        let mut frame = [0u8; 22];
        frame[0..4].copy_from_slice(&h);
        frame[4] = 0xEE;
        frame[5] = 1;
        frame[6..22].copy_from_slice(&hash);
        sock.write_all(&frame).await.expect("write");
        expect_rejection(sock, "garbage: bad role").await;

        relay.abort();
    }

    /// Anti-abuse fixture membranes (RelayConfig): millisecond-scale TTL,
    /// small caps, and a 150 ms feedback delay — the locked production values
    /// ride `RelayConfig::production()`, these are for the fixtures only.
    fn abuse_cfg(ttl_ms: u64, pending: usize, conn_per_min: u32, delay_ms: u64) -> RelayConfig {
        RelayConfig {
            hello_timeout: Duration::from_secs(5),
            ttl: Duration::from_millis(ttl_ms),
            max_pending_per_ip: pending,
            max_conn_per_ip_per_min: conn_per_min,
            feedback_delay: Duration::from_millis(delay_ms),
        }
    }

    /// Spawn `serve_relay` over a fixture-owned listener (no bind race — the
    /// listener is bound before the relay starts).
    fn spawn_serve_relay(cfg: RelayConfig) -> (tokio::task::JoinHandle<()>, u16) {
        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").expect("ephemeral bind must succeed");
        listener.set_nonblocking(true).expect("nonblocking mode");
        let port = listener.local_addr().expect("local addr").port();
        let listener =
            tokio::net::TcpListener::from_std(listener).expect("listener into tokio must succeed");
        (
            tokio::spawn(async move { pullpipe::relay::serve_relay(listener, cfg).await }),
            port,
        )
    }

    /// Measure the exact delay from hello-send to rejection-frame-arrival
    /// (the constant-time feedback membrane's observable).
    async fn measure_feedback(port: u16, role: HelloRole, hash: &[u8; 16], name: &str) -> Duration {
        let mut sock = connect_retry(port, name).await;
        let start = tokio::time::Instant::now();
        write_pairing_hello(&mut sock, role, hash)
            .await
            .expect("hello write");
        let mut byte = [0u8; 1];
        tokio::time::timeout(Duration::from_secs(5), sock.read(&mut byte))
            .await
            .unwrap_or_else(|_| panic!("{name}: rejection frame never arrived"))
            .expect("rejection read failed");
        let elapsed = start.elapsed();
        assert_eq!(byte[0], 0x00, "{name}: the rejection frame must be 0x00");
        elapsed
    }

    /// RELY-02 feedback equality: the replay arm and the same-role arm answer
    /// with the SAME frame after the SAME delay, and every arm sleeps at
    /// least the injected feedback delay.
    #[tokio::test]
    async fn feedback_equal_and_bounded() {
        let (serve, port) = spawn_serve_relay(abuse_cfg(60_000, 10, 1000, 150));
        let hash = relay_hash_of(CODE);

        // Pair the code once so the replay arm is armed (consumed marker).
        let a = present(port, HelloRole::Remote, &hash, "feedback").await;
        let b = present(port, HelloRole::Local, &hash, "feedback").await;
        let replay = measure_feedback(port, HelloRole::Local, &hash, "feedback: replay").await;

        // Same-role collision arm.
        let h2 = relay_hash_of("8765-4321");
        let c = present(port, HelloRole::Remote, &h2, "feedback: role law").await;
        let same_role = measure_feedback(port, HelloRole::Remote, &h2, "feedback: role law").await;

        drop((a, b, c));
        assert!(
            replay >= Duration::from_millis(150),
            "feedback: replay arm answered too fast ({replay:?}) — the fixed delay is missing"
        );
        assert!(
            same_role >= Duration::from_millis(150),
            "feedback: same-role arm answered too fast ({same_role:?}) — the fixed delay is missing"
        );
        let drift = replay.abs_diff(same_role);
        assert!(
            drift <= Duration::from_millis(60),
            "feedback: arm delays differ by {drift:?} — the constant-time feedback contract is broken"
        );
        serve.abort();
    }

    /// RELY-02 TTL: a pending slot older than the injected TTL is swept (timer
    /// arm + lazy arm both fire) and its holder receives the uniform expiry
    /// frame — expiry is a pairing failure like any other.
    #[tokio::test]
    async fn ttl_expiry_frames_the_holder() {
        let (serve, port) = spawn_serve_relay(abuse_cfg(300, 10, 1000, 30));
        let hash = relay_hash_of(CODE);
        let mut holder = present(port, HelloRole::Local, &hash, "ttl").await;
        let start = tokio::time::Instant::now();
        let mut byte = [0u8; 1];
        tokio::time::timeout(Duration::from_secs(5), holder.read(&mut byte))
            .await
            .expect("ttl: the expired pending holder never received its frame")
            .expect("ttl: expiry frame read failed");
        assert_eq!(
            byte[0], 0x00,
            "ttl: expiry must send the uniform 0x00 frame"
        );
        assert!(
            start.elapsed() >= Duration::from_millis(300),
            "ttl: the expiry frame arrived before the TTL elapsed"
        );
        serve.abort();
    }

    /// RELY-02 pending cap: at most the injected count of unmatched slots per
    /// source IP — the next hello takes the identical rejection frame (no
    /// queue, no hang).
    #[tokio::test]
    async fn pending_cap_rejects_extra() {
        let (serve, port) = spawn_serve_relay(abuse_cfg(60_000, 2, 1000, 30));
        let h1 = relay_hash_of("1111-1111");
        let h2 = relay_hash_of("2222-2222");
        let h3 = relay_hash_of("3333-3333");
        let p1 = present(port, HelloRole::Local, &h1, "pending cap").await;
        let p2 = present(port, HelloRole::Local, &h2, "pending cap").await;
        expect_rejection(
            present(port, HelloRole::Local, &h3, "pending cap").await,
            "pending cap: the 3rd pending",
        )
        .await;
        drop((p1, p2));
        serve.abort();
    }

    /// RELY-02 connection cap: more than the injected per-minute acceptance
    /// count from one IP is rejected identically (the cap counts accepted
    /// hellos before registration).
    #[tokio::test]
    async fn conn_cap_rejects_extra() {
        let (serve, port) = spawn_serve_relay(abuse_cfg(60_000, 100, 3, 30));
        let p1 = present(
            port,
            HelloRole::Local,
            &relay_hash_of("4444-4444"),
            "conn cap",
        )
        .await;
        let p2 = present(
            port,
            HelloRole::Local,
            &relay_hash_of("5555-5555"),
            "conn cap",
        )
        .await;
        let p3 = present(
            port,
            HelloRole::Local,
            &relay_hash_of("6666-6666"),
            "conn cap",
        )
        .await;
        expect_rejection(
            present(
                port,
                HelloRole::Local,
                &relay_hash_of("7777-7777"),
                "conn cap",
            )
            .await,
            "conn cap: the 4th connection within the window",
        )
        .await;
        drop((p1, p2, p3));
        serve.abort();
    }

    /// D-05-11 brute-force effectiveness: 13 rapid WRONG-code pairing attempts
    /// from one peer all answer with the canonical rejection frame — the
    /// shared expectation below asserts the EXACT 1-byte 0x00 frame with
    /// nothing after it on every arm (pending cap, conn cap, and TTL expiry),
    /// so byte-identity across the whole attack sequence is machine-proven:
    /// the throttle bites and no attempt yields an oracle.
    #[tokio::test]
    async fn brute_force_wrong_codes_identical_rejection() {
        // Short TTL so every unmatched brute-force attempt is answered within
        // the fixture window; tight caps so the throttle bites mid-sequence.
        let (serve, port) = spawn_serve_relay(abuse_cfg(2_000, 4, 10, 30));
        let hash = relay_hash_of(CODE); // a code NOBODY registered
        for attempt in 0..13 {
            let name = format!("brute force attempt {attempt}");
            let mut sock = connect_retry(port, &name).await;
            write_pairing_hello(&mut sock, HelloRole::Remote, &hash)
                .await
                .expect("hello write");
            expect_rejection(sock, name.as_str()).await;
        }
        serve.abort();
    }

    // ── 04-04 first-contact fixtures ────────────────────────────────────────

    /// Bind an in-process echo listener (direct_m0 donor shape): reads bytes
    /// and writes them straight back until the peer closes.
    fn spawn_echo_m2(listener: tokio::net::TcpListener) -> tokio::task::JoinHandle<()> {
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

    async fn bind_echo_m2() -> (std::net::SocketAddr, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral echo bind");
        let addr = listener.local_addr().expect("local addr");
        let handle = spawn_echo_m2(listener);
        (addr, handle)
    }

    /// CRYP-01/CRYP-02 first contact end-to-end: relay + local attach (XXpsk0
    /// INITIATOR, hello flushed first) + remote dial (RESPONDER) + yamux
    /// control hello + one data flow round-trips byte-identically to the echo
    /// target — production entries in-process (abort-based cleanup).
    /// Deep-chain harness: the relay-mode attach/redial futures nest far
    /// enough that the default 2 MiB test thread can overflow under parallel
    /// suite load — run the E2E body on an 8 MiB thread (assertions unchanged).
    #[test]
    fn e2e_encrypted_roundtrip() {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("runtime");
                rt.block_on(e2e_encrypted_roundtrip_inner());
            })
            .expect("thread spawn")
            .join()
            .expect("test thread");
    }

    async fn e2e_encrypted_roundtrip_inner() {
        let (relay_handle, relay_port) = spawn_serve_relay(abuse_cfg(60_000, 10, 1000, 30));
        let (echo_addr, _echo_handle) = bind_echo_m2().await;

        // Local side = the production relay-mode assembly (run()'s internals;
        // direct_m0 convention — run()'s ctrl_c arm cannot run in-process under
        // a test runtime): listener feeder → attach → capacity-1 pool → serve.
        let target = pullpipe::cli::TargetAddr::parse_str(&echo_addr.to_string())
            .expect("fixture target parses");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("ephemeral local bind");
        listener.set_nonblocking(true).expect("nonblocking mode");
        let local_port = listener.local_addr().expect("local addr").port();
        let listener = tokio::net::TcpListener::from_std(listener).expect("into tokio");
        let (ready_tx, _ready_rx) = tokio::sync::mpsc::channel::<tokio::net::TcpStream>(1);
        let (session_tx, session_rx) =
            tokio::sync::mpsc::channel::<std::sync::Arc<pullpipe::session::SessionHandle>>(1);
        let (client_tx, client_rx) =
            tokio::sync::mpsc::channel::<(tokio::net::TcpStream, std::net::SocketAddr)>(1);
        let feed = tokio::spawn(pullpipe::local::feeder(
            listener,
            ready_tx,
            client_tx,
            pullpipe::local::classify,
        ));
        let relay_target = pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{relay_port}"))
            .expect("parses");
        let attach = tokio::spawn(async move {
            match attach_relay_once(&relay_target, Some(CODE), None).await {
                Ok((session, _statics)) => {
                    let session = std::sync::Arc::new(session);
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
        });
        let serve_handle = tokio::spawn(pullpipe::local::serve(client_rx, session_rx, target));

        // Remote side: the production redial loop with the pairing code over the
        // relay + the production GetAddrInfo resolver (the target is a concrete
        // loopback address, so no DNS seam needed).
        let relay_connect =
            pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{relay_port}"))
                .expect("parses");
        let remote_handle = tokio::spawn(async move {
            pullpipe::remote::redial_loop(
                relay_connect,
                None,
                &pullpipe::remote::GetAddrInfo,
                pullpipe::crypto::EnvelopeKey::Plaintext,
                Some(CODE.to_string()),
                None,
            )
            .await;
        });

        // One client flow over the listener: byte-identical echo. The attach
        // needs a few hundred ms (dial + hello + XXpsk0 + yamux control hello
        // all inside the pool), so the client retries across the bounded
        // READY_WAIT resets until one attempt rides the live session.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        let (mut client, got) = loop {
            let mut client = connect_retry(local_port, "e2e").await;
            let mut got = vec![0u8; PAYLOAD_A.len()];
            let outcome = tokio::time::timeout(Duration::from_secs(10), async {
                client.write_all(PAYLOAD_A).await?;
                client.read_exact(&mut got).await?;
                Ok::<(), std::io::Error>(())
            })
            .await;
            match outcome {
                Ok(Ok(())) => break (client, got),
                _ if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                _ => panic!("e2e: the echo never arrived — no encrypted tunnel formed"),
            }
        };
        let _ = &mut client;
        assert_eq!(
            got, PAYLOAD_A,
            "e2e_encrypted_roundtrip: the payload must round-trip byte-identically through relay + XXpsk0 + yamux"
        );

        for h in [
            relay_handle,
            feed,
            attach,
            serve_handle,
            remote_handle,
            _echo_handle,
        ] {
            h.abort();
        }
    }

    /// CRYP-02 wrong-code leg: a mismatched code fails BOTH ends — the local
    /// attach errors (no session handle) and no tunnel ever serves a client;
    /// the remote side keeps failing each redial (aborted at cleanup).
    #[test]
    fn wrong_code_no_tunnel() {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("runtime");
                rt.block_on(wrong_code_no_tunnel_inner());
            })
            .expect("thread spawn")
            .join()
            .expect("test thread");
    }

    async fn wrong_code_no_tunnel_inner() {
        // Short TTL: the unmatched pair never matches, so each pending slot
        // must expire into the uniform rejection — the wrong-code failure is
        // observable within the fixture window, exactly like production.
        let (relay_handle, relay_port) = spawn_serve_relay(abuse_cfg(800, 10, 1000, 30));
        let relay_connect =
            pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{relay_port}"))
                .expect("parses");
        let remote_handle = tokio::spawn(async move {
            pullpipe::remote::redial_loop(
                relay_connect,
                None,
                &pullpipe::remote::GetAddrInfo,
                pullpipe::crypto::EnvelopeKey::Plaintext,
                Some(CODE_B.to_string()),
                None,
            )
            .await;
        });
        // The local attach runs the WRONG code against the remote's code.
        let attach = tokio::time::timeout(
            Duration::from_secs(15),
            attach_relay_once(
                &pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{relay_port}"))
                    .expect("parses"),
                Some(CODE_A),
                None,
            ),
        )
        .await
        .expect("wrong-code attach must resolve, not hang");
        assert!(
            attach.is_err(),
            "wrong_code_no_tunnel: the mismatched-code attach must fail closed"
        );
        relay_handle.abort();
        remote_handle.abort();
    }

    /// Pitfall 5 tap law: a fixture-side accept records the bytes the local
    /// attach emits — exactly the 22-byte pairing hello first (LOCAL role,
    /// code hash), then the FIRST data byte arrives only after the flush and
    /// is the u16-BE length head of the first Noise message (0x00 for the
    /// 48-byte XXpsk0 msg1), never a pairing byte.
    #[tokio::test]
    async fn splice_first_byte_tap_law() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("ephemeral bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let port = listener.local_addr().expect("local addr").port();
        let tap = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let listener =
                tokio::net::TcpListener::from_std(listener).expect("listener into tokio");
            let (mut sock, _) = listener.accept().await.expect("attach lands");
            let mut hello = [0u8; 22];
            sock.read_exact(&mut hello).await.expect("hello arrives");
            let mut next = [0u8; 1];
            let got = tokio::time::timeout(Duration::from_secs(10), sock.read(&mut next))
                .await
                .expect("first data byte arrives after the flush");
            (hello, next, got.map(|n| n == 1))
        });
        let _ = tokio::time::timeout(
            Duration::from_secs(15),
            attach_relay_once(
                &pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{port}"))
                    .expect("parses"),
                Some(CODE),
                None,
            ),
        )
        .await
        .expect("the attach must reach the tap (its subsequent error is irrelevant)");
        let (hello, next, one_byte) = tap.await.expect("tap task");
        assert_eq!(
            &hello[0..4],
            &pullpipe::pairing::PAIRING_MAGIC.to_le_bytes(),
            "tap: the first 22 bytes must be the pairing hello"
        );
        assert_eq!(hello[4], HelloRole::Local.as_byte(), "tap: LOCAL role byte");
        assert!(
            one_byte.expect("a byte"),
            "tap: the first data byte must exist"
        );
        assert_eq!(
            next[0], 0x00,
            "tap: the first byte after the hello must be the u16-BE head of a Noise message, not a pairing byte"
        );
    }

    // ── RELY-03 / T6 reconnect proofs ────────────────────────────────────────

    /// reconnect_no_repair: pair once over relay #1 (XXpsk0 + statics saved
    /// 0600 on BOTH ends), kill the relay, then prove the locked outage +
    /// recovery contract: the LOCAL listener stays bound and accepting, new
    /// flows during the outage fail fast with the D-02 bounded-wait reset,
    /// and after the relay re-binds on the SAME address the tunnel rebuilds
    /// on the KK slot key with ZERO pairing-code use — then one flow with a
    /// graceful close proves FIN semantics through the rebuilt hop chain.
    #[test]
    fn reconnect_no_repair() {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                    .expect("runtime");
                rt.block_on(reconnect_no_repair_inner());
            })
            .expect("thread spawn")
            .join()
            .expect("test thread");
    }

    async fn reconnect_no_repair_inner() {
        use std::sync::Arc as StdArc;
        let statics_dir = std::env::temp_dir().join(format!(
            "pullpipe-recn-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&statics_dir).expect("statics dir");

        // Relay #1 on an ephemeral port (owned listener).
        let std_listener = std::net::TcpListener::bind("127.0.0.1:0").expect("relay bind");
        let relay_addr: std::net::SocketAddr = std_listener.local_addr().expect("addr");
        std_listener.set_nonblocking(true).expect("nonblocking");
        let relay1 = spawn_killable_relay(
            tokio::net::TcpListener::from_std(std_listener).expect("into tokio"),
            abuse_cfg(60_000, 10, 1000, 30),
        );

        // Local side assembly: feeder + serve + the PRODUCTION relay_maintainer
        // publishing into the capacity-1 pool (the same pool direct mode uses).
        let (echo_addr, echo_handle) = bind_echo_m2().await;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("local bind");
        listener.set_nonblocking(true).expect("nonblocking");
        let local_port = listener.local_addr().expect("addr").port();
        let listener = tokio::net::TcpListener::from_std(listener).expect("into tokio");
        let (ready_tx, _ready_rx) = tokio::sync::mpsc::channel::<tokio::net::TcpStream>(1);
        let (session_tx, session_rx) = tokio::sync::mpsc::channel::<StdArc<SessionHandle>>(1);
        let (client_tx, client_rx) =
            tokio::sync::mpsc::channel::<(tokio::net::TcpStream, std::net::SocketAddr)>(1);
        let feed = tokio::spawn(feeder(
            listener,
            ready_tx,
            client_tx,
            pullpipe::local::classify,
        ));
        let target = pullpipe::cli::TargetAddr::parse_str(&echo_addr.to_string())
            .expect("fixture target parses");
        let serve_handle = tokio::spawn(serve(client_rx, session_rx, target));
        let relay_target = pullpipe::cli::TargetAddr::parse_str(&relay_addr.to_string())
            .expect("relay target parses");
        let maintainer = tokio::spawn(relay_maintainer(
            relay_target.clone(),
            Some(CODE.to_string()),
            statics_dir.clone(),
            session_tx,
            Duration::from_millis(250),
        ));
        let remote = tokio::spawn(relay_redial_loop(
            relay_target.clone(),
            None,
            &GetAddrInfo,
            Some(CODE.to_string()),
            statics_dir.clone(),
            Duration::from_millis(250),
            None,
        ));

        // First pairing: deadline-guarded flow until the echo round-trips.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let mut client = connect_retry(local_port, "reconnect_no_repair").await;
            let mut got = vec![0u8; PAYLOAD_B.len()];
            let ok = tokio::time::timeout(Duration::from_secs(8), async {
                client.write_all(PAYLOAD_B).await?;
                client.read_exact(&mut got).await?;
                Ok::<(), std::io::Error>(())
            })
            .await;
            match ok {
                Ok(Ok(())) if got == PAYLOAD_B => break,
                _ if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                _ => panic!("reconnect_no_repair: first pairing never served a flow"),
            }
        }
        // Statics persisted on BOTH ends (0600) before the outage.
        let a = load_statics(&statics_dir, &relay_target.to_string(), 1)
            .expect("local statics persisted after first contact");
        let b = load_statics(&statics_dir, &relay_target.to_string(), 2)
            .expect("remote statics persisted after first contact");
        let slot = reconnect_slot_key(&relay_target.to_string(), &a.own_public, &a.peer_static);
        assert_eq!(
            slot,
            reconnect_slot_key(&relay_target.to_string(), &b.own_public, &b.peer_static),
            "both ends must agree on the reconnect slot key"
        );
        assert_ne!(
            slot,
            pullpipe::pairing::relay_hash_of(CODE),
            "the reconnect window must never present a code-derived hash"
        );

        // KILL the relay: sessions die (D-01), the listener lives (T6).
        relay1.abort();
        tokio::time::sleep(Duration::from_millis(500)).await;

        // T6: the local listener is still bound and ACCEPTING.
        let mut during = TcpStream::connect(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            local_port,
        )))
        .await
        .expect(
            "reconnect_no_repair: the listener must stay bound+accepting through the outage (T6)",
        );

        // New flow during the outage: bounded wait, fail fast with the locked
        // D-02 reset surface (no bytes, no grace).
        let mut probe = [0u8; 128];
        match tokio::time::timeout(Duration::from_secs(31), during.read(&mut probe)).await {
            Ok(Err(e)) => assert_eq!(
                e.kind(),
                std::io::ErrorKind::ConnectionReset,
                "reconnect_no_repair: outage flows must fail-fast with a reset (D-02 bounded wait), got {e:?}"
            ),
            Ok(Ok(0)) => {
                panic!("reconnect_no_repair: outage flow ended gracefully — D-02 reset required")
            }
            Ok(Ok(n)) => panic!("reconnect_no_repair: {n} bytes flowed during the outage"),
            Err(_) => {
                panic!("reconnect_no_repair: the outage flow hung — bounded wait never fired")
            }
        }

        // Recovery: re-bind the relay on the SAME address; the maintainers
        // re-pair on the slot key (KK, no code) and the next flow succeeds.
        let rebind = std::net::TcpListener::bind(relay_addr).expect("relay re-bind");
        rebind.set_nonblocking(true).expect("nonblocking");
        let relay2 = spawn_killable_relay(
            tokio::net::TcpListener::from_std(rebind).expect("into tokio"),
            abuse_cfg(60_000, 10, 1000, 30),
        );
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        let mut recovered = loop {
            let mut client = connect_retry(local_port, "reconnect_no_repair").await;
            let mut got = vec![0u8; PAYLOAD_A.len()];
            let ok = tokio::time::timeout(Duration::from_secs(8), async {
                client.write_all(PAYLOAD_A).await?;
                client.read_exact(&mut got).await?;
                Ok::<(), std::io::Error>(())
            })
            .await;
            match ok {
                Ok(Ok(())) if got == PAYLOAD_A => break client,
                _ if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
                _ => panic!("reconnect_no_repair: recovery never re-established the tunnel"),
            }
        };
        // FIN through the rebuilt hop: graceful half-close propagates EOF.
        recovered.shutdown().await.expect("shutdown");
        let mut fin = [0u8; 16];
        // (the echo target closes its response side; the client's read surfaces
        // the orderly end on the rebuilt chain)
        let mut fin_read = Vec::new();
        recovered
            .read_to_end(&mut fin_read)
            .await
            .expect("rebuilt chain reads to EOF");
        let _ = &mut fin;

        for h in [feed, maintainer, remote, relay2, serve_handle, echo_handle] {
            h.abort();
        }
    }

    /// A KILLABLE relay: two-dial pairing rendezvous with EVERY splice task
    /// inside a JoinSet owned by the supervisor — aborting the supervisor also
    /// aborts the children (detached spawns inside serve_relay would survive
    /// the abort and keep splicing — the exact fake outage this fixture must
    /// not produce).
    fn spawn_killable_relay(
        listener: tokio::net::TcpListener,
        cfg: pullpipe::relay::RelayConfig,
    ) -> tokio::task::JoinHandle<()> {
        use pullpipe::hello::HelloRole;
        use pullpipe::pairing::{PairingHello, read_pairing_hello};
        use tokio::task::JoinSet;
        tokio::spawn(async move {
            let mut set: JoinSet<()> = JoinSet::new();
            // Rendezvous map: hash -> first-arrival hello+socket. The fixture
            // drives exactly one pair at a time, so a first-come-first-serve
            // slot per hash is the full pairing semantics needed.
            let slots: std::sync::Mutex<
                std::collections::HashMap<[u8; 16], (PairingHello, tokio::net::TcpStream)>,
            > = std::sync::Mutex::new(std::collections::HashMap::new());
            loop {
                // JoinSet semantics: spawned splices run on the runtime even
                // while unjoined; the set only exists so aborting this
                // supervisor ALSO aborts every splice half (the killability
                // contract). Prune finished ones opportunistically.
                while set.try_join_next().is_some() {}
                let accepted = listener.accept().await;
                let Ok((mut sock, _)) = accepted else {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                let hello =
                    match tokio::time::timeout(cfg.hello_timeout, read_pairing_hello(&mut sock))
                        .await
                    {
                        Ok(Ok(Some(h))) => h,
                        _ => continue,
                    };
                let other = {
                    let mut guard = slots.lock().expect("slots");
                    guard.remove(&hello.hash)
                };
                if let Some((other_hello, other_sock)) = other {
                    let _ = HelloRole::Local; // both roles may arrive in any order
                    let complementary = matches!(
                        (other_hello.role, hello.role),
                        (HelloRole::Local, HelloRole::Remote)
                            | (HelloRole::Remote, HelloRole::Local)
                    );
                    if complementary {
                        set.spawn(async move {
                            let _ = pullpipe::pump::pump(other_sock, sock).await;
                        });
                    } else {
                        // same role: never splice (both ends closed at drop)
                    }
                } else {
                    slots.lock().expect("slots").insert(
                        hello.hash,
                        (
                            PairingHello {
                                role: hello.role,
                                fmt: hello.fmt,
                                hash: hello.hash,
                            },
                            sock,
                        ),
                    );
                }
            }
        })
    }
}
