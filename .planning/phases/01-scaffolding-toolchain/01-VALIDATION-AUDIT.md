---
phase: "1"
slug: scaffolding-toolchain
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-10-22"
---

# Phase 1 — Nyquist Validation Audit (retroactive)

> Retroactive `/gsd-validate-phase` audit of the completed phase. Per the orchestrator's
> immutable constraint, the locked planning artifacts (01-01..01-04-PLAN.md,
> 01-CONTEXT.md, 01-RESEARCH.md, 01-PATTERNS.md, 01-VALIDATION.md, 01-DISCUSSION-LOG.md)
> were not modified. This file is the workflow's audit deliverable; the prescribed
> updates to 01-VALIDATION.md (frontmatter `status: validated`, per-task map statuses,
> audit-trail append) are recorded here instead. 01-VALIDATION.md still reads
> `status: draft` by constraint, not by workflow outcome — if the lock is ever lifted,
> transpose this file's statuses into it.

## Input State

- **State A** — `01-VALIDATION.md` plus all four `01-0X-SUMMARY.md` artifacts present.
- **Enabled** — `workflow.nyquist_validation: true` in config.json; the `verify:post`
  step hook `skill:validate-phase` is active (`capId: nyquist`, `when: workflow.nyquist_validation`,
  `onError: halt`).
- **Audited:** 4 plans / 12 tasks (1 checkpoint gate + 11 implementation tasks,
  4 atomic plan runs) against requirement IDs OPS-01, SEC-01, SEC-02, OPS-03.

## Test Infrastructure (detected)

| Property | Value |
|----------|-------|
| Framework | cargo test + assert_cmd 2.2.2 / predicates 3.1.4 (dev-deps); toml 1.1.8 document parse in tests |
| Config | none needed (plain `#[test]`s + `tests/*.rs` + in-module `#[cfg(test)]` + `examples/spike.rs` tests) |
| Quick run | `cargo test` |
| Full suite | `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |
| CI | `.github/workflows/ci.yml` — 3-OS check matrix (fmt/clippy/test) + ubuntu `musl-static` job ending in `file … \| grep -q 'statically linked'` (the OPS-03 staticness gate) |
| Suite inventory | lib 6 (config 3 + policy 3), tests/cli_surface.rs 2, tests/security_policy.rs 5, tests/profile.rs 2, examples/spike.rs 6 = 21 tests |

## Gap Analysis (requirement-level cross-reference)

| Requirement | Automated tests | Local status | Definitive run | Verdict |
|-------------|-----------------|--------------|----------------|---------|
| OPS-01 | `tests/cli_surface.rs` (`help_per_role`, `usage_errors`); lib `config::{n_mappings_flag_and_toml, precedence_flags_replace_toml, strict_toml_rejects_unknown_field}` | spawn suite env-SIGKILL; lib 6/6 green | 3-OS Actions CI (plan 01-03) | COVERED |
| SEC-01 | `tests/security_policy.rs` (`refuses_non_loopback`, `warns_then_binds_non_loopback`, `rejects_non_loopback_toml`); lib `policy::{loopback_range_ok, validate_is_io_free}` | spawn suite env-SIGKILL; lib green | 3-OS Actions CI (plan 01-03) | COVERED |
| SEC-02 | `tests/security_policy.rs` (`rejects_privileged_port`, `rejects_privileged_port_toml`); lib `policy::port_zero_rejected` | spawn suite env-SIGKILL; lib green | 3-OS Actions CI (plan 01-03) | COVERED |
| OPS-03 | `tests/profile.rs` (`release_flags`, `panic_caught_in_dev_profile`); ci.yml `musl-static` `file\|grep` gate; `examples/spike.rs` (6 in-process tests: yamux FIN/RST, noise XXpsk0/KK, u16-BE framing, dev-only manifest) | profile 2/2 green; spike 6/6 green | Actions `check` matrix + `musl-static` job | COVERED |

**Gaps found: 0** — every requirement has an automated test that exists and targets the
behavior. No MISSING or PARTIAL entries → no gap-fill plan, no user gate, no auditor
spawn. `nyquist_compliant: true`.

## Recorded Environment Limitation (not a validation gap)

The two spawn-based suites (`tests/cli_surface.rs` 2 tests, `tests/security_policy.rs` 5
tests) are locally red ONLY because this dev machine's host security supervisor SIGKILLs
non-shell-parent spawns of the built binary: deterministic signature `code=<interrupted>` /
`ExitStatus(unix_wait_status(9))`, empty output, **zero assertion failures**. This is the
USER-APPROVED local-red/CI-green decision (option 2) recorded in
01-02-SUMMARY.md's `## Environment Limitations`; the definitive run is the 3-OS GitHub
Actions CI from plan 01-03. Re-verified during this audit: the exact signature was
reproduced on both suites, while every in-process target stayed green locally
(lib 6/6, profile 2/2, spike 6/6) and `cargo fmt --all -- --check` /
`cargo clippy --all-targets -- -D warnings` / CI-SHAPE-OK all pass. Tests were never
weakened, renamed, or skipped.

## Per-Task Verification Map (reconciled against finalized PLANs)

| Task ID | Plan | Wave | Requirement | Automated Command | Status |
|---------|------|------|-------------|-------------------|--------|
| 01-01 T1 (checkpoint:decision) | 01 | 1 | OPS-01/SEC-01/SEC-02 | gate `contract-as-locked` (auto_select, resolved) | ✅ resolved |
| 01-01 T2 (tracer) | 01 | 1 | OPS-01, SEC-01, SEC-02 | REFUSE-OK / LOCAL-OK / DEV-ONLY-OK | ✅ pass (now durable in 01-02 tests) |
| 01-01 T3 (expansion) | 01 | 1 | OPS-01 | STATICS-OK / PIN-OK / ROLES-OK | ✅ pass |
| 01-01 T4 (unit tests) | 01 | 1 | SEC-01, SEC-02 | `cargo test config::` / `policy::*` (4 filters) | ✅ green locally (6/6) |
| 01-02 T1 (tracer) | 02 | 2 | OPS-01, D-11 | `cargo test cli_surface::{help_per_role,usage_errors}` | ✅ exists; env-SIGKILL local, CI definitive |
| 01-02 T2 (auto) | 02 | 2 | SEC-01, SEC-02 | five `cargo test security_policy::*` filters | ✅ exists; env-SIGKILL local, CI definitive |
| 01-02 T3 (auto) | 02 | 2 | OPS-03 | `cargo test profile::{release_flags,panic_caught_in_dev_profile}` | ✅ green locally (2/2) |
| 01-03 T1 (tracer) | 03 | 2 | OPS-03, D-05 | zig 0.17.0 / cargo-zigbuild 0.23.4; zigbuild + `file` "statically linked"; windows check; README grep | ✅ pass; recurring via CI `musl-static` job |
| 01-03 T2 (auto) | 03 | 2 | OPS-03, D-06 | fmt/clippy/test green; CI-SHAPE-OK grep | ✅ pass; recurring via Actions; human-check below |
| 01-04 T1 (tracer) | 04 | 3 | criterion 5, D-08 | 3 spike filters (FIN/RST/dev-only) — `--all-targets` | ✅ green locally (6/6 incl. task 2) |
| 01-04 T2 (auto) | 04 | 3 | criterion 5 | 3 spike filters (XXpsk0/KK/frame-max) — `--all-targets` | ✅ green locally |
| 01-04 T3 (auto) | 04 | 3 | criterion 5, D-07 | SPIKE report grep (V1) + PROJECT.md pin grep (V2) + full suite | ✅ pass |

*Status: ✅ green/verified · ⚠ manual-only · ❌ red · ⬜ pending*

## Manual-Only / Human-Owned Verifications

| Behavior | Requirement | Why Manual | Test Instructions / Owner |
|----------|-------------|------------|---------------------------|
| GitHub Actions `ci` run green (3×OS `check` + `musl-static`) | OPS-03 | Push/UI-owned — no local command runs GitHub's runners | plan 01-03 task-2 human-check: push to github.com:pfmiles/pullpipe, open the run, confirm all jobs green. This closes the local-red/CI-green limitation. |
| musl-static binary runs on the real cloud relay | OPS-03 | Real-target smoke deferred to deployment | Existing 01-VALIDATION.md Manual-Only row; CI job proves link + file type |

## Nyquist Dimension Checks (8a–8e)

- **8a Automated-verify presence:** every implementation task carries `<automated>`
  commands (or a resolved Wave-0 dependency) — PASS.
- **8b Feedback latency / watch-mode:** `cargo test` ≈ 30 s local; no watch-mode flags;
  cross-build/musl durations documented as one-off with CI carrying the recurring
  evidence — PASS.
- **8c Sampling continuity:** every wave's implementation-task windows carry ≥2/3
  automated verifies (verify ran after every task commit) — PASS.
- **8d Wave-0 completeness:** all Wave-0 file references exist on disk
  (Cargo.toml, rust-toolchain.toml, .gitignore, src/, tests/cli_surface.rs,
  tests/security_policy.rs, examples/spike.rs, .github/workflows/ci.yml, dev-deps) — PASS.
- **8e VALIDATION.md existence:** `01-VALIDATION.md` exists — PASS.

## Validation Audit (trail)

| Date | Gaps found | Resolved | Escalated | Verdict |
|------|-----------|----------|-----------|---------|
| 2026-10-22 | 0 | 0 | 0 | NYQUIST-COMPLIANT — all requirement IDs (OPS-01, SEC-01, SEC-02, OPS-03) have automated verification |
| 2026-11-30 | 0 | 0 | 2 (Phase-2-owned) | NYQUIST-COMPLIANT — Phase-01 coverage re-verified green against the post-Phase-2 tree; two Phase-2-owned deterministic reds (cli_surface::dial_timeout_parse, pump_m0::t2_fin_vs_rst) escalated for the Phase-2 validation run |

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or resolved Wave-0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [x] `nyquist_compliant: true` (recorded here; 01-VALIDATION.md frontmatter left untouched per the locked-artifact constraint)

**Approval:** nyquist-validator (retroactive audit, zero gaps)

---

## Re-verification Audit (stale re-run) — 2026-11-30

> Re-executed the `verify:post` nyquist hook (`skill:validate-phase`, `capId: nyquist`,
> `onError: halt`) for Phase 01 as a stale-verification run. Trigger: Phase 2 modified
> the phase's covered source files (Cargo.toml, Cargo.lock, README.md, src/cli.rs,
> src/lib.rs, src/local.rs, src/pump.rs, src/remote.rs, tests/cli_surface.rs), so the
> original validation was re-audited against the CURRENT tree. Input state A;
> auditor role gsd-nyquist-auditor (compact) executed inline (DSH delegation depth
> cap — no sub-spawn; role file loaded verbatim per the DSH runtime note).

### Environment change (supersedes the original limitation note)

The October dev-machine blocker is **gone today**: the linker works again and the
spawn-based suites execute locally. `cargo test --lib` 6/6 green; `--test cli_surface`
runs (4/5 green, see findings); `--test security_policy` 5/5 green across five
separate runs (one uncharacterized transient batch event, see watch-item). The
historical "env-SIGKILL local-red/CI-green" note above is superseded on this machine;
CI remains the 3-OS authority per the recorded contract.

### Phase-1 requirement re-check — all green at HEAD (nyquist_compliant: TRUE)

| Requirement | Tests re-run today at HEAD | Result |
|-------------|---------------------------|--------|
| OPS-01 | `cli_surface::help_per_role`, `cli_surface::usage_errors` (spawn); lib `config::{n_mappings_flag_and_toml, precedence_flags_replace_toml, strict_toml_rejects_unknown_field}` | ✅ 2/2 spawn (first local green for these since the Oct limitation) + 3/3 lib |
| SEC-01 | `security_policy::{refuses_non_loopback, warns_then_binds_non_loopback, rejects_non_loopback_toml}`; lib `policy::{loopback_range_ok, validate_is_io_free}` | ✅ 3/3 spawn + 2/2 lib |
| SEC-02 | `security_policy::{rejects_privileged_port, rejects_privileged_port_toml}`; lib `policy::port_zero_rejected` | ✅ 2/2 spawn + 1/1 lib |
| OPS-03 | `profile::{release_flags, panic_caught_in_dev_profile}`; `spike` example 6/6; ci.yml matrix + musl-static `file|grep` gate; Cargo.toml `[profile.release]` flags; rust-toolchain.toml 1.85; README build-matrix greps | ✅ 2/2 + 6/6; all static evidence intact (Phase 2's README change only appends the Direct-mode section) |

Gate re-runs today: `cargo fmt --all -- --check` rc 0 · `cargo check --all-targets`
rc 0 · `cargo clippy --all-targets -- -D warnings` rc 0. **All 21 Phase-1 tests exist
at the same names** (no rename/skip/weaken — standdown honored) and pass. Phase-1
gap count: **0**. Wave-0 file set verified present on disk. D-11 example consts in
tests/cli_surface.rs remain byte-identical to src/cli.rs after_help surfaces.

### Findings surfaced by this re-verification (Phase-2-owned reds, escalated — Phase-1 status unaffected)

1. **BLOCKER — Phase-2 D-03 contract gap, deterministic:** `cli_surface::dial_timeout_parse`
   leg (b) `--dial-timeout -1`. Plan 02-02 locks "exit 2 with stderr naming
   `--dial-timeout` (clap 4.6.7 u64 value_parser)". Actual: clap's argument scanner
   rejects the hyphen-led token before the value parser ever runs — exit 2 met,
   but stderr is `unexpected argument '-1' found` (names `-1`, not the flag).
   Deterministic and platform-independent → red in CI as well. Suggested remedy
   (implementation-side, Phase-2 executor's remit): `allow_hyphen_values = true`
   on `RemoteArgs.dial_timeout` so the u64 parser rejects with the flag named.
   The test must NOT be weakened.
2. **BLOCKER — Phase-2 pump behavior, deterministic on this host:** `pump_m0::t2_fin_vs_rst`
   — "a forced RST must read as an error, not Ok: 0" — red in 5/5 runs (macOS);
   possibly platform-differential loopback RST-vs-EOF semantics. Phase-2-owned.
3. **WATCH — environmental flake:** `security_policy` produced one uncharacterized
   full-red batch event (0 passed / 5 failed, 0.18 s) inside a multi-suite batch
   run; five subsequent standalone runs were 5/5 green. No assertion weakness
   observed; recorded for CI attention.

Phase 1's own coverage is untouched by all three: every Phase-1-owned test was
re-run green at HEAD. Phase 2's nyquist re-run should consume findings 1–2.
