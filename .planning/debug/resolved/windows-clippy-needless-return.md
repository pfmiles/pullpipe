---
status: resolved
trigger: "CI run 47022868260 (tree ef57fac, phase-4 final): windows-latest failed `cargo clippy --all-targets -- -D warnings` — needless_return at src\\keys.rs:22:9 in the #[cfg(windows)] arm of keys_dir."
created: 2026-12-03T10:58:00+08:00
updated: 2026-12-03T11:19:00+08:00
---

## Current Focus

hypothesis: The `#[cfg(windows)]` arm of `keys_dir()` ends with `return PathBuf::from(".config")...` as the block tail; clippy::needless_return (implied by -D warnings) fires only on Windows because the windows block never compiles on unix hosts; the unix tail arm (line 35) is already expression-form.
test: Read src/keys.rs 16-37 (cfg split), confirm the windows arm tail return is the ONLY such lint site, apply the minimal fix (drop `return`), run fmt/clippy/test battery on macOS.
expecting: fmt --check + clippy --all-targets -- -D warnings + test --all-targets all green locally; fix is byte-identical in behavior.
next_action: "commit the code fix, then re-run the phase-4 stale-resume (#4682) verification gates and refresh the digest"
reasoning_checkpoint:
  hypothesis: "the cfg(windows) arm of keys_dir() returns a value from a block-tail `return` statement; clippy::needless_return fires only on Windows because that block never compiles on unix hosts"
  confirming_evidence:
    - "src/keys.rs:22 verbatim: `return PathBuf::from(\".config\").join(\"pullpipe\").join(\"keys\");` — the final statement of the cfg(windows) block"
    - "the cfg(not(windows)) mirror at line 35 is already the expression form (no return) — differential evidence the lint only exists on the windows arm"
    - "CI error: `error: unneeded return statement` at src\\keys.rs:22:9 with clippy's own suggested fix = drop the return keyword"
    - "repo-wide grep: cfg(windows) appears only at src/keys.rs:17 (src/) and nowhere in tests/ — no second windows-only tail-return site exists"
  falsification_test: "if root-cause were elsewhere (e.g. a real logic defect), dropping `return` would change behavior or the lint would fire on other lines; removing the keyword is semantically the block tail expression — byte-identical behavior"
  fix_rationale: "the block tail expression is the block's value, and on Windows the cfg(windows) block IS the function body; the early `return` inside `if let Some(appdata)` (line 20) is legitimately early and untouched — only the tail keyword is removed"
  blind_spots: "the windows arm cannot be compiled on this macOS host — syntax validity is confirmed via rustfmt parsing (parses cfg'd-out code) plus language-semantics equivalence; the definitive proof is the next windows CI run"
  candidate_causes:
    - "code: block-tail `return` under #[cfg(windows)] (confirmed)"
    - "environment: local CI parity never compiles the windows cfg arm on unix hosts (contributing condition, not an alternative)"
  and_gate: "yes — the lint requires BOTH the tail return AND a windows toolchain compiling that cfg arm; local macOS never sees the second condition, which is why every local gate stayed green"

## Symptoms

expected: `cargo clippy --all-targets -- -D warnings` passes on windows-latest like ubuntu/macOS/musl.
actual: windows-latest job fails the clippy gate.
errors: "error: unneeded return statement" at src\keys.rs:22:9 — `return PathBuf::from(".config").join("pullpipe").join("keys");` (clippy::needless_return); clippy's own suggestion: drop `return` (block tail expression).
reproduction: `cargo clippy --all-targets -- -D warnings` under a Windows toolchain; the branch is `#[cfg(windows)]`-gated, never compiled on unix hosts, so local macOS CI parity missed it. Full logs: `gh run view --job 143968644969 --log-failed`.
started: CI run 47022868260 (tree ef57fac) — ubuntu/macOS/musl green, windows-latest failed.

## Eliminated

## Evidence

- timestamp: 2026-12-03T10:58:00+08:00
  checked: src/keys.rs lines 16-37 (read verbatim)
  found: `#[cfg(windows)]` block at 17-23 with `if let Some(appdata)` early return (line 20, legit) then tail `return PathBuf::from(".config").join("pullpipe").join("keys");` at line 22; `#[cfg(not(windows))]` block at 24-36 ends with the EXPRESSION form at line 35 (no `return`).
  implication: Root cause confirmed — line 22 is a block-tail `return` under cfg(windows) only; clippy needless_return fires there on Windows and only there. The unix arm is already the clean expression form, so the lint never appeared locally.
- timestamp: 2026-12-03T11:10:00+08:00
  checked: quality battery on the fixed tree (macOS host)
  found: cargo fmt --check ✓; cargo clippy --all-targets -- -D warnings ✓; cargo test --all-targets ✓ (11 targets, 85 passed, 0 failed); cargo test --lib keys_dir_resolves_xdg_precedence ✓ 1 passed
  implication: The one-word fix breaks nothing locally; the windows branch cannot be compiled on this macOS host (no windows target installed) — its syntax stays validated by rustfmt (which parses cfg'd-out code) and the change is semantically the block tail expression, byte-identical behavior.

- timestamp: 2026-12-03T11:19:00+08:00
  checked: phase-4 stale-resume (#4682) verification refresh after the fix
  found: verification.status was stale (drift src/keys.rs) → gates re-run: security threats_open 0; review clean/open 0; regression cargo test --all-targets 11 targets 85 passed 0 failed; fingerprint regenerated v4:sha256:e0bb27fb…; fresh 04-VERIFICATION.md written; engine readback verification.status = passed. Fix committed as 621c810.
  implication: Fix verified and the phase-4 digest refreshed to the post-fix tree; update_roadmap/transition deliberately not re-fired (operator standing rule).

## Resolution

root_cause: "src/keys.rs:22 — the #[cfg(windows)] arm of keys_dir() ended in a block-tail `return PathBuf::from(...)` statement; clippy::needless_return (implied by -D warnings) fires under windows-latest only because the cfg(windows) block never compiles on unix hosts, where the parallel #[cfg(not(windows))] arm (line 35) is already the expression form. AND-gate: lint site + windows-only compilation together."
fix: "removed the `return` keyword at src/keys.rs:22 so the windows block's tail is the expression — behavior byte-identical; the early `return` inside `if let Some(appdata)` (line 20) is a legitimate early return and untouched."
verification: "cargo fmt --check ✓; cargo clippy --all-targets -- -D warnings ✓; cargo test --all-targets ✓ 85/85; named keys test ✓. Windows-target compilation itself is NOT reproducible on this macOS host — stated honestly; definitive cross-OS proof is the next windows CI run."
files_changed: ["src/keys.rs"]
