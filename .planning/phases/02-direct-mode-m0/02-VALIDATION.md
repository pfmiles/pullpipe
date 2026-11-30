---
phase: "2"
slug: "direct-mode-m0"
status: partial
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
| **Estimated runtime** | ~30 秒(进程内夹具);spawn 型套件 2026-11-30 起本机可跑(dev-host override 已退役) |

---

## Sampling Rate

- **After every task commit:** `cargo check --offline`(本机最短回路)+ 任务相关 `cargo test --lib` 若可链接
- **After every plan wave:** `cargo test --all-targets`(以 CI 为准;本机受 Xcode license 限制时以 CI 报告为 wave gate)
- **Before `/gsd-verify-work`:** Full suite must be green(3-OS CI 全绿为权威)
- **Max feedback latency:** 60 秒

---

## Per-Task Verification Map

> Audit 2026-10-26:全行 ⬜→✅。本地证据 = 文件存在 + 编译/clippy 绿(`cargo check --offline --all-targets`)、运行证据以 3-OS CI 为权威(开发机 Xcode license 阻断最终 link,已锁契约,见 WINDOWS.md unrun-verify 条目)。
>
> Re-audit 2026-11-30 (post-fix tree, 8 fix commits)：开发机 link 阻断已消失（Xcode license 解除），本次全部行为证据为**本机真实运行结果**。`pump_m0` 3/4 绿、`direct_m0` 7/7 绿、`cli_surface` 4/5 绿、`security_policy` 5/5、`profile` 2/2；`cargo fmt --check` 与 `cargo clippy --offline --all-targets` 绿。2 项 red 经 ≤3 次调试迭代定性后 ESCALATE（见 Audit 2026-11-30 块）：`t2_fin_vs_rst`（macOS 平台差分 RST 行为）与 `dial_timeout_parse` 的 `-1` 腿（clap 连字符按未知参数处理，stderr 不点名 flag；exit 2 仍成立）。spawn 型套件现可本机运行（Phase-1 复审退役 SIGKILL override），Manual-Only 中旧「本地红/CI 权威」条目随之下架。

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 02-01-T1 | 02-01 | 1 | TRSP-01 | T-2-01 / — | 字节不变式:内容不进日志 | in-process integration | `cargo test --test direct_m0 echo_pipe` | ✅ | ✅ green |
| 02-01-T2 | 02-01 | 1 | TRSP-02 | T-2-01 / — | 一侧 EOF 不杀反向流 | in-process unit | `cargo test --test pump_m0 t1_halfclose` | ✅ | ✅ green |
| 02-01-T2 | 02-01 | 1 | TRSP-03 | T-2-01 / — | FIN/RST 可区分,错误路径必复位 | in-process unit | `cargo test --test pump_m0 t2_fin_vs_rst` | ✅ | ❌ red (local ×3 确定性 — macOS 平台差分,ESCALATED) |
| 02-03-T1 | 02-03 | 2 | TRSP-03 | T-2-02 / — | dial 失败 → 客户端复位,listener 存活 | in-process integration | `cargo test --test direct_m0 dial_fail_resets_client_keeps_listener` | ✅ | ✅ green |
| 02-01-T2 | 02-01 | 1 | TRSP-04 | T-2-03 / — | NODELAY 唯一调用点,每 hop 生效 | structural grep + in-process assert | `grep -rn "set_nodelay" src/`(唯一命中 src/pump.rs)+ `cargo test --test pump_m0 nodelay_helper` | ✅ | ✅ green |
| 02-03-T2 | 02-03 | 2 | TRSP-05 | T-2-04 / — | 目标串逐字穿越,远端唯一解析 | in-process integration | `cargo test --test direct_m0 remote_only_resolution` | ✅ | ✅ green |
| 02-03-T1 | 02-03 | 2 | — (D-02) | — | 有界等待后重置,listener 存活 | in-process integration | `cargo test --test direct_m0 bounded_wait_reset` | ✅ | ✅ green |
| 02-02-T3 | 02-02 | 2 | — (D-03) | — | 超时旗标生效,0=不包裹 | in-process + CLI surface | `cargo test --test direct_m0 dial_timeout_applies` + `cargo test --test cli_surface dial_timeout_binding` / `dial_timeout_parse` | ✅ | ⚠️ partial (applies ✅ / binding ✅ / parse `abc`+remote-only ✅ / parse `-1` ❌ stderr 不点名 flag,ESCALATED) |
| 02-03-T1 | 02-03 | 2 | — (D-01/D-05) | — | 流结束自动重拨保持就绪 | in-process integration | `cargo test --test direct_m0 redial_keeps_ready` | ✅ | ✅ green |
| 02-CR-01 | 02-02 | 2 | — (CR-01) | T-2-01 | 空/空白填充 host 在 parse 期拒绝(每个 dial 路径前) | unit + spawn | `cargo test --test cli_surface target_empty_host_rejected` | ✅ | ✅ green |
| 02-WR-01 | 02-01 | 1 | — (WR-01) | T-2-02 | >MAX_TARGET_LEN 写侧 InvalidInput,绝不 panic | in-process unit | `cargo test --test pump_m0 hello_roundtrip`(WR-01 尾块) | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

### Post-Fix Coverage Notes (2026-11-30)

8 fix commits (CR-01, WR-01..WR-05, IN-01, IN-02) landed after the 2026-10-26 audit。逐项复测结论:

- **CR-01** (`TargetAddr::parse_str` 拒绝空/空白填充 host,src/cli.rs:38-42) — 专属测试 `target_empty_host_rejected`(tests/cli_surface.rs:130)本机 PASS(unit 腿 + CLI exit-2 腿)。FILLED。
- **WR-01** (写侧真实长度门,src/pump.rs:107-115) — `hello_roundtrip` WR-01 尾块本机 PASS(超长 → InvalidInput,MAX 长 → 正常写)。FILLED。
- **WR-02** (`READY_OP_TIMEOUT` 15 s 有界 ready 腿 await) — 无专属测试(常量固定、不可注入;15 s 墙钟夹具代价过高)。结构覆盖 + 3-OS CI 权威;⚪ WARNING(适配行为未行为锁定)。
- **WR-03** (client 队列满 try_reserve 复位) / **WR-04** (accept 错误日志+50 ms 退避) — 无专属测试;生产 feeder 每 direct_m0 流程均执行该代码,但溢出/错误支路未行为锁定。⚪ WARNING(CI 权威)。
- **WR-05** (hello re-parse 失败复位 ready 半) — `hello_roundtrip` 的 5 类拒绝覆盖 read_hello 拒绝链;re-parse 分歧支路(防御性、当前两 parser 同源不可达)未锁定。⚪ WARNING。
- **IN-01** (CloseReason Io/ResetByPeer 分类) — 无专属断言;分类支路行为由 `dial_fail_resets_client_keeps_listener` / `dial_timeout_applies` 的客户端 `ConnectionReset` 观测间接覆盖,`Io` 臂未锁定。⚪ WARNING(信息级修复)。
- **IN-02** (远端解析检查 tokio 化,`remote_only_resolution` 内 lookup_host + 5 s cap) — 本机 PASS(remote_only_resolution ✅)。FILLED。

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
| 真实三机拓扑直连演练 | TRSP-01..05 的实机形态 | corp Mac 拨不进 NAT 后家庭 Win11(watch item) | 不演练;fixture/CI 权威 |

*2026-11-30 更新:* 旧「spawn 型套件本地 red(宿主 SIGKILL)」手动条目**下架**——Phase-1 复审已退役 dev-host override,`cli_surface` spawn 套件本机可跑(4/5 绿;唯一 red 是 `dial_timeout_parse` 的 `-1` 腿,已 ESCALATE,见下)。无新增 manual-only 行为。

## Escalated (pending decisions — 2026-11-30 re-audit)

| Truth | Red evidence (local, deterministic) | Required decision | Suggested fix (impl-side; auditor READ-ONLY) |
|-------|-------------------------------------|-------------------|----------------------------------------------|
| TRSP-03 `t2_fin_vs_rst` (D-07 便携断言) | RST 腿 read 得 `Ok(0)` 而非 `ConnectionReset`(×3 一致;graceful 腿绿)。macOS 平台差分:FIN 已被消费后再到 RST,socket read 表现为 EOF | 需 3-OS CI 证据(Linux/Windows 绿 = macOS 为 D-07 预留的 OS exception),然后按 D-07 开窄 `cfg(target_os = "macos")` 例外,或确认 macOS 上该顺序读 EOF 可接受 | 开 D-07 授权的 macOS cfg 例外;或夹具顺序重排(仅实现侧可做) |
| D-03 `dial_timeout_parse` leg (b) `--dial-timeout -1` | clap 把空格形式的 `-1` 当未知参数:exit 2 ✅ 但 stderr 为 `unexpected argument '-1' found`,不点名 `--dial-timeout`(锁定真理要求点名;`=-1` 等号形式点名正常)。测试未被弱化,原样保留 | 二选一:(a) 实现侧 `#[arg(allow_hyphen_values = true)]` 使 `-1` 绑定为值、由 u64 value_parser 拒绝并点名;(b) 正式修订 02-02 真理/测试接受 clap 未知参数文案 | `RemoteArgs.dial_timeout` attr 加 `AllowHyphenValues(true)`(clap 4.6.7) |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** ✓ 2026-10-26 audit — 0 requirement gaps;运行证据以 3-OS CI 为权威(开发机 link 阻断已入 WINDOWS.md)
**Re-audit:** ✓ 2026-11-30 — 本机真实运行复测(link 阻断已解除):全表 9 行全绿(含新增 CR-01/WR-01)、D-03 行 3/4 腿绿,2 项 red 定性后 ESCALATE(t2_fin_vs_rst macOS 平台差分;dial_timeout_parse `-1` stderr 命名)。覆盖完整性不变(`nyquist_compliant: true`),绿门禁降为 `status: partial`,待 2 项决策闭环后转 validated。

## Validation Audit 2026-10-26

| Metric | Count |
|---|---|
| Gaps found | 0 |
| Resolved | 9 |
| Escalated | 0 |

## Validation Audit 2026-11-30

| Metric | Count |
|---|---|
| Gaps found | 2 |
| Resolved | 9 |
| Escalated | 2 |
