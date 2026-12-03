---
phase: 04-relay-pairing-crypto-reconnect-m2
status: passed
verified: 2026-12-03T03:17:37Z
verified_at: 2026-12-03
score: 5/5 must_haves verified
covered_files:
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-01-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-01-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-02-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-02-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-03-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-03-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-04-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-04-SUMMARY.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-05-PLAN.md"
  - ".planning/phases/04-relay-pairing-crypto-reconnect-m2/04-05-SUMMARY.md"
  - examples/spike.rs
  - src/cli.rs
  - src/crypto.rs
  - src/keys.rs
  - src/local.rs
  - src/pairing.rs
  - src/relay.rs
  - src/remote.rs
  - src/session.rs
  - tests/cli_surface.rs
covered_digest: "v4:sha256:e0bb27fb45f81390ecb3b9bb72c7543bfce60e3ff876764bf43ce8d7df47d163"
verification_method: "stale-resume re-verification (#4682): prior passed report's must_haves re-checked against the post-windows-clippy-fix tree (621c810); requirement IDs cross-referenced against REQUIREMENTS.md; full suite + clippy + fmt re-run on macOS; fingerprint regenerated via verification.fingerprint (verbatim)"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_digest: "v4:sha256:63f17bb9a5c1f0a678052796f2918a6b480401508732ea6681718cc04a3129b6"
  drift: "post-close fix 621c810 (src/keys.rs — drop the #[cfg(windows)] block-tail `return` in keys_dir() that tripped clippy::needless_return on windows-latest, CI 47022868260; byte-identical behavior, mirror arm already expression-form) landed after the ef57fac verification"
  gaps_closed: []
  gaps_remaining: []
  regressions: []
---

# Phase 04 Verification: Relay + Pairing + Crypto + Reconnect (M2) — stale-resume refresh (#4682)

**Goal check:** the phase goal is the operator-settled M2 experience — both NAT-ed ends
pair with a one-time code and reach each other through a relay that carries ciphertext +
metadata only, tunnels reconnect automatically on the fixed rhythm while the local
listener never dies, and direct mode rides the same encrypted envelope by default. The
goal is **achieved end to end**, re-confirmed on the post-windows-clippy-fix tree.

**Why this refresh exists:** CI run 47022868260 failed the windows-latest job at
`cargo clippy --all-targets -- -D warnings` — `error: unneeded return statement` at
`src\keys.rs:22:9` inside the `#[cfg(windows)]` arm of `keys_dir()` (debug session
`.planning/debug/windows-clippy-needless-return.md`). The fix `621c810` removes the
`return` keyword so the windows block's tail is the expression — the exact shape the
`#[cfg(not(windows))]` mirror (line 35) already used — and is byte-identical in
behavior; the early `return` inside `if let Some(appdata)` is legitimate and untouched.
Because `src/keys.rs` is in this report's covered evidence set, the prior digest
(`v4:63f17bb9…`) went stale (`verification.status` reported `stale` with drift file
`src/keys.rs`). Per the #4682 route — plans all summarized, the only work is the
verification-gate sequence — no task waves ran and the aggregate gates were
re-executed; the covered evidence set is re-fingerprinted.

**Honest cross-OS note:** the windows `cfg` arm cannot itself be compiled on this macOS
host (no windows toolchain target installed), exactly the property that let the lint
through local parity in the first place. The fix's syntax validity is covered by
`rustfmt`, which parses cfg'd-out code (fmt --check green), and by language semantics —
a block tail expression is the block's value, identical to the removed tail `return`.
Definitive cross-OS proof lands on the next windows CI run.

## Gate sequence re-run (this pass)

| Gate | Result | Evidence |
|------|--------|----------|
| verify:post security (threats-open) | ✓ PASS | 04-SECURITY.md `threats_open: 0` (threats_total 4, status secure); the keys.rs lint fix adds no surface, no threat reopened |
| code review (converged) | ✓ PASS | 04-REVIEW.md `status: clean`, `open: 0` (blockers 0; 2 warnings fixed, 1 info acknowledged); 04-REVIEW-DISPOSITION.md holds one row per finding. The fix `621c810` postdates the converged review: it is a pure clippy-style lint removal inside an already-reviewed file/function (`keys_dir`), touching none of the reviewed R-04-02/R-04-04 probe/save machinery, so the converged phase-4 review is not reopened |
| gap-closure parent artifacts | n/a (skipped) | section_manifest excludes gap-closure-artifacts; phase 04 is not a decimal gap phase |
| regression gate | ✓ PASS | full `cargo test --all-targets` on the post-fix tree, exit 0 — 11 targets, 85 passed, 0 failed |
| verifier re-fingerprint | ✓ REGENERATED | `gsd_run query verification.fingerprint` over the covered evidence set — `v4:sha256:e0bb27fb…` (20 files, copied verbatim) |

## Requirement accounting (re-confirmed; REQUIREMENTS.md rows unchanged)

| Requirement | Owner plan | Proven by |
|-------------|-----------|-----------|
| CRYP-01 | 04-01/04-04/04-05 | crypto envelope unit legs; noise_m2 5/5 (kk_roundtrip, kk_reconnect, keyfile_perms_0600); direct_m0 7/7 over the envelope; XXpsk0 pattern locked at src/crypto.rs:22 |
| CRYP-02 | 04-03/04-04 | cli_surface pairing-code locks (12/12, incl. the IN-05 leg); relay_m2 e2e/wrong-code legs (12/12) |
| CRYP-03 | 04-03/04-04 | keys.rs unit fixtures (0600, owner-only, corruption legs) |
| CRYP-04 | 04-01/04-05 | encrypted-by-default direct mode (direct_m0 echo_pipe) + `--no-encrypt` escape hatch |
| RELY-01 | 04-02 | relay_m2 splice/role/garbage legs (12/12) + CI grep gate |
| RELY-02 | 04-02/04-04 | anti-abuse set (feedback equality, TTL, caps, single-use) — relay_m2 green |
| RELY-03 | 04-05 | reconnect_no_repair + kk_reconnect; locked rhythm constants present — HEARTBEAT_INTERVAL 15s / HEARTBEAT_MISSES 3 / SESSION_DEAD_AFTER 45s (src/session.rs:34-38), REDIAL_INTERVAL 2s (src/remote.rs:49) |

All seven IDs are fixture- or machine-proven on the current tree; no orphan requirement.

## must_haves truth check (re-check, summary)

- 04-01 truths: envelope below yamux, encrypted-by-default direct mode, fail-closed
  handshakes — **hold** (direct_m0 7/7 fresh green).
- 04-02 truths: dumb splice byte-exactness + role law + anti-abuse — **hold**
  (relay_m2 12/12 fresh green).
- 04-03 truths: grouped unbiased code, one strict parser, 0600 keyfile hygiene — **hold**
  (cli_surface pairing-code legs 12/12; keys.rs unit fixtures green, incl. the named
  `keys_dir_resolves_xdg_precedence` run: 1 passed).
- 04-04 truths: first contact through the splice, statics captured pre-mode, KK — **hold**
  (the R-04-02/R-04-04 corruption machinery is unchanged this pass — 621c810 removes only
  a tail `return` keyword in `keys_dir`, whose windows-arm value is otherwise identical).
- 04-05 truths: exactly-one live relay session, reconnect-without-repair on the locked
  rhythm, listener stays bound (T6), outage fail-fast — **hold** (no tunnel/reconnect
  code touched this pass).

## Machine evidence (fresh, this pass, post-fix tree)

- `cargo test --all-targets` full: **exit 0** — 11 targets, 85 passed / 0 failed:
  lib 24, bin 0, cli_surface 12 (incl. `target_numeric_shorthand_rejected`), direct_m0 7,
  mux_m1 8, noise_m2 5, profile 2, pump_m0 4, relay_m2 12, security_policy 5,
  spike example 6 (incl. `spike_deps_are_dev_only`).
- `cargo test --lib keys_dir_resolves_xdg_precedence`: **1 passed** (23 filtered).
- `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo fmt --check`: clean (exit 0).
- Debt-marker scan on the changed file (src/keys.rs — TBD/FIXME/XXX/TODO/HACK/PLACEHOLDER):
  **0 hits**.

## Review + security closure (carried, re-verified)

- Code review converged pre-621c810: 04-REVIEW.md `open: 0`, `status: clean`; all four
  findings dispositioned in 04-REVIEW-DISPOSITION.md (R-04-01 fixed, R-04-02 fixed,
  R-04-03 acknowledged, R-04-04 fixed). The windows-clippy fix is a lint-only one-word
  removal in an already-reviewed function; every review disposition row still holds
  against the current source, and no finding reopens.
- Security gate: 04-SECURITY.md `threats_open: 0` (four threats, all carrying
  fixture/machine-proof mitigations). The keys.rs change removes no attack surface and
  introduces none.

## Verdict

**passed** — the phase achieved its goal; every requirement accounted for; the covered
evidence drift (windows-clippy fix `621c810`) is closed by this refresh (new digest over
the post-fix tree); regression gate green; review + security gates clean. Residuals
unchanged from the prior pass: R-04-03 acknowledged (bounded linear registry scan is the
deliberate dumb-registry trade) and the 3-OS CI authority note for spawn-heavy suites
(recorded in the REVIEW disposition and SECURITY residual section). Phase 4 remains
complete — the update_roadmap/transition tail is deliberately not re-fired (operator
standing rule).

---

_Verified: 2026-12-03T03:17Z_
_Verifier: DeepSeek (gsd-verifier, inline — no dispatch depth in this runtime, per the project's established phase-4 convention)_

---

## CI Closure Addendum (2026-12-03)

The deferred 3-OS authority note is closed: GitHub Actions run **47035522909** on the
final tree (HEAD `24d352d`) completed with **4/4 jobs green** — `check` on
ubuntu-latest, macos-latest, and windows-latest (fmt · clippy -D warnings · cargo test
--all-targets · RELY-01 dumb-relay grep gate) plus `musl-static` (static-pie release
build + `--help` boot smoke). This run exercised on the phase-4 tree the windows-only
defects that local macOS parity could not see: the cfg(windows) `needless_return`
clippy failure (fixed `621c810`), the 1 MiB windows main-thread stack overflow of
spawned binaries (fixed `0ddf820` — /STACK 8 MiB), and the pwsh-vs-bash `!` negation
failure of the RELY-01 grep gate (fixed `419b040`).
