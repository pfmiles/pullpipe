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

*(Task rows are seeded to match the final PLAN.md task IDs; see `04-01-PLAN.md`…`04-0N-PLAN.md`.)*

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 04-01-01 | 01 | 1 | CRYP-01/CRYP-04 | T-4-02 / T-4-08 | deps promoted/added at exact pins; snow main; new crypto modules compile; suite byte-green | unit | `cargo check --offline` | ✅ | ⬜ pending |
| 04-01-02 | 01 | 1 | CRYP-01 | T-4-01 | Noise transport wrapper: tokio AsyncRead/Write over TransportState; session seam generalized; Tcp truth stays with socket owner | unit | `cargo test --offline` | ✅ | ⬜ pending |
| 04-01-03 | 01 | 1 | CRYP-03/CRYP-04 | T-4-05 | keyfiles 0600, auto-generated 32 B; XXpsk0 direct-mode envelope encrypted by default | unit | `cargo test --offline` | ❌ W0 | ⬜ pending |
| 04-02-01 | 02 | 2 | RELY-01 | T-4-04 | relay pairing registry: parse-before-allocate hello, hash-only slots, constant-time match | unit | `cargo test relay_hello_codec -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-02-02 | 02 | 2 | RELY-01/RELY-02 | T-4-07 | splice on match (single-use), identical rejection frame+delay on every failure arm, TTL/per-IP caps | integration | `cargo test --test relay_m2 pairing_e2e -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-02-03 | 02 | 2 | RELY-01 | T-4-01 | structural dumbness gate: relay.rs imports no crypto/dial tokens (in-test guard + ci.yml grep) | unit + CI | `cargo test relay_stays_dumb -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-03-01 | 03 | 2 | CRYP-02/RELY-02 | T-4-03 | pair-code subcommand + --pair-code/env/TOML wiring; argon2id PSK; wrong-code fixture fails both ends | integration | `cargo test --test relay_m2 wrong_code_no_tunnel -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-03-02 | 03 | 2 | CRYP-01 | T-4-02 | XXpsk0 first contact through the relay; relay sees ciphertext only | integration | `cargo test --test relay_m2 e2e_encrypted_roundtrip -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-03-03 | 03 | 2 | CRYP-03 | T-4-05 | persisted statics exchanged; keyfiles 0600 both ends | integration | `cargo test --test noise_m2 keyfile_perms_0600 -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-04-01 | 04 | 3 | RELY-03 | T-4-06 | local maintainer feeds ready pool; remote redials relay at D-05 2 s; listener survives outage | integration | `cargo test --test relay_m2 reconnect_no_repair -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-04-02 | 04 | 3 | RELY-03/CRYP-01 | T-4-02 | KK reconnect on persisted statics, no re-pairing; fail-fast + clear error during outage | integration | `cargo test --test relay_m2 kk_reconnect -- --nocapture` | ❌ W0 | ⬜ pending |
| 04-04-03 | 04 | 3 | CRYP-04/RELY-01 | T-4-01 | T1–T5 re-verified through the relay hop; direct_m0/mux_m1 re-plumbed with keyfile provisioning | integration | `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` | ✅ | ⬜ pending |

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
