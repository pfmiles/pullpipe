---
phase: 05-polish-m3
threats_open: 0
threats_total: 8
status: secure
completed: 2026-12-03
---

# Phase 05 Security Review (05-05 — execute-time re-review, D-05-11)

Threat register re-derived from the phase's five plans (05-01..05-05 embedded STRIDE
tables) plus the security re-review's finding. Every threat carries a disposition with
the fixture leg or pinned CI gate that proves it — zero rows rest on prose alone. The
frontmatter above was finalized ONLY after the Task-3 gates below ran green on this
exact tree; every cited local gate was re-run during this task, not inherited from an
earlier session.

## Gate runs on this tree (evidence recorded at write time)

- `cargo test --test relay_m2` → **13 passed / 0 failed** (incl. the effectiveness leg
  `brute_force_wrong_codes_identical_rejection`: 12 rapid wrong-code attempts from one
  peer all byte-identical constant-time rejections; cap legs `feedback_equal_and_bounded`,
  `conn_cap_rejects_extra`, `single_use`, `ttl_expiry_frames_the_holder`)
- `cargo test --test noise_m2` → **5 passed / 0 failed** (KK/XXpsk0 statics legs)
- `cargo test --test security_m3` → **6 passed / 0 failed** (three version-rejection
  legs, two no-secrets scans, RELY-01 self-scan)
- RELY-01 machine gate re-run → **clean**: zero matches for
  `snow|argon2|noise_|chacha|blake2|TcpStream::connect|lookup_host` in `src/relay.rs`
  (identical to the CI rel-01 step)

## Re-attestations (phase-4 claims re-proven on the phase-5 tree)

- **RELY-01 keyless relay stays dumb** — re-run both ways: the shell grep gate above is
  clean, and the in-test structural scan `security_m3#rely01_self_scan_full_codebase`
  reads `src/relay.rs` via std and asserts zero crypto-crate symbols and zero outbound
  dial primitives.
- **Pairing brute-force throttling is effective (D-05-11)** — `relay_m2#brute_force_`
  `wrong_codes_identical_rejection`: 12 rapid wrong-code attempts from one peer all
  receive byte-identical constant-time rejections and the per-IP cap legs bite —
  no oracle, no amplification (the plan's Task-2 leg, additive-only edit to the
  existing anti-abuse set).
- **No secrets reach logs or the audit file (D-05-02 re-attested by D-05-11)** — the
  distinctive pair-code `29461378` and PSK hex marker run: zero hits in captured
  tracing and in the real audit lines produced by that flow, with positive controls
  (flags present, lines parse, bytes flowed) — `security_m3#audit_and_logs_leak_no_secrets`.

## Threat Register

| ID | Category | Boundary | Disposition | Mitigation evidence |
|----|----------|----------|-------------|---------------------|
| T-05-01 | Information disclosure: audit log leaks secrets | runtime → audit file | mitigated | Fixed-field schema structurally — `src/audit.rs` `AuditEntry` serializes via `serde_json::to_string`; no free-form caller-supplied keys (the writer asserts no `code`/`psk`/`key` field can exist). Proven by `tests/audit_m3.rs` (`flow_writes_audit_record`, `no_audit_writes_nothing`) plus the `security_m3#audit_and_logs_leak_no_secrets` rescan: a distinctive pair-code + PSK run's real audit lines contain zero hits and still parse (positive control) |
| T-05-02 | Injection: attacker-influenced metadata corrupts or forges audit JSONL | peer → audit sink | mitigated | Value-level serde_json quoting everywhere (pin `serde_json =1.0.154`) — no string concatenation in the writer; write failures fail fast: `audit_m3#unwritable_audit_path_fails_fast` (the tunnel does not run audit-blind) |
| T-05-03 | Privilege: deploy templates run with more privilege than needed | deploy → runtime | mitigated | `deploy_templates.rs` contract legs (`service_unit_exists_with_required_directives`, `plist_exists_with_required_keys`) pin `User=pullpipe`, `NoNewPrivileges=true`, `ProtectSystem=strict`, `ProtectHome=read-only`, `Restart=on-failure`; plutil lint OK locally; `systemd-analyze verify` pinned in CI (release-artifacts job) |
| T-05-04 | Netns mis-scoping: chaos fixtures escape the fixture and touch the host network | test infra → host | mitigated | soak/chaos disruptive legs isolate a real netns+veth pair (host never touched) with the non-ignored guard `soak_chaos_guard_dispatches_loudly` tripping audibly off-platform; the legs are CI-authoritative in the dedicated ubuntu `soak-chaos` job (D-05-13) |
| T-05-05 | Tampering: zig toolchain supply chain | CI runner → artifacts | mitigated | zig 0.17.0 sha256-pinned tarball (`1cbe9df9…e2026`, verified in `ci.yml` before use) + `cargo-zigbuild 0.23.4 --locked`; build output gated by the measured-frozen 1966080 B size check |
| T-05-06 | Tampering: protocol downgrade/rollback (high — D-05-11) | attacker → hello codecs + Noise setup | mitigated | `security_m3#data_hello_version_mismatch_rejected` and `#control_hello_version_mismatch_rejected`: version-0 (downgrade) AND unknown-0x02/0xFF (rollback-to-unknown) hellos → `Ok(None)` on both read sides, parse-before-allocate, no dial; `#session_stream_resets_on_bad_version`: a real session stream RSTs the bad-version flow while the CONTROL session survives (MUX-03 fail-fast proof); Noise XXpsk0/KK locked, `--no-encrypt` loud operator-only opt-out. The same review's secret-leak finding on the local re-pair path (pair-code interpolation logged at src/local.rs:183) was fixed in `df94929` |
| T-05-07 | Information disclosure: secrets in logs or audit records (high — D-05-02/11) | tracing + audit sinks | mitigated | Source-level gate `security_m3#no_secret_material_in_logging_call_sites` (every logging call site in `src/` scanned for the distinctive code/PSK/keyfile marker — zero hits) on top of the runtime scan `#audit_and_logs_leak_no_secrets` (captured tracing + audit lines, positive controls, zero hits) |
| T-05-SC | Tampering: cargo supply chain (high) | dev machine → deps | mitigated | Exact pins committed in `Cargo.toml` — snow `=0.10.0`, argon2 `=0.5.3`, rand `=0.9.5`, serde_json `=1.0.154` — plus a committed `Cargo.lock`; package-legitimacy research carried from the phase-4 RESEARCH audit pattern |

## Evidence map (row → concrete, runnable-or-recorded gate)

| Row | Primary fixture / gate |
|-----|------------------------|
| T-05-01 | `tests/audit_m3.rs` + `tests/security_m3.rs#audit_and_logs_leak_no_secrets` |
| T-05-02 | `tests/audit_m3.rs#unwritable_audit_path_fails_fast` + serde_json pin in `Cargo.toml` |
| T-05-03 | `tests/deploy_templates.rs` contract legs + `deploy/pullpipe-remote@.service` directives + CI `systemd-analyze`/`plutil` lint steps |
| T-05-04 | `tests/soak_chaos.rs` guard + netns/veth isolation; ubuntu `soak-chaos` CI job |
| T-05-05 | `ci.yml` zig sha256 pin + `cargo-zigbuild --locked` + 1966080 B size gate |
| T-05-06 | `tests/security_m3.rs` three version-rejection legs + fix `df94929` (src/local.rs) |
| T-05-07 | `tests/security_m3.rs#no_secret_material_in_logging_call_sites` (source gate) + `#audit_and_logs_leak_no_secrets` (runtime scan) |
| T-05-SC | `Cargo.toml` exact pins + committed `Cargo.lock` |

## Residual risks (non-threat, documented)

- **Musl size deviation (D-05-08):** live measurement 1950704 B against the ~500 KiB
  OPS-03 target; the CI size gate is frozen at 1966080 B on the live measurement and the
  deviation is recorded honestly — OPS-03 criterion-3 is a deviation, never faked green.
- **Soak/chaos disruptive legs:** CI-authoritative per D-05-13 — the dedicated ubuntu
  `soak-chaos` job owns them; local off-platform runs fail loudly by design. Never
  recorded passed without the CI artifact.
- **systemd-analyze / plutil template lints:** CI-only gates in the release-artifacts
  jobs. `plutil -lint` was green locally at 05-02; `systemd-analyze` cannot run on this
  macOS host — the 3-OS CI remains the authority.
- Spawn-heavy assert_cmd suites on this dev host may be SIGKILLed by the host security
  agent — the 3-OS GitHub Actions matrix is the authoritative runner per the standing
  local-red/CI-green contract.
- **CI closure (2026-12-03):** the three CI-authoritative rows above are now closed —
  GitHub Actions run **47149045191** green end to end (see the CI Closure Addendum in
  05-VERIFICATION.md).

## Gate verdict

threats_open: 0 — the security gate passes. All eight register rows are dispositioned
mitigate with concrete machine evidence, and every residual above is a documented
honest deviation rather than an open threat.
