# Phase 4: Relay + Pairing + Crypto + Reconnect (M2) - Context

**Gathered:** 2026-12-02
**Status:** Ready for planning

## Phase Boundary

Phase 4 delivers M2: both NAT-ed ends reach each other through the pullpipe relay as one product experience. The relay matches two inbound connections that present the same pairing-code hash and byte-splices them; the two ends then run a Noise handshake over the spliced pipe, so all traffic is end-to-end encrypted under per-tunnel session keys and the relay carries ciphertext + metadata only. The tunnel reconnects automatically on failure (T6 / RELY-03) while the local listener never dies, and direct mode rides the same encrypted transport envelope by default (CRYP-03/04). The M0/M1 machinery is reused: the pump stays byte-for-byte, the yamux session layer stays byte-for-byte — Phase 4 inserts a Noise transport layer below the `session` seam and generalizes that seam from `TcpStream` to any byte pipe.

Out of scope (later phases / releases): QR display for pairing codes (OPS-11, v1.x), multi-mapping per pairing (OPS-12), audit log / service units / regression net (Phase 5), key rotation ceremonies, relay federation/derp-style mesh, active-connection migration across an outage (explicitly out of scope in REQUIREMENTS.md), UDP/QUIC. Backoff/jitter is NOT added to the redial rhythm — the locked fixed 2 s rhythm (D-05) carries over verbatim.

## Implementation Decisions

### Relay topology & data plane (RELY-01)

- Both NAT-ed ends dial the relay; the relay pairs one local-role and one remote-role connection presenting equal code hashes and byte-splices them for their session lifetime. The relay never dials outbound — every relay connection is an accepted inbound socket. — **Reversibility:** costly — deployment topology (firewalls opened toward the relay, not from it); reversing it would touch operator setups, although no external users exist pre-release.
- One relay port carries both the pairing-registration phase and the spliced data: each accepted connection opens with a fixed-width pairing hello, and after a match the relay splices the remaining two sockets into one clean byte pipe. No stream demux at the relay — the Noise/yamux layers above it own all structure.
- Pairing hello frame (registration only, relay-side): `[magic u32 LE][role u8][blake2b-256(code) truncated to 16 bytes]`. The relay needs nothing else: no lengths, no keys, no timestamps (TTL is server-side by arrival time).
- The pairing hello repeats the parse-before-allocate discipline: magic/role checked first, a short nonce-format forward-compatibility slot, everything else rejected before allocation.

### Crypto envelope (CRYP-01..CRYP-04)

- Layering: the Noise handshake completes over the underlay (raw TCP in direct mode; relay-spliced pipe in relay mode), then `TransportState` (snow) is wrapped as a tokio `AsyncRead`/`AsyncWrite` stream and fed to the yamux connection. The `CountingIo` liveness wrapper moves BELOW yamux on top of the Noise stream — heartbeat byte-counting then observes the encrypted transport unchanged. — **Reversibility:** costly — the transport-envelope insertion is the one core-seam change of this phase (`session::accept_ready`/`session::establish` generalize from `TcpStream` to a generic async byte stream); post-release it is the wire contract shape.
- Pairing-code handling: 8-digit one-time code; the session PSK is `argon2id(code, static domain-separated salt, v=19, m=64 MiB, t=3, p=1)` — the low-entropy code never feeds any crypto primitive raw (CRYP-02); the relay stores only `blake2b-256 → 16 B` of the code (fast lookup value, NOT the PSK — the relay therefore holds no key material, CRYP-03) and compares matches in constant time. — **Reversibility:** costly — the pairing/KDF contract; changing KDF params post-release changes the pairing contract for new pairings (not persisted keys, which are unaffected).
- Statics and reconnection: first pairing runs `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (locked Phase-1 constant) and exchanges fresh X25519 statics; each side persists its own keypair AND the peer's static under 0600 permissions (CRYP-03) so reconnects run `Noise_KK_25519_ChaChaPoly_BLAKE2s` (locked Phase-1 constant) with no pairing code and no re-pairing (RELY-03). Static keyfiles live under the XDG config dir in a `keys/` subdirectory with deterministic names derived from a short blake2 hex of (relay address + mapping slot); direct mode uses the keyfile path only (below).
- Direct mode is encrypted by default (CRYP-04): every direct connection runs `Noise_XXpsk0_...` with the PSK = the 32-byte contents of the shared keyfile (high-entropy, used as-is — no KDF wrapper needed). The keyfile is auto-generated with 0600 permissions at the default path on first run so direct mode stays zero-config; `--key-file PATH` overrides, and an explicit `--no-encrypt` escape hatch (loud warning) exists for debugging only. — **Reversibility:** costly — security-by-default posture for the existing direct-mode flow; existing M0/M1 fixtures must be updated to provision a keyfile (temp-dir keyfiles via `--key-file`).
- Dependencies: `snow` is promoted dev → main at the identical `=0.10.0` pin already in Cargo.lock (D-08 precedent: no version churn); new main deps for key derivation and keygen: `argon2` (exact-pinned) and `rand` (already transitively present; exact-pinned). Static keypairs are generated through snow's builder (`generate_keypair`, OsRng). — **Reversibility:** costly — new runtime dependencies; pinned exactly per project convention (`=x.y.z`), removal path is local code deletion.

### Pairing UX & abuse control (RELY-02 / CRYP-02)

- Code lifecycle: `pullpipe pair-code` is a new subcommand that prints one fresh 8-digit code (grouped `1234-5678`); the operator passes it to BOTH ends via `--pair-code CODE` or env `PULLPIPE_PAIR_CODE`. The local side also accepts the code from TOML config. — **Reversibility:** costly — published CLI contract (new flags/subcommand); pre-release renaming is cheap, post-release it is argv surface.
- Relay-side anti-abuse (NIST-style throttling in this topology's shape): pairing slots expire after a 15 min TTL (swept lazily on activity + a timer); max 4 pending (unmatched) pairing connections per source IP; a matched code hash is deleted by the relay the moment the splice is made (single-use); per-IP connection acceptance is additionally capped (10/min). All pairing failures — unknown hash, no match, TTL expiry, slot exhaustion — produce the identical byte response with identical delay (constant-time feedback; the relay never reveals WHY pairing failed). — **Reversibility:** reversible — constants and message shapes, page-1 changeable pre- or post-release.

### Reconnect (RELY-03 / T6)

- Liveness shape: in relay mode BOTH roles run a maintainer loop that keeps exactly one live relay connection — the local maintainer dials the relay, completes the Noise handshake, and publishes the ready session to the existing capacity-1 ready pool (the same pool direct mode feeds from inbound accepts); the remote keeps its existing redial loop (`REDIAL_INTERVAL` 2 s unchanged, D-05) now dialing the relay and re-running `KK` on each retry. The local listener stays bound for the process lifetime — it never dies (T6). Direct mode keeps its current shape entirely (remote dials local) with the XXpsk0 upgrade per connection. — **Reversibility:** costly — the core architecture decision answering RELY-03 (the only coherent shape under the locked both-dial-relay topology); internal pre-release change is possible but touches the M0/M1 session establishment path.

## Existing Code Insights

### Reusable Assets

- `src/pump.rs` — the bidirectional pump with Resettable/TCP-truth discipline; reused byte-for-byte (TRSP-01..05 stay valid through the relay hop).
- `src/session.rs` — the durable yamux layer (`SessionHandle`, `SessionStream`, `CountingIo`, drive task, heartbeat) — the ONLY change is the seam type (`TcpStream` → generic byte stream) plus where `CountingIo` sits; D-01..D-10 semantics stay locked.
- `src/hello.rs` — v1 hello codec discipline (parse-before-allocate chains); the pairing hello and any envelope framing follow the same shape.
- `src/policy.rs` + `src/config.rs` — SEC-01/SEC-02 validation (`args.validate()`), config resolution; relay bind validation already exists today.
- `src/relay.rs` — current stub: policy-validated bind + SIGINT hold; the splice loop replaces its accept arm.
- Locked Phase-1 constants: `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact) + `Noise_KK_25519_ChaChaPoly_BLAKE2s` (reconnect), u16-BE framing / 65535 MAXMSGLEN (yamux frame relationship noted in Phase-3 context).

### Established Patterns

- Exact-pinned deps (`=x.y.z`) and dev→main promotion at identical pins (D-08 precedent for snow).
- Grep/CI gate contracts for machine-checked invariants (EXAMPLE-LOCKSTEP, set_nodelay single call site) — the RELY-01 structural-dumbness gate reuses this pattern.
- Injectable timing/config membranes (SessionConfig, READY_WAIT/REDIAL_INTERVAL consts) for millisecond-scale fixtures; capacity-1 ready pool; single-owner drive tasks; one diagnostic line per rejection.

### Integration Points

- `src/main.rs` Role dispatch; `src/cli.rs` Role enum + LocalArgs/RemoteArgs/RelayArgs — new flags are additive (existing locked examples/help text untouched unless a new example is added deliberately).
- Local side: `local::run` ready-pool feeder (the relay maintainer is a new feeder; direct mode's inbound accept feeder stays).
- Remote side: `remote::run` redial loop dial target (direct host or relay address) + per-redial Noise upgrade.
- `session::accept_ready` / `session::establish` — the seam being generalized.
- Tests: `cli_surface.rs` (arg surface locks), `direct_m0.rs` + `mux_m1.rs` fixtures (need keyfile provisioning for encrypted-by-default), `security_policy.rs` (relay bind policy reuse).

### Specific Ideas

No operator-specific requirements — open to standard approaches, anchored by the industry references already in PROJECT.md: rathole's shared-secret transport config (token per service) informs direct-mode keyfiles; magic-wormhole's code-based pairing + PAKE informs the pairing/KDF contract; Tailscale's DERP dumb-relay informs the relay's splice-only data plane.

## Deferred Ideas

None from this discuss — the two explicit extension rails (QR display = OPS-11, multi-mapping = OPS-12) are already tracked as v1.x requirements in REQUIREMENTS.md and stay out of this phase.

### Decided autonomously

- [Relay data plane] Q: "How do the two NAT-ed ends meet through the relay?" → Selected: "both dial the relay; relay matches code hashes and byte-splices" — the UPNP/rendezvous alternative adds a whole subsystem; undo is cheap pre-release because the local/remote CLI surfaces are identical either way.
- [Relay data plane] Q: "One relay port or separate pairing/data ports?" → Selected: "one port, fixed-width pairing hello then raw splice" — adding a second port adds deployment surface with zero security gain; undo is a local accept-loop change.
- [Crypto envelope] Q: "Where do persisted static keyfiles live and how are they named?" → Selected: "XDG config dir keys/ subdir, deterministic short-hash names" — file layout only, re-creatable.
- [Pairing UX] Q: "Code format?" → Selected: "8 digits grouped 1234-5678" — display constant; the crypto layer only sees digests.
- [Abuse control] Q: "TTL/throttle constants?" → Selected: "15 min TTL, 4 pending/peer-IP, single-use on match, 10 conn/min/IP, constant-time failure feedback" — page-1 constants with the NIST-style properties REQUIREMENTS demands.
- [Reconnect] Q: "Redial rhythm in relay mode?" → Selected: "fixed REDIAL_INTERVAL 2 s, both roles, no backoff/jitter" — D-05 locked rhythm carried verbatim; changing it later is one constant.
- [Reconnect] Q: "Outage semantics for in-flight and new flows?" → Selected: "D-01 poison reset for in-flight, bounded READY_WAIT then clear-diagnostic reset for new accepts" — M0/M1 semantics reused unchanged (RELY-03's fail-fast already exists).
- [Relay dumbness gate] Q: "How is 'relay cannot decrypt or dial' enforced?" → Selected: "module-boundary isolation (relay subtree imports no crypto/tokio dial) + CI grep gate, consistent with existing machine-checked contracts" — the single-binary OPS-01 contract makes a separate-crate split a heavier hammer than the invariant needs.

### Claude's Discretion

The operator pre-authorized this phase to run fully autonomously (2026-12-02): every hard-to-reverse question above would normally have been asked with a recommendation — under this delegation the recommendations are adopted as recorded, and all product/UX-adjacent shapes (subcommand name `pair-code`, flag names, grouping decoration, message wording) are planner/executor discretion. Exact constant values and message wording are planner-tunable unless a bullet above locks them.
