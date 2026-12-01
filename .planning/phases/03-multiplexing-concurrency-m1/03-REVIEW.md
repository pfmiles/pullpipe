---
phase: 03-multiplexing-concurrency-m1
reviewed: 2026-12-01T16:58:00Z
depth: standard
files_reviewed: 10
files_reviewed_list:
  - Cargo.toml
  - examples/spike.rs
  - src/hello.rs
  - src/lib.rs
  - src/local.rs
  - src/pump.rs
  - src/remote.rs
  - src/session.rs
  - tests/direct_m0.rs
  - tests/mux_m1.rs
findings:
  critical: 0
  warning: 2
  info: 5
  total: 7
  necessity: 0
status: issues_found
---

# Phase 03: Code Review Report

**Reviewed:** 2026-12-01T16:58:00Z
**Depth:** standard
**Files Reviewed:** 10
**Status:** issues_found

## Summary

Reviewed the whole phase-03 code diff (commits `81fba14`, `81d7060`, `f64e041`, `244a495`,
`97b47fc`, `b5ff127`; scope resolved as the union of the three SUMMARY `key_files` lists,
cross-checked by `check evaluation-scope --phase 03` against rangeBase `095a3cb` — identical
10-file set). The durable-yamux-session layer (`src/session.rs`), the local/remote glue, the
`Resettable` pump seam, the M1 hello codecs, the promotion in `Cargo.toml` (unchanged `=pins`),
and the re-plumbed `direct_m0` / new 8-fixture `mux_m1` suites.

**High-level assessment:** the phase's core machinery is correct. The three load-bearing
yamux-0.14.1 assumptions were verified against the vendored source, not just the tests: (1)
stream writes wake the parked drive-task connection poll via the `stream_receivers` command
channel (`Active::poll` consumes `SelectAll<TaggedStream<…, mpsc::Receiver<StreamCommand>>>`),
so flow latency is not tick-bound; (2) dropping a stream without `poll_close` emits a real RST
frame (`on_drop_stream`: `State::Open ⇒ rst()`), so the no-op `SessionStream::reset_half`
plus pump-drop genuinely preserves D-01/T2; (3) the RTT sampler (`rtt.rs`, `PING_INTERVAL =
10 s`, single-in-flight) emits pings only when the connection is regularly polled — exactly the
wake the drive task's 15 s tick provides. The switch-over semantics of FIN/RST/half-close
through the mux are pinned by fixtures that assert the right observable, and D-06/D-07 hold:
backpressure is pure credit-window, no explicit queues, no stall timers.

Two warnings concern the session registry's death-handling observable behavior, not data
integrity: an off-window client reset per re-dial, and a subtle drift in the D-05 activity-stamp
semantics that is harmless today but matters to Phase 4 consumers. No critical findings: the
WR-06 one-way door (a stale/dead session can never reach a client) is enforced by a compound
gate (`is_fresh` + `is_alive` inside `open_stream`) and holds on every path analyzed.

**Deviation assessment (commissioned): all sound, none merely "documented".**
- *Interrupted-run recovery (Pattern C)* — process-level, user-approved; the two Rule-1 repairs
  are correct root-cause fixes: the tracing-subscriber collision now panics loudly (a silent
  empty capture can never fake a pass), and the drain-to-health seam models D-05's
  any-traffic definition honestly (window updates ARE liveness). Both correct.
- *t4 cap-3 / 768 KiB* — verified against yamux 0.14.1 `connection.rs` (`poll_new_outbound`
  checks `streams.len() >= max_num_streams`, and the control stream occupies one slot), so the
  plan's literal cap-2 could not carry two data streams; 768 KiB keeps the ≥ 256 KiB × n
  invariant. Arithmetic is right.
- *Corpse injector forgets the Connection* — byte-silent corpse (no FIN/RST, fd reaped at
  process exit); drain-task drops queue commands to a never-again-polled connection, so nothing
  reaches the wire. Test-only, sound.
- *03-03 production-cadence idle leg* — the ms-injection requirement is honored exactly where it
  was locked (WR-06 stale fixture, 50 ms/150 ms); idle survival is paced at 15 s because the
  pinned dependency's 10 s ping pacing makes sub-second windows provably ping-less. Honest.
- **Cleartext M1 is the accepted Phase-4 residual (crypto comes with relay/pairing):** noted as
  accepted, not flagged.

Necessity rubric (read from the profile's `references/necessity-review.md`) applied: no finding
qualifies — the cap gates and triage adapters all defend real, reachable states (trust
boundaries and race windows, not impossible ones). `necessity: 0`.

## Warnings

### WR-01: Dead session handle parked in the registry resets one healthy client per re-dial — off the D-02 re-dial window

**File:** `src/local.rs:109-147` (session_acceptor) + `src/local.rs:157-221` (serve)

**Issue:** When a session dies, `session_acceptor`'s inner re-publish loop breaks, but the
handle clone it already sent remains parked in the capacity-1 `session_tx` channel. When the
remote re-dials (2 s rhythm) and the NEW session's first publish arrives, it queues **behind**
the dead handle (mpsc is FIFO). The first client accept after the re-dial therefore consumes
the dead handle and is reset — even though a fresh, fully established session is sitting next
in the channel — at an arbitrary later time, not within D-02's ~2 s re-dial window. Two
observations make this a genuine regression vs M0: M0's pool was consumed-then-refilled (an
empty pool put the client on the 1 s bounded wait while the re-dial could still fill it);
M1's parked corpse turns that timing into a guaranteed single reset per death/re-dial cycle,
whenever the next client happens to arrive (minutes later is possible). The reset is correct
in shape (real RST via the stale branch or `open_stream`'s `session_lost`), so WR-06 holds —
the flaw is resetting a client that a fresh session could have served.

**Fix:** In `serve`'s hit path, skip dead handles within the same `READY_WAIT` budget instead
of resetting the client against them — deadline-shared re-recv, then fall through to the
existing miss path (the seeded-stale fixture stays green: with no fresh handle following, the
budget expires and the reset lands within `READY_WAIT + slack` exactly as asserted):

```rust
let deadline = tokio::time::Instant::now() + READY_WAIT;
let session = loop {
    match tokio::time::timeout_at(deadline, session_rx.recv()).await {
        Ok(Some(s)) if !s.is_alive() => continue, // dead handle: skip within the budget
        other => break other,
    }
};
match session {
    Ok(Some(session)) => { /* existing freshness + cap + open flow */ }
    _ => { reset(&sock); tracing::info!("no ready remote within {READY_WAIT:?}; reset accept from {peer}"); }
}
```

### WR-02: `CountingIo::poll_flush` stamps activity on EMPTY flush polls — the D-05 freshness stamp self-refreshes every drive tick, drifting the "traffic-based" contract

**File:** `src/session.rs:128-175` (CountingIo), `src/session.rs:225-228` (is_fresh)

**Issue:** Verified in the vendored chain: `Active::poll` (`yamux 0.14.1
src/connection.rs:424`) calls `socket.poll_flush_unpin` on every poll; `Fuse<frame::Io<T>>`
forwards to `frame::Io::poll_flush`, whose `poll_ready` returns `Ready` at
`WriteState::Init` — i.e. with **zero pending frames** — before delegating to the inner
`CountingIo::poll_flush`, which then stores `stamp_now()`. So every drive-task poll (at least
once per 15 s heartbeat tick, the D-04 re-poll) refreshes the stamp even when nothing crossed
the wire. Two consequences: (1) `is_fresh` no longer means "traffic or ping within
`dead_after`" (D-05's literal口径) but "the local drive polled within `dead_after`" — the
docstring contract drifted; (2) when the session dies, the frozen stamp is at most one
`hb_interval` old, so a parked dead handle reads **fresh for up to ~`dead_after − hb_interval`
(≈30 s in production)** — the WR-06 stale branch does not fire then, and the reset surfaces
from `open_stream`'s `is_alive` check instead. Outcome always remains a reset (WR-06 holds —
`serve` never serves a poisoned session), but the fixture-pinned stale branch is not the branch
production takes for the first ~30 s after death, and Phase 4 reconnect machinery consuming
`is_fresh` would inherit a liveness signal that is self-refreshing rather than peer-derived.
Death detection itself stays correct: the miss check runs before the post-tick poll in each
iteration, so the age measured at tick N is against the stamp written at tick N−1 — three
consecutive self-refreshed windows still mean silence.

**Fix:** Stamp only real egress — `CountingIo` cannot see byte counts at flush time, so latch
writes: keep a `written: bool` per poll cycle, set it in `poll_write` when `Ok(n > 0)`, and
have `poll_flush` store the stamp only when `written` is true (clearing it afterwards). Reads
already stamp on `Ok(n > 0)`; with the latch, outbound data, PINGs and window-update frames
still refresh (they all pass through `poll_write`), while an idle, silent poll no longer does:

```rust
fn poll_write(...) -> Poll<io::Result<usize>> {
    let poll = Pin::new(&mut self.inner).poll_write(cx, buf);
    if let Poll::Ready(Ok(n)) = &poll { if *n > 0 { self.wrote_bytes = true; } }
    poll
}
fn poll_flush(...) -> Poll<io::Result<()>> {
    match Pin::new(&mut self.inner).poll_flush(cx) {
        Poll::Ready(Ok(())) => {
            if self.wrote_bytes {
                self.last_activity.store(stamp_now(), Ordering::Relaxed);
                self.wrote_bytes = false;
            }
            Poll::Ready(Ok(()))
        }
        other => other,
    }
}
```

(If the self-refreshing semantics were instead judged desirable, the docstring and D-05
wording must be updated to say so explicitly — either way, code and locked decision must agree.)

## Info

### IN-01: `spike_deps_are_dev_only` asserts promotion now — the name no longer describes the invariant

**File:** `examples/spike.rs:239-292`

**Issue:** The test was re-homed to the M1 promotion truth: it now asserts yamux/futures/
tokio-util live in `[dependencies]` at their spike-validated `=pins` and only snow remains
dev-only. The name "dev_only" is misleading for a promotion-lockstep assertion; future readers
will look for a dev-only violation check this no longer performs.

**Fix:** Rename to something like `spike_deps_promotion_pins_locked` and mirror the rename in
the doc comment (the OPS-03 cross-platform build evidence value is unaffected).

### IN-02: Duplicated cap-refusal error construction in `session.rs` — two byte-identical message templates to keep in sync

**File:** `src/session.rs:259-267` and `src/session.rs:557-562`

**Issue:** The fast-path cap refusal in `SessionHandle::open_stream` and the serialized
recheck in `drive_task`'s `DriveCmd::Open` arm build the same `"stream cap reached ({n}) —
resetting this accept (MUX-03 fail-fast)"` error from two literals. The local-side log/observable
behavior depends on this text; a future edit to one string diverges the two paths silently.

**Fix:** Extract one helper, e.g. `fn cap_refusal(cap: usize) -> io::Error`, called from both
sites.

### IN-03: Fixed 500 ms sleep in the stray-byte leg is a race against slow CI — a deterministic observation exists

**File:** `tests/mux_m1.rs:424`

**Issue:** `assert_stray_byte_not_credited` sleeps a fixed 500 ms so the accept-side handshake
completes before the client vanishes; if a loaded CI machine stalls the loopback handshake past
that window, `accept_ready`'s reply write fails and the leg panics on "must be ACCEPTED" for a
machine irregularity, not a code defect (15/15 locally, but the mechanism is timing, not
observation).

**Fix:** Replace the sleep with an observation: after writing the valid `[1][ROLE_REMOTE]`,
poll the control stream until `read_control_hello` returns `Some(HelloRole::Local)` (deadline
10 s), then inject the stray byte and vanish — exactly the handshake-completion signal the
sleep approximates, now race-free.

### IN-04: Dead loop variable in the overflow leg

**File:** `tests/mux_m1.rs:747-753`

**Issue:** `let _ = _idx;` is a leftover suppression for an unused tuple element; the loop
only consumes `(sock, peer)`.

**Fix:** Drop the third tuple element (`for (sock, peer) in [(s1, p1), (s2, p2), (s3, p3)]`)
and remove the dead line.

### IN-05: `next_inbound_stream` holds the tokio Mutex guard across `recv().await`

**File:** `src/session.rs:283-285`

**Issue:** `self.streams_rx.lock().await.recv().await` keeps the `MutexGuard` alive across the
recv await (temporary lifetimes extend to the end of the statement). Today it is safe — the
remote serve loop is the single consumer and nothing else takes the lock — but it is the
documented tokio anti-pattern: any future second consumer (Phase 4 reconnect probing, say)
that locks the same mutex makes the design deadlock-prone with no visible culprit.

**Fix:** Restructure so the guard is dropped at the recv boundary — e.g. hold the receiver in
one place and use `tokio::select!` with a second `mpsc` for other consumers, or wrap with
`tokio::sync::Mutex` only around a `try_recv`-first / structure-swap pattern.

## Checks that passed (verified first-hand, not re-flagged)

- **Write-path liveness:** stream writes reach the wire promptly — yamux's per-stream command
  channel wakes the drive task's parked `poll_next_inbound` (verified
  `connection.rs` `stream_receivers: SelectAll<…>` + `Active::poll`); the 15 s tick only
  governs idle ping pacing, never flow latency.
- **RST-on-drop (D-01/T2):** `on_drop_stream` emits `rst()` for `State::Open` and stays quiet
  for `State::Closed`; `poll_shutdown` first sets `fin_sent` and sends FIN via
  `poll_close` — the pump's drop-without-shutdown error path therefore yields a real RST, and
  the graceful path (both FINs exchanged before the pump returns) drops quietly. The
  `is_closed() && !fin_sent` read triage correctly distinguishes peer RST from drained EOF
  (A1 correction) — a `Closed` stream with our FIN still outbound is impossible except by RST.
- **Cap accounting:** the opener-side gate (`live_streams` vs `max_data_streams`, rechecked
  serially in the drive task before `poll_new_outbound`) cannot overshoot —
  `poll_new_outbound`'s `TooManyStreams` connection-kill path stays unreachable (T-3-05);
  control opens are uncounted and `max_data_streams + 1 = 16 = yamux cap` by construction.
- **Heartbeat coherence:** self-stamp analysis (WR-02) plus the biased select order
  (miss-check before re-poll) yields exactly the locked 15 s / 3 miss ≈ 45 s death window; a
  live peer's ≤10 s pings keep misses at zero; `wait_death` is event-driven (watch channel),
  never a busy poll; the first-tick skip prevents a fresh session from being judged stale on
  its first instant.
- **Validation chain:** hello codecs enforce version → length-cap → UTF-8 → parse before any
  allocation (the M0 T-2-01/02 chain re-encoded); control hello is strictly two bytes with
  role-byte whitelist; all reads are deadline-bounded (`ready_wait`, `READY_OP_TIMEOUT`).
- **D-06/D-07:** zero explicit data queues, zero stall timers; memory bounded by the 8 MiB
  connection window; per-stream credit isolation proven by `t4_slow_consumer_bounded`.
- **direct_m0 re-plumbing:** every fixture now rides `session_acceptor` + the production
  `serve` hit path, and the durable-session assertion (exactly-one-physical-dial per flow
  phase) is a real M1 regression lock, not a weakened M0 one.
- **Hygiene:** `cargo check --lib --bins --offline` clean; pins promoted at unchanged `=`
  versions; no secrets, no `unsafe` in the changed source; `Cargo.lock` untouched by the
  promotion (task-1 evidence).
- **Non-findings worth a sentence only:** the 65 s production-cadence idle leg is a real
  suite-time cost but is recorded against the slow-gate budget in VALIDATION.md; the local
  inbound registry can park at most 16 unconsumed protocol-violating streams before RST-ing
  newcomers (bounded, INFO-diagnosed); failure-path `Ok`-vs-`Err` conversions all preserve
  `ErrorKind::ConnectionReset` end-to-end. None met the bar for a numbered finding.

---

_Reviewed: 2026-12-01T16:58:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
