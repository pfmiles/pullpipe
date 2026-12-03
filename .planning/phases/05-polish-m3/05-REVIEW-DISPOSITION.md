# Review Disposition — Phase 05

Source: 05-REVIEW.md (standard-depth first pass over `845f462..HEAD`:
blockers 3, warnings 0, infos 5). Fix batch 1 (R-05-01..R-05-08) applied by
the code-fixer; every finding below records its commit and test evidence.
A fresh reviewer re-runs the review against this tree afterwards.

| ID | Severity | Disposition |
|----|----------|-------------|
| R-05-01 | BLOCKER | **fixed** (`f3fa578`) — `cargo fmt --all` on the pinned 1.85 rustfmt; `cargo fmt --all -- --check` GREEN (16 hunks were confined to `tests/security_m3.rs`, the 3-OS `check` matrix's first step restored) |
| R-05-02 | BLOCKER | **fixed** (`e35b048`) — ci.yml zig URL → canonical `zig-x86_64-linux-0.17.0.tar.xz`. Live-verified: `curl -sIL <fixed-url>` = HTTP 200 with Content-Length 57332648 (matches the official index); index shasum == the pinned `1cbe9df9…e2026` — pin and version untouched |
| R-05-03 | BLOCKER | **fixed** (`76fb3b1`) — netem leg remote `--connect` → `10.66.0.2:{relay_port}` (the relay's in-netns veth address, per plan 05-04 Task-2's "dialing the relay's netns address"); relay binding unchanged. Local evidence: suite compiles, guard passes loudly, disruptive legs `#[ignore]`d as designed; this macOS host cannot e2e netns/tc — **final authority = the ubuntu `soak-chaos` CI job** (D-05-13) |
| R-05-04 | INFO | **fixed** (`cb7f2e4`) — insertions tightened to the claims: `relay_m2::expect_rejection` now PANICS on EOF-without-frame (exact 1-byte 0x00 required on every arm — the relay's single `reject` route writes it before closing); `security_m3::session_stream_resets_on_bad_version` requires a terminal reset-class observable (`Err(ConnectionReset)` via the session T2 triage) and PANICS on a bare timeout (a hang is not a RST). Evidence: relay_m2 13/13 (incl. brute-force leg), security_m3 6/6 |
| R-05-05 | INFO | **fixed** (`9c27901`) — `timeout-minutes: 30` added to both new jobs (`release-artifacts`: zig download + cargo-zigbuild-from-source + zigbuild; `soak-chaos`: debug build + ~5 min disruptive suite); bounds a hung netns teardown (T-05-04) from a full runner hour; every POSIX step keeps `shell: bash` |
| R-05-06 | INFO | **fixed** (`02e04e9`) — group creation explicit: `sudo groupadd -r pullpipe` added to the unit's install header AND the README Deployment recipe (RHEL-family `useradd` does not create the same-name group; Debian's USERGROUPS_ENAB path unaffected). `deploy_templates.rs` now pins the line in its required inventory (service_unit_exists_with_required_directives green) |
| R-05-07 | INFO | **fixed** (`5093a05`) — `AuditWriter::open` creates a FRESH file 0600 owner-only on unix (`OpenOptionsExt::mode(0o600)` before the open — the keys.rs CRYP-03 no-umask-window pattern, `#[cfg(unix)]`; windows behavior unchanged per the keys.rs precedent). New `audit_m3::audit_file_created_0600_owner_only` leg asserts the unix mode (audit_m3 5/5) |
| R-05-08 | INFO | **fixed** (`198d1e5`) — the `security_m3` source gate now scans the COMPLETE 16-module `src/` inventory (was 4), so SECURITY.md T-05-07's "every logging call site in src/" claim is literally true; gate logic unchanged, suite 6/6 — extending was unblocked (the reviewer's own manual sweep had already found zero interpolations) |

Fix-honesty contract (D-05-13) holds: no disruptive test was weakened, renamed,
or cfg'd out for the dev host — the netem fix (R-05-03) is code-verified against
the plan's fixture intent, with the ubuntu `soak-chaos` job as the authoritative
e2e verdict. Locked constants (HEARTBEAT 15 s/3, SESSION_DEAD_AFTER 45 s,
READY_WAIT 1 s, REDIAL 2 s, Noise XXpsk0/KK, 65535 u16-BE frames,
blake2b-256→16 B relay match, snow/argon2/rand/serde_json pins, MSVC /STACK)
and the never-clobber statics contract were not touched by any fix.

Tree hygiene beyond the eight findings: `3cdda52` fixes a pre-existing
`clippy::format_collect` warning in `tests/security_m3.rs` (landed with
`6cd423f`) so `cargo clippy --all-targets -- -D warnings` — the 3-OS `check`
job's second step — is green on the final tree rather than merely the fmt
step restored by R-05-01.

