---
phase: 02-direct-mode-m0
reviewed: 2026-12-01T02:51:22Z
depth: standard
files_reviewed: 1
files_reviewed_list:
  - tests/pump_m0.rs
findings:
  critical: 0
  warning: 0
  info: 1
  total: 1
  necessity: 0
status: issues_found
---

# Phase 02: Code Review Report (t2 RST-leg fixture delta)

**Reviewed:** 2026-12-01T02:51:22Z
**Depth:** standard
**Files Reviewed:** 1
**Status:** issues_found

## Summary

This re-review covers the **only source change since the last review**: `tests/pump_m0.rs` in the range `d25d96e..HEAD` (commits `77a5f22`, `eca7885`). The `t2_fin_vs_rst` RST leg was rewritten — the old design (peer half-closes + fully drains via `read_exact`, then linger-0 close) degraded to a graceful FIN on all three OSes (CI run 46560373142 red on ubuntu/windows/macos), so the new design sends the marker, then **blocks in `SockRef::peek` (MSG_PEEK) until the local drain-ack byte arrives without consuming it**, and only then linger-0-closes with that byte still pending — unread received data is what forces the abortive RST. `eca7885` additionally drops the now-dead `std::io::Read` import (clippy `-D warnings`). The D-07 assertion (read ⇒ `Err(ErrorKind::ConnectionReset)`, no cfg branches) is unchanged. The earlier report is superseded; the eight disposed findings and the five open findings (WR-06, WR-07, IN-03, IN-04, IN-05 — all in `src/`, untouched by this delta) are preserved verbatim in `02-REVIEW-DISPOSITION.md` and are not re-litigated.

Verdict on the four commissioned questions:

1. **Ordering is race-free; no green-for-the-wrong-reason path exists.** The peer's `peek` is a *blocking* `recv(MSG_PEEK)` on a blocking std socket (verified: socket2 0.6.5 `Socket::peek` ⇒ `recv_with_flags(…, MSG_PEEK)`, same syscall on the unix and windows backends), and the only possible data in the peer's receive direction is the ack. The local leg reads the marker under a 5 s deadline, then writes the ack unconditionally; it never half-closes, so the peer's `peek` cannot observe EOF (`Ok(0)`) in the healthy flow. Every conceivable failure mode fails *red*: peer connect/write/peek panic ⇒ conn dropped ⇒ graceful FIN ⇒ local `expect_err("a forced RST must read as an error, not Ok")` fires; local marker-read timeout ⇒ red, and the unwind drops the local socket ⇒ FIN ⇒ the blocked peer `peek` returns EOF and the thread self-terminates (no hang, no cross-test interference). If the linger-0 close ever degraded to FIN again (a regression of this exact fix class), local reads `Ok(0)` and the assertion fails. One Info finding (IN-06) hardens the one invariant the fixture leaves implicit.
2. **Windows semantics survive.** MSG_PEEK works identically on Winsock (`recv(…, MSG_PEEK, …)` — socket2's windows backend), and a linger-0 close with unread received data pending is an abortive close discarding that data (RST) — the exact mechanism CI 46562297442 confirms: all four jobs (ubuntu/windows/macos check + musl-static) green at head `eca7885`. The accepted socket is put into nonblocking mode before `tokio::net::TcpStream::from_std`, so the tokio integration also conforms to Windows' WSAEventSelect-style requirements.
3. **The fixture still falsifies its contract truth — with the standing caveat that it is fixture-level, not production-level.** It fails red if (a) the linger-0 + unread-data close degrades to FIN anywhere (`read` ⇒ `Ok(0)` ⇒ `expect_err` panics), or (b) the reset surfaces with any kind other than `ConnectionReset` (the `assert_eq!` fires). It does **not** invoke `pump` or any production code: `t2` validates the portability of the D-07 observation shape (that a socket2 linger-0 RST is observable as exactly `ErrorKind::ConnectionReset` on all three OSes), which is the premise `src/pump.rs::reset`'s documentation contract rests on (`src/pump.rs:34-36` uses the identical linger-0 mechanism). This was equally true of the old leg — the delta changes no production coverage either way.
4. **Hygiene is clean.** `eca7885` correctly removes `std::io::Read` (its only consumers were the old std `conn.read_exact` drain call, now gone); every remaining import is used (`Write` by `std::net::TcpStream::write_all` at line 142, `ErrorKind` at 174/249, `SockRef` at 45/147/277). Verified first-hand: `cargo clippy --offline --test pump_m0 -- -D warnings` exits 0, and `cargo test --offline --test pump_m0` passes 4/4 locally.

Necessity rubric (`references/necessity-review.md`, read from the dsh-gsd profile) applied: IN-06 is an explicit-invariant hardening, not an impossible-state guard — no `necessity:` findings.

## Info

### IN-06: The RST leg's core invariant is implicit — `peek`'s return count is never checked, so a hypothetical EOF-returning peek (`Ok(0)`) would silently skip the ack-wait

**File:** `tests/pump_m0.rs:146-149`
**Issue:** The whole mechanism rests on "the `peek` proves the ack byte arrived and is left unread", but the fixture only guards `peek`'s `Err` arm — `.expect(...)` — and never its length. `socket2::peek` returns `Ok(0)` when the peer observed a FIN (EOF), and on that outcome the code proceeds to `abrupt_close` exactly as if the ack had been peeked. Today `Ok(0)` is unreachable (the local leg never half-closes before the reset assertion, so there is no legal peek outcome other than the 1-byte ack), and even if it happened the test would still go red rather than green — so this is a hardening, not a current flake vector. But the precondition "the ack arrived" is exactly the delta's core design guarantee: a future refactor that let the local leg close early would silently collapse this into the very failure mode the rewrite exists to eliminate (linger-0 close of a drained socket ⇒ FIN ⇒ read `Ok(0)`), with no diagnostic difference.
**Fix:** Assert the peek count so the FIN case is loud and the invariant is explicit:
```rust
let n = SockRef::from(&conn)
    .peek(&mut probe)
    .expect("the local drain-ack must arrive before the reset");
assert_eq!(n, 1, "the peek must observe the 1-byte drain-ack, not EOF (Ok(0))");
```

## Checks that passed (re-verified first-hand, not re-flagged)

- **Ordering determinism.** The only byte flowing local→peer is the ack; the marker-read deadline and the reset-read deadline wrap the local side; `peer.join()` is reached on the success path immediately after the reset assertion, and on every panic path the peer thread unblocks on EOF and exits (local unwind drops the socket ⇒ FIN ⇒ blocked `recv(MSG_PEEK)` returns 0). No unbounded wait survives a failing test.
- **Mechanism truth.** `close(linger-0)` with unread receive data ⇒ abortive RST on Linux/macOS/Windows is the documented TCP semantics; the drained-case FIN degradation is real (CI 46560373142), and the unread-byte variant is green on all three OSes at head (CI 46562297442, musl-static included). The tokio read of a reset, receive-queue-empty socket yields `ECONNRESET`/`WSAECONNRESET` — both map to `ErrorKind::ConnectionReset` — so the single D-07 assertion shape holds without cfg branches.
- **Production-code note (standing, not a defect).** `t2_fin_vs_rst` exercises no `pump`/`reset` production path — it proves the portability premise those call sites depend on (fixture-level contract truth), unchanged from the pre-delta fixture.
- **Hygiene.** Imports all used after `eca7885`; `cargo clippy --offline --test pump_m0 -- -D warnings` clean; `cargo test --offline --test pump_m0` 4/4 green locally.
- **Non-findings worth a sentence only:** the `[0u8; 10]` marker buffer couples to `b"rst-marker".len()` by comment (a `const MARKER` would remove the coupling, but the content assert already turns any mismatch red, never green); `peer.join()` is not panic-safe but the peer provably self-terminates, so no fixture-level reliability impact. Neither meets the test-reliability bar for a numbered finding.

---
_Reviewed: 2026-12-01T02:51:22Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
