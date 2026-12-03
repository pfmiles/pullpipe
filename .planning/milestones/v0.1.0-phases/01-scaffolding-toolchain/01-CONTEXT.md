# Phase 1: Scaffolding & Toolchain - Context

**Gathered:** 2026-10-21
**Status:** Ready for planning

## Phase Boundary

A compilable Rust project that already behaves like the shipping tool at the CLI and security-baseline level — one binary dispatching all three roles (`local` / `remote` / `relay`), loopback-default binding with explicit warning on non-loopback, fail-fast privileged-port rejection, rathole-style release profile — plus a decision-producing yamux/snow spike that pins D4 and the Noise pattern constants before M1/M2 commit to them. Also in scope this phase: the three-target release matrix (three OSes, three machines), the 3-OS CI baseline, and an N-capable mapping model (single-mapping execution).

Out of scope (in later phases): actual byte forwarding (Phase 2), mux streams/flow control (Phase 3), relay+pairing+crypto+reconnect (Phase 4), audit log / service units / regression net (Phase 5), QR codes and multi-mapping execution (OPS-11/OPS-12, v1.x).

## Implementation Decisions

### 映射与配置形态 (Mapping & Config Surface)
- **D-01:** Mapping may be expressed both as CLI flags and as a TOML config file; flags take priority and support the full capability set. TOML serves persisted multi-mapping (systemd // zero-arg restarts). — **Reversibility:** one-way — the v0.1.0 CLI contract users' scripts and systemd units will depend on; removing either surface later breaks published usage.
- **D-02:** A single mapping is written `--listen <ADDR> + --target <ADDR>`; repeating the flag pair expresses multiple mappings. Terminology matches the blueprint's listener/dial wording. — **Reversibility:** one-way — published CLI contract in v0.1.0; renaming later breaks user scripts and docs.
- **D-03:** N-capable from the start: in-memory structures, CLI parsing, and TOML parsing all model and validate N mappings; execution runs only the first single mapping. This pays off OPS-12's "design N-capable from Phase 1, ship single-mapping" with zero restructuring risk.
- **D-04:** TOML config defaults to `~/.config/pullpipe/config.toml` (XDG), overridable via the `PULLPIPE_CONFIG` environment variable. — **Reversibility:** costly — the config path convention outlives the first release; moving it later means migrating user configs and docs.

### 发布目标架构 (Release Targets & Topology)
- **D-05:** Deployment topology is three machines, three OSes: **relay** on a cloud Linux x86_64 VPS; **daemon (remote agent)** on the corporate Mac (Apple Silicon); **client (local)** on a home Windows 11 x86_64 machine. The serial build matrix for Phase 1 is therefore `x86_64-unknown-linux-musl` (relay) + `aarch64-apple-darwin` (daemon, native Mach-O — musl is Linux-only) + `x86_64-pc-windows-msvc` (client, via GitHub Actions windows runner). musl-static applies to the Linux side only.
- **D-06:** Phase 1 lands the GitHub Actions 3-OS CI baseline (fmt + clippy + test on every commit on linux/macos/windows). Windows builds — and eventually release binaries — depend on CI windows runners since the dev machine is macOS.

### yamux/snow Spike (D4 + Noise Constants)
- **D-07:** The decision-producing spike is a rerunnable example/spike crate committed to the repo, plus a standalone spike report document; PROJECT.md Key Decisions records only the final locked sentences (D4 pinned, Noise pattern constants fixed).
- **D-08:** `yamux`/`snow` dependencies live only in the spike example crate. The main binary stays dependency-minimal this phase; Phase 3/4 introduce the validated versions when they actually use them.

### CLI 文案与日志 (CLI Language & Logging)
- **D-09:** All CLI copy — `--help`, error messages, SEC-01 warnings — is English (open-source convention, clap's generated help is already English). — **Reversibility:** costly — undo means rewriting every user-facing string in the codebase and likely losing contributors who read English help.
- **D-10:** Runtime logging (tracing) is human-readable text: timestamps, color on TTY, plain when redirected. SEC-03's JSONL audit log (Phase 5) is a separate data channel and unaffected.
- **D-11:** `--help` ships with end-to-end usage examples per role (e.g. `pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432`) plus explicit statements of the SEC-01/SEC-02 default behaviors.

### Claude's Discretion
User deferred no decisions; all above were explicit choices. Left to planner/executor discretion (covered by research): workspace layout (single crate vs lib+bin), rust-toolchain pinning (1.85+), exact release-profile flags (`panic=abort`, `lto=true`, `codegen-units=1`, `strip=true` per research STACK.md), zig toolchain version, and the spike's verification detail (yamux half-close→FIN / reset→RST mapping under tokio with explicit `Configuration`; snow accepting `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` first-contact and `KK` reconnect).

## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Blueprint & project decisions
- `../port-forwarder-design.md` — the design blueprint (OUTSIDE the repo — internal doc, do NOT copy into the repo; read it directly). §4 T1–T6 transparency checklist, §5 security baseline, D1–D4. Phase-1 relevant: §5.1 loopback default, §5.4 privileged-port UX, D4 mux decision.
- `.planning/PROJECT.md` — distilled key decisions (language, D1–D4, phase split, blueprint stays out of repo); "Key Decisions" table is where the spike results land.
- `.planning/REQUIREMENTS.md` — SEC-01, SEC-02, OPS-01, OPS-03 are this phase's four requirements; also OPS-11/OPS-12 context for the N-capable decision.

### Research (stack pins — do not re-derive versions)
- `.planning/research/STACK.md` — pinned versions (tokio 1.54, yamux 0.14.1, snow 0.10.0, clap 4.6.7, tracing, thiserror+anyhow, cargo-zigbuild 0.23.4) and the release-profile recipe.
- `.planning/research/ARCHITECTURE.md` — transport layering that Phase 1's skeleton must not foreclose.

### Phase authority
- `.planning/ROADMAP.md` — Phase 1 goal + the 5 success criteria this phase must make TRUE.

## Existing Code Insights

### Reusable Assets
- None — the repo contains only `LICENSE` (Apache-2.0), `.claude/`, and `.planning/`. No source, no `.gitignore`, no `README` yet.
- `.planning/research/` (STACK/FEATURES/ARCHITECTURE/PITFALLS/SUMMARY) — funded research from initialization; planner should cite it rather than re-research.

### Established Patterns
- GSD phase artifacts live under `.planning/phases/{NN}-{slug}/`; plan files must follow `{padded_phase}-{NN}-PLAN.md`. Commits are atomic and scoped (`docs(...)` convention used so far).

### Integration Points
- Apache-2.0 `LICENSE` already in root — new files go under it; scene is set for open-source release.
- The spike's results must appear in PROJECT.md Key Decisions (criterion 5); CONTEXT/decisions feed `gsd-planner` next.

## Specific Ideas

- Deployment reality check from the user: relay on cloud Linux (x86_64), daemon on a corporate Mac (Apple Silicon — corporate network constraints may matter at Phase 4 pairing), client on home Windows 11 (x86_64). Windows is the user's primary client scenario, so keep the Windows build/CI story first-class rather than an afterthought.
- rathole is the feel-reference for CLI ergonomics (server/client asymmetric flags, musl-static ~500 KiB binary).

## Deferred Ideas

None — discussion stayed within phase scope.

---

*Phase: 1-Scaffolding & Toolchain*
*Context gathered: 2026-10-21*