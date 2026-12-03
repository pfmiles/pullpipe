---
phase: 05-polish-m3
plan: 04
subsystem: testing
tags: [latency, soak, chaos, netem, kill9, nat-idle, regression]

requires:
  - phase: "05-03"
    provides: "the dedicated ubuntu soak-chaos CI job that owns the disruptive legs"
provides:
  - tests/latency_regression.rs (portable p50 gate + T1/T5 legs)
  - tests/soak_chaos.rs (netem loss / kill -9 / NAT-idle legs, loud guard)
affects: [security-review]

actuals:
  tokens: 9000
  tasks: 3
  commits: 2

tech-stack:
  added: []
  patterns: [deterministic median-ratio regressions, in-test netns+veth isolation, loud-guard pinned suites, manual 8MiB-stack runtimes for production run()]

key-files:
  created: [tests/latency_regression.rs, tests/soak_chaos.rs]

key-decisions:
  - "the disruption legs fail loudly (assert) off-platform instead of silently skipping — with #[ignore] + --include-ignored as the CI pin (watch item (b))"
  - "NAT-idle evidenced by ≥2×HEARTBEAT silence + prompt next flow; the netem leg isolates a real netns+veth so the host is never touched (T-05-04)"

patterns-established:
  - "In-fixture production run(): multi_thread runtime with an 8 MiB worker stack (ctrl_c signal driver + debug-frame stack budget) — reused from the audit_m3 lesson"

requirements-completed: [MUX-04, RELY-03]

coverage:
  - id: D1
    description: "latency regression: p50 tunnel ≤2.5× direct baseline + T1/T5 legs"
    verification:
      - kind: integration
        ref: "tests/latency_regression.rs#tunnel_p50_within_ratio_of_direct_baseline"
        status: pass
      - kind: integration
        ref: "tests/latency_regression.rs#half_close_propagates_through_the_tunnel"
        status: pass
    human_judgment: false
  - id: D2
    description: "soak/chaos: kill -9 reconnect without re-pairing, 10% netem loss flows complete, NAT-idle silence survival"
    verification:
      - kind: integration
        ref: "tests/soak_chaos.rs#kill_9_peer_reconnects, netem_loss_flows_complete, nat_idle_silence_survives"
        status: unknown
    human_judgment: true
    rationale: "linux + root + ip/tc required — local attempts FAIL LOUDLY off-platform by design; the dedicated ubuntu soak-chaos CI job is authoritative (D-05-13, local-red/CI-green contract). Never recorded passed without the CI artifact."
  - id: D3
    description: "the suite is pinned with #[ignore] + a loud non-ignored guard"
    verification:
      - kind: unit
        ref: "tests/soak_chaos.rs#soak_chaos_guard_dispatches_loudly"
        status: pass
    human_judgment: false

# Metrics
duration: 74min
completed: 2026-12-03
status: complete
---

# Phase 5 Plan 4 (05-04): Latency Regression + Soak/Chaos Summary

**Latency regression (p50 tunnel ≤2.5× direct baseline with T1/T5 legs, green locally) plus the ubuntu-pinned soak/chaos suite (real netem loss in an isolated netns+veth, real kill -9 with no-repair reconnect, NAT-idle silence) with a loud non-ignored guard**

## Task Commits
1. **Task 1: latency suite** - `45ed68b`
2. **Tasks 2+3: soak suite + self-checks** - `cc93760`

## Deviations from Plan
**1. [Rule 1 - Portability] `extern "C"`/`geteuid` edition-2024 shape + cfg(unix) guard** so the suite COMPILES on windows CI (the guard test must build everywhere even though the disruptive legs never run there).

## Issues Encountered
Local `--include-ignored` attempt on this macOS host fails loudly in the three disruptive legs (assert guard) — exactly the designed behavior; recorded as CI-authoritative (D-05-13). `soak_chaos_guard_dispatches_loudly` passes everywhere.

## Next Phase Readiness
- ready for 05-05 security review.
