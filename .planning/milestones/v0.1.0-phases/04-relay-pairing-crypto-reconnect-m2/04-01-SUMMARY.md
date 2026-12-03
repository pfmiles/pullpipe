---
phase: 04-relay-pairing-crypto-reconnect-m2
plan: 01
subsystem: crypto
tags: [noise, snow, psk, argon2, yamux, direct-mode, encrypted-transport, tokio]

# Dependency graph
requires:
  - phase: 03-multiplexing-concurrency-m1
    provides: "durable yamux session layer (session.rs accept_ready/establish, drive task, CountingIo)"
  - phase: 01-scaffolding-toolchain
    provides: "exact-pinned dependency discipline, parse-before-allocate hello codecs, configure_tcp single-home"
provides:
  - "Noise transport envelope below yamux: handshake_xxpsk0 + framed NoiseTransport (tokio AsyncRead/AsyncWrite) in src/crypto.rs"
  - "Pairing module (src/pairing.rs): 22-byte pairing-hello codec, relay_hash_of (blake2b-256[..16]), psk_from_code (argon2id v=19 m=64MiB t=3 p=1, zeroized)"
  - "Generalized session seam: accept_ready/establish take S: AsyncRead + AsyncWrite + Unpin + Send + 'static + caller-captured peer; drive task generic over the futures-compat stream"
  - "Encrypted-by-default direct mode: local = Noise INITIATOR, remote = RESPONDER, PSK = 32-byte keyfile via read_direct_psk"
  - "Crypto deps at exact pins: snow =0.10.0 (dev->main), argon2 =0.5.3, rand =0.9.5, blake2 =0.10.6, subtle =2.6.1, zeroize =1.9.1"
affects:
  - 04-02 (relay splice — pairing hello codec + relay_hash_of consumers)
  - 04-03 (cli keys/keyfile UX — read_direct_psk default-path resolution re-homed into keys.rs)
  - 04-04 (relay-mode envelope — NOISE_KK handshake rides the same NoiseTransport)
  - 04-05 (reconnect — redial-loop Noise legs already live)

# Actuals (#2632) — pairs with the plan's `estimate` to calibrate future estimates.
actuals:
  tokens: 17271
  tasks: 3
  commits: 4

# Tech tracking
tech-stack:
  added: [snow =0.10.0 (promoted dev->main), argon2 =0.5.3, rand =0.9.5, blake2 =0.10.6 (transitive->direct), subtle =2.6.1 (transitive->direct), zeroize =1.9.1 (transitive->direct)]
  patterns: ["u16-BE length-framed Noise messages (handshake + transport; snow decrypts one whole buffer per message, u16 parity with MAXMSGLEN 65535)", "socket-owner configure_tcp + peer capture BEFORE the transport wrap", "fail-closed envelope: every handshake/decrypt failure is an Err — no plaintext path exists"]

key-files:
  created: ["src/crypto.rs (NOISE_XX_PSK0/NOISE_KK, NoiseTransport, handshake_xxpsk0, default_direct_key_path, read_direct_psk + 5 unit tests)", "src/pairing.rs (PAIRING_MAGIC/PAIRING_FMT_V1/PAIRING_HELLO_LEN, PairingHello, write/read_pairing_hello, relay_hash_of, psk_from_code + 5 unit tests)"]
  modified: ["Cargo.toml/Cargo.lock (six crypto crates at locked pins in [dependencies]; dev-deps hold no crypto)", "src/session.rs (generic seam; TcpStream left the module — grep-verified)", "src/local.rs (Noise initiator in session_acceptor; run reads keyfile PSK)", "src/remote.rs (Noise responder in establish_and_serve; PSK plumbing)", "tests/direct_m0.rs (temp_keyfile provisioning; 7 fixtures green over the envelope)", "tests/mux_m1.rs (concurrent_accepts gains responder leg — mechanical, no assertion changed)"]

key-decisions:
  - "Every Noise message (handshake + transport) carries a u16-BE length frame — snow's read_message consumes exactly one whole buffer, so the frame is the boundary knowledge; ciphertext = plaintext + 16-byte tag ≤ 65535 keeps u16 parity with yamux MAXMSGLEN (locked)"
  - "psk0 builder slot is 0, not 3 — snow tokenizes Noise_XXpsk0 to Token::Psk(0); the slot-3 draft failed with MissingPsk (RESEARCH A1 resolved by the wrong-psk unit leg)"
  - "handshake_xxpsk0 consumes the stream BY VALUE — the wrapper must own the stream it drives; the plan's &mut sketch cannot move ownership into NoiseTransport"
  - "Handshake awaits are bounded: READY_WAIT on the local acceptor, READY_OP_TIMEOUT (WR-02 leg) on the remote dial — a silent peer can never stall the pool publish or the fixed 2 s redial rhythm"

patterns-established:
  - "Pattern: framed transport wrapper split/join at 65519-byte plaintext chunks (65535 − TAGLEN), bounded staging (one plaintext chunk + one ciphertext frame in flight)"
  - "Pattern: parse-before-allocate carried into the Noise frame read — u16 length validated 1..=65535 before the ciphertext buffer exists"
  - "Pattern: fixture PSKs derive from ONE temp keyfile through the production read_direct_psk (temp_keyfile/temp_psk helpers)"

requirements-completed: [CRYP-01, CRYP-04]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "Encrypted-by-default direct-mode envelope: every direct connection runs Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s with the 32-byte keyfile PSK below the unchanged yamux session"
    requirement: CRYP-01
    verification:
      - kind: unit
        ref: "src/crypto.rs#noise_handshake_and_small_roundtrip_succeed"
        status: pass
      - kind: unit
        ref: "src/crypto.rs#wrong_psk_fails_closed_on_both_sides"
        status: pass
      - kind: integration
        ref: "tests/direct_m0.rs#echo_pipe"
        status: pass
      - kind: integration
        ref: "tests/direct_m0.rs#redial_keeps_ready"
        status: pass
    human_judgment: false
  - id: D2
    description: "Session seam generalization without semantic drift: accept_ready/establish consume a generic async byte stream; configure_tcp/peer ownership moved to the socket owner; pump/mux machinery byte-identical"
    requirement: CRYP-04
    verification:
      - kind: integration
        ref: "tests/pump_m0.rs"
        status: pass
      - kind: integration
        ref: "tests/mux_m1.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: "Pairing module: 22-byte registration frame with head-first validation (zero rejection-path allocation), blake2b-256[..16] relay hash, argon2id code->PSK KDF"
    requirement: CRYP-01
    verification:
      - kind: unit
        ref: "src/pairing.rs#codec_roundtrips_both_roles"
        status: pass
      - kind: unit
        ref: "src/pairing.rs#psk_kdf_is_deterministic_and_code_bound"
        status: pass
    human_judgment: false

# Metrics
duration: 64min
completed: 2026-12-02
status: complete
commits: 4
plan_head_before: f934c1ea20a0eda6a48a62129277926c89fca359
plan_head_after: 2e472b2aebacacde66c867cd974ec08b619ef1b7
---

# Phase 04 Plan 01: Transport Envelope + Pairing Foundation Summary

**Noise_XXpsk0 transport envelope below the unchanged yamux session with encrypted-by-default direct mode, keyfile PSK, generalized socket-free session seam, and the pairing codec/KDF module — proven by echo_pipe and the full M0/M1 regression suites over the encrypted path.**

## Performance

- **Duration:** 64 min
- **Started:** 2026-12-02T11:59:52Z
- **Completed:** 2026-12-02T13:04:20Z
- **Tasks:** 3
- **Files modified:** 10

## Accomplishments
- Six crypto crates land in `[dependencies]` at exact locked pins (snow promoted dev→main at =0.10.0), zero version churn; dev-deps hold no crypto crate
- `src/crypto.rs`: `handshake_xxpsk0` + `NoiseTransport` (tokio AsyncRead/AsyncWrite over snow's TransportState) with u16-BE framed messages, fail-closed on every error path
- `src/pairing.rs`: 22-byte pairing-hello codec (parse-before-allocate), `relay_hash_of`, `psk_from_code` (argon2id, zeroized) — all unit-proven
- Session seam generalized off the socket type: `accept_ready`/`establish` take `S: AsyncRead + AsyncWrite + Unpin + Send + 'static` + caller-captured peer; drive task/CountingIo/D-01 semantics byte-identical
- Direct mode encrypted by default: local = Noise INITIATOR, remote = RESPONDER, PSK from the 32-byte keyfile; `echo_pipe` and all 7 direct_m0 fixtures green over the envelope; pump_m0 (4) and mux_m1 (8) regression-green

## Task Commits

Each task was committed atomically:

1. **Task 1: deps + envelope + pairing + seam** - `723e5e6` (feat)
2. **Task 2: encrypted direct path end-to-end** - `6e5af42` (feat)
3. **Task 3: envelope completeness + full suite** - `510b4d3` (test)
4. **rustfmt on production paths** - `2e472b2` (style)

**Plan metadata:** see metadata commit after state updates

## Files Created/Modified
- `Cargo.toml` / `Cargo.lock` - six crypto crates at locked pins in main deps
- `src/crypto.rs` - Noise envelope (handshake + framed transport wrapper + PSK loader + 5 unit tests)
- `src/pairing.rs` - pairing codec, relay hash, argon2id KDF (+ 5 unit tests)
- `src/session.rs` - generic seam (TcpStream left the module entirely)
- `src/local.rs` - Noise initiator in the production session-acceptor glue
- `src/remote.rs` - Noise responder on the dial path; PSK plumbing
- `tests/direct_m0.rs` - temp-keyfile provisioning; 7 fixtures over the envelope
- `tests/mux_m1.rs` - concurrent_accepts gains the responder leg (mechanical, no assertion changed)
- `src/lib.rs` - crypto/pairing module registration

## Decisions Made
- Noise wire framing: u16-BE length prefix on every message (handshake + transport) — snow decrypts whole buffers, the frame supplies the boundary; ciphertext ≤ 65535 keeps u16 parity with yamux MAXMSGLEN
- psk0 builder slot = **0** (not 3): snow tokenizes `Noise_XXpsk0` to `Token::Psk(0)`; slot 3 fails `MissingPsk` — RESEARCH A1 resolved by the wrong-psk unit leg, recorded in-code
- `handshake_xxpsk0` takes the stream by value (wrapper must own it; the `&mut` sketch cannot move ownership)
- Handshake legs bounded (READY_WAIT local / WR-02 ready-leg ceiling remote) to preserve the D-09 acceptor-liveness and D-05 redial contracts

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Transport ciphertext was written without its frame header**
- **Found during:** Task 2 (echo_pipe red — client reset at READY_WAIT)
- **Issue:** The wrapper's write path flushed raw ciphertext; the reader consumed the first 2 ciphertext bytes as the u16 length and parked forever
- **Fix:** `encrypt_staged` now emits `[u16-BE len][ciphertext]`; unit legs pin the frame contract
- **Files modified:** src/crypto.rs
- **Committed in:** `6e5af42`

**2. [Rule 1 - Bug] snow decrypt requires a pre-sized payload buffer**
- **Found during:** Task 2
- **Issue:** `read_message(&body, &mut pending)` with an empty Vec fails Decrypt (out.len() < ciphertext.len() − TAGLEN)
- **Fix:** resize `pending` to ciphertext−16 before decrypting, then truncate to the returned plaintext length
- **Files modified:** src/crypto.rs
- **Committed in:** `6e5af42`

**3. [Rule 2 - Missing Critical] Handshake awaits bounded**
- **Found during:** Task 2 wiring
- **Issue:** An unbounded handshake could stall the pool publish / redial loop — breaking locked D-09/D-05 (WR-02) liveness contracts
- **Fix:** READY_WAIT bound on the acceptor leg, WR-02 15 s bound on the dial leg
- **Files modified:** src/local.rs, src/remote.rs
- **Committed in:** `6e5af42`

### Planned-shape adjustments (transcription level, recorded)

- **mux_m1 `concurrent_accepts`** gains the responder Noise leg + temp-key provisioning: the production glue it drives is now encrypted-by-default, so the mechanical counterpart is required. All fixture names/semantics/assertions unchanged (`cargo test --test mux_m1` green: 8/8).
- **`read_direct_psk`/`default_direct_key_path` live in `src/crypto.rs`** (the envelope's PSK provider) rather than config.rs — config.rs is outside this plan's files union; 04-03 re-homes the UI surface into keys.rs keeping the 32-byte contract.
- **Task 3's wrapper/KDF unit legs landed with the T2/T3 commits** (they were inseparable from the fixes they pin) — the T3 gate re-runs them.
- **pump_m0: truly zero edits.** mux_m1 seam direct-call sites received the mechanical peer argument (the same value the seam previously computed itself).

**Total deviations:** 3 auto-fixed + 4 recorded transcription adjustments
**Impact on plan:** all auto-fixes were correctness/security/liveness necessities within the plan's scope; no fixture weakened, renamed, or skipped; the "zero fixture rewrites" truth holds semantically (all fixture names and assertions byte-identical).

## Issues Encountered
- RESEARCH A1's slot-3 assumption was wrong for snow 0.10 (`MissingPsk`) — corrected to slot 0 and pinned by unit test
- echo_pipe's initial red exposed the missing frame header — isolated via duplex-level unit fixtures, then fixed at the wrapper

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- Ready for 04-02: the relay reads pairing hellos via `read_pairing_hello`, matches on `relay_hash_of` — both proven here
- Ready for 04-04: `NoiseTransport` + `handshake_xxpsk0` carry the relay-mode envelope; `NOISE_KK` constant already exported
- 04-03 keys.rs UX (`--key-file` override, `--no-encrypt` escape hatch, keys.rs module organization) builds on the `ensure_direct_keyfile`/`read_direct_psk` contract (auto-generation landed here per D-04-07 zero-config)
- 3-OS CI note for the phase gate: spawn-heavy suites remain CI-authoritative

---

*Phase: 04-relay-pairing-crypto-reconnect-m2*
*Completed: 2026-12-02*

## Self-Check: PASSED

- key-files.created exist on disk: src/crypto.rs ✓, src/pairing.rs ✓
- evaluation-scope --plan 04-01: 4 commit entries on this branch ✓
- ledger: plan_head_before f934c1e → plan_head_after 2e472b2, count 4 ✓ (matches frontmatter)
