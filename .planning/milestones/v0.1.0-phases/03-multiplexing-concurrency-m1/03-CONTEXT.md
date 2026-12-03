# Phase 3: Multiplexing & Concurrency (M1) - Context

**Gathered:** 2026-12-01
**Status:** Ready for planning

## Phase Boundary

Phase 3 delivers M1: one durable physical connection between local and remote replaces M0's one-TCP-per-flow transport as a **swap-in below the unchanged M0 APIs** — a versioned control stream (stream 0: session metadata, mapping, heartbeat role boundary) plus one data stream per accepted flow, with T4 stream-level window flow control and bounded buffers keeping memory finite, concurrent accepts (MUX-03), and a bidirectional heartbeat (MUX-04) that Phase 4's reconnect machinery later consumes. The pump is reused byte-for-byte. Direct mode only — relay, pairing, crypto, and reconnect **policy** are Phase 4.

Out of scope (later phases): backoff/jitter, automatic tunnel rebuild, outage fast-fail copy (T6 / RELY-03 — Phase 4; this phase only supplies the heartbeat and the fixed-interval session re-dial carried from M0); relay + pairing + crypto (Phase 4); audit log / service units / regression net (Phase 5).

## Implementation Decisions

### 断线会话政策 (Session Outage Policy)
- **D-01:** 会话断裂时**全部 in-flight 流立即 RST** — 每个客户端流看到 ConnectionReset,异常语义与 Phase 2 D-04 口径一致;不用优雅 FIN 掩盖故障(半程数据被错当完整响应的风险已在 M0 实锤)。— **Reversibility:** reversible — 纯本地 close 路径选择,无发布契约依赖。
- **D-02:** 断裂后照搬 M0 语义:listener 常驻;新 accept 有界等待(~1 s)会话重拨窗口,无则 reset;会话重拨固定间隔(~2 s),**无 backoff/jitter**(backoff/jitter 判归 Phase 4,延续 Phase 2 D-02/D-05 边界)。

### 心跳与活性 (Heartbeat & Liveness)
- **D-03:** cadence 档位锁定:**15 s ping / 连续 3 miss ≈ 45 s 判死**。依据:常见 TCP NAT 安静期远大于 45 s(咖啡店/家庭场景安全),纯 yamux ping 空转带宽近零。miss 计数精确值 planner 可微调,但"15 s 档、判死窗 ~1 min 量级"锁定。— **Reversibility:** reversible — 常数可调;但判死窗直接决定 WR-06 与断线检测的用户体感。
- **D-04:** **yamux 原生 ping,双向对称**:任一端空闲超时即发 ping,两端各自独立判定对端活性;不自造应用层心跳消息(重复造轮子;control 流不承载心跳结构)。— **Reversibility:** costly — 换成应用层心跳要动 control 流 hello 协议,并迫使 Phase 4 的活体判定改口径。
- **D-05:** accept 活性口径 = **心跳窗门槛**:任意方向的流量或 ping 都刷新活性;accept 时仅当会话在判死窗内新鲜才直接服务,否则按"无会话"走 bounded-wait(D-02)——零额外 RTT;会话建立握手本身自证新鲜(新会话必活)。**WR-06(must-have,folded):陈旧会话(心跳窗过期/判死)在 accept 时刻绝不可能被客户端拿到——验收即此口径,不做 accept 前主动探测。** — **Reversibility:** one-way — 这是 WR-06 评审发现的验收口径;放宽会重新打开"stale ready pool 自毒"问题。

### 慢消费者背压 (Backpressure under Slow Consumers)
- **D-06:** **纯 TCP 背压传导,零显式队列**:pump 停止读 → yamux per-stream 窗口自然填满 → 对端回压至客户端 TCP 窗口,最终发送方自己的 socket 阻塞;内存上界天然 = 窗口预算;每流窗口独立预算,流间互不侵蚀(MUX-01/MUX-02 的落地形态)。— **Reversibility:** one-way — T4 是 PROJECT.md Core Value 的不可妥协项;改显式队列会改变全链路延迟与失败语义。
- **D-07:** **阻塞到底,零人工断流/计时兜底**:悬挂是 TCP 正确语义(发送方被自家窗口卡住);合法慢消费者(大文件 + 慢盘)不被误杀;进程级死亡由心跳判死接管(会话撕裂 → 全流 RST)。单流卡死不视为故障。

### 流拓扑与版本协商 (Stream Topology & Version Negotiation)
- **D-08:** **local 开流 + 流首帧 hello**:local accept 即在现存会话上开新 data stream,首帧为 M0 versioned hello 的 M1 升格(版本 + target string),此后原始字节直通;remote 读 hello 后 per-flow dial target(TRSP-05 语义保持)。与 M0 形态一脉相承,零额外往返。— **Reversibility:** costly — M1 线格式的一部分;改法撕裂两端兼容(Phase 4 在它之上套帧层)。
- **D-09:** control 流握手 = **双向 hello 互验**:物理连接建立后双方立即各发 versioned hello(版本 + 角色),严格解析(version/length/UTF-8,延续 M0 校验链纪律:解析通过前不分配资源)通过才继续;反接/异版本/角色错配即刻可诊断;单 v1 版次,留扩展槽。— **Reversibility:** costly — 线协议;后续兼容由版次槽承载,改形态 = 协议 break。
- **D-10:** (post-close,`fix 43c292f`)心跳观测对运行时段自洽:判死评估使用 `MissedTickBehavior::Skip`(一次真实静默一次评估,停顿不补发 catch-up tick);评估前先排空已缓冲入站字节(停顿期间积压的对端 ping 先刷新活性戳,再判窗);miss 计数 += 实测流逝窗宽(age / hb_interval),而非每次评估 +1。被拒绝的替代口径 = Burst 补发 tick + 每 tick +1:一次运行时段停顿即可伪造出 3 个"沉默窗",把健康会话误杀(ubuntu CI run 46841511274 的 `heartbeat_dead_peer` 65 s 误判根因)。不变式:真实零字节静默仍在 3 个完整沉默窗内判死(≈45 s 硬上限不变);实测死亡点落在 2~3 个测量沉默窗之间(比修复前更紧不更松,fixture 无下限断言,不构成矛盾)。证据:CI run 46845518994 四作业全绿。— **Reversibility:** reversible — 观测机制的内部实现;D-03 档位与判死窗量级不受影响。

### Claude's Discretion
精确常量与实现结构留给 research/planner:≈1 s bounded-wait 与 ≈2 s 重拨的确切值;yamux `Configuration` 全项(window update 间隔、stream window size、max streams、max frame size —— 注意 Noise 的 u16-BE/MAXMSGLEN 65535 帧层关系只在 Phase 4 成立,M1 不预做);MUX-03 并发 accept 的结构(task-per-stream vs 有上限 taskset);hello 帧编码细节(与 M0 hello 校验链共享代码);M0 ready-pool → M1 durable session 的替换面(remote 侧拨号循环合并、local 侧 ready-pool 改造为会话活性注册表);心跳的精确表述(15 s/3 miss)可在计划层修整,但档位与判死窗量级锁定。

### Folded Todos
- **WR-06 carry** (`phase-03-wr06-stale-ready-pool.md`,M1 must-have):stale pooled ready connection must never reach a client。本 phase 落点:D-05 心跳窗门槛 + 新会话握手自证新鲜;验收 = 失败注入测试(会话心跳窗过期后 accept,证明客户端不可能拿到陈旧会话)。

## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Blueprint & project decisions
- `../port-forwarder-design.md` — 设计蓝图(仓库外,内部文档:读取,不拷入)。§4 T1–T6 透明性清单(本 phase 关闭 T4,为 T6 供给心跳);§2 拓扑;§6 M 划分。
- `.planning/PROJECT.md` — Core Value(T1–T6 是全部差异;T4 窗口流控是其中一条不可妥协);Key Decisions D4(yamux 0.14.1 pinned)。
- `.planning/REQUIREMENTS.md` — MUX-01..MUX-04 是本 phase 四条需求(MUX-01:控制流+每 accept 一数据流、帧最小字段 stream_id|data|FIN|RST|window;MUX-02/T4:窗口流控+有界缓冲;MUX-03:并发 accept 隔离;MUX-04:心跳/NAT 保活)。
- `.planning/phases/01-scaffolding-toolchain/01-CONTEXT.md` — D-08 spike 纪律(依赖只进 spike,晋升主依赖时用 spike 验证过的精确版本);D-09 英文 CLI 文案;D-10 日志通道。
- `.planning/phases/02-direct-mode-m0/02-CONTEXT.md` — swap-under 契约(D-01);D-02/D-04/D-05 断裂语义(本 phase D-01/D-02 的直接前身);D-09 resolver 注入缝(M1/未来 unix-socket 继续承载)。

### Research (funded at init — cite, do not re-research)
- `.planning/research/ARCHITECTURE.md` — `pump.rs` 是 TCP 唯一真理;M1 仅把 M0 语义重编码为帧(swap-under,pump 不动);"hello 必须编码协议版本";首个瓶颈是无界缓冲,由 M1 解决。
- `.planning/research/PITFALLS.md` — T1/T3 死亡点(pump 已承载;M1 帧层不得重新引入)。
- `.planning/research/STACK.md` — 版本钉子(tokio 1.54、yamux 0.14.1、socket2 0.6.5 等)。
- `.planning/research/SPIKE-yamux-snow.md` — D4 产生决策的 spike 报告(yamux `Configuration` 显式配置、half-close→FIN / reset→RST 区分验证)。

### Phase authority
- `.planning/ROADMAP.md` — Phase 3 goal + MUX-01..04 判据;Three-OS Topology Watch Items:行为测试三 OS 全绿、夹具不改系统 hosts、直接模式不可在三台真机间实跑(Phase 4 relay 故事)、M1 期间不预写 Phase 4 重连。

## Existing Code Insights

### Reusable Assets
- `src/pump.rs` — 唯一 TCP 真理(swap-under 契约中心):全双工 splice、per-direction shutdown、FIN/RST 映射、TCP_NODELAY helper。**M1 零修改复用。**
- `src/remote.rs` — ready-pool + redial_loop 是 M1 durable session 的替换对象(会话层把"每流一条连接"变成"单连接 + 控制流 + 每流一个 stream")。
- `src/local.rs` — accept loop + bounded-wait(D-02 前身);M1 里"等 ready 连接"改为"会话存在且活性新鲜 → 开流写 hello"。
- `src/cli.rs`(`TargetAddr` host 字符串,远端解析)、`src/policy.rs`(bind 策略)、`src/logging.rs`(每流两条 INFO)——无改动复用,或只换接线点。
- `Cargo.toml` — `yamux = "=0.14.1"` 已 pin 未使用(spike D-08 纪律);tokio 1.54 已含 time/sync features;tokio-util compat 已在。

### Established Patterns
- 前两个 phase 的 D-编号决策 + Claude's Discretion 分离;spawn 集成测试家族(`tests/*`),3-OS CI 为权威运行,套件从不弱化/跳过(用户批准契约)。
- M0 hello 校验链(version/length/UTF-8,通过前不分配)D-09 直接继承至 control 握手。

### Integration Points
- **remote 侧:** redial_loop 升级为会话建立(物理连 → 双向 hello 互验 → ready);per-flow dial 管线不变(读 target → resolver seam → connect)。
- **local 侧:** accept 后开流 + 首帧 hello;pump 挂接 stream 双半(全双工,复用 pump)。
- **心跳:** tokio `time` + yamux ping(既有 features);会话活性状态机挂在 local accept 交点(WR-06 验收点)。

## Specific Ideas

- 用户全程确认推荐口径;流拓扑明确选 local-开流(rathole 式 control-channel open 消息方案作为备择已记录,未采用)。
- 咖啡店(两端 NAT)与家庭机器暴露场景是判死窗档位(15 s/45 s)的直接依据;判死过快对 NAT 抖动太脆。

## Deferred Ideas

None — 讨论全程未出 phase 边界。唯一边界重申:backoff/jitter、自动隧道重建、outage 期快失败文案均归 Phase 4(T6/RELY-03),本 phase 只供给心跳与固定间隔重拨。

---

*Phase: 3-Multiplexing & Concurrency (M1)*
*Context gathered: 2026-12-01*
