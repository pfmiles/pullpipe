---
phase: 04-relay-pairing-crypto-reconnect-m2
status: passed
verified: 2026-12-02T23:56:00Z
verified_at: 2026-12-02
score: 5/5 must_haves verified
covered_files:
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-01-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-01-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-02-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-02-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-03-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-03-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-04-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-04-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-05-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-05-SUMMARY.md"
  - src/crypto.rs
  - src/keys.rs
  - src/local.rs
  - src/pairing.rs
  - src/relay.rs
  - src/remote.rs
  - src/session.rs
covered_digest: "v4:sha256:69d8a74c7774c63077ddaa71a8cef9966a90835136c02fd070e430ea4640dccb"
verification_method: "stale-resume re-verification (#4682): prior passed report's must_haves re-checked against the post-review-fix tree; requirement IDs cross-referenced against REQUIREMENTS.md; full suite + clippy + fmt re-run; fingerprint regenerated via verification.fingerprint (verbatim)"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_digest: "v4:sha256:7608c2c0ceb3a732dd0cf9f204a9e77b56a6c5b200cb9708b94baa6e7158b00a"
  drift: "review-fix commits 75e5c68 (src/keys.rs, src/local.rs, src/crypto.rs fmt) and d70604a (src/remote.rs, src/keys.rs, src/local.rs) landed after the 7d47368 verification"
  gaps_closed: []
  gaps_remaining: []
  regressions: []
---

# Phase 04 Verification: Relay + Pairing + Crypto + Reconnect (M2) — stale-resume refresh (#4682)

**Goal check:** the phase goal is the operator-settled M2 experience — both NAT-ed ends
pair with a one-time code and reach each other through a relay that carries ciphertext +
metadata only, tunnels reconnect automatically on the fixed rhythm while the local
listener never dies, and direct mode rides the same encrypted envelope by default. The
goal is **achieved end to end**, re-confirmed on the post-review-fix tree.

**Why this refresh exists:** the previous pass (`7d47368`, digest `v4:7608c2c0…`) was
superseded by the review-fix loop — `75e5c68` (R-04-02: `probe_statics` corrupt/missing
split + one-shot `PersistenceGate`) and `d70604a` (R-04-04: remote slot-2 wiring of the
same machinery) moved four covered source files. `verification all-summarized` routed this
run `resume-at-gates` with `status: stale` (moved: `src/crypto.rs`, `src/keys.rs`,
`src/local.rs`, `src/remote.rs`), so no task waves ran and only the verification gate
sequence was re-executed.

## Gate sequence re-run (this pass)

| Gate | Result | Evidence |
|------|--------|----------|
| verify:post security (threats-open) | ✓ PASS | 04-SECURITY.md `threats_open: 0` (threats_total 4, status secure) |
| code review (converged) | ✓ PASS | 04-REVIEW.md `status: clean`, `open: 0` (blockers 0; 2 warnings fixed, 1 info acknowledged, 3 fixed total); 04-REVIEW-DISPOSITION.md ledger on disk with one row per finding; REVIEW.md committed at 3bc422f, after the last covered-source commit d70604a |
| gap-closure parent artifacts | n/a (skipped) | section_manifest excludes gap-closure-artifacts; phase 04 is not a decimal gap phase |
| regression gate | ✓ PASS | full `cargo test` on the post-fix tree, exit 0 |
| verifier re-fingerprint | ✓ REGENERATED | `gsd_run query verification.fingerprint` over the covered set — `v4:sha256:69d8a74c…` (17 files, copied verbatim) |

## Requirement accounting (re-confirmed; REQUIREMENTS.md rows unchanged)

| Requirement | Owner plan | Proven by |
|-------------|-----------|-----------|
| CRYP-01 | 04-01/04-04/04-05 | crypto envelope unit legs; noise_m2 5/5 (kk_roundtrip, kk_reconnect, keyfile_perms_0600); direct_m0 7/7 over the envelope; XXpsk0 pattern locked at src/crypto.rs:22 |
| CRYP-02 | 04-03/04-04 | cli_surface pairing-code locks (11/11); relay_m2 e2e/wrong-code legs (12/12) |
| CRYP-03 | 04-03/04-04 | keys.rs unit fixtures (0600, owner-only, corruption legs) |
| CRYP-04 | 04-01/04-05 | encrypted-by-default direct mode (direct_m0 echo_pipe) + `--no-encrypt` escape hatch |
| RELY-01 | 04-02 | relay_m2 splice/role/garbage legs (12/12) + CI grep gate |
| RELY-02 | 04-02/04-04 | anti-abuse set (feedback equality, TTL, caps, single-use) — relay_m2 green |
| RELY-03 | 04-05 | reconnect_no_repair + kk_reconnect; locked rhythm constants present — HEARTBEAT_INTERVAL 15s / HEARTBEAT_MISSES 3 / SESSION_DEAD_AFTER 45s (src/session.rs:34-38), REDIAL_INTERVAL 2s (src/remote.rs:49) |

All seven IDs are fixture- or machine-proven on the current tree; no orphan requirement.

## must_haves truth check (post-fix re-check, summary)

- 04-01 truths: envelope below yamux, encrypted-by-default direct mode, fail-closed
  handshakes — **hold** (direct_m0 7/7 fresh green; xxpsk0 statics contract unchanged).
- 04-02 truths: dumb splice byte-exactness + role law + anti-abuse — **hold**
  (relay_m2 12/12 fresh green).
- 04-03 truths: grouped unbiased code, one strict parser, 0600 keyfile hygiene — **hold**.
- 04-04 truths: first contact through the splice, statics captured pre-mode, KK —
  **hold; the corruption-path fix hardens without weakening the never-clobber
  `create_new` contract** — `probe_statics` tri-splits Loaded/Missing/Corrupt on the
  exact `create_new` boundary (src/keys.rs:298), `PersistenceGate` fires one actionable
  `rm <secret>` WARN per process run (src/keys.rs:317-321).
- 04-05 truths: exactly-one live relay session, reconnect-without-repair on the locked
  rhythm, listener stays bound (T6), outage fail-fast — **hold; the remote slot-2
  corrupt-statics fix (R-04-04) is wired through `establish_and_serve` + the redial
  loop's process-lifetime gate** so the previously-observed per-cycle save-failure
  bail/outage is gone (`remote::tests::pending_identity_remote_carries_the_corrupt_notice_for_slot_2`).

## Machine evidence (fresh, this pass, post-fix tree)

- `cargo test` full: **exit 0** — lib 24/24 (incl. the three corruption legs:
  `keys::tests::probe_statics_distinguishes_missing_corrupt_loaded_and_never_clobbers`,
  `keys::tests::persistence_gate_warns_exactly_once_and_never_saves`,
  `remote::tests::pending_identity_remote_carries_the_corrupt_notice_for_slot_2`),
  cli_surface 11, direct_m0 7 (echo_pipe green), mux_m1 8, noise_m2 5, profile 2,
  pump_m0 4, relay_m2 12, security_policy 5; 0 doc-tests.
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt --check`: clean (exit 0).
- Debt-marker scan on the four moved files (TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER): **0 hits**.

## Review + security closure (carried, re-verified)

- Code review converged post-fix: 04-REVIEW.md `open: 0`, `status: clean`; all four
  findings dispositioned in 04-REVIEW-DISPOSITION.md (R-04-01 fixed, R-04-02 fixed,
  R-04-03 acknowledged, R-04-04 fixed). REVIEW.md's commit (3bc422f) is newer than the
  last covered-source commit (d70604a) — nothing reviewed-later drifted.
- Security gate: 04-SECURITY.md `threats_open: 0` (four threats, all carrying
  fixture/machine-proof mitigations). The R-04-02/R-04-04 changes only harden the
  corrupt-statics path; no new surface, no threat reopened.

## Verdict

**passed** — the phase achieved its goal; every requirement accounted for; the stale
covered-source drift is closed by this refresh (new digest over the post-fix tree);
regression gate green; review + security gates clean. Residuals unchanged from the prior
pass: R-04-03 acknowledged (bounded linear registry scan is the deliberate dumb-registry
trade) and the 3-OS CI authority note for spawn-heavy suites (recorded in the REVIEW
disposition and SECURITY residual section).

---

_Verified: 2026-12-02T23:56Z_
_Verifier: DeepSeek (gsd-verifier, inline — no dispatch depth in this runtime, per the project's established phase-4 convention)_
