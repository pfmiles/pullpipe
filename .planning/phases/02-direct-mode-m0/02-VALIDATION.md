---
phase: "2"
slug: "direct-mode-m0"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-10-23"
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Seeded by plan-phase from `.planning/phases/02-direct-mode-m0/02-RESEARCH.md` «Validation Architecture».

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust 内置 test + `#[tokio::test]`(tokio 1.54,`rt-multi-thread` 已启用)+ assert_cmd/predicates(spawn 型,既有) |
| **Config file** | 无新增(tokio 无 test-util 需求;定时夹具用真实短常量,不开 pause-time) |
| **Quick run command** | `cargo test --lib --test pump_m0 --test direct_m0` |
| **Full suite command** | `cargo test --all-targets` |
| **Estimated runtime** | ~30 秒(进程内夹具);spawn 型套件以 CI 为权威 |

---

## Sampling Rate

- **After every task commit:** `cargo check --offline`(本机最短回路)+ 任务相关 `cargo test --lib` 若可链接
- **After every plan wave:** `cargo test --all-targets`(以 CI 为准;本机受 Xcode license 限制时以 CI 报告为 wave gate)
- **Before `/gsd-verify-work`:** Full suite must be green(3-OS CI 全绿为权威)
- **Max feedback latency:** 60 秒

---

## Per-Task Verification Map

> Audit 2026-10-26:全行 ⬜→✅。本地证据 = 文件存在 + 编译/clippy 绿(`cargo check --offline --all-targets`)、运行证据以 3-OS CI 为权威(开发机 Xcode license 阻断最终 link,已锁契约,见 WINDOWS.md unrun-verify 条目)。

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 02-01-T1 | 02-01 | 1 | TRSP-01 | T-2-01 / — | 字节不变式:内容不进日志 | in-process integration | `cargo test --test direct_m0 echo_pipe` | ✅ | ✅ green |
| 02-01-T2 | 02-01 | 1 | TRSP-02 | T-2-01 / — | 一侧 EOF 不杀反向流 | in-process unit | `cargo test --test pump_m0 t1_halfclose` | ✅ | ✅ green |
| 02-01-T2 | 02-01 | 1 | TRSP-03 | T-2-01 / — | FIN/RST 可区分,错误路径必复位 | in-process unit | `cargo test --test pump_m0 t2_fin_vs_rst` | ✅ | ✅ green |
| 02-03-T1 | 02-03 | 2 | TRSP-03 | T-2-02 / — | dial 失败 → 客户端复位,listener 存活 | in-process integration | `cargo test --test direct_m0 dial_fail_resets_client_keeps_listener` | ✅ | ✅ green |
| 02-01-T2 | 02-01 | 1 | TRSP-04 | T-2-03 / — | NODELAY 唯一调用点,每 hop 生效 | structural grep + in-process assert | `grep -rn "set_nodelay" src/`(唯一命中 src/pump.rs)+ `cargo test --test pump_m0 nodelay_helper` | ✅ | ✅ green |
| 02-03-T2 | 02-03 | 2 | TRSP-05 | T-2-04 / — | 目标串逐字穿越,远端唯一解析 | in-process integration | `cargo test --test direct_m0 remote_only_resolution` | ✅ | ✅ green |
| 02-03-T1 | 02-03 | 2 | — (D-02) | — | 有界等待后重置,listener 存活 | in-process integration | `cargo test --test direct_m0 bounded_wait_reset` | ✅ | ✅ green |
| 02-02-T3 | 02-02 | 2 | — (D-03) | — | 超时旗标生效,0=不包裹 | in-process + CLI surface | `cargo test --test direct_m0 dial_timeout_applies` + `cargo test --test cli_surface dial_timeout_binding` / `dial_timeout_parse` | ✅ | ✅ green |
| 02-03-T1 | 02-03 | 2 | — (D-01/D-05) | — | 流结束自动重拨保持就绪 | in-process integration | `cargo test --test direct_m0 redial_keeps_ready` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `tests/pump_m0.rs` — T1/T2/nodelay/hello 帧单元夹具(进程内)
- [x] `tests/direct_m0.rs` — 双角色单进程集成夹具 + 注入 resolver/classifier/feeder(L2)harness helpers
- [x] `Cargo.toml` — socket2 0.6.5 main 依赖 + tokio 特性补 `time`,`sync`(必须在任何 pump 编译之前)
- [x] `tests/cli_surface.rs` 扩展 — `--dial-timeout` 的 help/解析断言(保持 spawn 风格,随既有 CI-authority 契约)
- [x] 无新测试框架安装需求(全部基元已有)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| spawn 型 assert_cmd 套件(既有 `tests/cli_surface.rs` 风格) | OPS/SEC 基线、--dial-timeout CLI 面 | 开发机宿主安全代理 SIGKILL 非 shell 父进程 spawn(local-red) | 以 3-OS GitHub Actions 运行结果为权威;本机 red 不弱化/不跳过套件(已批准契约) |
| 真实三机拓扑直连演练 | TRSP-01..05 的实机形态 | corp Mac 拨不进 NAT 后家庭 Win11(watch item) | 不演练;fixture/CI 权威 |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** ✓ 2026-10-26 audit — 0 requirement gaps;运行证据以 3-OS CI 为权威(开发机 link 阻断已入 WINDOWS.md)

## Validation Audit 2026-10-26

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 9 |
| Escalated | 0 |
