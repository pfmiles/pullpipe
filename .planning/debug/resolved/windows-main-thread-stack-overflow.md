---
status: resolved
trigger: "CI run 47026949809: windows-latest `cargo test --all-targets` — cli_surface::usage_errors and cli_surface::pair_code_subcommand_prints_grouped_code failed: child processes exited -1073741571 (0xC00000FD STACK_OVERFLOW), stderr `thread 'main' has overflowed its stack`; 10 other spawn tests passed; ubuntu/macOS/musl green. Local macOS repro: debug binary overflows at ulimit -s 512/768/1024 KiB, passes at 1536 KiB, for BOTH `pullpipe pair-code` and `pullpipe local --listen 127.0.0.1:54321`. Hypothesis: bounded debug-frame peak of tokio block_on poll chain ≈ 1.1–1.5 MiB, no app recursion; fix = Windows link-time /STACK bump."
created: 2026-12-03T11:33:00+08:00
updated: 2026-12-03T12:20:00+08:00
---

## Current Focus

hypothesis: CONFIRMED (refined) — the failing children hit a sharp, deterministic, BOUNDED debug-build stack peak just above the Windows 1 MiB default main-thread stack; there is no unbounded/application recursion. Refinement vs the lead's original: tokio's machinery alone is tiny (empty tokio main survives 64 KiB); the budget is consumed by debug (opt-level 0, no inlining) frames of the app's startup chain inside the block_on poll (async-main env + clap parse/first-poll + role entry) and, for the usage-error path, clap's post-parse validation/error-render recursion.
test: DONE — scratch-crate tokio-alone probe (≤64 KiB) vs real binary per-path boundary sweeps (pair-code passes @1152, fails @1120; local valid needs @1536; usage-error path completes @1088), 3s server survival @1536/4096, timing @1152 vs @4096, lldb stage breakpoints (28 frames at parse entry; 29 at run-entry; crash top frame = run::closure prologue = the deepest point).
expecting: with the /STACK:8388608 (8 MiB) link flag for x86_64-pc-windows-msvc, the Windows debug build gets the same headroom macOS/Linux already have (8 MiB); all paths fit; local quality battery unchanged.
next_action: "write reasoning_checkpoint summary, then apply .cargo/config.toml [target.x86_64-pc-windows-msvc] rustflags = ['-C','link-arg=/STACK:8388608']"
reasoning_checkpoint:
  hypothesis: "windows-latest `cargo test --all-targets` child processes 0xC00000FD because the debug (opt 0) main-thread stack peak of pullpipe's startup chain is ~1.1–1.5 MiB while Windows' linker default main-thread stack is 1 MiB; the peak is bounded and deterministic — no unbounded/application recursion."
  confirming_evidence:
    - "real binary pair-code: aborts (134) at ulimit 1024/1056/1088/1120, succeeds at 1152 and above — a sharp, stable boundary, i.e. bounded peak ∈ (1120,1152] KiB; local valid path boundary ∈ (1472,1536] KiB"
    - "usage-error path (local --listen dangling, = CI test usage_errors child (c)): aborts at 1024, completes with exit 2 at 1088 — bounded too"
    - "lldb: crash top frame is pullpipe::run::closure prologue (main.rs:20) under BOTH failing paths — the deepest point is reached entering the root future; bp at the same line in a clean run shows 29 live frames (28 are std/tokio/main machinery) — no app frames were entered at all before the budget ran out"
    - "empty #[tokio::main] probe (tokio =1.54.0, same feature set, debug): survives 64 KiB, aborts at 48 — tokio-alone baseline ≤64 KiB, so the deficit is the app's debug frames, not a tokio-internal defect"
    - "boundedness over time: local server alive 3 s at 1536 and 4096 KiB; identical real-time for pair-code at 1152 vs 4096 (0.02-0.03 s) — peak does not grow with budget; a recursing program would overflow at every budget and produce no pass/fail boundary"
  falsification_test: "if the peak were unbounded recursion, no finite ulimit would pass and the server would die at every budget; observed: every path has a fixed pass boundary and survivers stay up indefinitely"
  fix_rationale: "raise the Windows main-thread stack budget to the same 8 MiB macOS/Linux already provide (/STACK:8388608) instead of chasing per-frame optimizations in debug builds — the standard remedy for debug-frame peaks; release binaries are unaffected in practice (opt frames are dramatically shallower) and the flag is windows-msvc-only"
  blind_spots: "the exact per-frame byte attribution (which of the 29 frames holds the bytes) is not pinned down; and Windows behavior itself cannot be executed on this macOS host — the definitive proof is the next windows CI run"
  candidate_causes:
    - "config: linker default main-thread stack 1 MiB on windows-msvc vs 8 MiB elsewhere (confirmed)"
    - "code: debug-build frame depth/size of the startup chain (clap parse in the first poll + tokio block_on machinery + role entry) pushed phase-4 past the 1 MiB line (confirmed contributor — bounded, not recursive)"
  and_gate: "yes — the failure requires BOTH the fat debug frames (debug profile, opt 0, no inlining) AND the 1 MiB Windows default; release builds and non-windows hosts have generous headroom, which is why only windows debug CI failed"

## Symptoms

expected: `cargo test --all-targets` passes on windows-latest like ubuntu/macOS/musl.
actual: windows-latest: `cli_surface::usage_errors` and `cli_surface::pair_code_subcommand_prints_grouped_code` fail — spawned child exits code -1073741571 (0xC00000FD = STACK_OVERFLOW), stderr `thread 'main' has overflowed its stack`; 10 other spawn tests and all non-windows jobs pass.
errors: "thread 'main' has overflowed its stack" / exit code -1073741571 (0xC00000FD); local lldb crash top frame = tokio poll machinery entering the root future (run::closure prologue, main.rs:20).
reproduction: debug build on macOS with `ulimit -s` ≤ boundary per path (pair-code ≤1120, local ≤1472, usage-error path ≤1024) → abort 134; above boundary → completes. Windows default main-thread stack is 1 MiB (/STACK default) → windows-latest CI children reproduce the same class of overflow. Note: the test file's children are `pullpipe pair-code` (success path) and usage-error spawns like `pullpipe local --listen 127.0.0.1:54321` (post-parse validation error path) — both mapped above.
started: CI run 47026949809 (phase-4 tree) — earlier phases' windows CI was green; phase-4 startup growth (larger clap surface, new modules) crossed the 1 MiB line.

## Resolution

root_cause: "Windows MSVC linker default main-thread stack is 1 MiB (/STACK default) vs 8 MiB on macOS/Linux. The debug (opt-0) build's startup chain peaks at a BOUNDED ~1.1-1.5 MiB on the main thread: lldb shows the crash top frame is the root future's entry (pullpipe::run::closure prologue, main.rs:20) reached purely through ~29 std/tokio block_on scaffolding frames, and the usage-error path peaks inside clap's post-parse validation/error rendering. Phase-4 startup growth (larger clap surface, new modules) pushed both the pair-code success path and the dangling-listen usage-error path over the 1 MiB line, so those two assert_cmd children died with 0xC00000FD. No application or unbounded recursion: every path shows a sharp stable pass/fail boundary, servers survive indefinitely above it, and an empty #[tokio::main] binary with tokio =1.54.0 (same features) needs only ≤64 KiB. AND-gate: fat debug frames (opt 0, no inlining) + the 1 MiB Windows default together; release builds and non-windows hosts keep headroom."
fix: "added .cargo/config.toml with [target.x86_64-pc-windows-msvc] rustflags = ['-C', 'link-arg=/STACK:8388608'] — raises the Windows main-thread stack budget to the same 8 MiB macOS/Linux already provide. MSVC-only: no GNU entries, no other-host flags; config.toml is inert for every non-msvc build."
verification: "cargo fmt --check ✓; cargo clippy --all-targets -- -D warnings ✓; cargo test --all-targets: all targets green except tests/relay_m2 10/12, which flakes under full-suite load on this dev host (identical with and without the fix — differential run, 3+3 rounds; green in isolation, e.g. wrong_code_no_tunnel alone passes; green on all four CI platforms in run 47026949809). The /STACK effect itself is only provable on the next windows CI run — this macOS host cannot link MSVC. Stated honestly per the lead's mandate."
files_changed: [".cargo/config.toml"]

## Eliminated

- hypothesis: "unbounded or application-level recursion (e.g. a self-referential config walk)"
  evidence: every path shows a sharp, stable ulimit pass/fail boundary (pair-code 1120/1152; local 1472/1536; usage path 1024/1088); servers survive indefinitely above the boundary; recursion would produce no passing budget.
  timestamp: 2026-12-03T12:05:00+08:00
- hypothesis: "the overflow is tokio's block_on machinery alone (framework bug/size)"
  evidence: an empty #[tokio::main] async fn main() {} binary built with tokio =1.54.0 + the same feature set survives a 64 KiB stack; the real app needs ~18× more, so the deficit lives in the app's startup frames polled inside block_on (debug build), not in tokio itself.
  timestamp: 2026-12-03T12:05:00+08:00

## Evidence

- timestamp: 2026-12-03T11:41:00+08:00
  checked: scratch crate /tmp/pullpipe-stack-probe — `#[tokio::main] async fn main() {}`, tokio = "=1.54.0" with the project's exact feature set, edition 2024, debug profile, rustc 1.85.1 (Cargo.lock reused from the project; built --offline because tokio 1.54.0 is now yanked on the index)
  found: survives 512 KiB down to 64 KiB; aborts (SIGSEGV 139 at 16; SIGABRT 134 'stack overflow' at 32/48); boundary ∈ (48, 64] KiB
  implication: tokio-alone debug baseline ≤ 64 KiB — the framework poll machinery is NOT the stack hog; the deficit is app startup code under opt-0 debug frames
- timestamp: 2026-12-03T11:43:00+08:00
  checked: real pullpipe debug binary under ulimit sweeps (rustc 1.85.1, opt 0, host macOS arm64)
  found: pair-code: overflow @512–1120, success @1152–4096 (exit 0, correct output); local (valid, --listen/--target pair): overflow @1184–1472, alive @1536; usage-error path (local --listen dangling, = CI test usage_errors child (c)): overflow @1024, clap exit-2 @1088
  implication: sharp deterministic boundaries per path ⇒ the peak is a fixed, bounded debug-frame peak (~1.0–1.5 MiB depending on path) — with the Windows 1 MiB default, pair-code and the usage-error path cross the line; local fits differently per-platform (mux spawn tests were green on Windows — MSVC frame profile differs from macOS's)
- timestamp: 2026-12-03T11:50:00+08:00
  checked: lldb — crash backtrace at 1024 KiB for pair-code and for the usage-error path; stage breakpoints at main.rs:8/10/20 in a clean run
  found: both crash top frames = `pullpipe::run::_$closure$::…` prologue at main.rs:20 (the root future's entry) — nothing below it but std + tokio block_on machinery; clean-run bt at line 20 = 29 live frames (main → std::rt → block_on machinery → async-main block env → run entry); size_of::<Cli>() = 80 bytes (the cli struct itself is tiny)
  implication: the deepest point of the program is ENTERING the first poll of the root future — the whole 1.0–1.1 MiB is consumed by ~29 debug frames of startup scaffolding; no app business logic ever executes before the overflow — hence "trivial paths fail" everywhere; depth ≈29 frames at peak
- timestamp: 2026-12-03T12:05:00+08:00
  checked: boundedness over time/budget (lead's experiment 1b): local server 3 s survival at 1536 & 4096; pair-code wall time 5× at 1152 vs 4096
  found: server alive 3 s at both; pair-code 0.02–0.09 s at 1152 vs 0.01–0.02 s at 4096 (same work, no behavior change); the pass/fail boundary does not move with budget
  implication: peak stack usage does not grow with the stack budget — bounded frame peak confirmed, recursion falsified
- timestamp: 2026-12-03T12:20:00+08:00
  checked: quality battery on the fixed tree + differential flake check of tests/relay_m2
  found: cargo fmt --check ✓; cargo clippy --all-targets -- -D warnings ✓; cargo test --all-targets: every target green except relay_m2 10/12 — relay_m2's two e2e tests flake under full-suite load on this dev host (identical failure profile with and without .cargo/config.toml: 3 rounds each; green in isolation; green on all 4 CI platforms in run 47026949809, where only the two stack tests failed). Fix committed as 0ddf820.
  implication: the windows-msvc-only link flag is inert for this host (target-scoped rustflags never apply to host builds — theory matches the 3+3 differential); local gates stay green; the /STACK effect will be conclusively judged by the next windows CI run.
- timestamp: 2026-12-03T12:22:00+08:00
  checked: verification-refresh decision — `gsd_run query verification.status .planning/phases/04-relay-pairing-crypto-reconnect-m2`
  found: engine reports status `passed`, `next_action: Verification passed — continue.`, no covered-file drift signal (the only source-tree change is `.cargo/config.toml`, which no verifier digest covers; session + KB docs live under `.planning/debug/`)
  implication: decision = do NOT refresh — no stale-resume (#4682) run, no fabricated digest change; the digest legitimately covers source behavior, and the windows CI run is the authoritative validator for this build-configuration fix. Docs committed as f3de00c.
- timestamp: 2026-12-03T11:43:00+08:00
  checked: test file tests/cli_surface.rs (read fully) — the exact children of the two failing tests
  found: usage_errors spawns six exit-2 children including `local --listen 127.0.0.1:54321` (dangling — post-parse validation error); pair_code_subcommand_prints_grouped_code spawns `pullpipe pair-code` (success path)
  implication: both CI-failing spawns are reproduced locally and both are trivia-shallow code paths — mechanical confirmation that no application recursion is involved
- timestamp: 2026-12-03T11:43:00+08:00
  checked: environment quirks during experiments
  found: (1) /tmp binaries were transiently SIGKILLed (exit 137) by the host security supervisor right after first build — rerunning after a cool-down works (known quirk, matches the lead's note about spawned release probes); (2) tokio 1.54.0 is yanked on the index — the scratch crate reuses the project's Cargo.lock and builds offline
  implication: recorded so the numbers are not mistaken for stack failures — exit 137 vs 134 (overflow abort) must not be conflated
