# Project Research Summary

**Project:** pullpipe
**Domain:** Transparent TCP port-forwarding / reverse tunneling CLI (Rust, single-user, no GUI)
**Researched:** 2026-10-20
**Confidence:** HIGH — with two MEDIUM residual areas (pairing-code UX mechanics, relay anti-abuse thresholds) flagged in Gaps.

## Executive Summary

pullpipe is a byte-transparent TCP forwarder that maps a remote machine's TCP server socket onto `127.0.0.1:PORT` on the local machine, in two topologies: direct (the remote agent dials the local machine) and relayed (both sides dial a dumb relay that splices ciphertext it cannot read). Research across four documents ([STACK.md](STACK.md), [FEATURES.md](FEATURES.md), [ARCHITECTURE.md](ARCHITECTURE.md), [PITFALLS.md](PITFALLS.md)) shows the domain has a settled canonical shape — the role split (bind/accept side vs. dial/exit side) is dictated by NAT reachability, every physical connection is initiated from behind NAT, and every serious tool converges on control-channel + data-path separation. The ecosystem also converged on failure modes: the features that separate a real forwarder from a demo (half-close, FIN-vs-RST, NODELAY, flow control) are exactly the T1–T6 checklist, and each has a documented production death trap.

The recommended approach, which the research validates against rathole/frp/chisel/bore/Tailscale-DERP and hardens with library history: build the transparency contract into the smallest possible core first — tokio 1.54's `copy_bidirectional` pump with per-direction shutdown, `TCP_NODELAY` on every socket of every hop, and FIN/RST error classification — then add yamux 0.14.1 multiplexing (single control stream + one data stream per accept, window-based flow control), then the Noise end-to-end envelope (`XXpsk0` first contact, `KK` reconnects on persisted statics) with one-time-code pairing, reconnect with a persistent listener, and a compile-time keyless relay. Every layer is chosen so later phases *extend* earlier ones rather than restructure them: M0's pump survives untouched into relay mode, the mux only replaces what sits between listener and dialer, and crypto wraps the tunnel leg once — not the streams — so it slots below the mux without touching M1.

Key risks and their mitigations: (1) the pairing handshake — the one-time code must authenticate the exchanged keys and must *never* be fed into the handshake as a low-entropy PSK (offline dictionary attack); the recommended shape is a random 256-bit psk carried out-of-band/QR into `XXpsk0`, with the human-facing code guarding relay registration under NIST-style throttling. (2) Unbounded buffering at the relay under slow consumers — per-stream windows (`WindowUpdateMode::OnRead`), bounded per-stream buffers, pending-accept caps, and relay connection caps make memory bounded by construction. (3) Silent auth bypass — chisel's CVE-2024-43798 (an ignored `AUTH` env var turned its server into an open MITM platform) is the cautionary tale; identity is validated at startup and the tool fails closed. (4) Mux configuration — adopt yamux with a history instead of hand-rolling (~7 years of FIN/window/reset-storm fixes), and set its Configuration explicitly rather than trusting defaults.

## Key Findings

### Recommended Stack

From [STACK.md](STACK.md) — all versions verified against the crates.io API and official repos on 2026-10-20.

**Core technologies:**
- **Rust 1.85+ / tokio 1.54.0** — one toolchain line covers every dependency's MSRV; `rt-multi-thread`, `net`, `io-util`, `time`, `macros`, `sync`, `signal`; `copy_bidirectional` is the M0 core.
- **yamux 0.14.1** — the maintained, spec'd, battle-tested mux (paritytech lineage); its frame model (per-stream id, data, FIN, RST, window updates) maps 1:1 onto the design's T1/T2/T4 framing requirements. 0.13.10+ fixes a frame-size DoS (GHSA-vxx9-2994-q338). Drive it directly with ~150 LOC of tokio glue — *not* `tokio-yamux` (CKB/tentacle surface) and never `libp2p-yamux` (pulls in the entire swarm framework).
- **snow 0.10.0** — the standard pure-Rust Noise implementation (rev 34, X25519 + ChaCha20-Poly1305 + BLAKE2s; psk-position support verified in its own param tests). Drive it directly with a ~100-line length-prefixed pump — *not* snowstorm (dormant since 2022, pins snow ^0.9, unbuildable against 0.10). Caveat: no formal audit (mitigation in Gaps).
- **clap 4.6.7 (derive)** — CLI; `clap_complete` for shell completions in M3. **tracing + tracing-subscriber (env-filter)** — one span per connection/stream (`stream_id` field); audit logging kept separate.
- **fast_qr 0.14.0** — QR rendering for pairing payloads; zero image dependencies (terminal Unicode + SVG). Non-blocking UX nicety, not a phase gate.

**Supporting:** tokio-util 0.7.20 (`LengthDelimitedCodec` for control framing + noise pump), anyhow (binary layer), thiserror (protocol error enums distinguishing Reset vs Io), backoff 0.4 (T6 reconnect, tokio feature — dormant but tiny; ~30 LOC hand-rolled alternative), directories 6.0 (0600 XDG state dir for the static keypair), data-encoding 2.11 (BASE32_NOPAD pairing codes), socket2 0.6 (test-only RST forcing via `SO_LINGER(0)`), serde/serde_json (M3 JSONL audit log + QR payload), tokio-test (dev). Build: cargo-zigbuild 0.23.4 musl static binaries (cross-rs as fallback only), cargo-nextest, tokio-console (dev). Release profile: `panic=abort`, `lto=true`, `codegen-units=1`, `strip=true` — the rathole-proven shape, ~500 KiB target.

**Pairing cryptography (the decisive design point):** `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` for first contact (statics exchanged and mutually authenticated under PSK-bound MACs — the QR scanner proves possession of the one-time secret *and* both sides learn each other's static keys), `Noise_KK_...` for reconnects (2 messages, mutual auth, fresh session keys per tunnel). The 32-byte random psk never crosses the wire; the relay routes on `pair_id` = truncated hash of the psk. NN (relay MACs trivially), XK (remote accepts relay-injected sessions), and IK/KK-for-first-contact (statics unknown before pairing) are all unfit — `XXpsk0` is the only standard pattern satisfying every requirement. Rejected: TLS/rustls (cannot express one-time-code pairing + persistent statics), hand-rolled crypto (total-compromise on any bug), async-std/smol base, unbounded channels for backpressure.

### Expected Features

From [FEATURES.md](FEATURES.md) — landscape mapped against rathole, bore, frp, chisel, ngrok, Tailscale, `ssh -L`.

**Must have (table stakes — mostly the T1–T6 checklist):**
- Transparent copy loop (accept → remote dial → concurrent bidirectional pump) — the core promise.
- Half-close propagated per direction (T1) — EOF-delimited request/response protocols (postgres, redis, HTTP streaming) live on this.
- FIN vs RST kept distinct (T2) — collapse them and truncated responses pass silently.
- `TCP_NODELAY` on both inner sockets (T3) — Nagle × delayed-ACK costs ~40 ms per round trip.
- Target address resolved on the remote side, per dial (T5) — `127.0.0.1:5432` must mean the *remote* machine.
- Stream-level flow control, bounded buffers (T4) — must-have, and it is the first real scaling bottleneck.
- Reconnect with a persistent local listener (T6) — in-flight flows fail fast during outages; new flows work immediately after recovery.
- Always-on encryption in relay mode; authenticated endpoint registration (= the pairing); heartbeat/keepalive.
- Loopback binding by default; one static binary covering all three roles; CLI `--help`; remote-side audit record.

**Should have (competitive — the three edges over the landscape):**
- **Nomadic exit:** the listener lives on the user's own machine (127.0.0.1) — every competitor lands the public port server-side; pullpipe inverts who dials vs who listens.
- **Dumb relay:** zero plaintext visibility by construction — ngrok sees plaintext at its edge, rathole defaults to unencrypted TCP; here a relay compromise is worth metadata + ciphertext only.
- **Zero-config one-time-code pairing** (optionally QR): no config files, no accounts, no tokens — the code/QR authenticates the key exchange.
- **One protocol, two topologies** (direct and relay are modes, not forks) and **one binary, three roles** with no key material ever copied onto the relay.

**Defer (v1.x after validation, per FEATURES' priority matrix):**
- QR rendering (P2 — nothing depends on it, cheap via fast_qr); multiple simultaneous mappings (P2 — design for N from day one, ship single-mapping if non-trivial); opt-in static config for repeat deployments (P2); systemd/launchd unit templates in-tree are M3, *not* deferred.
- **v2+:** QUIC transport (blueprint D4 evolution), UDP forwarding (D3 extension slot), remote unix-socket endpoint, guest access codes, multi-user/org features.
- **Anti-features (deliberately never):** HTTP vhosting/L7 rewriting (re-invents nginx, breaks byte transparency), dashboards/admin UIs, STUN hole-punching, multi-user ACLs, load balancing, plugin system (socks5/http_proxy), TLS-terminating edge, and invisible in-flight stream migration across reconnects (a "lying transport" — no product actually ships it; fast-fail is the honest design).

**Decisive dependencies:** pairing and encryption are co-dependent — encryption lands *with or before* pairing (pairing without encryption = ngrok's model; encryption without pairing = rathole's config files). Keepalive precedes reconnect (T6 consumes the heartbeat signal). Multiplexing precedes the relay (the relay splices muxed streams; M0 semantics are reused, not reworked). M0 is the prefix of everything. Audit logging belongs to the remote agent (only the dialing side knows source/target/bytes — this is what keeps the relay dumb).

### Architecture Approach

From [ARCHITECTURE.md](ARCHITECTURE.md) — the canonical shape and pullpipe's inversion of it. Every tool in the domain splits into the side that **binds/accepts** and the side that **dials/exits**, because a public side can never dial inbound into NAT. pullpipe deliberately inverts the canonical pairing: the *local* machine binds `127.0.0.1:PORT` and the *remote agent* is the exit node dialing the target — the listener migrates with the user (nomadic exit), and target address/dns resolution happens only in the remote dial path (T5). Relay mode is the Tailscale-DERP model: both sides dial the relay, which routes on opaque pair/stream metadata and holds no keys.

**Major components (one flat crate, one binary — role modules never import each other):**
1. `pump.rs` — the single home of TCP truth: bidirectional splice with per-direction half-close, FIN-vs-RST classification, `TCP_NODELAY`. All T1–T3 acceptance tests target this one module.
2. `local.rs` / `remote.rs` / `relay.rs` — peer roles. Local: listener, accept loop, stream registry, reconnect state (listener owned by process lifetime, not transport lifetime). Remote: outbound tunnel, per-flow target dial, join loops. Relay: pair-code table + ciphertext splice, structurally incapable of importing crypto-key or dialing code (compile-time dumbness, stronger than a comment).
3. `tunnel/` (`mod.rs` + `mux.rs` + `frames.rs`) — the contained M0→M1 transport swap: M0 uses it only for the raw connection, M1 adds mux + frames; listener/dialer/pump APIs stay stable.
4. `cli.rs` / `config.rs` — role dispatch, mapping table, bind policy (loopback default, privileged-port rejection at startup).
5. `audit.rs` — remote-side per-flow record (source, target, bytes, close reason) — M3.

**Patterns to follow:** per-accept stream task with `copy_bidirectional` (EOF shuts down only the counterpart write half — exactly T1); control channel + dialed-out data paths (no component ever dials inbound into NAT); exit-node resolution only at the dialing side; dumb relay routing by opaque metadata; FIN/RST as explicit mux frames; persistent listener + reconnectable tunnel + fail-fast flows with backoff and bore-style pending-accept expiry.

**Build-order dictum:** pump and roles *before* mux; relay is additive (pair table + frame splicing — windows are end-to-end and need no relay bookkeeping); crypto wraps the leg once, not the streams; M3 must not leak forward into M0–M2.

### Critical Pitfalls

From [PITFALLS.md](PITFALLS.md) — 13 phase-mapped pitfalls grounded in post-mortems, CVEs, and changelogs. Top five:

1. **First EOF treated as full close (T1)** — the #1 death point. Hand-rolled loops `break` on the first read-EOF and cut the still-flowing reverse direction; even mature stacks added half-close late (rust-yamux PR #38, smux `CloseWrite`, tailscale-rs/microsandbox proxy commits). *Avoid:* model each direction independently; `copy_bidirectional`'s EOF→shutdown-of-counterpart semantics is exactly right; at M1 the mux must map a local half-close to a FIN *flag*, never a stream close. One `CopyTask` module, re-verified at every phase boundary.
2. **Nagle × delayed-ACK stall (T3)** — ~40 ms/RTT on short request/response exchanges; never visible in bulk benchmarks, so it ships broken (rathole fixed it in v0.4.7; NVIDIA OpenShell shipped it as "high interactive latency"). Accepted sockets do **not** inherit listener NODELAY. *Avoid:* one `configure_tcp` helper called at *every* socket acquisition point (every accept, every dial, every hop), default-on with a per-mapping bulk-transfer opt-out; grep-checkable invariant.
3. **Unbounded buffering / missing backpressure (T4)** — slow consumer → OOM at the relay (streams × buffers × peers is the amplifier). Yamux's `WindowUpdateMode::OnReceive` historically did *not* backpressure (buffer grew to cap, then stream reset); `OnRead` does, with a documented deadlock contract that pullpipe safely satisfies because copy loops always drain reads concurrently. *Avoid:* every buffer bounded and attributable to a stream; closed-loop backpressure (window → copy loop → TCP receive window → client), drop only as an explicit last-resort policy; never unbounded `mpsc` between copy tasks.
4. **Mux frame-protocol mistakes (stream-id reuse, FIN/RST ambiguity, window semantics, interleaving)** — every hand-rolled "minimal mux" re-learns yamux/smux's entire history (reset storms on late frames, absolute-vs-additive initial-window interop breakage, HoL starvation of interactive streams). *Avoid:* adopt yamux 0.14.1 per D4, set Configuration explicitly (window mode, 256 KiB windows, 16 KiB frame cap, max streams, keepalive), version the control protocol in the hello from day one.
5. **Pairing-code and relay-trust failures** — short codes with unlimited tries fall in minutes; codes reused as low-entropy Noise PSKs enable offline dictionary attacks on captured handshakes; a relay that terminates or authenticates anything becomes a MITM (CVE-2024-43798: chisel server silently ignored its auth env var — CVSS 8.6). *Avoid:* ≥8-digit one-time codes with TTL (~10 min), hashed server-side storage, single-use enforcement, NIST 800-63B-style throttling with constant-time feedback; bind the code via channel-binding/PAKE — never PSK-feed it; relay stays compile-time keyless with caps (per-IP connection limits, max streams, handshake budgets, read timeouts).

Also carried into the phases: FIN/RST conflation (Pitfall 2 — distinct teardown enum; dial-refusal must close the local socket *fast*), Noise pattern/keys (6–7 — fresh ephemerals, never call trail semantics lenient, protocol name in prologue, key confirmation), reconnection races (9 — heartbeat as single liveness authority, session epochs, newest-wins at the relay, listener never dies), wrong-side resolution (11), binding/privilege (12 — hard `127.0.0.1` default, privileged ports fail early with actionable guidance), copy-loop robustness (13 — per-stream task isolation, throttled accept errors, drop guards).

## Implications for Roadmap

The phase skeleton is pre-decided (Phase 0 scaffold + M0/M1/M2/M3, single milestone v0.1.0) and the research **validates it unchanged** — every phase is positively reinforced by dependency analysis; no restructuring is proposed. Note that PITFALLS.md numbers M0–M3 as its "Phase 1–4"; the mapping here is Phase 0 = scaffold, Phase 1 = M0, Phase 2 = M1, Phase 3 = M2, Phase 4 = M3. What follows refines each phase's contents, reconciles the researchers' open questions into decisions, and flags what each phase must avoid.

### Phase 0: Scaffolding (project + stack pinning + transport spike)
**Rationale:** The two library-level unknowns — yamux's FIN/RST exposure through a tokio glue task, and snow 0.10's `XXpsk0` param handling — are integration risks that should be disproved *before* M1/M2 commit to them (Pitfall 5's "spike the mux choice and pin configuration" is literally a Phase 0 task). Stack versions are verified, but behavior is not.
**Delivers:** cargo project on tokio 1.54 with the rathole-style release profile; tracing with `env-filter`; clap role subcommands skeleton; `config.rs`; CI (cargo-nextest); a throwaway spike proving: yamux 0.14.1 half-close maps to FIN and reset to RST, `OnRead` windows behave with concurrent drains, and snow accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (assert the param string in a unit test). Result: pin D4 to yamux and record the Noise pattern decision in PROJECT.md.
**Uses:** tokio, yamux 0.14.1, snow 0.10.0, clap 4.6.7, tracing-subscriber.
**Addresses:** CLI/role shape, security-baseline defaults (loopback bind default, privileged-port startup validation, `SO_REUSEADDR` — Pitfall 12's scaffold half).
**Avoids:** Pitfall 5 (mux config left to defaults), Pitfall 6 (pattern-string typos — use constants), Pitfall 12 (privilege mistakes discovered at first deployment).
**Research flag:** small, self-contained spike; not a research phase — do it inside planning/execution.

### Phase 1: Direct mode — single-port transparent forwarding (M0), T1/T2/T3/T5
**Rationale:** The two deadliest bugs (T1 half-close, T3 Nagle) live in the core copy loop, so they are first, at minimum blast radius; every later phase reuses the pump unchanged. It is also the only phase that yields a usable tool before any mux/crypto complexity.
**Delivers:** `pump.rs` (bidirectional splice, per-direction shutdown, EOF-vs-RST-vs-timeout error classification); local listener + remote dialer with the inverted roles (local binds `127.0.0.1`, remote dials out); `configure_tcp` NODELAY at every accept/dial; per-dial remote-side resolution with a dual-meaning-hosts test fixture (T5's acceptance verbatim); one TCP per flow for this phase only; listener decoupled from connection lifecycle + fail-fast handling of dial failures and outage accepts (Pitfall 9's Phase 1 groundwork); lifecycle tests killing each side at every stage; socket2-forced RST tests (T2 divergence).
**Uses:** tokio `net`/`io-util`/`copy_bidirectional`; socket2 + tokio-test (dev).
**Addresses:** T1, T2, T3, T5 acceptance; loopback default; the "thing that forwards at all".
**Avoids:** Pitfalls 1, 2, 3, 11, 13; groundwork for 9 and 12. **T5 lands here** (resolution belongs to the remote dial path from day one, by construction) — not deferred to M2; a Phase 3 regression re-verifies it through the relay hop (PITFALLS #11).
**Research flag:** none — `copy_bidirectional` semantics are documented and battle-tested; standard pattern.

### Phase 2: Multiplexing + concurrency + flow control (M1), T4
**Rationale:** The relay splices multiplexed streams, and the frame format is where stream_id/FIN/RST/windows live — so the mux must exist before M2 and is a pure transport swap between listener and dialer (M0 logic untouched). Per-flow TCP handshake churn is the second scaling bottleneck; the mux also protects NAT mappings.
**Delivers:** `tunnel/mux.rs` glue over yamux (~150 LOC: `poll_` family driven by one task, mpsc stream registry); `tunnel/frames.rs`; stream-0 control channel (heartbeat, flow-open, mapping table) with an explicit wire version; FIN→FIN / RST→RST adapter; explicit yamux `Configuration` (default `OnRead` mode, 256 KiB receive windows, 16 KiB frame cap, max 256 streams, keepalive pings); concurrent accepts; pending-accept cap (bore-style ~10 s expiry); T4 acceptance test (stalled far reader → bounded memory, deadlock-free); mixed-traffic interleaving test; keepalive heartbeat (the signal T6 later consumes).
**Uses:** yamux 0.14.1 directly — **not** hand-rolled (Pitfall 5's history), not tokio-yamux, not libp2p-yamux (see Key Findings).
**Addresses:** T4, multiplexing, heartbeat (prerequisite of T6); sets the relay's DoS surface bounds.
**Avoids:** Pitfalls 4 (unbounded buffers), 5 (mux semantics), and pre-hardens 10 (stream/limits caps). Re-verify Pitfall 1: half-close must survive the FIN-flag mapping.
**Research flag:** none — yamux's configuration surface is documented and Phase 0's spike has already proven the integration path.

### Phase 3: Relay + pairing + encryption + reconnect (M2), T6 — and *always-on crypto*
**Rationale:** Pairing and encryption are co-dependent and must land as one unit (pairing without crypto = ngrok's trust-the-middle model; crypto without pairing = rathole's config files). T6 needs Phase 2's heartbeat. The relay is additive — pair table + frame splicing — requiring only frames and pump, never the dialer, so M2 extends rather than restructures M1.
**Delivers:** `relay.rs` pair table over opaque routing IDs with leg splice, idle expiry, concurrent-leg caps, and **compile-time absence of crypto-key code paths** (CI check that relay builds contain no private-key APIs); snow transport pump (length-prefixed handshake, then CipherState loop) with `XXpsk0` first contact and `KK` reconnects on persisted statics, protocol name/version in the prologue, fresh ephemerals and per-tunnel session keys, key confirmation; `keygen` subcommand + 0600 static-key storage + trust-on-first-use pinning; one-time-code pairing end-to-end (≥8 digits, TTL ~10 min, server-side hash only, single-use, per-code + per-IP throttling, constant-time feedback, no codes in logs; QR via fast_qr as opportunistic add — it gates nothing); reconnect per T6 (heartbeat timeout authority, exponential backoff + jitter, session epoch, newest-wins eviction at the relay, listener owned by the process and never restarted, in-flight streams RST-fast — no migration); dial-failure fast-close of accepted local sockets; **the crypto envelope applied to both relay legs and the direct-mode leg** — one transport for both topologies, resolving always-on crypto *at M2 rather than later*.
**Uses:** snow 0.10.0 (never snowstorm), backoff, directories, data-encoding (BASE32 codes), fast_qr, serde for the QR/pairing payload.
**Addresses:** T6, pairing, end-to-end encryption, dumb-relay property, relay anti-abuse; regression re-verifies T1–T3 through the relay hop and T5 on the agent side.
**Avoids:** Pitfalls 6, 7, 8, 9, 10. Wait — on snow, `XXpsk0`'s psk is the *random 256-bit* secret carried out-of-band/QR, never the human code (Pitfall 6/8's explicit constraint); handshake failure = fail-closed connection deny, counted and rate-limited.
**Research flag:** **YES — the one genuine research/design phase.** The typed-code pairing data flow (a QR can carry a 256-bit psk trivially; a typed code cannot, and must bind via channel-binding/PAKE instead — exactly which mechanics, see Gaps #1) and concrete relay abuse thresholds (#2) need planning-time prototyping, not just implementation.

### Phase 4: Polish (M3) — audit log, CLI, service units, release hardening
**Rationale:** Everything here depends on real end-to-end topologies that only exist after M2 (audit logs need the remote dial layer; service templates need the full binary). It must also *not* leak forward — audit-logging and service-file temptations during M0–M2 are explicitly deferred to keep earlier phases razor-sharp.
**Delivers:** remote-side JSONL audit log (`serde/serde_json` — one object per flow: source, target, bytes, close-reason, duration); CLI help/completions/validation polish; systemd unit (`Restart=on-failure`, `After=network-online.target`, `AmbientCapabilities=CAP_NET_BIND_SERVICE`, `NoNewPrivileges`, `ProtectSystem`) + launchd plist (`KeepAlive`) templates; cargo-zigbuild musl static builds per arch (~500 KiB target); latency regression test (redis-PING-style) in CI for Pitfall 3; soak/chaos tests (kill -9 peer, `tc` loss, simulated NAT idle) for Pitfalls 9/13; security review pass (downgrade/rollback tests, keyless-relay build check, brute-force/throttle tests against the relay, log redaction audit, git-history key scan).
**Uses:** serde_json, clap_complete, cargo-zigbuild, tokio-console.
**Addresses:** audit log, privileged-port UX, packaging/installation story, the "safe to expose at home" trust record.
**Avoids:** completes Pitfall 12; provides the phase-boundary regression net for Pitfalls 1–3, 4, 8, 9.
**Research flag:** none — systemd/launchd hardening and musl packaging are standard, well-documented patterns.

### Phase Ordering Rationale

- **M0 first because T1–T3 are the product** (Core Value): the two classic death points live in the first shippable slice; fixing transparency once in the pump fixes it everywhere.
- **Mux before relay:** the relay routes on mux headers; windows are end-to-end between local/remote, so the relay needs only frames + pump — M2 is additive, never a fork.
- **Pairing ships with crypto, crypto slots into the leg:** co-dependency from FEATURES; per-tunnel session keys wrap one envelope below the mux, orthogonal to M1's stream logic — no rework of frames in M2.
- **T5 in Phase 1 with a Phase 3 regression:** resolution belongs to the remote dial path by construction from day one (Pitfall 11); re-verify agent-side dialing through the relay.
- **T6 groundwork in Phase 1 (listener/process decoupling, fast-fail accepts)** prevents a painful M2 restructure; the full reconnect machinery needs the Phase 2 heartbeat.
- **Always-on crypto resolved at M2, not later:** M0/M1 ship plaintext *only* with a loud startup warning and trusted-LAN positioning; at M2 one transport envelope covers direct and relay. Residual user decision in Gaps #5.
- **M3 last and anti-leak:** every deferred polish item has a documented trigger; none gate v0.1.0.

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 3 (M2):** pairing-cryptography mechanics beyond the handshake pattern (typed-code channel binding vs QR-carried psk — Gaps #1) and relay anti-abuse threshold tuning (Gaps #2); snow's audit caveat deserves an explicit threat-model note in the phase spec.
- **Phase 0:** not a full research phase, but the yamux/snow spike is a *decision-producing* task (D4 pinning, pattern constants) — run it before M1 planning is finalized.

Phases with standard patterns (skip research-phase):
- **Phase 1 (M0):** `copy_bidirectional`/half-close/NODELAY semantics are documented and cross-verified by four independent references.
- **Phase 2 (M1):** yamux configuration is in its changelog/docs and Phase 0's spike proves the glue; the window-mode deadlock contract is understood and satisfied by design.
- **Phase 4 (M3):** systemd/launchd hardening, musl static builds, and audit-log schemas are established patterns.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Every version pinned and verified against the crates.io API + official repos on 2026-10-20 (planning day); rathole's real-world stack corroborates. Caveat: snow lacks a formal audit (wire protocol itself is the widely analyzed Noise rev 34). |
| Features | HIGH | Four OSS tools verified by fetched READMEs; ngrok/Tailscale columns are MEDIUM (doc hosts block non-browser fetches) but corroborated by the blueprint's industry-reference section and no roadmap decision depends on them. |
| Architecture | HIGH | Structures of frp/rathole/chisel/bore grounded in their repos/docs; the one MEDIUM flag (Rust mux library choice) is resolved to yamux 0.14.1 by STACK's verification — treat as decided. |
| Pitfalls | HIGH | Post-mortems, CVE records, and library changelogs; each pitfall mapped to a phase and a test. |

**Overall confidence: HIGH** — the skeleton, stack, and phase contents are ready to hand to the roadmapper; the only genuinely open items are the two pairing-adjacent UX/ops decisions in Gaps.

### Gaps to Address

- **Typed-code vs QR pairing UX mechanics (open design question):** STACK's `XXpsk0` design has the QR carry the 256-bit random psk (+ relay endpoint + pair_id) — trivial for a QR, but a *typed* code cannot carry 256 bits of entropy and must never be PSK-fed (offline dictionary attack). Unresolved: what exactly the typed code authenticates when no QR channel exists — (a) code guards relay registration only while an out-of-band path ships the psk, or (b) typed code drives a PAKE/channel-bound key exchange. **Handle in Phase 3 planning:** prototype both flows, decide one, and keep `--quiet` pairing output + log redaction in either case. QR itself can land at M2 or v1.x (nothing depends on it).
- **Relay anti-abuse rate limiting (open thresholds):** NIST 800-63B-style rules are specified (per-code failed-attempt caps, per-IP cooldown, single-use + TTL, constant-time feedback) but concrete numbers are a tuning judgment. **Handle:** adjustable defaults documented in the Phase 3 spec; stress-tested in Phase 4; pair-table persistence (in-memory-only recommended for simplicity and safety) decided in Phase 3 planning.
- **Multi-mapping at launch vs v1.x (user decision):** FEATURES ranks it P2 (trigger: needing >1 service regularly). **Recommendation:** design the mapping table, control-plane mapping message, and stream registry for N mappings from Phase 1 (a config-only enlargement later), but verify whether it falls out for free at M1; if it is not free, ship single-mapping at v0.1.0 and multi-mapping as the first v1.x item.
- **snow's missing formal audit (residual risk, accepted):** mitigation is structural — minimal ~100-line integration surface, prologue version binding, param-string asserts, downgrade/rollback tests in Phase 4, and optionally a third-party review of the ~100-line pump; document as an accepted residual in the security baseline.
- **Always-on crypto for direct mode (user decision at M2):** research resolves it to M2 via the single transport envelope (direct + relay share the Noise wrapper); M0/M1 plaintext is acceptable only with a loud startup warning. **Residual:** whether to keep an explicit opt-in plaintext flag for trusted-LAN use after M2 (recommend: yes, but flagged and warned — never a silent downgrade).
- **Blocked doc fetches (ngrok/Tailscale):** those FEATURES columns rest on doc indexes + blueprint corroboration (MEDIUM). No roadmap impact; noted for honesty.
- **Version-pin freshness:** all crates verified 2026-10-20; re-verify at first implementation and again at release; yamux must remain ≥0.13.10 (DoS fix) and snowstorm must stay excluded.

## Sources

### Primary (HIGH confidence)
Aggregated from the four research files' source lists — official docs, repos, specs, and records fetched/verified 2026-10-20:
- crates.io API — version verification for the entire pinned stack (tokio 1.54.0, yamux 0.14.1, snow 0.10.0, clap 4.6.7, tracing 0.1.44/tracing-subscriber 0.3.23, fast_qr 0.14.0, all supporting crates)
- paritytech/yamux CHANGELOG + hashicorp yamux spec — FIN/RST/window semantics, 0.13.10 DoS fix (GHSA-vxx9-2994-q338), interop history 0.5→0.8
- mcginty/snow README + params source; Noise Protocol spec rev 34 — pattern semantics (§14 zeros-key attack, PSK entropy rule) for the XXpsk0/KK decision
- tokio docs — `copy_bidirectional` EOF/error contract, `set_nodelay`, shutdown semantics
- rathole — README, Cargo.toml, `src/protocol.rs`, out-of-scope doc (NODELAY default v0.4.7, heartbeat/retry defaults, control-channel vocabulary, release profile)
- frp — README + issues #4992/#5391 (half-close `CloseWrite`, tcpMux lifecycle bugs)
- chisel — README + changelog (half-close propagation, dial-timeout fast-fail, reconnect backoff, keepalive ping timeout)
- bore — README (control/Hello handshake, UUID streams, 10 s pending-accept cap, no traffic encryption, ~400-LOC async core)
- Tailscale security page + DERP reference (dumb-relay precedent); OpenSSH ssh(1) man (`-L` remote resolution)
- NIST SP 800-63B (verifier throttling); CVE-2024-43798 record (chisel auth bypass, CVSS 8.6); Teleport PR #62531 (stale reverse-tunnel eviction); NVIDIA OpenShell issue #9/PR #2220 (NODELAY latency)
- systemd.exec / capabilities(7) (privileged-port capability model); smux stream.go (CloseWrite, blocking-write backpressure)

### Secondary (MEDIUM confidence)
- ngrok agent documentation — host blocks non-browser fetches; platform facts from doc index + long-established architecture
- Tailscale docs concept pages (DERP servers / encryption) — fetch blocked; corroborated by blueprint industry-reference section
- frp docs site (go-frp.org) + practitioner write-up on resolution pitfalls (aliyun article) — community corroboration of T5
- Stack Overflow 47976215 (NODELAY not inherited through accept) — community consensus; Stuart Cheshire "It's the Latency, Stupid" (1996) — canonical but dated analysis
- tailscale-rs commit ca99cd1, microsandbox PR #1181 — real-world half-close-propagation fixes in proxy stacks

### Tertiary (LOW confidence)
- None — no roadmap decision currently rests on single-source or inferred evidence.

---

*Research completed: 2026-10-20*
*Ready for roadmap: yes*