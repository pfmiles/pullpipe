---
phase: 03-multiplexing-concurrency-m1
plan: 03
subsystem: transport-mux
tags: [rust, tokio, yamux, tcp, mux, m1, heartbeat, stale-session, wr06, liveness, fixture, gate]

requires:
  - phase: 03-multiplexing-concurrency-m1
    plan: 01
    provides: "SessionHandle is_fresh/wait_death seams, the D-05 accept gate in serve (shipped 03-01, under proof here), injectable SessionConfig timings, drive-tick heartbeat + 3-miss inbound-freshness gate"
  - phase: 03-multiplexing-concurrency-m1
    plan: 02
    provides: "tests/mux_m1.rs session-pair factory, silent-death injector pattern (mem::forget corpse + drain-to-health), FixedResolver/echo harness, locked WR-06 miss-shape donor"

provides:
  - "WR-06/D-05 closed under fixture: stale_session_never_reaches_client — an expired-heartbeat session takes the D-02 miss path at the accept gate (Err(ConnectionReset) within READY_WAIT + 3 s slack, Ok(0) panics, serve loop survives) with ZERO accept-time probing; a fresh session serves byte-identically in the control leg"
  - "MUX-04 proven leg by leg: heartbeat_dead_peer — idle survival over > 4 silent heartbeat windows at the production 15 s cadence (yamux-native pings refresh the stamp) + bounded silent-death detection (3-miss gate poison-flags within 3 x hb_interval + slack) with the D-01 ConnectionReset chain"
  - "The phase gate: cargo test full suite, clippy -D warnings, fmt --check, and every proven Phase-2 invariant latch (NODELAY-HOME-OK, HELP-OK, EXAMPLE-LOCKSTEP-OK, CLI-SURFACE-OK) + the direct_m0/mux_m1 net (M1-NET-OK) regenerate green"
affects: [04-relay-pairing-crypto, phase-gate-verification]

actuals:
  tokens: 5625    # chars/4 over the realized diff (22.5k added chars in tests/mux_m1.rs); plan estimate 54000
  tasks: 3
  commits: 1
  plan_head_before: ad06d266f5bf0ea0672876b25fbb55a8f49d4985
  plan_head_after: b5ff127a30b964366faca9f91426ca4d1b407bdf

tech-stack:
  added: []
  patterns: [shared silent-death injector, deadline-polled death observation, production-cadence idle leg at the yamux ping-pacing bound, locked WR-06 assertion shape transposed to the session gate]

key-files:
  created: []
  modified:
    - tests/mux_m1.rs - the two final fixtures (stale_session_never_reaches_client, heartbeat_dead_peer), the shared spawn_silent_death_remote injector (03-02's corpse remote factored with identical panic-text semantics), session_death_resets_all re-rides the shared helper
    - src/local.rs - UNTOUCHED: the shipped 03-01 D-05 gate passed both fixtures as-is, so the only-if-defective tightening was not triggered (the files_modified listing covered the proof loop, not a guaranteed diff)

key-decisions:
  - "D-05 confirmed at execution checkpoint: heartbeat-window threshold, zero accept-time probing (WR-06 criterion) — the user selected d05-heartbeat-window-no-probe; the stale_session_never_reaches_client fixture holds the one-way door under proof, and accept-time probing remains structurally absent"
  - "heartbeat_dead_peer's idle leg runs at the PRODUCTION 15 s cadence: yamux 0.14.1's internal RTT sampler paces PINGs at one per 10 s (rtt.rs PING_INTERVAL + single-in-flight, verified against the vendored source), so sub-second heartbeat windows carry zero pings and cannot honestly demonstrate ping-refreshed idle survival — the fast injected 50 ms/150 ms profile is the death-leg/WR-06 profile, production pacing is the idle profile"
  - "The 03-02 corpse injector is now ONE shared helper (spawn_silent_death_remote): control hello, drain-to-health, mem::forget — session_death_resets_all re-rides it unchanged in structure and stays green, so the three death-class fixtures cannot drift"
  - "src/local.rs needs no tightening: the 03-01 gate (is_fresh single-atomic read + reset on the stale branch) passed the WR-06 fixture untouched — the plan's only-if-defective edit is not triggered"

patterns-established:
  - "Stale-accept proof: flow-in a live session -> injector kills the remote -> deadline-poll wait_death within 3 hb windows -> settle past dead_after -> seed the stale handle into the PRODUCTION serve -> locked direct_m0:426-450 assertion shape (2 s + READY_WAIT ceiling, Ok(0) panics) -> fresh-session control leg echoes byte-identically through the same serve loop"
  - "Idle survival at the pinned dependency's physics: 15 s windows + 10 s ping pacing => every silent window contains a refresh; > 4 full windows of zero data traffic survive with both is_alive and is_fresh asserted"

requirements-completed: [MUX-04]

coverage:
  - id: D1
    description: "WR-06/D-05 gate proof — an expired-heartbeat session can never reach a client: the stale accept takes the D-02 miss path (Err(ConnectionReset) within READY_WAIT + 3 s slack, Ok(0) panics, no bytes, serve loop survives) with zero accept-time probing; the fresh-session control leg serves a byte-identical echo immediately"
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 stale_session_never_reaches_client (tests/mux_m1.rs#stale_session_never_reaches_client)"
        status: pass
    human_judgment: false
  - id: D2
    description: "MUX-04 liveness — idle survival over > 4 silent heartbeat windows (production 15 s cadence, pings refresh the stamp) and bounded silent-death detection (3-miss gate poison-flags within 3 x hb_interval + slack; every flow thereafter Err(ConnectionReset))"
    requirement: MUX-04
    verification:
      - kind: integration
        ref: "cargo test --test mux_m1 heartbeat_dead_peer (tests/mux_m1.rs#heartbeat_dead_peer idle + death legs)"
        status: pass
    human_judgment: true
    rationale: "Fixture-proven green, but the plan's Flagged Assumptions table keeps the MUX-04 PROBE ROW unresolved (no spec-level edge statement exists for MUX-04) — flagged for human sign-off at verify time per the plan"
  - id: D3
    description: "Phase gate — full local suite green (SUITE-GREEN), CI-parity lint line (LINT-OK), and every proven Phase-2 invariant latch regenerates verbatim: NODELAY-HOME-OK, HELP-OK, EXAMPLE-LOCKSTEP-OK, CLI-SURFACE-OK, plus the direct_m0 five-fixture chain + full mux_m1 (M1-NET-OK)"
    verification:
      - kind: other
        ref: "cargo test && echo SUITE-GREEN; cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check && echo LINT-OK; NODELAY/HELP/EXAMPLE/CLI-SURFACE/M1-NET latch chains (03-03-PLAN.md Task 3)"
        status: pass
    human_judgment: true
    rationale: "All latches green on this macOS dev host; the 3-OS GitHub Actions matrix remains the authoritative runner for the spawn-class suites (the locked local-red/CI-green contract) and runs on push, which is the user's action — recorded locally, deferred to CI for the full matrix"

duration: 12 min
completed: 2026-12-01
status: complete
---

# Phase 3 Plan 3: Heartbeat, stale-session kill (WR-06), and the phase gate

**The WR-06 one-way door is fixture-held and the phase closes green: `stale_session_never_reaches_client` proves an expired-heartbeat session takes the D-02 miss path at the accept gate (ConnectionReset within READY_WAIT + 3 s slack, Ok(0) panics, zero accept-time probing) while a fresh session serves byte-identically; `heartbeat_dead_peer` proves idle survival over > 4 silent heartbeat windows and bounded 3-miss silent-death detection with the D-01 ConnectionReset chain; the full phase gate — suite, lint/fmt parity, and every proven Phase-2 invariant latch — regenerates green.**

## Performance

- **Duration:** 12 min
- **Started:** 2026-12-01T16:19:46Z
- **Completed:** 2026-12-01T16:32:05Z
- **Tasks:** 3 (1 checkpoint:decision resumed + 2 executed)
- **Files modified:** 1 (tests/mux_m1.rs; src/local.rs untouched — the 03-01 gate passed as-is)

## Accomplishments

- **Task 1 — D-05 door confirmed (no commit):** the user's checkpoint answer selected `d05-heartbeat-window-no-probe` — at accept time a session is served only if fresh within `SESSION_DEAD_AFTER` (any-direction traffic or ping refreshed the shared stamp); otherwise the accept takes the D-02 miss path. ZERO accept-time probing of any kind, exactly the locked WR-06 criterion, recorded here and in STATE.md.
- **Task 2a — WR-06 fixture (`b5ff127`):** `stale_session_never_reaches_client` rides the injected 50 ms/150 ms profile: a live session flows-in real traffic, the injector kills the remote silently (mem::forget corpse — no FIN/RST), `wait_death` resolves within 3 heartbeat windows + slack, a settle sleep carries the stamp past the full dead_after window, and then the production `serve` path — seeded with the stale session — resets the client in the locked direct_m0:426-450 shape: `Err(ConnectionReset)` within `READY_WAIT + 3 s` slack, `Ok(0)` PANICS, unexpected bytes panic, the serve loop survives. The control leg proves freshness sanity: an established, un-killed session serves a byte-identical echo immediately through the same gate (freshness never falsely rejected). The gate itself is the single-atomic-read `is_fresh` stamp — the fixture passes against src/local.rs UNEDITED, so the plan's only-if-defective tightening was not triggered, and no accept-time probe exists anywhere in the path.
- **Task 2b — MUX-04 fixture (`b5ff127`):** `heartbeat_dead_peer` runs leg by leg. Idle leg: a session pair at the production 15 s cadence exchanges zero data for > 4 full heartbeat windows (65 s) and survives — both sessions `is_alive()` and `is_fresh()` — yamux's native ping/pong traffic refreshes the inbound-freshness stamp over total silence (D-03/D-04). Death leg: at 50 ms/150 ms the injector kills a flow-bearing remote; the 3-miss inbound-freshness gate poison-flags the session within 3 × hb_interval + slack (≈ dead_after + slack, deadline-polled via `wait_death`), the parked flow's next poll errors `ConnectionReset` (never Ok(0)), and `open_stream` refuses with `ConnectionReset` — the D-01 chain re-affirmed. Stability: 5/5 stale-fixture runs, 3/3 heartbeat-fixture runs, 8/8 full-file runs.
- **Shared injector, one truth:** the 03-02 corpse remote is factored into `spawn_silent_death_remote(name, dialed, cfg)` (control hello, drain-to-health until the signal, `mem::forget` conn + control custody) with the 03-02 panic-text semantics preserved; `session_death_resets_all` re-rides it and re-verifies green — the three death-class fixtures can no longer drift.
- **Task 3 — phase gate green (verification-only, no commit):** `cargo test` full local suite green (`SUITE-GREEN`; lib 6, cli_surface 5, direct_m0 7, mux_m1 8, profile 2, pump_m0 4, security_policy 5 — the pump_m0 suite untouched at the M1 seams); `cargo clippy --all-targets -- -D warnings` + `cargo fmt --all -- --check` clean (`LINT-OK`); every proven Phase-2 invariant regenerates verbatim: `NODELAY-HOME-OK` (set_nodelay single home = src/pump.rs), `HELP-OK` (`--dial-timeout` + `[default: 10]`), `EXAMPLE-LOCKSTEP-OK` (the D-11 example byte-locked in cli.rs + cli_surface.rs), `CLI-SURFACE-OK` (help_per_role, dial_timeout_parse, dial_timeout_binding), and `M1-NET-OK` (the five direct_m0 fixtures + the full 8-fixture mux_m1 file). No suite weakened, no cfg branches, no skips; the 3-OS Actions matrix stays the authoritative runner per the locked local-red/CI-green contract.

## Task Commits

Each task was committed atomically:

1. **Task 1: D-05 implementation shape decision** - no commit (code-less checkpoint:decision; user selected `d05-heartbeat-window-no-probe`)
2. **Task 2: WR-06 + MUX-04 proof — stale-session gate + idle/death heartbeat fixtures** - `b5ff127` (test)
3. **Task 3: Phase gate** - no commit (verification-only task, zero file changes; the gate latching is recorded above and committed with the plan metadata)

**Plan metadata:** docs commit recorded after SUMMARY write (this file).

## Files Created/Modified

- `tests/mux_m1.rs` - gained the two locked fixtures: `stale_session_never_reaches_client` (WR-06 stale-gate proof with the locked miss-path assertion shape + fresh-session control leg) and `heartbeat_dead_peer` (production-cadence idle-survival leg + injected fast death leg); added the shared `spawn_silent_death_remote` injector; `session_death_resets_all` now re-rides the shared helper (structure and assertions unchanged). Module doc updated to the MUX-01..04/WR-06 scope.
- `src/local.rs` - NOT EDITED. The shipped 03-01 D-05 gate region (the stale ⇒ miss-path branch and its stamp read) passed both fixtures untouched — the plan's "tighten only if defective" instruction is satisfied by the absence of a defect.

## Decisions Made

- **D-05 confirmed (execution checkpoint):** heartbeat-window threshold at accept, zero accept-time probing — the user's `d05-heartbeat-window-no-probe` answer; the WR-06 fixture now holds the one-way door under machine proof.
- **Idle leg at production cadence:** yamux 0.14.1's `rtt.rs` paces PINGs at exactly one per 10 s (PING_INTERVAL + single-in-flight, verified in the vendored source) — the pinned dependency's physics, not an injectable constant. Sub-second windows carry zero pings, so the idle leg runs the production membrane (15 s window / 45 s dead) where every silent window contains a refresh; the fast 50 ms/150 ms profile serves the death leg and the WR-06 fixture, which are heartbeat-detection proofs, not ping-survival proofs.
- **One corpse injector:** `spawn_silent_death_remote` is the single home of the silent-death remote (control hello → drain-to-health → mem::forget), consumed by all three death-class fixtures with the 03-02 semantics intact.
- **Gate passes untouched:** no src/local.rs edit — only-if-defective tightening does not fire against a gate that holds the locked assertion under the failure injection.

## Deviations from Plan

None - plan executed exactly as written.

### Structural notes (documented for transparency, not deviations)

**1. [Discretion - Timing profile] The idle leg's "injected timing" is the production 15 s cadence, not milliseconds.** The plan's millisecond-injection requirement targets the WR-06 fixture ("constant injectable, never real 45 s") and is fully honored there (50 ms/150 ms). The idle-survival leg's refreshers are yamux-native pings, and yamux 0.14.1 hardcodes their pacing at one per 10 s (verified `rtt.rs`: `Waiting { next: now + PING_INTERVAL }` after each pong, `AwaitingPong` single-in-flight) — no `SessionConfig` can touch it. A sub-second window would therefore contain zero refreshes and the honest gate would (correctly) declare the healthy session dead; production cadence is the only injectable profile that proves the D-03/D-04 claim the leg exists for. Fixture runtime consequence: ~65 s idle leg, accepted against VALIDATION.md's recorded slow-gate budget.

**2. [Discretion - Task 3 commit] The phase-gate task produced zero file changes and gets no task commit** — same handling as Task 1's code-less decision (the 03-01 precedent). Every gate latch ran and is recorded here; the plan's measured-commit count is the Task-2 commit plus the metadata commit.

## Issues Encountered

- yamux 0.14.1's 10 s ping pacing (first surfaced in 03-02 for the raw-remote health seam) is a hard bound on how fast "idle survival via pings" can be proven — resolved by pacing the idle leg at the production membrane rather than weakening the proof with synthetic traffic.
- Refactoring the proven `session_death_resets_all` onto the shared injector helper was re-verified in the full-file run (8/8 green, including the death fixture's exact assertions).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 3's four requirements (MUX-01..04) and the folded WR-06 are all fixture-proven; the phase gate regenerates green locally and the 3-OS CI matrix on push is the authoritative cross-platform confirmation.
- MUX-02/MUX-03/MUX-04 PROBE ROWS stay flagged for human sign-off at verify time (no spec-level edge statements exist) — carried to the phase verify.
- Ready for Phase 4 (relay + pairing + crypto + reconnect): the heartbeat's two guarantees (idle survival, bounded death detection) and the WR-06 stale-accept kill are exactly the liveness substrate Phase 4's reconnect machinery consumes; T6/RELY-03 stay Phase 4 per the locked phase boundary.

---

*Phase: 03-multiplexing-concurrency-m1*
*Completed: 2026-12-01*

## Self-Check: PASSED

- Key files verified on disk: `tests/mux_m1.rs` (both new fixtures by locked name: `stale_session_never_reaches_client`, `heartbeat_dead_peer` — 2/2), `03-03-SUMMARY.md` — FOUND; the only plan-file change is tests/mux_m1.rs (src/local.rs untouched by design).
- Task commits verified as ancestors of HEAD: `b5ff127` (Task 2) — FOUND. Measured commits against the ledger `gsd-plan-head-before-03-03-03` (ad06d266f): 1 task commit; plan_head_after = b5ff127a30b964366faca9f91426ca4d1b407bdf.
- Plan acceptance re-run (Task-2 verify): `cargo test --test mux_m1 stale_session_never_reaches_client -- --nocapture` → 1 passed; `cargo test --test mux_m1 heartbeat_dead_peer -- --nocapture` → 1 passed; `cargo test --test mux_m1` → 8 passed, 0 failed. Stability loops: stale fixture 5/5, heartbeat fixture 3/3, full file 3/3.
- Task-3 gate re-run, all latches regenerated verbatim: `SUITE-GREEN` (cargo test — all targets ok: lib 6, cli_surface 5, direct_m0 7, mux_m1 8, profile 2, pump_m0 4, security_policy 5, doc-tests ok), `LINT-OK` (clippy --all-targets -- -D warnings + fmt --all -- --check), `NODELAY-HOME-OK` (set_nodelay single home: src/pump.rs), `HELP-OK`, `EXAMPLE-LOCKSTEP-OK`, `CLI-SURFACE-OK`, `M1-NET-OK` (five direct_m0 fixtures + full mux_m1 8/8).
- Stub scan: no TODO/FIXME/placeholder/debug remnants in the changed file; threat scan: no new security-relevant surface (test-only fixture code; T-3-07/T-3-08 mitigations proven by the fixtures themselves). Tracked working tree clean; only the pre-existing untracked `.planning/ui-reviews/` (out of scope, untouched) plus this SUMMARY await commit.
