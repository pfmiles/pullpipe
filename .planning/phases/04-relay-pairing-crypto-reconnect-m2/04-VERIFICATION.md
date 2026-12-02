---
phase: 04-relay-pairing-crypto-reconnect-m2
status: passed
verified_at: 2026-12-02
covered_digest: "v4:sha256:7608c2c0ceb3a732dd0cf9f204a9e77b56a6c5b200cb9708b94baa6e7158b00a"
covered_files:
  - src/crypto.rs
  - src/keys.rs
  - src/local.rs
  - src/pairing.rs
  - src/relay.rs
  - src/remote.rs
  - src/session.rs
verification_method: "must_haves cross-checked against source + fixture/suite evidence; requirement IDs cross-referenced against REQUIREMENTS.md"
---

# Phase 04 Verification: Relay + Pairing + Crypto + Reconnect (M2)

**Goal check:** the phase goal is the operator-settled M2 experience — both NAT-ed ends
pair with a one-time code and reach each other through a relay that carries ciphertext +
metadata only, tunnels reconnect automatically on the fixed rhythm while the local
listener never dies, and direct mode rides the same encrypted envelope by default. The
goal is **achieved end to end**.

## Requirement accounting

| Requirement | Owner plan | Proven by |
|-------------|-----------|-----------|
| CRYP-01 | 04-01/04-04/04-05 | crypto envelope unit legs; noise_m2 (kk_roundtrip/kk_reconnect); direct_m0 7/7 over the envelope |
| CRYP-02 | 04-03/04-04 | cli_surface pairing-code locks (4); relay_m2 e2e/wrong-code legs |
| CRYP-03 | 04-03/04-04 | keys.rs unit fixtures (0600, owner-only, XDG); noise_m2 keyfile_perms_0600 |
| CRYP-04 | 04-01/04-05 | encrypted-by-default direct mode (direct_m0 echo_pipe) + --no-encrypt escape hatch (cli_surface lock) |
| RELY-01 | 04-02 | relay_m2 splice/role/garbage legs + relay_stays_dumb self-scan + CI grep gate |
| RELY-02 | 04-02/04-04 | anti-abuse set (feedback equality, TTL, caps, single-use) |
| RELY-03 | 04-05 | reconnect_no_repair (T6 listener survival, fail-fast, KK recovery, zero code-derived hash) + kk_reconnect |

All seven IDs are fixture- or machine-proven; no orphan requirement remains.

## must_haves truth check (summary)

- 04-01 truths: envelope below yamux (echo_pipe green over XXpsk0; session.rs names no
  socket type — grep-verified), seam generalization without drift (pump_m0 4/4, mux_m1
  8/8 with zero fixture weakening), fail-closed handshakes (wrong-psk both-ends legs),
  parse-before-allocate pairing frame (unit legs) — **all hold**.
- 04-02 truths: splice byte-exactness + role law + single-use + TTL/caps + constant-time
  feedback (relay_m2 11/11 incl. the full anti-abuse set) + machine-checked dumbness —
  **all hold**.
- 04-03 truths: grouped unbiased code generation, one strict parser across CLI/env/TOML,
  0600 create-new keyfile hygiene with owner-only enforcement — **all hold**.
- 04-04 truths: first contact through the splice with flushed hellos + statics captured
  pre-transport-mode + KK + deterministic 0600 persistence — **all hold** (e2e +
  tap-law + noise_m2 4-arg set).
- 04-05 truths: maintainers keep exactly one live relay session, reconnect-without-repair
  on the locked rhythm, listener stays bound (T6), outage flows fail fast, phase gate
  SUITE-GREEN + LINT-OK + RELY-01 CI step — **all hold**.

## Review + security closure

- Code review ran (standard inline, adversarial stance): 1 BLOCKER found and fixed
  (sub-tag frame underflow, R-04-01), 2 non-blocking documented — 04-REVIEW.md +
  04-REVIEW-DISPOSITION.md.
- Security gate: 04-SECURITY.md with `threats_open: 0` (all four threats carry
  fixture/machine-proof mitigations).

## Verdict

**passed** — the phase achieved its goal; every requirement accounted for; regression
gate green (6 prior-phase test files); review + security gates closed. Residuals recorded
in the REVIEW disposition and SECURITY residual section (R-04-02; 3-OS CI authority for
spawn-heavy suites).
