---
phase: 02-direct-mode-m0
verified: 2026-12-02T09:12:51Z
status: passed
score: 15/15 must-haves verified
covered_files: [".planning/phases/02-direct-mode-m0/02-01-PLAN.md", ".planning/phases/02-direct-mode-m0/02-01-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-02-PLAN.md", ".planning/phases/02-direct-mode-m0/02-02-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-03-PLAN.md", ".planning/phases/02-direct-mode-m0/02-03-SUMMARY.md", "Cargo.toml", "README.md", "src/cli.rs", "src/config.rs", "src/hello.rs", "src/lib.rs", "src/local.rs", "src/main.rs", "src/policy.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "src/session.rs", "tests/cli_surface.rs", "tests/direct_m0.rs", "tests/pump_m0.rs"]
covered_digest: "v4:sha256:ea224ec2a281bb1152602762a6c81cbbeefbf45e5befa42f13c34da288e933c9"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 15/15
  gaps_closed:
    - "WR-07 (resolver.resolve() unbounded) — closed in tree by commit 9de82c4: the resolve await is now wrapped in tokio::time::timeout(resolve_budget) with resolve_budget = dial_timeout.unwrap_or(READY_OP_TIMEOUT) (src/remote.rs:124-147). Judged D-03-compliant: 02-CONTEXT.md:67 places the D-09 resolver seam 'on the remote dial path … carrying the --dial-timeout (D-03)', and the locked 02-02-SUMMARY.md:154 contract reads 'n wraps [the target dial] in tokio::time::timeout(n)' — the resolve is part of dialing the target. TRSP-05 dual-hosts proof and the D-03 behavioral/binding truths re-verified green below."
    - "IN-03 (target-stage failures double-reported + resolve failure mislabeled) — closed by the same commit: the three arm-local INFO lines are removed, so every failed attempt logs exactly the one D-05 line in redial_loop (src/remote.rs:62), whose anyhow context chain carries the target string and reason (D-04 'one actionable line' restored)."
    - "IN-04 (error-arm close line fabricated '0 → 0 bytes' after real traffic) — closed: the D-06 close line now branches on CloseReason (src/remote.rs:174-190) — Graceful keeps the byte accounting, error closes name the reason only (no fabricated counts)."
    - "IN-06 (RST leg's peek return count never asserted) — closed: tests/pump_m0.rs:147-153 now pins assert_eq!(n, 1) on the MSG_PEEK result before the linger-0 close. t2_fin_vs_rst passes with the hardened assert locally (this pass) and on the 3-OS CI matrix."
    - "CI-hygiene review findings (WR-01/02/03, open against .github/workflows/ci.yml — outside the covered set) — disposed by b2ca0ba (pin checkout/rust-toolchain/rust-cache to SHAs), c4fc3d0 (dtolnay stable-branch pin for rust-toolchain.toml autodetect) and bd6e048 (restore `rustup target add` — WR-03 closed as a false-positive: the run it was 'redundant' on is the one that went green once restored)."
    - "Fresh 3-OS CI evidence on the post-cleanup tree — the staleness that triggered the first refresh. The previous report's CI verdict was run 46562297424 at head eca7885, before the fix commits landed. The authoritative run on the current tree is 46575291786 at headSha bd6e048 (== local HEAD; working tree over tracked files identical): conclusion success, all four jobs green (check ubuntu/macos/windows + musl-static), verified first-hand."
    - "Stale-refresh route coverage window (#4682/#5118/#4623 stale refresh) closed: 30 commits landed after the prior pass (bd6e048..HEAD, the whole Phase-3 M1 execution), touching six covered files — Cargo.toml, src/lib.rs, src/local.rs, src/pump.rs, src/remote.rs, tests/direct_m0.rs — plus creating src/hello.rs and src/session.rs (the M1 seams those files now wire). Both new modules were added to this pass's covered set and read in full; every one of the prior report's 15 must-have truths and its 2 standing advisory rows was re-verified against the current tree at the M1 seams. No truth dropped, no new scope invented."
    - "WR-06 (stale pooled ready connection) — the prior gaps_remaining deferral is now DISCHARGED by the completed Phase 3 (today's ROADMAP: Phase 3 Complete, 2026-12-02). The M1 serve loop gained the accept-time freshness gate (src/local.rs:184 'stale session at accept (no traffic within the heartbeat window); reset accept …' named WR-06 in situ), SessionHandle::is_fresh is a single atomic read (src/session.rs:248, zero accept-time probing), the 15 s × 3 heartbeat death membrane backs it (HEARTBEAT_INTERVAL/HEARTBEAT_MISSES/SESSION_DEAD_AFTER, src/session.rs:35/37/39), a deterministic fixture locks it (tests/mux_m1.rs:1508 stale_session_never_reaches_client — green in this session's suite), and the tracker moved to .planning/todos/completed/phase-03-wr06-stale-ready-pool.md (commit 9382d8e). The advisory row below is re-validated as superseded (documentation-only carry)."
    - "IN-05 (legacy numeric-shorthand hosts) + the 02-REVIEW-DISPOSITION ledger note — dispositioned, never phase-2 blanks: IN-05's user deferral (02-UAT.md test 5, skipped, 2026-12-01: all five M0-hardening findings deferred to a later milestone) still stands after the M1 edits — src/cli.rs has an empty diffstat in bd6e048..HEAD, so the parse surface is byte-identical, and the same TargetAddr::parse_str now also gates the M1 data hello (src/hello.rs:97) and the remote re-parse (src/remote.rs:144), so the M1 edits neither introduced nor removed it. It remains an advisory row below (re-validated), never a must-have gap; the user's disposition ledger rows are preserved as-is. gaps_remaining therefore reads []."
    - "Behavioral-evidence refresh on the merged tree (first refresh pass): the full suite ran green on this host immediately before that dispatch (SUITE-GREEN), and 11 individually named fixtures (all 7 direct_m0 + t1_halfclose + t2_fin_vs_rst + dial_timeout_binding) each passed 1/1 on that tree."
    - "Post-close regression found by ubuntu CI 46841511274 (heartbeat_dead_peer false-death at 65 s) re-verified FIXED by 43c292f; CI 46845518994 4/4 green"
  gaps_remaining: []
  regressions: []
advisory:
  - finding: "WR-06 — Stale pooled ready connection: under M0 the remote's 15 s READY_OP_TIMEOUT hello-read abandonment left a dead socket parked in the capacity-1 pool; the first client after an idle ≥15 s got a spurious, silent ConnectionReset while the remote was healthy and re-dialing (02-REVIEW.md). Carried from the prior pass; RE-VALIDATED AGAINST TODAY'S TREE: SUPERSEDED (documentation-only carry, not applied — overrides_applied stays 0)."
    category: architectural
    reason: "Addressed in-tree by the completed Phase 3 (2026-12-02): the M1 serve loop gates every accept on session freshness (src/local.rs:184 the gate call, :187 the named WR-06 line — local.rs diffstat empty since the prior pass), backed by the liveness membrane (src/session.rs:35/37/39 HEARTBEAT_INTERVAL 15 s × HEARTBEAT_MISSES 3 = SESSION_DEAD_AFTER 45 s — the three constants are byte-identical through commit 43c292f; single-atomic-read is_fresh at src/session.rs:248) and behaviorally locked by tests/mux_m1.rs::stale_session_never_reaches_client (green on the fix tree via CI 46845518994's full-suite 3-OS run, plus this pass's local heartbeat fixture); the phase-3 tracker sits at .planning/todos/completed/phase-03-wr06-stale-ready-pool.md. Kept verbatim as the prior pass recorded it, with this supersession noted — never silently deleted."
    evidence_status: "superseded by Phase 3 (in-tree gate + deterministic fixture + completed tracker); prior status was 'no deterministic failing artifact (review reasoning only)'"
  - finding: "IN-05 — Legacy numeric-shorthand hosts (2130706433:5432, 127.1:5432, 0:5432) still parse and resolve via inet_aton semantics to loopback/unspecified addresses — the residual half of CR-01's typo surface the CR-01 fix explicitly left optional. Carried from the prior pass; RE-VALIDATED AGAINST TODAY'S TREE: still true, still advisory."
    category: security
    reason: "src/cli.rs has an empty diffstat since the prior pass (git diff 57e9f69..43c292f over src/cli.rs is empty), so TargetAddr::parse_str's acceptance surface is unchanged (definition at src/cli.rs:17, value_parser gate sites :98/:116 untouched); the same parser governs the M1 data hello (src/hello.rs:97) and the remote re-parse (src/remote.rs:144), both unchanged this window. No failing named test exists. The user's 2026-12-01 deferral to a later milestone stands (02-UAT.md test 5: all five M0-hardening findings deferred); today's ROADMAP Phase 4/5 goals do not claim hostname-shorthand hardening, so no later-phase tracker exists yet — informational only, no verdict impact."
    evidence_status: "none provided (review's getaddrinfo observation; no failing named test); re-validated structurally this pass, unchanged"
---

# Phase 2: Direct Mode (M0) Verification Report

**Phase Goal:** Users can transparently map a remote TCP service onto a local `127.0.0.1` port in direct mode with full TCP semantic fidelity — bidirectional pump, T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote-side per-dial resolution. The pump built here is reused unchanged by every later phase; the listener is decoupled from connection/tunnel lifetime and dial failures fail the local accept fast (T6 groundwork now, so reconnect never forces a restructure).
**Verified:** 2026-12-02T09:12:51Z
**Status:** passed
**Re-verification:** Yes — SECOND stale-refresh re-verification this session (resume-at-gates stale-refresh route, #4682/#5118/#4623). The previous report (2026-12-02T07:46:26Z, status passed, 15/15, digest `v4:sha256:ae30b7e5…`) went stale because ONE covered file changed after that pass: `src/session.rs` — commit 43c292f, `fix(03): heartbeat liveness counts elapsed silent windows after drain-first poll (Skip + window-width) — ubuntu CI stall false-death`. The prior report's exact 15-truth truth set is reused verbatim (none dropped, no new scope), re-verified against the current tree (HEAD `43c292f67121d3286b427fa3ddda0055c84e7196`, branch `main`, clean working tree), and the fingerprint recomputed through the CLI (`v4:sha256:ea224ec2…`).

**MVP-mode note (advisory, phase-1 precedent):** ROADMAP.md marks this phase `mode: mvp`; the ROADMAP goal is not a valid user-story shape, so per the recorded phase-1 direction standard goal-backward verification applies against the ROADMAP goal + its 5 success criteria. No verdict impact.

**What changed since the previous report (the one stale file):**

| File | Delta (previous pass → 43c292f) | Phase-2 verdict this pass |
|------|---------------------------------|---------------------------|
| `src/session.rs` | +66/−25 in the drive task's liveness bookkeeping only | VERIFIED — no phase-2 contract lives on the changed lines; see the fix analysis below |

**Root cause and fix (commit 43c292f, confirmed by reading the diff in full):** ubuntu CI run 46841511274 went red on `mux_m1::heartbeat_dead_peer` — the idle leg read `is_alive()==false` at 65 s. The tokio `interval` default `MissedTickBehavior::Burst` re-fires a catch-up tick for every deadline a runtime stall skipped before the runtime returns to the task; each catch-up tick judged a "miss" before the peer's already-buffered inbound pings were drained, fabricating three silent windows on a healthy session. The fix is exactly three changes, all inside the liveness bookkeeping: (1) `hb.set_missed_tick_behavior(MissedTickBehavior::Skip)` (src/session.rs:549) — one evaluation per real silence; (2) a drain-first `poll_fn(...).now_or_never()` of `poll_next_inbound` in the tick branch (:562-573), flushed through the shared `on_inbound` helper so queued pings refresh the stamp before the window is judged; (3) `misses += age/hb_interval` — the measured elapsed windows, not the evaluation count (:582-587). The shared `on_inbound` helper (:483-513) is a semantics-preserving refactor of the select arm that was there: same bounded-registry reserve-or-reset-INFO (Shared Pattern 7), same D-01 poison-on-yamux-EOF/error with byte-identical message text — the select arm now just calls it (:604-608). **The locked D-03/D-04 liveness semantics are deliberately unchanged:** HEARTBEAT_INTERVAL 15 s (:35), HEARTBEAT_MISSES 3 (:37), SESSION_DEAD_AFTER 45 s (:39) — all byte-identical — and 3 full silent windows of real wire silence still poison at ≈45 s. No pump/hello/local/remote wiring, no dial/resolve code, no SessionStream triage, no stream teardown was touched (the whole diff is the region around the drive loop, lines ~475-610).

**Particular checks for the changed file (dispatched contract):** (a) tests/direct_m0.rs 7 fixtures + tests/pump_m0.rs 4 fixtures pass on the fix tree — CI run 46845518994 (head 43c292f) is success on all four jobs (ubuntu/macOS/windows check + musl-static), which includes direct_m0 7/7 and pump_m0 4/4 on all three OSes; cited, not re-run. Enumerated locally this pass: 7/7 and 4/4; four representative single named runs green (see spot-checks). (b) The fix touches only the drive loop's liveness bookkeeping — no pump/hello/local/remote wiring change (per-file diff above; pump.rs/local.rs/remote.rs/hello.rs all diffstat-empty since the prior pass). (c) T5/T6 anchors in src/remote.rs and src/local.rs are untouched by 43c292f (both files diffstat-empty; dial/resolve grep single-module re-confirmed this pass).

**Regression gate context (recorded):** fresh behavioral evidence this pass, per the dispatch contract — the local full `cargo test` passed green after 43c292f (recorded by the dispatcher, not re-run here), and GitHub Actions run 46845518994 (head 43c292f) is green on all four jobs. This pass additionally ran five individually named fixtures plus enumeration — see Behavioral Spot-Checks. The dev host still cannot link release/static binaries (Xcode license, historical exit 69), so CI remains authoritative for any link/build claim — no claim here weakens or re-extends that contract beyond the cited runs.

## Goal Achievement

All 15 must-have truths re-verified green on the current tree (HEAD 43c292f, the fix tree). The single changed file's delta is judged contract-preserving per the D-01 swap-under: it corrects *when* liveness is evaluated and *how* misses are counted, while every phase-2-shipped observable — byte pipes, per-direction half-close, FIN≠RST, NODELAY single-home, remote-only resolution, bounded-wait reset, automatic readiness, D-03 timeouts, singleton routing, and the surviving listener — is unchanged by it and re-proven this pass (CI 46845518994 3-OS full-suite green on the fix tree; 5 single named fixtures green locally including the fix's own fixture).

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | TRSP-01 (SC1): client on local 127.0.0.1 round-trips payload byte-identically through accept → hello → ready → remote dial → pump | ✓ VERIFIED | `direct_m0::echo_pipe ... ok` this pass (single named run, 0.03 s) on the fix tree — the byte-identity path (classify → client channel → freshness-gated session take → open_stream → write_data_hello → read_data_hello → injected resolve → dial → generic pump) rides the drive task this commit touches, and it is green. CI 46845518994 proves the identical fixture on all three OSes. |
| 2 | TRSP-02 (SC2): half-close per direction; one side's EOF never kills the reverse flow | ✓ VERIFIED | `pump_m0::t1_halfclose ... ok` this pass (single named run). `copy_bidirectional` splice unchanged (pump.rs:81); pump.rs diffstat empty since the prior pass. Green in CI 46845518994 on 3 OSes. |
| 3 | TRSP-03 (SC3): graceful close reads Ok(0) while a socket2-forced RST reads ErrorKind::ConnectionReset, one portable shape | ✓ VERIFIED | `pump_m0::t2_fin_vs_rst ... ok` this pass with the hardened IN-06 assert in place (`assert_eq!(n, 1, ...)` at tests/pump_m0.rs:153 — unchanged file). D-07 shape intact, no cfg branches (disabled/cfg scan over the three test files: 0 matches this pass). `set_linger` still lives only in pump.rs:35. |
| 4 | TRSP-04 (SC4): TCP_NODELAY on every socket of every hop via one grep-checkable helper | ✓ VERIFIED | `grep -rn set_nodelay src/` this pass: exactly `src/pump.rs:27`. Every accepted and dialed socket still passes through `configure_tcp`; the session layer's own accepted physical socket keeps its configure at src/session.rs:667 (accept_ready, :662 — line moved from :626 by the +39-line helper insertion, body unchanged). CI green on 3 OSes includes nodelay_helper. |
| 5 | TRSP-05 (SC5a): target resolves + dials remote-side ONLY, dual-hosts proven with zero hosts edits | ✓ VERIFIED | CI 46845518994 green includes `remote_only_resolution` on all three OSes; the single-module dial grep is re-run this pass: all `lookup_host`/`TcpStream::connect` hits are in src/remote.rs only (:34 doc, :39, :88, :165, :172) — session.rs's 43c292f delta introduces none. The WR-07 timeout wrap (remote.rs:148-163) unchanged. |
| 6 | TRSP-05 (SC5b): a failed remote dial fails the local accept fast (client reset) while the listener keeps serving | ✓ VERIFIED | CI 46845518994 green includes `dial_fail_resets_client_keeps_listener` on all three OSes. The D-04 chain through the mux — setup_flow failure → stream dropped without poll_close → yamux RST → pump's unchanged error branch resets the client half (pump.rs:87-90) — is untouched by the commit (no stream-teardown code in the diff). |
| 7 | D-02: empty ready pool → accept reset after READY_WAIT (1000 ms) + one INFO line, serve loop survives | ✓ VERIFIED | CI 46845518994 green includes `bounded_wait_reset` on 3 OSes; the miss path (local.rs:230-233) and READY_WAIT constant are untouched this window (local.rs diffstat empty). |
| 8 | D-01/D-05: after a flow ends the remote re-dials on the fixed 2000 ms interval and the next flow is served without a wait | ✓ VERIFIED | CI 46845518994 green includes `redial_keeps_ready` on 3 OSes; REDIAL_INTERVAL 2 s (remote.rs:45) and the single D-05 failure line (:67) untouched this window. |
| 9 | D-03 behavioral half: Some(1 s) timeout surfaces client-side as ConnectionReset within a 5 s ceiling; None leg same shape on instant refusal | ✓ VERIFIED | CI 46845518994 green includes `dial_timeout_applies` on 3 OSes. The driver (remote.rs:164-176 timeout/plain arms) is untouched this window. |
| 10 | D-03 binding: `timeout_from_flag(secs)` → 0⇒None / n⇒Some(Duration::from_secs(n)), fed into redial_loop from run() | ✓ VERIFIED | `cli_surface::dial_timeout_binding ... ok` this pass (single named run). `timeout_from_flag` unchanged at src/remote.rs:223-229 — remote.rs diffstat empty since the prior pass. |
| 11 | CLI contract: `remote --help` names `--dial-timeout` + `[default: 10]`; `abc`/`-1` exit 2 naming the flag; remote-only | ✓ VERIFIED | src/cli.rs and tests/cli_surface.rs diffstat-empty since the prior pass; exactly ONE `pub dial_timeout` declaration (grep count = 1, :126). cli_surface 5/5 green in CI 46845518994 (incl. the CR-01 lock). |
| 12 | D-11 byte-identity: shipped after_help remote examples carry the flag, byte-identical to the REMOTE_EXAMPLE const | ✓ VERIFIED | Both files byte-unchanged this window; the 2:1 lockstep grep stands (2 × src/cli.rs + 1 × tests const). CI green. |
| 13 | SINGLE-ACCEPT ROUTING: one classify loop routes both kinds to terminating handlers, no unhandled accept branch; production Client branch fixture-covered | ✓ VERIFIED | CI 46845518994 green includes `production_client_routing` on 3 OSes; local.rs classify/feeder untouched this window (diffstat empty). |
| 14 | D-01/D-05/D-09 topology: capacity-1 ready pool, peer-IP classifier as pub fn + injectable param, channel(1) client handoff, fixed 2000 ms redial, RPITIT TargetResolver seam, dial code in no other module | ✓ VERIFIED | All anchors untouched this window (local.rs/remote.rs diffstat empty); single-module dial/resolve grep re-run this pass (truth 5). |
| 15 | M0 boundary docs: README carries the two canonical classification sentences | ✓ VERIFIED | `grep` this pass: both sentences verbatim on README.md:44. README diffstat empty since the prior pass. |

**Score:** 15/15 truths verified (15 ✓ VERIFIED; 0 PRESENT_BEHAVIOR_UNVERIFIED; 0 FAILED; 0 overrides). No coincidental-reliance flags: the fixtures' mandatory waits-for-session poll ordering and the Pattern-4 L2/ FixedResolver substitutions are unchanged this window (declared precondition, not fixture-only coincidence).

### WR-07 scrutiny (carried forward — still valid, untouched this window)

`src/remote.rs` diffstat empty since the prior pass, so the WR-07 resolution (timeout-bound resolve inside `setup_flow`, :148-163) and both of its judgments carry over unchanged: clipping a slow-but-legit DNS resolution under a short `--dial-timeout` does not falsify TRSP-05 (the seam sits only on the remote dial path, and the dual-hosts fixture proves remote-only resolution), and D-03 truth 9 stays holding (`dial_timeout_applies` green in CI 46845518994 on all three OSes). Nothing in 43c292f touches any of it.

### Prohibitions (must-NOT checks — 02-01-PLAN frontmatter, judgment-tier; RESOLVED BY THE USER)

The fix commit adds no log payload path: the moved `on_inbound` message strings are byte-identical to the ones they replaced ("stream registry full/closed; reset inbound stream", "yamux connection error — session dead", "yamux connection closed — session dead") and log peer labels/reasons only. Re-check of the whole changed region this pass finds no payload bytes on any log path, so the prior dispositions carry unchanged:

| # | Requirement | Statement (abridged) | Disposition |
|---|-------------|---------------------|-------------|
| P1 | TRSP-01 privacy | MUST NOT write payload bytes into any log/diagnostic channel | **NOT VIOLATED — user-signed 2026-12-01 (02-UAT.md test 4); the 43c292f delta adds no log line and no payload path** |
| P2 | TRSP-05 privacy | Hello MUST carry exactly [version][length][target string] | **NOT VIOLATED — user-signed; src/hello.rs untouched this window** |
| P3 | TRSP-05 transparency | MUST NOT silently park/drop any unclassified connection | **NOT VIOLATED — user-signed; classify total over IpAddr, both arms terminating with named INFO lines — all untouched this window** |

### Required Artifacts

`gsd_run query verify.artifacts` re-run this pass (repo cwd): **02-02 3/3 all_passed, exit 0; 02-03 2/2 all_passed, exit 0; 02-01 3/4** with the identical engine false negative every prior pass documented — "Missing export: pub fn write_hello / read_hello / pump" on src/pump.rs — all three exist as `pub async fn` (src/pump.rs:76 pump, :118 write_hello, :145 read_hello; proved live by the compiling-and-passing pump_m0 target that imports each). Verified by full read, not by the matcher.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml` | socket2 `=0.6.5` main dep + tokio `time,sync` features | ✓ VERIFIED | Diffstat empty this window; engine passed; phase-2 cells byte-identical. |
| `src/lib.rs` | `pub mod pump;` registered | ✓ VERIFIED | Diffstat empty; intact (:7). |
| `src/pump.rs` | Single home of TCP truth | ✓ VERIFIED | Diffstat empty; configure_tcp :27 (only nodelay site), reset :34 (only SO_LINGER touch :35), pump :76, codec :118-165. t1 + t2 green this pass. |
| `src/local.rs` | classifier, single-accept feeder, bounded-wait serve, capacity-1 pool | ✓ VERIFIED | Diffstat empty; WR-06 freshness gate in situ (:184 call, :187 named line), READY_WAIT 1000 ms, miss path :230-233. |
| `src/remote.rs` | TargetResolver seam, GetAddrInfo, redial_loop, timeout plumbing, D-04 resets | ✓ VERIFIED | Diffstat empty; all anchors as prior pass (lookup_host :39, REDIAL_INTERVAL :45, READY_OP_TIMEOUT :54, D-05 line :67, WR-07 wrap :148-163, D-03 arms :164-176, timeout_from_flag :223). |
| `src/hello.rs` | M1 data-hello codec — the M0 hello frame shape re-encoded | ✓ VERIFIED | Diffstat empty; WR-01 gate verbatim at :58-74; parse_str gate at :97. |
| `src/session.rs` | Durable yamux session layer | ✓ VERIFIED | Re-read this pass (872 lines): THE ONE changed file. Fix region (:483-617) analyzed above — liveness bookkeeping only; constants :35/:37/:39 byte-identical; `on_inbound` helper is a verbatim-semantics refactor; SessionStream triage (:337-433), teardown (:474), accept_ready (:662, configure :667), establish (:761) all outside the diff. No dial/resolve code (grep). The fix's own fixture passes: `mux_m1::heartbeat_dead_peer` 1/1 (65.12 s) this host. |
| `src/cli.rs` | RemoteArgs.dial_timeout flag surface + CR-01 empty-host rejection | ✓ VERIFIED | Diffstat empty; anchors re-grepped (empty-host guard :38, D-11 lockstep :65/:81, single declaration :123-126). |
| `src/relay.rs` | relay untouched seam; no nodelay literal | ✓ VERIFIED | No `set_nodelay` literal anywhere outside pump.rs (grep this pass). |
| `src/config.rs` / `src/main.rs` / `src/policy.rs` | Phase-1 surfaces — regression-untouched | ✓ VERIFIED | All diffstat-empty this window. |
| `tests/direct_m0.rs` | 7 fixtures on the production harness | ✓ VERIFIED | Enumerated this pass: 7/7 listed (echo_pipe, production_client_routing, remote_only_resolution, bounded_wait_reset, dial_timeout_applies, redial_keeps_ready, dial_fail_resets_client_keeps_listener); echo_pipe 1/1 this host; all 7 green on 3 OSes in CI 46845518994. |
| `tests/pump_m0.rs` | t1_halfclose, t2_fin_vs_rst, hello_roundtrip, nodelay_helper | ✓ VERIFIED | Enumerated this pass: 4/4 listed; t1 + t2 1/1 this host (IN-06 assert at :153 in place); all 4 green on 3 OSes in CI 46845518994. |
| `tests/cli_surface.rs` | help/usage/parse/binding + CR-01 lock | ✓ VERIFIED | Diffstat empty; dial_timeout_binding 1/1 this host; 5/5 green in CI 46845518994. |
| `README.md` | Direct mode (M0) section, two canonical sentences | ✓ VERIFIED | Diffstat empty; line 44 carries both sentences verbatim (grep this pass). |

No MISSING, no STUB, no ORPHANED artifacts.

### Key Link Verification

`gsd_run query verify.key-links` re-run this pass: all three plans still return `all_verified: false` (02-01 1/5, 02-02 0/3, 02-03 0/3), and every failure detail is again the **plan-syntax false negative** — "Source file not found (from: must be a relative file path…)" because the plans write `from:` with parenthetical components. Identical across all passes (the Cargo.toml link verifies). The manual trace of all 11 links stands, re-confirmed this pass against the current tree; no link traverses the changed drive-loop region (the session seams they cross — accept_ready, establish, stream teardown, SessionStream triage — are all outside the 43c292f diff):

- local.rs feeder → local.rs serve (client channel(1) handoff) — ✓ WIRED (local.rs:55-100 → 157-236)
- local.rs serve → pump.rs pump (session take → open_stream → data hello → pump; non-Graceful D-04 line inside the task) — ✓ WIRED
- remote.rs redial_loop → pump.rs pump (session control handshake → WR-07-bounded resolve → D-03-wrapped target dial → pump over the stream adapter; per-stream failure RSTs only that stream) — ✓ WIRED (remote.rs:81-201)
- pump.rs write_hello → read_hello (3-byte versioned frame, validate-before-allocate) — ✓ WIRED (pump.rs:118-139 → 145-165)
- Cargo.toml → local.rs/remote.rs (tokio time+sync, socket2) — ✓ WIRED (engine-verified, unchanged)
- cli.rs RemoteArgs → remote.rs run (timeout_from_flag → redial_loop) — ✓ WIRED
- remote.rs timeout wrap → pump.rs reset (D-04 chain at M1 seams) — ✓ WIRED (remote.rs:164-176 → session.rs teardown → pump.rs:87-90; dial_timeout_applies green in CI 46845518994)
- tests REMOTE_EXAMPLE → cli.rs after_help (D-11 byte-identity) — ✓ WIRED
- tests/direct_m0.rs injected resolver → remote.rs redial_loop (recording seam) — ✓ WIRED
- tests/direct_m0.rs L2 feeder → local.rs feeder/serve — ✓ WIRED
- README.md Direct-mode section → local.rs classify rule — ✓ WIRED

No NOT_WIRED, no PARTIAL.

### Data-Flow Trace (Level 4)

**N/A** — transport/CLI crate: no UI rendering, no API routes. Traced data is socket payload bytes (byte-identical by contract, never inspected — prohibition P1) and CLI/log strings, verified at string-copy level (truths 12, 15) and byte-identity level (truths 1, 5, 6, 8).

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| The fix's own fixture (changed-file behavior proof) | `cargo test --test mux_m1 mux_m1::heartbeat_dead_peer -- --exact` | 1/1 passed in 65.12 s — healthy idle session survives past the 65 s mark that was false-death in ubuntu CI 46841511274 | ✓ PASS |
| direct_m0 fixture enumeration | `cargo test --test direct_m0 -- --list` | 7 tests listed (all 7 prior names) | ✓ PASS |
| pump_m0 fixture enumeration | `cargo test --test pump_m0 -- --list` | 4 tests listed (all 4 prior names) | ✓ PASS |
| TRSP-01 byte pipe | `cargo test --test direct_m0 direct_m0::echo_pipe -- --exact` | 1/1 passed in 0.03 s | ✓ PASS |
| TRSP-02 half-close | `cargo test --test pump_m0 pump_m0::t1_halfclose -- --exact` | 1/1 passed | ✓ PASS |
| TRSP-03 FIN vs RST (hardened IN-06 assert) | `cargo test --test pump_m0 pump_m0::t2_fin_vs_rst -- --exact` | 1/1 passed | ✓ PASS |
| D-03 binding levers | `cargo test --test cli_surface cli_surface::dial_timeout_binding -- --exact` | 1/1 passed | ✓ PASS |
| Full-suite 3-OS authority (fix tree) | GitHub Actions run 46845518994, head 43c292f | conclusion success, all four jobs green (ubuntu/macOS/windows check + musl-static); includes direct_m0 7/7 and pump_m0 4/4 on all three OSes | ✓ PASS (cited) |
| Local full-suite (fix tree, recorded) | full `cargo test` on this host after 43c292f (dispatcher-recorded, not re-run) | green | ✓ PASS (recorded) |
| NODELAY single-home grep | `grep -rn set_nodelay src/` | exactly `src/pump.rs:27` | ✓ PASS |
| Dial-code single-module grep | `grep -rn 'TcpStream::connect\|lookup_host' src/` | all hits in src/remote.rs only (:34 doc, :39, :88, :165, :172) — session.rs holds none after the fix | ✓ PASS |
| Flag single-declaration + D-11 lockstep | `grep -c 'pub dial_timeout' src/cli.rs` | 1 declaration | ✓ PASS |
| README-NOTE-OK | grep both canonical sentences | both present (README.md:44) | ✓ PASS |
| Debt-marker gate (changed file) | `grep -nE 'TBD|FIXME|XXX' src/session.rs` | 0 matches | ✓ PASS |
| Disabled/skipped-test scan | grep for `#[ignore]`/skip/`cfg(` in the 3 test files | 0 disabled, 0 cfg branches (D-07 intact) | ✓ PASS |

**Step 7b discipline:** the full workspace suite was NOT run by this pass — the dispatcher-recorded local full-suite green and CI 46845518994 are cited once each as behavioral evidence (per the dispatch contract, never re-run). Exactly five single named fixtures ran this pass (heartbeat_dead_peer, echo_pipe, t1_halfclose, t2_fin_vs_rst, dial_timeout_binding) plus enumeration of both phase-2 suites — never filtered full-suite re-runs per truth.

### Probe Execution

**N/A** — no phase-declared or conventional `scripts/*/tests/probe-*.sh` probes exist (unchanged from prior passes; none in PLAN/SUMMARY, none on disk).

### Requirements Coverage

Union of PLAN frontmatter `requirements:` = {TRSP-01..05}; REQUIREMENTS.md maps exactly those five to Phase 2 (all `[x]`, all Complete — re-grepped this pass; the file itself untouched per the standing rule). **Orphaned IDs: none in either direction.**

| Requirement | Source Plans | Description | Status | Evidence |
| ----------- | ------------ | ----------- | ------ | -------- |
| TRSP-01 | 02-01 | Local bind + per-accept remote dial + bidirectional concurrent copy | ✓ SATISFIED | Truth 1 ✓ (echo_pipe 1/1 this pass + CI 46845518994 3-OS). |
| TRSP-02 | 02-01 | Half-close per direction; one side's EOF never kills the reverse flow | ✓ SATISFIED | Truth 2 ✓ (t1_halfclose 1/1 this pass + CI 3-OS). |
| TRSP-03 | 02-01/02-02/02-03 | FIN vs RST observably distinct; dial-timeout bounds + surfaces as client reset | ✓ SATISFIED (behavior complete) | Truths 3, 6, 9, 10, 11 — t2 1/1 with the IN-06 hardening; D-04 chain green at mux seams; D-03 binding levers green. |
| TRSP-04 | 02-01 | TCP_NODELAY on every hop socket via one helper | ✓ SATISFIED | Truth 4 ✓ (single-home grep; session layer configures its own accepted socket at session.rs:667). |
| TRSP-05 | 02-01/02-02/02-03 | Target resolves/dials remote-side only; dual-hosts proof | ✓ SATISFIED | Truths 5, 6 ✓ (CI 3-OS green; single-module dial grep this pass; WR-07 judgment carried). |

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/direct_m0.rs | TRSP-01/03/05, D-02/D-03/D-04/D-05 | 7 | 0 | no | Behavioral (byte-identity, ErrorKind::ConnectionReset, Instant ceilings, exactly-1-physical-dial) | PASS (7/7 listed this pass; echo_pipe 1/1 locally; 7/7 green in CI 46845518994) |
| tests/pump_m0.rs | TRSP-02/03/04 | 4 | 0 | no | Behavioral (Ok(0) vs ConnectionReset, value asserts, IN-06 peek-count pin) | PASS (4/4 listed; t1 + t2 1/1 locally; 4/4 on 3-OS CI) |
| tests/cli_surface.rs | TRSP-03/05, D-03, CR-01 | 5 | 0 | no | Behavioral (exit codes, stderr/stdout predicates, both mapping legs) | PASS (dial_timeout_binding 1/1 locally; 5/5 on 3-OS CI) |
| tests/mux_m1.rs | Phase-3 MUX-01..04 (the changed file's own evidence) | — | 0 | no | Behavioral | PASS — heartbeat_dead_peer 1/1 (65.12 s) this host; full mux_m1 green in CI 46845518994 (cited as phase-3 evidence for src/session.rs, not a phase-2 covered file) |

**Disabled tests on requirements:** 0. **Circular patterns detected:** 0. **Insufficient assertions:** 0.

### Anti-Patterns Found

None. Debt-marker gate over the one file changed since the prior pass (src/session.rs) is clean — 0 matches for TBD/FIXME/XXX; the fix's comment citations reference issue-free work (D-01/D-03/D-04, OQ1/A6). No stubs, no empty implementations, no hollow values; the three phase-2 test files carry no `#[ignore]`/skip and no cfg branches (D-07 discipline intact, in the hardened fixture too). The engine false negatives in `verify.artifacts`/`verify.key-links` are plan-syntax tooling artifacts (documented across all passes), not code anti-patterns. src/session.rs is a post-`verified:` file (file-level modification = regression-suspect per the #3304 evidence gate) — the scan found nothing to flag there.

### Advisory (New Scope, Unevidenced)

Re-verification ran, so this section is mandatory. **No new-scope unevidenced finding was detected this pass**: the sole post-pass delta on the covered set is the in-contract heartbeat-liveness fix (commit 43c292f), and it carries deterministic evidence (this host's `heartbeat_dead_peer` 1/1 at 65.12 s, CI 46845518994 4/4 green, plus the 3-OS green of every phase-2 fixture the run includes). The two standing advisory rows are carried with re-validated dispositions (full rows in frontmatter `advisory:`): **WR-06** remains superseded — Phase 3 complete, the in-situ freshness gate (local.rs:184/:187) untouched this window, the liveness membrane constants byte-identical through the fix (session.rs:35/37/39), the deterministic fixture green on the fix tree via CI 46845518994 — the row is kept verbatim as documentation. **IN-05** still stands — src/cli.rs diffstat-empty this window, the parser gates (cli.rs:17/:98/:116, hello.rs:97, remote.rs:144) unchanged, the user's later-milestone deferral (02-UAT.md test 5) standing, no failing named test: advisory, not blocking. `02-REVIEW-DISPOSITION.md` ledger rows remain the user's record, preserved as-is and not modified here.

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | WR-06 — stale pooled ready connection | architectural | SUPERSEDED by the completed Phase 3 (in-tree gate + deterministic fixture + completed tracker); kept as documentation-only (see frontmatter) |
| 2 | IN-05 — numeric-shorthand hosts resolve to loopback/unspecified | security | still true, still no failing named test; user deferred to a later milestone (02-UAT.md test 5); no ROADMAP later-phase claim yet |

### Decision Coverage

`gsd_run query check.decision-coverage-verify` (this pass): `{skipped: false, blocking: false, total: 9, honored: 9, not_honored: []}` — "All trackable CONTEXT.md decisions are honored by shipped artifacts." Non-blocking by design; recorded for drift visibility. 02-CONTEXT.md is unchanged this window.

### Deferred Items (Step 9b)

Roadmap check re-run this pass: no later phase's goal/SC claims M0 redial/ready-pool work in place of this phase — **no roadmap deferrals**. The user-level deferrals re-validate against today's ROADMAP: **WR-06** remains deferred-then-delivered (Phase 3 Complete, fix in-tree; recorded under `re_verification.gaps_closed`); **IN-05** remains a recorded user-level disposition (02-UAT.md test 5, "later milestone") with no Phase 4/5 goal text claiming hostname-shorthand hardening — it stays an advisory row, not a roadmap deferral. Informational — neither affected the Phase-2 status determination.

### Human Verification Required

**None** — the section is empty. `behavior_unverified = 0`: every truth carries behavioral evidence (CI 46845518994's 3-OS full-suite green on the fix tree, plus this pass's individually green named fixtures including the changed file's own fixture). The prior round's discharged checkpoint items carry: 3-OS CI now has a NEWER authoritative run on the fix tree (46845518994); the P1-P3 judgment-tier prohibitions remain user-signed NOT VIOLATED and the 43c292f delta re-check found no new log surface; WR-06 superseded, IN-05 standing; CR-01 lock covered by cli_surface green. Infrastructure/foundation phase: no user-facing elements to test manually.

### Gaps Summary

The decision tree is walked in order: **Rule 1** — no truth FAILED, no artifact MISSING/STUB, no key link NOT_WIRED, no blocker anti-pattern, debt-marker gate clean over the one changed file → not `gaps_found`. **Rule 2** — the human-verification section is empty (behavior_unverified 0; prohibitions user-signed; advisories re-validated) → not `human_needed`. **Rule 3** → **passed, 15/15**. The 43c292f heartbeat-liveness fix is judged contract-preserving for phase 2: it touches only the drive loop's liveness bookkeeping (Skip + drain-first poll + elapsed-window counting), the locked D-03/D-04 semantics (15 s × 3 = 45 s poison) are byte-identical constants, no phase-2 anchor lives on the changed lines (pump/hello/local/remote all diffstat-empty since the prior pass), and the post-close regression it closes — ubuntu CI 46841511274's false-death at 65 s — is itself re-verified fixed by named run on this host and by the fresh 4/4-green CI run 46845518994 at head 43c292f. The phase goal carries fresh evidence on today's tree: the same 15-truth set, not one dropped, not one added, all re-verified green.

---

_Verified: 2026-12-02T09:12:51Z_
_Verifier: gsd-verifier (DeepSeek Harness)_
