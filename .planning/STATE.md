---
gsd_state_version: "1.0"
milestone: v0.1.0
status: Awaiting next milestone
stopped_at: Phase 05 complete — all phases complete
last_updated: "2026-12-03T17:08:09.261Z"
last_activity: 2026-12-04
last_activity_desc: Milestone v0.1.0 completed and archived
state_head: a53099d242a6c170b535b7417181f62630ee2d0d
progress:
  total_phases: 5
  completed_phases: 5
  total_plans: 20
  completed_plans: 20
milestone_name: milestone
current_phase: 05
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-02)

**Core value:** T1–T6 透明性清单是"能转发起就行"与本工具之差的全部所在——TCP 语义完整保真(half-close 逐向传播、FIN/RST 区分、TCP_NODELAY、流级流控、远端解析、断线重连)

**Current focus:** Phase 5 — Polish (M3)

## Current Position

Phase: Milestone v0.1.0 complete
Plan: —
Status: Awaiting next milestone
Last activity: 2026-12-04 — Milestone v0.1.0 completed and archived

## Performance Metrics

**Velocity:**

- Total plans completed: 20
- Average duration: - min
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01 | 4 | - | - |
| 02 | 3 | - | - |
| 03 | 3 | - | - |
| 04 | 5 | - | - |
| 05 | 5 | - | - |

**Recent Trend:**

- Last 5 plans: -
- Trend: -

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 01 P01-01 | 20 | 4 tasks | 13 files |
| Phase 01 P01-02 | 10 min | 3 tasks | 4 files |
| Phase 01 P01-03 | 15 min | 2 tasks | 4 files |
| Phase 01 P01-04 | 15 min | 3 tasks | 3 files |
| Phase 02 P02-01 | 12 min | 2 tasks | 9 files |
| Phase 02 P02-02 | 3 | 3 tasks | 3 files |
| Phase 02 P02-03 | 11 min | 2 tasks | 2 files |
| Phase 03 P03-01 | 2880 | 3 tasks | 9 files |
| Phase 03 P03-02 | 1020 | 3 tasks | 2 files |
| Phase 03 P03-03 | 739 | 3 tasks | 1 files |
| Phase 04 P01 | 64 min | 3 tasks | 10 files |
| Phase 04 P02 | 20 min | 3 tasks | 3 files |
| Phase 04 P03 | 45 min | 2 tasks | 11 files |
| Phase 04 P04 | 60 min | 3 tasks | 13 files |
| Phase 04 P05 | 52 min | 3 tasks | 5 files |
| Phase 5 P05 | 25min | 3 tasks | 5 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [Phase 1]: 完成收口(2026-10-23)— verification passed 13/13;唯一人类项(3-OS Actions 全绿)由用户确认闭环;verifier 重新指纹 31 个 covered 文件(含 CI 修复 delta)。
- [Phase 1]: 验证刷新(2026-11-30,stale-resume)— Phase 2 改动污染 covered 文件 → verifier 重跑:13/13 passed,overrides 0(dev-host SIGKILL override 退休、测试可本地跑),指纹升级 v4:sha256:d8d3ffe1…,covered 33 文件(+src/pump.rs);`--dial-timeout -1` 连字符解析问题 defer Phase 2,`pump_m0::t2_fin_vs_rst` 本地红 defer Phase 2 验证;VALIDATION.md 前言行 transposed validated(审计权威)。
- [Phase 1]: 复审(2026-11-30)新增 5 项发现:WR-04 就绪池 15s hello 弃置后自毒(连续 2s 重拨全复位+首客户端复位)、WR-05 重拨 DNS 无界破坏 D-05 节奏;IN-06 数字简写主机仍解析回环、IN-07 日志双重上报混淆源点、IN-08 pump 0→0 字节日志丢弃计数——全部 advisory,Phase 2 收口时处置。
- [Phase 1]: D4 pinned to yamux 0.14.1(spike: half-close→FIN、reset→RST 可区分,显式 Configuration);Noise 常量 Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s(首连)+ Noise_KK_25519_ChaChaPoly_BLAKE2s(重连);u16-BE 帧长上限 65535;spike 依赖保持 dev-only(D-08)。
- [Phase 1]: spawn 型套件本地红系宿主机安全监管 SIGKILL(rc 9)——用户批准 local-red/CI-green(option 2),3-OS Actions CI(01-03)为权威运行,套件从未弱化/改名/跳过;2026-10-23 四腿全绿证实。
- [Phase 1]: 01-03 工具链修复(用户授权):brew cargo-zigbuild 漂移 → crates.io cargo-zigbuild@0.23.4 --locked;brew zig 0.17.0 经 brew install llvm@22 修复;配对验证 zig 0.17.0 + cargo-zigbuild 0.23.4。
- [Roadmap]: 5-phase 骨架经研究验证不变(脚手 → M0 → M1 → M2 → M3),单里程碑 v0.1.0;依赖链 pump/roles → mux → relay;22 条 v1 需求 1:1 映射。
- [Phase 02]: D-01..D-09 direct-mode topology implemented verbatim: one connection = one flow (ready pool mpsc channel(1)); READY_WAIT 1000ms bounded wait + reset (D-02); remote dial failure resets the ready half so the local pump resets the client (D-04); REDIAL_INTERVAL 2000ms fixed rhythm (D-05); two INFO lines per flow (D-06); one portable FIN-vs-RST assertion shape (D-07); socket2 =0.6.5 main dep (D-08); TargetResolver RPITIT seam (D-09).
- [Phase 02]: pump.rs is the single home of TCP truth (TRSP-01/02/03/04, D-04/D-08); grep-enforced set_nodelay single call site; hello chain validates version/length/UTF-8/parse_str before allocating or dialing.
- [Phase 02]: SINGLE-ACCEPT ROUTING closed (BLOCKER-1): production classify(loopback)=Client, else=Ready; Client rides the handoff channel into serve; fixture L2 always-Ready feeder; production Client branch fixture-covered.
- [Phase 02]: CloseReason::Io narrowed to std::io::ErrorKind (plan-mandated citation-level deviation from RESEARCH Example 1) so CloseReason derives Debug + Clone + Copy.
- [Phase 02]: Cargo.lock one-line mechanical addition (socket2 on root dep list; version already locked via tokio) committed with Task 1: manifest/lock consistency, zero version churn, tokio =1.54.0 untouched.
- [Phase 02]: checkpoint:decision resolved by user: dial-timeout-as-locked — D-03 published exactly as recorded in 02-CONTEXT.md: remote role only, value_name SECS, default 10 s, 0 = no explicit timeout (OS default); no symmetric local flag (RESEARCH OQ2 default-no); door confirmed once, never re-opened.
- [Phase 02]: 02-02 run() owns the only flag->Duration mapping: let dial_timeout = timeout_from_flag(args.dial_timeout) bound before the select! and passed into redial_loop; 0 reaches dial_ready_and_serve plain-connect arm (no timeout wrap), n wraps tokio::time::timeout(n) per Example 5.
- [Phase 02]: D-11 byte-identity held: REMOTE_EXAMPLE const is byte-identical to BOTH shipped after_help remote example lines (pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10), locked by the EXAMPLE-LOCKSTEP-OK grep gate on cli.rs + cli_surface.rs.
- [Phase 02]: 02-03: dial_fail's refused-port -> echo swap rides a shared Arc<Mutex<HashMap>> inside the 02-01 FixedResolver (new_shared); recording asked-vector and new() call sites stay byte-identical.
- [Phase 02]: 02-03: post-failure/post-flow readiness polled via the L2 accept counter (wait_for_ready_count, 10 s deadline panics naming the fixture) — the capacity-1 ready pool exposes no state outside serve, and a connect before a satisfied poll would be reset even on a correct implementation.
- [Phase 02]: 02-03: README Direct mode (M0) section is heading + one paragraph carrying exactly the two locked classification-boundary sentences verbatim (plan's fenced-console style read as document-style match).
- [Phase 02]: 02-03: five runtime proofs (dial_fail/bounded_wait/redial/remote_only/dial_timeout) are unrun-verify on the dev host (Xcode-license link block, WINDOWS entries 6-7); attempted, never claimed passed, never weakened — 3-OS CI authoritative per the locked local-red/CI-green contract.
- [Phase 02]: 验证刷新(2026-11-30,stale-resume)— verifier 重跑 post-修复树:14/15 verified,behavior_unverified 1(t2_fin_vs_rst macOS 平台差异,按用户决定留给 3-OS CI,夹具未动、无 cfg 分支),overrides 0;dev-host 链接阻塞消失(8/9 原 PRESENT_BEHAVIOR_UNVERIFIED 升 VERIFIED);CR-01 确认为树内已修(5dfad7b 于 UAT 笔记 5 分钟后落地,parse_str 空主机拒绝 + 锁定测试绿);指纹 v4:sha256:85d1c691…(17 covered)。
- [Phase 02]: D-03 腿 (b) 修复(2026-11-30,用户批准):RemoteArgs.dial_timeout 加 allow_hyphen_values(true)(969eccb)— `--dial-timeout -1` 现 exit 2 并点名 flag,履行 D-03 锁定契约;cli_surface 5/5 绿。
- [Phase 02]: 门禁重跑(2026-11-30):security 10/10 closed(threats_open 0,T-2-01 文本已对齐真实链);nyquist partial(2 escalate → D-03 已修,t2 留 CI);ui N/A;code-review 5 项新 advisory 发现(WR-06 就绪池 15s 陈旧连接自毒、WR-07 resolver 无界 await、IN-03 失败双重上报、IN-04 pump 0→0 日志、IN-05 数字简写主机)open 待处置(disposition 5 open / 13)。
- [Phase 03]: D-06 confirmed at execution checkpoint: pure TCP backpressure (yamux always-on credit windows, zero explicit queues)
- [Phase 03]: Session registry is event-driven: the local acceptor keeps the ONE durable handle published on the capacity-1 channel (parked send) and wakes on the drive task's death watch — a session death costs exactly one bounded client reset, never a busy poll
- [Phase 03]: Control stream custody lives in the drive task (KeepControl) for the whole session lifetime — the D-09 handshake channel stays open until teardown
- [Phase 03]: remote.rs keeps redial_loop's exact signature/bounds by splitting per-stream work into inline setup (resolver seam borrowed, unchanged) + spawned pump task (MUX-03 task-per-stream)
- [Phase 03]: Interrupted Task-3 WIP absorbed and completed (user-approved recovery): all four fixture shapes kept, two broken semantics root-caused and fixed — Continuation dispatch decision: prior executor work must not be discarded wholesale; evaluate against the plan spec, keep correct shapes, fix broken ones
- [Phase 03]: Death-fixture health seam: the fixture remote drains inbound streams before the injector fires — window-update traffic is the honest D-05 any-direction liveness signal — Holding streams unread made a healthy raw-yamux remote byte-identical to a corpse at the injected 50 ms cadence, so the heartbeat declared death before the injector; reads replenish credit and keep the local's freshness stamp young until the mem::forget
- [Phase 03]: t4 cap profile: yamux max_num_streams(3) + 768 KiB connection receive window — the control stream counts against the cap and the >=256 KiB x n invariant needs 768 KiB at n=3 — The plan body's literal max_num_streams(2)/512 KiB could not carry the control stream plus two data streams; no assertion weakened (2 MiB still dwarfs the budget)
- [Phase 03]: mux_m1 log_capture panics on process-wide tracing subscriber collision — the stray-byte leg's observable-teardown assertion must never silently read an empty capture — A leftover TEMP DEBUG subscriber silently starved the rejection leg's teardown-line assertion; loud collision failures make the regression impossible to miss
- [Phase 03]: D-05 confirmed at execution checkpoint: heartbeat-window threshold, zero accept-time probing (WR-06 criterion) — the user selected d05-heartbeat-window-no-probe; stale_session_never_reaches_client holds the one-way door under machine proof and accept-time probing stays structurally absent
- [Phase 03]: heartbeat_dead_peer's idle leg runs at the PRODUCTION 15 s cadence: yamux 0.14.1's internal RTT sampler paces PINGs at one per 10 s (rtt.rs PING_INTERVAL + single-in-flight, vendored-source verified), so sub-second heartbeat windows carry zero pings and cannot honestly demonstrate ping-refreshed idle survival — the fast injected 50 ms/150 ms profile is the death-leg/WR-06 profile, production pacing is the idle profile
- [Phase 03]: The 03-02 corpse injector is now ONE shared helper (spawn_silent_death_remote: control hello, drain-to-health, mem::forget) — session_death_resets_all re-rides it unchanged in structure and stays green, so the three death-class fixtures cannot drift
- [Phase 03]: src/local.rs needs no tightening: the shipped 03-01 D-05 gate (is_fresh single-atomic read + reset on the stale branch) passed the WR-06 fixture untouched — the plan's only-if-defective edit was not triggered
- [Phase 04]: u16-BE length frame on every Noise message — snow decrypts whole buffers; ciphertext<=65535 keeps yamux MAXMSGLEN parity
- [Phase 04]: psk0 builder slot is 0, not 3 — snow tokenizes Noise_XXpsk0 to Token::Psk(0) (RESEARCH A1 resolved by unit leg)
- [Phase 04]: handshake_xxpsk0 consumes the stream by value — the wrapper must own what it drives
- [Phase 04]: handshake legs bounded (READY_WAIT local / WR-02 remote) to preserve D-09/D-05 liveness
- [Phase 04]: relay role law rejects BOTH sides of a same-role collision with the identical frame
- [Phase 04]: single-use rides a TTL-bounded consumed marker; replays never re-register
- [Phase 04]: expiry feeds the uniform rejection routine (lazy sweep + timer arm)
- [Phase 04]: conn window counts accepted hellos pre-registration; pending cap counts unmatched slots
- [Phase 04]: one parse_pair_code validator shared across CLI/env/TOML code surfaces
- [Phase 04]: keys_dir degrades to relative .config when XDG_CONFIG_HOME and HOME are both unset
- [Phase 04]: NoopTransport + AnyTransport keep the session seam single-shaped under --no-encrypt
- [Phase 04]: keys.rs is the single provider of direct-mode PSK bytes (04-01 bridge retired)
- [Phase 04]: run() resolves the direct-mode keyfile lazily per mode; relay mode never touches it
- [Phase 04]: in-process fixtures assemble production internals; run()'s ctrl_c arm cannot register under a test runtime
- [Phase 04]: statics-writing call sites deferred to 04-05 (keys module + fixtures shipped here)
- [Phase 04]: run() resolves the direct-mode keyfile lazily per mode; relay mode never touches it
- [Phase 04]: in-process fixtures assemble production internals; run ctrl-c cannot register under a test runtime
- [Phase 04]: statics-writing call sites deferred to 04-05; keys module and fixtures shipped here
- [Phase 04]: the relay flag lives on LocalArgs only; remote names the relay via connect and pair-code
- [Phase 04]: reconnect-slot-key sorts the two public keys so both ends hash identical bytes
- [Phase 04]: statics_dir None is the no-disk fixture path; the maintainer persists via keys_dir
- [Phase 04]: killable JoinSet relay makes fixture outages REAL (aborted splices)
- [Phase 04]: T4/T5 through-relay legs remain donor-proven; T1/T2 re-ridden in the reconnect fixture
- [Phase 5]: 05-SECURITY.md finalized only after relay_m2 13/13 + noise_m2 5/5 + security_m3 6/6 green + RELY-01 grep re-run clean on the final tree
- [Phase 5]: musl size gate frozen at 1966080 B on the 1950704 B live measurement with the ~500 KiB OPS-03 deviation recorded honestly (D-05-08)

### Pending Todos

[From .planning/todos/pending/ — ideas captured during sessions]

None yet.

### Blockers/Concerns

[Issues that affect future work]

- ⚠️ [Phase 1] 代码审查 13 项发现 open(0 critical):历史 8 项(3 warning:dtolnay/rust-toolchain@stable 编译器漂移、actions 可变 ref 未钉 SHA、冗余 rustup target add + 3 info + 2 carry)+ 2026-11-30 复审新增 5 项(2 warning:WR-04 就绪池自毒、WR-05 DNS 无界影响重拨节奏;3 info:IN-06 数字主机解析、IN-07 日志重复、IN-08 pump 计数丢弃)——advisory 不阻塞,可 `/gsd-code-review 1 --fix`。
- Phase 2 三平台注意项(reachability/fixture 可移植性)见 ROADMAP.md 「Three-OS Topology Watch Items」,discuss 时对表。
- ⚠️ [Phase 2] 验证 human_needed(14/15,2026-11-30 重跑):(1) t2_fin_vs_rst macOS 平台差异红 → 3-OS CI 权威,等 push;(2) 3-OS CI 从未在 phase-2 树跑过(origin/HEAD 91a7aee,push 是用户自己的动作);(3) 3 条 judgment-tier 禁令待签核;(4) 5 项新 advisory 复审发现 open(WR-06/07, IN-03..05,0 critical)待处置;CR-01 已在树内修复(可选复核项)。

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-12-03T08:25:01.659Z
Stopped at: Phase 05 complete — all phases complete
Resume file: None

## Operator Next Steps

- Start the next milestone with /gsd-new-milestone
