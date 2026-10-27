---
phase: 02
review: 02-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "`TargetAddr::parse_str` accepts empty hosts; T-2-01's \"host non-empty\" validation does not exist, and an empty host dials the remote's own loopback"
  - id: WR-01
    severity: warning
    disposition: fixed
    title: "`write_hello` panics (process abort) on targets longer than `MAX_TARGET_LEN`; length enforcement is debug-only"
  - id: WR-02
    severity: warning
    disposition: fixed
    title: "Redial-loop liveness is not guaranteed: unbounded ready-connect and hello read can freeze the loop forever"
  - id: WR-03
    severity: warning
    disposition: fixed
    title: "`feeder` blocks on the client channel, parking the next ready dial in the OS backlog past `READY_WAIT` (spurious client resets)"
  - id: WR-04
    severity: warning
    disposition: fixed
    title: "Accept-error `continue` without backoff or logging: silent 100%-CPU busy spin"
  - id: WR-05
    severity: warning
    disposition: fixed
    title: "`dial_ready_and_serve`'s hello re-parse error path returns without `reset(&ready)`, violating its own documented T2/D-04 invariant"
  - id: IN-01
    severity: info
    disposition: fixed
    title: "`CloseReason::Io(io::ErrorKind)` is a dead variant; every pump error is reported as `ResetByPeer`"
  - id: IN-02
    severity: info
    disposition: fixed
    title: "`tests/direct_m0.rs:694-695`: blocking std `ToSocketAddrs` lookup inside the single-threaded async test runtime"
open: 0
total: 8
recorded: 2026-10-27T04:00:05.175Z
---

# Phase 02: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | 02-REVIEW-FIX.md |
| WR-01 | warning | fixed | 02-REVIEW-FIX.md |
| WR-02 | warning | fixed | 02-REVIEW-FIX.md |
| WR-03 | warning | fixed | 02-REVIEW-FIX.md |
| WR-04 | warning | fixed | 02-REVIEW-FIX.md |
| WR-05 | warning | fixed | 02-REVIEW-FIX.md |
| IN-01 | info | fixed | 02-REVIEW-FIX.md |
| IN-02 | info | fixed | 02-REVIEW-FIX.md |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
