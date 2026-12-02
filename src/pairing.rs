//! Pairing-hello codec and code→key derivation (D-04-03/D-04-05, CRYP-02/03):
//! the fixed 22-byte registration frame `[magic u32 LE][role u8][fmt u8][hash 16B]`
//! every relay-side registration starts with, plus the two code-derived values —
//! `relay_hash_of` (blake2b-256 truncated to 16 B, the ONLY value the relay ever
//! sees) and `psk_from_code` (argon2id, the ONLY consumer of the raw code bytes —
//! the low-entropy code never feeds any crypto primitive raw, and the KDF output
//! lives transiently in memory under `zeroize::Zeroizing`). The codec re-encodes
//! the hello.rs parse-before-allocate chain verbatim: magic/role/fmt validated
//! BEFORE the hash payload is copied out, every rejection `Ok(None)` with zero
//! allocation on the rejection path.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use zeroize::Zeroizing;

use crate::hello::HelloRole;

/// D-04-03: the pairing-hello magic, `b"PLPP"` read as a u32 LE integer.
pub const PAIRING_MAGIC: u32 = 0x504C5050;
/// The forward-compatibility nonce-format slot every hello carries (D-04-03).
pub const PAIRING_FMT_V1: u8 = 1;
/// The exact wire size of one registration frame: 4 + 1 + 1 + 16 (D-04-03).
pub const PAIRING_HELLO_LEN: usize = 22;
/// D-04-05: fixed static domain-separated salt for the pairing-code KDF — the
/// same salt on both ends makes one code derive one PSK deterministically.
pub const PAIRING_KDF_SALT: &[u8] = b"pullpipe-pairing-code-v1";

/// A strictly decoded registration frame. Only the two published role bytes and
/// the v1 format byte pass — everything else is rejected `Ok(None)` upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairingHello {
    pub role: HelloRole,
    pub fmt: u8,
    /// blake2b-256(code) truncated to 16 bytes — the relay's only lookup value.
    pub hash: [u8; 16],
}

/// Write the exact 22-byte frame from a fixed stack buffer (no allocation).
pub async fn write_pairing_hello<S: AsyncWrite + Unpin>(
    s: &mut S,
    role: HelloRole,
    hash: &[u8; 16],
) -> io::Result<()> {
    let mut frame = [0u8; PAIRING_HELLO_LEN];
    frame[0..4].copy_from_slice(&PAIRING_MAGIC.to_le_bytes());
    frame[4] = role.as_byte();
    frame[5] = PAIRING_FMT_V1;
    frame[6..22].copy_from_slice(hash);
    s.write_all(&frame).await
}

/// Read exactly one fixed-width frame with the full validation chain BEFORE any
/// payload copy: `read_exact(22)` head-first, magic checked, role strict-decoded
/// (reusing `HelloRole::from_byte` — role bytes are never redefined), fmt pinned
/// to v1 — only then is the hash copied out. Every rejection is `Ok(None)` with
/// zero allocation on the rejection path.
pub async fn read_pairing_hello<S: AsyncRead + Unpin>(
    s: &mut S,
) -> io::Result<Option<PairingHello>> {
    let mut frame = [0u8; PAIRING_HELLO_LEN];
    s.read_exact(&mut frame).await?;
    if u32::from_le_bytes(frame[0..4].try_into().expect("4-byte slice")) != PAIRING_MAGIC {
        return Ok(None); // magic mismatch → reject before any further parse
    }
    let Some(role) = HelloRole::from_byte(frame[4]) else {
        return Ok(None); // unknown role byte → reject
    };
    if frame[5] != PAIRING_FMT_V1 {
        return Ok(None); // unknown format version → reject
    }
    let mut hash = [0u8; 16];
    hash.copy_from_slice(&frame[6..22]); // payload copied out only after validation
    Ok(Some(PairingHello {
        role,
        fmt: frame[5],
        hash,
    }))
}

/// The relay-side lookup value (D-04-05 / CRYP-03): blake2b-256 of the code
/// bytes truncated to 16 — a fast lookup hash, NOT key material (the relay
/// must be able to store nothing else).
pub fn relay_hash_of(code: &str) -> [u8; 16] {
    use blake2::{Blake2b512, Digest};
    let digest = Blake2b512::digest(code.as_bytes());
    let mut hash = [0u8; 16];
    hash.copy_from_slice(&digest[..16]);
    hash
}

/// D-04-05 / CRYP-02: the pairing code → session PSK KDF — argon2id with the
/// locked parameters (v=19, m=64 MiB, t=3, p=1, out 32 B) over the fixed
/// domain-separated salt. The 8-digit code touches ONLY this function; the
/// output is the only PSK and is wrapped for zeroize.
pub fn psk_from_code(code: &str) -> Zeroizing<[u8; 32]> {
    use argon2::{Algorithm, Argon2, Params, Version};
    let params = Params::new(64 * 1024, 3, 1, Some(32))
        .expect("locked argon2 parameters (m=64 MiB, t=3, p=1, out=32) are in-range");
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut psk = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(code.as_bytes(), PAIRING_KDF_SALT, &mut *psk)
        .expect("KDF is infallible for the locked fixed parameters");
    psk
}

/// D-04-09 / CRYP-02: print one fresh 8-digit pairing code grouped `1234-5678`.
/// Unbiased generation: `rand::random_range` rejection-samples the full
/// 0..100_000_000 space — never a modulo (modulo bias would favor low codes).
/// The code string enters crypto ONLY through `psk_from_code` (single entry
/// point discipline for the low-entropy material).
pub fn run_pair_code() -> Result<(), crate::config::ConfigError> {
    use rand::Rng;
    let code: u32 = rand::rng().random_range(0..100_000_000);
    let digits = format!("{code:08}");
    println!("{}-{}", &digits[..4], &digits[4..]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    /// Echo a frame through a duplex pair so the read side is exercised
    /// byte-exactly against the write side.
    async fn roundtrip(role: HelloRole, hash: &[u8; 16]) -> Option<PairingHello> {
        let (mut a, mut b) = tokio::io::duplex(PAIRING_HELLO_LEN);
        let h = *hash;
        let writer = tokio::spawn(async move {
            write_pairing_hello(&mut a, role, &h)
                .await
                .expect("write must succeed");
            a.shutdown().await.ok();
        });
        let read = read_pairing_hello(&mut b).await.expect("read must succeed");
        writer.await.ok();
        read
    }

    #[tokio::test]
    async fn codec_roundtrips_both_roles() {
        let hash = relay_hash_of("12345678");
        for (role, want) in [
            (HelloRole::Local, Some(HelloRole::Local)),
            (HelloRole::Remote, Some(HelloRole::Remote)),
        ] {
            let hello = roundtrip(role, &hash).await;
            assert_eq!(hello.map(|h| h.role), want);
            let hello = hello.expect("frame must decode");
            assert_eq!(hello.fmt, PAIRING_FMT_V1);
            assert_eq!(hello.hash, hash);
        }
    }

    #[tokio::test]
    async fn bad_magic_rejected_without_payload_copy() {
        let (mut a, b) = tokio::io::duplex(PAIRING_HELLO_LEN);
        let mut bad = vec![0u8; PAIRING_HELLO_LEN];
        // wrong magic, otherwise valid frame
        bad[0..4].copy_from_slice(&u32::MAX.to_le_bytes());
        bad[4] = HelloRole::Local.as_byte();
        bad[5] = PAIRING_FMT_V1;
        bad[6..22].copy_from_slice(&relay_hash_of("12345678"));
        a.write_all(&bad).await.expect("write must succeed");
        assert!(
            read_pairing_hello(&mut tokio::io::BufReader::new(b))
                .await
                .expect("read must succeed")
                .is_none()
        );
    }

    #[tokio::test]
    async fn bad_role_and_bad_fmt_rejected() {
        for (role_byte, fmt_byte) in [(0xEE, PAIRING_FMT_V1), (HelloRole::Local.as_byte(), 9)] {
            let (mut a, b) = tokio::io::duplex(PAIRING_HELLO_LEN);
            let mut bad = vec![0u8; PAIRING_HELLO_LEN];
            bad[0..4].copy_from_slice(&PAIRING_MAGIC.to_le_bytes());
            bad[4] = role_byte;
            bad[5] = fmt_byte;
            bad[6..22].copy_from_slice(&relay_hash_of("12345678"));
            a.write_all(&bad).await.expect("write must succeed");
            assert!(
                read_pairing_hello(&mut tokio::io::BufReader::new(b))
                    .await
                    .expect("read must succeed")
                    .is_none()
            );
        }
    }

    #[test]
    fn relay_hash_is_16_bytes_and_deterministic() {
        let a = relay_hash_of("1234-5678");
        let b = relay_hash_of("1234-5678");
        assert_eq!(a.len(), 16);
        assert_eq!(a, b);
        assert_ne!(a, relay_hash_of("0000-0000"));
        assert_ne!(a, [0u8; 16]);
    }

    #[test]
    fn psk_kdf_is_deterministic_and_code_bound() {
        let a = psk_from_code("1234-5678");
        let b = psk_from_code("1234-5678");
        let other = psk_from_code("8765-4321");
        assert_eq!(*a, *b, "same code + locked salt/params ⇒ same PSK");
        assert_ne!(*a, *other, "different code ⇒ different PSK");
        assert_ne!(*a, [0u8; 32], "KDF output must be non-zero material");
    }
}
