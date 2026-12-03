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
