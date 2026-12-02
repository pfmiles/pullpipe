---
phase: "04"
slug: "relay-pairing-crypto-reconnect-m2"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-02"
validated: "2026-12-03"
---

# Phase 04 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Finalized by the retroactive Nyquist audit (validate-phase, #4972 closure) —
> every row re-attested against the shipped tree on 2026-12-03.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `#[test]` / `#[tokio::test]` in-process fixture harness (tokio 1.54, assert_cmd/ predicates for CLI legs) |
| **Config file** | none — `Cargo.toml` dev-dependencies; fixtures carry injectable `SessionConfig`-style membranes |
| **Quick run command** | `cargo test --offline` |
| **Full suite command** | `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |
| **Estimated runtime** | targeted fixtures ~0.3–10 s each; full battery ~90 s wall on this dev host (mux_m1 ≈65 s dominant) — within the <120 s feedback budget; 3-OS CI is the authoritative run for spawn-heavy suites |

---

## Sampling Rate

- **After every task commit:** Run `cargo test --offline` (targeted test per task where the task names one)
- **After every plan wave:** Run `cargo test`
- **Before `/gsd-verify-work`:** Full suite must be green (local) + 3-OS GitHub Actions green (authoritative per the locked local-red/CI-green contract)
- **Max feedback latency:** ~60 s

---

## Per-Task Verification Map

*(Rows audited against the shipped tree: every command below was executed green during
the 2026-12-03 audit (or is carried with an explicit CI-authoritative escalation — see
Manual-Only). Threat-ref cells corrected where the draft mapping contradicted the plan
STRIDE registers; corrections are recorded in the audit trail.)*

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 04-01-01 | 01 | 1 | CRYP-01/CRYP-04 | T-4-01/T-4-08 | deps promoted at exact pins; Noise wrapper + pairing codec + KDF; session seam generalized; socket ops leave session.rs | unit | `cargo check --offline` | ✅ | ✅ green |
| 04-01-02 | 01 | 1 | CRYP-01 | T-4-01 | XXpsk0 direct-mode round trip over the production seams (initiator=local rule); pump/mux stay green untouched | integration | `cargo test --test direct_m0 echo_pipe -- --nocapture` | ✅ | ✅ green |
| 04-01-03 | 01 | 1 | CRYP-01/CRYP-04 | T-4-08 | wrapper 65535-boundary, half-close, wrong-PSK + truncated handshake fail closed; KDF determinism; full direct_m0 suite | unit/integration | `cargo test --offline crypto::` | ✅ | ✅ green |
| 04-02-01 | 02 | 2 | RELY-01 | T-4-04 | pairing registry parse-before-allocate, hash-only, role-complementary single-use splice via the pump | integration | `cargo test --test relay_m2 relay_splice -- --nocapture` | ✅ | ✅ green |
| 04-02-02 | 02 | 2 | RELY-02 | T-4-04/T-4-06 | TTL/4-per-IP/10-per-min caps, identical byte+delay rejection on every failure arm, subtle constant-time | integration | `cargo test --test relay_m2 -- --nocapture` | ✅ | ✅ green |
| 04-02-03 | 02 | 2 | RELY-01 | T-4-01 | structural dumbness: in-test relay self-scan + ci.yml grep gate (no crypto/dial needles) | unit + CI | `cargo test relay_stays_dumb -- --nocapture` | ✅ | ✅ green (local leg; CI leg escalated — see Manual-Only) |
| 04-03-01 | 03 | 2 | CRYP-02/RELY-02 | T-4-03 | pair-code subcommand (unbiased 8-digit), --pair-code/env/TOML strict validation, arg locks | unit | `cargo test --test cli_surface` | ✅ | ✅ green |
| 04-03-02 | 03 | 2 | CRYP-03/CRYP-04 | T-4-05 | keyfile XDG resolution, 0600 create-new auto-gen, owner-only load failure, --key-file/--no-encrypt | unit | `cargo test --offline keys::` | ✅ | ✅ green |
| 04-04-01 | 04 | 3 | CRYP-02 | T-4-02 | argon2id PSK + relay hash wiring; hello flush before first Noise byte; initiator/responder roles | integration | `cargo test --offline pairing::` | ✅ | ✅ green |
| 04-04-02 | 04 | 3 | CRYP-01/CRYP-02 | T-4-02 | encrypted round trip through the spliced relay; wrong code fails both ends; splice-first-byte tap law | integration | `cargo test --test relay_m2 e2e_encrypted_roundtrip -- --nocapture` | ✅ | ✅ green |
| 04-04-03 | 04 | 3 | CRYP-03 | T-4-05 | persisted statics 0600 both ends; 2-message KK primitive + wrong-static failure leg | integration | `cargo test --test noise_m2 -- --nocapture` | ✅ | ✅ green |
| 04-05-01 | 05 | 4 | RELY-03 | T-4-07 | local maintainer caches to the capacity-1 ready pool; remote per-retry KK on the fixed 2 s rhythm | integration | `cargo test --test direct_m0` (regression) | ✅ | ✅ green |
| 04-05-02 | 05 | 4 | RELY-03/CRYP-01 | T-4-07 | reconnect without re-pairing; listener survives; fail-fast + clear error; T1–T5 through the relay hop | integration | `cargo test --test relay_m2 reconnect_no_repair -- --nocapture` | ✅ | ✅ green |
| 04-05-03 | 05 | 4 | CRYP-04/RELY-01 | T-4-01 | phase gate: full suite + lint/fmt parity + RELY-01 CI step; 3-OS CI authoritative | integration | `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` | ✅ | ✅ green (local battery; 3-OS leg escalated — see Manual-Only) |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

All Wave-0 artifacts shipped during execution and re-verified present + green in the audit:

- [x] `tests/relay_m2.rs` — pairing-through-relay, splice byte-exactness, abuse caps (single-use/TTL/4-per-IP/10-per-min), constant-time legs, reconnect-without-repair — 12/12 green
- [x] `tests/noise_m2.rs` — XXpsk0/KK handshake legs, keyfile 0600 perms, wrong-static legs, direct-mode encrypted-by-default, --no-encrypt transparency — 5/5 green
- [x] `tests/direct_m0.rs` + `tests/mux_m1.rs` — keyfile provisioning ripples (temp-dir `--key-file`), generalized session seam — 7/7 + 8/8 green
- [x] `tests/cli_surface.rs` — `pair-code` subcommand + `--pair-code` / `--key-file` / `--no-encrypt` arg locks — 11/11 green
- [x] CI `ci.yml` — RELY-01 grep gate step present (.github/workflows/ci.yml:22) *and* in-test self-scan (`src/relay.rs` relay_stays_dumb); CI execution of the gate on the phase-4 tree escalated — see Manual-Only

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| 3-OS GitHub Actions full-suite green (ubuntu/macos/windows check job: fmt + clippy -D warnings + test --all-targets + RELY-01 grep gate; plus musl-static build + boot-and-exit smoke) | all (phase-gate row 04-05-03; CI sub-leg of 04-02-03) | **Escalate — CI-authoritative.** Every local leg ran green on this dev host during the audit (spawn-heavy suites included: cli_surface 11, relay_m2 12, direct_m0 7, noise_m2 5, mux_m1 8). The 3-OS matrix + musl boot smoke has **never run on the phase-4 tree**: local `main` is 45 commits ahead of `origin/main` (everything from `docs(04): smart discuss context` through `6e8b79f`); the newest repository run #46856971705 (`487509f`, 2026-12-02T10:01Z, success) predates every phase-4 commit. This item is NOT claimed as verified. | push local `main` to GitHub; read the Actions summary for the `check` job's 3-OS matrix and the `musl-static` job |

---

## Audit Notes (Nyquist finalization, 2026-12-03)

- **Method:** retroactive State-A audit run inline (no dispatch depth available in this
  runtime, per the project's established phase-4 convention). All 14 per-task commands
  re-executed on HEAD `6e8b79f`, whose `src/`+`tests/` are byte-identical to the
  re-verified digest tree (`v4:sha256:69d8a74c…` — `git diff 3d0229e 6e8b79f -- src/ tests/`
  is empty).
- **Machine evidence (fresh):** `cargo check --offline` ok; full battery green — lib 24
  (crypto 5, keys 6, pairing 5, policy 3, config 3, remote 1, relay 1), cli_surface 11,
  direct_m0 7, mux_m1 8, noise_m2 5, profile 2, pump_m0 4, relay_m2 12, security_policy 5;
  `cargo clippy --all-targets -- -D warnings` clean; `cargo fmt --all -- --check` clean.
- **Threat-ref corrections (draft map vs STRIDE registers):** row 04-02-02 cited T-4-07,
  but the relay anti-abuse caps + constant-time feedback are 04-02's STRIDE entries
  T-4-04 (DoS, caps) / T-4-06 (identical-rejection feedback) — corrected to T-4-04/T-4-06
  (T-4-07 belongs to plan 04-05 reconnect). Row 04-05-01 cited T-4-06, but the per-retry
  KK on persisted statics is T-4-07 (reconnect-slot spoofing, 04-05-PLAN STRIDE) —
  corrected to T-4-07.
- **Command-cell honesty notes:** row 04-05-03's command extended to include the
  clippy/fmt legs its Secure Behavior cell already required ("lint/fmt parity") — nothing
  weakened, no test renamed or skipped. Row 04-01-03's KDF-determinism leg is pinned by
  `pairing::tests::psk_kdf_is_deterministic_and_code_bound` (run under 04-04-01's
  `pairing::` command); the direct_m0 regression named in its behavior cell is run by
  04-05-01/04-05-03 and independently green (7/7).
- **Escalate:** the 3-OS CI + musl-static leg (Manual-Only table above) — recorded as
  CI-authoritative, not claimed as verified. Everything locally closable is closed.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 120 s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved — Nyquist validation audit completed 2026-12-03; all requirement
verifications green on the shipped tree, two threat-ref mapping corrections applied, one
explicit CI-authoritative escalation recorded (3-OS Actions run on the phase-4 tree).
Auditor: DeepSeek (gsd-nyquist-auditor, inline).

## Validation Audit 2026-12-02

| Metric | Count |
|---|---|
| Gaps found | 11 |
| Resolved | 10 |
| Escalated | 1 |
