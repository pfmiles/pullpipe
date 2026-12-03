# Phase 5: Polish (M3) - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-03
**Phase:** 5-polish-m3
**Areas discussed:** Audit log (SEC-03), Deployment templates (OPS-02), Release artifacts (OPS-03 watch), Regression & chaos net, Security review, Windows always-on story

---

## Audit log (SEC-03)

| Option | Description | Selected |
|--------|-------------|----------|
| Default-ON JSONL file at XDG state dir with `--audit-file` override and `--no-audit` opt-out; unwritable path fails startup | Trust record always exists; family-safe by letter; explicit escape hatch | ✓ |
| Opt-in via `--audit-file` only (default off) | Silent by default; the requirement's "安心来源" trust record must be actively enabled to exist | |
| JSONL lines to stderr mixed with human logs | No durable record; conflates operational and audit streams | |

**Operator's choice:** Decided autonomously (2026-12-03 mandate) — default-ON, override, opt-out, fail-fast. → D-05-01/D-05-03.

**Notes:** Record written at flow close from the existing `PumpReport` in `remote::run_flow`; schema `{ts, event, source, target, bytes_up, bytes_down, close_reason, duration_ms}` (D-05-02); serializer serde_json exact-pinned (D-05-04); hand-rolled RFC3339-ms (no chrono).

---

## Deployment templates (OPS-02)

| Option | Description | Selected |
|--------|-------------|----------|
| `deploy/pullpipe-remote@.service` + `deploy/com.pullpipe.remote.plist`, unprivileged user + hardening set | systemd unit with restart hardening + full hardening directives; per-user LaunchAgent plist with KeepAlive | ✓ |
| systemd unit only, launchd documented in README | OPS-02 letter names both; macOS daemon is a named deployment target | |
| Packaged installers (deb/pkg) with units embedded | Landlarger surface (repos, signing) than a polish phase warrants | |

**Operator's choice:** Decided autonomously — both templates in `deploy/` (D-05-06); verification = portable contract test + plutil-lint (macOS) + systemd-analyze verify (ubuntu CI) (D-05-07).

**Notes:** systemd uses `User=pullpipe` (documented), `StateDirectory=pullpipe`, XDG rebound into the state dir so key/statics/audit writes work under `ProtectHome=read-only`.

---

## Release artifacts (OPS-03 watch item a)

| Option | Description | Selected |
|--------|-------------|----------|
| Per-OS artifacts: zigbuild musl (Linux relay), native Mach-O (macOS), native MSVC PE (windows); ~500 KiB applies to musl only | The watch item re-reading verbatim; MSVC is not zigbuild-able | ✓ |
| zigbuild musl for all Linux arches + drop native per-OS verification | Over-extension; watch item names per-OS artifacts, not per-arch more | |
| musl-only gate (keep phase-1 job intact) | Fails success criterion 3's per-OS verification on the full codebase | |

**Operator's choice:** Decided autonomously — per-OS matrix job `release-artifacts`; zigbuild 0.23.4 + zig 0.17.0 (verified local pair); SIZE gate baseline-measured first, ~500 KiB read as ≤ 512 KiB unless measurement forces a justified recorded re-decision (D-05-08).

---

## Regression & chaos net (success 4, watch item b)

| Option | Description | Selected |
|--------|-------------|----------|
| latency_regression portable in-process (matrix + local) + soak_chaos pinned to ubuntu with tc netem in an in-test netns+veth, real kill -9, NAT-idle ≥ 2×HEARTBEAT_INTERVAL | Deterministic regression everywhere; real fault injection isolated on the named runner | ✓ |
| extend soak/chaos across the 3-OS matrix | Watch item (b) explicitly says pin, not extend | |
| process-level fault injection only (no tc) | Weaker evidence — not REAL packet loss on real sockets | |

**Operator's choice:** Decided autonomously — netns+veth netem; `#[ignore]`-marked suite + dedicated ubuntu `soak-chaos` CI job (`--include-ignored`) + loud off-platform guard; local macOS records it CI-deferred honestly (D-05-09/D-05-10/D-05-13).

---

## Security review (success 5)

| Option | Description | Selected |
|--------|-------------|----------|
| Machine-proof legs for downgrade (v0) + unknown-version rejection, RELY-01 gates re-run, new brute-force effectiveness leg, no-secrets scan leg over tracing+audit | Fixture-proven, not code-read; every success-5 row gets artifact-backed evidence | ✓ |
| Static security review document only (read the code, write claims) | No new machine evidence; weaker than the phase standard set by 04-SECURITY.md | |

**Operator's choice:** Decided autonomously (D-05-11) — all four success-5 rows get re-run/新增 machine proof on the full codebase.

---

## Windows always-on story (watch item c — open question at discuss)

| Option | Description | Selected |
|--------|-------------|----------|
| OUT OF SCOPE for v0.1.0; seed v1.x backlog todo | Lead recommendation; OPS-02 letter = systemd+launchd; Windows client is an interactive home tool; a service surface adds attack surface + maintenance | ✓ |
| Ship a Task Scheduler / service template in v0.1.0 | Un-tested always-on surface; expands v0.1.0 beyond the requirement letters | |
| Ship a documentation-only recipe (no template) | Half-measure; still implies a supported always-on story that v0.1.0 does not promise | |

**Operator's choice:** Decided autonomously (D-05-05) — out of scope, recorded as an explicit v0.1.0 scope decision; backlog todo seeded to `.planning/todos/pending/` for v1.x.

---

## Decided autonomously

[auto] [Audit log] — Q: "Where does the audit record go and is it on by default?" → Selected: "default-ON JSONL at XDG state dir, --audit-file override, --no-audit explicit opt-out, unwritable path fails startup" (reversible technical — flag-driven file paths are page-1 changes; the SEC-03 letter reads default-on)
[auto] [Audit log] — Q: "Which timestamp/JSON machinery?" → Selected: "serde_json exact-pinned + hand-rolled RFC3339-ms formatter (no chrono)" (reversible technical — one new dep at the project pin convention; the formatter is a 30-line pure function)
[auto] [Audit log] — Q: "What is the per-flow 'source'?" → Selected: "tunnel peer address seen at accept (direct: local machine's addr, relay: relay's addr)" (reversible technical — the data hello carries no client-addr field and the locked wire contract stays closed)
[auto] [Deployment templates] — Q: "How are the templates hardened and where do they live?" → Selected: "deploy/ dir, systemd unit with hardening set + StateDirectory/XDG rebinding, LaunchAgent plist" (reversible technical — template text is freely replaceable packaging, no machine contract)
[auto] [Release artifacts] — Q: "Which targets does cargo-zigbuild cover and where does the size gate run?" → Selected: "zigbuild for musl only (native MSVC PE + native Mach-O for the other two); size gate in the ubuntu CI job" (reversible technical — the watch item (a) re-reading makes per-OS natives the letter)
[auto] [Release artifacts] — Q: "What is the ~500 KiB gate value?" → Selected: "baseline-measured first on the full phase-5 tree locally, then ≤ 512 KiB unless the measurement forces a justified recorded re-decision" (reversible technical — the gate freezes on evidence, never on a guess)
[auto] [Regression & chaos net] — Q: "How is packet loss injected without poisoning the CI machine?" → Selected: "tc netem inside an in-test network namespace + veth pair" (reversible technical — machine-isolated; lo is never touched)
[auto] [Regression & chaos net] — Q: "How is the suite pinned to ubuntu without weakening local runs?" → Selected: "#[ignore]-marked suite + dedicated ubuntu job --include-ignored + loud off-platform guard" (reversible technical — the roadmap watch item (b) pin, not a test weakening; CI is authoritative)
[auto] [Security review] — Q: "How is downgrade/rollback proven rather than asserted?" → Selected: "new version-0/unknown-version fixture legs over the existing read-side rejection" (reversible technical — the rejection exists; machine proof replaces code-reading)
[auto] [Security review] — Q: "How is 'no secrets in logs/audit' proven?" → Selected: "scan leg over captured tracing + audit lines with a distinctive code/PSK + review-grep of call sites" (reversible technical — cheapest complete net over the two sinks)

## Claude's Discretion

All areas: the operator pre-authorized full autonomy (2026-12-03); every recommendation above is adopted as recorded; flag names, help wording, template comment prose, gate message copy, and un-locked constants are planner/executor discretion.

## Deferred Ideas

- Windows client service / Task Scheduler always-on template (v1.x) — seeded as backlog todo, out of scope for v0.1.0.
- GitHub Release publishing / tag automation — operator-published, not this phase.
