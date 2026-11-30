---
phase: 02-direct-mode-m0
verified: 2026-11-30T15:15:01Z
status: human_needed
score: 14/15 must-haves verified
covered_files: [".planning/phases/02-direct-mode-m0/02-01-PLAN.md", ".planning/phases/02-direct-mode-m0/02-01-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-02-PLAN.md", ".planning/phases/02-direct-mode-m0/02-02-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-03-PLAN.md", ".planning/phases/02-direct-mode-m0/02-03-SUMMARY.md", "Cargo.toml", "README.md", "src/cli.rs", "src/lib.rs", "src/local.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/direct_m0.rs", "tests/pump_m0.rs"]
covered_digest: "v4:sha256:85d1c6917bf7495ab1aa23414d679a0bcb4b1de234b8590e4b48bf0454e413e8"
behavior_unverified: 1
overrides_applied: 0
re_verification:
  previous_status: human_needed
  previous_score: 6/15
  gaps_closed:
    - "CR-01 empty-host parse acceptance — FIXED: 5dfad7b landed in the current tree (src/cli.rs:38-42 rejects empty and whitespace-padded hosts; port 0 rejected at :24-27 and :44-46); locked by tests/cli_surface.rs:130-153 target_empty_host_rejected — green this pass; 02-SECURITY.md T-2-01 mitigation text now matches the real chain (status verified, threats_open 0)."
    - "WR-01..WR-05 / IN-01..IN-02 (8 open review findings from the prior pass) — all 8 fixed and re-verified against current source (02-REVIEW-DISPOSITION.md: 8 fixed / 13 total; WR-01 real length gate pump.rs:107-115, WR-02 READY_OP_TIMEOUT remote.rs:49,85-109, WR-03 try_reserve local.rs:74-89, WR-04 log+backoff local.rs:57-61, WR-05 reset on re-parse remote.rs:116-122, IN-01 error-kind classification pump.rs:73-86, IN-02 async lookup_host tests/direct_m0.rs:697-707)."
    - "dial_timeout_parse leg (b) `--dial-timeout -1` stderr names --dial-timeout — FIXED this run via allow_hyphen_values on RemoteArgs.dial_timeout (src/cli.rs:123, commit 969eccb); cli_surface 5/5 green this pass."
    - "Dev-host linker blocker (cc exit 69 / Xcode license) — GONE: cargo test executes locally. 8 of the 9 previously PRESENT_BEHAVIOR_UNVERIFIED truths upgraded to VERIFIED by local single-target runs this pass."
    - "02-SECURITY.md T-2-01 mitigation-text falsification — resolved (register text updated to the real parse_str chain); threats_open 0."
  gaps_remaining:
    - "t2_fin_vs_rst RST leg — locally red on macOS (platform differential: FIN observed before the forced RST lands; tests/pump_m0.rs:164 'a forced RST must read as an error, not Ok: 0'); 3-OS CI is the authority per the locked local-red/CI-green contract; user decision this run: leave the fixture unchanged (no cfg guards)."
    - "3-OS CI matrix has never run on the phase-2 tree — the push is the user's own action (origin/HEAD tracking at 91a7aee)."
    - "The 3 judgment-tier prohibitions (P1-P3) await human sign-off — non-authoritative LLM verdicts NOT VIOLATED recorded."
    - "5 open advisory review findings (WR-06/WR-07 warnings; IN-03..IN-05 info) await maintainer disposition (02-REVIEW-DISPOSITION.md: 5 open / 13 total)."
  regressions: []
advisory:
  - finding: "WR-06 — Stale pooled ready connection: the remote's 15 s READY_OP_TIMEOUT hello-read abandonment leaves a dead socket parked in the capacity-1 pool; the first client after an idle ≥15 s gets a spurious, silent ConnectionReset while the remote is healthy and re-dialing (02-REVIEW.md)."
    category: architectural
    reason: "Liveness/UX defect on the production path (D-02 spurious-reset family); no failing named test exists — all production fixtures (echo_pipe, dial_fail, redial, bounded_wait) are green, and no idle-15 s fixture exists. Resolution: bounded pool retry on stale-ready (proposed) or explicit deferral with reason."
    evidence_status: "none provided (review reasoning only; no deterministic failing artifact)"
  - finding: "WR-07 — `resolver.resolve()` is unbounded: a stalling DNS resolution breaks the D-05 2 s re-dial rhythm and defeats the --dial-timeout bound that covers the connect immediately after it."
    category: architectural
    reason: "The only dial-path await without a timeout cap; no failing named test (resolution stall is not injectable in the current harness). Resolution: bound the resolve await or explicit deferral with reason."
    evidence_status: "none provided (review reasoning only; no deterministic failing artifact)"
  - finding: "IN-03 — Target-stage failures are double-reported (two INFO lines per failed attempt, one mislabeled as a dial failure despite being a resolve failure)."
    category: other
    reason: "Log-noise vs the D-05 one-line-per-attempt contract; cosmetic. Resolution: single-line reporting or explicit deferral."
    evidence_status: "none provided (review reasoning only)"
  - finding: "IN-04 — The pump error arm hard-codes 0→0 byte counts, so the D-06 close line can report '0 → 0 bytes' after real traffic flowed."
    category: other
    reason: "Cosmetic misreport on the error path; copy_bidirectional does not return partial counts on error. Resolution: note-and-accept or explicit deferral."
    evidence_status: "none provided (review reasoning only)"
  - finding: "IN-05 — Legacy numeric-shorthand hosts (`2130706433:5432`, `127.1:5432`, `0:5432`) still parse and resolve via inet_aton semantics to loopback/unspecified addresses — the residual half of CR-01's typo surface the CR-01 fix explicitly left open as optional."
    category: security
    reason: "Same self-dial misdelivery class as CR-01 but graded info by the reviewer and left open by the recorded fix scope; empirically re-verified by the reviewer on macOS. Resolution: reject at parse_str or explicit deferral with reason."
    evidence_status: "none provided (review's getaddrinfo observation; no failing named test)"
behavior_unverified_items:
  - truth: "TRSP-03 (SC3): graceful close reads Ok(0) while a socket2-forced RST reads ErrorKind::ConnectionReset, one portable shape — t2_fin_vs_rst"
    test: "Run `cargo test --test pump_m0 t2_fin_vs_rst` on the 3-OS CI matrix (Linux + Windows authoritative; macOS leg documents the differential)."
    expected: "Both legs pass: the graceful leg reads Ok(0), and the RST leg reads Err with ErrorKind::ConnectionReset under the unified D-07 assertion shape with no cfg branches — per the locked local-red/CI-green contract, 3-OS CI is the authority."
    why_human: "The code is present and wired (reset + armed-close chain pump.rs:34-36,62-94) and the graceful leg passes locally; the standalone RST leg is locally red on macOS — the FIN reaches the reader before the forced RST lands ('a forced RST must read as an error, not Ok: 0', tests/pump_m0.rs:164, captured this pass). The production D-04 reset chain surfaces ConnectionReset on this same host (dial_fail_resets_client_keeps_listener and dial_timeout_applies green), so the anomaly is isolated to the fixture's standalone RST delivery on macOS; per the user's decision the fixture stays unchanged and CI owns the verdict. Never a FAILED truth — code present + wired, no weakening."
human_verification:
  - test: "Push the phase-2 tree and run the 3-OS GitHub Actions CI matrix (fmt --check → clippy -D warnings → cargo test --all-targets) until all legs are green."
    expected: "Every fixture passes on all three OSes — closing TRSP-03/t2 above (the last behavior-unverified truth), and confirming the whole suite (direct_m0 7, pump_m0 4, cli_surface 5, security_policy 5, profile 2, lib 6) on Linux and Windows. This also retires the pending CI-gap G-02-1 in 02-UAT.md."
    why_human: "GitHub-runner runs are not executable from this session; origin/HEAD tracking is still 91a7aee — the push is the user's own action, still pending."
  - test: "Sign off the 3 judgment-tier prohibitions from 02-01-PLAN frontmatter (P1 no payload bytes in any log; P2 hello carries exactly [version][length][target]; P3 no unrecognized connection silently parked or dropped)."
    expected: "Confirm the recorded non-authoritative LLM verdicts (NOT VIOLATED) against the cited lines: log sites at src/local.rs:70,86,122,127,133 and src/remote.rs:62,127,137,143,151,161-166; the frame at src/pump.rs:100-121; the exhaustive routing at src/local.rs:62-90 — or override with a human finding."
    why_human: "Judgment-tier must-NOT checks require explicit human resolution per the gsd-core judgment-tier prohibition contract; an LLM verdict is recorded, never authoritative."
  - test: "Disposition the 5 open advisory findings (02-REVIEW-DISPOSITION.md: WR-06, WR-07, IN-03, IN-04, IN-05) — fix or explicitly record deferred with a reason."
    expected: "Each of the 5 rows moves from open to fixed/deferred; WR-06 (stale pooled ready) and WR-07 (unbounded resolver await) at minimum receive a written ship/no-ship decision."
    why_human: "Severity/judgment calls between hardening fixes and formal follow-up belong to the maintainer; none of the five falsifies a must-have truth (advisory, not verdict failures)."
  - test: "(Optional) Re-confirm CR-01 against the current tree."
    expected: "`pullpipe::cli::TargetAddr::parse_str` rejects `:5432` / ` :443` and `--target ':5432'` exits 2 naming --target; unlock the UAT blocker note G-02-2 / test 2, which was written 2026-10-27T03:45:47Z against the pre-fix tree — the fix (5dfad7b) landed at 2026-10-27T11:50:59+0800, ~5 minutes after the note."
    why_human: "The user's UAT note recorded 'still not fixed' on the pre-fix tree; this pass independently confirmed the fix present (src/cli.rs:38-42) and its lock test green (tests/cli_surface.rs:130 target_empty_host_rejected), but the UAT record itself is the user's file and is not modified here."
---

# Phase 2: Direct Mode (M0) Verification Report

**Phase Goal:** Users can transparently map a remote TCP service onto a local `127.0.0.1` port in direct mode with full TCP semantic fidelity — bidirectional pump, T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote-side per-dial resolution. The pump built here is reused unchanged by every later phase; the listener is decoupled from connection/tunnel lifetime and dial failures fail the local accept fast (T6 groundwork now, so reconnect never forces a restructure).
**Verified:** 2026-11-30T15:15:01Z
**Status:** human_needed
**Re-verification:** Yes — re-verification after the 8 fix commits + the `allow_hyphen_values` run (previous report 2026-10-26, status human_needed, score 6/15, v3 digest — stale, overwritten).

**MVP-mode note (advisory, phase-1 precedent):** ROADMAP.md marks this phase `mode: mvp`; `gsd_run query user-story.validate` on the ROADMAP goal returns `valid: false` (re-run this pass). Per the recorded phase-1 direction (01-VERIFICATION.md), standard goal-backward verification is applied against the ROADMAP goal + its 5 success criteria instead of the MVP user-flow guard; no User Flow Coverage table. No verdict impact.

## Goal Achievement

The phase goal is now **behaviorally proven on this host**, which was the entire gap of the stale report. The dev-host linker blocker is gone: `cargo test` executes locally, and this pass ran every relevant suite as single-target runs — **lib 6/6, cli_surface 5/5 (including the fixed `dial_timeout_parse` leg (b) and `target_empty_host_rejected`), direct_m0 7/7, pump_m0 3/4, security_policy 5/5, profile 2/2 — all green except `t2_fin_vs_rst`'s isolated RST leg, which is locally red on macOS (platform differential: the FIN reaches the reader before the forced RST lands — `Ok(0)` observed at tests/pump_m0.rs:164)**. The production reset chain is not implicated: `dial_fail_resets_client_keeps_listener` and `dial_timeout_applies` prove client-observed `ConnectionReset` on this same host. Per the user's decision (regression gate), the t2 fixture stays unchanged and the 3-OS CI matrix is the authority for its RST leg, so truth 3 lands in `behavior_unverified` instead of VERIFIED — honest, per the locked local-red/CI-green contract: not a FAILED truth (the code is present, wired, and the test exists), and not VERIFIED on local presence.

All 8 fix commits (CR-01, WR-01..WR-05, IN-01, IN-02) are verified in the current tree, CR-01's security-register falsification is closed (02-SECURITY.md T-2-01 text matches the real chain, `threats_open: 0`), and the 02-REVIEW-DISPOSITION ledger (8 fixed / 5 open advisory) is consistent with source. What remains for humans: the 3-OS CI evidence (push is the user's action), the judgment-tier prohibition sign-offs, disposition of the 5 open advisory findings, and the optional UAT re-confirmation of CR-01 (the UAT blocker note predates the fix by ~5 minutes).

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | TRSP-01 (SC1): client on local 127.0.0.1 round-trips payload byte-identically through accept → hello → ready → remote dial → pump | ✓ VERIFIED | `cargo test --test direct_m0` this pass: `echo_pipe` ok (7/7 green, 2.05 s) — byte-identity assert tests/direct_m0.rs:206-209 holds over production classify → client channel → bounded-wait serve → hello → injected resolve → dial → pump. |
| 2 | TRSP-02 (SC2): half-close per direction; one side's EOF never kills the reverse flow | ✓ VERIFIED | `cargo test --test pump_m0` this pass: `t1_halfclose` ok — mid-flow shutdown(WR) propagates while the reverse stream delivers every response byte; report Graceful with both directions (tests/pump_m0.rs:76-106). |
| 3 | TRSP-03 (SC3): FIN and RST stay observably distinct (graceful Ok(0) vs ConnectionReset), one portable shape | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | Code wired (reset linger-0 pump.rs:34-36; both-halves reset 69-92). Graceful leg passes; RST leg locally red on macOS — captured this pass: `a forced RST must read as an error, not Ok: 0` (tests/pump_m0.rs:164). Platform differential only: the production D-04 chain surfaces ConnectionReset on this same host (truths 6, 9 green). User decision: fixture unchanged; 3-OS CI is the authority. See `behavior_unverified_items`. |
| 4 | TRSP-04 (SC4): TCP_NODELAY on every socket of every hop via one grep-checkable helper | ✓ VERIFIED | `cargo test --test pump_m0` this pass: `nodelay_helper` ok (behavioral leg a + structural leg b). `grep -rn set_nodelay src/` → exactly src/pump.rs:27; applied at every accept (local.rs:106,112) and every dial (remote.rs:95,156). |
| 5 | TRSP-05 (SC5a): target resolves + dials remote-side ONLY, dual-hosts proven with zero hosts edits | ✓ VERIFIED | `cargo test --test direct_m0` this pass: `remote_only_resolution` ok — recorded resolver request exactly `("corp-db.invalid", 5432)`, byte-identical echo via the injected-only address, local `lookup_host` must-fail under a 5 s cap (IN-02 fix, tests/direct_m0.rs:697-707). |
| 6 | TRSP-05 (SC5b): a failed remote dial fails the local accept fast (client reset) while the listener keeps serving | ✓ VERIFIED | `cargo test --test direct_m0` this pass: `dial_fail_resets_client_keeps_listener` ok — flow 1 read Err(ConnectionReset) (never Ok(0)), swap → wait-for-ready → flow 2 byte-identical with the serve task alive (tests/direct_m0.rs:319-371). |
| 7 | D-02: empty ready pool → accept reset after READY_WAIT (1000 ms) + one INFO line, serve loop survives | ✓ VERIFIED | `cargo test --test direct_m0` this pass: `bounded_wait_reset` ok — reset inside READY_WAIT + 3 s slack (8 s cap never fired), serve task alive, late L2 + redial serves flow 2 byte-identically (tests/direct_m0.rs:420-494). |
| 8 | D-01/D-05: after a flow ends the remote re-dials on the fixed 2000 ms interval and the next flow is served without a wait | ✓ VERIFIED | `cargo test --test direct_m0` this pass: `redial_keeps_ready` ok — flow 1 byte-identical, client close, L2 accept counter re-dial within the 10 s deadline, flow 2 immediate (tests/direct_m0.rs:544-591). |
| 9 | D-03 behavioral half: Some(1 s) timeout surfaces client-side as ConnectionReset within a 5 s ceiling; None leg same shape on instant refusal | ✓ VERIFIED | `cargo test --test direct_m0` this pass: `dial_timeout_applies` ok — TEST-NET leg reset under the 5 s client-side ceiling (8 s cap untouched) + None leg same reset shape via plain connect (tests/direct_m0.rs:839-852). |
| 10 | D-03 binding: `timeout_from_flag(secs)` → 0⇒None / n⇒Some(Duration::from_secs(n)), fed into redial_loop from run() | ✓ VERIFIED | `cargo test --test cli_surface` this pass: `dial_timeout_binding` ok — 0⇒None, 1/10⇒Some asserted (tests/cli_surface.rs:196-209); wired run()→redial_loop (remote.rs:176-178). |
| 11 | CLI contract: `remote --help` names `--dial-timeout` + `[default: 10]`; `abc`/`-1` exit 2 naming the flag; remote-only | ✓ VERIFIED | `cargo test --test cli_surface` this pass: 5/5 ok — `help_per_role` (flag + default on remote, `.not()` on local) and `dial_timeout_parse` legs (a) abc exit 2 naming the flag, (b) `-1` exit 2 naming the flag — leg (b) FIXED this run via `allow_hyphen_values` (src/cli.rs:123, commit 969eccb), (c) remote-only. |
| 12 | D-11 byte-identity: shipped after_help remote examples carry the flag, byte-identical to the REMOTE_EXAMPLE const | ✓ VERIFIED | grep: both surfaces (src/cli.rs:65 top-level, :81 remote role) carry exactly `pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10`, byte-identical to tests/cli_surface.rs:17; `help_per_role` const-based assertions pass at runtime. |
| 13 | SINGLE-ACCEPT ROUTING: one classify loop routes both kinds to terminating handlers, no unhandled accept branch; production Client branch fixture-covered | ✓ VERIFIED | Code read: exhaustive match over the sealed 2-variant AcceptKind (local.rs:24-28); classify total (32-38); both arms terminating with capacity-1 overflow reset+log (62-90); `production_client_routing` ok this pass (unit legs + end-to-end echo). |
| 14 | D-01/D-05/D-09 topology: capacity-1 ready pool, peer-IP classifier as pub fn + injectable param, channel(1) client handoff, fixed 2000 ms redial with one log line per fail, RPITIT TargetResolver seam, dial code in no other module | ✓ VERIFIED | Source read + greps: mpsc::channel(1) both (local.rs:158-159); `pub fn classify` + feeder param (local.rs:32,47-52); REDIAL_INTERVAL 2 s + one line per failure (remote.rs:40,62); RPITIT seam (remote.rs:24-27) monomorphized via generics; `grep` confirms all three `TcpStream::connect` sites + `lookup_host` live in src/remote.rs only (87,132,147,34). |
| 15 | M0 boundary docs: README carries the two canonical classification sentences | ✓ VERIFIED | README.md:44 carries both verbatim: "same-host remote forwarding is unsupported…" and "classified as a ready connection and logged, never silently dropped" (grep -qF re-run this pass). |

**Score:** 14/15 truths verified (14 ✓ VERIFIED; 1 present-but-behavior-unverified; 0 FAILED). No coincidental-reliance flags: every ordering the fixtures depend on is enforced by the fixtures' own waits-for-ready and the production code's explicit sequencing; the L2 always-Ready feeder is the documented Pattern-4 substitution for input the real remote caller supplies.

### Prohibitions (must-NOT checks — 02-01-PLAN frontmatter `flagged: true`, judgment-tier)

| # | Requirement | Statement (abridged) | Disposition (non-authoritative LLM judgment) | Evidence |
|---|-------------|---------------------|----------------------------------------------|----------|
| P1 | TRSP-01 privacy | MUST NOT write payload bytes into any log/diagnostic channel | NOT VIOLATED — flagged for human review | Re-read every log site against the current tree: local.rs:70,86,122,127,133; remote.rs:62,127,137,143,151,161-166 log addresses/target/counts/reason only; pump logs nothing; no payload-content path exists. |
| P2 | TRSP-05 privacy | Hello MUST carry exactly [version][length][target string] | NOT VIOLATED — flagged for human review | write_hello frames version byte + u16-BE len + target payload only, with the WR-01 real length gate before the buffer (pump.rs:100-121). |
| P3 | TRSP-05 transparency | MUST NOT silently park/drop any unclassified connection | NOT VIOLATED — flagged for human review | classify total over IpAddr (local.rs:32-38); both arms terminating (62-90), overflow reset + named INFO line each; README.md:44 mirrors the rule for users. |

### Required Artifacts

`gsd_run query verify.artifacts` re-run this pass: **02-02 3/3 all_passed, 02-03 2/2 all_passed**; 02-01 3/4 with the same engine false negative as the prior pass — "Missing export: pub fn read_hello / pub fn pump" — both exist as `pub async fn` (pump.rs:127, :62); the literal `pub fn` matcher misses async fns. Verified by full read.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml` | socket2 `=0.6.5` main dep + tokio `time,sync` features | ✓ VERIFIED | Line 21 `socket2 = "=0.6.5"`; line 23 tokio features include `"time", "sync"`; Cargo.lock consistent. |
| `src/lib.rs` | `pub mod pump;` registered | ✓ VERIFIED | Present, alphabetical, between policy and relay. |
| `src/pump.rs` | Single home of TCP truth | ✓ VERIFIED | Re-read (147 lines): HELLO_VERSION, MAX_TARGET_LEN, configure_tcp (only nodelay site), reset (only SO_LINGER touch), CloseReason (IN-01 fix), pump, write_hello (WR-01 gate), read_hello. WIRED via local.rs:15 + remote.rs:15. |
| `src/local.rs` | classifier, single-accept feeder, bounded-wait serve, capacity-1 pool | ✓ VERIFIED | Re-read (169 lines): READY_WAIT 1000 ms, classify, feeder with WR-03/04 fixes, serve with D-02/D-04 wiring; channels at :158-159. |
| `src/remote.rs` | TargetResolver seam, GetAddrInfo, redial_loop, timeout plumbing, D-04 resets | ✓ VERIFIED | Re-read (196 lines): RPITIT trait, READY_OP_TIMEOUT (WR-02), dial_ready_and_serve with WR-05 reset, timeout_from_flag. |
| `src/cli.rs` | RemoteArgs.dial_timeout flag surface + CR-01 empty-host rejection | ✓ VERIFIED | Re-read (137 lines): flag at :119-126 with `allow_hyphen_values`; parse_str empty/whitespace-host guard :38-42; after_help at :65/:81. |
| `src/relay.rs` | relay untouched seam; no nodelay literal | ✓ VERIFIED | No `set_nodelay` literal (grep); seam comments intact. |
| `tests/direct_m0.rs` | 7 fixtures on the 02-01 harness | ✓ VERIFIED (exists/substantive/wired) | All 7 read; production loops exercised via injected seams; 7/7 green this pass. |
| `tests/pump_m0.rs` | t1_halfclose, t2_fin_vs_rst, hello_roundtrip, nodelay_helper | ✓ VERIFIED (exists/substantive/wired) | All 4 read; WR-01 over-long leg in hello_roundtrip; 3/4 green locally, t2 RST leg → CI. |
| `tests/cli_surface.rs` | help_per_role, usage_errors, dial_timeout_parse, dial_timeout_binding, target_empty_host_rejected | ✓ VERIFIED (exists/substantive/wired) | All 5 read; CR-01 unit + CLI legs at :130-153; 5/5 green this pass. |
| `README.md` | Direct mode (M0) section, two canonical sentences | ✓ VERIFIED | Line 44 carries both sentences verbatim. |

No MISSING, no STUB, no ORPHANED artifacts.

### Key Link Verification

`gsd_run query verify.key-links` re-run: all three plans return `all_verified: false` (02-01 1/5, 02-02 0/3, 02-03 0/3) — but every failure's detail is **"Source file not found (from: must be a relative file path…)"**: the plans write `from:` with a parenthetical component (e.g. `src/local.rs (feeder)`), which the engine treats as a path miss. Plan-syntax issue, not wiring. All 11 links manually traced in current source:

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| local.rs feeder | local.rs serve | client handoff channel(1) | ✓ WIRED | Client arm try_reserve → permit.send (local.rs:82-88) → serve's `client_rx.recv()` (:105); Ready arm → pool (:66-72). |
| local.rs serve | pump.rs pump | configure_tcp both sockets, write_hello, spawn | ✓ WIRED | local.rs:106,112,117,124-129; non-Graceful logs the D-04 line (:127) inside the spawned task — flow errors never exit the loop. |
| remote.rs redial_loop | pump.rs pump | bounded ready dial → hello → resolve → timeout-wrapped dial → pump | ✓ WIRED | remote.rs:85-96 (READY_OP_TIMEOUT), :96-110 (hello validation), :116-122 (re-parse reset), :123-129 (resolve), :131-155 (timeout/plain dial), :156-160 (configure + pump); D-04 resets at :99,:103,:107,:119,:126,:136,:142,:150,:157. |
| pump.rs write_hello | pump.rs read_hello | 3-byte versioned frame validated before allocation and dial | ✓ WIRED | write pump.rs:100-121 (length gate :107-115); read :127-147 (version → length-before-alloc → UTF-8 → parse_str). |
| Cargo.toml | src/local.rs / src/remote.rs | tokio time+sync, socket2 | ✓ WIRED | Cargo.toml:21,23 consumed at local.rs:10-11 / remote.rs:11. |
| src/cli.rs RemoteArgs | src/remote.rs run | timeout_from_flag → redial_loop | ✓ WIRED | cli.rs:119-126 → remote.rs:176-178 → :190-195 → redial_loop param :55. |
| src/remote.rs timeout wrap | src/pump.rs reset | timed-out target dial resets the ready half → local pump resets client | ✓ WIRED | remote.rs:141-144 → pump.rs:69-92. |
| tests REMOTE_EXAMPLE | src/cli.rs after_help | D-11 byte-identity | ✓ WIRED | cli_surface.rs:17 == cli.rs:65 == cli.rs:81 (grep, this pass). |
| tests/direct_m0.rs injected resolver | src/remote.rs redial_loop | recording TargetResolver swapped per test; production loop byte-identical | ✓ WIRED | direct_m0.rs:53-94 (FixedResolver + AskedLog); redial_loop generic (remote.rs:55-70) monomorphized. |
| tests/direct_m0.rs L2 feeder | src/local.rs feeder/serve | L1 production classify; L2 always-Ready; production loops run unmodified | ✓ WIRED | direct_m0.rs:137-146; bounded-wait/reset/redial paths exercised. |
| README.md Direct-mode section | src/local.rs classify rule | two canonical sentences match the shipped rule | ✓ WIRED | README.md:44 == local.rs:32-38. |

No NOT_WIRED, no PARTIAL (manual trace) — engine false negatives are syntax-driven, unchanged from the prior pass.

### Data-Flow Trace (Level 4)

**N/A** — transport/CLI crate: no UI rendering, no API routes. Traced data is socket payload bytes (byte-identical by contract, never inspected — prohibition P1) and CLI/log strings, verified at string-copy level (truths 12, 15) and byte-identity level (truths 1, 5, 6, 8).

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Phase-2 e2e + failure/lifecycle fixtures (7) | `cargo test --test direct_m0` | 7/7 ok in 2.05 s — echo_pipe, production_client_routing, remote_only_resolution, bounded_wait_reset, dial_timeout_applies, redial_keeps_ready, dial_fail_resets_client_keeps_listener | ✓ PASS |
| Pump contract fixtures (4) | `cargo test --test pump_m0` | 3/4 ok — t1_halfclose, hello_roundtrip, nodelay_helper; **t2_fin_vs_rst FAILED** (MACOS RST-leg differential, captured) | 3 ✓ PASS / 1 ✗ FAIL (local; → CI authority) |
| CLI contract (5 incl. CR-01 lock test) | `cargo test --test cli_surface` | 5/5 ok in 0.60 s — help_per_role, usage_errors, target_empty_host_rejected, dial_timeout_parse (all 3 legs incl. fixed `-1`), dial_timeout_binding | ✓ PASS |
| Library unit tests | `cargo test --lib` | 6/6 ok | ✓ PASS |
| Regression: phase-1 targets | `cargo test --test security_policy` / `--test profile` | 5/5 + 2/2 ok | ✓ PASS |
| NODELAY single-home grep | `grep -rn set_nodelay src/` | exactly `src/pump.rs:27` | ✓ PASS |
| Dial-code single-module grep | `grep -rn 'TcpStream::connect\|lookup_host' src/` | all hits in src/remote.rs only | ✓ PASS |
| README-NOTE-OK | `grep -qF` both canonical sentences | both present (README.md:44) | ✓ PASS |
| EXAMPLE-LOCKSTEP | byte-compare REMOTE_EXAMPLE vs both after_help lines | identical (cli_surface.rs:17 == cli.rs:65 == cli.rs:81) | ✓ PASS |
| Debt-marker gate | `grep -rn 'TBD\|FIXME\|XXX\|TODO\|HACK\|PLACEHOLDER'` over the 7 changed files | 0 matches | ✓ PASS |
| Disabled/skipped-test scan | `grep` for `#[ignore]`/`.skip`/cfg guards in the 3 test files | 0 disabled, 0 `cfg(` branches | ✓ PASS |

**Step 7b discipline:** the full workspace suite (`cargo test`) was NOT run this pass; six single-target runs plus greps produced all evidence. Each behavior-dependent truth is proven by its named fixture running inside its own target binary, never by a filtered full run.

### Probe Execution

**N/A** — no phase-declared or conventional `scripts/*/tests/probe-*.sh` probes exist (discovery re-run this pass: none in PLAN/SUMMARY, none on disk).

### Requirements Coverage

Union of PLAN frontmatter `requirements:` = {TRSP-01..05}; REQUIREMENTS.md maps exactly those five to Phase 2 (all Complete). **Orphaned IDs: none in either direction.**

| Requirement | Source Plans | Description | Status | Evidence |
| ----------- | ------------ | ----------- | ------ | -------- |
| TRSP-01 | 02-01 | Local bind + per-accept remote dial + bidirectional concurrent copy | ✓ SATISFIED | Truth 1 ✓ (echo_pipe green). |
| TRSP-02 | 02-01 | Half-close per direction; one side's EOF never kills the reverse flow | ✓ SATISFIED | Truth 2 ✓ (t1_halfclose green). |
| TRSP-03 | 02-01/02-02/02-03 | FIN vs RST observably distinct; dial-timeout bounds + surfaces as client reset | ✓ SATISFIED (code+behavior) · ⚠️ t2 RST leg → 3-OS CI | Truths 3, 6, 9, 10, 11 (D-04 chain green; t2 standalone leg macOS-differential). |
| TRSP-04 | 02-01 | TCP_NODELAY on every hop socket via one helper | ✓ SATISFIED | Truth 4 ✓ (behavioral + structural). |
| TRSP-05 | 02-01/02-02/02-03 | Target resolves/dials remote-side only; dual-hosts proof | ✓ SATISFIED | Truths 5, 6 ✓ (remote_only_resolution + dial_fail green). |

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/direct_m0.rs | TRSP-01/03/05, D-02/D-05 | 7 | 0 | no | Behavioral (byte-identity, ErrorKind::ConnectionReset, Instant ceilings) | PASS |
| tests/pump_m0.rs | TRSP-02/03/04 | 4 | 0 | no | Behavioral (Ok(0) vs ConnectionReset, value asserts) | PASS |
| tests/cli_surface.rs | TRSP-03/05, D-03, CR-01 | 5 | 0 | no | Behavioral (exit codes, stderr/stdout predicates) | PASS |

**Disabled tests on requirements:** 0. **Circular patterns detected:** 0 (no fixture-write or baseline-capture patterns). **Insufficient assertions:** 0 — every fixture asserts specific values/error-kinds, not mere existence.

### Anti-Patterns Found

No new anti-patterns from this pass's scan: debt-marker gate 0 matches across all 7 changed files; no stubs, no empty implementations, no hollow values; test files carry no `#[ignore]`/skip and no `cfg` branches (D-07 discipline intact). The findings below are the 5 open entries from 02-REVIEW.md / 02-REVIEW-DISPOSITION.md, re-verified as present in source and dispositioned per the evidence gate:

| File | Line | Finding | Severity | Impact / verdict disposition |
| ---- | ---- | ------- | -------- | ---------------------------- |
| src/remote.rs | 49,96-109 | **WR-06 (open, warning):** stale pooled ready — remote's 15 s hello deadline abandons a pooled connection the local side never observes; first client after idle ≥15 s gets a spurious, silent reset | ⚠️ Warning | Liveness/UX on the production path; no failing named test (no idle-15 s fixture — all production fixtures green). Advisory + maintainer disposition. |
| src/remote.rs | 123-129 | **WR-07 (open, warning):** `resolver.resolve()` unbounded — stalled DNS breaks the 2 s rhythm and defeats the dial-timeout semantics | ⚠️ Warning | Same family as WR-02 (whose fix bounds connect; resolve is not injectable in the harness). Advisory + maintainer disposition. |
| src/remote.rs | 127-153 | **IN-03 (open, info):** target-stage failures double-reported; resolve failure mislabeled as dial failure | ℹ️ Info | Log noise vs D-05. Advisory. |
| src/pump.rs | 87-91 | **IN-04 (open, info):** error arm hard-codes 0→0 byte counts → D-06 can claim "0 → 0 bytes" after real traffic | ℹ️ Info | Cosmetic misreport. Advisory. |
| src/cli.rs | 29-51 | **IN-05 (open, info):** numeric-shorthand hosts still resolve via inet_aton semantics to loopback/unspecified — residual CR-01 half, left open by the recorded fix scope | ℹ️ Info | Security-adjacent (self-dial class), graded info + optional by the CR-01 fix. Advisory. |

CR-01 (empty host → remote dials its own loopback) is **FIXED and verified closed** this pass — see Gaps Summary.

### Advisory (New Scope, Unevidenced)

New-scope findings from Step 7 with no deterministic evidence — reported, not blocking, do not revert a completed must-have. All five entries are the open 02-REVIEW findings (frontmatter `advisory:` has the full rows):

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | WR-06 stale pooled ready connection | architectural | new-scope; review reasoning only, no failing named test — all production fixtures green locally |
| 2 | WR-07 unbounded resolver await | architectural | new-scope; no deterministic evidence (stall not injectable in the harness) |
| 3 | IN-03 double-reported target-stage failures | other | new-scope; cosmetic, no failing artifact |
| 4 | IN-04 0→0 byte counts on the error arm | other | new-scope; cosmetic, no failing artifact |
| 5 | IN-05 numeric-shorthand hosts resolve to loopback | security | new-scope; reviewer's getaddrinfo observation, no failing named test; explicitly left "optional" by the CR-01 fix |

### Decision Coverage

`gsd_run query check.decision-coverage-verify`: `{skipped: false, blocking: false, total: 9, honored: 9, not_honored: []}` — **"All trackable CONTEXT.md decisions are honored by shipped artifacts."** Non-blocking by design; recorded for drift visibility.

### Human Verification Required

One present-but-behavior-unverified truth (t2 — frontmatter `behavior_unverified_items`) plus the four consolidated items in the frontmatter `human_verification` list:

1. **Run the 3-OS CI matrix** (`fmt --check → clippy -D warnings → cargo test --all-targets`) on the phase-2 tree after the user's push — discharges the t2 RST leg across OSes and confirms the full suite (incl. security_policy/profile) on Linux + Windows. Origin/HEAD is still 91a7aee; the push is the user's own action.
2. **Sign off the 3 judgment-tier prohibitions** (P1-P3) — non-authoritative LLM verdicts NOT VIOLATED recorded above, human review recommended per the prohibition contract.
3. **Disposition the 5 open advisory findings** (WR-06, WR-07, IN-03..IN-05) — fix or explicitly record deferred with a reason.
4. **(Optional) Re-confirm CR-01 against the current tree** — the UAT note (02-UAT.md test 2, blocker) was written 2026-10-27T03:45:47Z against the pre-fix tree; the fix landed ~5 minutes later (5dfad7b, 11:50:59+0800). Current evidence is green: guard at src/cli.rs:38-42, lock test `target_empty_host_rejected` passing, 02-SECURITY.md T-2-01 updated, `threats_open: 0`.

### Deferred Items

None — checked against roadmap phases 3 (M1 multiplexing), 4 (relay/pairing/crypto/reconnect) and 5 (polish/evidence net): no later phase claims empty/short-hand-host validation, hello-writer length gates, or M0 redial/ready-pool liveness; WR-06/WR-07 are reconnect-flavored but live in M0 shipped code — conservative keep as advisory + human disposition, not deferral.

### Gaps Summary

No must-have truth is FAILED, no artifact is MISSING/STUB, no key link is NOT_WIRED, the debt-marker gate is clean, and the decision gate is 9/9 — so per the decision tree this is **not** `gaps_found`. Local runtime evidence now exists for 14 of the 15 truths (the dev-host linker blocker is gone; single-target runs this pass: lib 6/6, cli_surface 5/5, direct_m0 7/7, pump_m0 3/4, security_policy 5/5, profile 2/2), closing 8 of the 9 previously behavior-unverified truths. The status stays **human_needed** because: (1) `t2_fin_vs_rst` remains behavior-unverified — its standalone RST leg is locally red on macOS (platform differential, captured this pass), the fixture is unchanged per the user's decision, and the 3-OS CI matrix (the authority under the locked local-red/CI-green contract) has still never run on this tree (origin/HEAD at 91a7aee, push pending); (2) the 3 judgment-tier prohibitions await human sign-off per the contract; (3) the 5 open advisory findings (2 warning, 3 info) await maintainer disposition. All 8 fix commits are verified in the tree, CR-01's security-register falsification is closed, and the report is the honest state: the phase goal is implementation-complete and locally behavior-proven except the one platform-differential fixture, with CI evidence and judgment-tier sign-offs as the remaining human checkpoints.

---

_Verified: 2026-11-30T15:15:01Z_
_Verifier: Claude (gsd-verifier)_
