# Stack Research

**Domain:** Transparent TCP port-forwarding / reverse-tunneling CLI (Rust single binary)
**Researched:** 2026-10-20
**Confidence:** HIGH (all versions verified against crates.io API / official repos on 2026-10-20)

## Recommended Stack

### Core Technologies

| Technology | Version | Purpose | Why Recommended | Confidence |
|------------|---------|---------|-----------------|------------|
| Rust (stable) | 1.85+ | Language | tokio 1.54 (MSRV 1.85), tokio-yamux and snow 0.10 all target ≥1.85; one toolchain line | HIGH |
| tokio | 1.54.0 | Async runtime + TCP I/O | The de-facto standard runtime for Rust network daemons; every other candidate library in this stack is tokio-first. Features: `rt-multi-thread`, `net`, `io-util`, `time`, `macros`, `sync`, `signal`. `copy_bidirectional` is the M0 forwarding core | HIGH |
| yamux | 0.14.1 | Single-connection stream multiplexing | The maintained, spec'd, battle-tested mux (paritytech/libp2p lineage, ~30M downloads). Its frame model — per-stream id, data, **FIN** flag for half-close, **RST** flag, byte-credit **window updates** — maps 1:1 onto the design's required framing semantics (half-close per direction, FIN≠RST, flow-control windows). Runtime-agnostic (`Connection::new(socket, cfg, Mode)` + `poll_new_outbound`/`poll_next_inbound`), so a tokio socket works directly with a thin glue task. 0.13 added dynamic receive-window auto-tuning; 0.13.10 fixed a DoS (GHSA-vxx9-2994-q338). Satisfies decision D4 ("use an existing mux library") without pulling in libp2p | HIGH |
| snow | 0.10.0 | Noise Protocol (X25519 + ChaCha20-Poly1305 + BLAKE2s) | The standard pure-Rust Noise implementation (29M downloads, maintained by mcginty, tracks Noise spec rev 34). Supports PSK position modifiers we need (`Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` style params — psk0 parsing is covered by snow's own param tests). Caveat to carry into the security story: README states no formal audit; the wire protocol itself is the widely-analysed Noise spec | HIGH |
| clap | 4.6.7 | CLI parsing | Use derive API. structopt is deprecated in its favour; hand-rolling parsing buys nothing. `clap_complete` (4.x) for shell completions in M3 | HIGH |
| tracing + tracing-subscriber | 0.1.44 / 0.3.23 | Structured logging | Use `env-filter` feature for `RUST_LOG`; one span per connection and per stream (stream_id field). Keep audit logging separate from tracing (see Supporting Libraries). Do not bother with the `log` facade | HIGH |
| fast_qr | 0.14.0 | QR generation for one-time pairing | Actively maintained (2026-09 release, MIT). Zero-image-dependency: `Mode::Byte`, auto version selection, terminal rendering via Unicode half-blocks (`to_str`) and optional `svg` feature. Enough for a ~150-char pairing payload on a terminal | HIGH |

### Supporting Libraries

| Library | Version | Purpose | When to Use | Confidence |
|---------|---------|---------|-------------|------------|
| tokio-util | 0.7.20 | Codec layer | `LengthDelimitedCodec` for the control-protocol framing (pairing, heartbeat, target mapping) and for the noise transport message pump. `codec` feature only | HIGH |
| anyhow | 1.0.104 | Top-level error type | Binary/CLI layer: contextual errors ("while dialing relay"), `?` ergonomics | HIGH |
| thiserror | 2.0.21 | Library error enums | Protocol crate: `Error::{Handshake, FrameTooLarge, StreamReset(ConnectionError), WindowExceeded, Io(#[from] std::io::Error), ...}` so callers can match on stream-reset vs IO failure | HIGH |
| backoff | 0.4.0 | Reconnect retry for T6 | `tokio` feature; exponential backoff + jitter around tunnel (re)establishment while the local listener stays up. Dormant (2021) but tiny, correct and tokio-compatible; hand-rolled alternative is ~30 LOC if we'd rather drop the dep | MEDIUM |
| directories | 6.0.0 | State dir for persisted keypair | XDG state dir for the static Noise identity key (file mode 0600, `create_dir_all` first) | HIGH |
| data-encoding | 2.11.0+ | Human codes | `BASE32_NOPAD` for the pairing code; avoids pulling a base64 dep just for this | HIGH |
| socket2 | 0.6.5 | Socket-level control | `TcpStream::set_nodelay` covers T3 in production code, but socket2 is needed in tests to force RSTs (`SockRef::set_linger(Duration::ZERO)` then drop ⇒ peer sees ConnectionReset) for the T2 test harness | HIGH |
| serde + serde_json | 1.0.229 / 1.0.154 | Audit log & QR payload | M3 remote-side audit log = JSON Lines (one object per stream: source, target, bytes, close-reason, duration). Also serializes the pairing payload that goes into the QR | HIGH |
| tokio-test | 0.4.6 | Test helpers | dev-dependency: io builders for partial-read/error-injection tests of the frame/transport layers | HIGH |

### Development Tools

| Tool | Purpose | Notes |
|------|---------|-------|
| cargo-zigbuild | Static, cross-compiled single binary | 0.23.4. `cargo zigbuild --release --target x86_64-unknown-linux-musl` (and `aarch64-...-musl`) from any host — one zig install replaces Docker toolchains. musl static targets make systemd/launchd packaging trivial |
| cross-rs (alternative) | Containerized cross-compile | Only if zig-build hits a snag on some dependency; else skip |
| cargo-nextest | Test runner | Faster, clearer output for the integration suite; optional |
| tokio-console | Async debugging | Diagnose task leaks/deadlocks in the mux glue; dev-only feature |

### Release build profile (matches rathole's proven configuration)

```toml
[profile.release]
panic = "abort"
lto = true          # current cargo spelling of lto="fat"
codegen-units = 1
strip = true
```

Rathole 0.5.0 ships exactly this shape (plus `opt-level="z"` for a "minimal" profile) and lands ~500 KiB — a good target benchmark.

### Domain design notes (stack-shaping, prescriptive)

**Layering.** TCP socket → **Noise transport** (absent in M0 plaintext direct mode; arrives with M2) → **yamux connection** → control stream (stream 0: pairing/handshake meta, heartbeat, target mapping) + one data stream per local `accept`. The relay terminates at the noise layer: it splices bytes between two sockets and parses nothing (it can only see the pairing channel id it routes on — ciphertext otherwise). This layering means yamux frames inherit the noise transport's integrity automatically.

**Pairing cryptography — use `XXpsk0` for first contact, `KK` for reconnects.** Each side persists an X25519 static keypair. The QR carries `{relay endpoint, pair_id, psk}` where `pair_id` is a truncated hash of the psk (what the relay sees/routes on) and the 32-byte **psk never crosses the wire** — it only mixes into the handshake chain key. First handshake: `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` — both statics exchanged and mutually authenticated under the PSK-bound MACs, so the QR scanner proves possession of the one-time code and both peers learn each other's static keys. Reconnect (T6): `Noise_KK_25519_ChaChaPoly_BLAKE2s` with the now-mutually-known statics — 2 messages, mutual auth, fresh session keys per tunnel (this is precisely the "static keys + per-tunnel session keys" model, one-time-code pairing included, relay cryptographically blind).
Pattern analysis: **NN** — no authentication, a malicious relay trivially MITMs: unfit. **XK** — initiator anonymous; the remote would accept sessions injected by a compromised relay, violating the "relay compromise loses only metadata+ciphertext" baseline: unfit alone. **IK/KK** — require the initiator's static known *before* first contact, impossible at pairing time: unfit for first contact, KK is exactly right afterwards. **XXpsk0** is the only standard pattern satisfying every requirement, and snow implements it.

**Mux integration.** Drive the yamux `Connection` from one spawned task (`poll_` family), turn `poll_new_outbound`/`poll_next_inbound` into an `mpsc`-based stream registry. yamux's default `OnRead` window-update mode is the T4 backpressure mechanism; set conservative `Config` values (default 256 KiB receive window, default 256 max streams) and tune `max_buffer_size`. Enforce T3 (`TCP_NODELAY`) on **both** socket endpoints yourself — yamux is transport-agnostic and won't. FIN vs RST distinction surfaces as half-closed stream state vs `ConnectionError::Reset`, which maps cleanly onto the T1/T2 contract. Budget ~150 lines of glue.

**snow integration — drive it directly, not via snowstorm.** snowstorm (the async session wrapper rathole uses) is dormant since 2022 and pins snow `^0.9`, so it cannot compile against snow 0.10. The pump is small: length-prefix handshake messages, flip into `TransportState`, then a `read_message`/`write_message` loop over the framed socket (~100 lines total). Its replay-protection add-ons are not needed for a single paired tunnel, and a fresh handshake per reconnect supplies forward secrecy.

## Installation

```bash
cargo add tokio@1.54 --features rt-multi-thread,net,io-util,time,macros,sync,signal
cargo add yamux@0.14.1 snow@0.10.0 clap@4.6 --features derive
cargo add tracing@0.1 tracing-subscriber@0.3 --features tracing-subscriber/env-filter
cargo add fast_qr@0.14 tokio-util@0.7 --features tokio-util/codec
cargo add anyhow@1 thiserror@2 backoff@0.4 --features backoff/tokio
cargo add directories@6 data-encoding@2 byteorder@1
cargo add serde@1 --features derive   # M3: audit/config
cargo add serde_json@1                 # M3

# dev
cargo add --dev tokio-test@0.4 socket2@0.6

# tools
cargo install cargo-zigbuild cargo-nextest
```

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|-------------|-------------|-------------------------|
| tokio | async-std | async-std is in maintenance mode (its development pace collapsed years ago) and most mux/crypto/net helper crates are tokio-first. Never for this project |
| tokio | smol | Beautiful minimal runtime. Not recommended as the base: the whole ecosystem (tokio-util, tokio-test, console) leans tokio and the win is nil |
| yamux 0.14 | Hand-rolled framed mux (~400 LOC on tokio-util codec) | Only if the roadmap explicitly revisits D4. The design's minimal frame contract *is* yamux's semantics minus pings/go-away, and yamux's changelog shows ~7 years of hard-won fixes (waker races between split stream halves, poison-on-close, credit races, frame-size DoS) that a hand-roll would have to re-learn. If minimalism must win, budget the contract's own test matrix (T1/T2/T4) against the mux |
| yamux 0.14 (direct, own glue) | `tokio-yamux` 0.3.20 (Nervos/tentacle) | Actively released (2026-08) and genuinely tokio-native. Second choice because it is maintained as part of CKB's tentacle framework with that framework's Session/StreamHandle API surface; direct yamux keeps us closer to upstream and to the wire spec |
| yamux 0.14 (direct, own glue) | `libp2p-yamux` 0.48 | Never for this project — it drags in libp2p-core/swarm types, which is the opposite of an independent minimal tool |
| snow 0.10 (direct pump) | snowstorm 0.4 | Currently impossible-ish: snowstorm pins snow ^0.9 while snow is at 0.10. Re-evaluate only if snowstorm releases against snow 0.10 |
| snow (Noise) | rustls (TLS) | TLS-PSK in rustls is an exercise; Noise's plausible patterns (pre-messages, psk positions) map one-to-one onto QR pairing of statics + a one-time code, which TLS cannot express cleanly. Noise is what rathole/Tailscale-adjacent tools use for this niche |
| fast_qr | qrcodegen | qrcodegen (Nayuki) is correct and zero-dep but frozen since 2022; use only if fast_qr's pure-Rust generator ever becomes a concern |
| clap 4 | structopt / clap 3 | structopt is deprecated/clap 3 is two majors behind; no reason to regress |
| tracing | log + env_logger | tracing gives per-connection spans (stream_id in fields) for free; direct logging doesn't |

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| async-std as the base runtime | Maintenance mode; fragmented helper ecosystem | tokio 1.54 |
| `qrcode` + `image` for PNG QR | Pulls the entire image pipeline into a single binary for a feature a terminal/svg render already covers | fast_qr terminal/SVG output |
| snowstorm | Dormant since 2022; dependency-incompatible with snow 0.10 (pins ^0.9) | snow 0.10 + own ~100-line transport pump |
| yamux < 0.13.10 | Panic-on-oversized-frame DoS (GHSA-vxx9-2994-q338) and older window-update races | yamux 0.14.1 |
| libp2p-* in the dependency graph | Brings the entire swarm framework into an "independent minimal" tool | Direct `yamux` crate + own glue |
| noise-protocol / noise-rust crates | Tutorial/reference implementations, low maintenance, perf non-goals | snow 0.10 |
| TLS (rustls) for the tunnel | Cannot cleanly express one-time-code/QR pairing + persistent statics | Noise via snow (XXpsk0 → KK) |
| structopt | Deprecated | clap 4.6 derive |
| hand-rolled crypto or key exchange | Any bug is total compromise; Noise via snow already exists and fits | snow + persisted X25519 statics |
| log/env_logger | No structured spans for per-stream debugging | tracing + tracing-subscriber |
| chan/& global state for backpressure | T4 requires bounded per-stream buffering, not unbounded channels | yamux `OnRead` windows + bounded mpsc in the glue |

## Stack Patterns by Variant

**M0 — plaintext direct mode, single port:**
- Use `tokio::net::TcpListener` / `TcpStream::connect`, `tokio::io::copy_bidirectional`, `set_nodelay` on both ends.
- No mux yet (each tunnel carries one stream; the framing layer can still be dimensioned so M1 bolts on).

**M1 — multiplexed direct mode:**
- Add yamux: stream 0 = control, data streams per accept. Enforce per-stream window via yamux defaults; wire `RST` from dial failures so the local side gets an immediate, distinct failure (T2).

**M2 — relay + pairing + crypto:**
- Wrap both tunnel sockets in the noise pump (XXpsk0 first contact, KK reconnects on the same persisted statics).
- Pairing payload via fast_qr (base32 via data-encoding); `backoff` drives the reconnect loop while the listener never drops (T6).
- Relay binary shares no crypto code path: two-socket splice only.

**M3 — hardening & packaging:**
- serde_json JSONL audit log on the remote side; systemd unit (`Restart=on-failure`, `After=network-online.target`) and launchd plist (`KeepAlive`) templates; `cargo-zigbuild` musl binaries per-arch.

**If the operator needs a cross-interface bind:** force an explicit `--bind` option + stderr warning (never a silent default change) — the 127.0.0.1 default is a security property of the tool.

## Version Compatibility

| Package A | Compatible With | Notes |
|-----------|-----------------|-------|
| tokio 1.54.0 | tokio-util 0.7.20, tokio-test 0.4.6 | All current-line releases track tokio 1.x; MSRV 1.85 for tokio 1.54 |
| yamux 0.14.1 | any tokio 1.x | Runtime-agnostic; drive via poll_ API in one task. NOT compatible with libp2p-yamux's API surface (that wraps it for libp2p-core 0.44) |
| snow 0.10.0 | snowstorm ✗ | snowstorm pins snow ^0.9 — do not mix. snow 0.10 default resolver covers 25519 + ChaChaPoly + BLAKE2s with `default-features = true` |
| snow psk params | `Noise_XXpsk0...`, `+psk1+psk2` suffixes | psk0 position is valid for any pattern; snow validates positions when building handshake tokens (invalid positions → `Error::Pattern(InvalidPsk)`) — unit-test the param string before wiring in |
| clap 4.6.7 | clap_complete 4.x | same major line |
| cargo-zigbuild 0.23.4 | Zig toolchain on PATH | zig version must match what cargo-zigbuild targets (check its README at install time) |
| rathole 0.5.0 reference | — | Its Brace-to-clap-3/snowstorm choices are outdated; only its release-profile and tokio/backoff/tracing-subs stack are worth copying |

## Sources

- [crates.io API](https://crates.io/api/v1/crates/) — verified 2026-10-20: tokio 1.54.0 · tokio-util 0.7.20 · yamux 0.14.1 · tokio-yamux 0.3.20 · libp2p-yamux 0.48.0 · snow 0.10.0 · snowstorm 0.4.0 · clap 4.6.7 · tracing 0.1.44 · tracing-subscriber 0.3.23 · fast_qr 0.14.0 · qrcodegen 1.8.0 · anyhow 1.0.104 · thiserror 2.0.21 · serde 1.0.229 · serde_json 1.0.154 · tokio-test 0.4.6 · backoff 0.4.0 · socket2 0.6.5 · directories 6.0.0 · data-encoding 2.11.1 · cargo-zigbuild 0.23.4 — HIGH
- [yamux CHANGELOG, paritytech/yamux](https://github.com/paritytech/yamux/blob/master/CHANGELOG.md) — 0.14/0.13 history, FIN/RST/half-close semantics, GHSA-vxx9-2994-q338 fix in 0.13.10 — HIGH
- [snow README, mcginty/snow](https://github.com/mcginty/snow) — spec rev 34 coverage, resolver/crypto table, "no formal audit" caveat — HIGH
- [snow params source](https://github.com/mcginty/snow/blob/main/src/params/mod.rs) — psk0/psk1/psk2 modifier parsing confirmed in upstream tests — HIGH
- [rathole Cargo.toml](https://github.com/rapiz1/rathole/blob/main/Cargo.toml) — real-world stack corroboration (tokio full, tracing-subscriber/env-filter, backoff/tokio, snowstorm for noise, release profile lto+strip+abort) — HIGH
- [Noise Protocol spec rev 34](https://noiseprotocol.org/noise_rev34.html) — pattern semantics for the XXpsk0/KK analysis — HIGH
- [tokio docs](https://docs.rs/tokio/latest/tokio/) — `copy_bidirectional`, `io::duplex`, `TcpStream::set_nodelay`, shutdown semantics for half-close tests — HIGH

---

*Stack research for: pullpipe — transparent TCP port-forwarding in Rust*
*Researched: 2026-10-20*