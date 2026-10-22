//! yamux 0.14.1 + snow 0.10.0 decision spike (plan 01-04, D-07).
//!
//! Every `#[test]` in this file is recorded evidence pinning decision D4 and the
//! Noise pattern constants BEFORE Phase 3 (mux) and Phase 4 (crypto) commit to
//! them. The tests run in-process under `cargo test --all-targets` on all three
//! CI OSes and double as OPS-03 cross-platform build evidence. All spike crates
//! are dev-dependencies only (D-08), so the release binary never links
//! yamux/snow/tokio-util/futures — machine-proven by `spike_deps_are_dev_only`.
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

#[cfg(test)]
use futures::StreamExt;
#[cfg(test)]
use futures::channel::mpsc;
#[cfg(test)]
use futures::future::poll_fn;
#[cfg(test)]
use std::io;
#[cfg(test)]
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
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

/// D-08 as a machine-checked manifest invariant: yamux/snow/tokio-util live
/// under [dev-dependencies] only (futures too — the spike's poll_fn facade), so
/// `cargo build --release` can never link the mux/crypto into the shipped binary.
#[test]
fn spike_deps_are_dev_only() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let raw = std::fs::read_to_string(manifest).expect("read Cargo.toml");
    let doc: toml::Value = toml::from_str(&raw).expect("parse Cargo.toml as a document");

    let deps = doc
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .expect("[dependencies] table present");
    for name in ["yamux", "snow", "tokio-util"] {
        assert!(
            !deps.contains_key(name),
            "{name} leaked into [dependencies]; D-08 keeps it dev-only"
        );
    }

    let dev = doc
        .get("dev-dependencies")
        .and_then(toml::Value::as_table)
        .expect("[dev-dependencies] table present");
    for name in ["yamux", "snow", "tokio-util", "futures"] {
        assert!(
            dev.contains_key(name),
            "{name} must be pinned in [dev-dependencies]"
        );
    }
}

/// The example target exists so its `#[test]`s ride `cargo test --all-targets`
/// (D-07). For the bin-mode compile (also what CI's clippy job builds) the
/// spike needs only a trivial entry point.
fn main() {}
