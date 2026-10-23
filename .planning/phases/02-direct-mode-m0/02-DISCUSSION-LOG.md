# Phase 2: Direct Mode (M0) - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-10-23
**Phase:** 2-Direct Mode (M0)
**Areas discussed:** 流生命周期与连接拓扑, 拨号失败与超时 UX, T2 RST 夹具的跨 OS 验收, 双主机夹具机制

---

## 流生命周期与连接拓扑

| Option | Description | Selected |
|--------|-------------|----------|
| 一连接=一流,远端逐流拨入 | remote 上线即拨入一条就绪连接;本地每 accept 一个客户端,就借这条连接把目标字符串传给远端、远端每流 dial 目标后开始泵;流结束=连接结束,remote 立即再拨保持就绪。每条流一条原生 TCP,FIN/RST/半关闭全走套接字语义、零帧模拟;M1 换 yamux 时泵不用动;同一时刻只服务一个客户端(并发属 M1 的 MUX-03) | ✓ |
| 一条长驻连接+带内流边界帧 | remote 拨入一次后长连接驻留,流串行复用,带内帧区分流边界——需把 half-close 编码成帧信号,等于 M0 先造半个 mux,与研究顺序「先把泵做对、M1 再上 mux」相悖 | |
| 你不在乎机制,交给研究/计划 | 只锁可观测契约(监听器常驻、拨号失败快失败、单映射执行、泵跨阶段复用),机制由研究员/计划者拍板 | |

**User's choice:** 一连接=一流,远端逐流拨入

**Notes:** 用户后续澄清对 remote(daemon)的身份认知——「拥有 server socket 需要被转发的那一端」,与蓝图 §2 一致。用户期望 daemon 长期保持连接、随时可用;其完整形态(daemon↔relay 长连接)是 Phase 4 故事,已有 ROADMAP T6/RELY-03 表述,用户确认无需另加决策文本。

---

## 流生命周期与连接拓扑(竞态子决策)

| Option | Description | Selected |
|--------|-------------|----------|
| 有界等待(≈1s)再快失败 | 等一小段有界窗口(建议 1–2 秒)让 remote 的再拨入到达;窗口内存活就正常泵,超时则立刻重置 accept 拒绝客户端。正常运营下几乎看不到竞态;remote 真不在线时也能快失败 | ✓ |
| 立即拒绝,不等 | 没有就绪连接就立刻重置客户连接。永不悬挂,但每次流结束后的再拨入瞬间会产生零星拒绝 | |
| 排队等待就绪连接 | 把客户端连接挂起排队,等 remote 下一次拨入后天然接上——但 remote 已死的客户会无限悬挂(违背快失败) | |

**User's choice:** 有界等待(≈1s)再快失败

---

## 拨号失败与超时 UX

| Option | Description | Selected |
|--------|-------------|----------|
| 旗标+默认 10s | 新增 --dial-timeout <secs>(默认 10s,0=无限):与 D-01 风格一致,脚本/单测可注入短值;10s 默认避开 OS 默认 2 分钟级 connect 超时 | ✓ |
| 固定默认,无旗标 | 不新增旗标,代码写死合理默认(如 10s),v0.1 最小 CLI 面 | |
| 完全交给 OS | 不设超时,OS connect 默认——最透明,但目标黑洞时客户端可能挂数分钟 | |

**User's choice:** 旗标+默认 10s

---

### 失败可观测与启动策略

| Option | Description | Selected |
|--------|-------------|----------|
| 立即重置+双端日志 | 本地把 accept 立刻中止重置,客户端观察到「连接被重置」——与 ECONNREFUSED 体感一致、与优雅 FIN 可区分(T2 精神);双端各一行可操作日志(目标串+原因) | ✓ |
| 优雅关闭(FIN) | 与「目标接受后立即正常关闭」混淆,失败与优雅结束无法区分 | |

**User's choice:** 立即重置+双端日志

Remote 启动拨不进 local:用户在「明确报错退出 / 简单重试循环」之上给出自由文本——澄清其 mental model(daemon=被转发服务端;期望长期保持连接可用),随后确认 final 形态:

**User's choice:** 固定间隔重拨(≈2s)+ 每次失败一行日志,Ctrl-C 退出——与形状 A 稳态再拨循环同一机制,不提前造 T6。

### 流日志详细度

| Option | Description | Selected |
|--------|-------------|----------|
| 每流两行 INFO | 接通时一行(客户端源→目标),关闭时一行(双向字节数+关闭原因);RUST_LOG 可静默;与 Phase 5 SEC-03 JSONL 独立 | ✓ |
| 安静默认,错误才打 | 默认只打错误/警告,字节数与关闭原因 debug 级才可见 | |

**User's choice:** 每流两行 INFO

---

## T2 RST 夹具的跨 OS 验收

| Option | Description | Selected |
|--------|-------------|----------|
| 统一可携断言,例外开窄门控 | 优雅关闭→EOF(Ok(0));强制 RST→ErrorKind::ConnectionReset。tokio 归一三 OS 错误码,无 cfg 分支;CI 揭破才开窄门控 | ✓ |
| per-OS cfg 门控矩阵 | 每 OS 写自己期望——最保守,但会让载体看起来像掩盖实现差异 | |

**User's choice:** 统一可携断言,例外开窄门控

---

### socket2 依赖形态

| Option | Description | Selected |
|--------|-------------|----------|
| 主依赖:重置语义三 OS 一致 | 泵的「失败即重置」用 socket2 set_linger(0)+close 稳定制造 RST;夹具共用;主二进制多一个无传递依赖的迷你 crate | ✓ |
| dev-only:允许 Windows 漂移 | 泵用平台近似(Linux/macOS close-with-未读数据),Windows 静默降级 FIN——「立即重置」在 Windows 变优雅关闭 | |

**User's choice:** 主依赖

**Notes:** 背景:fixture 与泵本体都需要三 OS 稳定制造 RST(T2 验收 + 已锁的「失败即重置」),Rust std 不暴露 SO_LINGER。

---

## 双主机夹具机制

| Option | Description | Selected |
|--------|-------------|----------|
| 注入解析器,证明远端解析 | remote dial 走可注入异步解析缝(生产=ToSocketAddrs/getaddrinfo);夹具注入「corp-db.internal → 127.0.0.2」假解析,断言目标串原样穿越+字节流动;零 hosts 编辑、三 OS 稳绿 | ✓ |
| 两侧地址串,只证明拨号发生在远端 | 远端绑 127.0.0.2、目标串写 127.0.0.2——零注入,但证明不了「内网主机名只在远端有义」(T5 核心用例) | |
| localhost v4/v6 双重解析差 | 依赖三 OS 地址家族偏好排序,违背「三 OS 全绿」硬约束 | |

**User's choice:** 注入解析器,证明远端解析

---

## Claude's Discretion

用户未在任何问题中选择"你决定",全部选项均为明确选择。留给研究/计划者拍板的:≈1s 与 ≈2s 的具体常数、再拨入节奏、就绪连接上目标串的带内格式(版本化 hello 已由研究强制)、解析缝的具体形态(泛型参数 vs 测试期重定向)、M0 的 TCP-keepalive 姿态(计划:无,心跳属 M1)、有界等待在本地侧的超时布线。

## Deferred Ideas

- daemon↔relay 长连接 / 断线自动重建 / 断线期新连接快速失败:以 ROADMAP Phase 4 (T6, RELY-03) 已表述为准,Phase 2 不添加内容。
- 重拨退避/抖动、心跳死对端检测:Phase 3/4 领域,刻意排除出 D-05。
