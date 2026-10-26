# Phase 2: Direct Mode (M0) - Research

**Researched:** 2026-10-23
**Domain:** 透明 TCP 端口转发(直连模式 M0)——tokio 双向泵、half-close/FIN/RST 语义、跨 3 OS 的 RST 制造与夹具、注入式解析缝
**Confidence:** HIGH

<user_constraints>
## User Constraints (from CONTEXT.md)

> 以下内容逐字复制自 `.planning/phases/02-direct-mode-m0/02-CONTEXT.md`(锁定决策 D-01..D-09、Claude's Discretion、Deferred Ideas)。规划器必须遵守,研究不探索替代方案。

### Locked Decisions

#### 流生命周期与连接拓扑 (Flow Lifecycle & Connection Topology)
- **D-01:** 一连接=一流,远端逐流拨入 (one connection = one flow, remote dials in per flow). Remote dials a **ready connection** into the local machine at startup; on every local accept, the ready connection carries the target string to the remote (TRSP-05 locked), the remote dials the target once per flow, and the pump begins; flow end = connection end; remote immediately re-dials to stay ready. Every flow rides one native TCP — FIN/RST/half-close are raw socket semantics with zero frame emulation — so the pump abstraction survives M1's yamux swap unchanged. Same-time service ceiling is one client connection (concurrency is M1's MUX-03). — **Reversibility:** costly — the pump/listener↔dialer seam is the core every later phase reuses; changing the flow topology after M0 invalidates the swap-under contract.
- **D-02:** 无就绪连接竞态 → 有界等待再快失败 (bounded-wait race policy). If a client connects while no ready connection exists (remote's re-dial window, or remote down), the local side waits a bounded window (≈1–2 s) for the re-dial to arrive; if none does, it immediately resets the accept. Healthy systems essentially never hit this; a dead remote fails fast — consistent with success criterion 5 and the listener-keeps-serving requirement.

#### 拨号失败与超时 UX (Dial Failure & Timeout UX)
- **D-03:** New `--dial-timeout <secs>` flag on the **remote** role (remote does the dialing), default 10 s; 0 = no explicit timeout, fall back to the OS default connect timeout. The flag lets scripts and tests inject short values; the 10 s default avoids OS-level 2-minute connect timeouts on blackholed targets. — **Reversibility:** one-way — it joins the v0.1.0 published CLI contract; removing it later breaks user scripts and docs (same class as Phase 1 D-01/D-02).
- **D-04:** On remote dial failure of the target (refused / timeout), the local side immediately resets the client accept — client observes "connection reset", the same immediate, unambiguous feel as ECONNREFUSED and observably distinct from a graceful FIN (T2 spirit) — and both ends log one actionable line each (target string + failure reason).
- **D-05:** Remote startup while the local machine is unreachable → fixed-interval re-dial (≈2 s) with one log line per failed attempt, Ctrl-C exits. Deliberately the same mechanism as the steady-state re-dial loop of D-01 — no backoff/jitter/heartbeat检测, all of which belong to Phase 4 (T6).
- **D-06:** Per-flow runtime logging: two INFO lines per flow — one on open (client source → target), one on close (bytes both directions + close reason FIN/RST/error). `RUST_LOG` can silence; this stays separate from Phase 5's SEC-03 JSONL audit channel (D-10's human-readable channel).

#### T2 RST 夹具的跨 OS 验收 (T2 RST Fixture Cross-OS Acceptance)
- **D-07:** One portable assertion shape across all three OSes: graceful close → read yields EOF (`Ok(0)`); socket2-forced RST → read yields `ErrorKind::ConnectionReset`. tokio normalizes the per-OS error codes; no `cfg` branches by default — a narrow `cfg` guard opens only if CI proves an OS takes an exception (watch-item "uniform behavior beats drift").
- **D-08:** `socket2` enters as a **main** dependency: the pump's "reset on dial failure" (D-04) uses `set_linger(0)` + close to produce a real RST uniformly on Linux/macOS/Windows (Rust std exposes no SO_LINGER; the close-with-unread-data trick is Linux/macOS-only). The T2 fixture shares the same dependency.

#### 双主机夹具机制 (Dual-Hosts Fixture Mechanism)
- **D-09:** The remote side's dial goes through an **injectable async resolver seam** (production: `ToSocketAddrs`/getaddrinfo). The dual-hosts fixture injects a fake resolution (`corp-db.internal → 127.0.0.2`) and asserts (a) the target string crossed verbatim to the remote side and (b) bytes flowed to the address that only exists in the remote's world — proving resolution/dialing happens remotely only. Zero system-hosts editing, green on all three CI OSes. The resolver seam is also the architectural口 M1+ and the future unix-socket endpoint (blueprint §0.1) ride on. — **Reversibility:** costly — the seam becomes a load-bearing architecture point for later phases.

### Claude's Discretion

User deferred no explicit decisions; these are left to research/planner: the exact constants behind "≈1 s" (D-02) and "≈2 s" (D-05); the ready-connection re-dial pacing; the in-band format for conveying the per-flow target string on the ready connection (length-prefixed vs line; research mandates a versioned hello — see Canonical refs); the exact shape of the injected resolver seam (generic parameter vs test-time redirect); TCP-keepalive stance in M0 (none planned — heartbeat is M1/MUX-04); and the bounded-wait timeout plumbing on the local side. One user-side question intentionally NOT forced here: whether `--dial-timeout` should also appear on the local role for symmetry — planner may surface it as an option, default no.

### Deferred Ideas (OUT OF SCOPE)

- Daemon↔relay long-lived connection, auto-rebuild on failure, fast-fail of new flows during outage: all per ROADMAP Phase 4 (T6, RELY-03) as already written — Phase 2 adds nothing.
- Backoff/jitter on re-dial, heartbeat-based dead-peer detection: Phase 3/4 territory, deliberately excluded from D-05.

</user_constraints>

<phase_requirements>
## Phase Requirements

> 来源:[.planning/REQUIREMENTS.md:12-16](REQUIREMENTS.md) (verbatim descriptions quoted below)。

| ID | Description | Research Support |
|----|-------------|------------------|
| TRSP-01 | 本地进程绑定 `127.0.0.1:PORT`,对每个入站连接执行远端 dial 并建立双向字节转发泵(本地 accept → 远端 dial → 并发双向 copy) | Architecture Pattern 1(泵 = copy_bidirectional 套壳)、Pattern 4/5(local serve loop + remote redial loop)、Code Example 1 |
| TRSP-02 *(T1)* | half-close 逐向传播——客户端 shutdown(WR) 后,仍能继续读到对端传输的字节;一侧 EOF 不杀死反向流 | `copy_bidirectional` 官方语义 [VERIFIED] (EOF → 对侧 shutdown(WR),反向继续)——见「tokio 1.54 泵语义」;Test Map T1 |
| TRSP-03 *(T2)* | FIN 与 RST 语义区分——远端目标立刻复位(RST)与优雅关闭(FIN)在本地表现为不同错误行为,不混为一谈 | socket2 `set_linger(Duration::ZERO)` + close [VERIFIED];泵的错误分类复位传播设计;Test Map T2/T2-rst |
| TRSP-04 *(T3)* | 每个 hop 的两端 socket 一律设置 TCP_NODELAY(监听产生的 per-accept socket 与 dial 产生的 socket 都要显式设置,不继承) | 泵的 `configure_tcp()` 单助手 [VERIFIED] grep 断言;Cargo.toml 已含 `io-util`;Test Map T3 |
| TRSP-05 *(T5)* | 目标地址与 DNS 在远端解析——本地只传目标字符串,远端 agent 每流执行一次 dial;远端 hosts/内网域名可作为目标 | D-01 hello 逐字传输 + D-09 resolver seam(Pattern 3);macOS 127.0.0.2 不可绑发现(见 Pitfall 2)驱动的夹具修正;Test Map T5 |

</phase_requirements>

## Summary

Phase 2 把 pullpipe 从「会讲话的骨架」变成真正的端口转发器。核心是**一个泵**、**一条 3 字节版本化 hello**、**一个注入式解析缝**、**两个常驻循环**。所有 TCP 语义真相收敛进 `src/pump.rs`:双向 splice 用 `tokio::io::copy_bidirectional`(其官方语义恰好是 T1:一侧 EOF 只 shutdown 对侧写半、反向继续),但错误路径需要泵自己分类——`copy_bidirectional` 遇错直接返回且「部分数据可能丢失」、不处理对侧,因此 M0 的泵要在错误分类后用 `socket2::SockRef::set_linger(Some(Duration::ZERO))` + close 把 RST 传播到相邻 hop,让拨号失败(D-04)、远端复位(T2)都作为真实的 `ErrorKind::ConnectionReset` 抵达客户端,与优雅 FIN 保持可观察区分。D-08 已锁定 socket2 作 main 依赖——本阶段唯一的新依赖,`cargo search`/registry 完整审计见 Package Legitimacy Audit。

第二大发现是**两处仓内硬约束**,不处理会直接编译失败或夹具翻车:(1) Cargo.toml 的 tokio 特性列缺 `time` 与 `sync`——D-03 的 `tokio::time::timeout`、D-02/D-05 的定时都会编译失败(verified:`rt-multi-thread","net","macros","signal","io-util"` 是当前完整列表);(2) macOS 无法绑定 127.0.0.2(EADDRNOTAVAIL,本机实测 errno 49——lo0 只默认分配 127.0.0.1),D-09 示例夹具地址「corp-db.internal → 127.0.0.2」在三 OS 上不绿,修正为注入解析器把 `.invalid`(RFC 2606 保留名,三 OS 恒 NXDOMAIN)解析到 `127.0.0.1:<端口>`——证明力更强(本地错误拨号必 NXDOMAIN 失败),且零 hosts 编辑、零别名、三 OS 全绿。

第三块是**就绪连接识别**:单监听端口上,远端 ready 拨入与本地客户端连接必须可区分,而内容/时序探测都不行。生产规则定为 peer IP(loopback=客户端,非 loopback=ready),并把分类器做成注入点;夹具用**独立第二监听器喂池**(fixture 专属 L2,remote dial L2,任何 L2 accept 都是 ready),在单机上测到全部生产代码、三 OS 无碍。M1 换 yamux 时,只有「喂池物」被控制流替换——泵、hello、serve 循环原样存活。

**Primary recommendation:** 把 Phase 2 的 Wave 1 拆成「Cargo.toml 特性补齐(socket2/time/sync)→ `pump.rs`(hello + configure_tcp + 泵与复位传播)→ local serve 循环与 feeder → remote 再拨循环与解析缝」,测试一律进程内 `#[tokio::test]`(fixture 双角色同进程、真实 127.0.0.1 socket),spawn 型套件只补 CLI 面(CI 权威)。

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| 双向字节泵(half-close/RST/NODELAY) | `src/pump.rs`(单一真相源) | — | 研究 ARCHITECTURE 定案:泵是「TCP truth 的唯一家」,T1-T3 验收全打它;M1 的 yamux 只在泵两侧换连接载体 |
| 版本化 hello 的编解码 | `src/pump.rs` | — | hello 是就绪连接上的线上帧格式(M1 前唯一帧),随泵生存;local 写、remote 读 |
| accept 分类与 local 侧 serve 循环 | `src/local.rs` | `src/pump.rs`(握手/泵调用) | listener 属进程生命周期(T6 地基);每 accept 一个流任务,循环体永不因单流错误退出 |
| ready 池与有界等待(D-02) | `src/local.rs` | `src/pump.rs`(超时后 RST 客户端) | 池容量=1(D-01 并发上限),extra dial 关闭并日志 |
| 远端逐流 dial + 解析缝(D-09) | `src/remote.rs` | `src/pump.rs`(泵调用) | dial 代码只存在 remote(结构上保证 T5,与 ARCHITECTURE「Wrong-side dialing」反模式呼应) |
| `--dial-timeout`(D-03) | `src/cli.rs`(声明)+ `src/remote.rs`(施加) | — | 旗标进 v0.1.0 CLI 合同;`0` = 不包 timeout,OS 默认 |
| 再拨循环与固定间隔(D-05) | `src/remote.rs` | — | 固定间隔,无退避/心跳(Phase 4 领域) |
| 绑定策略/端口校验 | `src/policy.rs`(复用,不动) | — | SEC-01/SEC-02 已在 Phase 1 验证;local/remote 启动路径继续走 `Config::validate()` |
| 每流两行日志(D-06) | `src/logging.rs`(tracing,复用) | `src/pump.rs`(字节数与关闭原因返回) | 与 Phase 5 SEC-03 JSONL 通道分离 |
| 测试夹具(进程内) | `tests/` + `src/pump.rs` 内 `#[cfg(test)]` | — | spawn 型套件 CI 权威(本地 SIGKILL);M0 行为夹具进程内,本地+CI 双绿 |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| tokio | `=1.54.0`(锁定,见 Cargo.toml;1.54.0 在 crates.io 已被 yanked,但 Cargo.lock 已钉死、Phase 1 CI 已绿——**不要**在本阶段升级) | 异步运行时 + `copy_bidirectional` + `time::timeout` + `mpsc` | M0 泵的核心 `copy_bidirectional` 语义恰为 T1;`lookup_host` 即生产解析路径 |
| socket2 | `=0.6.5`(新增 main 依赖,registry 已审) | `SO_LINGER`(set_linger)+ SockRef 跨三 OS 制造真实 RST | D-08 锁定:std 不暴露 SO_LINGER;close-with-未读数据 只是 Linux/macOS 技巧。socket2 属 rust-lang/tokio-rs,零传递依赖(libc/windows-sys),tokio 1.54 自身 dev-dep 即 socket2 0.6.x——版本线兼容 |
| clap | `=4.6.7`(已有) | `--dial-timeout` 旗标(D-03) | Phase 1 已钉;新旗标用 `value_parser + default_value_t` |
| tracing / tracing-subscriber | `=0.1.44` / `=0.3.23`(已有) | D-06 每流两行 INFO | 已有 `logging::init()`;仅加两条 `tracing::info!` |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tokio-util | `=0.7.20`(dev 已有) | — | 本阶段**不新增用途**:hello 用 3 字节手写帧(M1 即换控制流);`CancellationToken` 不必引入(测试用 JoinHandle::abort;生产用 ctrl_c arm) |
| futures | `=0.3.34`(dev 已有) | — | 解析缝用 tokio 1.54 稳定的 async-fn-in-trait(RPITIT)+ 泛型参数,不引入 BoxFuture,**不动**依赖形态 |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| socket2 0.6.5 | (已锁定,无替代) | D-08 决策否决了 dev-only 与 close-with-unread-data;见 Package Legitimacy Audit |
| 手写 hello 帧 | tokio-util `LengthDelimitedCodec` | codec 是流式协议框架,u32 长度、Framed 包装——M0 每次连接只有 1 帧、随后全部裸字节(泵需要 `into_inner()` 拿回 socket),成本>收益;且 M1 整体换掉。手写 3 字节+read_exact 约 15 行 |
| RPITIT trait + 泛型 | `#[async_trait]` / boxed future | async-trait 是额外依赖;BoxFuture 要把 futures 提升为 main 依赖;两者都只为「测试注入」这个主功能不存在的需求。原生 async fn in trait 在 1.85 稳定、泛型参数单态化零成本 |
| 分类器:peer IP | 内容探测 / 时序探测 | 读客户端首字节破坏透明性(T1 死亡);时序探测悬挂静默客户端。peer IP 是 TCP 层唯一零副作用信号 |
| 夹具用 127.0.0.2 | `.invalid` 名 + 注入解析器 | 127.0.0.2 在 macOS 无法绑定(本机实测 EADDRNOTAVAIL);`.invalid` 是 RFC 2606 保留 TLD,三 OS 恒 NXDOMAIN,「远端世界里的地址」用 `127.0.0.1:<仅远端解析器知道的端口>` 表达 |

**Installation:**

```bash
cargo add socket2@=0.6.5
# Cargo.toml 中 tokio 行改为(在现有基础上追加 "time", "sync"):
# tokio = { version = "=1.54.0", features = ["rt-multi-thread", "net", "macros", "signal", "io-util", "time", "sync"] }
```

**Version verification:** 本会话实测(2026-10-23):`cargo search socket2 --registry crates-io` → `socket2 = "0.6.5"`(最新);dev 机 `~/.cargo/registry/cache/` 已有 `socket2-0.6.5.crate` 与解包源码,离线可解。tokio 1.54.0 已 yanked(docs.rs 显式提示)——锁文件继续可用,升级需单独决策(见 Open Questions)。

## Package Legitimacy Audit

> 已执行 Package Legitimacy Gate:`gsd-tools query package-legitimacy check --ecosystem crates socket2` + `cargo search` + docs.rs。

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| socket2 | crates.io | 2017-06-07 首版(9 年) | ~26.64M/周 | github.com/rust-lang/socket2 | OK | Approved — main 依赖 |
| tokio | crates.io | (已钉 =1.54.0) | — | github.com/tokio-rs/tokio | OK(锁定版) | 保持现有 pin;见 Open Questions |

- **seam verdict output(verbatim):** `{ "name": "socket2", "verdict": "OK", "signals": { "exists": true, "publishedAt": "2017-06-07T18:05:03.996775Z", "weeklyDownloads": 26638810, "repoUrl": "https://github.com/rust-lang/socket2", "deprecated": false, "postinstall": null, "ecosystem": "crates" }, "reasons": [] }`
- **classify-confidence seam:** `classify-confidence --provider crates --package socket2 --ecosystem crates (--verified)` → MEDIUM。
- **Packages removed due to [SLOP] verdict:** none
- **Packages flagged as suspicious [SUS]:** none
- 库(非包)合法性:`docs.rs/socket2/0.6.5` 显示 owners 含 `rust-lang-owner` 与 `github:tokio-rs:socket2` 团队;许可证 MIT OR Apache-2.0;依赖仅 `libc` + `windows-sys`(即 set_linger 在 Windows 的实现路径存在)。
- 环境注意:dev 机 `~/.cargo/config` 将 crates-io **替换**为 uSTC 稀疏镜像(见 Environment Availability),`cargo search` 需 `--registry crates-io` 直连官方源;CI runner 无此配置。

## Architecture Patterns

### System Architecture Diagram

```
 M0 直连模式 · 一连接=一流 (D-01)
 ┌────────────────────────── local host ──────────────────────────┐   ┌───────── remote host ─────────┐
 │ client(app) ──connect──► listener L1 (--listen)                │   │                              │
 │        │                 ┌──────────── accept loop ──────────┐ │   │   ┌────────────────────────┐ │
 │        │                 │ accept → classify(peer_addr)      │ │   │   │ redial loop (D-05)    │ │
 │        │                 │   loopback ⇒ CLIENT flow:         │ │◄──┼───┼──► dial --connect (≈2s  │ │
 │        │                 │     take ready conn (D-02 有界等待)│ │   │   │   固定间隔, 每流后立即  │ │
 │        │                 │     write HELLO {v1,len,target}    │ │   │   │   重拨保持就绪)        │ │
 │        │                 │   else       ⇒ READY: park(pool=1) │ │   │   └──────────┬─────────────┘ │
 │        │                 └──────────────┬─────────────────────┘ │   │              │  ready socket │
 │        │                                │ pump                   │   │              ▼ (拿到标的字符串)│
 │        │◄────  pump(client_sock ⇄ ready_sock) ───────────────────┼──►│  resolver seam resolve()   │
 │        ▼                                │ RST⇄FIN 原样传导        │   │  dial target (--dial-timeout│
 │   EOF/RST 由套接字语义承受,零帧模拟                                │   │           10s, 0=OS默认)   │
 │                                                                   │   │  pump(ready_sock ⇄ target) │
 │                                                                   │   └────────────────────────┘ │
 └───────────────────────────────────────────────────────────────────┘   └─────────────────────────────┘
  失败传导法则(T2/D-04):远端 dial 失败 ⇒ remote 端 set_linger(0)+close ready 半 ⇒
  local 泵读到 ConnectionReset ⇒ local 对 client 半 set_linger(0)+close ⇒ client 读到 ConnectionReset。
  优雅结束:任一侧 EOF ⇒ shutdown(WR) 对侧 ⇒ 反向流自然流尽 ⇒ client 读到 Ok(0)。
```

### Recommended Project Structure

```
src/
├── main.rs           # 不动(改 run() 传入 remote 的新旗标即可)
├── cli.rs            # RemoteArgs 增 --dial-timeout <secs>(default 10);help 示例更新
├── config.rs         # 不动(D-03 单映射执行路径 Phase 2 原样消费)
├── policy.rs         # 不动(SEC-01/SEC-02 继续守护)
├── logging.rs        # 不动(仅调用点新增两条 INFO)
├── pump.rs           # ★新增:单一 TCP 真相源
│                     #   - const HELLO_VERSION: u8 = 1; MAX_TARGET_LEN: usize = 512
│                     #   - pub fn write_hello(stream,&TargetAddr) / read_hello(stream)
│                     #   - pub fn configure_tcp(&TcpStream)  ← TRSP-04 唯一 NODELAY 助手
│                     #   - pub fn reset(stream) → set_linger(ZERO)+close ← D-04/D-08 唯一 RST 助手
│                     #   - pub async fn pump(client, right) -> PumpReport { bytes, CloseReason }
├── local.rs          # serve 循环:feeder + bounded-wait take + hello + spawn pump
└── remote.rs         # redial 循环:connect → hello-read → resolve seam → timeout dial → pump
tests/
├── cli_surface.rs    # spawn 型(扩展 --dial-timeout 解析/help 断言)CI 权威
├── pump_m0.rs        # ★新增 进程内:t1_halfclose / t2_fin_vs_rst / nodelay_helper / hello 帧
└── direct_m0.rs      # ★新增 进程内:双角色单进程 fixture(TRSP-01/03/05、D-02/D-04 路径)
```

### Pattern 1: 泵 = copy_bidirectional + 分类复位(TRSP-01/02/03、D-04、D-08)

**What:** 泵只接收两个「已 NODELAY 配置好的」`TcpStream`。核心 splice 委托给 `copy_bidirectional`(T1 由它天然保证);成功=双端 EOF(字节数登记,D-06 关闭原因=FIN);出错=立即分类复位两侧(客户端在任一一侧读到 `ConnectionReset` 的语义链被逐跳复刻)。**When to use:** 每一条流,两个角色相同调用——M1 换载体后此函数一字不改。**Example:** 见 Code Examples 例 1。doc 依据(逐字):*"If an EOF is observed on one stream, `shutdown()` will be invoked on the other, and reading from that stream will stop. Copying of data in the other direction will continue."*;错误路径:*"The future will immediately return any other read or write error... Some data read from either stream may be lost (not written to the other stream) in this case."* [VERIFIED: https://docs.rs/tokio/1.54.0/tokio/io/fn.copy_bidirectional.html]

### Pattern 2: 版本化 hello(最小但带版本;M1 即被 yamux 控制流替换)

**What:** 就绪连接被 take 后,local 先写一帧:`u8 HELLO_VERSION=1` + `u16 big-endian 长度` + `≤512 字节 UTF-8 目标串("db.internal:5432")`;remote `read_exact` 3 字节头 → 校版本(≠1 即记日志、linger0+close、重拨)→ 校长度(0<len≤512,防分配攻击)→ UTF-8 + `TargetAddr::parse_str` 双校验(host 非空、port 1..=65535、port≠0)→ 直接在同一 socket 上继续读取=泵左腿(客户端头字节零损耗)。**Why versioned:** 研究 ARCHITECTURE/STACK 双重强制("encode a protocol version in the hello");M1 换帧时旧版远端能自报「version 不匹配」而非静默垃圾流。**When to use:** local `serve` 内写、remote redial 循环内读;泵不感知。

### Pattern 3: 注入式异步解析缝(D-09;1.85 稳定 RPITIT,零新依赖)

**What:** 生产实现= `tokio::net::lookup_host((host, port))`(即 getaddrinfo 的 tokio 包装);夹具注入固定映射。trait 用原生 async fn(`Rust 1.85` RPITIT 稳定),**只经泛型参数单态化**(不 dyn,避免 BoxFuture 依赖与对象安全约束)。**When to use:** remote 的 dial 路径唯一入口;`src/local.rs` 不 import 任何解析类型(结构上杜绝 T5 违例)。**Example:** 例 3。

### Pattern 4: local 侧 —— feeder + 有界等待 serve 循环(D-01/D-02;T6 地基)

**What:** 一个 select! 循环先取 ready(池=1,`mpsc::channel(1)` 语义自然表达「只留最新/最先」),取到即往 accept 结果上组装流:`take_or_wait(ready_rx)` 有界等待 1000ms(D-02 常数;`tokio::time::timeout`)→ 命中:write_hello → spawn pump(每流独立任务,单流错误永远不外泄到循环);超时:对 client 半 `reset()`(linger0+close)+ 记行 → **循环继续,listener 不死**(T6 地基,Phase 4 重连零重构)。feeder(生产)与 serve 共用同一监听器:feeder accept → `classify(peer)`:loopback ⇒ 交给 serve;非 loopback ⇒ tried send 入 ready 池(满则关新、留旧、记一行)。分类器做成注入参数(封闭 trait 或 `impl Fn(SocketAddr)->AcceptKind`),夹具用「L2 专属监听器 + 全分类为 ready」的 feeder 绕开同机无别名问题(见 Pitfall 2)。**Why select 结构而非 accept().await:** D-02 的等待窗口与 ctrl_c 需要并臂;`TcpListener::accept` / `mpsc::recv` / `ctrl_c` 均为 cancel-safe 臂。

### Pattern 5: remote 侧 —— 固定间隔再拨循环(D-01/D-03/D-05)

**What:** 单任务循环:`dial_local()` — 成功:`configure_tcp` → `read_hello`(校验失败:linger0+close 继续循环,保持 2s 节奏)→ resolver seam `resolve` → `timeout(dial_timeout, TcpStream::connect(addr))`(0 = 不做 time 包裹)→ 成功:`configure_tcp` + D-06 open 行 → `pump(ready_sock, target_sock)` → D-06 close 行;失败(D-04):linger0+close 本地半 → 记一行(目标串+原因)→ `sleep(REDIAL_INTERVAL=2000ms)`。**When to use:** remote 进程终身;Ctrl-C 用 select! 并臂。无退避/无 jitter(锁定)。

### Anti-Patterns to Avoid

- **破坏透明性的 hello 探测:** 绝不在 accept 后读客户端首字节来判型——消费客户端数据、悬挂静默客户端,直接杀死 T1。
- **在泵前预先 set_linger(0):** linger 只允许在「决定复位」的瞬间设置;预设在活套接字上会把正常 close 也变成 RST。
- **把 copy_bidirectional 当成品:** 错误路径不分类即返,「部分数据可能丢失」;分类复位是 M0 泵的真正工作内容。
- **把 Pool 建模成无界队列 / 每 accept 直接队列堆积:** 池=1,超员关闭;D-02 的有界等待正是泄漏控制。
- **解析逻辑出现在 local 侧任何文件:** T5 是结构属性(编译器可见),不是注释承诺。
- **在 re-dial 循环里做指数退避/心跳:** 显式延后到 Phase 4(锁定)。

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| 双向拷贝 + 半关闭 | 手写双 select 循环 | `tokio::io::copy_bidirectional`(套分类复位壳) | EOF→对侧 shutdown(WR) 语义官方保证,8 KiB 双缓冲、Interrupted 重试;T1 死亡点正是手写循环 break 的猎物 |
| DNS 解析 | 自研解析器/缓存 | `ToSocketAddrs` / `tokio::net::lookup_host`(getaddrinfo 包装) | T5 要求每 dial 现解析、远端环境解析;官方文档明言 "This API is not intended to cover all DNS use cases" —— 夹具用注入缝替换而非自造 DNS |
| 强制 RST / SO_LINGER | std(不暴露)+「close 时有未读数据」平台技巧 | `socket2::SockRef::set_linger(Some(Duration::ZERO))` | Windows 上 close-with-unread-data 静默退化为 FIN,三 OS 统一性(D-07)即产品逻辑 |
| 拨号超时 | 自造 connect deadline | `tokio::time::timeout(Duration, TcpStream::connect(..))` | 官方 Timeout wrapper,"canceled + error" 语义即 D-03 的 `0=禁用` 分支 |
| 就绪池同步 | 手写 Mutex<Option> + Condvar | `tokio::sync::mpsc::channel(1)` | 容量天然=1,超员关闭语义 3 行;D-02 超时用 select!/timeout 并臂 |

**Key insight:** M0 的全部风险在「把官方基元当成品」——copy_bidirectional 不替你传 RST,Socket 默认不 NODELAY(accept 不继承),getaddrinfo 不该在本地跑。每样「don't hand-roll」都对应一条官方基元 + 一个薄壳职责。

## Common Pitfalls

### Pitfall 1: 错误路径不复位——FIN/RST 在泵处被吞(Core / TRSP-03)
**What goes wrong:** 直接 `copy_bidirectional(...).await?` —— remote 端的 D-04 复位只是把 ready 半闭了;local 侧泵读到 ConnectionReset 若只 drop socket,client 收到的是 FIN(正常掉线),「连接被重置」的 T2 区分消失,产品承诺(与 ECONNREFUSED 一致体感)落空。
**Why it happens:** 官方文档明言错误路径「immediately return… data may be lost」,不 shutdown 对侧;复位必须由泵自己到对侧执行。
**How to avoid:** 泵错误分支:`e.kind()∈{ConnectionReset,BrokenPipe,ConnectionAborted}` ⇒ 对两侧 `reset()`(linger0+close);其他 IO 错误同理复位(不复位即静默截断,T2 死亡点)。EOF 分支只由 copy_bidirectional 内部 shutdown(WR)。
**Warning signs:** 测试里 client 观察不到 ConnectionReset;日志全是 "graceful" 关闭原因。

### Pitfall 2: 夹具想绑 127.0.0.2 —— macOS EADDRNOTAVAIL(实测证实;TRSP-05 夹具)
**What goes wrong:** D-09 讨论稿假解析 `corp-db.internal → 127.0.0.2` 被用户锁定为「三 OS 稳绿」,实际 **macOS 默认 lo0 只分配 127.0.0.1**,绑定 127.0.0.2 → `OSError: [Errno 49] Can't assign requested address`(本会话 dev 机实测;`route get 127.0.0.2` 显示 127/8 路由存在但地址未分配)。Linux/Windows 可绑、macOS 不可 ⇒ 按原方案夹具 macOS 腿必红,撞 ROADMAP「fixture portability」watch item。
**Why it happens:** macOS 的 127/8 全段路由到 lo0,但地址需 `ifconfig lo0 alias` 逐个人工分配(需 sudo,GH runner 也不建议依赖)。
**How to avoid:** 夹具目标名改用 RFC 2606 保留 TLD(`corp-db.invalid:NNNN`),注入解析器映射到 `127.0.0.1:<仅远端解析器知晓的端口>`;本地世界对该名恒 NXDOMAIN——「本地错误拨号」会立刻失败(vs 原方案在 Linux/Windows 上错误拨号 127.0.0.2 反而可能成功),证明力更强且零系统编辑、三 OS 全绿。远端世界里「只有远端能到达」由「本地代码结构上不拨号 + 该名本地不可解析 + 命中端口只有 fixture 的 echo 任务在听」三重保证。
**Warning signs:** macOS CI 腿红 EADDRNOTAVAIL;测试里出现 ifconfig/sudo。

### Pitfall 3: tokio 特性缺口 —— `time`/`sync` 未启用,`--dial-timeout` 与池同步编译不过(必现)
**What goes wrong:** `tokio::time::timeout`(D-02/D-03)与 `tokio::sync::mpsc`(ready 池)都编译失败:当前 tokio 启用特性 = `"rt-multi-thread","net","macros","signal","io-util"` [VERIFIED: Cargo.toml:22 逐字],`time` 未启用;`sync` 只经 **dev-dependency tokio-util** 传递开启(主二进制不含 dev 依赖)。已核实 kos:tokio 1.54 `default = []`(源 Cargo.toml),`tokio::time` 模块标注 "Available on crate feature `time` only" [VERIFIED: docs.rs]。
**Why it happens:** Phase 1 不需要定时与通道,特性清单精确到当时需求。
**How to avoid:** Phase 2 Wave 0 第一步:tokio 特性追加 `"time", "sync"`。**不要**顺手开 `full`。
**Warning signs:** `cannot find function timeout in module tokio::time` / `unresolved import tokio::sync`。

### Pitfall 4: 单端口上 ready 拨入与客户端接受不可分——分类必须结构化(Topology)
**What goes wrong:** 客户端连接与 remote 的 ready 拨入都落在唯一监听器上;若用「读首字节」区分,静默客户端被悬挂、客户端首字节被吞(透明性死亡);若不分,ready 拨入被当客户端吃掉(hello 污染)或客户端被 park。
**Why it happens:** D-01 的设计天然让两类连接同端口到达;TCP 同层无额外身份信号;bore/rathole/frp 全部用独立控制端口规避了这个问题,pullpipe 的 CLI 面(单 `--listen`/单 `--connect`)锁死了单端口。
**How to avoid:** 生产分类=peer IP(`IpAddr::is_loopback()`⇒客户端流;非 loopback⇒ready),客户端按 SEC-01 语义总是本机 loopback 来源;分类器做成注入点。夹具:feeder 由 fixture 专属第二监听器 L2 驱动(remote 的 --connect 指向 L2;L2 上一切都分类为 ready)——生产代码 100% 被测、零平台依赖。明文记录两个部署边界:同机 remote(自转发)在 M0 不支持;`--allow-non-loopback` 绑定时远端主机直连 listen 的行为按「ready」分类(文档+日志明示)。
**Warning signs:** 「proxy works, but my client hangs until timeout」/ loopback 客户端被 park / 日志出现「unexpected hello」连发。

### Pitfall 5: tokio 1.54.0 已 yanked——本阶段不得升版,升级单独决策
**What goes wrong:** docs.rs 显示 1.54.0「This release has been yanked」;若规划者顺手「更新到最新」,锁文件变化 + 1.x 新行为风险混入 M0,CI 基线被扰动。
**Why it happens:** yank 是上游发布事故/策略;锁文件已含 1.54.0(`Cargo.lock` checksum `a0c168a4…`,mio 1.2.4),Phase 1 三 OS CI 全绿于该 pin。
**How to avoid:** 本阶段保持 `=1.54.0`;升级(candidates: 1.54.x 后继)作为 Open Question 提交用户,在 Phase 2 收口时决定。
**Warning signs:** `cargo update` 与 M0 提交混在同一 commit。

### Pitfall 6: Windows 侧 WSAECONNRESET(10054)归一化——按 CI 权威、守 D-07 窄门控
**What goes wrong:** D-07 的统一断言「RST 后 read=ConnectionReset」在 Windows 依赖 WSAECONNRESET→`ErrorKind::ConnectionReset` 的 std/mio 解码。本会话verified:std `winsock.rs` 中 `WSAECONNRESET: i32 = 10054`、`WSAECONNABORTED: i32 = 10053` 常量存在[VERIFIED: rust-lang/rust library/std/src/sys/pal/windows/c/windows_sys.rs:3426-3428],但 std 的错误解码表本会话未能定位原文,映射本身为训练知识[ASSUMED]。
**Why it happens:** tokio 读路径错误经 `io::Error::from_raw_os_error` 平台解码,实现细节随 std 演进;本机(macOS)dev 无法代跑 Windows。
**How to avoid:** 夹具只写统一形状(EOF vs ConnectionReset);CI 三 OS 为权威运行(既有契约);若 Windows 腿暴露例外,按 D-07 开**窄** `cfg(windows)` 门控并在测试内注释证据,绝不预写 cfg。本会话在 macOS 上的直接实跑因 Xcode license 限制未完成(见 Environment Availability),macOS 行为亦按同一 CI 权威纪律处理。
**Warning signs:** 预写 `#[cfg(windows)]` 分支;夹具断言退化为「不是 Ok 即可」。

### Pitfall 7: hello 帧是网络输入——长度上限与逐项校验在分配之前(安全)
**What goes wrong:** `u16` 长度可声明 65535;直接 `vec![0u8; len]` 即 64KiB 分配放大;坏 UTF-8/坏 HOST:PORT 直达 dial;版本不等静默放行会造成 M1 升级后的无声垃圾流。
**Why it happens:** M0 无鉴权(锁定模型),hello 是 LAN 仿冒者可控输入;「framing 3 字节」很容易写得比「校验」快。
**How to avoid:** remote 读头 3 字节后:版本≠1 → linger0+close+日志;`len==0 || len>512(MAX_TARGET_LEN)` → 同上;payload `TargetAddr::parse_str` 失败 → 同上。任何拒绝都不 dial、不喷大 buffer、不断再拨节奏。详见 Security Domain。

### Pitfall 8: 复位时机错误 —— linger 预设在活套接字上
**What goes wrong:** 为「省一次取 socket 的动作」在 accepted socket 上预先 set_linger(ZERO),之后一切 close 都变 RST——正常流结束也被对端报 ConnectionReset,T2 反向损坏。
**Why it happens:** SO_LINGER(0) 的语义绑定在 close 时刻而非设置时刻,预设就像给每把剪刀上油。
**How to avoid:** `reset(stream)` 助手 = `SockRef::from(stream).set_linger(Some(Duration::ZERO))` + `drop(stream)`,只存在于「本连接已判决复位」的错误路径;正常路径绝不触碰 SO_LINGER。socket2 doc 明言 close 语义与 linger 绑定[VERIFIED: set_linger doc comment]。
**Warning signs:** 客户端偶发 ConnectionReset;`set_linger` 出现在 accept/dial 的成功路径。

## Code Examples

Verified patterns from official sources(标注来源;骨架由本研究会话按锁定决策组合):

### Example 1: 泵(TRSP-01/02/03、D-04、D-06、D-08)

```rust
// src/pump.rs — 单一 TCP 真相源;copy_bidirectional 语义见 docs.rs/1.54.0 原文
use std::io;
use std::time::Duration;
use socket2::SockRef;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

/// TRSP-04: 每个 accept 与每个 dial 都必须调用;accept 的 socket 不继承监听器设置。
pub fn configure_tcp(s: &TcpStream) -> io::Result<()> { s.set_nodelay(true) }

/// D-08: 唯一允许触碰 SO_LINGER 的位置——已判决复位的连接。
pub fn reset(s: &TcpStream) {
    // socket2: Apple 平台走 SO_LINGER_SEC;Duration::ZERO ⇒ close 即 RST
    let _ = SockRef::from(s).set_linger(Some(Duration::ZERO));
    drop(s);
}

pub struct PumpReport { pub client_to_target: u64, pub target_to_client: u64, pub reason: CloseReason }
pub enum CloseReason { Graceful, ResetByPeer(io::ErrorKind), Io(io::Error) }

pub async fn pump(mut client: TcpStream, mut target: TcpStream) -> PumpReport {
    match tokio::io::copy_bidirectional(&mut client, &mut target).await {
        Ok((c2t, t2c)) => PumpReport { client_to_target: c2t, target_to_client: t2c,
                                        reason: CloseReason::Graceful }, // 双端 EOF:内部已完成两侧 shutdown(WR)
        Err(e) => {
            // T2:错误即中止——把 RST 传播到尚未感知的一侧(D-04 的语义链)
            reset(&client); reset(&target);
            PumpReport { client_to_target: 0, target_to_client: 0, reason: CloseReason::ResetByPeer(e.kind()) }
        }
    }
}
```

### Example 2: 版本化 hello 帧

```rust
// src/pump.rs
pub const HELLO_VERSION: u8 = 1;
pub const MAX_TARGET_LEN: usize = 512;   // Security Domain V5:分配上限先于任何 Vec 分配

pub async fn write_hello(s: &mut TcpStream, target: &str) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let bytes = target.as_bytes();
    debug_assert!(bytes.len() <= MAX_TARGET_LEN);
    let mut buf = [0u8; 3 + MAX_TARGET_LEN];
    buf[0] = HELLO_VERSION;
    buf[1..3].copy_from_slice(&(bytes.len() as u16).to_be_bytes()); // u16 大端
    buf[3..3 + bytes.len()].copy_from_slice(bytes);
    s.write_all(&buf[..3 + bytes.len()]).await
}

pub async fn read_hello(s: &mut TcpStream) -> io::Result<Option<String>> {
    let mut head = [0u8; 3];
    s.read_exact(&mut head).await?;
    if head[0] != HELLO_VERSION { return Ok(None); }               // 版本不匹配 → 拒绝
    let len = u16::from_be_bytes([head[1], head[2]]) as usize;
    if len == 0 || len > MAX_TARGET_LEN { return Ok(None); }       // 长度拒绝
    let mut payload = vec![0u8; len];                              // 上限已保证
    s.read_exact(&mut payload).await?;
    match std::str::from_utf8(&payload).ok()
        .and_then(|s| crate::cli::TargetAddr::parse_str(s).ok()) {
        Some(_) => Ok(Some(String::from_utf8_lossy(&payload).into_owned())),
        None    => Ok(None),                                        // 非法 HOST:PORT → 拒绝
    }
}
```

### Example 3: 注入式解析缝(D-09;async fn in trait / RPITIT,Rust 1.85 稳定)

```rust
// src/remote.rs — 生产实现 = getaddrinfo 的 tokio 包装(逐字匹配 docs.rs lookup_host 语义)
use std::net::SocketAddr;
pub trait TargetResolver {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>>;
}
pub struct GetAddrInfo;
impl TargetResolver for GetAddrInfo {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        Ok(tokio::net::lookup_host((host, port)).await?.collect())
    }
}
// 测试注入(k=闭包/固定映射)即实现同一 trait;调用点是泛型参数单态化,零 dyn、零 BoxFuture:
pub async fn serve_loop<R: TargetResolver>(/* … */, resolver: &R) { /* … */ }
```

### Example 4: local serve 循环(有界等待 D-02 + ctrl_c;T6 地基)

```rust
// src/local.rs — feeder 与之共享监听器:accept → classify
use tokio::time::{timeout, Duration};
pub const READY_WAIT: Duration = Duration::from_millis(1_000); // D-02 「≈1s」落地
use tokio::sync::mpsc;

pub enum AcceptKind { Ready, Client }

pub async fn feeder(listener: TcpListener, tx: mpsc::Sender<TcpStream>, classify: impl Fn(SocketAddr)->AcceptKind) {
    loop {
        let Ok((sock, peer)) = listener.accept().await else { continue }; // 单 accept 错误不致命
        match classify(peer.ip()) {
            AcceptKind::Ready => { if tx.try_send(sock).is_err() { reset(&sock); } } // 池=1;多余拨入关闭
            AcceptKind::Client => { /* 交给下面的 serve 处理 */ }
        }
    }
}

pub async fn serve(listener: TcpListener, target: String) {
    let (tx, mut rx) = mpsc::channel::<TcpStream>(1);
    let feed = tokio::spawn(feeder(listener, tx));
    loop {
        let (sock, peer) = match listener.accept().await { Ok(v) => v, Err(_) => continue };
        configure_tcp(&sock).ok();
        let ready = timeout(READY_WAIT, rx.recv()).await;        // cancel-safe 臂
        match ready {
            Ok(Some(mut r)) => {
                configure_tcp(&r).ok();
                if write_hello(&mut r, &target).await.is_err() { reset(&sock); continue; }
                tokio::spawn(async move { let _ = pump(sock, r).await; }); // 流错误不外泄
            }
            _ => { reset(&sock); tracing::info!("no ready remote within {READY_WAIT:?}; reset accept from {peer}"); }
        }
        // 循环持续 = listener 常驻(RELY-03/T6 的 Phase-2 地基);ctrl_c 用 select! 在 run() 外层并臂
    }
    let _ = feed;
}
```

### Example 5: remote 再拨循环(D-01/D-03/D-05)

```rust
// src/remote.rs
pub const REDIAL_INTERVAL: Duration = Duration::from_secs(2); // D-05 「≈2s」落地
pub async fn redial_loop<R: TargetResolver>(connect: TargetAddr, dial_timeout: Option<Duration>, resolver: &R) {
    loop {
        match dial_ready_and_serve(&connect, dial_timeout, resolver).await {
            Ok(_) => {}                               // 一个流完整结束 → 立即重拨保持就绪
            Err(e) => tracing::info!("dial {connect} failed: {e} (redial in {REDIAL_INTERVAL:?})"),
        }
        tokio::time::sleep(REDIAL_INTERVAL).await;
    }
}
async fn dial_ready_and_serve<R: TargetResolver>(local: &TargetAddr, dt: Option<Duration>, resolver: &R) -> anyhow::Result<()> {
    let mut r = TcpStream::connect((local.host.as_str(), local.port)).await?;   // ready dial
    configure_tcp(&r)?;
    let Some(target_str) = read_hello(&mut r).await? else { reset(&r); bail!("hello rejected"); };
    let addrs = resolver.resolve(&host_of(&target_str), port_of(&target_str)?).await?;
    let t = match dt {
        Some(d) => timeout(d, TcpStream::connect(addrs.as_slice())).await.map_err(|_| anyhow!("dial timeout"))??,
        None    => TcpStream::connect(addrs.as_slice()).await?,     // 0 = OS 默认(D-03)
    };
    configure_tcp(&t)?;
    let report = pump(r, t).await;
    tracing::info!("flow {target_str} closed: {report:?}");        // D-06 关闭行
    Ok(())
}
```

### Example 6: T2 强制 RST 夹具(socket2;统一断言形状,docs.rs 语义)

```rust
// tests/pump_m0.rs — 进程内
// 优雅关(对端 close ⇒ 我方 read = Ok(0));强制 RST(对端 SO_LINGER(0)+close ⇒ 我方 read = Err(ConnectionReset))
fn abrupt_close(conn: std::net::TcpStream) {                  // socket2 语义:Apple=SO_LINGER_SEC
    SockRef::from(&conn).set_linger(Some(Duration::ZERO)).unwrap();
    drop(conn);
}
// tokio::test:两者各建一对 127.0.0.1 socket;
// echo 半读到我方 FIN 后再 abrupt_close —— 保证 RST 到达时无未读数据(跨 OS 确定性)。
// 断言只写统一形状:graceful → Ok(0);rst → Err(kind==ConnectionReset)。不做 cfg 分支(D-07)。
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| 手写双向循环 break(tutorial 教法) | `copy_bidirectional` 官方 EOF→对侧 shutdown(WR) 语义 | tokio 1.x 固化为文档契约 [VERIFIED: docs.rs 1.54.0] | T1 从「容易写错」变「基元保证」;泵只需补错误分类 |
| 平台各自制造 RST(close-with-未读数据 / WSASendDisconnect 等) | `socket2::set_linger(Some(Duration::ZERO))`+close,三 OS 统一 API | socket2 0.6 线(Apple 走 SO_LINGER_SEC,doc 明示) | D-08 的「三 OS 一致重置」成为一行调用 |
| 控制通道与数据通路分开(bore 7835/frp control conn) | 单监听端口 + peer-IP 分类(pullpipe 的 CLI 约束下) | 本项目 D-01 | 换取 CLI 极简;引入「分类器注入点」补偿同机测试性 |
| 夹具依赖 hosts 文件编辑 | 注入解析缝(.invalid 名 → 注入地址) | 本项目 D-09 + 本次研究修正 | 等价的「双主机世界」证明,零特权/零系统编辑,三 OS 稳绿 |
| 连接超时交给 OS(黑洞=分钟级挂起) | `--dial-timeout` 默认 10s,`tokio::time::timeout` 实现 | 本项目 D-03 | 失败可注入、UX 与 ECONNREFUSED 对齐 |

**Deprecated/outdated:**
- `Socket::connect_timeout`(socket2 自带):非阻塞化 socket、poll2/select 轮询,文档自陈「non-blocking state is overridden… indeterminate on failure」——在 tokio 运行时上用手写非阻塞 connect 得不偿失;tokio 的 `TcpStream::connect` + `time::timeout` 是运行时原生的组合。
- `close-with-unread-data` RST 技巧:Linux/macOS-only,D-08 已否决。
- mpsc 放任 unbounded:本项目池=1(bounded),杜绝 T4 类内存问题的 M0 雏形。

## Assumptions Log

> 所有 [ASSUMED] 声明汇总;planner/discuss 据此向用户确认。

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Windows 上 std/mio 将 WSAECONNRESET(10054)解码为 `ErrorKind::ConnectionReset`(常量 10054/10053 已 [VERIFIED],解码表的映射关系为训练知识) | Pitfall 6 / T2 夹具 | Windows CI 腿的 T2 断言需要 D-07 的窄 `cfg` 门控;其余两 OS 不受影响 |
| A2 | macOS 的 RST 观察行为与 Linux 一致(本会话未能实跑验证:Xcode license 阻断了 dev 机新链接) | Pitfall 6 / T2 夹具 | 同 A1 —— macOS CI 腿按需开窄门控;机制层(set_linger→RST)有 docs.rs/Apple SO_LINGER_SEC 背书 |
| A3 | Linux/Windows 可绑定 127/8 内任意地址(训练知识 + RFC 5735/6890 127/8 loopback 归类;macOS 已实测绑定 127.0.0.1 与 ::1 正常、127.0.0.2 报 errno 49) | Pitfall 2 | 无——夹具设计已不再依赖 127.0.0.2,任何 OS 的 /8 分配细节都与夹具无关 |
| A4 | 客户端进程来源恒为 loopback(生产分类规则的前提) | Pattern 4 / Pitfall 4 | 若用户通过局域网 IP 直连 `--allow-non-loopback` 的监听器(非 loopback 源),连接会被分类为 ready 并 park——已在文档级 Open Question 提示,代码路径有日志可诊断 |
| A5 | `TcpStream::connect` 对多个解析地址的尝试行为(顺序尝试)细节 | Standard Stack | 无——M0 单 addr 常用情形 + 总 timeout 包裹下行为可接受;不据此作任何夹具断言 |

**If this table is empty:** All claims in this research were verified or cited — no user confirmation needed.

## Open Questions (RESOLVED)

1. **RESOLVED — tokio 1.54.0 已被 yanked;是否在 Phase 2 内升级?** (02-01-PLAN Phase Notes OQ1)
   - What we know: 锁文件钉死 1.54.0,Phase 1 三 OS CI 全绿;yank 不破坏已有锁文件解析。
   - What's unclear: yank 原因与后继 patch 版本的价值。
   - Recommendation: Phase 2 全程保持 `=1.54.0`;收口时由用户决定是否做一次独立 `cargo update -p tokio --precise <next>`(单独 commit + 全套件重跑)。
   - **Disposition (02-01-PLAN Phase Notes):** pin stays `=1.54.0` for the whole phase; Cargo.lock is committed and carries the working checksum. The upgrade (if any) is a separate user decision at phase close, in its own commit — never mixed into an M0 commit (Pitfall 5).
2. **RESOLVED — `--dial-timeout` 是否对称出现在 local 角色?** (02-01-PLAN Phase Notes OQ2)
   - What we know: CONTEXT 明确「may surface as an option, default no」。
   - What's unclear: 无技术阻碍;仅是 CLI 面的对称性问题。
   - Recommendation: 不实现(默认 no),在 PLAN 的风险段单行注明可后补。
   - **Disposition (02-01-PLAN Phase Notes):** NOT implemented — the flag is remote-only per D-03 and the recorded default-no; 02-02's action states this explicitly.
3. **RESOLVED — 生产分类边界的用户确认(A4)** (02-01-PLAN Phase Notes OQ3)
   - What we know: 同机 remote(自转发)与「局域网 IP 直连客户端」两个部署形态在 M0 的 peer-IP 分类下不支持。
   - What's unclear: 是否需要在 README/`--help` 明示(建议:是,一句话)。
   - Recommendation: Wave 1 在 README 增加「连接经 127.0.0.1;remote 必须来自另一台机器」;不改代码。
   - **Disposition (02-01-PLAN Phase Notes):** covered by 02-03's README task — one sentence naming the two M0 boundaries (same-host remote unsupported; non-loopback client classified ready + logged).

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| cargo / rustc | 构建 | ✓ | cargo 1.95.0 / rustc 1.95.0;rustup 同时装 `1.85-aarch64-apple-darwin`(active,符合 rust-toolchain.toml) | CI runner 自带 |
| crates.io 访问(dev 机) | 下载 socket2 | ✓(经镜像) | `~/.cargo/config`:`[source.crates-io] replace-with = 'ustc'`(sparse uSTC 镜像);官方源可用 `--registry crates-io` 直连 | 无 |
| socket2 0.6.5 离线解析 | 新依赖 | ✓ | `~/.cargo/registry/cache/…/socket2-0.6.5.crate` + 已解包 src 均在 | 首次解析需一次联网(CI 有网) |
| repo 离线类型检查 | 开发循环 | ✓ | `cargo check --offline` 实测 exit 0(缓存命中) | `cargo check`(联网) |
| dev 机完整链接/运行测试 | 本地跑 cargo test | ✗ | 实测复现:`cc` 拒绝链接 build-script 二进制("You have not agreed to the Xcode license agreements";换 CLT clang/SDKROOT/zig cc 均不通过;zig 仅差 libiconv)— 需用户 `sudo xcodebuild -license` 后恢复 | 3-OS GitHub Actions CI(权威运行,既有契约);本地只做 cargo check |
| CI(3-OS Actions) | 全量构建+测试权威 | ✓ | Phase 1 D-06 已落地(2026-10-23 四腿全绿) | — |
| ctx7 CLI / Context7 MCP | 文档检索 | ✗ | 均已缺失 | 已降级为 docs.rs WebFetch(权威同源),research-store 已按 context7 provider 记档 |
| graphify | 知识图谱 | ✗ | `graphify disabled`(config 未启用) | 跳过节 1.3,直读文件 |
| gsd-tools seam | research-plan / legitimacy / classify | ✓ | `/Users/yue.weny/.claude/gsd-core/bin/gsd-tools.cjs`(`runtime-identity` verb 不存在但业务 verbs 正常) | — |

**Missing dependencies with no fallback:**
- dev 机新链接(本地 `cargo test` 的运行面)——阻碍点仅在本机、且 Phase 1 已确立「CI 权威」运行路径;用户执行一次 `sudo xcodebuild -license` 即恢复。执行器勿为此绕道(如 sudo 安装/切换工具链)。

**Missing dependencies with fallback:**
- Context7/ctx7 → docs.rs 原文(docs.rs 即 Context7 摄取源之一)。
- graphify → 仓库文件直读(本阶段全部证据来自仓内 + crates.io + docs.rs)。

## Validation Architecture

> `workflow.nyquist_validation` 未显式 false ⇒ 必须提供(provided)。

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust 内置 test + `#[tokio::test]`(tokio 1.54,`rt-multi-thread` 已启用)+ assert_cmd/predicates(spawn 型,已有) |
| Config file | 无新增(tokio 无 test-util 需求;定时夹具用真实短常量,不开 pause-time) |
| Quick run command | `cargo test --lib --test pump_m0 --test direct_m0` |
| Full suite command | `cargo test --all-targets` |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| TRSP-01 | local+remote 双任务同进程,127.0.0.1 真实双 socket,echo 字节双向不可变 | in-process integration | `cargo test --test direct_m0 echo_pipe -- --nocapture` | ❌ Wave 0 |
| TRSP-02 (T1) | 客户端 shutdown(WR) 后仍读尽服务端剩余字节;一侧 EOF 不杀反向 | in-process unit | `cargo test --test pump_m0 t1_halfclose` | ❌ Wave 0 |
| TRSP-03 (T2) | 优雅 close→`Ok(0)`;socket2 强制 RST→`ErrorKind::ConnectionReset`(统一形状,无 cfg;CI 权威) | in-process unit | `cargo test --test pump_m0 t2_fin_vs_rst` | ❌ Wave 0 |
| TRSP-03 (T2) | 远端 dial 失败(refused/超时)→ 客户端读到 ConnectionReset 且 listener 继续服务下一流 | in-process integration | `cargo test --test direct_m0 dial_fail_resets_client_keeps_listener` | ❌ Wave 0 |
| TRSP-04 (T3) | grep-checkable:`configure_tcp` 是 set_nodelay 唯一调用点;accept 与 dial 后各调用一次(夹具用 socket2 `nodelay()` 断言两 hop 实际生效) | structural grep + in-process assert | `cargo test --test pump_m0 nodelay_helper && grep -rn "set_nodelay" src/` | ❌ Wave 0 |
| TRSP-05 (T5) | `.invalid` 目标串逐字到达 remote;注入解析器解析到 `127.0.0.1:<echo>`;字节流动;本地世界对该名 NXDOMAIN(本地拨号必失败)= 远端唯一解析证明 | in-process integration | `cargo test --test direct_m0 remote_only_resolution` | ❌ Wave 0 |
| — (D-02) | 无 ready 时客户端 accept 在 READY_WAIT 后被 RST,listener 存活 | in-process integration | `cargo test --test direct_m0 bounded_wait_reset` | ❌ Wave 0 |
| — (D-03) | `--dial-timeout 1` 对黑洞目标在 ~1s 失败;0=无包裹 | in-process + CLI surface | `cargo test --test direct_m0 dial_timeout_applies` + `cargo test cli_surface::*_dial_timeout` | ❌ Wave 0 |
| — (D-01/D-05) | 流结束后 remote 自动重拨,下一流可直接服务 | in-process integration | `cargo test --test direct_m0 redial_keeps_ready` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo check --offline`(本机最短回路)+ 任务相关 `cargo test --lib` 若可链接
- **Per wave merge:** `cargo test --all-targets`(以 CI 为准;本机受 Xcode license 限制时以 CI 报告为 wave gate)
- **Phase gate:** CI 三 OS 全绿数据库 + `cargo test --all-targets` 全绿后 `/gsd:verify-work`

### Wave 0 Gaps
- [ ] `tests/pump_m0.rs` — T1/T2/nodelay/hello 帧单元夹具(进程内)
- [ ] `tests/direct_m0.rs` — 双角色单进程集成夹具 + 注入 resolver/classifier/feeder(L2)harness helpers
- [ ] `Cargo.toml` — socket2 0.6.5 main 依赖 + tokio 特性补 `time`,`sync`(Pitfall 3 前置项,必须在任何 pump 编译之前)
- [ ] `tests/cli_surface.rs` 扩展 —— `--dial-timeout` 的 help/解析断言(保持 spawn 风格,随既有 CI-authority 契约)
- [ ] 无新测试框架安装需求(全部基元已有)

## Security Domain

> `workflow.security_enforcement` = true,`security_asvs_level` = 1 ⇒ 必须提供(provided)。

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | No | M0 无鉴权(锁定模型):访问控制=绑定范围(SEC-01)。中继配对/密钥属 Phase 4 |
| V3 Session Management | No | 无会话概念;每条流一次 TCP;cookie/token 不适用 |
| V4 Access Control | Yes (binding-scope 形态) | `127.0.0.1` 硬默认 + `--allow-non-loopback` 显式选项与警告(Phase 1 SEC-01,已有测试覆盖);直连模式下非 loopback 绑定=有意开放(PITFALLS#12) |
| V5 Input Validation | Yes | hello 帧校验链:版本 byte `==1`、长度 `1..=512`(先于任何分配)、UTF-8、`TargetAddr::parse_str`(host 非空、port 1..=65535、port≠0)——全部失败即拒绝(linger0+close),不 dial。**防御对象是伪造 ready 连接的局域网攻击者**,不是本机用户 |
| V6 Cryptography | No | M0 直连=明文(锁定;加密属 Phase 4 CRYP-04,直连亦走加密 envelope) |

### Known Threat Patterns for {M0 direct-mode TCP forwarder (Rust/tokio)}

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| 局域网攻击者伪造 ready 拨入/篡改 hello 目标串(可租借本地 accept 把客户端字节转发到任意 host:port) | Spoofing / Tampering | 绑定范围即访问控制:listen 默认 127.0.0.1;`--allow-non-loopback` 时文档明示 LAN 可信边界;hello 校验链(V5);远期根治=Phase 4 加密+配对(锁定路线) |
| 超长/畸形 hello(长度声明 65535、坏 UTF-8) | DoS / Tampering | `MAX_TARGET_LEN=512` 分配上限先行;拒绝后连接立即闭,不进入 dial |
| ready 池灌水(反复拨入占池) | DoS | 池容量=1、`try_send` 失败即关闭新连接;每流后 remote 正常重拨不受影响 |
| 流任务泄漏/accept 错误风暴 | DoS | 每流独立 spawn;accept 错误 continue;池有界;D-02 有界等待封顶挂起窗口 |
| 目标串日志泄露(内网主机名/含凭据 URL 形态目标) | Information Disclosure | D-06 两行日志只打目标串与字节数——M0 目标串即配置内容,与 Phase 5 SEC-03 审计通道分离;防线:远期内网名不经 relay 泄露(relay 只看密文,Phase 4) |
| 端口 0/特权端口经由 hello 注入触达 remote dial | Tampering | `TargetAddr::parse_str` 端口域 1..=65535 校验拒绝 0;remote 自身不绑端口,无特权放大面 |
| 放大/回路(hello 指向 remote 自身或第三方) | Info Disclosure (SSRF 型) | 单流一次 dial、池=1、失败即复位——无批量放大面;M0 的目标由 local 配置(可信本机用户)决定,hello 仿冒才可改写目标,归入第一行威胁 |

### Residual risk (documented, by locked design)
M0 是明文无鉴权模型(蓝图 §6 顺序锁定):把服务暴露到不可信 LAN 的正确姿态是等到 Phase 4 的加密 transport envelope(CRYP-04 覆盖直连模式)。本阶段不引入任何「半截鉴权」(如 hello 加共享密钥),以免制造虚假安全感并污染 M1/M2 的协议形态。

## Sources

### Primary (HIGH confidence)
- [docs.rs tokio 1.54.0 — `copy_bidirectional`](https://docs.rs/tokio/1.54.0/tokio/io/fn.copy_bidirectional.html) — EOF→对侧 shutdown()、反向继续、错误路径 data may be lost(逐字引用入文)[fetched 2026-10-23]
- [tokio 1.54.0 源码 — `async_write_ext.rs`](https://raw.githubusercontent.com/tokio-rs/tokio/tokio-1.54.0/tokio/src/io/util/async_write_ext.rs) — `shutdown()` doc: "…the `TcpStream` implementation will issue a `shutdown(Write)` sys call"(逐字)[fetched]
- [docs.rs tokio 1.54.0 — `lookup_host`](https://docs.rs/tokio/1.54.0/tokio/net/fn.lookup_host.html) — `pub async fn lookup_host<T: ToSocketAddrs>(host: T)`,"Performs a DNS resolution"(逐字);getaddrinfo 生产路径[cargo 无;fetch]
- [docs.rs tokio 1.54.0 — `tokio::time`](https://docs.rs/tokio/1.54.0/tokio/time/index.html) — "Available on crate feature `time` only";timeout/sleep/interval 语义[fetched]
- [socket2 0.6.5 源码 `socket.rs`](https://raw.githubusercontent.com/rust-lang/socket2/v0.6.5/src/socket.rs) — `set_linger(Option<Duration>)` doc 逐字(非 None 时 close 不返回直至队列发完或超时;Apple 平台用 SO_LINGER_SEC)[fetched]
- [docs.rs socket2 0.6.5 — SockRef](https://docs.rs/socket2/0.6.5/socket2/struct.SockRef.html) — SockRef::from(&TcpStream) + set_linger/set_tcp_nodelay 全部平台方法面;owners: rust-lang-owner + github:tokio-rs:socket2;MIT OR Apache-2.0[fetched]
- [crates.io / uSTC mirror — `cargo search socket2`](registry) — `socket2 = "0.6.5"` 当前最新,两源一致[run 2026-10-23]
- [gsd-tools `query package-legitimacy check --ecosystem crates socket2`](seam) — verdict OK(verbatim 输出入文)[run]
- [rust-lang/rust `library/std/src/sys/pal/windows/c/windows_sys.rs`](https://raw.githubusercontent.com/rust-lang/rust/main/library/std/src/sys/pal/windows/c/windows_sys.rs) — `WSAECONNRESET: i32 = 10054;`/`WSAECONNABORTED: i32 = 10053;`(L3426-3428)[fetched]
- 仓内源码(本会话 Read + 逐字引用):`Cargo.toml:22`(tokio 特性清单)、`src/cli.rs:8-48`(TargetAddr host-String/T5-ready 与 parse 规则)、`src/local.rs:20-36`(Phase-2 seam 注释)、`src/remote.rs:8-24`(同)、`src/policy.rs:16-21`(特权端口/loopback 文案)、`src/policy.rs:82-91`(127.0.0.2 loopback 判定测试)、`src/config.rs:65-89`(映射 resolve)、`Cargo.lock`(tokio 1.54.0 checksum `a0c168a4…`/mio 1.2.4)、`rust-toolchain.toml`(channel 1.85)

### Secondary (MEDIUM confidence)
- `.planning/research/ARCHITECTURE.md` / `PITFALLS.md` / `STACK.md`(2026-10-20,init 资助研究)— pump.rs 单一真相、T1/T3 死亡点、版本化 hello 强制、socket2 预审
- `.planning/phases/02-direct-mode-m0/02-CONTEXT.md` + `02-DISCUSSION-LOG.md` — 锁定决策与备选记录
- `../port-forwarder-design.md`(蓝图,仓库外)§2 拓扑、§4 T1-T6、§6 M0 — 规范来源
- [mio v1.2.0 windows tcp.rs](https://raw.githubusercontent.com/tokio-rs/mio/v1.2.0/src/sys/windows/tcp.rs) — windows connect 错误经 `io::Error::last_os_error()` 归一[fetched]
- [RFC 5735 / RFC 6890 127.0.0.0/8](https://www.rfc-editor.org/rfc/rfc5735) — loopback 归类(127/8 为 Special-Purpose 且三 OS 路由到 lo;macOS 绑定差异已实测)

### Tertiary (LOW confidence)
- Windows SO_LINGER 零超时→closesocket 复位+对端 WSAECONNRESET 的 MS 文档细节(训练知识,未逐页核实;常量已按 Primary 核实)→ Assumptions Log A1
- GitHub Actions macOS runner 的 sudo/别名行为(未核实,夹具设计已避开)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — 版本全部经 registry/legitimacy seam + 仓内锁定复核;唯一 uncertainty 是 tokio 1.54.0 的 yank(已列为 Open Question)
- Architecture: HIGH — 泵语义、hello、解析缝、两循环均有官方文档逐字支撑;ready 用 classification 是 CLI 约束下的推导结论(边界已明示)
- Pitfalls: HIGH — Pitfall 2/3/5 为本会话实测/仓内证据;A1/A2 为诚实标注的 ASSUMED(CI 权威纪律吸收剩余风险)

**Research date:** 2026-10-23
**Valid until:** 2026-11-23(tokio/socket2 为慢速变动生态;若 tokio 1.54.y 后继发布或 socket2 0.7 出现需复核)
