---
status: resolved
trigger: "CI run 47109947588 (operator's second phase-5 push): the earlier zig-PATH and netns fixes landed (netem_loss_flows_complete, nat_idle_silence_survives, guard PASSED), leaving two red jobs. (1) release-artifacts ubuntu/musl — `Install cargo-zigbuild 0.23.4` fails: `error: cannot install package cargo-zigbuild 0.23.4, it requires rustc 1.88 or newer, while the currently active rustc version is 1.85.1` + cargo's own hint `cargo-zigbuild 0.21.8 supports rustc 1.85` (exit 101). The repo pins rustc 1.85 (rust-toolchain.toml + SHA-pinned dtolnay action); zig 0.17.0 + cargo-zigbuild 0.23.4 are the locked validated pair (RESEARCH phase-1). (2) soak-chaos — only kill_9_peer_reconnects fails: ran 95 s, panicked at tests/soak_chaos.rs:267:13 `first flow (\"after-kill9\") never succeeded within 90s`; the leg's pre-kill phases worked, so the failure is AFTER the kill: no flow succeeds post-recovery within its 90 s budget."
created: 2026-12-03T21:35:00+08:00
updated: 2026-12-03T21:35:00+08:00
---

## Current Focus

hypothesis: "Two independent root causes, both Bohrbugs. (A) cargo-zigbuild 0.23.4's rust-version gate is REAL — the crate uses let-chains in expression position (`&& let …`, rust-lang/rust#53667, stabilized in 1.88), so rung-1 (--ignore-rust-version under 1.85) is impossible; fix by the sanctioned rung 2: version-pinned rustup 1.88.0 in that one step only, pins untouched. (B) remote::run() selects relay vs direct mode purely on --pair-code presence: the fixture's code-less remote respawn (RELY-03: persisted slot-2 statics answer KK) silently becomes a DIRECT-mode remote (noise responder, zero bytes first) over a relay dial; the relay's 10 s pairing-hello read times out and rejects every attempt (local repro showed `early eof` every 12.31 s = 10 s hello timeout + 300 ms frame + 2 s redial), so recovery never succeeds — a product defect in mode selection, not harness timing."
test: "A: `cargo +1.88.0 install cargo-zigbuild --version 0.23.4 --locked` built in 33 s and the binary prints `cargo-zigbuild 0.23.4`. B: root-free macOS replica of the leg reproduced the exact 90 s stall pre-fix; temp relay-side diagnostics (reverted after) proved remote2's presentations never reached the registry (`hello-timeout`, zero bytes) while the local's parks registered cleanly; post-fix replica passes 4/4 with recovery ~1.3 s after respawn."
expecting: "CI: the musl leg installs cargo-zigbuild under +1.88.0 then builds with the pinned 1.85 (rustup shim resolves rust-toolchain.toml) — zig on PATH via the fixed $GITHUB_PATH step; the soak leg's kill_9_peer_reconnects recovers within seconds of the respawn (budget 90 s stays generous; no constants touched). Local: full all-targets suite green, clippy -D warnings green, fmt clean, YAML re-parses."
next_action: "KB + resolved doc committed; report ahead count and CI authority notes to the lead (operator pushes)."

## Symptoms

expected: "musl leg installs the locked cargo-zigbuild 0.23.4 under the pinned 1.85 toolchain; the soak kill-9 leg restarts the remote without --pair-code and the persisted statics answer KK, reconnecting the tunnel well inside the 90 s budget."
actual: "(A) `cargo install cargo-zigbuild --version 0.23.4 --locked` fails: `error: cannot install package cargo-zigbuild 0.23.4, it requires rustc 1.88 or newer, while the currently active rustc version is 1.85.1` (exit 101). (B) kill_9_peer_reconnects ran 95 s and panicked at tests/soak_chaos.rs:267:13 — the first flow after the kill never succeeded within 90 s, while the pre-kill phases and the T6 listener-bind check passed."
errors: "`error: cannot install package cargo-zigbuild 0.23.4, it requires rustc 1.88 or newer, while the currently active rustc version is 1.85.1`; `cargo-zigbuild 0.21.8 supports rustc 1.85`; `thread 'kill_9_peer_reconnects' panicked at tests/soak_chaos.rs:267:13: first flow (\"after-kill9\") never succeeded within 90s`; local repro: `dial 127.0.0.1:<relay> failed: noise handshake … failed: early eof (redial in 2s)` every ~12.3 s + relay `pairing failed` + local `kk handshake … timed out`.
reproduction: "(A) 100 %: cargo-zigbuild 0.23.4 under rustc 1.85.1, even with --ignore-rust-version (9× E0658 across src/zig/*). (B) 100 % pre-fix, root-free on macOS: spawn relay/remote/local (spawned binaries), first flow OK, kill -9 the remote, respawn the remote WITHOUT --pair-code → after-kill9 flow stalls ≥90 s; the relay never pairs the respawn (its 22-byte hello never arrives; the direct-mode respawn writes nothing)."
started: "CI run 47109947588 (second operator push); the first push (47105750521) never reached these failures — the zig PATH bug and the soak harness bugs masked them."

## Eliminated

- hypothesis: "rung 1 works — --ignore-rust-version lets 0.23.4 build under 1.85"
  evidence: "local `cargo +1.85 install cargo-zigbuild --version 0.23.4 --locked --ignore-rust-version` → 9× `error[E0658]: \`let\` expressions in this position are unstable` (src/zig/mod.rs:212/330, cargo_env.rs:68/159/195/578, locate.rs:28/50) — let-chains (rust-lang/rust#53667) only stabilize in rustc 1.88. The rust-version gate reflects real code, not a metadata bump."
  timestamp: 2026-12-03T21:12:00+08:00
- hypothesis: "the local and remote derive different reconnect slot keys after the restart"
  evidence: "reconnect_slot_key sorts the two public keys (min/max) before hashing, so both ends hash identical bytes — relay_m2::reconnect_no_repair already asserts slot equality across slots 1/2 (CI-green); the local's parks and remote2's (fixed) presentations used the same slot key in the repro trace."
  timestamp: 2026-12-03T21:20:00+08:00
- hypothesis: "test-harness timing only — recovery needs longer than 90 s (SESSION_DEAD_AFTER 45 s + redial 2 s arithmetic)"
  evidence: "relay diagnostics (temporary, reverted) showed the respawn remote never entered registry.register() at all — its hello read timed out at 10 s with ZERO bytes every attempt, while the local's presents registered instantly: a misrouted mode, not slow arithmetic. Killing the splice propagates EOF/RST to the yamux drive within ~1 s, so the 45 s dead-after window never even applies on a hard kill."
  timestamp: 2026-12-03T21:25:00+08:00
- hypothesis: "relay zombie-park/consumed-hash liveness race is the primary leg cause"
  evidence: "a real (secondary) observation: the relay never reads parked sockets, so a timed-out parked slot stays a zombie and a late match against it fails, and the D-04-10 single-use consumed marker then rejects that hash for the 15 min TTL. But the reproduced leg failure was fully explained by the mode-selection bug: the remote's hello never reached register() at all (relay-side hello-timeout, zero bytes received). Left unfixed and documented — changing registry/single-use semantics would touch locked D-04-10 anti-abuse behavior beyond this task's scope."
  timestamp: 2026-12-03T21:30:00+08:00

## Evidence

- timestamp: 2026-12-03T21:12:00+08:00
  checked: local build matrix — cargo-zigbuild 0.23.4 with --ignore-rust-version under the repo's active 1.85 toolchain vs --locked under rustup 1.88.0
  found: 1.85 → 9× E0658 (real let-chain usage); 1.88 → clean 33 s build, binary prints `cargo-zigbuild 0.23.4` — rung 2 proven, zero new dependency surface, pins untouched
  implication: CI step = `rustup toolchain install 1.88.0 --profile minimal` + `cargo +1.88.0 install cargo-zigbuild --version 0.23.4 --locked`; the downstream `cargo zigbuild` steps keep 1.85 via rust-toolchain.toml resolution through the rustup shim
- timestamp: 2026-12-03T21:19:00+08:00
  checked: root-free macOS replica of kill_9_peer_reconnects (spawned binaries, same envs/payloads/budgets) + temporary relay-registry diagnostics (reverted afterwards)
  found: pre-fix stall reproduced exactly — relay log: the respawn's connections hit `hello-timeout` (zero bytes in 10 s) every 12.31 s while the local's presents park/splice normally; the respawn was speaking direct-mode noise (zero bytes first), never presenting the 22-byte pairing hello; the one hello write observed came from remote1 (code hash 2fd3)
  implication: remote::run()'s `direct = code.is_none()` misroutes a code-less restart into direct mode — the persisted slot-2 statics are never even loaded (product defect, verdict (b))
- timestamp: 2026-12-03T21:33:00+08:00
  checked: fixed tree — kill-9 replica ×4 (recovery 1.3 s after respawn, every run), cargo test --all-targets (all green), clippy -D warnings, fmt --check, relay_m2 13/13, soak guard 1 loud + 3 ignored, ci.yml re-parse (3 jobs, zig URL+sha256 and all action SHA pins byte-identical)
  found: all local gates pass; the ubuntu runner remains CI-authoritative for the musl leg and the real soak job (stated honestly — not runnable on this macOS host)
  implication: committed fixes f1a110b (ci) + 0160372 (05-04); the next CI run is the authoritative proof

## Resolution

root_cause: "(A) cargo-zigbuild 0.23.4 genuinely requires rustc 1.88 (let-chains, #53667) — the rust-version gate is real code, so rung 1 is impossible; the fix must build the pinned crate under a pinned 1.88 for that step only. (B) remote::run() selects relay vs direct mode purely on --pair-code presence: the soak leg's RELY-03 code-less remote respawn silently became a direct-mode remote (noise responder, zero bytes first) over a relay dial — the relay's 10 s pairing-hello read timed out and rejected every attempt (early eof every 12.31 s), so recovery never succeeded within 90 s; a product defect in mode selection, not harness timing."
fix: "(A) ci.yml musl step: `rustup toolchain install 1.88.0 --profile minimal` + `cargo +1.88.0 install cargo-zigbuild --version 0.23.4 --locked`, with the why commented per house style — toolchain tarballs are the same trust domain the dtolnay action already uses every run, the 0.23.4 + zig 0.17.0 lock and the 1.85 project pin stay byte-identical, and later `cargo zigbuild` steps still build on 1.85 (rustup shim + rust-toolchain.toml). (B) src/remote.rs: pub relay_mode(code, slot2-statics) selects the relay re-dial loop when a code is present OR the slot-2 bundle is Loaded/Corrupt; corrupt + code-less now fails loudly per attempt naming the remedy (rerun with --pair-code / remove the boundary file) instead of silently mis-dialing; new unit leg pins Missing/Loaded/Corrupt × code-presence selection and the remedy text. The soak fixture needed no change — its comment ('the persisted statics answer KK') is now literally true."
verification: "rung 2 proven locally (1.88 build + binary --version); kill-9 replica: pre-fix reproduces the exact 90 s stall, post-fix 4/4 PASS with ~1.3 s recovery; cargo test --all-targets all green (29 lib incl. the new regression, relay_m2 13/13, soak guard 1 loud + 3 ignored per D-05-13); clippy -D warnings; fmt --check; ci.yml re-parses, all pins unchanged. Ubuntu-runner legs (musl install/build, real soak) cannot execute on this macOS host — CI-authoritative, stated honestly."
files_changed: [".github/workflows/ci.yml", "src/remote.rs"]
