# Phase 1: Scaffolding & Toolchain - Pattern Map

**Mapped:** 2026-10-21
**Files analyzed:** 20
**Analogs found:** 0 / 20

**Codebase status (verified this session):** greenfield. A full recursive enumeration plus `git ls-files` on 2026-10-21 shows exactly 16 tracked files: `LICENSE` (Apache-2.0), `.claude/CLAUDE.md`, and `.planning/` artifacts only. There is no `src/`, no `Cargo.toml`, no `Cargo.lock`, no `.gitignore`, no `README`, no workflow, and no Rust (or any other) source file anywhere in history's current tree.

**"Analogs found: 0 / 20" is a correct, expected outcome for a first phase — stated without hedging.** The patterns for this project ARE the ones locked in `01-RESEARCH.md` (which is exactly why the research phase funded source-verified code examples); the only convention sources in-repo are `.claude/CLAUDE.md` and `.planning/` research. This map therefore cites those documents (with line numbers) as the per-file substitute pattern source instead of inventing in-repo analogs or fabricating excerpts. CONTEXT.md L55 states this explicitly: "Reusable Assets: None — the repo contains only `LICENSE`, `.claude/`, and `.planning/`."

---

## File Classification

> **Reading note:** every row is `no-analog` — there is no in-repo file to copy from. The "Substitute pattern source" column points at the exact `01-RESEARCH.md` section the planner must treat as that file's analog. All excerpts quoted below are verbatim from `01-RESEARCH.md` with line citations, not codebase extracts.

| New File | Named In | Role | Data Flow | Closest Analog | Match Quality |
|----------|----------|------|-----------|----------------|---------------|
| `Cargo.toml` | RESEARCH L184 | config (build manifest) | file-I/O (consumed by cargo; profiles, features, deps) | — none — | no-analog (greenfield) |
| `rust-toolchain.toml` | RESEARCH L185, OQ-3 L576-578 | config (toolchain pin) | file-I/O | — none — | no-analog (greenfield) |
| `rustfmt.toml` (implied) | RESEARCH L347 (Pitfall 6) | config (formatter) | file-I/O | — none — | no-analog (greenfield) |
| `.gitattributes` (implied) | RESEARCH L347 (Pitfall 6) | config (line endings) | file-I/O | — none — | no-analog (greenfield) |
| `.gitignore` | RESEARCH L186, L634 (Wave 0) | config | file-I/O | — none — | no-analog (greenfield) |
| `.github/workflows/ci.yml` | CONTEXT L22 (D-06), RESEARCH L187 | config (CI orchestrator) | event-driven (push/pull_request triggers) | — none — | no-analog (greenfield) |
| `src/main.rs` | RESEARCH L189 | controller (composition root) | event-driven (argv → validate → dispatch → signal-driven shutdown) | — none — | no-analog (greenfield) |
| `src/cli.rs` | RESEARCH L190, OPS-01 | controller (CLI surface) | request-response (argv → typed structs; help/exit codes out) | — none — | no-analog (greenfield) |
| `src/config.rs` | RESEARCH L191, D-01/D-03/D-04 | model + service (mapping model, TOML load, precedence) | file-I/O + transform (TOML → validated `MappingSet`) | — none — | no-analog (greenfield) |
| `src/policy.rs` | RESEARCH L192 | utility (security validation) | transform (pure fn, zero I/O, pre-bind) | — none — | no-analog (greenfield) |
| `src/logging.rs` | RESEARCH L193, D-10 | utility (log init) | streaming (stderr log sink) | — none — | no-analog (greenfield) |
| `src/local.rs` | RESEARCH L194 | service (role skeleton) | event-driven (bind → await Ctrl-C) | — none — | no-analog (greenfield) |
| `src/remote.rs` | RESEARCH L194 | service (role skeleton) | event-driven (validate `--connect` → await Ctrl-C only; no listener this phase) | — none — | no-analog (greenfield) |
| `src/relay.rs` | RESEARCH L194 | service (role skeleton) | event-driven (bind → await Ctrl-C) | — none — | no-analog (greenfield) |
| `src/lib.rs` (optional/conditional) | RESEARCH L195 | utility (module facade for unit tests) | n/a (compile-time only) | — none — | no-analog (greenfield) |
| `examples/spike.rs` | RESEARCH L197, D-07 | utility (verification spike) | streaming (in-memory duplex `AsyncRead`/`AsyncWrite` pump, tokio tasks) | — none — | no-analog (greenfield) |
| `tests/cli_surface.rs` | RESEARCH L200 | test | request-response (spawns real binary; asserts exit codes/stderr) | — none — | no-analog (greenfield) |
| `tests/security_policy.rs` | RESEARCH L201 | test | request-response (spawn + bind + kill; stderr predicates) | — none — | no-analog (greenfield) |
| `README.md` (implied — "README stub if any") | RESEARCH L477 | documentation | file-I/O | — none — | no-analog (greenfield) |
| `.planning/research/SPIKE-yamux-snow.md` (spike report) | RESEARCH L198, D-07 | documentation | file-I/O | — none — | no-analog (greenfield) |

### Naming / placement notes for the planner (concrete, from the sources)

1. **`src/policy.rs` vs `src/security_policy.rs`.** RESEARCH.md L192 names the module `policy.rs`; the pattern-mapper orchestration prompt mentioned `src/security_policy.rs`. RESEARCH's own test map uses both: unit tests are `policy::loopback_range_ok` / `policy::validate_is_io_free` (L619, L621) while CLI tests are `security_policy::refuses_non_loopback` (L618, the test-file module name). The internally consistent pair RESEARCH describes is **`src/policy.rs` + `tests/security_policy.rs`** — the planner should pin that, and read "src/security_policy.rs" as this policy module.
2. **Spike report location.** RESEARCH L198 places it at `.planning/research/SPIKE-yamux-snow.md`, but CONTEXT L59 says GSD phase artifacts live under `.planning/phases/{NN}-{slug}/`. Planner must pin one location (CONTEXT's convention wins for phase artifacts; the research placement is advisory). PROJECT.md "Key Decisions" receives only the final locked sentences (RESEARCH L25-26, CONTEXT L63).
3. **`profile::release_flags` test home.** The validation map (RESEARCH L625) requires `cargo test profile::release_flags` but no file owns it. Needs a home: `src/lib.rs` unit test or `tests/profile.rs` — planner must assign it.
4. **`src/lib.rs` recommended, not merely optional.** The unit tests `config::n_mappings_flag_and_toml` (L624), `policy::loopback_range_ok` (L619), `policy::validate_is_io_free` (L621) require publicly reachable items — a lib facade (L195 "exposes config/policy for unit tests; keeps bin thin") satisfies this cleanly. Recommend the lib+bin layout.
5. **`README.md`** is implied ("Local build matrix (documented in README, run manually)", L477) and CONTEXT L55 notes "no README yet" — a stub carrying the build matrix (L477: `cargo build --release`, zigbuild line, `cargo check --target x86_64-pc-windows-msvc`) closes that.
6. **`directories` crate only if OQ-2 lands** (Windows `%APPDATA%` path): RESEARCH L105, L572-575. Otherwise hand-roll XDG in ~6 LOC (L105). Do not add the dep speculatively.

---

## Pattern Assignments

No in-repo analogs exist, so each assignment is a **substitute pattern source**: a pinned section of `01-RESEARCH.md` (this project's researched patterns) plus, where the research locks strings or flags, the verbatim block the executor must reproduce. All excerpts are quoted from `01-RESEARCH.md` with line numbers — they are citations of the research document, not fabricated code.

### `Cargo.toml` (config, file-I/O)

**Substitute source:** RESEARCH.md Pattern 5 (L245-258), Standard Stack (L83-105), install commands (L115-122).

- One flat package named `pullpipe`, **no workspace** (L181); `rust-version = "1.85"` as the MSRV guard (OQ-3, L576-578).
- Release profile is **locked verbatim** (L247-251 — "exactly matches rathole's proven config"):

```toml
[profile.release]
panic = "abort"
lto = true
codegen-units = 1
strip = true
```

- Profile flags are **release-only, never `[profile.dev]`/`[profile.test]`** (L253, L292-293, Pitfall 3 L329-332).
- Dependency split per D-08 (L26-28, L53, L115-122): main binary gets clap/tokio (features `rt-multi-thread`,`net`,`macros`,`signal`,`io-util` — io-util so the same-phase spike's `duplex`/`split`/AsyncRead/AsyncWrite compile; CLAUDE.md stack row lists it)/tracing/tracing-subscriber/serde/toml/thiserror/anyhow; `yamux`, `snow`, `tokio-util`, `futures` (the spike's `poll_fn` facade), `assert_cmd`, `predicates` are **dev-dependencies only** so `cargo build --release` never links the mux/crypto (L53).

### `rust-toolchain.toml` (config, file-I/O)

**Substitute source:** RESEARCH.md L185 + Open Question 3 (L576-578).

Pattern: `channel = "1.85"` with `components = ["rustfmt", "clippy"]`, paired with `rust-version = "1.85"` in `Cargo.toml` so newer-stable machines can't silently use post-MSRV APIs. Rationale: all pinned crates declare MSRV 1.85 (L86); local machine is 1.95.0 (L590). OQ-3 verdict is a plain recommendation ("none — recommendation is to commit"), no user confirmation pending.

### `rustfmt.toml` + `.gitattributes` (implied, config, file-I/O)

**Substitute source:** RESEARCH.md Pitfall 6 (L344-347).

`rustfmt.toml` carries `newline_style = "Unix"` (a stable rustfmt option, L347) and `.gitattributes` carries `* text=auto`. Purpose: keep `cargo fmt --check` green on the Windows CI runner despite CRLF checkouts (L345-346). These two files exist purely to make the 3-OS CI matrix (D-06) deterministic — do not omit them.

### `.gitignore` (config, file-I/O)

**Substitute source:** RESEARCH.md L186 + Wave 0 gap (L634).

Content: `/target` plus spike dumps (L186). Wave 0 explicitly flags it missing (L634: "`Cargo.toml` + `rust-toolchain.toml` + `.gitignore` + `src/` — the entire crate does not exist yet").

### `.github/workflows/ci.yml` (config, event-driven)

**Substitute source:** RESEARCH.md Code Example 4 (L452-476), D-06 (CONTEXT L22), runner facts (L257).

Verbatim shape (L452-476): 3-OS matrix job (fmt --check → clippy `-D warnings` → `cargo test --all-targets`) plus a separate `musl-static` ubuntu job (`rustup target add x86_64-unknown-linux-musl`, `musl-tools`, release musl build, `file` check). Runner facts: `macos-latest` is arm64 (daemon target exactly), `windows-latest` is x64 MSVC (L257); never pin retired `macos-14` (L554). Windows steps must be self-contained `run:` blocks (no shell assumptions, Pitfall 6 L347).

### `src/main.rs` (controller, event-driven)

**Substitute source:** RESEARCH.md Code Example 3 (L421-430), Pattern 4 (L240-242), error split (L93-94, L306).

Verbatim startup pipeline (L421-430):

```rust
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
```

Exit-code contract: usage errors → 2, runtime errors → 1 (L93-94 `ConfigError::Usage` vs `ConfigError::Runtime`; thiserror for the typed head, anyhow for top-level context, L306).

### `src/cli.rs` (controller, request-response)

**Substitute source:** RESEARCH.md Pattern 1 (L206-214), Code Example 1 (L357-385), Pitfall 1 (L318-322), Code Example 2 `TargetAddr` (L389-405).

Verbatim flag pattern for the `local` role (L368-382):

```rust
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
```

Rules the executor must carry verbatim from research:
- Repeated `--listen`/`--target` declare `action = clap::ArgAction::Append, num_args = 1` **explicitly**; do not rely on derive defaults where the contract matters (Pitfall 1, L318-322).
- Every mapping flag lives on its own role's `Args`; **no `global = true`** on the top parser (anti-pattern, L291).
- `--target` is the custom `TargetAddr { host: String, port: u16 }` — `host` stays a **string** so `db.internal:5432` parses and T5 remote-resolution is preserved (L51, L112, L289; `parse_str` splits at the LAST `:` after trying `SocketAddr`, L393-402). `--target` as `SocketAddr` is a locked anti-pattern (L289).
- `after_help` ships per-role usage examples plus SEC-01/SEC-02 behavior statements (D-11, L360-361).

### `src/config.rs` (model + service, file-I/O + transform)

**Substitute source:** RESEARCH.md Pattern 2 (L216-222), structure line L191, Pitfall 7 (L349-352), validation core (L432-447).

- Model: `Mapping { listen: SocketAddr, target: TargetAddr }`, `MappingSet` — N-capable from day one, execution runs mapping #0 only (D-03, L191, L65).
- Precedence (locked, never a zip-merge, L220-222): any mapping flag present → flags-only, TOML not read at all; dangling single flag → usage error naming both flags; else `PULLPIPE_CONFIG` → `$XDG_CONFIG_HOME/pullpipe/config.toml` → `~/.config/pullpipe/config.toml` (unix); explicit-path-missing = hard error, default-path-missing = usage error suggesting `--listen/--target` (L216-222). Windows default path is OQ-2 (L572-575) — see note 6 above.
- TOML hygiene (Pitfall 7, L349-352): `#[serde(deny_unknown_fields)]`; shared parse functions mirroring the CLI path (same parser, same errors); report errors with file path + line (toml `Spanned`/Display already carries them).
- Validation core, verbatim (L432-447) — the single `validate()` that both CLI and TOML paths call **before any socket exists**:

```rust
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

### `src/policy.rs` (utility, transform — pure, zero I/O)

**Substitute source:** RESEARCH.md Pattern 3 (L223-238).

- SEC-01/SEC-02 live here **as a pure validation layer before any `TcpListener::bind`** (L52, L166: "pure fn — no sockets yet; shared by flag + TOML paths"). Policy checks inside bind code paths are a locked anti-pattern (L290).
- `IpAddr::is_loopback()` covers `127.0.0.0/8` and `::1` — including `127.0.0.2` (allowed); `0.0.0.0`/`::` are non-loopback → refused without the opt-in (L228).
- Exact copy strings, **locked verbatim by research (L231-236)** — executor must reproduce these byte-for-byte (English, D-09):

```
error: refusing to bind 0.0.0.0:5432: non-loopback listen addresses require --allow-non-loopback
       (pullpipe defaults to loopback-only binding — SEC-01)
warning: binding to non-loopback address 0.0.0.0:5432 — connections from other hosts will be
         accepted. Ensure only trusted networks can reach this port.
error: listen address 127.0.0.1:80 uses privileged port 80 (<1024). Choose a port in
       1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).
```

- Opt-in flag is `--allow-non-loopback` (bool, default false, on `local` and `relay` — the two binding roles; L238). Uniform policy: the relay also requires it for a public bind — no role carve-outs in v0.1.0 (L386).
- Naming: this module is `src/policy.rs` per RESEARCH L192 (see classification note 1).

### `src/logging.rs` (utility, streaming)

**Substitute source:** RESEARCH.md Code Example 3 (L409-419), D-10 (CONTEXT L30).

Verbatim init (L410-419):

```rust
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
```

Key facts: timestamps + color-on-TTY only (D-10); ANSI is **off by default** in tracing-subscriber 0.3.23, so `with_ansi(stderr.is_terminal())` is mandatory, not cosmetic (L553); stdout is reserved for future pairing/QR output (L71, L416); SEC-03's Phase-5 JSONL audit log is a separate channel and unaffected (D-10).

### `src/local.rs` / `src/remote.rs` / `src/relay.rs` (service, event-driven)

**Substitute source:** RESEARCH.md Pattern 4 (L240-242), shutdown shape (L449), module isolation (L204), relay note (L386).

- Role modules are **peers that never import each other** — "relay dumbness enforced by construction, per ARCHITECTURE.md" (L204). The relay shares no crypto code path (CLAUDE.md L113).
- Shape: `#[tokio::main]` multi-thread runtime (L240); local/relay `TcpListener::bind(mappings[0].listen)` (policy-cleared first), role banner log, then a `tokio::select!` loop whose Ctrl-C arm is **final now**:

```rust
_ = tokio::signal::ctrl_c() => { tracing::info!("received signal, shutting down"); break }
```

(L449 — Phase 2 inserts the accept/pump arm without touching the shutdown arm.) `remote` has no listener this phase: validate `--connect` (typed `TargetAddr { host: String, port: u16 }` — 01-01's cli step supersedes the provisional `SocketAddr` shape from OQ-4 L579-581, per the locked T5 remote-resolution rule) then await Ctrl-C only (L242). Real byte forwarding is Phase 2 (CONTEXT L10).
- `remote --connect` and relay `--listen` semantics: OQ-4 recommendation is syntax-validation only this phase (L579-581).

### `src/lib.rs` (utility/facade, n/a — compile-time; conditional)

**Substitute source:** RESEARCH.md L195 + test map unit-test names (L619, L621, L624).

"(optional) exposes config/policy for unit tests; keeps bin thin" (L195). Recommended, not skipped: the research's own unit tests reference `config::n_mappings_flag_and_toml`, `policy::loopback_range_ok`, `policy::validate_is_io_free` (L619-624) — public items need a lib target (or in-module `#[cfg(test)]`). See classification note 4.

### `examples/spike.rs` (utility, streaming — verification spike)

**Substitute source:** RESEARCH.md Pattern 6 (L260-272), Pattern 7 (L274-286), Code Example 5 (L479-519), Code Example 6 (L521-539).

- Exists to pin D4 and the Noise constants before M1/M2 commit (D-07, CONTEXT L25); dev-deps only (D-08) so the release binary never links yamux/snow (L53); `#[test]` fns run under `cargo test` on all 3 CI OSes (L53, L197, L482).
- yamux 0.14.1 driving rule: one task drives `Connection::poll_next_inbound` via `futures::future::poll_fn` — **never** tokio `read()` loops on the `Connection` (L265, L295). Explicit `Configuration` means `Config::default()` + `set_max_num_streams(16)` + `set_max_connection_receive_window(Some(8 * 1024 * 1024))` (L267).
- Asserted contract (L270, L519): half-close = `poll_close`/`w.shutdown()` → FIN, peer keeps writing (T1); drop-without-close → RST, peer reads EOF **and** next write fails `ErrorKind::WriteZero` (T2). `tokio::io::duplex(N)` pairs are the two-endpoint wire (L272).
- snow 0.10.0: synchronous and CPU-only — no `spawn_blocking` (L285, L537); param strings `"Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s"` and `"Noise_KK_25519_ChaChaPoly_BLAKE2s"` (L279, L525, L534); 32-byte PSK via `Builder::psk(0, &key)` (L280, L526); constant `prologue` like `b"pullpipe-v1"` (L281); `u16` big-endian length prefix is a complete frame header because `MAXMSGLEN = 65535` (L285); always size buffers by the returned `usize` (L283, L296).
- Report conclusion lands in PROJECT.md Key Decisions — criterion 5 (CONTEXT L63).

### `tests/cli_surface.rs` (test, request-response)

**Substitute source:** RESEARCH.md Validation Architecture (L613-627), dev-deps (L102-103, L121-122).

Coverage owned here (from the map, L622-623): `--help` × 4 exit 0 with role name + usage example + SEC statements (D-11); unknown subcommand/flag → exit 2; `--listen` without `--target` → exit 2 with pair-arity message. Tooling: assert_cmd 2.2.2 + predicates 3.1.4 dev-deps (behavioral exit-code/stderr niche — trycmd deferred to Phase 5, L112). Windows-safety per Pitfall 6 (no path assumptions; gate on `cfg!(windows)` where paths appear, L294).

### `tests/security_policy.rs` (test, request-response)

**Substitute source:** RESEARCH.md Validation Architecture (L614-627).

Coverage owned here (L617-621): SEC-01 refusal (`exit 2`, stderr matches "non-loopback listen addresses require --allow-non-loopback"); SEC-01 accept-with-warning (spawn with `--allow-non-loopback`, assert "warning: binding to non-loopback", kill); SEC-02 privileged-port reject via CLI **and** TOML with identical error. Exact match strings are the locked block quoted in `src/policy.rs` above (L231-236). TOCTOU between check and bind is acceptable — the OS bind is the real control (L660).

### `README.md` (documentation — implied stub)

**Substitute source:** RESEARCH.md L477.

Carries the manual local build matrix (L477): `cargo build --release` (host), `cargo zigbuild --release --target x86_64-unknown-linux-musl`, `cargo check --target x86_64-pc-windows-msvc`, plus install prerequisites (zig 0.17.0 + cargo-zigbuild 0.23.4, L594). CONTEXT L55: "no README yet" — a stub suffices this phase; all new files are Apache-2.0 under the existing LICENSE (CONTEXT L62).

### `.planning/research/SPIKE-yamux-snow.md` (documentation, spike report)

**Substitute source:** RESEARCH.md L198, D-07 (CONTEXT L25-26).

Standalone rerunnable-spike report per D-07 ("a rerunnable example/spike crate committed to the repo, plus a standalone spike report document"). Location tension: RESEARCH L198 vs CONTEXT L59 phase-artifact convention — see classification note 2. PROJECT.md Key Decisions records only the final locked sentences (D4 pinned, Noise pattern constants fixed) — the report itself stays out of PROJECT.md (L26).

---

## Shared Patterns

Cross-cutting conventions. Sources are convention documents (with line numbers) rather than code excerpts — greenfield repo has no code to excerpt.

### 1. Error & exit-code split (usage = 2, runtime = 1)
**Source:** RESEARCH.md L93-94 (thiserror `ConfigError::Usage` vs `ConfigError::Runtime`), L306 ("usage=2 vs runtime=1 needs a typed error head"), L427-429 (main's `is_usage()` mapping).
**Apply to:** `src/cli.rs`, `src/config.rs`, `src/policy.rs`, `src/main.rs`. thiserror for library error enums, anyhow only at binary top-level for contextual errors ("while loading config from …", L93).

### 2. Security baseline = one pure pre-bind `validate()`
**Source:** RESEARCH.md Pattern 3 (L223-238); anti-pattern "policy checks inside the bind code paths" (L290).
**Apply to:** `src/config.rs`, `src/policy.rs`, `src/main.rs` (call order), `src/local.rs`, `src/relay.rs`. Both CLI and TOML surfaces fail identically, before any socket exists (SEC-01/SEC-02).

### 3. English-only user-facing copy
**Source:** CONTEXT.md L29 (D-09); exact strings locked at RESEARCH L231-236.
**Apply to:** every `--help`/error/warn string in `src/`.

### 4. Uniform security policy across roles
**Source:** RESEARCH.md L386 ("uniform policy, no role-specific carve-outs in v0.1.0").
**Apply to:** `src/local.rs`, `src/relay.rs` (relay also needs `--allow-non-loopback` for a public bind).

### 5. tracing → stderr; ANSI per-TTY; stdout reserved
**Source:** RESEARCH.md L71 ("stdout is reserved for future pairing output"), L416; CLAUDE.md L39 (env-filter for `RUST_LOG`; no `log` facade).
**Apply to:** `src/logging.rs` and every log site; Phase-5 JSONL audit log is a separate channel (D-10).

### 6. MSRV 1.85 pinning (toolchain + manifest + CI)
**Source:** CLAUDE.md L34 ("Rust (stable) 1.85+"); RESEARCH.md L86 (all pinned crates declare 1.85), OQ-3 L576-578.
**Apply to:** `Cargo.toml` (`rust-version`), `rust-toolchain.toml` (`channel = "1.85"` + rustfmt/clippy components), `ci.yml` (dtolnay/rust-toolchain action).

### 7. Release-only profile flags
**Source:** RESEARCH.md L253 ("profile-scoped and release-only — `cargo test` is unaffected"), L292-293, Pitfall 3 L329-332.
**Apply to:** `Cargo.toml` only. Never `panic = "abort"` under dev/test — it breaks the test harness.

### 8. Role-module isolation; relay shares no crypto path
**Source:** RESEARCH.md L204 ("Role modules are peers that never import each other"); CLAUDE.md L113 ("Relay binary shares no crypto code path").
**Apply to:** `src/local.rs`, `src/remote.rs`, `src/relay.rs` — enforced by construction, not convention.

### 9. Spike isolation (D-08)
**Source:** RESEARCH.md L26-28, L53 (release binary never links yamux/snow), L121 (dev-dep install line).
**Apply to:** `Cargo.toml`, `examples/spike.rs`.

### 10. Windows-first-class codebase hygiene
**Source:** RESEARCH.md Pitfall 6 (L344-347): `rustfmt.toml` `newline_style = "Unix"`, `.gitattributes` `* text=auto`, exact-case module names, self-contained CI `run:` steps.
**Apply to:** repo root config, `ci.yml`, both test files.

### 11. GSD process conventions
**Source:** CONTEXT.md L58-59 (phase artifacts under `.planning/phases/{NN}-{slug}/`, plan files `{padded_phase}-{NN}-PLAN.md`, atomic scoped commits, `docs(...)` convention); CLAUDE.md L163-173 (workflow enforcement).
**Apply to:** every change this phase.

---

## No Analog Found

**All 20 files have no in-repo analog. Reason: greenfield repo.** Verified 2026-10-21 by full recursive enumeration + `git ls-files`: the repository contains `LICENSE` (Apache-2.0), `.claude/CLAUDE.md`, and `.planning/` planning artifacts only — no `src/`, no `Cargo.toml`, no `.gitignore`, no workflow, no Rust code in any tracked file. CONTEXT.md L55 states the same ("Reusable Assets: None"). **This is the correct, expected outcome for a first phase and is stated without hedging.** The planner must use `01-RESEARCH.md` patterns, which ARE this project's patterns (research code examples are source-verified against upstream tagged releases — RESEARCH L5), plus the shared conventions above. Do NOT expect later phases to hit this condition: Phase 1's own output becomes the analog base for Phases 2-5.

| File | Role | Data Flow | Reason | Pattern to use instead |
|------|------|-----------|--------|------------------------|
| `Cargo.toml` | config | file-I/O | greenfield repo | RESEARCH Pattern 5 L245-258; std stack L83-105 |
| `rust-toolchain.toml` | config | file-I/O | greenfield repo | RESEARCH OQ-3 L576-578 |
| `rustfmt.toml` | config | file-I/O | greenfield repo | RESEARCH Pitfall 6 L347 |
| `.gitattributes` | config | file-I/O | greenfield repo | RESEARCH Pitfall 6 L347 |
| `.gitignore` | config | file-I/O | greenfield repo | RESEARCH L186, L634 |
| `.github/workflows/ci.yml` | config | event-driven | greenfield repo | RESEARCH Code Example 4 L452-476 |
| `src/main.rs` | controller | event-driven | greenfield repo | RESEARCH Code Example 3 L421-430 |
| `src/cli.rs` | controller | request-response | greenfield repo | RESEARCH Pattern 1 L206-214; Code Ex 1 L357-385 |
| `src/config.rs` | model + service | file-I/O + transform | greenfield repo | RESEARCH Pattern 2 L216-222; validate L432-447 |
| `src/policy.rs` | utility | transform | greenfield repo | RESEARCH Pattern 3 L223-238 |
| `src/logging.rs` | utility | streaming | greenfield repo | RESEARCH Code Example 3 L409-419 |
| `src/local.rs` | service | event-driven | greenfield repo | RESEARCH Pattern 4 L240-242, L449 |
| `src/remote.rs` | service | event-driven | greenfield repo | RESEARCH Pattern 4 L240-242; OQ-4 L579-581 |
| `src/relay.rs` | service | event-driven | greenfield repo | RESEARCH Pattern 4 L240-242, L386 |
| `src/lib.rs` | utility | n/a | greenfield repo | RESEARCH L195; test map L619-624 |
| `examples/spike.rs` | utility | streaming | greenfield repo | RESEARCH Patterns 6-7 L260-286; Code Ex 5-6 |
| `tests/cli_surface.rs` | test | request-response | greenfield repo | RESEARCH Validation Architecture L622-623 |
| `tests/security_policy.rs` | test | request-response | greenfield repo | RESEARCH Validation Architecture L617-621 |
| `README.md` | documentation | file-I/O | greenfield repo | RESEARCH L477 |
| `.planning/research/SPIKE-yamux-snow.md` | documentation | file-I/O | greenfield repo | RESEARCH L198; D-07 (CONTEXT L25-26) |

---

## Metadata

- **Analog search scope:** entire repo root — recursive file enumeration (`find`, excluding `.git/`) plus `git ls-files`; every tracked file individually accounted for. No install/runtime mirrors exist, so the tracked-source gate (#3645) never triggered; the only cited in-repo sources (`.claude/CLAUDE.md`, `.planning/**`) are git-tracked.
- **Files scanned:** 16 tracked files — 1 markdown convention doc (`.claude/CLAUDE.md`), 14 planning artifacts, 1 `LICENSE`. **0 source files, 0 analog candidates.**
- **Codebase index:** CodeGraph not initialized (empty repo — nothing to index); conclusions rest on the exhaustive file enumeration above, which is stronger evidence here.
- **Convention sources cited:** `.claude/CLAUDE.md` L13-20, L34-35, L39, L65, L113, L163-173 · `.planning/phases/01-scaffolding-toolchain/01-CONTEXT.md` L15-31, L55, L58-63 · `.planning/phases/01-scaffolding-toolchain/01-RESEARCH.md` (per-file line refs throughout).
- **Pattern extraction date:** 2026-10-21.
