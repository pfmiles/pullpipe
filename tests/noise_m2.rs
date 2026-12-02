//! Noise-envelope fixtures (CRYP-03 / D-04-06, 04-04 T3): the persisted-static
//! contract — KK reconnect over statics saved by a first contact, 0600 keyfile
//! permissions, and deterministic blake2-hex naming. All legs in-process over
//! tokio duplex / temp dirs (Windows-safe: no path literals beyond temp_dir,
//! no shell assumptions).

use std::sync::atomic::{AtomicU64, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use pullpipe::crypto::{handshake_kk, handshake_xxpsk0};
use pullpipe::keys::{Statics, blake2_hex_name, load_statics, save_statics};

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
}
