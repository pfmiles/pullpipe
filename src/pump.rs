//! Single home of TCP truth (TRSP-01/02/03/04, D-04/D-08): the versioned hello
//! codec, the one TCP-option helper every accepted and dialed socket passes
//! through (TRSP-04), the socket2 reset path that emits a real RST (D-04/D-08),
//! and the bidirectional pump whose error path resets both halves. M1 only swaps
//! what sits between the listener and the dialer — this module survives unchanged.

use std::io;
use std::time::Duration;

use socket2::SockRef;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::cli::TargetAddr;

/// The only M0 wire format (versioned hello); M1 replaces it with a yamux control
/// stream without touching the pump (Pattern 2).
pub const HELLO_VERSION: u8 = 1;
/// Allocation cap enforced BEFORE any payload Vec is built — a u16 length claim is
/// otherwise a 64 KiB amplification (Pitfall 7 / T-2-02).
pub const MAX_TARGET_LEN: usize = 512;

/// TRSP-04: every accepted and every dialed socket must pass through here —
/// accepted sockets inherit nothing from the listener. This is the ONLY home of
/// the no-delay call in src/ (machine-checked by tests/pump_m0.rs::nodelay_helper).
pub fn configure_tcp(s: &TcpStream) -> io::Result<()> {
    s.set_nodelay(true)
}

/// D-08: the ONLY place SO_LINGER is touched, and only on already-condemned
/// connections (Pitfall 8): linger(0) arms the close — the owner's immediate drop
/// at every call site emits a real RST uniformly on Linux/macOS/Windows. Never
/// applied on a healthy-socket path.
pub fn reset(s: &TcpStream) {
    let _ = SockRef::from(s).set_linger(Some(Duration::ZERO));
}

/// Why a flow ended. Both error variants carry the plain `io::ErrorKind` (the
/// same `kind()` provenance) so the enum can derive Debug + Clone + Copy — the
/// plan-mandated narrowing of Example 1's `Io(io::Error)`. Peer-driven abnormal
/// terminations report under `ResetByPeer`; every other error kind reports under
/// `Io` so the D-06 close line names the real termination cause (IN-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Graceful,
    ResetByPeer(io::ErrorKind),
    Io(io::ErrorKind),
}

/// Per-flow byte counts and close reason (config.rs `Mapping` derive style).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PumpReport {
    pub client_to_target: u64,
    pub target_to_client: u64,
    pub reason: CloseReason,
}

/// D-01/D-08 reset seam (Pattern 3): the single abstraction the M1 transport
/// swap adds to the pump — `TcpStream` delegates to the linger-0 real-RST home
/// below; the M1 yamux stream adapter implements it as a no-op because dropping
/// the adapter without `poll_close` makes yamux emit its own RST frame.
pub trait Resettable {
    fn reset_half(&self);
}

impl Resettable for TcpStream {
    fn reset_half(&self) {
        reset(self);
    }
}

/// Bidirectional splice between two NODELAY-configured sockets (TRSP-01/02/03).
/// Ok = double EOF: copy_bidirectional already invoked shutdown(WR) on each side
/// per direction, so half-close propagated (T1). Err = the hop that has not yet
/// noticed gets a RESET so the T2 semantic chain reaches the client (Pitfall 1).
pub async fn pump<A, B>(mut a: A, mut b: B) -> PumpReport
where
    A: AsyncRead + AsyncWrite + Unpin + Resettable,
    B: AsyncRead + AsyncWrite + Unpin + Resettable,
{
    match tokio::io::copy_bidirectional(&mut a, &mut b).await {
        Ok((c2t, t2c)) => PumpReport {
            client_to_target: c2t,
            target_to_client: t2c,
            reason: CloseReason::Graceful,
        },
        Err(e) => {
            a.reset_half();
            b.reset_half();
            let kind = e.kind();
            // IN-01: report the real termination cause — peer-driven abnormal
            // terminations keep ResetByPeer, everything else (TimedOut,
            // UnexpectedEof, Interrupted, ...) reports under Io instead of the
            // old uniform ResetByPeer.
            let reason = if matches!(
                kind,
                io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::BrokenPipe
            ) {
                CloseReason::ResetByPeer(kind)
            } else {
                CloseReason::Io(kind)
            };
            PumpReport {
                client_to_target: 0,
                target_to_client: 0,
                reason,
            }
        }
    }
}

/// Write the versioned hello frame: version byte + u16-BE length + target payload,
/// from a fixed stack buffer sized 3 + MAX_TARGET_LEN (Example 2 verbatim).
/// Over-long targets are rejected with InvalidInput BEFORE the buffer is touched,
/// matching the read-side 512 cap (T-2-02).
pub async fn write_hello(s: &mut TcpStream, target: &str) -> io::Result<()> {
    let bytes = target.as_bytes();
    // Real length gate (WR-01): the old debug_assert! vanished in release, so a
    // >512-byte CLI/TOML target (accepted without any length hint at parse time)
    // escaped it — the slice below indexed past the buffer and, under
    // `panic = "abort"`, killed the whole local process. The u16 cast and slice
    // bounds are now provably safe: len <= MAX_TARGET_LEN = 512.
    if bytes.len() > MAX_TARGET_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "target length {} exceeds MAX_TARGET_LEN ({MAX_TARGET_LEN})",
                bytes.len()
            ),
        ));
    }
    let mut buf = [0u8; 3 + MAX_TARGET_LEN];
    buf[0] = HELLO_VERSION;
    buf[1..3].copy_from_slice(&(bytes.len() as u16).to_be_bytes());
    buf[3..3 + bytes.len()].copy_from_slice(bytes);
    s.write_all(&buf[..3 + bytes.len()]).await
}

/// Read the versioned hello frame with the full validation chain BEFORE any dial:
/// version == 1, length 1..=MAX_TARGET_LEN checked before any payload allocation,
/// UTF-8, and TargetAddr::parse_str. Every rejection is Ok(None); the caller
/// resets + logs and the re-dial rhythm survives (Pitfall 7 / T-2-01).
pub async fn read_hello(s: &mut TcpStream) -> io::Result<Option<String>> {
    let mut head = [0u8; 3];
    s.read_exact(&mut head).await?;
    if head[0] != HELLO_VERSION {
        return Ok(None); // version mismatch → reject
    }
    let len = u16::from_be_bytes([head[1], head[2]]) as usize;
    if len == 0 || len > MAX_TARGET_LEN {
        return Ok(None); // length claim rejected before any allocation
    }
    let mut payload = vec![0u8; len]; // cap already enforced
    s.read_exact(&mut payload).await?;
    let text = match std::str::from_utf8(&payload) {
        Ok(t) => t,
        Err(_) => return Ok(None), // undecodable UTF-8 → reject
    };
    match TargetAddr::parse_str(text) {
        Ok(_) => Ok(Some(text.to_string())),
        Err(_) => Ok(None), // invalid HOST:PORT → reject
    }
}
