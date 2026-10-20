<!-- GSD:project-start source:PROJECT.md -->

## Project

**pullpipe**

pullpipe 是一个独立极简的透明 TCP 端口转发器(单用户 CLI 工具,无 GUI):把远程任意一台无法对外暴露固定地址的机器上的 TCP server socket,透明地映射到当前机器的 `127.0.0.1:PORT`——本地程序访问该端口,与直接访问远端 socket 行为一致。

支持两种拓扑:直连模式(远端可拨达本地:同 LAN/本地有公网)与中继模式(两端皆 NAT:经哑中继,只搬运密文、零解密)。目标是**先自用**,无需多用户/会话管理。

**Core Value:** **T1–T6 透明性清单是"能转发起就行"与本工具之差的全部所在。** 最不可妥协的一点:TCP 语义完整保真——half-close 逐向传播(T1)、FIN/RST 语义区分(T2)、TCP_NODELAY(T3)、流级窗口流控(T4)、目标地址在远端解析(T5)、断线重连且本地监听常驻(T6)。T1/T3 是肤浅实现最常见的两个死亡点。

### Constraints

- **语言/栈**:Rust——与 rathole 同路线;异步生态成熟、静态单二进制、内存可控(利于 T4 流控上界)。TCP 先行 + 现成 mux 库(蓝图 D4)。
- **协议**:TCP L4 字节透明转发 only。UDP/QUIC/HTTP3、远端 unix socket endpoint 是扩展位,不改协议设计(蓝图 D3、§0.1)。
- **安全**:本地绑定硬默认 `127.0.0.1`,跨接口绑定需显式选项+警告;relay 哑原则(零解密,妥协损失=元数据+密文);remote-side 审计日志;特权端口(<1024)启动时明确报错。
- **形态**:单用户、少量端口映射;无 GUI、无 agent/终端会话管理。
- **质量定义**:蓝图 §4 T1–T6 六条透明性要求,各带验收方式。
- **分阶段**:Phase 0 脚手架 + 四个功能 phase(M0→M1→M2→M3),单 milestone v0.1.0 收口。

<!-- GSD:project-end -->

<!-- GSD:stack-start source:research/STACK.md -->

## Technology Stack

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

### Domain design notes (stack-shaping, prescriptive)

## Installation

# dev

# tools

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

- Use `tokio::net::TcpListener` / `TcpStream::connect`, `tokio::io::copy_bidirectional`, `set_nodelay` on both ends.
- No mux yet (each tunnel carries one stream; the framing layer can still be dimensioned so M1 bolts on).
- Add yamux: stream 0 = control, data streams per accept. Enforce per-stream window via yamux defaults; wire `RST` from dial failures so the local side gets an immediate, distinct failure (T2).
- Wrap both tunnel sockets in the noise pump (XXpsk0 first contact, KK reconnects on the same persisted statics).
- Pairing payload via fast_qr (base32 via data-encoding); `backoff` drives the reconnect loop while the listener never drops (T6).
- Relay binary shares no crypto code path: two-socket splice only.
- serde_json JSONL audit log on the remote side; systemd unit (`Restart=on-failure`, `After=network-online.target`) and launchd plist (`KeepAlive`) templates; `cargo-zigbuild` musl binaries per-arch.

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

<!-- GSD:stack-end -->

<!-- GSD:conventions-start source:CONVENTIONS.md -->

## Conventions

Conventions not yet established. Will populate as patterns emerge during development.
<!-- GSD:conventions-end -->

<!-- GSD:architecture-start source:ARCHITECTURE.md -->

## Architecture

Architecture not yet mapped. Follow existing patterns found in the codebase.
<!-- GSD:architecture-end -->

<!-- GSD:skills-start source:skills/ -->

## Project Skills

No project skills found. Add skills to any of: `.claude/skills/`, `.agents/skills/`, `.cursor/skills/`, `.github/skills/`, or `.codex/skills/` with a `SKILL.md` index file.
<!-- GSD:skills-end -->

<!-- GSD:workflow-start source:GSD defaults -->

## GSD Workflow Enforcement

Before using Edit, Write, or other file-changing tools, start work through a GSD command so planning artifacts and execution context stay in sync.

Use these entry points:
- `/gsd-fast` for a trivial task inline, with no subagents and no PLAN.md
- `/gsd-quick` for small fixes, doc updates, and ad-hoc tasks
- `/gsd-debug` for investigation and bug fixing
- `/gsd-execute-phase` for planned phase work

Do not make direct repo edits outside a GSD workflow unless the user explicitly asks to bypass it.
<!-- GSD:workflow-end -->

<!-- GSD:profile-start -->

## Developer Profile

> Profile not yet configured. Run `/gsd-profile-user` to generate your developer profile.
> This section is managed by `generate-claude-profile` -- do not edit manually.
<!-- GSD:profile-end -->
