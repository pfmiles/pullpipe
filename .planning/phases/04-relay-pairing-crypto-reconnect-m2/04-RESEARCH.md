# Phase 4: Relay + Pairing + Crypto + Reconnect (M2) - Research

**Researched:** 2026-12-02
**Domain:** Noise-protocol end-to-end encryption (snow), one-time-code pairing (argon2id KDF + blake2b hashes), dumb splice relay, fixed-rhythm reconnect
**Confidence:** HIGH

## Summary

Phase 4 layers a Noise transport envelope underneath the existing yamux session seam. Both NAT-ed roles dial the relay; the relay matches two pairing hellos carrying the same 16-byte code-hash with complementary role bytes and byte-splices the sockets for the session lifetime. The two ends then run `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact, PSK = argon2id of the 8-digit code) or `Noise_KK_25519_ChaChaPoly_BLAKE2s` (reconnect, on persisted 0600 statics) over the spliced pipe, wrap the resulting `snow::TransportState` as a tokio `AsyncRead`/`AsyncWrite` stream, and hand that stream to the *unchanged* yamux drive task (the `CountingIo` liveness wrapper moves below yamux, sitting on the Noise stream). Direct mode upgrades to the same envelope with `XXpsk0`, PSK = the 32-byte keyfile contents (auto-generated 0600). The relay holds only blake2b code hashes and is structurally — module boundary + CI grep gate — incapable of decrypting or dialing. The local listener never dies; in relay mode a local maintainer loop feeds the capacity-1 ready pool, and the remote's fixed 2 s redial (D-05, unchanged) re-runs `KK` per retry.

**Primary recommendation:** Reuse the Phase-1 spike-validated stack verbatim (snow `=0.10.0` promoted dev→main at the identical pin already in Cargo.lock; blake2 `=0.10.6`, subtle `=2.6.1`, zeroize `=1.9.1` promoted from transitive to direct at their locked pins) and add exactly two new main deps at exact pins: `argon2 = "=0.5.3"` (KDF) and `rand = "=0.9.5"` (pairing-code generation). The pump (`src/pump.rs`) is reused byte-for-byte as the relay's splice engine; the ONLY core-seam change is generalizing `session::accept_ready`/`session::establish` from `TcpStream` to a generic tokio byte stream, with `configure_tcp` moved to the caller (the owner of the raw socket) — `CountingIo`, the drive task, stream cap gates, D-01 poison semantics, and all D-01..D-10 invariants stay byte-identical.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
(Copied verbatim from `04-CONTEXT.md` — operators' LOCKED decisions; planners must honor, not re-litigate.)

- Both NAT-ed ends dial the relay; the relay pairs one local-role and one remote-role connection presenting equal code hashes and byte-splices them for their session lifetime. The relay never dials outbound — every relay connection is an accepted inbound socket. *(Reversibility: costly)*
- One relay port carries both the pairing-registration phase and the spliced data: each accepted connection opens with a fixed-width pairing hello, and after a match the relay splices the remaining two sockets into one clean byte pipe. No stream demux at the relay.
- Pairing hello frame (registration only, relay-side): `[magic u32 LE][role u8][blake2b-256(code) truncated to 16 bytes]`. The relay needs nothing else: no lengths, no keys, no timestamps (TTL is server-side by arrival time).
- The pairing hello repeats the parse-before-allocate discipline: magic/role checked first, a short nonce-format forward-compatibility slot, everything else rejected before allocation.
- Layering: the Noise handshake completes over the underlay (raw TCP in direct mode; relay-spliced pipe in relay mode), then `TransportState` (snow) is wrapped as a tokio `AsyncRead`/`AsyncWrite` stream and fed to the yamux connection. The `CountingIo` liveness wrapper moves BELOW yamux on top of the Noise stream — heartbeat byte-counting observes the encrypted transport unchanged. *(Reversibility: costly)*
- 8-digit one-time code; session PSK = `argon2id(code, static domain-separated salt, v=19, m=64 MiB, t=3, p=1)` — the low-entropy code never feeds any crypto primitive raw (CRYP-02); the relay stores only `blake2b-256 → 16 B` of the code (fast lookup value, NOT the PSK) and compares matches in constant time (CRYP-03). *(Reversibility: costly)*
- First pairing runs `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` and exchanges fresh X25519 statics; each side persists its own keypair AND the peer's static under 0600 permissions (CRYP-03) so reconnects run `Noise_KK_25519_ChaChaPoly_BLAKE2s` with no pairing code and no re-pairing (RELY-03). Keyfiles live under the XDG config dir in a `keys/` subdirectory with deterministic names derived from a short blake2 hex of (relay address + mapping slot); direct mode uses the keyfile path only.
- Direct mode is encrypted by default (CRYP-04): every direct connection runs `Noise_XXpsk0_...` with the PSK = the 32-byte contents of the shared keyfile (high-entropy, used as-is — no KDF wrapper). The keyfile is auto-generated with 0600 permissions at the default path on first run; `--key-file PATH` overrides; explicit `--no-encrypt` escape hatch (loud warning) exists for debugging only. *(Reversibility: costly)*
- Dependencies: `snow` promoted dev → main at the identical `=0.10.0` pin already in Cargo.lock; new main deps for key derivation and keygen: `argon2` (exact-pinned) and `rand` (exact-pinned). Static keypairs are generated through snow's builder (`generate_keypair`, OsRng). *(Reversibility: costly)*
- `pullpipe pair-code` subcommand prints one fresh 8-digit code (grouped `1234-5678`); the operator passes it to BOTH ends via `--pair-code CODE` or env `PULLPIPE_PAIR_CODE`; the local side also accepts the code from TOML config. *(Reversibility: costly — published CLI contract)*
- Anti-abuse: pairing slots expire after a 15 min TTL (swept lazily on activity + a timer); max 4 pending (unmatched) pairing connections per source IP; a matched code hash is deleted by the relay the moment the splice is made (single-use); per-IP connection acceptance capped at 10/min. All pairing failures — unknown hash, no match, TTL expiry, slot exhaustion — produce the identical byte response with identical delay (constant-time feedback; the relay never reveals WHY pairing failed). *(Reversibility: reversible)*
- Reconnect shape (RELY-03/T6): in relay mode BOTH roles run a maintainer loop that keeps exactly one live relay connection — the local maintainer dials the relay, completes the Noise handshake, and publishes the ready session to the existing capacity-1 ready pool; the remote keeps its existing redial loop (`REDIAL_INTERVAL` 2 s unchanged, D-05) now dialing the relay and re-running `KK` on each retry. The local listener stays bound for the process lifetime — it never dies (T6). Direct mode keeps its shape (remote dials local) with the XXpsk0 upgrade per connection. *(Reversibility: costly)*

### Decided autonomously (operator pre-authorized; recommendations adopted as recorded)
- [Relay data plane] both dial the relay; relay matches code hashes and byte-splices.
- [Relay data plane] one port, fixed-width pairing hello then raw splice.
- [Crypto envelope] XDG config dir `keys/` subdir, deterministic short-hash names.
- [Pairing UX] 8 digits grouped `1234-5678`.
- [Abuse control] 15 min TTL, 4 pending/peer-IP, single-use on match, 10 conn/min/IP, constant-time failure feedback.
- [Reconnect] fixed `REDIAL_INTERVAL` 2 s, both roles, no backoff/jitter (D-05 verbatim).
- [Reconnect] outage semantics: D-01 poison reset for in-flight, bounded `READY_WAIT` then clear-diagnostic reset for new accepts (RELY-03 fail-fast already exists).
- [Relay dumbness gate] module-boundary isolation (relay subtree imports no crypto/tokio dial) + CI grep gate.

### Claude's Discretion
Subcommand name `pair-code`, flag names, grouping decoration, message wording are planner/executor discretion. Exact constant values and message wording are planner-tunable unless a bullet above locks them.

### Deferred Ideas (OUT OF SCOPE)
QR display for pairing codes (OPS-11, v1.x), multi-mapping per pairing (OPS-12), audit log / service units / regression net (Phase 5), key rotation ceremonies, relay federation/DERP mesh, active-connection migration across an outage, UDP/QUIC. Backoff/jitter is NOT added to the redial rhythm.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| CRYP-01 | End-to-end encryption, per-tunnel session keys; relay cryptographically blind to content | Noise via snow 0.10.0 (XXpsk0/KK); relay splice carries only ciphertext; §Architecture Pattern 1-3 |
| CRYP-02 | One-time-code pairing, MITM-safe, low-entropy code never feeds crypto raw | argon2id (m=64 MiB, t=3, p=1, v=19) PSK derivation; §Pitfall 1 |
| CRYP-03 | Key hygiene: 0600 static storage; relay holds/stores no key material | keyfile write discipline + perm fixture; relay stores only blake2b hash; §Pitfall 3 |
| CRYP-04 | Direct mode rides the same encrypted envelope, encrypted by default | XXpsk0 with keyfile PSK; `--no-encrypt` escape hatch only; §Architecture Pattern 2 |
| RELY-01 | Dumb relay data plane; compile-time structural guarantee (no crypto/dial) | Module-boundary isolation + policy.rs-style structural guard + CI grep gate; §Don't Hand-Roll |
| RELY-02 | Pairing-code anti-abuse: single-use, TTL, NIST-style throttling, hash-only storage | Slot table with TTL/timer sweep, per-IP caps, constant-time feedback; §Pitfall 2 |
| RELY-03 | T6 reconnect: listener survives, tunnels rebuild without re-pairing, fail-fast + clear errors | Persisted statics → KK on the D-05 fixed 2 s rhythm; local maintainer feeds the ready pool; §Architecture Pattern 3 |
</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Pairing-code generation/display | local role CLI (`pair-code` subcommand) | — | The operator prints the code on the machine that starts pairing |
| Code→PSK KDF (argon2id) | both ends (shared `crypto` module) | — | Both ends derive the same PSK from the same code; the relay never sees either |
| Pairing hello codec | shared `pairing.rs` (endpoints) + relay read-side | — | One frame format, two consumers; parse-before-allocate chain |
| Relay slot matching + splice | relay role (`relay.rs`) | pump.rs (splice engine) | The relay is the single accept-and-splice point; no crypto, no dial |
| Noise handshake (XXpsk0/KK) | both ends (`crypto`/`noise` module) | relay (none — transparent pipe) | Only the endpoints hold key material |
| Persisted statics (0600 keyfiles) | both ends (`keys.rs`) | — | Read/write under the XDG config dir with perm enforcement |
| Transport envelope (tokio AsyncRead/Write wrapper) | `session` seam input | yamux unchanged | The one core-seam change; CountingIo sits on the Noise stream |
| Reconnect maintainers | local maintainer + remote `redial_loop` (D-05 rhythm) | — | Capacity-1 ready pool unchanged; exactly one live relay session |

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| snow | `=0.10.0` | Noise protocol (X25519 + ChaCha20-Poly1305 + BLAKE2s); `Noise_XXpsk0_...`, `Noise_KK_...` | Already spike-validated in Phase 1 and pinned in Cargo.lock as a dev-dep; promotion at the identical pin (D-08 precedent, zero version churn) [VERIFIED: Cargo.lock + PROJECT.md Key Decisions] |
| argon2 | `=0.5.3` | argon2id code→PSK KDF (v=19, m=64 MiB, t=3, p=1) | RustCrypto password-hashes, mature API (`Argon2::default().hash_password_into` with `Params`), depends on blake2 0.10 (matches the locked 0.10.6, no version churn). 0.6.0 (2026-08, edition 2024, restructured features) exists but 0.5.3 is the battle-tested pin this project's conservatism prefers [VERIFIED: crates.io API 2026-12-02] |
| rand | `=0.9.5` | Unbiased 8-digit code generation (`random_range`) | The standard RNG crate; 0.9.5 (2026-07, MSRV 1.63, 129M downloads) matches locked getrandom 0.3; `random_range` does rejection sampling — no modulo bias by hand [VERIFIED: crates.io API 2026-12-02] |
| blake2 | `=0.10.6` | Pairing code hash (relay lookup value), deterministic keyfile names | Already in Cargo.lock transitively (via snow); promote to direct at the same pin — zero churn [VERIFIED: Cargo.lock] |
| subtle | `=2.6.1` | Constant-time equality for relay slot matching | Already transitive (via snow); `ConstantTimeEq` on `[u8;16]` [VERIFIED: Cargo.lock] |
| zeroize | `=1.9.1` | Wipe PSK / code-derived material from memory | Already transitive; `Zeroizing<[u8;32]>` for the PSK [VERIFIED: Cargo.lock] |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tokio | `=1.54.0` (existing) | Async runtime; `io/compat`, timers for TTL/throttle | Everything async |
| yamux | `=0.14.1` (existing) | Mux over the Noise stream — unchanged byte-for-byte | Session layer above the envelope |
| socket2 | `=0.6.5` (existing) | Linger-0 reset path in fixtures | Real-RST legs |
| serde | `=1.0.229` (existing) | Keyfile sidecar? No — keyfiles are raw 32-byte files (no serialization) | — |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| argon2id PSK (locked) | HKDF over code | Locked decision; argon2id raises brute-force cost for the 26.6-bit code namespace (CRYP-02) |
| snow 0.10 direct pump | snowstorm / rustls-PSK | snowstorm pins snow ^0.9 (dead); TLS-PSK can't express the pairing contract (Phase-1 STACK analysis, locked) |
| keyfile `keys/` under XDG config (locked) | `directories` crate | config.rs already hand-rolls the exact XDG/APPDATA resolution (src/config.rs:166-188); reuse that pattern — zero new deps, identical 3-OS behavior |
| hex crate for keyfile names | `format!("{:x}", &blake2_array)` | digest's `GenericArray` implements `LowerHex`; no dep needed for display encoding |

**Installation (exact pins, project convention):**
```toml
# promoted dev -> main (identical pin, zero version churn):
snow = "=0.10.0"
# new main deps:
argon2 = "=0.5.3"
rand = "=0.9.5"
# transitive -> direct at locked pins:
blake2 = "=0.10.6"
subtle = "=2.6.1"
zeroize = "=1.9.1"
```
**Version verification:** snow 0.10.0, blake2 0.10.6, subtle 2.6.1, zeroize 1.9.1 read from `Cargo.lock` this session [VERIFIED]; argon2 0.5.3 and rand 0.9.5 confirmed on the crates.io API 2026-12-02 [VERIFIED: crates.io API].

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| snow | crates.io | 530k/wk | 2017-03 | github.com/mcginty/snow | OK | Approved (promote dev→main at =0.10.0) |
| argon2 | crates.io | 2.77M/wk | 2017-02 | github.com/RustCrypto/password-hashes | OK | Approved (=0.5.3) |
| rand | crates.io | 55.2M/wk | 2015-02 | github.com/rust-random/rand | OK | Approved (=0.9.5) |
| blake2 | crates.io | 5.0M/wk | 2016-10 | github.com/RustCrypto/hashes | OK | Approved (=0.10.6, already locked) |
| subtle | crates.io | 20.9M/wk | 2017-05 | github.com/dalek-cryptography/subtle | OK | Approved (=2.6.1, already locked) |
| zeroize | crates.io | 23.0M/wk | 2018-10 | github.com/RustCrypto/utils | OK | Approved (=1.9.1, already locked) |

**Packages removed due to SLOP verdict:** none.
**Packages flagged SUS:** none.
*(All verdicts from `gsd-tools query package-legitimacy check --ecosystem crates`, run 2026-12-02.)*

## Architecture Patterns

### System Architecture Diagram
```
            ┌──────────────┐   pairing hello [magic|role|blake2-16B(code)]
local ────► │   relay      │   accept-only, match equal hashes + complementary roles,
(initiator) │ (dumb splice)│   delete on match (single-use), then byte-splice
            └──────┬───────┘
                   │ raw splice (ciphertext only from the first Noise byte on)
            ┌──────┴───────┐
            ▼              ▼
   Noise XXpsk0/KK ... Noise XXpsk0/KK   (endpoints only; relay is a pipe)
   TransportState wrapper (tokio AsyncRead/AsyncWrite)
            ▼
   CountingIo (D-05 liveness, below yamux — unchanged discipline)
            ▼
   yamux Connection (unchanged)  →  control stream + data streams  →  pump (unchanged)

direct mode:  remote dials local ── TCP ── XXpsk0 (PSK = keyfile 32 B) ── yamux ── pump
```

### Recommended Project Structure
```
src/
├── crypto.rs        # NEW: Noise params, handshake wrappers, DynamicNoiseSession → TransportState wrapper
├── pairing.rs       # NEW: pairing hello codec (write/read, parse-before-allocate), code→hash, PSK KDF
├── keys.rs          # NEW: XDG keys/ keyfile resolution, 0600 write/read, xx generation
├── relay.rs         # MODIFIED: pairing registry (slots, TTL, per-IP caps) + pump-based splice
├── session.rs       # MODIFIED: accept_ready/establish seam TcpStream → generic stream (CountingIo unchanged)
├── local.rs         # MODIFIED: relay maintainer feeder; direct-mode accepts gain Noise upgrade + keyfile
├── remote.rs        # MODIFIED: relay dial target + per-redial XXpsk0/KK upgrade
├── cli.rs           # MODIFIED: pair-code subcommand; --pair-code/--key-file/--no-encrypt flags
├── main.rs          # MODIFIED: role dispatch for pair-code
tests/
├── relay_m2.rs      # NEW: pairing-through-relay, splicing, anti-abuse, constant-time legs
├── noise_m2.rs      # NEW: XXpsk0/KK/relay-reconnect/direct-encrypted envelope fixtures
├── direct_m0.rs     # MODIFIED: provision temp keyfile for encrypted-by-default
├── mux_m1.rs        # MODIFIED: same keyfile provisioning (session seam now consumes a wrapped stream)
└── cli_surface.rs   # EXTENDED: pair-code / --pair-code / --key-file / --no-encrypt arg locks
```

### Pattern 1: One Noise handshake, role-bound initiator/responder, both dial the relay
**What:** Only the endpoints speak Noise. The relay never sees a Noise frame — the splice must be established before the first handshake byte is meaningful, which the pairing hello guarantees.
**Role rule (recorded planner decision, mode-independent):** Noise initiator = the **local** role in both modes (in direct mode the local is the TCP acceptor, but Noise role is not tied to TCP dialing — the initiator simply writes the first handshake message after accept). Responder = remote. One rule, no per-mode flip; mirrors how `session::accept_ready`/`establish` are already role-fixed (D-09).

### Pattern 2: Generic bite stream seam — TCP truth stays with the socket owner
**What:** `session::accept_ready(sock: TcpStream, ...)` / `session::establish(sock: TcpStream, ...)` generalize to `S: AsyncRead + AsyncWrite + Unpin + Send + 'static`. `configure_tcp` (the single nodelay home) moves to the caller, which owns the raw `TcpStream`; the peer label is captured from the socket BEFORE the Noise wrap and passed as `Option<SocketAddr>` so the established log line keeps its exact shape (fixture grep-contract).
**Why:** The driver task, `CountingIo`, `DriveCmd` state machine, cap gates and poison semantics stay byte-identical — only the input type widens.

### Pattern 3: Relay slot registry (accept-only, hash-only, constant-time)
**What:** `HashMap<[u8;16], (Role, SocketAddr, Instant)>` is wrong-shaped for constant-time lookup; but the locked contract only demands *identical visible feedback*, so: hash the code to `[u8;16]`, look up with a fixed-size structure, compare candidates with `subtle::ConstantTimeEq`, enforce role complementarity, and route EVERY failure arm (unknown hash / wrong role / no counterpart / TTL / slot cap / IP cap) through ONE shared rejection routine: the same 1-byte rejection frame after the same fixed `PAIR_FEEDBACK_DELAY` sleep; the success path sleeps the same delay before splicing. Attackers probing "does hash X exist" observe identical bytes+timing for exists/nonexists.
**Counter-notes:** TTL sweep = lazy on activity + a periodic sweep timer; per-IP pending cap 4 and conn/min cap 10 use a `HashMap<IpAddr, …>` accountant (no timing oracle material).

### Pattern 4: Splice is the existing pump
**What:** The relay splices the two accepted sockets with `pump::pump(a, b)` — both sockets pass `configure_tcp` first (TRSP-04), and the error path resets both halves via `Resettable`. No new transport code.

### Anti-Patterns to Avoid
- **Keys or PSKs anywhere in the relay subtree** — the RELY-01 structural gate (grep + in-test guard) fails the build if `relay.rs` so much as imports a crypto symbol or `TcpStream::connect`.
- **Differentiating rejection paths** — one rejection helper, one frame, one delay; every "why" stays server-side.
- **Reading pairing bytes before magic/role check, or allocating from unvalidated hello bytes** — the parse-before-allocate chain (T-2-02 discipline) applies to the 22-byte pairing hello verbatim.
- **A second nodelay call site** — `configure_tcp` stays the ONLY home (pump_m0 grep contract).
- **Backoff/jitter in the redial rhythm** — D-05's fixed 2 s is locked.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Noise handshake / transport crypto | own AEAD/wire crypto | snow 0.10.0 `Builder` + `HandshakeState::into_transport_mode` | Hand-rolled crypto is total compromise; snow is the spike-validated standard |
| Code→PSK KDF | raw code as PSK, or fast hash | argon2id v=19 m=65536 t=3 p=1 (argon2 0.5.3) | 26.6-bit code namespace; memory-hard KDF raises offline brute-force cost (CRYP-02) |
| Constant-time hash compare | `==` on relay slot lookup | subtle `ConstantTimeEq` | Timing oracle on code-hash existence (RELY-02) |
| Unbiased 8-digit code | `rand_u32 % 100_000_000` (modulo bias) | `rand::random_range(0..100_000_000)` | Uniform distribution without hand-rolling rejection sampling |
| Key wipe | raw `[u8;32]` PSK buffers | zeroize `Zeroizing` | CRYP-03 hygiene; compiler can optimize plain clears away |

**Key insight:** everything crypto-touching rides RustCrypto/dalek-curated, widely-audited crates; the only custom code is glue (framing, file perms, splice, registry), and the relay's custom code is *structurally* crypto-free.

## Runtime State Inventory

Explicitly answered (rename/refactor adjacent — the session seam generalization):
- **Stored data:** none yet — no keyfiles exist pre-release; first run generates them (0600).
- **Live service config:** none.
- **OS-registered state:** none (no service units until Phase 5).
- **Secrets/env vars:** new `PULLPIPE_PAIR_CODE` env (additive); no existing env contract changes.
- **Build artifacts:** none.

## Common Pitfalls

### Pitfall 1: Low-entropy code consumed raw
**What goes wrong:** 8 digits ≈ 26.6 bits; using the code (or a fast hash of it) directly as a key lets an eavesdropper `XXpsk0`-offline-guess the code space in minutes.
**How to avoid:** argon2id (m=64 MiB, t=3, p=1) KDF with a static domain-separated salt; the code touches ONLY the KDF. The relay only ever sees blake2b(code)[..16] (fast lookup), never the KDF output (CRYP-02/CRYP-03).

### Pitfall 2: Timing/oracle side channels in pairing
**What goes wrong:** Different error strings or different response latencies per failure cause reveal whether a code hash exists (RELY-02).
**How to avoid:** one rejection routine — identical 1-byte frame, identical fixed delay for every failure arm; success path runs the same delay before the splice. Constant-time compare via subtle.

### Pitfall 3: Keyfile permissions drift
**What goes wrong:** 0600 promised but umask/`create_new(false)` upgrades leaving 0644 files (CRYP-03 gate).
**How to avoid:** write new files with `OpenOptions::create_new(true)` + explicit `set_permissions(0600)` on unix (mode `0o600`; Windows: no-op, file is user-scoped), fail loudly if an existing keyfile's perms are not owner-only; a test fixture asserts the literal mode bits.

### Pitfall 4: Relay silently becomes non-dumb
**What goes wrong:** a future edit adds a crypto import or an outbound dial to relay.rs and RELY-01 dies unnoticed.
**How to avoid:** policy.rs-style structural guard — a `#[cfg(test)]` test in relay.rs reads its own source (and the module boundary list) and asserts no `snow`/`argon2`/`noise`/`chacha` tokens and no `TcpStream::connect`/`lookup_host`; plus the machine-checked CI grep gate in `ci.yml`. (Matches the EXAMPLE-LOCKSTEP / nodelay precedent.)

### Pitfall 5: Splice race after match
**What goes wrong:** matched sockets start Noise while relay-side buffers still hold un-spliced bytes (a hello byte raced past the registration frame into the "data" suffix).
**How to avoid:** the relay reads EXACTLY the fixed 22-byte pairing hello with `read_exact` BEFORE registration; the Noise endpoints never emit a byte until the relay has spliced — the endpoint's `XXpsk0` initiator begins only after its 22-byte hello is flushed (`flush()` on the socket before starting the handshake write). The acceptance criteria assert the first byte through the splice is always a Noise message byte (never a pairing-hello byte), via a byte-exact fixture.

### Pitfall 6: KK reconnect identity confusion
**What goes wrong:** reconnects must not re-pair yet the relay matches on code hashes — two designs silently diverging breaks RELY-03 "without re-pairing".
**How to avoid:** (recorded reconciliation of the locked design — the CONTEXT locks "no re-pairing" + "relay matches hashes" but leaves the reconnect matching key open) the reconnect slot key = `blake2b-256(relay-addr ‖ own-role-static ‖ peer-static)[..16]`, computed deterministically by BOTH ends from their persisted keyfiles; the relay treats first-pairing hashes and reconnect hashes identically (it cannot and must not distinguish — it stores hashes only). The same pairing-hello frame carries it. Single-use-on-match plus TTL apply identically.

## Code Examples

### Noise XXpsk0 → TransportState → tokio wrapper (dispatch skeleton)
```rust
// Source: snow 0.10 docs (docs.rs/snow) + Phase-1 spike; wrapper is this project's glue
let builder = snow::Builder::new("Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s".parse().unwrap())
    .psk(3, &psk); // psk slot 3 for psk0
let keypair = builder.clone().generate_keypair().unwrap();
let hs = builder.local_private_key(&keypair.private).build_initiator().unwrap();
// handshake loop: hs.write_message(&[], &mut buf); hs.read_message(&m, &mut buf) ...
let transport: snow::TransportState = hs.into_transport_mode().unwrap();
// glue: transport.read_message/write_message inside poll_read/poll_write —
// one or two message sizes (65535 cap) per poll, never fancier (u16-BE framing relationship).
```

### argon2id PSK derivation (locked params)
```rust
// Source: docs.rs/argon2 0.5 — hash_password_into with explicit Params
use argon2::{Argon2, Params};
let params = Params::new(64 * 1024, 3, 1, Some(32)).unwrap(); // m=64 MiB, t=3, p=1
let a2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
let mut psk = zeroize::Zeroizing::new([0u8; 32]);
a2.hash_password_into(code.as_bytes(), &SALT, &mut *psk).expect("KDF infallible for fixed params");
```

### Pairing hello (22 bytes, parse-before-allocate)
```rust
// [magic u32 LE = 0x504C5050 ("PLPP")][role u8 (1=local,2=remote)][fmt u8 = 1][blake2b-256(code)[..16]]
const PAIRING_HELLO_LEN: usize = 4 + 1 + 1 + 16;
async fn read_pairing_hello(s: &mut TcpStream) -> io::Result<Option<PairingHello>> {
    let mut head = [0u8; PAIRING_HELLO_LEN];
    s.read_exact(&mut head).await?;
    if u32::from_le_bytes(head[0..4].try_into().unwrap()) != PAIRING_MAGIC { return Ok(None); }
    let role = HelloRole::from_byte(head[4]); // strict decode first
    if head[5] != PAIRING_FMT_V1 { return Ok(None); }
    // ... no allocation anywhere on the rejection path
}
```

### Constant-time slot match + uniform code generation
```rust
use subtle::ConstantTimeEq;
// relay: found.bytes.ct_eq(&hello.hash).into()  — every candidate compared in constant time
use rand::Rng;
let code: u32 = rand::rng().random_range(0..100_000_000); // rejection-sampled, unbiased
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| rathole-style shared secret per service | one-time-code pairing → argon2id PSK → statics (XXpsk0→KK) | this project, locked | zero operator key distribution; MITM-safe first contact |
| direct plaintext port forward | encrypted-by-default XXpsk0 envelope | this phase | CRYP-04; T1–T5 semantics preserved above the envelope |
| hand-rolled hello buffers | parse-before-allocate chains (M0 hello → M1 hellos → pairing hello) | Phase 1→4 | same discipline everywhere machine-checked |

**Deprecated/outdated:** `directories` crate plan from STACK.md superseded by reusing config.rs's proven XDG/APPDATA resolution (no new dep, identical behavior).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | snow 0.10's psk modifier position for psk0 may require slot index 3 (`psk(3, …)`) rather than 0 | Architecture Pattern 1 | Low — snow validates positions at build time; the executor unit-tests the param string before wiring (Phase-1 spike caveat) |
| A2 | digest `GenericArray` LowerHex output is stable for keyfile naming | Architecture Patterns | Low — fallback is a 3-line manual hex loop; naming is internal, re-creatable |
| A3 | `rand = "=0.9.5"` coexists with the locked getrandom 0.3.4 | Standard Stack | Low — 0.9.x line depends on getrandom 0.3; cargo will confirm at add time |

**If this table is empty:** n/a (three low-risk assumptions above; none gate the locked decisions).

## Open Questions

1. **Reconnect matching key (RECONCILED — recorded as planner decision, Pitfall 6):** the CONTEXT locks "relay matches code hashes" AND "reconnect without re-pairing" but does not name the reconnect-key derivation. Resolution: reconnect slot key = `blake2b-256(relay_addr ‖ own_static ‖ peer_static)[..16]`, computed by both ends from persisted keyfiles; first pairing = `blake2b-256(code)[..16]`. Relay logic identical for both.
   - What we know: both statics exist on both ends after first pairing; both ends know the relay address; the relay must stay hash-only.
   - Recommendation: adopt verbatim; single-use/TTL/throttle apply to both key kinds identically.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain | build | ✓ | cargo 1.85.1 | — |
| crates.io (direct) | new deps (argon2, rand) | ✓ (via configured ustc mirror locally; plain crates.io in CI) | — | `cargo add` resolved against the mirror |
| Cargo.lock pins | exact-pin discipline | ✓ | snow 0.10.0, blake2 0.10.6, subtle 2.6.1, zeroize 1.9.1 | — |
| Offline build (`cargo check --offline`) | post-add verification | ✓ (after the lock is updated once with network) | — | one-time `cargo add` with network |

**Missing dependencies with no fallback:** none.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` + tokio `#[tokio::test]` in-process fixtures (existing convention; no new framework) |
| Config file | none — `Cargo.toml` `[dev-dependencies]` assert_cmd/predicates/snow/socket2 |
| Quick run command | `cargo test --offline --test noise_m2 -- --nocapture` |
| Full suite command | `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CRYP-01 | byte-exact round-trip over a Noise session; relay observes zero plaintext bytes | integration | `cargo test --test relay_m2 e2e_encrypted_roundtrip` | ❌ Wave 0 |
| CRYP-02 | wrong code → XXpsk0 fails on BOTH ends (no tunnel); constant-time rejection | integration | `cargo test --test relay_m2 wrong_code_no_tunnel` | ❌ Wave 0 |
| CRYP-03 | keyfiles 0600 after pairing; relay process stores no key material (fixture scans relay dir) | integration/unit | `cargo test --test noise_m2 keyfile_perms_0600` | ❌ Wave 0 |
| CRYP-04 | direct mode XXpsk0 encrypted-by-default; --no-encrypt bytes = plaintext echo | integration | `cargo test --test noise_m2 direct_encrypted_by_default` | ❌ Wave 0 |
| RELY-01 | structural guard: relay.rs imports no crypto/dial tokens (in-test guard + CI grep) | unit + CI gate | `cargo test relay_stays_dumb -- --nocapture` + ci.yml grep step | ❌ Wave 0 |
| RELY-02 | single-use (2nd pair with same code fails), TTL expiry, 4-per-IP + 10/min caps, identical failure bytes+delay | integration | `cargo test --test relay_m2 abuse_controls` | ❌ Wave 0 |
| RELY-03 | kill relay/session → local listener stays bound, flows fail fast, reconnect re-establishes without re-pairing (KK) | integration | `cargo test --test relay_m2 reconnect_no_repair` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test --offline` (incremental; targeted test per task)
- **Per wave merge:** `cargo test` full suite
- **Phase gate:** full suite green + `clippy -- -D warnings` + `fmt --check` before `/gsd-verify-work`; 3-OS GitHub Actions is authoritative for spawn-heavy suites (local-red/CI-green contract).

### Wave 0 Gaps
- [ ] `tests/relay_m2.rs` — pairing-through-relay, splice byte-exactness, abuse caps, single-use, constant-time legs
- [ ] `tests/noise_m2.rs` — XXpsk0/KK handshake incl. reconnect-without-repair; keyfile perms; direct encrypted-by-default
- [ ] `tests/direct_m0.rs` + `tests/mux_m1.rs` — keyfile provisioning ripples (temp-dir `--key-file`), session seam now consumes generic streams
- [ ] `tests/cli_surface.rs` — pair-code subcommand + new flag arg-locks
- [ ] CI `ci.yml` — RELY-01 grep gate step

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | yes (pairing) | argon2id PSK + Noise XXpsk0 mutual auth; libs: argon2/snow |
| V3 Session Management | yes | Per-tunnel Noise session keys; yamux heartbeat liveness (existing) |
| V4 Access Control | partially | Per-IP throttle caps on the relay; loopback-hard-default elsewhere (existing SEC-01) |
| V5 Input Validation | yes | Pairing hello parse-before-allocate (magic/role/fmt before any allocation) |
| V6 Cryptography | yes | snow 0.10.0 + RustCrypto primitives — never hand-rolled |

### Known Threat Patterns for Rust/Noise relay topology

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Code brute-force against live pairing | Elevation | 26.6-bit code + argon2id (m=64MiB,t=3) + 10 conn/min/IP + 4 pending/IP caps |
| Eavesdrop/relay compromise reads plaintext | Info Disclosure | E2E Noise; relay holds no key material (structural) |
| MITM on weak plaintext direct mode | Spoofing/Elevation | XXpsk0 encrypted-by-default; --no-encrypt loud warning only |
| Keyfile disclosure (0644) | Info Disclosure | 0600 write + perm fixture + fail-loud on non-owner-only |
| Slot-exhaustion DoS on relay | DoS | 4 pending/IP, 10 conn/min/IP, 15 min TTL lazy + timer sweep |
| Timing oracle on code-hash existence | Info Disclosure | Identical bytes + identical fixed delay on all failure arms; subtle CT compare |
| Heap residue of PSK/keys | Info Disclosure | zeroize wrappers |

## Project Constraints (from CLAUDE.md)

- Exact-pinned deps (`=x.y.z`), zero version churn on promotion (D-08 precedent).
- Parse-before-allocate hello discipline for every new wire format.
- Machine-checked CI grep gates for structural invariants (RELY-01 gate is this phase's addition).
- Spawn-heavy integration suites: 3-OS GitHub Actions is the authoritative run; local-red/CI-green is an accepted, documented contract; tests are NEVER weakened/renamed/skipped.
- Injectable timing membranes (SessionConfig-style) keep offline fixtures in milliseconds; the single-owner drive-task pattern persists.
- All file-changing work goes through GSD workflows (planning artifacts only in this phase).

## Sources

### Primary (HIGH confidence)
- Cargo.lock (read this session) — snow 0.10.0, blake2 0.10.6, subtle 2.6.1, zeroize 1.9.1, getrandom 0.3.4 pins [VERIFIED]
- crates.io API — argon2/rand version tables, updated 2026-12-02 [VERIFIED]
- PROJECT.md Key Decisions — Noise constants + snow 0.10 spike outcome (locked Phase-1)
- Source of truth files read this session: src/session.rs, src/pump.rs, src/local.rs, src/remote.rs, src/hello.rs, src/cli.rs, src/config.rs, src/policy.rs, src/relay.rs, src/main.rs, tests/direct_m0.rs, tests/mux_m1.rs [VERIFIED: file:line quotes below]
- `gsd-tools query package-legitimacy check --ecosystem crates` — six OK verdicts [VERIFIED]

### Secondary (MEDIUM confidence)
- STACK.md project research (2026-10-20) — snow param parsing (psk positions), rathole/tokio corroboration [CITED]
- docs.rs/snow, docs.rs/argon2 — API shapes for Builder/TransportState and hash_password_into [CITED]

### Tertiary (LOW confidence)
- A1 snow psk slot numbering — marked [ASSUMED], executor unit-tests the param string before wiring (Phase-1 spike caveat carried forward)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — every pin read from Cargo.lock or the crates.io API this session
- Architecture: HIGH — all seam claims grounded in source files read this session
- Pitfalls: HIGH — patterns mirror previously-shipped phase pitfalls + operator-locked contracts

**Research date:** 2026-12-02
**Valid until:** 2027-01-01 (stable domain; exact-pin stack changes rarely)
