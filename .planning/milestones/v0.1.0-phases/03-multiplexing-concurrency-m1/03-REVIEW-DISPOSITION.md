---
phase: 03
review: 03-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: fixed
    title: "Dead session handle parked in the registry resets one healthy client per re-dial — off the D-02 re-dial window; M0's consumed-then-refilled pool did not do this. Fix (review): skip !is_alive() handles within the same READY_WAIT budget; fixture stays green."
  - id: WR-02
    severity: warning
    disposition: fixed
    title: "CountingIo::poll_flush stamps activity on EMPTY flush polls — the D-05 freshness stamp self-refreshes every drive tick, drifting the \"traffic-based\" contract; the WR-06 stale branch only fires ~30 s after death (open_stream's is_alive check covers the gap — outcome is always a reset, so WR-06 holds). Fix (review): stamp only when poll_write actually moved bytes."
  - id: IN-01
    severity: info
    disposition: open
    title: "spike_deps_are_dev_only asserts promotion now — the name no longer describes the invariant"
  - id: IN-02
    severity: info
    disposition: open
    title: "Duplicated cap-refusal error construction in src/session.rs — two byte-identical message templates to keep in sync"
  - id: IN-03
    severity: info
    disposition: fixed
    title: "Fixed 500 ms sleep in the stray-byte leg is a race against slow CI — a deterministic observation alternative exists"
  - id: IN-04
    severity: info
    disposition: open
    title: "Dead loop variable in the overflow leg"
  - id: IN-05
    severity: info
    disposition: open
    title: "next_inbound_stream holds the tokio Mutex guard across recv().await"
