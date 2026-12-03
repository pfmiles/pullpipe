# Roadmap: pullpipe

## Overview

pullpipe ships as one milestone, v0.1.0, across five sequential phases. Phase 1 stands up the Rust skeleton and a decision-producing yamux/snow spike that pins D4 and the Noise pattern constants; Phase 2 ships the product-defining core — transparent direct-mode forwarding with T1/T2/T3/T5 semantics; Phase 3 swaps the transport between listener and dialer for multiplexing, window flow control, and keepalive; Phase 4 layers the dumb relay, one-time-code pairing, end-to-end Noise encryption, and T6 reconnect without reworking earlier phases; Phase 5 adds the trust record (remote audit log), deploy templates, and the release/regression net. Dependency chain: pump/roles → mux → relay; pairing lands with crypto; heartbeat precedes reconnect.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3, ...): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Scaffolding & Toolchain** - Rust skeleton, security-default CLI, and the yamux/snow spike that pins D4 + Noise pattern constants (completed 2026-10-23)
- [x] **Phase 2: Direct Mode (M0)** - Transparent local→remote forwarding with T1 half-close, T2 FIN/RST, T3 NODELAY, T5 remote resolution (completed 2026-12-01)
- [x] **Phase 3: Multiplexing & Concurrency (M1)** - yamux control+data streams, T4 window flow control, heartbeat/keepalive (completed 2026-12-02)
- [x] **Phase 4: Relay + Pairing + Crypto + Reconnect (M2)** - Keyless relay, XXpsk0/KK encryption, one-time-code pairing, T6 reconnect (completed 2026-12-02)
- [x] **Phase 5: Polish (M3)** - Remote JSONL audit log, service unit templates, static release binaries, regression + chaos net (completed 2026-12-03)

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

**Plans:** 4/4 plans complete
Plans:
**Wave 1**
- [x] 01-01-PLAN.md — Walking skeleton: skeleton crate + one binary speaking the security-default CLI/config contract (tracer; OPS-01, SEC-01, SEC-02)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01-02-PLAN.md — Behavioral validation net: tests/cli_surface.rs + tests/security_policy.rs + tests/profile.rs (SEC-01, SEC-02, OPS-01, OPS-03)
- [x] 01-03-PLAN.md — Release build matrix + 3-OS CI baseline + musl-static file-gated job (OPS-03, D-05, D-06)
- [x] 01-04-PLAN.md — yamux/snow decision spike + SPIKE report + PROJECT.md Key Decisions pin (D4, Noise constants, D-07, D-08)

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

**Plans:** 3/3 planned (0 executed)
Plans:
**Wave 1**
- [x] 02-01-PLAN.md — Tracer: full direct-mode path end-to-end (Cargo deps gate, pump + hello + NODELAY/reset helpers, local serve loop + ready pool, remote redial loop + resolver seam, echo_pipe e2e) + pump_m0 T1/T2/T3 fixtures (TRSP-01..04)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 02-02-PLAN.md — D-03 one-way door: --dial-timeout CLI contract (checkpoint:decision) + spawn-level cli_surface extension (TRSP-03, TRSP-05)
- [x] 02-03-PLAN.md — direct_m0 failure/redial fixtures, TRSP-05 dual-hosts proof, D-03 in-process timeout bound, README classification note (TRSP-03, TRSP-05)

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

**Plans**: 03-01, 03-02, 03-03
- [x] 03-01-PLAN.md
- [x] 03-02-PLAN.md
- [x] 03-03-PLAN.md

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

**Plans**: 04-01, 04-02, 04-03, 04-04, 04-05 (5 plans, 0 executed)
Plans:
**Wave 1**
- [x] 04-01-PLAN.md — Envelope tracer: deps promoted at exact pins, Noise below yamux, session seam generalized, direct mode encrypted by default

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 04-02-PLAN.md — Dumb relay data plane: pairing registry, hash-only single-use splice, anti-abuse caps, RELY-01 structural + CI gates
- [x] 04-03-PLAN.md — Pairing-code CLI + keyfile hygiene: pair-code subcommand, --pair-code/--key-file/--no-encrypt, 0600 auto-gen keyfiles

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 04-04-PLAN.md — First contact + statics: XXpsk0 through the spliced relay, wrong-code legs, persisted statics + KK primitive

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 04-05-PLAN.md — Reconnect + phase gate: both-role maintainers, reconnect-without-repair, T1–T5 through the relay, full-suite regression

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

**Plans**: 5/5 plans complete
- [x] 05-01-PLAN.md
- [x] 05-02-PLAN.md
- [x] 05-03-PLAN.md
- [x] 05-04-PLAN.md
- [x] 05-05-PLAN.md

## Three-OS Topology Watch Items

Recorded 2026-10-21 by a pre-execution audit of all phase arrangements against D-05/D-06 (relay: cloud Linux x86_64 musl-static; daemon: corporate Mac arm64; client: home Windows 11 x64). Findings only — no requirement, decision, or locked string was found in conflict; these are inputs for the named phases' discuss/planning.

- **Phase 1 (recorded decision):** the SEC-02 privileged-port error copy was made platform-neutral before execution — `<1024` rejection stays a uniform cross-OS policy (Windows has no privileged-port concept, but identical behavior on all three machines beats OS drift); the hint names both platforms while the unprivileged "choose a port in 1024..=65535" remedy still leads.
- **Phase 2 (reachability note, no change):** direct-mode acceptance is fixture/CI-based — in the D-05 triangle the corp Mac cannot dial the NAT-ed home Win11, so direct mode is not exercisable on the real machines; real-machine traffic is the Phase 4 relay story. The pump→mux→relay order stays as-is (dependency-forced).
- **Phase 2 (fixture portability):** the dual-hosts fixture must not require editing the system hosts file (admin on the Windows runner; fragile everywhere) — prefer per-side target strings or an in-process resolution trick; every behavior test must stay green on all three CI OSes.
- **Phase 4 (key-file privacy wording):** CRYP-03's "0600 permissions" is a unix mode, and the client — a Windows box — is a static-keypair holder. Plan/implement it as 0600-class privacy (unix mode bits / Windows user-only ACL) with cfg-gated tests so Windows CI stays honest.
- **Phase 4/5 (relay run evidence):** the musl relay artifact is currently only `file`-verified, never executed. From Phase 4, CI should also *run* the musl binary (a minimal boot-and-exit smoke on ubuntu), since the relay is the Linux deployment mainline.
- **Phase 5 (release-artifact wording):** success criterion 3's "static musl binaries per target architecture" should read per-OS artifacts — musl-static relay, native Mach-O daemon, MSVC PE client; the ~500 KiB target applies to the musl artifact only (D-05: musl is Linux-only).
- **Phase 5 (chaos/regression environment):** `tc` netem and `kill -9` are Linux idioms; pin the soak/chaos suite to the ubuntu runner (or use process-level fault injection) rather than extending it across the 3-OS matrix.
- **Phase 5 discuss (open question — do not pre-decide):** OPS-02 covers systemd (relay/Linux) and launchd (daemon/macOS); there is no always-on story for the home Windows 11 client. Decide at Phase 5 discuss whether a Task Scheduler / service template enters v0.1.0 or is explicitly out of scope.

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Scaffolding & Toolchain | 4/4 | Complete    | 2026-10-23 |
| 2. Direct Mode (M0) | 3/3 | Complete    | 2026-12-01 |
| 3. Multiplexing & Concurrency (M1) | 3/3 | Complete    | 2026-12-02 |
| 4. Relay + Pairing + Crypto + Reconnect (M2) | 5/5 | Complete    | 2026-12-02 |
| 5. Polish (M3) | 5/5 | Complete    | 2026-12-03 |
