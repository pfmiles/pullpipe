# Phase 5: Polish (M3) - Context

**Gathered:** 2026-12-03
**Status:** Ready for planning

## Decisions

*(Bibliography for the implementing PLANs — a parsable D-05-xx ID registry over the locked implementation decisions below; the full decision text below stays authoritative. Each ID is cited by the implementing PLAN.)*

- **D-05-01 — Audit scope & trigger (SEC-03)** One JSONL record per completed inbound flow on the REMOTE role, appended at flow close in `remote::run_flow` from the `PumpReport`; setup failures (bad hello / dial refused / resolve fail) create no record (no flow existed — no bytes were forwarded).
- **D-05-02 — Audit record schema** `{ts (RFC3339 UTC+ms, hand-rolled), event:"flow", source, target, bytes_up, bytes_down, close_reason, duration_ms}`; `source` = the tunnel peer address seen at accept (direct mode: the local machine's dialed address; relay mode: the relay's address — the data hello carries no client-addr field and the locked wire contract is not opened); structurally incapable of holding code/PSK/key material.
- **D-05-03 — Audit destination & lifecycle** Default-ON, appended to `audit.jsonl` under the XDG state dir (same resolution discipline as `keys::keys_dir` — XDG, home fallback, temp fallback; no new dirs crate); `--audit-file PATH` overrides; `--no-audit` is the explicit, documented opt-out; the file opens at remote startup and an unwritable audit path fails startup fast (the trust record must never silently vanish); every record is append+flush (crash-durability per line).
- **D-05-04 — serde_json dependency** New main dependency `serde_json`, exact-pinned `=x.y.z` at the version cargo resolves into Cargo.lock (D-08 pin convention — zero version churn beyond the lock addition); serde is already exact-pinned and serde_json is the ecosystem-standard serializer — hand-rolled JSON escaping is rejected as attack surface.
- **D-05-05 — Windows always-on story** OUT OF SCOPE for v0.1.0 (lead recommendation adopted): OPS-02's letter covers systemd (relay/Linux) + launchd (daemon/macOS); the home Windows 11 client is an interactive tool and a Windows service surface would expand attack surface and maintenance for no tested use case. Recorded as an explicit v0.1.0 scope decision; a v1.x backlog todo is seeded in `.planning/todos/pending/`.
- **D-05-06 — Service templates (OPS-02)** `deploy/pullpipe-remote@.service` (systemd unit) + `deploy/com.pullpipe.remote.plist` (launchd LaunchAgent, per-user = unprivileged by construction). The systemd unit runs under a dedicated unprivileged system user (`User=pullpipe`, documented), `StateDirectory=pullpipe`, XDG dirs rebound into the state dir so key/statics writes and the audit log work under `ProtectHome=read-only`, with the hardening set (NoNewPrivileges, PrivateTmp, ProtectSystem=strict, RestrictSUIDSGID, LockPersonality, MemoryDenyWriteExecute, SystemCallArchitectures=native, Restart=on-failure, RestartSec, Wants/After network-online). The plist: KeepAlive={SuccessfulExit=false}, RunAtLoad, ThrottleInterval, ProcessType Background, stdout/stderr log paths.
- **D-05-07 — Service verification** A portable contract test asserts both template files exist and carry their required directives; CI: `systemd-analyze verify` on the unit in the ubuntu job, `plutil -lint` on the plist in the macOS job (local macOS can run plutil; systemd-analyze is CI-authoritative — recorded).
- **D-05-08 — Release artifacts (success 3, watch item a)** Per-OS reading is locked: musl-static Linux (relay), native Mach-O macOS, native PE windows (MSVC is NOT zigbuild-able, so the windows artifact builds natively on the MSVC toolchain); `~500 KiB` applies to the musl artifact ONLY. CI `release-artifacts` job: ubuntu = cargo-zigbuild 0.23.4 + zig 0.17.0 (the verified local pair) → `x86_64-unknown-linux-musl`, with `file`-static gate, a musl SIZE gate (measured first locally on the FULL phase-5 codebase; the ~500 KiB target is read as ≤ 512 KiB unless the measurement forces a justified, recorded re-decision — the gate is never silently raised), and a `--help` boot smoke; macOS = native release Mach-O gate + smoke; windows = native release PE32+ gate + smoke. All release-profile (panic=abort/lto/strip locked in Phase 1, never weakened).
- **D-05-09 — Latency regression suite** New `tests/latency_regression.rs`, portable in-process fixture (session pair with injectable configs, the established relay_m2/mux harness style): echo round-trips through direct TCP baseline vs the tunneled path; p50 tunnel ≤ 2.5× baseline; T1/T2/T3/T5 semantics asserted through the same hops. UN-ignored — runs in the 3-OS matrix and locally, must stay green everywhere.
- **D-05-10 — Soak/chaos suite (watch item b)** New `tests/soak_chaos.rs`, pinned to the ubuntu runner: real `tc netem` packet loss inside an in-test network namespace + veth pair (machine-isolated, never applied to `lo`), `kill -9` of a REAL spawned pullpipe process (relay + remote children), NAT-idle leg = zero traffic ≥ 2×HEARTBEAT_INTERVAL then traffic resumes (heartbeat keeps the NAT mapping), T1–T6 asserted after each disruption. Marked `#[ignore = "soak-chaos: linux+root+ip+tc — ubuntu CI"]`; a dedicated ubuntu `soak-chaos` CI job (root) runs `--include-ignored`; a non-ignored guard exits with a loud message off-platform/without root. Local macOS cannot run it — CI-authoritative, recorded honestly (phase-4 CI-closure convention). No test is weakened, renamed, or cfg'd out for the dev-host supervisor.
- **D-05-11 — Security review (success 5)** Phase-5 security audit (05-SECURITY.md) re-verifies on the FULL codebase: (a) downgrade/rollback — hello version ≠ 1 rejected in both directions (control + data) — NEW machine-proof legs (version-0 downgrade + unknown-version) so the rejection is fixture-proven, plus locked Noise patterns XXpsk0/KK only with `--no-encrypt` a loud operator opt-out; (b) keyless relay — the CI grep gate + in-test RELY-01 self-scan re-run; (c) pairing brute-force throttling — existing relay_m2 anti-abuse legs re-run + one NEW effectiveness leg (rapid bad-code attempts from one peer all get byte-identical constant-time rejections, the 10/min cap bites); (d) no secrets — NEW scan leg: a distinctive code/PSK run whose captured tracing + audit lines must not contain the code, PSK, or key material; plus a review-grep of every logging/audit call site.
- **D-05-12 — CLI surface for the audit** `--audit-file <PATH>` and `--no-audit` on RemoteArgs only; new locked example/help lines; cli_surface legs: defaults, override, validation; the audit file opens at startup and fails fast when unwritable.
- **D-05-13 — Verification split & CI authority** soak/chaos = CI-authoritative (Linux idioms); every other Phase-5 suite must be locally green on this macOS host; the locked local-red/CI-green contract stays verbatim; the 3-OS matrix remains authoritative for windows-sensitive code; windows CI quirks stay respected (bash for POSIX steps, /STACK 8 MiB keep, no tail-`return` in `#[cfg(windows)]` blocks per the knowledge base).

## Phase Boundary

Phase 5 delivers M3 — the trust record and deployment story that make pullpipe safe to expose at home: remote-side JSONL audit log per flow (SEC-03), systemd/launchd templates for unprivileged running (OPS-02), the final ~500 KiB static musl release artifacts per-OS (OPS-03 watch), and the defensible evidence net (latency regression + soak/chaos + security review) proving the T1–T6 contract holds under failure and attack. The M0/M1/M2 machinery stays byte-for-byte: the pump, session layer, crypto envelope, relay, pairing and reconnect all ship unchanged except the single audit hook in `remote::run_flow` and its flag plumbing. Deployment artifacts and CI/verification suites are additive.

Out of scope (locked here): Windows client service/Task Scheduler template (D-05-05 — v1.x), GitHub Release publishing automation (the operator publishes), QR codes (OPS-11), multi-mapping (OPS-12), extending the soak/chaos suite across the 3-OS matrix (watch item b).

## Implementation Decisions

### Audit log (SEC-03)

- One JSONL record per completed inbound flow on the remote role; the record is written from the `PumpReport` at flow close (`remote::run_flow`); setup failures create no record (no flow, no bytes). — **Reversibility:** costly — the trust record's shape (SEC-03's letter: source, target, bytes, close reason) is the deliverable contract for the home-machine owner.
- Schema: `ts` RFC3339 UTC with milliseconds (hand-rolled formatter, no chrono dep), `event:"flow"`, `source` (tunnel peer address at accept — direct: the local machine's dialed address, relay: the relay's address), `target` (target string verbatim), `bytes_up`/`bytes_down`, `close_reason` (`Graceful` | `ResetByPeer` | `Io` with the io::ErrorKind name), `duration_ms`. No code/PSK/key material is ever representable in the struct.
- Default-ON to `audit.jsonl` under the XDG state dir (XDG_STATE_HOME → ~/.local/state → temp fallback, same discipline as `keys::keys_dir`); `--audit-file PATH` overrides; `--no-audit` opts out explicitly; unwritable audit path fails remote startup fast with a clear error.
- Serialization via `serde_json` (new main dep, exact-pinned per convention); one `AuditWriter` shared across flow tasks with append+flush per record.

### Deployment templates (OPS-02)

- `deploy/pullpipe-remote@.service` runs the remote as an unprivileged system user with the hardening set and `Restart=on-failure` (restart hardening); XDG dirs rebound into the systemd state dir so keys/statics/audit writes work under `ProtectHome=read-only`. — **Reversibility:** costly — a shipped deployment contract (unit directives) that operators build on.
- `deploy/com.pullpipe.remote.plist` is a LaunchAgent (per-user → unprivileged by construction) with `KeepAlive` restart-on-failure, RunAtLoad, throttling, Background process type, and stdout/stderr log paths.
- Verification: portable contract test (files exist + required directives present) + `plutil -lint` on macOS (local + CI) + `systemd-analyze verify` on ubuntu CI.

### Release artifacts (OPS-03 watch item a)

- Per-OS artifact reading: musl-static Linux relay (the only ~500 KiB target), native Mach-O macOS, native PE windows (MSVC — not zigbuild-able). CI `release-artifacts` matrix verifies all three per-OS builds on every push with the release profile locked in Phase 1.
- The musl build switches from `rustup` cross + musl-tools to cargo-zigbuild 0.23.4 + zig 0.17.0 (the locally verified pair) with a SIZE gate: baseline measured on the full phase-5 codebase before the gate value freezes; ~500 KiB read as ≤ 512 KiB unless measurement forces a justified, recorded re-decision.

### Regression & chaos net (success 4)

- `tests/latency_regression.rs`: portable, deterministic, in-process; RTT ratio bound (p50 tunnel ≤ 2.5× direct baseline) + T1/T2/T3/T5 legs; runs everywhere including the 3-OS matrix.
- `tests/soak_chaos.rs`: ubuntu-pinned; tc netem in an in-test netns+veth (isolated from the machine), real-process `kill -9` legs, NAT-idle silence ≥ 2×HEARTBEAT_INTERVAL (15 s locked) then resumption, T1–T6 after each disruption; runs in the dedicated ubuntu `soak-chaos` CI job via `--include-ignored` and skips loudly off-platform (never silently).

### Security review (success 5)

- Downgrade/rollback: hello version ≠ 1 rejection already structural on both read sides (control + data) — Phase 5 adds machine-proof legs (downgrade v0 / unknown v2) so the rejection is fixture-proven, and re-attests the locked Noise pattern pair with `--no-encrypt` as a loud operator-only opt-out.
- Keyless-relay: CI grep gate + in-test RELY-01 self-scan re-run on the full codebase.
- Brute-force throttling: relay_m2 anti-abuse legs re-run + new effectiveness leg (rapid bad codes → byte-identical constant-time rejection, 10/min cap).
- No secrets: scan leg over captured tracing + audit lines (code/PSK/keys must never appear) + review-grep of logging/audit call sites.

### Windows always-on story (watch item c)

- Out of scope for v0.1.0 — recorded as D-05-05 scope decision with a v1.x backlog todo. The v0.1.0 deployment story = systemd (relay, Linux) + launchd (daemon, macOS); the Windows client stays an interactive home tool.

## Existing Code Insights

### Reusable Assets

- `src/remote.rs` `run_flow` — the per-flow pump completion point (`PumpReport`: `client_to_target`, `target_to_client`, `reason`) is the exact, single audit hook; `establish_and_serve` already captures `peer` (tunnel peer addr) pre-wrap.
- `src/keys.rs` `keys_dir()` — the XDG→home→temp dir-resolution discipline the audit state-dir resolution mirrors (with `#[cfg(windows)]` tail-return lesson from the knowledge base).
- `src/pump.rs` — `CloseReason` (Graceful/ResetByPeer/Io) stringifies into `close_reason`; pump byte counts feed `bytes_up`/`bytes_down`; pump itself untouched.
- `src/hello.rs` + `src/pump.rs` read sides — version ≠ 1 already rejected with `Ok(None)` before allocation (control + data) — the downgrade/rollback rejection exists; Phase 5 adds the machine-proof legs.
- Session fixture harness patterns from `tests/mux_m1.rs` / `tests/relay_m2.rs` / `tests/noise_m2.rs` — in-process production-internals fixtures, corpse injector, reconnect/KK fixtures — the latency + soak suites reuse these shapes.
- CI gate patterns — RELY-01 grep gate (`shell: bash` on windows), musl `file` gate + `--help` boot smoke, pinned action SHAs, the /STACK 8 MiB MSVC config.

### Established Patterns

- Exact-pinned deps (`=x.y.z`), dev→main promotion only at identical pins, zero version churn (serde_json follows this).
- Machine-checked invariant gates (grep/CI/file) over doc-claims alone; contract tests that read template files are a new instance of the same pattern.
- Injectable timing membranes (SessionConfig/READY_WAIT/REDIAL_INTERVAL) for millisecond-scale fixtures; locked rhythm constants untouched.
- Honest CI-authoritative recording for suites the dev host cannot run (phase-4 CI Closure Addendum convention).

### Integration Points

- Remote CLI: `src/cli.rs` `RemoteArgs` — `--audit-file` / `--no-audit` additive; help examples locked by cli_surface.
- `src/remote.rs::run` — open the `AuditWriter` at startup (fail fast), pass it through `redial_loop`/`relay_redial_loop` → `serve_session` → `run_flow`; fixtures supply temp-file audit paths or `--no-audit`.
- `.github/workflows/ci.yml` — `musl-static` job rework into the `release-artifacts` matrix + new `soak-chaos` ubuntu job + plutil/systemd-analyze template steps; every new `run:` line swept against the pwsh lesson (POSIX constructs → `shell: bash`).
- New files: `src/audit.rs`, `tests/audit_m3.rs`, `tests/latency_regression.rs`, `tests/soak_chaos.rs`, `deploy/pullpipe-remote@.service`, `deploy/com.pullpipe.remote.plist`.

## Specific Ideas

No operator-specific requirements beyond the roadmap letters — anchored by industry references already in PROJECT.md (rathole's static musl discipline, Tailscale's dumb-relay evidence, magic-wormhole's constant-time feedback). Locked constants re-carried into this phase verbatim (never re-decided): HEARTBEAT_INTERVAL 15 s, HEARTBEAT_MISSES 3, SESSION_DEAD_AFTER 45 s, READY_WAIT 1000 ms, REDIAL_INTERVAL 2000 ms, Noise `XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact) + `KK_25519_ChaChaPoly_BLAKE2s` (reconnect), u16-BE frame length cap 65535 (MAXMSGLEN), deps snow `=0.10.0`, argon2 `=0.5.3`, rand `=0.9.5`, relay match key `blake2b-256(relay‖statics)[..16]`.

## Deferred Ideas

- Windows client service / Task Scheduler always-on template — seeded as a v1.x backlog todo (D-05-05, out of scope for v0.1.0).
- GitHub Release publishing / tag automation — operator-published; not this phase.

### Decided autonomously

- [Audit log] Q: "Where does the audit record go and is it on by default?" → Selected: "default-ON JSONL at XDG state dir, `--audit-file` override, `--no-audit` explicit opt-out, unwritable path fails startup" — flag-driven file paths are page-1 changes; the SEC-03 letter (family-safe trust record) reads default-on.
- [Audit log] Q: "Which timestamp/JSON machinery?" → Selected: "serde_json exact-pinned + hand-rolled RFC3339-ms formatter (no chrono)" — one new dep at the project pin convention; the formatter is a 30-line pure function.
- [Audit log] Q: "What is the per-flow 'source'?" → Selected: "tunnel peer address seen at accept (direct: local machine's addr, relay: relay's addr)" — the data hello carries no client-addr field and changing the locked wire contract is out of scope for a polish phase.
- [Deployment templates] Q: "How are the templates hardened and where do they live?" → Selected: "deploy/ dir, systemd unit with the hardening set + StateDirectory/XDG rebinding, LaunchAgent plist" — template text is freely replaceable packaging, no machine contract.
- [Release artifacts] Q: "Which targets does cargo-zigbuild cover and where does the size gate run?" → Selected: "zigbuild for musl only (native MSVC PE + native Mach-O for the other two per-OS artifacts — zigbuild cannot produce MSVC); size gate in the ubuntu CI job" — the watch item (a) re-reading makes per-OS natives the letter.
- [Release artifacts] Q: "What is the ~500 KiB gate value?" → Selected: "baseline-measured first on the full phase-5 tree locally, then ≤ 512 KiB unless the measurement forces a justified recorded re-decision" — the gate freezes on evidence, never on a guess.
- [Regression & chaos net] Q: "How is packet loss injected without poisoning the CI machine?" → Selected: "tc netem inside an in-test network namespace + veth pair" — machine-isolated; lo is never touched.
- [Regression & chaos net] Q: "How is the suite pinned to ubuntu without weakening local runs?" → Selected: "#[ignore]-marked suite + dedicated ubuntu job --include-ignored + loud off-platform guard" — the roadmap watch item (b) pin, not a test weakening; CI is authoritative.
- [Security review] Q: "How is downgrade/rollback proven rather than asserted?" → Selected: "new version-0/unknown-version fixture legs over the existing read-side rejection" — the rejection exists; machine proof replaces code-reading.
- [Security review] Q: "How is 'no secrets in logs/audit' proven?" → Selected: "scan leg over captured tracing + audit lines with a distinctive code/PSK + review-grep of call sites" — cheapest complete net over the two sinks.

### Claude's Discretion

The operator pre-authorized this phase to run fully autonomously (2026-12-03): every hard-to-reverse question above would normally have been asked with a recommendation — under this delegation the recommendations are adopted as recorded, and all remaining product/UX-adjacent shapes (flag names, help wording, unit/plist comment prose, gate message copy) are planner/executor discretion. Exact constant values and message wording are planner-tunable unless a bullet above locks them.

## Decisions

- **D-05-EXEC-NOTE — checkpoint:decision registry (placeholder, may be replaced at plan/execute)** Recorded at discuss: all costly decisions for Phase 5 were settled by the operator's autonomous mandate and logged as D-05-01..D-05-13 above; PLANs cite these IDs and add no new costly checkpoints. This note is superseded by the plan-phase registry refresh if any plan adds one.
