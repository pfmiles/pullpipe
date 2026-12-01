---
status: complete
phase: 02-direct-mode-m0
source: [02-VERIFICATION.md]
started: 2026-10-26T09:30:00Z
updated: 2026-12-01T03:08:49.992Z
---

## Current Test

[testing complete]

## Tests

### 1. 3-OS CI 矩阵全绿(push 是用户自己的动作)
expected: 每条腿绿;此树上的 19 个夹具从未在任何 runner 上运行过 — 这是唯一的权威运行路径(开发机 link 被 Xcode license 阻断,CI 尚未跑过)。覆盖 item 清单与 behavior_unverified_items 的 9 条真理。
result: pass
reported: "2026-12-01 用户授权代为 push(54 提交)。首轮 CI(46560373142)三 OS 暴露 t2_fin_vs_rst 真实跨平台夹具缺陷(非平台差异);修复(MSG_PEEK 留未读 ack 强制 RST + clippy)后第三轮 CI(46562297424,head eca7885)四 job 全绿:ubuntu/windows/macos check + musl-static success —— 3-OS 矩阵在 phase-2 树上全绿,t2_fin_vs_rst 三 OS 判决通过,9 条 behavior-unverified 真理取得权威运行证据。"

### 2. 修复并复审 CR-01(02-REVIEW-DISPOSITION.md,critical,open)
expected: `TargetAddr::parse_str` 拒绝空主机(`:5432`、` :443`)并在 CLI 解析期 exit 2;02-SECURITY.md 的 T-2-01 缓解文本修正为与真实校验链一致;增加锁定该拒绝的测试用例。
result: pass
reported: 历史记录(修前树,2026-10-27T03:45:47Z):"尚未修复 —— 工作树无 CR-01 修改:parse_str 仍接受空主机"
user_reconfirm: "2026-12-01 用户复核当前树:修复 5dfad7b 已落地(src/cli.rs parse_str 拒绝空/空白主机),锁定测试 target_empty_host_rejected 绿,02-SECURITY.md T-2-01 文本与真实链一致 → 记 pass"

### 3. 处置 WR-01..WR-05 / IN-01..02(02-REVIEW-DISPOSITION.md)
expected: 每条要么修复、要么显式记 deferred 并注明理由;WR-01 至少需要一个真正的写侧长度门(与读侧 512 上限一致,替代 debug_assert)。
result: pass
source: user-confirmed (2026-12-01) — 自动核对: 8/8 fixed, 源代码锚点逐条 grep 复核 + 锁腿测试绿 + disposition 台账一致

### 4. 签核 3 条 judgment-tier 禁令(02-01-PLAN frontmatter)
expected: 确认日志字段仅为地址/目标/计数(src/local.rs:64,103,108,114;src/remote.rs:53,96,106,112,120,130-135)、hello 帧仅含 [version][length][target](src/pump.rs:82-90)、每个 accept 分类都路由到终止处理器(src/local.rs:46-72)。
result: pass
source: user-confirmed (2026-12-01) — 用户本人签核 NOT VIOLATED(全量日志点/帧结构/路由两臂证据已列出)

### 5. 处置 5 项新 advisory 复审发现(02-REVIEW.md 2026-11-30 复审)
expected: WR-06(就绪池 15s 陈旧连接自毒)、WR-07(resolver 无界 await 破坏 2s 节奏/超时语义)、IN-03(失败双重上报)、IN-04(pump 错误臂 0→0 字节日志)、IN-05(数字简写主机解析回环)每条要么修复、要么显式记 deferred 并注明理由;WR-06/WR-07 至少给出书面 ship/no-ship 决策。
result: skipped
reason: "Deferred follow-up: 全数 defer(推荐) — 5 项均为 M0 加固性质(0 critical,不翻转任何 must-have);WR-06/WR-07 书面决策:no-ship at M0,留待后续里程碑"

## Deferred Follow-Ups

- test: 5
  idea: "全数 defer(推荐) — WR-06/WR-07 no-ship at M0(书面);WR-06 就绪池陈旧连接、WR-07 resolver 无界、IN-03 双重上报、IN-04 0→0 日志、IN-05 数字简写主机全部留给后续里程碑处置"
  deferred_at: 2026-12-01

## Summary

total: 5
passed: 4
issues: 0
pending: 0
skipped: 1
blocked: 0

## Gaps

- gap_id: G-02-1
  truth: "3-OS CI 矩阵(fmt → clippy -D warnings → cargo test --all-targets)在 phase-2 最终树上全绿"
  status: resolved
  reason: "2026-12-01 用户授权代为 push;修复 t2 夹具后 CI run 46562297424(head eca7885)四 job 全绿(ubuntu/windows/macos check + musl-static)。"
  resolved_by: "CI run 46562297424 (head eca7885, 2026-12-01)"
  resolved_at: "2026-12-01"
  severity: major
  test: 1
  artifacts: []
  missing: []

- gap_id: G-02-2
  truth: "`TargetAddr::parse_str` 拒绝空主机(`:5432`、` :443`)并在 CLI 解析期 exit 2;02-SECURITY.md 的 T-2-01 缓解文本修正为与真实校验链一致;增加锁定该拒绝的测试用例"
  status: resolved
  reason: "2026-12-01 用户复核当前树后关闭:修复 5dfad7b 于原始 issue 笔记(2026-10-27T03:45:47Z)后 5 分钟落地;parse_str 拒绝空/空白主机(src/cli.rs:38-42),t2 锁定测试 target_empty_host_rejected 绿,02-SECURITY.md T-2-01 文本与真实链一致(threats_open 0)。"
  resolved_by: "commit 5dfad7b (in-tree, review-fix lane) + user re-confirm 2026-12-01"
  resolved_at: "2026-12-01"
  severity: blocker
  test: 2
  artifacts: []
  missing: []