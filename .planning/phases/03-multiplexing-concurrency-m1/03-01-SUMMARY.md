---
phase: 03-multiplexing-concurrency-m1
plan: 01
subsystem: transport-mux
tags: [rust, tokio, yamux, tcp, mux, m1, heartbeat, backpressure, session]

requires:
  - phase: 02-direct-mode-m0
    provides: pump.rs single home of TCP truth, TargetResolver seam, direct_m0 fixture family, D-02/D-05 bounded-wait + redial rhythm
provides:
  - "One durable yamux session (control stream id 1 + one data stream per accept) replacing M0's one-TCP-per-flow transport at the same entry shapes"
  - "Resettable pump seam (pump<A, B> where A/B: Resettable) with body byte-identical; pump_m0 locks T1/T2/T3 through the signature change"
  - "M1 wire codecs: control hello [1][role] (D-09) and data hello (D-08) sharing the M0 validation chain"
  - "Session layer: ONE drive task, 15 s drive-tick heartbeat (yamux-native PING) + 3-miss inbound-freshness gate, SessionStream D-01 triage adapter, explicit yamux_config() (16 streams / 8 MiB / read_after_close / 16 KiB split-send)"
  - "direct_m0 re-plumbed at M1 seams — echo_pipe proves ONE physical connection serves the whole flow; all 7 fixtures green"
affects: [03-02 mux_m1 protocol fixtures, 03-03 heartbeat-death + WR-06 gate proof, 04-relay-pairing-crypto]

actuals:
  tokens: 27600    # chars/4 over the realized diff (~110k chars across 9 files)
  tasks: 3
  commits: 2
  plan_head_before: 5f97502229716482e418038272e94a38f74539cf
  plan_head_after: 81d7060efb22552e539f9efc0e13bb4e272760eb

tech-stack:
  added: [yamux =0.14.1 (promoted dev->main), futures =0.3.34 (promoted), tokio-util =0.7.20 compat (promoted)]
  patterns: [drive-task command channel, triage adapter, parse-before-allocate codecs, injectable timing membrane]

key-files:
  created:
    - src/hello.rs - M1 wire codecs (control + data hello), M0 validation chain re-encoded over generic streams
    - src/session.rs - durable session layer: yamux_config(), ONE drive task, heartbeat tick + freshness gate, SessionHandle, SessionStream triage adapter, accept_ready/establish
  modified:
    - Cargo.toml - yamux/futures/tokio-util promoted to [dependencies] at unchanged =pins; D-08 comment updated
    - src/lib.rs - pub mod hello + pub mod session
    - src/pump.rs - Resettable trait + TcpStream impl + generic pump bounds (body delta: the two reset calls)
    - src/local.rs - session_acceptor glue + serve over SessionHandle (D-05 freshness gate, open_stream, data hello, pump spawn)
    - src/remote.rs - establish_and_serve session loop + per-stream setup/run_flow (task-per-stream); redial_loop signature unchanged
    - tests/direct_m0.rs - re-plumbed harness (session_acceptor, wait_for_session_established, session-channel serve)
    - examples/spike.rs - spike_deps_are_dev_only re-homed to the M1 promotion truth (deviation D1)
    - tests/pump_m0.rs - UNTOUCHED (byte-green through the signature change)

key-decisions:
  - "D-06 confirmed at execution checkpoint: pure TCP backpressure (yamux always-on credit windows, zero explicit queues, zero stall timers) — the user's gate answer; Task 3's yamux_config ships the caps"
  - "Session registry is event-driven: the local acceptor keeps the ONE durable handle published on the capacity-1 channel (parked send) and wakes on the drive task's death watch — a session death costs exactly one bounded client reset, never a busy poll"
  - "Control stream custody lives in the drive task (KeepControl) for the whole session lifetime — the D-09 handshake channel stays open until teardown"
  - "remote.rs keeps redial_loop's exact signature/bounds by splitting per-stream work into setup (resolver borrowed inline, unchanged seam) + spawned pump task (MUX-03 task-per-stream)"
  - "The 15 s first heartbeat tick is skipped so a fresh session is never judged stale on its first instant; deaths align: 3 full silent windows (~45 s) ≈ SESSION_DEAD_AFTER on the shared stamp"

requirements-completed: [MUX-01]

coverage:
  - id: D1
    description: "Transport dependency promotion — yamux/futures/tokio-util moved dev->main at unchanged =pins"
    verification:
      - kind: other
        ref: "DEPS-OK latch (sed regions + cargo check --offline)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Resettable pump seam — pump<A, B> where A/B: Resettable, body otherwise byte-identical"
    verification:
      - kind: unit
        ref: "tests/pump_m0.rs#t1_halfclose,#t2_fin_vs_rst,#hello_roundtrip,#nodelay_helper (PUMP-SEAM-OK latch)"
        status: pass
    human_judgment: false
  - id: D3
    description: "M1 hello codecs — control hello [1][role] + data hello over the M0 validation chain"
    verification:
      - kind: integration
        ref: "cargo check --offline + tests/direct_m0.rs#echo_pipe (codecs exercised end-to-end)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Durable session layer — explicit yamux_config(), ONE drive task, SessionStream triage adapter, control hello entries"
    verification:
      - kind: integration
        ref: "CONFIG-OK latch + tests/direct_m0.rs (all 7 fixtures ride the session layer)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Heartbeat death declaration (15 s drive-tick PING + 3-miss inbound-freshness gate)"
    verification: []
    human_judgment: true
    rationale: "Shipped here and exercised implicitly by the direct_m0 session runtime, but the behavioral proof (silent-death / stale-session fixtures) is 03-03's stale_session_never_reaches_client + heartbeat_dead_peer by plan — verifier must classify at the phase gate"
  - id: D6
    description: "Roles re-wired + direct_m0 re-plumbed — one physical connection serves the whole echo_pipe round-trip"
    verification:
      - kind: integration
        ref: "cargo test --test direct_m0 (7 fixtures: echo_pipe, production_client_routing, dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready, remote_only_resolution, dial_timeout_applies)"
        status: pass
    human_judgment: false

duration: 48 min
completed: 2026-12-01
status: complete
---

# Phase 3 Plan 1: One durable yamux session replaces the per-flow connection end-to-end

**Direct mode now rides ONE durable yamux physical connection: control stream id 1 carries the strict bidirectional `[1][role]` hello, every local accept opens a data stream whose first frame is the validated M1 hello, the unchanged pump splices each stream leg through the untouched resolver seam, and the re-plumbed direct_m0 suite proves the byte round-trip (echo_pipe) over that single connection.**

## Performance

- **Duration:** 48 min
- **Started:** 2026-12-01T11:40:00Z
- **Completed:** 2026-12-01T12:27:46Z
- **Tasks:** 3 (1 decision gate + 2 implementation tasks)
- **Files modified:** 9 (Cargo.toml, src/lib.rs, src/hello.rs, src/pump.rs, src/session.rs, src/local.rs, src/remote.rs, tests/direct_m0.rs, examples/spike.rs)

## Accomplishments

- **D-06 gate honored:** the user confirmed `d06-pure-tcp-backpressure` — pure TCP backpressure via yamux's always-on credit windows, ZERO explicit queues and ZERO stall timers; `yamux_config()` ships the caps (16 streams, 8 MiB connection receive window, read_after_close, 16 KiB split-send) explicitly, never defaults.
- **Dependency promotion (D-08):** yamux =0.14.1 / futures =0.3.34 / tokio-util =0.7.20 (compat) moved dev→main at the identical pins already in Cargo.lock — zero version churn; Cargo.lock untouched (DEPS-OK latch green).
- **Resettable pump seam:** `pump<A, B>(a: A, b: B) where A/B: AsyncRead + AsyncWrite + Unpin + Resettable` — body otherwise byte-identical (the only body delta is the two `reset_half()` calls); `tests/pump_m0.rs` stays byte-green UNCHANGED at its line-73 call site (PUMP-SEAM-OK latch green).
- **M1 hello codecs (src/hello.rs):** control hello `[CONTROL_HELLO_VERSION=1][role]` (ROLE_LOCAL=1, ROLE_REMOTE=2) with allocation-free strict parsing, and stream-generic data hello re-encoding the M0 validation chain (version first, ≤512 length cap before any Vec, UTF-8, TargetAddr::parse_str; every rejection `Ok(None)`).
- **Durable session (src/session.rs):** ONE drive task per session (biased select: 15 s heartbeat tick → real yamux PING via the woken poll, inbound-stream poll, open-command channel); 3-miss inbound-freshness death gate (~45 s, aligned with SESSION_DEAD_AFTER on the same atomic stamp); `SessionHandle` with the single-atomic-read `is_fresh()` D-05/WR-06 gate, 16-cap `open_stream()`, `live_streams()` accounting, and the event-driven `wait_death()` watch; `SessionStream` triage adapter (poison flag + `is_closed()` → `Err(ConnectionReset)` BEFORE delegating — D-01, peer FIN stays `Ok(0)` EOF, drop-without-`poll_close` → yamux RST, verified against the vendored `on_drop_stream` source); `accept_ready`/`establish` perform the strict bidirectional control hello with teardown + one precise diagnostic on mismatch (D-09).
- **Roles re-wired at unchanged entry shapes:** local's feeder/classify are byte-identical; `session_acceptor` publishes the durable handle until death (event-driven, parked send on the bounded channel); `serve(client_rx, session_rx, target)` gates freshness → opens a stream → writes the data hello → spawns `pump(sock, SessionStream)` with the D-06 open line and D-04 failure line verbatim; remote's `redial_loop` keeps its exact public signature while session establishment + per-stream pipeline (data hello → untouched resolver seam → D-03 timeout dial → task-per-stream pump) replace the ready dial; session death returns to the fixed 2 s rhythm with ONE INFO line.
- **Re-plumbed proof:** all 7 direct_m0 fixtures green at M1 seams — `echo_pipe` proves the whole round-trip over ONE physical connection, `dial_fail_resets_client_keeps_listener` now also asserts the durable session carries flow 2 with NO redial (MUX-03 per-stream fail-fast), `redial_keeps_ready` asserts readiness survives the flow without re-dial, the bounded-wait miss-path assertion body stayed verbatim.
- **Full local green:** `cargo test --all-targets --offline` (35 tests across 8 targets), `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --all -- --check` all clean; 3-OS CI remains authoritative.

## Task Commits

Each task was committed atomically:

1. **Task 1: D-06 implementation shape decision** - no commit (code-less checkpoint:decision; user selected `d06-pure-tcp-backpressure`)
2. **Task 2: promote transport deps + Resettable seam + hello codecs (tracer part 1)** - `81fba14` (feat)
3. **Task 3: durable session module + role swap + direct_m0 re-plumb (tracer part 2)** - `81d7060` (feat)

**Plan metadata:** `(docs commit)` — recorded after SUMMARY write.

## Files Created/Modified

- `Cargo.toml` - the three transport pins promoted to `[dependencies]`, absent from `[dev-dependencies]`; D-08 comment updated
- `src/lib.rs` - `pub mod hello;` + `pub mod session;` in the alphabetical list
- `src/hello.rs` - M1 wire codecs sharing the M0 validation chain (created)
- `src/pump.rs` - `Resettable` trait + `impl for TcpStream` + generic `pump<A, B>` where-bounds; body delta = the two reset calls
- `src/session.rs` - the durable session layer (created): `yamux_config()`, drive task + heartbeat tick + freshness gate, counting transport wrapper, `SessionHandle`, `SessionStream`, `accept_ready`/`establish`
- `src/local.rs` - `session_acceptor` glue; `serve` over `Arc<SessionHandle>`; run() session-channel wiring; feeder/classify byte-identical
- `src/remote.rs` - `establish_and_serve` + `setup_flow` + `run_flow`; `redial_loop`/`timeout_from_flag`/`run` shape preserved
- `tests/direct_m0.rs` - re-plumbed to the M1 seams; all 7 fixtures keep their names and D-02/D-03/D-04/D-05/TRSP-05 semantics
- `examples/spike.rs` - `spike_deps_are_dev_only` re-homed to the promotion truth (see Deviations)

## Decisions Made

- **D-06 confirmation (user gate):** pure TCP backpressure — yamux always-on credit windows, zero explicit queues, zero stall timers (D-06/D-07 as locked). Task 3's `yamux_config()` ships the caps; no explicit queue layer exists anywhere.
- Session registry = event-driven parking-republish (capacity-1 channel + death watch) — one bounded client reset per session death, no polling, no stale-pool self-poisoning.
- Control stream custody rides with the drive task for the session lifetime (D-09 control channel stays open).
- `redial_loop`'s exact signature/bounds survive by splitting per-stream work into inline setup (resolver seam borrowed, unchanged) + spawned pump — MUX-03 task-per-stream without altering the public entry shape.
- First heartbeat tick skipped (fresh sessions never instantly stale); death declaration (~45 s) aligns with `SESSION_DEAD_AFTER` on the shared stamp.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `examples/spike.rs::spike_deps_are_dev_only` asserted the PRE-promotion manifest shape**
- **Found during:** Task 3 (full-suite run — the promotion from Task 2 invalidated the spike's dev-only assertion)
- **Issue:** The spike test machine-asserted yamux/snow/tokio-util stay out of `[dependencies]`; the plan-mandated D-08 promotion moved yamux/futures/tokio-util into `[dependencies]`, leaving the suite red.
- **Fix:** Re-homed the invariant to the M1 truth without weakening it: the three pins MUST be in `[dependencies]` at the exact spike-validated `=x.y.z` pins, MUST be absent from `[dev-dependencies]` (one home per pin), and snow MUST stay dev-only (Phase-4 crypto never links early).
- **Files modified:** examples/spike.rs (+ file header updated)
- **Verification:** `cargo test --all-targets --offline` — all 35 tests green (spike 6/6)
- **Committed in:** 81d7060 (Task 3 commit)

### Structural Notes (documented for transparency)

**2. [Discretion - Structure] Task 2 registered `pub mod session;` with a doc-only skeleton** — the plan's Task-2 file list excludes session.rs, but lib.rs registration requires the module to exist for Task 2's own compile-green gate; the skeleton carries no behavior and the full bodies landed in Task 3 as planned.

**3. [Discretion - Structure] Remote's task-per-stream = inline setup + spawned pump** — spawning the whole per-stream pipeline would force a `Clone`/`'static` bound change on `redial_loop`'s locked signature; splitting keeps the resolver seam borrowed inline (exactly the untouched D-09 seam) while the pump concurrency satisfies MUX-03. Flow byte-splicing is fully concurrent; only the fast resolve/dial stage serializes per session.

**4. [Discretion - Constant] Control-hello exchange awaits are bounded by `SessionConfig::ready_wait` (1 s production)** — the plan prescribes injectable bounds on the handshake without pinning the value; 1 s matches the D-02/D-05 ready-leg family and makes the injectable WR-06/mismatch fixtures fast.

---

**Total deviations:** 1 auto-fixed (Rule 1) + 3 documented structural notes
**Impact on plan:** The auto-fix re-homed a phase-stale assertion (never weakened); the structural notes are faithful encodings of the plan's locked invariants (unchanged signatures, MUX-03 concurrency, injectable timing). No scope creep.

## Issues Encountered

- yamux 0.14.1 has no public reset API and `Stream` has no `Drop` impl — the RESEARCH "drop → RST" claim was verified against the vendored source before use: stream-drop closes the per-stream command channel, `connection.rs::on_drop_stream` converts that into a real RST frame (or FIN, when `poll_close` already ran). The triage adapter's no-op `reset_half` is therefore correct as written.
- `Compat`'s two `.compat()` families differ per direction (`compat` vs `compat_write`); the read-side ext trait suffices for both directions on `TcpStream`/`yamux::Stream` because `Compat<T>` implements both trait pairs — verified in tokio-util 0.7.20.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Ready for plan 03-02 (`control_hello_and_data_stream` protocol fixture, MUX-02 slow-consumer proof, MUX-03 concurrency + cap-overflow proofs, T1/T2-through-mux and session-death fidelity fixtures) on the shipped seams: `SessionConfig` injection, `yamux_config()` factory, `SessionHandle::live_streams()`, the registry/triage surfaces.
- 03-03 consumes the shipped heartbeat (drive-tick + freshness gate) for the WR-06 stale-gate proof and the MUX-04 heartbeat-death fixture.
- CI (3-OS Actions) remains the authoritative runner; local `cargo test --all-targets`, clippy `-D warnings`, and fmt check are green on this host.

---

*Phase: 03-multiplexing-concurrency-m1*
*Completed: 2026-12-01*

## Self-Check: PASSED

- Key files verified on disk: Cargo.toml, src/lib.rs, src/hello.rs, src/pump.rs, src/session.rs, src/local.rs, src/remote.rs, tests/direct_m0.rs, examples/spike.rs, 03-01-SUMMARY.md — all FOUND.
- Task commits verified as ancestors of HEAD: 81fba14, 81d7060 — both FOUND.
- Swap-under invariant re-verified: PUMP-SEAM-OK (Resettable bound in the pump signature region, trait present, set_nodelay count 1, pump_m0 call site unchanged).
- Acceptance battery re-run: `cargo test --all-targets --offline` — 8/8 test targets `ok` (35 tests, 0 failed); `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --all -- --check` clean.
