---
phase: 01-scaffolding-toolchain
reviewed: 2026-11-30T10:07:42Z
depth: standard
files_reviewed: 12
files_reviewed_list:
  - Cargo.toml
  - README.md
  - src/cli.rs
  - src/lib.rs
  - src/local.rs
  - src/pump.rs
  - src/relay.rs
  - src/remote.rs
  - tests/cli_surface.rs
  - tests/direct_m0.rs
  - tests/pump_m0.rs
findings:
  critical: 0
  warning: 2
  info: 3
  total: 5
  necessity: 0
status: issues_found
---

# Phase 01: Code Review Report

**Reviewed:** 2026-11-30T10:07:42Z
**Depth:** standard
**Files Reviewed:** 12
**Status:** issues_found

## Summary

Stale-verification re-review of the phase-1 files against the CURRENT tree. Scope came
from the one evaluation-scope resolver (`check evaluation-scope --phase 01 --since
ac9f316`) — `degraded` / `phase-range` / `no-task-commit-rows`, so the resolver widened
to the phase-directory range with `rangeBase = ac9f316` (the last phase-1 review commit).
File scope: `Cargo.lock`, `Cargo.toml`, `README.md`, `src/cli.rs`, `src/lib.rs`,
`src/local.rs`, `src/pump.rs`, `src/relay.rs`, `src/remote.rs`,
`tests/cli_surface.rs`, `tests/direct_m0.rs`, `tests/pump_m0.rs`. `Cargo.lock` was
excluded as a generated lockfile (12 reviewed). Every change in this window was made by
Phase 2 work touching phase-1-covered files; the resolver reports no
out-of-union/unreachable paths. Necessity assessed against
`gsd-core/references/necessity-review.md` (readable): no necessity findings.

The prior wave's defect cluster is confirmed fixed in the current tree: the empty-host
hole (phase-2 CR-01, fixed in `5dfad7b`) now rejects empty/whitespace-padded hosts at
`src/cli.rs:38-42` on every parse path; `write_hello` carries a real release-safe length
gate (`src/pump.rs:107-115`); feeder handoffs use `try_reserve` (no accept ever parks the
loop); the ready connect + hello read are bounded by `READY_OP_TIMEOUT`; the pump error
arm classifies `ConnectionReset`/`ConnectionAborted`/`BrokenPipe` as `ResetByPeer`.

Two new robustness gaps remain, both in the ready-pool re-dial interaction: (1) a parked
ready connection is never evicted once its remote half abandons the hello wait, so the
capacity-1 pool poisons itself and resets every subsequent dial until a client absorbs
the dead socket; (2) the resolver await between hello validation and target dial is the
one unbounded await left in the attempt loop — a hung resolver freezes the D-05 rhythm
and leaves the client hanging with no reset and no log line. These are Warnings, not
Blockers: they degrade the published D-02/D-05 behavior but cause no data loss.

Findings recorded by the earlier full-scope and delta reports remain recorded in
`01-REVIEW-DISPOSITION.md` and are carried there, not duplicated or renumbered here —
so this report numbers from WR-04 / IN-06 upward. Status of the carried rows against the
current tree: WR-01..WR-03 and IN-01..IN-03 (`.github/workflows/ci.yml` /
`.gitattributes`) still stand — those files are unchanged in this window. IN-04 (empty
host accepted by `TargetAddr::parse_str`) was addressed by Phase 2 commit `5dfad7b`;
IN-05 (`never_loop` seams) was superseded by the Phase 2 local/remote loops (only
`src/relay.rs` retains its documented Phase-3 groundwork seam).

`cargo fmt`/`cargo clippy -D warnings`/`cargo test --all-targets` remain the ship gates
per the README and the untouched ci.yml.

## Warnings

### WR-04: Stale pooled ready connection is never evicted — once the remote abandons its hello wait the pool stays poisoned, resetting every new dial and the first post-idle client

**File:** `src/local.rs:110-121` (serve pairing), `src/local.rs:66-72` (feeder ready arm); interacting with `src/remote.rs:42-49` (`READY_OP_TIMEOUT`), `src/remote.rs:96-110`

**Issue:** A ready connection sits in the capacity-1 pool unpaired until a client
arrives. On the remote side, `read_hello` waits for the local to write the hello — which
only happens at pairing — so with no client the remote times out at
`READY_OP_TIMEOUT` (15 s) and `reset(&ready)` RST-kills its half. The local-side end of
that socket stays parked in the `mpsc` channel forever: nothing rereads, pings, age-checks
or evicts it. The remote then re-dials every `REDIAL_INTERVAL` (2 s); each new accept
hits `try_reserve` failure and is reset with
`INFO "ready pool full; reset extra dial from {peer}"` — an unbounded 2 s-pace INFO flood
while idle (one line per 2 s, forever). When a client finally arrives, `serve` pairs it
with the dead socket: `write_hello` fails against the RST-killed peer (or the pump's
first read does), the client observes a spurious `ConnectionReset`, and only the NEXT
redial refills the pool. Net effect: after any idle burst longer than ~15 s, readiness
is factually lost until one client pays a spurious reset, and the log fills with
misleading "pool full" lines even though the pool holds a corpse. This falsifies the
D-05/D-02 intent that the fixed 2 s rhythm keeps readiness restored automatically —
the pool is full by design, yet unusable.

**Fix:** Bound the liveness of the parked socket. Minimal changes, any one of:
(a) timestamp the pooled socket at `permit.send` (e.g. send
`(TcpStream, Instant)`), and in `serve` before `configure_tcp`/`write_hello` reject
sockets older than `READY_OP_TIMEOUT` with `reset` + one INFO line (every stuck socket
is dead by construction after its remote timed out, so the check is sound); or
(b) have `feeder` replace the parked dead socket instead of refusing — but liveness
cannot be probed without reading, so the timestamp form of (a) is the reliable one.
Also rate-limit the `"ready pool full"` INFO line (e.g. log at `debug!` after the first,
or log at most one per second) so a failed peer can never flood the log again.

### WR-05: Unbounded DNS resolution inside the re-dial attempt breaks the D-05 2 s rhythm and leaves a paired client hanging with no reset

**File:** `src/remote.rs:123-130` (`resolver.resolve(...).await`); the invariant it
breaks is stated at `src/remote.rs:42-48`

**Issue:** WR-02's fix bounded only the two ready-leg awaits (ready `connect` and
`read_hello`) with `READY_OP_TIMEOUT`. The next await in the same attempt — the target
resolution `GetAddrInfo::resolve` → `tokio::net::lookup_host` — has NO timeout wrapper.
`lookup_host` runs on the blocking pool, so the worker thread is fine, but the re-dial
LOOP awaits the outcome with no bound: against a hung or blackholed resolver (misconfigured
DNS, captive network), the attempt neither succeeds nor errors, so the loop stops dialing
altogether and emits no log line. Meanwhile the local side has already paired the client
with this attempt's ready socket and written the hello; the client's connection sits
silent — no bytes, no reset, no D-04 INFO line — indefinitely. `--dial-timeout` bounds
only the target `connect` (help text: "applied to remote target dials"), so the flag a
user would naturally reach for does not cover this leg. The fix report's own claim for
WR-02 — "the D-05 2 s rhythm survives every failure mode" — does not hold for the
resolution failure mode.

**Fix:** Wrap the resolve in a timeout and demote it to the same failure shape as the
other legs, e.g.:

```rust
let addrs = match tokio::time::timeout(READY_OP_TIMEOUT, resolver.resolve(&target.host, target.port)).await {
    Ok(Ok(addrs)) => addrs,
    Ok(Err(e)) => { reset(&ready); tracing::info!("target dial for {target_str} failed: {e}"); return Err(anyhow::anyhow!("resolve {target_str} failed: {e}")); }
    Err(_) => { reset(&ready); tracing::info!("target dial for {target_str} failed: resolve timed out"); return Err(anyhow::anyhow!("resolve {target_str} timed out")); }
};
```

Alternatively run resolution under the user's `dial_timeout` so the flag semantics match
the operator's expectation. Either way the loop falls back to the fixed rhythm and the
client gets the D-04 reset chain instead of silence.

## Info

### IN-06: Numeric-shorthand hosts still pass `TargetAddr::parse_str` — the deferred optional clause of the phase-2 CR-01 fix

**File:** `src/cli.rs:29-51` (fallback branch); the probe evidence is recorded in
`.planning/phases/02-direct-mode-m0/02-REVIEW.md` under CR-01

**Issue:** The accepted CR-01 fix (commit `5dfad7b`) implemented the mandatory part —
empty and whitespace-padded hosts are rejected — but left the fix's own optional clause
undone, and it was never filed as a separate finding anywhere: hosts that are bare
numbers still parse, and POSIX `getaddrinfo` resolves the legacy IPv4 numeric forms to
loopback (`"0":5432` → `0.0.0.0`, `"127.1"`/`"2130706433"` → `127.0.0.1`, empirically
verified on the dev macOS host). A target like `--target "2130706433:5432"` is accepted
by the CLI, crosses the hello verbatim, and — like the fixed empty-host case — makes the
REMOTE dial its own loopback. Likelihood is lower than the typo shape CR-01 closed
(bare-number targets are rarely typed by accident), but the consequence is the same
silent traffic misdelivery, and the behavior stays OS-divergent (macOS/Linux dial
loopback, Windows may error).

**Fix:** In the fallback branch, reject hosts consisting entirely of digits (and the
`0`/`0x...` numeric forms): `if host.chars().all(|c| c.is_ascii_digit()) { return Err(...) }`
(numeric IP literals already arrive through the `SocketAddr` branch, so no legitimate
hostname is lost). Add a `parse_str("127.1:5432")` / `parse_str("2130706433:5432")`
rejection case to `tests/cli_surface.rs::target_empty_host_rejected` or the config unit
tests to lock it.

### IN-07: Re-dial failure logging double-reports and attributes target-stage failures to the ready `connect` endpoint

**File:** `src/remote.rs:62` (redial log line) with `src/remote.rs:127,137,143-144,152`

**Issue:** Two cosmetic diagnostics issues on the failure path. (1) Double reporting:
the target-stage arms print `INFO "target dial for {target_str} failed: {e}"` AND return
the same text as `anyhow` error, which `redial_loop` prints again — every dial/resolve
failure emits two INFO lines whose wording reports the same event differently ("dial
192.168.1.20:9000 failed: resolve db.internal:5432 failed: ..." as the second line, even
though resolving did not involve dialing the ready endpoint). (2) Misattribution: the
loop's fixed prefix `dial {connect} failed:` names the READY leg's address as the failed
dial for every error kind, including pure target-resolution and target-dial failures —
nosy log readers (and anyone grepping for the remote's own endpoint) can misread which
hop failed. No behavior impact; the real cause is still present in the `{e}` chain.

**Fix:** Pick one reporter per failure: drop the `tracing::info!` calls in
`dial_ready_and_serve`'s failure arms and let `redial_loop`'s single line carry the full
chain, or drop the `anyhow` wrap for target-stage errors and log directly with a prefix
that names the target string (the D-04 line exists precisely for that). Either halves
the log volume and removes the misattribution.

### IN-08: Pump error arm reports 0-byte counts — per-direction traffic before a failure is lost from the D-06 close line

**File:** `src/pump.rs:69-92`

**Issue:** `tokio::io::copy_bidirectional` returns `Ok((c2t, t2c))` only on full
double-EOF success; on `Err` it discards the partial per-direction counts, and the error
arm substitutes `(0, 0)`. So a flow that moved 4 KiB before a peer RST logs
"flow db.internal:5432 closed: 0 -> 0 bytes, reason ResetByPeer(ConnectionReset)" —
the D-06 line understates actual traffic on every non-graceful close, which is exactly
the case (D-04) where operators most want to see how much got through.

**Fix:** Track the counts independently of the helper's result — either run the two
directions as the documented `shutdown(WR)` + `copy` pair on the same task set and sum
`AsyncReadExt::read`/`AsyncWriteExt::write` return values, or accept the 0s but have the
D-06 line print them only for Graceful and say "bytes unknown" for error flows, so the
line never asserts a false zero.

---

_Reviewed: 2026-11-30T10:07:42Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_
