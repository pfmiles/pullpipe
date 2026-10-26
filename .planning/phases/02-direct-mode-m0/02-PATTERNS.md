# Phase 2: Direct Mode (M0) - Pattern Map

**Mapped:** 2026-10-23
**Files analyzed:** 9
**Analogs found:** 9 / 9

> **Tracked-source gate:** every analog path named in this document was verified git-tracked
> on 2026-10-23 with `git ls-files -- <path>` (non-empty output for: `Cargo.toml`, `src/cli.rs`,
> `src/config.rs`, `src/lib.rs`, `src/local.rs`, `src/logging.rs`, `src/main.rs`, `src/policy.rs`,
> `src/relay.rs`, `src/remote.rs`, `tests/cli_surface.rs`, `tests/profile.rs`, `tests/security_policy.rs`).
> No gitignored mirror paths are emitted.
>
> **Verbatim integrity:** every excerpt below is copied byte-for-byte from the named file at the
> named line range. Where Phase 1 has no analog for a code body (pump/splice, socket2 RST,
> resolver trait, timeout dial, mpsc ready pool, tokio test fixtures), the assignment names the
> RESEARCH.md Code Example to use instead — those examples are the locked reference and must not
> be re-invented.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/pump.rs` (new) | service (TCP-truth module) | streaming (bidirectional splice) | `src/policy.rs` (pure module + structural guard tests) + `src/relay.rs` (role skeleton seam) | role-match |
| `src/local.rs` (modify) | service (accept/serve loop) | event-driven + streaming | `src/local.rs` (self — accept arm seam already marked) | exact |
| `src/remote.rs` (modify) | service (redial/dial loop) | event-driven + streaming | `src/remote.rs` (self — dial arm seam already marked) | exact |
| `src/cli.rs` (modify) | config (CLI surface) | transform (parse) | `src/cli.rs` (self — `RemoteArgs` + arg attributes) | exact |
| `src/config.rs` (expected unchanged) | model/config store | transform (resolve) | `src/config.rs` (self — consumed unchanged) | exact (no-op) |
| `Cargo.toml` (modify) | config (manifest) | — | `Cargo.toml` (self — pins, feature lists, main/dev split) | exact |
| `tests/pump_m0.rs` (new) | test (in-process unit) | streaming | `tests/security_policy.rs` (discovery wrapper + Windows-safe style) + `src/policy.rs` `#[cfg(test)]` structural guard | role-match |
| `tests/direct_m0.rs` (new) | test (in-process dual-role integration) | event-driven + streaming | `tests/security_policy.rs` (bounded-wait harness shape) | role-match |
| `tests/cli_surface.rs` (extend) | test (spawn CLI) | request-response | `tests/cli_surface.rs` (self) | exact |

### In-file components (no separate modules — RESEARCH «Recommended Project Structure»)

| Component (lives in) | Role | Data Flow | Closest Analog | Match Quality |
|----------------------|------|-----------|----------------|---------------|
| hello frame codec (`src/pump.rs`, Patterns 2) | utility (wire format) | transform | `src/cli.rs` `TargetAddr::parse_str` validation chain + `src/config.rs` contextual `map_err` | role-match |
| resolver seam (`src/remote.rs`, Pattern 3) | utility (async seam) | request-response | `src/config.rs` `resolve()` Result shape; no Phase-1 trait precedent → RESEARCH Example 3 | role-match |
| ready-pool classifier (`src/local.rs`, Pattern 4) | utility (pure classify) | event-driven | `src/policy.rs` `check_listen` (pure fn, settings injected as args) | role-match |
| per-flow INFO logging (D-06, in `local.rs`/`remote.rs`) | utility (observability) | — | `src/logging.rs` init + `src/local.rs:23` banner style | exact |

---

## Pattern Assignments

### `src/pump.rs` (service, streaming) — new

**Analogs:** `src/policy.rs` (module shape + tests), `src/relay.rs` (seam-comment convention),
`src/lib.rs` (registration). No Phase-1 code pumps bytes — the splice body follows
RESEARCH.md Example 1/2 (`02-RESEARCH.md` lines 281–347), not any codebase file.

**Module doc convention** (`src/policy.rs:1-3`) — every module opens with a `//!` purpose line
and decision tags; pump.rs gets the equivalent "single home of TCP truth (TRSP-01/02/03/04,
D-04/D-08)" header:

```rust
//! SEC-01/SEC-02 pre-bind validation. Pure module: no sockets, no I/O, no address
//! construction — every listen address flows through `Config::validate()` (flag and
//! TOML paths alike) or `RelayArgs::validate()` before any binding code runs.
```

**Imports pattern** (`src/policy.rs:5-6`) — crate-relative, one `use` per module, no wildcards:

```rust
use crate::cli::RelayArgs;
use crate::config::{Config, ConfigError, SocketAddr};
```

**Core pure-function pattern** (`src/policy.rs:8-15`) — small pub helpers with early
`Result::Err` returns; mirror this shape for `configure_tcp(&TcpStream) -> io::Result<()>`,
`reset(&TcpStream)` (never `Result`-ignored silently — log on failure), `write_hello` /
`read_hello`:

```rust
fn check_listen(listen: SocketAddr, allow_non_loopback: bool) -> Result<(), ConfigError> {
    let p = listen.port();
    if p == 0 {
        return Err(ConfigError::Usage(format!(
            "listen {}: port 0 is not valid",
            listen
        )));
    }
```

**Report type convention** — plain derived value type like `Mapping`
(`src/config.rs:27-32`); `PumpReport { client_to_target, target_to_client, reason }` copies
this shape (no thiserror needed unless it becomes an error type):

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    pub listen: SocketAddr,
    pub target: TargetAddr,
}
```

**In-module test convention** (`src/policy.rs:61-72`) — small `#[cfg(test)]` helper builders
before test fns (RESEARCH's fixture helpers in pump.rs's test module follow this):

```rust
#[cfg(test)]
use crate::cli::TargetAddr;
#[cfg(test)]
use crate::config::{Mapping, MappingSet};

#[cfg(test)]
fn mapping(listen: &str) -> Mapping {
    Mapping {
        listen: listen.parse().unwrap(),
        target: TargetAddr::parse_str("db.internal:5432").unwrap(),
    }
}
```

**Structural guard test** (`src/policy.rs:124-136`) — the exact template for TRSP-04's
grep-checkable "`configure_tcp` is the only `set_nodelay` caller" assertion (token
concatenation keeps the guard from matching itself; TRSP-04 test precedent in
`02-RESEARCH.md:539`):

```rust
    // Structural guard: policy.rs stays pre-bind by construction — no listener
    // references and no socket-layer imports, ever. (Needles are concatenated so the
    // guard's own source does not smuggle the tokens into the file it scans.)
    let src =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/policy.rs")).unwrap();
    let listener_token = ["Tcp", "Listener"].concat();
    let net_token = ["std::", "net"].concat();
    assert!(
        !src.contains(&listener_token),
        "policy.rs must never name a listener"
    );
    assert!(!src.contains(&net_token), "policy.rs must stay socket-free");
```

**Seam-comment convention** (`src/relay.rs:26-32`) — when pump.rs calls into role loops, keep
the "Phase N adds X here" comment style; pump.rs itself is new so it needs no seam, but its
callers cite it in their seams:

```rust
    #[allow(clippy::never_loop)]
    // Phase 2 adds the accept/pump arm here; Ctrl-C is the only arm today
    loop {
        tokio::select! {
            // Phase 2 inserts the accept/pump arm here; keep the listener decoupled from
            // connection/tunnel lifetime (T6 groundwork)
            // Phase 2: apply set_nodelay to every accepted and dialed socket via one pump helper
```

**Registration** (`src/lib.rs:1-7`) — add `pub mod pump;` in alphabetical order:

```rust
pub mod cli;
pub mod config;
pub mod local;
pub mod logging;
pub mod policy;
pub mod relay;
pub mod remote;
```

**Bodies with no codebase precedent** (use RESEARCH verbatim, do not invent):
`copy_bidirectional` pump + `PumpReport`/`CloseReason` (`02-RESEARCH.md:280-313`, Example 1);
`socket2::SockRef::set_linger(Some(Duration::ZERO))` reset helper (`02-RESEARCH.md:293-298`);
hello frame constants and `write_hello`/`read_hello` (`02-RESEARCH.md:316-348`, Example 2).

---

### `src/local.rs` (service, event-driven + streaming) — modify

**Analog:** `src/local.rs` itself. The accept arm to insert is already marked by the locked
seam comments; the skeleton must not be restructured.

**Core pattern to extend** (`src/local.rs:9-27`) — keep the D-03 single-mapping head, the
bind error mapping, and the banner exactly; only the loop body grows:

```rust
/// Bind mapping #0 (D-03: single-mapping execution) and hold until Ctrl-C.
pub async fn run(config: Config) -> Result<(), ConfigError> {
    let mapping = config
        .mappings
        .first()
        .ok_or_else(|| ConfigError::Usage("no mappings to execute".into()))?;
    if config.mappings.len() > 1 {
        tracing::info!(
            "configured with {} mappings; executing mapping 1",
            config.mappings.len()
        );
    }
    let _listener = TcpListener::bind(mapping.listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {}: {e}", mapping.listen)))?;
    tracing::info!("listening on {} -> {}", mapping.listen, mapping.target);
```

**Loop + seam** (`src/local.rs:24-36`) — Phase 2 replaces the `#[allow(clippy::never_loop)]`
with a real multi-arm loop: `accept` arm (classify → park ready / take bounded-wait via
`tokio::time::timeout(READY_WAIT, rx.recv())`), keep `ctrl_c` arm as the third arm. Per-flow
errors stay inside spawned tasks (pump spawn per accept) — a flow error must never exit this loop:

```rust
    #[allow(clippy::never_loop)]
    // Phase 2 adds the accept/pump arm here; Ctrl-C is the only arm today
    loop {
        tokio::select! {
            // Phase 2 inserts the accept/pump arm here; keep the listener decoupled from
            // connection/tunnel lifetime (T6 groundwork)
            // Phase 2: apply set_nodelay to every accepted and dialed socket via one pump helper
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("received signal, shutting down");
                break;
            }
        }
    }
    Ok(())
```

**Error handling: bind failure shape** (`src/local.rs:20-22`, reused verbatim for any new
listener binds, e.g. fixture L2 in tests):

```rust
    let _listener = TcpListener::bind(mapping.listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {}: {e}", mapping.listen)))?;
```

**Ready-pool classifier analog** — pure classify fn with injected settings, shape from
`src/policy.rs:8-15` (see pump.rs assignment above); the `AcceptKind { Ready, Client }` enum
mirrors the plain enum shape of `ConfigError` (`src/config.rs:13-19`). Bounded-wait + feeder +
`mpsc::channel(1)` bodies have no Phase-1 precedent → RESEARCH Example 4
(`02-RESEARCH.md:368-407`), constants `READY_WAIT` from `02-RESEARCH.md:373`.

**D-06 open/close lines** — banner style copied from `src/local.rs:23`:

```rust
    tracing::info!("listening on {} -> {}", mapping.listen, mapping.target);
```

---

### `src/remote.rs` (service, event-driven + streaming) — modify

**Analog:** `src/remote.rs` itself. Same locked seam situation as local.rs; D-03 adds the
`--dial-timeout` flag and this module applies it (declared in cli.rs, applied only here —
structure of T5: dial code exists in no other module).

**Core pattern to extend** (`src/remote.rs:8-26`) — the whole current body; the redial loop
replaces the select-only loop while keeping the `ctrl_c` arm and the info-banner shape:

```rust
/// Log the connect target and hold until Ctrl-C (no listener this phase).
pub async fn run(args: RemoteArgs) -> Result<(), ConfigError> {
    tracing::info!(
        "remote role started (connect target {}); waiting for Ctrl-C",
        args.connect
    );
    #[allow(clippy::never_loop)]
    // Phase 2 adds the dial/pump arm here; Ctrl-C is the only arm today
    loop {
        tokio::select! {
            // Phase 2 inserts the dial/pump arm here; keep the tunnel lifetime decoupled
            // from the local listener (T6 groundwork)
            // Phase 2: apply set_nodelay to every accepted and dialed socket via one pump helper
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("received signal, shutting down");
                break;
            }
        }
    }
    Ok(())
}
```

**Resolver seam signature analog** — the `Result<Resolved, ConfigError>` shape from
`src/config.rs:61-67` is the in-repo precedent for "resolution returns typed Result"; the
async trait itself (RPITIT + generic-parameter monomorphization, zero dyn/BoxFuture) comes
verbatim from RESEARCH Example 3 (`02-RESEARCH.md:350-366`):

```rust
    /// D-01 resolution, locked precedence: any `--listen`/`--target` present ⇒ flags only
    /// (the TOML file is not read at all); otherwise resolve the config path in the
    /// PULLPIPE_CONFIG → XDG → ~/.config order (Windows: %APPDATA%).
    pub fn resolve(args: &LocalArgs) -> Result<Config, ConfigError> {
        let flags_present = !args.listen.is_empty() || !args.target.is_empty();
        if flags_present {
```

**Target string handling** — reuse the T5-ready `TargetAddr` as-is
(`src/cli.rs:8-14`, `16-24` excerpt below under cli.rs); `host` stays a `String` so
`db.internal.ex`-style targets cross the hello verbatim and resolve only here.

**Error handling: dial failure logging** — one actionable line per attempt, English copy,
target string + reason (D-04/D-05); style precedent `src/remote.rs:9-12` banner and the
`ConfigError::Runtime(format!(...))` wrapper (`src/local.rs:20-22`). Exit-code mapping stays
in main.rs unchanged (below, Shared Patterns).

**Bodies with no codebase precedent:** fixed-interval redial loop + `tokio::time::timeout`
dial wrap + `REDIAL_INTERVAL` → RESEARCH Example 5 (`02-RESEARCH.md:409-437`).

---

### `src/cli.rs` (config/CLI surface, transform) — modify

**Analog:** `src/cli.rs` itself. D-03 adds `--dial-timeout <secs>` to `RemoteArgs` only
(default 10 s, 0 = OS default); symmetric flag on local is NOT added (CONTEXT D-03 + RESEARCH
Open Question 2, default no).

**Field attr pattern to copy** — combine the typed `value_parser` style of the connect field
with the multi-line attr of the `config` field:

`RemoteArgs` today (`src/cli.rs:102-108`) — insertion point:

```rust
/// Runs next to the service to expose (provisional surface; dialing lands with the Phase 2 pump).
#[derive(clap::Args)]
pub struct RemoteArgs {
    #[arg(long, value_name = "HOST:PORT", value_parser = TargetAddr::parse_str,
          help = "Address of the local/relay end to connect to; syntax-validated this phase")]
    pub connect: TargetAddr,
}
```

Multi-line `#[arg]` shape (`src/cli.rs:93-99`) — model for the new field
(`long`, `value_name = "SECS"`, `default_value_t = 10`, `help` naming the 0 = OS-default
behavior; clap 4.6.7 per `02-RESEARCH.md:90`):

```rust
    #[arg(
        long,
        env = "PULLPIPE_CONFIG",
        value_name = "PATH",
        help = "TOML config file (default ~/.config/pullpipe/config.toml)"
    )]
    pub config: Option<PathBuf>, // D-04 (requires clap `env` feature)
```

**after_help update** (`src/cli.rs:69-72`) — D-11 help examples must reflect the new flag;
the locked example consts in `tests/cli_surface.rs:16-18` move in lockstep:

```rust
    /// Runs next to the service to expose; dials the target and forwards bytes.
    #[command(
        after_help = "EXAMPLES:\n  pullpipe remote --connect 192.168.1.20:9000\n\nSECURITY DEFAULTS:\n  - Binds default to loopback-only; use --allow-non-loopback to expose to other hosts.\n  - Ports below 1024 are rejected at startup."
    )]
    Remote(RemoteArgs),
```

**Validation chain reused by the hello frame** (`src/cli.rs:16-28`) — hello payload
validation on the remote side calls `TargetAddr::parse_str`; port-0 and format rejection
come from here, free of charge:

```rust
impl TargetAddr {
    pub fn parse_str(s: &str) -> Result<Self, String> {
        // try SocketAddr first (handles [v6]:port), else split at LAST ':' → host, port
        if let Ok(sa) = s.parse::<SocketAddr>() {
            let t = Self {
                host: sa.ip().to_string(),
                port: sa.port(),
            };
            if t.port == 0 {
                return Err("port must be 1..=65535".into());
            }
            return Ok(t);
        }
        let (h, p) = s
            .rsplit_once(':')
            .ok_or_else(|| format!("expected HOST:PORT, got {s:?}"))?;
```

---

### `src/config.rs` (model/config store) — expected unchanged

**Analog:** `src/config.rs` itself. RESEARCH «Recommended Project Structure»
(`02-RESEARCH.md:169`) says 不动; CONTEXT Reusable Assets (`02-CONTEXT.md:56`) says Phase 2
consumes it unchanged. Planner: do NOT plan modifications here. The two surfaces local.rs /
remote.rs consume, already imported today:

```rust
/// Typed error head: `Usage` (exit 2) vs `Runtime` (exit 1).
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    Usage(String),
    #[error("{0}")]
    Runtime(String),
}

impl ConfigError {
    pub fn is_usage(&self) -> bool {
        matches!(self, ConfigError::Usage(_))
    }
}
```

(`src/config.rs:13-25`) — and `Mapping`/`MappingSet`/`Config::resolve` (`src/config.rs:27-89`,
excerpts in the assignments above). If the executor finds NO change is needed, that is the
correct outcome; this row exists to make the consumed surface explicit for the planner.

---

### `Cargo.toml` (manifest) — modify

**Analog:** `Cargo.toml` itself. Two locked edits, nothing else (Pitfall 3/5: do not touch
tokio's version, do not run `cargo update` in this phase):

**Main-dependency pins block** (`Cargo.toml:17-25`) — add `socket2 = "=0.6.5"` to
`[dependencies]` (D-08: main dep, NOT dev — the reset path ships in the binary), and append
`"time", "sync"` to the tokio feature list on line 22 (RESEARCH Pitfall 3: both compile-without
today, both mandatory for D-02/D-03/D-05):

```toml
[dependencies]
anyhow = "=1.0.104"
clap = { version = "=4.6.7", features = ["derive", "env"] }
serde = { version = "=1.0.229", features = ["derive"] }
thiserror = "=2.0.21"
tokio = { version = "=1.54.0", features = ["rt-multi-thread", "net", "macros", "signal", "io-util"] }
toml = "=1.1.8"
tracing = "=0.1.44"
tracing-subscriber = { version = "=0.3.23", features = ["env-filter"] }
```

**dev/main split convention** (`Cargo.toml:27-34`) — socket2 must NOT land here (comment at
lines 27 is the guard rail):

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

**Regression guard that protects this file** — `tests/profile.rs:16-21` parses Cargo.toml
structurally; the Phase 2 edit must keep that test green (it asserts the release-profile
table only, so adding a dependency line plus tokio features is safe):

```rust
        let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
            .expect("Cargo.toml must be readable from CARGO_MANIFEST_DIR");
        // toml 1.x API note: FromStr::parse parses a single TOML *value*; the
        // document-level entry point is toml::from_str, which is what's used here.
        let manifest: toml::Value =
            toml::from_str(&raw).expect("Cargo.toml must parse as TOML (toml 1.1.8)");
```

---

### `tests/pump_m0.rs` (test, streaming) — new

**Analog:** `tests/security_policy.rs` (file conventions) + `src/policy.rs` `#[cfg(test)]`
(structural-assert style). No Phase-1 test uses `#[tokio::test]` or in-process sockets — the
fixture bodies come from RESEARCH Examples 1/2/6; the *container conventions* below are the
codebase part.

**File header + discovery wrapper** (`tests/security_policy.rs:1-19`) — the `mod <name> { use
super::*; }` wrapper keeps VALIDATION.md verify filters resolving; copy this shape as
`mod pump_m0`:

```rust
//! SEC-01/SEC-02 startup contracts against the real binary: refusal, warning-then-bind,
//! and privileged-port rejection, identically on the CLI flag and PULLPIPE_CONFIG TOML
//! surfaces (D-01/D-04 parity). Match strings are the locked copy in 01-PATTERNS.md
//! §src/policy.rs. Windows-safe by construction (Pitfall 6): string predicates and
//! std-only process control, temp paths via std::env::temp_dir, no shell assumptions.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command as StdCommand, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use predicates::prelude::*;

// The `security_policy` module wrapper keeps the discovery path
// `security_policy::<test>` so the VALIDATION.md verify filters
// (`cargo test security_policy::refuses_non_loopback`, ...) resolve to real tests.
mod security_policy {
    use super::*;
```

**Structural assertion style** (`src/policy.rs:124-136`, excerpt under pump.rs above) —
nodelay-helper test reuses the source-scan trick; the Cargo.toml parse style
(`tests/profile.rs:16-21`) is the second structural pattern. T2 fixture, hello round-trip,
and half-close tests follow RESEARCH Example 6 (`02-RESEARCH.md:439-451`) and Example 2
(`316-348`) with the name/alias `abrupt_close` and the EOF-vs-`ErrorKind::ConnectionReset`
assertion shape — no `cfg` branches (D-07).

---

### `tests/direct_m0.rs` (test, event-driven + streaming) — new

**Analog:** `tests/security_policy.rs` bounded-wait harness + `tests/cli_surface.rs` const
conventions. The dual-role in-process `#[tokio::test]` harness body itself has no Phase-1
analog — planner uses RESEARCH Examples 3/4/5 (`02-RESEARCH.md:350-437`) with the L2
fixture-listener classifier injection (RESEARCH Pitfall 2/4).

**Bounded-wait harness shape** (`tests/security_policy.rs:117-148`) — the D-02/D-04
"bounded wait then assert state" assertion loop is directly reusable for
`bounded_wait_reset` and the redial tests (wait-for-ready within a deadline, then assert
behavior):

```rust
        // Bounded wait for the warning naming the bound address; fail on timeout or
        // early exit.
        let needle = format!("binding to non-loopback address 0.0.0.0:{port}");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut saw_warning = false;
        while Instant::now() < deadline {
            if let Some(status) = child.try_wait().unwrap() {
                panic!("pullpipe exited early ({status:?}) before printing the bind warning");
            }
            match rx.try_recv() {
                Ok(line) if line.to_lowercase().contains("warn") && line.contains(&needle) => {
                    saw_warning = true;
                    break;
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(20)),
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
        assert!(
            saw_warning,
            "no line carrying `{needle}` on stderr within 10s"
        );

        // The process must still be alive after warning (bind succeeded), then kill it.
        let alive = child.try_wait().unwrap().is_none();
        child.kill().unwrap();
        let _ = child.wait();
        assert!(
            alive,
            "pullpipe must stay alive after binding the warned non-loopback address"
        );
```

**Socket lifecycle helper precedent** (`tests/security_policy.rs:80-85`) — reserve-a-port
probe pattern for fixture listeners (also serves the L2 fixture listener in direct_m0):

```rust
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
```

**Locked-copy const convention** (`tests/cli_surface.rs:16-23`) — the `.invalid` target-name
const and any locked wording copied from cli.rs live as file-level consts, byte-identical to
the shipped surface:

```rust
    const LOCAL_EXAMPLE: &str = "pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432";
    const REMOTE_EXAMPLE: &str = "pullpipe remote --connect 192.168.1.20:9000";
    const RELAY_EXAMPLE: &str = "pullpipe relay --listen 0.0.0.0:9000 --allow-non-loopback";
```

---

### `tests/cli_surface.rs` (test, spawn CLI) — extend

**Analog:** `tests/cli_surface.rs` itself. Exact match — extend in place, keeping the
discovery-path wrapper and Windows-safe conventions intact.

**Helper + parse-test shape to reuse** (`tests/cli_surface.rs:25-27`, `109-115`) — the D-03
cases are new `usage_errors`-style assertions plus help coverage:

```rust
    fn pullpipe() -> Command {
        Command::new(assert_cmd::cargo::cargo_bin!("pullpipe"))
    }
```

```rust
        // (f) remote with no --connect → exit 2, stderr names --connect
        pullpipe()
            .arg("remote")
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--connect"));
```

**Help assertion chain to extend** (`tests/cli_surface.rs:33-43`, first block of
`help_per_role`) — add `predicate::str::contains("--dial-timeout")` to the remote arm, and
update `REMOTE_EXAMPLE` (`tests/cli_surface.rs:17`) to whichever after_help text
cli.rs ships (the two must stay byte-identical — D-11):

```rust
        // Top-level --help: all three role names, one usage example per role (D-11),
        // and the SEC-01/SEC-02 behavior statements.
        pullpipe().arg("--help").assert().success().stdout(
            predicate::str::contains("local")
                .and(predicate::str::contains("remote"))
                .and(predicate::str::contains("relay"))
                .and(predicate::str::contains(LOCAL_EXAMPLE))
                .and(predicate::str::contains(REMOTE_EXAMPLE))
                .and(predicate::str::contains(RELAY_EXAMPLE))
                .and(predicate::str::contains(SEC_DEFAULTS))
                .and(predicate::str::contains(OPTOUT_WORDING))
                .and(predicate::str::contains(PRIVILEGED_CUTOFF)),
        );
```

New cases per RESEARCH Test Map (`02-RESEARCH.md:542`): `--dial-timeout 0` accepted (0 =
no wrap), `--dial-timeout` non-integer → exit 2, default-10 help text present in
`pullpipe remote --help`.

---

## Shared Patterns

### 1. Module doc headers with decision tags
**Source:** `src/local.rs:1-2`, `src/policy.rs:1-3`, `src/relay.rs:1-3`
**Apply to:** all new/modified src files (pump.rs, local.rs, remote.rs, cli.rs)
Every file opens with a `//!` purpose line naming the decision tags it implements
(D-01/D-02/TRSP/…). New code keeps citing the locked decision IDs — that is how
CONTEXT/RESEARCH decisions are traceable in review.

```rust
//! Local role skeleton: config was resolved and validated before we run; bind mapping #0
//! and hold until SIGINT.
```

### 2. Phase seam comments (the M0 insertion contract)
**Source:** `src/local.rs:24-30`, `src/remote.rs:13-24`, `src/relay.rs:26-32`
**Apply to:** local.rs/remote.rs modifications (and relay.rs stays untouched this phase)
The Phase-1 skeletons literally document where Phase 2 code lands and the coupling rule:
listener decoupled from connection/tunnel lifetime; one pump helper owns NODELAY. After
Phase 2, these comments are replaced by the real arms — do not silently delete the
"decoupled lifetime" instruction it encodes.

### 3. `tokio::select!` + `ctrl_c` loop skeleton
**Source:** `src/local.rs:24-36`, `src/remote.rs:13-25`, `src/relay.rs:26-38`
**Apply to:** local.rs serve loop, remote.rs redial loop
Single loop per role; `ctrl_c` stays an arm (select! over accept/dial + timer/recv +
ctrl_c — all cancel-safe arms per RESEARCH Pattern 4/5); `tracing::info!("received signal,
shutting down")` then `break`; per-flow work spawns out of the loop; `Ok(())` ends run().

```rust
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("received signal, shutting down");
                break;
            }
```

### 4. Typed error head + exit codes
**Source:** `src/config.rs:13-25`, `src/main.rs:10-17`
**Apply to:** every new Result-returning path in pump.rs/local.rs/remote.rs
`ConfigError::{Usage, Runtime}` via thiserror; `is_usage()` drives exit 2 vs 1 in main.rs.
New pump helpers that report per-flow outcomes may use `std::io::Result` /
`PumpReport` instead of ConfigError (RESEARCH Examples) — but anything reaching run()
still surfaces as `ConfigError::Runtime(format!("... {e}"))` with English copy.

```rust
    let code = match run(cli).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e:#}");
            if e.is_usage() { 2 } else { 1 }
        }
    };
    std::process::exit(code);
```

### 5. Logging conventions (D-06 rides on this)
**Source:** `src/logging.rs:6-14`, `src/local.rs:23`, `src/remote.rs:9-12`
**Apply to:** the two D-06 INFO lines per flow (open/close) and every error/redial line
`tracing::info!(...)` lowercase second word, English, stderr-only (stdout reserved). No
per-connection spans yet — keep the same flat info lines until Phase 5's audit channel.

```rust
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr) // stdout stays clean for future pairing/QR output
        .with_ansi(std::io::stderr().is_terminal()) // verified: ANSI is OFF by default in 0.3.23
        .init();
```

### 6. Test suite conventions
**Source:** `tests/cli_surface.rs:6-13`, `tests/security_policy.rs:1-19`, `tests/profile.rs:6-8`
**Apply to:** tests/pump_m0.rs, tests/direct_m0.rs, tests/cli_surface.rs extension
`mod <name> { use super::*; }` discovery wrapper (VALIDATION.md filters depend on it);
"Windows-safe by construction (Pitfall 6)" doc claim; no shell assumptions; spawn suites stay
CI-authoritative (never weakened — CONTEXT Existing Patterns).

### 7. Exact-pin dependency convention
**Source:** `Cargo.toml:17-34`
**Apply to:** Cargo.toml edit only
All versions are `=x.y.z` pins; runtime-only deps in `[dependencies]`, spike/test helpers in
`[dev-dependencies]` under the D-08 comment. socket2 0.6.5 joins `[dependencies]`; tokio
stays `=1.54.0` (Pitfall 5 — no upgrade this phase).

---

## No Analog Found

Phase 1 is a talking skeleton: no byte has ever been pumped, so these *pattern pieces*
(inside the files above) have no in-codebase precedent. Planner MUST point plan actions at
the named RESEARCH.md Code Examples (official-docs-verified, `02-RESEARCH.md:278-451`) or at
the closest-role analog listed — never invent a body.

| File / Component | Role | Data Flow | Reason (what is missing) |
|------|------|-----------|--------------------------|
| `src/pump.rs` — pump body (`copy_bidirectional` + error-classified reset + `PumpReport`/`CloseReason`) | service | streaming | No existing splice code anywhere in Phase 1 → RESEARCH Example 1 (`02-RESEARCH.md:280-313`) |
| `src/pump.rs` — `reset()` via `socket2::SockRef::set_linger(Some(Duration::ZERO))` | utility | — | socket2 not yet a dependency; std exposes no SO_LINGER → RESEARCH Example 1/6 (`293-298`, `439-451`) |
| `src/pump.rs` — hello frame `write_hello`/`read_hello` (3-byte header, ≤512, validate-before-allocate) | utility | transform | No wire format exists; validation chain itself copied from `src/cli.rs:17-41` → RESEARCH Example 2 (`316-348`) |
| `src/remote.rs` — `TargetResolver` async trait + `tokio::net::lookup_host` production impl (RPITIT, generic param, no dyn) | utility | request-response | Zero trait-based seams in Phase 1; Result shape precedent `src/config.rs:61-89` → RESEARCH Example 3 (`350-366`) |
| `src/remote.rs` — `tokio::time::timeout(dt, TcpStream::connect(...))` dial wrap + fixed-interval redial loop | service | event-driven | No `time` feature today; no dial code exists → RESEARCH Example 5 (`409-437`) |
| `src/local.rs` — ready pool `mpsc::channel(1)` + bounded-wait take + feeder/classifier loop | service | event-driven | No `sync` feature today; classifier *shape* analog `src/policy.rs:8-39` → RESEARCH Example 4 (`368-407`) |
| `tests/pump_m0.rs` — `#[tokio::test]` in-process socket fixtures (T1 half-close, T2 FIN-vs-RST, hello) | test | streaming | All Phase-1 tests are spawn/structural; no tokio test precedent → RESEARCH Example 6 (`439-451`) |
| `tests/direct_m0.rs` — dual-role single-process harness with injected resolver/classifier + L2 fixture listener | test | event-driven + streaming | No integration fixture precedent; bounded-wait *harness* shape `tests/security_policy.rs:117-148`, bodies → RESEARCH Examples 3/4/5 |

---

## Metadata

**Analog search scope:** `/Users/yue.weny/finalanswer/pullpipe/pullpipe` — `src/` (9 files),
`tests/` (3 files), `Cargo.toml`; project instructions `./.claude/CLAUDE.md` (no project
skills directory exists — CLAUDE.md "Project Skills" section is empty).
**Files scanned:** 13 (all git-tracked; verified via `git ls-files`, 2026-10-23).
**Files analyzed:** 9 (6 modified/extended with exact self-analogs, 3 new with role-match
analogs) + 4 in-file components named.
**Pattern extraction date:** 2026-10-23
**Consumed upstream:** `02-CONTEXT.md` (D-01..D-09 locked), `02-RESEARCH.md` (Structure,
Patterns 1–5, Code Examples 1–6 — primary reference for all no-analog bodies above).
**Per-file analog count:** 3–5 strong analogs per file (early-stopping rule satisfied).