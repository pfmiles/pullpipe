---
phase: 02-direct-mode-m0
plan: 02
subsystem: cli
tags: [clap, dial-timeout, cli-contract, cli-surface, direct-mode, timeout]

# Dependency graph
requires:
  - phase: 02-direct-mode-m0
    plan: 01
    provides: redial_loop(connect, dial_timeout: Option<Duration>, resolver) plumbing already fed with None; D-04 reset chain; GetAddrInfo resolver seam
provides:
  - src/cli.rs RemoteArgs.dial_timeout — published `--dial-timeout <SECS>` (remote-only, default 10, 0 = OS default; D-03)
  - src/remote.rs pure `timeout_from_flag(secs: u64) -> Option<Duration>` binding feeding redial_loop through run()
  - tests/cli_surface.rs spawn contract (remote help + usage errors + remote-only negative) and dial_timeout_binding unit test (both mapping legs)
affects: [02-03-direct-failure-paths, M1-mux-swap, M3-polish]

# Actuals (#2632) — pairs with the plan's `estimate` to calibrate future estimates.
# Same estimateTokens scale (chars/4 over the realized diff), never a harness token count.
actuals:
  tokens: 2005
  tasks: 3
  commits: 2
  plan_head_before: 1b1e3b5b7543682f82d8cab8c3bcc7c5345700eb
  plan_head_after: 22068d00364b69fb8a013e87d6b67874bead9299

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "clap multi-line #[arg] (long, value_name = SECS, default_value_t = 10, help naming 0 = OS default) for the seconds-count flag on RemoteArgs only"
    - "pure flag→Option<Duration> binding extracted as pub fn timeout_from_flag so both legs are unit-testable (run() itself is not)"
    - "D-11 byte-identity: REMOTE_EXAMPLE const is byte-identical to BOTH after_help remote example lines, locked by the EXAMPLE-LOCKSTEP-OK grep gate"

key-files:
  created: []
  modified: [src/cli.rs, src/remote.rs, tests/cli_surface.rs]

key-decisions:
  - "checkpoint:decision resolved by user: dial-timeout-as-locked (D-03 as recorded in 02-CONTEXT.md) — publish exactly the CONTEXT-locked flag: remote role only, value_name SECS, default 10 seconds, 0 = no explicit timeout (OS default connect timeout); no symmetric local flag (RESEARCH OQ2 default-no)."
  - "run() binds `let dial_timeout = timeout_from_flag(args.dial_timeout);` before the select! and passes it into redial_loop; 0 reaches dial_ready_and_serve's plain-connect arm exactly as RESEARCH Example 5's None leg (no timeout wrap)."
  - "Task-2 PARSE gate evidence from the pre-existing Oct-21 binary disqualified: its exit-2 on `--dial-timeout abc` was an unknown-argument rejection, not the new u64 value_parser — recorded as unrun-verify (WINDOWS entry 4) instead of a false pass; 3-OS CI authoritative per the locked contract."

patterns-established:
  - "Pattern: --dial-timeout rides the Option<Duration> timeout plumbing 02-01 shipped — run() owns the ONLY flag→Duration mapping, extracted pure for the binding test; dial_ready_and_serve's Some/None arms unchanged."
  - "Pattern: spawn-level CLI contract extended in place (same `mod cli_surface` wrapper, same Windows-safe string-predicate style); the remote-only contract is a negative assertion — `local --help` stdout `.not()` containing the flag."

requirements-completed: [TRSP-03, TRSP-05]  # REQUIRED — copied verbatim from PLAN.md frontmatter `requirements`

# Coverage metadata (#1602) — one entry per shipped deliverable.
coverage:
  - id: D1
    description: "Published --dial-timeout CLI surface: RemoteArgs.dial_timeout u64 (long, value_name SECS, default 10, help states 0 = OS default); top-level and remote after_help examples now carry the flag; RemoteArgs doc comment de-provisionalized (D-03, D-11)."
    requirement: "TRSP-03"
    verification:
      - kind: other
        ref: "cargo check --offline --all-targets"
        status: pass
      - kind: other
        ref: "grep -c 'pub dial_timeout' src/cli.rs = 1 (SINGLE-DECL-OK); LocalArgs block contains no dial_timeout"
        status: pass
      - kind: other
        ref: "./target/debug/pullpipe remote --help naming --dial-timeout and [default: 10]"
        status: unknown
    human_judgment: true
    rationale: "Compile and structural gates pass locally; the spawn-level help proof is unrun — the dev-host Xcode license blocks linking a fresh binary (WINDOWS entry 4) — so the 3-OS CI run is authoritative per the locked local-red/CI-green contract."
  - id: D2
    description: "Flag→plumbing binding: pure timeout_from_flag (0 ⇒ None / n ⇒ Some(Duration::from_secs(n))) fed into redial_loop from run(); 0 reaches the plain-connect branch with no timeout wrap (D-03, RESEARCH Example 5 None arm)."
    requirement: "TRSP-05"
    verification:
      - kind: unit
        ref: "tests/cli_surface.rs#dial_timeout_binding"
        status: unknown
      - kind: other
        ref: "cargo check --offline --all-targets"
        status: pass
    human_judgment: true
    rationale: "The binding unit test compiles but cannot run locally — every test binary's link is refused by the Xcode license block (WINDOWS entry 5); CI authoritative."
  - id: D3
    description: "Spawn-level parse/help contract: --dial-timeout abc and -1 exit 2 with stderr naming the flag; remote --help shows --dial-timeout and [default: 10]; local --help never names it; REMOTE_EXAMPLE byte-identical to both shipped after_help lines (D-03, D-11)."
    requirement: "TRSP-03"
    verification:
      - kind: e2e
        ref: "tests/cli_surface.rs#help_per_role, dial_timeout_parse"
        status: unknown
      - kind: other
        ref: "grep -qF 'pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10' src/cli.rs && tests/cli_surface.rs (EXAMPLE-LOCKSTEP-OK)"
        status: pass
    human_judgment: true
    rationale: "Spawn suites are CI-authoritative (host security supervisor + link block); the local lockstep grep passes but the spawn proofs await the 3-OS CI run."

# Metrics
duration: 3min
completed: 2026-10-26
status: complete
---

# Phase 2 Plan 02: CLI Dial-Timeout Contract (D-03 Door) Summary

**Published the one-way D-03 flag `--dial-timeout <SECS>` on the remote role only (default 10, 0 = OS default) with the pure timeout_from_flag binding feeding 02-01's redial loop, and locked the surface with byte-identical after_help examples plus a spawn-and-unit contract in tests/cli_surface.rs.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-10-26T08:28:01Z
- **Completed:** 2026-10-26T08:31:33Z
- **Tasks:** 3 (task 1 checkpoint:decision resolved by user; tasks 2-3 implemented)
- **Files modified:** 3

## Accomplishments

- D-03 published exactly as locked: `--dial-timeout` on `RemoteArgs` only (remote does the dialing), `value_name = "SECS"`, `default_value_t = 10`, help copy "0 = no explicit timeout (OS default)"; parse strictness stays with clap 4.6.7's u64 value_parser (non-integer/negative → exit 2).
- The flag→plumbing door: pure `timeout_from_flag(secs: u64) -> Option<Duration>` (0 ⇒ None, n ⇒ Some(Duration::from_secs(n))) bound in `remote::run()` and passed into the `redial_loop` parameter 02-01 shipped — zero changes to main.rs, Cargo.toml/Cargo.lock, or the timeout/reset plumbing.
- D-11 byte-identity held three ways: both after_help surfaces (top-level + remote role) carry `pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10`, and the locked `REMOTE_EXAMPLE` const matches byte-for-byte (EXAMPLE-LOCKSTEP-OK passes on source text).
- The spawn contract locks the door for every later release: remote help names the flag and its `[default: 10]`, bad values exit 2 naming `--dial-timeout`, `local --help` never contains the flag (remote-only, negative assertion), and `dial_timeout_binding` behavior-tests both mapping legs.
- The checkpoint gate is recorded: the user answered `dial-timeout-as-locked` — the implementation transcribes 02-CONTEXT.md D-03 verbatim with the local symmetry flag deliberately absent.

## Task Commits

Each task was committed atomically:

1. **Task 1: checkpoint:decision (Confirm the --dial-timeout CLI contract)** - resolved by the user as `dial-timeout-as-locked` (decision-only, no code; recorded in Decisions and STATE.md)
2. **Task 2: Declare --dial-timeout in RemoteArgs and bind it into the redial loop's timeout plumbing** - `310c2e3` (feat)
3. **Task 3: Extend the spawn-level CLI contract** - `22068d0` (test)

**Plan metadata:** `docs(02-02): complete CLI dial-timeout contract plan` — committed immediately after this summary together with STATE.md/ROADMAP.md/REQUIREMENTS.md/WINDOWS.md (hash in the completion block).

## Verification

- `cargo fmt --check` — PASS (both tasks).
- `cargo check --offline --all-targets` — PASS after both tasks (lib + bins + tests compile; only the linker is blocked on this host).
- SINGLE-DECL gate (`grep -c 'pub dial_timeout' src/cli.rs` = exactly 1) — PASS; the LocalArgs block contains no `dial_timeout` (remote-only by construction).
- EXAMPLE-LOCKSTEP-OK grep (D-11 byte-identity across cli.rs and tests) — PASS.
- Help/parse spawn gates and all three cli_surface test runs — ATTEMPTED, could not run: fresh links are refused by the dev-host Xcode license (`cc` exit 69, "You have not agreed to the Xcode license agreements"). Recorded as `unrun-verify` (WINDOWS entries 4-5); the 3-OS GitHub Actions CI run is the authoritative runner per the locked local-red/CI-green contract. Never skipped, weakened, filtered, or `#[ignore]`d — the suite ships unfiltered for CI.

## Files Created/Modified

- `src/cli.rs` - RemoteArgs.dial_timeout u64 flag (long/SECS/default 10); both after_help remote examples updated (D-11); RemoteArgs doc comment de-provisionalized
- `src/remote.rs` - pure `timeout_from_flag` pub fn; `run()` binds and passes it into redial_loop; run() doc refreshed to the live binding
- `tests/cli_surface.rs` - REMOTE_EXAMPLE const updated; help_per_role remote-arm `--dial-timeout` + `[default: 10]` assertions; `dial_timeout_parse` (abc exit 2, -1 exit 2, local-must-not-contain); `dial_timeout_binding` (0 ⇒ None, 1/10 ⇒ Some)

## Decisions Made

See frontmatter `key-decisions` — the summary is: the checkpoint resolution (dial-timeout-as-locked, D-03 verbatim), the run()-owned flag→Duration binding, and the stale-binary evidence disqualification (a false pass is never recorded; the gate is honestly `unrun`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Doc accuracy] run() doc comment refreshed to the live binding**

- **Found during:** Task 2 (src/remote.rs)
- **Issue:** 02-01's run() doc said the D-03 binding is "the 02-02 door ... production runs with None ... until then" — after this plan's change that sentence described a state that no longer exists.
- **Fix:** Replaced with the live description: run() binds through timeout_from_flag, 0 runs the plain-connect branch, n wraps in tokio::time::timeout(n). No behavior change; the plan's "nothing else in remote.rs changes" scope was preserved in substance (no timeout/reset/redial code touched).
- **Files modified:** src/remote.rs (doc comment only; part of Task 2 commit)
- **Verification:** `cargo check --offline --all-targets` clean.
- **Committed in:** 310c2e3 (Task 2 commit)

**2. [Environment limitation - documented, not a code defect] dev host cannot link binaries/test harnesses**

- **Found during:** Tasks 2 & 3 verifies
- **Issue:** Every fresh link (`cargo build`, `cargo test` test binaries) fails with `cc` exit 69: "You have not agreed to the Xcode license agreements" — the exact dev-host blocker recorded in 02-RESEARCH Environment Availability (needs user `sudo xcodebuild -license`). Compile/codegen stages all pass; only the final link is refused.
- **Fix:** None to apply in-repo. Disposition per the locked contract: local `cargo check --offline --all-targets` (green) as the dev loop; 3-OS GitHub Actions CI remains the authoritative runner. All verifies were ATTEMPTED, captured, and recorded as `unrun-verify` — never claimed passed, never weakened.
- **Files modified:** none
- **Verification:** `cargo check --offline --all-targets` passes; EXAMPLE-LOCKSTEP-OK and SINGLE-DECL gates pass locally; spawn/unit proofs await the CI run.
- **Committed in:** n/a (no code change; WINDOWS entries 4-5)

---

**Total deviations:** 2 (1 auto-fixed doc accuracy, 1 documented environment limitation)
**Impact on plan:** The doc fix is transcription fidelity; the environment limitation is the pre-established local-red/CI-green contract — no scope creep, no test weakening, no blocking issue.

## Issues Encountered

- Stale-binary false-positive trap on the PARSE gate: `./target/debug/pullpipe` still dates from Oct 21 and exits 2 on the then-unknown `--dial-timeout` flag (unknown-argument rejection). Its "PARSE-OK" was therefore disqualified as evidence rather than recorded — the gate is honestly unrun until CI links the new binary. This exact trap is now noted in the WINDOWS entry 4 description so the 02-03 verifier does not repeat it.
- Dev-host Xcode license blocks all local linking (deviation 2) — the run-proof rides on 3-OS CI per the locked contract.

## Known Stubs

None — no placeholders, TODOs, or unmocked surfaces introduced; the flag is fully wired into the redial loop.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Ready for 02-03 (direct_m0 failure/redial fixtures, TRSP-05 dual-hosts proof, D-03 in-process timeout bound, README classification note): the flag parses, `timeout_from_flag` maps both legs, and `dial_timeout_applies` can ride the real clap parse and this plan's binding. The behavioral proof "the timeout actually bounds a hanging dial" is 02-03's in-process job (this plan's scope stops at the binding legs).
- CI must run `cargo test --all-targets` green on 3 OSes (authoritative) before phase-level verify-work — including this plan's unrun cli_surface gates and binding test. TRSP-03/TRSP-05 remain Pending until 02-03's SUMMARY exists (shared-ID gate).

---
*Phase: 02-direct-mode-m0*
*Completed: 2026-10-26*

## Self-Check: PASSED