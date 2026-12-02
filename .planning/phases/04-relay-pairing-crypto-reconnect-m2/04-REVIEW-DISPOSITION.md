# Review Disposition — Phase 04

Source: 04-REVIEW.md (converged after the --fix --auto loop: blockers 0,
warnings 2 fixed, infos 1 acknowledged, open 0, status clean).

| ID | Severity | Disposition |
|----|----------|-------------|
| R-04-01 | BLOCKER | **fixed** — sub-tag frame rejection landed + unit-pinned (`cdd9d96`) |
| R-04-02 | WARNING | **fixed** — `keys::probe_statics` splits corrupt-vs-missing on the never-clobber boundary; one-shot actionable WARN per process run (`rm <secret>` remedy); save suppressed on the corrupt path; ephemeral first-contact mode keeps serving; unit legs pin probe + AlreadyExists contract + one-shot gate (`75e5c68`) |
| R-04-03 | INFO | **acknowledged** — bounded linear scan is the deliberate dumb-registry trade; relay not restructured, no indexing added. |
| R-04-04 | WARNING | **fixed** — remote slot-2 wiring of the same machinery: distinct probe, ephemeral serving instead of the per-cycle save-failure bail (tunnel no longer blacked out), one-shot `rm <path>` WARN in `relay_redial_loop`; unit leg pins the slot-2 notice (`d70604a`) |

Triaged per code-review-disposition.md: three findings code-fixed (one blocker,
two warnings), one non-blocking acknowledged by explicit design decision —
nothing left open; the never-clobber create_new contract, RELY-03/KK
semantics for the healthy path, and all locked constants (HEARTBEAT/MISSES/
DEAD/REDIAL/Noise pattern + dep pins) were verified untouched.
