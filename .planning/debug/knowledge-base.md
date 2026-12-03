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

## windows-ci-grep-gate-pwsh — windows CI gate step failed: bare `run:` steps default to pwsh, which rejects POSIX `!`/pipe shell syntax
- **Date:** 2026-12-03
- **Error patterns:** windows-latest gate step failure, POSIX `! command` negation, pwsh default shell for `run:`, "the step runs on ubuntu/macOS but not windows", no `shell:` key
- **Root cause(s):** GitHub-hosted windows runners execute bare `run:` steps with `pwsh -command ". '{0}'"`, not bash — a statement-start `!` (POSIX negation) is a parse error in PowerShell. The RELY-01 grep gate `run: '! grep -nE …' src/relay.rs` therefore failed the whole matrix job on windows-latest while ubuntu/macOS (bash default) stayed green. The step had never executed on windows before — the two prior phase-4 runs aborted at clippy, then at the stack-overflow tests, before reaching it.
- **Fix:** `shell: bash` on that one step (run: text kept byte-identical — plan-locked). Git Bash on windows uses the same `bash --noprofile --norc -e -o pipefail` template as the other runners, so negation semantics are unchanged (found → fails, clean → passes).
- **Files changed:** .github/workflows/ci.yml
- **Why not caught:** the gate is workflow-file-only — no local cargo/fmt/clippy/test gate ever executes ci.yml, and CI's own failed runs earlier in phase 4 masked it (windows runs died before the step). Nothing on the dev host simulates pwsh.
- **Recurrence guard / general lesson:** **any `run:` step that must execute on windows needs `shell: bash` (or a portable formulation) for POSIX constructs — negation `!`, pipes with grep/sed, `&&`/`||` chains with shell features, env quirk workarounds.** Adopted policy: sweep every new `run:` line against the runner/host it will execute on; pwsh-safe steps are bare cargo invocations without shell metacharacters. CI remains the authoritative validator for workflow files (ci.yml is outside the phase verifier's covered set).
---

## ubuntu-ci-zig-path-and-soak-netns — musl zig install PATH miss (strip-components + /usr/local vs /usr/local/bin) AND soak fixture netns/bare-connect bugs
- **Date:** 2026-12-03
- **Error patterns:** `zig: command not found` exit 127 after `/tmp/zig.tar.xz: OK`, strip-components, GITHUB_PATH, `client connect: Os { code: 111, ConnectionRefused }` first attempt, `error: 2 values required for '<FILES> <FILES>' but 4 were provided`, `Usage: link FILE1 FILE2`, `ip netns exec` coreutils link collision, `Cannot delete qdisc with handle of zero`
- **Root cause(s):** (zig) AND-gate of tarball layout + PATH: `tar --strip-components=1` dropped the official 0.17.0 top dir `zig-x86_64-linux-0.17.0/` so `zig` landed at `/usr/local/zig`, and the ubuntu runner's PATH searches `/usr/local/bin` (never `/usr/local`) — download/hash/naming were all correct. (soak) `client_flow`'s `.expect("client connect")` panicked on the expectedly-refused first connect before the spawned local listener was serving, bypassing `wait_first_flow`'s retry loop; and `NetEnv::sh_in` built `ip netns exec <name> link set dev lo up` — `ip netns exec` runs the FIRST word after the netns name as a program, so coreutils `link` executed with 4 args and lo never came up; qdisc teardown's `tc qdisc del … root` errors `handle of zero` (no-op case) as tolerated-but-noisy stderr.
- **Fix:** ci.yml extracts WITHOUT strip-components, exports `/usr/local/zig-x86_64-linux-0.17.0` via `$GITHUB_PATH` for subsequent steps, and symlinks `/usr/local/bin/zig` as belt (pin untouched). soak fixture: `client_flow` returns `Option` (None = not-ready) and `wait_first_flow` retries within its deadline (relay_m2 `connect_retry` harness pattern); `sh_in` prepends the `ip` program argument; qdisc deletion became check-then-del (`tc qdisc show dev pp0 root` → del only if `netem` present), silent expected no-op, teardown never asserts (T-05-04).
- **Files changed:** .github/workflows/ci.yml, tests/soak_chaos.rs
- **Why not caught:** ci.yml is outside every local gate (no host simulates the ubuntu runner PATH/layout) and the soak legs are `#[ignore]`d on the dev host by design (loud guard, D-05-13) — both classes are only observable in the CI jobs that exist precisely to run them (release-artifacts musl leg, ubuntu soak-chaos); the pre-fix fixture failures manifest only under real linux+sudo+ip/tc, so local macOS fmt/clippy/test could never trip on them.
- **Recurrence guard:** the fixed CI step itself is the running proof (musl leg pins zig install + `zig version`); the fixture-level guards are the bounded `wait_first_flow` deadline (retry never masks a genuinely dead listener — it panics at the budget) and the D-05-13 loud-guard/`#[ignore]` contract unchanged. General lessons appended to the workflow: any `ip netns exec` must pass the program name explicitly before subcommand keywords; `/usr/local` installs never reach runner PATH — use `$GITHUB_PATH` or a `/usr/local/bin` symlink.
---
