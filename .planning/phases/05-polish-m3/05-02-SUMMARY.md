---
phase: 05-polish-m3
plan: 02
subsystem: infra
tags: [systemd, launchd, deploy, ops-02, hardening, unprivileged]

requires:
  - phase: "05-01"
    provides: "the --audit-file/--no-audit flag surface the unit hardening story composes with"
provides:
  - deploy/pullpipe-remote@.service (systemd unit template, unprivileged + restart hardening)
  - deploy/com.pullpipe.remote.plist (launchd LaunchAgent template, per-user + KeepAlive)
  - portable packaging contract test (deploy_templates) + README Deployment section
affects: [release-artifacts, security-review]

actuals:
  tokens: 5000
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns: [text-artifact contract test (include_str!), machine-checked directive inventory, operator-edit comment headers]

key-files:
  created: [deploy/pullpipe-remote@.service, deploy/com.pullpipe.remote.plist, tests/deploy_templates.rs]
  modified: [README.md]

key-decisions:
  - "systemd unit runs as the dedicated unprivileged User=pullpipe with XDG dirs rebound into the StateDirectory, so key/statics/audit writes work under ProtectHome=read-only (D-05-06)"
  - "--pair-code rides ExecStart/ProgramArguments for first contact; the template comments document dropping it after the statics persist (KK reconnects, RELY-03)"
  - "launchd template is a per-user LaunchAgent only — unprivileged by construction; no root/system variant shipped (D-05-06)"

patterns-established:
  - "Packaging contracts are text-artifact contracts: a portable Rust test asserts the full required-directive inventory, and CI adds systemd-analyze/plutil lints (D-05-07)"

requirements-completed: [OPS-02]

coverage:
  - id: D1
    description: "systemd unit template with unprivileged user and restart hardening"
    requirement: OPS-02
    verification:
      - kind: unit
        ref: "tests/deploy_templates.rs#service_unit_exists_with_required_directives"
        status: pass
    human_judgment: false
  - id: D2
    description: "launchd plist template with per-user KeepAlive restart"
    verification:
      - kind: unit
        ref: "tests/deploy_templates.rs#plist_exists_with_required_keys"
        status: pass
      - kind: other
        ref: "plutil -lint deploy/com.pullpipe.remote.plist"
        status: pass
    human_judgment: false
  - id: D3
    description: "README documents the unprivileged deployment story"
    verification:
      - kind: other
        ref: "grep '^## Deployment' README.md (==1) && grep 'deploy/' README.md (==3)"
        status: pass
    human_judgment: false

# Metrics
duration: 19min
completed: 2026-12-03
status: complete
---

# Phase 5 Plan 2 (05-02): systemd + launchd Deploy Templates Summary

**Unprivileged deployment story for the remote agent: a systemd unit template with restart hardening and a per-user launchd LaunchAgent, machine-verified by a portable directive-inventory contract test and the README Deployment section**

## Performance

- **Duration:** 19 min
- **Started:** 2026-12-03T07:32:00Z
- **Completed:** 2026-12-03T07:51:00Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- `deploy/pullpipe-remote@.service`: `User=pullpipe`/`Group=pullpipe`, `StateDirectory=pullpipe`, XDG rebound into the state dir, the full hardening set (NoNewPrivileges/PrivateTmp/ProtectSystem=strict/ProtectHome=read-only/RestrictSUIDSGID/LockPersonality/MemoryDenyWriteExecute/SystemCallArchitectures=native/UMask=0077), `Restart=on-failure` + `RestartSec=5`, network-online ordering, operator-edit headers
- `deploy/com.pullpipe.remote.plist`: Label/ProgramArguments (relay + one-time pair-code), RunAtLoad, KeepAlive {SuccessfulExit=false}, ThrottleInterval 10, ProcessType Background, WorkingDirectory + stdout/stderr log paths, install/uninstall comments
- `tests/deploy_templates.rs` 2/2 + `plutil -lint` OK — the directive inventory is a machine gate
- README `## Deployment` section: useradd + copy + enable recipes, per-user facts, the audit-path interplay; OPS-02 marked Complete in REQUIREMENTS.md

## Task Commits

1. **Task 1: templates + contract test** - `f47bd6e` (feat(05-02))
2. **Task 2: README Deployment section** - `77c7d05` (docs(05-02))

**Plan metadata:** committed with this SUMMARY.

## Files Created/Modified
- `deploy/pullpipe-remote@.service` - systemd unit template
- `deploy/com.pullpipe.remote.plist` - launchd LaunchAgent template
- `tests/deploy_templates.rs` - required-directive contract test
- `README.md` - Deployment section

## Decisions Made
Per frontmatter key-decisions: the unit's privilege posture and XDG rebinding; first-contact pair-code placement; launchd per-user-only. The template gates them verbatim.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Gate shape] the plan's plist grep gate anchored `^` against indented XML keys**
- **Found during:** Task 1 acceptance verify
- **Issue:** `grep -cE '^(...|KeepAlive|ProgramArguments)'` on the plist matches 0 lines (keys are indented inside `<key>` tags) — the gate would always fail
- **Fix:** the plist gate ran without anchors (`KeepAlive|ProgramArguments|SuccessfulExit` → 3) and the contract test carries the inventory as the durable gate; the intent (directive removal must fail) holds
- **Files modified:** none (verification command correction only)
- **Verification:** 3 matches; deploy_templates 2/2; plutil OK
- **Committed in:** n/a (command-only correction, recorded here)

**Total deviations:** 1 auto-fixed (1 gate shape)
**Impact on plan:** zero scope change.

## Issues Encountered
None. systemd-analyze verify cannot run on this macOS host — it is wired into the ubuntu CI job in plan 05-03 and recorded there as CI-authoritative (D-05-07).

## User Setup Required

None - the templates document operator steps (useradd/copy/edit) inline; no external service configuration required.

## Next Phase Readiness
- ready for plan 05-03 (CI rework consumes the template paths for systemd-analyze/plutil steps)

---
*Phase: 05-polish-m3*
*Completed: 2026-12-03*
