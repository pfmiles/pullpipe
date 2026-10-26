---
phase: 02-direct-mode-m0
verified: 2026-10-26T09:21:07Z
status: human_needed
score: 6/15 must-haves verified
covered_files: [".planning/phases/02-direct-mode-m0/02-01-PLAN.md", ".planning/phases/02-direct-mode-m0/02-01-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-02-PLAN.md", ".planning/phases/02-direct-mode-m0/02-02-SUMMARY.md", ".planning/phases/02-direct-mode-m0/02-03-PLAN.md", ".planning/phases/02-direct-mode-m0/02-03-SUMMARY.md", "Cargo.toml", "README.md", "src/cli.rs", "src/lib.rs", "src/local.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/direct_m0.rs", "tests/pump_m0.rs"]
covered_digest: "v3:sha256:b67f48b92bf7d8d25b175e43521689f360bac57146321c5a23b1bf682867c67b"
behavior_unverified: 9
overrides_applied: 0
behavior_unverified_items:
  - truth: "TRSP-01 (SC1): a loopback client round-trips payload bytes byte-identically through accept → classify → hello → ready connection → remote dial → pump (echo_pipe)"
    test: "Run `cargo test --test direct_m0 echo_pipe` on a machine that can link binaries (the 3-OS CI matrix on push)."
    expected: "Test passes; the assert_eq on the echoed payload (tests/direct_m0.rs:206/235) holds — byte-identity through every layer."
    why_human: "This dev host refuses the final link (`cc` exit 69, Xcode license — signature captured this pass on `cargo test --test pump_m0 --no-run`), so no test binary can run here; the phase-2 tree has NOT yet run in CI (push is the user's own action, still pending). Presence + compile-clean is not runtime evidence."
  - truth: "TRSP-02 (SC2): after one side EOFs, the reverse direction keeps flowing; shutdown(WR)-on-EOF half-close propagates per direction (t1_halfclose)"
    test: "Run `cargo test --test pump_m0 t1_halfclose` on CI."
    expected: "Test passes — reverse-stream bytes survive the peer's EOF; pump reports Graceful with both directions."
    why_human: "Same dev-host link block; copy_bidirectional's half-close contract (src/pump.rs:61-67) is unexercised at runtime until CI runs the fixture."
  - truth: "TRSP-03 (SC3): graceful close reads Ok(0) while a socket2-forced RST reads ErrorKind::ConnectionReset, one portable shape (t2_fin_vs_rst)"
    test: "Run `cargo test --test pump_m0 t2_fin_vs_rst` on CI."
    expected: "Test passes — FIN and RST observably distinct under the unified D-07 assertion shape, no cfg branches."
    why_human: "Same dev-host link block; RST emission depends on the linger-0 armed-close firing at runtime (src/pump.rs:34-36), which symbol presence cannot show."
  - truth: "TRSP-05/SC5a: the target string resolves and dials remote-side only, dual-hosts proven without hosts edits (remote_only_resolution)"
    test: "Run `cargo test --test direct_m0 remote_only_resolution` on CI."
    expected: "Test passes — resolver records exactly (corp-db.invalid, 5432), bytes reach the 127.0.0.1:<echo-port> only the injected remote resolver knows, and the local std ToSocketAddrs probe fails."
    why_human: "Same dev-host link block; the .invalid NXDOMAIN leg depends on the OS resolver's real behavior, an external-service lookup no presence check can substitute."
  - truth: "TRSP-05/SC5b: a failed remote dial resets the local accept fast (client observes ConnectionReset) while the listener keeps serving (dial_fail_resets_client_keeps_listener)"
    test: "Run `cargo test --test direct_m0 dial_fail_resets_client_keeps_listener` on CI."
    expected: "Test passes — flow 1 read gives Err(ErrorKind::ConnectionReset) (never Ok(0)); after the post-failure re-dial, flow 2 round-trips byte-identically with the serve task still alive."
    why_human: "This is a state-transition + ordering invariant (reset chain remote→ready→local pump→client, then listener survival). Symbol presence cannot show the reset propagates on the refusal path; the fixture has never run anywhere."
  - truth: "D-02 bounded wait: an empty ready pool resets a client accept after READY_WAIT (≈1 s) with the serve loop surviving (bounded_wait_reset)"
    test: "Run `cargo test --test direct_m0 bounded_wait_reset` on CI."
    expected: "Test passes — inner read is Err(ErrorKind::ConnectionReset) inside the Instant ceiling (outer 8 s timeout panics with the fixture name only when the chain is broken), then a late-started feeder+redial serves a healthy second flow."
    why_human: "Timing-dependent reset invariant (1 s window, reset emission, loop survival). The 8 s panic-on-Elapsed wrapper only bounds a broken run — passage is runtime evidence the CI run must produce."
  - truth: "D-01/D-05: after one flow ends the remote re-dials on the fixed 2000 ms interval and the next client flow is served without a wait (redial_keeps_ready)"
    test: "Run `cargo test --test direct_m0 redial_keeps_ready` on CI."
    expected: "Test passes — post-flow re-dial lands in the ready pool (tracked via L2 accept count within a 10 s deadline) and flow 2 round-trips immediately."
    why_human: "Lifecycle invariant (flow end → 2 s rhythm → pool refill). redial_loop never exits and sleeps after every attempt (src/remote.rs:51-60); only a runtime run shows the refill actually restores readiness."
  - truth: "D-03 behavioral half: dial_timeout=Some(1 s) against TEST-NET surfaces at the LOCAL client as ErrorKind::ConnectionReset within a 5 s ceiling; the None leg completes with the same reset shape on an instantly-refused port (dial_timeout_applies)"
    test: "Run `cargo test --test direct_m0 dial_timeout_applies` on CI."
    expected: "Test passes — Some leg: client read Err(ConnectionReset) within the 5 s Instant ceiling (outer 8 s timeout only terminates a broken run); None leg: same reset shape via the plain-connect path, then redial_loop is abort()ed in cleanup."
    why_human: "Timeout-driven cancellation invariant through the D-04 chain; requires a linked binary and real socket waits — unprovable by presence and unrun everywhere to date."
  - truth: "CLI runtime contract: `pullpipe remote --help` names --dial-timeout with [default: 10]; `--dial-timeout abc` / `-1` exit 2 naming the flag; `local --help` never contains it (help_per_role / dial_timeout_parse)"
    test: "Run `cargo test --test cli_surface` (help_per_role, usage_errors, dial_timeout_parse, dial_timeout_binding) on CI; equivalently build and run `pullpipe remote --help`, `pullpipe remote --connect H:PORT --dial-timeout abc|-1`, `pullpipe local --help`."
    expected: "help output names --dial-timeout and [default: 10] (clap renders the u64 default); both bad values exit 2 with stderr naming --dial-timeout; local --help output contains no --dial-timeout."
    why_human: "Fresh binaries cannot be linked on this host (cc exit 69) and the stale Oct-21 binary predates the flag — its exit-2 evidence was correctly disqualified by the executor; no spawned run of the new surface has ever occurred."
human_verification:
  - test: "Run the 3-OS GitHub Actions CI matrix (fmt --check → clippy -D warnings → cargo test --all-targets) on the phase-2 tree — the push is the user's action — and confirm ALL legs green, covering the 9 behavior-unverified fixtures above plus hello_roundtrip, nodelay_helper (a), production_client_routing, and the spawn suites."
    expected: "Every fixture named above passes (they ship unfiltered; none is #[ignore]d or weakened), closing WINDOWS entries 2-7 and upgrading the 9 PRESENT_BEHAVIOR_UNVERIFIED truths."
    why_human: "GitHub-runner runs are not executable from this session; the dev host links nothing (cc exit 69 signature captured this pass — Xcode license)."
  - test: "Remediate and re-review CR-01 (02-REVIEW-DISPOSITION.md, critical, open): TargetAddr::parse_str accepts an EMPTY host, falsifying the 02-SECURITY.md T-2-01 'host non-empty' mitigation claim — `--target \":5432\"` (or a hello carrying it) makes the remote dial its own loopback, silently misdelivering traffic."
    expected: "parse_str rejects empty hosts (`:5432`, ` :443`) at CLI parse time (exit 2); the register's T-2-01 mitigation text is corrected to match the real chain; a test case locks the rejection."
    why_human: "The falsification spans two artifacts (security register vs code) and the fix is a code change this verifier must not make (working tree frozen except this report); it does NOT flip any must-have truth (resolution stays remote-side; all 15 truths stand), so it is recorded here as a blocking-for-ship remediation rather than a truth failure."
  - test: "Disposition the remaining open review findings before shipping: WR-01 (write_hello MAX_TARGET_LEN is debug_assert-only — a >512-byte target panics the process in release, panic=abort, src/pump.rs:82-90), WR-02 (redial-loop liveness: unbounded ready connect + read_hello can freeze the 2 s rhythm, src/remote.rs:73-87), WR-03 (feeder awaits the full client channel, src/local.rs:69), WR-04 (accept-error busy-spin, src/local.rs:53-55), WR-05 (re-parse error path skips reset(&ready), src/remote.rs:90-91), IN-01/IN-02."
    expected: "Each finding resolved (fix) or explicitly recorded deferred with a reason; WR-01 at minimum needs a real writer-side length gate matching the reader's 512 cap."
    why_human: "Severity/judgment calls between advisory fixes and formal follow-up belong to the maintainer; these do not falsify any of the 15 must-have truths, so they are report rows, not verdict failures."
  - test: "Human review of the 3 judgment-tier prohibitions (02-01-PLAN frontmatter, flagged): no payload bytes in any log (TRSP-01 privacy); hello carries exactly [version][length][target string] (TRSP-05 privacy); no unrecognized connection silently parked or dropped (TRSP-05 transparency)."
    expected: "Confirm the logged fields are addresses/target/counts only (src/local.rs:64,103,108,114; src/remote.rs:53,96,106,112,120,130-135), the frame carries only the three components (src/pump.rs:82-90), and every accept class routes to a terminating handler (src/local.rs:46-72)."
    why_human: "These are judgment-tier must-NOT checks; the recorded verifier verdict is non-authoritative LLM judgment (NOT VIOLATED, structurally evidenced) and requires human sign-off per the gsd-core judgment-tier prohibition contract."
---

# Phase 2: Direct Mode (M0) Verification Report

**Phase Goal:** Users can transparently map a remote TCP service onto a local `127.0.0.1` port in direct mode with full TCP semantic fidelity — bidirectional pump, T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote-side per-dial resolution. The pump built here is reused unchanged by every later phase; the listener is decoupled from connection/tunnel lifetime and dial failures fail the local accept fast (T6 groundwork now, so reconnect never forces a restructure).
**Verified:** 2026-10-26T09:21:07Z
**Status:** human_needed
**Re-verification:** No — initial verification (no prior 02-VERIFICATION.md).

**MVP-mode note (advisory, phase-1 precedent):** ROADMAP.md marks this phase `mode: mvp`; `gsd_run query user-story.validate` on the ROADMAP goal text returns `valid: false` (re-run this pass). Per the phase-1 recorded direction (01-VERIFICATION.md), standard goal-backward verification was applied against the ROADMAP goal + its 5 success criteria instead of the MVP user-flow guard; no User Flow Coverage table. No verdict impact.

## Goal Achievement

The phase did NOT miss its goal on implementation: every plan truth is present and wired in source, all 19 fixtures exist unfiltered with the mandated assertions, compile-level evidence is green, and the SUMMARYs are honest (every runtime proof recorded `unrun-verify` — no false pass claimed). What is missing is **runtime evidence**: zero test binaries have ever been linked or executed anywhere — not locally (dev-host `cc` exit-69 Xcode license block, signature re-captured this pass) and not in CI (push is the user's action, still pending; WINDOWS entries 2-7 all open). Behavior-dependent truths therefore land as PRESENT_BEHAVIOR_UNVERIFIED and route to human verification.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | TRSP-01 (SC1): client on local 127.0.0.1 round-trips payload byte-identically through accept → hello → ready → remote dial → pump | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | Code wired: classify (local.rs:32-38) → client channel (69) → serve bounded wait (91) → write_hello (98) → pump spawn (105-110) → read_hello/parse/resolve/dial/pump (remote.rs:77-129). Fixture `echo_pipe` exists (tests/direct_m0.rs:203-215) asserting byte-identity (206/235). Never run: link block + CI pending. |
| 2 | TRSP-02 (SC2): half-close per direction; one side's EOF never kills the reverse flow | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `pump` = `copy_bidirectional` (pump.rs:61-67), documented shutdown(WR)-on-EOF semantics. Fixture `t1_halfclose` exists (pump_m0.rs:55-109). Never run. |
| 3 | TRSP-03 (SC3): FIN and RST stay observably distinct (graceful Ok(0) vs ConnectionReset), one portable shape | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | reset via socket2 linger-0 (pump.rs:34-36); error path resets both halves (68-70). Fixtures `t2_fin_vs_rst` (pump_m0.rs:110-176) + `dial_fail_resets_client_keeps_listener` (direct_m0.rs:268-388) exist with the unified assert shape. Never run. |
| 4 | TRSP-04 (SC4): TCP_NODELAY on every socket of every hop via one grep-checkable helper | ✓ VERIFIED | `grep -rln set_nodelay src/` → exactly `src/pump.rs` (re-run this pass); `configure_tcp` (pump.rs:26-28) applied at every accept (local.rs:87,93) and every dial (remote.rs:76,125); fixture's structural scan (pump_m0.rs:253-281) re-read. |
| 5 | TRSP-05 (SC5a): target resolves + dials remote-side ONLY, dual-hosts proven with zero hosts edits | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | T5 by construction: dial/resolve code exists only in src/remote.rs (grep re-run: all connect/lookup_host hits remote.rs only; local.rs imports no resolver). Fixture `remote_only_resolution` exists (direct_m0.rs:612-704): `.invalid` target, verbatim (host,port) recording asserted, local ToSocketAddrs must-fail. Never run. |
| 6 | TRSP-05 (SC5b): a failed remote dial fails the local accept fast (client reset) while the listener keeps serving | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | D-04 chain wired: remote target-stage failures reset the ready half (remote.rs:95,105,111,119,126), local pump error path resets the client (pump.rs:68-70), flow errors never exit serve (local.rs:86-117). Fixture exists (direct_m0.rs:268). Never run. |
| 7 | D-02: empty ready pool → accept reset after READY_WAIT (1000 ms) + one INFO line, serve loop survives | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | READY_WAIT = 1 s (local.rs:19); timeout+reset+INFO (91,112-115). Fixture `bounded_wait_reset` exists (direct_m0.rs:390-503) with 8 s panic-on-Elapsed cap OUTSIDE the D-07 assertion. Never run. |
| 8 | D-01/D-05: after a flow ends the remote re-dials on the fixed 2000 ms interval and the next flow is served without a wait | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | REDIAL_INTERVAL = 2 s (remote.rs:40); fixed rhythm sleep after every attempt (51-60). Fixture `redial_keeps_ready` exists (direct_m0.rs:505-610). Never run. |
| 9 | D-03 behavioral half: Some(1 s) timeout surfaces client-side as ConnectionReset within a 5 s ceiling; None leg same shape on instant refusal | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | Timeout wrap at remote.rs:100-124; timeout Elapsed → reset(ready) (110-113). Fixture `dial_timeout_applies` exists (direct_m0.rs:831-845, TEST-NET 192.0.2.1:45678 + abort cleanup). Never run. |
| 10 | D-03 binding: `timeout_from_flag(secs)` → 0⇒None / n⇒Some(Duration::from_secs(n)), fed into redial_loop from run() | ✓ VERIFIED | Straight-line pure fn read in full (remote.rs:159-165); wired run()→redial_loop→dial_ready_and_serve (145,147,52,100-124, Some⇒wrap/None⇒plain connect). Not a runtime invariant; `dial_timeout_binding` unit test exists (cli_surface.rs:169-183) and its passage rides CI. |
| 11 | CLI contract: `remote --help` names `--dial-timeout` + `[default: 10]`; `abc`/`-1` exit 2 naming the flag; remote-only | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | Attrs present in source: cli.rs:109-115 (long, value_name SECS, default_value_t=10, 0=OS-default help); no dial_timeout in LocalArgs (83-100). Designated proofs are the spawn tests (cli_surface.rs:29-99,129-167) — binary output, never observed: no linkable binary exists this phase. |
| 12 | D-11 byte-identity: shipped after_help remote examples carry the flag, byte-identical to the REMOTE_EXAMPLE const | ✓ VERIFIED | cli.rs:55 (top-level) and :71 (remote after_help) both contain exactly `pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10`; REMOTE_EXAMPLE cli_surface.rs:17 byte-identical (EXAMPLE-LOCKSTEP-OK pattern re-greped this pass). |
| 13 | SINGLE-ACCEPT ROUTING: one classify loop routes both kinds to terminating handlers, no unhandled accept branch; production Client branch has fixture coverage | ✓ VERIFIED | Compiler-enforced: `match classify(peer.ip())` (local.rs:56) is exhaustive over the sealed 2-variant AcceptKind (24-28); classify is total (32-38); Client⇒channel (69), Ready⇒pool-or-reset (60-66). `production_client_routing` fixture exists (direct_m0.rs:217-248) — its passage rides CI (row 1's item). |
| 14 | D-01/D-05/D-09 topology: capacity-1 ready pool, peer-IP classifier as pub fn + injectable param, channel(1) client handoff, fixed 2000 ms redial with one log line per fail, RPITIT TargetResolver seam (production = lookup_host), dial code in no other module | ✓ VERIFIED | All read in source: mpsc::channel(1) (local.rs:139-140); pub fn classify (32) + feeder param (50); REDIAL_INTERVAL (remote.rs:40) + one log line (53); trait RPITIT generic-only (24-27,46-49), `#[allow(async_fn_in_trait)]` minted (24); GetAddrInfo (30-36); grep: connect/lookup_host only in remote.rs. |
| 15 | M0 boundary docs: README carries the two canonical classification sentences | ✓ VERIFIED | README.md:44 contains both verbatim: "same-host remote forwarding is unsupported…" and "classified as a ready connection and logged, never silently dropped" (README-NOTE-OK re-run). |

**Score:** 6/15 truths verified (6 ✓ VERIFIED; 9 present-but-behavior-unverified; 0 FAILED).

### Prohibitions (must-NOT checks — plan frontmatter `flagged: true`, judgment-tier)

| # | Requirement | Statement (abridged) | Disposition (non-authoritative LLM judgment) | Evidence |
|---|-------------|---------------------|----------------------------------------------|----------|
| P1 | TRSP-01 privacy | MUST NOT write payload bytes into any log/diagnostic channel | NOT VIOLATED — flagged for human review | Every tracing call site logs addresses/target/counts/reasons only: local.rs:64,103,108,114; remote.rs:53,96,106,112,120,130-135; pump logs nothing. No payload-content path exists. |
| P2 | TRSP-05 privacy | Hello MUST carry exactly [version][length][target string] | NOT VIOLATED — flagged for human review | write_hello frames version byte + u16-BE len + target payload only (pump.rs:82-90). |
| P3 | TRSP-05 transparency | MUST NOT silently park/drop any unclassified connection; non-loopback ⇒ ready-classified + named log line | NOT VIOLATED — flagged for human review | classify covers every IpAddr (local.rs:32-38); feeder's match has no third arm but is exhaustive over both variants; non-loopback → ready → pooled or reset+INFO (60-66). Runtime emission of the log line rides CI. |

### Required Artifacts

`gsd_run query verify.artifacts` re-run this pass: 02-02 3/3, 02-03 2/2 (all_passed); 02-01 3/4 with the `src/pump.rs` flag being a **false negative of the engine's literal `pub fn` matcher** — the declared exports exist as `pub async fn` (write_hello pump.rs:82, read_hello 96, pump 61, plus configure_tcp 26, reset 34), verified by full read.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `src/pump.rs` | Single home of TCP truth (codec, configure_tcp, reset, pump, report/reason) | ✓ VERIFIED | Re-read in full (116 lines); all 8 declared exports present and substantive. WIRED via local.rs (14-15) and remote.rs (14-15). |
| `src/local.rs` | classifier, single-accept feeder, bounded-wait serve, capacity-1 pool | ✓ VERIFIED | Re-read (150 lines); D-02/D-04 wiring verified; WIRED via lib.rs `pub mod local`. |
| `src/remote.rs` | TargetResolver seam, GetAddrInfo, redial_loop, timeout plumbing, D-04 resets | ✓ VERIFIED | Re-read (165 lines); WIRED via lib.rs + cli.rs RemoteArgs. |
| `src/cli.rs` | RemoteArgs.dial_timeout flag surface | ✓ VERIFIED | Re-read; flag at 109-115; remote-only (LocalArgs clean); after_help at 55/71. WIRED via remote.rs run(). |
| `src/relay.rs` / `src/lib.rs` | relay untouched seam + module facade | ✓ VERIFIED | lib.rs registers `pub mod pump;`; relay.rs holds no set_nodelay literal (grep re-run). |
| `src/main.rs` (touched earlier; unchanged this phase) | dispatch | ✓ VERIFIED | Not in this phase's covered set; unaffected (02-02 claims "main.rs untouched" — confirmed by absence from all three SUMMARY key-files lists). |
| `tests/direct_m0.rs` | 7 fixtures: echo_pipe, production_client_routing, dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready, remote_only_resolution, dial_timeout_applies | ✓ VERIFIED (exists/substantive) | All 7 named `#[tokio::test]` bodies read; real D-07 assertions, panic-with-fixture-name, Instant ceilings, abort cleanup. WIRED via the 02-01 harness (bind/FixedResolver/L1-L2 feeders). Runtime passage unprovable here (see rows 1-9). |
| `tests/pump_m0.rs` | t1_halfclose, t2_fin_vs_rst, hello_roundtrip, nodelay_helper | ✓ VERIFIED (exists/substantive) | All 4 bodies read; hello_roundtrip carries 5 rejection classes; nodelay_helper has behavioral (a) + structural (b) legs. Passage unprovable here. |
| `tests/cli_surface.rs` | help_per_role, usage_errors, dial_timeout_parse, dial_timeout_binding + updated REMOTE_EXAMPLE | ✓ VERIFIED (exists/substantive) | Re-read; REMOTE_EXAMPLE const byte-identical to shipped after_help (row 12). Passage unprovable here. |
| `README.md` | Direct mode (M0) section, two canonical sentences | ✓ VERIFIED | Line 44 carries both sentences verbatim. |
| `Cargo.toml` | socket2 =0.6.5 main dep + tokio time,sync | ✓ VERIFIED | Line 21 `socket2 = "=0.6.5"`; line 23 tokio features include "time", "sync". Cargo.lock consistent (SUMMARY-documented 1-line mechanical add; lockfile committed). |

No MISSING, no STUB artifacts.

### Key Link Verification

`gsd_run query verify.key-links` returned `all_verified: false` for all three plans — but every failure's detail is **"Source file not found (from: must be a relative file path…)"**: the plans wrote `from:` with a parenthetical component (e.g. `src/local.rs (feeder)`), which the engine treats as a path miss. That is a plan-syntax issue, not a wiring failure. All 11 declared links were traced manually in source:

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| local.rs feeder | local.rs serve | client handoff channel(1), (socket, peer) pair | ✓ WIRED | local.rs:69 `client_tx.send((sock, peer))` → serve's `client_rx.recv()` (86); only route for loopback clients; Ready goes to the pool from the same loop (60-66). |
| local.rs serve | pump.rs pump | configure_tcp on both sockets, write_hello on ready, tokio::spawn pump(client, ready) | ✓ WIRED | local.rs:87,93,98,105-110; non-Graceful report logs the D-04 line (107-109) inside the spawned task — flow errors never exit the loop. |
| remote.rs redial_loop | pump.rs pump | ready dial → configure_tcp → read_hello validated → resolver-seam resolve → timeout-wrapped target dial → configure_tcp → pump(ready, target) | ✓ WIRED | remote.rs:73-129; dial failure resets the ready half so the local pump propagates the RST (95,105,111,119,126 → pump.rs:68-70). |
| pump.rs write_hello | pump.rs read_hello | 3-byte versioned frame (v1 + u16-BE len ≤512) validated before allocation and before any dial | ✓ WIRED | pump.rs:82-90 (write) vs 96-116 (read: version→length-before-alloc→UTF-8→parse order). |
| Cargo.toml | src/local.rs / src/remote.rs | tokio time+sync (timeout/mpsc) + socket2 (reset) compile in the shipped binary | ✓ WIRED | Cargo.toml:21,23; features consumed at local.rs:10-11 / remote.rs:11. |
| src/cli.rs RemoteArgs | src/remote.rs run | dial_timeout (u64, default 10) → timeout_from_flag → redial_loop param | ✓ WIRED | cli.rs:115 → remote.rs:145 → 147 → 52; no signature change to redial_loop. |
| src/remote.rs timeout wrap | src/pump.rs reset | timed-out target dial resets the ready half → local pump resets client | ✓ WIRED | remote.rs:110-113 (timeout arm resets + logs) → pump.rs:68-70. |
| tests REMOTE_EXAMPLE | src/cli.rs after_help | D-11 byte-identity on both surfaces | ✓ WIRED | cli_surface.rs:17 == cli.rs:55 == cli.rs:71 (row 12). |
| tests/direct_m0.rs injected resolver | src/remote.rs redial_loop | recording TargetResolver swapped per test; production loop byte-identical (D-09) | ✓ WIRED | remote.rs:46-49 generic over R; tests supply FixedResolver (direct_m0.rs:~50-90). |
| tests/direct_m0.rs L2 feeder | src/local.rs feeder/serve | L1 runs production classify into the real channel; L2 always-Ready feeds the pool; production bounded-wait/reset/redial run unmodified | ✓ WIRED | fixture wiring at direct_m0.rs:622-652 etc.; production code paths are the ones exercised. |
| README.md Direct-mode section | src/local.rs classify rule | documents the shipped production rule | ✓ WIRED | README.md:44 sentence matches local.rs:32-38 exactly (loopback⇒Client, else⇒Ready+logged). |

No NOT_WIRED, no PARTIAL (manual trace) — engine's false negatives are syntax-driven.

### Data-Flow Trace (Level 4)

**N/A** — transport/CLI crate: no UI rendering, no API routes. The traced "data" is socket payload bytes (byte-identical by contract, never inspected — prohibition P1) and CLI/log strings, verified at the string-copy level (rows 12, 15).

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Compile gate (lib + bins + all test targets) | `cargo check --offline --all-targets` | exit 0, "Finished" (0.35 s cached) | ✓ PASS |
| Link attempt (single brief capture of the environment signature) | `cargo test --test pump_m0 --no-run` | `error: linking with cc failed: exit status: 69` — "You have not agreed to the Xcode license agreements…" (codegen of all 119 objects succeeded; only the final link refused) | ? SKIP (environment) |
| NODELAY single-home grep | `grep -rln set_nodelay src/` | exactly `src/pump.rs` | ✓ PASS |
| Dial-code single-module grep | `grep -rn 'TcpStream::connect\|lookup_host' src/` | all hits in src/remote.rs only | ✓ PASS |
| README-NOTE-OK | `grep -qF` both canonical sentences | both present (README.md:44) | ✓ PASS |
| EXAMPLE-LOCKSTEP-OK | byte-compare REMOTE_EXAMPLE const vs both after_help lines | identical (cli_surface.rs:17 == cli.rs:55 == cli.rs:71) | ✓ PASS |
| Debt-marker gate | `grep -rn 'TBD\|FIXME\|XXX'` over all phase-modified files | 0 matches | ✓ PASS |
| Single named test run (any of the 19 fixtures) | e.g. `cargo test --test pump_m0 t1_halfclose` | cannot link on this host (signature above); CI has not run (push pending) | ? SKIP (environment → human) |

**Step 7b disposition:** 11 behavioral spot-checks attempted as far as the environment permits; every runtime-dependent check is blocked by the dev-host link refusal, which is itself the point of evidence. No test-passage claim is made anywhere in this report.

### Requirements Coverage

Union of PLAN frontmatter `requirements:` = {TRSP-01..05}; REQUIREMENTS.md traceability maps exactly those five to Phase 2. **Orphaned IDs: none in either direction.**

| Requirement | Source Plans | Description | Status | Evidence |
| ----------- | ------------ | ----------- | ------ | -------- |
| TRSP-01 | 02-01 | Local bind + per-accept remote dial + bidirectional concurrent copy | ✓ SATISFIED (code) · ⚠️ runtime proof pending CI | Rows 1, 13, 14; echo_pipe exists, never run. |
| TRSP-02 | 02-01 | Half-close per direction; one side's EOF never kills the reverse flow | ✓ SATISFIED (code) · ⚠️ runtime proof pending CI | Row 2; copy_bidirectional semantics; t1_halfclose exists, never run. |
| TRSP-03 | 02-01, 02-02, 02-03 | FIN vs RST observably distinct, error paths always reset; dial-timeout flag bounds + surfaces as client reset | ✓ SATISFIED (code) · ⚠️ runtime proof pending CI | Rows 3, 6, 9, 10, 11; fixtures exist, never run. |
| TRSP-04 | 02-01 | TCP_NODELAY on every hop socket via one helper | ✓ SATISFIED | Row 4 (grep/structural proof complete). |
| TRSP-05 | 02-01, 02-02, 02-03 | Target resolves/dials remote-side only; dual-hosts proof; remote hosts/内网 names work | ✓ SATISFIED (code+construction) · ⚠️ runtime proof pending CI | Rows 5, 6; T5 by construction (dial only in remote.rs); remote_only_resolution exists, never run. |

### Anti-Patterns Found

Debt-marker gate: 0 matches → no BLOCKER. Stubs: none. Cross-referenced open review findings (02-REVIEW-DISPOSITION.md — 8 open; all verified against source this pass):

| File | Line | Finding | Severity | Impact / verdict disposition |
| ---- | ---- | ------- | -------- | ---------------------------- |
| src/cli.rs | 29-40 | **CR-01 (open, critical):** `TargetAddr::parse_str` fallback has NO empty-host check — `rsplit_once(':')` on `":5432"` yields `("","5432")`, `trim_matches` leaves `""`; the whole read_hello→re-parse→resolve→dial chain accepts it | 🚨 critical (recorded) | **Falsifies the 02-SECURITY.md T-2-01 mitigation claim** ("host non-empty… Verified: src/pump.rs:92-113") — a claim that is false. An operator typo `--target ":5432"` (or any no-auth M0 peer's hello) silently makes the remote dial its own loopback — traffic misdelivery, OS-divergent. Does NOT falsify any of the 15 must-have truths (resolution stays remote-side), so per the required classification it is NOT a BLOCKER; it is recorded as a blocking-for-ship remediation in human_verification item 2, and it is already tracked open in 02-REVIEW-DISPOSITION.md CR-01. The security register's `status: verified` / `threats_open: 0` frontmatter is therefore not fully true until this is fixed. |
| src/pump.rs | 84-88 | **WR-01 (open, warning):** write_hello enforces MAX_TARGET_LEN by `debug_assert!` only; release builds with panic=abort hard-crash on any CLI/TOML-accepted target > 512 B (slice out of a 515-B stack buf; u16 truncation beyond) | ⚠️ Warning | CLI accepts unbounded targets (cli.rs:29-40 has no length check). Real crash path, does not falsify any must-have truth (valid-target domain unaffected). Fix: real writer-side/parse-side length gate matching the reader's cap. |
| src/remote.rs | 73-87 | **WR-02 (open, warning):** redial-loop liveness — unbounded ready `connect` and `read_hello` can freeze one iteration forever, killing the fixed 2 s D-05 rhythm (wrong/stale `--connect` peer, port-squatter, LAN RST/stall — M0 has no auth) | ⚠️ Warning | The loop never exits (good) but a stalled peer can pin it; `--dial-timeout` covers only the target dial. Open; does not falsify rows 8/6's normal-path fixtures but is a real liveness caveat. |
| src/local.rs | 69 | **WR-03 (open, warning):** feeder `await`s the capacity-1 client channel — a 2nd/3rd concurrent client blocks the accept loop, parking the ready re-dial in the OS backlog past READY_WAIT → spurious resets | ⚠️ Warning | D-01's one-connection ceiling makes full concurrency out of M0 contract, but a second client within a 1 s window is enough. Open. |
| src/local.rs | 53-55 | **WR-04 (open, warning):** accept-error `continue` with no log/backoff — persistent EMFILE-style storms mean silent 100%-CPU spin | ⚠️ Warning | Open; advisory fix (log + short sleep). |
| src/remote.rs | 90-91 | **WR-05 (open, warning):** hello re-parse error path returns without `reset(&ready)`, violating the adjacent D-04 comment | ⚠️ Warning | Unreachable today (identical parser ran in read_hello) — latent trap for the M1 swap. Open. |
| src/pump.rs | 43-47 | **IN-01 (open, info):** `CloseReason::Io` is a dead variant (every error constructs ResetByPeer) | ℹ️ Info | Cosmetic classification debt. |
| tests/direct_m0.rs | 694-695 | **IN-02 (open, info):** blocking std `ToSocketAddrs` lookup inside the single-threaded tokio test runtime | ℹ️ Info | Adds resolver-timeout latency on degraded DNS; cannot make a correct implementation fail. |
| .planning/…/02-VALIDATION.md | 44-52 (audit rows) | Validation audit displays `✅ green` for every runtime test row while all runtime evidence is `unrun-verify` (CI pending) | ℹ️ Info | The audit's own preamble (line 40) redefines green as "file exists + compile/clippy green; runtime = CI-authoritative", and every SUMMARY honestly records unknown/unrun — so no false claim of passed tests; the table's visual language is easily misread and should be corrected at the next validation pass. |

### Human Verification Required

Nine present-but-behavior-unverified truths (frontmatter `behavior_unverified_items`, test/expected/why_human per item) plus the four consolidated human items in the frontmatter `human_verification` list:

1. **Run the 3-OS CI matrix on the phase-2 tree** (`fmt --check → clippy -D warnings → cargo test --all-targets`) and confirm ALL GREEN — this discharges the 9 behavior-unverified truths and closes WINDOWS entries 2-7. The push is the user's own action; no runner has ever executed this tree's tests.
2. **Remediate CR-01** (empty-host parse acceptance + falsified SECURITY.md T-2-01) before treating the security register as verified.
3. **Disposition WR-01..WR-05 / IN-01..02** (fix or explicitly record deferred with reason).
4. **Sign off the 3 judgment-tier prohibitions** (P1-P3) — non-authoritative LLM verdicts recorded above, human review recommended.

### Gaps Summary

No must-have truth is FAILED, no artifact is MISSING/STUB, no key link is NOT_WIRED, and the debt-marker gate is clean — so per the decision tree the phase is **not** `gaps_found`. Because 9 of 15 truths are behavior-dependent with zero runtime executions anywhere (local link block re-captured this pass: `cc` exit 69 Xcode license; CI push still pending), the status is **human_needed**: the code is present, wired, and honestly documented, but "proven by `cargo test …`" is not yet true anywhere. The executor's own records are consistent with this finding — every SUMMARY records the runtime gate as `unrun-verify`/`unknown`, WINDOWS 2-7 are open, and no test-passage is claimed. Additionally, two review findings demand action before the phase is treated as shipping-quality: **CR-01**, a critical open defect whose consequence (empty-host → remote dials its own loopback) falsifies the 02-SECURITY.md T-2-01 mitigation claim (registered above, not a truth failure — resolution location and every must-have truth still stand), and **WR-01**, a release-mode process abort on over-long targets. Applied override judgment: none recorded — the phase-1 override precedent is materially different (its verifier independently re-proved every behavior via shell-parent runs; here no binary can be linked at all and CI has never run), so the 9 unexecuted truths route to human verification rather than PASSED (override).

### Deferred Items

None — checked against roadmap phases 3 (M1 multiplexing), 4 (relay/pairing/crypto/reconnect) and 5 (polish/evidence net) via `gsd_run query roadmap.analyze`: no later phase specifically claims empty-host validation, hello-writer length enforcement, or M0 redial-loop staleness, so no finding here is deferred (WR-02's reconnect flavor is Phase-4 T6 territory but the defect lives in M0 shipped code — conservative keep).

---

_Verified: 2026-10-26T09:21:07Z_
_Verifier: Claude (gsd-verifier)_