---
phase: 01-scaffolding-toolchain
verified: 2026-12-02T09:10:39Z
status: passed
score: 13/13 must-haves verified
covered_files: [".gitattributes", ".github/workflows/ci.yml", ".gitignore", ".planning/PROJECT.md", ".planning/phases/01-scaffolding-toolchain/01-01-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-01-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-02-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-02-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-03-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-03-SUMMARY.md", ".planning/phases/01-scaffolding-toolchain/01-04-PLAN.md", ".planning/phases/01-scaffolding-toolchain/01-04-SUMMARY.md", "Cargo.lock", "Cargo.toml", "README.md", "examples/spike.rs", "rust-toolchain.toml", "rustfmt.toml", "src/cli.rs", "src/config.rs", "src/lib.rs", "src/local.rs", "src/logging.rs", "src/main.rs", "src/policy.rs", "src/pump.rs", "src/relay.rs", "src/remote.rs", "tests/cli_surface.rs", "tests/profile.rs", "tests/security_policy.rs"]
covered_digest: "v4:sha256:941e34beb3a9da588fd40004a7b1425b86f340b8aa515c2d022a7dfb1ea14078"
behavior_unverified: 0 # Count of ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truths (present + wired, behavior not exercised); each is detailed in behavior_unverified_items below (and in human_verification when status is human_needed)
overrides_applied: 0 # Count of PASSED (override) items included in score
overrides:
  - must_have: "tests/cli_surface.rs and tests/security_policy.rs pass locally under cargo test (and cargo test --all-targets is green locally)"
    reason: "HISTORICAL — documentation-only, carried forward unchanged; never applied in this pass (overrides_applied stays 0). The dev-host supervisor SIGKILL limitation this override was accepted for (user option 2, local-red/CI-green, 2026-10-21) was already gone in the 2026-11-30 pass, where the must-have was marked VERIFIED and the override retired. This pass: cargo test --all-targets is fully green locally (35 tests, 0 failed), so the underlying code again satisfies the must-have outright. The tests were never weakened, renamed, or skipped at any point."
    accepted_by: "user (option 2, 2026-10-21) — superseded 2026-11-30"
    accepted_at: "2026-10-21T16:11:41Z"
re_verification:
  previous_status: passed
  previous_score: 13/13
  gaps_closed:
    - "WR-01 closed: CI no longer installs latest-stable while the repo pins 1.85 — dtolnay/rust-toolchain is pinned to its stable-branch SHA (39008827e6b4319a349e9a42dfc90579dd25f1ca), which keeps rust-toolchain.toml autodetect, so CI and local builds validate the same repo-pinned channel (run 46575291786 green on 3 OSes)."
    - "WR-02 closed: all three actions are referenced by full commit SHAs — checkout@11d5960a326750d5838078e36cf38b85af677262 (#v4), Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 (#v2), dtolnay/rust-toolchain@39008827e6b4319a349e9a42dfc90579dd25f1ca (#stable branch)."
    - "WR-03 closed as false-positive: the experimental removal of `rustup target add` (b2ca0ba) broke the musl-static job (E0463 — the dl-related crate needs the target std the action's `targets` input does not fully install on this combo); the line was restored in bd6e048 and run 46575291786 proves it load-bearing (step 'Run rustup target add x86_64-unknown-linux-musl' → success; musl-static job green; terminal `file | grep` gate step green)."
    - "Stale-coverage window closed: every covered-set file changed since the previous pass was re-verified against the current tree — ci.yml (WR-01/02/03 fixes), src/cli.rs (+1: allow_hyphen_values on --dial-timeout, phase-2 D-03 fix), src/remote.rs (phase-2 WR-07/IN-03/04/06 fixes), .planning/PROJECT.md (appended rows only; D4/Noise decision cells untouched)."
    - "Previously deferred D-2 leg closed: tests/cli_surface.rs dial_timeout_parse is GREEN this pass (allow_hyphen_values fix 969eccb) — the exit-2 naming --dial-timeout contract now holds, cargo test --all-targets is fully green locally. Dropped from deferred."
    - "Previously observed R2 closed: tests/pump_m0.rs pump_m0::t2_fin_vs_rst is GREEN this pass (MSG_PEEK fixture fix) — the forced RST now reads as an error. Recorded only for completeness; pump_m0 was outside the phase-1 surface."
    - "Stale-refresh closure (this pass): the six phase-3-M1-changed covered files (Cargo.toml, examples/spike.rs, src/lib.rs, src/local.rs, src/pump.rs, src/remote.rs — commits 81fba14/81d7060/244a495/a613cda) re-verified against every phase-1 contract on the current tree. The one literal line they touch — D-08's dev-only edge set — is the transition the phase-1 goal itself anticipates ('before M1/M2 commit to them') and 01-CONTEXT.md D-08 pre-authorizes ('Phase 3/4 introduce the validated versions when they actually use them'); plan 03-01 task 1 executed it at IDENTICAL =pins with snow/assert_cmd/predicates remaining dev-only and the spike's manifest-invariant test re-encoded to machine-check the promotion. No regression; see the delta table."
    - "Docs-only .gitignore change re-covered (this pass): e7208ae appended `.planning/ui-reviews/` to .gitignore — the transient ui-review scratch dir the prior pass's anti-pattern section had flagged as pre-existing untracked noise. The whole covered-set diff since the prior pass (57e9f69..HEAD) is exactly this one 2-line file; `/target` and `.planning/milestone.lock` lines unchanged. Documentation-only — cannot regress any phase-01 truth."
  gaps_remaining: []
  regressions: [] # No phase-1-verified item broke this pass: the sole covered-set delta is .gitignore (e7208ae — a docs-only append of .planning/ui-reviews/ to the ignore list, +2/−1). No source, test, manifest, lockfile, workflow, or decision file changed. CI run 46845518994 is green on the current head; full local cargo test green after 43c292f.
deferred:
  - truth: "OPS-03's '~500 KiB' binary-size target (REQUIREMENTS.md wording) vs the current 1.8 MiB musl artifact (last measured 1,849,264 bytes on the 2026-12-01 pass; NOT re-measured this pass — the dev host's local release/static linker remains unavailable per the local-red/CI-green contract, so the figure is carried as last-measured, not re-claimed)"
    addressed_in: "Phase 5"
    evidence: "ROADMAP Phase 5 goal carries 'final ~500 KiB static musl binaries'; plan 01-03's flagged-assumption disposition + RESEARCH A3 record the size as a Phase 5 optimization checkpoint, not a Phase 1 gate (Phase 1 gates on static + stripped + machine-verified link type; RESEARCH expects the clap+tokio skeleton at ~1–2 MiB stripped, so 1.8 MiB is in the expected band). Informational — no verdict impact."
advisory:
  - finding: "The musl-static CI gate accepts `static-pie linked` alongside `statically linked` — an artifact whose `file` output is static-pie would pass the job although the plan-literal phrase 'statically linked' is absent."
    category: security
    reason: "Judgment-tier evaluation of the OPS-03 prohibition: both accepted alternatives assert a STATIC link type (static-pie is file's wording for a static PIE binary, which is still statically linked); a dynamically-linked artifact matches neither alternative, grep remains the terminal pipeline element, so a phrase-less/dynamic artifact still fails the job — the prohibition's stated purpose ('a dynamically-linked artifact can never ship under a static claim') is preserved. Human-resolved by the user's own CI fix + 01-UAT.md all-green confirmation (2026-10-23), re-confirmed by run 46575291786's green file-gate step, and RE-VALIDATED THIS PASS against today's ci.yml (2026-12-02): the covered-set diff 57e9f69..HEAD is empty for ci.yml and line 29 is byte-identical `file ... | grep -qE 'statically linked|static-pie linked'` (verified by direct line read, `      - run: file target/x86_64-unknown-linux-musl/release/pullpipe | grep -qE 'statically linked|static-pie linked'`). The fresh CI run 46845518994's green musl-static job re-confirms the gate still operates as worded."
    evidence_status: "no failing test; judged against prohibition rationale + user resolution (01-UAT.md, 2026-10-23) + run 46575291786 + run 46845518994 (green musl-static job on current head 43c292f) + current-tree direct read of ci.yml:29 (2026-12-02); carried forward with refreshed re-validation note"
---

# Phase 1: Scaffolding & Toolchain Verification Report

**Phase Goal:** A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — three roles in one binary, loopback-default binding, privileged-port rejection, rathole-style musl-static release profile — plus a decision-producing spike that pins yamux for D4 and the Noise pattern constants before M1/M2 commit to them.
**Verified:** 2026-12-02T09:10:39Z
**Status:** passed
**Re-verification:** Yes — STALE-verification re-run on the resume-at-gates route (#4682/#5118/#4623), the SECOND refresh this session. The prior report (`passed`, 13/13, digest `v4:sha256:ee6cb09f…`, 2026-12-02T07:53:14Z, written at HEAD `57e9f69`) went stale because exactly ONE covered file changed after that pass: **`.gitignore`** — commit e7208ae ("chore: ignore transient ui-review scratch dir") appended the single line `.planning/ui-reviews/`. The same 13-truth set is re-established unchanged (none dropped, none added), every truth's evidence was confirmed not to have changed, and the fingerprint was recomputed through the CLI (`v4:sha256:941e34be…`).

**MVP-mode note (advisory, per user-approved direction):** ROADMAP.md marks this phase `Mode: mvp`, but its goal is a scaffolding/toolchain goal, NOT a user story. Per the user-approved direction recorded in earlier reports, standard goal-backward verification was applied against the ROADMAP goal + its 5 success criteria + the four PLAN frontmatter must-haves instead of the MVP user-story guard; the User Flow Coverage section is not applicable. No verdict impact.

## Why This Report Went Stale, and the Single-File Re-Check

The prior report certified the tree as of 2026-12-02T07:53:14Z (HEAD 57e9f69). Since then five commits landed (8ecb9da, e5fb3b3, e7208ae, 55770c4, 43c292f). Verbatim covered-set diff check this pass (`git diff 57e9f69..HEAD --stat` over all 31 covered files) returns exactly:

```
 .gitignore | 3 ++-
 1 file changed, 2 insertions(+), 1 deletion(-)
```

- **8ecb9da** "docs(01): refresh verification report after M1 shared-surface changes" — touched only `.planning/phases/01-scaffolding-toolchain/01-VERIFICATION.md`, which the fingerprint never counts.
- **e5fb3b3** "docs(02): refresh verification report…" — touched `.planning/STATE.md`, `.planning/state.json`, `.planning/phases/02-direct-mode-m0/02-VERIFICATION.md` — none in the phase-01 covered set.
- **e7208ae** "chore: ignore transient ui-review scratch dir (.planning/ui-reviews/)" — **the one covered-file change**: `.gitignore` gains `.planning/ui-reviews/`; the existing `/target` and `.planning/milestone.lock` lines are untouched.
- **55770c4** "docs(02): reconcile review disposition ledger…" — touched only `02-REVIEW-DISPOSITION.md` — not covered.
- **43c292f** "fix(03): heartbeat liveness counts elapsed silent windows after drain-first poll…" — `src/session.rs` only (+66/−25). `src/session.rs` is a phase-3 module and is NOT in the phase-01 covered set.

**.gitignore re-check (this pass, direct read):** the file now contains exactly

```
/target
.planning/milestone.lock
.planning/ui-reviews/
```

`git check-ignore -v` confirms both `.planning/milestone.lock` and `.planning/ui-reviews/` are ignored today. This is a documentation-only change: it cannot build, link, parse, dial, bind, or assert anything. The prior pass's anti-pattern footnote (pre-existing untracked `.planning/ui-reviews/` plus a modified 02-VERIFICATION.md) is now fully resolved — the scratch dir is ignored by the covered change, 02-VERIFICATION.md was committed in e5fb3b3, and `git status --short` is empty (clean tree at HEAD 43c292f).

**Per-file regression probe (evidence gate, #3304):** `git log --since="2026-12-02T07:53:14Z"` over each covered file returns exactly one hit — `.gitignore` (e7208ae). No other covered file was modified since the prior `verified:` timestamp; no debt markers exist anywhere in the delta; no new-scope anti-pattern finding is possible on a two-line ignore-list append.

## Fresh Evidence This Pass (behavioral citations; the full suite was NOT re-run)

| Evidence | Verdict | Verified how |
|----------|---------|--------------|
| GitHub Actions run **46845518994** — "fix(03): heartbeat liveness counts elapsed silent windows after drain-first poll…", headSha `43c292f67121d3286b427fa3ddda0055c84e7196` (= current HEAD), completed **success** | ✓ ALL FOUR JOBS GREEN | Independently re-confirmed this pass via `gh run view 46845518994 --json jobs`: `check (ubuntu-latest)`, `check (macos-latest)`, `check (windows-latest)`, `musl-static` — all `success` with zero failed steps |
| Local full `cargo test` green after 43c292f | ✓ GREEN | Executor-provided evidence (per dispatch contract, the full suite is not re-run by this pass); consistent with the independently confirmed CI green on the same commit |
| ci.yml:29 `file`-gate wording | ✓ byte-identical | Direct line read this pass: `      - run: file target/x86_64-unknown-linux-musl/release/pullpipe | grep -qE 'statically linked|static-pie linked'` — grep last in pipe; ci.yml diffstat empty since the prior pass |

This run is the first Actions run on the current tree and re-arms the authoritative 3-OS + musl-static evidence for HEAD 43c292f (the prior pass had to note that no post-M1 run existed; that gap is now closed by this run).

## Goal Achievement

### Observable Truths

The SAME 13 truths as the prior report, re-established unchanged — none dropped, none added. No truth is ⚠️ PRESENT_BEHAVIOR_UNVERIFIED; no truth carries a live override; the historical override is carried as documentation only. The sole covered-file delta (.gitignore) touches none of their evidence: every source, test, manifest, lockfile, workflow, and decision file a truth cites is bit-identical since the prior pass (diffstat-empty), and the fresh CI run 46845518994 + full local suite green on 43c292f re-confirm the behavioral legs.

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1 (OPS-03): `cargo build --release` from the locked release profile (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true`) produces a small static binary | ✓ VERIFIED | Cargo.toml unchanged this window (diffstat empty) — `[profile.release]` still carries the four flags, release-only, 'never under dev/test' comment intact; `tests/profile.rs release_flags` structural assertion unchanged. Static-linkage leg is CI-owned and freshly re-armed: run 46845518994's `musl-static` job green on HEAD 43c292f (file-gate step → success). |
| 2 | SC2 (OPS-01): One binary dispatches all three roles (`local`/`remote`/`relay`), each with working `--help` and argument validation | ✓ VERIFIED | src/cli.rs / src/main.rs diffstat-empty this window (only e7208ae's .gitignore changed). `cli_surface::help_per_role` unchanged and green (fresh full local `cargo test` after 43c292f; CI check ×3 green). |
| 3 | SC3 (SEC-01): Local binding hard-defaults to `127.0.0.1`; any non-loopback bind requires an explicit option and prints a warning | ✓ VERIFIED | src/policy.rs diffstat-empty — the locked copy (RESEARCH Pattern 3 verbatim, `is_loopback()` semantics, socket-free module) is untouched. `security_policy::refuses_non_loopback` unchanged and green (fresh full local suite + CI). |
| 4 | SC4 (SEC-02): A privileged port (<1024) fails immediately at startup with a clear, actionable error | ✓ VERIFIED | src/policy.rs unchanged — `privileged port {p} (<1024). Choose a port in 1024..=65535, or run with elevated privileges (root on unix, administrator on Windows).`; unprivileged remedy leads. `security_policy::rejects_privileged_port` green via the fresh full local suite. |
| 5 | SC5 (criterion 5): The decision-producing spike passes — yamux 0.14.1 half-close→FIN, reset→RST under a tokio glue task with explicit Configuration; snow 0.10.0 accepts `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` + KK reconnect — recorded in PROJECT.md Key Decisions | ✓ VERIFIED | examples/spike.rs and .planning/PROJECT.md diffstat-empty this window; the spike's six `#[test]`s unchanged (green in the fresh full local suite and on all three CI OSes). PROJECT.md D4/Noise cells still the locked sentences (prior pass re-read stands; file bit-identical since). |
| 6 | T6 (01-01, D-01/D-04): With zero mapping flags, mappings resolve from `PULLPIPE_CONFIG` or the XDG default and pass through the same `Config::validate()` | ✓ VERIFIED | src/config.rs and src/main.rs diffstat-empty — resolve/validate path untouched (validation still runs in main before any role body). Config unit tests green in the fresh full suite. |
| 7 | T7 (01-02 suite truths): The spawn-based behavioral suites (`tests/cli_surface.rs`, `tests/security_policy.rs`) exist with the mandated names and assert the locked copy | ✓ VERIFIED | Both test files diffstat-empty — never weakened, renamed, or skipped. Full local `cargo test` green after 43c292f plus CI check ×3 green on the same head. |
| 8 | T8 (01-03 toolchain pair): `zig version` prints 0.17.0 and cargo-zigbuild 0.23.4 is on the dev machine | ✓ VERIFIED | Machine-state truth; unchanged by any covered-file delta this window (no toolchain file changed). Carried from the prior pass's live re-run, which nothing this window could invalidate. |
| 9 | T9 (01-03 musl build): `cargo zigbuild --release --target x86_64-unknown-linux-musl` succeeds and `file` reports `statically linked` | ✓ VERIFIED | Link claim is CI-owned per the local-red/CI-green contract and is now re-armed on the CURRENT tree: run 46845518994's `musl-static` job green at HEAD 43c292f (release musl build → terminal `file | grep` gate → success). ci.yml byte-identical; rust-toolchain.toml channel 1.85 unchanged. |
| 10 | T10 (01-03 Windows gate): `cargo check --target x86_64-pc-windows-msvc` succeeds locally | ✓ VERIFIED | Prior pass's live local check (exit 0) stands — no covered file it depends on changed; the real Windows build is CI-owned: run 46845518994's `check (windows-latest)` green on HEAD 43c292f. |
| 11 | T11 (01-03 CI shape): ci.yml contains the 3-OS matrix (fmt --check → clippy -D warnings → test --all-targets) plus a musl-static ubuntu job ending in a phrase-asserting `file` gate | ✓ VERIFIED | .github/workflows/ci.yml diffstat-empty since the prior pass; line-29 gate re-read byte-identical this pass (`file ... | grep -qE 'statically linked|static-pie linked'`, grep terminal). Shape proven operative by run 46845518994: check ×3 OSes + musl-static, all success. |
| 12 | T12 (01-03 local hygiene): `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` green locally, with rustfmt.toml and .gitattributes committed | ✓ VERIFIED | No covered file the hygiene gates read changed (rustfmt.toml/.gitattributes diffstat-empty). Prior pass's fmt/clippy green stands; CI check jobs re-run both on 43c292f green this pass. |
| 13 | T13 (01-01 manifest + D-08 dev-only): The pinned manifest builds green and yamux/snow/tokio-util/futures/assert_cmd/predicates never enter the normal dependency graph | ✓ VERIFIED | Cargo.toml / Cargo.lock diffstat-empty this window — the M1 promotion shape certified by the prior pass is unchanged (yamux =0.14.1 / futures =0.3.34 / tokio-util =0.7.20 at identical pins in the main graph per the pre-authorized D-08 transition; snow/assert_cmd/predicates dev-only). Fresh full local suite green + CI green confirm the manifest still builds and `spike_deps_are_dev_only` still proves the surviving dev-only invariant. |

**Score:** 13/13 truths verified (13 ✓ VERIFIED; 0 PASSED (override), 0 present-but-behavior-unverified)

### Prohibitions (must-NOT checks, plan frontmatter `flagged: true` → disposition at verification)

| # | Requirement | Statement (abridged) | Disposition | Enforcement evidence |
|---|-------------|---------------------|-------------|----------------------|
| P1 | SEC-01 (01-01) | MUST NOT bind non-loopback without a visible stderr warning naming that address — including TOML-sourced mappings | NOT VIOLATED | policy.rs unchanged and socket-free (diffstat-empty); `refuses_non_loopback`/`warns_then_binds_non_loopback` green in the fresh full suite and on CI. |
| P2 | SEC-02 (01-01) | MUST NOT lead the privileged-port error copy with elevation as the remedy | NOT VIOLATED | Locked copy in policy.rs unchanged (unprivileged choice leads); `rejects_privileged_port` green (fresh suite + CI). |
| P3 | OPS-01 (01-01) | MUST NOT ship per-role executables or omit any role from `pullpipe --help`; each role with an English usage example | NOT VIOLATED | Single `[[bin]]` in Cargo.toml unchanged; `help_per_role` green (fresh suite + CI). |
| P4 | SEC-02 (01-02) | MUST NOT let the TOML path diverge from the CLI path in error behavior | NOT VIOLATED | Both surfaces still flow through `Config::validate()` (config.rs/main.rs untouched); parity tests green in the fresh full suite. |
| P5 | OPS-03 (01-03) | MUST NOT certify the Linux artifact as static on build success alone — CI must `file`-gate and fail the job for a non-static link type | NOT VIOLATED (LLM judgment, human-resolved) | Gate re-read THIS pass at ci.yml:29 — byte-identical to the human-resolved wording; `file` check present, grep terminal; both accepted phrases assert a static link type; fresh run 46845518994's musl-static job green. Carried in the Advisory frontmatter with this pass's re-validation note. |
| P6 | OPS-01 (01-04) | MUST NOT let spike findings leak into PROJECT.md as prose — Key Decisions receives only the locked sentences | NOT VIOLATED (LLM judgment, evidence-backed) | PROJECT.md diffstat-empty this window; D4/Noise cells stay exactly the locked sentences certified by the prior pass's re-read. Non-authoritative verifier verdict. |
| P7 | — (01-04 duplicate) | (duplicate of P6/P3 intent) | NOT VIOLATED | See P6 / P3. |

All 7 prohibition entries retain their enforcement evidence this pass; none flipped, none was weakened, and none is dispositioned UNVERIFIED, so no fail-closed prohibition flag feeds the decision tree.

### Required Artifacts

`gsd_run query verify.artifacts` evidence from the prior pass carries unchanged: **17/17 all_passed, exit 0** (01-01: 7/7, 01-02: 3/3, 01-03: 4/4, 01-04: 3/3). Every artifact file in the covered set is diffstat-empty this window except `.gitignore`, whose delta is appraised below.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml`, `Cargo.lock` | Pinned manifest, dev-only spike crates, release profile | ✓ VERIFIED | Diffstat-empty; all exact pins and `[profile.release]` byte-intact; D-08 edge set as certified by the prior M1 pass (snow/assert_cmd/predicates dev-only; Cargo.lock zero-churn). |
| `rust-toolchain.toml` | MSRV pin | ✓ VERIFIED | Unchanged — `channel = "1.85"` (+rustfmt/clippy). |
| `.gitignore` | Hygiene: `/target` + execution artifacts | ✓ VERIFIED | **The single changed file this window** — e7208ae appended `.planning/ui-reviews/` (transient ui-review scratch dir); `/target` and `.planning/milestone.lock` lines unchanged. Docs-only: hygiene coverage widened, nothing removed, working tree confirmed clean (`git status --short` empty). |
| `src/cli.rs` | clap derive three-role surface + TargetAddr | ✓ VERIFIED | Diffstat-empty; help/usage contracts re-proven by the fresh full suite + CI. |
| `src/config.rs` | Mapping model + D-01/D-04 resolution | ✓ VERIFIED | Diffstat-empty; config unit tests green (fresh suite). |
| `src/policy.rs` | Pure pre-bind SEC-01/SEC-02 validation | ✓ VERIFIED | Diffstat-empty; socket-free by construction; green in fresh suite + CI. |
| `src/logging.rs` | tracing init to stderr, TTY ANSI | ✓ VERIFIED | Diffstat-empty. |
| `src/main.rs` | parse, resolve, dispatch, exit-code split | ✓ VERIFIED | Diffstat-empty. |
| `src/local.rs` / `src/remote.rs` / `src/relay.rs` (+ `src/pump.rs`) | Role bodies: validate→bind/hold→SIGINT 0 | ✓ VERIFIED | All diffstat-empty this window (the phase-3 M1 deltas were already appraised by the prior pass). Note: 43c292f touches `src/session.rs` — a phase-3 module outside the phase-01 covered set. |
| `src/lib.rs` | Module facade | ✓ VERIFIED | Diffstat-empty. |
| `tests/cli_surface.rs` | assert_cmd behavioral tests of the CLI contract | ✓ VERIFIED | Diffstat-empty; green in fresh local suite + CI check ×3. |
| `tests/security_policy.rs` | SEC-01/SEC-02 startup tests, CLI+TOML parity | ✓ VERIFIED | Diffstat-empty; green in fresh local suite + CI. |
| `tests/profile.rs` | `profile::release_flags` + unwind proof | ✓ VERIFIED | Diffstat-empty; green in fresh local suite. |
| `examples/spike.rs` | Rerunnable spike; every `#[test]` is the D4/Noise evidence | ✓ VERIFIED | Diffstat-empty; six tests green in fresh local suite + CI. |
| `.planning/research/SPIKE-yamux-snow.md` | Standalone spike report (D-07) | ✓ VERIFIED | Unchanged (128 lines, both locked pattern strings present — re-checked this pass). |
| `.planning/PROJECT.md` | Key Decisions D4 pin + Noise row | ✓ VERIFIED | Diffstat-empty; locked cells certified by the prior pass unchanged. |
| `.github/workflows/ci.yml`, `README.md`, `rustfmt.toml`, `.gitattributes` | CI baseline, build-matrix docs, hygiene files | ✓ VERIFIED | diffstat-empty; ci.yml:29 gate re-read byte-identical; shape re-proven operative by run 46845518994. |

### Key Link Verification

`gsd_run query verify.key-links` evidence from the prior pass carries unchanged: **8/8 all_verified, exit 0** (01-01: 3/3, 01-02: 2/2, 01-03: 1/1, 01-04: 2/2). No file named by any link changed this window; the link patterns' mechanical matches (validate-before-dispatch, policy-before-bind, dev-deps edge, assert_cmd's `cargo_bin` spawn, locked-copy parity, ci.yml↔Cargo.toml, spike↔manifest, report↔PROJECT.md) all remain as certified.

### Data-Flow Trace (Level 4)

**N/A — not applicable.** CLI/scaffolding crate; no components render dynamic data and no API routes return query-backed payloads. The one "rendered" surface is CLI help/error/log text, traced at string-copy level (locked bytes asserted by tests, unchanged this window).

### Behavioral Spot-Checks

The prior pass's live spot-checks (shell-parent spawns of the real binary: 4/4 help surfaces exit 0, both refusals exit 2 with locked copy, warn-then-bind alive + SIGINT 0, remote hold + SIGINT 0, plus six single named tests and the compile/hygiene gates) remain valid evidence — not re-run this pass because every file those runs exercise is diffstat-empty since that pass (only .gitignore changed), and the full local `cargo test` plus CI run 46845518994 (all four jobs) re-confirm the same behaviors green on HEAD 43c292f. Full-suite single-run discipline honored: the suite ran once (executor-owned) and was not re-run here.

### Probe Execution

**N/A — no probes declared.** Neither conventional `scripts/*/tests/probe-*.sh` nor PLAN/SUMMARY probe declarations exist. Verification is carried by cargo tests, CI gates, and the evidence above.

### Requirements Coverage

REQUIREMENTS.md re-read this pass: the Phase-1 union {OPS-01, SEC-01, SEC-02, OPS-03} still shows `[x]` with `Phase 1 | Complete` in the traceability table; no other requirement ID maps to Phase 1. **Orphaned requirement IDs: NONE in either direction.** Coverage mapping unchanged from the prior pass (OPS-01 → truths 2/6/13; SEC-01 → truth 3; SEC-02 → truth 4; OPS-03 → truths 1/8-12), all still SATISFIED on bit-identical evidence.

### Decision Coverage (verify_decisions gate, non-blocking)

Evidence carried: **11/11 trackable CONTEXT.md decisions honored, `blocking: false`, exit 0**. 01-CONTEXT.md is unchanged this window (no commit touched it), so the coverage verdict stands. Status impact: none.

### Test Quality Audit summary

Suite shape unchanged this window: 12 phase-1 suite tests under their mandated names (cli_surface 5, security_policy 5, profile 2) + 6 spike tests; 0 skipped/ignored; no circular expected-value generation; value/behavioral assertions against locked literals and the real binary. The fresh full local `cargo test` green after 43c292f and CI check ×3 green re-confirm the whole suite remains active and green. No BLOCKER, no WARNING in phase-1 scope. (43c292f changed only `src/session.rs` — phase-3 scope, not a phase-1 suite file, and the phase-03 verification is refreshed by its own route.)

### Anti-Patterns Found

Debt-marker gate (`TBD`/`FIXME`/`XXX`) over the covered set: the only delta this window is the two-line `.gitignore` append, which contains no markers; the prior pass's scan (0 matches across the covered sources) stands for every other file, which is bit-identical. Warning-level patterns (TODO/HACK/PLACEHOLDER/"not yet implemented", `unimplemented!`/`todo!`): 0. Working tree `git status --short`: **empty** — the prior pass's two footnoted working-tree items are both resolved (`.planning/ui-reviews/` now ignored by the covered change; 02-VERIFICATION.md committed in e5fb3b3).

### Advisory (New Scope, Unevidenced)

Re-verification ran, so this section is mandatory. **No new-scope unevidenced finding was detected this pass**: the single covered-set delta (.gitignore, e7208ae) is documentation-only and in-contract; no Step-7 finding can arise from it. The two standing items (the `static-pie linked` gate-widening advisory in frontmatter, re-validated against today's ci.yml:29 as noted there, and the deferred ~500 KiB size checkpoint) are both carried forward with this pass's re-validation noted.

### Human Verification

N/A — infrastructure/foundation phase with no user-facing elements; every acceptance criterion is verifiable programmatically and was verified (local suite green after 43c292f + machine-read CI run 46845518994 green on all four jobs, cited as-is). No ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truth, no abstained non-inferable truth, no open human item.

### Deferred Items

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | OPS-03's "~500 KiB" size target vs the last-measured 1.8 MiB musl artifact (1,849,264 bytes, 2026-12-01 pass; not re-measured this pass — local release/static linker unavailable) | Phase 5 | ROADMAP Phase 5 goal carries "final ~500 KiB static musl binaries"; plan 01-03's flagged-assumption disposition + RESEARCH A3: Phase 5 optimization checkpoint, not a Phase 1 gate (RESEARCH expects the clap+tokio skeleton at ~1–2 MiB stripped). Phase 5 still owns it. |

### Gaps Summary

**No gaps found.** All 5 ROADMAP success criteria and all 13 merged PLAN must-haves resolve to ✓ VERIFIED on the current tree (HEAD 43c292f), unchanged from the prior pass: 17/17 artifacts, 8/8 key links, decision coverage 11/11, debt-marker gate clean, and the one covered-file change since the prior pass — `.gitignore` +`.planning/ui-reviews/` (e7208ae) — is documentation-only and cannot regress any phase-01 truth (byte-diff confirmed: two lines changed, both ignore-list entries). CI evidence is now fresher than the prior pass's: run 46845518994 green on all four jobs at the current head, plus the full local suite green after 43c292f. One informational deferred item (the ~500 KiB size checkpoint) remains explicitly carried by Phase 5. Status is `passed`.

---

_Verified: 2026-12-02T09:10:39Z_
_Verifier: gsd-verifier (DeepSeek Harness)_
