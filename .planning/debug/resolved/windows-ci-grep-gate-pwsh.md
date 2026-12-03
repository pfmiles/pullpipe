---
status: resolved
trigger: "CI run 47033531920 (phase-4 tree): windows-latest now passes fmt/clippy/cargo test, but the RELY-01 machine-gate step — `run: '! grep -nE \"snow|argon2|noise_|chacha|blake2|TcpStream::connect|lookup_host\" src/relay.rs'` in .github/workflows/ci.yml — fails the job. On windows runners a bare `run:` step executes under pwsh (PowerShell), where a statement-start `!` is not valid negation syntax, so the step errors and fails the whole matrix job. ubuntu/macOS runners default to bash, where the same line is POSIX-correct and has always passed. This step never executed on windows before: the two earlier phase-4 CI runs died before it (clippy, then the stack-overflow tests)."
created: 2026-12-03T12:19:00+08:00
updated: 2026-12-03T12:26:00+08:00
---

## Current Focus

hypothesis: "The gate step's `run:` text is POSIX shell syntax (`! cmd` negation). GitHub Actions' windows-latest default shell for `run:` steps is pwsh (`pwsh -command \". '{0}'\"`), which cannot parse `!` at statement start — the step fails with a parse error, not because the gate logic is wrong. ubuntu/macos runners default to bash, which is why those jobs were always green."
test: "Sweep all `run:` steps in ci.yml for POSIX-only constructs and the runner/host each step executes on; confirm the gate step is the ONLY windows-executed step with POSIX-only syntax; add `shell: bash` to exactly that step (run: line byte-identical — it is plan-locked text from 04-02-PLAN.md:159 asserted by the phase gate); re-validate YAML and the local quality battery."
expecting: "Adding `shell: bash` makes the runner invoke Git Bash on windows with the same `bash --noprofile --norc -e -o pipefail` template as ubuntu/macOS — identical negation semantics (found → exit 1 → job fails; clean → exit 0 → passes). No other step changes: sweep finds the 3 cargo steps pwsh-safe (already green windows) and the musl-static job ubuntu-hosted (bash default, `file | grep -qE` pipe safe). Local battery green; the gate's substance is independently covered by the in-test `relay_stays_dumb` self-scan in src/relay.rs."
next_action: "record the KB entry and commit this session record with the docs"

## Symptoms

expected: "the RELY-01 gate step passes on windows-latest exactly as on ubuntu/macOS (grep finds none of the forbidden tokens in src/relay.rs → negated command exits 0)."
actual: "windows-latest fails the whole `check` matrix job at the gate step; the fmt/clippy/test steps before it are green."
errors: "pwsh parse rejection of statement-start `!` — PowerShell has no POSIX shell negation; the step's `pwsh -command` wrapper fails before grep even runs. (No local pwsh is installed on this macOS host; the failure mode follows directly from the runner's documented per-OS default shell table, and CI run 47033531920 is the observed evidence.)"
reproduction: "any windows-latest run of the ci.yml gate step as written (bash-default runners unaffected) — observed in CI run 47033531920; first windows execution of this step in the project's history."
started: "CI run 47033531920 (ubuntu/macOS/musl green, windows failed at the gate only); earlier phase-4 windows runs aborted before this step (clippy failure, then stack-overflow test failures)."

## Eliminated

- hypothesis: "the gate logic (grep needle set or negation direction) is wrong"
  evidence: "an identical `! grep` under bash on this host exits 0 on the clean tree (no matches → negated success) — semantics verified locally; the same step text has run green on ubuntu/macOS in every prior CI run; and `relay_stays_dumb` (the in-test self-scan asserting the same absence inside src/relay.rs) passes."
  timestamp: 2026-12-03T12:21:00+08:00
- hypothesis: "src/relay.rs actually contains a forbidden token"
  evidence: "local `grep -nE` over src/relay.rs returns no matches; `cargo test --lib relay_stays_dumb` green (1 passed) — the only failure was the shell interpreter, not the gate substance."
  timestamp: 2026-12-03T12:24:00+08:00

## Evidence

- timestamp: 2026-12-03T12:21:00+08:00
  checked: full sweep of .github/workflows/ci.yml run: steps against the runner/host each executes on
  found: matrix job (runs on all 3 OSes): `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` — pwsh-safe (no shell metacharacters; all three proven green on windows in run 47033531920). The RELY-01 gate `run: '! grep …'` is the ONLY windows-executed step with POSIX-only syntax (`!` negation). musl-static job: ubuntu-latest only (bash default) — `sudo apt-get … && …` chain and `file … | grep -qE '…'` pipe are POSIX-fine there; no change needed.
  implication: fix scope = exactly one step; no speculative edits elsewhere
- timestamp: 2026-12-03T12:22:00+08:00
  checked: fix applied — added `shell: bash` to the RELY-01 step; run: text byte-identical (plan-locked line from 04-02-PLAN.md:159); YAML re-parsed (`steps in check: 7`)
  found: one added line `- shell: bash # pwsh …` above the unchanged run: line; git-bash on windows runners uses `bash --noprofile --norc -e -o pipefail` — the same template as Linux/macOS, so negation semantics (found → step 1/fail, clean → step 0/pass) are unchanged
  implication: minimal, semantics-preserving; the gate still fails the job exactly when a forbidden token enters src/relay.rs
- timestamp: 2026-12-03T12:24:00+08:00
  checked: local quality battery on the fixed tree (macOS host; ci.yml itself is not compiled, so the battery proves the tree is untouched/healthy, and the in-test self-scan covers the gate's substance)
  found: `cargo fmt --all -- --check` ✓; `cargo clippy --all-targets -- -D warnings` ✓; `cargo test --all-targets` ✓ — all 11 targets green, 85 passed / 0 failed (lib 24 ✓ incl. relay_stays_dumb, mux_m1 12 ✓, cli_surface 12 ✓, relay_m2 12 ✓, security_policy 5 ✓, spike 6 ✓, …); `cargo test --lib relay_stays_dumb` ✓ 1 passed. Fix committed as 419b040.
  implication: the change is CI-file-only; local green + CI-run-47033531920's green fmt/clippy/test steps mean the only delta anyone needs to re-judge is the gate step's shell — which is the fix itself
- timestamp: 2026-12-03T12:26:00+08:00
  checked: verification-trail decision — `gsd_run query verification.status` + 04-VERIFICATION.md covered_files
  found: `.github/workflows/ci.yml` is NOT in the phase-4 verifier's covered evidence set (plans/summaries, examples/spike.rs, src/*, tests/cli_surface.rs) → no digest drift, status stays `passed`; .planning/debug/ docs are likewise uncovered. The two prior CI-fix cycles set the precedent (e.g. f3de00c "verification decision — passed, no drift; CI authoritative").
  implication: decision = do NOT run stale-resume, do NOT touch 04-VERIFICATION.md; CI is the authoritative validator for workflow files — the proof of this fix is the next windows-latest run of the RELY-01 step

## Resolution

root_cause: "GitHub-hosted windows runners default bare `run:` steps to pwsh (PowerShell), not bash. The RELY-01 gate's `run:` line is POSIX shell syntax — statement-start `!` negating grep's exit status. pwsh has no such negation, so the step errors out and fails the whole matrix job; ubuntu/macOS runners default to bash where the line is correct, and the two earlier phase-4 windows runs never reached this step (they died at clippy, then at the stack-overflow tests), which is why the incompatibility surfaced only now."
fix: "added `shell: bash` to the one RELY-01 gate step in .github/workflows/ci.yml — the run: line kept byte-identical (plan-locked text). Git Bash on windows executes the standard `bash --noprofile --norc -e -o pipefail` template, identical to the other runners, so the gate's semantics (needle found → step fails; clean → passes) are unchanged."
verification: "YAML re-parse ✓; cargo fmt --check ✓; cargo clippy --all-targets -- -D warnings ✓; cargo test --all-targets ✓ 85/85 across 11 targets incl. the in-test `relay_stays_dumb` self-scan (gate substance). Windows pwsh behavior itself cannot be executed on this macOS host — stated honestly; the authoritative proof is the next windows-latest CI run of the gate step (CI is the validator for workflow files; 04-VERIFICATION.md untouched by decision)."
files_changed: [".github/workflows/ci.yml", ".planning/debug/resolved/windows-ci-grep-gate-pwsh.md", ".planning/debug/knowledge-base.md"]
