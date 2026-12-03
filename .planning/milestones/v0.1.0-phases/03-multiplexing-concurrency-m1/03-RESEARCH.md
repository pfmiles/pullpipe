<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

*(Copied verbatim from 03-CONTEXT.md «Implementation Decisions», including subgroup headings. Subgroup headings carry the D-01..D-09 body text.)*

**断线会话政策 (Session Outage Policy)**
- **D-01:** 会话断裂时**全部 in-flight 流立即 RST** — 每个客户端流看到 ConnectionReset,异常语义与 Phase 2 D-04 口径一致;不用优雅 FIN 掩盖故障(半程数据被错当完整响应的风险已在 M0 实锤)。— **Reversibility:** reversible — 纯本地 close 路径选择,无发布契约依赖。
- **D-02:** 断裂后照搬 M0 语义:listener 常驻;新 accept 有界等待(~1 s)会话重拨窗口,无则 reset;会话重拨固定间隔(~2 s),**无 backoff/jitter**(backoff/jitter 判归 Phase 4,延续 Phase 2 D-02/D-05 边界)。

**心跳与活性 (Heartbeat & Liveness)**
- **D-03:** cadence 档位锁定:**15 s ping / 连续 3 miss ≈ 45 s 判死**。依据:常见 TCP NAT 安静期远大于 45 s(咖啡店/家庭场景安全),纯 yamux ping 空转带宽近零。miss 计数精确值 planner 可微调,但"15 s 档、判死窗 ~1 min 量级"锁定。— **Reversibility:** reversible — 常数可调;但判死窗直接决定 WR-06 与断线检测的用户体感。
- **D-04:** **yamux 原生 ping,双向对称**:任一端空闲超时即发 ping,两端各自独立判定对端活性;不自造应用层心跳消息(重复造轮子;control 流不承载心跳结构)。— **Reversibility:** costly — 换成应用层心跳要动 control 流 hello 协议,并迫使 Phase 4 的活体判定改口径。
- **D-05:** accept 活性口径 = **心跳窗门槛**:任意方向的流量或 ping 都刷新活性;accept 时仅当会话在判死窗内新鲜才直接服务,否则按"无会话"走 bounded-wait(D-02)——零额外 RTT;会话建立握手本身自证新鲜(新会话必活)。**WR-06(must-have,folded):陈旧会话(心跳窗过期/判死)在 accept 时刻绝不可能被客户端拿到——验收即此口径,不做 accept 前主动探测。** — **Reversibility:** one-way — 这是 WR-06 评审发现的验收口径;放宽会重新打开"stale ready pool 自毒"问题。

**慢消费者背压 (Backpressure under Slow Consumers)**
- **D-06:** **纯 TCP 背压传导,零显式队列**:pump 停止读 → yamux per-stream 窗口自然填满 → 对端回压至客户端 TCP 窗口,最终发送方自己的 socket 阻塞;内存上界天然 = 窗口预算;每流窗口独立预算,流间互不侵蚀(MUX-01/MUX-02 的落地形态)。— **Reversibility:** one-way — T4 是 PROJECT.md Core Value 的不可妥协项;改显式队列会改变全链路延迟与失败语义。
- **D-07:** **阻塞到底,零人工断流/计时兜底**:悬挂是 TCP 正确语义(发送方被自家窗口卡住);合法慢消费者(大文件 + 慢盘)不被误杀;进程级死亡由心跳判死接管(会话撕裂 → 全流 RST)。单流卡死不视为故障。

**流拓扑与版本协商 (Stream Topology & Version Negotiation)**
- **D-08:** **local 开流 + 流首帧 hello**:local accept 即在现存会话上开新 data stream,首帧为 M0 versioned hello 的 M1 升格(版本 + target string),此后原始字节直通;remote 读 hello 后 per-flow dial target(TRSP-05 语义保持)。与 M0 形态一脉相承,零额外往返。— **Reversibility:** costly — M1 线格式的一部分;改法撕裂两端兼容(Phase 4 在它之上套帧层)。
- **D-09:** control 流握手 = **双向 hello 互验**:物理连接建立后双方立即各发 versioned hello(版本 + 角色),严格解析(version/length/UTF-8,延续 M0 校验链纪律:解析通过前不分配资源)通过才继续;反接/异版本/角色错配即刻可诊断;单 v1 版次,留扩展槽。— **Reversibility:** costly — 线协议;后续兼容由版次槽承载,改形态 = 协议 break。

### Claude's Discretion

*(Copied verbatim from 03-CONTEXT.md.)*

精确常量与实现结构留给 research/planner:≈1 s bounded-wait 与 ≈2 s 重拨的确切值;yamux `Configuration` 全项(window update 间隔、stream window size、max streams、max frame size —— 注意 Noise 的 u16-BE/MAXMSGLEN 65535 帧层关系只在 Phase 4 成立,M1 不预做);MUX-03 并发 accept 的结构(task-per-stream vs 有上限 taskset);hello 帧编码细节(与 M0 hello 校验链共享代码);M0 ready-pool → M1 durable session 的替换面(remote 侧拨号循环合并、local 侧 ready-pool 改造为会话活性注册表);心跳的精确表述(15 s/3 miss)可在计划层修整,但档位与判死窗量级锁定。

### Folded Todos

*(Copied verbatim from 03-CONTEXT.md.)*

- **WR-06 carry** (`phase-03-wr06-stale-ready-pool.md`,M1 must-have):stale pooled ready connection must never reach a client。本 phase 落点:D-05 心跳窗门槛 + 新会话握手自证新鲜;验收 = 失败注入测试(会话心跳窗过期后 accept,证明客户端不可能拿到陈旧会话)。

### Deferred Ideas (OUT OF SCOPE)

*(Copied verbatim from 03-CONTEXT.md.)*

None — 讨论全程未出 phase 边界。唯一边界重申:backoff/jitter、自动隧道重建、outage 期快失败文案均归 Phase 4(T6/RELY-03),本 phase 只供给心跳与固定间隔重拨。
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (from REQUIREMENTS.md) | Research Support |
|----|-------------|------------------|
| MUX-01 | 单物理连接多流复用——1 条控制流(会话元数据、心跳、映射表)+ 每条本地 accept 一条数据流;帧具备 `stream_id \| data \| FIN \| RST \| window` 最小字段 | yamux 0.14.1 is the wire format: frame tags `Data/WindowUpdate/Ping/GoAway` and flags "SYN=1, ACK=2, FIN=4, RST=8", stream-id parity split, id 0 reserved ([VERIFIED] below, Architecture Patterns §Frame Facts). Control stream = remote-opened first stream (yamux id 1); data streams = local-opened (D-08). Stream cap = `Config::set_max_num_streams`. |
| MUX-02 *(T4)* | 流级窗口流控+有界缓冲——慢消费者(对端停读)不会导致任何一侧内存无界膨胀 | Backpressure is ALWAYS-ON in 0.14.1 (0.13.0 removed `WindowUpdateMode`; CHANGELOG) and credit-gated writes return `Poll::Pending` at 0 credit ([VERIFIED] stream.rs quote). Memory bound = `set_max_connection_receive_window` cap (DoS doc). D-06/D-07 chain: pump stops reading → window fills → TCP window closes end-to-end; no artificial stall timers. |
| MUX-03 | 并发 accept 能力——多个客户端同时连接本地监听端口,每流独立转发且彼此隔离 | Task-per-stream (`tokio::spawn` per accept, existing local.rs serve shape); `Connection` driven by ONE task, outbound opens via the drive-task command channel; `TooManyStreams` is the saturation error → reset that accept, listener keeps serving. |
| MUX-04 | 心跳/保活——空闲隧道保持存活并检测对端静默死亡(NAT 静默回收场景) | yamux 0.14.1 has a protocol-level PING frame, auto-answered (`on_ping` → ACK-ping), but NO application-facing ping API ([VERIFIED] full public API = 4 methods). Research defines the drive-tick mechanism that emits genuine yamux PINGs at the locked 15 s cadence and the 3-miss/45 s liveness gate (D-03/D-04/D-05, Architecture Patterns §Heartbeat). |
</phase_requirements>

# Phase 3: Multiplexing & Concurrency (M1) - Research

**Researched:** 2026-12-01
**Domain:** TCP stream multiplexing (yamux 0.14.1) + tokio 1.54 glue, heartbeat/keepalive, window flow control — swap-in transport below the unchanged M0 semantics
**Confidence:** HIGH

## Summary

M1 replaces M0's one-TCP-per-flow transport with one durable yamux 0.14.1 connection between local and remote. The work is **glue and policy**, not a new protocol: yamux already carries exactly the MUX-01 frame contract (stream_id / data / FIN / RST / window), flow control with end-to-end backpressure is hard-wired into 0.13+ (the `WindowUpdateMode` knob M0's research worried about was removed in 0.13.0 — backpressure is always on), and the spike (plan 01-04) already proved the exact T1/T2 mappings under tokio (half-close→FIN, drop→RST, `WriteZero` on peer reset). The funded research (ARCHITECTURE/STACK/PITFALLS/SPIKE) pins the stack and the swap-under contract; this document verifies every API name against the vendored 0.14.1 source and resolves the three open decision areas the planner actually needs: the configuration knobs (those of 0.14, not the removed 0.13 ones), the heartbeat mechanism (0.14.1's ping is internal/RTT-only — the locked "yamux 原生 ping" heartbeat must be driven from a timer that polls the connection), and the FIN/RST/reset mapping that keeps D-01's "client always sees ConnectionReset" property true at the stream layer.

The one non-obvious, plan-shaping finding: **yamux 0.14.1 exposes no public ping or keepalive API.** The wire-level PING frame exists and every received ping is auto-answered, but pings are generated internally only as an RTT sampler — `rtt::next_ping()` fires at a 10 s interval while the connection is being polled, and never when idle ("This is deliberate as an idle connection does not need RTT measurements"). The locked D-03/D-04 heartbeat (15 s ping, 3 miss ≈ 45 s, yamux-native, symmetric) therefore becomes: a `tokio::time::interval` (15 s) wakes the connection's drive task; each wake runs `next_ping()`, emitting a genuine yamux PING frame (bandwidth ≈ 12 bytes/15 s); each end's own pings refresh the peer's view of liveness, and each end judges the peer by inbound-activity freshness with a 3-miss counter — pongs are not observable in the public API, so a miss is counted on zero inbound bytes through one whole interval, which is observable by wrapping the transport socket. This satisfies D-04's "native ping, no self-made application heartbeat" (control stream carries no heartbeat structure) with no protocol fork.

A second plan-shaping verification: on session death, yamux 0.14.1 stream reads end in `Ok(0)` EOF (graceful-looking) — for D-01 (every client flow must observe `ConnectionReset`, never graceful FIN) the glue must own a thin per-stream adapter that converts "session dead / stream reset" into `io::Error` so the pump's unchanged error path emits its real RST. The pump module's T1/T2/T3 semantics survive byte-identical; its signature gains one trait bound (see Architecture Patterns §Pattern 3).

**Primary recommendation:** Build a `session`/`mux` module directly on `yamux 0.14.1` (`poll_new_outbound`/`poll_next_inbound` driven by ONE task, `tokio_util::compat` bridge), start from the spike's explicit Configuration (`set_max_num_streams(16)` + `set_max_connection_receive_window(Some(8 MiB))`), implement the heartbeat as a 15 s drive-tick + 3-miss inbound-freshness gate with all constants injectable for tests, reproduce M0's `READY_WAIT`(1 s)/`REDIAL_INTERVAL`(2 s)/reset-chain verbatim, and add the WR-06 failure-injection test in the `tests/direct_m0.rs` fixture style.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Physical connection + yamux drive task | Transport (mux glue, both roles) | — | One `Connection` per session, one drive task; every stream registry and hello exchange rides on it. |
| Control stream hello validation (version/role) | Protocol layer (shared hello module) | Local + Remote roles | Same validation chain as M0 (`read_hello` shape); parse-before-allocate discipline (D-09). |
| Heartbeat (ping emission + liveness gate) | Transport (mux glue) | Local role (accept gate consumer) | Ping is yamux-native (drive-tick); the local accept path is the WR-06 gate's only consumer. |
| Per-accept data stream open + hello write | Local role | Transport | D-08: local opens the stream, writes the versioned hello (version + target), then hands the stream to the pump. |
| Target resolution + dial (T5) | Remote role | — | Unchanged from M0: the `TargetResolver` seam is the only dial path (remote.rs). |
| Per-stream byte splice (T1/T2/T3 semantics) | pump.rs (single home of TCP truth) | Transport adapters | Pump re-encoded per-direction FIN/RST mapping survives; only its signature gains a reset-seam trait bound. |
| Bounded-wait accept + ready/session registry | Local role | — | M0's `READY_WAIT`/`feeder`/`serve` shape becomes the session liveness registry (D-02 carry-over). |
| Session re-dial (fixed 2 s, no backoff/jitter) | Remote role | — | M0's `redial_loop` upgraded to session establishment; REDIAL_INTERVAL carried verbatim. |
| Window flow control / bounded buffers | yamux 0.14.1 (library) | — | Always-OnRead (0.13.0+); per-stream credit + connection receive-window cap = the memory bound. |

## Project Constraints (from CLAUDE.md)

Actionable directives extracted from `.claude/CLAUDE.md` (Read this session, verbatim):

- **Stack**: Rust; 「TCP 先行 + 现成 mux 库(蓝图 D4)」— a library mux, never hand-rolled (D4 pinned to yamux 0.14.1).
- **Protocol**: 「TCP L4 字节透明转发 only。UDP/QUIC/HTTP3、远端 unix socket endpoint 是扩展位,不改协议设计」— M1 changes no forwarding semantics, only the transport between listener and dialer.
- **Security**: 「本地绑定硬默认 `127.0.0.1`,跨接口绑定需显式选项+警告;relay 哑原则…remote-side 审计日志;特权端口(<1024)启动时明确报错」— loopback default IS the direct-mode access control until Phase 4 crypto; nothing in M1 weakens it (M1 touches no CLI binding surface).
- **Quality definition**: 「蓝图 §4 T1–T6 六条透明性要求,各带验收方式」— the T-checklist is the phase's acceptance vocabulary: M1 closes T4 and re-verifies T1/T2/T3/T5 through the mux; T6 remains Phase 4 (M1 only supplies heartbeat + fixed-interval re-dial).
- **Quality**: 「T1/T3 是肤浅实现最常见的两个死亡点」— half-close must survive the mux (yamux FIN), NODELAY stays on every socket of every hop (`configure_tcp` untouched for the physical connection; the mux adds no new sockets except the one physical connection, which passes through `configure_tcp`).
- **Quick-ref copy** (blockquoted stack): tokio 1.54.0 `[features rt-multi-thread,net,io-util,time,macros,sync,signal]`; yamux 0.14.1; `tokio-util` codec/compat; `yamux < 0.13.10` is banned (oversized-frame DoS); 「libp2p-*」 must never enter the dependency graph — direct `yamux` crate + own glue.
- **GSD workflow**: 「Before using Edit, Write, or other file-changing tools, start work through a GSD command」 — plan execution runs via `/gsd-execute-phase`; this research file is itself a GSD artifact.
- **No project skills registered** (`.claude/skills` empty per CLAUDE.md) and **no conventions section** — follow existing in-repo patterns (tests/*.rs fixture family, D01/02 CONTEXT contract style).

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| yamux | `=0.14.1` (promote from dev-deps) | Single-connection stream multiplexing: control stream + per-accept data streams, FIN/RST/window frames | D4-locked, spike-validated (01-04), and **current crates.io release** (max_stable = 0.14.1; 33.4M total downloads). 0.14.1 carries the split-stream-async deadlock fix (PR 233) that the pump's two-leg copy pattern depends on; ≥0.13.10 lineage carries the GHSA-vxx9-2994-q338 frame-DoS fix. `[VERIFIED: ~/.cargo/registry/src/mirrors.ustc.edu.cn-38d0e5eb5da2abae/yamux-0.14.1/src/lib.rs:45]` 「`pub const DEFAULT_CREDIT: u32 = 256 * KIB as u32; // as per yamux specification`」 |
| tokio | `=1.54.0` (already main dep) | Runtime: TCP, `time` (heartbeat interval), task-per-stream | Already pinned with the needed features. `[VERIFIED: Cargo.toml:23]` 「`tokio = { version = "=1.54.0", features = ["rt-multi-thread", "net", "macros", "signal", "io-util", "time", "sync"] }`」 |
| futures | `=0.3.34` (promote from dev-deps) | `poll_fn` drive loop, `futures::channel::mpsc` for the stream registry | yamux itself is futures-0.3-based; the spike drove it through these exact APIs. `[VERIFIED: Cargo.toml:31]` 「`futures = "=0.3.34"`」 (dev section today). |
| tokio-util | `=0.7.20`, feature `compat` (promote from dev-deps) | The tokio↔futures bridge (`compat()` extension traits) | Spike-proven both directions; `Compat::new` is private in 0.7.20 — use the `compat()` traits only. `[VERIFIED: Cargo.toml:34]` 「`tokio-util = { version = "=0.7.20", features = ["compat"] }`」 (dev section today). |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| socket2 | `=0.6.5` (already main dep) | `SO_LINGER(0)` real-RST emitter in the pump's reset path | Unchanged; the D-01 client-visible `ConnectionReset` chain ends here. `[VERIFIED: src/pump.rs:34-36]` 「`pub fn reset(s: &TcpStream) { let _ = SockRef::from(s).set_linger(Some(Duration::ZERO)); }`」 |
| tracing | `=0.1.44` + subscriber `=0.3.23` (already main) | D-06 two-INFO-lines per flow, D-10 channel | Unchanged logging discipline; heartbeat/session events log at INFO. |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| yamux 0.14.1 direct + own glue | tokio-yamux 0.3.2x | Already ruled out in STACK.md (tentacle-framework API surface; direct yamux stays closer to the wire spec). Do not revisit — D4 is locked. |
| yamux 0.14.1 | yamux ≥0.15 (unreleased) | 0.15.0 (master only — `Stream::reset` with error codes, PR 235) is NOT on crates.io; pin stays `=0.14.1`. |
| yamux 0.14.1 | Hand-rolled mux | Banned (D4; PITFALLS Pitfall 5 lists the 7-year history of FIN/window/reset bugs a hand-roll re-learns). |
| Drive-tick heartbeat (recommended) | App-level ping on the control stream | Violates locked D-04 ("control 流不承载心跳结构"). Not an option. |
| Drive-tick heartbeat (recommended) | tokio timer + write on a stream | Sends DATA ≠ PING, breaks "纯 yamux ping" and liveness-only semantics. Not an option. |

**Installation (dependency promotion, exact spike-validated pins — D-08 discipline):**

```bash
# move spike-validated dev-dep pins into [dependencies] (versions already in Cargo.lock)
cargo add yamux@=0.14.1 futures@=0.3.34
cargo add tokio-util@=0.7.20 --features compat
# then remove yamux/futures/tokio-util from [dev-dependencies] (D-08: dev-only pin exists
# precisely so M1 promotes the validated versions; no version churn)
```

**Version verification (run this session):** `cargo search yamux --limit 5` (crates-io) → 「`yamux = "0.14.1"  # Multiplexer over reliable, ordered connections`」 — 0.14.1 IS the newest crates.io release. crates.io API: `"default_version":"0.14.1","max_version":"0.14.1","newest_version":"0.14.1","max_stable_version":"0.14.1","yanked":false,"downloads":33415907,"recent_downloads":5982569,"created_at":"2018-11-09T11:28:27.821828Z","num_versions":51`; version 0.14.1 `"features":{},"downloads":819601,"published_by":"jxs","github_username_matches":true,"build":false` (`cargo info yamux@0.14.1`).

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| yamux 0.14.1 | crates.io | 8 yrs (created 2018-11-09) | 33.4M total / 5.98M recent / 465k weekly; v0.14.1: 819k | github.com/paritytech/yamux (libp2p org) | **OK** | Approved |
| futures 0.3.34 | crates.io (already in-tree dev-dep) | mature, core ecosystem crate | — | github.com/rust-lang/futures-rs | **OK** | Approved (promote dev→main, pin unchanged) |
| tokio-util 0.7.20 (`compat`) | crates.io (already in-tree dev-dep) | mature, tokio official | — | github.com/tokio-rs/tokio | **OK** | Approved (promote dev→main, pin unchanged) |

**Evidence (this session):**
- GSD legitimacy gate: `gsd_run query package-legitimacy check --ecosystem crates yamux` → `{"name":"yamux","verdict":"OK","signals":{"exists":true,"publishedAt":"2018-11-09T11:28:27.821828Z","weeklyDownloads":465311,"repoUrl":"https://github.com/paritytech/yamux","deprecated":false,"postinstall":null,"ecosystem":"crates"},"reasons":[]}`.
- crates.io API (authoritative registry): publisher `jxs` (João Oliveira) with `github_username_matches: true`; license Apache-2.0 OR MIT; `build = false` in the normalized Cargo.toml (no build script); every published version lists `"features":{}` — no feature flags, no postinstall-like hooks. `cargo tree -p yamux` (in-tree): only `futures`, `log`, `nohash-hasher`, `parking_lot`, `pin-project`, `static_assertions`, `web-time` — no tokio, no async-io, no network/temp deps.
- Official docs surface: libp2p/rust-yamux docs.rs + CHANGELOG (master) confirm the 0.14 API shape independently of the vendored source.
- All three packages are already in this repo's Cargo.lock (dev-deps pins) — promotion adds zero new supply-chain surface.

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none
*No packages discovered via non-authoritative sources — all three are in-tree pins from funded research (STACK.md / SPIKE-yamux-snow.md).*

## Architecture Patterns

### System Architecture Diagram

```
                    127.0.0.1 listener (process-scoped, always up)
                              │ accept
                              ▼
   ┌──────────────────────────────────────────────────────────┐
   │ LOCAL ROLE                                                │
   │  feeder classify(peer) ── Ready → session transport      │
   │                     └──── Client → handoff channel       │
   │  serve: [fresh session? ──no──► bounded wait READY_WAIT]  │
   │         [yes: open stream → write data hello → spawn]    │
   │  pump(client_sock, stream_adapter)  ← unchanged core     │
   │  heartbeat: interval(15s) wakes drive task → PING frame  │
   └──────────────┬───────────────────────────────────────────┘
                  │ ONE durable TCP (NODELAY, remote dials in)
                  │ yamux: stream ids — control=1 (remote's),
                  │        data=even ids (local's, per accept)
   ┌──────────────▼───────────────────────────────────────────┐
   │ REMOTE ROLE                                               │
   │  session redial loop (fixed 2 s, no backoff/jitter)      │
   │  drive task: poll_next_inbound → control hello first     │
   │  control stream: read local hello → validate role →      │
   │                 reply own hello (bidirectional, D-09)    │
   │  data stream:  read data hello (version+target) →        │
   │                 TargetResolver::resolve → dial (D-03     │
   │                 timeout) → pump(stream_adapter, target)  │
   │  heartbeat: same 15 s tick + 3-miss gate (symmetric)     │
   └──────────────┬───────────────────────────────────────────┘
                  │ per-flow TCP dial (T5: remote-side resolution)
                  ▼
             target socket (NODELAY)
```

Session loss (either end detects): poison session flag → every stream adapter's `poll_read`/`poll_write` returns `io::Error` → pump error path → `reset(&client)` (linger-0 real RST) → every in-flight client observes `ConnectionReset` (D-01); listener keeps serving; next accept runs the D-02 bounded wait (~1 s) while the remote's fixed-2 s session re-dial lands.

### Recommended Project Structure

```
src/
├── session.rs            # [NEW] session lifecycle: Connection(compat(sock), cfg, mode),
│                         #       drive task + stream registry + heartbeat tick + liveness gate
├── hello.rs (or in pump.rs)  # [NEW/SHARED] M1 hello codecs, reusing the M0 validation chain:
│                         #       data hello (version+target, M0 frame shape on a stream) and
│                         #       control hello (version+role, 2-byte fixed head)
├── local.rs              # [EDIT] ready-pool → session registry; serve: open stream + hello;
│                         #       feeder classification unchanged
├── remote.rs             # [EDIT] redial_loop → session-establish loop; per-data-stream
│                         #       hello→resolve→dial→pump; TargetResolver seam unchanged
├── pump.rs               # [MINIMAL EDIT] signature gains the reset seam (Pattern 3);
│                         #       body/semantics byte-identical; pump_m0 tests untouched
├── cli.rs / config.rs / policy.rs / logging.rs  # unchanged (only wiring call sites)
└── main.rs / lib.rs / relay.rs                 # unchanged (relay still a stub)
tests/
├── pump_m0.rs            # untouched regression net (T1/T2/T3 still pass over TCP legs)
├── direct_m0.rs          # fixture donor: L1 production-classify + L2 always-Ready +
│                         #       FixedResolver + wait_for_ready_count + abort cleanup
└── mux_m1.rs             # [NEW Wave 0] MUX-01..04 + WR-06 failure-injection fixtures
```

### Pattern 1: One drive task + mpsc stream registry (yamux under tokio 1.54)

**What:** `Connection::new(compat(sock), cfg, Mode::…)` is a plain struct; the ONLY public ways to move it are the four `poll_` methods — `[VERIFIED: ~/.cargo/.../yamux-0.14.1/src/connection.rs:90,99,152,207]` 「`pub fn new(socket: T, cfg: Config, mode: Mode) -> Self`」 · 「`pub fn poll_new_outbound(&mut self, cx: &mut Context<'_>) -> Poll<Result<Stream>>`」 · 「`pub fn poll_next_inbound(&mut self, cx: &mut Context<'_>) -> Poll<Option<Result<Stream>>>`」 · 「`pub fn poll_close(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>>`」. One spawned task drives it; the rest of the program opens streams via a command channel to that task (mirrors yamux's own internal `StreamCommand` mpsc design, `connection.rs:313`). The spike proved: `poll_new_outbound` completes without socket progress and the returned `Stream` is usable from any task (its own internal command channel); the drive task must run `poll_next_inbound` until `Ok(None)`/`Err` = connection closed — `[VERIFIED: connection.rs:151]` 「`If this function returns `None`, the underlying connection is closed.`」

**When to use:** Always for this phase. Never drive a `Connection` through tokio `read()` loops (spike: locked anti-pattern), never share the `Connection` across tasks (it is `!Clone` and `!Send`-hostile — hand it to exactly one spawned task).

**Example (spike-derived shape, SPIKE-yamux-snow.md:33-45):**
```rust
// drive loop skeleton; the heartbeat tick is the M1 addition (Pattern 4)
let (streams_tx, streams_rx) = futures::channel::mpsc::unbounded();
let (open_cmd_tx, mut open_cmd_rx) = futures::channel::mpsc::unbounded(); // (oneshot reply per open)
tokio::spawn(async move {
    let sock = sock.compat();
    let mut conn = yamux::Connection::new(sock, cfg, mode);
    let mut hb = tokio::time::interval(HEARTBEAT_INTERVAL);
    loop {
        tokio::select! {
            biased;
            _ = hb.tick() => { tokio::task::yield_now().await; } // next loop re-polls Connection → ping fires
            biased;
            _ = future::poll_fn(|cx| conn.poll_next_inbound(cx)) => {
                match ... { /* new inbound stream → streams_tx; Ok(None)/Err → session dead → poison flag */ }
            }
            biased;
            Some(cmd) = open_cmd_rx.next() => { /* poll_new_outbound → reply the Stream */ }
        }
    }
});
```

### Pattern 2: FIN/RST/reset triage adapter (D-01 + T1/T2 over streams)

**What:** yamux maps peer FIN → our stream state `RecvClosed` (half-close, T1) and peer RST → `Closed` — `[VERIFIED: ~/.cargo/.../yamux-0.14.1/src/connection.rs:731-780]` 「`if frame.header().flags().contains(header::RST) { // stream reset … shared.update_state(self.id, stream_id, State::Closed); …`」·「`let is_finish = frame.header().flags().contains(header::FIN); // half-close … shared.update_state(self.id, stream_id, State::RecvClosed);`」. But session death and stream reset BOTH surface to the pump as read-EOF: `[VERIFIED: ~/.cargo/.../yamux-0.14.1/src/connection/stream.rs:314-356]` 「`fn poll_read( … if !self.config.read_after_close && self.sender.is_closed() { return Poll::Ready(Ok(0)); } … return Poll::Ready(Ok(0)); // stream has been reset`」 — a graceful-looking `Ok(0)` that would let `copy_bidirectional` treat session death as clean FIN, exactly the half-data-as-complete-response failure D-01 forbids. So the glue wraps each data stream in a thin tokio-side adapter that consults, before every poll: (a) the session's poison flag (set by the drive task on `Ok(None)`/`Err`), (b) `stream.is_closed()` (public: `[VERIFIED: stream.rs:188]` 「`pub fn is_closed(&self) -> bool`」) which is only reachable mid-flow via peer RST — in both cases return `Err(io::ErrorKind::ConnectionReset)` instead of delegating; otherwise delegate (peer FIN path stays EOF → T1 shutdown(WR) intact; writes on a dead stream already fail `WriteZero` — `[VERIFIED: stream.rs:206-207]` 「`let msg = format!("{}/{}: connection is closed", self.conn, self.id); io::Error::new(io::ErrorKind::WriteZero, msg)`」). Result: pump's unchanged error branch calls `reset(&client)` → real RST → client observes `ConnectionReset` (D-01, D-04 chain). Draining post-reset buffered bytes is deliberately NOT offered — the reset is surfaced loudly.

**When to use:** Every data stream in both roles; the control stream validates its own error path. Graceful remote FIN (T1) and remote RST (T2) remain observably distinct: EOF vs `ConnectionReset`.

### Pattern 3: Pump signature seam — minimal, single-home discipline

**What:** `pump(client: TcpStream, target: TcpStream)` must accept a stream leg. Make the signature generic with one trait bound and change nothing else: `pub async fn pump<A, B>(a: A, b: B) -> PumpReport where A: AsyncRead + AsyncWrite + Unpin + Resettable, B: AsyncRead + AsyncWrite + Unpin + Resettable`; `Resettable { fn reset_half(&self); }` implemented in pump.rs for `TcpStream` (delegates to the existing `reset()` — the single SO_LINGER home) and for the stream adapter (no-op: dropping the adapter's `Stream` without `poll_close` emits the yamux RST frame — spike-verified). The body, the `CloseReason` classification, and the reset-both-halves error chain stay byte-identical; `tests/pump_m0.rs` continues to lock the semantics. This is the honest reading of the swap-under contract (`02-CONTEXT.md D-01`: pump abstraction survives unchanged; `03-CONTEXT.md`: “pump 挂接 stream 双半(全双工,复用 pump)”): **semantics and the T1/T2/T3 single home survive unchanged; the signature gains one trait bound.** The alternative — a `pump_stream` sibling — duplicates the splice and violates the single home; do not do it.

**When to use:** M1. Note the T1 chain twice-verified: tokio `split` write-half `shutdown()` → `tokio_util::compat` → `Stream::poll_close` → `CloseStream` → FIN frame, `[VERIFIED: stream.rs:421-447]` 「`fn poll_close( … let cmd = StreamCommand::CloseStream { ack }; … self.shared().update_state(self.conn, self.id, State::SendClosed);`」, with the reply path proven by spike test `spike_yamux_half_close_fin_and_reply`.

### Pattern 4: Heartbeat = native-ping drive-tick + inbound-freshness gate (D-03/D-04/D-05)

**What, precisely (this is the key research deliverable):**
1. **Wire pings exist and are auto-answered, but are not app-callable.** `[VERIFIED: ~/.cargo/.../yamux-0.14.1/src/connection.rs:789-797]` 「`fn on_ping(&mut self, frame: &Frame<Ping>) -> Action { … if stream_id == CONNECTION_ID || self.streams.contains_key(&stream_id) { let mut hdr = Header::ping(frame.header().id()); hdr.ack(); return Action::Ping(Frame::new(hdr)); }`」 — any received ping is answered with an ACK-ping (wire "pong"), application-free. The pings yamux GENERATES come only from the internal RTT sampler: `[VERIFIED: ~/.cargo/.../yamux-0.14.1/src/connection/rtt.rs:24,46]` 「`const PING_INTERVAL: Duration = Duration::from_secs(10);`」「`pub(crate) fn next_ping(&mut self) -> Option<Frame<Ping>>`」 — and only while `Active::poll` runs, `[VERIFIED: connection.rs:404-407]` 「`Note `next_ping` does not register a waker and thus if not called regularly (idle connection) no ping is sent. This is deliberate as an idle connection does not need RTT measurements to increase its stream receive window.`」. Public export list contains no ping/keepalive/ControlCommand anywhere (0.12.0 removed `Control`; CHANGELOG) — the mission's "ControlCommand / WindowUpdateMode / Connection::ping/keep_alive" are 0.9-0.12-era names that **do not exist in 0.14.1** (source-grep verified).
2. **Drive-tick.** A `tokio::time::interval(15 s)` in the drive task's `select!` wakes the parked `poll_fn`; each re-poll runs `Active::poll` → `rtt.next_ping()` fires a real yamux PING on the wire at most once per 10 s while a pong is still outstanding — i.e. ≈ one ping per 15 s tick, ~12 header bytes, 「空转带宽近零」. When the peer answers, our socket receives the PONG bytes (invisible to the API, visible to a counting wrapper on the transport socket). Symmetrically, the peer's own 15 s tick sends ITS pings → our inbound byte stream refreshes even while we are fully idle. **This is the locked "yamux 原生 ping、双向对称、不自造应用层心跳" implemented literally**: the bytes on the wire are yamux PING/PONG frames, no hello/heartbeat structure touches the control stream, and each end decides liveness for itself.
3. **Liveness gate.** Because `next_ping` keeps at most ONE ping in flight (`rtt.rs`: `AwaitingPong` blocks further pings until the pong), "3 misses" must be counted on inbound activity, not on unanswered pings: wrap the transport socket in a ~30-LOC adapter that stamps `last_inbound` on every successful read (and stamp `last_outbound` on every flush — D-05's 「任意方向的流量或 ping 都刷新活性」). Each 15 s tick: `now - last_activity >= 15 s` → miss++; else reset. 3 consecutive misses ≈ 45 s → declare dead: drop the connection, poison the session flag → adapters error out → D-01 RST-all → registry marks session stale → next accept takes the D-02 bounded-wait path. Fresh = `now - last_activity <= DEAD_AFTER` at accept time (the WR-06 gate; no accept-time probing, zero extra RTT).
4. **Why a byte counter is required (and is honest).** The public API exposes pong receipt nowhere — the only observable artifact of a healthy peer is inbound bytes (pong, window update, data). A peer that died silently (NAT reap = the threat model) produces zero inbound bytes while TCP half-open; the misses accumulate exactly as designed; a healthy peer refreshes inbound at least twice per 15 s window (its pings) — the 3-miss threshold tolerates a single lost window.

**When to use:** Both roles, symmetric. All timing constants must be injectable (`SessionConfig { hb_interval, dead_after, ready_wait, redial_interval }` with production constants `15 s / 45 s / 1 s / 2 s`) so the WR-06 fixture and the silent-death test run in milliseconds, never by sleeping 45 real seconds. Production values as `pub const`.

### Pattern 5: Stream topology — control-first, data per accept (D-08/D-09)

**What:** Remote dials the physical connection (yamux `Mode::Client`, odd stream ids) and immediately opens its FIRST stream (id 1) = the control stream, writing its control hello; local (`Mode::Server`, accepts) gets `poll_next_inbound` id 1 first, validates the hello strictly, and replies its own hello on the same stream — a bidirectional hello on ONE control stream satisfies 「双向 hello 互验」 with a single RTT and no second stream. Local then opens one data stream per accept (even ids), writing the M1 data hello (version + target string; M0 frame shape: `[version u8][u16-BE len][target]`, exactly `[VERIFIED: src/pump.rs:100-121]` 「`buf[0] = HELLO_VERSION; buf[1..3].copy_from_slice(&(bytes.len() as u16).to_be_bytes()); buf[3..3 + bytes.len()].copy_from_slice(bytes);`」 with 「`pub const HELLO_VERSION: u8 = 1;`」 `pump.rs:18` and 「`pub const MAX_TARGET_LEN: usize = 512;`」 `pump.rs:21`), then raw bytes. Yamux id facts (mind the terminology: the requirement's "stream 0" = the control channel concept; yamux stream id **0 is reserved for the session itself** and cannot be used): `[VERIFIED: ~/.cargo/.../yamux-0.14.1/src/frame/header.rs:287,293,302,306]` 「`pub const CONNECTION_ID: StreamId = StreamId(0);`」「`pub struct StreamId(u32);`」「`pub fn is_server(self) -> bool`」「`pub fn is_client(self) -> bool`」. Control hello = fixed 2-byte head `[version=1 u8][role u8]` (roles: constants for `local`/`remote`; strictly validated BEFORE any allocation, per D-09's parse-before-allocate discipline — mirroring `read_hello`'s head-check-first chain `[VERIFIED: src/pump.rs:127-146]`); version/role mismatch → precise diagnostic line + session teardown (remote's fixed 2 s loop retries). Data-stream hello validation reuses the same chain code as `read_hello` (version, length cap pre-allocation, UTF-8, `TargetAddr::parse_str`), remoted then dials per-flow via the unchanged resolver seam (TRSP-05).

**When to use:** The locked topology (D-08 local-opens-data; D-09 control-first handshake). Stream cap: local gates opens against the registry count before `poll_new_outbound` (the config cap's outbound overshoot surfaces as `ConnectionError::TooManyStreams` — reset that accept; and note the inbound side treats cap overflow as a protocol error that kills the connection, `[VERIFIED: connection.rs:731-737]` 「`if self.streams.len() == self.config.max_num_streams { log::error!("{}: maximum number of streams reached", …); return Action::Terminate(Frame::protocol_error()); }`」 — so the cap must be enforced at the opener, which our topology guarantees: remote opens exactly ONE stream ever).

### Anti-Patterns to Avoid

- **Treating poll_next_inbound's `Ok(None)` as ignorable:** it IS the session-death signal; not poisoning the adapters here converts D-01's ConnectionReset into graceful FIN — the exact WR-06-class failure.
- **Stream EOF at the pump without the triage adapter:** `poll_read` returns `Ok(0)` on reset/session-death — feed it raw and T2/D-01 silently degrade (Pitfall 2).
- **Using yamux 0.9-0.12 memory (`WindowUpdateMode::OnRead`, `set_receive_window`, `ControlCommand`):** removed in 0.12/0.13; forcing them does not compile. 0.14 configures only 4 knobs (below).
- **Relying on yamux defaults instead of explicit Configuration:** default = 1 GiB receive-window cap and 512 streams — far beyond single-user needs; PITFALLS Pitfall 5 mandates explicit knobs.
- **Unbounded channels between glue tasks** (STACK.md "What NOT to Use"): bounded mpsc + pause; window credits do the rest (D-06).
- **Sending data on the control stream after handshake, or a second control-authoring side:** the control stream is exactly one, remote-owned, hello-only; heartbeat is not a message on it (D-04).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Stream multiplexing / framing | Hand-rolled framed mux | yamux 0.14.1 | D4 locked; 7 years of fixes (FIN/RST races, window semantics, frame-splitting, split-stream deadlock PR 233, frame-DoS GHSA) are in the pin. |
| Flow control / bounded buffers | Custom credit accounting, queue caps as the primary bound | yamux credit windows (`DEFAULT_CREDIT` 256 KiB initial per stream + `set_max_connection_receive_window` cap) | Always-OnRead in 0.13+; credit-gated writes propagate backpressure to the origin TCP window — the locked D-06 chain. |
| Heartbeat protocol | App-level ping/pong messages on the control stream | Drive-tick → yamux native PING frame + inbound-freshness gate | Locked D-04 bans app heartbeats; this pattern emits real yamux pings. |
| RST emission | `shutdown()`/FIN to signal abort anywhere in the reset chain | layout as-is: `pump::reset` linger-0 (TcpStream legs) / drop-without-`poll_close` (stream legs) | T2 and D-01 require RST ≠ FIN. |
| Half-close plumbing | Custom per-direction state machine | `copy_bidirectional` + `split`-half `shutdown()` → `poll_close` → FIN | T1 verified twice (M0 suite + spike). |

**Key insight:** every hard problem in this phase was already solved inside yamux or inside pump.rs; the M1 code is adapters, cadence constants, and gates — the failure modes worth planning time are mapping mistakes (EOF-vs-RST, cap enforcement at the opener, drive-task death signaling), not protocol engineering.

## Common Pitfalls

### Pitfall 1: Session death surfacing as graceful EOF (the D-01 killer)
**What goes wrong:** after a silent peer death or a remote stream reset, `Stream::poll_read` returns `Ok(0)`; the pump classifies the flow Graceful; the local client reads EOF instead of `ConnectionReset` — a truncated response passes as complete.
**Why it happens:** `[VERIFIED: stream.rs:319-321,355-356]` the reset/death paths are deliberately "drain then EOF" (yamux semantics for `read_after_close`); the pump cannot see the frame layer.
**How to avoid:** the triage adapter (Pattern 2): session-poison flag + `is_closed()` check → `Err(ConnectionReset)` before any delegated read. **Warning signs:** client reads `Ok(0)` after a `kill -9` of the peer; WR-06 fixture fails with a graceful close.

### Pitfall 2: Heartbeat that never sends the second ping (rtt in-flight state)
**What goes wrong:** a naive "send a ping every 15 s" loop silently sends ONE ping: `next_ping()` returns `None` while `AwaitingPong` — second and later ticks emit nothing; a liveness checker counting *sent pings* desyncs; a checker counting *received pongs* is impossible (unobservable).
**Why it happens:** `[VERIFIED: rtt.rs:46-64]` `next_ping` is single-in-flight by design; pongs are consumed inside the crate.
**How to avoid:** count misses on inbound-byte freshness only (Pattern 4 step 3); the tick is an emission opportunity, never a guarantee — the cadence promise D-03 makes is "at least one wire ping per idle window from this end + peer's symmetric pings", which the freshness accounting matches naturally. **Warning signs:** "ping counter" instrumentation that stays at 1; death detection taking 90+ s instead of ~45 s.

### Pitfall 3: Cap overflow kills the session instead of one accept
**What goes wrong:** exceeding `max_num_streams` on the INBOUND side is a protocol error → `Terminate(Frame::protocol_error())` — the whole session dies; outbound overshoot is `TooManyStreams`. Slamming concurrent accepts against the inbound cap self-DoSes the session.
**Why it happens:** `[VERIFIED: connection.rs:731-737]` (inbound) vs `connection.rs:495-496` (`TooManyStreams` only warns/errors the OPENER).
**How to avoid:** enforce the cap at the opener (local registry counts live streams before `poll_new_outbound`); remote opens exactly one stream (control) by construction, so inbound cap is never contested; on local overshoot, reset that accept and keep the listener (MUX-03 fail-fast). Choose the cap to match reality: the spike's `16` is a fine single-user starting value with 8 MiB window. **Warning signs:** a harmless client burst tears the session (remote redials) instead of resetting one flow.

### Pitfall 4: Mis-plumbing the split halves (waker deadlock, PR 233 context)
**What goes wrong:** driving the two pump legs (client↔stream) from two spawned copy loops can deadlock a yamux `Stream` split across tasks if the halves' wakers overwrite each other — the bug 0.14.1 exists to fix; also, `tokio::io::split` on a borrowed adapter vs owned halves changes FIN/RST emission timing.
**Why it happens:** pre-0.14.1 shared one waker slot between halves (CHANGELOG 0.14.1, PR 233); drop-order determines whether RST fires (owns the `Stream` only when the compat wrapper's halves are both dropped).
**How to avoid:** pin `=0.14.1` (already pinned); keep one task per pump (the M0 spawn shape: `tokio::spawn(pump(...))` with both halves inside) — copy loops stay in the pump; the triage adapter holds the `Stream` so drop-without-close → RST is deterministic. **Warning signs:** streams hang after a burst of concurrent flows; RST missing on abort paths.

### Pitfall 5: Stale-session self-poisoning regression (WR-06)
**What goes wrong:** accept is served from a session whose peer died silently (NAT reap); the client connects, hangs, then sees a confusing failure — the Phase-2 "stale ready pool" advisory reopens at the session layer.
**Why it happens:** TCP gives no prompt error for silently-dead peers; the heartbeat window is the only truth source.
**How to avoid:** the D-05 gate checks freshness BEFORE opening the stream (no accept-time probing); tear-down and gate share one `last_activity` stamp so the race window is a single atomic read; the WR-06 failure-injection fixture (Validation Architecture) proves a client can never receive a stale session: assert `ConnectionReset` within `READY_WAIT + slack`, never `Ok(0)`, never a flow that starts. **Warning signs:** the fixture passing with a graceful close; gate consulted after stream open.

## Code Examples

Verified patterns from official/repo sources:

### HELLO frame (M0, the M1 data hello's exact shape) — `src/pump.rs:100-121` (Read this session)
```rust
// write side — version byte + u16-BE length + target, from a fixed stack buffer sized 3 + MAX_TARGET_LEN
buf[0] = HELLO_VERSION;                       // HELLO_VERSION = 1 (pump.rs:18)
buf[1..3].copy_from_slice(&(bytes.len() as u16).to_be_bytes());
buf[3..3 + bytes.len()].copy_from_slice(bytes);
s.write_all(&buf[..3 + bytes.len()]).await
```
```rust
// read side — the validation chain M1 must reuse (pump.rs:127-146): version, length cap,
// UTF-8, TargetAddr::parse_str — all rejections are Ok(None), no allocation before the cap check
s.read_exact(&mut head).await?;
if head[0] != HELLO_VERSION { return Ok(None); }
let len = u16::from_be_bytes([head[1], head[2]]) as usize;
if len == 0 || len > MAX_TARGET_LEN { return Ok(None); }
```

### Explicit Configuration for M1 — spike values (SPIKE-yamux-snow.md:38-42) over the verified 0.14 API
```rust
// Verified against vendored source: yamux-0.14.1/src/lib.rs
//   pub struct Config {            // lib.rs:79-84 — the ONLY four knobs in 0.14
//     max_connection_receive_window: Option<usize>,  // default Some(1 GiB)
//     max_num_streams: usize,       // default 512
//     read_after_close: bool,       // default true
//     split_send_size: usize,       // default 16 KiB
//   }
let mut cfg = yamux::Config::default();
cfg.set_max_num_streams(16);
cfg.set_max_connection_receive_window(Some(8 * 1024 * 1024)); // ≥ 256 KiB × 16 (lib.rs invariant)
cfg.set_read_after_close(true);   // explicit (default), buffered drain only pre-triage
cfg.set_split_send_size(16 * 1024); // explicit (default): fits yamux's 16 KiB interleave split
// Note: asserts fire on violation — lib.rs:129-134:
//   "`max_connection_receive_window` must be `>= 256 KiB * max_num_streams` to allow each
//    stream at least the Yamux default window size"
```

### Triage adapter skeleton — closes D-01/T2 (recommendation, [ASSUMED-design] grounded in the verified API above)
```rust
struct SessionStream { inner: Compat<yamux::Stream>, alive: Arc<AtomicBool> }
impl AsyncRead for SessionStream {
    fn poll_read(/* … */) -> Poll<io::Result<usize>> {
        if !self.alive.load(Relaxed) || self.inner.get_ref().is_closed() {
            return Poll::Ready(Err(io::Error::new(io::ErrorKind::ConnectionReset,
                "session lost — stream reset")));
        }
        Pin::new(&mut self.inner).poll_read(cx, buf)   // peer FIN => Ok(0) EOF (T1 intact)
    }
}
// AsyncWrite analog: dead session => Err(WriteZero/ConnectionReset) before delegating
```

### Heartbeat constants and drive-tick (recommendation skeleton; D-03 membrane, exact miss format = planner discretion)
```rust
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(15); // locked cadence
pub const HEARTBEAT_MISSES: u32 = 3;                             // locked ≈45 s window
pub const SESSION_DEAD_AFTER: Duration = Duration::from_secs(45); // accept-gate threshold
// counting wrapper around the TcpStream BEFORE Connection::new: stamps last_inbound on
// every poll_read success, last_outbound on every poll_flush — DN: tokio-visible bytes only
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| yamux `WindowUpdateMode::OnReceive/OnRead` knobs | Backpressure always on (OnRead behavior); dynamic receive-window auto-tuning toward BDP, capped by `max_connection_receive_window` | yamux 0.13.0 (PR 176/178) | M1 needs no flow-control policy code; only the cap and the D-06 chain remain |
| yamux `Control`/`ControlledConnection` handles (`open_stream`, close, ping-era API) | `Connection` `poll_new_outbound`/`poll_next_inbound` only | yamux 0.12.0 (PR 164) | The glue's command channel replaces `Control`; no app ping — hence Pattern 4 |
| rand-based connection ids / ping nonces | per-connection atomic counters | yamux 0.14.0 (PR 229) | Removed `rand` from the runtime dep tree (smaller static binary) |
| Split-stream deadlock (shared waker slot) | per-half wakers | yamux 0.14.1 (PR 233) | The pin exists precisely because the pump splits each stream into read/write halves |
| Hashicorp-yamux initial-window flag era (0.5.0→0.8.0 interop ladder) | additive-window semantics always assumed | yamux 0.8.0 | Only matters if interop with other yamux implementations is ever needed; both ends are this crate |

**Deprecated/outdated (verified against the 0.14.1 source — do not cite into the plan):**
- `WindowUpdateMode` (removed 0.13.0), `Control`/`ControlCommand` (removed 0.12.0), `set_receive_window`/`max_buffer_size`/`window_update_mode`/`keep_alive` config fields (do not exist in 0.14.1 — source-grep across `src/`).
- `Compat::new` (private in tokio-util 0.7.20; use the `compat()` extension traits).
- `snow::constants::MAXMSGLEN` public path (private in snow 0.10.0 — irrelevant to M1 anyway; u16-BE/65535 framing is Phase 4-only per CONTEXT discretion note).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Triaging "peer RST" via public `is_closed()` mid-pump is sufficient (no public state accessor distinguishes `RecvClosed` from `Closed`), and the poison flag covers session death | Architecture Patterns P2/P3 | Low-Medium: if a spurious `Closed` occurs on a healthy path, flows reset unnecessarily — covered by fixtures; adjust adapter logic only, not protocol |
| A2 | The 15 s tick reliably yields ≈15 s yamux-ping cadence (10 s internal `PING_INTERVAL` + single-in-flight semantics) | P4 | Low: cadence may be up to +RTT skewed; death window still ~45 s as locked; only the precise spacing varies |
| A3 | Control hello as fixed `[version][role]` 2-byte head (no length/payload) suffices for D-09's "版本 + 角色" and the extension slot is version-gated | P5 | Low: if the user wants a richer control hello later, version 2 extends it — v1 byte layout is the planning-time choice (planner discretion area) |
| A4 | `pump`/`Resettable` generic bound on a 0-Sized-marker type keeps monomorphization cost negligible | P3 | Negligible: two instantiations (TcpStream, adapter) |
| A5 | M1 needs no per-pump spawns beyond the M0 shape (one task per flow) and 16 streams cast the cap | P5 | Low: planner may raise the cap after MUX-03 load testing — a constant |
| A6 | Heartbeat "miss" = a full 15 s window with zero inbound bytes is the right miss definition for D-03's "3 miss" | P4 | Low: wording of D-03 allows planner-level refinement of the miss format; the ~45 s window is locked regardless |

**If this table is empty:** n/a — six recommendations flagged above are planner-level encodings of locked decisions, not gaps in decision authority.

## Open Questions (RESOLVED)

1. **Miss-counting semantics ("3 miss" precise format)**
   - What we know: locked membrane = 15 s cadence, ~1 min death window. yamux keeps one ping in flight, so misses must be measured on inbound silence.
   - What's unclear: whether miss #N = "no inbound for N full intervals" (recommended) or a resettable counter on failed emission slots — planner discretion per CONTEXT.
   - Recommendation: use the inbound-freshness counter (A6); document in the plan that no public API can observe pongs, so this is the only honest signal.
   - **RESOLVED —** inbound-freshness counter adopted: a miss = one FULL 15 s window with zero inbound bytes; any-direction traffic or ping refreshes the stamp; 3 consecutive misses ⇒ dead (≈ 45 s); accept gate = `now - last_activity <= SESSION_DEAD_AFTER` (03-01-PLAN.md Phase Notes OQ1; fixture-pinned by 03-03-PLAN.md via `stale_session_never_reaches_client` + `heartbeat_dead_peer`).

2. **Stream cap number (16 vs larger)**
   - What we know: spike exercised 16 with its 8 MiB window invariant (≥ 256 KiB × 16); single-user scope; `TooManyStreams` overshoot resets only the new accept.
   - What's unclear: whether 16 concurrent flows is the product ceiling or merely a starting default.
   - Recommendation: ship 16 in wave 1, run the MUX-03 concurrent fixture at 2× and 8×, tune the constant before the phase gate. No user decision needed.
   - **RESOLVED —** ship 16 (the 8 MiB ≥ 256 KiB × 16 invariant holds), enforced opener-side in src/local.rs: over-cap resets ONE accept with an INFO line and the session survives; the 03-02 overflow leg drives the factory at max_num_streams(2) (03-01-PLAN.md Phase Notes OQ2).

3. **hello version byte for M1 data streams (1 vs 2)**
   - What we know: M0 `HELLO_VERSION = 1`; the M1 data hello rides a different transport (yamux stream), so version bytes cannot collide across transports; D-09's "单 v1 版次" statement targets the control hello.
   - What's unclear: whether the M1 data hello should bump to 2 to force-mismatch hypothetical M0-shaped peers.
   - Recommendation: keep `1` (transport disambiguates; the validation chain shares one code path); the control hello also starts at `1`. This is the planner's hello-encoding discretion.
   - **RESOLVED —** keep `1` (transport disambiguates; the validation chain shares one code path); the control hello also starts at `1` with the version-gated extension slot (03-01-PLAN.md Phase Notes OQ3).

4. **`read_after_close` true vs false in production Configuration**
   - What we know: the triage adapter intercepts before yamux's drained-EOF can reach the pump, so the knob only affects behavior inside the adapter's shadow.
   - Recommendation: explicit `true` (default parity, spike-proven) — defense in depth argues for `false` (instant EOF on dead connections), but the adapter makes the point moot; planner may choose either and must keep it explicit.
   - **RESOLVED —** explicit `true` (default parity, spike-proven) — the triage adapter preempts the drained-EOF behavior and the knob stays explicit per the anti-pattern list (03-01-PLAN.md Phase Notes OQ4).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo / crates.io reachability | dependency promotion | ✓ | rust-toolchain stable (repo pins 1.85; `rust-version = "1.85"`) | registry mirror (ustc) configured; `--registry crates-io` verified working |
| yamux 0.14.1 vendored source | API verification | ✓ | `~/.cargo/registry/src/mirrors.ustc.edu.cn-38d0e5eb5da2abae/yamux-0.14.1` | — |
| tokio `time` feature (heartbeat), `sync` | MUX-04, MUX-03 | ✓ | in `[dependencies]` already (Cargo.toml:23) | — |
| tokio `test-util` feature | synthetic-clock tests | ✗ | not in the feature list | **Use injectable `SessionConfig` durations instead** — no tokio feature change (planned) |
| gsd-tools (commit seam, legitimacy gate) | workflow | ✓ | `/Users/yue.weny/.dsh/profiles/web/node_modules/dsh-gsd/gsd-core/bin/gsd-tools.cjs` | — |
| Network for web sources | research only | ✓ | built-in web_fetch/web_search + cargo | — |
| External services (NAT boxes, relays) | — | — | none — in-process loopback fixtures only, per the established test discipline | — |

**Missing dependencies with no fallback:** none.
**Missing dependencies with fallback:** tokio `test-util` — fallback is the injectable-duration pattern above (also simpler and 3-OS-safe).

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust `#[test]`/`#[tokio::test]` integration suites under `tests/`; 3-OS GitHub Actions CI is the authority (PROJECT.md Key Decisions; local-red/CI-green policy) |
| Config file | none — established suites: `tests/{cli_surface,security_policy,profile,pump_m0,direct_m0}.rs` |
| Quick run command | `cargo test --test pump_m0` / `--test mux_m1` (per-file) |
| Full suite command | `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` (the locked CI-parity line, `[VERIFIED: .planning/research/SPIKE-yamux-snow.md:124]`) |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| MUX-01 | control stream (id 1, remote-opened) + one data stream per accept, streams isolated; bidirectional hello validates | integration | `cargo test --test mux_m1 -- control_hello_and_data_stream` | ❌ Wave 0 |
| MUX-02 (T4) | stalled consumer: window-backed pressure; bounded bytes-in-flight; other streams unaffected | integration + unit | `cargo test --test mux_m1 -- t4_slow_consumer_bounded` | ❌ Wave 0 |
| MUX-03 | N concurrent clients → independent byte-identical echoes; cap overflow resets only the excess accept | integration | `cargo test --test mux_m1 -- concurrent_accepts` | ❌ Wave 0 |
| MUX-04 | idle session survives (heartbeat pings), silent-dead peer detected within ~dead window | integration | `cargo test --test mux_m1 -- heartbeat_dead_peer` | ❌ Wave 0 |
| WR-06 (folded, must-have) | accept on an expired-heartbeat session must NEVER reach a client: assert `ConnectionReset` within `READY_WAIT+slack`, panic on `Ok(0)` | failure injection | `cargo test --test mux_m1 -- stale_session_never_reaches_client` | ❌ Wave 0 |
| TRSP-02/03/04 regression through the mux | half-close, FIN≠RST, NODELAY survive the transport swap | integration | `cargo test --test pump_m0` (untouched) + M1-equivalents | pump_m0 ✅; M1-equivalents ❌ Wave 0 |

### Sampling Rate

- **Per task commit:** the affected fixture file, e.g. `cargo test --test mux_m1 -- <test>` (< 30 s each; fixtures use the injectable-clock pattern, never 45 s real sleeps).
- **Per wave merge:** `cargo test --all-targets`.
- **Phase gate:** `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` green on the 3-OS CI matrix before `/gsd:verify-work`. The suite is never weakened/skipped (locked user contract; STATE.md).

### Wave 0 Gaps

- [ ] `tests/mux_m1.rs` — MUX-01..04 + WR-06 fixtures (base: `tests/direct_m0.rs` L1/L2/FixedResolver shape, lines 37-259: L1 production classifier + L2 always-Ready feeder + `wait_for_ready_count` deadline poll + abort cleanup).
- [ ] Silent-death injector helper — a fixture-side remote that leaks its `TcpStream` (`std::mem::forget`) to simulate NAT reap with no FIN/RST (in-process, cross-OS; process exit reaps the fd).
- [ ] `test-util`-free clock: `SessionConfig` durations injectable in session constructors (production = `pub const` 15 s/45 s/1 s/2 s).
- [ ] WR-06 fixture assertions copied from `tests/direct_m0.rs:426-450` (the D-02 miss shape: `Ok(0)` panics, `Err(ConnectionReset)` passes, `READY_WAIT + slack` ceiling).

*(Existing infrastructure covers the M0 regression net; the four items above are the only new scaffolding.)*

## Security Domain

> `security_enforcement: true`, ASVS level 1 — `[VERIFIED: .planning/config.json:49-51]` 「`"security_enforcement": true,"security_asvs_level": 1`」.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | No (deferred) | Direct-mode M1 has no peer auth — crypto/pairing is Phase 4. Loopback-default bind is the access control; nothing in M1 changes the bind policy (SEC-01 intact). Flag honestly in the plan's threat model. |
| V3 Session Management | Partial | Session identity = the physical connection + validated control hello (version/role). Session liveness state machine (heartbeat gate) is the only session-state security machinery this phase; no persistence, no tokens. |
| V4 Access Control | No | Single-user tool; no ACL surface. |
| V5 Input Validation | **Yes** | Hello validation chain (version byte, u16-BE length cap 512 pre-allocation, UTF-8, `TargetAddr::parse_str`) — D-09 extends it to the control hello; parse-before-allocate discipline ([VERIFIED: src/pump.rs:127-146]); yamux frame parsing is the library's, on a lineage fixed for oversized-frame DoS (GHSA-vxx9-2994-q338, ≥0.13.10). Malformed hello ⇒ session teardown, never resource allocation. |
| V6 Cryptography | No (deferred) | Zero crypto added this phase; hand-rolled crypto remains forbidden; Noise via snow is Phase 4 (out of scope). |

### Known Threat Patterns for Rust + tokio + yamux (direct mode, unauthenticated)

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Unsolicited session dial to the local listen port from a reachable attacker (direct mode has no auth until Phase 4) | Spoofing / Elevation | Loopback-default bind (SEC-01); non-loopback binds already warn; control hello role-mismatch rejects peers immediately; this phase documents — does not close — the direct-mode trust boundary (user's accepted model from 02-CONTEXT). |
| Malformed/oversized hello or frame flood | DoS | Length-cap-before-allocation (512); yamux 0.14.1 frame-DoS fixes; per-session `max_num_streams` + receive-window cap bound memory. |
| Stream exhaustion (open N streams to exhaust ids / backlog) | DoS | `set_max_num_streams` + opener-side gate; `MAX_ACK_BACKLOG = 256` internal; overshoot resets one accept, never the session. |
| Memory amplification via window auto-tuning | DoS | `set_max_connection_receive_window` cap (lib.rs:110-125 DoS-mitigation doc — tuning is capped at observed throughput, and the cap is the hard bound). |
| Stale-session self-poisoning (WR-06 class) | DoS / Availability | D-05 freshness gate at accept; heartbeat death detector tears the session and RSTs all streams (D-01). |
| Protocol downgrade / version confusion | Tampering | Version byte checked FIRST in every hello (M0 chain); strict reject-and-teardown; v1-only with version-gated extension slot (D-09). |

## Sources

### Primary (HIGH confidence — tool-verified this session)

- **Vendored yamux 0.14.1 source** (`~/.cargo/registry/src/mirrors.ustc.edu.cn-38d0e5eb5da2abae/yamux-0.14.1/src/`) — `lib.rs` (Config fields/defaults/setters/invariant, `DEFAULT_CREDIT`, `MAX_ACK_BACKLOG`, `DEFAULT_SPLIT_SEND_SIZE`), `connection.rs` (`Connection` 4-method public API, `Mode`, `on_ping`, `on_window_update` FIN/RST handling, inbound/outbound stream caps, `next_ping` call-site comment), `connection/stream.rs` (`Stream` API, AsyncRead/AsyncWrite, `poll_close`→FIN, EOF-on-reset, `write_zero_err`), `connection/rtt.rs` (`PING_INTERVAL`, `next_ping`), `frame/header.rs` (tags/flags/`CONNECTION_ID`/`StreamId`), `error.rs` (`ConnectionError` variants), `Cargo.toml` (no features, dep list, `build=false`).
- **In-repo source (Read this session):** `src/pump.rs`, `src/local.rs`, `src/remote.rs`, `src/cli.rs`, `Cargo.toml`, `tests/direct_m0.rs`, `.planning/config.json`, `.planning/PROJECT.md`, `.planning/STATE.md`.
- **Funded research (cited, not re-derived):** `.planning/research/ARCHITECTURE.md`, `STACK.md`, `PITFALLS.md`, `SPIKE-yamux-snow.md`.
- **crates.io API** (`https://crates.io/api/v1/crates/yamux`) — 33.4M downloads, 0.14.1 = newest/stable, publisher gpg-verified, features {} per version.
- **GSD package-legitimacy gate** (`gsd_run query package-legitimacy check --ecosystem crates yamux`) — verdict OK.

### Secondary (MEDIUM confidence)

- [libp2p/rust-yamux CHANGELOG (master)](https://raw.githubusercontent.com/libp2p/rust-yamux/master/CHANGELOG.md) — 0.14.1 split-stream fix (PR 233), 0.13.0 `WindowUpdateMode` removal + auto-tuning (PR 176/178), 0.12.0 `Control` removal (PR 164), 0.13.10 GHSA fix; 0.15.0 (unreleased) `Stream::reset`.
- [docs.rs/yamux/0.14.1](https://docs.rs/yamux/0.14.1) — API mirror of the vendored source (cross-check only).
- `cargo info yamux@0.14.1` / `cargo search yamux` (crates-io) — current-release confirmation.

### Tertiary (LOW confidence)

- None — no claims rest on search results alone; everything external was pinned to registry/repo artifacts above.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — every version read from the repo's own Cargo.toml/lock and the registry API this session; 0.14.1 confirmed newest release.
- Architecture: HIGH — API surface and wire semantics verified against the vendored source line-by-line; the only [ASSUMED] parts are the recommended adapter/hello encodings, which are planner discretion areas by CONTEXT.
- Pitfalls: HIGH — each pitfall anchored to a source-verified behavior (EOF-on-reset, single-in-flight pings, inbound-cap terminate) plus the two funded studies.
- Heartbeat mechanism: HIGH on constraints (no public ping API, auto-pong, 10 s sampler, poll-gated emission), MEDIUM on the exact miss-counting recipe (respects D-03's planner latitude).

**Research date:** 2026-12-01
**Valid until:** 2026-12-31 — yamux 0.15 (released on master but not crates.io) could supersede 0.14.1 mid-phase; the pin `=0.14.1` makes this a non-event, but re-check before the phase gate if a crates.io 0.15 with `Stream::reset` appears (it would simplify D-01's reset emission only if the user re-opens D4).
