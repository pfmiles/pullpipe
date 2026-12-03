# Phase 5: Polish (M3) - Research

**Researched:** 2026-12-03
**Domain:** Remote-side JSONL audit trail, systemd/launchd deployment units, cargo-zigbuild per-OS release artifacts, latency-regression + soak/chaos evidence net, security re-verification
**Confidence:** HIGH

## Summary

Phase 5 is the M3 polish: it ships the remote-side trust record (SEC-03), the unprivileged deployment story (OPS-02), the per-OS release-artifact verification (OPS-03 watch item (a) — musl-static Linux relay via cargo-zigbuild, native Mach-O macOS, native MSVC PE Windows; `~500 KiB` applies to the musl artifact only), the latency-regression + soak/chaos evidence net (TC-netem in an in-test netns+veth, real `kill -9`, NAT-idle, T1–T6 holding — pinned to the ubuntu runner per watch item (b)), and the security re-review (downgrade/rollback rejection machine-proven, keyless-relay gates re-run, brute-force throttling effectiveness, no secrets in logs or audit records). Hooks verified against the phase-4 tree: the ONLY production-code touch point is `remote::run_flow`, which already owns the per-flow `PumpReport` (bytes both ways + `CloseReason`) at flow close — the audit record is constructed there; nothing else in pump/session/crypto/relay changes. All other work is additive (new modules, template files, tests, CI steps).

**Primary recommendation:** Implement a small `src/audit.rs` with a `serde_json`-backed `AuditWriter` (exact-pinned dep — the D-08 zero-churn convention; hand-rolling JSON escaping is rejected attack surface), schema `{ts, event:"flow", source, target, bytes_up, bytes_down, close_reason, duration_ms}`, default-ON at `audit.jsonl` under the XDG state dir (same resolution discipline as `keys::keys_dir`), `--audit-file` override + `--no-audit` explicit opt-out + fail-fast on an unwritable path. Ship `deploy/pullpipe-remote@.service` (systemd, unprivileged `User=pullpipe`, `StateDirectory` + XDG rebinding under `ProtectHome=read-only`, restart hardening) and `deploy/com.pullpipe.remote.plist` (LaunchAgent, per-user unprivileged, `KeepAlive`), verified by a portable contract test plus `plutil -lint` (macOS) and `systemd-analyze verify` (ubuntu CI). Rework the CI `musl-static` job into a per-OS `release-artifacts` matrix (zigbuild musl with a measured-frozen size gate + native Mach-O/PE builds with `file` gates + boot smokes), add a dedicated ubuntu `soak-chaos` job (`--include-ignored`, root + tc), and land `tests/latency_regression.rs` (portable) + `tests/soak_chaos.rs` (`#[ignore]`-pinned to ubuntu with a loud off-platform guard). Locked constants are re-carried verbatim and never re-decided.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions (D-05-01..D-05-13 — operator pre-authorized full autonomy 2026-12-03; adopt as recorded)
- D-05-01 One JSONL record per completed inbound flow on the REMOTE role at flow close in `remote::run_flow` from the `PumpReport`; setup failures create no record (no flow, no bytes).
- D-05-02 Schema `{ts RFC3339 UTC+ms, event:"flow", source, target, bytes_up, bytes_down, close_reason, duration_ms}`; `source` = tunnel peer address at accept (direct: local machine's addr; relay: relay's addr); structurally incapable of carrying code/PSK/key material.
- D-05-03 Default-ON `audit.jsonl` under XDG state dir; `--audit-file PATH` override; `--no-audit` explicit opt-out; unwritable path fails remote startup fast; append+flush per record.
- D-05-04 `serde_json` new main dep, exact-pinned at the lock version (zero churn convention); hand-rolled JSON escaping rejected.
- D-05-05 Windows always-on story OUT OF SCOPE for v0.1.0 (backlog todo seeded).
- D-05-06/07 `deploy/pullpipe-remote@.service` + `deploy/com.pullpipe.remote.plist`; hardening set; portable contract test + plutil (macOS) + systemd-analyze (ubuntu CI).
- D-05-08 Per-OS artifacts; zigbuild only for musl; SIZE gate baseline-measured first on the full phase-5 tree, ~500 KiB read as ≤512 KiB unless measurement forces a justified recorded re-decision; never silently raised.
- D-05-09/10 `tests/latency_regression.rs` (portable, matrix-green, p50 tunnel ≤2.5× direct) + `tests/soak_chaos.rs` (ubuntu-pinned, `#[ignore]`, netns+veth netem, real kill -9, NAT-idle ≥2×HEARTBEAT_INTERVAL, T1–T6 asserted; dedicated ubuntu CI job).
- D-05-11 Security review on the FULL codebase: version-rejection legs, RELY-01 gates re-run, brute-force effectiveness leg, no-secrets scan leg.
- D-05-12 `--audit-file`/`--no-audit` on RemoteArgs only; locked help examples; cli_surface legs.
- D-05-13 soak/chaos CI-authoritative; everything else locally green on macOS; local-red/CI-green contract verbatim; windows CI quirks respected.

### Decided autonomously (all; see CONTEXT.md for the per-question rationale)
Audit destination/lifecycle; serde_json + hand-rolled RFC3339-ms; source = tunnel peer; deploy dir + hardening set; zigbuild-musl-only + per-OS natives; gate frozen on measurement; netns+veth loss injection; `#[ignore]` + dedicated ubuntu job; version-mismatch fixture legs; no-secrets scan net.

### Deferred Ideas (OUT OF SCOPE)
Windows client service (v1.x backlog todo), GitHub Release publishing (operator), QR codes (OPS-11), multi-mapping (OPS-12), extending soak/chaos across the 3-OS matrix.

### Locked constants (NEVER re-decided — carried verbatim)
HEARTBEAT_INTERVAL 15 s · HEARTBEAT_MISSES 3 · SESSION_DEAD_AFTER 45 s · READY_WAIT 1000 ms · REDIAL_INTERVAL 2000 ms · Noise `XXpsk0_25519_ChaChaPoly_BLAKE2s` + `KK_25519_ChaChaPoly_BLAKE2s` · u16-BE frame len cap 65535 (MAXMSGLEN) · deps snow =0.10.0, argon2 =0.5.3, rand =0.9.5 · relay match key blake2b-256(relay‖statics)[..16].
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SEC-03 | Remote-side audit: JSONL record per inbound flow — source, target, bytes, close reason | `remote::run_flow` PumpReport hook; `src/audit.rs` AuditWriter; serde_json; §Pattern 1 |
| OPS-02 | systemd/launchd unit templates, unprivileged running | `deploy/` templates with hardening set; contract test + CI lint gates; §Pattern 2 |

## Success Criteria (goals beyond the requirement letters — each is a phase truth)
1. JSONL audit per flow (SEC-03, D-05-01..04/12).
2. systemd unit + launchd plist running unprivileged with restart hardening (OPS-02, D-05-06/07).
3. cargo-zigbuild per-OS artifacts, ~500 KiB musl size verified on the FULL codebase (D-05-08, watch item (a)).
4. Latency regression + soak/chaos (kill -9, packet loss, NAT idle) with T1–T6 holding (D-05-09/10, watch item (b)).
5. Security review passes: downgrade/rollback rejected, keyless-relay build check, pairing brute-force throttling effective, no secrets in logs or audit records (D-05-11).
</phase_requirements>

<architecture_patterns>
## Architecture Patterns

1. **Audit-at-flow-close (D-05-01).** The remote's `run_flow` is the single per-flow completion point and already prints the D-06 close lines from `PumpReport { client_to_target, target_to_client, reason: CloseReason }`. The AuditWriter call replaces/augments exactly there: one structured record per completed flow, nothing per-byte, nothing per-stream-setup. Source address: `establish_and_serve` already captures `peer` (pre-wrap); thread it through `serve_session` into the flow task — the same plumbing shape as `local`/`target_str`.
2. **Dir-resolution reuse (D-05-03).** The audit state dir resolves exactly like `keys::keys_dir()`: XDG_STATE_HOME → `~/.local/state` → `key-value temp fallback`, subdir `pullpipe/`, file `audit.jsonl`; create_dir_all + OpenOptions append + per-record write_all+flush; the writer is one shared handle (tokio `Mutex<File>`), created at `RemoteArgs::run` after policy validation so an unwritable path exits nonzero BEFORE the first dial.
3. **Contract-test the packaging (D-05-06/07).** The deploy templates are text artifacts verified by a portable Rust test asserting required directive lines, plus plutil/systemd-analyze at CI. Same machine-checked-invariant family as the RELY-01 grep gate.
4. **Measured-frozen gates (D-05-08).** CI size/static gates mirror the phase-1 musl `file` + `--help` pattern; the SIZE gate value is frozen from a local zigbuild measurement on the full phase-5 tree, recorded in the workflow comment and the plan SUMMARY — per the decision rule, never guessed.
5. **Honest environment pinning (D-05-10/13).** The soak suite uses `#[ignore]` + a non-ignored loud guard (linux + root + `ip`/`tc` present, else eprintln + return) + a dedicated ubuntu CI job with `--include-ignored`; latency_regression is un-ignored and must be green locally and on all 3 OS.

## Architectural Responsibility Map

| Capability | Tier | Owner |
|------------|------|-------|
| Audit record construction + file I/O | remote role (home machine) | `src/audit.rs` (new) + `remote::run_flow` hook |
| CLI surface for audit | CLI layer | `src/cli.rs` RemoteArgs + `src/main.rs` wiring |
| Deployment units | packaging tier | `deploy/` (new dir) + README section |
| Release build/size verification | CI/release tier | `.github/workflows/ci.yml` jobs |
| Regression/chaos evidence | test tier | `tests/latency_regression.rs`, `tests/soak_chaos.rs`, `tests/security_m3.rs` |
</architecture_patterns>

<dont_hand_roll>
## Don't Hand-Roll

- JSON serialization: `serde_json` (serde already exact-pinned) — manual JSON escaping is rejected attack surface.
- Timestamps: hand-rolled RFC3339-ms formatter in `audit.rs` (SystemTime → UTC y-m-d h:m:s.mmmZ) — a ~40-line pure function with unit legs; adding chrono for one field is not justified.
- Netns/veth setup: std::process Command wrappers over the stock `ip`/`tc` utilities (root-only, Linux-only) — in-test netns is the established way to isolate netem; lo is never touched.
- Spawned binaries in soak legs: `env!("CARGO_BIN_EXE_pullpipe")` — the canonical integration-test path to the real binary.

## Common Pitfalls

1. **Audit line injection:** the `target` string is validator-passed (parse-before-allocate in hello.rs) but is STILL attacker-influenced text; serde_json quoting neutralizes it — never string-concatenate JSON.
2. **Unwritable audit path must not silently degrade:** open at startup, fail fast — a trust record that silently vanished is worse than a refused start.
3. **`grep -c` gates count comments** (#4927): all plan gates run against the current tree with `[HEAD=… EXPECT…]` baselines; counts use patterns that cannot match plan prose.
4. **Windows/pwsh CI lesson:** any POSIX shell construct in a `run:` step that executes on windows needs `shell: bash`; keep new windows-run steps bare single commands.
5. **MSVC 1 MiB main-thread stack:** `.cargo/config.toml` already sets /STACK:8388608 — keep it; new spawn-heavy CI work rides the existing windows job.
6. **New `#[cfg(windows)]` blocks:** no block-tail `return` (KB: windows-clippy-needless-return); prefer expression-form.
7. **Same-wave file conflicts:** plans that touch the same file live in different waves (`ci.yml` is owned by 05-04 alone; `tests/cli_surface.rs` by 05-01 alone).
</dont_hand_roll>

## Package Legitimacy Audit

| Package | Version | Source | Verified | Notes |
|---------|---------|--------|----------|--------|
| serde_json | exact `=x.y.z` (first version `cargo add` resolves against the pinned registry; recorded in Cargo.lock + SUMMARY) | crates.io | YES — maintained by the serde project (dtolnay), the de-facto Rust JSON serializer, 200M+ downloads, long stable 1.x line; already a transitive dependency of the ecosystem | New MAIN dependency added for D-05-04; exact-pinned per D-08 convention; no other new cargo deps in this phase |
| cargo-zigbuild (CI tool, NOT a cargo dep) | 0.23.4 | crates.io | YES — the version already verified locally with zig 0.17.0 on this host (phase-1 pairing; crates.io install `--locked`) | Installed inside the CI job only; the product's Cargo.toml/lock is untouched by it |
| zig (CI tool) | 0.17.0 | ziglang.org official tarball | YES — checksum-pinned download in the CI job; the verified local pair | CI-tool path only; product never links zig |

No `[ASSUMED]`/`[SUS]` packages: no blocking human checkpoints needed (all three verified choices above).

## Open Questions (RESOLVED)

1. **Musl size gate value** — RESOLVED by local measurement on the full phase-5 tree (2026-12-03 evidence runs): locked-profile opt-3 musl = 2402.3 KiB → opt-level="s" = 1890.8 KiB (−511.5 KiB, ≥ the 150 KiB adoption rule). ADOPTED: `opt-level = "s"` (locked triple untouched); SIZE gate frozen at 1920 KiB = 1966080 bytes. HONEST DEVIATION RECORD: the ~500 KiB OPS-03 target is not reachable by this dependency set (tokio+clap+snow+argon2+blake2+yamux statically linked ≈ 1.9 MiB even maximally shrunk/stripped); D-05-08's re-decision clause fires — the gate freezes on evidence, the deviation is recorded in the ci.yml comment + 05-03 SUMMARY, and criterion-3 status is reported honestly at verification (never faked).
2. **Where the CI template-lint steps live** — RESOLVED: in the per-OS `release-artifacts` jobs (systemd-analyze on ubuntu, plutil -lint on macOS); the windows job has no unit format to lint.
3. **How the soak suite proves NAT-idle without a real NAT** — RESOLVED: ≥2×HEARTbeat silence (40 s at the locked 15 s heartbeat) with zero traffic, then an immediate flow — the heartbeat's keepalive traffic is what keeps a NAT mapping alive, so silence-survival is the property being evidenced.
4. **How packet loss is injected without poisoning the host** — RESOLVED: in-test `ip netns` + veth pair + `tc qdisc add dev veth root netem loss 10%`; removed in reverse order (RAII guard); lo never touched.

## Validation Architecture

Automated: Rust `#[test]`/`#[tokio::test]` in-process fixture harness (tokio 1.54) + assert_cmd for CLI legs (the project's locked pattern; tokio =1.54.0 UNCHANGED). New suites: `audit_m3` (AuditWriter unit legs + fixture record + fail-fast + no-secrets field set), `deploy_templates` (directive contract), `latency_regression` (portable, deterministic thresholds), `soak_chaos` (linux/root/tc-guarded, `#[ignore]` outside the dedicated ubuntu job), `security_m3` (version-rejection, no-secrets scan), plus additions to `relay_m2` (brute-force effectiveness) and `cli_surface` (audit flag locks). Full-suite command: `cargo test --all-targets && cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check`; musl evidence via `cargo zigbuild` + `file`; CI adds systemd-analyze/plutil/tc legs. Estimated per-leg runtime: latency ~10–30 s; soak legs 30–90 s each (CI-only); everything else on the existing sub-second/second scale.

## Per-Task Verification Map

(Seeded in 05-VALIDATION.md from the PLAN files after planning — every runnable verify carries `<automated>` + `<fails_when>` + `[VALIDATED:/UNVALIDATABLE:]` provenance.)
