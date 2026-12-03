# Review Disposition — Phase 05

Source: 05-REVIEW.md (standard-depth first pass over `845f462..HEAD`:
blockers 3, warnings 0, infos 5; then the re-review of fix batch 1, which
closed every finding). Each fix below was re-opened as its real commit
diff AND checked against the surrounding HEAD source by the fresh
re-reviewer; the Verified column records that pass, not the fixer's claim.

| ID | Severity | Verified | Disposition |
|----|----------|----------|-------------|
| R-05-01 | BLOCKER | ✓ `f3fa578` | `cargo fmt --all` reflow of `tests/security_m3.rs` only; diff proven PURE formatting (import reorder, trailing commas, let-else `;` — zero semantic delta); `cargo fmt --all -- --check` GREEN → 3-OS `check` step 1 restored |
| R-05-02 | BLOCKER | ✓ `e35b048` | ci.yml zig URL → official `zig-x86_64-linux-0.17.0.tar.xz`; live HTTP 200, Content-Length 57332648; index shasum == pinned `1cbe9df9…e2026` — pin and version 0.17.0 untouched, sha256sum verify step intact |
| R-05-03 | BLOCKER | ✓ `76fb3b1` | netem leg remote `--connect` → `10.66.0.2:{relay_port}` = the relay's bind address, and 10.66.0.2 IS the netns-side veth address (`NetEnv::up`: pp1 in-netns), both children in the SAME netns — self-consistent per plan 05-04 Task-2. Binding unchanged. E2E stays CI-authoritative (ubuntu `soak-chaos`, D-05-13); this macOS host cannot netns/tc, recorded honestly |
| R-05-04 | INFO | ✓ `cb7f2e4` | STRENGTHENED, nothing weakened: `relay_m2::expect_rejection` panics on EOF-without-frame (exact 1-byte 0x00 on every arm); `security_m3::session_stream_resets_on_bad_version` requires `Err(ConnectionReset)` (app-constructed `session_lost`, OS-independent — Windows-safe) and panics on a bare timeout. Evidence: relay_m2 13/13, security_m3 6/6 |
| R-05-05 | INFO | ✓ `9c27901` | `timeout-minutes: 30` at job level on both new jobs; comment text accurate (zig download + cargo-zigbuild-from-source; ~5 min soak). POSIX steps keep `shell: bash` |
| R-05-06 | INFO | ✓ `02e04e9` | `sudo groupadd -r pullpipe` in the unit install header AND the README recipe — closes the RHEL-family gap without breaking the Debian USERGROUPS_ENAB path. `deploy_templates.rs` pins the line (2/2 green) |
| R-05-07 | INFO | ✓ `5093a05` | `AuditWriter::open` creates a FRESH file 0600 owner-only on unix — cfg-gated `OpenOptionsExt::mode(0o600)` before the open, the keys.rs CRYP-03 pattern (src/keys.rs:71/183/202); umask can only narrow, existing-file modes untouched, windows behavior unchanged. New unix-gated mode leg: audit_m3 5/5 |
| R-05-08 | INFO | ✓ `198d1e5` | gate scans the COMPLETE 16-module src/ inventory — equals `ls src/*.rs` (16 files, exact set), so SECURITY.md T-05-07's "every logging call site in src/" is literally true; pattern unchanged and green (security_m3 6/6) |

Extra commit outside the findings list: `3cdda52` — ACCEPTED by the
re-reviewer. Minimal clippy-hygiene fold (map+format+collect → `fold` with
`String::with_capacity(64)`), behavior-identical, and it restores the
3-OS `check` job's second step: `cargo clippy --all-targets -- -D warnings`
is GREEN on the final tree.

Fix-honesty contract (D-05-13) holds through batch 1: no disruptive test
was weakened, renamed, or cfg'd out for the dev host — every assertion
change tightens, and the netem fix is code-verified against the fixture
and plan intent with the ubuntu `soak-chaos` job as the authoritative e2e
verdict. Locked constants (HEARTBEAT 15 s/3, SESSION_DEAD_AFTER 45 s,
READY_WAIT 1 s, REDIAL 2 s, Noise XXpsk0/KK, 65535 u16-BE frames,
blake2b-256→16 B relay match, snow/argon2/rand/serde_json pins, MSVC
/STACK) are untouched by every fix commit; `Cargo.toml`/`Cargo.lock`/
`.cargo/config.toml` unchanged since the batch-1 baseline.

Re-review sanity on the final tree (pinned 1.85): fmt check 0 ·
clippy `-D warnings` 0 · security_m3 6/6 · audit_m3 5/5 ·
deploy_templates 2/2 · relay_m2 13/13. No new findings introduced by the
fix batch. **Open: 0 — status: clean.** GO for S4 verification.
