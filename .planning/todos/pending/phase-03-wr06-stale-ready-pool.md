---
title: M1 must-have — stale pooled ready connection must never reach a client (WR-06 carry)
resolves_phase: "3"
source: Phase-02 code review WR-06 (deferred by user decision, 2026-12-01)
created: 2026-12-01
---

# M1 must-have: ready-pool stale-connection detection

Carry from Phase-02 code review **WR-06** (warning, user-deferred to the next
milestone work on the same code): the remote redial loop abandons a pooled
ready connection after READY_OP_TIMEOUT (15 s) of hello silence, but the
capacity-1 pool still holds the dead socket — the next client accept gets a
spurious silent reset while the remote is healthy and re-dialing.

Phase 3 (M1) reworks the ready/reredial lifecycle under yamux, so this must be
designed in there as an explicit must-have:

- [ ] A pooled connection whose hello stage was abandoned (silence/dead) must
      be evicted from the pool (reset + removed), never handed to a client.
- [ ] A behavior fixture proves the stale-eviction: idle past the abandon
      bound → next client flow served by a fresh connection, no spurious
      reset (bounded deadline, Windows-safe shape, no cfg branches).
- [ ] D-02 bounded-wait / D-05 rhythm re-verified after eviction policy lands.

Closes a Phase-2 advisory too: 01-REVIEW-DISPOSITION WR-04 (same root cause,
recorded during the 2026-11-30 cross-phase re-review).
