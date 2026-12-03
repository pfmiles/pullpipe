# Project Retrospective

*A living document updated after each milestone. Lessons feed forward into future planning.*

## Milestone: v0.1.0 — milestone

**Shipped:** 2026-12-04
**Phases:** 5 | **Plans:** 20 | **Tasks:** 47
**Timeline:** 2026-10-20 → 2026-12-04 (255 commits)

### What Was Built
- One `pullpipe` binary, three roles (`local`/`remote`/`relay`), security-default CLI (loopback hard-default, privileged-port rejection, strict TOML with flags-replace-TOML precedence).
- Direct mode with full TCP semantic fidelity — T1 half-close, T2 FIN/RST distinguished via socket2-forced-RST fixture, T3 NODELAY on every socket of every hop, T5 remote-side per-dial resolution (`pump.rs` as the single home of TCP truth).
- yamux transport swap-in below the unchanged M0 APIs: control+data streams, T4 window flow control with bounded buffers, heartbeat/keepalive (D4 pinned to yamux 0.14.1 via spike).
- Keyless dumb relay (zero crypto/dial capability, compile-time CI-checked), one-time-code pairing (blake2b-hash constant-time compare, NIST-style throttle), Noise `XXpsk0` first contact + `KK` reconnect on 0600 statics, T6 reconnect-without-repair while the local listener never dies.
- Trust record + deployment: remote JSONL audit log (SEC-03), systemd unit + launchd LaunchAgent templates, release-artifacts CI matrix (musl static gate measured-frozen at 1966080 B), latency regression + soak/chaos suite (real kill -9 / netem / NAT-idle).
- CI authority: 3-OS check matrix + release-artifacts + soak-chaos, run 47149045191 all green.

### What Worked
- Fixture-first TDD with production internals assembled in-process; every behavior claim machine-proven, no weakening (`never weaken/rename/skip tests` held).
- The `local-red/CI-green` contract: dev-host SIGKILL supervision blocked spawn-type suites, so 3-OS GitHub Actions became the authoritative run while local fixtures stayed honest.
- Grep-lockable single call sites (`set_nodelay`, RELY-01 dumbness pattern) so regressions are machine-detectable in CI gates.
- Locked-one-way-door checkpoints (D-03 dial-timeout, D-05 heartbeat window) — decisions pinned at execution time, never re-opened.
- Honest deviations kept honest: OPS-03's ~500 KiB target was measured (1950704 B), re-scoped to v1.x and recorded at verification instead of faked green (D-05-08).

### What Was Inefficient
- Toolchain drift on the dev host (brew cargo-zigbuild → crates.io pin 0.23.4, brew zig 0.17.0 missing llvm@22) cost a repair loop that CI pins now prevent.
- A 3-OS CI red on `t2_fin_vs_rst` exposed a real fixture defect that lingered as "platform difference" for several rounds — MSG_PEEK + linger-0 forced a true RST; the fix improved the fixture, not the assertion.
- The ~500 KiB static-size goal was optimistic against tokio+snow/yamux/argon2 reality; the deviation had to be accepted late. Size budgets need dependency-reality spikes up front.
- ROADMAP never carried milestone-scoped headings, so engine milestone reads (`init.milestone-op`, `init.manager`) report `roadmap_unscoped` (0 completed phases) while STATE.md is authoritative — the shape-gap followed us to the close.

### Patterns Established
- Only engine commands write `.planning/STATE.md` / `ROADMAP.md` / `REQUIREMENTS.md` / `PROJECT.md`; AI writes only phase artifacts and engine-created files (MILESTONES.md, RETROSPECTIVE.md).
- 3-OS CI is the sole authority for spawn-dependent behavior; local runs are evidence, never claims.
- Every deviation gets an ID and a disposition (ACCEPT-and-rescope, discharge history), mirrored in audit + MILESTONES.md.

### Key Lessons
1. Behavior fixtures must fail loudly on collision (process-wide tracing subscriber double-init panic) — silent empty captures are regression bait.
2. Production pacing belongs in idle legs (yamux RTT sampler paces PINGs at 10 s; sub-second heartbeat windows carry zero pings and prove nothing).
3. A "dumb" relay is proven by compile-time structure plus a CI grep gate, not by inspection.
4. When the engine and the files disagree about state, record the disagreement honestly (preservation warning, audit deviation) rather than hand-editing either side.

### Cost Observations
- Model mix: not tracked this milestone.
- Sessions: multiple (255 commits over 45 days; 47 tasks recorded).
- Notable: rework concentrated in verification refresh (stale fingerprints after cross-phase file churn) and toolchain pinning — both cheap to automate next time.

---

## Cross-Milestone Trends

### Process Evolution

| Milestone | Sessions | Phases | Key Change |
|-----------|----------|--------|------------|
| v0.1.0 | — | 5 | First milestone; established fixture-first + CI-authority + engine-only-writes patterns |

### Cumulative Quality

| Milestone | Tests | Coverage | Zero-Dep Additions |
|-----------|-------|----------|-------------------|
| v0.1.0 | 107 local + CI matrix (3-OS + soak-chaos) | — | — |

### Top Lessons (Verified Across Milestones)

1. Machine-proof fixtures over narrative claims; assertions never weakened.
2. Record honest deviations at verification time; never fake green.
