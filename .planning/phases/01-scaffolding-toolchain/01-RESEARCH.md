# Phase 1: Scaffolding & Toolchain - Research

**Researched:** 2026-10-21
**Domain:** Rust CLI scaffolding — clap 4 CLI surface, security-policy startup validation, release/build matrix (musl-static / macOS native / Windows-MSVC-via-CI), tokio+tracing wiring, and a decision-producing yamux 0.14.1 + snow 0.10.0 spike.
**Confidence:** HIGH — every API surface claim verified against upstream tagged source (yamux v0.14.1, snow v0.10.0, tracing-subscriber 0.3.23), the crates.io API (versions, MSRV, publish dates, dependency manifests), and official docs/changelogs. No claim rests on training memory alone.

<user_constraints>## User Constraints (from CONTEXT.md)

### Phase Boundary (verbatim)
A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — one binary dispatching all three roles (`local` / `remote` / `relay`), loopback-default binding with explicit warning on non-loopback, fail-fast privileged-port rejection, rathole-style release profile — plus a decision-producing yamux/snow spike that pins D4 and the Noise pattern constants before M1/M2 commit to them. Also in scope this phase: the three-target release matrix (three OSes, three machines), the 3-OS CI baseline, and an N-capable mapping model (single-mapping execution).

Out of scope (in later phases): actual byte forwarding (Phase 2), mux streams/flow control (Phase 3), relay+pairing+crypto+reconnect (Phase 4), audit log / service units / regression net (Phase 5), QR codes and multi-mapping execution (OPS-11/OPS-12, v1.x).

### Locked Decisions
- **D-01:** Mapping may be expressed both as CLI flags and as a TOML config file; flags take priority and support the full capability set. TOML serves persisted multi-mapping (systemd // zero-arg restarts). — **Reversibility:** one-way — the v0.1.0 CLI contract users' scripts and systemd units will depend on; removing either surface later breaks published usage.
- **D-02:** A single mapping is written `--listen <ADDR> + --target <ADDR>`; repeating the flag pair expresses multiple mappings. Terminology matches the blueprint's listener/dial wording. — **Reversibility:** one-way — published CLI contract in v0.1.0; renaming later breaks user scripts and docs.
- **D-03:** N-capable from the start: in-memory structures, CLI parsing, and TOML parsing all model and validate N mappings; execution runs only the first single mapping. This pays off OPS-12's "design N-capable from Phase 1, ship single-mapping" with zero restructuring risk.
- **D-04:** TOML config defaults to `~/.config/pullpipe/config.toml` (XDG), overridable via the `PULLPIPE_CONFIG` environment variable. — **Reversibility:** costly — the config path convention outlives the first release; moving it later means migrating user configs and docs.
- **D-05:** Deployment topology is three machines, three OSes: **relay** on a cloud Linux x86_64 VPS; **daemon (remote agent)** on the corporate Mac (Apple Silicon); **client (local)** on a home Windows 11 x86_64 machine. The serial build matrix for Phase 1 is therefore `x86_64-unknown-linux-musl` (relay) + `aarch64-apple-darwin` (daemon, native Mach-O — musl is Linux-only) + `x86_64-pc-windows-msvc` (client, via GitHub Actions windows runner). musl-static applies to the Linux side only.
- **D-06:** Phase 1 lands the GitHub Actions 3-OS CI baseline (fmt + clippy + test on every commit on linux/macos/windows). Windows builds — and eventually release binaries — depend on CI windows runners since the dev machine is macOS.
- **D-07:** The decision-producing spike is a rerunnable example/spike crate committed to the repo, plus a standalone spike report document; PROJECT.md Key Decisions records only the final locked sentences (D4 pinned, Noise pattern constants fixed).
- **D-08:** `yamux`/`snow` dependencies live only in the spike example crate. The main binary stays dependency-minimal this phase; Phase 3/4 introduce the validated versions when they actually use them.
- **D-09:** All CLI copy — `--help`, error messages, SEC-01 warnings — is English (open-source convention, clap's generated help is already English). — **Reversibility:** costly.
- **D-10:** Runtime logging (tracing) is human-readable text: timestamps, color on TTY, plain when redirected. SEC-03's JSONL audit log (Phase 5) is a separate data channel and unaffected.
- **D-11:** `--help` ships with end-to-end usage examples per role (e.g. `pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432`) plus explicit statements of the SEC-01/SEC-02 default behaviors.

### Claude's Discretion
User deferred no decisions; all above were explicit choices. Left to planner/executor discretion (covered by research): workspace layout (single crate vs lib+bin), rust-toolchain pinning (1.85+), exact release-profile flags (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true` per research STACK.md), zig toolchain version, and the spike's verification detail (yamux half-close→FIN / reset→RST mapping under tokio with explicit `Configuration`; snow accepting `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` first-contact and `KK` reconnect).

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SEC-01 | 本地绑定硬默认 `127.0.0.1`;任何非 loopback 绑定需要显式选项并打印警告 | `ip().is_loopback()` policy fn + `--allow-non-loopback` flag + exact warning string; applies to both `--listen` and TOML; §SEC-01 |
| SEC-02 | 特权端口(<1024)在启动时明确报错,给出清晰提示 | `port < 1024` check inside `Config::validate()`, before any `TcpListener::bind`; shared by CLI + TOML; §SEC-02 |
| OPS-01 | 单二进制三角色 CLI(local / remote / relay 由参数切换),提供 --help 与参数校验 | clap 4.6.7 derive, Subcommand enum, per-role `--help` with usage examples (D-11); §CLI |
| OPS-03 | 静态 musl 单二进制构建(约 500 KiB 目标):panic=abort、lto、strip 的 release profile | `[profile.release]` block verified against rathole; cargo-zigbuild 0.23.4 + zig 0.17.0 hero path; CI 3-OS baseline + musl build job; §Release Profile & Build Matrix |
</phase_requirements>

## Summary

Phase 1 must deliver a `cargo build --release`-compilable skeleton that already behaves like the shipping tool at the CLI boundary: one binary, three role subcommands, an N-capable mapping model (flags + TOML), loopback-hard-default binding with opt-in warning, fail-fast privileged-port rejection, a rathole-style release profile, a 3-OS CI baseline, and a committed, rerunnable spike that pins yamux and the Noise pattern constants into PROJECT.md Key Decisions.

The research resolved every open mechanism the planner needs:

1. **CLI surface (clap 4.6.7 derive):** a `#[derive(Parser)]` struct with `#[command(subcommand)]` role enum; `Vec<SocketAddr>` fields use the derive-default `Append` behavior for repeated `--listen`; `--target` must be a **custom host:port string type** (`TargetAddr`), not `SocketAddr`, because T5 requires remote-side resolution and targets like `db.internal:5432` are not IP literals `[VERIFIED: clap 4.6.7 docs; ARCHITECTURE.md T5 pattern]`.
2. **Security policy is a pure validation layer before any socket exists:** one `validate()` fn (shared by CLI and TOML paths) applies loopback policy (SEC-01) and the `<1024` privileged-port reject (SEC-02), so both surfaces fail identically, before `TcpListener::bind` is ever called.
3. **The spike stays out of the main binary:** yamux/snow live in `[dev-dependencies]` and the spike is `examples/spike.rs` — `cargo build --release` never links them (D-08), while `cargo test` compiles+runs the spike on all 3 CI OSes.
4. **yamux 0.14.1 API traps** (version-specific — STACK.md's "Control" mention is stale for 0.14.1): no `Control`/`split`; one `Connection` is driven by one task looping `poll_next_inbound`; FIN = `poll_close`; RST = dropping a `Stream` without `poll_close`; the peer observes RST as reads hitting EOF **and the next write failing with `ErrorKind::WriteZero`** — the exact FIN≠RST assertion the spike must make.
5. **snow 0.10.0 is fully synchronous and CPU-only** — no `spawn_blocking` needed for the spike; default features include everything `25519`+`ChaChaPoly`+`BLAKE2s` needs; messages are capped at `MAXMSGLEN = 65535` so a `u16` big-endian length prefix is a complete frame header.
6. **Build matrix:** local machine (aarch64-apple-darwin) + zig 0.17.0 + cargo-zigbuild 0.23.4 (both missing today — install step required) for `x86_64-unknown-linux-musl`; GitHub Actions `macos-latest` is arm64 (matches the daemon target exactly) and `windows-latest` is x64 MSVC; plain `cargo build --release` builds the host target only.

**Primary recommendation:** one flat package named `pullpipe` (no workspace), modules `cli.rs` / `config.rs` / `policy.rs` / `local.rs` / `remote.rs` / `relay.rs` / `logging.rs`, spike as `examples/spike.rs` with dev-deps, everything validated by a shared `Config::validate()` before any bind, plus `.github/workflows/ci.yml` with a 3-OS fmt+clippy+test matrix and a dedicated ubuntu musl-static release-build job.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| CLI parsing / role dispatch | CLI layer (clap) | — | One binary, one parser; roles are subcommands, never separate binaries |
| Mapping model (N-capable, single-exec) | Config layer (`config.rs`) | CLI layer (flag input) | D-03: model+validate N in-memory; execution picks mapping #0 |
| Loopback policy + privileged-port rejection | Policy layer (`policy.rs`) | Config validation | Must run before any socket op and be shared by CLI + TOML paths |
| TOML file loading | Config layer | — | serde+toml, default path via `PULLPIPE_CONFIG`|
| Bind/shutdown skeleton | Runtime layer (tokio) | Per-role modules | Roles bind (local/relay) or dial later (remote); graceful SIGINT wiring is tokio's |
| Release profile / build matrix | Build layer (Cargo + cargo-zigbuild + GHA) | — | Profile in Cargo.toml; cross/link tooling per-target |
| yamux/snow spike | Spike layer (`examples/spike.rs`, dev-deps only) | PROJECT.md Key Decisions | Isolated from the shipped binary; produces D4 + Noise-constant pins |
| Logging (human text) | Logging layer (tracing-subscriber) | — | stderr, timestamps, TTY-color; stdout is reserved for future pairing output |

## Project Constraints (from CLAUDE.md)

- Rust, static single binary, tokio-first; TCP L4 byte-transparent forwarding only; UDP/QUIC/HTTP3, unix sockets are extension points only.
- Security: local bind hard-defaults `127.0.0.1`; non-loopback bind needs an explicit option + warning; relay stays dumb (zero decryption); privileged ports (`<1024`) error clearly at startup.
- Quality is defined by the T1–T6 transparency checklist — Phase 2+ owns T1–T6, but Phase 1's validation structure and spike must not foreclose them.
- One flat crate, one binary (ARCHITECTURE.md) — no workspace ceremony.
- GSD workflow: phase artifacts live under `.planning/`, atomic scoped commits — no direct repo edits outside the GSD flows.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| Rust (stable) | 1.85 (MSRV) | Language | tokio 1.54, clap 4.6.7, tokio-util 0.7.20 all declare `rust_version = 1.85` on crates.io `[VERIFIED: crates.io API 2026-10-21]`; local toolchain is 1.95.0 |
| clap | 4.6.7 | CLI parsing (derive) | Latest; features `derive` + `env`. `Vec<T>` fields default to `ArgAction::Append`, `num_args = 1` — repeated flags accumulate with zero extra config `[CITED: docs.rs/clap/4.6.7 derive reference]` |
| tokio | 1.54.0 | Async runtime + TCP | Latest (published 2026-10-19, MSRV 1.85 `[VERIFIED: crates.io API]`). Features for Phase 1: `rt-multi-thread`, `net`, `macros`, `signal`, `io-util` — `io-util` is added in Phase 1 (not deferred) because the same-phase yamux spike consumes `tokio::io::duplex`/`tokio::io::split`/AsyncRead/AsyncWrite (Pattern 6; CLAUDE.md's stack row lists it). `time`/`sync` may be skipped until Phase 2, but adding them now (per STACK.md) avoids churn |
| tracing | 0.1.44 | Structured logging facade | Latest. Spans per role/connection come free later |
| tracing-subscriber | 0.3.23 | Human-readable fmt output | Latest. `env-filter` feature for `RUST_LOG`; ANSI is **off by default** — must opt in per-TTY (see Logging pattern) |
| serde | 1.0.229 | TOML deserialization | Latest; `derive` feature. TOML lands in Phase 1 per D-01/D-03 |
| toml | 1.1.8 | TOML parsing | Latest on crates.io (1.x line; STACK.md did not pin this one — pin 1.1.8) |
| anyhow | 1.0.104 | Top-level/`main` error type | Latest. Binary layer only; contextual errors ("while loading config from …") |
| thiserror | 2.0.21 | Library error enums | Latest. `ConfigError::Usage` vs `ConfigError::Runtime` distinguishes exit code 2 vs 1 |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tokio-util | 0.7.20 | `compat` bridge for the spike | `tokio_util::compat::Compat` adapts a futures `AsyncRead/AsyncWrite` (yamux `Stream`) to tokio. Feature `compat`; spike-only this phase |
| yamux | 0.14.1 | Mux under test in the spike | **dev-dependency only** (D-08). Latest release (2026-09-21); runtime-agnostic (deps: futures/log/parking_lot/etc., no tokio) `[VERIFIED: crates.io API deps]` |
| snow | 0.10.0 | Noise under test in the spike | **dev-dependency only** (D-08). Latest release (2025-07-19, still current); default features = `default-resolver` (pure-Rust dalek: aes-gcm, chacha20poly1305, blake2, sha2, curve25519, getrandom) — covers 25519+ChaChaPoly+BLAKE2s with no ring/C compiler `[VERIFIED: snow v0.10.0 Cargo.toml]` |
| assert_cmd | 2.2.2 | CLI-level behavioral tests | dev-dep; pinned per Validation Architecture. Runs the real binary; exit codes + stderr predicates |
| predicates | 3.1.4 | stderr/stdout assertion combinators | dev-dep; pairs with assert_cmd |
| socket2 | 0.6.5 | (Reserve only) forcing RSTs in tests | **Not needed in Phase 1.** Phase 2's T2 test harness uses it (`SockRef::set_linger(Duration::ZERO)`). Note it here so Phase 2 doesn't re-research |
| directories | 6.0.0 | (Optional) Windows config dir | Only if the Windows `%APPDATA%` config path decision lands (Open Question OQ-2). Skip otherwise — on unix, hand-roll XDG resolution in ~6 LOC |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| clap 4 derive | structopt / clap 3 | Deprecated / two majors behind — no |
| `--target` as `SocketAddr` | `--target` as custom host:port string | SocketAddr rejects `db.internal:5432` and breaks T5 remote resolution in the data model — custom `TargetAddr` is required, not a preference `[VERIFIED: ARCHITECTURE.md Pattern 3]` |
| trycmd (snapshot tests) | assert_cmd + predicates | trycmd 1.2.1 is the snapshot-testing standard and clap's own example-test tool `[CITED: docs.rs/trycmd/1.2.1 — "clap (CLI parser) to test examples"]`, but Phase 1's requirement tests are behavioral (exit codes, stderr contains, real binds) — that is assert_cmd's documented niche (`"assert_cmd for test cases that are individual pets, rather than herd of cattle"` `[CITED: docs.rs/trycmd/1.2.1]`). **Pin assert_cmd now; revisit trycmd at Phase 5 for help-signature snapshots** |
| snowstorm 0.4.0 (async snow wrapper) | snow 0.10 direct pump | snowstorm pins `snow ^0.9` while snow is 0.10.0 — dependency-incompatible `[VERIFIED: crates.io API — snowstorm 0.4.0 dependency manifest lists "snow | ^0.9 | normal"]`; snowstorm also ~1.9k downloads/wk `[VERIFIED: gsd package-legitimacy seam]` |

**Installation (dev deps):**
```bash
cargo add clap@4.6.7 --features derive,env
cargo add tokio@1.54.0 --features rt-multi-thread,net,macros,signal,io-util
cargo add tracing@0.1.44 tracing-subscriber@0.3.23 --features tracing-subscriber/env-filter
cargo add serde@1.0.229 --features derive toml@1.1.8 thiserror@2.0.21 anyhow@1.0.104
cargo add --dev yamux@0.14.1 snow@0.10.0 futures@0.3.34 tokio-util@0.7.20 --features tokio-util/compat
cargo add --dev assert_cmd@2.2.2 predicates@3.1.4
# cross-build tooling (missing on this machine — install step):
brew install zig cargo-zigbuild        # zig 0.17.0 is the version cargo-zigbuild 0.23.4 pairs with [VERIFIED: Homebrew formula]
rustup target add x86_64-unknown-linux-musl
```

**Version verification:** all versions above confirmed against cargo search `--registry crates-io` on 2026-10-21 (the machine's default `ustc` replacement registry is a mirror; crates.io was queried directly). Publish dates: clap 4.6.7 → 2026-09-14 · tokio 1.54.0 → 2026-10-19 · tracing-subscriber 0.3.23 → 2026-03-13 · yamux 0.14.1 → 2026-09-21 · snow 0.10.0 → 2025-07-19 (still latest) · tokio-util 0.7.20 → 2026-10-09 · futures 0.3.34 → 2026-08-11 (rust-version 1.71, direct dev-dep for the spike's `futures::future::poll_fn`) `[VERIFIED: crates.io API]`.

## Package Legitimacy Audit
Executed via `gsd-tools query package-legitimacy check --ecosystem crates` (2026-10-21). No SLOP, no SUS.

| Package | Registry | Age | Downloads/wk | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| clap | crates | ~11y | 20.1M | github.com/clap-rs/clap | OK | Approved |
| tokio | crates | ~10y | 20.6M | github.com/tokio-rs/tokio | OK | Approved |
| tracing | crates | ~9y | 17.8M | github.com/tokio-rs/tracing | OK | Approved |
| tracing-subscriber | crates | ~7y | 12.9M | github.com/tokio-rs/tracing | OK | Approved |
| serde | crates | ~10y | 28.8M | github.com/serde-rs/serde | OK | Approved |
| toml | crates | ~8y | 20.7M | github.com/toml-rs/toml | OK | Approved |
| thiserror | crates | ~6y | 34.3M | github.com/dtolnay/thiserror | OK | Approved |
| anyhow | crates | ~8y | 19.4M | github.com/dtolnay/anyhow | OK | Approved |
| yamux | crates | ~7y | 348k | github.com/paritytech/yamux | OK | Approved (dev-dep) |
| snow | crates | ~8y | 359k | github.com/mcginty/snow | OK | Approved (dev-dep) |
| tokio-util | crates | ~5y | — | github.com/tokio-rs/tokio | OK | Approved (dev-dep) |
| futures | crates | ~10y | ~15M | github.com/rust-lang/futures-rs | OK | Approved (dev-dep — spike poll_fn only) |
| assert_cmd | crates | ~8y | 1.5M | github.com/assert-rs/assert_cmd | OK | Approved (dev-dep) |
| predicates | crates | ~8y | 3.4M | github.com/assert-rs/predicates-rs | OK | Approved (dev-dep) |
| socket2 | crates | ~8y | 26M | github.com/rust-lang/socket2 | OK | Reserve for Phase 2 only |
| cargo-zigbuild | crates | ~4y | 134k | github.com/rust-cross/cargo-zigbuild | OK | Tool, not a dep |
| snowstorm | crates | ~4y | 1.9k | github.com/black-binary/snowstorm | OK | **NOT proposed** — incompat confirmed; audit row kept for the record |

**Packages removed due to SLOP verdict:** none.
**Packages flagged as suspicious:** none — no `checkpoint:human-verify` tasks required.
**Planner-revision addition (audit-chain note):** the futures row above was added when the checker flagged 01-04's spike hardcoding `futures::future::poll_fn` with no manifest provider; it was verified directly against the crates.io API the same way as the other rows (max-stable 0.3.34, published 2026-08-11, rust-version 1.71 ≤ MSRV 1.85, ~195M downloads/90d, repository rust-lang/futures-rs; satisfies yamux 0.14.1's declared `^0.3` requirement). Verdict = OK/Approved.

## Architecture Patterns

### System Architecture (startup flow)

```
 argv ──► clap::Parser::parse()                    [OPS-01]
             │  Cli { role: Local|Remote|Relay }
             ▼
 resolve mappings (CLI flags  →  else TOML)        [D-01, D-03, D-04]
             │  precedence: any --listen/--target present ⇒ flags-only; TOML ignored
             ▼
 Config::validate()  ── parses, checks, refuses ──► exit 2 + "error: …"   [SEC-01, SEC-02]
             │  (pure fn — no sockets yet; shared by flag + TOML paths)
             ▼
 tracing subscriber init (stderr, RUST_LOG)        [D-10]
             ▼
 role dispatch (tokio multi-thread runtime)
   local ──► bind listener (policy-cleared) ──► hold + log banner
   remote ─► validate --connect ──► hold + log banner   (dialing is Phase 2)
   relay  ─► bind listener (policy-cleared) ──► hold + log banner
             │
             ▼
 await Ctrl-C (tokio::signal::ctrl_c) → graceful shutdown → exit 0  (Phase 2 hangs the pump here)
```

### Recommended Project Structure
No workspace — one flat package (ARCHITECTURE.md). The spike rides as an example with dev-deps so the release binary never links yamux/snow (D-08).

```
Cargo.toml                      # package pullpipe; rust-version=1.85; [profile.release]
rust-toolchain.toml             # channel "1.85" + rustfmt + clippy components
.gitignore                      # /target, spike dumps
.github/workflows/ci.yml        # 3-OS fmt+clippy+test + ubuntu musl release job
src/
├── main.rs                     # parse → init tracing → dispatch; maps errors to exit codes
├── cli.rs                      # clap derive: Cli/Role/LocalArgs/RemoteArgs/RelayArgs; after_help examples (D-11)
├── config.rs                   # Mapping {listen: SocketAddr, target: TargetAddr}, MappingSet, TOML load, precedence
├── policy.rs                   # SEC-01 loopback + SEC-02 privileged-port: validate_listen(), exact copy strings
├── logging.rs                  # tracing-subscriber init (stderr, RUST_LOG, TTY ansi)
├── local.rs / remote.rs / relay.rs   # role skeletons: args validate → bind/hold (Phase 2 fills in)
└── lib.rs                      # (optional) exposes config/policy for unit tests; keeps bin thin
examples/
└── spike.rs                    # yamux + snow decision spike (dev-deps); #[test] fns run under cargo test
.planning/research/SPIKE-yamux-snow.md   # standalone spike report (D-07)
tests/
├── cli_surface.rs              # assert_cmd: --help x4, exit codes, pair validation (OPS-01)
└── security_policy.rs          # assert_cmd: SEC-01 refusal/warning, SEC-02 privileged reject
```

Role modules `local.rs`/`remote.rs`/`relay.rs` are peers that never import each other (relay dumbness enforced by construction, per ARCHITECTURE.md).

### Pattern 1: clap 4.6.7 derive — 3 subcommands with repeated flag pairs
**What:** one `Parser`, a subcommand enum, per-role `Args`; repeated `--listen/--target` accumulate into `Vec`s; pair-arity enforced after parsing; `--help` carries usage examples via `after_help` (see Code Example 1).
**When to use:** this entire phase; Phase 2+ extends the same structs.
**Key facts (all `[CITED: docs.rs/clap/4.6.7]`):**
- `#[command(subcommand)] role: Role`; enum variants carry `Args` structs.
- `Vec<T>` fields default to `ArgAction::Append` + `num_args = 1` in derive, so `--listen A --listen B` just works.
- Global-vs-subcommand flags: keep every flag on its own role's `Args` — do **not** sprinkle `global = true` (pitfall below).
- `SocketAddr` parses via `FromStr` automatically (value_parser type inference). `--target` needs the custom `TargetAddr` parser.
- `env` feature: `#[arg(long, env = "PULLPIPE_CONFIG")]` reads the env var exactly like a flag (error on missing file only when the var is set).

### Pattern 2: config precedence — flags > TOML, `PULLPIPE_CONFIG` > default
**What:** a deterministic resolution ordered by the locked D-01/D-04:
1. Any mapping flag present (`--listen` or `--target` on the `local` role) → mappings come from flags **only**; the TOML file is not read at all. If exactly one of the two vectors is non-empty → usage error (exit 2), message names the dangling flag.
2. Else, resolve config path: `PULLPIPE_CONFIG` env → else `$XDG_CONFIG_HOME/pullpipe/config.toml` → else `~/.config/pullpipe/config.toml` (unix); Windows: `%APPDATA%\pullpipe\config.toml` (OQ-2). Explicit path (env set) missing → hard error; default path missing → usage error suggesting `--listen/--target` or `pullpipe local --help`.
3. `relay`/`remote` roles take CLI args only this phase (their config surfaces arrive with Phase 2+ semantics).
**Never merge flag mappings with TOML mappings** — "flags take priority" is a replace, not a zip-merge, which keeps single-map execution semantics unambiguous.

### Pattern 3: SEC-01/SEC-02 as a pure validation layer (`policy.rs`)
**What:** `Config::validate()` (no I/O) runs before any socket is constructed; it walks every mapping's `listen` address:
- port 0 → usage error ("port 0 is not a valid listen port");
- `port < 1024` → privileged-port error (SEC-02);
- `!addr.ip().is_loopback()` and `!allow_non_loopback` → refusal (SEC-01); with the flag → warning to stderr (SEC-01).
`IpAddr::is_loopback()` covers `127.0.0.0/8` and `::1` — including `127.0.0.2`, which is correctly allowed `[VERIFIED: std docs]`. `0.0.0.0`/`::` are unspecified, hence non-loopback → refused without the opt-in.
**Exact copy (English, D-09) — planner should lock these strings into tasks verbatim:**
```
error: refusing to bind 0.0.0.0:5432: non-loopback listen addresses require --allow-non-loopback
       (pullpipe defaults to loopback-only binding — SEC-01)
warning: binding to non-loopback address 0.0.0.0:5432 — connections from other hosts will be
         accepted. Ensure only trusted networks can reach this port.
error: listen address 127.0.0.1:80 uses privileged port 80 (<1024). Choose a port in
       1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).
```
The opt-in flag is **`--allow-non-loopback`** (bool, default false, on `local` and `relay` — the two roles that bind). Rationale: self-documenting, matches the error text, and leaves `--bind`/`--host` free for future surfaces. All checks apply identically to the TOML path — a privileged/non-loopback TOML mapping fails the same way at startup.

### Pattern 4: tokio runtime + graceful shutdown skeleton
**What:** `#[tokio::main]` (multi-thread); each role's `run()` does its bind, logs a role banner with addresses, then awaits Ctrl-C via `tokio::signal::ctrl_c()` in a `tokio::select!` loop. Phase 2 inserts the accept/pump arm into the same `select!`; the shutdown arm is final now `[CITED: docs.rs/tokio — signal::ctrl_c]`.
**When to use:** local/relay roles now; remote role has no listener yet (its `select!` waits on ctrl_c only).

### Pattern 5: release profile + 3-OS build matrix
**Profile** (Cargo.toml — exactly matches rathole's proven config, per STACK.md):
```toml
[profile.release]
panic = "abort"
lto = true
codegen-units = 1
strip = true
```
- `lto`, `codegen-units=1`, `strip` are **profile-scoped and release-only** — `cargo test` (dev profile) is unaffected: unwinding works in tests, dev builds stay incremental. Do NOT put them under `[profile.dev]` or use `[profile.test] panic = "abort"` — aborting on panic breaks the test harness `[CITED: Cargo book profiles]`.
- `cargo build --release` produces the **host** target: Mach-O arm64 on the dev Mac. The `(musl static target configured)` half of criterion 1 means: the target is installed and a cross-build command is documented and exercised (locally via zigbuild, and in CI on ubuntu).
- Cross-compile hero path (dev machine, macOS → `x86_64-unknown-linux-musl`): `cargo zigbuild --release --target x86_64-unknown-linux-musl`. cargo-zigbuild 0.23.4 pairs with **zig 0.17.0** `[VERIFIED: Homebrew formula cargo-zigbuild dependencies]`; both missing today → installer task. No `.cargo/config.toml` needed: zigbuild injects the linker itself (conventionally `-C linker=zig cc -target x86_64-linux-musl`-equivalent). Do not set a global `build.target` (it would break the "native build is the default" expectation per-OS).
- `x86_64-pc-windows-msvc`: **no local cross-build ever** — the dev machine is macOS and MSVC needs the MS linker/toolchain. `rustup target add x86_64-pc-windows-msvc` still works on macOS and enables `cargo check --target x86_64-pc-windows-msvc` for a cheap local compile-check; the real build/run happens on the CI windows runner (D-06).
- CI (see Code Example 4): matrix `ubuntu-latest / macos-latest / windows-latest` × (fmt --check, clippy -D warnings, test), plus a `musl-static` job on ubuntu (`rustup target add x86_64-unknown-linux-musl && sudo apt-get install -y musl-tools && cargo build --release --target x86_64-unknown-linux-musl`) for OPS-03 evidence. Runner facts `[VERIFIED: GitHub changelog 2026-05-14]: `macos-latest` is arm64 (macOS 26 after the 2026-06-15→07-15 migration; macOS 14 retired 2026-10-01) — exactly the daemon's `aarch64-apple-darwin`; `windows-latest` = Windows 2025 x64 with Visual Studio 2026 toolchain.
- Static-binary verification: `file target/x86_64-unknown-linux-musl/release/pullpipe` → "statically linked". Size: TBD at Phase 1 (clap+tokio skeleton ≈ 1–2 MB stripped is expected); the ~500 KiB target is a Phase 5 optimization checkpoint, not a Phase 1 gate — do not chase size yet beyond "small static binary".

### Pattern 6: yamux 0.14.1 mux glue with tokio (spike core)
**What:** `examples/spike.rs` proves, under an actual tokio runtime task, that yamux 0.14.1 implements the T1/T2 contract that Phase 3 will rely on — half-close → FIN (peer keeps responding), explicit reset → RST (peer's next write fails distinctly).

**Exact API surface, verified against tag v0.14.1 `[VERIFIED: paritytech/yamux v0.14.1 source, lines cited]`:**
- `Connection::new(socket, cfg, mode) -> Connection<T>` where `T: AsyncRead + AsyncWrite + Unpin` (futures 0.3 traits) `[src/connection.rs:90]`. **There is no `Control` type or `split()` in 0.14.1** — STACK.md's "Control" phrasing is stale 0.13-era; one task owns the `Connection` and drives it.
- Driving: `Connection::poll_next_inbound(cx) -> Poll<Option<Result<Stream>>>` must be called repeatedly until `Ok(None)` (EOF/closed); it both pumps the socket AND yields remote-opened streams `[src/connection.rs:99,152, docs on struct]`. Glue: `futures::future::poll_fn(|cx| conn.poll_next_inbound(cx)).await` in a loop.
- Outbound streams: `Connection::poll_new_outbound(cx) -> Poll<Result<Stream>>` `[src/connection.rs:99]`.
- `Config` fields `[src/lib.rs:79-95, 126-163]`: `max_connection_receive_window: Option<usize>` (default `Some(1 GiB)`), `max_num_streams: usize` (default **512**), `read_after_close: bool` (default true), `split_send_size: usize` (default 16 KiB). Setters are `&mut self -> &mut Self` (`set_max_num_streams(...)`, etc.). Streams start at 256 KiB credit and auto-tune (0.13+ mechanism). **The 0.13 field names (`receive_window`, `max_buffer_size`, `window_update_mode`) do not exist in 0.14.1 — the "explicit Configuration" for the spike is: `Config::default(); cfg.set_max_num_streams(16); cfg.set_max_connection_receive_window(Some(8 * 1024 * 1024));`**
- **Half-close → FIN:** `Stream::poll_close` sends `StreamCommand::CloseStream` — the FIN frame `[src/connection/stream.rs:421-447]`. On the tokio side, `compat.write().shutdown().await` maps down to it.
- **Reset → RST:** dropping a `Stream` WITHOUT `poll_close` emits a Data frame with the RST flag (`on_drop_stream`: "The stream was dropped without calling `poll_close`. We reset the stream to inform the remote of the closure." `[src/connection.rs:516-537]`). Inbound RST closes peer state and wakes reader/writer `[src/connection.rs:600-605]`.
- **Peer-observable difference (this is the spike's assertion):** after a peer FIN, reads drain remaining data then return EOF `Ok(0)` while **writes keep working** (`can_write()` only excludes `SendClosed | Closed` `[src/connection/stream.rs:66-73]`) — T1 survives; after a peer RST, reads EOF (**the code comment literally says `// stream has been reset` at the `Ok(0)` return** `[src/connection/stream.rs:354-355]`) and the **next write fails with `io::ErrorKind::WriteZero`** ("connection is closed") `[src/connection/stream.rs:205-208, 380-395]` — T2 stays distinct.
- `ConnectionError` variants in 0.14.1: `Io, Decode, NoMoreStreamIds, Closed, TooManyStreams, InvalidWindowUpdate` — note **no `Reset` variant**; reset surfaces as the read-EOF + WriteZero write-failure combo above `[src/error.rs:16-57]`.
- Transport neutrality: yamux 0.14.1 depends on futures/log/parking_lot/etc. and **nothing tokio-specific** `[VERIFIED: crates.io API deps]` → tokio integration = wrap the socket in `tokio_util::compat::Compat` (in-memory `tokio::io::duplex(N)` pairs make a perfect two-endpoint spike wire: `DuplexStream` is `Unpin`).

### Pattern 7: snow 0.10.0 Noise handshake (spike core)
**What:** proves snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact, both statics learned under PSK-bound MACs) and `Noise_KK_25519_ChaChaPoly_BLAKE2s` (2-message reconnect on persisted statics), end-to-end to `TransportState`.

**Exact API surface, verified against tag v0.10.0 `[VERIFIED: mcginty/snow v0.10.0 source, lines cited]`:**
- `Builder::new(params: NoiseParams)` uses the default resolver `[src/builder.rs:80-84]`; default features = default-resolver + crypto set (chacha20poly1305, blake2, curve25519, getrandom — no ring, no C compiler) `[Cargo.toml [features]]`.
- Param strings: dh `"25519"` `[src/params/mod.rs:58]`, cipher `"ChaChaPoly"` `:87`, hash `"BLAKE2s"` `:118`; `XXpsk0` parsing is covered by snow's own test `test_single_psk_mod` (`"Noise_XXpsk0_25519_AESGCM_SHA256"`), which also proves psk0 becomes `Token::Psk` at message-token position 0 `[src/params/mod.rs:302-345]`. So `"Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s"` is the exact valid string.
- `Builder::psk(location: u8, key: &[u8; 32]) -> Result<Self>` — PSK slot index (psk0 ⇒ `0`), rejects ≥ `MAX_PSKS` (3) `[src/builder.rs:109-118]`.
- `local_private_key(&[u8])`, `remote_public_key(&[u8])`, `prologue(&[u8])` (domain separation — use a constant prologue like `b"pullpipe-v1"` in the spike) `[src/builder.rs:127-173]`; `generate_keypair(&self) -> Result<Keypair>` (32-byte X25519, does not consume the builder) `:177`.
- `build_initiator()/build_responder() -> Result<HandshakeState>`. Pattern requirements `[src/params/patterns.rs:136-158]`: **XXpsk0** — both sides need a local static, neither needs a pre-known remote key; **KK** — `need_known_remote_pubkey` is TRUE for both initiator and responder (both statics pre-shared), plus both need local statics. Snow enforces this with `Error::Prereq(...)` at build time.
- `HandshakeState::write_message(payload, &mut msg_buf) -> Result<usize>` / `read_message(msg, &mut payload) -> Result<usize>` (returns bytes consumed/written — always size the buffers by the returned `usize`, not their capacity) `[src/handshakestate.rs:209,336]`; `get_remote_static() -> Option<&[u8]>` (XXpsk0 → capture the peer static to persist) `:476`; `is_handshake_finished()` `:496`; `into_transport_mode() -> Result<TransportState>` `:522`.
- `TransportState::write_message/read_message` — same call shape `[src/transportstate.rs:57,80]`; adds `TAGLEN = 16` bytes overhead `[src/constants.rs:3]`.
- **Sync/tokio answer:** snow does no I/O and no blocking work of consequence (ChaCha20-Poly1305/X25519 are microseconds) — **no `spawn_blocking` needed**; call handshake/transport methods directly inside the async spike task with small stack buffers. `MAXMSGLEN = 65535` caps every snow message `[src/constants.rs:7]`, so a `u16` big-endian length prefix is a complete, valid frame header for the spike pump (and this framing is the seed of Phase 4's length-delimited transport).
- `snowstorm` compatibility fact (confirmed, cheap): its 0.4.0 manifest pins `snow = "^0.9"` `[VERIFIED: crates.io API dependency manifest]` → cannot compile against snow 0.10.0; direct-snow remains the only path (already STACK.md's conclusion, re-verified here).

### Anti-Patterns to Avoid
- **`--target` typed as `SocketAddr`:** silently impossible for `db.internal:5432` and subnet hostnames; models remote resolution on the wrong machine (T5). Use the `TargetAddr` string pair from day one.
- **Policy checks inside the bind code paths:** puts SEC-01/SEC-02 at risk of drift between flag and TOML paths. One `validate()` before any socket.
- **`global = true` flags on the top-level parser:** when subcommands exist, a global flag on `Cli` is accepted in odd positions and its value is captured before subcommand parsing — repeated `--listen` pairs become easy to misfire. Define flags on each role's `Args`.
- **`panic = "abort"` leaking into test/dev profiles:** breaks `cargo test --release` and panic tests. Release profile only.
- **`lto + codegen-units=1` in dev:** every incremental build crawls. Profile-scoped release only (which `[profile.release]` already is).
- **Windows-only paths/CRLF in tests:** anything path-touching gates on `cfg!(windows)` or uses `env!`; see Pitfall 6.
- **Driving yamux with tokio's `AsyncReadExt` on the `Connection`:** yamux's async read/write impls need the `poll_` family called from inside the waker graph — drive `poll_next_inbound` via `futures::future::poll_fn`, never `conn.read()` loops.
- **Snow buffer overflows:** always slice output by the returned length; buffers at least `MAXMSGLEN` (or the negotiated pocket size) — `write_message` returns `Err` when the message buffer is too small, which is the classic handshake dead-end.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Argument parsing & help | manual argv scanner | clap 4.6.7 derive | help text, exit codes, env-var binding, error formatting; locked by OPS-01 |
| Noise crypto | any custom key agreement | snow 0.10.0 (spike) | Noise spec rev 34 patterns; psk positions implemented+tested upstream |
| Stream multiplexing | homemade framed mux | yamux 0.14.1 (spike) | FIN/RST/window frames + ~7 years of waker/credit fixes (STACK.md) |
| Logging | println/eprintln ad hoc | tracing + tracing-subscriber | spans for per-connection fields arrive free at Phase 2; `RUST_LOG` for zero |
| Error types | stringly errors | thiserror (ConfigError) + anyhow (main) | exit-code split (usage=2 vs runtime=1) needs a typed error head |
| TOML parsing | manual line scans | serde + toml | schema safety, `deny_unknown_fields`, error spans |
| Mux/tokio bridge | custom AsyncRead impls | tokio-util `compat` | battle-tested futures↔tokio adaptation |
| CLI behavioral testing | shell scripts | assert_cmd + predicates | in-tree `cargo test`, cross-platform (the whole 3-OS matrix runs it) |

**Key insight:** everything the binary does in Phase 1 is the solved layer — the only "custom" code is the policy validation (~40 lines) and the TOML schema (~30 lines); the genuinely hard parts (mux semantics, noise handshake) are being *validated*, not built, by the spike.

## Runtime State Inventory
Omitted — greenfield phase; the repo contains only `LICENSE`, `.claude/`, `.planning/`, and git history. No stored data, services, OS registrations, or build artifacts to inventory. (Verified: `ls` of repo root + `git status` clean at research start.)

## Common Pitfalls

### Pitfall 1: clap derive — Vec fields & flag placement
**What goes wrong:** `--listen A B` silently binds `B` as a positional (or errors confusingly); flags declared on `Cli` aren't accepted after the subcommand unless global.
**Why it happens:** derive defaults for `Vec<T>` are `Append` + `num_args=1`; global flags capture before role parsing.
**How to avoid:** stop relying on defaults where the contract matters — write `#[arg(long, value_name = "ADDR", action = clap::ArgAction::Append, num_args = 1)]` explicitly; keep every mapping flag on the role `Args`; reject arity mismatches in post-parse validation with a message that names both flags.
**Warning signs:** confusing "unexpected argument" errors on valid-looking invocations.

### Pitfall 2: per-accept sockets & TCP_NODELAY (Phase 2 trap to reserve for now)
**What goes wrong:** NODELAY set on a listening socket is NOT inherited by accepted sockets on any major OS; adding it to per-dial sockets as well gets forgotten.
**Why it happens:** it's a per-socket option with no inheritance.
**How to avoid:** Phase 2 must centralize in one helper (`pump.rs`) applied to every accepted and every dialed socket, both roles. **Phase 1 action: no sockets except the two binds — leave a comment-level shape (`set_nodelay(sock: &TcpStream)`) rather than a dead function.** (Also: macOS doesn't even support NODELAY toggling before connect — set it post-dial.)

### Pitfall 3: panic=abort and tests
**What goes wrong:** someone moves `panic = "abort"` under `[profile.dev]` or adds `[profile.test]`, then `cargo test` aborts on the first failing assert and every panic-counting test dies.
**Why it happens:** the test harness needs unwinding to catch panics.
**How to avoid:** profile-scoped `[profile.release]` only; verify with a trivial test that panics-and-catches in dev profile.

### Pitfall 4: musl builds & DNS (flag only — Phase 2+ relevance)
**What goes wrong:** assuming musl static binaries get DNS like glibc (NSS plugins don't exist statically); or a future dep forces a C toolchain on the macOS host mid-cross-build.
**Why it happens:** musl's resolver does plain `/etc/resolv.conf` lookups — fine for this project's shape (remote resolves every dial; relay resolves nothing), but it's a known difference vs glibc machines.
**How to avoid:** Phase 1: no action beyond this note; Phase 2+: keep all DNS at the dialing machine (T5 anyway), and re-verify zigbuild once `ring`-adjacent crypto lands (Phase 4's snow default-resolver is pure-Rust precisely so this stays simple).

### Pitfall 5: zig/cargo-zigbuild version pairing
**What goes wrong:** `cargo zigbuild` on a too-new zig hits linker flag drift ("unsupported zig version").
**Why it happens:** zigbuild is a thin cargo wrapper over zig's C compiler role; zig shifts flags between minors.
**How to avoid:** install the paired set — cargo-zigbuild 0.23.4 with zig 0.17.0 `[VERIFIED: Homebrew formula]` (`brew install zig cargo-zigbuild` installs matching bottles). Pin both in the tool docs; do not `brew upgrade zig` into a newer minor without checking zigbuild's README.

### Pitfall 6: Windows CI runner caveats
**What goes wrong:** `cargo fmt --check` goes red on Windows while green locally; file-path case mismatches compile locally but fail on the runner's case-insensitive FS; shell snippets from local docs don't run under `pwsh`.
**Why it happens:** CRLF checkout + rustfmt default newline behavior; case-insensitive NTFS; PowerShell defaults.
**How to avoid:** commit `rustfmt.toml` with `newline_style = "Unix"` (a **stable** rustfmt option `[CITED: rust-lang.github.io/rustfmt — stable options list; corroborated by rust-template]`) and a `.gitattributes` (`* text=auto`); keep module/file names case-exact; write CI as self-contained `run:` steps (no local shell assumptions); use `windows-latest` (x64 MSVC) only — no local cross-build attempts.

### Pitfall 7: "config file" trust & TOML foot-guns
**What goes wrong:** a crafted/hostile local config (same-user attack surface) causes surprising validation errors with useless messages, or `deny_unknown_fields` absent lets typos silently pass.
**Why it happens:** TOML is user-controlled input; typos like `listne =` are invisible without schema strictness.
**How to avoid:** `#[serde(deny_unknown_fields)]`, typed `SocketAddr`/`TargetAddr` serde via `serde_with`-free manual `Deserialize` or plain `String` + shared parse fns (parse-to-typed inside `Config::validate`, mirroring the CLI path — same parser, same errors). Report TOML parse errors with file path + line (toml crate's `Spanned` / error Display already carries line numbers).

## Code Examples
*(Verified patterns; exact compile-state belongs to the implementation tasks — API signatures cited above are source-verified.)*

### Code Example 1 — clap surface (`src/cli.rs`)
```rust
#[derive(clap::Parser)]
#[command(name = "pullpipe", version, about = "...",
          after_help = "EXAMPLES:\n  pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432\n\nSECURITY DEFAULTS:\n  - Binds default to loopback-only; use --allow-non-loopback to expose to other hosts.\n  - Ports below 1024 are rejected at startup.")]
pub struct Cli { #[command(subcommand)] pub role: Role }

#[derive(clap::Subcommand)]
pub enum Role { Local(LocalArgs), Remote(RemoteArgs), Relay(RelayArgs) }

/// Maps a remote TCP service onto a local 127.0.0.1 port. (this doc line becomes --help text)
#[derive(clap::Args)]
pub struct LocalArgs {
    #[arg(long, value_name = "ADDR", action = clap::ArgAction::Append, num_args = 1,
          help = "Local address to bind (default policy: loopback only)")]
    pub listen: Vec<SocketAddr>,
    #[arg(long, value_name = "HOST:PORT", action = clap::ArgAction::Append, num_args = 1,
          value_parser = TargetAddr::parse_str,
          help = "Target to dial on the remote machine; may be a hostname (resolved remotely)")]
    pub target: Vec<TargetAddr>,
    #[arg(long, help = "Permit non-loopback listen addresses (prints a warning)")]
    pub allow_non_loopback: bool,          // SEC-01 explicit opt-in
    #[arg(long, env = "PULLPIPE_CONFIG", value_name = "PATH",
          help = "TOML config file (default ~/.config/pullpipe/config.toml)")]
    pub config: Option<PathBuf>,           // D-04 (requires clap `env` feature)
}
// RemoteArgs: #[arg(long)] connect: SocketAddr  (tunnel dial target; Phase 2 wires it)
// RelayArgs:  #[arg(long)] listen: SocketAddr   (default 0.0.0.0 + --allow-non-loopback?) — see below
```
Relay's listen: the relay *should* be reachable — but SEC-01 is a product-wide baseline, so the relay also requires `--allow-non-loopback` for a public bind (consistent, predictable, tested the same way). Recommendation stands: uniform policy, no role-specific carve-outs in v0.1.0.

### Code Example 2 — `TargetAddr` (host kept as string for T5)
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetAddr { pub host: String, pub port: u16 }
impl TargetAddr {
    pub fn parse_str(s: &str) -> Result<Self, String> {
        // try SocketAddr first (handles [v6]:port), else split at LAST ':' → host, port
        if let Ok(sa) = s.parse::<SocketAddr>() { Ok(Self { host: sa.ip().to_string(), port: sa.port() }) }
        else {
            let (h, p) = s.rsplit_once(':').ok_or_else(|| format!("expected HOST:PORT, got {s:?}"))?;
            let host = h.trim_matches(['[', ']']);
            let port: u16 = p.parse().map_err(|_| format!("invalid port {p:?}"))?;
            if port == 0 { return Err("port must be 1..=65535".into()) }
            Ok(Self { host: host.to_string(), port })
        }
    }
}
```

### Code Example 3 — startup pipeline (`src/main.rs` + `src/logging.rs`)
```rust
// logging.rs (D-10): timestamps, color on TTY, plain when redirected, RUST_LOG
pub fn init() {
    use tracing_subscriber::fmt;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    fmt::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)                     // stdout stays clean for future pairing/QR output
        .with_ansi(std::io::stderr().is_terminal())       // verified: ANSI is OFF by default in 0.3.23
        .init();
}
// main.rs
#[tokio::main]  // rt-multi-thread
async fn main() {
    let cli = Cli::parse();
    logging::init();
    let code = match run(cli).await {
        Ok(()) => 0,
        Err(e) => { eprintln!("error: {e:#}"); if e.is_usage() { 2 } else { 1 } }
    };
    std::process::exit(code);
}
// config.rs validation core (SEC-01/SEC-02 live here, before ANY socket):
impl Config {
    pub fn validate(&self) -> Result<(), ConfigError> {
        for m in &self.mappings {
            let p = m.listen.port();
            if p == 0 { return Err(ConfigError::Usage(format!("listen {}: port 0 is not valid", m.listen))); }
            if p < 1024 { return Err(ConfigError::Usage(format!("listen address {} uses privileged port {p} (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).", m.listen))); }
            if !m.listen.ip().is_loopback() && !self.allow_non_loopback {
                return Err(ConfigError::Usage(format!("refusing to bind {}: non-loopback listen addresses require --allow-non-loopback (pullpipe defaults to loopback-only binding)", m.listen)));
            }
            if !m.listen.ip().is_loopback() {
                tracing::warn!("binding to non-loopback address {} — connections from other hosts will be accepted. Ensure only trusted networks can reach this port.", m.listen);
            }
        }
        Ok(())
    }
}
```
Graceful shutdown shape (local/relay): after `TcpListener::bind(mappings[0].listen).await`, a `tokio::select!` loop where one arm is `_ = tokio::signal::ctrl_c() => { tracing::info!("received signal, shutting down"); break }` — Phase 2 adds the accept arm without touching the shutdown arm.

### Code Example 4 — CI (`ci.yml`)
```yaml
name: ci
on: [push, pull_request]
jobs:
  check:
    strategy: { fail-fast: false, matrix: { os: [ubuntu-latest, macos-latest, windows-latest] } }
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { components: "rustfmt,clippy" }
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --all -- --check
      - run: cargo clippy --all-targets --all-features -- -D warnings
      - run: cargo test --all-targets
  musl-static:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: x86_64-unknown-linux-musl }
      - run: sudo apt-get update && sudo apt-get install -y musl-tools
      - run: cargo build --release --target x86_64-unknown-linux-musl
      - run: file target/x86_64-unknown-linux-musl/release/pullpipe
```
Local build matrix (documented in README, run manually): `cargo build --release` (host), `cargo zigbuild --release --target x86_64-unknown-linux-musl`, `cargo check --target x86_64-pc-windows-msvc`.

### Code Example 5 — spike: yamux half-close → FIN vs reset → RST under tokio
```rust
// examples/spike.rs — runs under cargo test too (dev-deps only; never in release binary)
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, task::JoinHandle};
use tokio_util::compat::{TokioAsyncReadCompatExt, FuturesAsyncWriteCompatExt};
use yamux::{Config, Connection, Mode};

fn drive(mut conn: Connection<tokio_util::compat::Compat<tokio::io::DuplexStream>>) -> JoinHandle<()> {
    tokio::spawn(async move {
        loop {
            match futures::future::poll_fn(|cx| conn.poll_next_inbound(cx)).await {
                Some(Ok(_stream)) => { /* spike registers/accepts; real code Phase 3 */ }
                Some(Err(e)) => { eprintln!("yamux error: {e:?}"); break; }
                None => break, // EOF / closed
            }
        }
    })
}

// wire = duplex pair; A = Mode::Client, B = Mode::Server
let (a_sock, b_sock) = tokio::io::duplex(64 * 1024);
let mut cfg_a = Config::default(); cfg_a.set_max_num_streams(16);            // explicit Configuration
cfg_a.set_max_connection_receive_window(Some(8 * 1024 * 1024));
let mut a = Connection::new(a_sock.compat(), cfg_a.clone(), Mode::Client);
let mut b = Connection::new(b_sock.compat(), Config::default(), Mode::Server);
let drive_a = drive(a_conn); let drive_b = drive(b_conn);
let mut s = futures::future::poll_fn(|cx| a.poll_new_outbound(cx)).await.unwrap();

// CASE 1 — half-close → FIN (T1): write, shutdown-write, still read the reply
```
*(Precision note — exact half-close idiom, finalized in the spike task; two shapes:)*
```rust
// shape 1: tokio::io::split then w.shutdown() → futures poll_close → FIN
let (mut r, mut w) = tokio::io::split(stream.compat());
w.write_all(b"data").await?; w.shutdown().await?; // FIN
let mut reply = vec![0u8; 64]; let n = r.read(&mut reply).await?; // peer reply still arrives (T1)
// shape 2 / RST: drop the stream WITHOUT shutdown ⇒ RST frame (on_drop_stream)
let s = Compat::new(stream); s.write_all(b"partial").await?; drop(s);   // abrupt — no poll_close
// peer side then observes: read → Ok(0) EOF  AND  next write → Err(ErrorKind::WriteZero)
```
Spike assertions (run as `#[test]`): (1) FIN case — after A's `shutdown`, B reads the data, reads EOF, writes a reply, and A **receives it**; (2) RST case — after A drops, B's write fails with `WriteZero` — proving FIN and RST are observably different pipeline outcomes.

### Code Example 6 — spike: snow XXpsk0 first contact + KK reconnect
```rust
use snow::{Builder, params::NoiseParams};
use snow::constants::MAXMSGLEN; // 65535
let xx: NoiseParams = "Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s".parse().unwrap();
let psk = [0x24u8; 32]; // 32-byte pairing secret — NEVER crosses the wire (mixes into chain key)
let b = Builder::new(xx);
let kp_i = b.generate_keypair().unwrap();  // &self — builder still usable
let mut hs_i = b.local_private_key(&kp_i.private).psk(0, &psk).build_initiator().unwrap();
let mut kop_i = b.local_private_key(&kp_i.private).psk(0, &psk); // responder mirrors
// handshake: alternate write_message/read_message over a u16-BE-length-prefixed DuplexStream;
// XXpsk0 = 3 messages; after is_handshake_finished(): persist hs.get_remote_static(), into_transport_mode()
// Reconnect (2 messages, both statics pre-known):
let kk: NoiseParams = "Noise_KK_25519_ChaChaPoly_BLAKE2s".parse().unwrap();
let hs_i = Builder::new(kk.clone()).local_private_key(&mine).remote_public_key(&theirs).build_initiator().unwrap();
let hs_r = Builder::new(kk).local_private_key(&theirs_priv).remote_public_key(&mine_pub).build_responder().unwrap();
// then same read/write pump → TransportState. All sync; no spawn_blocking needed.
// frame: [len: u16 BE][snow message]; buffers sized MAXMSGLEN; use returned usize lengths.
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| yamux ≤0.12 `Connection` + cloneable `Control` split; 0.13 `Config` with `receive_window`/`max_buffer_size`/`window_update_mode` | yamux 0.14.1: single driven `Connection`, `Config` with `max_connection_receive_window`/`max_num_streams`/`read_after_close`/`split_send_size`, RTT auto-tuning | 0.13/0.14 | Spike code and Phase 3 glue must use the 0.14.1 surface; older examples online are misleading |
| structopt / clap 3 | clap 4.6 derive | clap 4.0 | Derive ergonomics + `ArgAction`; help/exit-code behavior matches modern expectations |
| snowstorm (async snow wrapper 0.4.0, pins snow ^0.9) | snow 0.10.0 driven directly (~100-line pump) | snow 0.10.0 (2025-07) | snowstorm is unfixably behind; STACK.md's warning confirmed against its manifest |
| env_logger / log facade | tracing + tracing-subscriber (env-filter) | industry move ~2020s | Per-connection spans; `RUST_LOG` compatible |
| unzip crates.io via replacement mirror | `cargo search --registry crates-io` | — | The machine's `ustc` mirror is a non-remote replacement; version audits must query crates.io explicitly |

**Deprecated/outdated:**
- yamux < 0.13.10: oversized-frame panic DoS (GHSA-vxx9-2994-q338) — 0.14.1 is required.
- `tracing_subscriber::fmt` ANSI: NOT auto-detected in 0.3.23 (default off) — explicit `with_ansi(stderr.is_terminal())` is the current correct pattern.
- GitHub `macos-14` runners: retired 2026-10-01; `macos-latest` is arm64 — never pin the x64 macOS image.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `tokio::io::split` + `Compat` shutdown/close chain maps cleanly to yamux `poll_close` (the FIN idiom compiles exactly as sketched — tokio-util docs semantics, not compiled this session) | Spike pattern | Only spike-internal; discovered on first `cargo test` — the spike exists to settle this |
| A2 | GitHub-hosted Actions is available for github.com:pfmiles/pullpipe (remote exists; no workflow has ever run) | Build matrix | CI tasks fail to trigger — first push surfaces it |
| A3 | `~500 KiB` binary size is a Phase 5 checkpoint, not reachable-with-skeleton at Phase 1 (clap+tokio typically ~2 MB stripped, LTO helps but Phase 1 doesn't chase size) | OPS-03 | Criterion 1's "small" read strictly → nobody can satisfy it until Phase 5 code is final; recommendation: gate Phase 1 on "static + stripped + shrinking", Phase 5 on the number |
| A4 | zig 0.17.0 (Homebrew-paired with cargo-zigbuild 0.23.4) links a pure-Rust no-C-dep skeleton with zero flags | Build matrix | Installer task fixes at first cross-build |
| A5 | Windows `%APPDATA%` as the Windows default config dir is acceptable (D-04 only names the XDG path) | Config pattern | User objects → OQ-2 fallback implemented literally (`~/.config` via `HOME`) |

## Open Questions (RESOLVED — all four settled in-plan; the RESOLVED note under each records the in-plan resolution)

1. **Relay listen default: `0.0.0.0:<port>` with mandatory `--allow-non-loopback`, or explicit `--listen`?**
   - **RESOLVED (in-plan):** no default port anywhere — `local` and `relay` both REQUIRE `--listen` (absent = usage error naming `--listen`); uniform SEC-01 policy across roles (01-01-PLAN.md config step).
   - What we know: SEC-01 is product-wide; the relay is the only role you'd usually expose. No user decision specific to relay binds.
   - What's unclear: whether `pullpipe relay` should *require* an explicit `--listen` (no default) to make exposure always deliberate, while `local` defaults to `127.0.0.1.<ephemeral?>` — actually the cleanest: `local` requires `--listen` (no default port exists), relay requires `--listen` too; SEC-01 policy applies to both.
   - Recommendation: no default port anywhere; require `--listen` on local/relay; uniform policy. Phase 2 revisits if direct-mode ergonomics demand a default.
2. **Windows default config path.**
   - **RESOLVED (in-plan):** hand-rolled — Windows uses `%APPDATA%\pullpipe\config.toml` via the `APPDATA` env var (~6 LOC), no `directories` crate (01-01-PLAN.md config step).
   - What we know: D-04 locks `~/.config/pullpipe/config.toml` (XDG) + `PULLPIPE_CONFIG`; Windows is a first-class client (D-05).
   - What's unclear: literal `~/.config` on Windows is unusual (`%APPDATA%\pullpipe\config.toml` is the platform convention).
   - Recommendation: unix = XDG; Windows = `%APPDATA%\pullpipe\config.toml` (via `directories` crate if added, else `APPDATA` env); note it in `--help`. Flag for user confirmation at plan review.
3. **rust-toolchain pinning: 1.85 (MSRV floor) vs latest stable.**
   - **RESOLVED (in-plan):** commit `rust-toolchain.toml` with `channel = "1.85"` + `components = ["rustfmt", "clippy"]`, paired with `rust-version = "1.85"` in Cargo.toml (01-01-PLAN.md toolchain-statics step).
   - What we know: Claude's Discretion item; all pinned crates declare MSRV 1.85; machine runs 1.95.0; CI runners ship newer stable.
   - What's unclear: none — recommendation is to commit `rust-toolchain.toml` with `channel = "1.85"` + `components = ["rustfmt", "clippy"]` for reproducible local/CI parity (a one-line bump later), with `rust-version = "1.85"` in Cargo.toml so newer-stable machines can't silently depend on post-MSRV APIs.
4. **Naming of `TargetAddr` (struct) and `--connect` (remote role) — provisional surfaces.**
   - **RESOLVED (in-plan):** `remote --connect` is the typed `TargetAddr` — the provisional `SocketAddr` suggestion below is superseded by the locked T5 string-host resolution rule (01-01-PLAN.md cli step).
   - What we know: D-02 locks only `--listen`/`--target`. Remote's Phase 2 shape (dial tunnel to local side) needs a target-style arg; exact semantics arrive with the protocol phase.
   - Recommendation: `remote --connect <HOST:PORT>` (SocketAddr — the remote may resolve hostnames, per T5's "resolver = dialing machine"). Treat as provisional, validated for syntax only this phase.

## Environment Availability

Probed 2026-10-21 on the dev machine (macOS 26.5.2, Apple Silicon, `Darwin perifort.local 25.5.0 arm64`).

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo / rustc | everything | ✓ | 1.95.0 (stable, 2026-04) | — |
| rustup | toolchains/targets | ✓ | 1.29.0 | — |
| target aarch64-apple-darwin | native build (daemon) | ✓ | installed (host default) | — |
| target x86_64-unknown-linux-musl | relay static build | ✗ (not installed; downloadable) | 1.95 std available via rustup | `rustup target add x86_64-unknown-linux-musl` — task 1-step |
| zig | cargo-zigbuild linking | ✗ | — | `brew install zig` (installs 0.17.0) |
| cargo-zigbuild | musl cross-build from macOS | ✗ | — | `brew install cargo-zigbuild` (0.23.4) or `cargo install cargo-zigbuild@0.23.4 --locked` |
| x86_64-pc-windows-msvc toolchain | client build | ✗ locally (by design) | — | GitHub Actions `windows-latest` (x64, VS2026); `rustup target add` locally only for `cargo check` |
| Git remote / GitHub | CI baseline (D-06) | ✓ | origin git@github.com:pfmiles/pullpipe.git | — |
| GitHub Actions runners | 3-OS CI | ✓ (assumed A2) | ubuntu-latest / macos-latest (arm64) / windows-latest | first push verifies |
| node | — (not needed) | ✓ | 24.21.0 | — |
| .github/ directory | CI workflow file | ✗ | — | created this phase |

**Missing dependencies with no fallback:** `zig` + `cargo-zigbuild` (local musl cross-build) and CI windows runners (Windows binary) — both have defined install/provision steps above; nothing is unactionable.
**Missing dependencies with fallback:** none — plan includes an explicit "install build tooling" task and a CI musl job as the alternative evidence path for OPS-03.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo test (built-in) + assert_cmd 2.2.2 (+ predicates 3.1.4) as dev-deps — **assert_cmd is the pinned CLI-testing crate** (documented pet-cases niche; trycmd 1.2.1 is the snapshot standard, deferred to Phase 5) |
| Config file | none needed (plain `#[test]`s + `tests/*.rs`) |
| Quick run command | `cargo test` |
| Full suite command | `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SEC-01 | non-loopback listen without `--allow-non-loopback` → exit 2, stderr matches "non-loopback listen addresses require --allow-non-loopback" | unit (Config::validate) + CLI (assert_cmd) | `cargo test security_policy::refuses_non_loopback` | ❌ Wave 0 |
| SEC-01 | non-loopback listen **with** `--allow-non-loopback` → starts and stderr contains "warning: binding to non-loopback" (spawn, assert stderr, kill) | CLI (assert_cmd, spawned + killed) | `cargo test security_policy::warns_then_binds_non_loopback` | ❌ Wave 0 |
| SEC-01 | `127.0.0.2` (loopback-range, not 127.0.0.1) accepted without the flag | unit | `cargo test policy::loopback_range_ok` | ❌ Wave 0 |
| SEC-02 | `--listen 127.0.0.1:80` → exit 2, stderr contains "privileged port 80 (<1024)" and hint text; TOML path with port 80 → identical error | unit + CLI | `cargo test security_policy::rejects_privileged_port{,_toml}` | ❌ Wave 0 |
| SEC-02 | no socket bound before rejection (validation is a pure fn called pre-bind) | unit (fn-level; no listener observable) | `cargo test policy::validate_is_io_free` | ❌ Wave 0 |
| OPS-01 | `--help`, `local/remote/relay --help` exit 0; each contains its role name + usage example + SEC statements (D-11) | CLI (assert_cmd) | `cargo test cli_surface::help_per_role` | ❌ Wave 0 |
| OPS-01 | unknown subcommand/flag → exit 2; `--listen` without `--target` → exit 2 with pair-arity message | CLI (assert_cmd) | `cargo test cli_surface::usage_errors` | ❌ Wave 0 |
| OPS-01 | N mappings parse+validate from CLI and TOML; execution log states only mapping #1 runs (D-03) | unit | `cargo test config::n_mappings_flag_and_toml` | ❌ Wave 0 |
| OPS-03 | `[profile.release]` contains panic=abort/lto=true/codegen-units=1/strip=true | unit (toml crate parses Cargo.toml in-repo) | `cargo test profile::release_flags` | ❌ Wave 0 |
| OPS-03 | musl static binary links and runs | manual/CI job | `cargo zigbuild --release --target x86_64-unknown-linux-musl && file .../pullpipe` | ❌ Wave 0 (CI job added) |

### Sampling Rate
- **Per task commit:** `cargo test` (fast; spike tests included).
- **Per wave merge:** `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check`.
- **Phase gate:** full suite green locally AND all three CI OSes green AND the musl-static job green before `gsd-verify-work`.

### Wave 0 Gaps
- [ ] `Cargo.toml` + `rust-toolchain.toml` + `.gitignore` + `src/` — the entire crate does not exist yet
- [ ] `tests/cli_surface.rs` — covers OPS-01
- [ ] `tests/security_policy.rs` — covers SEC-01/SEC-02
- [ ] `examples/spike.rs` (yamux+snow; its `#[test]`s are the D4/Noise-constants evidence)
- [ ] `.github/workflows/ci.yml` — 3-OS matrix + musl job (OPS-03 CI evidence)
- [ ] testing toolchain: assert_cmd/predicates dev-deps and zig/cargo-zigbuild install (nothing detected)

## Security Domain
(security_enforcement: true — ASVS L1, block on high. This phase's V-applicability is narrow and honest: the skeleton ships no crypto and no data path.)

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | No | none this phase (pairing/auth arrives Phase 4) |
| V3 Session Management | No | none this phase (tunnels arrive Phase 2+) |
| V4 Access Control | No | none this phase (single-user; ACLs out of scope) |
| V5 Input Validation | **Yes** | clap typed parsing (SocketAddr, TargetAddr), port-range checks, TOML schema with `deny_unknown_fields`, one shared `Config::validate()`; malformed input → exit 2 with actionable text, never a panic |
| V6 Cryptography | Partial — spike only | snow 0.10.0 param-string acceptance tested (XXpsk0, KK); no production crypto shipped; production V6 controls are Phase 4's task |

### Known Threat Patterns for a port-forwarder skeleton
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Accidental bind exposure (`--listen 0.0.0.0` shorthand) | Information Disclosure | SEC-01 loopback hard default; opt-in flag + warning; refusal pre-bind |
| Privileged-port squatting / misconfiguration | Elevation of Privilege | SEC-02 pre-bind reject with hint text; no silent root assumptions |
| Crafted config file (same-user threat — hostile copy-paste configs, config poisoning) | Tampering | schema-strict deserialization, shared parsers with CLI so error surfaces match, no `eval`-like features; toml's built-in recursion limits |
| Argument/flag injection via config values (future: target strings passed to shells/scripts) | Spoofing/Injection | values are parsed as typed addresses, never concatenated into command lines; relay design resists this by structure |
| TOCTOU between port check and bind | Elevation of Privilege | acceptable: the check is UX/contract, not the control — the OS bind is the actual enforcement; document this in the SEC-02 test comment |
| Log injection via attacker-influenced target hostnames (Phase 2+) | Log forgery | note now: when hostnames/ports enter logs, sanitize control chars (Phase 2 task) |

**Phase categorization:** this phase is V5 (input validation of CLI/bind/config) + a V6 spike. No high-severity findings expected; "block on high" has nothing to trip here.

## Sources

### Primary (HIGH confidence — fetched this session)
- [crates.io API](https://crates.io/api/v1/crates/{crate}/{version}) + `cargo search --registry crates-io` — exact versions/MSRV/publish dates: tokio 1.54.0 (rust_version 1.85, 2026-10-19), clap 4.6.7 (1.85, 2026-09-14), yamux 0.14.1 (2026-09-21, MSRV undeclared), snow 0.10.0 (1.85, 2025-07-19), tracing 0.1.44, tracing-subscriber 0.3.23 (1.65, 2026-03-13), serde 1.0.229, toml 1.1.8, thiserror 2.0.21, anyhow 1.0.104, tokio-util 0.7.20 (1.85, 2026-10-09), futures 0.3.34 (1.71, 2026-08-11), assert_cmd 2.2.2, trycmd 1.2.1, predicates 3.1.4, socket2 0.6.5, cargo-zigbuild 0.23.4; dependency manifests proving yamux is tokio-free (and declares `futures ^0.3`) and **snowstorm 0.4.0 pins snow ^0.9**
- [paritytech/yamux @ v0.14.1](https://github.com/paritytech/yamux/tree/v0.14.1) source — `Config` fields/defaults (src/lib.rs:79–95,126–163), `Connection::new/poll_new_outbound/poll_next_inbound/poll_close` (src/connection.rs:90,99,152,207), FIN via `poll_close` (src/connection/stream.rs:421–447), RST on drop w/o close (src/connection.rs:516–537,600–605), reset observable as EOF `Ok(0)` (src/connection/stream.rs:354–355) + write `WriteZero` error (205–208), `can_read/can_write` (66–73), `ConnectionError` variants (src/error.rs:16–57)
- [mcginty/snow @ v0.10.0](https://github.com/mcginty/snow/tree/v0.10.0) source — default features (Cargo.toml [features]), `Builder::{new,psk,local_private_key,remote_public_key,prologue,generate_keypair,build_initiator,build_responder}` (src/builder.rs:80–205), param names 25519/ChaChaPoly/BLAKE2s (src/params/mod.rs:58,87,118), `XXpsk0` acceptance + psk-token test (src/params/mod.rs:302–345), pattern list incl. KK (src/params/patterns.rs:111–121), `needs_local_static_key`/`need_known_remote_pubkey` (136–158), `HandshakeState`/`TransportState` read/write signatures (src/handshakestate.rs:209,336,496,522; src/transportstate.rs:57,80), `PSKLEN`/`TAGLEN`/`MAXMSGLEN` (src/constants.rs:1–7)
- [tracing-subscriber 0.3.23 source](https://docs.rs/crate/tracing-subscriber/0.3.23/source/src/fmt/mod.rs) — ANSI default is OFF (`is_ansi: false`, format/mod.rs:444); `with_ansi` opt-in (mod.rs:633)
- [GitHub changelog 2026-05-14](https://github.blog/changelog/2026-05-14-github-actions-upcoming-image-migrations/) — `macos-latest` arm64 migration (Jun 15–Jul 15 2026), macOS 14 retirement (2026-10-01), windows-latest VS2026 migration done by 2026-06-15
- [Homebrew formula cargo-zigbuild](https://formulae.brew.sh/formula/cargo-zigbuild) — 0.23.4 stable, depends on zig 0.17.0
- [rustfmt config docs](https://rust-lang.github.io/rustfmt/) + [rust-template rustfmt.toml](https://github.com/zircote/rust-template/blob/main/rustfmt.toml) — `newline_style = "Unix"` is a stable option

### Secondary (MEDIUM confidence)
- [docs.rs/trycmd 1.2.1](https://docs.rs/trycmd/1.2.1/trycmd/) — snapshot-herd vs assert_cmd pet-case positioning; clap uses trycmd for its examples
- [docs.rs/tokio](https://docs.rs/tokio/1.54.0/tokio/) — `signal::ctrl_c`, `TcpListener::bind`, multi-thread runtime patterns
- [docs.rs/clap 4.6.7](https://docs.rs/clap/4.6.7/clap/) — derive `Vec<T>` → Append defaults, `env` feature

### Tertiary (LOW confidence — flagged, not load-bearing)
- None. Per the classify-confidence seam (`websearch`/`webfetch` providers both classified LOW), every claim that matters was instead grounded by fetching primary sources directly; the seam tiers apply only to the two non-authoritative web nuggets (runner labels corroborated twice, rustfmt option corroborated twice).

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — every version re-verified on crates.io this session with publish dates and MSRV.
- Architecture: HIGH — CLI/validation/build patterns are deterministic framework mechanics; CI/runner facts from GitHub's changelog; spike APIs from tagged upstream source with line citations.
- Pitfalls: HIGH — each is tied to a verified API/behavior fact above (yamux RST semantics, panic=abort profiles, rustfmt newline option, zig pairing).

**Research date:** 2026-10-21
**Valid until:** ~2026-11-21 (stable stack; re-check clap/tokio/zigbuild before install if actual implementation slips past 30 days)