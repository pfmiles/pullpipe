---
phase: 01-scaffolding-toolchain
plan: 04
subsystem: research
tags: [rust, yamux, snow, noise, mux, spike, tokio-util, tokio, futures]

# Dependency graph
requires:
  - phase: 01-scaffolding-toolchain
    provides: "Plan 01-01 walking skeleton: the pinned manifest whose dev-dependencies carry yamux 0.14.1 / snow 0.10.0 / tokio-util 0.7.20 (compat) / futures 0.3.34 and whose tokio io-util feature makes duplex/split/AsyncRead/AsyncWrite compile (D-08)"
provides:
  - "D4 pinned: yamux 0.14.1 proven under real tokio tasks with an explicit Configuration — half-close maps to FIN (peer keeps responding), drop-without-poll_close maps to RST (peer reads EOF, next write fails WriteZero); FIN≠RST observably distinct (T1/T2 survive the mux)"
  - "Noise pattern constants fixed: Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s (first contact, 3 messages to TransportState, remote static captured) + Noise_KK_25519_ChaChaPoly_BLAKE2s (reconnect on persisted statics, 2 messages, Prereq-enforced)"
  - "u16-BE framing seed for Phase 4: to_be_bytes length prefix proven complete at MAXMSGLEN 65535, both directions"
  - "D-08 machine-proof: spike_deps_are_dev_only parses Cargo.toml and asserts the mux/crypto/bridge/poll_fn crates never enter [dependencies]"
  - "Standalone rerunnable spike report with the Phase 3/4 recommendations and the snow no-audit caveat (D-07)"
affects: [01-05-next-phase, 03-multiplexing, 04-relay-pairing-crypto-reconnect]

# Actuals (#2632) — chars/4 over the realized diff (plan_head_before..HEAD)
actuals:
  tokens: 8288
  tasks: 3
  commits: 3

plan_head_before: 60c10962de3511fc5dd18d1b6b601c482f16de07
plan_head_after: e498856dd7ab8cfd0d1034e5a439b9eb01ac15b6

# Tech tracking
tech-stack:
  added:
    - "yamux 0.14.1 (dev, first use — FIN/RST semantics + explicit Configuration proven end-to-end)"
    - "snow 0.10.0 (dev, first use — XXpsk0 and KK handshakes to TransportState proven)"
    - "tokio-util 0.7.20 compat (dev, first use — DuplexStream.compat() and Stream.compat() bridge; Compat::new is private in 0.7.20)"
    - "futures 0.3.34 (dev, first use — future::poll_fn for the mux drive loop, channel::mpsc for stream delivery)"
  patterns:
    - "ONE task per yamux Connection drives poll_next_inbound via futures::future::poll_fn until Ok(None); outbound streams open via poll_new_outbound before the drive task starts"
    - "Explicit yamux Configuration: Config::default() + set_max_num_streams(16) + set_max_connection_receive_window(Some(8 MiB)) — satisfies yamux's own 256 KiB × max_num_streams window invariant"
    - "FIN = tokio w.shutdown() → Stream::poll_close; RST = dropping a Stream without poll_close (peer sees EOF + next-write WriteZero)"
    - "Noise: psk(0, &[u8; 32]) slot mixing (never on the wire) + constant prologue b\"pullpipe-v1\"; XXpsk0 = 3 messages, KK = 2; snow is fully synchronous (no spawn_blocking)"
    - "u16-BE framing via to_be_bytes is a complete frame header because MAXMSGLEN = 65535; buffers MAXMSGLEN-sized, results sliced by the returned usize"
    - "Test-only example shape: trivial fn main() + #[cfg(test)]-gated spike items so cargo clippy --all-targets (bin-mode example build) stays green on CI"

key-files:
  created: [examples/spike.rs, .planning/research/SPIKE-yamux-snow.md]
  modified: [.planning/PROJECT.md]

key-decisions:
  - "D4 pinned: '✓ Good — pinned to yamux 0.14.1 (spike: half-close→FIN, reset→RST observably distinct under tokio; explicit Configuration)' — recorded as the D4 Outcome cell in PROJECT.md Key Decisions"
  - "Noise constants fixed: 'Noise constants: Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s (first contact) + Noise_KK_25519_ChaChaPoly_BLAKE2s (reconnect on persisted statics); u16-BE framing, MAXMSGLEN 65535' with verdict '✓ Good' — added as the row immediately below D4"
  - "snow::constants is a PRIVATE module in 0.10.0 (RESEARCH citation was stale): the spike pins the exact source-verified value as a local `const MAXMSGLEN: usize = 65535` and asserts it in spike_u16_be_frame_max"
  - "Compat construction must go through the public extension traits (FuturesAsyncReadCompatExt::compat / TokioAsyncReadCompatExt::compat) — tokio-util 0.7.20's Compat::new is private"

requirements-completed: [OPS-03]

# Coverage metadata (#1602) — one entry per shipped deliverable
coverage:
  - id: D1
    description: "Six in-process spike tests prove the D4 and Noise pins: yamux FIN/RST distinct under one tokio drive loop with explicit Configuration, XXpsk0/KK handshakes to TransportState, u16-BE framing complete at MAXMSGLEN, and the dev-only dependency invariant (D-08)"
    requirement: "OPS-03"
    verification:
      - kind: unit
        ref: "cargo test --all-targets spike_yamux_half_close_fin_and_reply (T1 FIN survives the mux)"
        status: pass
      - kind: unit
        ref: "cargo test --all-targets spike_yamux_reset_writezero (T2 RST → EOF + WriteZero)"
        status: pass
      - kind: unit
        ref: "cargo test --all-targets spike_deps_are_dev_only (Cargo.toml manifest parse)"
        status: pass
      - kind: unit
        ref: "cargo test --all-targets spike_noise_xxpsk0_first_contact (3-message XXpsk0)"
        status: pass
      - kind: unit
        ref: "cargo test --all-targets spike_noise_kk_reconnect (2-message KK + Prereq assertion)"
        status: pass
      - kind: unit
        ref: "cargo test --all-targets spike_u16_be_frame_max (0x01 0x00 prefix + 65535 round-trip)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Standalone rerunnable spike report at .planning/research/SPIKE-yamux-snow.md: per-test evidence, proven 0.14.1/0.10.0 idioms, Phase 3/4 recommendations, no-audit caveat (D-07)"
    requirement: "OPS-03"
    verification:
      - kind: other
        ref: "test -s .planning/research/SPIKE-yamux-snow.md && grep -q 'Noise_KK_25519_ChaChaPoly_BLAKE2s' (V1-PASS)"
        status: pass
    human_judgment: false
  - id: D3
    description: "PROJECT.md Key Decisions receives ONLY the two locked sentences: D4 Outcome cell updated and the Noise-constants row appended — scoped edit, no other cell/row/section touched"
    requirement: "OPS-03"
    verification:
      - kind: other
        ref: "grep yamux 0.14.1 + Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s + '✓ Good — pinned to yamux 0.14.1' in .planning/PROJECT.md (V2-PASS); git diff shows exactly 1 cell change + 1 inserted row"
        status: pass
    human_judgment: false
  - id: D4
    description: "Full-suite gate cargo test --all-targets green end-to-end (spike tests included) — definitive green is the 3-OS CI run"
    requirement: "OPS-03"
    verification:
      - kind: unit
        ref: "cargo test --example spike 6/6 + --lib 6/6 + --test profile 2/2 (in-process targets, local green)"
        status: pass
      - kind: e2e
        ref: "cargo test --all-targets local record: cli_surface/security_policy suites fail exclusively with the documented host-supervisor SIGKILL signature (code=<interrupted>, ExitStatus(unix_wait_status(9)))"
        status: unknown
    human_judgment: true
    rationale: "Spawn-based suites cannot run under the dev machine's host security supervisor (USER-approved 01-02/01-03 option 2: local-red/CI-green); the spike's own deliverable is fully proven in-process, and the definitive full-suite green is the 3-OS Actions run"

# Metrics
duration: 15 min
completed: 2026-10-22
status: complete
---

# Phase 1 Plan 4: yamux/snow Decision Spike Summary

**D4 is pinned to yamux 0.14.1 and the Noise pattern constants are fixed to `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` (first contact) + `Noise_KK_25519_ChaChaPoly_BLAKE2s` (reconnect) by six green in-process `#[test]`s in examples/spike.rs — half-close maps to FIN under a real tokio drive loop with explicit Configuration, drop-without-poll_close maps to RST (peer reads EOF, next write fails WriteZero) so FIN≠RST is observable at the pipeline level, both Noise patterns handshake to TransportState over the u16-BE frame pump proven complete at MAXMSGLEN 65535, and the manifest stays dev-only by machine-checked parse — with the evidence recorded in a standalone spike report and ONLY the two locked sentences landed in PROJECT.md Key Decisions (D-07, D-08).**

## Performance

- **Duration:** 15 min
- **Started:** 2026-10-22T03:00:25Z
- **Completed:** 2026-10-22T03:15:38Z
- **Tasks:** 3 completed
- **Files modified:** 3 (2 created, 1 modified)
- **Commits:** 3 (plan base `60c1096` → head `e498856`)

## Accomplishments

- Task 1 tracer proven green at the tracer gate (end-of-phase mode, automatable verify → re-run green, no checkpoint): `spike_yamux_half_close_fin_and_reply` (T1 FIN survives the mux — B drains the payload, reads EOF, writes a reply A still receives), `spike_yamux_reset_writezero` (T2 — B's read hits EOF on the yamux `// stream has been reset` path and B's next write fails `io::ErrorKind::WriteZero`), `spike_deps_are_dev_only` (Cargo.toml parsed: no yamux/snow/tokio-util in [dependencies]; yamux/snow/tokio-util/futures in [dev-dependencies])
- snow proven: both locked pattern strings parse (the parse is the acceptance evidence), XXpsk0 completes its 3-message psk0 handshake and captures the responder static for KK, KK completes its 2-message handshake on persisted statics and snow's build-time `Error::Prereq(RemotePublicKey)` enforcement is itself asserted; a 65535-byte message round-trips the u16-BE frame pump both directions
- Every yamux/snow idiom in the spike was implemented from the vendored v0.14.1/v0.10.0 sources, including two discovered API traps the research sketch missed: `snow::constants` is a PRIVATE module in 0.10.0 (MAXMSGLEN pinned locally as exactly 65535 and asserted) and tokio-util 0.7.20's `Compat::new` is private (public `compat()` extension traits used) — both recorded in the report for Phases 3/4
- CI hygiene kept green: `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all -- --check` pass; the test-only example carries a trivial `fn main()` with spike items under `#[cfg(test)]` so the bin-mode example build (which CI's clippy runs) stays clean
- PROJECT.md Key Decisions updated by scoped edit only: the D4 Outcome cell flipped from `— Pending` to the pinned sentence and exactly one new Noise-constants row appended — `git diff` shows no other cell, row, or section touched (OPS-01 prohibition honored)

## Task Commits

Each task was committed atomically (plan base `60c1096`):

1. **Task 1 (tracer): yamux FIN/RST under tokio + dev-only proof** - `3982a90` (feat) — examples/spike.rs
2. **Task 2 (auto): snow XXpsk0/KK + u16-BE framing** - `23dbc48` (feat) — examples/spike.rs
3. **Task 3 (auto): SPIKE report + PROJECT.md Key Decisions scoped update** - `e498856` (docs) — .planning/research/SPIKE-yamux-snow.md, .planning/PROJECT.md

## Files Created/Modified

- `examples/spike.rs` — six `#[test]`s (T1 FIN, T2 RST→WriteZero, dev-only manifest parse, XXpsk0 first contact, KK reconnect, u16-BE frame max); one-task `poll_next_inbound` drive loops over `tokio::io::duplex` + `tokio_util::compat`; snow frame pump with `to_be_bytes`; test-only bin stub with `#[cfg(test)]` items
- `.planning/research/SPIKE-yamux-snow.md` — standalone spike report: per-test evidence table, proven idioms, source-citation corrections (private MAXMSGLEN module, private Compat::new), the yamux window invariant, Phase 3/4 recommendations, no-formal-audit caveat, rerun commands
- `.planning/PROJECT.md` — Key Decisions: D4 Outcome cell pinned + Noise-constants row appended (nothing else)

## Decisions Made

See frontmatter `key-decisions`. The two locked sentences are the plan's product and are byte-exact per the plan's task 3 action; the supporting execution decisions (local MAXMSGLEN constant = 65535, public `compat()` constructors, bin-mode example shape) are transcription-level fixes recorded in the report and here, none changing any pinned version or the locking semantics.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 — API citation] `snow::constants::MAXMSGLEN` is not publicly reachable in snow 0.10.0**
- **Found during:** Task 2 (E0603 on the first snow compile — the RESEARCH-cited path `snow::constants` is a private module in v0.10.0)
- **Fix:** pinned the exact source-verified value as a local `const MAXMSGLEN: usize = 65535` with a comment citing snow v0.10.0 src/constants.rs, and `spike_u16_be_frame_max` asserts `MAXMSGLEN == 65535` as part of the frame-header rationale
- **Files modified:** examples/spike.rs
- **Verification:** `cargo test --all-targets spike_u16_be_frame_max` → 1 passed
- **Committed in:** `23dbc48` (Task 2 commit)

**2. [Rule 1 — API citation] `Compat::new` is private in tokio-util 0.7.20**
- **Found during:** Task 1 (E0624 "private associated function" on the first compile)
- **Fix:** construct the bridge via the public extension traits only — `FuturesAsyncReadCompatExt::compat()` / `TokioAsyncReadCompatExt::compat()`; `Compat` remains imported for the type annotations
- **Files modified:** examples/spike.rs
- **Verification:** all six filters compile and pass; trait-import line re-verified in the final file
- **Committed in:** `3982a90` (Task 1 commit)

**3. [Rule 3 — CI gate, preventive] bin-mode shape for the test-only example**
- **Found during:** Task 1 (discovery that `cargo clippy --all-targets` builds examples as bins, which would E0601 on a main-less example and would warn on bin-mode-unused items)
- **Fix:** trivial `fn main() {}` doc'd as the D-07 entry-point stub, with every spike item and import under `#[cfg(test)]` (`#[test]` fns are already stripped from non-test builds)
- **Files modified:** examples/spike.rs
- **Verification:** `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all -- --check` both clean after the fix
- **Committed in:** `3982a90` (Task 1 commit)

### Environment limitation (continuation of the USER-approved 01-02/01-03 decision)

`cargo test --all-targets` exits non-zero locally ONLY through the documented host-supervisor SIGKILL signature on the two spawn-based suites (cli_surface 2/2, security_policy 5/5: `code=<interrupted>` / `ExitStatus(unix_wait_status(9))` — zero assertion failures). The spike's own deliverable is in-process and fully green locally (`--example spike` 6/6, `--lib` 6/6, `--test profile` 2/2). This is not a new deviation: the user already selected option 2 (local-red/CI-green) in 01-02, and the definitive full-suite green is the 3-OS Actions run delivered by 01-03. No test was weakened, renamed, or skipped.

---

**Total deviations:** 3 auto-fixed (2 Rule 1 API-citation corrections, 1 Rule 3 preventive CI-shape fix) + 1 continuation of a USER-approved environment decision
**Impact:** All fixes are transcription-level corrections to the research sketch's API paths; no pinned version, locked sentence, or behavioral contract changed — the spike's six tests assert exactly what the plan's `must_haves` require.

## Issues Encountered

- The research sketch cited two private API paths that the vendored-source verification caught at first compile (`snow::constants`, `Compat::new`) — both fixed precisely and recorded in the report so Phases 3/4 cannot repeat them
- yamux's Config window invariant (window ≥ 256 KiB × max_num_streams) was discovered while verifying the vendored source; the plan's explicit values (16 streams, 8 MiB) satisfy it with headroom — recorded as guidance, not a fix

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 1 criterion 5 is now TRUE: D4 pinned and the Noise pattern constants fixed in PROJECT.md Key Decisions, with the spikes running on all three CI OSes as part of every `cargo test --all-targets`
- Phase 3 (mux) adopts: yamux 0.14.1 direct, one `poll_next_inbound` drive task per connection, the explicit Configuration values (16 streams / 8 MiB window), FIN from `shutdown()`/`poll_close`, RST from stream drop with the peer-facing `WriteZero` as the distinct reset signal (T2)
- Phase 4 (crypto) adopts: the two constant pattern strings, psk0-slot pairing + `b"pullpipe-v1"` prologue, persisted statics for KK reconnects, the u16-BE frame pump as the transport framing seed, and the snow no-formal-audit caveat must enter the Phase 4 security plan (D-08 keeps snow dev-only until Phase 4 deliberately promotes it)
- No blockers: three task commits on `main`, working tree clean at close-out

## Self-Check: PASSED