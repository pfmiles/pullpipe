---
phase: 02-direct-mode-m0
reviewed: 2026-10-26T09:03:31Z
depth: standard
files_reviewed: 12
files_reviewed_list:
  - Cargo.lock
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
  critical: 1
  warning: 5
  info: 2
  total: 8
status: issues_found
---

# Phase 2: Code Review Report

## Summary

`cargo check --offline --all-targets` passes (the only compile evidence the dev host permits), and the Cargo.lock pins are exact (`tokio =1.54.0`, `socket2 =0.6.5` present; not broken by yank). The architecture faithfully honors the locked decisions: single pump home of TCP truth (T1/T2/T3), capacity-1 ready pool with reset-on-overflow, remote-only dialing behind the injectable resolver seam, production `classify`/`GetAddrInfo` on the shipped paths with fixtures confined to `tests/`, and a redial loop that structurally never exits.

The defects found cluster in three places: (1) `TargetAddr::parse_str` accepts an empty host, falsifying the 02-SECURITY.md T-2-01 mitigation claim ("host non-empty") with a demonstrable dial consequence — on this macOS host `getaddrinfo("")` resolves to `127.0.0.1`/`::1` (empirically verified), so a `--target ":5432"` typo makes the **remote dial its own loopback** and pump client bytes into a service on the remote machine; (2) the hello *writer* enforces `MAX_TARGET_LEN` only with `debug_assert!`, so a >512-byte CLI/TOML target panics (process abort under `panic = "abort"`) in release builds; (3) unbounded awaits in the redial loop (`read_hello` and the ready connect) that a stalling peer can freeze forever, killing the D-05 re-dial rhythm entirely.

## Critical Issues

### CR-01 — `TargetAddr::parse_str` accepts empty hosts; T-2-01's "host non-empty" validation does not exist, and an empty host dials the remote's own loopback

- **File/line:** `src/cli.rs:29-37` (fallback branch, esp. line 32 `let host = h.trim_matches(['[', ']']);`), interacting with `src/pump.rs:112-115` (read_hello chain) and `src/remote.rs:92-99` (resolve + dial).
- **Issue:** The 02-SECURITY.md threat register (T-2-01, line 35) claims the hello validation chain includes `TargetAddr::parse_str (host non-empty, port 1..=65535, port 0 rejected)` and marks it "Verified: src/pump.rs:92-113". That claim is false: `parse_str(":5432")` — and the whole `read_hello` → re-parse → resolve → dial chain — accepts an **empty host** (`rsplit_once(':')` yields `("", "5432")`, the bracket-trim leaves `""`, and no emptiness check exists). Empirically verified on the dev macOS host: `getaddrinfo("", 5432)` returns `[('127.0.0.1', 5432), ('::1', 5432)]` — i.e., an empty host **resolves to loopback**. Consequence: an operator typo `--target ":5432"` (or TOML `target = ":5432"`) is accepted by the CLI, crosses the hello verbatim, and the **remote dials `127.0.0.1:5432` on the remote machine** — client bytes get silently pumped into whatever service listens on the remote's own loopback instead of the intended target. This is silent traffic misdelivery, and it falsifies the register's stated security control (a target the register claims is rejected "never dials" — here it *does* dial). Related amplifications from the same probe: `"0"` → `0.0.0.0` (connecting to 0.0.0.0 also lands on the local machine on POSIX), `"127.1"` and `"2130706433"` → `127.0.0.1`; none are rejected by `parse_str`. The behavior is also OS-divergent (macOS dials loopback; Windows likely errors), so the same config dials different hosts per OS.
- **Fix:**
  ```rust
  let host = h.trim_matches(['[', ']']);
  if host.is_empty() || host.trim() != host {
      return Err(format!(
          "host must be non-empty and must not have surrounding whitespace, got {s:?}"
      ));
  }
  ```
  applied inside `TargetAddr::parse_str` (both the `SocketAddr` branch trivially passes, and the fallback branch at src/cli.rs:29-37). Optionally also reject all-digit legacy-format hosts (`"0"`, `"127.1"`, `"2130706433"`) in the fallback branch to close the numeric-shorthand surface. This restores the T-2-01 claim, fixes the SECURITY.md register line, and makes `pullpipe local --target ":5432"` fail at CLI parse time (exit 2) instead of misdelivering traffic. Adding a test case for `parse_str(":5432")` / `parse_str(" :443")` in `tests/cli_surface.rs` or a unit test would lock the behavior.

## Warnings

### WR-01 — `write_hello` panics (process abort) on targets longer than `MAX_TARGET_LEN`; length enforcement is debug-only

- **File/line:** `src/pump.rs:82-90` — `debug_assert!` at line 84, `as u16` truncation at line 87, unchecked slice at line 88.
- **Issue:** `MAX_TARGET_LEN` (512) is enforced only by `debug_assert!`, which vanishes in release builds. The CLI/TOML paths (`src/cli.rs:87-89`, `src/config.rs:123`) accept target strings of arbitrary length, so `pullpipe local --listen 127.0.0.1:10400 --target aaaa…(600×a)…:1111` reaches `write_hello` in `src/local.rs:98`. With `bytes.len() = 600`, `buf[3..3 + bytes.len()]` indexes a 515-byte stack array (`[0u8; 3 + MAX_TARGET_LEN]`) → slice-out-of-range panic; the cast `bytes.len() as u16` additionally truncates for multi-KiB inputs. Since `[profile.release] panic = "abort"` (Cargo.toml:39), the shipped binary hard-aborts; in `run()` the `serve` future is being polled inside `tokio::select!` (`src/local.rs:142`), so the whole local process dies on a value the CLI parser itself accepted without any length hint.
- **Fix:**
  ```rust
  pub async fn write_hello(s: &mut TcpStream, target: &str) -> io::Result<()> {
      let bytes = target.as_bytes();
      if bytes.len() > MAX_TARGET_LEN {
          return Err(io::Error::new(
              io::ErrorKind::InvalidInput,
              format!("target length {} exceeds MAX_TARGET_LEN ({MAX_TARGET_LEN})", bytes.len()),
          ));
      }
      // ... existing framing (u16 cast is now provably safe)
  }
  ```
  (Plus the existing resets in `src/local.rs:98-101` already handle the returned error.) Or reject over-long targets at `TargetAddr::parse_str`. Either way, the reader-side cap (512) must be matched by a real writer-side/parse-side cap, not an assert.

### WR-02 — Redial-loop liveness is not guaranteed: unbounded ready-connect and hello read can freeze the loop forever

- **File/line:** `src/remote.rs:73-75` (`TcpStream::connect` with no deadline) and `src/remote.rs:77-87` / `src/pump.rs:96-116` (`read_hello` with no deadline).
- **Issue:** The review discipline for this phase requires "redial-loop liveness (fixed 2s rhythm, loop must not exit)". The loop itself never exits (good), but a single iteration can hang forever: (a) a peer that completes the ready TCP handshake and then sends fewer than 3 bytes and stalls pins `read_exact` permanently — `read_hello` has no timeout and the loop never reaches its `sleep(REDIAL_INTERVAL)`, so the remote **never redials again** until killed. Trigger: connecting the remote to a wrong/stale `--connect` endpoint, port-squatting on the local listen port, or an on-path host in the trusted-LAN model (M0 has no auth — T-2-07). (b) The ready connect itself is unbounded: a blackholed route puts the OS connect timeout (~75–130 s) inside every iteration, violating the fixed-2s rhythm for that window. This is also a disconnect from `--dial-timeout`, which covers only the *target* dial (D-03), leaving the ready hop undefended.
- **Fix:** Bound both awaits; on timeout, reset + log and fall through to the next 2 s tick:
  ```rust
  // in dial_ready_and_serve
  const READY_OP_TIMEOUT: Duration = Duration::from_secs(15); // > READY_WAIT + RTT slack
  let mut ready = tokio::time::timeout(
      READY_OP_TIMEOUT,
      TcpStream::connect((local.host.as_str(), local.port)),
  )
  .await
  .map_err(|_| anyhow::anyhow!("ready dial to {local} timed out"))??;
  configure_tcp(&ready)?;
  let target_str = match tokio::time::timeout(READY_OP_TIMEOUT, read_hello(&mut ready)).await {
      Ok(Ok(Some(t))) => t,
      Ok(Ok(None)) => { reset(&ready); anyhow::bail!("hello rejected (bad version/length/encoding or invalid target)"); }
      Ok(Err(e)) => { reset(&ready); anyhow::bail!("hello read failed: {e}"); }
      Err(_) => { reset(&ready); anyhow::bail!("hello read timed out"); }
  };
  ```
  The timeout value should exceed `READY_WAIT` (1 s) plus connect latency so a normal flow is never clipped.

### WR-03 — `feeder` blocks on the client channel, parking the next ready dial in the OS backlog past `READY_WAIT` (spurious client resets)

- **File/line:** `src/local.rs:68-70` (`let _ = client_tx.send((sock, peer)).await;`).
- **Issue:** Both channels are capacity 1 (`src/local.rs:139-140`). While `serve` sits in its `timeout(READY_WAIT, ready_rx.recv())` window it does not consume `client_rx`; a second client fills the 1-slot buffer and a third client makes the feeder **await the send**, freezing `listener.accept()`. The remote's re-dial arriving in exactly that window stays in the OS accept backlog instead of being pooled, `serve`'s 1 s timeout expires, and a client is reset **despite the remote actually being ready mid-window** — directly contradicting D-02's intent that a re-dial landing inside the window serves the waiting client. The freeze also delays every subsequent accept by up to `READY_WAIT`. Narrow but real: any 2+ concurrent client connects within a 1 s window can trigger the spurious reset.
- **Fix:** Never block the accept loop on the client channel; mirror the pool-full policy (reset the overflow newcomer):
  ```rust
  AcceptKind::Client => {
      if let Err(e) = client_tx.try_send((sock, peer)) {
          reset(&sock);
          tracing::info!("client queue full; reset accept from {peer} ({e})");
      }
  }
  ```
  (consistent with the `try_reserve` pattern at `src/local.rs:60-66` and the D-01 one-connection ceiling), or restructure the feeder with a `tokio::select!` arm so accepts always win over a blocked send.

### WR-04 — Accept-error `continue` without backoff or logging: silent 100%-CPU busy spin

- **File/line:** `src/local.rs:52-55`.
- **Issue:** On a persistent accept error (e.g., `EMFILE` fd exhaustion — which can persist for minutes), `listener.accept()` fails *immediately* and the loop `continue`s at full speed: one core pegged, zero log lines, and — worse — every arriving client silently backlog-then-RSTs with no diagnostic. "A single accept error is not fatal" is correct, but error *storms* need a log line and a yield.
- **Fix:**
  ```rust
  let Ok((sock, peer)) = listener.accept().await else {
      tracing::warn!("listener.accept failed; backing off briefly before retrying");
      tokio::time::sleep(Duration::from_millis(50)).await;
      continue;
  };
  ```
  (Consider rate-limiting the warn to one line per storm via a `tracing::warn!` at INFO-filtered sites only.)

### WR-05 — `dial_ready_and_serve`'s hello re-parse error path returns without `reset(&ready)`, violating its own documented T2/D-04 invariant

- **File/line:** `src/remote.rs:90-91` (contrast with the comment at `src/remote.rs:88-89`: "From here on every failure is a target-stage failure: reset the ready half").
- **Issue:** `TargetAddr::parse_str(&target_str).map_err(...)?` bails out without calling `reset(&ready)`, so the ready half would be dropped with a graceful FIN rather than the D-04 RST chain. Reachability today: *provably none* — `read_hello` (src/pump.rs:112-115) already ran the identical pure parser over the identical string and only returns `Some` on success, and `TargetAddr::parse_str` is deterministic (no state, no IO). It is nevertheless a latent trap: the invariant is stated in the adjacent comment, and any future divergence (M1 yamux swap, parser change) silently degrades D-04's "client observes ConnectionReset" contract into a graceful close.
- **Fix:**
  ```rust
  let target = match TargetAddr::parse_str(&target_str) {
      Ok(t) => t,
      Err(e) => {
          reset(&ready);
          return Err(anyhow::anyhow!("invalid target in hello: {e}"));
      }
  };
  ```
  (Or drop the redundant double parse and carry the already-validated `TargetAddr` across the seam, making the unreachable path structurally impossible.)

## Info

### IN-01 — `CloseReason::Io(io::ErrorKind)` is a dead variant; every pump error is reported as `ResetByPeer`

- **File/line:** `src/pump.rs:43-47` vs `src/pump.rs:61-78`.
- **Issue:** The error arm of `pump` always constructs `CloseReason::ResetByPeer(e.kind())`, including for non-reset kinds (`TimedOut`, `Interrupted`, `UnexpectedEof`, …); `CloseReason::Io` is never constructed anywhere in src/ or tests. Harmless now (all error kinds genuinely lead to resets of both halves, and the D-06 line formats the kind either way), but the enum advertises a classification the code never performs, and the warning-shape mismatch could confuse a later D-06/JSONL consumer. Suggest either classifying non-reset kinds under `Io`, or removing the variant until needed.

### IN-02 — `tests/direct_m0.rs:694-695`: blocking std `ToSocketAddrs` lookup inside the single-threaded async test runtime

- **File/line:** `tests/direct_m0.rs:694-695` (`(INVALID_HOST, INVALID_PORT).to_socket_addrs()`).
- **Issue:** `#[tokio::test]` runs on a current-thread runtime; this std (blocking) DNS probe stalls the only worker for the OS resolver timeout if the fixture's network has a slow/hanging DNS instead of the expected instant NXDOMAIN for `.invalid`. It cannot make a correct implementation fail (an Err passes the guard), so it is not flaky — but on a degraded network it adds resolver-timeout latency to the whole suite. Consider `tokio::task::spawn_blocking` or asserting against the injected resolver instead.

## Checks that passed (verified, not re-flagged)

- **T1 half-close:** `copy_bidirectional` used verbatim; EOF shuts only the opposing write half (`src/pump.rs:61-67`); fixture `t1_halfclose` asserts mid-flow EOF propagation and the reverse stream survival.
- **T2 FIN/RST:** siblings only ever `reset()` on already-condemned connections; D-07 unified assertion shape with no `cfg` branches in `tests/pump_m0.rs` / `tests/direct_m0.rs`; `reset()` call sites (local.rs:63,94-95,99-100,113; remote.rs:80/84/95/105/111/119/126) all drop the socket before returning so the armed linger-0 close fires.
- **Hello validation order:** version → length (before any allocation) → read → UTF-8 → parse, all before any dial (T-2-02 honored); every rejection is `Ok(None)` + reset + log on the caller side.
- **Capacity-1 pool:** `mpsc::channel(1)`, `try_reserve` with reset-on-full, oldest kept (`src/local.rs:60-66,139`).
- **Injection seams:** production paths use the real classifier (`local::run` passes `classify`, `src/local.rs:141`) and the real resolver (`remote::run` passes `&GetAddrInfo`, `src/remote.rs:147`); both fakes live only under `tests/`. No `#[cfg(test)]` leakage in production code paths.
- **No unwrap/expect/panic in production src/** (matches are confined to `#[cfg(test)]` blocks in config.rs/policy.rs).
- **Dependency pins:** Cargo.lock carries `tokio 1.54.0` and `socket2 0.6.5` exactly; tokio 1.54.0's yank does not break the committed lockfile — no pin is broken.
- **CLI contract:** `--dial-timeout` is remote-only (D-03), default 10 s rendered in help, `0 ⇒ None` binding tested; SEC-01/SEC-02 policy runs before every bind including the relay arm.