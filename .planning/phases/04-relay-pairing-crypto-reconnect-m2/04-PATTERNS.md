# Phase 4: Relay + Pairing + Crypto + Reconnect (M2) - Pattern Map

**Mapped:** 2026-12-02
**Files analyzed:** 13 (new/modified)
**Analogs found:** 13 / 13

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/pairing.rs` (NEW) | utility (codec) | fixed-frame request/response | `src/hello.rs` | exact |
| `src/crypto.rs` (NEW) | service | streaming (byte pipe) | `src/pump.rs` + snow dev-dep usage | role-match |
| `src/keys.rs` (NEW) | utility | file I/O | `src/config.rs` (XDG resolution) | exact |
| `src/relay.rs` (MOD) | service | event-driven (accept loop) | `src/local.rs` feeder + `src/pump.rs::pump` | role-match |
| `src/session.rs` (MOD) | service | streaming | itself (`accept_ready`/`establish` seam widening; codec generics in `src/hello.rs`) | exact |
| `src/local.rs` (MOD) | service | event-driven | `src/remote.rs::redial_loop` (maintainer loop shape) | role-match |
| `src/remote.rs` (MOD) | service | request-response + streaming | itself (`establish_and_serve` upgrade point) | exact |
| `src/cli.rs` (MOD) | config | request-response | itself (additive flags; `Role` subcommand enum) | exact |
| `src/main.rs` (MOD) | route | request-response | itself (`run` match) | exact |
| `src/pump.rs` (MOD—no changes expected) | utility | streaming | itself | exact |
| `tests/relay_m2.rs` (NEW) | test | event-driven | `tests/mux_m1.rs` | exact |
| `tests/noise_m2.rs` (NEW) | test | streaming | `tests/mux_m1.rs` + `tests/direct_m0.rs` | exact |
| `tests/direct_m0.rs`, `tests/mux_m1.rs`, `tests/cli_surface.rs`, `.github/workflows/ci.yml` (MOD) | test / config | — | each itself | exact |

## Pattern Assignments

### `src/pairing.rs` (utility codec, fixed frame)
**Analog:** `src/hello.rs`
**Imports pattern** (hello.rs:9-14): `use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};` + the crate's own constants module.
**Core codec chain** (hello.rs:81-101, `read_data_hello`) — copy the parse-before-allocate chain verbatim for the 22-byte pairing hello:
```rust
let mut head = [0u8; 3];
s.read_exact(&mut head).await?;
if head[0] != HELLO_VERSION { return Ok(None); }   // version/magic FIRST
let len = u16::from_be_bytes([head[1], head[2]]) as usize;
if len == 0 || len > MAX_TARGET_LEN { return Ok(None); } // cap BEFORE allocation
let mut payload = vec![0u8; len]; // cap already enforced
```
Strict role decode (hello.rs:37-43): `match byte { ROLE_LOCAL => …, ROLE_REMOTE => …, _ => None }` — never a wildcard byte → role.
**Error handling:** every rejection returns `Ok(None)`; the caller resets + logs ONE diagnostic line — never allocate from unvalidated bytes.

### `src/crypto.rs` (service, streaming)
**Analog:** `src/pump.rs` async glue + Phase-1 spike (snow dev-dep, `generate_keypair`, `into_transport_mode`).
**Core pattern:** wrap `snow::TransportState` (`read_message`/`write_message`, ≤65535 per message) in a tokio `AsyncRead`/`AsyncWrite` + `Unpin + Send` struct holding the transport state and a small pending-read buffer; `poll_write` handshake completion is NOT needed here — the handshake loop (`write_message`/`read_message` alternating per pattern) finishes BEFORE the wrapper is constructed (initiator: msg1 first; responder: read first).
**Connection config ownership** (pump.rs:26-28): `configure_tcp` stays the ONLY nodelay home — crypto.rs never touches sockets.
**Key hygiene:** PSK in `zeroize::Zeroizing<[u8; 32]>`; statics generated via `snow::Builder::generate_keypair()` (OsRng inside).

### `src/keys.rs` (utility, file I/O)
**Analog:** `src/config.rs:166-188` (`default_config_path`) — XDG_CONFIG_HOME → HOME/.config; Windows %APPDATA% — plus `OpenOptions::create_new(true)` + `std::fs::Permissions::from_mode(0o600)` discipline (unix); fail loudly when an existing keyfile is not owner-only readable.
**Core pattern to copy:**
```rust
let dir = std::env::var_os("XDG_CONFIG_HOME")
    .map(PathBuf::from)
    .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    .ok_or_else(|| ConfigError::Runtime("neither XDG_CONFIG_HOME nor HOME is set ...".into()))?;
// ... Windows branch returns PathBuf::from(appdata).join("pullpipe")…
```

### `src/relay.rs` (service, event-driven)
**Analog:** `src/local.rs:55-100` (`feeder` accept loop) for the accept arm; `src/pump.rs:76-112` (`pump`) for the splice.
**Accept-loop pattern (feeder):** `let Ok((sock, peer)) = listener.accept().await else { warn + yield 50 ms; continue; };` then classify/register with `try_reserve`-style bounded state; reset + ONE INFO line on overflow.
**Splice on match:** both sockets `configure_tcp` (pump.rs:26 single home), then `pump(a, b)` — its error arm calls `reset_half()` on both (pump.rs:87-89); the relay adds NO per-splice logging beyond one D-06-style INFO pair.
**Parse-before-allocate:** read EXACTLY `PAIRING_HELLO_LEN` (22) bytes via `read_exact` before any registration; unknown magic/role/fmt → reject path (identical frame + identical fixed delay for EVERY failure arm).
**Dumbness guard pattern** (policy.rs:126-136, structural self-scan):
```rust
let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/relay.rs")).unwrap();
let token_x = ["snow"].concat(); // needles concatenated so the guard's own source cannot smuggle them
assert!(!src.contains(&token_x), "relay.rs must never import crypto");
```
Extend the same guard over the relay module boundary (relay.rs only — the single-module subtree) AND add the CI grep gate in `.github/workflows/ci.yml` (line 18 runs `cargo test --all-targets`; the gate step follows it).

### `src/session.rs` (seam widening)
**Analog:** itself. `accept_ready` (session.rs:662-755) and `establish` (session.rs:761-864) change ONLY:
- signature: `sock: TcpStream` → `conn: S` where `S: AsyncRead + AsyncWrite + Unpin + Send + 'static` (tokio traits, the compat shim internal to the drive task already accepts futures traits);
- `configure_tcp(&sock)?` (session.rs:667) moves to the CALLER (raw-socket owner);
- `let peer = sock.peer_addr().ok();` (session.rs:668, 766) → "peer" is captured by the caller pre-wrap and passed as `Option<SocketAddr>`; `peer_label` (session.rs:869-872) unchanged so the INFO line `"session with {peer} established (control hello verified)"` keeps its exact text (fixture grep contract).
`drive_task` (session.rs:522-534) `CountingIo` position: the counting wrapper keeps wrapping whatever futures-stream arrives — the Noise-wrapped token enters in place of `plain: Compat<TcpStream>`; D-01/D-03/D-05 semantics byte-identical.

### `src/local.rs` + `src/remote.rs` (maintainer/redial pairing)
**Analog:** `src/remote.rs:60-74` (`redial_loop`) — the relay maintainer on the LOCAL side is the same shape: `loop { if let Err(e) = attempt().await { info!(...) } tokio::time::sleep(REDIAL_INTERVAL).await; }`, publishing the ready session through the capacity-1 channel `src/local.rs:109-147` (`session_acceptor`'s pooled send + `wait_death`). Remote's `establish_and_serve` (remote.rs:81-99) gains: dial relay (unchanged `TcpStream::connect` under WR-02 bound) → `configure_tcp` → Noise upgrade (XXpsk0 with code-PSK or KK with persisted statics) → `session::establish` over the wrapped stream.

### `tests/relay_m2.rs`, `tests/noise_m2.rs` (fixtures)
**Analog:** `tests/mux_m1.rs:45-60` (`bind()` ephemeral-127.0.0.1 helper), `FixedResolver` injected seam, `spawn_echo` one-shot worker; `tests/direct_m0.rs` production-role harness. Windows-safe: ephemeral binds, deadline-guarded waits, abort-based cleanup, no shell assumptions. New helpers: `spawn_relay(listener, cfg)` fixture driving production `relay::run` internals; `temp_keyfile()` provisioning under a temp dir (`--key-file`); injectable timing/`SessionConfig` membranes everywhere (millisecond-scale).

### `src/cli.rs` + `src/main.rs` + `tests/cli_surface.rs`
**Analog:** themselves. `pair-code` = a 4th `Role` subcommand; `--pair-code` follows the existing `env = "…"` pattern (cli.rs:103-109 set the precedent for `env = "PULLPIPE_CONFIG"`); `--key-file Option<PathBuf>` follows the `--config` shape; `--no-encrypt` is a bool flag with a `tracing::warn!` at bind time (precedent: policy.rs:31-37 non-loopback warning). cli_surface arg-locks: exit-2 + stderr-contains-flag assertions (cli_surface.rs:88-127 shape).

## Shared Patterns

### Parse-before-allocate — apply to: `pairing.rs`, `relay.rs` read arm
**Source:** `src/hello.rs:81-101` — version/magic checked first, every length claim capped before any allocation, every rejection `Ok(None)` → caller resets + one diagnostic.

### Socket-op ownership — apply to: `crypto.rs`, `session.rs`, `relay.rs`, maintainers
**Source:** `src/pump.rs:26-28` — `configure_tcp` is the ONLY nodelay call site (machine-checked by `tests/pump_m0.rs::nodelay_helper`); whoever owns the raw `TcpStream` configures it BEFORE wrapping.

### Injectable timing/config membrane — apply to: relay TTL/throttle constants, handshake bounds
**Source:** `src/session.rs:48-82` (`SessionConfig` + `production()`), `src/local.rs:27` (`READY_WAIT`), `src/remote.rs:45` (`REDIAL_INTERVAL`) — every clock is a struct field or const, so fixtures run in milliseconds and the production values stay one-line locked.

### Single-owner drive task + bounded channels — apply to: relay splice tasks, maintainer
**Source:** `src/session.rs:521-655` (`drive_task`), state-shared `Arc<Atomic…>` + `watch` death broadcast (session.rs:449-470), `try_reserve` ownership-keeping sends (local.rs:73-97).

### Structural self-guard for machine-checked invariants — apply to: RELY-01
**Source:** `src/policy.rs:126-136` (self-scan, concatenated needles) + `.github/workflows/ci.yml` grep gate; also the EXAMPLE-LOCKSTEP precedent. Never weaken/rename/skip — CI is authoritative.

### D-06 logging discipline — apply to: relay splice closings, pairing failures, redial lines
**Source:** `src/remote.rs:66-68, 118-119`, `src/local.rs:225-227` — one INFO line per event; failures name the cause, never fabricate byte counts.

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| *(none)* | — | — | every new file has a close in-repo analog; the only genuinely novel code (Noise wrapper) rides RESEARCH.md patterns + the Phase-1 spike |

## Metadata

**Analog search scope:** `src/`, `tests/`, `.github/workflows/`
**Files scanned:** 13 source/fixture files read (analogs) + Cargo.toml/Cargo.lock
**Pattern extraction date:** 2026-12-02
