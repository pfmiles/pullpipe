---
status: testing
phase: 02-direct-mode-m0
source: [02-VERIFICATION.md]
started: 2026-10-26T09:30:00Z
updated: 2026-10-26T09:30:00Z
---

## Current Test

number: 1
name: 在 phase-2 树上跑 3-OS CI 矩阵(fmt → clippy -D warnings → cargo test --all-targets)
expected: |
  全部腿绿;9 个 PRESENT_BEHAVIOR_UNVERIFIED 真理得到运行证据
  (echo_pipe, t1_halfclose, t2_fin_vs_rst, remote_only_resolution,
  dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready,
  dial_timeout_applies, CLI spawn 契约),WINDOWS 2-7 条目关闭。
awaiting: user response

## Tests

### 1. 3-OS CI 矩阵全绿(push 是用户自己的动作)
expected: 每条腿绿;此树上的 19 个夹具从未在任何 runner 上运行过 — 这是唯一的权威运行路径(开发机 link 被 Xcode license 阻断,CI 尚未跑过)。覆盖 item 清单与 behavior_unverified_items 的 9 条真理。
result: [pending]

### 2. 修复并复审 CR-01(02-REVIEW-DISPOSITION.md,critical,open)
expected: `TargetAddr::parse_str` 拒绝空主机(`:5432`、` :443`)并在 CLI 解析期 exit 2;02-SECURITY.md 的 T-2-01 缓解文本修正为与真实校验链一致;增加锁定该拒绝的测试用例。
result: [pending]

### 3. 处置 WR-01..WR-05 / IN-01..02(02-REVIEW-DISPOSITION.md)
expected: 每条要么修复、要么显式记 deferred 并注明理由;WR-01 至少需要一个真正的写侧长度门(与读侧 512 上限一致,替代 debug_assert)。
result: [pending]

### 4. 签核 3 条 judgment-tier 禁令(02-01-PLAN frontmatter)
expected: 确认日志字段仅为地址/目标/计数(src/local.rs:64,103,108,114;src/remote.rs:53,96,106,112,120,130-135)、hello 帧仅含 [version][length][target](src/pump.rs:82-90)、每个 accept 分类都路由到终止处理器(src/local.rs:46-72)。
result: [pending]

## Summary

total: 4
passed: 0
issues: 0
pending: 4
skipped: 0
blocked: 0

## Gaps