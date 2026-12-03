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
  - tests/audit_m3.rs
  - tests/security_m3.rs
  - tests/latency_regression.rs
  - tests/soak_chaos.rs
  - tests/deploy_templates.rs
  - tests/cli_surface.rs
  - tests/relay_m2.rs
  - tests/direct_m0.rs
  - README.md
blockers: 3
warnings: 0
infos: 5
open: 3
fixed: 0
status: issues_found
---

# Phase 05 Code Review (standard, first pass — 3 blockers open)

Scope: the full phase-5 change set `git diff 845f462..HEAD` (22 substantive
files), reviewed against the diff plus the surrounding source; the phase
artifacts under `.planning/phases/05-polish-m3/` cross-checked for internal
consistency (plans → summaries → SECURITY.md ↔ code). Locked constants
re-verified untouched: HEARTBEAT 15 s/3, SESSION_DEAD_AFTER 45 s,
READY_WAIT 1 s, REDIAL 2 s, Noise_XXpsk0/KK, MAX_CIPHER 65535 (u16-BE),
relay-match blake2b-256→16 B, pins snow =0.10.0 / argon2 =0.5.3 /
rand =0.9.5 / serde_json =1.0.154, MSVC /STACK:8388608 preserved
(`.cargo/config.toml` untouched). The secret-interpolation sweep over every
logging call site in the change set is clean (df94929's class holds; the
`tracing::` interpolation greps return zero hits repo-wide).

## Findings

| ID | Severity | File | Summary | Status |
|----|----------|------|---------|--------|
| R-05-01 | BLOCKER | tests/security_m3.rs | `cargo fmt --all -- --check` is RED at HEAD (16 hunks) → the 3-OS `check` job fails its first step | open |
| R-05-02 | BLOCKER | .github/workflows/ci.yml:54 | zig 0.17.0 tarball URL 404s on ziglang.org (wrong filename form) → the musl release leg is red every run | open |
| R-05-03 | BLOCKER | tests/soak_chaos.rs:398-413 | netem leg: remote dials 127.0.0.1 while the relay is bound to 10.66.0.2 inside the netns → the leg can never pass on the CI runner | open |
| R-05-04 | INFO | tests/relay_m2.rs + tests/security_m3.rs | The rejection/reset assertions tolerate EOF/timeout-without-frame, softer than the "byte-identical on every arm" / "RESET" claims | open (info) |
| R-05-05 | INFO | .github/workflows/ci.yml | The two new jobs (release-artifacts, soak-chaos) carry no `timeout-minutes` (house pattern, but these are the long-running jobs) | open (info) |
| R-05-06 | INFO | deploy/pullpipe-remote@.service + README.md | `Group=pullpipe` assumes a same-name group the README's `useradd` recipe does not create on RHEL-family systems | open (info) |
| R-05-07 | INFO | src/audit.rs:60-68 | Audit file inherits the process umask (0644 typical) outside the systemd template; launchd/CLI runs leave flow metadata world-readable | open (info) |
| R-05-08 | INFO | .planning/phases/05-polish-m3/05-SECURITY.md (T-05-07) | "scans every logging call site in src/" — the gate covers 4 of 11 modules (local/remote/pairing/relay) | open (info) |

## R-05-01 — BLOCKER — fmt drift from the 05-05 suite lands dirty (OPEN)

`cargo fmt --all -- --check` fails with 16 diff hunks, all in
`tests/security_m3.rs` (first at :17 — the 107-char import line rustfmt
wants rewrapped). Reproduced with the repo's pinned toolchain: channel
1.85 → rustfmt 1.8.0-stable, identical to the CI runner's. The `check`
job's first step (`cargo fmt --all -- --check`, ci.yml:16) therefore goes
red on ubuntu, macOS AND windows before any test runs. `55e0972` fixed the
05-02 KeepAlive rewrap but the security_m3 drift (landed `6cd423f`) was
never formatted.

Fix: `cargo fmt --all` + commit the formatted `tests/security_m3.rs`.

## R-05-02 — BLOCKER — zig tarball URL 404s (OPEN)

ci.yml:54 downloads `zig-linux-x86_64-0.17.0.tar.xz`. Live-verified today:
`curl -sI https://ziglang.org/download/0.17.0/zig-linux-x86_64-0.17.0.tar.xz`
→ 404; the official index (`https://ziglang.org/download/index.json`) only
publishes `zig-x86_64-linux-0.17.0.tar.xz` (200, 57332648 bytes), which
matches the pinned sha256 `1cbe9df9…e2026` — so the KEYS pin is correct,
the URL is not. `curl -fsSL` hard-fails → the musl leg of `release-artifacts`
is red on every run, and T-05-05's "verified in ci.yml before use" is
unreachable.

Fix: change the URL to
`https://ziglang.org/download/0.17.0/zig-x86_64-linux-0.17.0.tar.xz`
(and re-run the musl leg; rustup auto-installs the missing musl std target on
current runners, so no `targets:` entry is needed with zigbuild).

## R-05-03 — BLOCKER — netem leg can never pair: relay/remote address mismatch (OPEN)

`tests/soak_chaos.rs`: the relay is spawned inside the netns with
`--listen 10.66.0.2:{relay_port}` (:398-403) and `TcpListener::bind` binds
exactly that address, while the remote inside the SAME netns dials
`--connect 127.0.0.1:{relay_port}` (:406-412). Nothing listens on the
netns loopback → ECONNREFUSED forever → the remote never registers its
slot → `wait_first_flow` panics at its 30 s budget, deterministically, on
the dedicated ubuntu `soak-chaos` job (its first disruptive leg). The
kill -9 leg is consistent (all on 127.0.0.1, host), so this is confined to
the netem leg. The guard/leg structure is otherwise honest (loud non-ignored
guard, `#[ignore]` with explicit CI-authority reason, D-05-13 contract).

Fix: `--connect 10.66.0.2:{relay_port}` for the remote leg (in-netns
same-address dial), or bind the relay on 0.0.0.0.

## R-05-04 — INFO — rejection observables are tolerated, not asserted (open)

`relay_m2::expect_rejection` (:38-56) accepts `Ok(0)` (EOF without frame) on
every arm, and `security_m3::session_stream_resets_on_bad_version`
(:88-91) accepts a bare 10 s timeout as the reset observable, so the
"byte-identical 1-byte frame on every arm" (SECURITY.md T-05-07 wording)
and "RESET" claims are stronger than the assertions. The relay source does
write the uniform frame on every arm and both negative legs carry working
positive controls, so this is a claim-precision issue, not a hole.

## R-05-05 — INFO — no timeout-minutes on the new CI jobs (open)

Pre-existing house pattern (the `check` job also has none), but the two NEW
jobs are the long-running ones (cargo install + zigbuild; ~4-5 min soak
suite). `release-artifacts` and `soak-chaos` would benefit from explicit
`timeout-minutes` so a hung netns teardown cannot burn a full runner hour.

## R-05-06 — INFO — `Group=pullpipe` depends on a matching group existing (open)

`useradd --system …` creates the same-name group only under
USERGROUPS_ENAB (Debian/Ubuntu). On RHEL-family the unit fails at
`Group=pullpipe`. The README recipe and unit header should add
`groupadd -r pullpipe` (or `useradd --user-group`).

## R-05-07 — INFO — audit file inherits process umask outside systemd (open)

`AuditWriter::open` (src/audit.rs:60-68) creates the file with the process
umask — 0644 on a plain CLI/launchd run. The systemd template's UMask=0077
closes it there; the plist has no equivalent. No plan or SECURITY row
promised 0600, and the schema itself is secret-free, but flow metadata
(peer addresses, targets, byte counts) sits world-readable by default.

## R-05-08 — INFO — SECURITY.md oversells the source-gate's file coverage (open)

`security_m3::no_secret_material_in_logging_call_sites` scans exactly four
modules (src/local.rs, remote.rs, pairing.rs, relay.rs — `:230-235`), while
SECURITY.md T-05-07 (and 05-05-SUMMARY's pattern note) says "every logging
call site in src/". Six modules (keys, crypto, config, session, hello, audit)
are not covered by that gate; my manual grep sweep this review found zero
interpolations today, so this is an artifact-precision fix, not a leak.

## Verified-good notes (no finding)

- Audit schema fixed at 8 secret-free fields, JSONL values isolated by
  `serde_json::to_string` (no injection); unwritable path fails startup fast
  (`audit_m3::unwritable_audit_path_fails_fast` reviewed as genuinely
  fast-fail).
- df94929's class holds everywhere: zero `tracing::` interpolations of
  code/PSK/pair-code in the current tree (grep sweep + the in-suite gate).
- Locked constants, dependency pins, `/STACK` config, RELY-01 CI grep were
  all verified byte-identical to the phase-4 commitments.
- Brute-force throttle design (constant-time `ct_eq`, single shared
  rejection frame, uniform feedback delay, single-use consumed markers) is
  intact and the new 13-attempt leg exercises the arms.

## Method note

Reviewed inline (no dispatch depth available in this runtime). Re-ran on
this host with the repo-pinned 1.85 toolchain: `cargo test --test
security_m3` 6/6, `--test audit_m3` 4/4, `--test relay_m2
brute_force_wrong_codes_identical_rejection` 1/1 (24.6 s), `cargo fmt
--all -- --check` RED (R-05-01). Live-fetched the ziglang download index
and the two tarball URLs (R-05-02). The soak netem leg cannot run on this
macOS host (netns/root) — R-05-03 rests on the deterministic code-reading
evidence recorded above, per the suite's own CI-authoritative contract.
