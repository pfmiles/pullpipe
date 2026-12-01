# Phase 3: Multiplexing & Concurrency (M1) - Pattern Map

**Mapped:** 2026-12-01
**Files analyzed:** 10
**Analogs found:** 10 / 10

> **Tracked-source gate:** every analog path named in this document was verified git-tracked
> on 2026-12-01 with `git ls-files -- <path>` (non-empty output for: `Cargo.toml`, `src/cli.rs`,
> `src/config.rs`, `src/local.rs`, `src/logging.rs`, `src/policy.rs`, `src/pump.rs`,
> `src/remote.rs`, `tests/direct_m0.rs`, `tests/pump_m0.rs`). No gitignored mirror paths are
> emitted.
>
> **Verbatim integrity:** every excerpt below is copied byte-for-byte from the named file at the
> named line range. M1 is a swap-under retrofit: the M0 code IS the analog for its own M1 edit
> (exact self-analogs). Where no codebase file contains a body (the yamux drive task, the
> triage adapter, the `Resettable` bound, the control-hello codec), the assignment names the
> RESEARCH.md Pattern/Code Example to use — those locked → verified API shapes must not be
> re-invented (03-RESEARCH.md «Architecture Patterns» P1–P5, «Code Examples», `[VERIFIED]` quotes
> against the vendored yamux 0.14.1 source).

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/session.rs` (new) | service (transport/mux glue) | event-driven (one drive task) + streaming (stream registry) | `src/remote.rs` `redial_loop` (spawned forever-loop + fixed interval) + `src/local.rs` `feeder`/`serve` (mpsc channel split) | role-match |
| `src/hello.rs` (new, or a section of pump.rs) | utility (wire codec) | transform (encode/decode frames) | `src/pump.rs` `write_hello`/`read_hello` + `HELLO_VERSION`/`MAX_TARGET_LEN` | exact |
| `src/local.rs` (edit) | service (accept/serve loop) | event-driven + streaming | `src/local.rs` (self — ready-pool → session registry) | exact |
| `src/remote.rs` (edit) | service (session-establish loop) | event-driven + streaming | `src/remote.rs` (self — redial_loop → session loop; resolver seam untouched) | exact |
| `src/pump.rs` (minimal edit) | service (single home of TCP truth) | streaming (bidirectional splice) | `src/pump.rs` (self — signature gains `Resettable` bound, body identical) | exact |
| `src/lib.rs` (implied edit — module registration only) | config (module registry) | — | `src/lib.rs` (self — alphabetical `pub mod` list) | exact |
| `Cargo.toml` (edit — dependency promotion) | config (manifest) | — | `Cargo.toml` (self — exact-pin convention; dev→main promotion, D-08) | exact |
| `tests/mux_m1.rs` (new, Wave 0) | test (in-process dual-role integration) | event-driven + streaming | `tests/direct_m0.rs` (L1/L2/echo harness donor) | exact (fixture donor) |
| `tests/direct_m0.rs` (compile-lockstep risk — see §Planning Flags) | test (in-process dual-role integration) | event-driven + streaming | `tests/direct_m0.rs` (self — call sites of the exact seams M1 changes) | exact |
| `tests/pump_m0.rs` (untouched — regression net) | test (in-process unit) | streaming | `tests/pump_m0.rs` (self — locks pump semantics through the signature change) | exact (no-op) |

### In-file components (no separate modules)

| Component (lives in) | Role | Data Flow | Closest Analog | Match Quality |
|----------------------|------|-----------|----------------|---------------|
| drive task + heartbeat tick (`src/session.rs`, RESEARCH P1/P4) | service (poll loop) | event-driven | loop skeleton `src/remote.rs:55-70`; body has no precedent → RESEARCH P1 (`03-RESEARCH.md:224-246`) | role-match |
| `SessionStream` triage adapter (`src/session.rs`, P2) | middleware (per-stream AsyncRead/AsyncWrite wrapper) | streaming | no codebase precedent (advisor: `pump.rs` EOF/RST semantics it protects) → RESEARCH P2 + Code Example (`03-RESEARCH.md:364-377`) | no-analog |
| control-hello codec `[version u8][role u8]` (`src/hello.rs`/pump.rs, P5) | utility (wire format) | transform | validation chain `src/pump.rs:127-146` (head-check-first discipline); 2-byte fixed head itself is new → RESEARCH P5/A3 | role-match |
| `Resettable` trait + generic pump bound (`src/pump.rs`, P3) | utility (reset seam) | — | reset path `src/pump.rs:34-36`; the trait bound itself is new → RESEARCH P3 (`03-RESEARCH.md:254-258`) | no-analog |
| session liveness registry / accept gate (`src/local.rs`+`src/session.rs`, D-05) | utility (shared atomic stamp) | event-driven | `AtomicBool`/`Arc` fixture shape `tests/direct_m0.rs:134, 143-146, 250-259` | role-match |
| injected `SessionConfig` constants (15 s / 45 s / 1 s / 2 s) | config (timing constants) | — | `src/local.rs:19` `READY_WAIT` + `src/remote.rs:40,49` const block | exact |

---

## Pattern Assignments

### `src/session.rs` (service, event-driven + streaming) — new

**Analogs:** `src/remote.rs` (loop + const shape), `src/local.rs` (channel-split registry shape),
`src/pump.rs` (module-doc convention). The drive-task body, heartbeat, and adapter are
no-precedent: planner MUST point those actions at RESEARCH P1/P2/P4 + Code Examples
(`03-RESEARCH.md:224-246`, `:364-386`), never invent.

**Module doc convention** (`src/pump.rs:1-5`) — every src module opens with a `//!` purpose
block naming the decision tags it implements; session.rs gets the D-01..D-09/MUX tag header:

```rust
//! Single home of TCP truth (TRSP-01/02/03/04, D-04/D-08): the versioned hello
//! codec, the one TCP-option helper every accepted and dialed socket passes
//! through (TRSP-04), the socket2 reset path that emits a real RST (D-04/D-08),
//! and the bidirectional pump whose error path resets both halves. M1 only swaps
//! what sits between the listener and the dialer — this module survives unchanged.
```

**Forever-loop skeleton** (`src/remote.rs:55-70`) — the session drive task and the
session-establish loop both copy this shape: infinite loop, one work call per iteration,
single INFO line per failure, fixed sleep after every iteration (no backoff — D-02/D-05):

```rust
pub async fn redial_loop<R: TargetResolver>(
    connect: TargetAddr,
    dial_timeout: Option<Duration>,
    resolver: &R,
) {
    loop {
        if let Err(e) = dial_ready_and_serve(&connect, dial_timeout, resolver).await {
            tracing::info!("dial {connect} failed: {e} (redial in {REDIAL_INTERVAL:?})");
        }
        // Fixed rhythm (D-05 / Example 5 verbatim): the interval sleeps after every
        // attempt — a completed flow ends the ready state until the next dial lands
        // (D-02's bounded wait absorbs exactly that window), and a failed one keeps
        // the same 2 s pace without backoff/jitter.
        tokio::time::sleep(REDIAL_INTERVAL).await;
    }
}
```

**Constant block convention** (`src/remote.rs:38-49`, `src/local.rs:19`) — public `Duration`
consts with the decision ID in the doc line. M1 constants (`HEARTBEAT_INTERVAL` 15 s,
`HEARTBEAT_MISSES` 3, `SESSION_DEAD_AFTER` 45 s) follow this shape as `pub const`, and the
same values must be injectable via `SessionConfig { hb_interval, dead_after, ready_wait,
redial_interval }` for the WR-06 fixture (RESEARCH P4):

```rust
/// D-05's "≈2 s": one dial attempt per interval, no backoff, no jitter, no
/// heartbeat (all Phase 4 territory).
pub const REDIAL_INTERVAL: Duration = Duration::from_secs(2);

/// WR-02: an upper bound on the two ready-leg awaits (connect + hello read) of
/// one dial attempt. ...
const READY_OP_TIMEOUT: Duration = Duration::from_secs(15);
```

```rust
/// D-02's "≈1 s": the bounded window a client accept waits for a ready connection
/// before the accept is reset (RESEARCH Example 4).
pub const READY_WAIT: Duration = Duration::from_millis(1_000);
```

**Bounded channel registry convention** (`src/local.rs:47-92`) — the stream registry and the
drive-task command channel copy the feeder's `try_reserve` discipline: bounded channels,
ownership-keeping `try_reserve`, reset the overflow newcomer, NEVER `send().await` (RESEARCH
anti-pattern: unbounded channels between glue tasks are banned — bounded mpsc + pause):

```rust
        match classify(peer.ip()) {
            AcceptKind::Ready => {
                // try_reserve keeps ownership of the socket: a full pool (capacity 1)
                // resets the newcomer instead of parking or replacing (D-01 ceiling).
                match ready_tx.try_reserve() {
                    Ok(permit) => permit.send(sock),
                    Err(_) => {
                        reset(&sock);
                        tracing::info!("ready pool full; reset extra dial from {peer}");
                    }
                }
            }
```

**select! + ctrl_c run shape** (`src/local.rs:161-167`, `src/remote.rs:201-207`) — the
top-level run keeps `tokio::select!` with a `ctrl_c` arm; session establishment/drive tasks
are spawned and, where the loop must own the JoinHandle (like `feed`), aborted on return:

```rust
    tokio::select! {
        _ = serve(client_rx, ready_rx, mapping.target.clone()) => {}
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("received signal, shutting down");
        }
    }
    feed.abort();
    Ok(())
```

**Bodies with no codebase precedent (use RESEARCH verbatim):**
- drive-loop skeleton with `tokio::select! { biased; hb.tick(); poll_fn(poll_next_inbound);
  open_cmd_rx }` — RESEARCH P1 (`03-RESEARCH.md:224-246`);
- heartbeat drive-tick + inbound-freshness gate + `last_inbound`/`last_outbound` counting
  socket wrapper — RESEARCH P4 (`03-RESEARCH.md:260-268`, code `:379-386`);
- `SessionStream` triage adapter (poison flag + `is_closed()` → `Err(ConnectionReset)` before
  delegating; peer FIN stays `Ok(0)` EOF) — RESEARCH P2 + code (`03-RESEARCH.md:364-377`);
- explicit `yamux::Config` (16 streams, 8 MiB receive window, explicit default-parity knobs) —
  RESEARCH Code Examples (`03-RESEARCH.md:346-362`).

---

### `src/hello.rs` (utility, transform) — new (RESEARCH allows "or in pump.rs")

**Analog:** `src/pump.rs` hello codec — exact. The M1 data-stream hello reuses the M0 frame
shape byte-for-byte (`[version u8][u16-BE len][target ≤512]`); the control hello adds a
2-byte fixed head `[version=1 u8][role u8]` reusing the same validation discipline (D-09:
strict parse, reject before allocation).

**Constants to reuse verbatim** (`src/pump.rs:16-21`):

```rust
/// The only M0 wire format (versioned hello); M1 replaces it with a yamux control
/// stream without touching the pump (Pattern 2).
pub const HELLO_VERSION: u8 = 1;
/// Allocation cap enforced BEFORE any payload Vec is built — a u16 length claim is
/// otherwise a 64 KiB amplification (Pitfall 7 / T-2-02).
pub const MAX_TARGET_LEN: usize = 512;
```

**Write-side pattern** (`src/pump.rs:100-121`) — fixed stack buffer `3 + MAX_TARGET_LEN`, real
length gate returning `Err(InvalidInput)` before the buffer is touched (the WR-01 lesson:
release-mode-safe, no debug_assert!):

```rust
pub async fn write_hello(s: &mut TcpStream, target: &str) -> io::Result<()> {
    let bytes = target.as_bytes();
    if bytes.len() > MAX_TARGET_LEN {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "target length {} exceeds MAX_TARGET_LEN ({MAX_TARGET_LEN})",
                bytes.len()
            ),
        ));
    }
    let mut buf = [0u8; 3 + MAX_TARGET_LEN];
    buf[0] = HELLO_VERSION;
    buf[1..3].copy_from_slice(&(bytes.len() as u16).to_be_bytes());
    buf[3..3 + bytes.len()].copy_from_slice(bytes);
    s.write_all(&buf[..3 + bytes.len()]).await
}
```

**Read-side validation chain** (`src/pump.rs:127-146`) — the D-09 parse-before-allocate
discipline, extended to the control hello: check head bytes FIRST (version, then the cap)
before any payload Vec exists; every rejection is `Ok(None)` so the caller resets + logs and
the re-dial rhythm survives:

```rust
pub async fn read_hello(s: &mut TcpStream) -> io::Result<Option<String>> {
    let mut head = [0u8; 3];
    s.read_exact(&mut head).await?;
    if head[0] != HELLO_VERSION {
        return Ok(None); // version mismatch → reject
    }
    let len = u16::from_be_bytes([head[1], head[2]]) as usize;
    if len == 0 || len > MAX_TARGET_LEN {
        return Ok(None); // length claim rejected before any allocation
    }
    let mut payload = vec![0u8; len]; // cap already enforced
    s.read_exact(&mut payload).await?;
    let text = match std::str::from_utf8(&payload) {
        Ok(t) => t,
        Err(_) => return Ok(None), // undecodable UTF-8 → reject
    };
    match TargetAddr::parse_str(text) {
        Ok(_) => Ok(Some(text.to_string())),
        Err(_) => Ok(None), // invalid HOST:PORT → reject
    }
}
```

**TargetAddr reuse** (`src/cli.rs:11-27`) — the hello payload's terminal validation (`parse_str`)
stays the single target parser: SocketAddr-first try, rsplit at LAST `:`, empty/padded-host
rejection, port-0 rejection. No second parser exists and none is added (TRSP-05).

The control-hello `[version][role]` 2-byte head itself is new (fixed head, no length/payload
— RESEARCH A3); planner encodes role constants (e.g. `ROLE_LOCAL = 1` / `ROLE_REMOTE = 2`) and
keeps the version byte `1` for both hellos (RESEARCH Open Question 3 recommendation).

---

### `src/local.rs` (service, event-driven + streaming) — edit

**Analog:** `src/local.rs` itself — exact. The ready-pool turns into the session registry;
`serve`'s "wait for ready connection" becomes the D-05 freshness gate + open-stream + data
hello; the feeder classification is unchanged.

**feeder to keep as-is** (`src/local.rs:47-92`) — the accept loop, the `classify(peer)`
Ready/Client split, and both `try_reserve` arms survive (the Ready arm's socket lands in the
session registry instead of the pool). Do not restructure:

```rust
pub async fn feeder(
    listener: TcpListener,
    ready_tx: mpsc::Sender<TcpStream>,
    client_tx: mpsc::Sender<(TcpStream, SocketAddr)>,
    classify: impl Fn(IpAddr) -> AcceptKind,
) {
    loop {
        let Ok((sock, peer)) = listener.accept().await else {
            tracing::warn!("listener.accept failed; backing off briefly before retrying");
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
```

**serve hit/miss skeleton to transform** (`src/local.rs:100-137`) — the bounded
`tokio::time::timeout(READY_WAIT, ...)` miss shape becomes the D-02/D-05 session gate, and the
hit path's configure → hello → spawn-pump chain becomes open-stream → write data hello →
spawn pump over the `SessionStream` adapter leg. Keep: per-flow errors never exit the loop;
miss = one INFO line + reset + continue:

```rust
        match tokio::time::timeout(READY_WAIT, ready_rx.recv()).await {
            Ok(Some(mut ready)) => {
                if configure_tcp(&ready).is_err() {
                    reset(&ready);
                    reset(&sock);
                    continue;
                }
                if write_hello(&mut ready, &target.to_string()).await.is_err() {
                    reset(&ready);
                    reset(&sock);
                    continue;
                }
                tracing::info!("flow {peer} -> {target} opened");
                let target_str = target.to_string();
                tokio::spawn(async move {
                    let report = pump(sock, ready).await;
                    if !matches!(report.reason, CloseReason::Graceful) {
                        tracing::info!("flow {peer} -> {target_str} failed: {:?}", report.reason);
                    }
                });
            }
            _ => {
                reset(&sock);
                tracing::info!("no ready remote within {READY_WAIT:?}; reset accept from {peer}");
            }
        }
```

**flow spawn + D-06 open line** (`src/local.rs:122-129`, excerpt above) — one `tokio::spawn`
per flow (MUX-03: task-per-stream), pump consumes `(client_sock, stream_adapter)`; the
open line stays `tracing::info!("flow {peer} -> {target} opened")`.

**run() head + channel setup** (`src/local.rs:143-168`) — mapping #0 selection, bind error
mapping, banner, capacity-1 mpsc, feeder spawn + select/abort skeleton all stay; only what
flows through the channels changes (session handles instead of raw `TcpStream` ready legs):

```rust
    let listener = TcpListener::bind(mapping.listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {}: {e}", mapping.listen)))?;
    tracing::info!("listening on {} -> {}", mapping.listen, mapping.target);
    let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
    let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);
```

**D-05 liveness gate** — freshness check at accept time BEFORE opening a stream; no
accept-time probing (WR-06). Freshness stamp is the `Arc`-shared atomic from the session (see
registry-component row); the shared-atomic fixture shape is `tests/direct_m0.rs:134,143-146`.

---

### `src/remote.rs` (service, event-driven + streaming) — edit

**Analog:** `src/remote.rs` itself — exact. `redial_loop` upgrades to session establishment
(physical connect → control hello exchange (D-09) → ready); the per-flow pipeline
(read data hello → resolver seam → dial → pump) survives, re-encoded over yamux streams.

**Resolver seam — untouched, the only dial path** (`src/remote.rs:24-36`). Quote it in the
plan as a no-edit invariant (T5 / TRSP-05):

```rust
#[allow(async_fn_in_trait)]
pub trait TargetResolver {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>>;
}

/// Production resolver: the getaddrinfo path wrapped verbatim (tokio::net::lookup_host).
pub struct GetAddrInfo;

impl TargetResolver for GetAddrInfo {
    async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        Ok(tokio::net::lookup_host((host, port)).await?.collect())
    }
}
```

**Bounded-await error chain to re-use** (`src/remote.rs:81-192`) — every stage is
timeout-bounded, and every target-stage failure `reset(&ready)`-then-bail so the local side
observes the RST (D-04). M1 keeps the same stage chain with the stream adapter replacing the
ready socket; per-stream dial failures reset that STREAM (drop without `poll_close` → yamux
RST), not the session (D-01/MUX-03 fail-fast):

```rust
    let target_str = match tokio::time::timeout(READY_OP_TIMEOUT, read_hello(&mut ready)).await {
        Ok(Ok(Some(target))) => target,
        Ok(Ok(None)) => {
            reset(&ready);
            anyhow::bail!("hello rejected (bad version/length/encoding or invalid target)");
        }
        Ok(Err(e)) => {
            reset(&ready);
            anyhow::bail!("hello read failed: {e}");
        }
        Err(_) => {
            reset(&ready);
            anyhow::bail!("hello read timed out");
        }
    };
```

**Resolve + dial with shared budget** (`src/remote.rs:131-169`) — the WR-07 pattern
(resolve bounded by `dial_timeout.unwrap_or(READY_OP_TIMEOUT)`, target dial under D-03
`--dial-timeout`) is carried verbatim for the per-stream dial in M1:

```rust
    let resolve_budget = dial_timeout.unwrap_or(READY_OP_TIMEOUT);
    let addrs =
        match tokio::time::timeout(resolve_budget, resolver.resolve(&target.host, target.port))
            .await
        {
            Ok(Ok(addrs)) => addrs,
            Ok(Err(e)) => {
                reset(&ready);
                return Err(anyhow::anyhow!("resolve {target_str} failed: {e}"));
            }
            Err(_) => {
                reset(&ready);
                return Err(anyhow::anyhow!(
                    "resolve {target_str} failed: resolve timeout"
                ));
            }
        };
```

**Flow report + close line** (`src/remote.rs:174-191`) — the IN-04 discipline: graceful close
prints byte counts, error close prints reason only (no fabricated `0 -> 0` after real
traffic). Identical for stream legs:

```rust
    let report = pump(ready, target_sock).await;
    match report.reason {
        CloseReason::Graceful => tracing::info!(
            "flow {target_str} closed: {} -> {} bytes, reason {:?}",
            report.client_to_target,
            report.target_to_client,
            report.reason
        ),
        _ => tracing::info!(
            "flow {target_str} closed with error, reason {:?}",
            report.reason
        ),
    }
```

**run/select + flag binding** (`src/remote.rs:199-220`) — keep unchanged including the pure
`timeout_from_flag`. Remote opens its FIRST stream (control, yamux id 1) immediately after the
physical dial and writes its control hello (D-09 / RESEARCH P5); local answers its own hello
on the same stream.

---

### `src/pump.rs` (service, streaming) — minimal edit

**Analog:** `src/pump.rs` itself — exact. RESEARCH P3 is the locked change: the pump gains
ONE `Resettable` trait bound and everything else stays byte-identical. `tests/pump_m0.rs`
continues to lock the semantics.

**Signature + body to keep byte-identical** (`src/pump.rs:62-94`) — the new signature per
P3: `pub async fn pump<A, B>(a: A, b: B) -> PumpReport where A: AsyncRead + AsyncWrite + Unpin
+ Resettable, B: AsyncRead + AsyncWrite + Unpin + Resettable`. The body, `CloseReason`
classification, and the reset-both-halves error chain below do NOT change:

```rust
pub async fn pump(mut client: TcpStream, mut target: TcpStream) -> PumpReport {
    match tokio::io::copy_bidirectional(&mut client, &mut target).await {
        Ok((c2t, t2c)) => PumpReport {
            client_to_target: c2t,
            target_to_client: t2c,
            reason: CloseReason::Graceful,
        },
        Err(e) => {
            reset(&client);
            reset(&target);
            let kind = e.kind();
            // IN-01: report the real termination cause — peer-driven abnormal
            // terminations keep ResetByPeer, everything else (TimedOut,
            // UnexpectedEof, Interrupted, ...) reports under Io instead of the
            // old uniform ResetByPeer.
            let reason = if matches!(
                kind,
                io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::BrokenPipe
            ) {
                CloseReason::ResetByPeer(kind)
            } else {
                CloseReason::Io(kind)
            };
            PumpReport {
                client_to_target: 0,
                target_to_client: 0,
                reason,
            }
        }
    }
}
```

**Reset home the trait delegates to** (`src/pump.rs:23-36`) — `Resettable::reset_half(&self)`
for `TcpStream` delegates to the existing `reset()` (the ONLY SO_LINGER home); for the stream
adapter it is a drop-without-`poll_close` no-op (RESEARCH P3). `configure_tcp` stays the only
NODELAY call site (TRSP-04 — the `nodelay_helper` structural guard in `tests/pump_m0.rs:268-316`
machine-checks it, so no new call may be added anywhere):

```rust
pub fn configure_tcp(s: &TcpStream) -> io::Result<()> {
    s.set_nodelay(true)
}

pub fn reset(s: &TcpStream) {
    let _ = SockRef::from(s).set_linger(Some(Duration::ZERO));
}
```

**Report types unchanged** (`src/pump.rs:43-56`) — `CloseReason` and `PumpReport` stay as-is;
the T1 chain (tokio split half `shutdown()` → compat → `Stream::poll_close` → FIN) is
twice-verified (M0 suite + spike) and the generic bound does not touch it. If hello codecs
stay in pump.rs (allowed by RESEARCH), the hello excerpt under §hello.rs applies here.

---

### `src/lib.rs` (config, module registry) — implied edit

**Analog:** `src/lib.rs` itself — exact. Only `pub mod hello;` and/or `pub mod session;`
joins the alphabetical list (`src/lib.rs:1-8`):

```rust
pub mod cli;
pub mod config;
pub mod local;
pub mod logging;
pub mod policy;
pub mod pump;
pub mod relay;
pub mod remote;
```

---

### `Cargo.toml` (manifest) — edit (dependency promotion, D-08)

**Analog:** `Cargo.toml` itself — exact. Promotions are the spike-validated pins already in
`Cargo.lock`; zero version churn, zero new crates (RESEARCH Package Legitimacy Audit). Locked
edits per RESEARCH Installation (`03-RESEARCH.md:126-134`): `cargo add yamux@=0.14.1
futures@=0.3.34`, `cargo add tokio-util@=0.7.20 --features compat`, then remove
yamux/futures/tokio-util from `[dev-dependencies]`.

**Main-deps block today** (`Cargo.toml:17-26`) — destination of the promotion; tokio already
carries `time` + `sync` (MUX-03/MUX-04 need no tokio feature change):

```toml
[dependencies]
anyhow = "=1.0.104"
clap = { version = "=4.6.7", features = ["derive", "env"] }
serde = { version = "=1.0.229", features = ["derive"] }
socket2 = "=0.6.5"
thiserror = "=2.0.21"
tokio = { version = "=1.54.0", features = ["rt-multi-thread", "net", "macros", "signal", "io-util", "time", "sync"] }
toml = "=1.1.8"
tracing = "=0.1.44"
tracing-subscriber = { version = "=0.3.23", features = ["env-filter"] }
```

**Dev-deps block today** (`Cargo.toml:28-35`) — the three lines below move to
`[dependencies]` with pins unchanged (the D-08 comment gains an M1 note: promoted,
spike-validated):

```toml
# D-08: spike-only crates are dev-dependencies — the release binary never links them.
[dev-dependencies]
assert_cmd = "=2.2.2"
futures = "=0.3.34"
predicates = "=3.1.4"
snow = "=0.10.0"
tokio-util = { version = "=0.7.20", features = ["compat"] }
yamux = "=0.14.1"
```

**Do NOT:** touch tokio's version, add libp2p-*, add tokio `test-util` (RESEARCH: injectable
`SessionConfig` durations instead), or run `cargo update`.

---

### `tests/mux_m1.rs` (test, event-driven + streaming) — new, Wave 0

**Analog:** `tests/direct_m0.rs` — the fixture donor (RESEARCH: base shape
`tests/direct_m0.rs:37-259` + WR-06 assertions `:420-450`). Five fixtures: MUX-01
control/hello, MUX-02 slow-consumer, MUX-03 concurrent-accepts, MUX-04 heartbeat,
WR-06 stale-session gate (RESEARCH Test Map).

**File header + discovery wrapper** (`tests/pump_m0.rs:1-8`, `:21-23`) — `//!` header with the
Windows-safety claim and `mod mux_m1 { use super::*; }` so `cargo test --test mux_m1 -- <name>`
filters resolve:

```rust
//! TRSP-02/03/04 pump-contract fixtures, in-process #[tokio::test] over real
//! 127.0.0.1 socket pairs: ... Windows-safe by construction (Pitfall 6):
//! deadline-guarded waits, one bounded std closure thread, no shell assumptions,
//! no cfg branches (D-07).
```

```rust
mod pump_m0 {
    use super::*;
```

**Ephemeral bind helper** (`tests/direct_m0.rs:37-45`) — every fixture listener (L1/L2/echo):

```rust
    async fn bind() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral 127.0.0.1 bind must succeed");
        let addr = listener
            .local_addr()
            .expect("bound listener has a local addr");
        (listener, addr)
    }
```

**Injected resolver** (`tests/direct_m0.rs:53-94`) — `FixedResolver` with `Arc<Mutex<HashMap>>`
+ recording log; M1 mux fixtures reuse it verbatim for the per-stream remote-side dial:

```rust
    impl TargetResolver for FixedResolver {
        async fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
            self.asked.lock().unwrap().push((host.to_string(), port));
            match self.map.lock().unwrap().get(&format!("{host}:{port}")) {
                Some(&addr) => Ok(vec![addr]),
                None => Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("no fixture mapping for {host}:{port}"),
                )),
            }
        }
    }
```

**L1/L2 dual-feeder wiring** (`tests/direct_m0.rs:134-163`) — L1 rides the PRODUCTION
classifier, L2 rides an always-Ready closure with an `Arc<AtomicBool/AtomicUsize>` counter;
M1's L2 becomes the remote session dial's landing listener:

```rust
        let ready_landed = Arc::new(AtomicBool::new(false));
        let l2_flag = ready_landed.clone();
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
            l2_flag.store(true, Ordering::SeqCst);
            AcceptKind::Ready
        }));
```

**Deadline poll (wait-for-ready shape)** (`tests/direct_m0.rs:250-259`) — the goto readiness
poll; M1 replaces the ready-count signal with the session-established signal:

```rust
    async fn wait_for_ready_count(ready_count: &AtomicUsize, min: usize, name: &str) {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while ready_count.load(Ordering::SeqCst) < min {
            assert!(
                tokio::time::Instant::now() < deadline,
                "{name}: wait-for-ready deadline expired (10 s) — the D-05 redial never repopulated the ready pool, so the next flow cannot be tested"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
```

**WR-06 assertion body — locked shape** (`tests/direct_m0.rs:420-450`) — the exact
"`Ok(0)` panics, `Err(ConnectionReset)` passes, 8 s wrapper + `READY_WAIT + 3 s slack`
ceiling" triage RESEARCH mandates for the stale-session gate (copy this miss-shape verbatim):

```rust
        let capped = tokio::time::timeout(Duration::from_secs(8), client1.read(&mut buf)).await;
        match capped {
            Ok(read) => {
                match read {
                    Ok(0) => panic!(
                        "bounded_wait_reset: the miss-path client was closed gracefully (Ok(0)) — the D-02 miss must reset the accept, never close it"
                    ),
                    Ok(n) => panic!(
                        "bounded_wait_reset: the miss-path client received {n} unexpected bytes"
                    ),
                    Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                    Err(e) => panic!(
                        "bounded_wait_reset: the miss-path client must observe ErrorKind::ConnectionReset (D-02 reset), got {e:?}"
                    ),
                }
                let slack = Duration::from_millis(1_000) + Duration::from_secs(3);
                assert!(
                    read_start.elapsed() <= slack,
                    "bounded_wait_reset: the reset arrived after {:?}, beyond READY_WAIT (1 s) + 3 s slack — the D-02 bounded wait is not bounded",
                    read_start.elapsed()
                );
            }
            Err(_) => panic!(
                "bounded_wait_reset: the client read never resolved within 8 s — the D-02 reset chain is broken"
            ),
        }
```

**Abort cleanup** (`tests/direct_m0.rs:192-194`, `:373-375`) — every fixture aborts every
spawned handle on every passing path (no hang):

```rust
        for handle in [feed_l1, feed_l2, serve_handle, redial_handle, echo_handle] {
            handle.abort();
        }
```

**Serve-alive assertion** (`tests/direct_m0.rs:454-457`) — MUX-03/D-02 fixtures assert the
loop survives the failure:

```rust
        assert!(
            !serve_handle.is_finished(),
            "bounded_wait_reset: the serve task exited on the D-02 miss path — the loop must survive the reset"
        );
```

**New-only scaffolding (no analog — RESEARCH Wave-0 gaps):** silent-death injector (remote
leaks its `TcpStream` via `std::mem::forget` to simulate NAT reap with no FIN/RST);
test-util-free clock = injectable `SessionConfig` durations so WR-06/silent-death run in
milliseconds, never 45 s real sleeps.

---

### `tests/pump_m0.rs` — untouched regression net (no-op)

**Analog:** `tests/pump_m0.rs` itself — exact. The plan MUST NOT modify this file; it locks
the pump semantics through the signature change (T1/T2/T3 stay green over TCP legs). The
generic change is invisible at the call site (`tests/pump_m0.rs:73` `tokio::spawn(pump(
client_leg, target_leg))` must compile unchanged — if the bound breaks this call, the
signature approach is wrong, per RESEARCH P3).

---

## Shared Patterns

### 1. Module doc headers with decision tags
**Source:** `src/pump.rs:1-5`, `src/local.rs:1-5`, `src/remote.rs:1-5`, `src/policy.rs:1-3`
**Apply to:** `src/session.rs`, `src/hello.rs`, and every edited header in local.rs/remote.rs/pump.rs
Every file opens with a `//!` purpose line naming the decision IDs it implements (D-01..D-09,
MUX-01..04, TRSP-…). New code keeps citing locked decision IDs — traceability in review.

### 2. `tokio::select!` + `ctrl_c` loop skeleton; per-flow work spawns out
**Source:** `src/local.rs:161-167`, `src/remote.rs:201-207`
**Apply to:** local.rs serve/run, remote.rs session loop, session.rs drive-task host
The run-level loop keeps `ctrl_c` as an arm (`tracing::info!("received signal, shutting
down")` + return `Ok(())`); a flow error NEVER exits a serving loop; spawned handles are
aborted on run() return (local.rs `feed.abort()`).

### 3. Typed error head + exit codes
**Source:** `src/config.rs:13-25`, `src/main.rs:10-17`
**Apply to:** every new `run()`-reaching path in session.rs/hello.rs/local.rs/remote.rs
`ConfigError::{Usage(exit 2), Runtime(exit 1)}` via thiserror; `is_usage()` drives the exit
code. Per-flow/per-session internals may use `anyhow` (remote.rs precedent) or `std::io::Result`
— anything surfacing from `run()` is `ConfigError::Runtime(format!("... {e}"))` with
English copy.

### 4. Logging conventions (D-06 two-INFO discipline extends to heartbeat/session events)
**Source:** `src/logging.rs:6-14`, `src/local.rs:122,127`, `src/remote.rs:180-190`
**Apply to:** all flow open/close lines, session establish/failure lines, heartbeat-death lines
`tracing::info!`, lowercase second word, English, stderr only (stdout reserved). M1 adds
session-level INFO lines (established, poisoned, heartbeat-dead) in the same flat style —
no per-connection spans yet (Phase 5 audit channel).

### 5. FIN ≠ RST: the D-04/D-01 reset chain is a property of the WHOLE path
**Source:** `src/pump.rs:34-36, 69-92`, `src/remote.rs:97-147`
**Apply to:** local.rs serve arms, remote.rs per-stream pipeline, session.rs adapter
`reset()` (linger-0) for TcpStream halves stays the only RST emitter; stream halves emit RST by
drop-without-`poll_close` (adapter owns the `Stream` — Pitfall 4); session death converts to
`Err(ConnectionReset)` in the adapter BEFORE the pump sees it (Pitfall 1/2, D-01). Every
failure branch must reset-both-halves or reset-one-before-bail like remote.rs — never a clean
close on an abnormal path.

### 6. Parse-before-allocate validation chain (D-09 discipline)
**Source:** `src/pump.rs:127-146` (chain excerpt under §hello.rs)
**Apply to:** hello.rs control + data hellos
Head-check first (version, cap), then allocate, then UTF-8, then `TargetAddr::parse_str`;
every rejection is `Ok(None)`-style (prompt reject, caller resets + logs, no allocation ever
happens before the cap check). Malformed control hello ⇒ session teardown (precise
diagnostic line), never resource allocation.

### 7. Bounded channels — try_reserve, never await-on-send
**Source:** `src/local.rs:63-88`
**Apply to:** session.rs stream registry, open-command channel, local.rs session registry
Capacity-1 (or explicit small cap) mpsc; `try_reserve` keeps ownership; full ⇒ reset/inform
the newcomer with one INFO line. Unbounded channels between glue tasks are banned (RESEARCH
anti-pattern; T4 memory bound = yamux credits + bounded channels).

### 8. Exact-pin dependency convention
**Source:** `Cargo.toml:17-35`
**Apply to:** the Cargo.toml promotion only
All versions `=x.y.z`; the three promoted crates keep their current pins (already in
Cargo.lock). D-08: spike-validated pins promoted as-is, no version churn, no `cargo update`.

### 9. Test suite conventions
**Source:** `tests/direct_m0.rs:1-8, 37-45, 192-194, 250-259`, `tests/pump_m0.rs:1-8, 21-23`
**Apply to:** tests/mux_m1.rs (and, if edited, tests/direct_m0.rs)
`mod <name> { use super::*; }` discovery wrapper; "Windows-safe by construction" header
claim; ephemeral 127.0.0.1 binds; deadline-guarded polls (never unbounded waits); abort
cleanup of every handle; in-process real sockets only (no binary spawn, no system-hosts
editing, no new dev-deps — tokio test-util intentionally absent).

---

## Planning Flags (compile-propagation risks the planner MUST resolve)

1. **`tests/direct_m0.rs` call sites are the exact seams M1 changes.** It calls
   `feeder(...)`/`serve(...)` (`tests/direct_m0.rs:137-152` and every fixture) and
   `redial_loop(...)` (`tests/direct_m0.rs:23`, `:162`, `:314`, `:474`, `:541`, `:650`,
   `:761`). If local.rs/remote.rs signatures change (session registry instead of raw
   `TcpStream` ready legs), direct_m0.rs MUST be updated in the same wave to recompile —
   OR the M1 plan must keep the feeder/serve/redial_loop public signatures compatible
   (registry internals change, entry points don't). RESEARCH calls direct_m0 a "fixture
   donor"; it does NOT say it stays green untouched the way pump_m0 must. Planner decides,
   and must state which fixtures keep their D-02 semantics (e.g. `bounded_wait_reset` still
   holds via D-02) vs which are superseded by mux_m1.
2. **`mux_m1.rs` name binding:** RESEARCH Test Map fixes `cargo test --test mux_m1 -- <name>`
   discovery names; the module wrapper must use `mod mux_m1` so those filters resolve.
3. **`pump_m0` may not change** (regression net); the generic `pump<A,B>` must keep
   `pump(client_leg, target_leg)` at `tests/pump_m0.rs:73` compiling as-is.

---

## No Analog Found

Bodies with zero codebase precedent — planner MUST point actions at the named RESEARCH.md
sections (locked `[VERIFIED]` API shapes), never invent a body.

| File / Component | Role | Data Flow | Reason (what is missing) | Use Instead |
|------|------|-----------|--------------------------|-------------|
| `src/session.rs` — yamux drive task (`Connection::new(compat(sock), cfg, Mode)`, `poll_next_inbound`/`poll_new_outbound` in one spawned task, command channel) | service | event-driven | No yamux/futures poll-loop code exists (yamux is dev-dep-only today) | RESEARCH P1 + code `03-RESEARCH.md:224-246` |
| `src/session.rs` — `SessionStream` triage adapter (poison flag + `is_closed()` → `Err(ConnectionReset)`; AsyncRead/AsyncWrite for tokio) | middleware | streaming | No tokio AsyncRead/AsyncWrite wrapper exists; EOF-vs-RST at the frame layer is new | RESEARCH P2 + code `03-RESEARCH.md:364-377` |
| `src/session.rs` — heartbeat drive-tick + inbound-freshness gate + counting socket wrapper | service | event-driven | No keepalive/liveness code exists; yamux has no public ping API (P4) | RESEARCH P4 + code `03-RESEARCH.md:379-386` |
| `src/pump.rs` — `Resettable` trait bound (`reset_half(&self)`) | utility | — | No trait-generic fn in src/ (only the resolver trait in remote.rs) | RESEARCH P3 `03-RESEARCH.md:254-258` |
| `src/hello.rs` — control-hello 2-byte head `[version][role]` | utility | transform | M0 has only the 3-byte-head + payload hello | RESEARCH P5/A3 `03-RESEARCH.md:340-346` (A3) |
| `Cargo.toml`/`src/session.rs` — explicit `yamux::Config` (4 knobs: 16 streams, 8 MiB window, read_after_close, split_send_size) | config | — | yamux not wired in main deps | RESEARCH code `03-RESEARCH.md:346-362` (spike values) |
| `tests/mux_m1.rs` — silent-death injector (`std::mem::forget` a `TcpStream`: no FIN/RST) | test | streaming | All M0 fixtures end flows with real closes/resets | RESEARCH Wave-0 gaps `03-RESEARCH.md:483` |

---

## Metadata

**Analog search scope:** `/Users/yue.weny/finalanswer/pullpipe/pullpipe` — `src/` (9 files),
`tests/` (5 files incl. cli_surface/profile/security_policy), `Cargo.toml`, `.claude/CLAUDE.md`
(no project skills — "Project Skills" section empty).
**Files scanned:** 13 in src/tests (all git-tracked; verified via `git ls-files`, 2026-12-01)
+ Cargo.toml + `.claude/CLAUDE.md`.
**Files analyzed:** 10 (4 new: session.rs, hello.rs [or pump.rs section], lib.rs registration,
mux_m1.rs; 4 edits: local.rs, remote.rs, pump.rs, Cargo.toml; 2 no-op/flag rows: direct_m0.rs
lockstep-risk, pump_m0.rs untouched) + 5 in-file components named.
**Pattern extraction date:** 2026-12-01
**Consumed upstream:** `03-CONTEXT.md` (D-01..D-09 locked, Encryption-style discretion list,
folded WR-06), `03-RESEARCH.md` (Standard Stack, Patterns P1–P5, Code Examples, Pitfalls 1–5,
Validation Architecture, Wave-0 gaps — primary reference for all no-analog bodies above),
`02-PATTERNS.md` (structure/style continuity).
**Per-file excerpt discipline:** small files read once in full; `tests/direct_m0.rs` (853 lines)
excerpted only at the named fixture-donor ranges (37–45, 53–94, 134–163, 192–194, 250–259,
373–375, 420–457) per the no-re-read rule.
**Notes for planner:** the 3 Planning Flags above are the M1-specific decisions RESEARCH left
open; the swap-under contract means most rows are exact self-analogs — treat any plan action
that "re-implements" pump/local/remote bodies as a violation.
