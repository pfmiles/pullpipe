# Phase 3: Multiplexing & Concurrency (M1) - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-01
**Phase:** 3-Multiplexing & Concurrency (M1)
**Areas discussed:** 断线会话政策, 心跳与活性保证, 慢消费者背压呈现, 流拓扑与版本协商
**Folded todo:** WR-06 carry (`phase-03-wr06-stale-ready-pool.md`) — folded into D-05 as the accept-freshness acceptance gate.

---

## 断线会话政策

| Option | Description | Selected |
|--------|-------------|----------|
| 全部立即 RST | 每流看到 ConnectionReset,与 Phase 2 D-04 口径一致;客户端即刻得知隧道消失 | ✓ |
| 优雅 FIN | EOF 像对端正常关闭,半程数据被误当完整响应;与 T1/T2 保真冲突 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 照搬 M0 语义 | listener 常驻;新 accept 有界等待(~1s)重拨窗口无则 reset;固定 ~2s 重拨无 backoff/jitter | ✓ |
| 收紧:秒拒 | 无等待窗口即 reset;对 NAT 抖动过脆 | |
| 放宽:长等 | 违背 M0 D-02 快失败精神,死远端让客户端悬挂 | |

**User's choice:** 全部立即 RST + 照搬 M0 语义。
**Notes:** backoff/jitter 边界保持 Phase 2 D-05 的原判:归 Phase 4。

---

## 心跳与活性保证

| Option | Description | Selected |
|--------|-------------|----------|
| 15s ping / 3⨯miss≈45s 判死 | NAT 安静期通常远大于 45s;纯 yamux ping 帧带宽近零 | ✓ |
| 5s ping / 3⨯miss≈15s | 判死更快;空转帧量更大,对抖动容忍更脆 | |
| 30s ping / 3⨯miss≈90s | 最省;判死窗 90s+,死会话拖住新 accept 窗口更长 | |

| Option | Description | Selected |
|--------|-------------|----------|
| yamux 原生 ping,双向 | 任一端空闲超时即发,各自独立判定;无自造消息 | ✓ |
| 仅 remote→local 单向 | 反向活性不可见 | |
| 应用层心跳消息 | 自实现、可携带元数据;重复造轮子 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 心跳窗门槛,流量也算活性 | 零额外 RTT;accept 仅当会话判死窗内新鲜才服务;新会话握手自证新鲜 | ✓ |
| accept 前主动探测 | 每流 +1 RTT,所有转发变慢 | |

**User's choice:** 15s/3⨯miss 档 + yamux 双向 ping + 心跳窗门槛。
**Notes:** 心跳窗门槛即 WR-06(must-have)的验收口径 — 陈旧会话在 accept 时刻不可能达客户端。

---

## 慢消费者背压呈现

| Option | Description | Selected |
|--------|-------------|----------|
| 纯 TCP 背压传导 | pump 停读→窗满→回压至客户端 TCP 窗口;内存上界=窗口预算;每流窗口独立;T4 完全透明 | ✓ |
| 显式缓冲触顶断流 | 自建 bounded queue 满则断流;多一层缓冲延迟,触顶错误是人工假错误 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 阻塞到底,零人工断流 | 悬挂是 TCP 正确语义;合法慢消费者不误杀;进程死亡由心跳判死接管 | ✓ |
| 触顶计时强制断流 | N 秒窗口满即 RST;误伤回包慢的大流(备份/慢导出) | |

**User's choice:** 纯 TCP 背压传导 + 阻塞到底。
**Notes:** 单流卡死不视为故障;进程级死亡由心跳判死 → 会话撕裂 → 全流 RST。

---

## 流拓扑与版本协商

| Option | Description | Selected |
|--------|-------------|----------|
| local 开流 + 流首帧 hello | local accept 即开 data stream,首帧=M0 hello 的 M1 升格(版本+target),之后字节直通;零额外往返 | ✓ |
| control-channel open 消息 | rathole 式;多一次往返,control 流承载流管理状态 | |

| Option | Description | Selected |
|--------|-------------|----------|
| 双向 hello 互验 | 双方各发 versioned hello(版本+角色),严格解析通过才继续;错接/异版本即刻可诊断;单 v1 留扩展槽 | ✓ |
| 单向声明 | 发起方发、接受方校验;少一次写读,错接诊断弱 | |

**User's choice:** local 开流 + 双向 hello 互验。
**Notes:** 沿用 M0 hello 校验链纪律(version/length/UTF-8,解析通过前不分配资源)。

---

## Claude's Discretion

精确常量(~1s bounded-wait、~2s 重拨、miss 计数)与实现结构:yamux `Configuration` 全项、MUX-03 并发结构、hello 帧编码、ready-pool→session 替换面。档位与判死窗量级已锁定。

## Deferred Ideas

None — 讨论全程未出 phase 边界。
