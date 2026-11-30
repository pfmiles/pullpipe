---
phase: 02-direct-mode-m0
reviewed: 2026-11-30T14:42:17Z
depth: standard
files_reviewed: 7
files_reviewed_list:
  - src/cli.rs
  - src/local.rs
  - src/pump.rs
  - src/remote.rs
  - tests/cli_surface.rs
  - tests/direct_m0.rs
  - tests/pump_m0.rs
findings:
  critical: 0
  warning: 2
  info: 3
  total: 5
status: issues_found
---

# Phase 02: Code Review Report (re-review of the post-fix tree)

**Reviewed:** 2026-11-30T14:42:17Z
**Depth:** standard
**Files Reviewed:** 7
**Status:** issues_found

## Summary

This is the **re-review** of the phase-02 source after the eight verification-stale fix commits of 2026-10-27 (`5dfad7b`, `0976914`, `d71a654`, `684b57e`, `7ae9c00`, `9d5a8a0`, `56bd9e3`, `4e54e91`). The previous `02-REVIEW.md` (12 files, findings CR-01, WR-01..WR-05, IN-01..IN-02) is superseded by this report; its findings are already disposed in `02-REVIEW-DISPOSITION.md` and re-verified below — **all eight are applied soundly** in the current tree (HEAD `6cf67a7`, branch `main`). `cargo check --offline --all-targets` passes on this dev host (exit 0); runtime suites remain CI-authoritative per the locked local-red/CI-green contract (dev host cannot link binaries — Xcode license).

The re-review surfaces **5 new findings** (fresh IDs, none reusing a disposed number): two warnings in the redial-loop/ready-pool liveness family that the prior review did not cover — (WR-06) a stale pooled ready connection, abandoned by the remote's 15 s hello timeout, occupies the capacity-1 pool slot and poisons it: every re-dial in the idle window is destroyed at accept and the first client after the idle gets an unexplained ConnectionReset while the remote is actively re-dialing; (WR-07) `resolver.resolve()` is the only dial-path await with no timeout, so a stalling DNS breaks the D-05 2 s rhythm and defeats the D-03 `--dial-timeout` semantics that bound the connect right after it. Three info findings complete the batch: (IN-03) target-stage failures are double-reported (two INFO lines per attempt, one mislabeled), (IN-04) the error arm of `pump` hard-codes 0→0 byte counts, so the D-06 close line can claim "0 → 0 bytes" after real traffic flowed, and (IN-05) legacy numeric-shorthand hosts (`2130706433:5432`, `127.1:5432`, `0:5432`, `12345:5432`) still parse and resolve via inet_aton semantics to loopback/unspecified addresses — empirically re-verified on this macOS host with `getaddrinfo` — the residual half of CR-01's typo surface that the CR-01 fix explicitly left open as "optional".

Necessity rubric (`references/necessity-review.md`) applied: none of the five findings are impossibility/duplication/phantom-requirement items — every one is reachable behavior on the production path — so no `necessity:` findings are recorded.

## Prior disposition re-verification (the 8 disposed fixes, verified against current source)

| Disposed ID | Fix | Current evidence | Verdict |
|---|---|---|---|
| CR-01 | parse_str rejects empty/whitespace-padded hosts | `src/cli.rs:38-42` (real rejection, pre-dial, all three parse paths: CLI value_parser, TOML config `src/config.rs:123`, remote hello re-parse); locked by `tests/cli_surface.rs:130-153` (unit legs + CLI exit-2 leg) | **verified fixed** |
| WR-01 | real write-side length gate (debug_assert! removed) | `src/pump.rs:107-115` returns `InvalidInput` before the stack buffer; u16 cast and slice provably safe; locked by `tests/pump_m0.rs:233-248` | **verified fixed** |
| WR-02 | ready connect + hello read bounded by `READY_OP_TIMEOUT` (15 s) | `src/remote.rs:49, 85-94, 96-109`; expiry path resets the ready half and falls through to the 2 s tick | **verified fixed** |
| WR-03 | feeder client handoff uses `try_reserve`, never a blocking send | `src/local.rs:74-89` (esp. 82-88); full queue resets the overflow newcomer, accept loop never parks | **verified fixed** |
| WR-04 | accept-error path logs + 50 ms backoff | `src/local.rs:57-61` | **verified fixed** |
| WR-05 | hello re-parse failure resets the ready half | `src/remote.rs:116-122` (reset before returning "invalid target in hello") | **verified fixed** |
| IN-01 | pump classifies error kinds: ResetByPeer vs Io | `src/pump.rs:73-86` (ConnectionReset/ConnectionAborted/BrokenPipe ⇒ ResetByPeer; else Io); both variants now constructed | **verified fixed** |
| IN-02 | async `lookup_host` (blocking pool) replaces std `to_socket_addrs` inside the async test | `tests/direct_m0.rs:697-707` wrapped in the 5 s bounded deadline; `ToSocketAddrs` import gone | **verified fixed** |

## Warnings

### WR-06: Stale pooled ready connection (abandoned by the remote's 15 s hello timeout) poisons the capacity-1 ready pool — the first client after an idle gets a spurious, silent ConnectionReset while the remote is healthy and re-dialing

**File:** `src/remote.rs:49` + `src/remote.rs:96-109`, `src/local.rs:66-72`, `src/local.rs:110-121`
**Issue:** `READY_OP_TIMEOUT` (15 s) bounds the remote's hello *read*: the remote dials the local end, the connection is accepted and pooled ready, and the remote then waits for the hello that only a client trigger produces. If no client arrives within 15 s (the routine idle case), the remote times out, **`reset(&ready)`s the pooled connection (a real RST)** and bails (`src/remote.rs:96-109`). The local side never observes this: the socket object remains parked in the capacity-1 channel. Every subsequent re-dial (2 s rhythm) completes its TCP handshake, is accepted by the feeder, and is then **destroyed at accept** by the full-pool arm (`src/local.rs:66-72`, "ready pool full; reset extra dial") — while the remote-side counterpart logs "hello read failed: Connection reset by peer" and retries, so the idle system logs a paired failure every ~2 s indefinitely. The poison is only drained when a client arrives: serve takes the dead socket, `write_hello` fails immediately (write to an RST'd socket ⇒ `EPIPE`/`ECONNRESET`), and the client is reset **with no log line at all** (`src/local.rs:117-121` has no INFO on this failure path). The next redial then fills a fresh slot, so the system recovers — but the first client after any idle ≥ 15 s gets a spurious reset even though the remote is up and dialing on rhythm, which is exactly the D-02 spurious-reset class WR-03 was supposed to eliminate. (The same family includes the rare fresh-socket `configure_tcp(&ready)?` failure at `src/remote.rs:95`, which also abandons a pooled connection without a local-visible RST.) No payload or security impact — it is a liveness/UX defect plus silent-failure diagnostics.
**Fix:** Serve-side: treat a hello-write failure on a pooled ready as "that ready was dead", not "the client must die" — reset the dead ready, and bounded-retry the pool for a healthy connection before giving up on the client:
```rust
Ok(Some(mut ready)) => {
    if configure_tcp(&ready).is_err() {
        reset(&ready); reset(&sock); continue;
    }
    // WR-06: a pooled ready can be stale (remote abandoned it at the 15 s
    // hello deadline). On hello-write failure, retry the pool within a
    // bounded budget (REDIAL_INTERVAL + slack) instead of instantly
    // resetting the client; the remote's next re-dial lands within ~2 s.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        match write_hello(&mut ready, &target.to_string()).await {
            Ok(()) => break,
            Err(_) => {
                reset(&ready);
                tracing::info!("stale ready connection; waiting for the next re-dial");
                match tokio::time::timeout_at(deadline, ready_rx.recv()).await {
                    Ok(Some(next)) => ready = next, // retry with the fresh dial
                    _ => { reset(&sock); tracing::info!("no healthy ready within retry budget; reset accept from {peer}"); continue 'serve; }
                }
            }
        }
    }
    // ... open line + pump as today
}
```
(requires labeling the outer `while let Some(...)` loop). Add the missing INFO line for the give-up path; an alternative/complement is purging dead pool entries when the feeder's accepts are reset — but the serve-side retry is the minimal change that makes the first post-idle client servable by the very next re-dial.

### WR-07: `resolver.resolve()` is unbounded — a stalling DNS resolution breaks the D-05 2 s redial rhythm and defeats the `--dial-timeout` bound that covers the connect right after it

**File:** `src/remote.rs:123-130` (contrast `src/remote.rs:131-155`)
**Issue:** Every dial-path await in `dial_ready_and_serve` is bounded except one: the ready connect and the hello read carry the 15 s `READY_OP_TIMEOUT` (WR-02 fix), and the target *connect* carries the D-03 `--dial-timeout` wrap — but `resolver.resolve(&target.host, target.port).await` (line 123) has no timeout at all. In production the seam is `GetAddrInfo` = `tokio::net::lookup_host` (`src/remote.rs:32-36`), which runs `getaddrinfo` on the blocking pool and can stall for the OS resolver timeout (tens of seconds, or minutes with misconfigured search domains/SERVFAIL retries). Consequences: (a) the redial-loop iteration becomes arbitrarily long, breaking the fixed D-05 rhythm — the next ready dial only starts after the stall ends, so clients arriving later fall into the D-02 bounded-wait reset window; (b) D-03's own contract ("Dial timeout in seconds applied to remote target dials") is silently not applied to the resolution half of the dial — an operator setting `--dial-timeout 1` to fail flows fast gets a DNS stall instead; (c) the flow-side visible behavior is a client hanging on a connected-but-silent socket for the full stall (then a D-04 reset if resolution fails). A failed *target* dial is bounded; a failed *resolution* is not — the same logical operation has split timeouts.
**Fix:** Bound the resolve with the same plumbing, e.g. reuse the dial timeout and add a sane floor so a healthy LAN resolution is never clipped:
```rust
let resolve_budget = dial_timeout.map_or_else(
    || Duration::from_secs(10), // None leg: OS-default connect should also get a resolution bound
    |d| d.max(Duration::from_secs(5)),
);
let addrs = match tokio::time::timeout(resolve_budget, resolver.resolve(&target.host, target.port)).await {
    Ok(Ok(addrs)) => addrs,
    Ok(Err(e)) => { reset(&ready); tracing::info!("target resolve for {target_str} failed: {e}"); return Err(anyhow::anyhow!("resolve {target_str} failed: {e}")); }
    Err(_)     => { reset(&ready); tracing::info!("target resolve for {target_str} timed out"); return Err(anyhow::anyhow!("resolve {target_str} timed out")); }
};
```
(The exact budget is a policy choice — the essential part is that *no* dial-path await remains unbounded, keeping the D-05 rhythm and D-03 fail-fast semantics intact.)

## Info

### IN-03: Target-stage failures are double-reported — two INFO lines per failed attempt (D-05 prescribes one), and the resolve-failure line mislabels itself as a dial failure

**File:** `src/remote.rs:61-63` + `src/remote.rs:125-128, 135-138, 141-144, 149-152`
**Issue:** All four target-stage failure paths emit an inner `tracing::info!("target dial for {target_str} failed: …")` *and* return an Err, which `redial_loop` then logs again as `"dial {connect} failed: {e} (redial in …)"` — two INFO lines per attempt, against D-05's locked "one line per failed dial". The resolve-failure inner line (`src/remote.rs:127`) additionally says "target dial … failed" when the failure was a *resolution* failure (the Err text itself says "resolve … failed" two lines later), and the ready-dial/hello rejection paths (lines 92-93, 98-109) correctly log once — so the duplication is inconsistent by path, not uniform.
**Fix:** Drop the four inner `tracing::info!` calls and let `redial_loop`'s single line carry the attempt; the returned `anyhow` errors already embed the target string (`"resolve {target_str} failed: {e}"`, `"target dial for {target_str} failed: {e}"`, `"dial timeout for target {target_str}"`), so the target is not lost from the loop's line. (Or keep the inner lines and change them to `tracing::debug!` if per-stage verbosity is wanted at debug level.)

### IN-04: The pump error arm hard-codes 0→0 byte counts, so the D-06 close line can report "0 → 0 bytes" after real traffic flowed

**File:** `src/pump.rs:87-92` + `src/remote.rs:161-166`
**Issue:** `tokio::io::copy_bidirectional`'s error does not carry partial counts, and the error arm returns `client_to_target: 0, target_to_client: 0`. The remote's unconditional D-06 close line then logs `"flow {target} closed: 0 -> 0 bytes, reason Io(...)"` for flows that moved bytes before an error (e.g. a full request sent, then `UnexpectedEof`/`ConnectionReset` mid-response). "0 → 0" reads as "nothing flowed", which misleads any later D-06/JSONL consumer and audits of failed flows. (The local side's failure line correctly reports no counts, so only the remote close line is affected.)
**Fix:** Either make the close line honest about unavailability (`if reasons`): log `"flow {target_str} closed with {reason:?} (byte counts unavailable on error paths)"` when `reason != Graceful`, or count bytes for real with two `tokio::io::BufReader/BufWriter`/counting-writer wrappers around `copy_bidirectional` so the report always carries true counts.

### IN-05: Legacy numeric-shorthand hosts still resolve to loopback/unspecified addresses — the residual half of CR-01's typo surface remains open

**File:** `src/cli.rs:29-50` (fallback branch has no numeric-form check; the CR-01 fix at 38-42 rejects only empty/whitespace hosts)
**Issue:** The CR-01 fix's own text left "reject all-digit legacy-format hosts" as optional, and the current parser still accepts every inet_aton shorthand. Empirically re-verified on this dev host with `getaddrinfo`: `"2130706433"` ⇒ `127.0.0.1`, `"127.1"` ⇒ `127.0.0.1`, `"0"` ⇒ `0.0.0.0` (connecting to `0.0.0.0` lands on the dialing machine itself on POSIX), `"12345"` ⇒ `0.0.48.57`. So `pullpipe local --target 2130706433:5432` (or a TOML `target = "2130706433:5432"`, or a forged hello carrying it) still makes the **remote dial its own loopback**, and `0:5432` makes it dial the unspecified address — the exact "silent misdelivery to loopback" consequence CR-01 was raised for, now reachable through a different spelling. Note the deliberate loopback spellings (`127.0.0.1:5432`, `[::1]:5432`) are legitimate targets by design (the remote runs next to the service), so the fix should reject only the *legacy shorthand forms*, not loopback itself. Info rather than Critical because the shorthand forms are far less likely typo outputs than the empty host (":5432") and explicit loopback already works by design.
**Fix:** In the fallback branch of `parse_str`, reject hosts that parse as legacy IPv4 shorthand while letting canonical dotted-quad pass:
```rust
// edition-safe (1.85): nested if-let, no let-chains
if host.chars().any(|c| c.is_ascii_digit()) {
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        if ip.to_string() != host {
            return Err(format!(
                "host {host:?} is a legacy IPv4 shorthand ({ip}); use the canonical dotted-quad form, got {s:?}"
            ));
        }
    }
}
```
(canonical `127.0.0.1` round-trips to the same string and passes; `2130706433`, `127.1`, `0`, `0x7f000001`, octal forms all change under `to_string()` and are rejected). Add unit legs for `"2130706433:5432"`, `"127.1:5432"`, `"0:5432"` next to `target_empty_host_rejected` in `tests/cli_surface.rs`.

## Checks that passed (re-verified, not re-flagged)

- **All eight disposed fixes soundly applied** — see the disposition table above; CR-01's parser fix and lock test (`tests/cli_surface.rs:130-153`) and WR-01's real length gate with `hello_roundtrip` locking leg (`tests/pump_m0.rs:233-248`) were the two explicitly called out, both verified line-by-line.
- **Compile gate:** `cargo check --offline --all-targets` — exit 0 on the post-fix HEAD (lib + all test targets).
- **T1 half-close** (`copy_bidirectional` verbatim, EOF shuts only the opposing write half, `src/pump.rs:62-94`), **T2 FIN/RST** (siblings reset only on already-condemned connections; every `reset()` call site drops the socket before returning), **hello validation order** (version → length before allocation → read → UTF-8 → parse, all before any dial; every rejection `Ok(None)` + caller reset + log), **capacity-1 pool** (`try_reserve` on both arms, oldest kept, `src/local.rs:66-89`), **injection seams** (production `classify`/`GetAddrInfo` on the shipped paths; fakes confined to `tests/`), **no unwrap/expect/panic in production src/** — all still hold in the current tree.
- **D-07 portability discipline** holds in the fixtures: single FIN/RST assertion shape, no `cfg` branches; the tokio timeout wrappers sit outside the D-07 assertions (`tests/direct_m0.rs:425-450, 771-800`).
- **D-11 lockstep:** `REMOTE_EXAMPLE` byte-identical across `src/cli.rs:65, 81` and `tests/cli_surface.rs:17`.

---
_Reviewed: 2026-11-30T14:42:17Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
