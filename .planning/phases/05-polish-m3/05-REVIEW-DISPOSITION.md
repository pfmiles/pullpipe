# Review Disposition — Phase 05

Source: 05-REVIEW.md (standard-depth first pass over `845f462..HEAD`:
blockers 3, warnings 0, infos 5 — no fix loop has run yet; every blocker is
open and forms the fix-loop entry below).

| ID | Severity | Disposition |
|----|----------|-------------|
| R-05-01 | BLOCKER | **open → fix** — `cargo fmt --all` (16 hunks, `tests/security_m3.rs`); restores the 3-OS `check` matrix's first step |
| R-05-02 | BLOCKER | **open → fix** — ci.yml:54 zig URL → canonical `zig-x86_64-linux-0.17.0.tar.xz` (sha256 pin stays; it matches the official index) |
| R-05-03 | BLOCKER | **open → fix** — netem leg: remote `--connect` → `10.66.0.2:{relay_port}` (or bind the relay on 0.0.0.0) so the leg can pair inside the netns |
| R-05-04 | INFO | **open (info)** — tighten or reword: assert the 0x00 frame/RST delivery, or soften SECURITY.md's "byte-identical on every arm" wording |
| R-05-05 | INFO | **open (info)** — add `timeout-minutes` to `release-artifacts` and `soak-chaos` |
| R-05-06 | INFO | **open (info)** — document/ensure the `pullpipe` group creation (`groupadd -r` or `useradd --user-group`) in the README + unit header |
| R-05-07 | INFO | **open (info)** — decide and record the intended audit-file mode; if 0600 is wanted, open with `0o600` (unix) or add it to the launchd story |
| R-05-08 | INFO | **open (info)** — align SECURITY.md T-05-07's "every logging call site in src/" with the gate's actual 4-module scope (or extend the gate to the other 7 modules) |

Triaged per code-review-disposition.md: three code/test/CI blockers route to
the fix loop in severity order (fmt → zig URL → netem address). The five
INFOs are non-blocking; none weaken the security posture proven by the
suites (the fix-honesty contract D-05-13 holds — the disruptive legs stay
CI-authoritative and nothing was skipped or renamed on the dev host).
Locked constants (HEARTBEAT 15 s/3, SESSION_DEAD_AFTER 45 s, READY_WAIT
1 s, REDIAL 2 s, Noise XXpsk0/KK, 65535 u16-BE frames, blake2b-256→16 B
relay match, snow/argon2/rand/serde_json pins, MSVC /STACK) and the
never-clobber statics contract were all verified untouched by this phase.
