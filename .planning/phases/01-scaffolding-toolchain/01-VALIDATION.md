---
phase: "1"
slug: "scaffolding-toolchain"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-10-21"
transposed_from_audit: "2026-11-30"
---

# Phase 1 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (built-in) + assert_cmd 2.2.2 (+ predicates 3.1.4) as dev-deps — assert_cmd is the pinned CLI-testing crate (trycmd 1.2.1 deferred to Phase 5) |
| **Config file** | none needed (plain `#[test]`s + `tests/*.rs`) |
| **Quick run command** | `cargo test` |
| **Full suite command** | `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` |
| **Estimated runtime** | ~30 seconds (unit+CLI); musl-static link check runs in CI (~2–4 min) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test`
- **After every plan wave:** Run full suite command
- **Before `/gsd-verify-work`:** Full suite must be green, all three CI OSes green AND the musl-static job green
- **Max feedback latency:** ~30 seconds local

---

## Per-Task Verification Map

> Task IDs are reconciled against the finalized PLAN.md files at execute time (this file is seeded before planning). Requirement-level mapping follows RESEARCH.md §Validation Architecture.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| (plans assign) | 01 | 1 | SEC-01 | T-1-01 / — | non-loopback listen without `--allow-non-loopback` exits 2 with the exact rejection text | unit + CLI (assert_cmd) | `cargo test security_policy::refuses_non_loopback` | ❌ W0 | ⬜ pending |
| (plans assign) | 01 | 1 | SEC-01 | — | non-loopback listen WITH `--allow-non-loopback` starts and warns on stderr (spawned + killed) | CLI (assert_cmd) | `cargo test security_policy::warns_then_binds_non_loopback` | ❌ W0 | ⬜ pending |
| (plans assign) | 01 | 1 | SEC-01 | — | `127.0.0.2` (loopback range) accepted without the flag | unit | `cargo test policy::loopback_range_ok` | ❌ W0 | ⬜ pending |
| (plans assign) | 01 | 1 | SEC-02 | — | `--listen 127.0.0.1:80` exits 2 with "privileged port 80 (<1024)" + hint; TOML path identical; no socket bound before rejection (pure pre-bind validate) | unit + CLI | `cargo test security_policy::rejects_privileged_port{,_toml}` / `cargo test policy::validate_is_io_free` | ❌ W0 | ⬜ pending |
| (plans assign) | 01 | 1 | OPS-01 | — | `--help` + per-role help exit 0, each with role name, usage example, SEC statements (D-11); unknown subcommand/flag and missing pair exits 2; N mappings parse from CLI+TOML, only mapping #1 executes (D-03) | CLI + unit | `cargo test cli_surface::help_per_role` / `cargo test cli_surface::usage_errors` / `cargo test config::n_mappings_flag_and_toml` | ❌ W0 | ⬜ pending |
| (plans assign) | 01 | 1 | OPS-03 | T-1-SC | `[profile.release]` contains panic=abort, lto=true, codegen-units=1, strip=true; musl static binary links (CI job: cargo zigbuild + file) | unit + CI job | `cargo test profile::release_flags` / CI `musl-static` job | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `Cargo.toml` + `rust-toolchain.toml` + `.gitignore` + `src/` — the entire crate does not exist yet
- [ ] `tests/cli_surface.rs` — covers OPS-01
- [ ] `tests/security_policy.rs` — covers SEC-01/SEC-02
- [ ] `examples/spike.rs` — yamux+snow spike; its tests are the D4 / Noise-constants evidence (Phase 1 criterion 5)
- [ ] `.github/workflows/ci.yml` — 3-OS matrix + musl job (OPS-03 CI evidence)
- [ ] Dev-deps (assert_cmd 2.2.2, predicates 3.1.4) and build tooling (cargo-zigbuild 0.23.4 + zig 0.17.0) — nothing detected yet

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| musl-static binary runs on the cloud relay | OPS-03 | – | Real target smoke run deferred to deployment; CI job proves link + file type |

*If none: "All phase behaviors have automated verification."*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending