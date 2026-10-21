# Phase 1: Scaffolding & Toolchain - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-10-21
**Phase:** 1-Scaffolding & Toolchain
**Areas discussed:** 映射与配置形态, 发布目标架构, yamux/snow spike 形态, CLI 文案语言

---

## 映射与配置形态

| Option | Description | Selected |
|--------|-------------|----------|
| 两者皆支持,flags 优先 | flags 支持全部能力;TOML 用于持久化多映射(systemd 场景无参数重启) | ✓ |
| 纯 CLI flags | 最简、零配置文件概念;N-capable 靠重复 flag | |
| TOML 文件为主 | rathole 同款;维护成本低但简单场景也要先写文件 | |

| Option | Description | Selected |
|--------|-------------|----------|
| --listen \<ADDR\> + --target \<ADDR\> | 与蓝图 listener/dial 术语一致;重复即多映射 | ✓ |
| --map-from / --map-to | 强调方向,三个 dash 单词稍臃肿 | |
| --map local=remote | 最紧凑 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 解析/数据结构 N-capable | 内存结构、CLI、TOML 全部按 N 建模与校验;执行只跑第一条 | ✓ |
| 完整执行 N 映射 | 相当于提前实现 OPS-12 | |
| 严格单映射 | 最简单,但 OPS-12 承诺落空 | |

| Option | Description | Selected |
|--------|-------------|----------|
| ~/.config/pullpipe/config.toml | XDG 惯例;PULLPIPE_CONFIG env 可盖写 | ✓ |
| ./pullpipe.toml 工作目录 | 零约定,但 systemd 路径依赖运行目录 | |
| 纯默认路径无 env | 最小面 | |

**User's choice:** "两者皆支持;--listen/--target;解析/数据结构 N-capable;XDG path + PULLPIPE_CONFIG"
**Notes:** 用户决策基调:flags 手感轻(日常单映射),TOML 为长期运行/多映射持久化;N-capable 是 OPS-12 在骨架期的债务清偿。

---

## 发布目标架构

| Option | Description | Selected |
|--------|-------------|----------|
| (free-form) | 用户直接给出三端部署拓扑 | ✓ |
| x86_64 + aarch64 musl | 原推荐(同构 Linux 假设) | |
| 仅 x86_64-unknown-linux-musl | 最小面 | |
| + macOS 原生 release | 包含 mac release | |

**User's choice (free text):** "第一个典型应用场景:relay 在云端 x86_64,daemon 在公司电脑 macOS Apple Silicon,client 在家用 Windows 11(x86_64)"
**Notes:** 推翻"远程同构 Linux"默认假设 → 三端三 OS:musl 静态只适用于 relay 的 Linux 侧;daemon 是 Apple Silicon 原生;client 是 Windows 原生。

| Option | Description | Selected |
|--------|-------------|----------|
| 三目标全配,Windows 靠 CI | linux-musl-x86_64 + darwin-aarch64 + windows-msvc-x86_64;Windows 用 GH Actions windows runner | ✓ |
| 三目标全配,Windows 用 zig | zig 从 mac 本地交叉编译 Windows | |
| Phase 1 先配两者,Windows 后置 | 推迟 Windows(但 client 是家庭主场景) | |

| Option | Description | Selected |
|--------|-------------|----------|
| Phase 1 引入 3-OS CI 基线 | fmt+clippy+test 常数矩阵;Windows 构建本来也依赖 CI | ✓ |
| CI 推迟到 Phase 5 | Phase 1 只本机跑检查;三 OS 兼容性盲飞 | |

**User's choice:** 三目标全配 + Phase 1 3-OS CI 基线
**Notes:** Windows 是 client 主场景,必须第一梯队;开发机是 mac,所以 Windows 构建天然依赖 CI。

---

## yamux/snow spike 形态

| Option | Description | Selected |
|--------|-------------|----------|
| 可复跑 example crate | spike 代码随仓提交;后续有回归依据;开源评审可验证 | ✓ |
| /gsd-spike 独立流程 | 独立 skill,多一条手工流程;与 phase 内验收项嵌合度低 | |
| 一次性验证仅记结论 | 最省,但无回归基准 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 独立 spike 报告 + 决策表 | 报告随仓提交;PROJECT.md 只写锁定句 | ✓ |
| 仅 PROJECT.md 决策表 | 符合验收项字面;证据靠 git 历史 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 仅 example 携带依赖 | 主 binary 依赖树最小;Phase 3/4 用已验证版本`Runtime`引入 | ✓ |
| 主 crate 直接引依赖 | 提前 pin,风险是 unused depends + lock 漂移 | |

**User's choice:** 可复跑 example crate + 独立报告 + 依赖只留 example
**Notes:** 用户重视开源可验证性——spike 证据要可复跑、可审计,而非仅结论。

---

## CLI 文案语言

| Option | Description | Selected |
|--------|-------------|----------|
| 英文 | 开源惯例;clap 自动 help 零维护成本 | ✓ |
| 中文 | 自用最顺;对外不友好 | |
| 双语 | 维护成本最高 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 人读文本日志 | tracing fmt + 时间戳;TTY 彩色、重定向纯文本 | ✓ |
| JSON 结构化日志 | 为未知采集需求预付款 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 带用法示例的 help | 每 role 端到端示例 + SEC 默认行为说明 | ✓ |
| 最简自动 help | 用户需自行查 README | |

**User's choice:** 英文文案 + 人读文本日志 + 示例 help
**Notes:** 全部为可逆决策,但 D-09(文案语言)在 v0.1.0 发布后返工成本高,标为 costly。

---

## Claude's Discretion

用户未留出"你决定"项;上文全部为显式选择。以下留 planner/executor 自由裁量:workspace 布局(单 crate vs lib+bin)、rust-toolchain pin、zig 版本、spike 验证细节(研究已给版本与模式常量)。

## Deferred Ideas

无 — 讨论始终在 phase 范围内。