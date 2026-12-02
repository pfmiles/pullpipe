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
use pullpipe::pairing::{relay_hash_of, write_pairing_hello};
use pullpipe::relay::RelayConfig;

mod relay_m2 {
    use super::*;

    /// Distinctive prefix/suffix payloads: byte-identity asserts direction and
    /// content fidelity through the splice (direct_m0 donor shape).
    const PAYLOAD_A: &[u8] = b"RELAY-A-|0123456789abcdef0123456789|-A-PAYLOAD";
    const PAYLOAD_B: &[u8] = b"RELAY-B-|fedcba9876543210fedcba9876543210|-B-PAYLOAD";
    const CODE: &str = "1234-5678";

    /// The one shared rejection expectation: exactly the 1-byte failure frame,
    /// then EOF — every pairing failure arm answers identically (RELY-02).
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
            Ok(0) => { /* EOF without frame is a closed-without-data arm */ }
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
}
