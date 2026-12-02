# pullpipe

## What This Is

pullpipe 是一个独立极简的透明 TCP 端口转发器(单用户 CLI 工具,无 GUI):把远程任意一台无法对外暴露固定地址的机器上的 TCP server socket,透明地映射到当前机器的 `127.0.0.1:PORT`——本地程序访问该端口,与直接访问远端 socket 行为一致。

支持两种拓扑:直连模式(远端可拨达本地:同 LAN/本地有公网)与中继模式(两端皆 NAT:经哑中继,只搬运密文、零解密)。目标是**先自用**,无需多用户/会话管理。

## Core Value

**T1–T6 透明性清单是"能转发起就行"与本工具之差的全部所在。** 最不可妥协的一点:TCP 语义完整保真——half-close 逐向传播(T1)、FIN/RST 语义区分(T2)、TCP_NODELAY(T3)、流级窗口流控(T4)、目标地址在远端解析(T5)、断线重连且本地监听常驻(T6)。T1/T3 是肤浅实现最常见的两个死亡点。

## Context

- **蓝图文档**(内部):`../port-forwarder-design.md`(workspace 根下,pullpipe 仓库外)。用户明确要求:蓝图是内部设计文档,不拷入开源仓库。其决策要点已蒸馏进本文件。
- 蓝图与大系统《architecture-overview.md》无协议耦合;pullpipe 是"tcp → forward 通道"的纵切,协议独立,合并时靠帧适配层。
- 行业参照:rathole(同路线,server/client 不对称、noise 可配、v0.4.7 起 TCP_NODELAY 默认);Tailscale(DERP 哑中继、WG 端到端加密)。差异化:**游牧出口(客户端本机直绑)+ 哑中继 + 零配置配对**。
- 关键真实用例:咖啡店场景(两端 NAT)、家庭机器安心暴露(postgres/redis)、远程 docker.sock 等。

## Constraints

- **语言/栈**:Rust——与 rathole 同路线;异步生态成熟、静态单二进制、内存可控(利于 T4 流控上界)。TCP 先行 + 现成 mux 库(蓝图 D4)。
- **协议**:TCP L4 字节透明转发 only。UDP/QUIC/HTTP3、远端 unix socket endpoint 是扩展位,不改协议设计(蓝图 D3、§0.1)。
- **安全**:本地绑定硬默认 `127.0.0.1`,跨接口绑定需显式选项+警告;relay 哑原则(零解密,妥协损失=元数据+密文);remote-side 审计日志;特权端口(<1024)启动时明确报错。
- **形态**:单用户、少量端口映射;无 GUI、无 agent/终端会话管理。
- **质量定义**:蓝图 §4 T1–T6 六条透明性要求,各带验收方式。
- **分阶段**:Phase 0 脚手架 + 四个功能 phase(M0→M1→M2→M3),单 milestone v0.1.0 收口。

## Requirements

### Validated

- ✓ 安全默认 CLI 基线(单二进制三角色、loopback 硬默认 + 显式选项/警告、特权端口拒绝)+ 3-OS CI 基线与 rathole 式 musl 静态构建(OPS-01, SEC-01, SEC-02, OPS-03)— Phase 1
- ✓ 直连模式:本地监听端口,把每个 accept 流透明转发到远端 dial 出的 socket(TRSP-01)— Phase 2
- ✓ TCP 语义保真:half-close 逐向传播 / FIN 与 RST 分开 / 两端 socket 皆 TCP_NODELAY(TRSP-02/03/04)+ 远端解析(TRSP-05)— Phase 2
- ✓ 单连接多流复用:控制流(配对、心跳、映射表)+ 数据流(每 accept 一条)(MUX-01, MUX-02, MUX-03, MUX-04)— Phase 3
- ✓ 中继模式:一次性码/QR 配对 → 交换公钥 → 加密隧道,relay 只搬运密文(CRYP-02, RELY-01, RELY-02)— Phase 4
- ✓ 端到端加密:静态密钥 + 每隧道随机会话密钥,relay 密码学上不可见内容(CRYP-01, CRYP-03)— Phase 4
- ✓ 断线重连:本地监听器保持、隧道恢复自动续流、断线期新连接快速失败(CRYP-04, RELY-03)— Phase 4

### Active

- [ ] 打磨:remote-side 审计日志、CLI 帮助与校验、systemd/launchd 服务(M3)

### Out of Scope

- UDP / QUIC / HTTP3 转发 — 蓝图 D3 扩展位,本期不做
- 远端 unix domain socket endpoint — §0.1 扩展位(协议不动,只加 dial 类型)
- 多用户、GUI、agent/终端会话 — 目标形态:先自用
- 与大系统协议同源合并 — D1 独立极简实现,合并靠帧适配层
- QUIC 传输升级 — D4 演进项

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| D1:独立极简实现,不与大系统协议同源 | 体量小、不背大方案全部不变量;合并成本只在协议帧一层 | — Pending |
| D2:拓扑双模:直连 + 中继 | "是否需要中继"是部署形态而非架构分支;中继统一为哑角色 | — Pending |
| D3:TCP-only;unix socket/O 为扩展位 | 本期限最小集;扩展成本低(远端 endpoint 加一类型,协议不动) | — Pending |
| D4:传输先行 TCP + 现成 mux 库;QUIC 记演进项 | 实现快、生态成熟(rathole 同路线);QUIC 多流无队头阻塞,留作升级 | ✓ Good — pinned to yamux 0.14.1 (spike: half-close→FIN, reset→RST observably distinct under tokio; explicit Configuration) |
| Noise constants: Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s (first contact) + Noise_KK_25519_ChaChaPoly_BLAKE2s (reconnect on persisted statics); u16-BE framing, MAXMSGLEN 65535 | spike-verified handshakes to TransportState; snow 0.10.0, dev-dep only | ✓ Good |
| 测试权威运行 = 3-OS GitHub Actions CI | 本开发机的宿主安全代理会 SIGKILL 非 shell 父进程的 spawn(assert_cmd 套件本地红);用户批准 local-red/CI-green,CI 为权威运行,套件从不弱化/跳过 | ✓ Good — 2026-10-23 全绿 Actions run 证实并关闭该限制,Phase 1 收口 |
| 实现语言:Rust | 生态成熟、静态单二进制、内存可控利于流控上界;与 rathole 同路线 | — Pending |
| Phases:M0–M3 直映 4 phases + Phase 0 脚手架 | 与蓝图 MVP 划分一致,依赖链清晰 | — Pending |
| 单 milestone v0.1.0 覆盖全部 phases | 一次性的小工具开发,全部完成后归档 | — Pending |
| 蓝图文档保留在仓库外 | 内部设计与开发文档,不进入开源仓库;决策要点蒸馏进 PROJECT.md | ✓ Good |
| Phase-1 验证刷新(2026-11-30) | Phase-2 改动污染 Phase-1 covered 文件致 VERIFICATION 过期;重跑 execute-phase 在验证门禁恢复:nyquist/security/code-review 三审计重跑 + verifier 重新指纹 | ✓ 13/13 passed;dev-host SIGKILL override 退休(测试现可本地运行,套件从未弱化);`--dial-timeout -1` 连字符解析问题 defer 到 Phase 2 |
| Phase-2 收口(2026-12-01) | 3-OS CI 首跑暴露 t2 夹具真缺陷(全 OS 全红:排干后 linger-0 close 退化为 FIN,非平台差异)——MSG_PEEK 留未读 ack 强制真 RST 修复,三 OS CI 全绿 15/15 passed | ✓ t2 夹具以"未读数据 + linger-0 ⇒ 真 RST"重写(断言未弱化、D-07 无 cfg);CI run 46562297424 四 job 全绿;CR-01 复核关闭;5 项 advisory 用户裁定 defer 至后续里程碑;`--dial-timeout` 加 allow_hyphen_values 兑现 D-03 锁定契约 |
| Phase-3 收口(2026-12-02) | yamux 控制流 + 每 accept 数据流、T4 窗口流控 + 有界缓冲、并发 accept、心跳/保活;M1 需求 MUX-01..04 闭环 | ✓ 完成:4/4 must-haves 验证通过,ROADMAP 标记完成(2026-12-02);REQUIREMENTS 追踪 MUX-01..04 → Phase 3 Complete |
| Phase-4 收口(2026-12-02) | 哑中继 + 一次性码配对 + XXpsk0/KK 端到端加密 + T6 断线重连;review-fix 循环收敛(1 BLOCKER + 2 WARNING 修复,1 INFO 认可) | ✓ 通过:7/7 需求(CRYP-01..04, RELY-01..03)fixture/机器证明;stale-resume(#4682)重验证后指纹 69d8a74c;全套件绿(lib 24 + 8 套件),clippy/fmt clean;REQUIREMENTS 追踪 → Phase 4 Complete |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-02 after Phase 4 transition*