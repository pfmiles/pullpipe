---
phase: 01
review: 01-REVIEW.md
titles: json
findings:
  - id: WR-04
    severity: warning
    disposition: open
    title: "Stale pooled ready connection is never evicted — once the remote abandons its hello wait the pool stays poisoned, resetting every new dial and the first post-idle client"
  - id: WR-05
    severity: warning
    disposition: open
    title: "Unbounded DNS resolution inside the re-dial attempt breaks the D-05 2 s rhythm and leaves a paired client hanging with no reset"
  - id: IN-06
    severity: info
    disposition: open
    title: "Numeric-shorthand hosts still pass TargetAddr::parse_str — the deferred optional clause of the phase-2 CR-01 fix"
  - id: IN-07
    severity: info
    disposition: open
    title: "Re-dial failure logging double-reports and attributes target-stage failures to the ready connect endpoint"
  - id: IN-08
    severity: info
    disposition: open
    title: "Pump error arm reports 0-byte counts — per-direction traffic before a failure is lost from the D-06 close line"
  - id: WR-01
    severity: warning
    disposition: open
    title: "CI installs latest-stable while the repo pins 1.85 — CI and local builds validate different compilers"
  - id: WR-02
    severity: warning
    disposition: open
    title: "Actions referenced by mutable refs, not commit SHAs"
  - id: WR-03
    severity: warning
    disposition: open
    title: "Redundant `rustup target add` duplicates the action's `targets` input"
  - id: IN-01
    severity: info
    disposition: open
    title: "Static-link gate verified correct — but coupled to `file` output wording"
  - id: IN-02
    severity: info
    disposition: open
    title: "`eol=lf` interplay verified correct on all three runners — forward caveats for future files"
  - id: IN-03
    severity: info
    disposition: open
    title: "`musl-tools` install is anticipatory, not load-bearing (pure-Rust tree)"
  - id: IN-04
    severity: info
    disposition: open
    title: "`TargetAddr::parse_str` accepts an empty host"
  - id: IN-05
    severity: info
    disposition: open
    title: "`never_loop` seams are plan-mandated Phase-2 groundwork"
open: 13
total: 13
recorded: 2026-11-30T10:07:42Z
---

# Phase 01: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| IN-06 | info | open | - |
| IN-07 | info | open | - |
| IN-08 | info | open | - |
| WR-01 | warning | open | - (not in the current review) |
| WR-02 | warning | open | - (not in the current review) |
| WR-03 | warning | open | - (not in the current review) |
| IN-01 | info | open | - (not in the current review) |
| IN-02 | info | open | - (not in the current review) |
| IN-03 | info | open | - (not in the current review) |
| IN-04 | info | open | - (not in the current review) |
| IN-05 | info | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
