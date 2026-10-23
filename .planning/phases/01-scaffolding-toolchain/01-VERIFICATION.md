---
phase: 01-scaffolding-toolchain
verified: 2026-10-23T03:40:58Z
status: passed
score: 13/13 must-haves verified
covered_files: [".gitattributes", ".github/workflows/ci.yml", ".gitignore", ".planning/PROJECT.md", ".planning/phases/01-scaffolding-toolchain/01-01-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-01-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-02-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-02-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-03-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-03-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-04-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-04-SUMMARY.md", ".planning/research/SPIKE-yamux-snow.md", "Cargo.lock", "Cargo.toml", "README.md", "examples/spike.rs", "rust-toolchain.toml", "rustfmt.toml", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/logging.rs", "src/main.rs", "src/policy.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/profile.rs", "tests/security_policy.rs"]
covered_digest: "v3:sha256:6068323a334019b0238978e187252c1e634ed2645c91637e2cb1d5744570e485"
behavior_unverified: 0
overrides_applied: 1
overrides:
  - must_have: "tests/cli_surface.rs and tests/security_policy.rs pass locally under cargo test (and cargo test --all-targets is green locally)"
    reason: "This dev machine's host security supervisor SIGKILLs every non-shell-parent spawn of target/debug/pullpipe with a deterministic signature (code=<interrupted>, ExitStatus(unix_wait_status(9)), EMPTY stdout/stderr, zero assertion failures). The USER approved option 2 (local-red / CI-green), recorded in 01-02-SUMMARY.md '## Environment Limitations' and the WINDOWS ledger; the tests were never weakened, renamed, or skipped, and their definitive run is the 3-OS GitHub Actions CI delivered by plan 01-03 (D-06). Every asserted exit code and copy needle was additionally proven against the REAL binary via shell-parent runs (10/10 CLI + 6/6 security-policy per the recorded ledger, re-confirmed 13/13 by this verification pass)."
    accepted_by: "user (option 2, 2026-10-21)"
    accepted_at: "2026-10-21T16:11:41Z"
re_verification:
  previous_status: human_needed
  previous_score: 13/13
  gaps_closed:
    - "Plan-declared human check (01-03-PLAN task 2) — push to github.com:pfmiles/pullpipe and confirm the 3-OS check matrix + musl-static job all green: PERFORMED AND CONFIRMED by the user on 2026-10-23. 01-UAT.md is complete (1 test, result: passed; recorded in commit 5e6163e) with evidence 'User confirmed all four CI legs green after the ci-fix round… closing the local-red/CI-green limitation'. The check's expected outcome is human-confirmed, so it is admissible evidence for the CI truths and no open human-verification item remains."
    - "Stale-window coverage: the two CI-fix deltas that made the previous report stale (.gitattributes gained `eol=lf`; ci.yml gained an explicit rustup-target-add step and its musl file-gate widened to `statically linked|static-pie linked` — commits dbf8108/91a7aee) are now inside the covered set and were re-verified in this pass against the current tree (truths T11/T12 re-keyed to ci.yml lines 1-29 and .gitattributes line 1)."
  gaps_remaining: []
  regressions: []
deferred:
  - truth: "OPS-03's '~500 KiB' binary-size target (REQUIREMENTS.md wording) vs the current 1.6 MiB musl artifact"
    addressed_in: "Phase 5"
    evidence: "Phase 5 goal carries 'final ~500 KiB static musl binaries'; plan 01-03's flagged-assumption disposition records the size as a Phase 5 optimization checkpoint, not a Phase 1 gate (Phase 1 gates on static + stripped + machine-verified link type). Informational — no impact on this phase's status."
advisory:
  - finding: "The musl-static CI gate (91a7aee) accepts `static-pie linked` alongside `statically linked` — an artifact whose `file` output is static-pie would pass the job although the plan-literal phrase 'statically linked' is absent."
    category: security
    reason: "Judgment-tier evaluation of the OPS-03 prohibition: both accepted alternatives assert a STATIC link type (static-pie is file's wording for a static PIE binary, which is still statically linked); a dynamically-linked artifact matches neither alternative, grep remains the terminal pipeline element, so a phrase-less/dynamic artifact still fails the job — the prohibition's stated purpose ('a dynamically-linked artifact can never ship under a static claim') is preserved. The widening is the user-authored CI fix that produced the user-confirmed all-green run, so the judgment is human-resolved. The locally rebuilt artifact still reports 'statically linked, stripped'."
    evidence_status: "no failing test; judged against prohibition rationale + user resolution (01-UAT.md, 2026-10-23)"
---

# Phase 1: Scaffolding & Toolchain Verification Report

**Phase Goal:** A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — three roles in one binary, loopback-default binding, privileged-port rejection, rathole-style musl-static release profile — plus a decision-producing spike that pins yamux for D4 and the Noise pattern constants before M1/M2 commit to them.
**Verified:** 2026-10-23T03:40:58Z
**Status:** passed
**Re-verification:** Yes — regeneration after the previous report (`human_needed`, 13/13) went stale on the two CI-fix commits; the sole plan-declared human check was meanwhile performed and confirmed by the user (01-UAT.md item 1 passed, 2026-10-23), leaving no open human items.

**MVP-mode note (advisory, per user-approved direction):** ROADMAP.md marks this phase `Mode: mvp`, but its goal is a scaffolding/toolchain goal, NOT a user story. `gsd_run query user-story.validate` returns `valid: false` (re-confirmed this pass). Per the user-approved direction recorded in the previous report, standard goal-backward verification was applied against the ROADMAP goal + its 5 success criteria instead of the MVP user-story guard; the User Flow Coverage section is therefore not applicable. No verdict impact.

## Goal Achievement

### Observable Truths

All 13 truths from the previous report's Goal Achievement table were re-verified against the CURRENT tree this pass. The only covered files that changed since the previous fingerprint are `.github/workflows/ci.yml` and `.gitattributes` (commits dbf8108/91a7aee — see Stale-Window Delta Review); every other covered file is byte-identical (confirmed via `git log --since` over the stale window), and all machine checks were re-run anyway.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1 (OPS-03): `cargo build --release` from the locked release profile (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true`) produces a small static binary | ✓ VERIFIED | `[profile.release]` verified by direct re-read of Cargo.toml:37-41; `profile::release_flags` re-run green (2/2, `cargo test --test profile` this pass). `cargo build --release` re-run this pass → exit 0. The musl target re-built this pass from the current tree (`~/.cargo/bin/cargo-zigbuild zigbuild --release --target x86_64-unknown-linux-musl`, finished in 15.75s, exit 0) and re-verified `file` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped` (1,687,384 bytes ≈ 1.6 MiB). |
| 2 | SC2 (OPS-01): One binary dispatches all three roles (`local`/`remote`/`relay`), each with working `--help` and argument validation | ✓ VERIFIED | Source re-read: single `[[bin]]` in Cargo.toml:9-11, `Role` enum in src/cli.rs:62-79, dispatch in src/main.rs:21-31. Shell-parent runs against the REAL binary this pass: all 4 help surfaces exit 0, each carrying its D-11 example line + SECURITY DEFAULTS copy (verified per-role verbatim); `bogus` subcommand, unknown flag, dangling `--listen`/`--target` (names BOTH flags), relay-without-`--listen`, remote-without-`--connect` → all exit 2 naming the token. `relay` rejects privileged/non-loopback listens with the identical policy copy. |
| 3 | SC3 (SEC-01): Local binding hard-defaults to `127.0.0.1`; any non-loopback bind requires an explicit option and prints a warning | ✓ VERIFIED | Source re-read: `check_listen` in src/policy.rs:8-39 (`IpAddr::is_loopback()`, refusal without flag, warning naming the address with flag), reachable from BOTH flag and TOML paths via the shared `Config::validate()` (policy.rs:41-49) and `RelayArgs::validate()` (policy.rs:51-59). Shell-parent runs this pass: `0.0.0.0:54321` and `[::]:54321` without flag → exit 2 + locked refusal string; with `--allow-non-loopback` → warning line `binding to non-loopback address 0.0.0.0:54333 …` printed, process confirmed ALIVE after the warning, banner logged, clean SIGINT exit 0. TOML-sourced non-loopback mapping refuses identically. |
| 4 | SC4 (SEC-02): A privileged port (<1024) fails immediately at startup with a clear, actionable error | ✓ VERIFIED | Source ordering is explicit sequencing: `Config::resolve` → `config.validate()` in src/main.rs:23-25 BEFORE `local::run` binds (src/local.rs:20-21); relay validates before bind (src/relay.rs:21-22). Socket-free by construction — `policy::validate_is_io_free` green (lib suite 6/6 this pass); policy.rs re-read contains no `TcpListener`/`std::net` tokens. Shell-parent run: `--listen 127.0.0.1:80` exits 2 immediately with `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` — unprivileged remedy leads, elevation only parenthetical. TOML-sourced port-80 mapping fails with the identical copy. |
| 5 | SC5 (criterion 5): The decision-producing spike passes — yamux 0.14.1 half-close→FIN, reset→RST under a tokio glue task with explicit Configuration; snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` + KK reconnect — recorded in PROJECT.md Key Decisions | ✓ VERIFIED | Behavioral evidence: `cargo test --example spike` re-run this pass → 6/6 green (`spike_yamux_half_close_fin_and_reply`, `spike_yamux_reset_writezero`, `spike_deps_are_dev_only`, `spike_noise_xxpsk0_first_contact`, `spike_noise_kk_reconnect`, `spike_u16_be_frame_max` — names re-listed this pass). Explicit `Configuration`: `set_max_num_streams(16)` + `set_max_connection_receive_window(Some(8 MiB))` (spike.rs:88-89). PROJECT.md Key Decisions re-read: D4 Outcome cell (line 61) = `✓ Good — pinned to yamux 0.14.1 (spike: half-close→FIN, reset→RST observably distinct under tokio; explicit Configuration)` and the Noise-constants row appended immediately below (line 62) = `✓ Good`. |
| 6 | T6 (01-01, D-01/D-04): With zero mapping flags, mappings resolve from `PULLPIPE_CONFIG` or the XDG default (`~/.config/pullpipe/config.toml`, Windows `%APPDATA%`) and pass through the same `Config::validate()` | ✓ VERIFIED | Source re-read: `Config::resolve` flags-replace-TOML precedence (src/config.rs:65-89), strict `deny_unknown_fields` TOML (config.rs:148-162), D-04 path order (config.rs:166-188). Unit tests re-run green (in lib 6/6): `n_mappings_flag_and_toml`, `precedence_flags_replace_toml`, `strict_toml_rejects_unknown_field`, `loopback_range_ok`, `validate_is_io_free`, `port_zero_rejected`. Shell-parent this pass: `PULLPIPE_CONFIG` → privileged/refusal parity runs (exit 2, identical copy); unset env + absent default file → exit 2 `no config file at … (default path)` resolving `XDG_CONFIG_HOME` then `HOME/.config` (both variants run); explicit missing path → exit 1 `failed to read config file …` naming the file. |
| 7 | T7 (01-02 suite truths): The spawn-based behavioral suites (`tests/cli_surface.rs` 2 tests, `tests/security_policy.rs` 5 tests) exist with the mandated names and assert the locked copy | ✓ PASSED (override) | Tests re-read in full this pass: all mandated test names present with exact-needle assertions (shared REFUSAL/PRIVILEGED/HINT constants, D-11 example lines, bounded-wait alive-proof). Local execution re-confirmed this pass to fail EXCLUSIVELY with the documented host-supervisor signature (`code=<interrupted>`, `stdout=""`/`stderr=""` 2/2; `ExitStatus(unix_wait_status(9))`, 5/5 — zero assertion failures). Covered by the accepted override (carried forward verbatim in frontmatter). NEW this pass: the definitive run is no longer pending — the user confirmed the 3-OS Actions CI (which runs `cargo test --all-targets` including both suites) ALL GREEN on 2026-10-23 (01-UAT.md item 1 passed, commit 5e6163e), closing the local-red/CI-green limitation. Every asserted behavior independently re-proven against the real binary via this pass's 31 shell-parent runs. |
| 8 | T8 (01-03 toolchain pair): `zig version` prints 0.17.0 and cargo-zigbuild 0.23.4 is on the dev machine | ✓ VERIFIED | Re-run this pass: `zig version` → `0.17.0`; `~/.cargo/bin/cargo-zigbuild --version` → `cargo-zigbuild 0.23.4` (the pinned binary; the drifted brew 0.24.0 remains superseded per the user-authorized substitution in 01-03-SUMMARY.md). |
| 9 | T9 (01-03 musl build): `cargo zigbuild --release --target x86_64-unknown-linux-musl` succeeds and `file` reports `statically linked` | ✓ VERIFIED | Re-run this pass from the current HEAD tree: zigbuild finished green (`release` [optimized] in 15.75s, exit 0); subsequent `file target/x86_64-unknown-linux-musl/release/pullpipe` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped` (1.6 MiB). Never assumed from build success; machine-verified. |
| 10 | T10 (01-03 Windows gate): `cargo check --target x86_64-pc-windows-msvc` succeeds locally | ✓ VERIFIED | Re-run this pass → exit 0 (finished in 0.28s). The real Windows build rides CI's `windows-latest` runner per D-06 — now user-confirmed green via the Actions run (01-UAT.md). |
| 11 | T11 (01-03 CI shape): ci.yml contains the 3-OS matrix (fmt --check → clippy -D warnings → test --all-targets) plus a musl-static ubuntu job ending in a phrase-asserting `file` gate | ✓ VERIFIED | Re-read .github/workflows/ci.yml in full at the CURRENT state (lines 1-29): `check` job, matrix `os: [ubuntu-latest, macos-latest, windows-latest]`, `fail-fast: false`, steps exactly `cargo fmt --all -- --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --all-targets`; `musl-static` job with `targets: x86_64-unknown-linux-musl` (line 25), an explicit `rustup target add x86_64-unknown-linux-musl` step (line 26, the dbf8108 fix), `musl-tools` install (line 27), the release musl build (line 28), and the terminal step `file target/x86_64-unknown-linux-musl/release/pullpipe \| grep -qE 'statically linked\|static-pie linked'` (line 29) — grep LAST in the pipe, so a dynamically-linked or phrase-less artifact fails the job (OPS-03 prohibition intent honored under the widened wording; see Prohibitions P5 + Advisory). User-confirmed ALL GREEN on the real Actions run (01-UAT.md, 2026-10-23). |
| 12 | T12 (01-03 local hygiene): `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` green locally, with rustfmt.toml (`newline_style = "Unix"`) and .gitattributes (text normalization) committed | ✓ VERIFIED | Re-run this pass: fmt exit 0 (no diff), clippy exit 0 (no warnings under `-D warnings`). rustfmt.toml re-read — exactly the one locked line. .gitattributes re-read at the CURRENT state: `* text=auto eol=lf` (dbf8108 added the `eol=lf` pin) — still contains the mandated `* text=auto`, same Windows LF-determinism intent, applied by the user to fix the windows fmt leg. (The `cargo test --all-targets` local-green clause of this plan truth is covered by the override above.) |
| 13 | T13 (01-01 manifest + D-08 dev-only): The pinned manifest builds green and yamux/snow/tokio-util/futures/assert_cmd/predicates never enter the normal dependency graph | ✓ VERIFIED | Cargo.toml re-read: exact pins (`=1.54.0`, `=4.6.7`, `=0.1.44`, `=0.3.23`, `=1.0.229`, `=1.1.8`, `=2.0.21`, `=1.0.104`; dev-only `=0.14.1`, `=0.10.0`, `=0.7.20`, `=0.3.34`, `=2.2.2`, `=3.1.4`) with tokio `io-util` enabled. Re-run this pass: `cargo tree -e normal` → DEV-ONLY-OK (no yamux/snow/tokio-util/futures/assert_cmd/predicates edges); `spike_deps_are_dev_only` green (in spike 6/6); debug + host-release + musl builds all green this pass. |

**Score:** 13/13 truths verified (12 ✓ VERIFIED + 1 ✓ PASSED (override); 0 present-but-behavior-unverified)

### Prohibitions (must-NOT checks, plan frontmatter `flagged: true` → disposition at verification)

| # | Requirement | Statement (abridged) | Disposition | Enforcement evidence |
|---|-------------|---------------------|-------------|----------------------|
| P1 | SEC-01 (01-01) | MUST NOT bind non-loopback without a visible stderr warning naming that address — including TOML-sourced mappings | NOT VIOLATED | Every listen (flags AND TOML) flows through `check_listen`/`Config::validate()`; without the flag → refusal; with it → the warning naming the address. Test-enforced by `policy::loopback_range_ok` (green) and `security_policy::{refuses_non_loopback, warns_then_binds_non_loopback}` (CI-definitive, CI now user-confirmed green); warning path independently re-proven this pass via shell-parent live-bind run. |
| P2 | SEC-02 (01-01) | MUST NOT lead the privileged-port error copy with elevation as the remedy | NOT VIOLATED | Locked copy confirmed verbatim this pass at runtime: `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` — unprivileged choice leads, elevation only parenthetical. Test-enforced by `security_policy::rejects_privileged_port` (asserts the hint). |
| P3 | OPS-01 (01-01) | MUST NOT ship per-role executables or omit any role from `pullpipe --help`; each role with an English usage example | NOT VIOLATED | Single `[[bin]]` target in Cargo.toml; `pullpipe --help` lists all three roles with EXAMPLES + SECURITY DEFAULTS (shell-parent verified this pass, exit 0); per-role D-11 examples verified verbatim on all three role help surfaces. Test-enforced by `cli_surface::help_per_role` (CI-definitive, now CI-confirmed green). |
| P4 | SEC-02 (01-02) | MUST NOT let the TOML path diverge from the CLI path in error behavior | NOT VIOLATED | Shell-parent parity runs this pass: flags-path and `PULLPIPE_CONFIG`-path privileged (port 80) and non-loopback mappings produce byte-identical error copy and exit 2. Test-enforced by `security_policy::{rejects_privileged_port_toml, rejects_non_loopback_toml}` (CI-definitive). |
| P5 | OPS-03 (01-03) | MUST NOT certify the Linux artifact as static on build success alone — CI must `file`-gate and fail the job for a non-static link type | NOT VIOLATED (LLM judgment, human-resolved) | Current gate re-read at ci.yml:29: `file target/x86_64-unknown-linux-musl/release/pullpipe \| grep -qE 'statically linked\|static-pie linked'` — the `file` check remains, grep is the terminal pipeline element, and BOTH accepted phrases assert a static link type (`static-pie linked` is file's wording for a static PIE binary, which is still statically linked); a dynamically-linked artifact matches neither and fails the job, so the prohibition's stated purpose ("a dynamically-linked artifact can never ship under a static claim") is preserved. The widened wording is the user's own CI fix (91a7aee) that produced the user-confirmed all-green run — human-resolved. The locally rebuilt artifact still reports `statically linked, stripped`. Flagged as LLM judgment in the Advisory frontmatter. |
| P6 | OPS-01 (01-04) | MUST NOT let spike findings leak into PROJECT.md as prose — Key Decisions receives only the locked sentences | NOT VIOLATED (LLM judgment, evidence-backed) | PROJECT.md Key Decisions re-read: exactly one Outcome cell flipped (D4, line 61) + exactly one appended row (Noise constants, line 62); all other rows/cells untouched (`— Pending` preserved). Matches 01-04-SUMMARY's recorded scoped-`git diff` (1 cell + 1 row). Non-authoritative verifier verdict. |
| P7 | — (01-04 duplicate) | (duplicate of P6/P3 intent) | NOT VIOLATED | See P6 / P3. |

All 7 prohibition entries remain authored as `unverified / flagged: true` at plan time; at verification every one has enforcement evidence (5 test-enforced, 2 artifact/judgment-backed) and none is dispositioned UNVERIFIED, so no fail-closed prohibition flag feeds the decision tree. The judgment-tier items (P5's widened-wording evaluation, P6) are flagged for the developer's awareness; P5 is additionally human-resolved by the user's CI-green confirmation.

### Stale-Window Delta Review (the two CI-fix commits, now covered)

`git log --since` over the previous `verified:` timestamp shows the ONLY covered-file changes are dbf8108 and 91a7aee; all other commits in the window touch `.planning/` paperwork (UAT/review docs). Both deltas were re-verified rather than assumed:

| Commit | File | Delta | Re-verification verdict |
|--------|------|-------|-------------------------|
| dbf8108 | .gitattributes | `* text=auto` → `* text=auto eol=lf` | VERIFIED — artifact `contains: "* text=auto"` still matches; the added `eol=lf` pin forces LF checkouts, same Windows-CRLF-determinism intent as the plan's Pitfall-6 hygiene (fixes the windows fmt leg per the user's UAT evidence). |
| dbf8108 | .github/workflows/ci.yml | added `rustup target add x86_64-unknown-linux-musl` step (line 26) | VERIFIED — makes the musl std install explicit before the release musl build; additive, no gate weakened. |
| 91a7aee | .github/workflows/ci.yml | gate `grep -q 'statically linked'` → `grep -qE 'statically linked\|static-pie linked'` (line 29) | VERIFIED — still a phrase-asserting `file` gate with grep as the terminal pipeline element; both phrases assert static linkage, dynamic artifacts fail. See Prohibitions P5 + Advisory (judgment-tier, human-resolved via the user-confirmed green run). |

Housekeeping note: plan 01-03's locked CI-SHAPE-OK grep string no longer substring-matches the current line 29 (it expected the bare `grep -q 'statically linked'` shape); the plan-time gate ran green against the then-current line at plan completion, and the current line continues to satisfy the truth's substance (3-OS matrix + musl-static job ending in a phrase-asserting file gate). No verdict impact.

### Required Artifacts

`gsd_run query verify.artifacts` on all four PLAN files (re-run this pass): **17/17 all_passed** (01-01: 7/7, 01-02: 3/3, 01-03: 4/4, 01-04: 3/3), then read in full for substance and wiring.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml`, `Cargo.lock` | Pinned manifest, dev-only spike crates, release profile | ✓ VERIFIED | Re-read; exact pins, single bin, D-08 dev-deps, `[profile.release]` flags; lockfile tracked (binary crate). |
| `rust-toolchain.toml` | MSRV pin | ✓ VERIFIED | `channel = "1.85"` (+rustfmt/clippy); active `rustc 1.85.1` honored. |
| `.gitignore` | `/target` (+orchestrator-declared lock line) | ✓ VERIFIED | Re-read. |
| `src/cli.rs` | clap derive three-role surface + TargetAddr | ✓ VERIFIED | Re-read; D-11 after_help per role, TargetAddr string-host parser, PULLPIPE_CONFIG env. WIRED via `main.rs`/`config.rs`. |
| `src/config.rs` | Mapping model + D-01/D-04 resolution | ✓ VERIFIED | Re-read; N-capable MappingSet, strict TOML, ConfigError Usage/Runtime split. WIRED via `main.rs` (`Config::resolve` called at dispatch). |
| `src/policy.rs` | Pure pre-bind SEC-01/SEC-02 validation | ✓ VERIFIED | Re-read; `pub fn validate` exported, socket-free, locked copy. WIRED via `main.rs` (`config.validate()`) and `relay.rs` (`args.validate()`). |
| `src/logging.rs` | tracing init to stderr, TTY ANSI | ✓ VERIFIED | Re-read; EnvFilter fallback `info`, stderr writer, TTY-gated ANSI. WIRED via `main.rs:9`. |
| `src/main.rs` | parse, resolve, dispatch, exit-code split | ✓ VERIFIED | Re-read; usage→2 / runtime→1 via `is_usage()`. |
| `src/local.rs` / `src/remote.rs` / `src/relay.rs` | Role skeletons: validate→bind/hold→SIGINT 0 | ✓ VERIFIED | Re-read all three; local/relay bind mapping #0 with banner; remote validates `--connect` and holds; all exit 0 with shutdown line (exercised this pass). |
| `src/lib.rs` | Module facade | ✓ VERIFIED | Re-read; exports all 7 modules. |
| `tests/cli_surface.rs` | assert_cmd behavioral tests of the CLI contract | ✓ VERIFIED | Re-read; 2 named tests, 4 help + 6 usage-error invocations pinned with shared constants; spawns the real binary via `cargo_bin!`. Local run env-limited (override), CI now user-confirmed green. |
| `tests/security_policy.rs` | SEC-01/SEC-02 startup tests, CLI+TOML parity | ✓ VERIFIED | Re-read; 5 named tests incl. bounded-wait alive-proof. Local run env-limited (override), CI now user-confirmed green. |
| `tests/profile.rs` | `profile::release_flags` + unwind proof | ✓ VERIFIED | Re-read; structural toml assertions + `catch_unwind`; re-run 2/2 green. |
| `examples/spike.rs` | Rerunnable spike; every `#[test]` is the D4/Noise evidence | ✓ VERIFIED | Re-read (582 lines); 6 tests incl. explicit Configuration and dev-only parse; re-run 6/6 green; test names re-listed this pass. WIRED via examples target (dev-deps) — not linked by the release binary (`cargo tree -e normal` clean). |
| `.planning/research/SPIKE-yamux-snow.md` | Standalone spike report (D-07) | ✓ VERIFIED | Re-checked; both locked pattern strings present, per-test evidence, Phase 3/4 recommendations, no-formal-audit caveat. |
| `.planning/PROJECT.md` | Key Decisions D4 pin + Noise row | ✓ VERIFIED | Re-read lines 61-62; D4 Outcome cell pinned, Noise-constants row appended directly below, nothing else touched. |
| `.github/workflows/ci.yml`, `README.md`, `rustfmt.toml`, `.gitattributes` | CI baseline, build-matrix docs, hygiene files | ✓ VERIFIED | All re-read at the current state; ci.yml re-keyed to lines 1-29 (see T11/P5 + delta review); README carries the three proven commands + pinned-pair verification; .gitattributes now `* text=auto eol=lf`. |

### Key Link Verification

`gsd_run query verify.key-links` on all four PLAN files (re-run this pass): **8/8 all_verified** (01-01: 3/3, 01-02: 2/2, 01-03: 1/1, 01-04: 2/2).

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| `src/main.rs` | `src/config.rs` | `Config::validate()` before any role run (flags+TOML) | ✓ WIRED | Pattern found; confirmed in source (main.rs:23-26). |
| `src/local.rs` | `src/policy.rs` | bind only after validation cleared mapping #0 | ✓ WIRED | `validate()` in main precedes `local::run`; bind at local.rs:20. |
| `Cargo.toml` | `examples/spike.rs` | dev-deps + tokio `io-util` provide every spike API | ✓ WIRED | Manifest re-read; spike.rs compiles/uses duplex/split/compat/poll_fn (6/6 tests). |
| `tests/cli_surface.rs` | `src/cli.rs` | assert_cmd spawns the real binary | ✓ WIRED | `cargo_bin!("pullpipe")` + locked copy assertions re-read. |
| `tests/security_policy.rs` | `src/policy.rs` | identical locked copy on both surfaces | ✓ WIRED | Shared REFUSAL/PRIVILEGED/HINT constants match policy.rs strings byte-for-byte. |
| `.github/workflows/ci.yml` | `Cargo.toml` | CI runs the repo's cargo gates + musl-static file gate | ✓ WIRED | Pattern found in target; current ci.yml executes the repo's cargo gates + the phrase-asserting musl file gate. |
| `examples/spike.rs` | `Cargo.toml` | dev-dependencies only (D-08) | ✓ WIRED | `spike_deps_are_dev_only` green + `cargo tree -e normal` clean (this pass). |
| `.planning/research/SPIKE-yamux-snow.md` | `.planning/PROJECT.md` | report records findings; PROJECT.md gets only locked sentences | ✓ WIRED | Target referenced; scoped update re-verified. |

### Data-Flow Trace (Level 4)

**N/A — not applicable.** This is a CLI/scaffolding crate, not a UI app: no components render dynamic data, no API routes return query-backed payloads. The one "rendered" surface is CLI help/error/log text, traced at the string-copy level (locked bytes reproduced verbatim and asserted by tests + this pass's shell-parent runs).

### Behavioral Spot-Checks

All run by this verifier via **shell-parent spawns of the REAL binary** (`target/debug/pullpipe`, rebuilt green against HEAD first); each completed well under 10s and no state was mutated beyond transient `/tmp` config fixtures (removed on exit).

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Privileged-port rejection (SEC-02) | `pullpipe local --listen 127.0.0.1:80 --target db.internal:5432` | exit 2; `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` | ✓ PASS |
| Non-loopback refusal (SEC-01) | `pullpipe local --listen 0.0.0.0:54321 …` / `--listen [::]:54321 …` | exit 2; `refusing to bind …: non-loopback listen addresses require --allow-non-loopback (pullpipe defaults to loopback-only binding — SEC-01)` | ✓ PASS |
| Top-level + per-role help (OPS-01, D-11) | `pullpipe {,--local,--remote,--relay} --help` | all exit 0; all three roles listed; each role's D-11 example line + SECURITY DEFAULTS + `--allow-non-loopback` + `1024` present | ✓ PASS |
| Unknown subcommand / flag | `pullpipe bogus` / `pullpipe local --nope` | exit 2; stderr names the token | ✓ PASS |
| Dangling mapping flags | `pullpipe local --listen 127.0.0.1:54321` | exit 2; stderr names BOTH `` `--listen` `` and `` `--target` `` | ✓ PASS |
| Missing role arguments | `pullpipe relay` / `pullpipe remote` | exit 2; stderr names `--listen` / `--connect` | ✓ PASS |
| Loopback bind, banner, SIGINT (D-10) | `pullpipe local --listen 127.0.0.1:54331 …` → SIGINT | banner `listening on 127.0.0.1:54331 -> db.internal:5432` on stderr, stdout EMPTY; `received signal, shutting down`; exit 0 | ✓ PASS |
| Relay bind, banner, SIGINT | `pullpipe relay --listen 127.0.0.1:54332` → SIGINT | `relay listening on …` + shutdown line; exit 0 | ✓ PASS |
| Remote `--connect` hold | `pullpipe remote --connect 127.0.0.1:9000` → SIGINT | `remote role started (connect target 127.0.0.1:9000); waiting for Ctrl-C` + shutdown line; exit 0 | ✓ PASS |
| Warn-then-bind alive proof (SEC-01) | `pullpipe local --allow-non-loopback --listen 0.0.0.0:54333 …` | warning naming `0.0.0.0:54333`; process ALIVE after warning; banner logged; SIGINT exit 0 | ✓ PASS |
| TOML parity — privileged (SEC-02) | `PULLPIPE_CONFIG=<tmp toml with 127.0.0.1:80> pullpipe local` | exit 2; byte-identical privileged copy | ✓ PASS |
| TOML parity — non-loopback (SEC-01) | `PULLPIPE_CONFIG=<tmp toml with 0.0.0.0> pullpipe local` | exit 2; identical refusal copy | ✓ PASS |
| D-04 default path, file absent (XDG) | `HOME=/tmp/…; XDG_CONFIG_HOME=/tmp/…` (PULLPIPE_CONFIG unset) | exit 2; `no config file at <xdg>/pullpipe/config.toml (default path)` | ✓ PASS |
| D-04 default path, file absent (HOME fallback) | `XDG_CONFIG_HOME` unset; `HOME=/tmp/…` | exit 2; `no config file at <home>/.config/pullpipe/config.toml` | ✓ PASS |
| D-04 explicit missing path | `PULLPIPE_CONFIG=/tmp/does-not-exist.toml pullpipe local` | exit 1 (Runtime); `failed to read config file …` naming the path | ✓ PASS |
| Relay policy parity | `pullpipe relay --listen 127.0.0.1:80` / `--listen 0.0.0.0:54334` | exit 2 with the identical privileged/refusal copy | ✓ PASS |
| N-capable single execution (D-03) | `pullpipe local --listen …:54335 --listen …:54336 --target … ×2` → SIGINT | `configured with 2 mappings; executing mapping 1` + banner; shutdown line; exit 0 | ✓ PASS |
| Spawn-based suites (env limitation, re-confirmed) | `cargo test --test cli_surface` / `--test security_policy` | fail exclusively with the documented supervisor signature — `code=<interrupted>` + empty stdout/stderr (2/2) / `ExitStatus(unix_wait_status(9))` (5/5); zero assertion failures. CI definitive, now USER-CONFIRMED GREEN (2026-10-23) | ✓ PASS (override) |
| In-process suites | `cargo test --lib` (6/6), `--test profile` (2/2), `--example spike` (6/6) | all green, run once each this pass | ✓ PASS |
| Dev-only graph (D-08) | `cargo tree -e normal` | DEV-ONLY-OK — no yamux/snow/tokio-util/futures edges | ✓ PASS |
| Build gates | `cargo build` (debug), `cargo build --release`, fmt `--check`, clippy `-D warnings` | all exit 0 this pass | ✓ PASS |

### Probe Execution

**N/A — no probes declared.** Conventional `scripts/*/tests/probe-*.sh` probe discovery returned nothing; grep of all PLAN/SUMMARY files for probe declarations returned nothing. The phase's verification is carried by cargo tests, CI gates, and this pass's spot-checks instead.

### Requirements Coverage

Cross-reference (Step 6) re-checked this pass: the union of the four PLAN frontmatter `requirements:` fields is exactly {OPS-01, SEC-01, SEC-02, OPS-03} (01-01: OPS-01, SEC-01, SEC-02 · 01-02: OPS-01, SEC-01, SEC-02, OPS-03 · 01-03: OPS-03 · 01-04: OPS-03). REQUIREMENTS.md traceability maps exactly {SEC-01, SEC-02, OPS-01, OPS-03} to Phase 1, all marked Complete, and ROADMAP's phase entry carries the same four IDs. **Orphaned requirement IDs: NONE in either direction.**

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ---------- | ----------- | ------ | -------- |
| OPS-01 | 01-01, 01-02 | Single binary, three roles via CLI, `--help` + argument validation | ✓ SATISFIED | Truths 2, 6, 13; src/cli.rs+main.rs+role files; tests/cli_surface.rs (CI now user-confirmed green); 17/17 artifacts + 8/8 links; shell-parent runs (help surfaces, usage errors, binds). |
| SEC-01 | 01-01, 01-02 | Loopback hard default; explicit option + warning for non-loopback | ✓ SATISFIED | Truth 3; policy.rs pure validation on both surfaces; security_policy tests incl. alive-proof (CI-confirmed); shell-parent refusal + warn-then-bind runs this pass. |
| SEC-02 | 01-01, 01-02 | Privileged port (<1024) fails immediately with clear, actionable error | ✓ SATISFIED | Truth 4; pre-bind validation, socket-free by construction; shell-parent privileged runs (flags + TOML + relay) this pass. |
| OPS-03 | 01-02, 01-03, 01-04 | Static musl single binary; panic=abort, lto, strip release profile | ✓ SATISFIED | Truths 1, 8-12; profile::release_flags 2/2; zigbuild re-run + `file` static; ci.yml musl-static file gate (current wording) + user-confirmed Actions green; spike 6/6 as cross-platform evidence. |

### Decision Coverage (verify_decisions gate, non-blocking)

`gsd_run query check.decision-coverage-verify` on 01-CONTEXT.md (re-run this pass): **11/11 trackable decisions honored**, 0 not_honored, blocking: false. "All trackable CONTEXT.md decisions are honored by shipped artifacts." D-01 through D-11 are each reflected in the shipped code/docs (flag/TOML dual surface; repeatable pairs; N-capable single execution; XDG/PULLPIPE_CONFIG; 3-machine/3-OS matrix + CI; rerunnable spike + report; dev-only deps; English copy; stderr logging; per-role help examples).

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

Debt-marker gate (`TBD`/`FIXME`/`XXX` in the covered implementation files — re-run this pass over all 23 implementation files): **0 matches → no BLOCKER.** Warning-level patterns (TODO/HACK/PLACEHOLDER/"coming soon"/"not yet implemented"/"placeholder"): 0 matches. `unimplemented!`/`todo!` macros: 0. Empty-implementation scan: unchanged from the previous pass (the two legitimate `Ok(_) => {}` arms in tests/security_policy.rs:131 and examples/spike.rs:101; the `eprintln!` in src/main.rs:13 is the documented error channel). Nothing new was introduced by the stale-window commits (ci.yml/.gitattributes re-read byte-level, clean).

Cross-referenced review findings (01-REVIEW-DISPOSITION.md, re-recorded 2026-10-23 — not re-litigated; the record now holds 8 findings, all disposition `open`):

| File | Finding | Severity | Verifier disposition |
| ---- | ------- | -------- | -------------------- |
| src/config.rs:66-89 | WR-01: `--allow-non-loopback` silently ignored on the TOML path | ⚠️ warning | Recorded, open. Fails CLOSED (refusal remains), so SEC-01's must-NOT holds; UX follow-up. No verdict impact. |
| src/local.rs (+relay/remote seams) | WR-02: Ctrl-C arms swallow signal-registration errors | ⚠️ warning | Recorded, open. Tokio-documented edge; does not falsify any must-have on the exercised paths. No verdict impact. |
| .github/workflows/ci.yml | WR-03/IN-01/IN-02/IN-03 (CI installs latest-stable vs the 1.85 pin; mutable action refs; redundant rustup-target-add; file-wording coupling; anticipatory musl-tools) | ⚠️/ℹ️ | Recorded, open. These reflect the CI-fix deltas and the plan-mandated CI shape; CI is user-confirmed green as committed. Forward-phase hygiene notes. No verdict impact. |
| cli.rs / spike.rs / ci.yml | IN-04/IN-05 (empty-host parse; never_loop seams) | ℹ️ info | Recorded, open. Forward-phase hygiene; IN-05 seams are plan-mandated Phase-2 groundwork. No verdict impact. |

### Human Verification

Harvested from 01-03-PLAN.md task 2's `<verify><human-check>` block (Step 8 #3309): **push the branch to github.com:pfmiles/pullpipe and confirm the 3-OS `check` matrix + `musl-static` job are all green** (a GitHub-runner confirmation is not runnable locally — the plan is the single source of this check; no artificial manual steps were invented).

**RESOLVED — no open human-verification items remain.** The user performed the check and confirmed the result on 2026-10-23: 01-UAT.md is complete (1 test, `result: passed`; recorded in commit 5e6163e) with evidence "User confirmed all four CI legs green after the ci-fix round: windows-latest fmt leg fixed via `* text=auto eol=lf` (dbf8108); musl rust-std explicitly installed (dbf8108); musl static-link gate widened to accept `static-pie linked` wording (91a7aee). … closing the local-red/CI-green limitation." That confirmation is admissible evidence for the CI truths (T7, T9-T11): the two spawn-based suites are proven green on clean CI runners and the musl staticness gate passed. Because the check's expected outcome is human-confirmed, it no longer requires human action; per the decision tree the human-verification section for this pass is empty, so `passed` is the correct status.

### Advisory (New Scope, Unevidenced)

Re-verification ran, so this section is mandatory. No new-scope Step-7 blocker was found (debt-marker gate clean; the CI-fix deltas are on files modified in the stale window and were evaluated as in-contract). One judgment-tier security observation is recorded in the frontmatter `advisory:` list: the `static-pie linked` gate widening (91a7aee) departs from the plan-literal phrase but preserves the OPS-03 prohibition's purpose, and it is human-resolved by the user's own CI-green confirmation — advisory, not blocking, does not revert any completed must-have.

### Gaps Summary

**No gaps found.** All 5 ROADMAP success criteria and all 13 merged PLAN must-haves resolve to VERIFIED or PASSED (override); 17/17 artifacts pass, 8/8 key links are wired, the debt-marker gate is clean, and decision coverage is 11/11. The one plan-declared human checkpoint (the Actions run confirmation) has been performed and confirmed by the user (01-UAT.md item 1 passed, 2026-10-23), closing the previous report's only `human_needed` cause and the local-red/CI-green limitation it named. The one deferred item (the ~500 KiB size checkpoint) is explicitly carried by Phase 5. The previous report's stale-window deltas (dbf8108/91a7aee) are now inside the covered set, re-verified, and judged non-blocking. Status is `passed`.

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | OPS-03's "~500 KiB" size target vs the current 1.6 MiB musl artifact | Phase 5 | Phase 5 goal: "final ~500 KiB static musl binaries"; plan 01-03 flagged-assumption disposition: size is a Phase 5 optimization checkpoint, not a Phase 1 gate. |

---

_Verified: 2026-10-23T03:40:58Z_
_Verifier: Claude (gsd-verifier)_