---
phase: 05-polish-m3
plan: 05
subsystem: security
tags: [security-review, downgrade, rollback, secrets-scan, brute-force, rely-01, supply-chain]

requires:
  - phase: "05-01"
    provides: "the audit_m3 fixture harness (tracing capture + temp audit-file) the no-secrets legs rescan"
  - phase: "05-04"
    provides: "the loud-guard soak/chaos convention and the ubuntu CI-job authority the residuals cite"
provides:
  - tests/security_m3.rs (3 version-rejection legs + 2 no-secrets scans + RELY-01 self-scan)
  - .planning/phases/05-polish-m3/05-SECURITY.md (8-threat register, threats_open: 0)
affects: [verification]

actuals:
  tokens: 8000
  tasks: 3
  commits: 3

plan_head_before: 97fa0eb
plan_head_after: 55e0972

tech-stack:
  added: []
  patterns: [version-rejection parse-before-allocate fixtures, tracing-subscriber capture with positive controls, source-level logging-call-site scan, byte-identical constant-time throttle probes]

key-files:
  created: [tests/security_m3.rs, .planning/phases/05-polish-m3/05-SECURITY.md]
  modified: [tests/relay_m2.rs, src/local.rs]

key-decisions:
  - "05-SECURITY.md frontmatter (threats_total: 8 = 7 register rows + T-05-SC, status: secure) was finalized only AFTER relay_m2 (13/13) + noise_m2 (5/5) + security_m3 (6/6) re-ran green on this exact tree plus the RELY-01 grep gate re-run came back clean"
  - "the musl size gate stays frozen at 1966080 B on the 1950704 B live measurement with the ~500 KiB OPS-03 deviation recorded honestly (D-05-08) — a deviation, never faked green"

patterns-established:
  - "no_secret_material_in_logging_call_sites: a source gate that scans every logging call site in src/ for the distinctive code/PSK/keyfile markers via std — platform-free and proof against future interpolation regressions"

requirements-completed: [SEC-03]

coverage:
  - id: D1
    description: "protocol downgrade/rollback rejected: version-0 and unknown 0x02/0xFF hellos → Ok(None) on both read sides + session-stream RST with the CONTROL session surviving"
    verification:
      - kind: integration
        ref: "tests/security_m3.rs#data_hello_version_mismatch_rejected, control_hello_version_mismatch_rejected, session_stream_resets_on_bad_version"
        status: pass
    human_judgment: false
  - id: D2
    description: "no secrets in logs or audit records: source gate + runtime scan, positive controls, zero hits"
    verification:
      - kind: integration
        ref: "tests/security_m3.rs#no_secret_material_in_logging_call_sites, audit_and_logs_leak_no_secrets"
        status: pass
    human_judgment: false
  - id: D3
    description: "brute-force throttling effective + RELY-01 keyless-relay gate re-run clean (grep gate and in-test structural scan)"
    verification:
      - kind: integration
        ref: "tests/relay_m2.rs#brute_force_wrong_codes_identical_rejection; tests/security_m3.rs#rely01_self_scan_full_codebase; grep gate on src/relay.rs"
        status: pass
    human_judgment: false

# Metrics
duration: 25min
completed: 2026-12-03
status: complete
---

# Phase 5 Plan 5 (05-05): Security Review Summary

**Protocol downgrade/rollback rejection fixture-proven on both hello read sides and through a real session stream; a source-level no-secrets scan with positive controls; a byte-identical brute-force throttle effectiveness leg; the RELY-01 keyless-relay gate re-run; and the 05-SECURITY.md audit artifact — 8 threats dispositioned, threats_open: 0, residuals honest**

## Task Commits
1. **Task 1 (downgrade legs + no-secrets scans) + review-finding fix** - `df94929` (src/local.rs pair-code log leak fixed) and `6cd423f` (tests/security_m3.rs suite)
2. **Task 2 (brute-force effectiveness leg)** - `6cd423f` (additive-only: `brute_force_wrong_codes_identical_rejection` in tests/relay_m2.rs, existing legs unchanged)
3. **Task 3 (05-SECURITY.md + SUMMARY + bookkeeping)** - the docs commit this file ships in (`docs(05-05): security review plan summary`)

Commit range notes: the measured `97fa0eb..HEAD` window also carries `55e0972` (an 05-02 rustfmt rewrap committed at the pre-halt cleanup of the prior session — not plan work). Plan-attributable: `df94929` + `6cd423f` + the Task-3 docs commit.

## Deviations from Plan
None — plan executed exactly as written. Task 2's branch (existing legs do not collectively prove effectiveness) was taken under its "otherwise add exactly ONE leg" arm; the existing relay_m2 anti-abuse set stayed byte-identical.

## Issues Encountered
The relay_m2 suite runs ~25 s on this host (brute-force leg); all three evidence suites ran green on the final tree. The Task-3 file gates (`test -f` + `threats_open: 0` + `^status: secure` greps) passed with non-zero counts on the finished artifact (92 lines, ≥ the 90-line minimum).

## Next Phase Readiness
05-05 was the final wave-3 plan: bookkeeping done (state.advance-plan → 5/5, roadmap plan progress, SEC-03 marked complete). The phase-level gates — code review of phase-5 changes, verification with CI-deferred overrides, terminal transition — belong to the LEAD's next stages per the operator mandate, not to this executor tail.

## Self-Check: PASSED
