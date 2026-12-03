# Phase 5 (Polish M3) — Pattern Map

Extracted 2026-12-03 from the phase-4 tree (analogs verified against HEAD `845f462`).

## File Classification

| New/Modified File | Role | Closest Analog | Key Patterns to Reuse |
|-------------------|------|----------------|-----------------------|
| `src/audit.rs` (new) | JSONL trust-record writer | `src/keys.rs` (dir resolution + file hygiene), `src/logging.rs` (tracing init), `src/pump.rs` (typed report structs) | `keys::keys_dir()` XDG→home→temp precedence shape; `OpenOptions` append; exact module doc style (//! header naming the requirement IDs); `#[cfg(test)] mod tests` with temp-dir fixtures |
| `src/remote.rs` (modified) | audit hook at flow close | itself (D-06 close lines in `run_flow`) | The `run_flow` match on `report.reason` is the hook point; thread `&AuditWriter` + `peer` through `run → redial_loop/relay_redial_loop → establish_and_serve → serve_session → setup_flow` (same plumbing as `dial_timeout`/`resolver` borrowed inline across the spawn) |
| `src/cli.rs` (modified) | `--audit-file` / `--no-audit` | `RemoteArgs` existing `--key-file` / `--no-encrypt` flags | derive clap pattern, `help` lines with locked-example discipline, allow_hyphen precedent if needed |
| `src/main.rs` (verify only) | role dispatch | unchanged | `RemoteArgs::run` path only |
| `tests/audit_m3.rs` (new) | audit fixture legs | `tests/noise_m2.rs` (fixture + filesystem assertions), `tests/cli_surface.rs` (spawn legs) | in-process production internals; temp-dir `--audit-file` provisioning; assert_cmd fail-fast leg |
| `tests/deploy_templates.rs` (new) | packaging contract | `tests/security_policy.rs` (policy presence gates) | read-file + required-line assertions; portable (no platform gating) |
| `tests/latency_regression.rs` (new) | RTT ratio + T-legs | `tests/relay_m2.rs` + `tests/direct_m0.rs` (in-process local+remote+echo fixtures) | session fixture assembly with injectable `SessionConfig`; median of N round trips; T1 half-close / T3 nodelay assertions |
| `tests/soak_chaos.rs` (new) | kill -9 / netem / NAT-idle | `tests/mux_m1.rs` (corpse injector, death fixtures) + `CARGO_BIN_EXE` precedent | `#[ignore]` suite + loud off-platform guard; Command wrappers for `ip`/`tc`; RAII teardown; reconnect-without-repair assertions reusing the KK statics pair shape |
| `tests/security_m3.rs` (new) | downgrade + no-secrets legs | `tests/noise_m2.rs` (wrong-code negative legs), `tests/mux_m1.rs` (log_capture subscriber) | version≠1 rejection legs fed through `hello` codecs; captured tracing scan for a distinctive code/PSK |
| `deploy/pullpipe-remote@.service`, `deploy/com.pullpipe.remote.plist` (new dir) | packaging text | `.github/workflows/ci.yml` (already-linted text contract precedent) | header comments documenting every placeholder; machine-assertable directive lines |
| `.github/workflows/ci.yml` (modified) | per-OS release matrix + soak job | itself (pinned SHAs, `shell: bash` on POSIX steps, `file`/`--help` gates) | keep RELY-01 gate byte-identical; keep /STACK untouched; measured-then-frozen size gate comment |

## No Analog Found

- `cargo-zigbuild` CI leg (zig tarball + crates.io install): no in-repo analog — follow the RESEARCH package-legitimacy table + the phase-1 verified local pair (zig 0.17.0 + cargo-zigbuild 0.23.4).
- systemd-analyze / plutil lint steps: no in-repo analog — single bare commands, pwsh-safe where applicable.

## Shared Patterns

- Exact-pinned deps (`=x.y.z`) with zero version churn — serde_json follows (D-05-04).
- Machine-checked invariant gates with `[HEAD=… EXPECT…]` baselines — all new plan grep gates.
- Honest CI-authoritative recording for suites the dev host cannot run — soak/chaos + windows-only code (D-05-13, KB lessons).
- Never weaken/rename/skip a test for the dev-host supervisor — the soak suite's ignore/guard is the roadmap watch-item pin, not a test weakening.
