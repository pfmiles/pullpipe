---
phase: 02
fixed_at: 2026-10-27T03:56:47Z
review_path: .planning/phases/02-direct-mode-m0/02-REVIEW.md
iteration: 1
findings_in_scope: 8
fixed: 8
skipped: 0
status: all_fixed
---

# Phase 02: Code Review Fix Report

**Fixed at:** 2026-10-27T03:56:47Z
**Source review:** `.planning/phases/02-direct-mode-m0/02-REVIEW.md`
**Iteration:** 1

**Summary:**
- Findings in scope: 8
- Fixed: 8
- Skipped: 0

## Fixed Issues

### CR-01: `TargetAddr::parse_str` accepts empty hosts; T-2-01's "host non-empty" validation does not exist, and an empty host dials the remote's own loopback

**Files modified:** `src/cli.rs`, `tests/cli_surface.rs`, `.planning/phases/02-direct-mode-m0/02-SECURITY.md`
**Commit:** 5dfad7b
**Applied fix:** Added a real rejection in the `parse_str` fallback branch: empty hosts and hosts with surrounding whitespace now return an error (`":5432"`, `":443"`, `" :443"`, `"[ ]:80"`, `"\t:1"`) — covering the CLI `--target`/`--connect` value_parser, the TOML config parse, and the remote's hello re-parse, all before any dial. Corrected the T-2-01 mitigation text in 02-SECURITY.md so the register matches the real validation chain (host non-empty whiteness-free check inside `parse_str` at `src/cli.rs`, re-validated on the remote). Added `target_empty_host_rejected` in tests/cli_surface.rs: unit-leg rejects for the parser and a CLI leg locking `pullpipe local --target ':5432'` → exit code 2 with the parse error on stderr.

### WR-01: `write_hello` panics (process abort) on targets longer than `MAX_TARGET_LEN`; length enforcement is debug-only

**Files modified:** `src/pump.rs`, `tests/pump_m0.rs`
**Commit:** 0976914
**Applied fix:** Replaced the `debug_assert!` with a real pre-buffer length gate in `write_hello`: `bytes.len() > MAX_TARGET_LEN` returns `io::ErrorKind::InvalidInput` before the stack buffer is touched, making the `u16` cast and slice bounds provably safe in every profile. The existing `serve`-side resets already handle the returned error. Added a `hello_roundtrip` leg asserting an over-long target errors with `InvalidInput` (never written, never panics) and that an exactly-`MAX_TARGET_LEN` target still writes.

### WR-02: Redial-loop liveness is not guaranteed: unbounded ready-connect and hello read can freeze the loop forever

**Files modified:** `src/remote.rs`
**Commit:** d71a654
**Applied fix:** Added a new named constant `READY_OP_TIMEOUT = 15 s` (no locked constant changed) and wrapped both ready-leg awaits (`TcpStream::connect` and `read_hello`) in `tokio::time::timeout`. On expiry the ready half is reset and the attempt fails, falling through to the existing fixed `REDIAL_INTERVAL` sleep — the D-05 2 s rhythm survives every failure mode, and a stalling/blackholed peer can no longer pin the loop.

### WR-03: `feeder` blocks on the client channel, parking the next ready dial in the OS backlog past `READY_WAIT` (spurious client resets)

**Files modified:** `src/local.rs`
**Commit:** 684b57e
**Applied fix:** Replaced the blocking `client_tx.send(...).await` with the same `try_reserve`-then-send pattern the ready-pool arm uses: a full client queue (capacity 1) resets the overflow newcomer with one INFO line instead of freezing `listener.accept()`, so a ready dial landing mid-window is accepted and pooled promptly and the D-02 spurious reset is eliminated. Doc comment updated to state the new invariant (no accept is ever frozen out of the loop; the D-01 ceiling applies to both queues).

### WR-04: Accept-error `continue` without backoff or logging: silent 100%-CPU busy spin

**Files modified:** `src/local.rs`
**Commit:** 7ae9c00
**Applied fix:** The accept-error path now logs `tracing::warn!("listener.accept failed; backing off briefly before retrying")` and sleeps 50 ms before `continue` — error storms (e.g. EMFILE) are visible in the log and capped at ~20 lines/s instead of a silent full-speed spin. No payload data is logged.

### WR-05: `dial_ready_and_serve`'s hello re-parse error path returns without `reset(&ready)`, violating its own documented T2/D-04 invariant

**Files modified:** `src/remote.rs`
**Commit:** 4e54e91
**Applied fix:** The re-parse of the target string now `reset(&ready)`s before returning the "invalid target in hello" error, honoring the documented T2/D-04 invariant that every target-stage failure emits the RST chain. The path stays unreachable today (read_hello already validated the identical string) but can no longer silently degrade to a graceful close if the two parsers ever diverge.

### IN-01: `CloseReason::Io(io::ErrorKind)` is a dead variant; every pump error is reported as `ResetByPeer`

**Files modified:** `src/pump.rs`
**Commit:** 9d5a8a0
**Applied fix:** The pump error arm now classifies the reported kind: peer-driven abnormal terminations (`ConnectionReset`, `ConnectionAborted`, `BrokenPipe`) keep `CloseReason::ResetByPeer(kind)`; every other kind (`TimedOut`, `UnexpectedEof`, `Interrupted`, …) reports under `CloseReason::Io(kind)`, so the D-06 close line names the real termination cause. Enum doc updated to drop the stale "behaviorally inert" claim. Both halves are still reset in every error case (T2 chain unchanged).

### IN-02: `tests/direct_m0.rs:694-695`: blocking std `ToSocketAddrs` lookup inside the single-threaded async test runtime

**Files modified:** `tests/direct_m0.rs`
**Commit:** 56bd9e3
**Applied fix:** Replaced the blocking `(INVALID_HOST, INVALID_PORT).to_socket_addrs()` with async `tokio::net::lookup_host((INVALID_HOST, INVALID_PORT))` (which resolves on the runtime's blocking pool, never the current-thread worker) wrapped in the file's standard bounded 5 s deadline, so a degraded-resolver hang counts as "unresolvable" instead of stalling the suite. Removed the now-unused `ToSocketAddrs` import; doc comments updated to match.

## Verification

All local compile gates ran inside the isolated reviewfix worktree
(`.claude/worktrees/rf-02-17510-1793072798`, branch `gsd-reviewfix/02-17510`) on the
dev host, end-to-end after the first fix (CR-01) and after the last fix (IN-02), with
`cargo check --offline --all-targets` plus a targeted read-back between findings:

- `cargo fmt --all && cargo fmt --all --check` — **exit 0**
- `cargo check --offline --all-targets` — **exit 0** (lib + all test targets compile)
- `cargo clippy --offline --all-targets -- -D warnings` — **exit 0**

Environment notes (accepted dev-host limitation): this machine cannot link binaries —
`cc` refuses with "You have not agreed to the Xcode license agreements" (exit 69), so
`cargo build`/`cargo test` were deliberately not run and their failure cannot be
attributed to these fixes. The worktree started with no `target/`; its cold
dependency build scripts (executables) hit the same linker refusal, so the check and
clippy gates reused the main checkout's prebuilt `target/` directory via
`CARGO_TARGET_DIR` (a shared cargo cache — check/clippy never link the final
binary, so the type-level gate is identical). The 3-OS GitHub Actions CI is the
authoritative test runner for the behavioral suites (tests/cli_surface.rs,
tests/pump_m0.rs, tests/direct_m0.rs).

No locked constants were modified (pool capacity 1, READY_WAIT = 1000 ms,
REDIAL_INTERVAL = 2000 ms, --dial-timeout remote-only default 10, tokio =1.54.0,
socket2 =0.6.5, clap =4.6.7, MAX_TARGET_LEN = 512). No test was weakened, skipped,
or `#[ignore]`d. New logging names only addresses/targets/counts — no payload bytes.

---

_Fixed: 2026-10-27T03:56:47Z_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_