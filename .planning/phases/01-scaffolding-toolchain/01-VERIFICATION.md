---
phase: 01-scaffolding-toolchain
verified: 2026-10-22T03:51:34Z
status: human_needed
score: 13/13 must-haves verified
covered_files: [".gitattributes", ".github/workflows/ci.yml", ".gitignore", ".planning/PROJECT.md", ".planning/phases/01-scaffolding-toolchain/01-01-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-01-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-02-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-02-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-03-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-03-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-04-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-04-SUMMARY.md", ".planning/research/SPIKE-yamux-snow.md", "Cargo.lock", "Cargo.toml", "README.md", "examples/spike.rs", "rust-toolchain.toml", "rustfmt.toml", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/logging.rs", "src/main.rs", "src/policy.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/profile.rs", "tests/security_policy.rs"]
covered_digest: "v3:sha256:cc0eed3383cc0d808e23c7c2cebfb93e42f5cb458ec5e35c57ebfdb6020d66fc"
behavior_unverified: 0
overrides_applied: 1
overrides:
  - must_have: "tests/cli_surface.rs and tests/security_policy.rs pass locally under cargo test (and cargo test --all-targets is green locally)"
    reason: "This dev machine's host security supervisor SIGKILLs every non-shell-parent spawn of target/debug/pullpipe with a deterministic signature (code=<interrupted>, ExitStatus(unix_wait_status(9)), EMPTY stdout/stderr, zero assertion failures). The USER approved option 2 (local-red / CI-green), recorded in 01-02-SUMMARY.md '## Environment Limitations' and the WINDOWS ledger; the tests were never weakened, renamed, or skipped, and their definitive run is the 3-OS GitHub Actions CI delivered by plan 01-03 (D-06). Every asserted exit code and copy needle was additionally proven against the REAL binary via shell-parent runs (10/10 CLI + 6/6 security-policy per the recorded ledger, re-confirmed 13/13 by this verification pass)."
    accepted_by: "user (option 2, 2026-10-21)"
    accepted_at: "2026-10-21T16:11:41Z"
deferred:
  - truth: "OPS-03's '~500 KiB' binary-size target (REQUIREMENTS.md wording) vs the current 1.6 MiB musl artifact"
    addressed_in: "Phase 5"
    evidence: "Phase 5 goal carries 'final ~500 KiB static musl binaries'; plan 01-03's flagged-assumption disposition records the size as a Phase 5 optimization checkpoint, not a Phase 1 gate (Phase 1 gates on static + stripped + machine-verified link type). Informational — no impact on this phase's status."
human_verification:
  - test: "After the wave-2 push, push the branch to github.com:pfmiles/pullpipe (research A2: the first push activates Actions) and open the Actions run for ci.yml."
    expected: "The 3-OS `check` matrix (ubuntu-latest / macos-latest / windows-latest running `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`) and the `musl-static` ubuntu job (ending in the phrase-asserting `file target/x86_64-unknown-linux-musl/release/pullpipe | grep -q 'statically linked'` gate) are ALL green. This closes the user-approved local-red/CI-green limitation on the two spawn-based suites (01-02-SUMMARY.md ## Environment Limitations)."
    why_human: "Push/UI-owned by design — no local command can run GitHub's runners. Harvested from 01-03-PLAN.md task 2's <verify><human-check> block (Step 8 #3309). Infrastructure/scaffolding phase note: this is the phase's single plan-declared human checkpoint; no artificial manual steps were invented."
---

# Phase 1: Scaffolding & Toolchain Verification Report

**Phase Goal:** A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — three roles in one binary, loopback-default binding, privileged-port rejection, rathole-style musl-static release profile — plus a decision-producing spike that pins yamux for D4 and the Noise pattern constants before M1/M2 commit to them.
**Verified:** 2026-10-22T03:51:34Z
**Status:** human_needed
**Re-verification:** No — initial verification (no previous VERIFICATION.md)

**MVP-mode note (advisory, per user-approved direction):** ROADMAP.md marks this phase `Mode: mvp`, but its goal is a scaffolding/toolchain goal, NOT a user story. `gsd_run query user-story.validate` returns `valid: false`. Per the user-approved direction (established fact #4), standard goal-backward verification was applied against the ROADMAP goal + its 5 success criteria instead of the MVP user-story guard; the User Flow Coverage section is therefore not applicable (no user-flow steps in a toolchain contract). No verdict impact.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1 (OPS-03): `cargo build --release` from the locked release profile (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true`) produces a small static binary | ✓ VERIFIED | `[profile.release]` verified by direct read of Cargo.toml:37-41 and the passing structural test `profile::release_flags` (re-run 2/2 this pass). Host `cargo build --release` re-run this pass → green in 17.64s (`target/release/pullpipe`). The musl target `target/x86_64-unknown-linux-musl/release/pullpipe` (1.6 MiB) re-built this pass with the pinned pair and re-verified `file` → `statically linked, stripped`. |
| 2 | SC2 (OPS-01): One binary dispatches all three roles (`local`/`remote`/`relay`), each with working `--help` and argument validation | ✓ VERIFIED | Source: single `[[bin]]` in Cargo.toml:9-11, `Role` enum in src/cli.rs:62-79, dispatch in src/main.rs:21-31. Shell-parent runs against the REAL binary: all 4 help surfaces exit 0 with each role's D-11 example + SECURITY DEFAULTS copy (local/remote/relay example lines confirmed verbatim); `bogus` subcommand, unknown flag, dangling `--listen`/`--target` (names BOTH flags), relay-without-`--listen`, remote-without-`--connect` → all exit 2 with the locked naming copy. `relay` rejects privileged/non-loopback listens with the identical policy copy. |
| 3 | SC3 (SEC-01): Local binding hard-defaults to `127.0.0.1`; any non-loopback bind requires an explicit option and prints a warning | ✓ VERIFIED | Source: `check_listen` in src/policy.rs:8-39 (`IpAddr::is_loopback()`, refusal without flag, warning naming the address with flag), reachable from BOTH flag and TOML paths via the shared `Config::validate()`. Shell-parent runs: `0.0.0.0:54321` and `[::]:54321` without flag → exit 2 + locked refusal string; with `--allow-non-loopback` → warning line `binding to non-loopback address 0.0.0.0:54323` printed, process confirmed ALIVE after the warning, banner logged, clean SIGINT exit 0. TOML-sourced non-loopback mapping refuses identically. |
| 4 | SC4 (SEC-02): A privileged port (<1024) fails immediately at startup with a clear, actionable error | ✓ VERIFIED | Source ordering is explicit sequencing: `Config::resolve` → `config.validate()` in src/main.rs:23-26 BEFORE `local::run` binds (src/local.rs:20-22); relay validates before bind (src/relay.rs:21-24). Socket-free by construction — `policy::validate_is_io_free` green (re-run 6/6 lib this pass) and policy.rs contains no `TcpListener`/`std::net` tokens. Shell-parent runs: `--listen 127.0.0.1:80` exits 2 immediately with `privileged port 80 (<1024)` and the hint LEADING with the unprivileged remedy (`Choose a port in 1024..=65535`, elevation parenthetical only after). TOML-sourced port-80 mapping fails with the identical copy. |
| 5 | SC5 (criterion 5): The decision-producing spike passes — yamux 0.14.1 half-close→FIN, reset→RST under a tokio glue task with explicit Configuration; snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` + KK reconnect — recorded in PROJECT.md Key Decisions | ✓ VERIFIED | Behavioral evidence: `cargo test --example spike` re-run this pass → 6/6 green (`spike_yamux_half_close_fin_and_reply` B-drains-then-EOF-then-reply-A-reads; `spike_yamux_reset_writezero` EOF-then-`WriteZero`; `spike_noise_xxpsk0_first_contact` 3-message handshake + remote static captured + round-trip; `spike_noise_kk_reconnect` 2-message + `Error::Prereq(RemotePublicKey)` asserted; `spike_u16_be_frame_max` 0x01 0x00 prefix + 65535 round-trip; `spike_deps_are_dev_only`). Explicit `Configuration`: `set_max_num_streams(16)` + `set_max_connection_receive_window(Some(8 MiB))` (spike.rs:86-91). PROJECT.md Key Decisions read directly: D4 Outcome cell = `✓ Good — pinned to yamux 0.14.1 (spike: half-close→FIN, reset→RST observably distinct under tokio; explicit Configuration)` and the Noise-constants row appended immediately below (`✓ Good`). |
| 6 | T6 (01-01, D-01/D-04): With zero mapping flags, mappings resolve from `PULLPIPE_CONFIG` or the XDG default (`~/.config/pullpipe/config.toml`, Windows `%APPDATA%`) and pass through the same `Config::validate()` | ✓ VERIFIED | Source: `Config::resolve` flags-replace-TOML precedence (src/config.rs:65-89), strict `deny_unknown_fields` TOML (src/config.rs:146-162), D-04 path order (src/config.rs:166-188). Unit tests re-run green: `n_mappings_flag_and_toml` (3 flag pairs ordered; 2 TOML entries ordered, mapping[0] = entry 0), `precedence_flags_replace_toml` (flags-only, dangling pair names both flags), `strict_toml_rejects_unknown_field` (file path + line). Shell-parent: `PULLPIPE_CONFIG` → privileged/refusal parity runs (exit 2, identical copy); unset env + absent default file → exit 2 `no config file at … (default path)` resolving via `XDG_CONFIG_HOME` then `HOME/.config`; explicit missing path → exit 1 hard error naming the file. |
| 7 | T7 (01-02 suite truths): The spawn-based behavioral suites (`tests/cli_surface.rs` 2 tests, `tests/security_policy.rs` 5 tests) exist with the mandated names and assert the locked copy | ✓ PASSED (override) | Tests read in full: all 7 mandated test names present with exact-needle assertions (shared REFUSAL/PRIVILEGED/HINT constants, D-11 example lines). Local execution confirmed this pass to fail EXCLUSIVELY with the documented host-supervisor signature (`stdout=""`/`stderr=""`, instant termination — zero assertion output): cli_surface 2/2 + security_policy 5/5. Covered by the accepted override above; definitive run = the 3-OS Actions CI (D-06). Every asserted behavior independently re-proven against the real binary via this pass's shell-parent runs. |
| 8 | T8 (01-03 toolchain pair): `zig version` prints 0.17.0 and cargo-zigbuild 0.23.4 is on the dev machine | ✓ VERIFIED | Re-run this pass: `zig version` → `0.17.0`; `~/.cargo/bin/cargo-zigbuild --version` → `cargo-zigbuild 0.23.4` (the pinned binary; the drifted brew 0.24.0 at `/opt/homebrew/bin` is documented as superseded per the user-authorized substitution in 01-03-SUMMARY.md). |
| 9 | T9 (01-03 musl build): `cargo zigbuild --release --target x86_64-unknown-linux-musl` succeeds and `file` reports `statically linked` | ✓ VERIFIED | Re-run this pass from the current HEAD tree: zigbuild finished green (`release` [optimized] in 15.87s, exit 0); subsequent `file target/x86_64-unknown-linux-musl/release/pullpipe` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped` (1.6 MiB). Never assumed from build success; machine-verified. |
| 10 | T10 (01-03 Windows gate): `cargo check --target x86_64-pc-windows-msvc` succeeds locally | ✓ VERIFIED | Re-run this pass → exit 0 (`dev` profile check clean). The real Windows build rides CI's `windows-latest` runner per D-06. |
| 11 | T11 (01-03 CI shape): ci.yml contains the 3-OS matrix (fmt --check → clippy -D warnings → test --all-targets) plus a musl-static ubuntu job ending in a phrase-asserting `file` gate | ✓ VERIFIED | Read .github/workflows/ci.yml in full: `check` job, matrix `os: [ubuntu-latest, macos-latest, windows-latest]`, `fail-fast: false`, steps exactly `cargo fmt --all -- --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --all-targets`; `musl-static` job with `musl-tools` install and terminal step `file … | grep -q 'statically linked'` (grep LAST in the pipe → a phrase-less artifact fails the job; OPS-03 prohibition honored). |
| 12 | T12 (01-03 local hygiene): `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` green locally, with rustfmt.toml (`newline_style = "Unix"`) and .gitattributes (`* text=auto`) committed | ✓ VERIFIED | Re-run this pass: fmt exit 0 (no diff), clippy exit 0 (no warnings under `-D warnings`). rustfmt.toml and .gitattributes read — each carries exactly the one locked line. (The `cargo test --all-targets` local-green clause of this plan truth is covered by the override above.) |
| 13 | T13 (01-01 manifest + D-08 dev-only): The pinned manifest builds green and yamux/snow/tokio-util/futures/assert_cmd/predicates never enter the normal dependency graph | ✓ VERIFIED | Cargo.toml read: exact pins (`=1.54.0`, `=4.6.7`, `=0.1.44`, `=0.3.23`, `=1.0.229`, `=1.1.8`, `=2.0.21`, `=1.0.104`; dev-only `=0.14.1`, `=0.10.0`, `=0.7.20`, `=0.3.34`, `=2.2.2`, `=3.1.4`) with tokio `io-util` enabled. Re-run this pass: `cargo tree -e normal` → no yamux/snow/tokio-util/futures/assert_cmd/predicates edges (DEV-ONLY-OK); `spike_deps_are_dev_only` test green; debug + host-release + musl builds all green. |

**Score:** 13/13 truths verified (12 ✓ VERIFIED + 1 ✓ PASSED (override); 0 present-but-behavior-unverified)

### Prohibitions (must-NOT checks, plan frontmatter `flagged: true` → disposition at verification)

| # | Requirement | Statement (abridged) | Disposition | Enforcement evidence |
|---|-------------|---------------------|-------------|----------------------|
| P1 | SEC-01 (01-01) | MUST NOT bind non-loopback without a visible stderr warning naming that address — including TOML-sourced mappings | NOT VIOLATED | Every listen (flags AND TOML) flows through `check_listen`/`Config::validate()`; without the flag → refusal; with it → `tracing::warn!("binding to non-loopback address {listen} …")` naming the address. Test-enforced by `policy::loopback_range_ok` (green) and `security_policy::{refuses_non_loopback, warns_then_binds_non_loopback}` (CI-definitive per override); warning path independently re-proven this pass via shell-parent live-bind run. |
| P2 | SEC-02 (01-01) | MUST NOT lead the privileged-port error copy with elevation as the remedy | NOT VIOLATED | Locked copy confirmed verbatim this pass at runtime: `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` — unprivileged choice leads, elevation only parenthetical. Test-enforced by `security_policy::rejects_privileged_port` (asserts the hint). |
| P3 | OPS-01 (01-01) | MUST NOT ship per-role executables or omit any role from `pullpipe --help`; each role with an English usage example | NOT VIOLATED | Single `[[bin]]` target in Cargo.toml; `pullpipe --help` lists all three roles with EXAMPLES + SECURITY DEFAULTS (shell-parent verified, exit 0); per-role `after_help` examples verified verbatim on all three role help surfaces. Test-enforced by `cli_surface::help_per_role` (CI-definitive). |
| P4 | SEC-02 (01-02) | MUST NOT let the TOML path diverge from the CLI path in error behavior | NOT VIOLATED | Shell-parent parity runs this pass: flags-path and `PULLPIPE_CONFIG`-path privileged (port 80) and non-loopback mappings produce byte-identical error copy and exit 2. Test-enforced by `security_policy::{rejects_privileged_port_toml, rejects_non_loopback_toml}` (CI-definitive). |
| P5 | OPS-03 (01-03) | MUST NOT certify the Linux artifact as static on build success alone — CI must `file`-gate `statically linked` | NOT VIOLATED | ci.yml:28: `file target/x86_64-unknown-linux-musl/release/pullpipe \| grep -q 'statically linked'` — grep is the terminal pipeline element, so a phrase-less artifact fails the job. Artifact additionally re-verified locally this pass. |
| P6 | OPS-01 (01-04) | MUST NOT let spike findings leak into PROJECT.md as prose — Key Decisions receives only the locked sentences | NOT VIOLATED (LLM judgment, evidence-backed) | PROJECT.md Key Decisions read: exactly one Outcome cell flipped (D4) + exactly one appended row (Noise constants); all other rows/cells untouched (`— Pending` preserved). Matches 01-04-SUMMARY's recorded scoped-`git diff` (1 cell + 1 row). Notes: provenance is a diff-scope judgment, not a machine test — non-authoritative verifier verdict. |
| P7 | — (01-04 prohibition identical to P6) | (duplicate row: 01-04 prohibitions list contains one entry, SEC-01/OPS-01-focused statements covered above) | NOT VIOLATED | See P6 / P3. |

All 7 prohibition entries were authored `status: unverified / flagged: true` at plan time; at verification every one has enforcement evidence (5 test-enforced, 2 artifact/judgment-backed). None is dispositioned UNVERIFIED, so no fail-closed prohibition flag feeds the decision tree. Verdict is the autonomous LLM-judge disposition; items P6 (and the judgment-backed half of P5) are flagged `LLM judgment — human review recommended` for the developer's awareness (non-blocking; they ride the human checkpoint below, which the phase routes to anyway).

### Required Artifacts

`gsd_run query verify.artifacts` on all four PLAN files: **17/17 all_passed** (existence + locked contains/exports patterns), then read in full for substance and wiring.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml`, `Cargo.lock` | Pinned manifest, dev-only spike crates, release profile | ✓ VERIFIED | Read; exact pins, single bin, D-08 dev-deps, `[profile.release]` flags; lockfile tracked (binary crate). |
| `rust-toolchain.toml` | MSRV pin | ✓ VERIFIED | `channel = "1.85"` (+rustfmt/clippy); active `rustc 1.85.1` honored. |
| `.gitignore` | `/target` (+orchestrator-declared lock line) | ✓ VERIFIED | Read. |
| `src/cli.rs` | clap derive three-role surface + TargetAddr | ✓ VERIFIED | Read; D-11 after_help per role, TargetAddr string-host parser, PULLPIPE_CONFIG env. WIRED via `main.rs`/`config.rs`. |
| `src/config.rs` | Mapping model + D-01/D-04 resolution | ✓ VERIFIED | Read; N-capable MappingSet, strict TOML, ConfigError Usage/Runtime split. WIRED via `main.rs` (`Config::resolve` called at dispatch). |
| `src/policy.rs` | Pure pre-bind SEC-01/SEC-02 validation | ✓ VERIFIED | Read; `pub fn validate` exported, socket-free, locked copy. WIRED via `main.rs` (`config.validate()`) and `relay.rs` (`args.validate()`). |
| `src/logging.rs` | tracing init to stderr, TTY ANSI | ✓ VERIFIED | Read; EnvFilter fallback `info`, stderr writer, TTY-gated ANSI. WIRED via `main.rs:9`. |
| `src/main.rs` | parse, resolve, dispatch, exit-code split | ✓ VERIFIED | Read; usage→2 / runtime→1 via `is_usage()`. |
| `src/local.rs` / `src/remote.rs` / `src/relay.rs` | Role skeletons: validate→bind/hold→SIGINT 0 | ✓ VERIFIED | Read all three; local/relay bind mapping #0 with banner; remote validates `--connect` and holds; all exit 0 with shutdown line (exercised this pass). |
| `src/lib.rs` | Module facade | ✓ VERIFIED | Read; exports all 7 modules. |
| `tests/cli_surface.rs` | assert_cmd behavioral tests of the CLI contract | ✓ VERIFIED | Read; 2 named tests, 4 help + 6 usage-error invocations pinned with shared constants; spawns the real binary via `cargo_bin!`. Local run env-limited (override). |
| `tests/security_policy.rs` | SEC-01/SEC-02 startup tests, CLI+TOML parity | ✓ VERIFIED | Read; 5 named tests incl. bounded-wait alive-proof. Local run env-limited (override). |
| `tests/profile.rs` | `profile::release_flags` + unwind proof | ✓ VERIFIED | Read; structural toml assertions + `catch_unwind` proof; re-run 2/2 green. |
| `examples/spike.rs` | Rerunnable spike; every `#[test]` is the D4/Noise evidence | ✓ VERIFIED | Read (582 lines); 6 tests incl. explicit Configuration and dev-only parse; re-run 6/6 green. WIRED via examples target (dev-deps) — not linked by the release binary (`cargo tree -e normal` clean). |
| `.planning/research/SPIKE-yamux-snow.md` | Standalone spike report (D-07) | ✓ VERIFIED | Read/grep; per-test evidence table, both locked pattern strings, Phase 3/4 recommendations, no-formal-audit caveat. |
| `.planning/PROJECT.md` | Key Decisions D4 pin + Noise row | ✓ VERIFIED | Read; D4 Outcome cell pinned, Noise-constants row appended, nothing else touched. |
| `.github/workflows/ci.yml`, `README.md`, `rustfmt.toml`, `.gitattributes` | CI baseline, build-matrix docs, hygiene files | ✓ VERIFIED | All read; shape gate lines confirmed; README carries the three proven commands and pinned-pair verification. |

### Key Link Verification

`gsd_run query verify.key-links` on all four PLAN files: **8/8 all_verified**.

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| `src/main.rs` | `src/config.rs` | `Config::validate()` before any role run (flags+TOML) | ✓ WIRED | Pattern found; confirmed in source (main.rs:23-26). |
| `src/local.rs` | `src/policy.rs` | bind only after validation cleared mapping #0 | ✓ WIRED | `validate()` in main precedes `local::run`; bind at local.rs:20. |
| `Cargo.toml` | `examples/spike.rs` | dev-deps + tokio `io-util` provide every spike API | ✓ WIRED | Manifest read; spike.rs compiles/uses duplex/split/compat/poll_fn (6/6 tests). |
| `tests/cli_surface.rs` | `src/cli.rs` | assert_cmd spawns the real binary | ✓ WIRED | `cargo_bin!("pullpipe")` + locked copy assertions read. |
| `tests/security_policy.rs` | `src/policy.rs` | identical locked copy on both surfaces | ✓ WIRED | Shared REFUSAL/PRIVILEGED/HINT constants match policy.rs strings byte-for-byte. |
| `.github/workflows/ci.yml` | `Cargo.toml` | CI runs the release profile + full suite on 3 OSes | ✓ WIRED | Pattern found in target; ci.yml executes the repo's cargo gates + musl-static file gate. |
| `examples/spike.rs` | `Cargo.toml` | dev-dependencies only (D-08) | ✓ WIRED | `spike_deps_are_dev_only` green + `cargo tree -e normal` clean (this pass). |
| `.planning/research/SPIKE-yamux-snow.md` | `.planning/PROJECT.md` | report records findings; PROJECT.md gets only locked sentences | ✓ WIRED | Target referenced; scoped update verified. |

### Data-Flow Trace (Level 4)

**N/A — not applicable.** This is a CLI/scaffolding crate, not a UI app: no components render dynamic data, no API routes return query-backed payloads. The one "rendered" surface is CLI help/error/log text, traced above at the string-copy level (locked bytes reproduced verbatim and asserted by tests + this pass's shell runs). Per the verification contract, render/data-flow checks are applied only where meaningful and are marked N/A here.

### Behavioral Spot-Checks

All run by this verifier via **shell-parent spawns of the REAL binary** (`target/debug/pullpipe`, rebuilt green against HEAD first); each completed in well under 10s.

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Privileged-port rejection (SEC-02) | `pullpipe local --listen 127.0.0.1:80 --target db.internal:5432` | exit 2; `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` | ✓ PASS |
| Non-loopback refusal (SEC-01) | `pullpipe local --listen 0.0.0.0:54321 …` / `[::]:54321` | exit 2; `refusing to bind …: non-loopback listen addresses require --allow-non-loopback (pullpipe defaults to loopback-only binding — SEC-01)` | ✓ PASS |
| Top-level + per-role help (OPS-01, D-11) | `pullpipe {,--local,--remote,--relay} --help` | all exit 0; all three roles listed; each role's example line + SECURITY DEFAULTS + `--allow-non-loopback` + `1024` present | ✓ PASS |
| Unknown subcommand / flag | `pullpipe bogus` / `pullpipe local --nope` | exit 2; stderr names the token | ✓ PASS |
| Dangling mapping flags | `pullpipe local --listen 127.0.0.1:54321` | exit 2; stderr names BOTH `` `--listen` `` and `` `--target` `` | ✓ PASS |
| Missing role arguments | `pullpipe relay` / `pullpipe remote` | exit 2; stderr names `--listen` / `--connect` | ✓ PASS |
| Loopback bind, banner, SIGINT (D-10) | `pullpipe local --listen 127.0.0.1:54321 …` → SIGINT | banner `listening on 127.0.0.1:54321 -> db.internal:5432` on stderr; `received signal, shutting down`; exit 0 | ✓ PASS |
| Relay bind, banner, SIGINT | `pullpipe relay --listen 127.0.0.1:54322` → SIGINT | `relay listening on …` + shutdown line; exit 0 | ✓ PASS |
| Remote `--connect` hold | `pullpipe remote --connect 127.0.0.1:9000` → SIGINT | `remote role started (connect target 127.0.0.1:9000); waiting for Ctrl-C` + shutdown line; exit 0 | ✓ PASS |
| Warn-then-bind alive proof (SEC-01) | `pullpipe local --allow-non-loopback --listen 0.0.0.0:54323 …` | warning naming `0.0.0.0:54323`; process ALIVE after warning; banner logged; SIGINT exit 0 | ✓ PASS |
| TOML parity — privileged (SEC-02) | `PULLPIPE_CONFIG=<tmp toml with 127.0.0.1:80> pullpipe local` | exit 2; byte-identical privileged copy | ✓ PASS |
| TOML parity — non-loopback (SEC-01) | `PULLPIPE_CONFIG=<tmp toml with 0.0.0.0> pullpipe local` | exit 2; identical refusal copy | ✓ PASS |
| D-04 default path, file absent | `HOME=/tmp/…; XDG_CONFIG_HOME unset/ set` (PULLPIPE_CONFIG unset) | exit 2; `no config file at <xdg or ~/pullpipe/config.toml> (default path); provide …` — resolves XDG_CONFIG_HOME then HOME/.config | ✓ PASS |
| D-04 explicit missing path | `PULLPIPE_CONFIG=/tmp/does-not-exist.toml pullpipe local` | exit 1 (Runtime); `failed to read config file …` naming the path | ✓ PASS |
| Relay policy parity | `pullpipe relay --listen 127.0.0.1:80` / `--listen 0.0.0.0:54322` | exit 2 with the identical privileged/refusal copy | ✓ PASS |
| N-capable single execution (D-03) | `pullpipe local --listen …:54325 --listen …:54326 --target … ×2` → SIGINT | `configured with 2 mappings; executing mapping 1` + banner; exit 0 | ✓ PASS |
| Stdout reserved (D-10) | bind run with stdout captured separately | stdout EMPTY, all logs on stderr | ✓ PASS |
| Dev-only graph (D-08) | `cargo tree -e normal` | no yamux/snow/tokio-util/futures/assert_cmd/predicates edges | ✓ PASS |
| In-process suites | `cargo test --lib` (6/6), `--test profile` (2/2), `--example spike` (6/6) | all green, run once each | ✓ PASS |
| Spawn-based suites (env limitation) | `cargo test --test cli_surface` / `--test security_policy` | fail with empty stdout/stderr, instant kill — the documented host-supervisor signature only; zero assertion failures (override; CI definitive) | ✓ PASS (override) |

### Probe Execution

**N/A — no probes declared.** Conventional `scripts/*/tests/probe-*.sh` probe discovery returned nothing; grep of all PLAN/SUMMARY files for probe declarations returned nothing. The phase's verification is carried by cargo tests, CI gates, and this pass's spot-checks instead.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ---------- | ----------- | ------ | -------- |
| OPS-01 | 01-01, 01-02 | Single binary, three roles via CLI, `--help` + argument validation | ✓ SATISFIED | Truths 2, 6, 13; artifacts src/cli.rs+main.rs+role files; tests/cli_surface.rs (CI-definitive); 17/17 artifacts + 8/8 links; shell-parent runs 3-7, 16. |
| SEC-01 | 01-01, 01-02 | Loopback hard default; explicit option + warning for non-loopback | ✓ SATISFIED | Truth 3; policy.rs pure validation on both surfaces; security_policy tests incl. alive-proof (CI-definitive); shell-parent runs 2, 9, 11, 15. |
| SEC-02 | 01-01, 01-02 | Privileged port (<1024) fails immediately with clear, actionable error | ✓ SATISFIED | Truth 4; pre-bind validation, socket-free by construction; shell-parent runs 1, 11, 15; toml parity. |
| OPS-03 | 01-02, 01-03, 01-04 | Static musl single binary; panic=abort, lto, strip release profile | ✓ SATISFIED | Truths 1, 8-12; profile::release_flags 2/2; zigbuild re-run + `file` static; ci.yml musl-static file gate; spike 6/6 as cross-platform evidence. |

**Orphaned requirement IDs: NONE.** REQUIREMENTS.md maps exactly SEC-01, SEC-02, OPS-01, OPS-03 to Phase 1 (all marked Complete), and the union of the four PLAN frontmatter `requirements:` fields is exactly the same set {OPS-01, SEC-01, SEC-02, OPS-03}. No ID mapped to Phase 1 is missing from the plans, and no plan declares an ID foreign to the traceability table.

### Decision Coverage (verify_decisions gate, non-blocking)

`gsd_run query check.decision-coverage-verify` on 01-CONTEXT.md: **11/11 trackable decisions honored**, 0 not_honored, blocking: false. Handler message: "All trackable CONTEXT.md decisions are honored by shipped artifacts." D-01 through D-11 are each reflected in the shipped code/docs (flag/TOML dual surface; repeatable pairs; N-capable single execution; XDG/PULLPIPE_CONFIG; 3-machine/3-OS matrix + CI; rerunnable spike + report; dev-only deps; English copy; stderr logging; per-role help examples).

### Test Quality Audit (audit_test_quality gate)

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/cli_surface.rs | OPS-01 | 2/2 named tests, 10 invocations | none | none | Value (exact exit codes + locked strings) | PASS |
| tests/security_policy.rs | SEC-01, SEC-02 | 5/5 named tests | none | none | Behavioral (spawn, bounded stderr wait, alive-then-kill) | PASS |
| tests/profile.rs | OPS-03 | 2/2 named tests | none | none | Value (structural toml types) | PASS |
| src/config.rs / src/policy.rs (in-module) | OPS-01, SEC-01, SEC-02 | 6/6 | none | none | Value (models, purity, idempotence) | PASS |
| examples/spike.rs | OPS-03 / criterion 5 | 6/6 | none | none | Behavioral (FIN/RST distinction, handshakes, wire bytes) | PASS |

Disabled tests: 0. Circular expected-value generation: 0 (all assertions compare against locked literals or the real binary's own output — `profile::release_flags` parses the manifest, which is configuration under test, not system-generated output). The two deliberate `panic!`s are functional components of two tests (unwind proof; early-exit detection). No BLOCKER, no WARNING from this gate.

### Anti-Patterns Found

Debt-marker gate (`TBD`/`FIXME`/`XXX` in phase-modified files): **0 matches → no BLOCKER.** Warning-level patterns (TODO/HACK/PLACEHOLDER/"coming soon"/"not yet implemented"/"placeholder"): 0 matches. Empty-implementation scan: only `Ok(_) => {}` in tests/security_policy.rs:131 (legitimate channel-line skip arm) and examples/spike.rs:101 (deliberate drop of an unused inbound stream) — neither is a stub path flowing to user-visible output. `eprintln!` in src/main.rs:13 is the documented error-reporting channel (not console-log-only stubbing). Hardcoded-empty-value scan: 0. `unimplemented!`/`todo!` macros: 0.

Cross-referenced review findings (01-REVIEW.md, committed 0fdd2ce — not re-litigated; disposition record 01-REVIEW-DISPOSITION.md keeps all 7 OPEN):

| File | Finding | Severity | Verifier disposition |
| ---- | ------- | -------- | -------------------- |
| src/config.rs:66-89 | WR-01: `--allow-non-loopback` silently ignored on the TOML path | ⚠️ warning | Recorded, already dispositioned open. Fails CLOSED (refusal remains), so SEC-01's must-NOT holds; UX-follow-up only. No verdict impact. |
| src/local.rs:27-35 (+relay/remote seams) | WR-02: Ctrl-C arms swallow signal-registration errors | ⚠️ warning | Recorded, open. Tokio-documented edge (Windows-without-console); does not falsify any must-have truth on the exercised paths. No verdict impact. |
| Cargo.toml, ci.yml, spike.rs, cli.rs | IN-01..IN-05 info items (anyhow unused; clippy `--all-features`; frame_write truncation; empty-host parse; never_loop seams) | ℹ️ info | Recorded. All are forward-phase hygiene notes; IN-05 seams are plan-mandated Phase-2 groundwork. No verdict impact. |

### Human Verification Required

#### 1. GitHub Actions first push: 3-OS `check` matrix + `musl-static` job all green

**Test:** After the wave-2 push, push the branch to github.com:pfmiles/pullpipe (research A2: the first push activates Actions) and open the Actions run for `ci.yml`.
**Expected:** The 3-OS `check` matrix (ubuntu-latest / macos-latest / windows-latest running `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets`) and the `musl-static` ubuntu job (ending in the phrase-asserting `file … | grep -q 'statically linked'` gate) are ALL green.
**Why human:** Push/UI-owned by design — no local command can run GitHub's runners; this is the definitive run of the two spawn-based suites (local-red/CI-green per the user-approved limitation) and the OPS-03 recurring staticness gate. Harvested from 01-03-PLAN.md task 2's `<verify><human-check>` block.

*(Infrastructure/foundation scoping: this is a scaffolding/toolchain phase — the single human item above is the plan-declared checkpoint, not an invented manual step. All other acceptance criteria were verified programmatically this pass: 13/13 truths, 17/17 artifacts, 8/8 key links, fmt/clippy/test gates, and 20 shell-parent spot-checks.)*

### Gaps Summary

**No gaps found.** Every roadmap success criterion and every plan-frontmatter must-have resolves to VERIFIED or PASSED (override); no artifact is missing/stubbed/orphaned; no key link is broken; the debt-marker gate is clean; decision coverage is 11/11. The one deferred item (the ~500 KiB size checkpoint) is explicitly carried by Phase 5's roadmap goal and the plan-01-03 disposition, so it is not actionable at this phase. Status is `human_needed` solely because the phase's own plan declares one push/UI-owned human checkpoint (the Actions run confirmation), which is the correct contract outcome per established fact #5.

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | OPS-03's "~500 KiB" size target vs the current 1.6 MiB musl artifact | Phase 5 | Phase 5 goal: "final ~500 KiB static musl binaries"; plan 01-03 flagged-assumption disposition: size is a Phase 5 optimization checkpoint, not a Phase 1 gate. |

---

_Verified: 2026-10-22T03:51:34Z_
_Verifier: Claude (gsd-verifier)_