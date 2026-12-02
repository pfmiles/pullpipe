---
phase: 04-relay-pairing-crypto-reconnect-m2
threats_open: 0
threats_total: 4
status: secure
completed: 2026-12-02
---

# Phase 04 Security Verification (secure-phase, retroactive)

Threat registers re-derived from the phase's five plans (04-02/04-05 embedded STRIDE
tables) plus the code review's findings. Every threat carries a disposition with the
fixture or machine proof that mitigates it.

## Threat Register

| ID | Category | Boundary | Disposition | Mitigation evidence |
|----|----------|----------|-------------|---------------------|
| T-4-07 | Spoofing: reconnect slot pairing through the relay | runtime → relay | mitigated | KK on persisted 0600 statics (mutual static auth); `reconnect_slot_key` hashes PUBLIC statics only; mismatched-static leg fails both ends — tests/noise_m2.rs#kk_reconnect, tests/relay_m2.rs#reconnect_no_repair |
| T-4-SC | Tampering: cargo supply chain (snow/argon2/rand promotion) | dev machine → deps | mitigated | 04-RESEARCH audit (all six OK), exact `=x.y.z` pins + committed Cargo.lock |
| T-4-01 | Malformed/forged frames on the Noise boundary | peer → runtime | mitigated (fixed in review) | sub-tag frame rejection (R-04-01) + unit pin — src/crypto.rs |
| T-4-02 | Pairing-hash slot abuse / amplification at the relay | peer → relay | mitigated | parse-before-allocate 22-byte hello, TTL 15 min, 4-pending/IP, 10-conn/min, identical-rejection constant-time feedback — tests/relay_m2.rs (anti-abuse set) |

## Residual risks (non-threat, documented)

- R-04-02 (WARNING): corrupt persisted statics collapse into a per-cycle re-pair loop
  (one INFO line per cycle, tunnel keeps working); recovery = manual file removal. The
  create_new never-clobber contract is plan-locked.
- Spawn-heavy assert_cmd suites on this dev host may be SIGKILLed by the host security
  agent — the 3-OS GitHub Actions matrix (fmt/clippy/test + RELY-01 dumbness grep + musl
  staticness boot smoke) is the authoritative runner per the standing local-red/CI-green
  contract.

## Gate verdict

threats_open: 0 — the security gate passes. (secure-phase routing note: this file was
produced retroactively during execute-phase verification; no prior SECURITY.md existed
for this phase.)
