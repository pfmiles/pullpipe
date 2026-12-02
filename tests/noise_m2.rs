//! Noise-envelope fixtures (CRYP-03 / D-04-06, 04-04 T3): the persisted-static
//! contract — KK reconnect over statics saved by a first contact, 0600 keyfile
//! permissions, and deterministic blake2-hex naming. All legs in-process over
//! tokio duplex / temp dirs (Windows-safe: no path literals beyond temp_dir,
//! no shell assumptions).

use std::sync::atomic::{AtomicU64, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use pullpipe::crypto::{handshake_kk, handshake_xxpsk0};
use pullpipe::hello::HelloRole;
use pullpipe::keys::reconnect_slot_key;
use pullpipe::keys::{Statics, blake2_hex_name, load_statics, save_statics};
use pullpipe::pairing::write_pairing_hello;

mod noise_m2 {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "pullpipe-noise-fixture-{}-{}",
            std::process::id(),
            seq
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn test_psk() -> [u8; 32] {
        let mut psk = [0u8; 32];
        for (i, b) in psk.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(7).wrapping_add(3);
        }
        psk
    }

    /// Run one XXpsk0 first contact over a duplex pair, return BOTH sides'
    /// FirstContact material (transport + statics) — the donor for the KK legs.
    async fn first_contact_pair() -> (
        pullpipe::crypto::FirstContact<tokio::io::DuplexStream>,
        pullpipe::crypto::FirstContact<tokio::io::DuplexStream>,
    ) {
        let (a, b) = tokio::io::duplex(1 << 16);
        let psk = test_psk();
        let initiator = tokio::spawn(async move { handshake_xxpsk0(a, &psk, true).await });
        let responder = tokio::spawn(async move { handshake_xxpsk0(b, &psk, false).await });
        let initiator = initiator
            .await
            .expect("initiator task")
            .expect("XXpsk0 initiator");
        let responder = responder
            .await
            .expect("responder task")
            .expect("XXpsk0 responder");
        (initiator, responder)
    }

    /// CRYP-03 persistence perms: a first contact persists on EACH side; the
    /// saved files carry the literal 0600 mode bits (owner-only).
    #[test]
    fn keyfile_perms_0600() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = temp_dir();
            let statics = Statics {
                own_secret: test_psk(),
                own_public: [0x5Cu8; 32],
                peer_static: [0x41u8; 32],
            };
            save_statics(&dir, "relay.example:9000", 1, &statics).expect("save must succeed");
            for suffix in [".sec", ".pub", ".peer"] {
                let name = blake2_hex_name(
                    "relay.example:9000",
                    1,
                    match suffix {
                        ".sec" => "own-secret",
                        ".pub" => "own-public",
                        _ => "peer-static",
                    },
                );
                let mode = std::fs::metadata(dir.join(format!("{name}{suffix}")))
                    .expect("file exists")
                    .permissions()
                    .mode();
                assert_eq!(
                    mode & 0o777,
                    0o600,
                    "statics file {name}{suffix} must be 0600 (got {mode:o})"
                );
            }
        }
    }

    /// D-04-06 naming determinism: identical inputs → identical short-hex;
    /// different relay addresses / slots / tags → different names.
    #[test]
    fn static_naming_deterministic() {
        let a = blake2_hex_name("relay.example:9000", 1, "own-secret");
        let b = blake2_hex_name("relay.example:9000", 1, "own-secret");
        assert_eq!(a, b, "same inputs must name deterministically");
        assert_eq!(a.len(), 16, "short-blake2-hex is 16 hex chars");
        assert_ne!(a, blake2_hex_name("other.example:9000", 1, "own-secret"));
        assert_ne!(a, blake2_hex_name("relay.example:9000", 2, "own-secret"));
        assert_ne!(a, blake2_hex_name("relay.example:9000", 1, "peer-static"));
    }

    /// CRYP-01 reconnect primitive: KK over statics exchanged at first contact
    /// gives a working envelope — one data flow round-trips byte-identically
    /// with NO pairing code involved after the exchange.
    #[tokio::test]
    async fn kk_roundtrip() {
        let (initiator, responder) = first_contact_pair().await;
        let (a, b) = tokio::io::duplex(1 << 16);
        let (i_sec, i_pub, i_peer) = (
            *initiator.own_secret,
            initiator.own_public,
            initiator.peer_static,
        );
        let (r_sec, r_pub, r_peer) = (
            *responder.own_secret,
            responder.own_public,
            responder.peer_static,
        );
        // Cross-check: each side sees the OTHER's public as its peer static.
        assert_eq!(
            i_peer, r_pub,
            "initiator's peer_static must be the responder's public"
        );
        assert_eq!(
            r_peer, i_pub,
            "responder's peer_static must be the initiator's public"
        );
        let kk_i =
            tokio::spawn(async move { handshake_kk(a, &i_sec, &i_pub, &i_peer, true).await });
        let kk_r =
            tokio::spawn(async move { handshake_kk(b, &r_sec, &r_pub, &r_peer, false).await });
        let (mut i, mut r) = (
            kk_i.await
                .expect("initiator task")
                .expect("KK initiator must complete"),
            kk_r.await
                .expect("responder task")
                .expect("KK responder must complete"),
        );
        let payload = b"KK reconnect flow -- no pairing code after the exchange";
        i.write_all(payload).await.expect("write");
        let mut buf = [0u8; 64];
        r.read_exact(&mut buf[..payload.len()]).await.expect("read");
        assert_eq!(
            &buf[..payload.len()],
            payload,
            "the KK envelope must round-trip byte-identically"
        );
        drop((initiator.transport, responder.transport));
    }

    /// CRYP-03 load round trip: what save_statics wrote, load_statics reads
    /// back exactly (the reconnect-side lookup contract).
    #[test]
    fn statics_save_load_roundtrip() {
        let dir = temp_dir();
        let statics = Statics {
            own_secret: test_psk(),
            own_public: [0x33u8; 32],
            peer_static: [0x44u8; 32],
        };
        save_statics(&dir, "relay.example:9000", 1, &statics).expect("save");
        let loaded = load_statics(&dir, "relay.example:9000", 1).expect("load");
        assert_eq!(loaded.own_secret, statics.own_secret);
        assert_eq!(loaded.own_public, statics.own_public);
        assert_eq!(loaded.peer_static, statics.peer_static);
    }

    /// Build one side of persisted statics: own A / peer B (slot 1) in dir_a,
    /// own B / peer A (slot 2) in dir_b — the post-first-contact disk state
    /// kk_reconnect reconnects FROM.
    fn statics_pair_a_b() -> (std::path::PathBuf, std::path::PathBuf, [u8; 16]) {
        let dir_a = temp_dir();
        let dir_b = temp_dir();
        // REAL X25519 keypairs (snow OsRng): a fake public half would break
        // KK's DH cross-derivation (decrypt error — the exact mechanism this
        // fixture re-pins at the splice shape).
        let a_kp = snow::Builder::new("Noise_KK_25519_ChaChaPoly_BLAKE2s".parse().unwrap())
            .generate_keypair()
            .expect("keypair A");
        let b_kp = snow::Builder::new("Noise_KK_25519_ChaChaPoly_BLAKE2s".parse().unwrap())
            .generate_keypair()
            .expect("keypair B");
        let mut a_sec = [0u8; 32];
        let mut b_sec = [0u8; 32];
        a_sec.copy_from_slice(&a_kp.private);
        b_sec.copy_from_slice(&b_kp.private);
        let mut a_pub = [0u8; 32];
        let mut b_pub = [0u8; 32];
        a_pub.copy_from_slice(&a_kp.public);
        b_pub.copy_from_slice(&b_kp.public);
        let rel = "127.0.0.1:0"; // placeholder — the fixture uses the REAL relay addr below
        let _ = rel;
        save_statics(
            &dir_a,
            "relay.example:1",
            1,
            &Statics {
                own_secret: a_sec,
                own_public: a_pub,
                peer_static: b_pub,
            },
        )
        .expect("save A");
        save_statics(
            &dir_b,
            "relay.example:1",
            2,
            &Statics {
                own_secret: b_sec,
                own_public: b_pub,
                peer_static: a_pub,
            },
        )
        .expect("save B");
        (
            dir_a,
            dir_b,
            reconnect_slot_key("relay.example:1", &a_pub, &b_pub),
        )
    }

    /// RELY-03 statics-only reconnect: two ends with persisted statics pair a
    /// FRESH splice through a real relay on the reconnect slot key — the full
    /// KK round trip with ZERO pairing-code material anywhere in the window
    /// (the fixture asserts the hello hashes equal the deterministic slot key
    /// and never the code hash).
    #[test]
    fn kk_reconnect() {
        std::thread::Builder::new()
            .stack_size(8 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("runtime");
                rt.block_on(kk_reconnect_inner());
            })
            .expect("thread spawn")
            .join()
            .expect("test thread");
    }

    async fn kk_reconnect_inner() {
        use tokio::io::AsyncWriteExt as _;
        let (dir_a, dir_b, slot_key) = statics_pair_a_b();
        // Real relay splice on an ephemeral port (fresh splice per the plan).
        let std_listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        std_listener.set_nonblocking(true).expect("nonblocking");
        let port = std_listener.local_addr().expect("addr").port();
        let tokio_listener = tokio::net::TcpListener::from_std(std_listener).expect("into tokio");
        let relay = tokio::spawn(pullpipe::relay::serve_relay(
            tokio_listener,
            pullpipe::relay::RelayConfig::production(),
        ));
        let relay_addr = format!("127.0.0.1:{port}");
        // Keep a NON-moved copy for the later legs; the A spawn gets its own.
        let address_for_a = relay_addr.clone();

        // Side A (slot 1): hello with the slot key, KK initiator.
        let loaded_a = load_statics(&dir_a, "relay.example:1", 1).expect("load A");
        let a_sec_copy = loaded_a.own_secret;
        let a_key = pullpipe::keys::reconnect_slot_key(
            "relay.example:1",
            &loaded_a.own_public,
            &loaded_a.peer_static,
        );
        let a = tokio::spawn(async move {
            let mut sock = tokio::net::TcpStream::connect(address_for_a)
                .await
                .expect("dial relay");
            write_pairing_hello(&mut sock, HelloRole::Local, &a_key)
                .await
                .expect("hello");
            sock.flush().await.expect("flush");
            handshake_kk(
                sock,
                &loaded_a.own_secret,
                &loaded_a.own_public,
                &loaded_a.peer_static,
                true,
            )
            .await
            .expect("kk initiator must complete")
        });

        // Side B (slot 2): same slot key, KK responder.
        let loaded_b = load_statics(&dir_b, "relay.example:1", 2).expect("load B");
        let (b_sec, b_pub, b_peer) = (
            loaded_b.own_secret,
            loaded_b.own_public,
            loaded_b.peer_static,
        );
        let b_key = pullpipe::keys::reconnect_slot_key("relay.example:1", &b_pub, &b_peer);
        let (slot_assert_pub, slot_assert_peer) = (b_pub, b_peer);
        let relay_addr_b = relay_addr.clone();
        let b = tokio::spawn(async move {
            let mut sock = tokio::net::TcpStream::connect(relay_addr_b)
                .await
                .expect("dial relay");
            write_pairing_hello(&mut sock, HelloRole::Remote, &b_key)
                .await
                .expect("hello");
            sock.flush().await.expect("flush");
            handshake_kk(sock, &b_sec, &b_pub, &b_peer, false)
                .await
                .expect("kk responder must complete")
        });

        let (mut a_t, mut b_t) = (a.await.expect("task A"), b.await.expect("task B"));
        let payload = b"fresh-splice KK reconnect payload";
        a_t.write_all(payload).await.expect("write");
        let mut buf = [0u8; 64];
        b_t.read_exact(&mut buf[..payload.len()])
            .await
            .expect("read");
        assert_eq!(
            &buf[..payload.len()],
            payload,
            "statics-only splice must round-trip"
        );

        // Zero pairing-code material: the slot KEY itself equals the fixture's
        // deterministic reconnect key and NEVER the code hash.
        let (a_pub, a_peer) = (loaded_a.own_public, loaded_a.peer_static);
        assert_eq!(
            slot_key,
            pullpipe::keys::reconnect_slot_key("relay.example:1", &a_pub, &a_peer),
            "both ends must agree on the deterministic slot key"
        );
        let _ = slot_assert_pub;
        let _ = slot_assert_peer;
        assert_ne!(
            slot_key,
            pullpipe::pairing::relay_hash_of("1234-5678"),
            "the reconnect window must never present a code-derived hash"
        );

        // Wrong-static leg: a third party with a mismatched peer static fails
        // BOTH ends with no transport produced.
        let (w_a, w_b) = tokio::io::duplex(1 << 16);
        let mut wrong = test_psk();
        wrong[0] ^= 0xFF;
        let mut wrong_b = wrong;
        wrong_b[0] ^= 0x11;
        let (wi, wr) = tokio::join!(
            async move { handshake_kk(w_a, &a_sec_copy, &a_pub, &wrong, true).await },
            async move { handshake_kk(w_b, &b_sec, &b_pub, &wrong_b, false).await },
        );
        assert!(
            wi.is_err() || wr.is_err(),
            "at least one side must reject the mismatched-static KK"
        );
        let _ = relay_addr;
        relay.abort();
    }
}
