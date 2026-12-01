---
phase: 02-direct-mode-m0
verified: 2026-12-01T04:31:00Z
status: passed
score: 15/15 must-haves verified
covered_files: [".planning/phases/02-direct-mode-m0/02-01-PLAN.md", ".planning/phases/02-direct-mode-m0/02-01-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-02-PLAN.md", ".planning/phases/02-direct-mode-m0/02-02-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-03-PLAN.md", ".planning/phases/02-direct-mode-m0/02-03-SUMMARY.md", "Cargo.toml", "README.md", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/main.rs", "src/policy.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/direct_m0.rs", "tests/pump_m0.rs"]
covered_digest: "v4:sha256:726432b0cf9364820a21a3ee350bc53601af076a92f7a752b771f12f2724f0df"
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
    - "Fresh 3-OS CI evidence on the post-cleanup tree — the staleness that triggered this pass. The previous report's CI verdict was run 46562297424 at head eca7885, before the fix commits landed. The authoritative run on the current tree is 46575291786 at headSha bd6e048 (== local HEAD; working tree over tracked files identical): conclusion success, all four jobs green (check ubuntu/macos/windows + musl-static), verified first-hand this pass."
  gaps_remaining:
    - "WR-06 (stale pooled ready connection) — not fixed in this round; explicitly deferred to Phase 3 per the user ruling, now tracked as a Phase-3 must-have in .planning/todos/pending/phase-03-wr06-stale-ready-pool.md (commit bb1f47f). Remains advisory for Phase 2 (no deterministic failing artifact)."
    - "IN-05 (legacy numeric-shorthand hosts) — not fixed in this round; carries the user's 2026-12-01 deferral (02-UAT.md test 5: all five M0-hardening findings deferred to a later milestone). Remains advisory; ledger row in 02-REVIEW-DISPOSITION.md still reads open (user's record, preserved as-is, not modified here)."
    - "Ledger note only, not a gap: 02-REVIEW-DISPOSITION.md rows for WR-07/IN-03/IN-04 also still read `open` (user's record, preserved as-is); the closure evidence is commit 9de82c4 + the green named runs + the 3-OS CI, recorded here."
  regressions: []
advisory:
  - finding: "WR-06 — Stale pooled ready connection: the remote's 15 s READY_OP_TIMEOUT hello-read abandonment leaves a dead socket parked in the capacity-1 pool; the first client after an idle ≥15 s gets a spurious, silent ConnectionReset while the remote is healthy and re-dialing (02-REVIEW.md)."
    category: architectural
    reason: "Liveness/UX defect on the production path (D-02 spurious-reset family); no failing named test exists — all production fixtures green and no idle-15 s fixture exists. User disposition: defer, no-ship at M0 (02-UAT.md test 5); now a tracked Phase-3 must-have (.planning/todos/pending/phase-03-wr06-stale-ready-pool.md)."
    evidence_status: "none provided (review reasoning only; no deterministic failing artifact)"
  - finding: "IN-05 — Legacy numeric-shorthand hosts (2130706433:5432, 127.1:5432, 0:5432) still parse and resolve via inet_aton semantics to loopback/unspecified addresses — the residual half of CR-01's typo surface the CR-01 fix explicitly left optional."
    category: security
    reason: "Same self-dial misdelivery class as CR-01 but graded info by the reviewer; no failing named test. User disposition: deferred to a later milestone (02-UAT.md test 5, 2026-12-01); not yet carried into a later-phase tracker."
    evidence_status: "none provided (review's getaddrinfo observation; no failing named test)"
---

# Phase 2: Direct Mode (M0) Verification Report

**Phase Goal:** Users can transparently map a remote TCP service onto a local `127.0.0.1` port in direct mode with full TCP semantic fidelity — bidirectional pump, T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote-side per-dial resolution. The pump built here is reused unchanged by every later phase; the listener is decoupled from connection/tunnel lifetime and dial failures fail the local accept fast (T6 groundwork now, so reconnect never forces a restructure).
**Verified:** 2026-12-01T04:31:00Z
**Status:** passed
**Re-verification:** Yes — re-verification after the WR-07/IN-03/IN-04/IN-06 review-fix cleanups + CI-hygiene commits landed post-report (previous report 2026-12-01T02:55:00Z, status passed, 15/15, digest v4:sha256:d803f306… — stale because `src/remote.rs` and `tests/pump_m0.rs` changed after it was written; fully overwritten).

**MVP-mode note (advisory, phase-1 precedent):** ROADMAP.md marks this phase `mode: mvp`; the ROADMAP goal is not a valid user-story shape, so per the recorded phase-1 direction standard goal-backward verification applies against the ROADMAP goal + its 5 success criteria. No verdict impact.

**What changed since the previous report:** `9de82c4` *fix(02): close WR-07/IN-03/IN-04/IN-06* — `src/remote.rs` (+74/−26: bound resolve await, single-line failure report, honest close accounting) and `tests/pump_m0.rs` (+6/−1: peek count assert). Then `bb1f47f` (docs: carry WR-06 as a Phase-3 must-have todo → `.planning/todos/pending/phase-03-wr06-stale-ready-pool.md`), and CI hygiene `b2ca0ba` (pin checkout/rust-toolchain/rust-cache to SHAs — WR-01/02, drop redundant rustup target add — WR-03), `c4fc3d0` (dtolnay stable-branch pin for rust-toolchain.toml autodetect), `bd6e048` (restore `rustup target add` — WR-03 closed as false-positive). `git diff eca7885..HEAD -- ':!.planning'` = exactly `.github/workflows/ci.yml`, `src/remote.rs`, `tests/pump_m0.rs`; the working tree over tracked files equals HEAD `bd6e048` (only untracked `.planning/ui-reviews/`). The CI run **46575291786** ran at exactly this head — authoritative on the current tree. `.github/workflows/ci.yml` is intentionally **not** added to the covered set (it was not in 02's covered set; CI-infrastructure, not a phase-2 deliverable).

## Goal Achievement

All 15 must-have truths re-verified green on the post-fix tree, with fresh named-run evidence this pass plus the authoritative 3-OS CI run at head `bd6e048`. The WR-07 behavior change (bounded resolve) is judged to preserve every truth — reasoning in the WR-07 scrutiny subsection below.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | TRSP-01 (SC1): client on local 127.0.0.1 round-trips payload byte-identically through accept → hello → ready → remote dial → pump | ✓ VERIFIED | `direct_m0::echo_pipe ... ok` this pass (local named target run: 7/7 in 2.06 s at bd6e048); `cargo test --all-targets` step success in CI run 46575291786 on ubuntu/windows/macos. Byte-identity assert (tests/direct_m0.rs:206-209) over the production classify → channel → serve → hello → injected resolve → dial → pump chain. |
| 2 | TRSP-02 (SC2): half-close per direction; one side's EOF never kills the reverse flow | ✓ VERIFIED | `pump_m0::t1_halfclose ... ok` this pass (4/4 target); mid-flow shutdown(WR) propagates while the reverse stream delivers every response byte, report Graceful both directions (tests/pump_m0.rs:58-107). |
| 3 | TRSP-03 (SC3): graceful close reads Ok(0) while a socket2-forced RST reads ErrorKind::ConnectionReset, one portable shape | ✓ VERIFIED | `pump_m0::t2_fin_vs_rst ... ok` this pass with the hardened IN-06 assert in place (`assert_eq!(n, 1, ...)` at tests/pump_m0.rs:147-153 — the MSG_PEEK must observe the single drain-ack byte before the linger-0 close). D-07 assertion unchanged: `Err(ErrorKind::ConnectionReset)`, no cfg branches. Green on the 3-OS CI matrix (all-targets step in run 46575291786). |
| 4 | TRSP-04 (SC4): TCP_NODELAY on every socket of every hop via one grep-checkable helper | ✓ VERIFIED | `pump_m0::nodelay_helper ... ok` this pass (behavioral leg a + structural leg b). `grep -rn set_nodelay src/` this pass: exactly `src/pump.rs:27`; applied at every accept (local.rs:106,112) and every dial (remote.rs:96,171) per prior full read (sources unchanged). |
| 5 | TRSP-05 (SC5a): target resolves + dials remote-side ONLY, dual-hosts proven with zero hosts edits | ✓ VERIFIED | `direct_m0::remote_only_resolution ... ok` this pass — recorded resolver request exactly `("corp-db.invalid", 5432)` (tests/direct_m0.rs:684-689), byte-identical echo via the injected-only address, local std `lookup_host` must-fail under a 5 s cap (:697-707). The WR-07 timeout wrap cannot clip this fixture: the injected FixedResolver answers from an in-memory map, instantly. |
| 6 | TRSP-05 (SC5b): a failed remote dial fails the local accept fast (client reset) while the listener keeps serving | ✓ VERIFIED | `direct_m0::dial_fail_resets_client_keeps_listener ... ok` this pass — flow 1 reads Err(ConnectionReset) (never Ok(0)), swap → wait-for-ready → flow 2 byte-identical with serve alive. |
| 7 | D-02: empty ready pool → accept reset after READY_WAIT (1000 ms) + one INFO line, serve loop survives | ✓ VERIFIED | `direct_m0::bounded_wait_reset ... ok` this pass — reset inside READY_WAIT + 3 s slack (8 s cap never fired), serve task alive, late L2 + redial serves flow 2. |
| 8 | D-01/D-05: after a flow ends the remote re-dials on the fixed 2000 ms interval and the next flow is served without a wait | ✓ VERIFIED | `direct_m0::redial_keeps_ready ... ok` this pass — flow 2 served without wait after the REDIAL_INTERVAL re-dial. `REDIAL_INTERVAL = 2s` at src/remote.rs:40 and the single D-05 failure line at src/remote.rs:62 (grep this pass — the IN-03 cleanup removed the three arm-local INFO lines, so one failed attempt = exactly one line). |
| 9 | D-03 behavioral half: Some(1 s) timeout surfaces client-side as ConnectionReset within a 5 s ceiling; None leg same shape on instant refusal | ✓ VERIFIED | `direct_m0::dial_timeout_applies ... ok` this pass (7/7 target run included both legs) and green in CI's all-targets step on all 3 OS. Under the WR-07 bound the Some(1 s) leg now runs resolve within budget 1 s (instant map lookup — never clipped) and connect still under timeout(1 s); the fixed 5 s client-side ceiling (tests/direct_m0.rs:791-795) and 8 s cap hold. None leg unchanged: plain-connect branch, instant refusal, same reset shape. |
| 10 | D-03 binding: `timeout_from_flag(secs)` → 0⇒None / n⇒Some(Duration::from_secs(n)), fed into redial_loop from run() | ✓ VERIFIED | `cli_surface::dial_timeout_binding ... ok` this pass (5/5 target); `timeout_from_flag` at src/remote.rs:214-219 unchanged, fed via `run()` at :199-206 (full read this pass). |
| 11 | CLI contract: `remote --help` names `--dial-timeout` + `[default: 10]`; `abc`/`-1` exit 2 naming the flag; remote-only | ✓ VERIFIED | `cli_surface::dial_timeout_parse ... ok`, `help_per_role ... ok`, `usage_errors ... ok` this pass (5/5 incl. CR-01 lock `target_empty_host_rejected`); src/cli.rs untouched this round; exactly ONE `pub dial_timeout` declaration (grep count = 1, RemoteArgs only). |
| 12 | D-11 byte-identity: shipped after_help remote examples carry the flag, byte-identical to the REMOTE_EXAMPLE const | ✓ VERIFIED | Grep this pass: `pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10` occurs exactly twice in src/cli.rs (top-level :65 + remote role :81) and once in tests/cli_surface.rs (3 occurrences total — 2:1 lockstep); `help_per_role` const-based assertions ok this pass. |
| 13 | SINGLE-ACCEPT ROUTING: one classify loop routes both kinds to terminating handlers, no unhandled accept branch; production Client branch fixture-covered | ✓ VERIFIED | `direct_m0::production_client_routing ... ok` this pass; exhaustive 2-variant routing with try_reserve overflow reset+log (src/local.rs, anchors prior pass: classify :32, READY_WAIT :19, try_reserve :66/:75 — file untouched this round). |
| 14 | D-01/D-05/D-09 topology: capacity-1 ready pool, peer-IP classifier as pub fn + injectable param, channel(1) client handoff, fixed 2000 ms redial, RPITIT TargetResolver seam, dial code in no other module | ✓ VERIFIED | Grep this pass: `lookup_host` and all three `TcpStream::connect` sites live in src/remote.rs ONLY (:34, :88, :149, :162 — shifted line numbers, same single-module invariant); mpsc channel(1) + pub fn classify + REDIAL_INTERVAL anchors confirmed; RPITIT seam intact (src/remote.rs:24-27, native, no #[async_trait]/dyn). CI green over all fixtures exercising the seam. |
| 15 | M0 boundary docs: README carries the two canonical classification sentences | ✓ VERIFIED | `grep` this pass: both sentences verbatim on README.md:44 — "same-host remote forwarding is unsupported…" and "classified as a ready connection and logged, never silently dropped". README untouched since the prior digest. |

**Score:** 15/15 truths verified (15 ✓ VERIFIED; 0 PRESENT_BEHAVIOR_UNVERIFIED; 0 FAILED; 0 overrides). No coincidental-reliance flags: fixture orderings are enforced by the fixtures' own waits-for-ready and the production code's explicit sequencing; the L2 always-Ready feeder and the fixed resolver are the documented Pattern-4 substitution for input the real remote caller (production classify / GetAddrInfo) supplies.

### WR-07 scrutiny: does the bounded resolve preserve TRSP-05 and D-03?

The change (`src/remote.rs:124-147`): `resolve_budget = dial_timeout.unwrap_or(READY_OP_TIMEOUT)`; the seam's `resolve()` is now wrapped in `tokio::time::timeout(resolve_budget)`. Question one: does clipping a slow-but-legit DNS resolution under a short `--dial-timeout` falsify TRSP-05? **No.** TRSP-05's contract is *where* resolution happens — the D-09 seam is the remote-only dial path, `local.rs` never imports a resolver, and the dual-hosts fixture proves the target string resolves to an address only the remote world knows. Time-bounding a step does not move it client-side; it converts a pathological stall into a fast-fail attempt that the fixed 2 s redial rhythm retries — precisely the behavior D-03 was written to give the connect ("avoids OS-level 2-minute connect timeouts on blackholed targets"; a blackholed *hostname* stalls in getaddrinfo, the same failure class). The locked contract supports this reading on both legs: 02-CONTEXT.md:67 places the seam "on the remote dial path … wrapping ToSocketAddrs/getaddrinfo **before** TcpStream::connect, **carrying the --dial-timeout (D-03)**", and the locked 02-02-SUMMARY.md:154 shape is "n wraps [the target dial] in tokio::time::timeout(n)" — the resolve is part of dialing the target, so sharing the user's n budget is the intended semantics, not a regression. With `0`, the user still gets the OS-default *connect* (plain branch unchanged) while the resolve carries the same 15 s READY_OP_TIMEOUT liveness cap the two ready-leg awaits already have (WR-02 family) — a healthy LAN/VPN DNS (ms–seconds) is never clipped. Question two: does D-03 truth 9 still hold? **Yes, re-proven:** `dial_timeout_applies` passes this pass locally and on all three CI OSes — the Some(1 s) leg's injected resolver answers instantly (nothing to clip), the TEST-NET connect still dies at 1 s, the D-04 chain still surfaces `Err(ConnectionReset)` client-side within the fixed 5 s ceiling, and the None leg still runs the unwrapped plain-connect branch to the same reset shape. Net: the WR-07 wrap **extends** D-03's bound to the resolve stage without moving any must-have's observable off its asserted value.

### Prohibitions (must-NOT checks — 02-01-PLAN frontmatter, judgment-tier; RESOLVED BY THE USER)

| # | Requirement | Statement (abridged) | Disposition | Evidence |
|---|-------------|---------------------|-------------|----------|
| P1 | TRSP-01 privacy | MUST NOT write payload bytes into any log/diagnostic channel | **NOT VIOLATED — user-signed 2026-12-01 (02-UAT.md test 4, user-confirmed)** | Re-read against the post-fix tree: remote.rs now logs only redial_loop's :62 line (connect address + error chain) and the D-06 close lines :180-189 (target string, counts, reason) — no payload path; pump logs nothing; local.rs sites unchanged and payload-free. |
| P2 | TRSP-05 privacy | Hello MUST carry exactly [version][length][target string] | **NOT VIOLATED — user-signed 2026-12-01** | write_hello frames version byte + u16-BE len + target payload only, with the WR-01 real length gate (src/pump.rs:100-121); pump.rs untouched this round. |
| P3 | TRSP-05 transparency | MUST NOT silently park/drop any unclassified connection | **NOT VIOLATED — user-signed 2026-12-01** | classify total over IpAddr (local.rs:32-38); both arms terminating (62-90), overflow reset + named INFO line each; README.md:44 mirrors the rule for users. File untouched this round. |

The user's own sign-off (02-UAT.md test 4) supersedes the non-authoritative LLM verdicts recorded in the prior report; the IN-03 cleanup *reduced* the remote-side log surface, so no new violation vector appeared.

### Required Artifacts

`gsd_run query verify.artifacts` re-run this pass (repo cwd): **02-02 3/3 all_passed, 02-03 2/2 all_passed; 02-01 3/4** with the same engine false negative as prior passes — "Missing export: pub fn write_hello / pub fn read_hello / pub fn pump" — all three exist as `pub async fn` (src/pump.rs:62 pump, :100 write_hello, :127 read_hello; proved live by the compiling-and-passing pump_m0 target that imports each). Verified by full read, not by the matcher.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml` | socket2 `=0.6.5` main dep + tokio `time,sync` features | ✓ VERIFIED | Engine passed; unchanged since prior pass. |
| `src/lib.rs` | `pub mod pump;` registered | ✓ VERIFIED | Exists, unchanged. |
| `src/pump.rs` | Single home of TCP truth | ✓ VERIFIED | Anchors (prior full read, file untouched): configure_tcp :26 (only nodelay site :27), reset :34 (only SO_LINGER touch), CloseReason :44 (Io(kind) :85 — IN-01 fix), pump :62, read_hello :127; write_hello WR-01 gate :100-121. |
| `src/local.rs` | classifier, single-accept feeder, bounded-wait serve, capacity-1 pool | ✓ VERIFIED | Anchors: READY_WAIT 1000 ms :19, pub fn classify :32, try_reserve client/pool :66/:75, channel(1) :158-159. Untouched this round. |
| `src/remote.rs` | TargetResolver seam, GetAddrInfo, redial_loop, timeout plumbing, D-04 resets | ✓ VERIFIED | **Full re-read this pass (post-fix, 220 lines).** Anchors: lookup_host :34, REDIAL_INTERVAL 2 s :40, READY_OP_TIMEOUT 15 s :49 (WR-02), redial_loop :55 with the single D-05 line :62 (IN-03), WR-07 resolve wrap :124-147, timeout/plain connect arms :149/:162, IN-04 close lines :174-190, timeout_from_flag :214. Dial sites all in this module. |
| `src/cli.rs` | RemoteArgs.dial_timeout flag surface + CR-01 empty-host rejection | ✓ VERIFIED | Anchors: parse_str :17, empty/whitespace-host guard :38 (CR-01), after_help :65/:81 (D-11 lockstep), single `pub dial_timeout` with allow_hyphen_values :116-123. Untouched this round. |
| `src/relay.rs` | relay untouched seam; no nodelay literal | ✓ VERIFIED | No `set_nodelay` literal anywhere outside pump.rs (grep this pass); seam comments intact. |
| `src/config.rs` / `src/main.rs` / `src/policy.rs` | Phase-1 surfaces — regression-untouched | ✓ VERIFIED | Present and unmodified this round; no phase-2 dial/nodelay leakage into them (single-module greps clean); `tests/security_policy.rs` + `tests/profile.rs` green in CI's all-targets step. |
| `tests/direct_m0.rs` | 7 fixtures on the 02-01 harness | ✓ VERIFIED (exists/substantive/wired) | Engine passed; all 7 `ok` in the local named target run this pass (echo_pipe, production_client_routing, remote_only_resolution, bounded_wait_reset, dial_timeout_applies, redial_keeps_ready, dial_fail_resets_client_keeps_listener) and in CI. |
| `tests/pump_m0.rs` | t1_halfclose, t2_fin_vs_rst, hello_roundtrip, nodelay_helper | ✓ VERIFIED (all 3 levels re-checked this pass) | Full post-fix state read (317 lines): exists, substantive, wired — the IN-06 peek-count assert (:147-153) is in place and `t2_fin_vs_rst` passes 1/1 with it locally + 3-OS CI. |
| `tests/cli_surface.rs` | help/usage/parse/binding + CR-01 lock | ✓ VERIFIED | Engine passed; local target run 5/5 ok this pass incl. target_empty_host_rejected (CR-01). |
| `README.md` | Direct mode (M0) section, two canonical sentences | ✓ VERIFIED | Engine passed; line 44 carries both sentences verbatim (grep this pass). |

No MISSING, no STUB, no ORPHANED artifacts.

### Key Link Verification

`gsd_run query verify.key-links` re-run this pass: all three plans still return `all_verified: false` (02-01 1/5, 02-02 0/3, 02-03 0/3), and every failure detail is again the **plan-syntax false negative** — "Source file not found (from: must be a relative file path…)" because the plans write `from:` with parenthetical components (e.g. `src/local.rs (feeder)`). Identical to the prior two passes (Cargo.toml link verifies — "Pattern found in source"). The prior manual trace of all 11 links stands, with the links touching the changed file re-confirmed against today's full read:

- local.rs feeder → local.rs serve (client channel(1) handoff) — ✓ WIRED
- local.rs serve → pump.rs pump (configure_tcp both sockets, write_hello, spawn; non-Graceful D-04 line inside the task) — ✓ WIRED
- remote.rs redial_loop → pump.rs pump (READY_OP_TIMEOUT-bounded ready dial + hello → WR-07-bounded resolve → timeout-wrapped dial → pump at :174; D-04 resets each failure) — ✓ WIRED (re-read this pass)
- pump.rs write_hello → read_hello (3-byte versioned frame, validate-before-allocate) — ✓ WIRED
- Cargo.toml → local.rs/remote.rs (tokio time+sync, socket2) — ✓ WIRED
- cli.rs RemoteArgs → remote.rs run (timeout_from_flag → redial_loop at :199-206) — ✓ WIRED (re-read this pass)
- remote.rs timeout wrap → pump.rs reset (timed-out dial resets ready half → local pump resets client) — ✓ WIRED
- tests REMOTE_EXAMPLE → cli.rs after_help (D-11 byte-identity) — ✓ WIRED (grep 2:1 lockstep this pass)
- tests/direct_m0.rs injected resolver → remote.rs redial_loop (recording seam, production loops byte-identical) — ✓ WIRED (fixtures green this pass)
- tests/direct_m0.rs L2 feeder → local.rs feeder/serve (L1 production classify; always-Ready L2) — ✓ WIRED
- README.md Direct-mode section → local.rs classify rule (canonical sentences match shipped rule) — ✓ WIRED

No NOT_WIRED, no PARTIAL (manual trace; engine false negatives are syntax-driven, unchanged across all passes).

### Data-Flow Trace (Level 4)

**N/A** — transport/CLI crate: no UI rendering, no API routes. Traced data is socket payload bytes (byte-identical by contract, never inspected — prohibition P1) and CLI/log strings, verified at string-copy level (truths 12, 15) and byte-identity level (truths 1, 5, 6, 8).

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Full direct_m0 target incl. both scrutiny fixtures | `cargo test --test direct_m0` (this host, head bd6e048) | `7 passed; 0 failed` in 2.06 s — echo_pipe, production_client_routing, **remote_only_resolution ok**, bounded_wait_reset ok, **dial_timeout_applies ok**, redial_keeps_ready ok, dial_fail_resets_client_keeps_listener ok | ✓ PASS |
| pump_m0 target incl. hardened t2 | `cargo test --test pump_m0` | `4 passed; 0 failed` — t2_fin_vs_rst ok **with the IN-06 peek-count assert**, t1_halfclose ok, nodelay_helper ok, hello_roundtrip ok | ✓ PASS |
| cli_surface target (D-03 binding levers) | `cargo test --test cli_surface` | `5 passed; 0 failed` — dial_timeout_binding, target_empty_host_rejected, dial_timeout_parse, help_per_role, usage_errors | ✓ PASS |
| CI matrix run-level verdict | `gh run view 46575291786` | `conclusion: success`, `status: completed`, headSha `bd6e048af120d37aa1f80aaecf0e2c3c46f4402b` == local HEAD; all four jobs success: check (ubuntu-latest), check (macos-latest), check (windows-latest), musl-static — each check job's fmt-check, clippy `-D warnings`, and `cargo test --all-targets` steps individually `success`; musl job: rustup target add, musl-tools, release build, static-link `file` check all `success` | ✓ PASS |
| NODELAY single-home grep | `grep -rn set_nodelay src/` | exactly `src/pump.rs:27` | ✓ PASS |
| Dial-code single-module grep | `grep -rn 'TcpStream::connect\|lookup_host' src/` | all hits in src/remote.rs only (:34, :88, :149, :162; :29 doc) | ✓ PASS |
| Flag single-declaration + D-11 lockstep | `grep -c 'pub dial_timeout' src/cli.rs`; count of the remote example string | 1 declaration; 3 occurrences total (2 src/cli.rs + 1 test const) — byte-identical lockstep | ✓ PASS |
| README-NOTE-OK | grep both canonical sentences | both present (README.md:44) | ✓ PASS |
| Debt-marker gate (changed files) | `grep -rn 'TBD\|FIXME\|XXX'` over src/remote.rs, tests/pump_m0.rs, .github/workflows/ci.yml | 0 matches | ✓ PASS |
| Disabled/skipped-test scan | grep for `#[ignore]`/skip/`cfg(` in the 3 test files | 0 disabled, 0 `cfg(` branches (D-07 intact) | ✓ PASS |

**Step 7b discipline:** the full workspace suite was NOT run locally this pass. Exactly three named *targets* ran (direct_m0, pump_m0, cli_surface — the targets the fixes touch), and every remaining fixture's current green evidence is the authoritative 3-OS CI run (46575291786) at the identical head plus the repo's recorded counts (lib 6, security_policy 5, profile 2) — never filtered full-suite re-runs per truth.

### Probe Execution

**N/A** — no phase-declared or conventional `scripts/*/tests/probe-*.sh` probes exist (unchanged from prior pass; none in PLAN/SUMMARY, none on disk).

### Requirements Coverage

Union of PLAN frontmatter `requirements:` = {TRSP-01..05}; REQUIREMENTS.md maps exactly those five to Phase 2 (all Complete). **Orphaned IDs: none in either direction.**

| Requirement | Source Plans | Description | Status | Evidence |
| ----------- | ------------ | ----------- | ------ | -------- |
| TRSP-01 | 02-01 | Local bind + per-accept remote dial + bidirectional concurrent copy | ✓ SATISFIED | Truth 1 ✓ (echo_pipe ok locally this pass + CI). |
| TRSP-02 | 02-01 | Half-close per direction; one side's EOF never kills the reverse flow | ✓ SATISFIED | Truth 2 ✓ (t1_halfclose ok locally this pass + CI). |
| TRSP-03 | 02-01/02-02/02-03 | FIN vs RST observably distinct; dial-timeout bounds + surfaces as client reset | ✓ SATISFIED (behavior complete) | Truths 3, 6, 9, 10, 11 — t2 green with IN-06 hardening; D-04 chain green; D-03 binding levers green. |
| TRSP-04 | 02-01 | TCP_NODELAY on every hop socket via one helper | ✓ SATISFIED | Truth 4 ✓ (behavioral + structural). |
| TRSP-05 | 02-01/02-02/02-03 | Target resolves/dials remote-side only; dual-hosts proof | ✓ SATISFIED | Truths 5, 6 ✓ (remote_only_resolution + dial_fail ok this pass + CI; WR-07 judgment above). |

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/direct_m0.rs | TRSP-01/03/05, D-02/D-05 | 7 | 0 | no | Behavioral (byte-identity, ErrorKind::ConnectionReset, Instant ceilings) | PASS (7/7 ok this pass + CI) |
| tests/pump_m0.rs | TRSP-02/03/04 | 4 | 0 | no | Behavioral (Ok(0) vs ConnectionReset, value asserts, IN-06 peek-count pin) | PASS (4/4 ok this pass + CI) |
| tests/cli_surface.rs | TRSP-03/05, D-03, CR-01 | 5 | 0 | no | Behavioral (exit codes, stderr/stdout predicates) | PASS (5/5 ok this pass + CI) |
| tests/security_policy.rs, tests/profile.rs, lib | Phase-1 regression | 5/2/6 | 0 | no | Behavioral/value | PASS (CI all-targets step success; local record 5/5, 2/2, 6/6) |

**Disabled tests on requirements:** 0. **Circular patterns detected:** 0. **Insufficient assertions:** 0 — every fixture asserts specific values/error-kinds/timing ceilings, never mere existence.

### Anti-Patterns Found

None. Debt-marker gate over the three changed files (src/remote.rs, tests/pump_m0.rs, .github/workflows/ci.yml) is clean; the changed files are all post-prior-`verified:` files (file-level modification = regression-suspect per the #3304 evidence gate), and the scan found nothing to flag there. No stubs, no empty implementations, no hollow values; the test files carry no `#[ignore]`/skip and no `cfg` branches (D-07 discipline intact, in the hardened fixture too). The engine false negatives in verify.artifacts`/`verify.key-links are plan-syntax tooling artifacts (documented across all passes), not code anti-patterns.

### Advisory (New Scope, Unevidenced)

Two entries remain (full rows in frontmatter `advisory:`). The four review findings whose fixes landed in this round are **closed with green evidence** and left the advisory list: WR-07 (bounded resolve, src/remote.rs:124-147), IN-03 (single D-05 line, :62), IN-04 (reason-only error close, :174-190), IN-06 (peek-count pin, tests/pump_m0.rs:147-153) — each verified by this pass's named runs plus the 3-OS CI run at head bd6e048. The remaining two are user-deferred: **WR-06** now has an explicit Phase-3 tracker (.planning/todos/pending/phase-03-wr06-stale-ready-pool.md, commit bb1f47f), and **IN-05** retains its 02-UAT.md test 5 deferral (later milestone). Neither falsifies a must-have; neither has a deterministic failing artifact; per the re-verification evidence gate both stay advisory, not blocking. Note again: `02-REVIEW-DISPOSITION.md` still reads `open` for WR-06/WR-07/IN-03/IN-04/IN-05 — the user's ledger, preserved as-is, not modified here; this report's disposition evidence is commit 9de82c4 + the green runs.

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | WR-06 — stale pooled ready connection | architectural | no failing named test; user no-ship at M0; now a tracked Phase-3 must-have |
| 2 | IN-05 — numeric-shorthand hosts resolve to loopback/unspecified | security | no failing named test; user deferred to a later milestone (UAT test 5) |

### Decision Coverage

`gsd_run query check.decision-coverage-verify` (re-run this pass): `{skipped: false, blocking: false, total: 9, honored: 9, not_honored: []}` — **"All trackable CONTEXT.md decisions are honored by shipped artifacts."** Non-blocking by design; recorded for drift visibility.

### Deferred Items (Step 9b)

Roadmap check re-run: no later phase's goal/SC claims M0 redial/ready-pool work in place of this phase — **no roadmap deferrals**. User-level deferrals (recorded dispositions, not roadmap gaps): **WR-06** is explicitly carried into Phase 3 as a must-have via `.planning/todos/pending/phase-03-wr06-stale-ready-pool.md` (created from the user ruling, commit bb1f47f), and **IN-05** remains a recorded M0-hardening follow-up deferred in 02-UAT.md test 5 (later milestone, no tracker yet). Informational — neither affected the Phase-2 status determination.

### Human Verification Required

**None.** behavior_unverified = 0 (the one prior PRESENT_BEHAVIOR_UNVERIFIED truth — t2 — carries local + 3-OS CI behavioral evidence again this pass, now with the hardened IN-06 assert). The four items from the pre-pass human checkpoint remain discharged: (1) 3-OS CI matrix — re-confirmed at the *new* head this pass (run 46575291786, four jobs success, verified first-hand via `gh run view`); (2) P1-P3 judgment-tier prohibitions — user-signed NOT VIOLATED (02-UAT.md test 4), re-checked against the post-fix log surface; (3) open advisory disposition — four of the five since fixed in tree, WR-06 carried to Phase 3, IN-05 recorded deferred; (4) CR-01 re-confirmation — unchanged, lock test green this pass (cli_surface 5/5 incl. target_empty_host_rejected).

### Gaps Summary

The decision tree is walked in order: **Rule 1** — no truth FAILED, no artifact MISSING/STUB, no key link NOT_WIRED, no blocker anti-pattern, debt-marker gate clean over every file changed since the prior pass → not `gaps_found`. **Rule 2** — the human-verification section is empty (behavior_unverified 0; prohibitions user-signed; advisories user-deferred with trackers; CI verified first-hand at the exact head) → not `human_needed`. **Rule 3** → **passed, 15/15**. The WR-07/IN-03/IN-04/IN-06 cleanups are judged contract-preserving (the WR-07 wrap being the D-03/D-09-intended extension of the dial-timeout bound to the resolve leg — scrutiny section above), the CI-hygiene findings are disposed with the green run at the restored-target head, and the phase goal carries fresh evidence: named local green on every target this pass plus an authoritative 3-OS CI run on this exact tree.

---

_Verified: 2026-12-01T04:31:00Z_
_Verifier: Claude (gsd-verifier)_
