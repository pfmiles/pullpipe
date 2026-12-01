---
phase: 03-multiplexing-concurrency-m1
plan: 02
subsystem: transport-mux
tags: [rust, tokio, yamux, tcp, mux, m1, backpressure, concurrency, fidelity, fixture, heartbeat]

requires:
  - phase: 03-multiplexing-concurrency-m1
    plan: 01
    provides: "SessionHandle/SessionStream seams, accept_ready/establish, yamux_config() factory, injectable SessionConfig timings, hello codecs, direct_m0 fixture-donor shapes"
provides:
  - "MUX-01 protocol-level fixture: bidirectional [1][role] control hello over stream id 1 + one byte-exact data-stream round trip (hello -> resolver -> dial -> pump) with strict version/role rejection legs and an un-credited stray-byte teardown leg"
  - "MUX-03 concurrency proof: 4 concurrent distinct byte-exact flows on ONE physical session + the opener-side cap gate resetting exactly the excess accept while the session survives (T-3-05 closed)"
  - "MUX-02/T4 proof: t4_slow_consumer_bounded — window-bound writer stall + sibling isolation + clean resume with zero stall timers (D-06/D-07 under fixture)"
  - "Swap-under fidelity net: half_close_through_mux / fin_vs_rst_through_mux / session_death_resets_all (T1/T2/D-01; the SessionStream triage adapter surfaces Err(ConnectionReset), never graceful Ok(0), on a dead session)"
affects: [03-03 heartbeat-death + WR-06 stale-gate proof, 04-relay-pairing-crypto]

actuals:
  tokens: 16991    # chars/4 over the realized diff (~68k chars across tests/mux_m1.rs + src/local.rs); plan estimate 52000
  tasks: 3
  commits: 3
  plan_head_before: b5a746ff4b372153975762000e18c2dae03562e7
  plan_head_after: 97b47fc20d694df4e80e7e5d4a38412a1f38a76a

tech-stack:
  added: []
  patterns: [session-pair fixture factory, silent-death injector (mem::forget corpse), injectable-cap overflow leg, drain-based health seam, observable-teardown log assertions]

key-files:
  created:
    - tests/mux_m1.rs - the six-fixture M1 suite: session-pair factory (accept_ready/establish + injectable SessionConfig + injectable yamux::Config), echo targets, FixedResolver reuse, silent-death injector, and the control_hello_and_data_stream / concurrent_accepts / t4_slow_consumer_bounded / half_close_through_mux / fin_vs_rst_through_mux / session_death_resets_all fixtures
  modified:
    - src/local.rs - opener-side stream-cap gate in serve's hit path (live_streams vs SessionConfig::max_data_streams BEFORE open_stream; over-cap resets the one accept with the INFO line naming the cap), drive-task cap accounting

key-decisions:
  - "Interrupted-run recovery (user-approved): a Pattern-C continuation absorbed the ~590-line uncommitted Task-3 WIP, evaluated it against the plan's Task-3 spec, kept all four fixture shapes, and fixed the two broken semantics instead of discarding or redoing"
  - "Death-fixture health seam: the fixture remote DRAINS inbound streams before the injector fires — window-update traffic is the honest healthy-session signal (D-05 counts any traffic); holding streams unread made a healthy remote byte-identical to a corpse at the injected 50 ms cadence and let the heartbeat kill the session before the injector"
  - "t4 cap profile: yamux max_num_streams(3) + 768 KiB connection receive window (the control stream counts against the cap, so cap 2 leaves no slot for a second data stream; 768 KiB honors the >= 256 KiB x n invariant) — the plan body's literal 2/512 KiB was arithmetically unsatisfiable with two data streams"
  - "log_capture subscriber collisions now PANIC: the stray-byte leg's observable-teardown assertion must never silently read an empty capture (the failure mode a leftover TEMP DEBUG subscriber produced)"

patterns-established:
  - "Session-death fixture: raw yamux remote + drain-to-health phase + mem::forget corpse + 50 ms/150 ms injected heartbeat = D-01 proven in ~200 ms wall clock, deadline-guarded, 3-OS-safe"
  - "Observable-teardown assertion: the stray-byte leg asserts WHICH production log line fired ('yamux connection error', the drive task's frame path) versus the control-hello mismatch line — naming the mechanism IS the assertion"

requirements-completed: [MUX-02, MUX-03]

coverage:
  - id: D1
    description: "MUX-01 protocol fixture — bidirectional [1][role] control hello over stream id 1, one byte-exact data round trip through hello -> resolver -> dial -> pump (exactly one target resolve), strict bad-version/bad-role rejection legs, and the un-credited stray-byte leg torn down by the drive task's yamux error path"
    requirement: MUX-01
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 control_hello_and_data_stream (tests/mux_m1.rs#control_hello_and_data_stream)"
        status: pass
    human_judgment: false
  - id: D2
    description: "MUX-03 concurrency — 4 concurrent clients round-trip DISTINCT payloads byte-identically over exactly ONE physical session connection and close Graceful"
    requirement: MUX-03
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 concurrent_accepts (tests/mux_m1.rs#concurrent_accepts main leg)"
        status: pass
    human_judgment: true
    rationale: "Fixture-proven green, but the plan's Flagged Assumptions table keeps the MUX-03 PROBE ROW unresolved (no spec-level edge statement exists) — flagged for human sign-off at verify time per the plan"
  - id: D3
    description: "Opener-side stream-cap gate (T-3-05 mitigation) — the cap-3 overflow leg resets ONLY the third accept (Err(ConnectionReset)), the two in-flight flows complete byte-identically, and the session + serve loop survive"
    verification:
      - kind: integration
        ref: "CAP-GATE-OK latch (grep max_num_streams + 'stream cap' in src/local.rs) + tests/mux_m1.rs#concurrent_accepts overflow leg"
        status: pass
    human_judgment: false
  - id: D4
    description: "MUX-02/T4 — t4_slow_consumer_bounded: a stalled consumer's writer blocks at the window budget (3 s deadline proves non-completion) while a sibling stream on the SAME session round-trips byte-identically; resuming the reader drains the full 2 MiB cleanly (D-06/D-07: no explicit queues, no stall timers)"
    requirement: MUX-02
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 t4_slow_consumer_bounded (tests/mux_m1.rs#t4_slow_consumer_bounded)"
        status: pass
    human_judgment: true
    rationale: "Fixture-proven green, but the plan's Flagged Assumptions table keeps the MUX-02 PROBE ROW unresolved (no spec-level edge statement exists) — flagged for human sign-off at verify time per the plan"
  - id: D5
    description: "T1 through the mux — client shutdown(WR) still reads the full remaining echo to Ok(0) EOF and the pump reports Graceful (half_close_through_mux)"
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 half_close_through_mux (tests/mux_m1.rs#half_close_through_mux)"
        status: pass
    human_judgment: false
  - id: D6
    description: "T2 + D-01 distinction — graceful target close surfaces Ok(0) EOF while a stream-level RST (drop without poll_close) surfaces Err(ConnectionReset), never Ok(0), and the session survives the per-stream RST (fin_vs_rst_through_mux)"
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 fin_vs_rst_through_mux (tests/mux_m1.rs#fin_vs_rst_through_mux)"
        status: pass
    human_judgment: false
  - id: D7
    description: "D-01 — a mem::forget'd remote (no FIN, no RST, complete wire silence) surfaces Err(ConnectionReset) to BOTH in-flight flows within 3 x 50 ms heartbeat windows + slack; panic on any Ok(0)/Ok(n); the session is declared dead (session_death_resets_all)"
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 session_death_resets_all (tests/mux_m1.rs#session_death_resets_all)"
        status: pass
    human_judgment: false

duration: 17 min
completed: 2026-12-01
status: complete
---

# Phase 3 Plan 2: Six-fixture multiplexing proof — control hello, concurrency + cap gate, T4 window backpressure, and the D-01 fidelity net through the mux

**tests/mux_m1.rs pins every observable M1 capability: the bidirectional `[1][role]` control hello with strict rejection legs, 4 concurrent byte-exact flows on ONE physical session with the opener-side cap gate resetting only the excess accept, the t4 window-bound stall/resume with sibling isolation, and half-close / FIN-vs-RST / session-death surfacing through the SessionStream triage adapter — session death is Err(ConnectionReset) for every in-flight flow, never graceful Ok(0).**

## Performance

- **Duration:** 17 min (continuation run that absorbed and finished the interrupted Task-3 WIP; the plan overall began with the prior executor)
- **Started:** 2026-12-01T15:36:27Z (resume)
- **Completed:** 2026-12-01T15:53:26Z
- **Tasks:** 3
- **Files modified:** 2 (tests/mux_m1.rs created; src/local.rs cap gate)

## Accomplishments

- **MUX-01 protocol closure (Task 1, f64e041):** `control_hello_and_data_stream` proves the strict bidirectional control hello completes over stream id 1 before any data stream; one data stream round-trips a distinct 76-byte payload byte-identically through data hello → FixedResolver (exactly one ask for db.internal:5432) → per-flow dial → pump; the bad-version and bad-role legs tear the session with the precise `control hello rejected` diagnostic and NO data stream served; the stray-byte leg proves the fixed 2-byte control head is invisible to the third byte (D-09/A3) and pinpoints the drive task's `yamux connection error` line as the teardown mechanism.
- **MUX-03 concurrency + fail-fast ceiling (Task 2, 244a495):** `concurrent_accepts` runs 4 concurrent clients with distinct per-flow payloads through the production feeder/session-acceptor/serve harness — byte-identical echoes over exactly ONE physical session connection, all closing Graceful; the cap-3 overflow leg resets only the third accept (Err(ConnectionReset), never Ok(0)) while the two in-flight flows complete and the session + serve loop survive; `src/local.rs` carries the opener-side live-count gate (checked BEFORE `poll_new_outbound`, so the inbound-cap protocol-error session kill stays unreachable — Pitfall 3 / T-3-05).
- **MUX-02/T4 backpressure (Task 3, 97b47fc):** `t4_slow_consumer_bounded` — a never-reading consumer stalls its own writer (2 MiB does NOT complete in 3 s; bytes-in-flight are capped at the credit-window budget), a sibling stream on the SAME session round-trips byte-identically mid-stall (D-06), and the 512 KiB resume read unblocks the writer so the full 2 MiB drains with zero aborts (D-07 — the stall was never a fault).
- **Swap-under fidelity net (Task 3, 97b47fc):** `half_close_through_mux` (client shutdown(WR) → full echo still read → Ok(0) EOF → pump reports Graceful), `fin_vs_rst_through_mux` (graceful close = Ok(0); remote drop without poll_close = Err(ConnectionReset), session survives), and `session_death_resets_all` (mem::forget'd remote, no FIN/RST on the wire → BOTH in-flight flows observe Err(ConnectionReset) within 3 × 50 ms heartbeat windows, panicking on any Ok(0); the session is declared dead) — exactly the required T-3-06 / T-3-01 regression lockouts.
- **Recovery of the interrupted run:** the two currently-failing fixtures were repaired by root-causing their asserted semantics — (1) a leftover process-global `tracing` subscriber silently starved the stray-byte leg's observable-teardown assertion (removed; capture collisions now panic loudly); (2) the death fixture's remote held inbound streams unread, so the injected fast heartbeat could not distinguish a healthy remote from a corpse — the remote now drains inbound streams, whose window-update traffic is the honest D-05 liveness signal, making the injector the sole death cause. Stability-verified: 15/15 death-fixture runs, 15/15 stray-leg runs, 6/6 full-file runs.
- **Full local green:** `cargo test --all-targets --offline` (all test targets ok, 0 failed), `cargo clippy --all-targets -- -D warnings` clean, `cargo fmt --all -- --check` clean; `tests/pump_m0.rs` untouched (8/8 pump fixtures green) — 3-OS CI remains authoritative.

## Task Commits

Each task was committed atomically:

1. **Task 1: MUX-01 protocol fixture — control hello + byte-exact data round trip with rejection legs** - `f64e041` (test)
2. **Task 2: MUX-03 concurrency — opener-side stream-cap gate + concurrent_accepts fixture** - `244a495` (feat)
3. **Task 3: MUX-02 window backpressure + D-01 fidelity — t4 stall/resume, half-close, FIN-vs-RST, session-death fixtures through the mux** - `97b47fc` (test)

**Plan metadata:** docs commit recorded after SUMMARY write.

## Files Created/Modified

- `tests/mux_m1.rs` - the M1 fixture suite (created): `mod mux_m1` discovery wrapper; session-pair factory (production `accept_ready`/`establish` + injectable `SessionConfig` + injectable `yamux::Config`, abort list); `FixedResolver` donor + echo targets (`spawn_echo`, `spawn_echo_once`, `echo_stream`); `log_capture` (process-wide INFO capture the rejection legs assert against); silent-death injector (`mem::forget` corpse) + `discard_inbound_stream` health seam; fixtures `control_hello_and_data_stream`, `concurrent_accepts`, `t4_slow_consumer_bounded`, `half_close_through_mux`, `fin_vs_rst_through_mux`, `session_death_resets_all` — Windows-safe by construction (ephemeral binds, deadline-guarded waits, abort cleanup, no cfg branches).
- `src/local.rs` - opener-side stream-cap gate in `serve`'s hit path: `live_streams()` vs `SessionConfig::max_data_streams` checked BEFORE `open_stream`; over-cap → reset the client socket + one INFO line (`session stream cap {n} reached`), continue the loop (Pitfall 3 closed at the opener).

## Decisions Made

- **Absorb-the-WIP recovery:** an interrupted continuation absorbed the uncommitted Task-3 WIP per the user-approved recovery — fixtures evaluated against the plan's Task-3 spec, correct work kept, broken semantics fixed (see Deviations).
- **Death-fixture health seam (drain design):** remote reads-and-discards inbound streams until the injector; window updates are traffic, and D-05 counts any traffic as liveness. Without the drain the 50 ms injected heartbeat declared a healthy-but-silent remote dead (~150 ms) before the injector ever fired.
- **t4 cap profile (cap-3 + 768 KiB):** yamux counts the control stream against `max_num_streams`, so the plan body's literal cap 2 could not carry two data streams; the window override honors the ≥ 256 KiB × n invariant at n = 3.
- **Loud capture collisions:** `log_capture` now panics if another subscriber holds the process-wide slot — an empty teardown observation must never pass silently.

## Deviations from Plan

### Interrupted-run recovery (the notable deviation)

**1. [Pattern C continuation] Task 3 was executed across two runs** — the previous executor was interrupted mid-Task-3 and left ~590 lines of uncommitted work in tests/mux_m1.rs. Per the user-approved recovery this continuation absorbed that WIP instead of discarding it: each fixture body was evaluated against the plan's Task-3 spec and the 03-PATTERNS/03-RESEARCH authority, the correct shapes (t4 leg structure, half-close/Graceful-report assertions, FIN-vs-RST triage asserts, corpse injector, WR-06-class miss shapes) were kept verbatim, and the two broken semantics were root-caused and fixed (below).

### Auto-fixed Issues

**2. [Rule 1 - Bug] A leftover `tracing_subscriber::fmt().try_init()` (TEMP DEBUG) in session_death_resets_all stole the process-wide subscriber slot — the stray-byte leg's observable-teardown assertion read an empty capture**
- **Found during:** Task 3 (full-file run: `control_hello_and_data_stream` failed at the stray-byte leg with an empty observed log)
- **Issue:** tracing allows exactly one global subscriber per process; the debug init (installed by whichever test ran first) won the slot, so `log_capture`'s writer was silently discared and the `yamux connection error` line the leg pins (provably emitted, visible on stdout) never reached the assertion buffer. A line the production drive task DID emit looked absent.
- **Fix:** removed the TEMP DEBUG init; hardened `log_capture` to PANIC on subscriber collision so this class of silent false-failure can never recur.
- **Files modified:** tests/mux_m1.rs
- **Verification:** `cargo test --offline --test mux_m1` 6/6 green; stray-byte leg 15/15 consecutive runs green.
- **Committed in:** 97b47fc (Task 3 commit)

**3. [Rule 1 - Bug] The death fixture's remote held inbound streams unread — zero wire traffic made the healthy remote indistinguishable from a corpse, so the injected 50 ms heartbeat declared death BEFORE the injector fired**
- **Found during:** Task 3 (`session_death_resets_all` panicked "death fixture remote closed prematurely" + the injector's send failed)
- **Issue:** The remote produced no inbound bytes (no pings until yamux's internal 10 s RTT sampler, no window updates without reads), so the local's 3 × 50 ms silence gate — correctly, per D-03/D-04 — tore the session down ~150 ms after the flows' writes credit-stalled, before `wait_until(written == 2)` could detonate the injector. The fixture's own sequencing, not the D-01 chain, was broken.
- **Fix:** the fixture remote now drains each inbound stream (`discard_inbound_stream`): reads replenish credit → window-update frames keep the local's inbound-freshness stamp young (D-05's any-traffic definition) until the injector — concurrently the flows' 1 MiB writes complete so both flows park mid-transfer in their read stage; the injector becomes the sole death cause and the 3-window deadline assertion measures the real D-01 latency.
- **Files modified:** tests/mux_m1.rs
- **Verification:** 15/15 consecutive green runs of the fixture; 6/6 full-suite runs green; assertion unchanged from the plan's wording (both flows Err(ConnectionReset), panic on Ok(0)/Ok(n), elapsed ≤ 3 × hb_interval + slack, session dead).
- **Committed in:** 97b47fc (Task 3 commit)

### Structural Notes (documented for transparency)

**4. [Discretion - Constant] t4 carries cap 3 + 768 KiB, not the plan body's literal `max_num_streams(2)` / 512 KiB** — the control stream occupies one cap slot, leaving cap 2 with only ONE data slot while the fixture needs two; and the ≥ 256 KiB × n window invariant requires ≥ 768 KiB at n = 3. Same profile convention as the Task-2 overflow leg. No assertion weakened: 2 MiB still far exceeds the budget, so the writer provably blocks.

**5. [Discretion - Structure] The death injector forgets the raw yamux `Connection` (which owns the dialed TcpStream)** rather than a bare `TcpStream` — byte-identical corpse semantics (no FIN, no RST, wire silence; process exit reaps the fd) with the RESEARCH Wave-0 injector's guarantee plus complete stream-state loss. Drain-task stream drops after death queue commands a connection that is never polled again, so nothing reaches the wire.

---

**Total deviations:** 2 auto-fixed (Rule 1 bugs) + 1 Pattern-C recovery note + 2 documented structural notes
**Impact on plan:** The recovery note is process-level (foreseen and user-approved at dispatch). Both auto-fixes repaired fixture-internal sequencing/observation defects — no assertion was weakened, no production code changed in Task 3, and the D-01/D-06/D-07 contract assertions match the plan text verbatim. The structural notes are faithful encodings of yamux 0.14.1's cap accounting and the RESEARCH injector semantics. No scope creep.

## Issues Encountered

- yamux 0.14.1's internal RTT sampler emits PINGs at most once per 10 s — irrelevant at production cadence (15 s drive-tick), but fatal to any fixture injecting sub-second heartbeats against a raw (non-production) remote; the drain-based health seam resolves it without touching production code or weakening the death assertions.
- `yamux::Stream` is not `Clone` in 0.14.1 — the drain design hands each inbound stream to exactly one sink task; verified against the vendored source.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Ready for 03-03: the plan's own fixtures (`stale_session_never_reaches_client` WR-06 gate proof, `heartbeat_dead_peer` MUX-04) consume the same session-pair/corpse scaffolding, and the shipped `SessionHandle::is_fresh`/`wait_death`/injectable `SessionConfig` surfaces are exactly the seams those fixtures need.
- MUX-02/MUX-03 PROBE ROWS stay flagged for human sign-off at verify time (no spec-level edge statements exist) — carried to the phase gate.
- CI (3-OS Actions) remains authoritative; local `cargo test --all-targets`, `clippy -D warnings`, and `fmt --check` are green on this host.

---

*Phase: 03-multiplexing-concurrency-m1*
*Completed: 2026-12-01*

## Self-Check: PASSED

- Key files verified on disk: tests/mux_m1.rs, src/local.rs (cap-gate latch `CAP-GATE-OK`: max_num_streams + `stream cap` INFO line), 03-02-SUMMARY.md — all FOUND.
- Task commits verified as ancestors of HEAD: f64e041 (T1), 244a495 (T2), 97b47fc (T3) — all FOUND. Measured commits against the ledger `gsd-plan-head-before-03-03-02` (b5a746f): 3; plan_head_after = 97b47fc20d694df4e80e7e5d4a38412a1f38a76a.
- Plan acceptance re-run (all six fixtures): `cargo test --offline --test mux_m1` → 6 passed, 0 failed; per-fixture Task-3 verify commands all PASS; stability loops: session_death_resets_all 15/15, control_hello_and_data_stream 15/15, full file 6/6.
- Swap-under invariant: tests/pump_m0.rs untouched (8/8 pump fixtures green inside the all-targets run).
- Phase done gate re-run: `cargo test --all-targets --offline` — 9/9 test targets `ok` (41 tests, 0 failed); `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --all -- --check` clean.
- Stub scan: no TODO/FIXME/debug remnants in tests/mux_m1.rs or src/local.rs; tracked working tree clean (only pre-existing untracked .planning/ui-reviews/, out of plan scope, left untouched).

