---
phase: 04-relay-pairing-crypto-reconnect-m2
status: passed
verified: 2026-12-02T16:45:09Z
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
  - examples/spike.rs
  - src/cli.rs
  - src/crypto.rs
  - src/keys.rs
  - src/local.rs
  - src/pairing.rs
  - src/relay.rs
  - src/remote.rs
  - src/session.rs
  - tests/cli_surface.rs
covered_digest: "v4:sha256:63f17bb9a5c1f0a678052796f2918a6b480401508732ea6681718cc04a3129b6"
verification_method: "stale-resume re-verification (#4682): prior passed report's must_haves re-checked against the post-IN-05-closure tree; requirement IDs cross-referenced against REQUIREMENTS.md; full suite + clippy + fmt re-run; fingerprint regenerated via verification.fingerprint (verbatim)"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_digest: "v4:sha256:69d8a74c7774c63077ddaa71a8cef9966a90835136c02fd070e430ea4640dccb"
  drift: "post-close IN-05 closure commits landed after the 3d0229e verification: b549a23 (src/cli.rs, tests/cli_surface.rs — reject legacy numeric-shorthand hosts), 2986980 (examples/spike.rs — refresh the spike deps guard for the D-04-08 snow dev→main promotion), docs close 96e2ca6"
  gaps_closed: []
  gaps_remaining: []
  regressions: []
---

# Phase 04 Verification: Relay + Pairing + Crypto + Reconnect (M2) — stale-resume refresh (#4682)

**Goal check:** the phase goal is the operator-settled M2 experience — both NAT-ed ends
pair with a one-time code and reach each other through a relay that carries ciphertext +
metadata only, tunnels reconnect automatically on the fixed rhythm while the local
listener never dies, and direct mode rides the same encrypted envelope by default. The
goal is **achieved end to end**, re-confirmed on the post-IN-05-closure tree.

**Why this refresh exists:** the previous pass (`3d0229e`, digest `v4:69d8a74c…`) was
superseded by the deferred review finding IN-05's post-close closure — `b549a23` (the
legacy numeric-shorthand rejection in `TargetAddr::parse_str` with cli_surface legs) moved
`src/cli.rs` and `tests/cli_surface.rs`, two files this report's requirement evidence
relies on (CRYP-02's pairing-code locks, the CLI parse contract), and `2986980` refreshed
the spike deps manifest guard. Per the #4682 route — plans all summarized, the only work
is the verification-gate sequence — no task waves ran and the aggregate gates were
re-executed; the covered evidence set is extended with the three drifted files
(#4155/#5095 evidence contract) and re-fingerprinted.

## Gate sequence re-run (this pass)

| Gate | Result | Evidence |
|------|--------|----------|
| verify:post security (threats-open) | ✓ PASS | 04-SECURITY.md `threats_open: 0` (threats_total 4, status secure); the IN-05 closure adds no new surface, no threat reopened |
| code review (converged) | ✓ PASS | 04-REVIEW.md `status: clean`, `open: 0` (blockers 0; 2 warnings fixed, 1 info acknowledged); 04-REVIEW-DISPOSITION.md holds one row per finding. The IN-05 closure (`b549a23`) postdates the converged review commit (`3bc422f`): it is a previously-recorded deferred finding (phase-2 02-REVIEW-DISPOSITION IN-05 / phase-1 01-REVIEW-DISPOSITION IN-06), implemented exactly per its recorded fix shape with dedicated cli_surface legs, so the converged phase-4 review is not reopened; both ledgers closed in `96e2ca6` |
| gap-closure parent artifacts | n/a (skipped) | section_manifest excludes gap-closure-artifacts; phase 04 is not a decimal gap phase |
| regression gate | ✓ PASS | full `cargo test --all-targets` on the post-fix tree, exit 0 — 11 targets, 85 passed, 0 failed |
| verifier re-fingerprint | ✓ REGENERATED | `gsd_run query verification.fingerprint` over the covered evidence set — `v4:sha256:63f17bb9…` (20 files, copied verbatim) |

## Requirement accounting (re-confirmed; REQUIREMENTS.md rows unchanged)

| Requirement | Owner plan | Proven by |
|-------------|-----------|-----------|
| CRYP-01 | 04-01/04-04/04-05 | crypto envelope unit legs; noise_m2 5/5 (kk_roundtrip, kk_reconnect, keyfile_perms_0600); direct_m0 7/7 over the envelope; XXpsk0 pattern locked at src/crypto.rs:22 |
| CRYP-02 | 04-03/04-04 | cli_surface pairing-code locks (12/12, incl. the new IN-05 leg); relay_m2 e2e/wrong-code legs (12/12) |
| CRYP-03 | 04-03/04-04 | keys.rs unit fixtures (0600, owner-only, corruption legs) |
| CRYP-04 | 04-01/04-05 | encrypted-by-default direct mode (direct_m0 echo_pipe) + `--no-encrypt` escape hatch |
| RELY-01 | 04-02 | relay_m2 splice/role/garbage legs (12/12) + CI grep gate |
| RELY-02 | 04-02/04-04 | anti-abuse set (feedback equality, TTL, caps, single-use) — relay_m2 green |
| RELY-03 | 04-05 | reconnect_no_repair + kk_reconnect; locked rhythm constants present — HEARTBEAT_INTERVAL 15s / HEARTBEAT_MISSES 3 / SESSION_DEAD_AFTER 45s (src/session.rs:34-38), REDIAL_INTERVAL 2s (src/remote.rs:49) |

All seven IDs are fixture- or machine-proven on the current tree; no orphan requirement.

## must_haves truth check (re-check, summary)

- 04-01 truths: envelope below yamux, encrypted-by-default direct mode, fail-closed
  handshakes — **hold** (direct_m0 7/7 fresh green; xxpsk0 statics contract unchanged).
- 04-02 truths: dumb splice byte-exactness + role law + anti-abuse — **hold**
  (relay_m2 12/12 fresh green).
- 04-03 truths: grouped unbiased code, one strict parser, 0600 keyfile hygiene — **hold**
  (cli_surface pairing-code legs 12/12).
- 04-04 truths: first contact through the splice, statics captured pre-mode, KK — **hold**
  (the R-04-02/R-04-04 corruption machinery is unchanged this pass).
- 04-05 truths: exactly-one live relay session, reconnect-without-repair on the locked
  rhythm, listener stays bound (T6), outage fail-fast — **hold**. The IN-05 closure does
  not touch the tunnel/reconnect semantics: it narrows the CLI/hello target parse so a
  legacy numeric-shorthand target can never silently dial loopback (a phase-1/2 surface,
  re-validated at parse time on every dial path).

## Machine evidence (fresh, this pass, post-fix tree)

- `cargo test --all-targets` full: **exit 0** — 11 targets, 85 passed / 0 failed:
  lib 24, bin 0, cli_surface 12 (incl. `target_numeric_shorthand_rejected`), direct_m0 7,
  mux_m1 8, noise_m2 5, profile 2, pump_m0 4, relay_m2 12, security_policy 5,
  spike example 6 (incl. the refreshed `spike_deps_are_dev_only` deps guard).
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt --check`: clean (exit 0).
- Debt-marker scan on the three changed files (src/cli.rs, tests/cli_surface.rs,
  examples/spike.rs — TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER): **0 hits**.

## Review + security closure (carried, re-verified)

- Code review converged pre-IN-05: 04-REVIEW.md `open: 0`, `status: clean`; all four
  findings dispositioned in 04-REVIEW-DISPOSITION.md (R-04-01 fixed, R-04-02 fixed,
  R-04-03 acknowledged, R-04-04 fixed). The IN-05 closure lands after the review: per the
  operator's post-close mandate it closes a deferred finding already recorded in the
  phase-1/phase-2 review ledgers (dispositions flipped to `fixed` in `96e2ca6`), and the
  converged phase-4 review now applies cumulatively — nothing phase-4-reviewed drifted.
- Security gate: 04-SECURITY.md `threats_open: 0` (four threats, all carrying
  fixture/machine-proof mitigations). The cli.rs change removes an OS-divergent
  loopback-resolution footgun (all surfaces: CLI value_parser, TOML config, remote hello
  re-parse); no new attack surface, no threat reopened.

## Verdict

**passed** — the phase achieved its goal; every requirement accounted for; the covered
evidence drift (IN-05 closure commits) is closed by this refresh (new digest over the
post-fix tree); regression gate green; review + security gates clean. Residuals unchanged
from the prior pass: R-04-03 acknowledged (bounded linear registry scan is the deliberate
dumb-registry trade) and the 3-OS CI authority note for spawn-heavy suites (recorded in
the REVIEW disposition and SECURITY residual section). Phase 4 remains complete — the
update_roadmap/transition tail is deliberately not re-fired (operator standing rule).

---

_Verified: 2026-12-02T16:45Z_
_Verifier: DeepSeek (gsd-verifier, inline — no dispatch depth in this runtime, per the project's established phase-4 convention)_
