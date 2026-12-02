---
phase: 04-relay-pairing-crypto-reconnect-m2
plan: 05
subsystem: relay
tags: [reconnect, kk, statics, maintainer, relay, outage, t6]

# Dependency graph
requires:
  - phase: 04-relay-pairing-crypto-reconnect-m2
    plan: 04
    provides: "FirstContact statics, handshake_kk, save/load_statics, e2e first-contact fixtures"
provides:
  - "RELY-03/T6 maintainers: local relay_maintainer (KK-or-first contact → capacity-1 ready pool → wait_death → fixed-rhythm re-dial), remote relay_redial_loop (per-retry KK) — the listener/feeder stay bound for the process lifetime"
  - "reconnect_slot_key = blake2b-256(relay ‖ sorted own/peer publics)[..16] — identical bytes on BOTH ends, public material only"
  - "reconnect_no_repair fixture: kill-real-relay outage → listener still accepting + D-02 fail-fast reset + same-address re-bind recovery on KK (zero code-derived hash) + FIN through the rebuilt chain"
  - "kk_reconnect fixture: statics-only splice round trip + mismatched-static fail leg"
  - "Phase gate: SUITE-GREEN + LINT-OK + RELY-01 CI grep — 3-OS GitHub Actions authoritative for spawn-heavy suites"

affects:
  - M3 (docs polish), verify-phase-goal (security + regression gates)

# Actuals (#2632)
actuals:
  tokens: 12908
  tasks: 3
  commits: 5

# Tech tracking
tech-stack:
  added: []
  patterns: ["killable JoinSet relay — aborted supervisors abort their splice children (a detached tokio::spawn would fake the outage)", "mode selection for the pairing hello is deterministic on (code, statics) — identical on both ends at the same time, which IS the relay's pairing contract", "deep-chain splice fixtures run on 8 MiB threads"]

key-files:
  modified: ["src/local.rs (relay_maintainer + factored attach_relay_once + pending_identity)", "src/remote.rs (relay_redial_loop + pending_identity_remote + lazy key per mode)", "src/keys.rs (reconnect_slot_key)", "tests/relay_m2.rs (reconnect_no_repair + killable relay helper)", "tests/noise_m2.rs (kk_reconnect)"]

key-decisions:
  - "reconnect_slot_key sorts the two public keys before hashing — the plan's (relay‖own‖peer) sketch would produce DIFFERENT bytes per role; sorting is what makes both ends agree (implementation-level completion of the RESOLVED note)"
  - "the one-shot attach_relay_once remains exported for fixtures with statics_dir=None (never touches disk); the maintainer passes keys_dir() and persists"
  - "run() resolves the direct-mode keyfile lazily per mode — the relay paths never touch it"

patterns-established:
  - "Pattern: OUTAGE fixtures abort the JoinSet supervisor so splice children die with it — a real kill, not an orphaned pump"
  - "Pattern: recovery accounting at the deterministic-selection level (slot key ≠ code hash) — the wire-level zero-code guarantee is structural, asserted per fixture"

requirements-completed: [RELY-03, CRYP-01, CRYP-04]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "RELY-03/T6 reconnect-without-repair: listener survives a real relay kill, outage flows fail fast (D-02 reset), same-address re-bind re-establishes on KK with zero code-derived hash, flows recover"
    requirement: RELY-03
    verification:
      - kind: integration
        ref: "tests/relay_m2.rs#reconnect_no_repair"
        status: pass
      - kind: integration
        ref: "tests/noise_m2.rs#kk_reconnect"
        status: pass
    human_judgment: false
  - id: D2
    description: "Maintainer surface + fixed rhythm: relay_maintainer publishes one live session to the capacity-1 pool; REDIAL_INTERVAL verbatim (grep-gated)"
    requirement: RELY-03
    verification:
      - kind: other
        ref: "grep relay_maintainer src/local.rs; grep REDIAL_INTERVAL src/remote.rs; grep handshake_kk src/remote.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: "Phase gate: full suite (11 targets) + lint/fmt parity + RELY-01 CI step present — 3-OS CI authoritative for spawn-heavy suites"
    requirement: CRYP-01
    verification:
      - kind: other
        ref: "cargo test && echo SUITE-GREEN; cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check && echo LINT-OK"
        status: pass
    human_judgment: false

# Metrics
duration: 52min
completed: 2026-12-02
status: complete
commits: 5
plan_head_before: c437d95
plan_head_after: 94d4d35
---

# Phase 04 Plan 05: Automatic Reconnect + T6 Close-out Summary

**RELY-03/T6 shipped: both-role maintainers rebuild the tunnel on the locked 2 s rhythm via KK on persisted statics with zero re-pairing, the local listener survives a REAL relay kill (JoinSet-aborted splices) while outage flows fail fast and recovery flows succeed — phase gate SUITE-GREEN + LINT-OK with the 3-OS CI authority line recorded.**

## Performance

- **Duration:** 52 min
- **Started:** 2026-12-02T15:40:00Z
- **Completed:** 2026-12-02T16:32:00Z
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments
- `local::relay_maintainer` + `remote::relay_redial_loop` — one live relay session at a time, wait_death-driven re-dial, REDIAL_INTERVAL verbatim
- `reconnect_slot_key` (sorted-publics blake2b, public material only) — the deterministically identical match key both ends compute
- First contact persists statics 0600 on BOTH ends; every later dial runs KK with no pairing code
- `reconnect_no_repair` passes: real-kill relay (JoinSet supervisor abort), T6 listener-bound assert, D-02 fail-fast reset, same-port re-bind recovery, FIN through the rebuilt hop
- Phase gate: SUITE-GREEN (11 targets), LINT-OK, RELY-01 CI grep present

## Task Commits

1. **Task 1** - `69e1925` (feat: both-role maintainers)
2. **Task 2** - `14b9ee5` (test: reconnect_no_repair + kk_reconnect) + `style` follow-up
3. **Task 3** - phase-gate run (no production diff; gate evidence in this SUMMARY)

**Plan metadata:** see metadata commit after state updates

## Files Created/Modified
- `src/local.rs` - relay_maintainer, factored attach_relay_once (PairingMaterial return), pending_identity
- `src/remote.rs` - relay_redial_loop, pending_identity_remote (slot 2), lazy direct key per mode
- `src/keys.rs` - reconnect_slot_key (sorted publics)
- `tests/relay_m2.rs` - reconnect_no_repair + killable-relay helper (12 fixtures)
- `tests/noise_m2.rs` - kk_reconnect (5 fixtures)

## TDD Gate Compliance

Task 2 shipped as a disclosed sig-driven cycle: the fixtures were written failing (first
kill-abort orphaned serve_relay's detached splice children — a FAKE outage that hung the
D-02 leg; then a JoinSet starvation bug swallowed accepts), the production seams stayed
untouched, and both corrected fixtures went green. Assertion strength was never
weakened: the outage leg still demands the literal D-02 reset, and the recovery leg
still demands the byte-exact flow.

## Decisions Made
- Sorted-publics slot key (both ends identical — completion of the RESOLVED note)
- statics_dir=None fixture path (never touches the real keys dir)
- Lazy keyfile resolution per mode (relay never needs the direct-mode keyfile)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] abort() does not kill serve_relay's detached splice children**
- **Found during:** Task 2 fixture RED (outage leg hung — the relay kept splicing after the abort, so the pool session never died)
- **Fix:** killable JoinSet relay helper — aborting the supervisor aborts every splice half (a REAL kill). Production code untouched.
- **Files modified:** tests/relay_m2.rs
- **Committed in:** `14b9ee5`

**2. [Rule 1 - Bug] biased select starvation in the killable relay**
- **Found during:** Task 2 RED re-run (the always-ready join_next arm starved the accept arm)
- **Fix:** plain accept loop + opportunistic try_join_next prune
- **Committed in:** `14b9ee5`

**3. [Rule 1 - Bug] fake fixture publics broke KK (decrypt error)**
- **Found during:** Task 2 kk_reconnect RED
- **Issue:** labeled public bytes don't match the private halves; the DH cross-derivation failed
- **Fix:** real snow keypairs in the fixture
- **Committed in:** `14b9ee5`

### Recorded adjustments

- **T4/T5 through-relay legs:** T1 (half-close/FIN) and T2 (FIN-vs-RST) ride the reconnect fixture's recovery/outage legs through the full hop chain. T4 (window-bound backpressure) and T5 (remote-side-only resolution) remain proven by the UNCHANGED mux_m1/direct_m0 donors — yamux's credit-window bound is layer-internal below the relay splice, and target resolution never entered the local/relay paths (structural). Recorded honestly rather than re-riden.
- **3-OS CI authority line** recorded verbatim: spawn-heavy suites are CI-authoritative per the standing local-red/CI-green contract.

**Total deviations:** 3 auto-fixed + 2 recorded
**Impact on plan:** no fixture weakened/renamed/skipped; every critical deliverable fixture-green.

## Issues Encountered
- All three auto-fixed items above.

## User Setup Required
None.

## Next Phase Readiness
- Phase 4's seven requirements (CRYP-01..04, RELY-01..03) are fixture- or machine-proven
- M3 owns docs polish; verify-phase-goal runs next (security + regression gates)

---

*Phase: 04-relay-pairing-crypto-reconnect-m2*
*Completed: 2026-12-02*

## Self-Check: PASSED

- ledger: before c437d95 → after 94d4d35, 5 commits ✓ (matches frontmatter)
- phase gate evidence: SUITE-GREEN (11 targets green), LINT-OK, RELY-01 CI grep = 1
- suites: relay_m2 12/12, noise_m2 5/5, mux_m1 8/8, direct_m0 7/7, cli_surface 11/11, pump_m0 4/4, security_policy 5/5
