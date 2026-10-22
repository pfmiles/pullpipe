---
status: testing
phase: 01-scaffolding-toolchain
source: [01-VERIFICATION.md]
started: 2026-10-22T03:56:28.202Z
updated: 2026-10-22T03:56:28.202Z
---

## Current Test

number: 1
name: GitHub Actions first push — 3-OS CI green
expected: |
  Push main to origin (git@github.com:pfmiles/pullpipe.git) and open the Actions run for
  .github/workflows/ci.yml: the 3-OS `check` matrix (fmt --check → clippy -D warnings →
  cargo test --all-targets on ubuntu / macos / windows) and the `musl-static` ubuntu job
  (its `file … | grep -q 'statically linked'` gate) must all be green. This closes the
  user-approved local-red/CI-green limitation (01-02-SUMMARY ## Environment Limitations).
awaiting: user response

## Tests

### 1. GitHub Actions first push — 3-OS CI green
expected: |
  The CI run triggered by the first push to github.com:pfmiles/pullpipe is green:
  all three OS legs of the check matrix pass, and the musl-static job's
  `file | grep 'statically linked'` assertion passes — proving the spawn-based test suites
  (cli_surface, security_policy) pass on clean CI runners and the musl release binary stays statically linked.
result: [pending]

## Summary

total: 1
passed: 0
issues: 0
pending: 1
skipped: 0
blocked: 0

## Gaps