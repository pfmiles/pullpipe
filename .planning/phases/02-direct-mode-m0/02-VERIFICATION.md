---
phase: 02-direct-mode-m0
verified: 2026-12-01T02:55:00Z
status: passed
score: 15/15 must-haves verified
covered_files: [".planning/phases/02-direct-mode-m0/02-01-PLAN.md", ".planning/phases/02-direct-mode-m0/02-01-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-02-PLAN.md", ".planning/phases/02-direct-mode-m0/02-02-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-03-PLAN.md", ".planning/phases/02-direct-mode-m0/02-03-SUMMARY.md", "Cargo.toml", "README.md", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/main.rs", "src/policy.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/direct_m0.rs", "tests/pump_m0.rs"]
covered_digest: "v4:sha256:d803f30622589a13957a59d58c70ce37c42274b28b6efe456c9da7afbd5628bd"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: human_needed
  previous_score: 14/15
  gaps_closed:
    - "TRSP-03/t2_fin_vs_rst RST leg (the one PRESENT_BEHAVIOR_UNVERIFIED truth) — the old fixture's fully-drained linger-0 close degraded to a graceful FIN on ALL THREE OSes (first CI run 46560373142 red at head 32ba5e4). Commits 77a5f22 + eca7885 (clippy clean) rewrote the RST leg: the peer blocks in socket2 SockRef::peek (MSG_PEEK) until the local drain-ack arrives WITHOUT consuming it, then linger-0 closes with the unread byte pending — unread pending receive data forces a real abortive RST. Assertion unchanged (Err(ErrorKind::ConnectionReset), D-07, no cfg branches). Local macOS named run green this pass (cargo test --test pump_m0 t2_fin_vs_rst → 1 passed), and the 3-OS CI matrix (run 46562297424, head eca7885, all four jobs success) passes t2_fin_vs_rst on ubuntu/windows/macos. Upgraded ⚠️ PRESENT_BEHAVIOR_UNVERIFIED → ✓ VERIFIED; behavior_unverified 1 → 0."
    - "3-OS CI on the phase-2 tree — the pending human item 'user pushes, CI matrix runs' is discharged: user authorized the push (54 commits); final CI run 46562297424 at head eca7885 (== current source tree: eca7885..HEAD adds only the 02-REVIEW.md docs commit; git diff over src/tests is empty) completed with ALL FOUR jobs success (check ubuntu/windows/macos + musl-static). Run log scraped first-hand: direct_m0 7/7, pump_m0 4/4 (incl. t2_fin_vs_rst ok), cli_surface 5/5, security_policy ok, profile 2/2, lib 6/6, clippy -D warnings clean, musl release build Finished."
    - "P1-P3 judgment-tier prohibitions — superseded by the user's own sign-off: 02-UAT.md test 4 result pass, user-confirmed 2026-12-01 NOT VIOLATED with the cited evidence (all log sites address/target/count/reason only; hello frame exactly [version][length][target]; both classifier arms terminating with named log lines). The recorded LLM verdicts are no longer the only disposition."
    - "5 open advisory findings (WR-06, WR-07, IN-03, IN-04, IN-05) — user dispositioned them in 02-UAT.md test 5 (skipped-with-deferred-reason, 2026-12-01): deferred to a later milestone with written no-ship-at-M0 decisions for WR-06/WR-07. Advisory-class per the re-verification evidence gate (no deterministic failing artifact); no truth impact. The ledger rows in 02-REVIEW-DISPOSITION.md still read `open` (user's record, preserved as-is, not modified here)."
    - "UAT CR-01 re-confirmation (the optional item) — user re-confirmed on the current tree (02-UAT.md test 2 user_reconfirm 2026-12-01): fix 5dfad7b in-tree (parse_str rejects empty/whitespace hosts src/cli.rs:38; 0-port rejected :24-27/:44-46), lock test target_empty_host_rejected green, 02-SECURITY.md T-2-01 text matches the real chain (threats_open 0). UAT gaps G-02-1 and G-02-2 are both resolved."
  gaps_remaining:
    - "No failed must-haves remain. Left recorded (advisory, non-blocking): the review findings WR-06/WR-07/IN-03/IN-04/IN-05 plus the reviewer's new IN-06 (assert the peek return count in t2's RST leg — info, no failing artifact) are user-deferred to later milestones per 02-UAT.md test 5 (no-ship at M0). None falsifies a must-have truth; none has deterministic failing evidence."
  regressions: []
advisory:
  - finding: "WR-06 — Stale pooled ready connection: the remote's 15 s READY_OP_TIMEOUT hello-read abandonment leaves a dead socket parked in the capacity-1 pool; the first client after an idle ≥15 s gets a spurious, silent ConnectionReset while the remote is healthy and re-dialing (02-REVIEW.md)."
    category: architectural
    reason: "Liveness/UX defect on the production path (D-02 spurious-reset family); no failing named test exists — all production fixtures green and no idle-15 s fixture exists. User disposition 2026-12-01 (UAT test 5): defer, no-ship at M0, later milestone."
    evidence_status: "none provided (review reasoning only; no deterministic failing artifact)"
  - finding: "WR-07 — `resolver.resolve()` is unbounded: a stalling DNS resolution breaks the D-05 2 s re-dial rhythm and defeats the --dial-timeout bound that covers the connect immediately after it."
    category: architectural
    reason: "The only dial-path await without a timeout cap; no failing named test (resolution stall not injectable in the harness). User disposition 2026-12-01 (UAT test 5): defer, no-ship at M0, later milestone."
    evidence_status: "none provided (review reasoning only; no deterministic failing artifact)"
  - finding: "IN-03 — Target-stage failures are double-reported (two INFO lines per failed attempt, one mislabeled as a dial failure despite being a resolve failure)."
    category: other
    reason: "Log-noise vs the D-05 one-line-per-attempt contract; cosmetic. User disposition 2026-12-01 (UAT test 5): deferred."
    evidence_status: "none provided (review reasoning only)"
  - finding: "IN-04 — The pump error arm hard-codes 0→0 byte counts, so the D-06 close line can report '0 → 0 bytes' after real traffic flowed."
    category: other
    reason: "Cosmetic misreport on the error path; copy_bidirectional does not return partial counts on error. User disposition 2026-12-01 (UAT test 5): deferred."
    evidence_status: "none provided (review reasoning only)"
  - finding: "IN-05 — Legacy numeric-shorthand hosts (`2130706433:5432`, `127.1:5432`, `0:5432`) still parse and resolve via inet_aton semantics to loopback/unspecified addresses — the residual half of CR-01's typo surface the CR-01 fix explicitly left optional."
    category: security
    reason: "Same self-dial misdelivery class as CR-01 but graded info by the reviewer and left open by the recorded fix scope. User disposition 2026-12-01 (UAT test 5): deferred."
    evidence_status: "none provided (review's getaddrinfo observation; no failing named test)"
  - finding: "IN-06 (new this round, from the 02-REVIEW.md t2 fixture-delta re-review) — the RST leg's core invariant is implicit: `peek`'s return count is never checked, so a hypothetical EOF-returning peek (Ok(0)) would silently skip the ack-wait."
    category: other
    reason: "Explicit-invariant hardening suggestion (assert the peek count so a future early-close refactor fails loud). Today Ok(0) is unreachable — the local leg never half-closes before the reset assertion — and even if it occurred the fixture would fail red, never green. Graded info; no failing named test exists. Does not falsify truth 3 (which now has local + 3-OS CI green evidence)."
    evidence_status: "none provided (review reasoning only; hypothetical path, no deterministic failing artifact)"
---

# Phase 2: Direct Mode (M0) Verification Report

**Phase Goal:** Users can transparently map a remote TCP service onto a local `127.0.0.1` port in direct mode with full TCP semantic fidelity — bidirectional pump, T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote-side per-dial resolution. The pump built here is reused unchanged by every later phase; the listener is decoupled from connection/tunnel lifetime and dial failures fail the local accept fast (T6 groundwork now, so reconnect never forces a restructure).
**Verified:** 2026-12-01T02:55:00Z
**Status:** passed
**Re-verification:** Yes — re-verification after the t2 fixture fix + 3-OS CI green (previous report 2026-11-30, status human_needed, score 14/15, digest v4:sha256:85d1c691… — stale because tests/pump_m0.rs changed after it was written; fully overwritten).

**MVP-mode note (advisory, phase-1 precedent):** ROADMAP.md marks this phase `mode: mvp`; the ROADMAP goal is not a valid user-story shape, so per the recorded phase-1 direction standard goal-backward verification applies against the ROADMAP goal + its 5 success criteria. No verdict impact.

**What changed since the previous report (source delta = exactly one file):** `tests/pump_m0.rs` via commits `77a5f22` (fixture rewrite) and `eca7885` (clippy-clean import drop); on top of `eca7885`, HEAD `6e66562` adds only the `02-REVIEW.md` fixture-delta re-review — `git diff eca7885..HEAD -- . ':!.planning'` is empty, so **the CI green run at head eca7885 authoritatively covers the current source tree**. The working tree also carries an uncommitted update to `02-UAT.md` (test 1 blocked → pass; summary 4 passed / 1 skipped / 0 blocked), read as-is this pass; `.planning/ui-reviews/` is untracked and out of scope.

## Goal Achievement

The phase goal is now **behaviorally proven on every supported platform**. The single previously-open truth — `t2_fin_vs_rst`'s standalone RST leg — is closed twice over: (1) the fixture defect that made it locally red on macOS was real and cross-platform (first CI run 46560373142 showed the fully-drained linger-0 close degraded to a graceful FIN on **all three OSes** — not a macOS platform differential), and the rewritten fixture (peer waits on an MSG_PEEK that never consumes the drain-ack, then linger-0 closes with the unread byte pending) forces a real abortive RST on every OS; (2) it passes locally on macOS now (`cargo test --test pump_m0 t2_fin_vs_rst` → 1 passed, 0 failed, this pass) **and** on the authoritative 3-OS CI matrix — run **46562297424** (head `eca7885`, verification first-hand via `gh run view`): `conclusion: success`, all four jobs ✓ (check ubuntu-latest 1m9s, check windows-latest 1m53s, check macos-latest 1m42s, musl-static 1m12s). The macOS-leg log (scraped from the run) lists every phase-2 fixture `ok`, including `pump_m0::t2_fin_vs_rst ... ok`; clippy `-D warnings` clean; musl release build Finished.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | TRSP-01 (SC1): client on local 127.0.0.1 round-trips payload byte-identically through accept → hello → ready → remote dial → pump | ✓ VERIFIED | `direct_m0::echo_pipe ... ok` in CI run 46562297424 log (macOS leg, head eca7885); locally green prior pass 7/7 (2.05 s); byte-identity assert (tests/direct_m0.rs:206-209) over the production classify → channel → serve → hello → injected resolve → dial → pump chain. |
| 2 | TRSP-02 (SC2): half-close per direction; one side's EOF never kills the reverse flow | ✓ VERIFIED | `pump_m0::t1_halfclose ... ok` in CI log; mid-flow shutdown(WR) propagates while the reverse stream delivers every response byte, report Graceful both directions (tests/pump_m0.rs:58-107). |
| 3 | TRSP-03 (SC3): graceful close reads Ok(0) while a socket2-forced RST reads ErrorKind::ConnectionReset, one portable shape | ✓ VERIFIED | **Upgraded from PRESENT_BEHAVIOR_UNVERIFIED this pass.** Local named run on this macOS host: `cargo test --test pump_m0 t2_fin_vs_rst` → `test result: ok. 1 passed; 0 failed` — the RST leg passes on macOS now. CI log: `pump_m0::t2_fin_vs_rst ... ok` on the run's macOS leg, with run-level success on ubuntu/windows/macos + musl-static (run 46562297424, head eca7885). Fixture mechanism (tests/pump_m0.rs:137-179): peer `SockRef::peek` (MSG_PEEK) waits for the drain-ack without consuming it, linger-0 close with the unread byte pending ⇒ real abortive RST; assertion unchanged — `Err(ErrorKind::ConnectionReset)`, no cfg branches (D-07). |
| 4 | TRSP-04 (SC4): TCP_NODELAY on every socket of every hop via one grep-checkable helper | ✓ VERIFIED | `pump_m0::nodelay_helper ... ok` in CI log (behavioral leg a + structural leg b). `grep -rn set_nodelay src/` this pass: exactly `src/pump.rs:27`; applied at every accept (local.rs:106,112) and every dial (remote.rs:95,156) per prior full read (sources unchanged). |
| 5 | TRSP-05 (SC5a): target resolves + dials remote-side ONLY, dual-hosts proven with zero hosts edits | ✓ VERIFIED | `direct_m0::remote_only_resolution ... ok` in CI log — recorded resolver request exactly `("corp-db.invalid", 5432)`, byte-identical echo via the injected-only address, local std `ToSocketAddrs` must-fail under a 5 s cap (IN-02 fix, tests/direct_m0.rs:697-707). |
| 6 | TRSP-05 (SC5b): a failed remote dial fails the local accept fast (client reset) while the listener keeps serving | ✓ VERIFIED | `direct_m0::dial_fail_resets_client_keeps_listener ... ok` in CI log — flow 1 reads Err(ConnectionReset) (never Ok(0)), swap → wait-for-ready → flow 2 byte-identical with serve alive. |
| 7 | D-02: empty ready pool → accept reset after READY_WAIT (1000 ms) + one INFO line, serve loop survives | ✓ VERIFIED | `direct_m0::bounded_wait_reset ... ok` in CI log — reset inside READY_WAIT + 3 s slack (8 s cap never fired), serve task alive, late L2 + redial serves flow 2. |
| 8 | D-01/D-05: after a flow ends the remote re-dials on the fixed 2000 ms interval and the next flow is served without a wait | ✓ VERIFIED | `direct_m0::redial_keeps_ready ... ok` in CI log — flow 2 served without wait after the REDIAL_INTERVAL re-dial; `REDIAL_INTERVAL = 2s` + one log line per fail at src/remote.rs:40,62 (grep this pass). |
| 9 | D-03 behavioral half: Some(1 s) timeout surfaces client-side as ConnectionReset within a 5 s ceiling; None leg same shape on instant refusal | ✓ VERIFIED | `direct_m0::dial_timeout_applies ... ok` in CI log — TEST-NET leg reset under the 5 s client-side ceiling (8 s cap untouched) + None leg same reset shape. |
| 10 | D-03 binding: `timeout_from_flag(secs)` → 0⇒None / n⇒Some(Duration::from_secs(n)), fed into redial_loop from run() | ✓ VERIFIED | `cli_surface::dial_timeout_binding ... ok` in CI log (0⇒None, 1/10⇒Some asserted); `timeout_from_flag` present in src/remote.rs and fed via run() (prior full read; sources unchanged). |
| 11 | CLI contract: `remote --help` names `--dial-timeout` + `[default: 10]`; `abc`/`-1` exit 2 naming the flag; remote-only | ✓ VERIFIED | CI log: `cli_surface::dial_timeout_parse ... ok`, `help_per_role ... ok`, `usage_errors ... ok` (5/5 incl. CR-01 lock); `#[arg(...)]` with `allow_hyphen_values = true` at src/cli.rs:123 and exactly ONE `pub dial_timeout` declaration (grep count = 1, RemoteArgs only, this pass). |
| 12 | D-11 byte-identity: shipped after_help remote examples carry the flag, byte-identical to the REMOTE_EXAMPLE const | ✓ VERIFIED | grep this pass: both surfaces (src/cli.rs:65 top-level, :81 remote role) carry exactly `pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10` (2 occurrences in src/cli.rs); tests/cli_surface.rs REMOTE_EXAMPLE const (1 occurrence) byte-identical; `help_per_role` const-based assertions ok in CI. |
| 13 | SINGLE-ACCEPT ROUTING: one classify loop routes both kinds to terminating handlers, no unhandled accept branch; production Client branch fixture-covered | ✓ VERIFIED | `direct_m0::production_client_routing ... ok` in CI log; exhaustive 2-variant routing with try_reserve overflow reset+log (src/local.rs, anchors this pass: classify :32, READY_WAIT :19, try_reserve :66/:75). |
| 14 | D-01/D-05/D-09 topology: capacity-1 ready pool, peer-IP classifier as pub fn + injectable param, channel(1) client handoff, fixed 2000 ms redial, RPITIT TargetResolver seam, dial code in no other module | ✓ VERIFIED | Greps this pass: `lookup_host` and all three `TcpStream::connect` sites live in src/remote.rs ONLY (:34, :87, :132, :147); mpsc channel(1) + pub fn classify + REDIAL_INTERVAL anchors confirmed; RPITIT seam intact (sources unchanged since prior full read). CI green over all fixtures exercising the seam. |
| 15 | M0 boundary docs: README carries the two canonical classification sentences | ✓ VERIFIED | `grep -qF` this pass: both sentences verbatim on README.md:44 — "same-host remote forwarding is unsupported…" and "classified as a ready connection and logged, never silently dropped". |

**Score:** 15/15 truths verified (15 ✓ VERIFIED; 0 PRESENT_BEHAVIOR_UNVERIFIED; 0 FAILED; 0 overrides). No coincidental-reliance flags: fixture orderings are enforced by the fixtures' own waits-for-ready and the production code's explicit sequencing; the L2 always-Ready feeder is the documented Pattern-4 substitution for input the real remote caller supplies.

### Prohibitions (must-NOT checks — 02-01-PLAN frontmatter, judgment-tier; RESOLVED BY THE USER)

| # | Requirement | Statement (abridged) | Disposition | Evidence |
|---|-------------|---------------------|-------------|----------|
| P1 | TRSP-01 privacy | MUST NOT write payload bytes into any log/diagnostic channel | **NOT VIOLATED — user-signed 2026-12-01 (02-UAT.md test 4, user-confirmed)** | Re-read against current tree: local.rs:70,86,122,127,133 and remote.rs:62,127,137,143,151,161-166 log addresses/target/counts/reason only; pump logs nothing; no payload-content path exists. |
| P2 | TRSP-05 privacy | Hello MUST carry exactly [version][length][target string] | **NOT VIOLATED — user-signed 2026-12-01** | write_hello frames version byte + u16-BE len + target payload only, with the WR-01 real length gate (src/pump.rs:100-121). |
| P3 | TRSP-05 transparency | MUST NOT silently park/drop any unclassified connection | **NOT VIOLATED — user-signed 2026-12-01** | classify total over IpAddr (local.rs:32-38); both arms terminating (62-90), overflow reset + named INFO line each; README.md:44 mirrors the rule for users. |

The user's own sign-off supersedes the non-authoritative LLM verdicts recorded in the previous report; per the judgment-tier prohibition contract this is the required human resolution, now obtained.

### Required Artifacts

`gsd_run query verify.artifacts` re-run this pass: **02-02 3/3 all_passed, 02-03 2/2 all_passed; 02-01 3/4** with the same engine false negative as the prior two passes — "Missing export: pub fn write_hello / pub fn read_hello / pub fn pump" — all three exist as `pub async fn` (src/pump.rs:62 pump, :100 write_hello, :127 read_hello; proved live by the compiling-and-passing pump_m0 target that imports each). Verified by full read, not by the matcher.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml` | socket2 `=0.6.5` main dep + tokio `time,sync` features | ✓ VERIFIED | Engine passed; unchanged since prior pass (line 21 socket2 pin, line 23 tokio features). |
| `src/lib.rs` | `pub mod pump;` registered | ✓ VERIFIED | Exists, unchanged. |
| `src/pump.rs` | Single home of TCP truth | ✓ VERIFIED | Anchors this pass: configure_tcp :26 (only nodelay site :27), reset :34 (only SO_LINGER touch), CloseReason :44 (Io(kind) :85 — IN-01 fix), pump :62, read_hello :127; write_hello WR-01 gate :100-121 per prior full read. |
| `src/local.rs` | classifier, single-accept feeder, bounded-wait serve, capacity-1 pool | ✓ VERIFIED | Anchors: READY_WAIT 1000 ms :19, pub fn classify :32, try_reserve client/pool :66/:75, channel(1) :158-159. |
| `src/remote.rs` | TargetResolver seam, GetAddrInfo, redial_loop, timeout plumbing, D-04 resets | ✓ VERIFIED | Anchors: lookup_host :34, REDIAL_INTERVAL 2 s :40, READY_OP_TIMEOUT 15 s :49 (WR-02), redial_loop :55, timeout/plain connect arms :132/:147, dial sites all in this module. |
| `src/cli.rs` | RemoteArgs.dial_timeout flag surface + CR-01 empty-host rejection | ✓ VERIFIED | Anchors: parse_str :17, empty/whitespace-host guard :38 (CR-01), after_help :65/:81 (D-11 lockstep), single `pub dial_timeout` with allow_hyphen_values :116-123. |
| `src/relay.rs` | relay untouched seam; no nodelay literal | ✓ VERIFIED | No `set_nodelay` literal anywhere outside pump.rs (grep this pass); seam comments intact. |
| `src/config.rs` / `src/main.rs` / `src/policy.rs` | Phase-1 surfaces — regression-untouched | ✓ VERIFIED | Present and unmodified this round; no phase-2 dial/nodelay leakage into them (single-module greps clean); `tests/security_policy.rs` + `tests/profile.rs` green in CI log. |
| `tests/direct_m0.rs` | 7 fixtures on the 02-01 harness | ✓ VERIFIED (exists/substantive/wired) | Engine passed; all 7 listed `ok` in the CI log (bounded_wait_reset, dial_timeout_applies, echo_pipe, production_client_routing, remote_only_resolution, dial_fail_resets_client_keeps_listener, redial_keeps_ready). |
| `tests/pump_m0.rs` | t1_halfclose, t2_fin_vs_rst, hello_roundtrip, nodelay_helper | ✓ VERIFIED (all 3 levels re-checked this pass) | Full re-read (313 lines): exists, substantive, wired — and the rewritten t2 RST leg passed the single named local run this pass (1/1) plus CI 3-OS. |
| `tests/cli_surface.rs` | help/usage/parse/binding + CR-01 lock | ✓ VERIFIED | Engine passed; CI log 5/5 ok incl. target_empty_host_rejected (CR-01). |
| `README.md` | Direct mode (M0) section, two canonical sentences | ✓ VERIFIED | Engine passed; line 44 carries both sentences verbatim (grep this pass). |

No MISSING, no STUB, no ORPHANED artifacts.

### Key Link Verification

`gsd_run query verify.key-links` re-run: all three plans still return `all_verified: false` (02-01 1/5, 02-02 0/3, 02-03 0/3), and every failure detail is again the **plan-syntax false negative** — "Source file not found (from: must be a relative file path…)" because the plans write `from:` with parenthetical components (e.g. `src/local.rs (feeder)`). No wiring changed since the previous pass (src/ untouched since the prior verification; eca7885 touched only the test file), so the prior manual trace of all 11 links stands, unchanged:

- local.rs feeder → local.rs serve (client channel(1) handoff) — ✓ WIRED
- local.rs serve → pump.rs pump (configure_tcp both sockets, write_hello, spawn; non-Graceful D-04 line inside the task) — ✓ WIRED
- remote.rs redial_loop → pump.rs pump (READY_OP_TIMEOUT bounded dial → hello → resolve → timeout-wrapped dial → pump; D-04 resets each failure) — ✓ WIRED
- pump.rs write_hello → read_hello (3-byte versioned frame, validate-before-allocate) — ✓ WIRED
- Cargo.toml → local.rs/remote.rs (tokio time+sync, socket2) — ✓ WIRED
- cli.rs RemoteArgs → remote.rs run (timeout_from_flag → redial_loop) — ✓ WIRED
- remote.rs timeout wrap → pump.rs reset (timed-out dial resets ready half → local pump resets client) — ✓ WIRED
- tests REMOTE_EXAMPLE → cli.rs after_help (D-11 byte-identity) — ✓ WIRED (grep 2:1 lockstep this pass)
- tests/direct_m0.rs injected resolver → remote.rs redial_loop (recording seam, production loops byte-identical) — ✓ WIRED
- tests/direct_m0.rs L2 feeder → local.rs feeder/serve (L1 production classify; always-Ready L2) — ✓ WIRED
- README.md Direct-mode section → local.rs classify rule (canonical sentences match shipped rule) — ✓ WIRED

No NOT_WIRED, no PARTIAL (manual trace; engine false negatives are syntax-driven, unchanged across all passes).

### Data-Flow Trace (Level 4)

**N/A** — transport/CLI crate: no UI rendering, no API routes. Traced data is socket payload bytes (byte-identical by contract, never inspected — prohibition P1) and CLI/log strings, verified at string-copy level (truths 12, 15) and byte-identity level (truths 1, 5, 6, 8).

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| t2 RST leg — the previously red named test | `cargo test --test pump_m0 t2_fin_vs_rst` (this macOS host) | `test result: ok. 1 passed; 0 failed; 0 ignored` | ✓ PASS |
| CI matrix run-level verdict | `gh run view 46562297424` | `conclusion: success`; all four jobs ✓ (ubuntu/windows/macos check + musl-static); head `eca7885` | ✓ PASS |
| CI macOS-leg log scrape (full suite) | `gh run view 46562297424 --log` + grep | direct_m0 7/7, pump_m0 4/4 (incl. **`t2_fin_vs_rst ... ok`**), cli_surface 5/5, security_policy ok, profile 2/2, lib 6/6; clippy `-D warnings` Finished; musl release build Finished | ✓ PASS |
| NODELAY single-home grep | `grep -rn set_nodelay src/` | exactly `src/pump.rs:27` | ✓ PASS |
| Dial-code single-module grep | `grep -rn 'TcpStream::connect\|lookup_host' src/` | all hits in src/remote.rs only (:29,:34,:87,:132,:147) | ✓ PASS |
| Flag single-declaration + D-11 lockstep | `grep -c 'pub dial_timeout' src/cli.rs`; count of the remote example string | 1 declaration; 2 src/cli.rs + 1 test const — byte-identical lockstep | ✓ PASS |
| README-NOTE-OK | `grep -qF` both canonical sentences | both present (README.md:44) | ✓ PASS |
| Debt-marker gate | `grep -rn 'TBD\|FIXME\|XXX\|TODO\|HACK\|PLACEHOLDER'` over the 7 changed files | 0 matches | ✓ PASS |
| Disabled/skipped-test scan | `grep` for `#[ignore]`/`.skip`/`cfg` guards in the 3 test files | 0 disabled, 0 `cfg(` branches (D-07 intact) | ✓ PASS |

**Step 7b discipline:** the full workspace suite was NOT run locally this pass. Exactly one named test ran locally (`t2_fin_vs_rst` — the single truth pending evidence). Every other fixture's current green evidence is the authoritative 3-OS CI run (run 46562297424), whose log was enumerated and grepped from the saved output — never by filtered full-suite re-runs per truth.

### Probe Execution

**N/A** — no phase-declared or conventional `scripts/*/tests/probe-*.sh` probes exist (unchanged from prior pass; none in PLAN/SUMMARY, none on disk).

### Requirements Coverage

Union of PLAN frontmatter `requirements:` = {TRSP-01..05}; REQUIREMENTS.md maps exactly those five to Phase 2 (all Complete). **Orphaned IDs: none in either direction.**

| Requirement | Source Plans | Description | Status | Evidence |
| ----------- | ------------ | ----------- | ------ | -------- |
| TRSP-01 | 02-01 | Local bind + per-accept remote dial + bidirectional concurrent copy | ✓ SATISFIED | Truth 1 ✓ (echo_pipe ok in CI log). |
| TRSP-02 | 02-01 | Half-close per direction; one side's EOF never kills the reverse flow | ✓ SATISFIED | Truth 2 ✓ (t1_halfclose ok in CI log). |
| TRSP-03 | 02-01/02-02/02-03 | FIN vs RST observably distinct; dial-timeout bounds + surfaces as client reset | ✓ SATISFIED (behavior complete) | Truths 3, 6, 9, 10, 11 — t2 now local-green AND 3-OS CI green; D-04 chain green. |
| TRSP-04 | 02-01 | TCP_NODELAY on every hop socket via one helper | ✓ SATISFIED | Truth 4 ✓ (behavioral + structural). |
| TRSP-05 | 02-01/02-02/02-03 | Target resolves/dials remote-side only; dual-hosts proof | ✓ SATISFIED | Truths 5, 6 ✓ (remote_only_resolution + dial_fail ok in CI log). |

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/direct_m0.rs | TRSP-01/03/05, D-02/D-05 | 7 | 0 | no | Behavioral (byte-identity, ErrorKind::ConnectionReset, Instant ceilings) | PASS (7/7 ok in CI log) |
| tests/pump_m0.rs | TRSP-02/03/04 | 4 | 0 | no | Behavioral (Ok(0) vs ConnectionReset, value asserts) | PASS (4/4 ok in CI log; t2 also local-green this pass) |
| tests/cli_surface.rs | TRSP-03/05, D-03, CR-01 | 5 | 0 | no | Behavioral (exit codes, stderr/stdout predicates) | PASS (5/5 ok in CI log) |
| tests/security_policy.rs, tests/profile.rs, lib | Phase-1 regression | 5/2/6 | 0 | no | Behavioral/value | PASS (ok in CI log; prior local pass 5/5, 2/2, 6/6) |

**Disabled tests on requirements:** 0. **Circular patterns detected:** 0. **Insufficient assertions:** 0 — every fixture asserts specific values/error-kinds/timing ceilings, never mere existence.

### Anti-Patterns Found

No blockers, no new warnings from this pass's scan: debt-marker gate 0 matches across all 7 changed files; no stubs, no empty implementations, no hollow values; test files carry no `#[ignore]`/skip and no `cfg` branches (D-07 discipline intact, in the rewritten fixture too). Per the re-verification evidence gate (#3304), the six review findings below all lack deterministic evidence (no failing named test, no reproducible red artifact) — the five carried findings predate the gap-closure round unflagged, and IN-06 is graded info on an unchanged-assertion fixture — so **none is blocking**; all six are recorded in the frontmatter `advisory:` list with the user's UAT deferral noted:

| File | Line | Finding | Severity | Verdict disposition |
| ---- | ---- | ------- | -------- | ------------------- |
| src/remote.rs | 49,96-109 | **WR-06 (open, warning):** stale pooled ready connection — first client after idle ≥15 s gets a spurious silent reset | ⚠️ Warning | Advisory (no failing named test); user no-ship at M0, deferred to later milestone (UAT test 5). |
| src/remote.rs | 123-129 | **WR-07 (open, warning):** `resolver.resolve()` unbounded — stalled DNS breaks the 2 s rhythm and the dial-timeout semantics | ⚠️ Warning | Advisory (stall not injectable); user no-ship at M0, deferred (UAT test 5). |
| src/remote.rs | 127-153 | **IN-03 (open, info):** target-stage failures double-reported; resolve failure mislabeled as dial failure | ℹ️ Info | Advisory; deferred (UAT test 5). |
| src/pump.rs | 87-91 | **IN-04 (open, info):** error arm hard-codes 0→0 byte counts → possible misleading D-06 line | ℹ️ Info | Advisory; deferred (UAT test 5). |
| src/cli.rs | 29-51 | **IN-05 (open, info):** numeric-shorthand hosts resolve to loopback/unspecified — residual CR-01 half, left optional | ℹ️ Info | Advisory; deferred (UAT test 5). |
| tests/pump_m0.rs | 146-149 | **IN-06 (new, info — 02-REVIEW.md fixture-delta re-review):** `peek`'s return count never asserted; a hypothetical EOF-returning peek would silently skip the ack-wait | ℹ️ Info | Advisory — explicit-invariant hardening; Ok(0) unreachable today, and even then the fixture fails red, never green; no failing artifact. Does not flip truth 3. |

CR-01 (empty host → remote dials its own loopback, critical) is **FIXED and user-reconfirmed** — 5dfad7b in-tree, guard at src/cli.rs:38, lock test `target_empty_host_rejected` ok in CI log, 02-SECURITY.md T-2-01 consistent, `threats_open: 0`.

### Advisory (New Scope, Unevidenced)

New-scope findings from Step 7 with no deterministic evidence — reported, not blocking, do not revert a completed must-have. Six entries (full rows in frontmatter `advisory:`): WR-06 (stale pooled ready), WR-07 (unbounded resolver await), IN-03 (double reporting), IN-04 (0→0 counts), IN-05 (numeric-shorthand hosts), and the new IN-06 (peek return-count hardening). The user recorded a deferral decision for the first five on 2026-12-01 (02-UAT.md test 5, no-ship at M0, later milestone); IN-06 is the reviewer's info-grade hardening suggestion from the fixture-delta re-review and inherits the same advisory disposition.

### Decision Coverage

`gsd_run query check.decision-coverage-verify` (re-run this pass): `{skipped: false, blocking: false, total: 9, honored: 9, not_honored: []}` — **"All trackable CONTEXT.md decisions are honored by shipped artifacts."** Non-blocking by design; recorded for drift visibility.

### Deferred Items

None in the roadmap sense — re-checked against phases 3 (M1 multiplexing), 4 (relay/pairing/crypto/reconnect) and 5 (polish/evidence net): no later phase claims empty/short-hand-host validation, hello-writer length gates, or M0 redial/ready-pool liveness. The six advisory findings are user-deferred **follow-ups recorded in 02-UAT.md** (not roadmap deferrals): they stay advisory, M0 ships without them.

### Human Verification Required

**None — all four items from the previous report's human checkpoint are discharged:**

1. ✅ **3-OS CI matrix** (was: push pending) — user authorized the push; last CI run 46562297424 at head eca7885 green on all four jobs; evidence verified first-hand this pass via `gh run view` + run-log scrape (t2_fin_vs_rst ok on all three OSes; full suite green incl. spawn suites on Linux + Windows).
2. ✅ **P1-P3 judgment-tier prohibitions** (was: LLM verdict only) — user-signed NOT VIOLATED on 2026-12-01 (02-UAT.md test 4, user-confirmed, evidence sites cited).
3. ✅ **5 open advisory findings disposition** (was: awaiting maintainer) — user dispositioned: deferred with reason + written no-ship-at-M0 for WR-06/WR-07 (02-UAT.md test 5, Deferred Follow-Ups).
4. ✅ **UAT CR-01 re-confirmation** (optional) — user re-confirmed on the current tree (02-UAT.md test 2 user_reconfirm 2026-12-01); UAT G-02-2 resolved.

One present-but-behavior-unverified truth existed in the prior report (`t2`, behavior_unverified 1). It is upgraded to VERIFIED by this round's behavioral evidence — the single named test passing locally AND on the authoritative 3-OS CI — so `behavior_unverified: 0` and no item is routed to human verification.

### Gaps Summary

The decision tree is walked in order: **Rule 1** — no truth FAILED, no artifact MISSING/STUB, no key link NOT_WIRED, no blocker anti-pattern, debt-marker gate clean → not `gaps_found`. **Rule 2** — the human-verification section is empty (the one behavior-unverified truth is now behaviorally proven on local macOS + 3-OS CI; the judgment-tier prohibitions are user-signed; the advisories are user-deferred with recorded reasons; the CI push happened and is verified) → not `human_needed`. **Rule 3** → **passed, 15/15**. The phase goal is evidence-complete: all five ROADMAP success criteria have CI-green, named-fixture proofs on all three OSes at a head identical to the current source tree, with the Phase-1 surfaces (config/main/policy/relay, security & profile suites, musl-static release) regression-green in the same run. What remains after the phase are six advisory, M0-hardening follow-ups recorded as deferred in 02-UAT.md — none of which falsifies a must-have.

---

_Verified: 2026-12-01T02:55:00Z_
_Verifier: Claude (gsd-verifier)_
