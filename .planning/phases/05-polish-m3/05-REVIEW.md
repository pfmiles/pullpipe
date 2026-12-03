---
phase: 05-polish-m3
review_depth: standard
reviewed_files:
  - src/audit.rs
  - src/local.rs
  - src/remote.rs
  - src/cli.rs
  - src/lib.rs
  - Cargo.toml
  - Cargo.lock
  - .github/workflows/ci.yml
  - .gitignore
  - .cargo/config.toml
  - deploy/pullpipe-remote@.service
  - deploy/com.pullpipe.remote.plist
  - README.md
  - tests/audit_m3.rs
  - tests/security_m3.rs
  - tests/latency_regression.rs
  - tests/soak_chaos.rs
  - tests/deploy_templates.rs
  - tests/cli_surface.rs
  - tests/relay_m2.rs
  - tests/direct_m0.rs
blockers: 0
warnings: 0
infos: 0
open: 0
fixed: 8
status: clean
---

# Phase 05 Code Review (standard, RE-REVIEW after fix batch 1 — clean)

Second-pass review over the fix batch (`f3fa578 e35b048 76fb3b1 cb7f2e4
9c27901 02e04e9 5093a05 198d1e5` fixing R-05-01..R-05-08, plus the
clippy-hygiene commit `3cdda52` and the disposition docs `3ab329e`), each
claimed fix read as its real diff AND against the surrounding source at
HEAD, followed by a fresh sweep of the fix batch for new issues. Sanity
re-run on this host with the repo-pinned 1.85 toolchain.

## Verdict per finding (all verified closed)

| ID | Was | Fix hash | Verified evidence |
|----|-----|----------|-------------------|
| R-05-01 | BLOCKER | `f3fa578` | ✓ committed diff is PURE rustfmt reflow (token-stream comparison: only import reorder, trailing commas, let-else `;` normalization — zero semantic changes). `cargo fmt --all -- --check` GREEN (was 16 red hunks) → 3-OS `check` step 1 restored |
| R-05-02 | BLOCKER | `e35b048` | ✓ URL → official `zig-x86_64-linux-0.17.0.tar.xz`; live-verified HTTP 200 with Content-Length 57332648; the official index `shasum` equals the ci.yml pin `1cbe9df9…e2026` exactly. Version 0.17.0 and the pin UNCHANGED |
| R-05-03 | BLOCKER | `76fb3b1` | ✓ self-consistent within the leg: `NetEnv::up` assigns 10.66.0.2 to pp1 (the netns side) and 10.66.0.1 to pp0 (host); the relay binds 10.66.0.2 in the netns via `spawn_netns_child`, the remote runs in the SAME netns and now dials 10.66.0.2 (a netns-local address → delivered to the relay's listener), the host local dials 10.66.0.2 over the veth. Matches plan 05-04 Task-2's "dialing the relay's netns address" verbatim. Kill-9/guard legs untouched. E2E verdict remains CI-authoritative (ubuntu `soak-chaos` job, D-05-13) — honest note kept, not faked on this macOS host |
| R-05-04 | INFO | `cb7f2e4` | ✓ assertions STRENGTHENED, none weakened: `expect_rejection` now panics on EOF-without-frame (exact single 0x00 byte required on every arm; the post-frame no-leak check intact); the bad-version leg now requires `Err(ConnectionReset)` and panics on a bare timeout. Determinism is app-side, not OS-side: `SessionStream::poll_read` T2 triage surfaces pre-FIN `Closed` as `session_lost` = `io::Error::new(ConnectionReset, …)` — Windows-safe. relay_m2 13/13 (incl. brute-force leg), security_m3 6/6 |
| R-05-05 | INFO | `9c27901` | ✓ job-level `timeout-minutes: 30` on `release-artifacts` and `soak-chaos`; YAML well-formed, step composition otherwise unchanged |
| R-05-06 | INFO | `02e04e9` | ✓ `sudo groupadd -r pullpipe` added to the unit install header AND the README recipe (RHEL-family gap closed; Debian path unaffected). `deploy_templates` required-inventory pins the line — 2/2 green |
| R-05-07 | INFO | `5093a05` | ✓ `AuditWriter::open` is cfg-gated `#[cfg(unix)]` `OpenOptionsExt::mode(0o600)` before the open — the keys.rs CRYP-03 no-window pattern (same pattern at src/keys.rs:71/183/202); umask can only narrow further, so a fresh unix file is never wider than 0600. Windows behavior unchanged (no cfg slip — the `use` lives inside the `#[cfg(unix)]` block). New `audit_file_created_0600_owner_only` leg unix-gated: audit_m3 5/5 |
| R-05-08 | INFO | `198d1e5` | ✓ the source gate now scans the COMPLETE src/ inventory: the 16 listed modules equal `ls src/*.rs` (16 files, exact set match — audit, cli, config, crypto, hello, keys, lib, local, logging, main, pairing, policy, pump, relay, remote, session). Gate pattern unchanged, and it passes: security_m3 6/6 |

## Extra: clippy-hygiene commit `3cdda52` — ACCEPTED

Restores the 3-OS `check` job's second step (`cargo clippy --all-targets --
-D warnings`): the PSK-marker `map+format+collect` becomes a
`fold(String::with_capacity(64), …)` with `use std::fmt::Write` inside the
closure and an infallible-discard `let _ =`. Minimal, behavior-identical
(32 bytes → 64 hex chars, same output), base-outside-the-findings-list is
acceptable per the re-review scope. Live proof: `cargo clippy --all-targets
-- -D warnings` GREEN on the final tree.

## Fresh sweep (fix-batch diff only) — no new findings

- No test was weakened, renamed, or cfg'd out for the dev host: every
  assertion change STRENGTHENS; the only new cfg is the unix-gated 0600
  mode leg (additive, correct for an umask-semantics finding).
- No locked constant touched by any fix: the fix commits touch only
  tests/, `.github/workflows/ci.yml`, `README.md`, `deploy/`, and
  `src/audit.rs`; `Cargo.toml`/`Cargo.lock`/`.cargo/config.toml` and every
  constant-bearing module (relay/session/pump/pairing/crypto/keys/hello/
  config/policy) are byte-identical since the batch-1 review.
- No new regression surface found in the YAML edits, the netns address
  change, the 0600 mode, or the gate extension. The RELY-01 CI grep and
  the size/smoke gates in ci.yml are untouched.

## Sanity (this host, pinned 1.85 toolchain)

- `cargo fmt --all -- --check` → exit 0
- `cargo clippy --all-targets -- -D warnings` → exit 0 (no SIGKILL/flake)
- `cargo test --test security_m3` 6/6 · `--test audit_m3` 5/5 ·
  `--test deploy_templates` 2/2 · `--test relay_m2` 13/13 (24.65 s incl.
  brute-force leg) — all green, no flakes observed in this pass.

## Method note

Reviewed inline against the real diffs of each fix commit plus the HEAD
source (session triage, yamux RST-on-drop path, netns fixture address
assignment, keys.rs precedent, module inventory). The netem leg's e2e
verdict stays CI-authoritative per the suite's own D-05-13 contract; the
code-consistency evidence above is the best legally obtainable on this
non-linux host and is recorded as such, never inflated.

Open findings after this pass: **0**. GO for S4 verification.
