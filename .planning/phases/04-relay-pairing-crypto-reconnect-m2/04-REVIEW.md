---
phase: 04-relay-pairing-crypto-reconnect-m2
review_depth: standard
reviewed_files:
  - src/crypto.rs
  - src/pairing.rs
  - src/keys.rs
  - src/relay.rs
  - src/local.rs
  - src/remote.rs
  - src/session.rs
  - src/cli.rs
  - src/config.rs
  - src/main.rs
  - src/policy.rs
blockers: 0
warnings: 2
infos: 1
open: 0
fixed: 3
status: clean
---

# Phase 04 Code Review (standard, re-review after fix iteration 2 — CONVERGED)

Scope: the persisted-scope file list from the original review; the delta
covered fix iteration 1 (`src/keys.rs`, `src/local.rs`, fmt-only rewrap in
`src/crypto.rs`) and fix iteration 2 (`src/keys.rs` shared persist machinery,
`src/local.rs` import-path cleanup, `src/remote.rs` slot-2 wiring). Every
claim re-verified against the current source; RELY-03/KK semantics, the
never-clobber `create_new` contract, and all locked constants re-checked and
untouched.

## Findings

| ID | Severity | File | Summary | Status |
|----|----------|------|---------|--------|
| R-04-01 | BLOCKER | src/crypto.rs | Sub-tag noise frames underflow the decrypt-stage buffer resize | fixed |
| R-04-02 | WARNING | src/keys.rs + src/local.rs | Corrupt statics → save create_new collapses into a per-cycle re-pair loop | fixed |
| R-04-03 | INFO | src/relay.rs | Bounded-life consumed markers keep the registry linear — O(4) walks by lock | acknowledged |
| R-04-04 | WARNING | src/remote.rs | Corrupt slot-2 statics: every re-pair discarded by the save-failure bail → outage + per-cycle INFO spam | fixed |

## R-04-01 — BLOCKER — sub-tag frame underflow (FIXED, carried)

Verified: `read_frame` gates 16..=MAX_CIPHER; the crypto leg pins the
rejection and names the below-tag cause; a fmt-only rewrap of that committed
leg went out with fix iteration 1 so `cargo fmt --check` is green.

## R-04-02 — WARNING — local corrupt-statics loop (FIXED, verified)

Confirmed against all four required properties: (a) `keys::probe_statics`
tri-splits `Loaded`/`Missing`/`Corrupt(CorruptStatics)` on the secret's
presence — the exact `create_new` boundary; (b) the local maintainer raises
ONE `warn!` per process run via `keys::PersistenceGate`, naming the relay,
the load detail AND the remedy `rm <secret-path>`; (c) corrupt cycles skip
the save and the false "statics persist" INFO and keep serving in ephemeral
first-contact mode — no per-cycle AlreadyExists noise; (d) unit legs pin the
trivalent probe (+ never-clobber AlreadyExists + removal-heals round trip)
and the one-shot gate. Never-clobber intact — no auto-delete/overwrite was
added anywhere.

## R-04-03 — INFO — relay registry walks (ACKNOWLEDGED, carried)

No action. The bounded per-IP linear scan remains the deliberate dumb-registry
trade; the relay was not restructured and no indexing was added.

## R-04-04 — WARNING — remote slot-2 corrupt-statics loop (FIXED, verified)

Verified: `pending_identity_remote` now probes slot 2 distinctly and rides
the notice out through `RemoteEnvelope::First`; on the corrupt path
`establish_and_serve` SERVES the freshly re-paired session in ephemeral mode
(no more per-cycle bail/outage), skips the save and the false persistence
INFO; `relay_redial_loop` owns a process-lifetime `PersistenceGate` so the
`rm <path>` WARN fires exactly once. Healthy Loaded→KK and Missing→save→KK
paths unchanged (save failure there still bails loudly as before). Unit leg
pins the slot-2 notice wiring; the shared gate stays pinned in keys.rs.

## Method note

All three iterations ran inline (no dispatch depth available in this
runtime). Iteration-3 scope: re-read the delta files in full, cross-checked
their call sites, and re-ran the machine gates. Quality battery on the
converged tree: `cargo test` all targets green (lib 24 incl. three
corruption-path legs, cli_surface 11, direct_m0 7, mux_m1 8, noise_m2 5,
profile 2, pump_m0 4, relay_m2 12 incl. e2e + reconnect, security_policy 5),
`cargo clippy --all-targets -- -D warnings` clean, `cargo fmt --check` clean.
