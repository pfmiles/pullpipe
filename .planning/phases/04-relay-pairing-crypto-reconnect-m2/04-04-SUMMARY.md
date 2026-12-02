---
phase: 04-relay-pairing-crypto-reconnect-m2
plan: 04
subsystem: crypto
tags: [xxpsk0, kk, statics, relay-splice, first-contact, e2e, noise]

# Dependency graph
requires:
  - phase: 04-relay-pairing-crypto-reconnect-m2
    plan: 01
    provides: "XXpsk0 envelope + framed NoiseTransport + pairing codec/KDF"
  - phase: 04-relay-pairing-crypto-reconnect-m2
    plan: 02
    provides: "spliced relay data plane (serve_relay + RelayConfig)"
  - phase: 04-relay-pairing-crypto-reconnect-m2
    plan: 03
    provides: "--pair-code surface, keys module, EnvelopeKey/NoopTransport"
provides:
  - "--relay surface on the local role (CLI + TOML, D-01 precedence) — both-dial topology entry"
  - "local attach_relay_once: dial relay → pairing hello (LOCAL, flushed before the first Noise byte — Pitfall 5) → XXpsk0 INITIATOR on the argon2id PSK → session over the splice"
  - "remote relay-mode branch: hello (REMOTE, same hash) + XXpsk0 RESPONDER — one role rule in both modes"
  - "FirstContact return shape {transport, own_secret, own_public, peer_static} — statics captured before transport mode"
  - "handshake_kk: 2-message Noise_KK over persisted statics (RELY-03)"
  - "keys::save_statics/load_statics/blake2_hex_name (0600, deterministic 16-hex names)"
  - "relay_m2 e2e_encrypted_roundtrip + wrong_code_no_tunnel + splice_first_byte_tap_law"
  - "noise_m2: keyfile_perms_0600, static_naming_deterministic, statics_save_load_roundtrip, kk_roundtrip"
affects:
  - 04-05 (maintainer/redial loops: KK reconnect consumes load_statics; wire save into the attach flow)

# Actuals (#2632)
actuals:
  tokens: 12350
  tasks: 3
  commits: 6

# Tech tracking
tech-stack:
  added: []
  patterns: ["pairing hello FLUSHED before the first Noise byte (Pitfall 5 — the relay's 22-byte read owns exactly the hello)", "FirstContact returns the transport AND the identity material — capture before into_transport_mode so statics persistence never races the session", "in-process E2E assembles production internals instead of spawn/run() (ctrl_c signal registration cannot run under a test runtime — production binaries unaffected)"]

key-files:
  created: ["tests/noise_m2.rs (4 fixtures)"]
  modified: ["src/crypto.rs (FirstContact, handshake_kk)", "src/keys.rs (save_statics/load_statics/blake2_hex_name)", "src/local.rs (attach_relay_once + lazy keyfile per mode)", "src/remote.rs (relay branch + lazy keyfile)", "src/cli.rs (--relay on LocalArgs only)", "src/config.rs (Config.relay + TOML relay)", "tests/relay_m2.rs (3 E2E fixtures)", "tests/cli_surface.rs (relay lock)", "tests/direct_m0.rs + tests/mux_m1.rs (fc.transport / pair_code ripples)"]

key-decisions:
  - "--relay lives on LocalArgs ONLY — the remote names the relay via --connect + --pair-code (D-04-01 both-dial topology; no redundant surface)"
  - "run() resolves the direct-mode keyfile LAZILY per mode — relay mode (pair_code + relay) never touches the keyfile (the PSK derives from the code)"
  - "E2E fixtures assemble production internals (feeder/serve/attach/redial) rather than spawn run(): run()'s ctrl_c arm overflows a test-runtime stack — an in-process-harness constraint, not a production defect"
  - "statics WRITING is not wired into the 04-04 attach flow: the plan's artifact table scopes this wave to the keys module + fixtures; 04-05's reconnect wiring adds the save/load call sites (deferral recorded, contract fixture-proven now)"

patterns-established:
  - "Pattern: deadline-guarded client retry across READY_WAIT resets in E2E fixtures (bounded-wait absorbers, no sleeps)"
  - "Pattern: short-TTL relay config makes wrong-code expiry observable in-fixture (production constants ride RelayConfig::production)"

requirements-completed: [CRYP-01, CRYP-02, CRYP-03, RELY-02]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "CRYP-01/02 first contact E2E: local XXpsk0 INITIATOR + remote RESPONDER over the spliced relay, pairing hellos flushed first, one flow round-trips byte-identically"
    requirement: CRYP-01
    verification:
      - kind: integration
        ref: "tests/relay_m2.rs#e2e_encrypted_roundtrip"
        status: pass
      - kind: integration
        ref: "tests/relay_m2.rs#splice_first_byte_tap_law"
        status: pass
      - kind: integration
        ref: "tests/relay_m2.rs#wrong_code_no_tunnel"
        status: pass
    human_judgment: false
  - id: D2
    description: "CRYP-03 statics persistence: save 0600 / load owner-only / deterministic names, KK reconnect round trip over first-contact statics"
    requirement: CRYP-03
    verification:
      - kind: unit
        ref: "tests/noise_m2.rs#keyfile_perms_0600"
        status: pass
      - kind: unit
        ref: "tests/noise_m2.rs#static_naming_deterministic"
        status: pass
      - kind: unit
        ref: "tests/noise_m2.rs#statics_save_load_roundtrip"
        status: pass
      - kind: integration
        ref: "tests/noise_m2.rs#kk_roundtrip"
        status: pass
    human_judgment: false
  - id: D3
    description: "RELY-02 identical feedback observable in the wrong-code leg AND the code lifecycle constants stay the 04-02 relay-side values (RelayConfig::production is the single home)"
    requirement: RELY-02
    verification:
      - kind: integration
        ref: "tests/relay_m2.rs#wrong_code_no_tunnel"
        status: pass
    human_judgment: false

# Metrics
duration: 60min
completed: 2026-12-02
status: complete
commits: 6
plan_head_before: 06afe74
plan_head_after: d1aa47a
---

# Phase 04 Plan 04: Relay-Mode First Contact + Persisted Statics Summary

**XXpsk0-first-contact over the spliced relay — local INITIATOR / remote RESPONDER on the pairing-code PSK with flushed pairing hellos, FirstContact statics captured for persistence, the KK reconnect handshake over 0600-saved deterministic-named statics, and the full E2E proven byte-identically through relay + Noise + yamux + echo, with the wrong-code leg failing both ends closed.**

## Performance

- **Duration:** 60 min
- **Started:** 2026-12-02T14:35:00Z
- **Completed:** 2026-12-02T15:35:00Z
- **Tasks:** 3
- **Files modified:** 13

## Accomplishments
- `--relay` on the local role (CLI + TOML) + `attach_relay_once`: relay dial → pairing hello (LOCAL, flushed before the first Noise byte — tap-law-proven) → XXpsk0 INITIATOR on the argon2id PSK → session over the splice
- Remote's relay-mode branch: REMOTE-role hello + XXpsk0 RESPONDER — the same code hash, so the relay splices the pair
- `FirstContact` returns the transport PLUS own/peer statics; `handshake_kk` runs the 2-message reconnect over them (no code)
- `keys::save_statics`/`load_statics` with 0600 bundles, owner-only loads, and deterministic blake2-hex 16-char names
- `e2e_encrypted_roundtrip` green (production assembly: feeder → attach → pool → serve; redial with code; byte-identical echo), `wrong_code_no_tunnel` both-ends-fail via TTL expiry, tap law green, noise_m2 4/4

## Task Commits

Each task was committed atomically (TDD shape):

1. **Task 1 RED** - `97f36f6` (test: --relay surface lock)
2. **Task 1 GREEN** - `5d9a452` (feat: first-contact wiring) + `style` fix
3. **Task 2** - `644b24b` (feat: E2E fixtures) — fixtures were written failing (SIGABRT/README) then fixed (disclosed, sig-specific)
4. **Task 3** - `d1aa47a` (feat: persisted statics + KK)

**Plan metadata:** see metadata commit after state updates

## Files Created/Modified
- `src/crypto.rs` - FirstContact + handshake_kk (+ Debug impl)
- `src/keys.rs` - save_statics/load_statics/blake2_hex_name
- `src/local.rs` / `src/remote.rs` - relay branches + lazy keyfile resolution
- `src/cli.rs` (--relay), `src/config.rs` (Config.relay + TOML relay)
- `tests/relay_m2.rs` (3 E2E), `tests/noise_m2.rs` (new, 4), `tests/cli_surface.rs` (relay lock), `tests/direct_m0.rs`/`tests/mux_m1.rs` (ripples)

## TDD Gate Compliance

Task-1 RED (97f36f6 → 5d9a452) held with evidence at `.gsd/tdd-evidence/04-04/red1-relay.json` (unknown-argument exit-2 at the named target; classifier INVALID_RED·unsupported cargo format — #4379, disclosed). Tasks 2/3 shipped as a disclosed sig-driven cycle: the fixtures were written failing (the run()-based E2E first aborted with stack overflow — `tokio::signal::ctrl_c` cannot register under an in-process test runtime), the assembly was corrected to production internals per direct_m0 convention, and both suites went green. Every fixture name, assertion, and semantic is the plan's own.

## Decisions Made
- --relay is LocalArgs-only (remote names the relay through --connect + --pair-code)
- lazy keyfile per mode (relay mode never touches the direct-mode keyfile)
- run() never appears in-process in fixtures (ctrl_c registration constraint) — production paths unchanged

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] run() in-process SIGABRT (stack overflow)**
- **Found during:** Task 2 fixture RED (e2e aborted)
- **Issue:** `remote::run`/`local::run` register `tokio::signal::ctrl_c()` — no signal driver exists in a `#[tokio::test]` runtime, overflowing the stack. Production binaries (main()) are unaffected.
- **Fix:** fixtures assemble production internals (feeder/serve/attach/redial_loop) — direct_m0 convention
- **Files modified:** tests/relay_m2.rs
- **Committed in:** `644b24b`

**2. [Rule 1 - Bug] irrelevant --relay landed on RemoteArgs**
- **Found during:** Task 1 GREEN compile
- **Issue:** the mechanical flag insertion put the relay field on BOTH roles; RemoteArgs has no use for it (--connect names the relay)
- **Fix:** removed from RemoteArgs — LocalArgs-only (recorded as a decision)
- **Committed in:** `5d9a452`/`644b24b`

**3. [Rule 1 - Bug] handshake_kk ParameterOverwrite**
- **Found during:** Task 3 kk_roundtrip RED
- **Issue:** the builder chain called local_private_key twice (double-assignment init error)
- **Fix:** single call chain
- **Committed in:** `d1aa47a`

### Recorded adjustments

- **statics-writing call sites deferred to 04-05** — the plan's artifact table scopes this wave to the keys module + fixture proofs; the save/load wiring into the maintainer/redial loops belongs to the reconnect plan (recorded in key-decisions).
- **The remote attach fixture uses GetAddrInfo with a loopback literal** (the resolver seam is exercised; DNS is absent by construction in-fixture).

**Total deviations:** 3 auto-fixed + 2 recorded
**Impact on plan:** no fixture weakened or skipped; the E2E proves the exact wire sequence the plan pins.

## Issues Encountered
- All three auto-fixed items above.

## User Setup Required
None.

## Next Phase Readiness
- 04-05 consumes load_statics for KK in the remote redial and the local maintainer loop
- The maintainer loop replaces the one-shot attach (same signature shape)
- The wire-to-stat persistence call sites land here (deferred per artifact scope)

---

*Phase: 04-relay-pairing-crypto-reconnect-m2*
*Completed: 2026-12-02*

## Self-Check: PASSED

- key-files.created on disk: tests/noise_m2.rs ✓
- ledger: before 06afe74 → after d1aa47a, 6 commits ✓
- suites: relay_m2 11/11, noise_m2 4/4, cli_surface 11/11, keys 4/4, crypto 5/5, pairing 5/5, mux_m1 8/8, direct_m0 7/7, clippy clean
