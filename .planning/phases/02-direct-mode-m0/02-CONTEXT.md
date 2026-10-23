# Phase 2: Direct Mode (M0) - Context

**Gathered:** 2026-10-23
**Status:** Ready for planning

## Phase Boundary

Transparent local→remote forwarding in direct mode with full TCP semantic fidelity: the local role binds `127.0.0.1:PORT` (Phase 1 CLI contract) and accepts client connections; the remote role dials the target per flow — target string is resolved and dialed **on the remote side only**; one bidirectional pump carries bytes with T1 half-close per direction, T2 FIN/RST distinct, T3 TCP_NODELAY on every socket of every hop, T5 remote resolution. The pump is the single home of TCP truth and is reused unchanged by Phases 3–5 (M1 only swaps what sits between listener and dialer); the listener is decoupled from connection/tunnel lifetime; a failed remote dial closes the local accept fast while the listener keeps serving (T6 groundwork). Single-flow concurrency ceiling: concurrent accepts are M1 (MUX-03).

Out of scope (later phases): mux streams/window flow control/heartbeat (Phase 3), relay + pairing + crypto + reconnect (Phase 4), audit log/service units/regression net (Phase 5).

## Implementation Decisions

### 流生命周期与连接拓扑 (Flow Lifecycle & Connection Topology)
- **D-01:** 一连接=一流,远端逐流拨入 (one connection = one flow, remote dials in per flow). Remote dials a **ready connection** into the local machine at startup; on every local accept, the ready connection carries the target string to the remote (TRSP-05 locked), the remote dials the target once per flow, and the pump begins; flow end = connection end; remote immediately re-dials to stay ready. Every flow rides one native TCP — FIN/RST/half-close are raw socket semantics with zero frame emulation — so the pump abstraction survives M1's yamux swap unchanged. Same-time service ceiling is one client connection (concurrency is M1's MUX-03). — **Reversibility:** costly — the pump/listener↔dialer seam is the core every later phase reuses; changing the flow topology after M0 invalidates the swap-under contract.
- **D-02:** 无就绪连接竞态 → 有界等待再快失败 (bounded-wait race policy). If a client connects while no ready connection exists (remote's re-dial window, or remote down), the local side waits a bounded window (≈1–2 s) for the re-dial to arrive; if none does, it immediately resets the accept. Healthy systems essentially never hit this; a dead remote fails fast — consistent with success criterion 5 and the listener-keeps-serving requirement.

### 拨号失败与超时 UX (Dial Failure & Timeout UX)
- **D-03:** New `--dial-timeout <secs>` flag on the **remote** role (remote does the dialing), default 10 s; 0 = no explicit timeout, fall back to the OS default connect timeout. The flag lets scripts and tests inject short values; the 10 s default avoids OS-level 2-minute connect timeouts on blackholed targets. — **Reversibility:** one-way — it joins the v0.1.0 published CLI contract; removing it later breaks user scripts and docs (same class as Phase 1 D-01/D-02).
- **D-04:** On remote dial failure of the target (refused / timeout), the local side immediately resets the client accept — client observes "connection reset", the same immediate, unambiguous feel as ECONNREFUSED and observably distinct from a graceful FIN (T2 spirit) — and both ends log one actionable line each (target string + failure reason).
- **D-05:** Remote startup while the local machine is unreachable → fixed-interval re-dial (≈2 s) with one log line per failed attempt, Ctrl-C exits. Deliberately the same mechanism as the steady-state re-dial loop of D-01 — no backoff/jitter/heartbeat检测, all of which belong to Phase 4 (T6).
- **D-06:** Per-flow runtime logging: two INFO lines per flow — one on open (client source → target), one on close (bytes both directions + close reason FIN/RST/error). `RUST_LOG` can silence; this stays separate from Phase 5's SEC-03 JSONL audit channel (D-10's human-readable channel).

### T2 RST 夹具的跨 OS 验收 (T2 RST Fixture Cross-OS Acceptance)
- **D-07:** One portable assertion shape across all three OSes: graceful close → read yields EOF (`Ok(0)`); socket2-forced RST → read yields `ErrorKind::ConnectionReset`. tokio normalizes the per-OS error codes; no `cfg` branches by default — a narrow `cfg` guard opens only if CI proves an OS takes an exception (watch-item "uniform behavior beats drift").
- **D-08:** `socket2` enters as a **main** dependency: the pump's "reset on dial failure" (D-04) uses `set_linger(0)` + close to produce a real RST uniformly on Linux/macOS/Windows (Rust std exposes no SO_LINGER; the close-with-unread-data trick is Linux/macOS-only). The T2 fixture shares the same dependency.

### 双主机夹具机制 (Dual-Hosts Fixture Mechanism)
- **D-09:** The remote side's dial goes through an **injectable async resolver seam** (production: `ToSocketAddrs`/getaddrinfo). The dual-hosts fixture injects a fake resolution (`corp-db.internal → 127.0.0.2`) and asserts (a) the target string crossed verbatim to the remote side and (b) bytes flowed to the address that only exists in the remote's world — proving resolution/dialing happens remotely only. Zero system-hosts editing, green on all three CI OSes. The resolver seam is also the architectural口 M1+ and the future unix-socket endpoint (blueprint §0.1) ride on. — **Reversibility:** costly — the seam becomes a load-bearing architecture point for later phases.

### Claude's Discretion
User deferred no explicit decisions; these are left to research/planner: the exact constants behind "≈1 s" (D-02) and "≈2 s" (D-05); the ready-connection re-dial pacing; the in-band format for conveying the per-flow target string on the ready connection (length-prefixed vs line; research mandates a versioned hello — see Canonical refs); the exact shape of the injected resolver seam (generic parameter vs test-time redirect); TCP-keepalive stance in M0 (none planned — heartbeat is M1/MUX-04); and the bounded-wait timeout plumbing on the local side. One user-side question intentionally NOT forced here: whether `--dial-timeout` should also appear on the local role for symmetry — planner may surface it as an option, default no.

## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Blueprint & project decisions
- `../port-forwarder-design.md` — the design blueprint (OUTSIDE the repo — internal doc, read directly, do NOT copy in). §2 topology (direct mode = remote dials in; three-role responsibilities), §4 T1–T6 transparency checklist (this phase closes T1/T2/T3/T5), §0.1 unix-socket extension slot, §6 M0 split.
- `.planning/PROJECT.md` — Core Value (T1–T6 is the whole difference from "it forwards at all"; T1/T3 are the two classic death points), Key Decisions D1–D4 (D4 pinned: yamux 0.14.1), CI-authority row (spawn suites are authoritative in 3-OS Actions, never weakened).
- `.planning/REQUIREMENTS.md` — TRSP-01..TRSP-05 are this phase's five requirements; TRSP-05 locks "local passes only the target string, remote dials once per flow".
- `.planning/phases/01-scaffolding-toolchain/01-CONTEXT.md` — Phase 1 decisions carried forward: D-01/D-02 CLI contract (`--listen`+`--target` pairs), D-03 single-mapping execution, D-04 config path, D-09 English CLI copy, D-10 human-readable tracing, D-11 help examples.

### Research (funded at init — cite, don't re-research)
- `.planning/research/ARCHITECTURE.md` — `pump.rs` single home of TCP truth; M0 = one TCP per flow (bore-minimal shape, roles reversed); "encode a protocol version in the hello"; M1 merely re-encodes the same semantics as frames over the mux (swap-under, pump untouched); first bottleneck is unbounded buffering (M1, not M0).
- `.planning/research/PITFALLS.md` — T1 death point (hand-rolled loop break on first read-EOF cuts the response); T3 death point (Nagle × delayed-ACK ≈ +40 ms/RTT); T5 remote-resolution reasoning.
- `.planning/research/STACK.md` — pinned versions (tokio 1.x, socket2 version to be chosen — this phase's new main dep, clap, tracing).

### Phase authority
- `.planning/ROADMAP.md` — Phase 2 goal + 5 success criteria; Three-OS Topology Watch Items: direct mode is fixture/CI-based (corp Mac can't dial the NAT-ed home Win11; real-machine traffic is the Phase 4 relay story); the dual-hosts fixture must not edit the system hosts file; every behavior test must stay green on all three CI OSes.

## Existing Code Insights

### Reusable Assets
- `src/cli.rs` — `TargetAddr` keeps `host` as a string so `db.internal:5432` parses and resolution happens remotely (T5-ready); `RemoteArgs --connect` is the provisional dial-out surface that D-01's ready connection uses; `LocalArgs` already carries `--listen`/`--target` pairs (D-01/D-02 Phase 1).
- `src/config.rs` — `Mapping { listen, target }`, N-capable resolve, D-03 single-mapping execution path — Phase 2 consumes this unchanged.
- `src/local.rs` / `src/remote.rs` — the two role loops with explicit Phase-2 comment-seams (accept/pump arm; dial/pump arm; NODELAY helper note); keep the listener decoupled from connection/tunnel lifetime per their in-code notes.
- `src/policy.rs` — SEC-01/SEC-02 bind policy the Phase 2 local listener keeps going through.
- `src/logging.rs` — D-10 human-readable tracing setup D-06's two-lines-per-flow rides on.

### Established Patterns
- Spawn-based integration suites under `tests/` (cli_surface, security_policy, profile) — extend this family for the M0 fixtures; the dev machine SIGKILLs suites, CI is the authoritative run (user-approved local-red/CI-green; suites are never weakened or skipped).
- Plan files `{padded_phase}-{NN}-PLAN.md`; atomic `docs(...)`/`feat(...)` commits; English-only user-facing copy (D-09).

### Integration Points
- New `src/pump.rs` — single home of TCP truth (research ARCHITECTURE): bidirectional splice with per-direction shutdown (`copy_bidirectional` semantics), FIN-vs-RST mapping, the one grep-checkable TCP_NODELAY helper (TRSP-04) applied to every accepted and dialed socket; reset-on-dial-failure via socket2 (D-04/D-08).
- Remote dial path: new resolver seam (D-09) wrapping `ToSocketAddrs`/getaddrinfo before `TcpStream::connect`, carrying the `--dial-timeout` (D-03).
- Local accept loop: bounded-wait for the ready connection (D-02), accept matching the remote's dialed connection, then pump handoff.

## Specific Ideas

- User's operating mental model (from discussion): the remote side ("daemon") is the long-lived exposure point whose sockets should stay reachable "anytime, anywhere" — in direct mode this translates to D-01/D-05's always-re-dial steady state; the full long-lived daemon↔relay behavior is the Phase 4 story and is already specified there (ROADMAP T6/RELY-03). Confirmed: no additional wording beyond ROADMAP Phase 4.
- rathole remains the feel-reference for CLI ergonomics (as in Phase 1).

## Deferred Ideas

- Daemon↔relay long-lived connection, auto-rebuild on failure, fast-fail of new flows during outage: all per ROADMAP Phase 4 (T6, RELY-03) as already written — Phase 2 adds nothing.
- Backoff/jitter on re-dial, heartbeat-based dead-peer detection: Phase 3/4 territory, deliberately excluded from D-05.

---

*Phase: 2-Direct Mode (M0)*
*Context gathered: 2026-10-23*