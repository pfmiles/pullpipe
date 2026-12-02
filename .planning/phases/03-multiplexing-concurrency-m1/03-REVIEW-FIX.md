---
phase: 03-multiplexing-concurrency-m1
fixed_at: 2026-12-02T06:14:54Z
review_path: .planning/phases/03-multiplexing-concurrency-m1/03-REVIEW.md
iteration: 1
findings_in_scope: 2
fixed: 2
skipped: 0
status: all_fixed
---

# Phase 03: Code Review Fix Report

**Fixed at:** 2026-12-02T06:14:54Z
**Source review:** .planning/phases/03-multiplexing-concurrency-m1/03-REVIEW.md
**Iteration:** 1

**Summary:**
- Findings in scope: 2 (WR-01, WR-02 — fix_scope `critical_warning`; 0 criticals in the review)
- Fixed: 2
- Skipped: 0

## Fixed Issues

### WR-01: Dead session handle parked in the registry resets one healthy client per re-dial — off the D-02 re-dial window

**Files modified:** `src/local.rs`
**Commit:** `a613cda`
**Applied fix:** `serve`'s hit path now skips dead handles within the same `READY_WAIT` budget instead of resetting the client against them: a deadline-shared (`timeout_at`) re-recv loop drops any handle with `!is_alive()` and breaks on the first live handle — or on deadline/timeout/channel-close, where it falls through to the existing D-02 miss path (reset + INFO "no ready remote within …"). A dead handle's consumption immediately frees the capacity-1 channel, so a fresh re-dialed session published by `session_acceptor` is picked up in the same budget; with no fresh handle following, the budget expires and the reset lands exactly as bounded. The existing `is_fresh` WR-06 gate, cap gate, and open/hello/pump flow are untouched.

### WR-02: `CountingIo::poll_flush` stamps activity on EMPTY flush polls — the D-05 freshness stamp self-refreshes every drive tick, drifting the "traffic-based" contract

**Files modified:** `src/session.rs`
**Commit:** `28c093c`
**Applied fix:** `CountingIo` now latches real egress: a new `wrote_bytes: bool` field is set in `poll_write` on `Ok(n > 0)`, and `poll_flush` stores the stamp only when the latch is set (clearing it afterwards). Empty flushes — which yamux issues on every drive-task poll (`Active::poll` → `Fuse<frame::Io>` `poll_flush` with zero pending frames) — no longer refresh the stamp, so `is_fresh` again means "real traffic or ping within `dead_after`" per D-05. Reads still stamp on `Ok(n > 0)`, and data, PINGs, and window-update frames still pass through `poll_write`, so real outbound traffic keeps refreshing. The struct doc comment was updated to state the new contract. Death detection is unchanged: the miss check runs before each tick's post-poll, and with the latch the stamp is never refreshed by an idle poll, so three consecutive silent windows still declare death.

## Verification (where the gates ran)

All gates ran in the **isolated review-fix worktree** (`.claude/worktrees/rf-03-82375-1796191315`, branch `gsd-reviewfix/03-82375`, created per the #2825 `workflow.use_worktrees` default-true protocol; since merged back to `main` and removed). Per-finding Tier-2 `cargo check --offline` passed for each fix before its commit.

Scoped regression gates (all green, run in the worktree with `--offline`):

| Gate | Command | Result |
|------|---------|--------|
| WR-01 | `cargo test --offline --test direct_m0` | 7 passed, 0 failed |
| WR-01 | `cargo test --offline --test mux_m1 stale_session_never_reaches_client` | 1 passed (seeded-stale fixture: budget expires → reset within READY_WAIT + slack, Ok(0) never served) |
| WR-02 | `cargo test --offline --test mux_m1 heartbeat_dead_peer` | 1 passed, 65.22 s (idle leg survives > 4 windows — PEER pings still stamp via reads; death leg 3-miss still fires) |
| WR-02 | `cargo test --offline --test mux_m1 stale_session_never_reaches_client` | 1 passed |

Extra regression sweep (also in the worktree):
- `cargo test --offline --test mux_m1` — 8 passed, 0 failed (full suite, incl. t4_slow_consumer_bounded, fin_vs_rst_through_mux, half_close_through_mux, concurrent_accepts, session_death_resets_all, control_hello_and_data_stream).
- `cargo test --offline --lib` — 6 passed, 0 failed.

## Out of scope (not touched)

`fix_scope: critical_warning` — the 5 Info findings (IN-01..IN-05) were left untouched and remain in `03-REVIEW.md`; they are not counted as skipped. IN-03 was already resolved in the tree by commit `f418d34` and remains out of scope for this run.

---
_Fixed: 2026-12-02T06:14:54Z_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_
