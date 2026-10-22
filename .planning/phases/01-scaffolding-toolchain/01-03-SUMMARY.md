---
phase: 01-scaffolding-toolchain
plan: 03
subsystem: infra
tags: [rust, ci, github-actions, cargo-zigbuild, zig, musl, release-build, cross-compile, static-linking]

# Dependency graph
requires:
  - phase: 01-scaffolding-toolchain
    provides: "Plan 01-01 walking skeleton: the pinned manifest with the rathole-style release profile (panic=abort/lto/codegen-units=1/strip) and the real binary the build matrix targets"
  - phase: 01-scaffolding-toolchain
    provides: "Plan 01-02 behavioral net: the 12-test suite the 3-OS matrix runs, and the USER-approved local-red/CI-green decision this plan's CI closes (D-06)"
provides:
  - "README.md build-matrix stub: the three proven commands, the pinned install recipe, and the Windows-in-CI note"
  - "Pinned cross-build toolchain proven on the dev machine: zig 0.17.0 + cargo-zigbuild 0.23.4 produced a file-verified statically linked x86_64-unknown-linux-musl relay binary"
  - ".github/workflows/ci.yml: 3-OS check matrix (fmt --check → clippy -D warnings → test --all-targets) + musl-static ubuntu job whose file|grep 'statically linked' step is the OPS-03 staticness gate"
  - "rustfmt.toml (newline_style = \"Unix\") + .gitattributes (* text=auto) — Windows CI determinism (Pitfall 6)"
affects: [01-04-spike, 02-direct-mode, 03-multiplexing, 05-polish]

# Actuals (#2632) — chars/4 over the realized diff (plan_head_before..HEAD)
actuals:
  tokens: 740
  tasks: 2
  commits: 2

plan_head_before: 693b2af4c9b40c72ab0482e4ee32af59d399396c
plan_head_after: 62f8827bf39bf423e7b0735a767eeeec500a7dac

# Tech tracking
tech-stack:
  added:
    - "zig 0.17.0 — Homebrew formula; its broken dyld state was repaired via brew install llvm@22 (path (a) of the user-authorized fallback, won on first mirror retry)"
    - "cargo-zigbuild 0.23.4 — crates.io `cargo install cargo-zigbuild@0.23.4 --locked` (ustc registry mirror, host toolchain 1.95.0); invoked as ~/.cargo/bin/cargo-zigbuild because the drifted brew 0.24.0 owns /opt/homebrew/bin"
  patterns:
    - "Cross-build pinned pair (Pitfall 5): zig 0.17.0 + cargo-zigbuild 0.23.4, version-printed before every zigbuild run, never upgraded silently"
    - "musl staticness is machine-proven with `file` + grep 'statically linked', never assumed from build success; the same assertion is the CI musl-static job's terminal step (OPS-03 prohibition honored)"
    - "Windows releases compile on the CI windows-latest x64 MSVC runner only; local Windows work is the cheap `cargo check --target x86_64-pc-windows-msvc` (D-06)"
    - "CI hygiene pair: rustfmt.toml newline_style=Unix + .gitattributes * text=auto keep fmt --check green on CRLF Windows checkouts"

key-files:
  created: [README.md, rustfmt.toml, .gitattributes, .github/workflows/ci.yml]
  modified: []

key-decisions:
  - "USER-AUTHORIZED toolchain substitution: brew cargo-zigbuild formula drifted to 0.24.0 → crates.io `cargo install cargo-zigbuild@0.23.4 --locked` (RESEARCH Package Legitimacy Audit row: OK); brew zig 0.17.0's missing libLLVM.dylib repaired via configured-mirror retry of `brew install llvm@22` — fallback path (a) won on the first retry; pairing verified (zig 0.17.0 + cargo-zigbuild 0.23.4) before the cross-build"
  - "cargo-zigbuild 0.23.4's MSRV (rustc 1.88) exceeds the repo's rust-toolchain.toml pin (1.85), so `cargo install` ran from a neutral cwd under the host toolchain 1.95.0 — same package/version/--locked, and the project pin still governs every pullpipe compile (MSRV-proof builds)"
  - "README documents the pinned-pair verification plus the cargo-install drift remedy instead of the bare brew line alone, because the brew formula on this machine does not install 0.23.4 today — accuracy over plan-literal text"

requirements-completed: [OPS-03]

# Coverage metadata (#1602) — one entry per shipped deliverable
coverage:
  - id: D1
    description: "Pinned pairing proven end-to-end on the dev machine: zig 0.17.0 + cargo-zigbuild 0.23.4 produce a file-verified statically linked musl pullpipe, Windows msvc target compile-checks clean"
    requirement: "OPS-03"
    verification:
      - kind: other
        ref: "zig version → 0.17.0; ~/.cargo/bin/cargo-zigbuild --version → 0.23.4; cargo-zigbuild zigbuild --release --target x86_64-unknown-linux-musl rc 0; file → 'ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped' (1.6 MiB); cargo check --target x86_64-pc-windows-msvc rc 0"
        status: pass
    human_judgment: false
  - id: D2
    description: "README.md documents the proven build matrix (three commands, install prerequisites, pinned-pair verification, Windows-in-CI note, usage line)"
    requirement: "OPS-03"
    verification:
      - kind: other
        ref: "test -s README.md && grep -q 'x86_64-unknown-linux-musl' README.md (V5-PASS)"
        status: pass
    human_judgment: false
  - id: D3
    description: ".github/workflows/ci.yml 3-OS check matrix + musl-static ubuntu job ending in the phrase-asserting file gate, with rustfmt.toml/.gitattributes making the matrix deterministic on Windows"
    requirement: "OPS-03"
    verification:
      - kind: other
        ref: "CI-SHAPE-OK grep (ubuntu/macos/windows-latest + x86_64-unknown-linux-musl + musl-tools + 'file … | grep -q .statically linked.'); cargo fmt --all -- --check rc 0; cargo clippy --all-targets -- -D warnings rc 0"
        status: pass
      - kind: e2e
        ref: "cargo test --all-targets local record: lib 6/6 + profile 2/2 + doc 0/0 green; cli_surface/security_policy suites interruption-signature only (code=<interrupted>, empty output — the documented host-supervisor SIGKILL)"
        status: unknown
    human_judgment: true
    rationale: "Spawn-based suites cannot run under the dev machine's host security supervisor (USER-approved 01-02 option 2: local-red/CI-green); the definitive green is the Actions run, which a local executor cannot trigger"
  - id: D4
    description: "GitHub Actions ci run (3-OS check matrix + musl-static) all green after the wave-2 push — the task-2 human-check hand-off"
    requirement: "OPS-03"
    verification: []
    human_judgment: true
    rationale: "Push/UI-owned: activating Actions (A2) and reading the run requires the developer with GitHub access — no local command runs GitHub's runners"

# Metrics
duration: 15 min
completed: 2026-10-22
status: complete
---

# Phase 1 Plan 3: Release Build Matrix + 3-OS CI Baseline Summary

**The dev machine now proves the D-05 relay artifact end-to-end — with the user-authorized remediation (brew cargo-zigbuild 0.24.0 drift replaced by crates.io `cargo install cargo-zigbuild@0.23.4 --locked`, brew zig 0.17.0's missing llvm@22 dependency repaired) the pinned pairing zig 0.17.0 + cargo-zigbuild 0.23.4 cross-built pullpipe into a `file`-verified `statically linked` x86_64-unknown-linux-musl binary (1.6 MiB, stripped; the ~500 KiB number stays a Phase 5 checkpoint), the Windows msvc target compile-checks clean, README.md documents the exact proven commands, and the committed 3-OS ci.yml plus rustfmt.toml/.gitattributes make fmt/clippy/test and the OPS-03 staticness gate permanent from the first push.**

## Performance

- **Duration:** 15 min
- **Started:** 2026-10-22T02:36:56Z
- **Completed:** 2026-10-22T02:51:31Z
- **Tasks:** 2 completed
- **Files created:** 4
- **Commits:** 2 (plan base `693b2af` → head `62f8827`)

## Accomplishments

- Toolchain remediation complete: `zig version` prints 0.17.0 and `~/.cargo/bin/cargo-zigbuild --version` prints 0.23.4 — the RESEARCH-pinned pair, verified before the cross-build (Pitfall 5)
- The musl-static relay artifact is machine-proven, not assumed: `file target/x86_64-unknown-linux-musl/release/pullpipe` → `ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped`; the same phrase-asserting `file … | grep -q 'statically linked'` is the terminal step of the CI `musl-static` job (OPS-03 prohibition honored — a phrase-less artifact fails the job)
- `cargo check --target x86_64-pc-windows-msvc` clean (the cheap compile-check half of the Windows story; the real build rides CI's windows-latest x64 MSVC runner, D-06)
- README.md carries the three proven build-matrix commands, the install prerequisites, pinned-pair verification, the drift remedy, and the usage line
- ci.yml delivers exactly the 3-OS check matrix + musl-static job the plan pins; rustfmt.toml (`newline_style = "Unix"`) and .gitattributes (`* text=auto`) close the Windows CRLF determinism gap (Pitfall 6)

## Environment Limitations (continuation of the 01-02 USER-approved decision)

`cargo test --all-targets` cannot be fully green on this machine: the host security supervisor SIGKILLs every harness-spawn of `target/debug/pullpipe` (deterministic `code=<interrupted>` with empty stdout/stderr). Per the USER-approved 01-02 decision (option 2: local-red / CI-green), the tests were not weakened and the definitive run is the 3-OS Actions workflow this plan commits. Local record this plan: `--lib` 6/6 green, `--test profile` 2/2 green, `--doc` 0/0 green; `--test cli_surface` and `--test security_policy` fail exclusively with the documented interruption signature (4 + 8 signature hits across the 7 tests; zero assertion failures, zero compile failures). The one outstanding verification — the Actions run green on all three OSes plus musl-static — is the task-2 human-check hand-off (push to github.com:pfmiles/pullpipe, then read the run), which is push/UI-owned by design.

## Task Commits

Each task was committed atomically (plan base `693b2af`):

1. **Task 1 (tracer): one build-matrix path end-to-end** - `e4c40cd` (feat) — README.md
2. **Task 2 (auto): 3-OS CI baseline** - `62f8827` (feat) — .github/workflows/ci.yml, rustfmt.toml, .gitattributes

**Plan metadata:** docs commit hash in the completion report (SUMMARY + state files committed after state updates).

## Files Created/Modified

- `README.md` — project one-liner; the three proven build-matrix commands; install prerequisites (`brew install zig cargo-zigbuild` + both `rustup target add` lines); pinned-pair verification (zig 0.17.0 / cargo-zigbuild 0.23.4) with the `cargo install` drift remedy; Windows-in-CI note; `pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432` usage line
- `.github/workflows/ci.yml` — `ci` on [push, pull_request]; `check` job with fail-fast:false matrix over ubuntu/macos/windows-latest running `cargo fmt --all -- --check` → `cargo clippy --all-targets -- -D warnings` → `cargo test --all-targets`; `musl-static` ubuntu job (musl target, musl-tools, release musl build) ending in the phrase-asserting `file … | grep -q 'statically linked'` gate; no publishing steps
- `rustfmt.toml` — `newline_style = "Unix"` and nothing else (stable option, Pitfall 6)
- `.gitattributes` — `* text=auto` and nothing else

## Decisions Made

See frontmatter `key-decisions`. Both are the USER-authorized remediation and its execution details (crates.io pin for cargo-zigbuild, brew-llvm@22 repair for zig, neutral-cwd install under host toolchain, pinned-binary invocation). No further decisions were needed.

## Deviations from Plan

### Decision-gate resolution (USER-authorized before this continuation — the plan's drift-HALT clause satisfied)

**Toolchain substitution: brew cargo-zigbuild formula drifted to 0.24.0 → crates.io `cargo install cargo-zigbuild@0.23.4 --locked`.** The plan's HALT-on-drift clause fired (brew `zig cargo-zigbuild` no longer installs the RESEARCH-pinned 0.23.4), and the user's remediation option 1 authorized the crates.io fallback (RESEARCH Package Legitimacy Audit: cargo-zigbuild row OK/Approved-tool; no SLOP/SUS rows). Final state verified: `cargo-zigbuild 0.23.4` installed at `~/.cargo/bin/cargo-zigbuild` from the ustc registry mirror under host toolchain 1.95.0; the drifted brew 0.24.0 was NOT uninstalled or modified, and every verification/build in this plan invoked the pinned binary by full path.

**zig repair — path (a) won on the first retry.** Zig's break state was `dyld: Library not loaded: /opt/homebrew/opt/llvm@22/lib/libLLVM.dylib` (missing dependency). The user-authorized fallback order started with (a) `brew install llvm@22` via the configured Aliyun mirror — this succeeded on the first retry (brew rc 0; the earlier 404/curl-56 condition did not recur), so paths (b) official domains and (c) ziglang.org tarball were never needed. `zig version` then printed 0.17.0 immediately (no PATH or profile edits; llvm@22 is keg-only and zig resolves it via the /opt/homebrew opt link).

### Execution details (auto-handled within the authorized envelope)

1. **[Direction — toolchain MSRV vs repo pin] cargo install rejected under repo-pinned rustc 1.85.1** — `cargo install` in the repo cwd inherits rust-toolchain.toml (1.85), below cargo-zigbuild 0.23.4's MSRV 1.88. Fix: ran the identical command from a neutral cwd where the host toolchain (1.95.0) applies. Same crate/version/--locked; the repo pin still compiles all pullpipe code (MSRV-proof). Committed in: n/a (machine state), documented here.

2. **[Direction — invocation shape] direct-binary arg parsing** — `cargo-zigbuild --release …` fails ("unexpected argument '--release'"); the binary exposes a `zigbuild` subcommand, so builds use `~/.cargo/bin/cargo-zigbuild zigbuild --release --target …`. Same effect as PATH-prefixed `cargo zigbuild`. Committed in: n/a (machine state).

3. **[Rule 1 — README recipe accuracy] documented the pin verification + drift remedy** — the plan's literal README line (`brew install zig cargo-zigbuild`) would point a fresh machine at a formula that today installs 0.24.0, breaking Pitfall 5. README keeps the brew line (the plan-required prerequisite) but adds the version-print checks and the `cargo install cargo-zigbuild@0.23.4 --locked` remedy. The mandatory artifact string (`cargo zigbuild --release --target x86_64-unknown-linux-musl`) is present.

4. **[Continuation of the 01-02 USER-approved decision] local test gate** — `cargo test --all-targets` exits non-zero locally, exclusively via the documented host-supervisor interruption signature on the two spawn suites (see Environment Limitations). This is not a new deviation: the user already selected local-red/CI-green in 01-02, and this plan delivers the CI that is the definitive run. The tests, the clippy gate, and the fmt gate were not weakened.

---

**Total deviations:** 1 USER-authorized decision-gate resolution + 4 executive/execution items (3 direction/authoring, 1 approved-decision continuation); all package/version substitutions fall inside the user's authorized remediation, none beyond it.
**Impact:** The pinned pair is exactly zig 0.17.0 + cargo-zigbuild 0.23.4 as RESEARCH locked; no global brew/shell config was touched; no scope creep — every change maps to a plan file.

## Known Stubs

- `ci.yml` has no publishing/release-download steps — releases arrive with Phase 5, per plan
- The Actions run is activation-pending until the developer pushes (first push activates Actions, research A2) — the task-2 human-check hand-off

## Threat Flags

Scan beyond the plan's `<threat_model>` (T-1-04/T-1-05/T-1-SC): the register anticipated Homebrew/rustup/crates.io boundaries; the two mirror-mediated installs below are not explicitly named there and are recorded for transparency. ci.yml itself runs no secrets and no release steps, so the T-1-05 surface is unchanged.

| Flag | Surface | Disposition |
|------|---------|-------------|
| cargo-zigbuild install mediated by the user-configured `ustc` registry mirror (index + crate mirror-served) | crates registries → dev machine | Accepted — the mirror is the machine's own configured registry; crate legitimacy per RESEARCH audit (cargo-zigbuild row OK); the tool never enters the shipped binary |
| repaired zig libLLVM.dylib ships from the user-configured Aliyun Homebrew bottle mirror | Homebrew bottles → dev machine | Accepted — formula bottles are pinned/hashed from homebrew-core upstream; the 0.17.0 version gate re-verified after repair, and no repository inputs influence the dev toolchain |

## Issues Encountered

- First `cargo install` attempt failed under the repo-pinned rustc 1.85.1 (tool MSRV 1.88) — resolved with a neutral-cwd install under host 1.95.0 (see Deviations #1)
- cargo-zigbuild's direct-binary CLI needs the `zigbuild` subcommand — resolved by invoking `~/.cargo/bin/cargo-zigbuild zigbuild …` (Deviations #2)
- llvm@22 installed keg-only; zig resolved it without PATH changes, so no shell-profile edits were required (or made)
- The earlier llvm@22 bottle 404 from mirrors.aliyun.com did not recur — path (a) of the authorized fallback succeeded on its first retry

## User Setup Required

None beyond the task-2 human-check hand-off — **after the wave-2 push, confirm the GitHub Actions run is green**: the developer (or the orchestrator on the developer's explicit go) pushes the branch to github.com:pfmiles/pullpipe and opens the `ci` run, confirming the 3-OS `check` matrix and the `musl-static` job are all green. This check is genuinely push/UI-owned (no local command runs GitHub's runners).

## Next Phase Readiness

- 01-03 closes 01-02's open local-red/CI-green limitation by delivering the definitive 3-OS CI run (D-06); the push + run confirmation is the single outstanding human-owned verification
- Ready for 01-04 (yamux/snow spike): the manifest, dev-deps, and toolchain pins were untouched by this plan
- The release-profile flags and profile test suite already green stay green: fmt/clippy gates pass on every local run in CI order
- No blockers: both task commits are on `main`; working tree clean at close-out

## Self-Check: PASSED

- Key files exist on disk: README.md, rustfmt.toml, .gitattributes, .github/workflows/ci.yml ✓
- Both task commits are ancestors of HEAD: `e4c40cd`, `62f8827` verified via `git merge-base --is-ancestor` ✓
- Plan ledger intact: `.git/gsd-plan-head-before-01-03` = `693b2af4c9b40c72ab0482e4ee32af59d399396c`; measured commits `693b2af..HEAD` = 2 (code changes ⇒ no HALT condition) ✓
- All five Task 1 automated verifies re-run green at the final state (V1 zig 0.17.0, V2 cargo-zigbuild 0.23.4, V3 build+file 'statically linked', V4 windows check rc 0, V5 README grep) and the Task 2 shape gate printed CI-SHAPE-OK ✓

---

*Phase: 01-scaffolding-toolchain*
*Completed: 2026-10-22*