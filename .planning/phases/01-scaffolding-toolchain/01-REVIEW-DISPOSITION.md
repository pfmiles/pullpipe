---
phase: 01
review: 01-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: open
    title: "`--allow-non-loopback` silently dropped when mappings come from TOML"
  - id: WR-02
    severity: warning
    disposition: open
    title: "Ctrl-C arms swallow registration errors → silent exit-0 right after bind"
  - id: IN-01
    severity: info
    disposition: open
    title: "`anyhow` declared but unused in this phase"
  - id: IN-02
    severity: info
    disposition: open
    title: "CI clippy step lost `--all-features` from the locked CI shape"
  - id: IN-03
    severity: info
    disposition: open
    title: "`frame_write` silently truncates length > 65535"
  - id: IN-04
    severity: info
    disposition: open
    title: "`TargetAddr::parse_str` accepts an empty host"
  - id: IN-05
    severity: info
    disposition: open
    title: "`never_loop` seams are plan-mandated Phase-2 groundwork"
open: 7
total: 7
recorded: 2026-10-22T03:41:04.598Z
---

# Phase 01: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.
