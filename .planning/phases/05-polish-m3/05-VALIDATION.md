---
phase: "05"
slug: "polish-m3"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-03"
---

# Phase 05 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Finalize via the retroactive Nyquist audit (validate-phase) after execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `#[test]` / `#[tokio::test]` in-process fixture harness (tokio 1.54, assert_cmd/predicates for CLI legs) |
| **Config file** | none — `Cargo.toml` dev-dependencies; fixtures carry injectable membranes (`SessionConfig`, temp-dir `--audit-file`) |
| **Quick run command** | `cargo test --offline` (targeted test per task) |
| **Full suite command** | `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |
| **Estimated runtime** | latency_regression ~10–30 s; soak_chaos 30–90 s/leg (ubuntu CI only, `--include-ignored`); all other legs sub-second to a few seconds — full local battery within the historical ~90–180 s budget |

---

## Sampling Rate

- **After every task commit:** Run `cargo test --offline` (targeted test per task where the task names one)
- **After every plan wave:** Run `cargo test` (full, minus the `#[ignore]` soak suite)
- **Before `/gsd-verify-work`:** Full local suite green + the CI-authoritative records for soak/chaos and the musl size gate
- **Max feedback latency:** ~60 s

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 05-01-1 | 01 | 1 | SEC-03 | T-05-01 | audit record carries no secret material by construction | unit + e2e | `cargo test --offline audit::` | — | ⬜ pending |
| 05-01-2 | 01 | 1 | SEC-03 | T-05-01/T-05-02 | per-flow JSONL line lands at flow close with schema fields | fixture | `cargo test --test audit_m3` | — | ⬜ pending |
| 05-01-3 | 01 | 1 | SEC-03 | — | CLI locks for audit flags | spawn | `cargo test --test cli_surface` | — | ⬜ pending |
| 05-02-1 | 02 | 1 | OPS-02 | T-05-03 | templates carry unprivileged user + restart hardening directives | contract | `cargo test --test deploy_templates` | — | ⬜ pending |
| 05-02-2 | 02 | 1 | OPS-02 | T-05-03 | README documents unit install + unprivileged run | doc | `grep 'Deployment' README.md` | — | ⬜ pending |
| 05-04-1 | 04 | 2 | — (success 4) | — | p50 tunnel RTT ≤ 2.5× direct; T1/T5 legs hold | benchmark | `cargo test --test latency_regression` | — | ⬜ pending |
| 05-04-2 | 04 | 2 | — (success 4) | T-05-04 | kill -9 → listener survives + KK rebuild; netem loss → flows complete; NAT idle → traffic resumes | chaos (linux+root) | `cargo test --test soak_chaos -- --include-ignored` | — | ⬜ pending (CI-authoritative) |
| 05-03-1 | 03 | 2 | OPS-03 (watch a) | T-05-05 | zigbuild musl static, size gate frozen on measurement | build gate | `stat` gate in ci.yml + local `cargo zigbuild` | — | ⬜ pending |
| 05-03-2 | 03 | 2 | OPS-03 (watch a) | T-05-05 | native Mach-O/PE artifacts with fixed toolchain | build gate | ci.yml per-OS jobs | — | ⬜ pending |
| 05-03-3 | 03 | 2 | OPS-02 (verify steps) | — | template lint steps (systemd-analyze/plutil) + soak job | CI | ci.yml steps | — | ⬜ pending |
| 05-05-1 | 05 | 3 | SEC-03 (success 5) | T-05-06 | hello version ≠ 1 rejected; audit lines contain no code/PSK | negative fixture | `cargo test --test security_m3` | — | ⬜ pending |
| 05-05-2 | 05 | 3 | (success 5) | T-05-07 | rapid bad codes → byte-identical constant-time rejection, cap bites | fixture | `cargo test --test relay_m2` | — | ⬜ pending |
| 05-05-3 | 05 | 3 | (success 5) | T-05-06/07 | 05-SECURITY.md dispositions + gate re-runs | audit | `cargo test --test relay_m2 && cargo test --test noise_m2` | — | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] none — existing infrastructure (tokio fixtures, assert_cmd, the in-test session harness) covers all phase requirements; no new framework install

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| systemd-analyze verify of the unit | OPS-02 | systemd tooling absent on the macOS dev host | ubuntu CI `release-artifacts` job runs `systemd-analyze verify deploy/pullpipe-remote@.service` |
| plutil -lint of the plist | OPS-02 | plutil is macOS-native — runs locally AND in the macOS CI job | `plutil -lint deploy/com.pullpipe.remote.plist` |
| soak/chaos (netem, kill -9, NAT idle) | success 4 | linux + root + ip/tc required | dedicated ubuntu `soak-chaos` CI job: `cargo test --test soak_chaos -- --include-ignored` |
| musl size + static gates | OPS-03 watch (a) | cross-target cargo-zigbuild | ubuntu `release-artifacts` job (`file` grep + `stat` size gate + `--help` smoke); local pre-freeze measurement on the dev host |

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or named CI authority
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60 s
- [ ] `nyquist_compliant: true` set in frontmatter (validate-phase §6 after execution)

**Approval:** pending
