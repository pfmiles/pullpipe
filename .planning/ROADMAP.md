# Roadmap: pullpipe

## Overview

pullpipe ships as one milestone, v0.1.0, across five sequential phases. Phase 1 stands up the Rust skeleton and a decision-producing yamux/snow spike that pins D4 and the Noise pattern constants; Phase 2 ships the product-defining core — transparent direct-mode forwarding with T1/T2/T3/T5 semantics; Phase 3 swaps the transport between listener and dialer for multiplexing, window flow control, and keepalive; Phase 4 layers the dumb relay, one-time-code pairing, end-to-end Noise encryption, and T6 reconnect without reworking earlier phases; Phase 5 adds the trust record (remote audit log), deploy templates, and the release/regression net. Dependency chain: pump/roles → mux → relay; pairing lands with crypto; heartbeat precedes reconnect.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3, ...): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [ ] **Phase 1: Scaffolding & Toolchain** - Rust skeleton, security-default CLI, and the yamux/snow spike that pins D4 + Noise pattern constants
- [ ] **Phase 2: Direct Mode (M0)** - Transparent local→remote forwarding with T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote resolution
- [ ] **Phase 3: Multiplexing & Concurrency (M1)** - yamux control+data streams, T4 window flow control, heartbeat/keepalive
- [ ] **Phase 4: Relay + Pairing + Crypto + Reconnect (M2)** - Keyless relay, XXpsk0/KK encryption, one-time-code pairing, T6 reconnect
- [ ] **Phase 5: Polish (M3)** - Remote JSONL audit log, service unit templates, static release binaries, regression + chaos net

## Phase Details

### Phase 1: Scaffolding & Toolchain

**Goal**: A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — three roles in one binary, loopback-default binding, privileged-port rejection, rathole-style musl-static release profile — plus a decision-producing spike that pins yamux for D4 and the Noise pattern constants before M1/M2 commit to them.
**Mode:** mvp
**Depends on**: Nothing (first phase)
**Requirements**: SEC-01, SEC-02, OPS-01, OPS-03
**Success Criteria** (what must be TRUE):
  1. `cargo build --release` (musl static target configured) produces a single small static binary from a release profile with `panic=abort`, `lto`, `strip` (OPS-03).
  2. The one binary dispatches all three roles (`local` / `remote` / `relay` via CLI), each with working `--help` and argument validation (OPS-01).
  3. Local binding hard-defaults to `127.0.0.1`; any non-loopback bind requires an explicit option and prints a warning (SEC-01).
  4. Starting with a privileged port (<1024) fails immediately at startup with a clear, actionable error (SEC-02).
  5. The decision-producing spike passes: yamux 0.14.1 maps half-close → FIN and reset → RST under a tokio glue task with explicit Configuration; snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` and the KK reconnect pattern — the results are recorded in PROJECT.md Key Decisions (D4 pinned, pattern constants fixed).

**Plans:** 4 plans
Plans:
**Wave 1**
- [ ] 01-01-PLAN.md — Walking skeleton: skeleton crate + one binary speaking the security-default CLI/config contract (tracer; OPS-01, SEC-01, SEC-02)

**Wave 2** *(blocked on Wave 1 completion)*
- [ ] 01-02-PLAN.md — Behavioral validation net: tests/cli_surface.rs + tests/security_policy.rs + tests/profile.rs (SEC-01, SEC-02, OPS-01, OPS-03)
- [ ] 01-03-PLAN.md — Release build matrix + 3-OS CI baseline + musl-static file-gated job (OPS-03, D-05, D-06)
- [ ] 01-04-PLAN.md — yamux/snow decision spike + SPIKE report + PROJECT.md Key Decisions pin (D4, Noise constants, D-07, D-08)

### Phase 2: Direct Mode (M0)

**Goal**: Users can transparently map a remote TCP service onto a local `127.0.0.1` port in direct mode with full TCP semantic fidelity — bidirectional pump, T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote-side per-dial resolution. The pump built here is reused unchanged by every later phase; the listener is decoupled from connection/tunnel lifetime and dial failures fail the local accept fast (T6 groundwork now, so reconnect never forces a restructure).
**Mode:** mvp
**Depends on**: Phase 1
**Requirements**: TRSP-01, TRSP-02, TRSP-03, TRSP-04, TRSP-05
**Success Criteria** (what must be TRUE):
  1. running local + remote in direct mode, connecting to `127.0.0.1:PORT` yields a bidirectional byte pipe to the remote target socket (TRSP-01).
  2. half-close propagates per direction: after a client shutdown(WR), the client still receives the server's remaining response bytes; one side's EOF never kills the reverse flow (TRSP-02).
  3. FIN and RST stay distinct: graceful close vs reset-by-peer produce observably different outcomes on the local side, proven by a socket2-forced-RST fixture (TRSP-03).
  4. TCP_NODELAY is set on every socket of every hop — per-accept sockets and per-dial sockets alike, never inherited — via one grep-checkable helper (TRSP-04).
  5. target address and DNS resolve on the remote side per dial: the dual-hosts test fixture shows the same target string resolving differently local vs remote; remote hosts-file/内网 DNS names work (TRSP-05) — and a failed remote dial closes the local accept fast while the listener keeps serving.

**Plans**: TBD

### Phase 3: Multiplexing & Concurrency (M1)

**Goal**: One durable physical connection between local and remote (a swap-in transport below the unchanged M0 APIs) carries a versioned control stream plus one data stream per accepted flow, with T4 stream-level window flow control and bounded buffers keeping memory finite, concurrent accepts, and a heartbeat the reconnect machinery later consumes.
**Mode:** mvp
**Depends on**: Phase 2
**Requirements**: MUX-01, MUX-02, MUX-03, MUX-04
**Success Criteria** (what must be TRUE):
  1. a single connection carries the stream-0 control channel (session metadata, mapping, heartbeat) plus one data stream per local accept, streams mutually isolated (MUX-01).
  2. a slow or stalled consumer on one stream neither grows memory without bound on either side nor stalls other streams (window flow control + bounded buffers) (MUX-02).
  3. several clients connect concurrently to the listener and every flow forwards independently and in isolation (MUX-03).
  4. an idle tunnel survives NAT silence and a silently dead peer is detected within a bounded time via heartbeat/keepalive (MUX-04).

**Plans**: TBD

### Phase 4: Relay + Pairing + Crypto + Reconnect (M2)

**Goal**: Both NAT-ed ends reach each other through the pullpipe relay as one product experience: pair with a one-time code, traffic end-to-end encrypted under per-tunnel session keys, the relay compile-time dumb (ciphertext + metadata only); the tunnel reconnects automatically on failure while the local listener never dies (T6); direct mode rides the same encrypted transport envelope by default.
**Mode:** mvp
**Depends on**: Phase 3
**Requirements**: CRYP-01, CRYP-02, CRYP-03, CRYP-04, RELY-01, RELY-02, RELY-03
**Success Criteria** (what must be TRUE):
  1. one-time-code pairing works end-to-end through the relay: single-use, TTL, throttled (NIST-style), MITM-safe, relay stores only the code's hash, feedback is constant-time (CRYP-02, RELY-02).
  2. all relayed traffic is end-to-end encrypted under per-tunnel session keys (`XXpsk0` first contact, `KK` reconnect on persisted statics); the relay holds no key material and is structurally — compile-time, CI-checked — incapable of decrypting or dialing (CRYP-01, CRYP-03, RELY-01).
  3. direct mode traffic is encrypted by default through the same transport envelope as relay mode, with 0600 static-key storage on both ends (CRYP-04, CRYP-03).
  4. tunnel failure: the local listener stays alive, tunnels rebuild automatically without re-pairing, in-flight/new flows fail fast with a clear error during outage and new flows work immediately after recovery (RELY-03); T1–T5 are re-verified through the relay hop.

**Plans**: TBD

### Phase 5: Polish (M3)

**Goal**: The trust record and deployment story that make pullpipe safe to expose at home: remote-side JSONL audit log, systemd/launchd unit templates for unprivileged running, final ~500 KiB static musl binaries, and a defensible evidence net — latency regression, soak/chaos tests, security review — proving the T1–T6 contract holds under failure and attack.
**Mode:** mvp
**Depends on**: Phase 4
**Requirements**: SEC-03, OPS-02
**Success Criteria** (what must be TRUE):
  1. the remote agent writes a JSONL audit record per flow: source, target, bytes, close reason (SEC-03).
  2. the systemd unit and launchd plist templates run the remote agent as an unprivileged user with hardening (restart-on-failure/KeepAlive) (OPS-02).
  3. cargo-zigbuild produces ~500 KiB static musl binaries per target architecture — the OPS-03 size target verified on the full codebase.
  4. the latency regression + soak/chaos suite passes (kill -9 peer, packet loss, NAT idle) with T1–T6 semantics still holding.
  5. the security review passes: protocol downgrade/rollback rejected, keyless-relay build check, pairing brute-force throttling effective, no secrets in logs or audit records.

**Plans**: TBD

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Scaffolding & Toolchain | TBD | Not started | - |
| 2. Direct Mode (M0) | TBD | Not started | - |
| 3. Multiplexing & Concurrency (M1) | TBD | Not started | - |
| 4. Relay + Pairing + Crypto + Reconnect (M2) | TBD | Not started | - |
| 5. Polish (M3) | TBD | Not started | - |
