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
open: 2
fixed: 1
status: complete
---

# Phase 04 Code Review (standard, inline)

Scope: all source files changed during phase 04 (crypto envelope, pairing codec, relay data
plane, keys hygiene, cli surface, maintainer loops, seam generalization). Adversarial
stance assumed; every claim verified against the current source.

## Findings

| ID | Severity | File | Summary | Status |
|----|----------|------|---------|--------|
| R-04-01 | BLOCKER | src/crypto.rs | Sub-tag noise frames underflow the decrypt-stage buffer resize | fixed |
| R-04-02 | WARNING | src/keys.rs + src/local.rs | Corrupt statics → save create_new collapses into a per-cycle re-pair loop | open (documented) |
| R-04-03 | INFO | src/relay.rs | Bounded-life consumed markers keep the registry linear — O(4) walks by lock | acknowledged |

## R-04-01 — BLOCKER — sub-tag frame underflow (FIXED)

`read_frame` accepted any length in `1..=MAX_CIPHER`; the transport's decrypt stage then
did `pending.resize(buf.len() - 16, 0)`. A forged frame claiming 1..=15 bytes makes that
subtraction underflow usize — `panic!` in debug, an absurd-size allocation in release —
entirely on the attacker-controlled crypto boundary (any peer that can reach the socket).

**Fix applied** (`reject < 16 at the frame layer`): the length gate is now
`16..=MAX_CIPHER` — no Noise ciphertext can be shorter than the 16-byte auth tag. Unit
leg pins the rejection and names the below-tag cause. Suites re-ran green (crypto 5/5,
noise_m2 5/5, relay_m2 12/12).

## R-04-02 — WARNING — corrupt-statics re-pair loop (OPEN, documented)

`keys::save_statics` opens the SECRET with `create_new`. If persisted statics exist but
are CORRUPT (e.g. a 31-byte secret file), every maintainer/redial cycle does: load fails
→ first-contact XXpsk0 (re-pair alert line each cycle) → save fails with AlreadyExists →
"statics persistence failed (reconnect will re-pair)". The tunnel WORKS — it re-pairs
every cycle with fresh identities, one alert line per cycle — but the corrupt file is
never self-healed and the log repeats.

**Disposition (documented, not code-fixed):** the never-clobber create_new stance is the
plan-locked contract (Pitfall 3 discipline); the alert line names the cycle. Recovery is a
manual file removal. No severity to BLOCKER: traffic stays encrypted, availability holds,
and a single INFO line per cycle is the only cost. Flagged for the operator.

## R-04-03 — INFO — relay registry walks (ACKNOWLEDGED)

The pairing registry is a linear Vec with a constant-time equality scan per registration —
bounded by the per-IP pending cap, so the scan is ≤ the 4-slot/IP ceiling times the
bounded pending set; the consumed-map grows by one TTL-bounded entry per splice. No
indexed-hot-path exists; the dumbness invariant (hash-only storage) makes the linearity
the deliberate trade. No action.

## Method note

No subagent lanes dispatched in this runtime (depth exhausted); the review ran inline
with the gsd-code-reviewer contract's adversarial checklist applied to every file in the
phase diff. Structural verification used the shipped suites: crypto envelope unit legs,
relay_m2 (12 incl. e2e + reconnect), noise_m2 (5), mux_m1 (8), direct_m0 (7),
cli_surface (11), pump_m0 (4), security_policy (5) — all green after the R-04-01 fix.
