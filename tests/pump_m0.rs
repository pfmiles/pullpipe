//! TRSP-02/03/04 pump-contract fixtures, in-process #[tokio::test] over real
//! 127.0.0.1 socket pairs: half-close keeps the reverse flow (T1), graceful FIN
//! and the socket2-forced RST stay observably distinct in one portable assertion
//! shape with no cfg branches (T2, D-07), the hello codec round-trips and rejects
//! every malformed frame without dialing or oversized allocation (Pitfall 7), and
//! configure_tcp is machine-proven as the only no-delay call site in src/.
//! Windows-safe by construction (Pitfall 6): deadline-guarded waits, one bounded
//! std closure thread, no shell assumptions, no cfg branches (D-07).

use std::io::{ErrorKind, Write};
use std::time::Duration;

use socket2::SockRef;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use pullpipe::pump::{
    CloseReason, HELLO_VERSION, MAX_TARGET_LEN, configure_tcp, pump, read_hello, write_hello,
};

mod pump_m0 {
    use super::*;

    /// A fresh 127.0.0.1 socket pair: (writer, reader) dialed and accepted halves.
    async fn hello_pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let writer = TcpStream::connect(addr).await.unwrap();
        let (reader, _) = listener.accept().await.unwrap();
        (writer, reader)
    }

    /// A well-framed hello carrying `payload` (version 1 + u16-BE length).
    fn frame_with(payload: &[u8]) -> Vec<u8> {
        let mut frame = Vec::with_capacity(3 + payload.len());
        frame.push(HELLO_VERSION);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        frame.extend_from_slice(payload);
        frame
    }

    /// socket2 semantics: Apple rides SO_LINGER_SEC; Duration::ZERO ⇒ the close
    /// emits a real RST — the D-08 cross-OS reset (RESEARCH Example 6).
    fn abrupt_close(conn: std::net::TcpStream) {
        SockRef::from(&conn)
            .set_linger(Some(Duration::ZERO))
            .unwrap();
        drop(conn);
    }

    /// TRSP-02 (T1): the client writes a request then half-closes the write
    /// direction; the target still receives every request byte AND the propagated
    /// EOF while the flow runs, then answers and closes; the client reads every
    /// response byte to EOF. copy_bidirectional's documented semantics under test —
    /// not a hand-rolled loop — with both byte directions and Graceful in the
    /// report.
    #[tokio::test]
    async fn t1_halfclose() {
        let client_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client_addr = client_listener.local_addr().unwrap();
        let target_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let target_addr = target_listener.local_addr().unwrap();

        // Test-side handles dial in; the accepted sockets are the pump's legs.
        let mut client = TcpStream::connect(client_addr).await.unwrap();
        let (client_leg, _) = client_listener.accept().await.unwrap();
        let mut target = TcpStream::connect(target_addr).await.unwrap();
        let (target_leg, _) = target_listener.accept().await.unwrap();

        let request = b"PULLPIPE-t1-request|0123456789";
        let response = b"PULLPIPE-t1-response|9876543210|0123456789";

        let pump_task = tokio::spawn(pump(client_leg, target_leg));

        // Client: full request, then half-close the write direction (T1 trigger).
        client.write_all(request).await.unwrap();
        client.shutdown().await.unwrap();

        // Target: still receives every request byte, then the propagated EOF — the
        // mid-flow shutdown(WR) proof, not just an end-of-flow close.
        let mut got_request = vec![0u8; request.len()];
        target.read_exact(&mut got_request).await.unwrap();
        assert_eq!(got_request, request);
        let mut probe = [0u8; 1];
        assert_eq!(
            target.read(&mut probe).await.unwrap(),
            0,
            "write half-close must reach the target while the flow runs"
        );

        // Target answers and closes; the reverse flow must survive the client EOF.
        target.write_all(response).await.unwrap();
        drop(target); // graceful close (FIN) — response flushed by write_all

        let mut got_response = Vec::new();
        client.read_to_end(&mut got_response).await.unwrap();
        assert_eq!(got_response, response, "every response byte to EOF");

        let report = pump_task.await.unwrap();
        assert_eq!(report.client_to_target as usize, request.len());
        assert_eq!(report.target_to_client as usize, response.len());
        assert!(
            matches!(report.reason, CloseReason::Graceful),
            "double EOF closes Graceful, got {:?}",
            report.reason
        );
    }

    /// TRSP-03 (T2): graceful close ⇒ read Ok(0); socket2-forced RST ⇒ read Err
    /// with ErrorKind::ConnectionReset. One portable assertion shape, no cfg
    /// branches (D-07).
    #[tokio::test]
    async fn t2_fin_vs_rst() {
        // Graceful leg: a normal close surfaces as EOF — read yields Ok(0).
        {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let remote = TcpStream::connect(addr).await.unwrap();
            let (mut local, _) = listener.accept().await.unwrap();
            drop(remote); // graceful FIN, nothing pending
            let mut byte = [0u8; 1];
            let n = local
                .read(&mut byte)
                .await
                .expect("graceful close reads without error");
            assert_eq!(n, 0, "graceful close must read Ok(0) — EOF, not an error");
        }

        // RST leg: the peer sends a marker; it then WAITS for our drain-ack to
        // arrive WITHOUT consuming it (MSG_PEEK), and only then aborts. The
        // unread ack byte is what forces the abortive reset: an SO_LINGER(0)
        // close with nothing pending degrades to a graceful FIN on all three
        // OSes (the 2026-12-01 3-OS CI red disproved the earlier "no unread
        // data when the RST lands" ordering — fully-drained close ⇒ FIN ⇒ read
        // Ok(0)). With one byte deliberately left unread, close() discards it
        // and the stack emits a real RST: deterministic, no cfg branches (D-07).
        {
            let std_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = std_listener.local_addr().unwrap();
            let peer = std::thread::spawn(move || {
                let mut conn = std::net::TcpStream::connect(addr).unwrap();
                conn.write_all(b"rst-marker").unwrap();
                // Wait until the local drain-ack arrives, WITHOUT consuming it —
                // MSG_PEEK proves delivery and leaves the byte pending so the
                // linger-0 close below has unread data to discard (⇒ real RST).
                let mut probe = [std::mem::MaybeUninit::uninit(); 1];
                let n = SockRef::from(&conn)
                    .peek(&mut probe)
                    .expect("the local drain-ack must arrive before the reset");
                // IN-06: peek must observe the ack — an EOF-satisfied peek
                // would mean the reset fired without the ack, and the test
                // would be passing on coincidence.
                assert_eq!(n, 1, "MSG_PEEK must observe the single drain-ack byte");
                abrupt_close(conn);
            });
            let (accepted, _) = std_listener.accept().unwrap();
            accepted.set_nonblocking(true).unwrap();
            let mut local = tokio::net::TcpStream::from_std(accepted).unwrap();

            let mut marker = [0u8; 10]; // b"rst-marker".len()
            tokio::time::timeout(Duration::from_secs(5), local.read_exact(&mut marker))
                .await
                .expect("marker read must complete within 5 s")
                .unwrap();
            assert_eq!(&marker, b"rst-marker");

            // Confirm the drain to the peer; it peeks this byte, then aborts
            // with it still unread.
            local.write_all(b"A").await.unwrap();

            // The forced RST surfaces with exactly ErrorKind::ConnectionReset (D-07).
            let mut byte = [0u8; 1];
            let err = tokio::time::timeout(Duration::from_secs(5), local.read(&mut byte))
                .await
                .expect("the reset must arrive within the window")
                .expect_err("a forced RST must read as an error, not Ok");
            assert_eq!(
                err.kind(),
                ErrorKind::ConnectionReset,
                "RST reads ConnectionReset on every OS (D-07)"
            );
            peer.join().unwrap();
        }
    }

    /// Pattern 2 / Pitfall 7: the target string round-trips verbatim; every
    /// malformed frame yields Ok(None) promptly with the connector still usable
    /// (a valid frame round-trips immediately after) — no panic, and the
    /// header-only rejection cases prove no oversized allocation is ever
    /// attempted (a wrong read would stall and trip the deadline).
    #[tokio::test]
    async fn hello_roundtrip() {
        // Happy path over a real pair.
        {
            let (mut writer, mut reader) = hello_pair().await;
            write_hello(&mut writer, "db.internal:5432").await.unwrap();
            let got = tokio::time::timeout(Duration::from_secs(5), read_hello(&mut reader))
                .await
                .expect("hello read must be prompt")
                .unwrap();
            assert_eq!(got.as_deref(), Some("db.internal:5432"));
        }

        // Crafted rejections. For the header-failure cases only the 3 header bytes
        // are sent: a reader that skipped validation and tried to allocate would
        // stall on a payload that never arrives.
        let cases: Vec<(Vec<u8>, &str)> = vec![
            (vec![2, 0, 3], "version byte 2"),
            (vec![1, 0, 0], "length 0"),
            (
                vec![1, 2, 1],
                "length 513 (header only — a bad reader would stall)",
            ),
            (vec![1, 0, 3, 0xFF, 0xFE, 0xFD], "undecodable UTF-8 payload"),
            (
                frame_with(b"nocolon"),
                "payload failing TargetAddr::parse_str",
            ),
        ];
        for (bytes, case) in cases {
            let (mut writer, mut reader) = hello_pair().await;
            writer.write_all(&bytes).await.unwrap();
            let r = tokio::time::timeout(Duration::from_secs(2), read_hello(&mut reader))
                .await
                .unwrap_or_else(|_| {
                    panic!("rejection ({case}) must be prompt — never a blocked read")
                });
            assert!(
                r.is_ok() && r.unwrap().is_none(),
                "({case}) must yield Ok(None)"
            );
            // Connector still usable: a valid frame round-trips right after.
            write_hello(&mut writer, "db.internal:5432").await.unwrap();
            let ok = read_hello(&mut reader).await.unwrap();
            assert_eq!(
                ok.as_deref(),
                Some("db.internal:5432"),
                "connector must stay usable after ({case})"
            );
        }

        // WR-01: an over-long target is an Err(InvalidInput) from the WRITE side,
        // never a panic — the release-only gap (debug_assert! vanished) is closed
        // by the real gate matching the read-side MAX_TARGET_LEN cap.
        {
            let (mut writer, _reader) = hello_pair().await;
            let long_target = "a".repeat(MAX_TARGET_LEN + 1);
            let err = write_hello(&mut writer, &long_target)
                .await
                .expect_err("an over-long target must be rejected, never written");
            assert_eq!(
                err.kind(),
                ErrorKind::InvalidInput,
                "over-long target must error with InvalidInput in every profile"
            );
            // Exactly MAX_TARGET_LEN still round-trips (the cap is inclusive).
            write_hello(&mut writer, &"b".repeat(MAX_TARGET_LEN))
                .await
                .expect("a MAX_TARGET_LEN target must write");
        }
    }

    /// TRSP-04 (T3), two halves. (a) Behavioral: configure_tcp on both sockets of
    /// a real pair, then the option must actually be enabled on each (accepted
    /// sockets inherit nothing). (b) Structural: the one-helper contract — pump.rs
    /// is the only file in src/ that names the call. Needles are concatenated so
    /// this guard never matches its own source (src/policy.rs:124-136 pattern).
    #[tokio::test]
    async fn nodelay_helper() {
        // (a) Behavioral.
        {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let dialed = TcpStream::connect(addr).await.unwrap();
            let (accepted, _) = listener.accept().await.unwrap();
            configure_tcp(&dialed).unwrap();
            configure_tcp(&accepted).unwrap();
            for sock in [dialed, accepted] {
                let std_sock = sock.into_std().unwrap();
                assert!(
                    SockRef::from(&std_sock).tcp_nodelay().unwrap(),
                    "configure_tcp must enable no-delay on every socket of the pair"
                );
            }
        }

        // (b) Structural.
        {
            let token = ["set_", "nodelay"].concat();
            let pump_src =
                std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/pump.rs"))
                    .unwrap();
            assert!(
                pump_src.contains(&token),
                "src/pump.rs must contain the single {} call (TRSP-04)",
                token
            );
            let src_dir = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap();
            for entry in src_dir {
                let path = entry.unwrap().path();
                if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                if path.file_name().and_then(|f| f.to_str()) == Some("pump.rs") {
                    continue;
                }
                let other = std::fs::read_to_string(&path).unwrap();
                assert!(
                    !other.contains(&token),
                    "{} must stay free of the {} literal — one-helper contract (TRSP-04)",
                    path.display(),
                    token
                );
            }
        }
    }
}
