---
phase: 01-scaffolding-toolchain
reviewed: 2026-10-22T03:38:07Z
depth: standard
files_reviewed: 21
files_reviewed_list:
  - .gitattributes
  - .github/workflows/ci.yml
  - .gitignore
  - Cargo.lock
  - Cargo.toml
  - README.md
  - examples/spike.rs
  - rust-toolchain.toml
  - rustfmt.toml
  - src/cli.rs
  - src/config.rs
  - src/lib.rs
  - src/local.rs
  - src/logging.rs
  - src/main.rs
  - src/policy.rs
  - src/relay.rs
  - src/remote.rs
  - tests/cli_surface.rs
  - tests/profile.rs
  - tests/security_policy.rs
findings:
  critical: 0
  warning: 2
  info: 5
  total: 7
status: issues_found
---

# Phase 01: Code Review Report

**Reviewed:** 2026-10-22T03:38:07Z
**Depth:** standard
**Files Reviewed:** 21
**Status:** issues_found

## Summary

Adversarial standard-depth review of the 21 source files changed during Phase 01
(scaffolding-toolchain), scoped from the orchestrated phase boundary `5b507a3..HEAD`
(explicit file scope; identical to the evaluation-scope resolver's 21-file union, whose
`status` was `degraded (no-task-commit-rows)` — the phase-range fallback matched the
boundary-committed file set exactly).

High-level assessment: the phase delivers a clean, policy-first walking skeleton. The
locked contracts were checked against their verbatim sources in `01-RESEARCH.md` /
`01-PATTERNS.md` and hold: exact dependency pins (Cargo.lock matches Cargo.toml), the
D-01 flags-replace-TOML precedence, the pure pre-bind SEC-01/SEC-02 `validate()` on both
flag and TOML paths, D-08 dev-only spike crates, release-only profile flags, D-10
logging-to-stderr with per-TTY ANSI, locked English error copy, and the CI shape
(matrix + musl-static `file | grep 'statically linked'` gate).

No Critical findings. Two Warnings:

1. `--allow-non-loopback` is silently discarded on the TOML-path (a user's explicit
   opt-in flag is ignored when mappings come from a config file, producing a refusal
   the flag was meant to authorize).
2. The Ctrl-C select arms swallow registration errors, so on platforms/contexts where
   Ctrl-C handling cannot be established (tokio documents Windows-without-console as
   an error case) the role exits 0 immediately after startup — a silent early shutdown
   for a daemon skeleton.

Per the USER-approved environment decisions, none of the following were flagged: the
local-red/CI-green spawn-suite limitation (host supervisor SIGKILL; CI definitive), and
the documented toolchain substitutions (crates.io cargo-zigbuild 0.23.4, brew llvm@22
repair, recorded in 01-03-SUMMARY.md). CI running `dtolnay/rust-toolchain@stable` was
confirmed plan-locked (RESEARCH Code Example 4 / PATTERNS #6) and is not a finding.

## Warnings

### WR-01: `--allow-non-loopback` silently dropped when mappings come from TOML

**File:** `src/config.rs:66-89`
**Issue:** `Config::resolve` honors `args.allow_non_loopback` only in the flags-present
branch (line 85). When the user runs e.g.
`pullpipe local --allow-non-loopback --config cfg.toml` and the TOML maps a
non-loopback address, `flags_present` is false (no `--listen`/`--target`), so the file
is read and `Config.allow_non_loopback` comes exclusively from the file's field.
A TOML without `allow_non_loopback = true` then makes `validate()` return the
"non-loopback listen addresses require --allow-non-loopback" usage error — even though
the user explicitly passed the opt-in flag on the command line. The explicit
security opt-in is silently discarded, which is confusing and surprising: the tool
refuses an action the operator just authorized.

**Fix:** Merge the CLI opt-in over the file value (fail-open only in the explicitly
requested direction), or reject the combination explicitly. Merge is the least
surprising:

```rust
let mut cfg = Self::from_config_file(args.config.as_deref())?;
cfg.allow_non_loopback = cfg.allow_non_loopback || args.allow_non_loopback;
Ok(cfg)
```

(Or, matching D-01's philosophy, usage-error on the combination so both surfaces stay
independently declarative — pick one and document it in 01-PATTERNS.md.)

### WR-02: Ctrl-C arms swallow registration errors → silent exit-0 right after bind

**File:** `src/local.rs:27-35` (same seam in `src/relay.rs:28-38`, `src/remote.rs:15-25`)
**Issue:** `_ = tokio::signal::ctrl_c()` ignores the future's `Result`. tokio documents
that `ctrl_c()` resolves with an error when Ctrl-C handling cannot be set up (e.g.
Windows processes without a console — a realistic context for a daemon-like tool started
via service/SSH without an interactive terminal). In that case the select arm completes
immediately, the loop breaks, `run` returns `Ok(())`, and `main` exits 0 — the role
binds and instantly tears down (remote exits without ever doing anything). A silent
early shutdown of a port forwarder is a real robustness defect, not a cosmetic one.

**Fix:** Distinguish the error arm. Either hold indefinitely on signal-setup failure:

```rust
loop {
    let Ok(()) = tokio::signal::ctrl_c().await else {
        // ctrl_c() resolves with an error when the handler cannot be
        // registered (tokio documents Windows-without-console as an error
        // case). A daemon must not treat "no Ctrl-C available" as
        // "shut down now" — fall back to waiting forever.
        tracing::warn!("Ctrl-C handling unavailable; holding indefinitely");
        std::future::pending::<()>().await;
    };
    break;
}
```

or treat it as fatal: on `Err(e)`, return
`Err(ConfigError::Runtime(format!("failed to register Ctrl-C handler: {e}")))` (exit
code 1). The Phase-2 accept/pump arm will replace the loop body anyway; the seam that
remains must keep this distinction.

## Info

### IN-01: `anyhow` declared but unused in this phase

**File:** `Cargo.toml:18`
**Issue:** `anyhow = "=1.0.104"` is pinned but zero `.rs` files import it (verified by
grep across the tree). The stack doc reserves it for M1+ binary-top-level contextual
errors ("while dialing relay"), so this is a forward-purchase, not a leak.
**Fix:** Drop it until Phase 2/3 wires `main`-level context (removes it from the build
graph and Cargo.lock), or leave as-is and add a comment `# M1+: top-level error context`
so the pin reads as intentional.

### IN-02: CI clippy step lost `--all-features` from the locked CI shape

**File:** `.github/workflows/ci.yml:17`
**Issue:** RESEARCH Code Example 4 locks `cargo clippy --all-targets --all-features --
-D warnings`; the committed step runs `cargo clippy --all-targets -- -D warnings`.
Harmless today (pullpipe declares no `[features]` table, so `--all-features` is a
no-op), but future optional features (e.g. tokio-console dev feature) would escape the
clippy gate.
**Fix:** Restore the locked line: `cargo clippy --all-targets --all-features -- -D warnings`.

### IN-03: `frame_write` silently truncates length > 65535

**File:** `examples/spike.rs:281`
**Issue:** `let len = (buf.len() as u16).to_be_bytes();` wraps a buffer larger than
65535 into a wrong prefix (frame desync) instead of failing. Every current call site is
bounded by `MAXMSGLEN`, so no test in this phase can hit it — but the file documents
this pump as "the seed of Phase 4's length-delimited transport"; copy-forward without a
guard would become a production framing bug.
**Fix:** Make the bound explicit at the source before Phase 4 copies it:

```rust
let len = u16::try_from(buf.len()).expect("frame exceeds MAXMSGLEN (65535)").to_be_bytes();
```

### IN-04: `TargetAddr::parse_str` accepts an empty host

**File:** `src/cli.rs:29-40`
**Issue:** The `rsplit_once(':')` fallback accepts `--target ":5432"`, producing
`TargetAddr { host: "", port: 5432 }`. The empty host only fails later (Phase-2 dial /
remote resolution), far from the CLI surface where the mistake was made.
**Fix:** Reject at parse time: `if host.is_empty() { return Err("expected HOST:PORT ...") }`
(after `rsplit_once`, before constructing `Self`).

### IN-05: `never_loop` seams are plan-mandated Phase-2 groundwork

**File:** `src/local.rs:24-35` (also `src/relay.rs:26-37`, `src/remote.rs:13-24`)
**Issue:** The `loop { tokio::select! { _ = ctrl_c() => break } }` shape with
`#[allow(clippy::never_loop)]` is the locked RESEARCH Pattern-4 seam (Phase 2 inserts
the accept/dial/pump arm without touching the shutdown arm) — recorded here so it is
not re-reported by later reviewers as dead code.
**Fix:** When Phase 2 lands the real arms, delete the `#[allow(clippy::never_loop)]`
attributes (they exist only to keep clippy green on the single-arm skeletons).

---

_Reviewed: 2026-10-22T03:38:07Z_
_Reviewer: gsd-code-reviewer (in-session standard pass; external review CLI not configured)_
_Depth: standard_