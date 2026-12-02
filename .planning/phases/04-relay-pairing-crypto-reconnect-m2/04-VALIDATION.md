---
phase: "04"
slug: "relay-pairing-crypto-reconnect-m2"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-02"
---

# Phase 04 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `#[test]` / `#[tokio::test]` in-process fixture harness (tokio 1.54, assert_cmd/ predicates for CLI legs) |
| **Config file** | none — `Cargo.toml` dev-dependencies; fixtures carry injectable `SessionConfig`-style membranes |
| **Quick run command** | `cargo test --offline` |
| **Full suite command** | `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |
| **Estimated runtime** | ~60 seconds (in-process fixtures, millisecond membranes; 3-OS CI is the authoritative run for spawn-heavy suites) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test --offline` (targeted test per task where the task names one)
- **After every plan wave:** Run `cargo test`
- **Before `/gsd-verify-work`:** Full suite must be green (local) + 3-OS GitHub Actions green (authoritative per the locked local-red/CI-green contract)
- **Max feedback latency:** ~60 s

---

## Per-Task Verification Map

*(Task rows seeded to match the final PLAN.md task IDs; see `04-01-PLAN.md`…`04-05-PLAN.md`.)*

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 04-01-01 | 01 | 1 | CRYP-01/CRYP-04 | T-4-01/T-4-08 | deps promoted at exact pins; Noise wrapper + pairing codec + KDF; session seam generalized; socket ops leave session.rs | unit | `cargo check --offline` | ✅ | ⬜ pending |
| 04-01-02 | 01 | 1 | CRYP-01 | T-4-01 | XXpsk0 direct-mode round trip over the production seams (initiator=local rule); pump/mux stay green untouched | integration | `cargo test --test direct_m0 echo_pipe -- --nocapture` | ✅ | ⬜ pending |
| 04-01-03 | 01 | 1 | CRYP-01/CRYP-04 | T-4-08 | wrapper 65535-boundary, half-close, wrong-PSK + truncated handshake fail closed; KDF determinism; full direct_m0 suite | unit/integration | `cargo test --offline crypto::` | ❌ W0 | ⬜ pending |
| 04-02-01 | 02 | 2 | RELY-01 | T-4-04 | pairing registry parse-before-allocate, hash-only, role-complementary single-use splice via the pump | integration | `cargo test --test relay_m2 relay_splice -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-02-02 | 02 | 2 | RELY-02 | T-4-07 | TTL/4-per-IP/10-per-min caps, identical byte+delay rejection on every failure arm, subtle constant-time | integration | `cargo test --test relay_m2 -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-02-03 | 02 | 2 | RELY-01 | T-4-01 | structural dumbness: in-test relay self-scan + ci.yml grep gate (no crypto/dial needles) | unit + CI | `cargo test relay_stays_dumb -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-03-01 | 03 | 2 | CRYP-02/RELY-02 | T-4-03 | pair-code subcommand (unbiased 8-digit), --pair-code/env/TOML strict validation, arg locks | unit | `cargo test --test cli_surface` | ✅ | ⬜ pending |
| 04-03-02 | 03 | 2 | CRYP-03/CRYP-04 | T-4-05 | keyfile XDG resolution, 0600 create-new auto-gen, owner-only load failure, --key-file/--no-encrypt | unit | `cargo test --offline keys::` | ❌ W0 | ⬜ pending |
| 04-04-01 | 04 | 3 | CRYP-02 | T-4-02 | argon2id PSK + relay hash wiring; hello flush before first Noise byte; initiator/responder roles | integration | `cargo test --offline pairing::` | ✅ | ⬜ pending |
| 04-04-02 | 04 | 3 | CRYP-01/CRYP-02 | T-4-02 | encrypted round trip through the spliced relay; wrong code fails both ends; splice-first-byte tap law | integration | `cargo test --test relay_m2 e2e_encrypted_roundtrip -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-04-03 | 04 | 3 | CRYP-03 | T-4-05 | persisted statics 0600 both ends; 2-message KK primitive + wrong-static failure leg | integration | `cargo test --test noise_m2 -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-05-01 | 05 | 4 | RELY-03 | T-4-06 | local maintainer caches to the capacity-1 ready pool; remote per-retry KK on the fixed 2 s rhythm | integration | `cargo test --test direct_m0` (regression) | ✅ | ⬜ pending |
| 04-05-02 | 05 | 4 | RELY-03/CRYP-01 | T-4-07 | reconnect without re-pairing; listener survives; fail-fast + clear error; T1–T5 through the relay hop | integration | `cargo test --test relay_m2 reconnect_no_repair -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-05-03 | 05 | 4 | CRYP-04/RELY-01 | T-4-01 | phase gate: full suite + lint/fmt parity + RELY-01 CI step; 3-OS CI authoritative | integration | `cargo test && echo SUITE-GREEN` | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `tests/relay_m2.rs` — pairing-through-relay, splice byte-exactness, abuse caps (single-use/TTL/4-per-IP/10-per-min), constant-time legs, reconnect-without-repair
- [ ] `tests/noise_m2.rs` — XXpsk0/KK handshake legs, keyfile 0600 perms, direct-mode encrypted-by-default, --no-encrypt transparency
- [ ] `tests/direct_m0.rs` + `tests/mux_m1.rs` — keyfile provisioning ripples (temp-dir `--key-file`), generalized session seam
- [ ] `tests/cli_surface.rs` — `pair-code` subcommand + `--pair-code` / `--key-file` / `--no-encrypt` arg locks
- [ ] CI `ci.yml` — RELY-01 grep gate step

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| 3-OS GitHub Actions full-suite green | all | spawn-heavy suites are authoritative in CI per the locked local-red/CI-green contract (dev-host sandbox SIGKILLs spawns) | push the branch; read the Actions summary for the 3-OS matrix |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120 s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
