# SPIKE: yamux 0.14.1 + snow 0.10.0 — D4 and Noise pattern constants

**Runs as:** `examples/spike.rs` — six `#[test]`s under `cargo test --all-targets` (in-process, no spawned binary).
**Performed:** plan 01-04, phase 01-scaffolding-toolchain, 2026-10-22.
**Decision effect:** PROJECT.md Key Decisions D4 Outcome row + the new Noise-constants row receive ONLY the final
locked sentences; the full evidence lives here (D-07 — the report is the log, the Key Decisions table is the contract).

## Purpose

Settle decision D4 (existing mux library) and the Noise pattern constants BEFORE Phase 3 (mux) and Phase 4
(crypto) design against them, instead of re-deriving library behaviors mid-flight. Every claim below was exercised
as an executed assertion, not read from documentation: the dependency versions are the exact pins in
`Cargo.toml` (`yamux = "=0.14.1"`, `snow = "=0.10.0"`, `tokio-util = "=0.7.20"`, `futures = "=0.3.34"`, all
dev-dependencies per D-08).

## Result

**All six `#[test]`s green** — 6/6 pass on `cargo test --all-targets` (macOS aarch64, pinned toolchain 1.85.1),
plus `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all -- --check` clean. The same six tests ride
the 3-OS CI matrix (ubuntu/macos/windows) and double as OPS-03 cross-platform build evidence.

| Test | Asserts | Observed |
|------|---------|----------|
| `spike_yamux_half_close_fin_and_reply` | T1: after A's `shutdown()` of the write half, B drains the payload, reads `Ok(0)` EOF, writes a reply on the same stream, and A receives it — half-close maps to FIN and is per-direction, so the reverse flow survives. | PASS — reply received byte-for-byte after the FIN-EOF. |
| `spike_yamux_reset_writezero` | T2: A drops its stream WITHOUT `poll_close`; B's read drains the partial payload then hits EOF, and B's NEXT write fails with `io::ErrorKind::WriteZero`. FIN and RST are observably distinct at the pipeline level. | PASS — partial payload drained, EOF, then `WriteZero` on write. |
| `spike_deps_are_dev_only` | D-08: the parsed `Cargo.toml` `[dependencies]` table contains NO `yamux`/`snow`/`tokio-util` keys, and `[dev-dependencies]` contains `yamux`, `snow`, `tokio-util`, AND `futures`. | PASS — the release binary can never link the mux/crypto/bridge. |
| `spike_noise_xxpsk0_first_contact` | snow 0.10.0 parses `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s`, completes the 3-message handshake to `TransportState`, captures the responder static via `get_remote_static()`, and round-trips a transport payload. | PASS — parse succeeds at setup (the acceptance evidence), 3 messages, static captured matches the responder public key, payload byte-for-byte. |
| `spike_noise_kk_reconnect` | snow 0.10.0 parses `Noise_KK_25519_ChaChaPoly_BLAKE2s`; both sides set `local_private_key` + `remote_public_key` (persisted statics); the 2-message handshake reaches `TransportState`; a payload round-trips. Building KK WITHOUT a remote static fails with `Error::Prereq(RemotePublicKey)` (snow's build-time prerequisite enforcement). | PASS — both the positive and the Prereq-negative assertions hold. |
| `spike_u16_be_frame_max` | A 256-byte message frames with length bytes exactly `0x01 0x00` (big-endian, `to_be_bytes`); a 65535-byte (`MAXMSGLEN`) message round-trips through `frame_read` intact, both directions. | PASS — the u16-BE header is a complete frame header at the message cap. |

## yamux 0.14.1 — idioms proven (Phase 3 must adopt)

- **One drive task per `Connection`.** `futures::future::poll_fn(|cx| conn.poll_next_inbound(cx))` in a
  `loop` until `Ok(None)`. Never drive a `Connection` through tokio `read()` loops (locked anti-pattern).
  The drive task both flushes outbound frames (queued `StreamCommand`s) and yields remote-opened streams —
  the spike hands them to the test body via an unbounded channel (`futures::channel::mpsc`, because the
  pinned tokio feature set intentionally excludes `sync`).
- **Explicit Configuration (client side), with the values Phase 3 should start from:**
  `Config::default()` → `set_max_num_streams(16)` → `set_max_connection_receive_window(Some(8 * 1024 * 1024))`.
  The 8 MiB window satisfies yamux's own invariant (window ≥ `256 KiB × max_num_streams`; 16 × 256 KiB = 4 MiB)
  with headroom. The 0.13-era field names `receive_window` / `max_buffer_size` / `window_update_mode` do NOT
  exist in 0.14.1. The server side runs `Config::default()` (1 GiB window, 512 streams) in the spike.
- **Outbound streams:** `poll_new_outbound` completes before the drive task starts (no socket progress
  needed); it returns a `Stream` usable from any task via its internal command channel.
- **FIN (half-close):** tokio's `write-half.shutdown()` maps down through
  `tokio_util::compat` → `Stream::poll_close` → the yamux FIN frame. The peer drains remaining buffered
  data, reads `Ok(0)` EOF, and its write side keeps working (`can_write` excludes only
  `SendClosed | Closed`). This is the exact T1 contract.
- **RST (reset):** dropping a `Stream` WITHOUT `poll_close` triggers `on_drop_stream` → a DATA frame with
  the RST flag. The peer reads EOF (yamux source marks the path `// stream has been reset`,
  connection/stream.rs:355 — reads return `Ok(0)` when buffered data is drained and `can_read()` is false)
  and the next write fails with `io::ErrorKind::WriteZero` ("connection is closed",
  connection/stream.rs:207). Checked against the vendored v0.14.1 source, not training memory.
- **Bridge:** `tokio_util::compat` both directions — `DuplexStream.compat()` (tokio → futures) feeds
  `Connection::new(sock, cfg, Mode::Client|Server)`, and `Stream.compat()` (futures → tokio) feeds
  `tokio::io::split` + `AsyncReadExt`/`AsyncWriteExt`. Note for Phase 3: `Compat::new` is a PRIVATE
  constructor in tokio-util 0.7.20 — the public entry points are the `compat()`/`compat_write()` extension
  traits (`FuturesAsyncReadCompatExt`/`TokioAsyncReadCompatExt`).

## snow 0.10.0 — facts proven (Phase 4 must adopt)

- **Pattern constants accepted, verbatim, as locked:**
  `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact) and `Noise_KK_25519_ChaChaPoly_BLAKE2s`
  (reconnect on persisted statics). Both parse into `NoiseParams` and build to `TransportState`.
- **XXpsk0 first contact:** both sides set `local_private_key` (statics via `generate_keypair()` — which
  borrows, not consumes, the builder), `psk(0, &[0x24u8; 32])` (the psk0 slot; the 32-byte pairing secret
  mixes into the chain key and never crosses the wire), and the constant prologue `b"pullpipe-v1"`.
  3 messages; `get_remote_static()` on the initiator yields the responder's public key (the persisted static
  for KK reconnects); `into_transport_mode()` on both ends, then round-trip.
- **KK reconnect:** 2 messages; BOTH sides set `local_private_key` AND `remote_public_key`. snow enforces the
  prerequisite at build time: omitting the remote static fails with
  `Error::Prereq(Prerequisite::RemotePublicKey)` — asserted in the test.
- **Synchronous, CPU-only:** all calls run directly inside the async test bodies; no `spawn_blocking` needed
  (X25519/ChaCha20-Poly1305/BLAKE2s work is microsecond-scale).
- **Framing seed for Phase 4's transport pump:** a u16 big-endian length prefix (always produced by
  `to_be_bytes`) followed by the message — a COMPLETE frame header because snow caps every message at
  `MAXMSGLEN = 65535 = u16::MAX` (source-verified snow v0.10.0 src/constants.rs; note the `snow::constants`
  module is PRIVATE in 0.10.0 — Phase 4 code must define its own 65535 constant or size by
  callers' messages). Buffers sized `MAXMSGLEN` (± `TAGLEN = 16` overhead); every read/write result is
  sliced by the returned `usize`, never the buffer capacity — `write_message` returns `Err` when its message
  buffer is too small (the classic handshake dead-end).

## Deviations from the researched sketch (all transcription-level, verified against vendored source)

1. **`snow::constants::MAXMSGLEN` is not publicly reachable in 0.10.0** (module is private; RESEARCH's
   citation was stale). The spike pins the exact value locally (`const MAXMSGLEN: usize = 65535`) and asserts
   it in `spike_u16_be_frame_max`. No behavior change.
2. **`Compat::new` is private in tokio-util 0.7.20.** The spike uses the public `compat()` extension traits
   instead. No behavior change.
3. **The example target needed a bin-mode shape for CI:** `cargo clippy --all-targets` builds examples as
   bins, so `examples/spike.rs` carries a trivial `fn main() {}` with every spike item under `#[cfg(test)]`
   (the `#[test]` functions are already stripped from non-test builds). This keeps fmt/clippy/test green on
   all three CI OSes.
4. **Discovered and satisfied, not a deviation:** yamux's Config window invariant
   (window ≥ `256 KiB × max_num_streams`) — the plan's explicit values (16 streams, 8 MiB window) clear it.

## Recommendations

- **Phase 3 (mux):** build the glue on `yamux 0.14.1` direct, one `poll_next_inbound` drive task per
  connection, `tokio_util::compat` for the tokio bridge, and start from the spike's explicit Configuration
  values (`max_num_streams(16)`, connection receive window `8 MiB`). Wire FIN from `shutdown()`/`poll_close`
  and RST from stream drop; surface the peer-facing `WriteZero` error as the distinct reset signal (T2).
- **Phase 4 (crypto):** pattern constants are now fixed — `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` for first
  contact and `Noise_KK_25519_ChaChaPoly_BLAKE2s` for reconnects on persisted statics, psk0 = the one-time
  pairing code mixed through the chain (never sent on the wire), constant prologue `b"pullpipe-v1"`.
  Adopt the spike's u16-BE frame pump (`frame_write`/`frame_read` with `to_be_bytes`) as the transport
  framing seed, sized to 65535.
- **Security caveat carried through (CONTEXT/RESEARCH carry-through):** snow upstream's README states the
  crate has no formal cryptographic audit. The wire protocol it implements IS the widely analysed Noise
  protocol (rev 34 patterns); the caveat belongs in the Phase 4 security plan, and the locked
  dev-deps-only structure (D-08) means snow can only ever run inside the released binaries after Phase 4
  deliberately moves it to `[dependencies]`.

## How to re-run

```bash
cargo test --all-targets spike_yamux_half_close_fin_and_reply
cargo test --all-targets spike_yamux_reset_writezero
cargo test --all-targets spike_deps_are_dev_only
cargo test --all-targets spike_noise_xxpsk0_first_contact
cargo test --all-targets spike_noise_kk_reconnect
cargo test --all-targets spike_u16_be_frame_max
# CI parity on one command:
cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check
```

*Spike executed by plan 01-04-via the GSD executor; results recorded in `.planning/PROJECT.md` Key Decisions
as the two locked sentences.*