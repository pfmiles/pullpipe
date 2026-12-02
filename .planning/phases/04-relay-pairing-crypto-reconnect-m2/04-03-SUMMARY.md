---
phase: 04-relay-pairing-crypto-reconnect-m2
plan: 03
subsystem: cli
tags: [pairing-code, cli, keyfile, xdg, 0600, no-encrypt, arg-lock, tdd]

# Dependency graph
requires:
  - phase: 04-relay-pairing-crypto-reconnect-m2
    plan: 01
    provides: "encrypted-by-default envelope + the 32-byte raw keyfile contract (read_direct_psk bridge, now superseded)"
provides:
  - "pair-code subcommand + pairing::run_pair_code (unbiased rand generation, 1234-5678 grouping)"
  - "--pair-code / PULLPIPE_PAIR_CODE on local+remote via the shared parse_pair_code (8 ASCII digits)"
  - "TOML pair_code for the local role (strict schema, same parser, D-01 flags-replace-TOML)"
  - "keys.rs: XDG/APPDATA keys/ resolution, ensure_keyfile (0600 create-new, never clobbers), load_keyfile (owner-only + 32-byte enforcement)"
  - "--key-file / --no-encrypt on both roles; EnvelopeKey + NoopTransport (warned, single-shaped plaintext bypass)"
affects:
  - 04-04 (consumes Config.pair_code, keys::ensure_keyfile, EnvelopeKey for the relay-mode envelope)
  - 04-05 (reconnect fixtures reuse the keys membranes)

# Actuals (#2632)
actuals:
  tokens: 12400
  tasks: 2
  commits: 4

# Tech tracking
tech-stack:
  added: []
  patterns: ["one parser per surface family (CLI/env/TOML share parse_pair_code — same validation, same error text)", "create-new + mode(0600) at open time closes the umask-perms window (Pitfall 3 discipline)", "AnyTransport unifies encrypted/plain inputs so the session seam stays single-shaped even for the warned bypass"]

key-files:
  created: ["src/keys.rs (keys_dir/default_keyfile/ensure_keyfile/load_keyfile + 4 unit fixtures)"]
  modified: ["src/cli.rs (PairCodeArgs, --pair-code, --key-file, --no-encrypt)", "src/config.rs (Config.pair_code/key_file/no_encrypt + strict TOML pair_code)", "src/main.rs (PairCode dispatch)", "src/pairing.rs (run_pair_code)", "src/crypto.rs (EnvelopeKey, NoopTransport, AnyTransport; 04-01 bridge deleted)", "src/local.rs / src/remote.rs (EnvelopeKey plumbing)", "tests/cli_surface.rs (10 locks incl. 6 new)", "tests/direct_m0.rs + tests/mux_m1.rs (ensure_keyfile provisioning)"]

key-decisions:
  - "keys_dir last resort degrades to relative .config when neither XDG_CONFIG_HOME nor HOME exists (git's own convention) — production code always calls ensure_keyfile on an explicit or default path, so no silent misplacement"
  - "NoopTransport + AnyTransport keep the session seam single-shaped: --no-encrypt changes only which wrapper feeds accept_ready, never the seam"
  - "AnyTransport's encrypted arm is boxed (clippy large_enum_variant) — the Noise wrapper's size never pads the plain path"
  - "The 04-01 read_direct_psk/default_direct_key_path bridge was deleted the moment keys.rs landed — one provider of bytes, one contract"

patterns-established:
  - "Pattern: clap explicit long names (long = \"key-file\") keep the published argv surface grep-checkable in-source"
  - "Pattern: fixture keyfiles provisioned through the production ensure_keyfile — fixtures exercise the same 0600/create-new discipline they pin"

requirements-completed: [CRYP-02, CRYP-03]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "Pairing-code contract: pair-code prints a fresh grouped 8-digit code (unbiased); both roles accept --pair-code/env; strict 8-digit validation on CLI, env and TOML surfaces"
    requirement: CRYP-02
    verification:
      - kind: integration
        ref: "tests/cli_surface.rs#pair_code_subcommand_prints_grouped_code"
        status: pass
      - kind: integration
        ref: "tests/cli_surface.rs#pair_code_flags_parse_on_both_roles"
        status: pass
      - kind: integration
        ref: "tests/cli_surface.rs#bad_pair_code_rejected_with_value_named"
        status: pass
      - kind: integration
        ref: "tests/cli_surface.rs#toml_pair_code_parses"
        status: pass
    human_judgment: false
  - id: D2
    description: "Key hygiene: XDG-precedence keys/ resolution; 0600 create-new auto-generation (idempotent, never clobbers); owner-only load failure; --key-file/--no-encrypt surface"
    requirement: CRYP-03
    verification:
      - kind: unit
        ref: "src/keys.rs#keys_dir_resolves_xdg_precedence"
        status: pass
      - kind: unit
        ref: "src/keys.rs#ensure_keyfile_creates_0600_once_and_is_idempotent"
        status: pass
      - kind: unit
        ref: "src/keys.rs#load_keyfile_rejects_non_owner_only"
        status: pass
      - kind: integration
        ref: "tests/cli_surface.rs#key_file_and_no_encrypt_flags_parse_on_both_roles"
        status: pass
    human_judgment: false

# Metrics
duration: 45min
completed: 2026-12-02
status: complete
commits: 4
plan_head_before: 9655343f5f83f4c1e6688f30e53b44849ba87d82
plan_head_after: b4a107bd513130062b41a049bda150777e606a00
---

# Phase 04 Plan 03: Pairing-Code Surface + Keyfile Hygiene Summary

**pair-code subcommand with unbiased 8-digit generation, the shared strict code parser on every input surface, XDG-resolved 0600 keyfile auto-generation with owner-only enforcement, and an explicit warned --no-encrypt bypass that keeps the session seam single-shaped — 4 surface locks + 4 hygiene fixtures green over two TDD cycles, with every pre-existing lock untouched.**

## Performance

- **Duration:** 45 min
- **Started:** 2026-12-02T13:46:00Z
- **Completed:** 2026-12-02T14:31:00Z
- **Tasks:** 2
- **Files modified:** 11

## Accomplishments
- `pullpipe pair-code` prints one fresh code grouped 1234-5678 — `rand::random_range` (rejection sampling, zero modulo bias)
- `--pair-code`/`PULLPIPE_PAIR_CODE` on both roles + TOML `pair_code` for local, all through ONE `parse_pair_code` (exactly 8 ASCII digits) — one error shape everywhere
- `keys.rs`: keys dir from the same XDG/APPDATA precedence shape as the config path; `ensure_keyfile` creates 0600 create-new (never clobbers an existing file — idempotent); `load_keyfile` fails loudly on non-owner-only files and non-32-byte lengths
- `--key-file` + `--no-encrypt` land on both roles; the bypass prints the CRYP-04 warning and rides `NoopTransport` through the same seam (no second code path), while `EnvelopeKey` selects
- 04-01's `read_direct_psk` bridge retired — one provider of PSK bytes (keys.rs), same 32-byte contract

## Task Commits

Each task was committed atomically (TDD tasks: RED → GREEN):

1. **Task 1 RED** - `ddcd020` (test: failing pairing-code surface locks)
2. **Task 1 GREEN** - `4d31c00` (feat: pair-code surface)
3. **Task 2 RED** - `6a9e772` (test: failing key-hygiene fixtures)
4. **Task 2 GREEN** - `b4a107b` (feat: keys module + flags + EnvelopeKey)

**Plan metadata:** see metadata commit after state updates

## Files Created/Modified
- `src/keys.rs` - XDG/APPDATA resolution, 0600 create-new ensure, owner-only load (+4 unit fixtures)
- `src/cli.rs` - PairCodeArgs, --pair-code (both roles, env), --key-file, --no-encrypt
- `src/config.rs` - Config{pair_code, key_file, no_encrypt} + strict TOML pair_code
- `src/main.rs` - PairCode dispatch; `src/pairing.rs` - run_pair_code
- `src/crypto.rs` - EnvelopeKey + NoopTransport + AnyTransport (bridge helpers deleted)
- `src/local.rs`/`src/remote.rs` - EnvelopeKey plumbing + mindset comments
- `tests/cli_surface.rs` (10 locks), `tests/direct_m0.rs` + `tests/mux_m1.rs` (ensure_keyfile provisioning)

## TDD Gate Compliance

Full sequence (ancestry order): RED1 → GREEN1 → RED2 → GREEN2, each GREEN descending
from its RED (executor gate validation greps confirmed). Evidence records:
`.gsd/tdd-evidence/04-03/red1-paircode.json` (behavioral RED at
`pair_code_subcommand_prints_grouped_code` — exit 2 unrecognized subcommand) and
`red2-keys.json` (RED stub panics for the not-yet-existing module — the standard
Rust shape). Classifier verdicts on both: `INVALID_RED (invalid_record: Unsupported
report format)` — cargo output has no adapter (#4379); both REDs met the semantic
bar (compiled, ran, failed at the named target for the planned reason) and the
verdicts are disclosed here rather than self-attested away. RED2's commit was
amended once (fixture placed inside the test module) before anything left this
machine.

## Decisions Made
- keys_dir degrades to relative `.config` when both XDG_CONFIG_HOME and HOME are unset (git convention); production path resolution always names an explicit default
- The 04-01 bridge died with this plan — keys.rs is the single provider of PSK bytes
- NoopTransport + AnyTransport (boxed encrypted arm) keep the session seam single-shaped under the bypass flag

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] ensure_keyfile on a fixture-written 0644 file**
- **Found during:** Task 2 GREEN verification (direct_m0/mux_m1 red)
- **Issue:** fixture helpers wrote temp keys via `fs::write` (0644) before the call — the owner-only enforcement (correctly) refused them
- **Fix:** helpers provision through the production `ensure_keyfile` (0600 create-new) — the fixtures exercise the discipline they pin
- **Files modified:** tests/direct_m0.rs, tests/mux_m1.rs
- **Committed in:** `b4a107b`

**2. [Rule 1 - Bug] clippy large_enum_variant on AnyTransport**
- **Found during:** Task 2 GREEN lint gate
- **Issue:** the NoiseTransport variant's size padded the Plain path
- **Fix:** Boxed the encrypted arm
- **Committed in:** `b4a107b`

### Recorded adjustments

- **File-list drift:** the plan's frontmatter omits pairing.rs/lib.rs (Task 1) and
  crypto.rs/policy.rs/local.rs/remote.rs/direct_m0.rs/mux_m1.rs (Task 2) even though
  the task bodies mandate those edits — implemented per the action text and recorded
  here (files_modified understates the realized diff).
- **Config.key_file/no_encrypt** flow from CLI args through `Config::resolve` (both
  the flags path and the TOML path) — TOML itself does NOT carry them (CLI-only
  contract per the plan).
- **clap flags use explicit `long = "key-file"`/`"no-encrypt"`** so the published
  argv surface stays machine-greppable in-source (the Task 2 verify greps).

**Total deviations:** 2 auto-fixed + 3 recorded
**Impact on plan:** no lock weakened or skipped; all 6 new locks + 4 hygiene fixtures green; pre-existing cli_surface locks byte-identical.

## Issues Encountered
- None beyond the deviation list.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- 04-04 consumes: `Config.pair_code` (local), `RemoteArgs.pair_code` (remote), `keys::ensure_keyfile` for static persistence, `EnvelopeKey::Psk(psk_from_code(code))` for first contact and the KK statics for reconnect
- `--no-encrypt` + relay mode: 04-04 wires the same EnvelopeKey selection so the bypass stays role-independent

---

*Phase: 04-relay-pairing-crypto-reconnect-m2*
*Completed: 2026-12-02*

## Self-Check: PASSED

- key-files.created exist on disk: src/keys.rs ✓
- ledger: plan_head_before 9655343 → plan_head_after b4a107b, count 4 ✓ (matches frontmatter)
- suites: cli_surface 10/10, keys:: 4/4, direct_m0 7/7, mux_m1 8/8, clippy -D warnings clean
