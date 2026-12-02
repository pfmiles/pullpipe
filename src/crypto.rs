//! Noise transport envelope (D-04-04/D-04-07, CRYP-01/CRYP-04): the handshake
//! completes over the underlay (raw TCP direct / relay-spliced pipe) and the
//! resulting `snow::TransportState` is wrapped as a tokio `AsyncRead`/`AsyncWrite`
//! byte stream handed to the unchanged yamux session layer. Every Noise message —
//! handshake and transport — is framed `[u16-BE len][payload]`: snow decrypts a
//! message buffer as ONE whole message, so the length prefix is the boundary
//! knowledge (u16-BE parity with yamux MAXMSGLEN 65535 — a ciphertext of
//! plaintext + 16-byte tag never exceeds the locked snow message cap of 65535,
//! so the frame length never overflows u16). Fail-closed posture: any handshake
//! or transport error is an `Err` — there is NO path that returns a plaintext
//! stream, and `NoiseTransport` only exists post-handshake.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};

/// Phase-1 locked first-contact pattern (D-04-06): PSK = the pairing-KDF output
/// (relay mode) or the 32-byte keyfile contents (direct mode, CRYP-04).
pub const NOISE_XX_PSK0: &str = "Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s";
/// Phase-1 locked reconnect pattern (D-04-06): static keys from the persisted
/// keyfiles, no pairing code.
pub const NOISE_KK: &str = "Noise_KK_25519_ChaChaPoly_BLAKE2s";

/// snow's locked message cap: a ciphertext message (payload + 16-byte tag) may
/// not exceed 65535 bytes, so the u16-BE frame length never overflows.
const MAX_CIPHER: usize = 65535;
/// The largest plaintext chunk one transport message may carry:
/// MAX_CIPHER − tag. `write_message` rejects payload+tag > 65535, so the
/// wrapper splits caller buffers at this boundary (never at MAXMSGLEN raw).
const MAX_PLAIN: usize = MAX_CIPHER - 16;

fn snow_err(e: snow::Error) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("noise operation failed: {e}"),
    )
}

/// Write one framed Noise message: u16-BE ciphertext length, then the bytes.
async fn write_frame<S: AsyncWrite + Unpin>(io: &mut S, msg: &[u8]) -> io::Result<()> {
    debug_assert!(msg.len() <= MAX_CIPHER);
    let mut head = [0u8; 2];
    head.copy_from_slice(&(msg.len() as u16).to_be_bytes());
    io.write_all(&head).await?;
    io.write_all(msg).await
}

/// Read one framed Noise message with the parse-before-allocate discipline:
/// the 2-byte length is validated against the locked cap BEFORE the payload
/// buffer exists; an over-long or zero-length claim fails the read closed.
async fn read_frame<S: AsyncRead + Unpin>(io: &mut S) -> io::Result<Vec<u8>> {
    let mut head = [0u8; 2];
    io.read_exact(&mut head).await?;
    let len = u16::from_be_bytes(head) as usize;
    if !(1..=MAX_CIPHER).contains(&len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("noise frame length {len} outside the locked 1..={MAX_CIPHER} cap"),
        ));
    }
    let mut msg = vec![0u8; len]; // cap already enforced
    io.read_exact(&mut msg).await?;
    Ok(msg)
}

/// Complete a `NOISE_XX_PSK0` handshake over `io` and hand back the framed
/// transport wrapper. `initiator` picks the Noise role (D-04-04 role rule: the
/// LOCAL role is the initiator in both modes; the TCP dialing/accepting side is
/// irrelevant). XX carries exactly three messages — initiator write/read/write,
/// responder read/write/read — handshake payloads are empty by contract (the
/// pairing identity rides the PSK). The stream is consumed BY VALUE: the wrapper
/// owns and drives it, the caller keeps no plaintext handle to it (no path back
/// to a plaintext stream). Any snow error or framing failure returns `Err` —
/// fail closed, both sides.
pub async fn handshake_xxpsk0<S>(
    mut io: S,
    psk: &[u8; 32],
    initiator: bool,
) -> io::Result<NoiseTransport<S>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let builder = snow::Builder::new(
        NOISE_XX_PSK0
            .parse()
            .expect("locked Phase-1 Noise pattern is a valid pattern string"),
    )
    .psk(3, psk) // PSK slot 3 = psk0 (D-04-06; the builder validates the slot)
    .map_err(snow_err)?;
    let keypair = builder
        .generate_keypair()
        .map_err(|e| snow_err(e))?; // OsRng inside
    let builder = builder
        .local_private_key(&keypair.private)
        .map_err(snow_err)?;
    let mut hs = if initiator {
        builder.build_initiator()
    } else {
        builder.build_responder()
    }
    .map_err(snow_err)?;

    let mut out = [0u8; MAX_CIPHER];
    let mut payload = [0u8; MAX_CIPHER];
    // XXpsk0 = exactly 3 messages: initiator writes 1 and 3, responder writes 2.
    let turns: [bool; 3] = if initiator {
        [true, false, true]
    } else {
        [false, true, false]
    };
    for write_now in turns {
        if write_now {
            let n = hs.write_message(&[], &mut out).map_err(snow_err)?;
            write_frame(&mut io, &out[..n]).await?;
        } else {
            let msg = read_frame(&mut io).await?;
            let n = hs.read_message(&msg, &mut payload).map_err(snow_err)?;
            debug_assert_eq!(n, 0, "XX handshake payloads are empty by contract");
        }
    }
    let transport = hs.into_transport_mode().map_err(snow_err)?;
    Ok(NoiseTransport::new(io, transport))
}

/// Inbound frame accumulation state: the 2-byte length header, then the exact,
/// cap-validated body — allocation happens only after the length passes the cap.
enum InFrame {
    Head { buf: [u8; 2], filled: usize },
    Body { buf: Vec<u8>, filled: usize },
}

/// The framed transport wrapper: `snow::TransportState` as a tokio byte stream.
/// Write path: caller buffers are split at MAX_PLAIN, each chunk encrypted into
/// one framed message (u16-BE ciphertext length); at most one pending plaintext
/// chunk and one pending ciphertext message are staged, so memory is bounded.
/// Read path: frames are drained head-first (cap checked before allocation),
/// decrypted, and the plaintext buffered for the caller. Half-close propagates
/// through `poll_shutdown` after the staged ciphertext flushes. Decrypt failure
/// (bad tag — wrong PSK, tampering) errors the read closed: fail closed.
pub struct NoiseTransport<S> {
    inner: S,
    state: snow::TransportState,
    /// Decrypted plaintext awaiting the caller.
    pending: Vec<u8>,
    pending_pos: usize,
    /// Plaintext chunk staged by poll_write (≤ MAX_PLAIN), not yet encrypted.
    out_plain: Vec<u8>,
    /// Encryption scratch: one framed ciphertext awaiting egress.
    out_cipher: Vec<u8>,
    cipher_flushed: usize,
    inbound: InFrame,
    closed: bool,
}

impl<S> NoiseTransport<S> {
    fn new(inner: S, state: snow::TransportState) -> Self {
        Self {
            inner,
            state,
            pending: Vec::new(),
            pending_pos: 0,
            out_plain: Vec::new(),
            out_cipher: Vec::new(),
            cipher_flushed: 0,
            inbound: InFrame::Head {
                buf: [0u8; 2],
                filled: 0,
            },
            closed: false,
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> NoiseTransport<S> {
    /// Encrypt the staged plaintext chunk into exactly one ciphertext frame.
    fn encrypt_staged(&mut self) -> io::Result<()> {
        if self.out_plain.is_empty() {
            return Ok(());
        }
        let n = self
            .state
            .write_message(&self.out_plain, &mut self.out_cipher)
            .map_err(snow_err)?;
        self.out_cipher.truncate(n);
        self.out_plain.clear();
        Ok(())
    }

    /// Best-effort egress of the staged ciphertext; `Err` on a real IO error.
    fn try_flush_cipher(&mut self, cx: &mut Context<'_>) -> Result<bool, io::Error> {
        while self.cipher_flushed < self.out_cipher.len() {
            match Pin::new(&mut self.inner).poll_write(cx, &self.out_cipher[self.cipher_flushed..])
            {
                Poll::Ready(Ok(0)) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "underlay refused a non-empty write",
                    ));
                }
                Poll::Ready(Ok(n)) => self.cipher_flushed += n,
                Poll::Ready(Err(e)) => return Err(e),
                Poll::Pending => return Ok(false),
            }
        }
        self.out_cipher.clear();
        self.cipher_flushed = 0;
        self.out_cipher.shrink_to_fit();
        Ok(true)
    }

    /// Drain one complete inbound frame through the decrypt step and stage its
    /// plaintext for the caller. `Ok(false)` = still waiting on underlay bytes.
    fn poll_next_frame(&mut self, cx: &mut Context<'_>) -> Result<bool, io::Error> {
        loop {
            match &mut self.inbound {
                InFrame::Head { buf, filled } => {
                    let mut rb = ReadBuf::new(&mut buf[*filled..]);
                    match Pin::new(&mut self.inner).poll_read(cx, &mut rb) {
                        Poll::Ready(Ok(())) => {
                            let got = rb.filled().len();
                            if got == 0 {
                                // Underlay EOF with no partial frame: graceful end.
                                self.closed = true;
                                return Ok(false);
                            }
                            *filled += got;
                            if *filled == 2 {
                                let len = u16::from_be_bytes(*buf) as usize;
                                if !(1..=MAX_CIPHER).contains(&len) {
                                    return Err(io::Error::new(
                                        io::ErrorKind::InvalidData,
                                        format!(
                                            "noise frame length {len} outside the locked cap"
                                        ),
                                    ));
                                }
                                let body = vec![0u8; len]; // cap already enforced
                                self.inbound = InFrame::Body { buf: body, filled: 0 };
                            }
                        }
                        Poll::Ready(Err(e)) => return Err(e),
                        Poll::Pending => return Ok(false),
                    }
                }
                InFrame::Body { buf, filled } => {
                    let mut rb = ReadBuf::new(&mut buf[*filled..]);
                    match Pin::new(&mut self.inner).poll_read(cx, &mut rb) {
                        Poll::Ready(Ok(())) => {
                            let got = rb.filled().len();
                            if got == 0 {
                                return Err(io::Error::new(
                                    io::ErrorKind::UnexpectedEof,
                                    "underlay EOF mid noise frame — truncated message",
                                ));
                            }
                            *filled += got;
                            if *filled == buf.len() {
                                let n = self.state.read_message(buf, &mut self.pending).map_err(
                                    |_| {
                                        io::Error::new(
                                            io::ErrorKind::InvalidData,
                                            "noise message rejected (bad tag or length) — fail closed",
                                        )
                                    },
                                )?;
                                self.pending.truncate(n);
                                self.pending_pos = 0;
                                self.inbound = InFrame::Head {
                                    buf: [0u8; 2],
                                    filled: 0,
                                };
                                return Ok(true);
                            }
                        }
                        Poll::Ready(Err(e)) => return Err(e),
                        Poll::Pending => return Ok(false),
                    }
                }
            }
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for NoiseTransport<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        loop {
            // Drain staged plaintext first (one decrypted message at a time).
            let avail = self.pending.len() - self.pending_pos;
            if avail > 0 {
                let take = avail.min(buf.remaining());
                buf.put_slice(&self.pending[self.pending_pos..self.pending_pos + take]);
                self.pending_pos += take;
                if self.pending_pos == self.pending.len() {
                    self.pending.clear();
                    self.pending_pos = 0;
                }
                return Poll::Ready(Ok(()));
            }
            match self.poll_next_frame(cx)? {
                true => continue, // a frame landed; drain it into `buf` next
                false => {
                    if self.closed {
                        // Underlay EOF with no pending bytes: the orderly end.
                        return Poll::Ready(Ok(()));
                    }
                    return Poll::Pending;
                }
            }
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for NoiseTransport<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        mut buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let mut consumed = 0usize;
        // Egress whatever the previous call staged before accepting more.
        match self.try_flush_cipher(cx) {
            Ok(true) => {}
            Ok(false) => {
                // Underlay full: if this call already consumed plaintext it may
                // report progress; with nothing consumed, park (bounded staging).
                return Poll::Pending;
            }
            Err(e) => return Poll::Ready(Err(e)),
        }
        loop {
            if buf.is_empty() {
                return Poll::Ready(Ok(consumed));
            }
            let space = MAX_PLAIN - self.out_plain.len();
            let take = space.min(buf.len());
            self.out_plain.extend_from_slice(&buf[..take]);
            buf = &buf[take..];
            consumed += take;
            // Encrypt once the chunk is full or the caller's buffer is drained.
            if self.out_plain.len() == MAX_PLAIN || buf.is_empty() {
                if let Err(e) = self.encrypt_staged() {
                    return Poll::Ready(Err(e));
                }
                if let Err(e) = self.try_flush_cipher(cx) {
                    return Poll::Ready(Err(e));
                }
                // Cipher may legitimately sit staged on a full underlay — the
                // plaintext is consumed either way (memory stays bounded at one
                // chunk + one ciphertext message).
                return Poll::Ready(Ok(consumed));
            }
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if !self.out_plain.is_empty() {
            if let Err(e) = self.encrypt_staged() {
                return Poll::Ready(Err(e));
            }
        }
        loop {
            match self.try_flush_cipher(cx) {
                Ok(true) => {}
                Ok(false) => return Poll::Pending,
                Err(e) => return Poll::Ready(Err(e)),
            }
            return Pin::new(&mut self.inner).poll_flush(cx);
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if !self.out_plain.is_empty() {
            if let Err(e) = self.encrypt_staged() {
                return Poll::Ready(Err(e));
            }
        }
        loop {
            match self.try_flush_cipher(cx) {
                Ok(true) => {}
                Ok(false) => return Poll::Pending,
                Err(e) => return Poll::Ready(Err(e)),
            }
            // Half-close propagation (T1 chain): flush, then the underlay FIN.
            return Pin::new(&mut self.inner).poll_shutdown(cx);
        }
    }
}
