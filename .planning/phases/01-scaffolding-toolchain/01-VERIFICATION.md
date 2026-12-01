---
phase: 01-scaffolding-toolchain
verified: 2026-12-01T04:31:11Z
status: passed
score: 13/13 must-haves verified
covered_files: [".gitattributes", ".github/workflows/ci.yml", ".gitignore", ".planning/PROJECT.md", ".planning/phases/01-scaffolding-toolchain/01-01-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-01-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-02-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-02-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-03-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-03-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-04-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-04-SUMMARY.md", "Cargo.lock", "Cargo.toml", "README.md", "examples/spike.rs", "rust-toolchain.toml", "rustfmt.toml", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/logging.rs", "src/main.rs", "src/policy.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/profile.rs", "tests/security_policy.rs"]
covered_digest: "v4:sha256:e09b554f1e5922837d5858df0c46d2b7515d8db865322c07fa49445ae45966e6"
behavior_unverified: 0 # Count of ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truths (present + wired, behavior not exercised); each is detailed in behavior_unverified_items below (and in human_verification when status is human_needed)
overrides_applied: 0 # Count of PASSED (override) items included in score
overrides:
  - must_have: "tests/cli_surface.rs and tests/security_policy.rs pass locally under cargo test (and cargo test --all-targets is green locally)"
    reason: "HISTORICAL — documentation-only, carried forward unchanged; never applied in this pass (overrides_applied stays 0). The dev-host supervisor SIGKILL limitation this override was accepted for (user option 2, local-red/CI-green, 2026-10-21) was already gone in the 2026-11-30 pass, where the must-have was marked VERIFIED and the override retired. This pass: cargo test --all-targets is fully green locally (35 tests, 0 failed), so the underlying code again satisfies the must-have outright. The tests were never weakened, renamed, or skipped at any point."
    accepted_by: "user (option 2, 2026-10-21) — superseded 2026-11-30"
    accepted_at: "2026-10-21T16:11:41Z"
re_verification:
  previous_status: passed
  previous_score: 13/13
  gaps_closed:
    - "WR-01 closed: CI no longer installs latest-stable while the repo pins 1.85 — dtolnay/rust-toolchain is pinned to its stable-branch SHA (39008827e6b4319a349e9a42dfc90579dd25f1ca), which keeps rust-toolchain.toml autodetect, so CI and local builds validate the same repo-pinned channel (run 46575291786 green on 3 OSes)."
    - "WR-02 closed: all three actions are referenced by full commit SHAs — checkout@11d5960a326750d5838078e36cf38b85af677262 (#v4), Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 (#v2), dtolnay/rust-toolchain@39008827e6b4319a349e9a42dfc90579dd25f1ca (#stable branch)."
    - "WR-03 closed as false-positive: the experimental removal of `rustup target add` (b2ca0ba) broke the musl-static job (E0463 — the dl-related crate needs the target std the action's `targets` input does not fully install on this combo); the line was restored in bd6e048 and run 46575291786 proves it load-bearing (step 'Run rustup target add x86_64-unknown-linux-musl' → success; musl-static job green; terminal `file | grep` gate step green)."
    - "Stale-coverage window closed: every covered-set file changed since the previous pass was re-verified against the current tree — ci.yml (WR-01/02/03 fixes), src/cli.rs (+1: allow_hyphen_values on --dial-timeout, phase-2 D-03 fix), src/remote.rs (phase-2 WR-07/IN-03/04/06 fixes), .planning/PROJECT.md (appended rows only; D4/Noise decision cells untouched)."
    - "Previously deferred D-2 leg closed: tests/cli_surface.rs dial_timeout_parse is GREEN this pass (allow_hyphen_values fix 969eccb) — the exit-2 naming --dial-timeout contract now holds, cargo test --all-targets is fully green locally. Dropped from deferred."
    - "Previously observed R2 closed: tests/pump_m0.rs pump_m0::t2_fin_vs_rst is GREEN this pass (MSG_PEEK fixture fix) — the forced RST now reads as an error. Recorded only for completeness; pump_m0 was outside the phase-1 surface."
  gaps_remaining: []
  regressions: [] # No phase-1-verified item broke. The only covered-file changes are the CI pin-hardening and two in-contract phase-2 fixes; every phase-1 truth, test, and spot-check re-passed.
deferred:
  - truth: "OPS-03's '~500 KiB' binary-size target (REQUIREMENTS.md wording) vs the current 1.8 MiB musl artifact (this pass: 1,849,264 bytes)"
    addressed_in: "Phase 5"
    evidence: "ROADMAP Phase 5 goal carries 'final ~500 KiB static musl binaries'; plan 01-03's flagged-assumption disposition records the size as a Phase 5 optimization checkpoint, not a Phase 1 gate (Phase 1 gates on static + stripped + machine-verified link type). Informational — no verdict impact."
advisory:
  - finding: "The musl-static CI gate accepts `static-pie linked` alongside `statically linked` — an artifact whose `file` output is static-pie would pass the job although the plan-literal phrase 'statically linked' is absent."
    category: security
    reason: "Judgment-tier evaluation of the OPS-03 prohibition: both accepted alternatives assert a STATIC link type (static-pie is file's wording for a static PIE binary, which is still statically linked); a dynamically-linked artifact matches neither alternative, grep remains the terminal pipeline element, so a phrase-less/dynamic artifact still fails the job — the prohibition's stated purpose ('a dynamically-linked artifact can never ship under a static claim') is preserved. Human-resolved by the user's own CI fix + 01-UAT.md all-green confirmation (2026-10-23), re-confirmed this pass by run 46575291786's green file-gate step. The gate wording is UNCHANGED in this round's ci.yml edits (WR-01/02/03 touched only action refs and the target-add line). The locally rebuilt artifact (this pass) still reports 'statically linked, stripped'."
    evidence_status: "no failing test; judged against prohibition rationale + user resolution (01-UAT.md, 2026-10-23) + run 46575291786; carried forward unchanged"
---

# Phase 1: Scaffolding & Toolchain Verification Report

**Phase Goal:** A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — three roles in one binary, loopback-default binding, privileged-port rejection, rathole-style musl-static release profile — plus a decision-producing spike that pins yamux for D4 and the Noise pattern constants before M1/M2 commit to them.
**Verified:** 2026-12-01T04:31:11Z
**Status:** passed
**Re-verification:** Yes — STALE-verification re-run. The previous report (`passed`, 13/13, digest `v4:sha256:d8d3ffe1…`, 2026-11-30) went stale because `.github/workflows/ci.yml` — a phase-1 covered file — changed in the WR-01/WR-02/WR-03 closure commits (action refs pinned to SHAs; `rustup target add` restored after one experimental iteration). Every must-have was re-verified against the CURRENT tree in this pass, and the fingerprint was recomputed through the CLI (`v4:sha256:e09b554f…`).

**MVP-mode note (advisory, per user-approved direction):** ROADMAP.md marks this phase `Mode: mvp`, but its goal is a scaffolding/toolchain goal, NOT a user story. Per the user-approved direction recorded in earlier reports, standard goal-backward verification was applied against the ROADMAP goal + its 5 success criteria + the four PLAN frontmatter must-haves instead of the MVP user-story guard; the User Flow Coverage section is not applicable. No verdict impact.

## Goal Achievement

### Observable Truths

All 13 truths re-verified against the CURRENT tree (HEAD `bd6e048af120d37aa1f80aaecf0e2c3c46f4402b`, branch `main`) this pass. No truth is ⚠️ PRESENT_BEHAVIOR_UNVERIFIED; no truth carries a live override; the historical override is carried as documentation only.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1 (OPS-03): `cargo build --release` from the locked release profile (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true`) produces a small static binary | ✓ VERIFIED | `tests/profile.rs` 2/2 green this pass (release_flags structural assertions + unwind proof). Local musl rebuild from the CURRENT tree: `~/.cargo/bin/cargo-zigbuild zigbuild --release --target x86_64-unknown-linux-musl` → exit 0 (17.1s); `file` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped` (1,849,264 bytes ≈ 1.8 MiB). CI musl-static job green on this exact tree (below). |
| 2 | SC2 (OPS-01): One binary dispatches all three roles (`local`/`remote`/`relay`), each with working `--help` and argument validation | ✓ VERIFIED | `cargo test --all-targets` fully green this pass: cli_surface 5/5 (`help_per_role`, `usage_errors`, `dial_timeout_parse`, `dial_timeout_binding`, `target_empty_host_rejected`). Shell-parent runs against the real binary: all 4 help surfaces exit 0 (`--help`, `local --help`, `remote --help`, `relay --help`). The only cli.rs delta since the prior pass is +1 line (`allow_hyphen_values = true` on `--dial-timeout`, src/cli.rs:123) — remote-only, role surfaces untouched. |
| 3 | SC3 (SEC-01): Local binding hard-defaults to `127.0.0.1`; any non-loopback bind requires an explicit option and prints a warning | ✓ VERIFIED | src/policy.rs re-read, unchanged: `check_listen` (lines 8-39) — `IpAddr::is_loopback()`, refusal without the flag, warning naming the address with the flag — reachable from BOTH flag and TOML paths via `Config::validate()` (41-49) and `RelayArgs::validate()` (51-59). security_policy 5/5 green locally. Shell-parent this pass: `0.0.0.0:54321` without flag → refused with the locked copy; `--allow-non-loopback --listen 0.0.0.0:54333` → warning naming the address, process ALIVE after warning, SIGINT exit 0. |
| 4 | SC4 (SEC-02): A privileged port (<1024) fails immediately at startup with a clear, actionable error | ✓ VERIFIED | src/policy.rs:16-22 unchanged — `privileged port {p} (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).`; unprivileged remedy leads. `security_policy::rejects_privileged_port` + `rejects_privileged_port_toml` green locally. Shell-parent this pass: `local --listen 127.0.0.1:80` prints the locked copy (exit 2 per suite evidence). Validation remains socket-free by construction (`policy::validate_is_io_free` green). |
| 5 | SC5 (criterion 5): The decision-producing spike passes — yamux 0.14.1 half-close→FIN, reset→RST under a tokio glue task with explicit Configuration; snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` + KK reconnect — recorded in PROJECT.md Key Decisions | ✓ VERIFIED | `cargo test --all-targets` this pass: spike 6/6 green (`spike_yamux_half_close_fin_and_reply`, `spike_yamux_reset_writezero`, `spike_deps_are_dev_only`, `spike_noise_xxpsk0_first_contact`, `spike_noise_kk_reconnect`, `spike_u16_be_frame_max` — names re-enumerated). examples/spike.rs unchanged. `.planning/PROJECT.md` delta since the prior pass = appended rows only (two new Key-Decision rows for the Phase-1/Phase-2 closure notes); the D4 Outcome cell and the Noise-constants row are untouched. |
| 6 | T6 (01-01, D-01/D-04): With zero mapping flags, mappings resolve from `PULLPIPE_CONFIG` or the XDG default and pass through the same `Config::validate()` | ✓ VERIFIED | src/config.rs unchanged since the prior pass; lib unit tests green this pass (6/6: `n_mappings_flag_and_toml`, `precedence_flags_replace_toml`, `strict_toml_rejects_unknown_field`, `loopback_range_ok`, `validate_is_io_free`, `port_zero_rejected` — names from this run's output). |
| 7 | T7 (01-02 suite truths): The spawn-based behavioral suites (`tests/cli_surface.rs`, `tests/security_policy.rs`) exist with the mandated names and assert the locked copy | ✓ VERIFIED | Both test files unchanged since the prior pass (diffstat empty); re-enumerated green this pass — security_policy 5/5 (`refuses_non_loopback`, `warns_then_binds_non_loopback`, `rejects_privileged_port`, `rejects_privileged_port_toml`, `rejects_non_loopback_toml`), cli_surface 5/5. Never weakened, renamed, or skipped. The historical override stays retired (documentation-only). |
| 8 | T8 (01-03 toolchain pair): `zig version` prints 0.17.0 and cargo-zigbuild 0.23.4 is on the dev machine | ✓ VERIFIED | Re-run this pass: `zig version` → `0.17.0`; `~/.cargo/bin/cargo-zigbuild --version` → `cargo-zigbuild 0.23.4` (the pinned binary per the user-authorized substitution in 01-03-SUMMARY.md). |
| 9 | T9 (01-03 musl build): `cargo zigbuild --release --target x86_64-unknown-linux-musl` succeeds and `file` reports `statically linked` | ✓ VERIFIED | Re-run this pass from the CURRENT tree: zigbuild → exit 0 (17.1s); `file target/x86_64-unknown-linux-musl/release/pullpipe` → `… statically linked, stripped`. Independently, CI run 46575291786's musl-static job steps `cargo build --release --target x86_64-unknown-linux-musl` and `file … | grep -qE 'statically linked|static-pie linked'` both succeeded on this tree. Never assumed from build success alone. |
| 10 | T10 (01-03 Windows gate): `cargo check --target x86_64-pc-windows-msvc` succeeds locally | ✓ VERIFIED | Re-run this pass → `WINDOWS_CHECK_OK` (exit 0). The real Windows build is additionally proven green on this exact tree by CI run 46575291786 (`check (windows-latest)` success). |
| 11 | T11 (01-03 CI shape): ci.yml contains the 3-OS matrix (fmt --check → clippy -D warnings → test --all-targets) plus a musl-static ubuntu job ending in a phrase-asserting `file` gate | ✓ VERIFIED | .github/workflows/ci.yml re-read in full this pass: `check` job, matrix `os: [ubuntu-latest, macos-latest, windows-latest]`, `fail-fast: false`, steps exactly `cargo fmt --all -- --check` / `cargo clippy --all-targets -- -D warnings` / `cargo test --all-targets` — unchanged. musl-static job: checkout/toolchain/cache actions now pinned to full SHAs (closing WR-01/WR-02), toolchain channel still resolves from rust-toolchain.toml (=1.85), explicit `rustup target add` present (WR-03 closed as false-positive — proven load-bearing), `musl-tools` install, release musl build, terminal `file … | grep -qE 'statically linked|static-pie linked'` gate UNCHANGED, grep last in the pipe. Full bijection with the pinned-action refs confirmed in the run log. |
| 12 | T12 (01-03 local hygiene): `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` green locally, with rustfmt.toml and .gitattributes committed | ✓ VERIFIED | Re-run this pass: fmt exit 0 (no diff), clippy exit 0 under `-D warnings`, `cargo test --all-targets` exit 0 — the first fully-green local full-suite of the phase-1 report lineage (the two previously-red legs are green; see re_verification.gaps_closed). rustfmt.toml / .gitattributes unchanged since the prior pass. |
| 13 | T13 (01-01 manifest + D-08 dev-only): The pinned manifest builds green and yamux/snow/tokio-util/futures/assert_cmd/predicates never enter the normal dependency graph | ✓ VERIFIED | Cargo.toml / Cargo.lock diffstat empty since the prior pass — every pin intact (`=1.54.0` tokio, `=4.6.7` clap, `=1.0.229` serde, `=1.1.8` toml, dev-only yamux `=0.14.1` / snow `=0.10.0` / tokio-util / futures / assert_cmd / predicates; rust-toolchain.toml `channel = "1.85"`). `cargo tree -e normal` this pass → **0 prohibited edges**. Debug, clippy, windows-check, and musl builds all green this pass. |

**Score:** 13/13 truths verified (13 ✓ VERIFIED; 0 PASSED (override), 0 present-but-behavior-unverified)

### Prohibitions (must-NOT checks, plan frontmatter `flagged: true` → disposition at verification)

| # | Requirement | Statement (abridged) | Disposition | Enforcement evidence |
|---|-------------|---------------------|-------------|----------------------|
| P1 | SEC-01 (01-01) | MUST NOT bind non-loopback without a visible stderr warning naming that address — including TOML-sourced mappings | NOT VIOLATED | policy.rs unchanged; security_policy 5/5 green locally; shell-parent refusal + warn-then-bind (warning names `0.0.0.0:54333`, ALIVE proof, SIGINT 0) re-run this pass. |
| P2 | SEC-02 (01-01) | MUST NOT lead the privileged-port error copy with elevation as the remedy | NOT VIOLATED | Locked copy confirmed this pass at runtime (`privileged port 80 (<1024). Choose a port in 1024..=65535, or run with elevated privileges …`); unprivileged choice leads. `rejects_privileged_port` asserts the hint — green. |
| P3 | OPS-01 (01-01) | MUST NOT ship per-role executables or omit any role from `pullpipe --help`; each role with an English usage example | NOT VIOLATED | Single `[[bin]]` (Cargo.toml, unchanged); all 4 help surfaces exit 0 (shell-parent this pass); `cli_surface::help_per_role` green (incl. the remote `--dial-timeout … [default: 10]` leg). |
| P4 | SEC-02 (01-02) | MUST NOT let the TOML path diverge from the CLI path in error behavior | NOT VIOLATED | Both surfaces flow through `Config::validate()` (unchanged); `rejects_privileged_port_toml` + `rejects_non_loopback_toml` green locally. |
| P5 | OPS-03 (01-03) | MUST NOT certify the Linux artifact as static on build success alone — CI must `file`-gate and fail the job for a non-static link type | NOT VIOLATED (LLM judgment, human-resolved) | Gate UNCHANGED this round at ci.yml:29: `file target/x86_64-unknown-linux-musl/release/pullpipe \| grep -qE 'statically linked\|static-pie linked'` — `file` check present, grep terminal; both accepted phrases assert a static link type. The WR-01/02/03 edits touched only action refs and the target-add line — the gate itself is byte-identical to the human-resolved wording and its step is GREEN in run 46575291786. Carried in the Advisory frontmatter. |
| P6 | OPS-01 (01-04) | MUST NOT let spike findings leak into PROJECT.md as prose — Key Decisions receives only the locked sentences | NOT VIOLATED (LLM judgment, evidence-backed) | PROJECT.md delta this pass = two appended "closure-note" rows + section-state updates; D4 Outcome cell and Noise-constants row untouched. Non-authoritative verifier verdict. |
| P7 | — (01-04 duplicate) | (duplicate of P6/P3 intent) | NOT VIOLATED | See P6 / P3. |

All 7 prohibition entries have enforcement evidence this pass (5 test-enforced with local green runs; 2 artifact/judgment-backed, one human-resolved by the user and re-confirmed by CI). None is dispositioned UNVERIFIED, so no fail-closed prohibition flag feeds the decision tree.

### Why This Report Went Stale, and the Re-Verification

The previous report (digest `d8d3ffe1…`) certified the tree as of 2026-11-30. Since then, four commits landed; the covered-set deltas are:

| File | Delta | Phase-1 verdict this pass |
|------|-------|---------------------------|
| `.github/workflows/ci.yml` | b2ca0ba → SHA-pinned all three actions + dropped `rustup target add`; c4fc3d0 → re-pinned dtolnay to its stable-branch SHA (the v1 tag SHA lacks rust-toolchain.toml autodetect and broke all jobs); bd6e048 → restored `rustup target add` (experimental removal broke musl-static with E0463) | VERIFIED — WR-01/WR-02/WR-03 closed; matrix, cargo gates, and the `file \| grep` gate unchanged; run 46575291786 (head bd6e048 = local HEAD) GREEN on all four jobs, file-gate step green. |
| `src/cli.rs` (+1) | 969eccb: `allow_hyphen_values = true` on `--dial-timeout` (phase-2 D-03 fix) | VERIFIED — remote-only attribute; role surfaces and locked copy untouched; cli_surface 5/5 green (dial_timeout_parse now green). |
| `src/remote.rs` (+74) | 9de82c4: phase-2 WR-07/IN-03/04/06 fixes (bound resolve await, failure reporting, close accounting, peek assert) | VERIFIED — phase-1 truth substance ("remote --connect validates its target and holds") unaffected; clap validation unchanged; suite green. No phase-1 locked copy lives in remote.rs. |
| `.planning/PROJECT.md` | Phase-1 refresh + Phase-2 closure Key-Decision rows appended; Validated/Active section moves | VERIFIED — planning doc; D4/Noise decision cells untouched (criterion 5 intact). |

Everything else in the covered set is bit-identical to the prior pass (diffstat empty for Cargo.toml, Cargo.lock, rust-toolchain.toml, rustfmt.toml, .gitattributes, .gitignore, README.md, examples/spike.rs, src/policy.rs, src/config.rs, src/local.rs, src/relay.rs, src/logging.rs, src/main.rs, src/lib.rs, the three test files).

### CI Pin Verification (the WR-01/WR-02/WR-03 closure, machine-verified)

`gh run view 46575291786` (repo pfmiles/pullpipe): **status completed, conclusion success**, headSha `bd6e048af120d37aa1f80aaecf0e2c3c46f4402b` = local HEAD, event push on `main`. Job verdicts: `check (ubuntu-latest)` success, `check (macos-latest)` success, `check (windows-latest)` success, `musl-static` success — **4/4 green**.

musl-static step list (verbatim from the API): `Run actions/checkout@11d5960a326750d5838078e36cf38b85af677262` success · `Run dtolnay/rust-toolchain@39008827e6b4319a349e9a42dfc90579dd25f1ca` success · `Run rustup target add x86_64-unknown-linux-musl` success · `Run sudo apt-get update && sudo apt-get install -y musl-tools` success · `Run cargo build --release --target x86_64-unknown-linux-musl` success · `Run file target/x86_64-unknown-linux-musl/release/pullpipe | grep -qE 'statically linked|static-pie linked'` success.

- **WR-01 (CI latest-stable vs repo-pinned 1.85):** CLOSED. dtolnay now pinned to its stable-branch SHA with channel autodetect intact → CI builds 1.85 from `rust-toolchain.toml`, the same channel the local toolchain uses.
- **WR-02 (mutable action refs):** CLOSED. All three `uses:` refs are full commit SHAs (checkout `11d5960…`, rust-cache `d1527c8…`, rust-toolchain `3900882…`).
- **WR-03 (redundant `rustup target add`):** CLOSED as false-positive. First iteration (b2ca0ba) removed the line; the dl-related dependency needs the musl std the action's `targets` input does not fully install on this combo → musl-static failed (E0463). Line restored in bd6e048; run 46575291786 proves it load-bearing: the restored step AND the subsequent build AND the file gate are all green.

### Required Artifacts

`gsd_run query verify.artifacts` on all four PLAN files (re-run this pass): **17/17 all_passed, exit 0** (01-01: 7/7, 01-02: 3/3, 01-03: 4/4, 01-04: 3/3). Substance and wiring re-confirmed by reading each file this pass (or its empty diffstat).

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml`, `Cargo.lock` | Pinned manifest, dev-only spike crates, release profile | ✓ VERIFIED | Unchanged; all exact pins + single bin + `[profile.release]` intact; D-08 dev-only graph clean (`cargo tree -e normal` 0 edges). |
| `rust-toolchain.toml` | MSRV pin | ✓ VERIFIED | `channel = "1.85"` (+rustfmt/clippy components) — the channel CI now honors. |
| `.gitignore` | `/target` hygiene | ✓ VERIFIED | Unchanged; working tree holds no target noise. |
| `src/cli.rs` | clap derive three-role surface + TargetAddr | ✓ VERIFIED | Re-read; only delta is +`allow_hyphen_values` on `--dial-timeout`; role help/usage surfaces green. |
| `src/config.rs` | Mapping model + D-01/D-04 resolution | ✓ VERIFIED | Unchanged; 6/6 lib tests green. |
| `src/policy.rs` | Pure pre-bind SEC-01/SEC-02 validation | ✓ VERIFIED | Unchanged; socket-free; locked copy; 5 security_policy + 3 policy tests green. |
| `src/logging.rs` | tracing init to stderr, TTY ANSI | ✓ VERIFIED | Unchanged. |
| `src/main.rs` | parse, resolve, dispatch, exit-code split | ✓ VERIFIED | Unchanged; usage→2 / runtime→1 split exercised by suite. |
| `src/local.rs` / `src/remote.rs` / `src/relay.rs` (+ `src/pump.rs`) | Role bodies: validate→bind/hold→SIGINT 0 | ✓ VERIFIED | local/relay unchanged; remote.rs delta is phase-2-owned and doesn't touch the phase-1 contract; direct_m0 7/7 + pump_m0 4/4 green. |
| `src/lib.rs` | Module facade | ✓ VERIFIED | Unchanged; exports all modules. |
| `tests/cli_surface.rs` | assert_cmd behavioral tests of the CLI contract | ✓ VERIFIED | Unchanged file; 5/5 green this pass (incl. the previously-red dial_timeout_parse — now green). |
| `tests/security_policy.rs` | SEC-01/SEC-02 startup tests, CLI+TOML parity | ✓ VERIFIED | Unchanged; 5/5 green locally. |
| `tests/profile.rs` | `profile::release_flags` + unwind proof | ✓ VERIFIED | Unchanged; 2/2 green. |
| `examples/spike.rs` | Rerunnable spike; every `#[test]` is the D4/Noise evidence | ✓ VERIFIED | Unchanged; 6/6 green. |
| `.planning/research/SPIKE-yamux-snow.md` | Standalone spike report (D-07) | ✓ VERIFIED | Unchanged; both locked pattern strings present. |
| `.planning/PROJECT.md` | Key Decisions D4 pin + Noise row | ✓ VERIFIED | Delta = appended closure rows only; D4 + Noise cells untouched. |
| `.github/workflows/ci.yml`, `README.md`, `rustfmt.toml`, `.gitattributes` | CI baseline, build-matrix docs, hygiene files | ✓ VERIFIED | ci.yml re-keyed onto immutable SHAs with the phase-1 shape preserved and proven green (run 46575291786); the other three unchanged. |

### Key Link Verification

`gsd_run query verify.key-links` on all four PLAN files (re-run this pass): **8/8 all_verified, exit 0** (01-01: 3/3, 01-02: 2/2, 01-03: 1/1, 01-04: 2/2).

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| `src/main.rs` | `src/config.rs` | `Config::validate()` runs before any role run, on both flags and TOML paths | ✓ WIRED | Pattern found in source. |
| `src/local.rs` | `src/policy.rs` | bind only after validation cleared mapping #0 | ✓ WIRED | Pattern found in source; policy socket-free test green. |
| `Cargo.toml` | `examples/spike.rs` | dev-deps + tokio io-util provide every spike API | ✓ WIRED | Pattern found in source; spike 6/6 green. |
| `tests/cli_surface.rs` | `src/cli.rs` | assert_cmd spawns the real binary | ✓ WIRED | Pattern found in source; 5/5 green. |
| `tests/security_policy.rs` | `src/policy.rs` | identical locked copy on both surfaces | ✓ WIRED | Pattern found in source; 5/5 green. |
| `.github/workflows/ci.yml` | `Cargo.toml` | CI ensures the release profile and full suite hold on all three OSes | ✓ WIRED | Pattern found in target; proven green on this tree by run 46575291786. |
| `examples/spike.rs` | `Cargo.toml` | dev-dependencies only (D-08) | ✓ WIRED | `spike_deps_are_dev_only` green + `cargo tree -e normal` 0 prohibited edges. |
| `.planning/research/SPIKE-yamux-snow.md` | `.planning/PROJECT.md` | report records findings; PROJECT.md gets only locked sentences | ✓ WIRED | Target referenced; scoped update re-verified. |

### Data-Flow Trace (Level 4)

**N/A — not applicable.** CLI/scaffolding crate; no components render dynamic data and no API routes return query-backed payloads. The one "rendered" surface is CLI help/error/log text, traced at string-copy level (locked bytes asserted by tests and reproduced in this pass's shell-parent runs).

### Behavioral Spot-Checks

All run by this verifier via shell-parent spawns of the REAL binary (`target/debug/pullpipe`, rebuilt green from the current tree); each completed well under 10s; no state mutated beyond transient `/tmp` log files.

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Top-level + per-role help (OPS-01) | `pullpipe {,--local,--remote,--relay} --help` | all 4 exit 0 | ✓ PASS |
| Privileged-port rejection (SEC-02) | `pullpipe local --listen 127.0.0.1:80 --target db.internal:5432` | locked copy `privileged port 80 (<1024)…` printed | ✓ PASS |
| Non-loopback refusal (SEC-01) | `pullpipe local --listen 0.0.0.0:54321 --target db.internal:5432` | locked copy `non-loopback listen addresses require --allow-non-loopback` printed | ✓ PASS |
| Warn-then-bind alive proof (SEC-01) | `pullpipe local --allow-non-loopback --listen 0.0.0.0:54333 …` → poll → SIGINT | warning naming `0.0.0.0:54333`; process ALIVE after warning; SIGINT exit 0 | ✓ PASS |
| Build gates | fmt `--check` · clippy `--all-targets -D warnings` · test `--all-targets` · windows `check` · musl zigbuild + `file` | all exit 0 this pass | ✓ PASS |

The full suite battery (`cargo test --all-targets`, single run this pass, exit 0) additionally re-exercises every behavioral contract: lib 6/6, cli_surface 5/5, direct_m0 7/7, profile 2/2, pump_m0 4/4, security_policy 5/5, spike 6/6 — **35/35 green**, including the two legs that were red in the previous report.

### Probe Execution

**N/A — no probes declared.** Neither conventional `scripts/*/tests/probe-*.sh` nor PLAN/SUMMARY probe declarations exist. Verification is carried by cargo tests, CI gates, and the spot-checks above.

### Requirements Coverage

Cross-reference (Step 6): the union of the four PLAN frontmatter `requirements:` fields is exactly {OPS-01, SEC-01, SEC-02, OPS-03}. REQUIREMENTS.md and ROADMAP.md were not modified this pass (constraint), and the phase-1 mapping is unchanged from the prior report: exactly {SEC-01, SEC-02, OPS-01, OPS-03} → Phase 1. **Orphaned requirement IDs: NONE in either direction.**

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ---------- | ----------- | ------ | -------- |
| OPS-01 | 01-01, 01-02 | Single binary, three roles via CLI, `--help` + argument validation | ✓ SATISFIED | Truths 2, 6, 13; cli_surface 5/5 green; 4/4 help surfaces exit 0; 17/17 artifacts, 8/8 links. |
| SEC-01 | 01-01, 01-02 | Loopback hard default; explicit option + warning for non-loopback | ✓ SATISFIED | Truth 3; policy.rs unchanged + socket-free; security_policy 5/5 green; refusal + warn-then-bind spot-checks pass. |
| SEC-02 | 01-01, 01-02 | Privileged port (<1024) fails immediately with clear, actionable error | ✓ SATISFIED | Truth 4; pre-bind validation; security_policy privileged tests green; runtime locked copy reproduced. |
| OPS-03 | 01-02, 01-03, 01-04 | Static musl single binary; panic=abort, lto, strip release profile | ✓ SATISFIED | Truths 1, 8-12; profile 2/2; local zigbuild + `file` static green; CI musl-static job + file-gate step green on bd6e048. |

### Decision Coverage (verify_decisions gate, non-blocking)

The gate's own resolver reports `skipped — CONTEXT.md missing` this pass (it looks for a repo-root CONTEXT.md). The phase's 01-CONTEXT.md is unchanged since the prior pass, where the same gate reported 11/11 trackable decisions honored with `blocking: false`, and no tracked decision was altered by the four intervening commits (three touch only ci.yml; one appends planning docs). Decision coverage therefore holds by carry-over. Non-blocking either way.

### Test Quality Audit summary

All seven suites ran to completion green this pass (35/35), assertion levels unchanged (value/behavioral against locked literals and the real binary), 0 skipped/ignored tests, no circular expected-value generation. The two deliberate `panic!`s remain functional test components (unwind proof; early-exit detection). No BLOCKER, no WARNING in phase-1 scope.

### Anti-Patterns Found

Debt-marker gate (`TBD`/`FIXME`/`XXX`) over the covered implementation files — re-run this pass: **0 matches → no BLOCKER.** Warning-level patterns (TODO/HACK/PLACEHOLDER/"not yet implemented"): 0. `unimplemented!`/`todo!`: 0. No stubs in the covered sources. The ci.yml edits introduce no markers. Working tree carries no extra modifications (`git status`: only the pre-existing untracked `.planning/ui-reviews/`; no tracked file modified by verification).

### Advisory (New Scope, Unevidenced)

Re-verification ran, so this section is mandatory. **No new-scope unevidenced finding was detected this pass**: the covered-set deltas are all in-contract (ci.yml pin-hardening per the review ledger; two phase-2-owned source fixes; planning-doc appends), and every truth carries deterministic evidence (named local test runs + `gh run view` machine-read of run 46575291786). The one standing advisory is the carried-forward judgment-tier item in the frontmatter `advisory:` list — the `static-pie linked` gate-widening (91a7aee), which is unchanged this round, preserves the OPS-03 prohibition's purpose, was human-resolved by the user (01-UAT.md, 2026-10-23), and whose enforcement step is green in the latest CI run. Advisory, not blocking; does not revert any completed must-have.

### Human Verification

N/A — infrastructure/foundation phase with no user-facing elements; every acceptance criterion is verifiable programmatically and was verified (local gates + machine-read CI verdicts). The one plan-declared human check (01-03-PLAN task 2: push and confirm the 3-OS Actions matrix green) is doubly resolved: the user's 2026-10-23 confirmation (01-UAT.md) and, for this exact tree, the green run 46575291786 read from the Actions API. No ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truth, no abstained non-inferable truth, no open human item.

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | OPS-03's "~500 KiB" size target vs the current 1.8 MiB musl artifact | Phase 5 | ROADMAP Phase 5 goal carries "final ~500 KiB static musl binaries"; plan 01-03's flagged-assumption disposition: Phase 5 optimization checkpoint, not a Phase 1 gate. |

The prior pass's second deferred item (the `dial_timeout_parse`(b) red leg) is CLOSED this pass — green locally (`allow_hyphen_values`, 969eccb) and green in CI — so it is removed from the deferred list and recorded under `re_verification.gaps_closed`.

### Gaps Summary

**No gaps found.** All 5 ROADMAP success criteria and all 13 merged PLAN must-haves resolve to ✓ VERIFIED on the current tree (HEAD bd6e048): 17/17 artifacts pass, 8/8 key links wired, debt-marker gate clean, 35/35 tests green locally, and CI run 46575291786 green on all four jobs (3-OS check matrix + musl-static with its terminal `file | grep` gate). The review-ledger staleness trigger is closed: WR-01/WR-02 fixed by SHA pins (toolchain channel still from `rust-toolchain.toml` = 1.85), WR-03 closed as a false positive with the restored `rustup target add` proven load-bearing. One informational deferred item (the ~500 KiB size checkpoint) remains explicitly carried by Phase 5. Status is `passed`.

---

_Verified: 2026-12-01T04:31:11Z_
_Verifier: gsd-verifier (DeepSeek Harness)_
