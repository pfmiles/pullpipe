---
schema_version: 1
open_count: 0
waived_count: 0
fixed_count: 7
total_count: 7
last_updated: 2026-12-02T09:57:26.923Z
---

# Broken Windows Ledger

> Cross-phase defect register. With `workflow.windows_enforce` enabled, `/gsd-ship` blocks while `open_count > 0`.
> Waive with `gsd-tools windows waive <id> "<reason>"` (reason required).
> Mark fixed with `gsd-tools windows fixed <id>`.

| id | phase | kind | file | line | description | status | reason | recorded_at | resolved_at |
|----|-------|------|------|------|-------------|--------|--------|-------------|-------------|
| 1 | 01 | deviation | tests/ |  | Spawn-based test suites (cli_surface/security_policy) locally SIGKILLed by host security supervisor; CI (plan 01-03) is the definitive run | fixed |  | 2026-10-21T16:12:42.602Z | 2026-12-02T09:57:25.980Z |
| 2 | 02 | unrun-verify | tests/direct_m0.rs | 1 | echo_pipe/production_client_routing could not run locally (dev-host Xcode license link block); 3-OS CI authoritative | fixed |  | 2026-10-26T08:04:09.592Z | 2026-12-02T09:57:26.151Z |
| 3 | 02 | unrun-verify | tests/pump_m0.rs | 1 | t1_halfclose/t2_fin_vs_rst/hello_roundtrip/nodelay_helper could not run locally (dev-host Xcode license link block); 3-OS CI authoritative | fixed |  | 2026-10-26T08:04:09.800Z | 2026-12-02T09:57:26.311Z |
| 4 | 02 | unrun-verify | src/cli.rs | 115 | task-2 binary gates unrun: remote --help naming --dial-timeout/[default: 10] and --dial-timeout abc/-1 exit-2 spawn checks need a fresh binary, but the dev-host Xcode license blocks linking (cc exit 69); the stale Oct-21 binary cannot exercise the new surface (its exit-2 was an unknown-argument rejection, disqualified); 3-OS CI authoritative | fixed |  | 2026-10-26T08:29:25.945Z | 2026-12-02T09:57:26.462Z |
| 5 | 02 | unrun-verify | tests/cli_surface.rs | 1 | help_per_role/dial_timeout_parse/dial_timeout_binding could not run locally: dev-host Xcode license blocks linking every test binary (cc exit 69), same block as WINDOWS entries 2-3; EXAMPLE-LOCKSTEP-OK grep passes locally; spawn suite 3-OS CI authoritative | fixed |  | 2026-10-26T08:30:32.148Z | 2026-12-02T09:57:26.628Z |
| 6 | 02 | unrun-verify | tests/direct_m0.rs |  | Task 1 verifies (dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready) attempted but could not run: dev-host cc refuses fresh links (Xcode license, exit 69); 3-OS CI authoritative per the locked local-red/CI-green contract | fixed |  | 2026-10-26T08:46:30.631Z | 2026-12-02T09:57:26.777Z |
| 7 | 02 | unrun-verify | tests/direct_m0.rs |  | Task 2 verifies (remote_only_resolution, dial_timeout_applies) attempted but could not run: dev-host cc refuses fresh links (Xcode license, exit 69); 3-OS CI authoritative per the locked local-red/CI-green contract | fixed |  | 2026-10-26T08:46:30.817Z | 2026-12-02T09:57:26.923Z |

````json
[
  {
    "id": 1,
    "kind": "deviation",
    "phase": "01",
    "file": "tests/",
    "line": null,
    "description": "Spawn-based test suites (cli_surface/security_policy) locally SIGKILLed by host security supervisor; CI (plan 01-03) is the definitive run",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-21T16:12:42.602Z",
    "resolved_at": "2026-12-02T09:57:25.980Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 2,
    "kind": "unrun-verify",
    "phase": "02",
    "file": "tests/direct_m0.rs",
    "line": 1,
    "description": "echo_pipe/production_client_routing could not run locally (dev-host Xcode license link block); 3-OS CI authoritative",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T08:04:09.592Z",
    "resolved_at": "2026-12-02T09:57:26.151Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 3,
    "kind": "unrun-verify",
    "phase": "02",
    "file": "tests/pump_m0.rs",
    "line": 1,
    "description": "t1_halfclose/t2_fin_vs_rst/hello_roundtrip/nodelay_helper could not run locally (dev-host Xcode license link block); 3-OS CI authoritative",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T08:04:09.800Z",
    "resolved_at": "2026-12-02T09:57:26.311Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 4,
    "kind": "unrun-verify",
    "phase": "02",
    "file": "src/cli.rs",
    "line": 115,
    "description": "task-2 binary gates unrun: remote --help naming --dial-timeout/[default: 10] and --dial-timeout abc/-1 exit-2 spawn checks need a fresh binary, but the dev-host Xcode license blocks linking (cc exit 69); the stale Oct-21 binary cannot exercise the new surface (its exit-2 was an unknown-argument rejection, disqualified); 3-OS CI authoritative",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T08:29:25.945Z",
    "resolved_at": "2026-12-02T09:57:26.462Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 5,
    "kind": "unrun-verify",
    "phase": "02",
    "file": "tests/cli_surface.rs",
    "line": 1,
    "description": "help_per_role/dial_timeout_parse/dial_timeout_binding could not run locally: dev-host Xcode license blocks linking every test binary (cc exit 69), same block as WINDOWS entries 2-3; EXAMPLE-LOCKSTEP-OK grep passes locally; spawn suite 3-OS CI authoritative",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T08:30:32.148Z",
    "resolved_at": "2026-12-02T09:57:26.628Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 6,
    "kind": "unrun-verify",
    "phase": "02",
    "file": "tests/direct_m0.rs",
    "line": null,
    "description": "Task 1 verifies (dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready) attempted but could not run: dev-host cc refuses fresh links (Xcode license, exit 69); 3-OS CI authoritative per the locked local-red/CI-green contract",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T08:46:30.631Z",
    "resolved_at": "2026-12-02T09:57:26.777Z",
    "milestone": "v0.1.0"
  },
  {
    "id": 7,
    "kind": "unrun-verify",
    "phase": "02",
    "file": "tests/direct_m0.rs",
    "line": null,
    "description": "Task 2 verifies (remote_only_resolution, dial_timeout_applies) attempted but could not run: dev-host cc refuses fresh links (Xcode license, exit 69); 3-OS CI authoritative per the locked local-red/CI-green contract",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-10-26T08:46:30.817Z",
    "resolved_at": "2026-12-02T09:57:26.923Z",
    "milestone": "v0.1.0"
  }
]
````
