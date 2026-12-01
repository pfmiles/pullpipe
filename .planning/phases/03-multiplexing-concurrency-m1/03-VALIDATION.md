---
phase: "3"
slug: "multiplexing-concurrency-m1"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-01"
---

# Phase 3 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in test harness (libtest) — `cargo test` |
| **Config file** | `Cargo.toml` + `rust-toolchain.toml`(无独立测试配置) |
| **Quick run command** | `cargo check --offline && cargo test --test pump_m0 -- --nocapture` |
| **Full suite command** | `cargo test`(3-OS CI 为 spawn 套件权威运行;LOCAL:全绿契约) |
| **Estimated runtime** | ~60 seconds |

---

## Sampling Rate

- **After every task commit:** Run `cargo check --offline` + the task's targeted `cargo test --test <suite> <name>`
- **After every plan wave:** Run `cargo test`(local 全绿;3-OS CI 权威)
- **Before `/gsd-verify-work`:** Full suite must be green + CI 4/4
- **Max feedback latency:** < 60 seconds
- **Deliberate slow-gate budget (Nyquist check 8b):** the once-per-wave full-suite phase gate (03-03 Plan 03 Task 3 `cargo test`, the ~60 s Estimated runtime figure above) deliberately exceeds the 30 s per-command latency guideline — it is the single gate lane per wave and is recorded here as a deliberate, budgeted exception; every per-task sampling command stays targeted and fast (well under 30 s)

---

## Per-Task Verification Map

> 由 planner 产出的 PLAN.md 任务填充(plan-phase §5.5 播种为 draft;validate-phase 补全)。

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 03-01 T1 (checkpoint) | 03-01 | 1 | MUX-02 | T-3-06 | D-06 gate answered (backpressure shape) | checkpoint | — (checkpoint:decision; choice recorded in 03-01-SUMMARY) | n/a | ✅ green |
| 03-01 T2 (deps/pump-seam/hello) | 03-01 | 1 | MUX-01 | T-3-01 | Parse-before-allocate; swap-under bound; explicit pins | unit + grep gate | `cargo test --test pump_m0`; DEPS-OK/PUMP-SEAM-OK composites; `cargo check --offline` | ✅ pump_m0 | ✅ green |
| 03-01 T3 (session + roles + re-plumb) | 03-01 | 1 | MUX-01 | T-3-02, T-3-03 | D-01 triage (ConnectionReset never EOF); D-05 gate at accept; CONFIG-OK | integration | `cargo test --test direct_m0` (echo_pipe, production_client_routing, full file) | ✅ direct_m0 | ✅ green |
| 03-02 T1 (control hello proof) | 03-02 | 2 | MUX-01 | T-3-02 | strict [version][role] + rejection legs tear session pre-service | integration | `cargo test --test mux_m1 control_hello_and_data_stream` | ✅ tests/mux_m1.rs | ✅ green |
| 03-02 T2 (MUX-03 + cap gate) | 03-02 | 2 | MUX-03 | T-3-05 | opener-side cap gate; overflow resets one accept, session survives | integration + grep gate | `cargo test --test mux_m1 concurrent_accepts`; CAP-GATE-OK | ✅ tests/mux_m1.rs | ✅ green |
| 03-02 T3 (T4 + fidelity) | 03-02 | 2 | MUX-02 | T-3-06, T-3-01 | window-bound D-06/D-07; D-01 death→RST; T1/T2 through mux | integration | `cargo test --test mux_m1 t4_slow_consumer_bounded half_close_through_mux fin_vs_rst_through_mux session_death_resets_all` (full file at boundary) | ✅ tests/mux_m1.rs | ✅ green |
| 03-03 T1 (checkpoint) | 03-03 | 3 | MUX-04 | T-3-07 | D-05/WR-06 acceptance criterion confirmed | checkpoint | — (checkpoint:decision; choice recorded in 03-03-SUMMARY) | n/a | ✅ green |
| 03-03 T2 (WR-06 + heartbeat) | 03-03 | 3 | MUX-04 | T-3-07, T-3-08 | stale session can never serve an accept; 3-miss bounded death | failure injection + integration | `cargo test --test mux_m1 stale_session_never_reaches_client heartbeat_dead_peer` (full file at boundary) | ✅ tests/mux_m1.rs | ✅ green |
| 03-03 T3 (phase gate) | 03-03 | 3 | MUX-01..04 | T-3-11 | full regression + CI parity line; proven Phase-2 invariants | full suite | `cargo test`; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --all -- --check`; NODELAY-HOME-OK/HELP-OK/EXAMPLE-LOCKSTEP-OK/CLI-SURFACE-OK/M1-NET-OK | ✅ all suites | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `tests/mux_m1.rs`(或 planner 命名的 M1 夹具套件)—— 覆盖 MUX-01..04 + WR-06 失败注入(stale-session-accept,沿 tests/direct_m0.rs 形状;心跳常量可注射)。**Audit 核实:** 8 个夹具全部按锁定名称存在并全绿(control_hello_and_data_stream, concurrent_accepts, t4_slow_consumer_bounded, half_close_through_mux, fin_vs_rst_through_mux, session_death_resets_all, stale_session_never_reaches_client, heartbeat_dead_peer)
- [x] 无新测试框架需求(research 裁定:tokio test-util 缺省,真 socket 夹具,零新依赖)—— 03-02/03-03 `tech-stack: added: []` 与之一致

*Wave 0 夹具与各自 PLAN 同步创建(local 可运行;spawn 类套件 3-OS CI 权威)。*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| *(none)* | — | 全部行为可自动化(local 快径 + 3-OS CI 权威运行) | — |

> **Carried, not re-opened:** the MUX-02 / MUX-03 / MUX-04 PROBE ROWs (spec-level edge statements absent from the spec) stay flagged for human sign-off at verify time, exactly as recorded in the 03-02 / 03-03 PLAN Flagged Assumptions. They concern spec scope, not automated coverage — all three requirements carry passing fixture evidence in the Per-Task Map, so they are not Nyquist gaps.

---

## Requirement Supersession Record (verify-time sign-off)

- MUX-01's parenthetical (mapping table on the control stream) and ROADMAP criterion 1's "stream-0 control channel" wording are superseded by locked D-08/D-09/D-04: the mapping travels in each data stream's first-frame hello (D-08); the control stream is yamux id 1 carrying version+role only (D-09); the heartbeat rides off-stream as yamux-native ping (D-04). The plans implement the locked decisions throughout; the verify-time sign-off records this supersession against the original MUX-01/criterion-1 wording.

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s (per-task sampling; the once-per-wave full-suite gate stays the single deliberate, budgeted exception recorded above)
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** 2026-12-02 Nyquist audit — 9/9 Per-Task Map rows re-run green end-to-end (evidence in the Validation Audit trail below).

## Validation Audit 2026-12-02

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |
