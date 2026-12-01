//! M1 wire codecs (MUX-01, D-08/D-09): the control hello `[version u8][role u8]`
//! that opens every durable session's control stream and the data hello
//! `[version u8][u16-BE len][target]` that opens every data stream first frame.
//! Both re-encode the M0 validation chain (parse-before-allocate, T-2-02): the
//! version byte is checked FIRST, every length claim is capped before any
//! allocation, and every rejection returns `Ok(None)` so the caller resets the
//! stream with a diagnostic instead of allocating from unvalidated bytes.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::cli::TargetAddr;
use crate::pump::{HELLO_VERSION, MAX_TARGET_LEN};

/// The control-stream hello version — same v1 lineage as the M0 data hello;
/// future protocol compatibility rides this byte's version-gated extension
/// slot (D-09).
pub const CONTROL_HELLO_VERSION: u8 = 1;
/// The local role byte of the control hello (D-09 role pairing).
pub const ROLE_LOCAL: u8 = 1;
/// The remote role byte of the control hello (D-09 role pairing).
pub const ROLE_REMOTE: u8 = 2;

/// The control hello's role half. `as_byte`/`from_byte` go through the
/// `ROLE_LOCAL`/`ROLE_REMOTE` constants so wire bytes and the enum can never
/// drift apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelloRole {
    Local,
    Remote,
}

impl HelloRole {
    /// Strict role decode: only the two published role bytes map to roles —
    /// anything else is rejected (D-09), no allocation involved.
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            ROLE_LOCAL => Some(Self::Local),
            ROLE_REMOTE => Some(Self::Remote),
            _ => None,
        }
    }

    /// The wire byte for this role.
    pub fn as_byte(self) -> u8 {
        match self {
            Self::Local => ROLE_LOCAL,
            Self::Remote => ROLE_REMOTE,
        }
    }
}

/// D-08 data hello write side: the exact M0 frame shape (`[HELLO_VERSION][u16-BE
/// len][target]`) over a stream-generic writer, from a fixed stack buffer sized
/// `3 + MAX_TARGET_LEN`; an over-long target is rejected with `InvalidInput`
/// BEFORE the buffer is touched (WR-01 discipline re-encoded verbatim).
pub async fn write_data_hello<S: AsyncWrite + Unpin>(s: &mut S, target: &str) -> io::Result<()> {
    let bytes = target.as_bytes();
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

/// D-08 data hello read side: the full M0 validation chain before any dial —
/// version == 1, length 1..=MAX_TARGET_LEN checked before any payload
/// allocation, UTF-8, and `TargetAddr::parse_str`. Every rejection is
/// `Ok(None)`; the caller resets the stream + logs and the session survives
/// (T-2-01 chain over yamux streams).
pub async fn read_data_hello<S: AsyncRead + Unpin>(s: &mut S) -> io::Result<Option<String>> {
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

/// D-09 control hello write side: exactly two bytes — `[CONTROL_HELLO_VERSION]`
/// `[role]` — no length, no payload, no allocation of any kind.
pub async fn write_control_hello<S: AsyncWrite + Unpin>(
    s: &mut S,
    role: HelloRole,
) -> io::Result<()> {
    s.write_all(&[CONTROL_HELLO_VERSION, role.as_byte()]).await
}

/// D-09 control hello read side: the version byte is validated FIRST, then the
/// role byte must map to a published `HelloRole` or the frame is rejected as
/// `Ok(None)` — strict, parse-before-allocate, allocation-free.
pub async fn read_control_hello<S: AsyncRead + Unpin>(s: &mut S) -> io::Result<Option<HelloRole>> {
    let mut head = [0u8; 2];
    s.read_exact(&mut head).await?;
    if head[0] != CONTROL_HELLO_VERSION {
        return Ok(None); // version mismatch → reject
    }
    Ok(HelloRole::from_byte(head[1]))
}
