---
phase: 01-scaffolding-toolchain
verified: 2026-11-30T10:26:58Z
status: passed
score: 13/13 must-haves verified
covered_files: [".gitattributes", ".github/workflows/ci.yml", ".gitignore", ".planning/PROJECT.md", ".planning/phases/01-scaffolding-toolchain/01-01-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-01-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-02-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-02-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-03-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-03-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-04-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-04-SUMMARY.md", ".planning/research/SPIKE-yamux-snow.md", "Cargo.lock", "Cargo.toml", "README.md", "examples/spike.rs", "rust-toolchain.toml", "rustfmt.toml", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/logging.rs", "src/main.rs", "src/policy.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/profile.rs", "tests/security_policy.rs"]
covered_digest: "v4:sha256:d8d3ffe178b89412286a0d07caedf0c63cb78121a6bebe266351f29b8e27aaef"
behavior_unverified: 0 # Count of ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truths (present + wired, behavior not exercised); each is detailed in behavior_unverified_items below (and in human_verification when status is human_needed)
overrides_applied: 0 # Count of PASSED (override) items included in score
overrides:
  - must_have: "tests/cli_surface.rs and tests/security_policy.rs pass locally under cargo test (and cargo test --all-targets is green locally)"
    reason: "HISTORICAL — RETIRED this pass, kept as documentation. The dev-host supervisor SIGKILL limitation this override was accepted for (user option 2, local-red/CI-green, 2026-10-21) is GONE on this machine: cargo test --test security_policy (5/5) and the phase-1 cli_surface tests (help_per_role, usage_errors) execute and pass locally, and cargo test --all-targets runs to completion with the ONLY red leg being a phase-2-owned addition (dial_timeout_parse(b), deferred). The underlying code now satisfies the must-have, so it is marked VERIFIED instead of PASSED (override) per the override lifecycle; overrides_applied drops to 0. The tests were never weakened, renamed, or skipped at any point."
    accepted_by: "user (option 2, 2026-10-21) — superseded 2026-11-30"
    accepted_at: "2026-10-21T16:11:41Z"
re_verification:
  previous_status: passed
  previous_score: 13/13
  gaps_closed:
    - "Local-red/CI-green environment limitation closed: the dev-host supervisor SIGKILL blocker is gone on this machine. The spawn-based suites now execute locally — tests/security_policy.rs 5/5 green and tests/cli_surface.rs phase-1 tests (help_per_role, usage_errors) green in this pass, so the 3-OS GitHub Actions CI is no longer the required authority for suite execution (still the Windows/link-type authority). The historical override's premise no longer holds and is retired (see overrides)."
    - "Stale-coverage window closed: the phase-2 modifications to the phase-1 covered set (Cargo.toml, Cargo.lock, README.md, src/cli.rs, src/lib.rs, src/local.rs, src/remote.rs, tests/cli_surface.rs, plus the new src/pump.rs) are inside the covered set and re-verified in this pass against the current tree — every truth, artifact, key link, prohibition, and spot-check was re-run on the post-phase-2 code."
  gaps_remaining: []
  regressions: [] # No phase-1-verified item broke: all 21 phase-1 tests green locally. The two current red tests are phase-2-owned additions (deferred item D-2 and the out-of-scope pump_m0 note below), not regressions.
deferred:
  - truth: "OPS-03's '~500 KiB' binary-size target (REQUIREMENTS.md wording) vs the current 1.8 MiB musl artifact"
    addressed_in: "Phase 5"
    evidence: "ROADMAP Phase 5 goal carries 'final ~500 KiB static musl binaries'; plan 01-03's flagged-assumption disposition records the size as a Phase 5 optimization checkpoint, not a Phase 1 gate (Phase 1 gates on static + stripped + machine-verified link type). Informational — no verdict impact."
  - truth: "The 01-03 plan truth's `cargo test --all-targets` local-green clause is currently falsified ONLY by a phase-2-owned test leg: tests/cli_surface.rs dial_timeout_parse leg (b) (`--dial-timeout -1` exits 2 but clap rejects the hyphen-led token before the u64 value_parser, stderr `unexpected argument '-1' found`, never naming --dial-timeout)."
    addressed_in: "Phase 2"
    evidence: "02-02-PLAN.md truth (line 25) publishes exactly this contract: '`pullpipe remote --connect HOST:PORT --dial-timeout abc` and `--dial-timeout -1` exit 2 with stderr naming `--dial-timeout` (clap 4.6.7 u64 value_parser)'. The leg is a phase-2 addition to a phase-1-covered file; phase-2 remediation recorded (allow_hyphen_values). All 21 phase-1 tests are green locally, so no phase-1 truth fails. Not a phase-1 gap."
advisory:
  - finding: "The musl-static CI gate (ci.yml, 91a7aee) accepts `static-pie linked` alongside `statically linked` — an artifact whose `file` output is static-pie would pass the job although the plan-literal phrase 'statically linked' is absent."
    category: security
    reason: "Judgment-tier evaluation of the OPS-03 prohibition: both accepted alternatives assert a STATIC link type (static-pie is file's wording for a static PIE binary, which is still statically linked); a dynamically-linked artifact matches neither alternative, grep remains the terminal pipeline element, so a phrase-less/dynamic artifact still fails the job — the prohibition's stated purpose ('a dynamically-linked artifact can never ship under a static claim') is preserved. Human-resolved by the user's own CI fix + all-green confirmation (01-UAT.md, 2026-10-23). The locally rebuilt artifact (this pass) still reports 'statically linked, stripped'."
    evidence_status: "no failing test; judged against prohibition rationale + user resolution (01-UAT.md, 2026-10-23); carried forward unchanged"
---

# Phase 1: Scaffolding & Toolchain Verification Report

**Phase Goal:** A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — three roles in one binary, loopback-default binding, privileged-port rejection, rathole-style musl-static release profile — plus a decision-producing spike that pins yamux for D4 and the Noise pattern constants before M1/M2 commit to them.
**Verified:** 2026-11-30T10:26:58Z
**Status:** passed
**Re-verification:** Yes — STALE-verification re-run. The previous report (`passed`, 13/13, 2026-10-23) went stale because Phase 2 (Direct Mode M0) subsequently modified files in the phase-1 covered set (Cargo.lock, Cargo.toml, README.md, src/cli.rs, src/lib.rs, src/local.rs, src/remote.rs, tests/cli_surface.rs, and added src/pump.rs). Every must-have was re-verified against the CURRENT tree in this pass; the fingerprint was recomputed through the CLI.

**MVP-mode note (advisory, per user-approved direction):** ROADMAP.md marks this phase `Mode: mvp`, but its goal is a scaffolding/toolchain goal, NOT a user story. `gsd_run query user-story.validate` returns `valid: false` (re-run this pass). Per the user-approved direction recorded in the previous report, standard goal-backward verification was applied against the ROADMAP goal + its 5 success criteria + the four PLAN frontmatter must-haves instead of the MVP user-story guard; the User Flow Coverage section is not applicable. No verdict impact.

## Goal Achievement

### Observable Truths

All 13 truths re-verified against the CURRENT (post-phase-2) tree this pass. No truth is ⚠️ PRESENT_BEHAVIOR_UNVERIFIED; no truth carries a live override (the historical override was retired — see frontmatter).

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1 (OPS-03): `cargo build --release` from the locked release profile (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true`) produces a small static binary | ✓ VERIFIED | `[profile.release]` re-read this pass (Cargo.toml:38-42, the four locked flags). `cargo test --test profile` 2/2 green (release_flags structural assertions + panic_caught_in_dev_profile unwind proof). `cargo build --release` re-run → exit 0 (35.6s). Musl artifact rebuilt from the current tree this pass: `~/.cargo/bin/cargo-zigbuild zigbuild --release --target x86_64-unknown-linux-musl` → exit 0 (47.7s); `file` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped` (1,849,192 bytes ≈ 1.8 MiB). |
| 2 | SC2 (OPS-01): One binary dispatches all three roles (`local`/`remote`/`relay`), each with working `--help` and argument validation | ✓ VERIFIED | Source re-read: single `[[bin]]` (Cargo.toml:9-11), `Role` enum 3 variants (src/cli.rs:72-89), dispatch (src/main.rs:21-30). Shell-parent runs against the REAL binary this pass: all 4 help surfaces exit 0, each carrying its D-11 example line + SECURITY DEFAULTS copy (top-level, local, relay, remote incl. `--dial-timeout … [default: 10]`); `bogus` subcommand, unknown flag, dangling `--listen`/`--target` (names BOTH flags), relay-without-`--listen`, remote-without-`--connect` → all exit 2 naming the token. Test-enforced: `cli_surface::help_per_role` + `cli_surface::usage_errors` green locally this pass. |
| 3 | SC3 (SEC-01): Local binding hard-defaults to `127.0.0.1`; any non-loopback bind requires an explicit option and prints a warning | ✓ VERIFIED | Source re-read: `check_listen` (src/policy.rs:8-39) — `IpAddr::is_loopback()`, refusal without the flag, warning naming the address with the flag — reachable from BOTH flag and TOML paths via the shared `Config::validate()` (policy.rs:41-49) and `RelayArgs::validate()` (policy.rs:51-59). Shell-parent runs this pass: `0.0.0.0:54321` / `[::]:54321` without flag → exit 2 + locked refusal string; with `--allow-non-loopback` → warning naming `0.0.0.0:54333` printed, process confirmed ALIVE after the warning, SIGINT clean exit 0; TOML-sourced non-loopback mapping refuses identically. Test-enforced locally: `security_policy::refuses_non_loopback`, `warns_then_binds_non_loopback`, `rejects_non_loopback_toml`, `policy::loopback_range_ok` all green this pass. |
| 4 | SC4 (SEC-02): A privileged port (<1024) fails immediately at startup with a clear, actionable error | ✓ VERIFIED | Source ordering is explicit sequencing: `Config::resolve` → `config.validate()` (src/main.rs:23-25) BEFORE `local::run` binds (src/local.rs:154); relay validates before bind (src/relay.rs:21-22). Socket-free by construction — `policy::validate_is_io_free` green this pass; policy.rs contains no `TcpListener`/`std::net` tokens. Shell-parent runs this pass: `--listen 127.0.0.1:80` exits 2 immediately with `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` — unprivileged remedy leads, elevation only parenthetical. TOML-sourced port-80 mapping fails with the identical copy; relay rejects port 80 identically. `security_policy::rejects_privileged_port` + `rejects_privileged_port_toml` green locally this pass. |
| 5 | SC5 (criterion 5): The decision-producing spike passes — yamux 0.14.1 half-close→FIN, reset→RST under a tokio glue task with explicit Configuration; snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` + KK reconnect — recorded in PROJECT.md Key Decisions | ✓ VERIFIED | Behavioral evidence: `cargo test --example spike` re-run this pass → 6/6 green (`spike_yamux_half_close_fin_and_reply`, `spike_yamux_reset_writezero`, `spike_deps_are_dev_only`, `spike_noise_xxpsk0_first_contact`, `spike_noise_kk_reconnect`, `spike_u16_be_frame_max` — names re-enumerated this pass). Explicit `Configuration`: `set_max_num_streams(16)` + `set_max_connection_receive_window(Some(8 MiB))` (examples/spike.rs:88-89). PROJECT.md Key Decisions re-read: D4 Outcome cell = `✓ Good — pinned to yamux 0.14.1 (spike: half-close→FIN, reset→RST observably distinct under tokio; explicit Configuration)` and the Noise-constants row immediately below = `✓ Good`. |
| 6 | T6 (01-01, D-01/D-04): With zero mapping flags, mappings resolve from `PULLPIPE_CONFIG` or the XDG default (`~/.config/pullpipe/config.toml`, Windows `%APPDATA%`) and pass through the same `Config::validate()` | ✓ VERIFIED | Source re-read: `Config::resolve` flags-replace-TOML precedence (src/config.rs:65-89), strict `deny_unknown_fields` TOML (config.rs:148-162), D-04 path order (config.rs:166-188). Lib unit tests re-run green this pass (6/6: `n_mappings_flag_and_toml`, `precedence_flags_replace_toml`, `strict_toml_rejects_unknown_field`, `loopback_range_ok`, `validate_is_io_free`, `port_zero_rejected`). Shell-parent this pass: `PULLPIPE_CONFIG` → privileged/refusal parity runs (exit 2, identical copy); unset env + absent default file → exit 2 `no config file at <xdg>/pullpipe/config.toml (default path)` (XDG variant); `XDG_CONFIG_HOME` unset → exit 2 `no config file at /tmp/pp-home-b/.config/pullpipe/config.toml (default path)` (HOME fallback); explicit missing path → exit 1 `failed to read config file …` naming the file. |
| 7 | T7 (01-02 suite truths): The spawn-based behavioral suites (`tests/cli_surface.rs` phase-1 tests, `tests/security_policy.rs` 5 tests) exist with the mandated names and assert the locked copy | ✓ VERIFIED | **The historical override is RETIRED — the blocker is gone.** `cargo test --test security_policy` → **5/5 green locally this pass** (0.29s: `refuses_non_loopback`, `warns_then_binds_non_loopback`, `rejects_privileged_port`, `rejects_privileged_port_toml`, `rejects_non_loopback_toml` — names unchanged). `cargo test --all-targets` (single full-suite run, this pass) shows `cli_surface::help_per_role` and `cli_surface::usage_errors` **ok** with all phase-1 assertions intact (shared REFUSAL/PRIVILEGED/HINT constants, D-11 example lines, bounded-wait alive-proof). Tests re-read in full: never weakened, renamed, or skipped. The only red leg in the file is the phase-2-owned `dial_timeout_parse`(b) — see Deferred D-2. |
| 8 | T8 (01-03 toolchain pair): `zig version` prints 0.17.0 and cargo-zigbuild 0.23.4 is on the dev machine | ✓ VERIFIED | Re-run this pass: `zig version` → `0.17.0`; `~/.cargo/bin/cargo-zigbuild --version` → `cargo-zigbuild 0.23.4` (the pinned binary per the user-authorized substitution in 01-03-SUMMARY.md; the brew PATH binary remains 0.24.0 and stays superseded). |
| 9 | T9 (01-03 musl build): `cargo zigbuild --release --target x86_64-unknown-linux-musl` succeeds and `file` reports `statically linked` | ✓ VERIFIED | Re-run this pass from the CURRENT tree: `~/.cargo/bin/cargo-zigbuild zigbuild --release --target x86_64-unknown-linux-musl` finished green (47.7s, exit 0); subsequent `file target/x86_64-unknown-linux-musl/release/pullpipe` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped`. Never assumed from build success; machine-verified. |
| 10 | T10 (01-03 Windows gate): `cargo check --target x86_64-pc-windows-msvc` succeeds locally | ✓ VERIFIED | Re-run this pass → exit 0 (7.55s). The real Windows build rides CI's `windows-latest` runner per D-06 — user-confirmed green in the 2026-10-23 Actions run (01-UAT.md). |
| 11 | T11 (01-03 CI shape): ci.yml contains the 3-OS matrix (fmt --check → clippy -D warnings → test --all-targets) plus a musl-static ubuntu job ending in a phrase-asserting `file` gate | ✓ VERIFIED | .github/workflows/ci.yml re-read in full this pass: `check` job, matrix `os: [ubuntu-latest, macos-latest, windows-latest]`, `fail-fast: false`, steps exactly `cargo fmt --all -- --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --all-targets`; `musl-static` job: `dtolnay/rust-toolchain@stable` with `targets: x86_64-unknown-linux-musl`, explicit `rustup target add x86_64-unknown-linux-musl`, `musl-tools` install, the release musl build, and the terminal step `file target/x86_64-unknown-linux-musl/release/pullpipe | grep -qE 'statically linked|static-pie linked'` — grep LAST in the pipe, so a dynamically-linked or phrase-less artifact fails the job (OPS-03 prohibition intent honored under the widened wording; see Prohibitions P5 + Advisory). |
| 12 | T12 (01-03 local hygiene): `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` green locally, with rustfmt.toml (`newline_style = "Unix"`) and .gitattributes (text normalization) committed | ✓ VERIFIED | Re-run this pass: fmt exit 0 (no diff), clippy exit 0 (no warnings under `-D warnings`). rustfmt.toml re-read — exactly the one locked line. .gitattributes re-read: `* text=auto eol=lf` — still contains the mandated `* text=auto`. The truth's third clause (`cargo test --all-targets` all-green locally) currently holds for every phase-1 test (all 21 phase-1 tests green locally — security_policy 5/5, profile 2/2, spike 6/6, lib 6/6, cli_surface phase-1 2/2) and is falsified ONLY by the phase-2-owned `dial_timeout_parse`(b) leg — split into Deferred D-2 (phase-2's published contract, 02-02-PLAN.md line 25). No phase-1-owned test fails. |
| 13 | T13 (01-01 manifest + D-08 dev-only): The pinned manifest builds green and yamux/snow/tokio-util/futures/assert_cmd/predicates never enter the normal dependency graph | ✓ VERIFIED | Cargo.toml re-read against the phase-1 pin set: every phase-1 pin intact and still exact (`=1.54.0` tokio with `io-util` enabled, `=4.6.7` clap derive+env, `=0.1.44` tracing, `=0.3.23` tracing-subscriber env-filter, `=1.0.229` serde, `=1.1.8` toml, `=2.0.21` thiserror, `=1.0.104` anyhow; dev-only `=0.14.1` yamux, `=0.10.0` snow, `=0.7.20` tokio-util, `=0.3.34` futures, `=2.2.2` assert_cmd, `=3.1.4` predicates). Phase 2 added `socket2 = "=0.6.5"` (exact-pinned) and tokio `time`/`sync` features — neither is on the D-08 prohibited list. `cargo tree -e normal` re-run this pass → **0 edges** for yamux/snow/tokio-util/futures/assert_cmd/predicates; `spike_deps_are_dev_only` green (spike 6/6). Debug, host-release, windows-check, and musl builds all green this pass. |

**Score:** 13/13 truths verified (13 ✓ VERIFIED; 0 PASSED (override), 0 present-but-behavior-unverified)

### Prohibitions (must-NOT checks, plan frontmatter `flagged: true` → disposition at verification)

| # | Requirement | Statement (abridged) | Disposition | Enforcement evidence |
|---|-------------|---------------------|-------------|----------------------|
| P1 | SEC-01 (01-01) | MUST NOT bind non-loopback without a visible stderr warning naming that address — including TOML-sourced mappings | NOT VIOLATED | Every listen (flags AND TOML) flows through `check_listen`/`Config::validate()`. Refusal without the flag, warning naming the address with it — both re-proven this pass via shell-parent runs (banner + alive-proof + SIGINT 0). Test-enforced locally: `policy::loopback_range_ok`, `security_policy::refuses_non_loopback`, `warns_then_binds_non_loopback`, `rejects_non_loopback_toml` all green this pass. |
| P2 | SEC-02 (01-01) | MUST NOT lead the privileged-port error copy with elevation as the remedy | NOT VIOLATED | Locked copy confirmed verbatim this pass at runtime: `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` — unprivileged choice leads, elevation only parenthetical. Test-enforced locally: `security_policy::rejects_privileged_port` (asserts the hint) green. |
| P3 | OPS-01 (01-01) | MUST NOT ship per-role executables or omit any role from `pullpipe --help`; each role with an English usage example | NOT VIOLATED | Single `[[bin]]` target (Cargo.toml:9-11); `pullpipe --help` lists all three roles with EXAMPLES + SECURITY DEFAULTS (shell-parent verified this pass, exit 0); per-role D-11 examples verified verbatim on all three role help surfaces. Test-enforced locally: `cli_surface::help_per_role` green (incl. the phase-2 remote `--dial-timeout … [default: 10]` leg). |
| P4 | SEC-02 (01-02) | MUST NOT let the TOML path diverge from the CLI path in error behavior | NOT VIOLATED | Shell-parent parity runs this pass: flags-path and `PULLPIPE_CONFIG`-path privileged (port 80) and non-loopback mappings produce byte-identical error copy and exit 2. Test-enforced locally: `security_policy::rejects_privileged_port_toml`, `rejects_non_loopback_toml` green. |
| P5 | OPS-03 (01-03) | MUST NOT certify the Linux artifact as static on build success alone — CI must `file`-gate and fail the job for a non-static link type | NOT VIOLATED (LLM judgment, human-resolved) | Current gate re-read at ci.yml:26: `file target/x86_64-unknown-linux-musl/release/pullpipe \| grep -qE 'statically linked\|static-pie linked'` — the `file` check remains, grep is the terminal pipeline element, and BOTH accepted phrases assert a static link type; a dynamically-linked artifact matches neither and fails the job, so the prohibition's stated purpose is preserved. The widened wording is the user's own CI fix (91a7aee) that produced the user-confirmed all-green run — human-resolved (01-UAT.md, 2026-10-23). The locally rebuilt artifact still reports `statically linked, stripped`. Flagged in the Advisory frontmatter. |
| P6 | OPS-01 (01-04) | MUST NOT let spike findings leak into PROJECT.md as prose — Key Decisions receives only the locked sentences | NOT VIOLATED (LLM judgment, evidence-backed) | PROJECT.md Key Decisions re-read this pass: exactly one flipped Outcome cell (D4) + exactly one appended row (Noise constants); all other rows untouched, `— Pending` preserved. Non-authoritative verifier verdict. |
| P7 | — (01-04 duplicate) | (duplicate of P6/P3 intent) | NOT VIOLATED | See P6 / P3. |

All 7 prohibition entries remain authored as `unverified / flagged: true` at plan time; at verification every one has enforcement evidence (5 test-enforced, now proven by LOCAL green runs; 2 artifact/judgment-backed) and none is dispositioned UNVERIFIED, so no fail-closed prohibition flag feeds the decision tree.

### Phase-2 Delta Review (why this report went stale — every covered-file change, re-verified not assumed)

The stale window opened after the previous report (2026-10-23) when Phase 2 modified phase-1-covered files. Each delta was re-verified this pass against the current tree:

| File | Phase-2 delta | Phase-1 verdict |
|------|---------------|-----------------|
| `Cargo.toml` | +`socket2 = "=0.6.5"` (normal dep), tokio features +`time` +`sync` (for D-03 timeout/redial) | VERIFIED — all phase-1 pins intact and exact; `[profile.release]` untouched; none of the D-08 dev-only crates moved into the normal graph (`cargo tree -e normal` 0 edges). |
| `Cargo.lock` | Regenerated for socket2/tokio feature changes | VERIFIED — lockfile tracked (binary crate); builds resolve green. |
| `src/cli.rs` | `RemoteArgs.dial_timeout` (u64, default 10, D-03), remote after_help example now carries `--dial-timeout 10`, `TargetAddr::parse_str` empty-host hardening | VERIFIED — phase-1 role surface intact; all 4 help surfaces + usage-error battery re-run green this pass; `local --help` never names `--dial-timeout` (remote-only, verified this pass). |
| `src/lib.rs` | +`pub mod pump;` (8 modules now, was 7) | VERIFIED — module facade still exports every wired module; pump wired via local/remote. |
| `src/local.rs` | Feeder/serve/classify/pool machinery (phase-2 direct-mode) replacing the hold-only skeleton | VERIFIED — phase-1 D-10 contract still holds on the current code: bind mapping #0, banner `listening on 127.0.0.1:54331 -> db.internal:5432` (stderr, stdout EMPTY), `configured with 2 mappings; executing mapping 1`, SIGINT → `received signal, shutting down` exit 0 — all re-proven this pass via shell-parent runs. |
| `src/remote.rs` | Redial loop + resolver seam replacing the hold-only skeleton | VERIFIED — phase-1 truth substance ("remote --connect validates its target and holds") still holds: clap validation unchanged, role runs until SIGINT and exits 0 with the shutdown line (re-proven this pass). The old phase-1 hold copy ("remote role started (connect target …); waiting for Ctrl-C") was superseded by the phase-2 dial loop; that copy was never a locked PLAN must-have string (checked against all four PLAN frontmatter truths). |
| `src/pump.rs` (new) | 147-line pump/hello/NODELAY/reset module | VERIFIED (compatibility) — substantive implementation (`configure_tcp`, `reset`, `CloseReason`, `PumpReport`, no TODO/FIXME/stub); D-08 unaffected. Added to the covered set this pass. |
| `tests/cli_surface.rs` | +3 phase-2 tests (`target_empty_host_rejected`, `dial_timeout_parse`, `dial_timeout_binding`); REMOTE_EXAMPLE updated | VERIFIED for phase-1 tests — `help_per_role` + `usage_errors` unchanged in name and assertions, green locally. The new `dial_timeout_parse`(b) leg is RED → Deferred D-2 (phase-2-owned; see the observed-red section). |
| `README.md` | Classification note additions | VERIFIED — still carries the phase-1 build-matrix contract verbatim (three proven commands, pinned zig/cargo-zigbuild pair, CI description); artifact gate green. |
| `src/config.rs`, `src/policy.rs`, `src/logging.rs`, `src/main.rs`, `tests/security_policy.rs`, `tests/profile.rs`, `examples/spike.rs`, `ci.yml`, `.gitattributes`, `rust-toolchain.toml`, `rustfmt.toml`, `.gitignore` | Unchanged from the verified phase-1 state (re-read this pass) | VERIFIED — evidence re-run (tests, spot-checks, file reads) all green. |

### Observed red items on the CURRENT tree (deterministic evidence; phase-2-owned; out of the phase-1 contract)

| # | Observation | Deterministic evidence | Ownership / disposition |
|---|-------------|------------------------|-------------------------|
| R1 | `cli_surface::dial_timeout_parse` leg (b) fails: `pullpipe remote --connect 127.0.0.1:9000 --dial-timeout -1` exits 2 but stderr is `error: unexpected argument '-1' found` + `Usage: pullpipe remote [OPTIONS] --connect <HOST:PORT>` — never naming `--dial-timeout`. clap rejects the hyphen-led token before the u64 value_parser; `[OPTIONS]` hides the flag from the usage line. | Full-suite run this pass (`cargo test --all-targets`): `command=`…`"remote" "--connect" "127.0.0.1:9000" "--dial-timeout" "-1"`, `code=2`, `Unexpected stderr, failed var.contains(--dial-timeout)` at tests/cli_surface.rs:184; `test result: FAILED. 4 passed; 1 failed`. | **Phase-2-owned.** 02-02-PLAN.md truth (line 25) publishes exactly this exit-2 naming contract for `-1`; recorded phase-2 remediation: `allow_hyphen_values`. → Deferred D-2. Not a phase-1 test; no phase-1 truth fails. |
| R2 | `pump_m0::t2_fin_vs_rst` fails: a forced RST reads as `Ok: 0` instead of an error on this dev host. | Named-test run this pass: `cargo test --test pump_m0 pump_m0::t2_fin_vs_rst -- --exact` → `panicked at tests/pump_m0.rs:164: a forced RST must read as an error, not Ok: 0`; `0 passed; 1 failed`. | **Phase-2-owned file.** tests/pump_m0.rs is not in any phase-1 plan's `files_modified` or the phase-1 covered set; possible platform-differential behavior. Referred to Phase 2's own verification; recorded here only so the phase-1 report's covered-file accounting is complete. |

Neither item is a failure of any phase-1 must-have: R1's phase-1 tests are green, R2 lives outside the phase-1 surface. R1 is deferred (Step 9b); R2 is informational.

### Required Artifacts

`gsd_run query verify.artifacts` on all four PLAN files (re-run this pass): **17/17 all_passed, exit 0** (01-01: 7/7, 01-02: 3/3, 01-03: 4/4, 01-04: 3/3), then read in full this pass for substance and wiring.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml`, `Cargo.lock` | Pinned manifest, dev-only spike crates, release profile | ✓ VERIFIED | Re-read; all phase-1 exact pins + single bin + `[profile.release]` intact; phase-2 additions exact-pinned and off the prohibited list; lockfile tracked. |
| `rust-toolchain.toml` | MSRV pin | ✓ VERIFIED | `channel = "1.85"` (+rustfmt/clippy components). |
| `.gitignore` | `/target` hygiene | ✓ VERIFIED | Re-read; target/ stays untracked (confirmed by clean working state). |
| `src/cli.rs` | clap derive three-role surface + TargetAddr | ✓ VERIFIED | Re-read; D-11 after_help per role, TargetAddr string-host parser, PULLPIPE_CONFIG env, D-03 `--dial-timeout` (phase-2). WIRED via `main.rs`/`config.rs`. |
| `src/config.rs` | Mapping model + D-01/D-04 resolution | ✓ VERIFIED | Re-read; N-capable MappingSet, strict TOML, ConfigError Usage/Runtime split. WIRED via `main.rs` (`Config::resolve` at dispatch). |
| `src/policy.rs` | Pure pre-bind SEC-01/SEC-02 validation | ✓ VERIFIED | Re-read; `pub fn validate` exported, socket-free, locked copy. WIRED via `main.rs` (`config.validate()`) and `relay.rs` (`args.validate()`). |
| `src/logging.rs` | tracing init to stderr, TTY ANSI | ✓ VERIFIED | Re-read; EnvFilter fallback `info`, stderr writer, TTY-gated ANSI. WIRED via `main.rs:9`. |
| `src/main.rs` | parse, resolve, dispatch, exit-code split | ✓ VERIFIED | Re-read; usage→2 / runtime→1 via `is_usage()`; validate-before-bind sequencing intact. |
| `src/local.rs` / `src/remote.rs` / `src/relay.rs` (+ `src/pump.rs`) | Role bodies: validate→bind/hold→SIGINT 0 | ✓ VERIFIED | All re-read; local/relay bind mapping #0 with banner; remote validates `--connect` and holds (now via the phase-2 redial loop); all SIGINT exit 0 with the shutdown line (exercised this pass). pump.rs substantive, no stubs. |
| `src/lib.rs` | Module facade | ✓ VERIFIED | Exports 8 modules (7 phase-1 + pump). |
| `tests/cli_surface.rs` | assert_cmd behavioral tests of the CLI contract | ✓ VERIFIED | Re-read; phase-1 tests `help_per_role` + `usage_errors` unchanged in name/assertions and green locally; phase-2 additions enumerated; the red leg R1 is phase-2-owned (deferred). |
| `tests/security_policy.rs` | SEC-01/SEC-02 startup tests, CLI+TOML parity | ✓ VERIFIED | Re-read; 5 named tests; **green locally this pass (5/5)** — the historical env limitation is closed. |
| `tests/profile.rs` | `profile::release_flags` + unwind proof | ✓ VERIFIED | Re-read; structural toml assertions + `catch_unwind`; 2/2 green this pass. |
| `examples/spike.rs` | Rerunnable spike; every `#[test]` is the D4/Noise evidence | ✓ VERIFIED | 6 tests incl. explicit Configuration (spike.rs:88-89) and dev-only parse; 6/6 green this pass. WIRED via examples target (dev-deps) — not linked by the release binary (`cargo tree -e normal` clean). |
| `.planning/research/SPIKE-yamux-snow.md` | Standalone spike report (D-07) | ✓ VERIFIED | Re-checked; both locked pattern strings present. |
| `.planning/PROJECT.md` | Key Decisions D4 pin + Noise row | ✓ VERIFIED | Re-read; D4 Outcome cell pinned, Noise-constants row appended directly below, nothing else touched. |
| `.github/workflows/ci.yml`, `README.md`, `rustfmt.toml`, `.gitattributes` | CI baseline, build-matrix docs, hygiene files | ✓ VERIFIED | All re-read at the current state; ci.yml re-keyed (matrix + musl-static `file|grep` gate, grep terminal); README carries the three proven commands + pinned-pair verification; `.gitattributes` now `* text=auto eol=lf`. |

### Key Link Verification

`gsd_run query verify.key-links` on all four PLAN files (re-run this pass): **8/8 all_verified, exit 0** (01-01: 3/3, 01-02: 2/2, 01-03: 1/1, 01-04: 2/2).

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| `src/main.rs` | `src/config.rs` | `Config::validate()` before any role run (flags+TOML) | ✓ WIRED | Pattern found; confirmed in source (main.rs:23-26). |
| `src/local.rs` | `src/policy.rs` | bind only after validation cleared mapping #0 | ✓ WIRED | `validate()` in main precedes `local::run`; bind at local.rs:154. |
| `Cargo.toml` | `examples/spike.rs` | dev-deps + tokio `io-util` provide every spike API | ✓ WIRED | Manifest re-read; spike compiles/uses duplex/split/compat/poll_fn (6/6 tests). |
| `tests/cli_surface.rs` | `src/cli.rs` | assert_cmd spawns the real binary | ✓ WIRED | `cargo_bin!("pullpipe")` + locked copy assertions re-read; phase-1 tests green locally. |
| `tests/security_policy.rs` | `src/policy.rs` | identical locked copy on both surfaces | ✓ WIRED | Shared REFUSAL/PRIVILEGED/HINT constants match policy.rs strings byte-for-byte; 5/5 green locally. |
| `.github/workflows/ci.yml` | `Cargo.toml` | CI runs the repo's cargo gates + musl-static file gate | ✓ WIRED | Pattern found in target; current ci.yml executes the repo's cargo gates + the phrase-asserting musl file gate. |
| `examples/spike.rs` | `Cargo.toml` | dev-dependencies only (D-08) | ✓ WIRED | `spike_deps_are_dev_only` green + `cargo tree -e normal` 0 prohibited edges (this pass). |
| `.planning/research/SPIKE-yamux-snow.md` | `.planning/PROJECT.md` | report records findings; PROJECT.md gets only locked sentences | ✓ WIRED | Target referenced; scoped update re-verified. |

### Data-Flow Trace (Level 4)

**N/A — not applicable.** This is a CLI/scaffolding crate, not a UI app: no components render dynamic data, no API routes return query-backed payloads. The one "rendered" surface is CLI help/error/log text, traced at the string-copy level (locked bytes reproduced verbatim and asserted by tests + this pass's shell-parent runs).

### Behavioral Spot-Checks

All run by this verifier via **shell-parent spawns of the REAL binary** (`target/debug/pullpipe`, rebuilt green against the current tree); each completed well under 10s and no state was mutated beyond transient `/tmp` config fixtures (removed on exit).

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Top-level + per-role help (OPS-01, D-11) | `pullpipe {,--local,--remote,--relay} --help` | all exit 0; all three roles listed; each role's D-11 example line + SECURITY DEFAULTS + `--allow-non-loopback` + `1024` present; remote help names `--dial-timeout` + `[default: 10]`; local help does NOT name `--dial-timeout` | ✓ PASS |
| Unknown subcommand / flag | `pullpipe bogus` / `pullpipe local --nope` | exit 2; stderr names the token | ✓ PASS |
| Dangling mapping flags | `pullpipe local --listen 127.0.0.1:54321` | exit 2; stderr names BOTH `--listen` and `--target` | ✓ PASS |
| Missing role arguments | `pullpipe relay` / `pullpipe remote` | exit 2; stderr names `--listen` / `--connect` | ✓ PASS |
| Privileged-port rejection (SEC-02) | `pullpipe local --listen 127.0.0.1:80 --target db.internal:5432` | exit 2; locked copy `privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).` | ✓ PASS |
| Non-loopback refusal (SEC-01) | `pullpipe local --listen 0.0.0.0:54321 …` | exit 2; `non-loopback listen addresses require --allow-non-loopback` | ✓ PASS |
| Relay policy parity (SEC-01/SEC-02) | `pullpipe relay --listen 127.0.0.1:80` / `--listen 0.0.0.0:54334` | exit 2 with the identical privileged/refusal copy | ✓ PASS |
| Loopback bind, banner, SIGINT (D-10) | `pullpipe local --listen 127.0.0.1:54331 --target db.internal:5432` → SIGINT | banner `listening on 127.0.0.1:54331 -> db.internal:5432` on stderr, stdout EMPTY; `received signal, shutting down`; exit 0 | ✓ PASS |
| Relay bind, banner, SIGINT | `pullpipe relay --listen 127.0.0.1:54332` → SIGINT | `relay listening on 127.0.0.1:54332` + shutdown line; exit 0 | ✓ PASS |
| Warn-then-bind alive proof (SEC-01) | `pullpipe local --allow-non-loopback --listen 0.0.0.0:54333 …` | warning naming `0.0.0.0:54333`; process ALIVE after warning; SIGINT exit 0 | ✓ PASS |
| Remote hold (phase-2 redial shape) | `pullpipe remote --connect 127.0.0.1:9000` → SIGINT | dials in the phase-2 redial loop (`dial 127.0.0.1:9000 failed …`), stays alive, `received signal, shutting down`, exit 0 — the 01-01 skeleton truth "validates its target and holds" still holds | ✓ PASS |
| TOML parity — privileged (SEC-02) | `PULLPIPE_CONFIG=<tmp toml with 127.0.0.1:80> pullpipe local` | exit 2; byte-identical privileged copy | ✓ PASS |
| TOML parity — non-loopback (SEC-01) | `PULLPIPE_CONFIG=<tmp toml with 0.0.0.0> pullpipe local` | exit 2; identical refusal copy | ✓ PASS |
| D-04 default path, file absent (XDG) | `HOME=/tmp/pp-home-a XDG_CONFIG_HOME=/tmp/pp-xdg-a` (PULLPIPE_CONFIG unset) | exit 2; `no config file at /tmp/pp-xdg-a/pullpipe/config.toml (default path)` | ✓ PASS |
| D-04 default path, file absent (HOME fallback) | `HOME=/tmp/pp-home-b` (XDG unset) | exit 2; `no config file at /tmp/pp-home-b/.config/pullpipe/config.toml (default path)` | ✓ PASS |
| D-04 explicit missing path | `PULLPIPE_CONFIG=/tmp/pp-does-not-exist.toml pullpipe local` | exit 1 (Runtime); `failed to read config file …` naming the path | ✓ PASS |
| N-capable single execution (D-03) | `pullpipe local --listen …:54335 --listen …:54336 --target …×2` → SIGINT | `configured with 2 mappings; executing mapping 1` + banner for mapping #0; shutdown line; exit 0 | ✓ PASS |
| Build gates | `cargo build` (debug via test build), `cargo build --release`, `cargo check --target x86_64-pc-windows-msvc`, fmt `--check`, clippy `-D warnings` | all exit 0 this pass | ✓ PASS |

### Probe Execution

**N/A — no probes declared.** Conventional `scripts/*/tests/probe-*.sh` discovery and a grep of all PLAN/SUMMARY files for probe declarations both returned nothing (re-run this pass). The phase's verification is carried by cargo tests, CI gates, and this pass's spot-checks instead.

### Requirements Coverage

Cross-reference (Step 6) re-checked this pass: the union of the four PLAN frontmatter `requirements:` fields is exactly {OPS-01, SEC-01, SEC-02, OPS-03} (01-01: OPS-01, SEC-01, SEC-02 · 01-02: OPS-01, SEC-01, SEC-02, OPS-03 · 01-03: OPS-03 · 01-04: OPS-03). REQUIREMENTS.md traceability maps exactly {SEC-01, SEC-02, OPS-01, OPS-03} to Phase 1, all marked Complete, and ROADMAP's phase entry carries the same four IDs. **Orphaned requirement IDs: NONE in either direction.**

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ---------- | ----------- | ------ | -------- |
| OPS-01 | 01-01, 01-02 | Single binary, three roles via CLI, `--help` + argument validation | ✓ SATISFIED | Truths 2, 6, 13; src/cli.rs+main.rs+role files; `cli_surface::help_per_role`+`usage_errors` green locally; 17/17 artifacts + 8/8 links; shell-parent runs (help surfaces, usage errors, binds). |
| SEC-01 | 01-01, 01-02 | Loopback hard default; explicit option + warning for non-loopback | ✓ SATISFIED | Truth 3; policy.rs pure validation on both surfaces; `security_policy` non-loopback tests green locally incl. alive-proof; shell-parent refusal + warn-then-bind runs this pass. |
| SEC-02 | 01-01, 01-02 | Privileged port (<1024) fails immediately with clear, actionable error | ✓ SATISFIED | Truth 4; pre-bind validation, socket-free by construction; `security_policy` privileged tests green locally; shell-parent privileged runs (flags + TOML + relay) this pass. |
| OPS-03 | 01-02, 01-03, 01-04 | Static musl single binary; panic=abort, lto, strip release profile | ✓ SATISFIED | Truths 1, 8-12; `profile` tests 2/2; zigbuild re-run + `file` static; ci.yml musl-static file gate (current wording) + user-confirmed Actions green (2026-10-23); spike 6/6 as cross-platform evidence. |

### Decision Coverage (verify_decisions gate, non-blocking)

`gsd_run query check.decision-coverage-verify` on 01-CONTEXT.md (re-run this pass): **11/11 trackable decisions honored**, 0 not_honored, blocking: false. "All trackable CONTEXT.md decisions are honored by shipped artifacts."

### Test Quality Audit (audit_test_quality gate)

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/cli_surface.rs (phase-1 tests) | OPS-01 | 2/2 named tests green locally | none | none | Value (exact exit codes + locked strings) | PASS |
| tests/security_policy.rs | SEC-01, SEC-02 | 5/5 green locally | none | none | Behavioral (spawn, bounded stderr wait, alive-then-kill) | PASS |
| tests/profile.rs | OPS-03 | 2/2 | none | none | Value (structural toml types) | PASS |
| src/config.rs / src/policy.rs (in-module) | OPS-01, SEC-01, SEC-02 | 6/6 | none | none | Value (models, purity, idempotence) | PASS |
| examples/spike.rs | OPS-03 / criterion 5 | 6/6 | none | none | Behavioral (FIN/RST distinction, handshakes, wire bytes) | PASS |

Disabled tests: 0 (`#[ignore]` and skip-pattern scan over src/, tests/, examples/ returned nothing this pass). Circular expected-value generation: 0 (all assertions compare against locked literals or the real binary's own output — `profile::release_flags` parses the manifest, configuration under test, not system-generated output). The two deliberate `panic!`s are functional components of two tests (unwind proof; early-exit detection). No BLOCKER, no WARNING from this gate for phase-1 scope. The two current red tests are phase-2-owned (R1 deferred, R2 out-of-scope — recorded above for completeness).

### Anti-Patterns Found

Debt-marker gate (`TBD`/`FIXME`/`XXX`) over the covered implementation files — re-run this pass: **0 matches → no BLOCKER.** Warning-level patterns (TODO/HACK/PLACEHOLDER/"coming soon"/"not yet implemented"/"placeholder"): 0 matches. `unimplemented!`/`todo!` macros: 0. The only `panic!` hits are the two documented functional test components (tests/profile.rs:80 unwind probe; tests/security_policy.rs:124 early-exit detection). src/pump.rs (new in the covered set): substantive 147-line implementation, no stubs.

### Human Verification

N/A — infrastructure/foundation phase with no user-facing elements; all acceptance criteria are verifiable programmatically (and were, this pass). The one plan-declared human check (01-03-PLAN task 2: push and confirm the 3-OS Actions matrix green) was already performed and confirmed by the user on 2026-10-23 (01-UAT.md complete, result passed, commit 5e6163e) — no open human item. No ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truth and no abstained non-inferable truth exist, so no human-verification item is emitted.

### Advisory (New Scope, Unevidenced)

Re-verification ran, so this section is mandatory. No new-scope unevidenced blocker was found this pass (debt-marker gate clean; the phase-2 deltas on covered files are in-contract and were evaluated as such; the two red tests carry deterministic named-run evidence and are phase-2-owned, so they are recorded under the observed-red table and Deferred D-2, not here). The one standing advisory is the carried-forward judgment-tier observation in the frontmatter `advisory:` list: the `static-pie linked` gate widening (91a7aee) departs from the plan-literal phrase but preserves the OPS-03 prohibition's purpose, already human-resolved by the user's own CI-green confirmation — advisory, not blocking, does not revert any completed must-have.

### Gaps Summary

**No gaps found.** All 5 ROADMAP success criteria and all 13 merged PLAN must-haves resolve to ✓ VERIFIED on the current (post-phase-2) tree; 17/17 artifacts pass, 8/8 key links are wired, the debt-marker gate is clean, and decision coverage is 11/11. The historical dev-host SIGKILL override is retired: the spawn suites now execute and pass locally (security_policy 5/5, cli_surface phase-1 tests green), and the only red tests remaining on the tree are phase-2-owned (R1 deferred to Phase 2's published plan; R2 out of the phase-1 surface). The one deferred size item (the ~500 KiB checkpoint) is explicitly carried by Phase 5. Status is `passed`.

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | OPS-03's "~500 KiB" size target vs the current 1.8 MiB musl artifact | Phase 5 | Phase 5 goal: "final ~500 KiB static musl binaries"; plan 01-03 flagged-assumption disposition: size is a Phase 5 optimization checkpoint, not a Phase 1 gate. |
| 2 | `cargo test --all-targets` local-green clause currently red ONLY via the phase-2-owned `dial_timeout_parse`(b) leg (clap rejects `-1` before the u64 value_parser; stderr never names `--dial-timeout`) | Phase 2 | 02-02-PLAN.md truth (line 25) publishes exactly the exit-2-naming-`--dial-timeout` contract for `--dial-timeout -1`; recorded phase-2 remediation: `allow_hyphen_values`. All 21 phase-1 tests green locally, so the 01-03 truth's phase-1 substance is verified and the leg is deferred, not a phase-1 gap. |

---

_Verified: 2026-11-30T10:26:58Z_
_Verifier: Claude (gsd-verifier)_
