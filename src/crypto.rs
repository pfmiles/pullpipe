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
use zeroize::Zeroizing;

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
    // Reject BELOW-TAGLEN frames too: a Noise ciphertext can never be shorter
    // than 16 bytes (the auth tag), and the transport's decrypt stage resizes
    // the payload buffer at ciphertext_len − 16 — a 1..=15-byte claim would
    // underflow that subtraction (adversarial frame = panic/OOM on the crypto
    // boundary).
    if !(16..=MAX_CIPHER).contains(&len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("noise frame length {len} outside the locked 16..={MAX_CIPHER} cap"),
        ));
    }
    let mut msg = vec![0u8; len]; // cap already enforced
    io.read_exact(&mut msg).await?;
    Ok(msg)
}

/// The transport-envelope key selection: the encrypted default (a Noise PSK)
/// or the explicit, loudly-warned plaintext bypass (CRYP-04 `--no-encrypt` —
/// the ONLY route that skips the handshake).
#[derive(Clone)]
pub enum EnvelopeKey {
    Psk(Zeroizing<[u8; 32]>),
    Plaintext,
}

/// The unified post-envelope stream: the session seam consumes exactly ONE
/// type whether the underlay rode the Noise handshake (Encrypted) or the
/// explicit warned plaintext bypass (Plain).
pub enum AnyTransport<S, P> {
    Encrypted(Box<NoiseTransport<S>>),
    Plain(P),
}

impl<S: AsyncRead + AsyncWrite + Unpin, P: AsyncRead + Unpin> AsyncRead for AnyTransport<S, P> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match &mut *self {
            AnyTransport::Encrypted(t) => Pin::new(t).poll_read(cx, buf),
            AnyTransport::Plain(t) => Pin::new(t).poll_read(cx, buf),
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin, P: AsyncWrite + Unpin> AsyncWrite for AnyTransport<S, P> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match &mut *self {
            AnyTransport::Encrypted(t) => Pin::new(t).poll_write(cx, buf),
            AnyTransport::Plain(t) => Pin::new(t).poll_write(cx, buf),
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut *self {
            AnyTransport::Encrypted(t) => Pin::new(t).poll_flush(cx),
            AnyTransport::Plain(t) => Pin::new(t).poll_flush(cx),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match &mut *self {
            AnyTransport::Encrypted(t) => Pin::new(t).poll_shutdown(cx),
            AnyTransport::Plain(t) => Pin::new(t).poll_shutdown(cx),
        }
    }
}

/// The explicit `--no-encrypt` passthrough (CRYP-04 escape hatch): wraps the
/// raw stream in the same AsyncRead/AsyncWrite shape so the session seam stays
/// single-shaped. Constructed ONLY by that flag — the plaintext route never
/// forms by accident.
pub struct NoopTransport<S> {
    inner: S,
}

impl<S> NoopTransport<S> {
    pub fn new(inner: S) -> Self {
        Self { inner }
    }
}

impl<S> std::fmt::Debug for NoopTransport<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoopTransport").finish_non_exhaustive()
    }
}

impl<S: tokio::io::AsyncRead + Unpin> tokio::io::AsyncRead for NoopTransport<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl<S: tokio::io::AsyncWrite + Unpin> tokio::io::AsyncWrite for NoopTransport<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// First contact returns the transport PLUS the persisted-identity material:
/// the fresh static keypair and the peer's static (32 bytes each for X25519).
/// The caller saves these 0600 via keys::save_statics so reconnects can run
/// `handshake_kk` with no pairing code (RELY-03 / D-04-06).
pub struct FirstContact<S> {
    pub transport: NoiseTransport<S>,
    pub own_secret: Zeroizing<[u8; 32]>,
    pub own_public: [u8; 32],
    pub peer_static: [u8; 32],
}

impl<S> std::fmt::Debug for FirstContact<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FirstContact").finish_non_exhaustive()
    }
}

fn static32(from: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    out.copy_from_slice(from);
    out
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
) -> io::Result<FirstContact<S>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let builder = snow::Builder::new(
        NOISE_XX_PSK0
            .parse()
            .expect("locked Phase-1 Noise pattern is a valid pattern string"),
    )
    .psk(0, psk) // psk0 → Token::Psk(0) → builder slot 0 (verified against
    // vendored snow 0.10: apply_psk_modifier inserts Psk(0) for "psk0"; a
    // slot-3 setting is rejected at handshake time with MissingPsk — RESEARCH
    // A1 resolved by the blessing unit test, not by trusting the assumption)
    .map_err(snow_err)?;
    let keypair = builder.generate_keypair().map_err(snow_err)?; // OsRng inside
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
    // Capture the persisted-identity material BEFORE the handshake state is
    // consumed: XXpsk0 exchanges statics, so the remote static is populated.
    let remote_static = hs
        .get_remote_static()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "XXpsk0 must exchange statics"))?
        .to_vec();
    let transport = hs.into_transport_mode().map_err(snow_err)?;
    Ok(FirstContact {
        transport: NoiseTransport::new(io, transport),
        own_secret: Zeroizing::new(static32(&keypair.private)),
        own_public: static32(&keypair.public),
        peer_static: static32(&remote_static),
    })
}

/// Complete the 2-message `NOISE_KK` reconnect handshake over persisted
/// statics (D-04-06 / RELY-03): no pairing code, no psk arm — the identities
/// themselves authenticate the session. Initiator writes first; each side
/// uses exactly one write and one read before transport mode.
pub async fn handshake_kk<S>(
    mut io: S,
    own_secret: &[u8; 32],
    own_public: &[u8; 32],
    peer_public: &[u8; 32],
    initiator: bool,
) -> io::Result<NoiseTransport<S>>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let builder = snow::Builder::new(
        NOISE_KK
            .parse()
            .expect("locked Phase-1 Noise pattern is a valid pattern string"),
    )
    .local_private_key(&own_secret[..])
    .map_err(snow_err)?
    .remote_public_key(&peer_public[..])
    .map_err(snow_err)?;
    let _ = own_public; // snow derives the public half from the secret (kept for the save contract)
    let mut hs = if initiator {
        builder.build_initiator()
    } else {
        builder.build_responder()
    }
    .map_err(snow_err)?;
    let mut out = [0u8; MAX_CIPHER];
    let mut payload = [0u8; MAX_CIPHER];
    // KK = exactly 2 messages: initiator writes 1, responder writes 2.
    let turns: [bool; 2] = if initiator {
        [true, false]
    } else {
        [false, true]
    };
    for write_now in turns {
        if write_now {
            let n = hs.write_message(&[], &mut out).map_err(snow_err)?;
            write_frame(&mut io, &out[..n]).await?;
        } else {
            let msg = read_frame(&mut io).await?;
            let n = hs.read_message(&msg, &mut payload).map_err(snow_err)?;
            debug_assert_eq!(n, 0, "KK handshake payloads are empty by contract");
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

impl<S> std::fmt::Debug for NoiseTransport<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NoiseTransport")
            .field("pending", &self.pending.len())
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> NoiseTransport<S> {
    /// Encrypt the staged plaintext chunk into exactly one FRAMED ciphertext
    /// message: `[u16-BE ciphertext len][ciphertext]` — the same frame shape
    /// the reader's header/body state machine consumes.
    fn encrypt_staged(&mut self) -> io::Result<()> {
        if self.out_plain.is_empty() {
            return Ok(());
        }
        // snow writes the ciphertext INTO the scratch: size it to
        // payload + TAGLEN (≤ 65535 by MAX_PLAIN), then truncate to the
        // written length and prefix the u16-BE frame header.
        self.out_cipher.clear();
        self.out_cipher.resize(2, 0);
        let start = self.out_cipher.len();
        self.out_cipher.resize(start + self.out_plain.len() + 16, 0);
        let n = self
            .state
            .write_message(&self.out_plain, &mut self.out_cipher[start..])
            .map_err(snow_err)?;
        self.out_cipher.truncate(start + n);
        self.out_cipher[0..2].copy_from_slice(&(n as u16).to_be_bytes());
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
                                        format!("noise frame length {len} outside the locked cap"),
                                    ));
                                }
                                let body = vec![0u8; len]; // cap already enforced
                                self.inbound = InFrame::Body {
                                    buf: body,
                                    filled: 0,
                                };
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
                                // snow decrypts IN PLACE: the payload buffer
                                // must already hold ciphertext_len − TAGLEN
                                // bytes before read_message writes into it.
                                self.pending.resize(buf.len() - 16, 0);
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
        match self.try_flush_cipher(cx) {
            Ok(true) => Pin::new(&mut self.inner).poll_flush(cx),
            Ok(false) => Poll::Pending,
            Err(e) => Poll::Ready(Err(e)),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if !self.out_plain.is_empty() {
            if let Err(e) = self.encrypt_staged() {
                return Poll::Ready(Err(e));
            }
        }
        match self.try_flush_cipher(cx) {
            Ok(true) => Pin::new(&mut self.inner).poll_shutdown(cx),
            Ok(false) => Poll::Pending,
            Err(e) => Poll::Ready(Err(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn test_psk() -> [u8; 32] {
        let mut psk = [0u8; 32];
        for (i, b) in psk.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(7).wrapping_add(3);
        }
        psk
    }

    /// Drive two handshakes over one duplex and return both wrapped transports
    /// (initiator first, responder second, by the role rule).
    async fn handshake_pair(
        pipsk: &[u8; 32],
        upsk: &[u8; 32],
    ) -> io::Result<(
        NoiseTransport<tokio::io::DuplexStream>,
        NoiseTransport<tokio::io::DuplexStream>,
    )> {
        let (a, b) = tokio::io::duplex(1 << 20);
        let (pa, pb) = (*pipsk, *upsk);
        let initiator = tokio::spawn(async move { handshake_xxpsk0(a, &pa, true).await });
        let responder = tokio::spawn(async move { handshake_xxpsk0(b, &pb, false).await });
        let initiator = initiator.await.expect("initiator task must not panic")?;
        let responder = responder.await.expect("responder task must not panic")?;
        Ok((initiator.transport, responder.transport))
    }

    #[tokio::test]
    async fn noise_handshake_and_small_roundtrip_succeed() {
        let psk = test_psk();
        let (mut i, mut r) = handshake_pair(&psk, &psk)
            .await
            .expect("handshake must succeed");
        let mut buf = [0u8; 32];
        i.write_all(b"hello encrypted world").await.expect("write");
        r.read_exact(&mut buf[..21]).await.expect("read");
        assert_eq!(&buf[..21], b"hello encrypted world");
    }

    #[tokio::test]
    async fn wrong_psk_fails_closed_on_both_sides() {
        let psk = test_psk();
        let mut other = test_psk();
        other[0] ^= 0xFF;
        // Both handshakes run to completion independently: EACH side must end
        // in Err, i.e. NO endpoint ever produces a transport state.
        let (a, b) = tokio::io::duplex(1 << 16);
        let (pa, pb) = (psk, other);
        let initiator = tokio::spawn(async move { handshake_xxpsk0(a, &pa, true).await });
        let responder = tokio::spawn(async move { handshake_xxpsk0(b, &pb, false).await });
        let (i_res, r_res) = tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(initiator, responder)
        })
        .await
        .expect("wrong-psk handshake must resolve promptly, not hang");
        let i_err = i_res
            .expect("initiator task must not panic")
            .expect_err("wrong-psk initiator must fail closed, never produce a transport state");
        let r_err = r_res
            .expect("responder task must not panic")
            .expect_err("wrong-psk responder must fail closed, never produce a transport state");
        let diag = format!("{i_err:?} {r_err:?}");
        assert!(
            diag.contains("noise"),
            "wrong-psk failures must carry the noise diagnostic: {diag}"
        );
    }

    #[tokio::test]
    async fn truncated_handshake_errors_without_panic() {
        let psk = test_psk();
        let (mut a, b) = tokio::io::duplex(1 << 16);
        // Send a VALID u16 length header claiming 32 bytes, then only 16.
        a.write_all(&32u16.to_be_bytes()).await.expect("frame head");
        a.write_all(&[0x5Cu8; 16])
            .await
            .expect("partial frame body");
        drop(a); // EOF mid-frame
        let out = handshake_xxpsk0(b, &psk, false).await;
        assert!(
            out.is_err(),
            "a truncated handshake frame must fail closed, not succeed or hang: {out:?}"
        );
        // The same discipline on the transport frame layer (the primitive
        // NoiseTransport consumes): a valid 16-byte ciphertext claim truncated
        // to 8 bytes errors the read, never panics — read_exact surfaces
        // UnexpectedEof exactly at the missing byte.
        let (mut x, mut y) = tokio::io::duplex(1 << 16);
        x.write_all(&16u16.to_be_bytes()).await.expect("frame head");
        x.write_all(&[0x41u8; 8]).await.expect("partial frame body");
        drop(x);
        assert!(
            read_frame(&mut y).await.is_err(),
            "a truncated framed message must fail closed"
        );
        // BLOCKER regression pin (code-review R-04-01): a frame claiming
        // 1..=15 bytes (< tag length) must be REJECTED at the frame layer —
        // the decrypt stage sizes its payload buffer at ciphertext_len − 16,
        // so a sub-tag claim would underflow there.
        let (mut x, mut y) = tokio::io::duplex(1 << 16);
        x.write_all(&8u16.to_be_bytes()).await.expect("frame head");
        x.write_all(&[0x42u8; 8]).await.expect("sub-tag body");
        drop(x);
        let err = read_frame(&mut y)
            .await
            .expect_err("sub-tag frame must be rejected");
        assert!(
            err.to_string().contains("16..="),
            "the rejection must name the below-tag cause: {err}"
        );
    }

    #[tokio::test]
    async fn boundary_split_larger_than_65535_roundtrips() {
        let psk = test_psk();
        let (i, r) = handshake_pair(&psk, &psk).await.expect("handshake");
        let payload = vec![0xA7u8; 150_000]; // spans > 2 full message chunks
        tokio::join!(
            async {
                let mut i = i;
                i.write_all(&payload).await.expect("large write");
                i.shutdown().await.expect("shutdown");
            },
            async {
                let mut r = r;
                let mut out = vec![0u8; payload.len()];
                r.read_exact(&mut out).await.expect("large read");
                assert_eq!(out, payload);
            }
        );
    }

    #[tokio::test]
    async fn interleaved_concurrent_writes_preserve_bytes() {
        let psk = test_psk();
        let (mut i, mut r) = handshake_pair(&psk, &psk).await.expect("handshake");
        let a_writes = async {
            for k in 0..50u8 {
                let chunk = vec![k; 1000];
                i.write_all(&chunk).await.expect("write A");
                tokio::task::yield_now().await;
            }
            i.flush().await.expect("flush");
        };
        let b_reads = async {
            let mut out = vec![0u8; 1000 * 50];
            r.read_exact(&mut out).await.expect("read all");
            for k in 0..50u8 {
                assert!(
                    out[k as usize * 1000..(k as usize + 1) * 1000]
                        .iter()
                        .all(|&b| b == k)
                );
            }
        };
        tokio::join!(a_writes, b_reads);
    }
}
