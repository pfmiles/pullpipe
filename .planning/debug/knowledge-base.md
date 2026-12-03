# GSD Debug Knowledge Base

Resolved debug sessions. Used by `gsd-debugger` to surface known-pattern hypotheses at the start of new investigations.

---

## windows-clippy-needless-return — windows-only clippy needless_return on a cfg-gated tail return
- **Date:** 2026-12-03
- **Error patterns:** unneeded return statement, clippy::needless_return, windows-latest only, -D warnings, cfg(windows)
- **Root cause(s):** `src/keys.rs` `keys_dir()` `#[cfg(windows)]` arm ended in a block-tail `return` statement — the lint only exists on the arm that never compiles on unix hosts (AND-gate: tail return + windows-only compilation); the `#[cfg(not(windows))]` mirror was already expression-form
- **Fix:** removed the `return` keyword on the windows arm's tail so the block tail is the expression (byte-identical behavior; early `return` inside `if let Some(appdata)` kept)
- **Files changed:** src/keys.rs
- **Why not caught:** local clippy/fmt gates ran on macOS where the cfg(windows) block is stripped before linting — a local vs CI OS-parity gap, no local gate exists for windows-only code
- **Recurrence guard:** documented the failure mode here plus the honest cross-OS note in 04-VERIFICATION.md; any new `#[cfg(windows)]`-gated block should be tail-return-checked at review time (clippy on a windows runner remains the authoritative gate)
---

## windows-main-thread-stack-overflow — windows CI child processes 0xC00000FD: debug-build main-thread stack peak exceeds the MSVC 1 MiB default
- **Date:** 2026-12-03
- **Error patterns:** thread 'main' has overflowed its stack, 0xC00000FD, exit -1073741571, STACK_OVERFLOW, windows-latest only, cargo test --all-targets, assert_cmd children
- **Root cause(s):** windows-msvc linker default main-thread stack is 1 MiB vs 8 MiB on macOS/Linux; the debug (opt-0) build's startup chain peaks at a bounded ~1.1–1.5 MiB — lldb shows the crash at the root future's first poll (pure std/tokio scaffolding, ≈29 frames; empty `#[tokio::main]` baseline ≤64 KiB), and the usage-error path peaks in clap's post-parse validation/error render. AND-gate: fat debug frames + the 1 MiB Windows default; phase-4 startup growth crossed the line (no recursion — sharp stable per-path ulimit pass/fail boundaries)
- **Fix:** `.cargo/config.toml` — `[target.x86_64-pc-windows-msvc] rustflags = ["-C", "link-arg=/STACK:8388608"]` (8 MiB like macOS/Linux; msvc-only, inert for all other hosts)
- **Files changed:** .cargo/config.toml
- **Why not caught:** Windows debug CI parity exists (windows-latest has run green since phase 1) but stack budget is invisible in green runs — the phase-4 startup growth (larger clap surface, new modules) silently consumed 100%+ of the 1 MiB default before any test could observe it; local macOS hosts have 8× headroom, so no local gate failed
- **Recurrence guard:** /STACK:8388608 pins the Windows main-thread budget to the same 8 MiB as the other platforms (config-default change — the durable guard); the windows-latest `cargo test --all-targets` run remains the authoritative validator for this class
---
