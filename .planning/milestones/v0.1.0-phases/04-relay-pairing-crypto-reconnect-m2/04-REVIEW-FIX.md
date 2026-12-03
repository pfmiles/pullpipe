---
phase: 04-relay-pairing-crypto-reconnect-m2
fixed_at: 2026-12-02T23:40:00+08:00
review_path: .planning/phases/04-relay-pairing-crypto-reconnect-m2/04-REVIEW.md
iteration: 2
findings_in_scope: 1
fixed: 1
skipped: 0
status: all_fixed
---

# Phase 04: Code Review Fix Report

**Fixed at:** 2026-12-02T23:40:00+08:00
**Source review:** .planning/phases/04-relay-pairing-crypto-reconnect-m2/04-REVIEW.md
**Iteration:** 2

**Summary:**
- Findings in scope: 1 (R-04-04 WARNING — the iteration-2 re-review found the
  same corrupt-statics disease on the REMOTE redial side; R-04-03 INFO is out
  of the critical_warning scope and stays acknowledged)
- Fixed: 1
- Skipped: 0

## Fixed Issues

### R-04-04: remote redial loop re-pair churn — corrupt statics discarded every cycle, service down

**Files modified:** `src/remote.rs`, `src/keys.rs`, `src/local.rs`

**Commit:** `d70604a`

**Applied fix** — same machinery as R-04-02, wired to the remote slot-2 side;
the never-clobber contract is intact (no auto-delete/overwrite):

1. **Shared corrupt-vs-missing machinery** — `CorruptStatics` and
   `PersistenceGate` moved to `src/keys.rs` (single author module; the local
   and remote loops both import them), and `StaticsState::Corrupt` now carries
   the notice directly.
2. **Remote probes slot 2 distinctly** — `pending_identity_remote` uses
   `keys::probe_statics(dir, relay, 2)`: Loaded → KK (unchanged); Missing →
   clean first contact (save proceeds, unchanged); Corrupt → first contact
   WITH the notice.
3. **Ephemeral serving instead of the bail** — on the corrupt path
   `establish_and_serve` no longer throws the freshly re-paired session away:
   it serves the session in ephemeral first-contact mode, skips the
   save (which could only fail `AlreadyExists`), and skips the false
   "statics persist for future KK reconnects" INFO. The healthy
   Missing→save→KK path keeps its exact behaviour (INFO + save, bail on
   save failure).
4. **One WARN per process run** — `relay_redial_loop` owns a persistent
   `PersistenceGate` passed `&mut` through `establish_and_serve`; the corrupt
   notice produces one `warn!` naming the relay, the detail, and the exact
   remedy `rm <secret-path>`; subsequent cycles are silent and serve.
5. **Unit leg** — `remote::tests::pending_identity_remote_carries_the_corrupt_notice_for_slot_2`
   pins: empty dir → clean first contact with no notice; 31-byte slot-2
   secret → first contact carrying the notice naming the boundary file.
   The shared gate stays pinned by
   `keys::tests::persistence_gate_warns_exactly_once_and_never_saves`
   (moved from local.rs — same assertions, no weakening).

**Verification (main checkout, `workflow.use_worktrees` unset — the project's
established review-fix convention):** full battery green — `cargo test` all
targets (lib 24 incl. all three corruption-path legs, cli_surface 11,
direct_m0 7, mux_m1 8, noise_m2 5, profile 2, pump_m0 4, relay_m2 12,
security_policy 5), `cargo clippy --all-targets -- -D warnings` clean,
`cargo fmt --check` clean.

---

_Fixed: 2026-12-02T23:40:00+08:00_
_Fixer: gsd-code-fixer (DeepSeek Harness inline role)_
_Iteration: 2_
