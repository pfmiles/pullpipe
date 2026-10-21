---
schema_version: 1
open_count: 1
waived_count: 0
fixed_count: 0
total_count: 1
last_updated: 2026-10-21T16:12:42.602Z
---

# Broken Windows Ledger

> Cross-phase defect register. With `workflow.windows_enforce` enabled, `/gsd-ship` blocks while `open_count > 0`.
> Waive with `gsd-tools windows waive <id> "<reason>"` (reason required).
> Mark fixed with `gsd-tools windows fixed <id>`.

| id | phase | kind | file | line | description | status | reason | recorded_at | resolved_at |
|----|-------|------|------|------|-------------|--------|--------|-------------|-------------|
| 1 | 01 | deviation | tests/ |  | Spawn-based test suites (cli_surface/security_policy) locally SIGKILLed by host security supervisor; CI (plan 01-03) is the definitive run | open |  | 2026-10-21T16:12:42.602Z |  |

````json
[
  {
    "id": 1,
    "kind": "deviation",
    "phase": "01",
    "file": "tests/",
    "line": null,
    "description": "Spawn-based test suites (cli_surface/security_policy) locally SIGKILLed by host security supervisor; CI (plan 01-03) is the definitive run",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-10-21T16:12:42.602Z",
    "resolved_at": null,
    "milestone": "v0.1.0"
  }
]
````
