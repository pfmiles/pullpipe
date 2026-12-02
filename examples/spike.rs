//! yamux 0.14.1 + snow 0.10.0 decision spike (plan 01-04, D-07).
//!
//! Every `#[test]` in this file is recorded evidence pinning decision D4 and the
//! Noise pattern constants BEFORE Phase 3 (mux) and Phase 4 (crypto) commit to
//! them. The tests run in-process under `cargo test --all-targets` on all three
//! CI OSes and double as OPS-03 cross-platform build evidence. The M1 promotion
//! (plan 03-01, task 1) moved yamux/futures/tokio-util dev→main at the unchanged
//! spike pins; snow stays dev-only so the release binary never links Phase-4
//! crypto early — the D-08 discipline machine-proven by `spike_deps_are_dev_only`.
//!
//! yamux idioms (source-verified against yamux v0.14.1 — RESEARCH.md Pattern 6):
//! - ONE task per `Connection` drives `poll_next_inbound` in a loop until EOF;
//!   never drive a Connection through tokio read/write loops.
//! - Explicit `Configuration`: `Config::default()` + `set_max_num_streams(16)` +
//!   `set_max_connection_receive_window(Some(8 MiB))` (the window must stay ≥
//!   `256 KiB * max_num_streams`, the yamux per-stream credit invariant).
//! - Half-close: tokio `w.shutdown()` → `Stream::poll_close` → yamux FIN frame;
//!   the peer drains remaining data, reads EOF, and can still write (T1).
//! - Reset: dropping a `Stream` without `poll_close` emits a yamux RST frame
//!   (`on_drop_stream`); the peer reads EOF (`// stream has been reset`) and its
//!   next write fails with `io::ErrorKind::WriteZero` (T2) — FIN≠RST observable
//!   at the pipeline level (src/connection/stream.rs:207,355).
//!
//! snow idioms (source-verified against snow v0.10.0 — RESEARCH.md Pattern 7):
//! - Fully synchronous — called directly inside the async test bodies, no
//!   spawn_blocking.
//! - `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact, 3 messages) and
//!   `Noise_KK_25519_ChaChaPoly_BLAKE2s` (reconnect on persisted statics, 2
//!   messages) both handshake to `TransportState`.
//! - Framing: u16 big-endian length prefix via `to_be_bytes` — a complete
//!   frame header because `MAXMSGLEN == 65535 == u16::MAX`; buffers are
//!   `MAXMSGLEN`-sized and every read/write is sliced by the returned `usize`,
//!   never the buffer capacity.

#[cfg(test)]
use futures::StreamExt;
#[cfg(test)]
use futures::channel::mpsc;
#[cfg(test)]
use futures::future::poll_fn;
#[cfg(test)]
use snow::params::NoiseParams;
#[cfg(test)]
use snow::{Builder, HandshakeState};
#[cfg(test)]
use std::io;
#[cfg(test)]
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, DuplexStream};
#[cfg(test)]
use tokio_util::compat::{Compat, FuturesAsyncReadCompatExt, TokioAsyncReadCompatExt};
#[cfg(test)]
use yamux::{Config, Connection, Mode, Stream};

/// Duplex wire capacity for the two yamux endpoints — the spike's in-memory
/// two-endpoint "socket" pair (RESEARCH Pattern 6).
#[cfg(test)]
const WIRE_CAPACITY: usize = 64 * 1024;

/// Explicit Configuration values recorded for Phase 3 (RESEARCH Pattern 6).
#[cfg(test)]
const MAX_NUM_STREAMS: usize = 16;
/// Must satisfy yamux's invariant `>= 256 KiB * max_num_streams` (16 * 256 KiB
/// = 4 MiB; the plan's 8 MiB clears it with headroom).
#[cfg(test)]
const CONNECTION_RX_WINDOW: Option<usize> = Some(8 * 1024 * 1024);

/// Constant Noise prologue for domain separation (RESEARCH Pattern 7).
#[cfg(test)]
const NOISE_PROLOGUE: &[u8] = b"pullpipe-v1";

/// 32-byte pairing secret for the psk0 slot — it mixes into the chain key and
/// NEVER crosses the wire (RESEARCH Code Example 6).
#[cfg(test)]
const PAIRING_PSK: [u8; 32] = [0x24u8; 32];

/// snow's per-message cap, `MAXMSGLEN = 65535` (source-verified: snow v0.10.0
/// src/constants.rs). The `snow::constants` module is PRIVATE in 0.10.0, so the
/// spike pins the exact value locally; `spike_u16_be_frame_max` asserts it, and
/// all buffers are sized to it (RESEARCH Pattern 7).
#[cfg(test)]
const MAXMSGLEN: usize = 65535;

/// The spike's explicit client-side Configuration. The 0.13-era field names
/// (`receive_window`, `max_buffer_size`, `window_update_mode`) do not exist in
/// 0.14.1 and are deliberately absent here.
#[cfg(test)]
fn client_config() -> Config {
    let mut cfg = Config::default();
    cfg.set_max_num_streams(MAX_NUM_STREAMS);
    cfg.set_max_connection_receive_window(CONNECTION_RX_WINDOW);
    cfg
}

/// The ONE owner task per connection: drives `poll_next_inbound` until the
/// connection yields `None` (EOF/closed). An inbound stream the client side of
/// these tests never uses is accepted and dropped locally.
#[cfg(test)]
fn drive(mut conn: Connection<Compat<DuplexStream>>) {
    tokio::spawn(async move {
        loop {
            match poll_fn(|cx| conn.poll_next_inbound(cx)).await {
                Some(Ok(_stream)) => {}
                Some(Err(_e)) => break,
                None => break,
            }
        }
    });
}

/// The same drive loop for the server side, except remote-opened streams are
/// handed to the test body through an unbounded channel.
#[cfg(test)]
fn drive_delivering(
    mut conn: Connection<Compat<DuplexStream>>,
    deliver: mpsc::UnboundedSender<Stream>,
) {
    tokio::spawn(async move {
        loop {
            match poll_fn(|cx| conn.poll_next_inbound(cx)).await {
                Some(Ok(stream)) => {
                    if deliver.unbounded_send(stream).is_err() {
                        break;
                    }
                }
                Some(Err(_e)) => break,
                None => break,
            }
        }
    });
}

/// T1 (half-close → FIN) survives the mux: after A's shutdown-write, B drains
/// the payload, reads EOF, writes a reply on the same stream, and A still
/// receives it — half-close is per-direction (RESEARCH Pattern 6).
#[tokio::test]
async fn spike_yamux_half_close_fin_and_reply() {
    let (wire_a, wire_b) = tokio::io::duplex(WIRE_CAPACITY);
    let mut conn_a = Connection::new(wire_a.compat(), client_config(), Mode::Client);
    let (tx_b, mut rx_b) = mpsc::unbounded::<Stream>();
    let conn_b = Connection::new(wire_b.compat(), Config::default(), Mode::Server);

    // A opens the outbound stream up front (`poll_new_outbound` completes
    // without socket progress); THEN one drive task per side pumps the wire.
    let stream_a = poll_fn(|cx| conn_a.poll_new_outbound(cx))
        .await
        .expect("A opens an outbound stream");
    drive(conn_a);
    drive_delivering(conn_b, tx_b);

    // tokio half-close idiom over the compat writer: write, then shutdown the
    // write half — the shutdown maps down to Stream::poll_close → yamux FIN.
    let (mut r_a, mut w_a) = tokio::io::split(stream_a.compat());
    w_a.write_all(b"hello").await.expect("A writes payload");
    w_a.shutdown().await.expect("A half-closes (FIN)");

    // B accepts the stream and drains the payload, then reads EOF.
    let stream_b = rx_b.next().await.expect("B accepts the stream");
    let mut io_b = stream_b.compat();
    let mut got = Vec::new();
    let mut chunk = [0u8; 64];
    loop {
        let n = io_b.read(&mut chunk).await.expect("B reads");
        if n == 0 {
            break; // EOF after the FIN
        }
        got.extend_from_slice(&chunk[..n]);
    }
    assert_eq!(
        got,
        b"hello".as_slice(),
        "B must drain A's payload before the FIN-EOF"
    );

    // B's write side survives a peer FIN — half-close is per-direction (T1).
    io_b.write_all(b"reply!")
        .await
        .expect("B writes a reply after A's FIN");

    // A still reads the reply — the reverse flow survived the half-close.
    let mut reply = [0u8; 16];
    let n = r_a.read(&mut reply).await.expect("A reads the reply");
    assert_eq!(&reply[..n], b"reply!");
}

/// T2 (reset → RST) is observably distinct from FIN: A drops its stream
/// WITHOUT any shutdown/poll_close, so yamux emits an RST frame
/// (`on_drop_stream`); B's read hits EOF and B's next write fails with
/// `io::ErrorKind::WriteZero` — the exact FIN≠RST distinction Phase 3 needs.
#[tokio::test]
async fn spike_yamux_reset_writezero() {
    let (wire_a, wire_b) = tokio::io::duplex(WIRE_CAPACITY);
    let mut conn_a = Connection::new(wire_a.compat(), client_config(), Mode::Client);
    let (tx_b, mut rx_b) = mpsc::unbounded::<Stream>();
    let conn_b = Connection::new(wire_b.compat(), Config::default(), Mode::Server);

    let stream_a = poll_fn(|cx| conn_a.poll_new_outbound(cx))
        .await
        .expect("A opens an outbound stream");
    drive(conn_a);
    drive_delivering(conn_b, tx_b);

    let mut io_a = stream_a.compat();
    io_a.write_all(b"partial payload")
        .await
        .expect("A writes part of a message");
    drop(io_a); // NO shutdown, NO poll_close → reset the stream (RST)

    let stream_b = rx_b.next().await.expect("B accepts the stream");
    let mut io_b = stream_b.compat();

    // B's read drains what was sent, then hits EOF — the yamux source marks
    // this exact path `// stream has been reset`.
    let mut got = Vec::new();
    let mut chunk = [0u8; 64];
    loop {
        let n = io_b
            .read(&mut chunk)
            .await
            .expect("B reads to EOF after the reset");
        if n == 0 {
            break;
        }
        got.extend_from_slice(&chunk[..n]);
    }
    assert_eq!(got, b"partial payload".as_slice());

    // B's next write fails with WriteZero — never the outcome after a FIN (T2).
    let err = io_b
        .write_all(b"x")
        .await
        .expect_err("a write after a reset must fail");
    assert_eq!(
        err.kind(),
        io::ErrorKind::WriteZero,
        "RST must surface as WriteZero, not as a clean FIN"
    );
}

/// D-08 as a machine-checked manifest invariant across the M1 + Phase-4
/// promotions: the spike-validated transport pins (yamux/futures/tokio-util)
/// are main dependencies at the IDENTICAL `=x.y.z` pins — version churn is
/// forbidden — and snow moved dev→main at its identical `=0.10.0` pin in the
/// deliberate D-04-08 promotion (04-01 PLAN PART A, commit 723e5e6; production
/// crypto in src/crypto.rs links it now). Snow must live ONLY in
/// [dependencies] at that pin (one home per pin); the rest of the spike-only
/// crates stay dev-dependencies so the release binary never links them.
#[test]
fn spike_deps_are_dev_only() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let raw = std::fs::read_to_string(manifest).expect("read Cargo.toml");
    let doc: toml::Value = toml::from_str(&raw).expect("parse Cargo.toml as a document");

    let deps = doc
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .expect("[dependencies] table present");
    // The M1 promotion (03-01, task 1): the three spike-validated transport
    // pins are main dependencies now, promoted at the exact versions already
    // proven and already in Cargo.lock — zero churn.
    for (name, pin) in [
        ("yamux", "=0.14.1"),
        ("futures", "=0.3.34"),
        ("tokio-util", "=0.7.20"),
    ] {
        let entry = deps.get(name).unwrap_or_else(|| {
            panic!("{name} must be promoted into [dependencies] (D-08 M1 promotion)")
        });
        let claimed = match entry {
            toml::Value::String(s) => s.as_str(),
            toml::Value::Table(t) => t.get("version").and_then(toml::Value::as_str).unwrap_or(""),
            other => panic!("unexpected manifest shape for {name}: {other:?}"),
        };
        assert!(
            claimed.contains(pin),
            "{name} promotion drifted from its spike-validated pin {pin}"
        );
    }
    // D-04-08 (04-01 deps promotion, commit 723e5e6): snow was spike-validated
    // as a dev-dependency and is promoted dev→main at the identical =0.10.0
    // pin — production crypto (src/crypto.rs) links it now. The pre-D-04-08
    // guard inverted: after the deliberate promotion snow must be IN
    // [dependencies] at the pin, and in no other table (one home per pin).
    match deps.get("snow") {
        Some(toml::Value::String(s)) => assert!(
            s == "=0.10.0",
            "snow promotion drifted from its spike-validated pin =0.10.0"
        ),
        Some(toml::Value::Table(t)) => {
            let v = t.get("version").and_then(toml::Value::as_str).unwrap_or("");
            assert!(
                v.contains("=0.10.0"),
                "snow promotion drifted from its spike-validated pin =0.10.0"
            );
        }
        other => panic!(
            "snow must be promoted into [dependencies] at =0.10.0 per D-04-08 (one home per pin): {other:?}"
        ),
    }

    let dev = doc
        .get("dev-dependencies")
        .and_then(toml::Value::as_table)
        .expect("[dev-dependencies] table present");
    for name in ["yamux", "futures", "tokio-util"] {
        assert!(
            !dev.contains_key(name),
            "{name} must leave [dev-dependencies] after the M1 promotion (one home per pin)"
        );
    }
    assert!(
        !dev.contains_key("snow"),
        "snow must move out of [dev-dependencies] after the D-04-08 promotion (one home per pin)"
    );
}

// ─────────────────────────── snow 0.10.0 half ────────────────────────────

/// Writes a u16 big-endian length prefix followed by the bytes. The u16 header
/// is a COMPLETE frame header because snow caps every message at
/// `MAXMSGLEN = 65535` (u16 capacity) — this pump is the seed of Phase 4's
/// length-delimited transport (RESEARCH Pattern 7).
#[cfg(test)]
async fn frame_write<W>(w: &mut W, buf: &[u8]) -> io::Result<()>
where
    W: AsyncWrite + Unpin,
{
    let len = (buf.len() as u16).to_be_bytes();
    w.write_all(&len).await?;
    w.write_all(buf).await?;
    Ok(())
}

/// Reads a u16 big-endian length prefix, then exactly that many payload bytes
/// into `into` (resized); returns the payload length.
#[cfg(test)]
async fn frame_read<R>(r: &mut R, into: &mut Vec<u8>) -> io::Result<usize>
where
    R: AsyncRead + Unpin,
{
    let mut len = [0u8; 2];
    r.read_exact(&mut len).await?;
    let n = u16::from_be_bytes(len) as usize;
    into.resize(n, 0);
    r.read_exact(into).await?;
    Ok(n)
}

/// Pure encoder mirroring `frame_write`, so the test can assert the exact
/// on-wire length prefix produced by `to_be_bytes`.
#[cfg(test)]
fn frame_encode(buf: &[u8]) -> Vec<u8> {
    let len = (buf.len() as u16).to_be_bytes();
    let mut out = Vec::with_capacity(2 + buf.len());
    out.extend_from_slice(&len);
    out.extend_from_slice(buf);
    out
}

/// Alternates `write_message`/`read_message` over the u16-BE framed duplex
/// halves until BOTH handshakes report finished (3 messages for XXpsk0, 2 for
/// KK). snow is fully synchronous — called directly in the async body, no
/// spawn_blocking (RESEARCH Pattern 7).
#[cfg(test)]
async fn pump_handshake(
    initiator: &mut HandshakeState,
    responder: &mut HandshakeState,
    w_i: &mut (impl AsyncWrite + Unpin),
    r_i: &mut (impl AsyncRead + Unpin),
    w_r: &mut (impl AsyncWrite + Unpin),
    r_r: &mut (impl AsyncRead + Unpin),
) {
    let mut out = vec![0u8; MAXMSGLEN];
    let mut incoming = vec![0u8; MAXMSGLEN];

    // Message 1 is always initiator → responder.
    let n = initiator
        .write_message(&[], &mut out)
        .expect("initiator writes handshake message 1");
    frame_write(w_i, &out[..n]).await.expect("send message 1");

    loop {
        if !responder.is_handshake_finished() {
            let len = frame_read(r_r, &mut incoming)
                .await
                .expect("responder reads a frame");
            responder
                .read_message(&incoming[..len], &mut out)
                .expect("responder reads handshake message");
            if !responder.is_handshake_finished() {
                let n = responder
                    .write_message(&[], &mut out)
                    .expect("responder writes handshake message");
                frame_write(w_r, &out[..n])
                    .await
                    .expect("send responder message");
            }
        }
        if !initiator.is_handshake_finished() {
            let len = frame_read(r_i, &mut incoming)
                .await
                .expect("initiator reads a frame");
            initiator
                .read_message(&incoming[..len], &mut out)
                .expect("initiator reads handshake message");
            if !initiator.is_handshake_finished() {
                let n = initiator
                    .write_message(&[], &mut out)
                    .expect("initiator writes handshake message");
                frame_write(w_i, &out[..n])
                    .await
                    .expect("send initiator message");
            }
        }
        if initiator.is_handshake_finished() && responder.is_handshake_finished() {
            break;
        }
    }
}

/// First contact: snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s`,
/// completes the 3-message psk0 handshake to TransportState, captures the
/// remote static for later KK reconnects, and round-trips a transport payload
/// byte-for-byte (RESEARCH Pattern 7 / Code Example 6).
#[tokio::test]
async fn spike_noise_xxpsk0_first_contact() {
    // This parse succeeding at setup IS the acceptance evidence for the locked
    // first-contact pattern constant.
    let params: NoiseParams = "Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s"
        .parse()
        .expect("snow 0.10.0 must accept the locked XXpsk0 pattern string");

    // generate_keypair borrows the builder (`&self`) — the builder stays usable.
    let b = || Builder::new(params.clone());
    let kp_i = b().generate_keypair().expect("initiator static");
    let kp_r = b().generate_keypair().expect("responder static");

    let mut hs_i = b()
        .prologue(NOISE_PROLOGUE)
        .expect("set prologue")
        .psk(0, &PAIRING_PSK)
        .expect("set psk0")
        .local_private_key(&kp_i.private)
        .expect("initiator local static")
        .build_initiator()
        .expect("XXpsk0 initiator builds");
    let mut hs_r = b()
        .prologue(NOISE_PROLOGUE)
        .expect("set prologue")
        .psk(0, &PAIRING_PSK)
        .expect("set psk0")
        .local_private_key(&kp_r.private)
        .expect("responder local static")
        .build_responder()
        .expect("XXpsk0 responder builds");

    let (wire_a, wire_b) = tokio::io::duplex(WIRE_CAPACITY);
    let (mut r_i, mut w_i) = tokio::io::split(wire_a);
    let (mut r_r, mut w_r) = tokio::io::split(wire_b);

    pump_handshake(&mut hs_i, &mut hs_r, &mut w_i, &mut r_i, &mut w_r, &mut r_r).await;

    assert!(
        hs_i.is_handshake_finished(),
        "XXpsk0 = 3 messages; initiator must finish"
    );
    assert!(
        hs_r.is_handshake_finished(),
        "XXpsk0 = 3 messages; responder must finish"
    );

    // First contact reveals the responder static — persisted for KK reconnects.
    let their_static = hs_i
        .get_remote_static()
        .expect("XXpsk0 must reveal the remote static");
    assert_eq!(
        their_static,
        kp_r.public.as_slice(),
        "captured static must be the responder's public key"
    );

    let mut t_i = hs_i.into_transport_mode().expect("initiator transport");
    let mut t_r = hs_r.into_transport_mode().expect("responder transport");

    // Transport round-trip, byte-for-byte, using the returned usize lengths.
    let payload = b"first-contact payload";
    let mut frame = vec![0u8; MAXMSGLEN];
    let n = t_i
        .write_message(payload, &mut frame)
        .expect("transport write");
    frame_write(&mut w_i, &frame[..n])
        .await
        .expect("send ciphertext");
    let mut wire = vec![0u8; MAXMSGLEN];
    let len = frame_read(&mut r_r, &mut wire).await.expect("read frame");
    let mut plain = vec![0u8; MAXMSGLEN];
    let m = t_r
        .read_message(&wire[..len], &mut plain)
        .expect("transport read");
    assert_eq!(&plain[..m], payload);
}

/// Reconnect: `Noise_KK_25519_ChaChaPoly_BLAKE2s` handshakes over persisted
/// statics (`local_private_key` + `remote_public_key` on BOTH sides), its
/// 2-message flux completes to TransportState, and a payload round-trips.
/// KK requires pre-known remote statics — snow enforces this at build time
/// with `Error::Prereq(RemotePublicKey)` (RESEARCH Pattern 7).
#[tokio::test]
async fn spike_noise_kk_reconnect() {
    let params: NoiseParams = "Noise_KK_25519_ChaChaPoly_BLAKE2s"
        .parse()
        .expect("snow 0.10.0 must accept the locked KK reconnect pattern string");

    // The persisted statics produced at first contact.
    let b = || Builder::new(params.clone());
    let kp_i = b().generate_keypair().expect("initiator static");
    let kp_r = b().generate_keypair().expect("responder static");

    // Build-time prerequisite enforcement: KK without a pre-known remote
    // static must fail with the Prereq error, on either side.
    let prereq = b()
        .local_private_key(&kp_i.private)
        .expect("set local static")
        .build_initiator();
    assert!(
        matches!(
            prereq,
            Err(snow::Error::Prereq(
                snow::error::Prerequisite::RemotePublicKey
            ))
        ),
        "KK initiator without a remote static must fail with Error::Prereq(RemotePublicKey)"
    );

    let mut hs_i = b()
        .prologue(NOISE_PROLOGUE)
        .expect("set prologue")
        .local_private_key(&kp_i.private)
        .expect("initiator persisted static")
        .remote_public_key(&kp_r.public)
        .expect("initiator learned remote static")
        .build_initiator()
        .expect("KK initiator builds on persisted statics");
    let mut hs_r = b()
        .prologue(NOISE_PROLOGUE)
        .expect("set prologue")
        .local_private_key(&kp_r.private)
        .expect("responder persisted static")
        .remote_public_key(&kp_i.public)
        .expect("responder learned remote static")
        .build_responder()
        .expect("KK responder builds on persisted statics");

    let (wire_a, wire_b) = tokio::io::duplex(WIRE_CAPACITY);
    let (mut r_i, mut w_i) = tokio::io::split(wire_a);
    let (mut r_r, mut w_r) = tokio::io::split(wire_b);

    pump_handshake(&mut hs_i, &mut hs_r, &mut w_i, &mut r_i, &mut w_r, &mut r_r).await;

    assert!(
        hs_i.is_handshake_finished() && hs_r.is_handshake_finished(),
        "KK = 2 messages; both sides must finish"
    );

    let mut t_i = hs_i.into_transport_mode().expect("KK initiator transport");
    let mut t_r = hs_r.into_transport_mode().expect("KK responder transport");

    let payload = b"reconnect payload";
    let mut frame = vec![0u8; MAXMSGLEN];
    let n = t_i
        .write_message(payload, &mut frame)
        .expect("transport write");
    frame_write(&mut w_i, &frame[..n])
        .await
        .expect("send ciphertext");
    let mut wire = vec![0u8; MAXMSGLEN];
    let len = frame_read(&mut r_r, &mut wire).await.expect("read frame");
    let mut plain = vec![0u8; MAXMSGLEN];
    let m = t_r
        .read_message(&wire[..len], &mut plain)
        .expect("transport read");
    assert_eq!(&plain[..m], payload);
}

/// The u16-BE frame header is complete: a 256-byte message produces the exact
/// bytes 0x01 0x00 (big-endian, via `to_be_bytes`) and a 65535-byte
/// (MAXMSGLEN) message round-trips through `frame_read` intact.
#[tokio::test]
async fn spike_u16_be_frame_max() {
    assert_eq!(
        MAXMSGLEN, 65535,
        "the u16 frame header's capacity rationale"
    );

    // 256 bytes → length prefix bytes must be 0x01 0x00 in that order.
    let msg = vec![0xABu8; 256];
    let framed = frame_encode(&msg);
    assert_eq!(&framed[..2], &[0x01, 0x00], "u16 length must be big-endian");
    assert_eq!(framed.len(), 2 + 256);

    // A MAXMSGLEN (65535) message round-trips intact. The frame (2 + 65535
    // bytes) cannot fit a single small duplex fill, so encode and decode run
    // concurrently (tokio::join!) over a big-enough duplex.
    let big: Vec<u8> = (0..=255u8).cycle().take(MAXMSGLEN).collect();
    assert_eq!(big.len(), 65535);
    let (wire_a, wire_b) = tokio::io::duplex(256 * 1024);
    let (mut ar, mut aw) = tokio::io::split(wire_a);
    let (mut br, mut bw) = tokio::io::split(wire_b);
    let mut back = Vec::new();
    let (sent, read) = tokio::join!(frame_write(&mut aw, &big), frame_read(&mut br, &mut back),);
    sent.expect("write 65535-byte frame");
    read.expect("read 65535-byte frame");
    assert_eq!(back, big, "65535-byte frame must round-trip intact");

    // And the reverse direction through the same pump.
    let mut back2 = Vec::new();
    let (sent, read) = tokio::join!(frame_write(&mut bw, &big), frame_read(&mut ar, &mut back2),);
    sent.expect("write reverse frame");
    read.expect("read reverse frame");
    assert_eq!(
        back2, big,
        "reverse-direction 65535-byte frame must round-trip"
    );
}

/// The example target exists so its `#[test]`s ride `cargo test --all-targets`
/// (D-07). For the bin-mode compile (also what CI's clippy job builds) the
/// spike needs only a trivial entry point.
fn main() {}
