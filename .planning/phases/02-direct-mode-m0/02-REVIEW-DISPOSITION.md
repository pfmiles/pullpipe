---
phase: 02
review: 02-REVIEW.md
titles: json
findings:
  - id: IN-05
    severity: info
    disposition: fixed
    resolved: "fixed in b549a23 (post-close closure, Phase 4): TargetAddr::parse_str rejects all-digit / dotted / 0x-hex shorthand hosts before any dial; cli_surface leg target_numeric_shorthand_rejected locks 8888:5432, 0:5432, 2130706433:5432, 127.1:5432, 0x7f000001:5432 rejection plus 192.168.1.20:5432, 127.0.0.1:80, [::1]:5432, v246:5432 acceptance and the CLI exit-2 leg"
    title: "Legacy numeric-shorthand hosts still resolve to loopback/unspecified addresses — the residual half of CR-01's typo surface remains open"
  - id: WR-06
    severity: warning
    disposition: fixed
    title: "Stale pooled ready connection (abandoned by the remote's 15 s hello timeout) poisons the capacity-1 ready pool — the first client after an idle gets a spurious, silent ConnectionReset while the remote is healthy and re-dialing"
  - id: WR-07
    severity: warning
    disposition: fixed
    title: "`resolver.resolve()` is unbounded — a stalling DNS resolution breaks the D-05 2 s redial rhythm and defeats the `--dial-timeout` bound that covers the connect right after it"
  - id: IN-03
    severity: info
    disposition: fixed
    title: "Target-stage failures are double-reported — two INFO lines per failed attempt (D-05 prescribes one), and the resolve-failure line mislabels itself as a dial failure"
  - id: IN-04
    severity: info
    disposition: fixed
    title: "The pump error arm hard-codes 0→0 byte counts, so the D-06 close line can report \"0 → 0 bytes\" after real traffic flowed"
  - id: IN-06
    severity: info
    disposition: fixed
    title: "The RST leg's core invariant is implicit — `peek`'s return count is never checked, so a hypothetical EOF-returning peek (`Ok(0)`) would silently skip the ack-wait"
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
total: 14
recorded: 2026-11-30T14:47:34.200Z
updated: 2026-12-02T16:40:00.000Z
---

# Phase 02: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| IN-05 | info | fixed | b549a23 — parse_str rejects numeric-shorthand hosts; cli_surface leg target_numeric_shorthand_rejected locks it |
| WR-06 | warning | fixed | resolved in Phase 3 (carried via bb1f47f → plan 03-03-03 stale-session kill; M1 durable session removed the capacity-1 ready pool) |
| WR-07 | warning | fixed | fixed in 9de82c4 (`resolver.resolve()` now under the WR-07 timeout budget); re-verified this pass (src/remote.rs) |
| IN-03 | info | fixed | fixed in 9de82c4 (single-line failure report); re-verified this pass (src/remote.rs) |
| IN-04 | info | fixed | fixed in 9de82c4 (honest close accounting); re-verified this pass |
| IN-06 | info | fixed | fixed in 9de82c4 — peek-count assert `assert_eq!(n, 1)` at tests/pump_m0.rs:150-153; re-verified this pass |
| CR-01 | critical | fixed | 02-REVIEW-FIX.md (not in the current review) |
| WR-01 | warning | fixed | 02-REVIEW-FIX.md (not in the current review) |
| WR-02 | warning | fixed | 02-REVIEW-FIX.md (not in the current review) |
| WR-03 | warning | fixed | 02-REVIEW-FIX.md (not in the current review) |
| WR-04 | warning | fixed | 02-REVIEW-FIX.md (not in the current review) |
| WR-05 | warning | fixed | 02-REVIEW-FIX.md (not in the current review) |
| IN-01 | info | fixed | 02-REVIEW-FIX.md (not in the current review) |
| IN-02 | info | fixed | 02-REVIEW-FIX.md (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
