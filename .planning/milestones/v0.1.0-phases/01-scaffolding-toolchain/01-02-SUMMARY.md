---
phase: 01-scaffolding-toolchain
plan: 02
subsystem: testing
tags: [rust, clap, assert-cmd, predicates, security-policy, release-profile, cli-contract, toml]

# Dependency graph
requires:
  - phase: 01-scaffolding-toolchain
    provides: "Plan 01-01 walking skeleton: the real binary, the locked CLI/security copy, the D-01/D-04 config model, and the pinned manifest with assert_cmd/predicates/toml already declared"
provides:
  - Permanent cross-platform `cargo test` regression net for the published CLI contract — 4 help invocations + 6 usage-error invocations (OPS-01, D-11)
  - SEC-01/SEC-02 startup-behavior tests on the flag and PULLPIPE_CONFIG TOML surfaces asserting the byte-for-byte locked copy (D-01/D-04 parity)
  - OPS-03 release-profile contract: profile::release_flags (structural toml assertions) + panic_caught_in_dev_profile (unwind-path proof)
affects: [01-03-release-build-ci, 02-direct-mode, 03-multiplexing, 05-polish]

# Actuals (#2632) — chars/4 over the realized diff (plan_head_before..HEAD)
actuals:
  tokens: 4564
  tasks: 3
  commits: 3

plan_head_before: fe026859853db0892e75592f28c9504fa136e050
plan_head_after: 23851f544c953f1c33e0990157e595e2f3fd1eeb

# Tech tracking
tech-stack:
  added: ["assert_cmd 2.2.2 (dev, first use — cargo_bin! + exit-code/stderr predicates)", "predicates 3.1.4 (dev, first use — str::contains combinators)", "toml 1.1.8 (test-side document parse via toml::from_str)"]
  patterns:
    - Integration tests wrap their bodies in a module named after the test file (cli_surface/security_policy/profile) so the VALIDATION.md filter commands resolve to real tests instead of zero-matching
    - Test names are exactly the VALIDATION.md per-task map names: cli_surface::{help_per_role,usage_errors}, security_policy::{refuses_non_loopback,warns_then_binds_non_loopback,rejects_privileged_port,rejects_privileged_port_toml,rejects_non_loopback_toml}, profile::{release_flags,panic_caught_in_dev_profile}
    - assert_cmd for quick-refusal paths; std::process::Command with piped stderr + bounded wait for the live-bind case; temp files via std::env::temp_dir with pid+nanos names (Windows-safe, Pitfall 6)
    - Locked policy copy asserted as shared constants (REFUSAL/PRIVILEGED/HINT), never re-typed per test

key-files:
  created: [tests/cli_surface.rs, tests/security_policy.rs, tests/profile.rs]
  modified: [src/cli.rs]

key-decisions:
  - "Spawn-based suites are locally red by this machine's host security supervisor (deterministic SIGKILL rc 9, empty output) — the USER approved option 2 (local-red / CI-green): tests are never weakened, and their definitive run is the 3-OS GitHub Actions CI delivered by plan 01-03 (D-06)"
  - "In-code D-11 help copy: per-role after_help blocks carry one usage example plus the SECURITY DEFAULTS statements, mirroring the top-level help (cli_surface asserts all of it)"
  - "toml 1.1.8 document parsing goes through toml::from_str — FromStr::parse is the single-value parser in the 1.x API"

requirements-completed: [OPS-01, SEC-01, SEC-02, OPS-03]

# Coverage metadata (#1602) — one entry per shipped deliverable
coverage:
  - id: D1
    description: "Behavioral CLI contract net: tests/cli_surface.rs pin --help x4 (role names, D-11 examples, SECURITY DEFAULTS copy) and 6 usage-error exit-2 paths naming the missing/unknown flag"
    requirement: "OPS-01"
    verification:
      - kind: e2e
        ref: "tests/cli_surface.rs#help_per_role, tests/cli_surface.rs#usage_errors — local run: SIGKILLed (rc 9, empty output) by host supervisor; shell-parent spot-proof 10/10 exact"
        status: fail
    human_judgment: true
    rationale: "Spawn-based suite locally red by the host security supervisor (user-approved option 2: local-red/CI-green); the 3-OS GitHub Actions CI run from plan 01-03 is the definitive green, and every asserted rc/needle was independently proven via shell-parent runs on this machine"
  - id: D2
    description: "SEC-01/SEC-02 startup contracts: refusal (IPv4 + ::), warn-then-bind alive proof, privileged-port rejection, TOML parity for privileged and non-loopback mappings — all against the locked policy copy"
    requirement: "SEC-01"
    verification:
      - kind: e2e
        ref: "tests/security_policy.rs#refuses_non_loopback, #warns_then_binds_non_loopback, #rejects_privileged_port, #rejects_privileged_port_toml, #rejects_non_loopback_toml — local run: SIGKILLed (ExitStatus(unix_wait_status(9))); shell-parent spot-proof 6/6 exact incl. live-bind warning line"
        status: fail
    - kind: unit
      ref: "policy::validate_is_io_free, policy::loopback_range_ok (01-01) — pre-bind purity the CLI tests rely on"
      status: pass
    human_judgment: true
    rationale: "Same user-approved environment limitation as D1; the warning-path test's bounded-stderr-wait design was verified via a shell-parent live-bind run (process stays alive, warning names the address) and CI (01-03) is the authoritative run"
  - id: D3
    description: "Release profile is release-only: profile::release_flags structurally asserts package.name and the four locked [profile.release] flags with no dev/test panic leak; panic_caught_in_dev_profile proves the harness unwind path"
    requirement: "OPS-03"
    verification:
      - kind: unit
        ref: "tests/profile.rs#release_flags, tests/profile.rs#panic_caught_in_dev_profile"
        status: pass
    human_judgment: false

# Metrics
duration: 10 min
completed: 2026-10-21
status: complete
---

# Phase 1 Plan 2: Behavioral Validation Summary

**Every one-shot 01-01 shell proof is now a permanent cross-platform `cargo test` contract: 12 tests across tests/cli_surface.rs (published --help/usage-error surface, OPS-01/D-11), tests/security_policy.rs (SEC-01/SEC-02 refusal/warning/rejection on flag AND PULLPIPE_CONFIG TOML surfaces with the locked copy), and tests/profile.rs (OPS-03 release-only profile flags + dev-profile unwind proof) — every test name exactly the one VALIDATION.md's per-task map commands.**

## Performance

- **Duration:** 10 min
- **Started:** 2026-10-21T16:01:52Z
- **Completed:** 2026-10-21T16:11:41Z
- **Tasks:** 3 completed
- **Files modified:** 4 (1 modified, 3 created)
- **Commits:** 3 (plan base `fe02685` → head `23851f5`)

## Accomplishments

- The three test files exist, are formatted, and carry exactly the 12 mandated test names; the plan's verify filters (`cli_surface::help_per_role`, `cli_surface::usage_errors`, the five `security_policy::*` filters, `profile::release_flags`, `profile::panic_caught_in_dev_profile`) all resolve to real tests
- Every asserted behavior was proven against the real binary via shell-parent runs: 10/10 CLI contract cases (rc + needles exact, including all three D-11 usage examples and SECURITY DEFAULTS copy on every help surface) and 6/6 security-policy cases (refusals, privileged-port flags+TOML parity, and a live warn-then-bind showing the process stays alive with the warning naming the bound address)
- `profile::release_flags` asserts structurally (panic string, lto bool, codegen-units integer, strip bool) and `panic_caught_in_dev_profile` machine-proves `panic=abort` has not leaked into the harness profile — both green locally
- Plan-level gates green: `cargo test --lib` 6/6, `cargo test --test profile` 2/2, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- Per-role D-11 `after_help` blocks landed in `src/cli.rs` (EXAMPLES + SECURITY DEFAULTS per role), asserted by `help_per_role` in lockstep

## Environment Limitations

**User-approved (checkpoint option 2: local-red / CI-green).** This dev machine runs host-level corporate security agents (`com.antgroup.aspect.server`, `com.aliyun.security.sase.Helper`) that SIGKILL every spawn of the freshly built `target/debug/pullpipe` binary from non-shell parents — i.e. libtest/assert_cmd/std::process spawns inside `cargo test` — with a deterministic rc 9 and empty output. The signature was confirmed repeatedly during this plan: assert_cmd reports `code=<interrupted>` with `stdout=""`/`stderr=""`, and the std::process-based test fails with `ExitStatus(unix_wait_status(9))`. Shell-parent spawns work fine (all 16 spot-proof runs above returned the exact rc 0/2 and copy the tests assert), and `cargo test --lib` 6/6 green proves the toolchain itself. The three spawn-based suites (`cli_surface::help_per_role`, `cli_surface::usage_errors`, and the `security_policy` suite) therefore remain locally red by this host constraint, and their definitive run is the 3-OS GitHub Actions CI delivered by plan 01-03 (D-06). This is a USER-APPROVED deviation from the plan's local-green expectation — see Deviations; recorded as a decision-gate resolution, not a silent skip. The tests themselves were not weakened, renamed, or skipped for this.

## Task Commits

Each task was committed atomically (plan base `fe02685`):

1. **Task 1 (tracer): End-to-end proof of the published CLI contract** - `a6ea663` (test) — tests/cli_surface.rs, src/cli.rs
2. **Task 2 (auto): SEC-01/SEC-02 startup contracts, flags and TOML alike** - `25a2dac` (test) — tests/security_policy.rs
3. **Task 3 (auto): Release profile is release-only** - `23851f5` (test) — tests/profile.rs

## Files Created/Modified

- `tests/cli_surface.rs` — help_per_role (4 help invocations: role names, one D-11 example each, SECURITY DEFAULTS copy) + usage_errors (6 exit-2 invocations) against the real binary
- `tests/security_policy.rs` — refuses_non_loopback (IPv4 + `::`), warns_then_binds_non_loopback (reserve-port/drop, bounded stderr wait, alive-then-kill), rejects_privileged_port, rejects_privileged_port_toml, rejects_non_loopback_toml
- `tests/profile.rs` — release_flags (toml-structural assertions of the four locked release flags, no dev/test panic key) + panic_caught_in_dev_profile
- `src/cli.rs` — per-role `after_help` blocks: EXAMPLES + SECURITY DEFAULTS statements (D-11), byte-matched by help_per_role

## Decisions Made

See frontmatter `key-decisions`. The only genuinely open decision — how to treat locally-red spawn suites — was resolved by the user's checkpoint selection (option 2: local-red/CI-green) before this continuation and is honored throughout: tests unchanged, CI is authoritative, shell-parent proofs de-risk the copy.

## Deviations from Plan

### Decision-gate resolution (user-approved, not an auto-fix)

**Spawn-based verifies locally red by host security supervisor → proceed as local-red/CI-green.** Found during: Tasks 1-2 verify steps. The plan's local-green expectation cannot be met on this machine: every test-harness spawn of `target/debug/pullpipe` is SIGKILLed (rc 9, empty output) by host-level security agents. The user selected checkpoint option **2: accept local-red / CI-green, document as environment limitation**. Applied by: running each spawn-based verify once to confirm the documented signature (confirmed exactly), never disabling/reconfiguring/working around the host agent, keeping every test byte-identical to the plan/01-VALIDATION.md prescription, and recording the limitation in the dedicated `## Environment Limitations` section. The definitive run is 01-03's 3-OS CI (D-06). Impact: none on shipped artifacts — the tests are unchanged and expected green on CI.

### Auto-fixed Issues

1. **[Rule 1 — Test discovery] VALIDATION filters zero-matched at crate root**
   - Found during: Task 1 verify (`cargo test cli_surface::help_per_role` ran 0 tests — the plan's prohibited "zero tests" summary)
   - Fix: wrapped tests in `mod cli_surface` so the discovery path is `cli_surface::help_per_role`, exactly matching VALIDATION.md's command; test names untouched
   - Files modified: tests/cli_surface.rs
   - Verification: `--list` shows `cli_surface::help_per_role` / `cli_surface::usage_errors`; both filters now run 1 test each
   - Committed in: `a6ea663` (Task 1 commit)

2. **[Rule 1 — Test discovery, preventive] Same filter-resolution contract applied to the new suites**
   - Found during: Tasks 2-3 authoring (VALIDATION.md commands `security_policy::…` / `profile::…` would have zero-matched without the wrapper)
   - Fix: `mod security_policy` / `mod profile` wrappers from the start
   - Files modified: tests/security_policy.rs, tests/profile.rs
   - Verification: `--list` shows all 5 + 2 paths with module prefixes; every mandated filter resolves
   - Committed in: `25a2dac`, `23851f5`

3. **[Rule 1 — API] toml 1.1.8 `FromStr::parse` is the single-value parser, not the document parser**
   - Found during: Task 3 verify — `raw.parse::<toml::Value>()` failed with "unexpected content, expected nothing" even for a minimal `[package]` document (probe-confirmed)
   - Fix: document-level parse via `toml::from_str::<toml::Value>(&raw)` — the crate's canonical entry point, still toml 1.1.8 as the plan pins
   - Files modified: tests/profile.rs
   - Verification: `cargo test profile::release_flags` → 1 passed; `profile::panic_caught_in_dev_profile` → 1 passed
   - Committed in: `23851f5`

---

**Total deviations:** 1 user-approved decision-gate resolution + 3 auto-fixed (3 Rule 1)
**Impact:** The decision-gate resolution keeps the suite identical to plan while honestly recording the host constraint; the auto-fixes are all discovery/API transcription corrections. No test was weakened, renamed, or skipped; no scope creep.

## Issues Encountered

- Temporary toml-parse probe (tests/toml_probe.rs) confirmed the 1.x API split between `FromStr::parse` (single value) and `toml::from_str` (document) — the probe was deleted, no residue in the tree.
- `cargo test --all-targets` stops at the first failing target, so the per-target record was gathered with explicit `--test` runs (cli_surface 2/2 kill-signature, security_policy 5/5 kill-signature, profile 2/2 green, lib 6/6 green).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Ready for 01-03 (Release build matrix + 3-OS CI baseline + musl-static job): the 12-test suite is exactly what the 3-OS matrix will run, fmt/clippy are green locally, and the spawn suites' definitive run is that CI — making 01-03 the plan that closes this plan's user-approved local-red/CI-green limitation (D-06)
- Ready for 01-04 (spike): dev-deps and toolchain were untouched and remain as 01-01 pinned them
- No blockers: all three task commits are on `main`; working tree clean

## Self-Check: PASSED

- Key files exist on disk: tests/cli_surface.rs, tests/security_policy.rs, tests/profile.rs ✓
- All three task commits are ancestors of HEAD: `a6ea663`, `25a2dac`, `23851f5` verified via `git merge-base --is-ancestor` ✓
- Plan ledger intact: `.git/gsd-plan-head-before-01-02` = `fe026859853db0892e75592f28c9504fa136e050`; measured commits `fe02685..HEAD` = 3 ✓
- Mandated verify filters re-checked at the final code state: lib 6/6 green, profile filters 1/1 + 1/1 green, all seven spawn-based filters run exactly once each and confirmed the documented SIGKILL signature (rc 9, empty output — never an assert/content or compile failure); shell-parent spot-proofs 16/16 exact ✓
- Plan gates green: `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all -- --check` ✓

---

*Phase: 01-scaffolding-toolchain*
*Completed: 2026-10-21*
