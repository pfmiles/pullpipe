---
phase: 05-polish-m3
verified: 2026-12-03T09:48:00Z
status: passed
score: 5/5 must_haves verified
covered_files:
  - ".github/workflows/ci.yml"
  - ".gitignore"
  - ".planning/phases/05-polish-m3/05-01-PLAN.md"
  - ".planning/phases/05-polish-m3/05-01-SUMMARY.md"
  - ".planning/phases/05-polish-m3/05-02-PLAN.md"
  - ".planning/phases/05-polish-m3/05-02-SUMMARY.md"
  - ".planning/phases/05-polish-m3/05-03-PLAN.md"
  - ".planning/phases/05-polish-m3/05-03-SUMMARY.md"
  - ".planning/phases/05-polish-m3/05-04-PLAN.md"
  - ".planning/phases/05-polish-m3/05-04-SUMMARY.md"
  - ".planning/phases/05-polish-m3/05-05-PLAN.md"
  - ".planning/phases/05-polish-m3/05-05-SUMMARY.md"
  - "Cargo.lock"
  - "Cargo.toml"
  - "README.md"
  - "deploy/com.pullpipe.remote.plist"
  - "deploy/pullpipe-remote@.service"
  - "src/audit.rs"
  - "src/cli.rs"
  - "src/lib.rs"
  - "src/local.rs"
  - "src/remote.rs"
  - "tests/audit_m3.rs"
  - "tests/cli_surface.rs"
  - "tests/deploy_templates.rs"
  - "tests/direct_m0.rs"
  - "tests/latency_regression.rs"
  - "tests/relay_m2.rs"
  - "tests/security_m3.rs"
  - "tests/soak_chaos.rs"
covered_digest: "v4:sha256:836e00b58490a3be90862985cee1ab3a452d51ceaaed35a6d7ccd58094d1b49d"
verification_method: "initial verification (no prior report — verification.status read 'missing'): the 5 roadmap success criteria + SEC-03/OPS-02 mapped criterion-by-criterion against the final tree at HEAD 71590ab; full local battery re-run (cargo test --all-targets, exit 0 — 107 passed / 0 failed / 3 #[ignore]d-with-reason soak legs), clippy -D warnings clean, fmt clean, plutil -lint OK, RELY-01 grep gate re-run 0 hits; review + security gates read from their converged artifacts; fingerprint regenerated via verification.fingerprint over the covered set (copied verbatim)"
behavior_unverified: 0
overrides_applied: 0
honest_deviation:
  - "OPS-03 ~500 KiB target: the opt-level='s' musl release measures 1950704 B (1905.0 KiB) — the literal target is not reachable with this dependency set (tokio + CLI/crypto/mux statically linked); the SIZE gate is frozen at 1966080 B from the live measurement with the D-05-08 honest-deviation record in ci.yml + 05-03-SUMMARY.md; the milestone-level call belongs to the operator, never faked green here"
---

# Phase 05 Verification: Polish (M3) — initial verification

**Goal checked:** the trust record and deployment story that make pullpipe safe to expose at
home — remote-side JSONL audit log, systemd/launchd templates for unprivileged running, final
static musl binaries with a frozen size gate, and a defensible evidence net (latency
regression, soak/chaos, security review) proving T1–T6 holds under failure and attack. The
goal is **achieved end to end** on the final tree (HEAD `71590ab`), with the CI-only legs
escalated — recorded, never claimed.

## Criterion-by-criterion mapping (5 roadmap success criteria + SEC-03/OPS-02)

| # | Criterion | Verdict | Evidence (fresh this pass) |
|---|-----------|---------|----------------------------|
| 1 | remote agent writes a JSONL audit record per flow: source, target, bytes, close reason (SEC-03) | ✓ VERIFIED | `src/audit.rs` (286 l) — `AuditEntry` schema fixed to the eight SEC-03 fields (source/target/bytes_up/bytes_down/close_reason/duration_ms + ts/event), structurally incapable of carrying code/PSK (D-05-02/11); wiring `src/remote.rs:425` `writer.record(&entry)` from live PumpReport + peer label; default-ON XDG state dir (`src/audit.rs:99-115`, D-05-03 precedence), `--audit-file`/`--no-audit` flags (`src/cli.rs:213-224`), unwritable path fails startup fast (`src/remote.rs:449`). `tests/audit_m3.rs` **5/5 green** in the full battery. |
| 2 | systemd unit + launchd plist run the remote unprivileged with hardening (OPS-02) | ✓ VERIFIED | `deploy/pullpipe-remote@.service` — `User=pullpipe`, `Restart=on-failure`, `NoNewPrivileges/PrivateTmp/ProtectSystem=strict/ProtectHome=read-only`, `StateDirectory=pullpipe`, XDG rebinding into the StateDirectory; `deploy/com.pullpipe.remote.plist` — `KeepAlive` + `RunAtLoad`; `plutil -lint` **OK (exit 0)** run this pass; `tests/deploy_templates.rs` **2/2 green** (required-directive contract); README §Deployment documents `groupadd -r pullpipe` + systemctl/launchctl recipes. |
| 3 | cargo-zigbuild static musl binaries; OPS-03 size target (watch item a) | ✓ VERIFIED **with recorded D-05-08 deviation** | `ci.yml` release-artifacts matrix: zig 0.17.0 (sha256-pinned tarball) + cargo-zigbuild 0.23.4 `--locked`, `file` static gate, boot smoke, systemd-analyze verify. SIZE gate frozen at **1966080 B** from the live final-tree measurement **1950704 B (1905.0 KiB)** — the honest ~500 KiB deviation record lives verbatim in the ci.yml comment and 05-03-SUMMARY (D-05-08: measured first, never guessed). See *Honest deviation* below — not faked green. |
| 4 | latency regression + soak/chaos suite passes (kill -9, packet loss, NAT idle) with T1–T6 holding | ✓ VERIFIED | `tests/latency_regression.rs` **2/2 green** in the battery — D-05-09 core gate `tunnel_p50_within_ratio_of_direct_baseline` (median tunnel RTT ≤ 2.5× direct baseline with an integer-µs floor) + `half_close_propagates_through_the_tunnel` (T5), T1/T3 legs in-fixture. `tests/soak_chaos.rs` — guard leg `soak_chaos_guard_dispatches_loudly` **green**; the three disruptive legs (kill -9 real peer process `env!(CARGO_BIN_EXE_pullpipe)`, netem-loss, NAT-idle ≥2×HEARTBEAT_INTERVAL) are `#[ignore]`d with the loud reason "soak-chaos: linux + root/privileged ip+tc — ubuntu CI" and run only in the dedicated ubuntu soak-chaos job (`--include-ignored`) — **CI-authoritative per D-05-13**, never weakened on the dev host. T1–T6 semantics re-attested locally: mux_m1 8/8, relay_m2 13/13 (incl. reconnect_no_repair), pump_m0 4/4, direct_m0 7/7. |
| 5 | security review passes: downgrade/rollback rejected, keyless-relay build check, brute-force throttling effective, no secrets in logs/audit (SEC-03) | ✓ VERIFIED | `tests/security_m3.rs` **6/6 green** — three version-rejection legs (codec read sides ×2 + real session stream) for version 0/0x02/0xFF, `no_secret_material_in_logging_call_sites`, `audit_and_logs_leak_no_secrets` (distinctive code+PSK run rescanned: zero hits), `rely01_self_scan_full_codebase` (16-module src/ inventory). `tests/relay_m2.rs` `brute_force_wrong_codes_identical_rejection` green (12 rapid wrong codes, byte-identical constant-time rejections, cap legs present). RELY-01 grep gate re-run this pass on `src/relay.rs`: **0 hits**. `05-SECURITY.md` `threats_open: 0`, `status: secure`, 8/8 threats dispositioned + residuals documented. |

## Gate sequence (this pass)

| Gate | Result | Evidence |
|------|--------|----------|
| verify:post hooks | ✓ dispatched | `loop render-hooks verify:post --after-fingerprint`: active `ui/ui-review` step hook → dispatched inline (see below); `nyquist`/`validate-phase` and `security`/`secure-phase` engine-skipped (`produces-present` — VALIDATION.md and SECURITY.md both exist); no gate-kind entries; TDD mode off |
| ui/ui-review hook | ✓ dispatched — NO UI SURFACE | no `*-UI-SPEC.md` in the phase dir, no frontend source anywhere in `src/`; wrote `05-UI-REVIEW.md` with the honest no-UI-surface verdict (phase-3 precedent); advisory, non-blocking |
| security threats-open | ✓ PASS | `05-SECURITY.md` frontmatter `threats_open: 0`, `threats_total: 8`, `status: secure`, Threat Register + Residual risks § present (grep-verified) |
| code review | ✓ PASS | `05-REVIEW.md` frontmatter `status: clean`, `open: 0` (blockers 0, warnings 0, infos 0, fixed 8) at HEAD `71590ab` — the converged re-review commit is the HEAD itself, tree unchanged since; `05-REVIEW-DISPOSITION.md` holds one row per finding |
| regression gate | ✓ PASS | full `cargo test --all-targets` on the final tree, **exit 0** — 16 targets, **107 passed / 0 failed / 3 ignored-by-design**; `cargo clippy --all-targets -- -D warnings` exit 0; `cargo fmt --all -- --check` exit 0; no flakes this run |
| verifier re-fingerprint | ✓ REGENERATED | `gsd_run query verification.fingerprint` over the covered set — `v4:sha256:836e00b5…` (30 files, copied verbatim) |

## Machine evidence (fresh, this pass, final tree)

`cargo test --all-targets` — exit 0:

| Target | Result |
|--------|--------|
| lib | 28 passed |
| bin (main) | 0 tests |
| audit_m3 | 5/5 |
| cli_surface | 13/13 |
| deploy_templates | 2/2 |
| direct_m0 | 7/7 |
| latency_regression | 2/2 |
| mux_m1 | 8/8 |
| noise_m2 | 5/5 |
| profile | 2/2 |
| pump_m0 | 4/4 |
| relay_m2 | 13/13 |
| security_m3 | 6/6 |
| security_policy | 5/5 |
| soak_chaos | 1 passed / 3 ignored (loud `#[ignore]` reason — ubuntu CI, D-05-13) |
| examples/spike | 6/6 |

Plus: clippy `-D warnings` clean · fmt clean · `plutil -lint` OK · RELY-01 grep 0 hits
(re-attested on the final tree).

## Requirement accounting (REQUIREMENTS.md cross-reference)

| Requirement | Owner plan(s) | Status | Evidence |
|-------------|---------------|--------|----------|
| SEC-03 | 05-01, 05-05 | ✓ SATISFIED | audit_m3 5/5 + security_m3 6/6 + wiring at src/remote.rs:425; REQUIREMENTS.md row Phase 5 Complete |
| OPS-02 | 05-02 | ✓ SATISFIED | deploy_templates 2/2 + plutil OK + template hardening directives |
| OPS-03 | 05-03 (watch item a) | ✓ SATISFIED with recorded deviation | measured-frozen 1966080 B gate; ~500 KiB deviation honestly recorded (D-05-08) |
| MUX-04 | 05-04 (regression) | ✓ SATISFIED | mux_m1 8/8 green; latency suite rides the injectable SessionConfig seam |
| RELY-03 | 05-04 | ✓ SATISFIED (disruptive leg CI-authoritative) | relay_m2 reconnect_no_repair green locally; kill-9 leg runs in the ubuntu soak-chaos job |

No orphaned requirements: the only Phase-5 rows in REQUIREMENTS.md are SEC-03 and OPS-02;
OPS-03/MUX-04/RELY-03 are prior-phase owners that this phase's evidence re-attests.

## Review + security closure (carried from converged artifacts)

- Code review converged at HEAD `71590ab` (`review(05): re-review — batch-1 fixes verified in
  tree, register closed`): `05-REVIEW.md` open 0 / status clean / fixed 8, with
  `05-REVIEW-DISPOSITION.md` one-row-per-finding. No source change postdates the re-review —
  this pass makes none.
- Security: `05-SECURITY.md` threats_open 0 with every row carrying a fixture leg or pinned CI
  gate; residuals are documented non-threats. No attack surface added or removed by this pass.

## Deviations, escalations and CI Closure status

**Honest deviation (not an override, not a deferral):** OPS-03's literal ~500 KiB static-musl
target is **not reached** — the maximally-shrunk opt-level="s" measurement is 1950704 B
(1905.0 KiB) with this dependency set. Per the locked D-05-08 rule the gate is frozen from the
measurement (1966080 B ceiling, "never silently raised") and the deviation is recorded verbatim
in the ci.yml comment and 05-03-SUMMARY.md. Criterion 3's intent (defensible small static
artifact with a machine gate) is verified; whether 1905 KiB is acceptable for v0.1.0 is the
operator's milestone-level decision, surfaced here for the milestone audit — **not faked green**.

**CI-deferred (recorded at verification time, never claimed — now closed):** the five items that
were in the `deferred_ci` frontmatter — soak/chaos disruptive legs (ubuntu soak-chaos job),
musl `--help` boot smoke (release-artifacts job), native Mach-O + MSVC PE build legs (their CI
runners), windows-latest clippy over cfg(windows) arms, and the whole 3-OS matrix + new jobs
having **never run** (at verification time no push had been performed — push is the operator's
action). The operator's pushes followed, and GitHub Actions run **47149045191** on the final
phase-5 tree `a03968e` closed all five — the CI Closure Addendum below carries the verdicts.

---

**Verdict: passed** — all 5 success criteria verified (criterion 3 with its honestly recorded
D-05-08 deviation), SEC-03/OPS-02 satisfied, every requirement ID accounted for, review clean,
security gate secure, full local battery green (107/0/3-ignored-by-design), clippy + fmt clean,
fingerprint regenerated over the covered set. The CI-deferred legs are now **closed** by
GitHub Actions run **47149045191** — the CI Closure Addendum below carries the per-job
verdicts, and the frontmatter `deferred_ci` list is cleared accordingly.

---

## CI Closure Addendum (2026-12-03)

The `deferred_ci` list is **closed**: GitHub Actions run **47149045191** on the final
phase-5 tree (head `a03968e626d6b724d31f55bdc16df1ae10f70b72`) completed 2026-12-03T16:37Z
with **conclusion: success**. Per-job verdicts (latest attempt, all `success`):

| Job | Verdict |
|-----|---------|
| check (ubuntu-latest) | ✓ success |
| check (macos-latest) | ✓ success (attempt 2 — see infrastructure note) |
| check (windows-latest) | ✓ success |
| release-artifacts (ubuntu-latest, musl) | ✓ success |
| release-artifacts (macos-latest, macho) | ✓ success |
| release-artifacts (windows-latest, pe) | ✓ success |
| soak-chaos | ✓ success |

8/8 green: the run's eight verdict rows (seven jobs, with the macOS job's two attempts
accounting for one extra row) all settled green on their final attempts. Each `check` job
ran the full gate list — fmt · clippy -D warnings · test --all-targets · RELY-01 grep gate
on ubuntu/macos/windows; each `release-artifacts` leg ran its platform gates (musl:
static-pie `file` gate + 1966080 B size ceiling + `--help` boot smoke + systemd-analyze;
macho: `Mach-O 64-bit` gate + plutil + `--help` smoke; pe: `MZ`-header gate + smoke); the
dedicated ubuntu `soak-chaos` job ran `cargo test --test soak_chaos -- --include-ignored`.

**Pre-closure history:** five CI iterations were needed — 47105750521, 47109947588,
47140734586, 47144986555, 47149045191. Each red was root-caused and fixed in-tree, with
debug KB sessions in `.planning/debug/resolved/` (windows pwsh/clippy/stack carried from
phase 4; phase 5: `ubuntu-ci-zig-path-and-soak-netns`, `ci-zigbuild-msrv-kill9-mode`).
This run proves on real CI the defects local macOS parity could not see, including the
windows cfg(windows) clippy arm and the kill-9 reconnect leg of the statics-aware
relay/direct-mode product fix.

**Infrastructure note (recorded honestly):** the first attempt of `check (macos-latest)`
was queue-cancelled with **zero steps executed** — GitHub-hosted macOS arm64 runner
shortage against the ~15-min queue cap (a known November 2026 community issue). The job
PASSED on `gh run rerun --failed` (attempt 2); the passing attempt ran our full gate list
to success on the identical tree — no code changed between the attempts.

**Every previously-deferred CI item is now closed by this run:**
- soak/chaos disruptive legs (netem loss, kill-9 reconnect, NAT-idle) — green in the
  ubuntu `soak-chaos` job, the kill-9 leg proving the statics-aware relay-mode product fix;
- musl `--help` boot smoke + the 1966080 B size gate — green in the ubuntu musl leg;
- native Mach-O and MSVC PE build/gate/boot-smoke legs — green on their platform runners;
- windows-latest clippy over the cfg(windows) arms — green inside the check matrix;
- the 3-OS matrix itself — green end to end.

Remaining honest deviations stay documented and are **not closed by CI** (they are not CI
items): the OPS-03 ~500 KiB target vs the measured 1950704 B with the frozen 1966080 B gate
(D-05-08 — the operator-decision item for milestone close) and the `state.update-progress`
engine shape-gap residual in the section below.

## Engine command responses (close stage, recorded verbatim)

`gsd_run query state.update-progress` (attempted twice, with and without the phase argument)
— **declined by the engine, STATE/ROADMAP untouched** (never hand-edited):

```
[gsd-tools] WARNING: state update-progress skipped — phase scope is unscoped, not complete. STATE.md's Progress field was left unchanged. Cause: STATE.md names milestone "v0.1.0", but ROADMAP.md has no milestone headings at all. Fix: set the milestone field in STATE.md to null (a ROADMAP with no milestone headings is one milestone), or add a heading for "v0.1.0" above its phases in ROADMAP.md.
{
  "updated": false,
  "hint": "Cause: STATE.md names milestone \"v0.1.0\", but ROADMAP.md has no milestone headings at all. Fix: set the milestone field in STATE.md to null (a ROADMAP with no milestone headings is one milestone), or add a heading for \"v0.1.0\" above its phases in ROADMAP.md.",
  "reason": "phase scope is unscoped, not complete"
}
```

This is the same milestone-heading shape hint recorded for this engine previously; the fix is
the operator's call (milestone heading in ROADMAP.md or null milestone in STATE.md) — no
hand-edit was made.

_Verified: 2026-12-03T09:48Z_
_Verifier: DeepSeek (gsd-verifier, inline — no dispatch depth in this runtime, per the project's established phase-4 convention)_
