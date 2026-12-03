---
phase: 01-scaffolding-toolchain
plan: 01
subsystem: cli
tags: [rust, clap, tokio, tracing, toml, skeleton, security-defaults]

# Dependency graph
requires: []
provides:
  - Pinned crate manifest (edition 2024, rust-version 1.85, tokio io-util on) with a rathole-style release profile and spike-only crates as dev-deps (D-08)
  - One binary dispatching local/remote/relay with repeatable --listen/--target pairs, TargetAddr string-host parser, D-11 examples + SECURITY DEFAULTS help
  - N-capable Mapping/MappingSet/Config model with locked D-01 flags-replace-TOML precedence and D-04 PULLPIPE_CONFIG/XDG/APPDATA resolution
  - Pure pre-bind Config::validate() (flag and TOML paths) with the locked SEC-01/SEC-02 copy; tracing to stderr with TTY-only ANSI (D-10)
  - Role skeletons (local/relay bind mapping #0, remote holds on --connect) that exit 0 on SIGINT with the shutdown line
affects: [01-02-behavioral-validation, 01-03-release-build, 01-04-spike, 02-direct-mode]

# Actuals (#2632) — chars/4 over the realized diff (base..HEAD)
actuals:
  tokens: 17181
  tasks: 4
  commits: 4

plan_head_before: 5b507a3a09ea9cffa76c4ca59c2be03dae69abf8
plan_head_after: cb71dd6bb658cb3bb9f9aafde8b1255c07e9cdbf

# Tech tracking
tech-stack:
  added: [clap 4.6.7, tokio 1.54.0, tracing 0.1.44, tracing-subscriber 0.3.23, serde 1.0.229, toml 1.1.8, thiserror 2.0.21, anyhow 1.0.104, "yamux 0.14.1 (dev)", "snow 0.10.0 (dev)", "tokio-util 0.7.20 (dev)", "futures 0.3.34 (dev)", "assert_cmd 2.2.2 (dev)", "predicates 3.1.4 (dev)"]
  patterns:
    - Usage errors exit 2 via thiserror ConfigError::Usage, runtime errors exit 1; is_usage() check in main
    - One pure pre-bind validate() shared by the CLI flag and TOML surfaces; no policy checks near socket code
    - Role modules are peers that never import each other; relay shares no crypto path by construction
    - tracing → stderr only, ANSI per-TTY, timestamps on; stdout reserved for future pairing output
    - release-profile flags are release-only (panic=abort/lto/codegen-units=1/strip); never dev/test

key-files:
  created: [Cargo.toml, Cargo.lock, rust-toolchain.toml, .gitignore, src/lib.rs, src/main.rs, src/cli.rs, src/config.rs, src/policy.rs, src/logging.rs, src/local.rs, src/remote.rs, src/relay.rs]
  modified: []

key-decisions:
  - "Task 1 contract-as-locked: the v0.1.0 CLI+config contract is implemented byte-for-byte from 01-CONTEXT.md (D-01 dual flag/TOML surface, D-02 repeatable --listen/--target pairs, D-04 PULLPIPE_CONFIG + XDG/APPDATA default, D-09 English-only copy)"
  - "Relay validates its --listen vector through the same policy checks as local (uniform SEC-01/SEC-02, no role carve-outs); relay/remote take CLI args only this phase"
  - "rustup auto-installed toolchain 1.85.1 when rust-toolchain.toml landed; every later build in this phase compiles under the pinned MSRV"
  - "Structural policy-purity guard lives in policy::validate_is_io_free with concatenated needles so the guard cannot smuggle its own tokens into the file it scans"

requirements-completed: [OPS-01, SEC-01, SEC-02]

# Coverage metadata (#1602) — one entry per shipped deliverable
coverage:
  - id: D1
    description: "One binary dispatches local/remote/relay with working --help and argument validation"
    requirement: "OPS-01"
    verification:
      - kind: other
        ref: "e2e relay/remote spawn+banner+SIGINT (ROLES-OK), pullpipe --help lists all three roles with EXAMPLES/SECURITY DEFAULTS"
        status: pass
      - kind: unit
        ref: "config::precedence_flags_replace_toml (dangling flag names both --listen/--target)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Loopback-default binding refuses non-loopback without --allow-non-loopback and rejects privileged ports below 1024 before any socket exists (locked copy, byte-for-byte)"
    requirement: "SEC-01"
    verification:
      - kind: unit
        ref: "policy::loopback_range_ok, policy::port_zero_rejected, policy::validate_is_io_free"
        status: pass
      - kind: e2e
        ref: "pullpipe local --listen 0.0.0.0:54321/127.0.0.1:80 exit 2 with locked substrings (REFUSE-OK)"
        status: pass
    human_judgment: false
  - id: D3
    description: "N-capable mapping model resolves from repeatable flags or strict TOML with D-01 flags-replace-TOML precedence and D-04 path order; mapping #0 executes (D-03)"
    requirement: "OPS-01"
    verification:
      - kind: unit
        ref: "config::n_mappings_flag_and_toml, config::strict_toml_rejects_unknown_field, config::precedence_flags_replace_toml"
        status: pass
    human_judgment: false
  - id: D4
    description: "Pinned manifest builds green under toolchain 1.85; dev-only spike crates never enter the normal dependency graph (D-08)"
    requirement: "OPS-01"
    verification:
      - kind: other
        ref: "cargo tree -e normal free of yamux/snow/tokio-util/futures (DEV-ONLY-OK); rustc --version 1.85.x (PIN-OK)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Roles log to stderr (timestamps, TTY ANSI), hold on Ctrl-C, and exit 0 with the shutdown line; stdout stays empty (D-10)"
    requirement: "OPS-01"
    verification:
      - kind: e2e
        ref: "e2e-local/e2e-relay/e2e-remote log files captured via 2> contain banner + 'received signal, shutting down' with rc=0 (LOCAL-OK, ROLES-OK)"
        status: pass
    human_judgment: false

# Metrics
duration: 20 min
completed: 2026-10-21
status: complete
---

# Phase 1 Plan 1: Walking Skeleton Summary

**A single `pullpipe` binary speaking the locked v0.1.0 security-default CLI contract — repeatable `--listen`/`--target` pairs across three roles, strict TOML config with flags-replace-TOML precedence, pure pre-bind SEC-01/SEC-02 validation with the byte-for-byte locked copy, stderr-only tracing, and clean SIGINT shutdown — built on a pinned 1.85 toolchain from a manifest whose spike-only crates never reach the release binary.**

## Performance

- **Duration:** 20 min
- **Started:** 2026-10-21T09:45Z
- **Completed:** 2026-10-21T10:05Z
- **Tasks:** 4 (1 decision checkpoint resolved by the user as `contract-as-locked`, 3 implementation tasks)
- **Files created:** 13
- **Commits:** 4 (base `5b507a3` → head `cb71dd6`)

## Accomplishments

- Walking-skeleton tracer proves the whole pipeline end-to-end: parse → resolve → validate → bind → log → clean SIGINT shutdown, all three verifies green and re-run green at the tracer gate (REFUSE-OK / LOCAL-OK / DEV-ONLY-OK)
- SEC-01/SEC-02 locked copy reproduced byte-for-byte (em-dash, `(<1024)`, `— SEC-01` suffix), enforced identically on CLI and TOML paths before any socket exists
- The pinned manifest builds and tests clean under toolchain 1.85.1 (rustup auto-installed), with `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all -- --check` green
- 6 in-module unit tests prove the D-03 config model, D-01 precedence, strict TOML schema, loopback-range semantics, and validate() purity (structural no-socket guard included)

## Task Commits

1. **Task 2 (tracer): end-to-end local path** - `749cbc4` (feat) — Cargo.toml/Cargo.lock, src/{lib,main,cli,config,policy,logging,local}.rs
2. **Task 3 (expansion): toolchain statics + relay/remote** - `d2f21dc` (feat) — rust-toolchain.toml, .gitignore, src/{remote,relay}.rs, src/{main,lib}.rs
3. **Task 4 (unit tests): config + policy contracts** - `788dbbd` (test) — src/{config,policy,local,relay,remote}.rs
4. **fmt normalization from task 4's cargo fmt** - `cb71dd6` (chore) — src/{cli,lib,logging,main}.rs

## Files Created/Modified

- `Cargo.toml` / `Cargo.lock` — pinned manifest (D-08), rathole-style release profile; lockfile committed for the binary crate
- `rust-toolchain.toml` — `channel = "1.85"` + rustfmt/clippy components (OQ-3)
- `.gitignore` — `/target` + `.planning/milestone.lock` (orchestrator-declared addition)
- `src/cli.rs` — Cli/Role/LocalArgs/RemoteArgs/RelayArgs + TargetAddr (string host, T5)
- `src/config.rs` — Mapping/MappingSet/Config, D-01/D-04 resolution, strict TOML schema, ConfigError Usage/Runtime split
- `src/policy.rs` — pure pre-bind Config::validate + RelayArgs::validate with locked SEC-01/SEC-02 copy
- `src/logging.rs` — tracing → stderr, RUST_LOG EnvFilter, TTY-only ANSI
- `src/local.rs` / `src/remote.rs` / `src/relay.rs` — role skeletons: validate → bind/hold → SIGINT exit 0, Phase-2 seam comments
- `src/main.rs` — parse → logging → resolve → validate → dispatch; usage=2 / runtime=1
- `src/lib.rs` — module facade

## Decisions Made

See frontmatter `key-decisions`. Task 1's contract confirmation (`contract-as-locked`) was resolved by the user before this continuation; no further decisions were needed — the implementation transcribed the locked 01-CONTEXT/01-PATTERNS contract.

## Deviations from Plan

**Orchestrator-declared:** `.gitignore` gets `/target` PLUS an appended `.planning/milestone.lock` line (engine runtime artifact excluded from git status). Everything else per plan.

### Auto-fixed Issues

1. **[Rule 1 — Compilation] `is_terminal` trait import, MappingSet collect target, port-0 check in the SocketAddr parse branch**
   - Found during: Task 2 (build) — `IsTerminal` not in scope; `collect()` inferred `Vec<Mapping>` where Config holds `MappingSet`
   - Fix: added `use std::io::IsTerminal;` in logging.rs; wrapped the flags-branch collect in `MappingSet(...)`; extended `TargetAddr::parse_str` port-0 rejection to the SocketAddr branch so the plan's "port 0 rejected as invalid" holds on both parse paths
   
2. **[Rule 1 — Test self-reference] Structural purity guard tripped on its own source**
   - Found during: Task 4 (`policy::validate_is_io_free` failed because the test's own `"TcpListener"` literal is inside the file it scans)
   - Fix: needles built via `["Tcp", "Listener"].concat()` / `["std::", "net"].concat()` so the scanned file genuinely contains neither token

3. **[Rule 1 — Test resolution] `mod tests` wrapper broke the mandated `config::`/`policy::` resolution**
   - Found during: Task 4 verifies printed "0 passed" (silence-with-success) because tests lived at `config::tests::…`; the plan names them `config::…`/`policy::…` filters
   - Fix: tests moved to module level with `#[cfg(test)]` guards; all four verify filters now match real tests (1 passed / 5 filtered, 3 passed / 3 filtered)

4. **[Rule 1 — CI gate] clippy `never_loop` on the three role select-loops**
   - Found during: plan-level `cargo clippy --all-targets -- -D warnings` (01-03 wires this into CI)
   - Fix: scoped `#[allow(clippy::never_loop)]` with the Phase-2 seam rationale — the loop is the prescribed insertion point for the accept/dial-pump arm, so the shape stays as 01-PATTERNS locks it

5. **[Clarification — relay validation] relay's "mappings[0].listen"**
   - The plan's relay expansion binds `mappings[0].listen`; the relay takes CLI args only this phase (no targets), so its mapping list is its `--listen` vector, validated through `RelayArgs::validate()` in policy.rs with the same per-address checks and copy strings as `Config::validate()` — uniform policy, single source of strings

6. **[Rule 1 — Formatting] cargo fmt drift committed separately**
   - Found during: Task 4's mandated `cargo fmt` reformatted four files already landed by Tasks 2-3 (cli.rs target-mapping layout, lib.rs module order, comment alignment)
   - Fix: committed as `cb71dd6` (chore) to keep the task commits scoped

---

**Total deviations:** 6 auto-fixed (5 Rule 1, 1 clarification) + 1 orchestrator-declared
**Impact:** All fixes were transcription-level corrections and CI-gate hygiene; no scope creep, no locked string, version, or contract changed.

## Known Stubs

- `local`/`relay` bind and hold; `remote` validates `--connect` and holds — no byte forwarding (Phase 2 inserts the accept/dial-pump arm into the marked select! seams)
- The three `#[allow(clippy::never_loop)]` attributes guard the Phase-2 seam loops until real pump arms land
- `anyhow` is pinned in the manifest but not yet referenced by code — reserved as top-level context per research L93 (its use is constrained, not yet needed)

## Issues Encountered

- rustup auto-installed toolchain 1.85.1 on first post-pin build (expected; network access to static.rust-lang.org worked)
- toml's `deny_unknown_fields` error surfaced with both file path and line number (verified by `config::strict_toml_rejects_unknown_field`) — no custom span work needed

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 1's contract shell is stable for 01-02 (behavioral CLI/security tests via assert_cmd — dev-deps already pinned here), 01-03 (CI matrix; clippy/fmt already green locally), and 01-04 (spike; tokio io-util feature and dev-only yamux/snow/tokio-util/futures already provided by this manifest)
- Blocker-free: all three roles run in the one binary; SEC-01/SEC-02 behavior proven on both surfaces

## Self-Check: PASSED

- Key files exist on disk: Cargo.toml, Cargo.lock, rust-toolchain.toml, .gitignore, src/{lib,main,cli,config,policy,logging,local,remote,relay}.rs ✓
- All four task commits are ancestors of HEAD: `749cbc4`, `d2f21dc`, `788dbbd`, `cb71dd6` verified via `git merge-base --is-ancestor` ✓
- Plan verifies re-run end-to-end after the final code state: REFUSE-OK / LOCAL-OK / ROLES-OK / DEV-ONLY-OK, PIN-OK / STATICS-OK, 4 unit-test filters green, clippy `-D warnings` + fmt `--check` green ✓

---

*Phase: 01-scaffolding-toolchain*
*Completed: 2026-10-21*