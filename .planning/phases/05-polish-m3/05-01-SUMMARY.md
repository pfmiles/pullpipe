---
phase: 05-polish-m3
plan: 01
subsystem: security
tags: [audit, jsonl, sec-03, trust-record, serde_json, cli]

requires:
  - phase: "04-relay-pairing-crypto-reconnect-m2"
    provides: "the remote run_flow PumpReport hook (bytes + CloseReason) and the XDG dir-resolution discipline"
provides:
  - remote-side JSONL audit trail, one record per completed inbound flow (SEC-03)
  - --audit-file / --no-audit CLI surface on the remote role
  - audit_m3 fixture suite proving the production run() wiring
affects: [windows-client-story, release-artifacts, security-review]

actuals:
  tokens: 14000
  tasks: 3
  commits: 4

tech-stack:
  added: [serde_json =1.0.154 (exact pin, D-05-04)]
  patterns: [fixed-field secret-free audit schema, append+flush trust-record writer, std-Mutex short critical section, manual 8MiB-stack runtime for run()-in-fixture]

key-files:
  created: [src/audit.rs, tests/audit_m3.rs]
  modified: [src/remote.rs, src/cli.rs, src/lib.rs, Cargo.toml, Cargo.lock, .gitignore, tests/cli_surface.rs, tests/direct_m0.rs, tests/relay_m2.rs]

key-decisions:
  - "serde_json =1.0.154 exact-pinned (first cargo-resolved version, D-08 zero-churn convention; hand-rolled JSON escaping rejected)"
  - "audit 'source' = tunnel peer address at accept (locked wire contract not opened); data hello carries no client-addr field"
  - "unwritable audit path fails remote startup fast (ConfigError::Runtime naming the path) — the trust record never silently vanishes"

patterns-established:
  - "Fixed-field audit schema machine-proven: the serialized key set is asserted (byte-comparable sort) — code/PSK/key material is structurally unrepresentable"
  - "In-fixture production run(): a manual multi_thread runtime with an 8 MiB worker stack hosts remote::run (ctrl_c signal driver + debug-frame stack budget) — the same stack discipline as the windows /STACK pin"

requirements-completed: [SEC-03]

coverage:
  - id: D1
    description: "one JSONL record per completed inbound flow (ts/event/source/target/bytes/close_reason/duration_ms)"
    requirement: SEC-03
    verification:
      - kind: integration
        ref: "tests/audit_m3.rs#flow_writes_audit_record"
        status: pass
      - kind: unit
        ref: "src/audit.rs#audit_entry_serializes_exact_field_set"
        status: pass
    human_judgment: false
  - id: D2
    description: "audit default-ON at the XDG state dir, --audit-file override, --no-audit opt-out, unwritable path fails fast"
    verification:
      - kind: integration
        ref: "tests/audit_m3.rs#default_state_dir_path_used_when_flag_absent"
        status: pass
      - kind: integration
        ref: "tests/audit_m3.rs#no_audit_writes_nothing"
        status: pass
      - kind: e2e
        ref: "tests/audit_m3.rs#unwritable_audit_path_fails_fast"
        status: pass
      - kind: unit
        ref: "src/audit.rs#audit_state_dir_precedence"
        status: pass
    human_judgment: false
  - id: D3
    description: "the audit flag surface is locked (help text + mutual exclusion) in cli_surface"
    verification:
      - kind: integration
        ref: "tests/cli_surface.rs#audit_flags_locked"
        status: pass
    human_judgment: false

# Metrics
duration: 71min
completed: 2026-12-03
status: complete
---

# Phase 5 Plan 1 (05-01): Remote JSONL Audit Trail Summary

**Remote-side per-flow JSONL audit record (SEC-03) with default state-dir destination, --audit-file/--no-audit surface, fail-fast on unwritable path, and a fixed secret-free schema — machine-proven by 4 fixture legs driving the production run() wiring**

## Performance

- **Duration:** 71 min
- **Started:** 2026-12-03T06:20:00Z
- **Completed:** 2026-12-03T07:31:00Z
- **Tasks:** 3
- **Files modified:** 10 (4 src + 1 manifest + 1 lock + 1 gitignore + 3 test files)

## Accomplishments
- `src/audit.rs`: `AuditWriter` (append-only, flush-per-record), `AuditEntry` fixed 8-field schema, `audit_state_dir()`/`default_audit_file()` (XDG_STATE_HOME → ~/.local/state → temp fallback), hand-rolled `rfc3339_ms()` (civil-from-days, no chrono)
- `remote::run_flow` writes the record from the existing `PumpReport` at flow close (D-05-01); `remote::run` resolves the writer first and fails fast on an unwritable path
- CLI: `--audit-file <PATH>` + `--no-audit` on RemoteArgs (conflicts_with), help text naming the default `audit.jsonl` path
- `tests/audit_m3.rs` 4/4: flow record (fixed schema + real byte counts + Graceful reason), default state-dir path, --no-audit writes nothing, unwritable path exits 1 with the audit error; cli_surface 13/13 with the new audit_flags_locked leg

## Task Commits

1. **Task 1: Audit tracer** - `f7550b4` (feat(05-01))
2. **Task 2: audit_m3 suite** - `f63683c` (test(05-01))
3. **Task 3: cli_surface locks** - `f937f0d` (test(05-01))
4. **Hygiene: fmt/clippy** - `a343b17` (style(05-01))

**Plan metadata:** committed with this SUMMARY.

## Files Created/Modified
- `src/audit.rs` - the trust-record writer + schema + dir resolution + RFC3339-ms
- `src/remote.rs` - run_flow hook + run() fail-fast resolution + signature threading
- `src/cli.rs` - --audit-file / --no-audit args
- `src/lib.rs` - pub mod audit
- `Cargo.toml`/`Cargo.lock` - serde_json =1.0.154 (+itoa/ryu transitive locks)
- `.gitignore` - .codegraph/
- `tests/audit_m3.rs` - 4 fixture legs over production remote::run
- `tests/cli_surface.rs` - audit_flags_locked
- `tests/direct_m0.rs`, `tests/relay_m2.rs` - redial call sites take the new audit parameter (None)

## Decisions Made
- serde_json exact pin per D-05-04 (recorded in frontmatter key-decisions)
- audit "source" = tunnel peer address — the locked wire contract stays closed (no hello change)
- unwritable audit path fails startup fast (D-05-03 letter)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Integration] redial_loop/relay_redial_loop signature ripple into fixture call sites**
- **Found during:** Task 1
- **Issue:** adding the `audit` parameter broke the fixture call sites in tests/direct_m0.rs (6) and tests/relay_m2.rs (3) — a plan-undeclared file set
- **Fix:** every call site updated to pass `None` (semantics unchanged — the audit writer is wired through `remote::run`, not the fixture loops)
- **Files modified:** tests/direct_m0.rs, tests/relay_m2.rs
- **Verification:** full battery green (94 passed: lib 28 + 11 targets)
- **Committed in:** f7550b4

**2. [Rule 1 - Rust-version constraint] let-chains rejected by the pinned rust-version 1.85**
- **Found during:** Task 1 (first cargo check)
- **Issue:** `if let Some(..) && ..` (let-chains) is unstable pre-1.88; the project pins 1.85
- **Fix:** nested if-let blocks — behavior identical
- **Files modified:** src/audit.rs
- **Verification:** cargo check --all-targets clean; 4/4 unit legs green
- **Committed in:** f7550b4

**3. [Rule 1 - Test harness] production run() requires a multi-thread runtime with a bounded worker stack**
- **Found during:** Task 2 (SIGABRT: ctrl_c arm under #[tokio::test] current_thread; then a worker-thread stack overflow on the default runtime)
- **Issue:** remote::run registers the ctrl_c signal arm (multi-thread only) and the debug (opt-0) startup chain needs an 8 MiB stack — exactly the windows /STACK lesson, on the fixture workers
- **Fix:** the flow legs became plain `#[test]` fns owning a manual `multi_thread` runtime with `thread_stack_size(8 MiB)`; the suite stays portable for the 3-OS matrix
- **Files modified:** tests/audit_m3.rs
- **Verification:** audit_m3 4/4 in 0.67 s
- **Committed in:** f63683c

**4. [Rule 1 - Hygiene] clippy -D warnings (await_holding_lock, too_many_arguments)**
- **Found during:** plan <verification> gate
- **Issue:** std MutexGuard held across awaits in the env legs; the plan-mandated 8-parameter `establish_and_serve` triggers the arg-count lint
- **Fix:** tokio Mutex for the env lock; a documented `#[allow(clippy::too_many_arguments)]` on the seam (parameter-object refactor rejected — it would churn both fixture-visible loop signatures for no gain)
- **Files modified:** tests/audit_m3.rs, src/remote.rs
- **Verification:** clippy --all-targets -D warnings clean; fmt clean
- **Committed in:** a343b17

**Total deviations:** 4 auto-fixed (all Rule 1)
**Impact on plan:** zero scope change; the schema, defaults, and gates ship exactly as D-05-01..04/12 decided.

## Issues Encountered
- Full-battery flakes: two transient `relay_m2` bounded-wait deadline failures (20 s legs) were observed under heavy host memory pressure (1.7 M swapouts during those runs); isolated + consecutive re-runs are green on this tree (10.3–14.7 s), and a full-battery control on the PRE-PHASE tree (845f462) showed the identical transient profile in a different suite — a machine-load artifact, not a regression. The locked local-red/CI-green contract stands: 3-OS CI is authoritative for the spawn/timing suites; no test was weakened, renamed, or cfg'd out. Final green evidence: battery on the post-fmt tree — lib 28 · audit_m3 4 · cli_surface 13 · direct_m0 7 · mux_m1 8 · noise_m2 5 · profile 2 · pump_m0 4 · relay_m2 12 · security_policy 5 · spike 6 = 94 passed.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- ready for plan 05-02 (deploy templates) in the same wave, and for the 05-05 security-scan leg (fixed schema + audit sink exist now)

---
*Phase: 05-polish-m3*
*Completed: 2026-12-03*
