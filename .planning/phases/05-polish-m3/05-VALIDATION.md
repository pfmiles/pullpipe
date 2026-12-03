---
phase: "05"
slug: "polish-m3"
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-03"
validated: "2026-12-03"
---

# Phase 05 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Finalized by the retroactive Nyquist audit (validate-phase, #4972 closure) —
> every row re-attested against the shipped tree on 2026-12-03 against the
> verification digest `v4:sha256:836e00b5…`
> (`v4:sha256:836e00b58490a3be90862985cee1ab3a452d51ceaaed35a6d7ccd58094d1b49d`,
> 05-VERIFICATION.md, 2026-12-03T09:48Z) and its recorded CI-deferred authority list.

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

*(Rows audited against the shipped tree on 2026-12-03: every command below was
executed green in the verification battery recorded at 2026-12-03T09:48Z — 107 passed /
0 failed / 3 ignored-by-design — on a `src/`+`tests/` tree byte-identical to this HEAD,
re-verified this pass (`git diff 71590ab HEAD -- src/ tests/ …` is empty); a fresh
`cargo test --test audit_m3` re-run this pass returned 5/5 in 0.63 s. CI-only legs are
carried with an explicit CI-authoritative escalation — see Manual-Only. One threat-ref
correction applied; recorded in the audit trail.)*

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 05-01-1 | 01 | 1 | SEC-03 | T-05-01 | audit record carries no secret material by construction | unit + e2e | `cargo test --offline audit::` | ✅ | ✅ green |
| 05-01-2 | 01 | 1 | SEC-03 | T-05-01/T-05-02 | per-flow JSONL line lands at flow close with schema fields | fixture | `cargo test --test audit_m3` | ✅ | ✅ green |
| 05-01-3 | 01 | 1 | SEC-03 | — | CLI locks for audit flags | spawn | `cargo test --test cli_surface` | ✅ | ✅ green |
| 05-02-1 | 02 | 1 | OPS-02 | T-05-03 | templates carry unprivileged user + restart hardening directives | contract | `cargo test --test deploy_templates` | ✅ | ✅ green |
| 05-02-2 | 02 | 1 | OPS-02 | T-05-03 | README documents unit install + unprivileged run | doc | `grep 'Deployment' README.md` | ✅ | ✅ green (README §Deployment:46, groupadd:60 re-attested this pass) |
| 05-04-1 | 04 | 2 | — (success 4) | — | p50 tunnel RTT ≤ 2.5× direct; T1/T5 legs hold | benchmark | `cargo test --test latency_regression` | ✅ | ✅ green |
| 05-04-2 | 04 | 2 | — (success 4) | T-05-04 | kill -9 → listener survives + KK rebuild; netem loss → flows complete; NAT idle → traffic resumes | chaos (linux+root) | `cargo test --test soak_chaos -- --include-ignored` | ✅ | ✅ green (guard) · ⏳ 3 disruptive legs CI-deferred — see Manual-Only |
| 05-03-1 | 03 | 2 | OPS-03 (watch a) | T-05-05 | zigbuild musl static, size gate frozen on measurement | build gate | `stat` gate in ci.yml + local `cargo zigbuild` | ✅ | ✅ green (pre-freeze 1950704 B ≤ 1966080 B gate; D-05-08 deviation) · ⏳ boot smoke CI-deferred |
| 05-03-2 | 03 | 2 | OPS-03 (watch a) | T-05-05 | native Mach-O/PE artifacts with fixed toolchain | build gate | ci.yml per-OS jobs | ✅ | ⏳ CI-deferred (never run — no push) |
| 05-03-3 | 03 | 2 | OPS-02 (verify steps) | — | template lint steps (systemd-analyze/plutil) + soak job | CI | ci.yml steps | ✅ | ✅ green (plutil local) · ⏳ systemd-analyze CI-deferred |
| 05-05-1 | 05 | 3 | SEC-03 (success 5) | T-05-06 | hello version ≠ 1 rejected; audit lines contain no code/PSK | negative fixture | `cargo test --test security_m3` | ✅ | ✅ green |
| 05-05-2 | 05 | 3 | (success 5) | — (D-05-11; phase-4 RELY-02 caps) | rapid bad codes → byte-identical constant-time rejection, cap bites | fixture | `cargo test --test relay_m2` | ✅ | ✅ green |
| 05-05-3 | 05 | 3 | (success 5) | T-05-06/07 | 05-SECURITY.md dispositions + gate re-runs | audit | `cargo test --test relay_m2 && cargo test --test noise_m2` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ⏳ CI-deferred (recorded, never claimed) · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] none — existing infrastructure (tokio fixtures, assert_cmd, the in-test session harness) covers all phase requirements; no new framework install. Re-verified present on the final tree this pass: `tests/audit_m3.rs`, `cli_surface.rs`, `deploy_templates.rs`, `direct_m0.rs`, `latency_regression.rs`, `mux_m1.rs`, `noise_m2.rs`, `profile.rs`, `pump_m0.rs`, `relay_m2.rs`, `security_m3.rs`, `security_policy.rs`, `soak_chaos.rs` + the `check` / `release-artifacts` / `soak-chaos` jobs in `.github/workflows/ci.yml`

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| 3-OS `check` matrix (fmt · clippy -D warnings · test --all-targets · RELY-01 gate) on ubuntu/macos/windows + windows clippy over cfg(windows) arms | all (phase gate) | spawn-heavy suites on this macOS host are SIGKILLed by the host security agent; the windows cfg cannot compile here | `.github/workflows/ci.yml:4-23` — **never run on the phase-5 tree** (no push performed); the phase-4 windows defects (needless_return, /STACK 8 MiB, pwsh RELY-01) are fixed in-tree, definitive proof lands on the next windows CI run |
| soak/chaos disruptive legs (kill -9 real peer, netem loss, NAT idle) | success 4 | linux + root + ip/tc required | ubuntu `soak-chaos` job: `cargo test --test soak_chaos -- --include-ignored` (ci.yml:120-134); the non-ignored guard `soak_chaos_guard_dispatches_loudly` ran green locally this audit |
| musl static + size gate + `--help` boot smoke | OPS-03 watch (a) | Linux static-pie binary cannot exec on the macOS dev host | ci.yml:81-87 (`file` static grep · `stat -c%s ≤ 1966080` · `--help`); local evidence = the pre-freeze build measurement (1950704 B, D-05-08) only |
| systemd-analyze verify of the unit | OPS-02 | systemd tooling absent on the macOS dev host | ci.yml:88-90, musl leg of `release-artifacts` |
| native Mach-O + MSVC PE release legs | OPS-03 watch (a) | macOS/Windows runners only; dev host has no MSVC toolchain | ci.yml:92-112 (Mach-O grep + plutil lint + smoke; PE `MZ`-header gate + size sanity + smoke). `plutil -lint` ran green locally this audit |

**Escalate — CI-authoritative:** every item above is recorded as deferred, never
claimed green. The three new jobs (`check` matrix, `release-artifacts`, `soak-chaos`)
have **never run** on the phase-5 tree — no push performed (push is the operator's
action). The CI Closure Addendum in 05-VERIFICATION.md therefore stays **PENDING**
until the operator pushes and the Actions run is read, exactly as phase 4 recorded
its own 3-OS escalation before its addendum closed on run 47035522909.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or named CI authority
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 60 s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved — Nyquist validation audit completed 2026-12-03; all 11
per-task rows re-attested on the shipped tree (9 fully green locally, 05-03-1 green on
the recorded pre-freeze measurement, 05-03-2 carried as pure CI-deferred), success
criterion 3 recorded with its locked D-05-08 deviation (never faked green), SEC-03/
OPS-02 satisfied, one threat-ref correction applied, the CI-deferred authority list
recorded and never claimed. Auditor: DeepSeek (gsd-nyquist-auditor, inline).

## Audit Notes (Nyquist finalization, 2026-12-03)

- **Method:** retroactive State-A audit run inline (no dispatch depth available in
  this runtime, per the project's established phase-4 convention). Evidence base:
  the 05-VERIFICATION.md record at HEAD `d77d351` (digest
  `v4:sha256:836e00b58490a3be90862985cee1ab3a452d51ceaaed35a6d7ccd58094d1b49d`,
  30 covered files, copied verbatim), re-anchored this pass — `git diff 71590ab HEAD
  -- src/ tests/ .github/workflows/ci.yml Cargo.toml Cargo.lock deploy/` is empty, so
  the 09:48Z machine battery (107/0/3, clippy/fmt clean) still holds; plus a fresh
  `cargo test --test audit_m3` → 5/5 (0.63 s) run this pass.
- **SC3 reads as DEVIATION (locked D-05-08):** the musl release measures **1950704 B
  (1905.0 KiB)** against the ~500 KiB OPS-03 target; the CI size gate is frozen at
  **1966080 B** from the live measurement (ci.yml:70-86 comment + gate, verbatim;
  05-03-SUMMARY.md:12/30/42/79; 05-SECURITY.md residual). Recorded honestly as a
  deviation — never faked green; whether 1905 KiB is acceptable is the operator's
  milestone-level decision.
- **Threat-ref correction (draft map vs register):** row 05-05-2 cited T-05-07, but
  the brute-force identical-rejection leg is the D-05-11 re-attestation of phase-4's
  RELY-02 anti-abuse caps (05-SECURITY.md "Re-attestations"), not the phase-5
  register's T-05-07 (secrets in logs) — corrected to "— (D-05-11; phase-4 RELY-02
  caps)". No verification was weakened by any row edit.
- **Escalate:** the CI-deferred authority list (soak/chaos ubuntu job · musl boot
  smoke · Mach-O/PE legs · windows clippy · the never-run 3-OS matrix) — recorded,
  never claimed; CI Closure Addendum stays PENDING until the operator pushes.
- **Engine shape gap (Task B, no hand-edit made):** `state.update-progress` re-declined
  verbatim 2026-12-03 (STATE names milestone v0.1.0; ROADMAP has no `## Milestone …`
  headings); `roadmap validate` returns `{"warnings": []}` — the engine does not flag
  the shape its own verb requires, and no verb upserts milestone headings (milestone:
  complete/archive-quick/release-tags; roadmap: analyze/milestone-scope/get-phase/
  update-plan-progress/annotate-dependencies/validate/upgrade — the heading code in
  roadmap-upgrade.cjs/phase.cjs is read-side only; health classifies ROADMAP content
  as not-repairable). STATE.md progress already reads 100% (5/5) from `phase.complete`,
  so the declined metric is moot. Suggested engine-side fix: an additive
  `roadmap upsert-milestone-heading <v0.1.0>` verb (phase.cjs's insert path as template).

## Validation Audit 2026-12-03

| Metric | Count |
|---|---|
| Gaps found | 11 |
| Resolved | 10 |
| Escalated | 1 |
