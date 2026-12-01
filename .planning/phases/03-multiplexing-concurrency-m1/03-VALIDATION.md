---
phase: "3"
slug: "multiplexing-concurrency-m1"
status: draft
nyquist_compliant: false
wave_0_complete: false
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

---

## Per-Task Verification Map

> 由 planner 产出的 PLAN.md 任务填充(plan-phase §5.5 播种为 draft;validate-phase 补全)。

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| *(待计划落地后填充)* | — | — | MUX-01..04 | T-3-NN | — | — | `cargo test --test <suite> <name>` | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `tests/mux_m1.rs`(或 planner 命名的 M1 夹具套件)—— 覆盖 MUX-01..04 + WR-06 失败注入(stale-session-accept,沿 tests/direct_m0.rs 形状;心跳常量可注射)
- [ ] 无新测试框架需求(research 裁定:tokio test-util 缺省,真 socket 夹具,零新依赖)

*Wave 0 夹具与各自 PLAN 同步创建(local 可运行;spawn 类套件 3-OS CI 权威)。*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| *(none)* | — | 全部行为可自动化(local 快径 + 3-OS CI 权威运行) | — |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
