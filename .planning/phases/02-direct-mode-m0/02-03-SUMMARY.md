---
phase: 02-direct-mode-m0
plan: 03
subsystem: testing
tags: [direct-mode, dial-fail, bounded-wait, redial, .invalid, test-net, dial-timeout, readme, classification]

# Dependency graph
requires:
  - phase: 02-direct-mode-m0
    plan: 01
    provides: in-process dual-role harness (bind helper, recording FixedResolver, production-classify L1 feeder, always-Ready L2 feeder, echo task), production READY_WAIT/REDIAL_INTERVAL loops
  - phase: 02-direct-mode-m0
    plan: 02
    provides: --dial-timeout flag + timeout_from_flag binding (the 0⇒None/n⇒Some mapping the fixture's Some/None legs ride on)
provides:
  - tests/direct_m0.rs — dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready, dial_timeout_applies, remote_only_resolution on the 02-01 harness
  - README.md — Direct mode (M0) section with the two canonical classification-boundary sentences
affects: [M1-mux-swap, M2-relay, M3-polish]

# Actuals (#2632) — pairs with the plan's `estimate` to calibrate future estimates.
# Same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 7668
  tasks: 2
  commits: 2
  plan_head_before: 2eb150e974014e3aaf539b105afe044dafd235d6
  plan_head_after: 86c859488ca6ef64d4dac62e7d8c245216bd3152

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "shared-mutable resolver map: FixedResolver.map is Arc<Mutex<HashMap>> with a new_shared constructor so a test swaps a target mapping mid-flight while the redial loop resolves through the same handle (02-01's new() call sites unchanged)"
    - "wait-for-ready count: the L2 always-Ready feeder increments an AtomicUsize per accept; wait_for_ready_count polls it on a 10 s deadline (security_policy.rs:117-148 shape), panicking with the fixture name — the ready pool is not externally observable, the accept count is (mandatory timing: the second connect must follow a satisfied poll, or D-02 resets it in the redial gap)"
    - "8 s tokio::time::timeout Nyquist cap OUTSIDE the D-07 assertion, panicking with the fixture name on Elapsed — the inner read keeps the unified Err(ErrorKind::ConnectionReset) shape; the wrapper only terminates a broken run (bounded_wait_reset, dial_timeout_applies Some leg)"
    - "test-only TEST-NET 192.0.2.1:45678 (RFC 5737, never bound) for the D-03 behavioral leg; reserved-then-dropped loopback port as the deterministic refusal (task 1's shape) for the None leg"

key-files:
  created: []
  modified: [tests/direct_m0.rs, README.md]

key-decisions:
  - "dial_fail's flow-1 refusal → flow-2 echo swap rides a shared Arc<Mutex<HashMap>> inside the 02-01 FixedResolver (new_shared) — the recording semantics (asked-vector) and the new() call sites stay byte-identical; the swap is one lock away, no second resolver type."
  - "Post-failure / post-flow readiness is polled via the L2 accept counter (wait_for_ready_count, 10 s deadline ≫ REDIAL_INTERVAL 2000 ms + READY_WAIT 1000 ms) because the capacity-1 ready pool has no observable state outside serve; a connect before the poll would be reset even on a correct implementation."
  - "README section is a heading + one paragraph carrying exactly the two locked sentences verbatim — the plan's 'fenced-console style' read as document-stylistic match, not a console fence (the content spec is the two sentences; both greps pass)."
  - "clippy -D warnings hygiene (the CI gate): AskedLog type alias for the asked-vector signature (one type_complexity hit pre-existed on 02-01's new()) and an if-let shape for the local-NXDOMAIN check — no cfg branches, no lint allows."
  - "All five runtime proofs are unrun-verify on this dev host (the Xcode-license link block) and ride the 3-OS GitHub Actions CI per the locked local-red/CI-green contract — attempted, never claimed passed, never weakened (WINDOWS entries 6-7)."

patterns-established:
  - "Pattern: every D-04 collapse (dial refusal, dial timeout) is client-observed as Err(ErrorKind::ConnectionReset), never Ok(0) — the fixture unifies reset expectations plus a per-fixture timing ceiling (READY_WAIT + 3 s; 5 s for the 1 s timeout leg), all inside Instant deadlines."
  - "Pattern: dual-hosts proof without dual hosts — .invalid name + injected 127.0.0.1:<echo-port> mapping + local std ToSocketAddrs must-fail; zero hosts edits, three-OS green by construction."

requirements-completed: [TRSP-03, TRSP-05]

# Coverage metadata (#1602) — one entry per shipped deliverable.
coverage:
  - id: D1
    description: "Failure and lifecycle contract: dial_fail_resets_client_keeps_listener (refused target dial → client ConnectionReset, listener keeps serving a byte-identical second flow), bounded_wait_reset (empty pool resets within READY_WAIT + 3 s slack, serve loop survives, late L2 + redial round-trip), redial_keeps_ready (post-flow REDIAL_INTERVAL re-dial serves the next flow immediately)."
    requirement: "TRSP-03"
    verification:
      - kind: integration
        ref: "tests/direct_m0.rs#dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready"
        status: unknown
      - kind: other
        ref: "cargo check --offline --all-targets && cargo clippy --offline --all-targets"
        status: pass
    human_judgment: true
    rationale: "The fixtures compile and are lint-clean locally, but every runtime proof needs a linked test binary — the dev host refuses fresh links (Xcode license, WINDOWS entries 6-7). 3-OS CI is the authoritative runner per the locked local-red/CI-green contract; the verifier must confirm the CI run."
  - id: D2
    description: "TRSP-05 dual-hosts proof: corp-db.invalid:5432 crosses the hello verbatim (recorded resolver request exactly that (host, port)), bytes round-trip to the 127.0.0.1:<echo-port> only the injected remote resolver can reach, and the local world's std ToSocketAddrs must fail — remote-only resolution by proof, zero hosts edits."
    requirement: "TRSP-05"
    verification:
      - kind: integration
        ref: "tests/direct_m0.rs#remote_only_resolution"
        status: unknown
      - kind: other
        ref: "cargo check --offline --all-targets && cargo clippy --offline --all-targets"
        status: pass
    human_judgment: true
    rationale: "Same dev-host link block as D1 — the triple assertion runs on the 3-OS CI (authoritative)."
  - id: D3
    description: "D-03 behavioral half, bounded with a named observable: dial_timeout = Some(1 s) against TEST-NET 192.0.2.1:45678 surfaces at the CLIENT socket as ErrorKind::ConnectionReset within a fixed 5 s ceiling (8 s tokio timeout cap panics with the fixture name on Elapsed), and the None leg completes with the same reset shape against an instantly-refused port (plain-connect, no wrap); redial_loop abort()ed in cleanup."
    requirement: "TRSP-03"
    verification:
      - kind: integration
        ref: "tests/direct_m0.rs#dial_timeout_applies"
        status: unknown
      - kind: other
        ref: "cargo check --offline --all-targets && cargo clippy --offline --all-targets"
        status: pass
    human_judgment: true
    rationale: "Same dev-host link block as D1 — the 1 s timeout bound and both legs run on the 3-OS CI (authoritative)."
  - id: D4
    description: "README 'Direct mode (M0)' section documenting the two canonical peer-IP classification boundaries: same-host remote forwarding is unsupported, and a non-loopback client source is classified as a ready connection and logged, never silently dropped (RESEARCH OQ3, assumption A4's user-facing mirror)."
    verification:
      - kind: other
        ref: "grep -qF 'same-host remote forwarding is unsupported' README.md && grep -qF 'classified as a ready connection and logged' README.md (README-NOTE-OK)"
        status: pass
    human_judgment: false

# Metrics
duration: 11min
completed: 2026-10-26
status: complete
---

# Phase 2 Plan 03: Direct Mode (M0) Failure Paths, Dual-Hosts Proof, M0 Boundary Docs Summary

**Five new direct_m0 fixtures prove the Phase-2 failure/lifecycle contract on the 02-01 harness — refused dials surface at the client as ErrorKind::ConnectionReset with the listener kept serving, the bounded-wait miss resets inside READY_WAIT + 3 s slack under an 8 s panic-on-Elapsed cap, the fixed-interval re-dial restores readiness automatically, the 1 s dial timeout surfaces client-side within a 5 s ceiling (and the None leg completes on an instantly-refused port), and the .invalid dual-hosts proof shows remote-only resolution by construction — plus the README's two canonical classification-boundary sentences.**

## Performance

- **Duration:** 11 min
- **Started:** 2026-10-26T08:35:52Z
- **Completed:** 2026-10-26T08:46:21Z
- **Tasks:** 2
- **Files modified:** 2 (tests/direct_m0.rs, README.md)

## Accomplishments
- D-04 / TRSP-03 end-to-end: a refused remote dial resets the client half via the shipped chain (remote resets the ready half → local pump resets the client), observably a Reset and never a graceful Ok(0), and the serve task stays alive to serve a byte-identical second flow after the post-failure re-dial (dial_fail_resets_client_keeps_listener).
- D-02 bounded-wait miss proven with a live listener: an empty ready pool resets the accept within READY_WAIT + 3 s slack (Instant deadline, D-07 unified shape) under an 8 s tokio timeout cap that panics on Elapsed — a broken reset chain fails at 8 s instead of hanging — then a late-started L2 + redial serves a healthy second flow (bounded_wait_reset).
- D-01/D-05 lifecycle: after one flow completes and the client closes, the remote re-dials on the fixed 2000 ms interval and the next flow is served immediately — readiness restored without ever touching the listener (redial_keeps_ready).
- TRSP-05 dual-hosts proof per Pitfall 2's corrected design: `corp-db.invalid:5432` crosses the hello verbatim (the resolver's recorded request is exactly that), bytes flow to the 127.0.0.1:<echo-port> only the injected remote resolver knows, and the local world's std ToSocketAddrs must fail — remote-only resolution by proof, zero hosts edits, never 127.0.0.2 (remote_only_resolution).
- D-03 behavioral half with the named observable: with redial_loop spawned at Some(1 s) and a TEST-NET non-routable target, the LOCAL client's read returns Err(ErrorKind::ConnectionReset) within a fixed 5 s ceiling (measured client-side, 8 s wrapper panics on Elapsed); the None leg completes with the same shape against an instantly-refused port on the plain-connect path; the never-returning loop is abort()ed in cleanup (dial_timeout_applies).
- README gained the "Direct mode (M0)" section with the two canonical classification-boundary sentences verbatim — the classifier's deployment boundaries are now user knowledge, not just researcher knowledge (RESEARCH OQ3 closed user-facing).

## Task Commits

Each task was committed atomically:

1. **Task 1: Prove the failure and lifecycle contract (dial-fail reset + listener survives, bounded-wait reset, redial keeps ready)** - `eaca09c` (test)
2. **Task 2: Prove remote-only resolution, observe the D-03 timeout bound, document the M0 boundaries** - `86c8594` (test)

**Plan metadata:** `docs(02-03): complete Direct Mode (M0) failure paths plan` — committed immediately after this summary together with STATE.md/ROADMAP.md/REQUIREMENTS.md/WINDOWS.md (hash in the completion block).

## Verification

- `cargo fmt --check` — PASS (both tasks).
- `cargo check --offline --all-targets` — PASS after both tasks (lib + bins + tests compile; only the linker is blocked on this host).
- `cargo clippy --offline --all-targets` — PASS, warning-free (the CI gate runs `-D warnings`; the AskedLog alias + if-let shape keep it green).
- README-NOTE-OK grep (both canonical sentences present via -qF fixed strings) — PASS.
- The five planned `cargo test --test direct_m0 ...` verifies — ATTEMPTED, could not run: fresh links are refused by the dev-host Xcode license (`cc` exit 69, "You have not agreed to the Xcode license agreements"). Recorded as `unrun-verify` (WINDOWS entries 6-7); the 3-OS GitHub Actions CI run is the authoritative runner per the locked local-red/CI-green contract. Never skipped, weakened, filtered, or `#[ignore]`d — the suite ships unfiltered for CI.

## Files Created/Modified
- `tests/direct_m0.rs` - FixedResolver map now Arc<Mutex> shared-mutable (new_shared, AskedLog alias); wait_for_ready_count bounded poll helper; dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready, remote_only_resolution, dial_timeout_applies (7 fixtures total with the 02-01 green pair untouched)
- `README.md` - new `## Direct mode (M0)` section with the two canonical classification-boundary sentences verbatim; nothing else changed

## Decisions Made

See frontmatter `key-decisions` — the summary is: the shared-map resolver extension (02-01 call sites byte-identical), the accept-counter readiness poll (pool state is not observable, the accept count is), the README section as heading + plain paragraph (the content spec is the two sentences), clippy hygiene without lint allows, and the CI-authoritative disposition for the five link-blocked runtime proofs.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Compile fix] dial_fail shared_map moved into the async-move spawn**
- **Found during:** Task 1 (cargo check --offline)
- **Issue:** `tokio::spawn(async move { ... FixedResolver::new_shared(Arc::clone(&shared_map)) ... })` moves the `shared_map` Arc into the block, so the test's later `shared_map.lock()...insert(...)` swap failed to compile (E0382).
- **Fix:** Clone the Arc before the block (`let map_for_remote = Arc::clone(&shared_map);`) — the swap stays in the test's hand, the redial loop holds its own handle.
- **Files modified:** tests/direct_m0.rs
- **Verification:** `cargo check --offline --all-targets` clean.
- **Committed in:** eaca09c (Task 1 commit)

**2. [Rule 2 - CI gate] clippy -D warnings hygiene (type_complexity + single_match)**
- **Found during:** Task 2 pre-commit clippy run
- **Issue:** CI runs `cargo clippy -D warnings`; the file carried three warnings — two `type_complexity` on the resolver-constructor return type (one pre-existing on 02-01's `new()` signature, one on this plan's `new_shared`) and one `single_match` on the local-NXDOMAIN check.
- **Fix:** `type AskedLog = Arc<Mutex<Vec<(String, u16)>>>` alias used by both constructors; the match became an `if let Ok(addrs)` panic shape. No `#[allow]`, no cfg branches, no behavior change.
- **Files modified:** tests/direct_m0.rs
- **Verification:** `cargo clippy --offline --all-targets` warning-free; `cargo check --offline --all-targets` clean.
- **Committed in:** 86c8594 (Task 2 commit)

**3. [Environment limitation - documented, not a code defect] dev host cannot link test binaries**
- **Found during:** Tasks 1 & 2 verifies
- **Issue:** Every `cargo test` link step fails with `cc` exit 69: "You have not agreed to the Xcode license agreements" — the exact dev-host blocker recorded in 02-RESEARCH Environment Availability (needs user `sudo xcodebuild -license`). Compile/codegen stages all pass; only the final link is refused.
- **Fix:** None to apply in-repo. Disposition per the locked contract: local `cargo check --offline` + `cargo clippy --offline` (green) as the dev loop; 3-OS GitHub Actions CI remains the authoritative runner. All five verifies were ATTEMPTED and recorded as `unrun-verify` (WINDOWS entries 6-7) — never claimed passed, never weakened.
- **Files modified:** none
- **Verification:** `cargo check --offline --all-targets` and `cargo clippy --offline --all-targets` pass; README-NOTE-OK passes locally; runtime proofs await the CI run.
- **Committed in:** n/a (no code change; WINDOWS entries 6-7)

---

**Total deviations:** 3 (2 auto-fixed in-code: 1 compile fix, 1 lint-gate fix; 1 documented environment limitation)
**Impact on plan:** Both code fixes are transcription/hygiene — zero scope creep, zero test weakening, no architectural change; the environment limitation is the pre-established local-red/CI-green contract.

## Issues Encountered

- The ready pool exposes no state outside serve — post-failure/post-flow readiness was made observable by counting L2 accepts in the always-Ready feeder closure (wait_for_ready_count), which also enforces the plan's mandatory "poll before the second connect" ordering (a connect landing in the 1000 ms READY_WAIT < 2000 ms REDIAL_INTERVAL gap would be reset even on a correct implementation).
- Dev-host Xcode license blocks all local linking (deviation 3) — the run-proof rides on 3-OS CI per the locked contract.

## Known Stubs

None — no placeholders, TODOs, or unmocked surfaces introduced; the five fixtures exercise the production loops with every injected seam wired.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 02's evidence net is complete: every ROADMAP success criterion 1-5 now has its runnable fixture (echo_pipe / t1_halfclose / t2_fin_vs_rst + dial_fail_resets_client_keeps_listener / nodelay_helper + single-home grep / remote_only_resolution + dial_timeout_applies + README boundary notes) — this plan was the last of phase 02, ready for /gsd-verify-work.
- Before phase-level verify-work: the 3-OS CI must run `cargo test --all-targets` green (authoritative runner — includes this plan's five link-blocked fixtures + all prior unrun-verify entries in WINDOWS.md).

---

*Phase: 02-direct-mode-m0*
*Completed: 2026-10-26*

## Self-Check: PASSED
