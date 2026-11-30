---
phase: "01"
slug: "scaffolding-toolchain"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-10-22"
---

# Phase 01 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.
> Retroactive verification (gsd-secure-phase) of the completed phase against the
> committed implementation. Register authored at plan time from the four parseable
> `<threat_model>` blocks in 01-01..01-04-PLAN.md.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Operator → CLI arguments / env | argv/PULLPIPE_CONFIG into the process (typed parsing only) | listen/target values, opt-in flags |
| TOML config file → Config loader | User-controlled file content into validation | listen/target mappings |
| Config validation → socket layer | Policy decisions precede any listener existence | boolean accept/reject |
| Network → listening socket | Bound sockets accept external connections (Phase 2+; this phase binds only) | TCP streams |
| Test harness → spawned binary | assert_cmd/std::process spawns the real binary with attacker-shaped argv/env | CLI surface |
| Config file (temp TOML) → binary | Test-authored config crossing the same loader boundary as production | TOML content |
| Suite output → CI consumers | Test names/output are the phase's feedback signal | status |
| Package registries (Homebrew, rustup, crates.io) → dev machine | Third-party build tooling + cross-target std | toolchain binaries |
| Repo workflow file → GitHub Actions runners | ci.yml definition as attack surface for PR-supplied changes | shell steps |
| Artifact (musl binary) → file check | Staticness claim crossing from build output to OPS-03 | build artifact |
| crates.io → dev-dependency graph | yamux/snow/tokio-util/futures enter the test/dev build graph only (D-08) | crate sources |
| Spike code → future phases | Pins recorded here become the assumptions Phase 3/4 design against | design constants |
| Report/project docs → repo | Findings written into tracked planning artifacts only | documents |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-1-01 | Information Disclosure | CLI listen surface (SEC-01) | high | mitigate | Loopback hard default: `check_listen` in src/policy.rs:8-38 refuses every non-loopback `listen` with the locked string (`…require --allow-non-loopback (pullpipe defaults to loopback-only binding — SEC-01)`) on both flag and TOML paths via shared `Config::validate()` (src/policy.rs:41-49); opt-in `--allow-non-loopback` (src/cli.rs:102, 135 — line-shifted by Phase 2's `dial_timeout`/example copy; flag unchanged) logs the locked warning (src/policy.rs:31-37). `Config::validate()` runs before any role body (src/main.rs:23-26). Proven by `policy::loopback_range_ok` and tests/security_policy.rs `refuses_non_loopback` / `warns_then_binds_non_loopback` / `rejects_non_loopback_toml`. | closed |
| T-1-02 | Elevation of Privilege | Privileged-port binding (SEC-02) | medium | mitigate | Pre-bind reject in the same `validate()` for every mapping port below 1024 (`(<1024)` locked copy) and port 0, hint leading with the unprivileged-port remedy (src/policy.rs:10-22); identical on CLI and TOML surfaces; no socket constructed before validation (`Config::validate()` in src/main.rs:25 precedes `local::run`; `RelayArgs::validate()` precedes `TcpListener::bind` in src/relay.rs). Socket-free by construction: `validate_is_io_free` structural guard (src/policy.rs:112-136) and tests/security_policy.rs `rejects_privileged_port` / `rejects_privileged_port_toml`. | closed |
| T-1-03 | Tampering | Crafted/hostile TOML config (typos, unknown fields, injected values) | medium | mitigate | `#[serde(deny_unknown_fields)]` on `TomlConfig` and `TomlMapping` (src/config.rs:148-149, 157-158) + typed parse-to-validate through the SAME `SocketAddr`/`TargetAddr` parsers as the CLI path; parse errors carry file path + line (src/config.rs:111-129); `toml` crate has no eval-like features. Proven by `config::strict_toml_rejects_unknown_field` (src/config.rs:303-327) and 01-02's TOML-parity policy tests. | closed |
| T-1-04 | Tampering | Build toolchain install (zig via Homebrew, cargo-zigbuild, rustup targets) | medium | mitigate | Version-pinned pair verified at install: `zig version` → 0.17.0 and `cargo-zigbuild --version` → 0.23.4 (re-verified 2026-10-22). Re-gated on this machine 2026-11-30: zig still 0.17.0 ✓; `cargo-zigbuild --version` now 0.24.0 — drifted past the recorded 0.23.4 pin (dev-machine Homebrew drift). Controls intact: same OK/Approved "Tool, not a dep" legitimacy verdict (RESEARCH.md), no shipped artifact depends on it — CI's musl-static job builds with plain `cargo build --release` + rustup target, never cargo-zigbuild, and 3-OS CI is the factual runtime authority. Tooling never part of the shipped binary (cargo-zigbuild audited as "Tool, not a dep", absent from Cargo.toml); release artifacts built from the committed manifest + lockfile (Cargo.lock tracked). | closed |
| T-1-05 | Spoofing | PR-supplied ci.yml changes running on Actions runners | medium | mitigate | Only widely-used pinned actions: actions/checkout@v4, dtolnay/rust-toolchain@stable, Swatinem/rust-cache@v2 (.github/workflows/ci.yml:11-15, 22-25); workflow references no secrets and contains no release/publish steps this phase (fmt/clippy/test matrix + musl static build + `file` staticness check only), so a compromised PR workflow has no credential or publish surface; the 3-OS matrix runs the same security tests that pin the locked copy. | closed |
| T-1-06 | Tampering | Dev-dependency supply chain (yamux 0.14.1, snow 0.10.0, tokio-util 0.7.20, futures 0.3.34) | medium | mitigate | All four pinned exactly under `[dev-dependencies]` only (Cargo.toml:21-27, D-08) — the release binary never links them; Cargo.lock committed; dev-only structure machine-proven by `spike_deps_are_dev_only` (examples/spike.rs:242); RESEARCH.md Package Legitimacy Audit marks all four OK/Approved. A compromised dev crate can at worst perturb the spike's test run, never the release binary. | closed |
| T-1-SC | Tampering | cargo installs | high | mitigate | Package-legitimacy gate: RESEARCH.md Package Legitimacy Audit table (01-RESEARCH.md:130-150) covers every crate this phase fetches with zero `[ASSUMED]`/`[SUS]` rows (all OK; "No SLOP, no SUS") — no blocking human checkpoint required by policy; all versions pinned exactly in Cargo.toml and Cargo.lock committed. | closed |

*Status: open · closed · open — below {block_on} threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-1 | 01-03-SUMMARY.md ## Threat Flags (row 1) | cargo-zigbuild install was mediated by the machine's own user-configured `ustc` registry mirror (index + crate mirror-served). Accepted: the mirror is the machine's own configured registry; crate legitimacy per RESEARCH audit (cargo-zigbuild row OK); the tool never enters the shipped binary. | Developer (01-03-SUMMARY) | 2026-10-22 |
| AR-2 | 01-03-SUMMARY.md ## Threat Flags (row 2) | The repaired zig libLLVM.dylib ships from the user-configured Aliyun Homebrew bottle mirror. Accepted: formula bottles are pinned/hashed from homebrew-core upstream; the 0.17.0 version gate was re-verified after repair; no repository inputs influence the dev toolchain. | Developer (01-03-SUMMARY) | 2026-10-22 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-10-22 | 7 | 7 | 0 | gsd-security-auditor — secure-phase (L1, asvs_level 1) |
| 2026-11-30 | 7 | 7 | 0 | gsd-security-auditor — secure-phase (L1, asvs_level 1; current-tree re-verification incl. Phase-2 delta) |

Verification method (L1): each `mitigate` disposition checked against the committed
implementation — src/policy.rs, src/config.rs, src/cli.rs, src/main.rs, src/relay.rs,
Cargo.toml (pins, dev-dependencies, release profile), committed Cargo.lock,
.github/workflows/ci.yml, and 01-RESEARCH.md's audit table — plus re-run of the two
toolchain version gates on this machine.

**Environment limitation (cited, not a finding):** the two spawn-based suites
(tests/cli_surface.rs, tests/security_policy.rs) are locally red only via this dev
machine's host security supervisor SIGKILL (`code=<interrupted>`, `unix_wait_status` 9,
zero assertion failures) — recorded in 01-02-SUMMARY.md ## Environment Limitations as
user-approved local-red/CI-green, with the 3-OS GitHub Actions CI (01-03, D-06) as the
definitive run. Every disposition above is verified at source level and by the
committed test contracts; none depends on the locally-red spawn suites.

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-10-22

## Security Audit 2026-10-23

| Metric | Count |
|---|---|
| Threats found | 7 |
| Closed | 7 |
| Open | 0 |

## Security Audit 2026-11-30

| Metric | Count |
|---|---|
| Threats found | 7 |
| Closed | 7 |
| Open | 0 |

Re-verification against the post-Phase-2 tree (delta since 2026-10-23: Cargo.toml adds pinned release dep `socket2 =0.6.5` and tokio `time`/`sync` features; Cargo.lock +1; src/cli.rs gains the T-2-01 empty-host rejection in `TargetAddr::parse_str` plus `--dial-timeout`; src/relay.rs comment-only; src/lib.rs adds the pump module; src/local.rs/src/remote.rs carry the Phase-2 pump wiring). Every Phase-1 mitigation holds at L1: src/policy.rs, src/config.rs, src/main.rs, .github/workflows/ci.yml, tests/security_policy.rs unchanged; both listener binds still validate-before-bind (src/main.rs:25 → local.rs:154; src/relay.rs:21 → :22); `--allow-non-loopback` opt-in present (src/cli.rs:102, 135) with the locked warning copy; pinned CI actions and no-secrets/no-publish workflow unchanged; dev-deps still exact-pinned and dev-only (spike_deps_are_dev_only intact); all manifest pins exact with Cargo.lock tracked. T-1-04 toolchain re-gated on this machine: zig 0.17.0 ✓, cargo-zigbuild 0.24.0 (drifted past the 0.23.4 pin; controls intact — tool never in the shipped binary, CI musl-static builds without it, 3-OS CI remains the runtime authority). New Phase-2 attack surfaces (hello codec, ready pool, dial timeout) are registered and closed in 02-SECURITY.md (verified, threats_open: 0), joined in Phase-1's register only as the noted drift. No open threats at or above block_on: high.
