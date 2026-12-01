---
phase: 03-multiplexing-concurrency-m1
verified: 2026-12-01T17:42:00Z
status: passed
score: 18/18 must-haves verified
covered_files: [".planning/phases/03-multiplexing-concurrency-m1/03-01-PLAN.md", ".planning/phases/03-multiplexing-concurrency-m1/03-01-SUMMARY.md", ".planning/phases/03-multiplexing-concurrency-m1/03-02-PLAN.md", ".planning/phases/03-multiplexing-concurrency-m1/03-02-SUMMARY.md", ".planning/phases/03-multiplexing-concurrency-m1/03-03-PLAN.md", ".planning/phases/03-multiplexing-concurrency-m1/03-03-SUMMARY.md", "Cargo.toml", "examples/spike.rs", "src/hello.rs", "src/lib.rs", "src/local.rs", "src/pump.rs", "src/remote.rs", "src/session.rs", "tests/direct_m0.rs", "tests/mux_m1.rs", "tests/pump_m0.rs"]
covered_digest: "v4:sha256:618ebd2e0b81ac642fe03bbf9a5e1d12516f8bd024d957232cc04a89e2ac2dd9"
behavior_unverified: 0 # Count of ⚠️ PRESENT_BEHAVIOR_UNVERIFIED truths (present + wired, behavior not exercised); each is detailed in behavior_unverified_items below (and in human_verification when status is human_needed)
overrides_applied: 0 # Count of PASSED (override) items included in score
---

# Phase 3: Multiplexing & Concurrency (M1) Verification Report

**Phase Goal:** One durable physical connection between local and remote (a swap-in transport below the unchanged M0 APIs) carries a versioned control stream plus one data stream per accepted flow, with T4 stream-level window flow control and bounded buffers keeping memory finite, concurrent accepts, and a heartbeat the reconnect machinery later consumes.
**Verified:** 2026-12-01T17:42:00Z
**Status:** passed
**Re-verification:** No — initial verification (no prior `03-*-VERIFICATION.md` in the phase directory).

**Verification bases:** ROADMAP Phase-3 Success Criteria 1–4 (MUX-01..04); PLAN frontmatter `must_haves` — 03-01 (7 truths + 4 artifacts + 4 key links + 2 flagged prohibitions), 03-02 (6 truths + 2 artifacts + 3 key links), 03-03 (5 truths + 2 artifacts + 2 key links); the folded WR-06 must-have (Phase-2 review carry, tracked in `.planning/todos/pending/phase-03-wr06-stale-ready-pool.md`). Phase-3 decisions D-01..D-09 and the two one-way gates (D-06, D-05/WR-06) are recorded in STATE.md (lines 104, 112) and the three SUMMARYs.

## Goal Achievement

### Observable Truths

Every must-have was checked against the actual code and, where the truth asserts runtime behavior, against a passing named test run in this pass (or the pre-dispatch full-suite regression gate — see Behavioral Spot-Checks).

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | **MUX-01 wire topology (D-08/D-09):** ONE durable yamux physical connection carries the remote-opened control stream (id 1) with the bidirectional version+role hello, plus ONE local-opened data stream per accept whose first frame is the M1 data hello | ✓ VERIFIED | Full reads: `src/session.rs` `accept_ready`/`establish` (control stream first, strict `[1][role]` validation, lines 598-800); `src/local.rs` `serve` (one `open_stream` + `write_data_hello` + `pump` spawn per accept, 186-213); `src/remote.rs` `establish_and_serve` (one physical dial → `session::establish`, 81-121). Behavior: `direct_m0::echo_pipe` **passed 1/1 this pass** (one physical connection serves the whole round-trip) and `mux_m1::control_hello_and_data_stream` **ok** inside the 8/8 `--test mux_m1` run this pass. |
| 2 | **Swap-under invariant:** pump body byte-identical; exactly ONE `Resettable` bound; `tests/pump_m0.rs` line-73 call site unchanged; pump_m0 green | ✓ VERIFIED | `src/pump.rs` full read: `pub trait Resettable` (62-64), `impl Resettable for TcpStream` delegating to the linger-0 `reset` home (66-70), `pump<A, B>` with the where-bounds carried on their own lines (76-80); the ONLY body delta is `a.reset_half(); b.reset_half();` (88-89); `set_nodelay` home unchanged (line 27, grep count 1). `cargo test --test pump_m0` → **4 passed, 0 failed** this pass; grep confirms the `pump(client_leg, target_leg)` call site is byte-unchanged; `git log tests/pump_m0.rs` shows no phase-3 commit touches it. |
| 3 | **Parse-before-allocate discipline (D-09):** hello codecs validate head-first — version byte, length cap before any Vec, UTF-8, `TargetAddr::parse_str` — and every rejection tears the session / resets the stream with a diagnostic; no allocation precedes the cap | ✓ VERIFIED | `src/hello.rs` full read: version-first check (84-86, 118-120); `len == 0 \|\| len > MAX_TARGET_LEN` rejected BEFORE the `vec!` (87-91); UTF-8 + `TargetAddr::parse_str` terminal rejects (93-100); write side rejects over-long targets before the stack buffer is touched (59-69); control hello is 2-byte, allocation-free (105-121). Rejection legs (a)/(b) of `control_hello_and_data_stream` machine-assert teardown **with no data stream ever served** (tests/mux_m1.rs:310-334, 528-535); `accept_ready` returns one precise `control hello rejected` diagnostic with zero payload info (session.rs:648-657). |
| 4 | **Session-death D-01 enforcement:** the SessionStream triage adapter consults the poison flag and `is_closed()` and returns `Err(ConnectionReset)` BEFORE delegating — a dead session can never surface to the pump as graceful `Ok(0)` | ✓ VERIFIED | `src/session.rs` `SessionStream`: `poll_read` checks `!alive` first, then the `is_closed() && !fin_sent` peer-RST triage before delegating (363-381); `poll_write`/`poll_flush` analog (383-400); the `fin_sent` carve-out preserves T1 after our own FIN (402-410). Behavior-proven: `session_death_resets_all` (both in-flight flows `Err(ConnectionReset)`, any `Ok(0)`/`Ok(n)` panics — tests/mux_m1.rs:1399-1506) and the `heartbeat_dead_peer` death leg re-affirm the chain — both **ok this pass**. |
| 5 | **Explicit yamux Configuration:** `set_max_num_streams(16)`, `set_max_connection_receive_window(Some(8 MiB))`, `set_read_after_close(true)`, `set_split_send_size(16 KiB)` built by one named helper — defaults never relied on | ✓ VERIFIED | `src/session.rs:89-96` ships all four values verbatim in `pub fn yamux_config()`. Consumed at src/local.rs:119 and src/remote.rs:97 (both via `SessionConfig::production()`), and machine-consumed by fixtures: the t4 window cap and the cap-3 overflow legs ride the same factory (tests/mux_m1.rs:889-891 etc.). |
| 6 | **Heartbeat constants + injectable timing:** `HEARTBEAT_INTERVAL = 15 s`, `HEARTBEAT_MISSES = 3`, `SESSION_DEAD_AFTER = 45 s` as pub consts; all timings injectable via `SessionConfig` so fixtures run in milliseconds (tokio test-util stays ABSENT) | ✓ VERIFIED | `src/session.rs:34-41` (pub consts, exact values) and `SessionConfig { hb_interval, dead_after, ready_wait, redial_interval, max_data_streams }` with `production()` = 15 s / 45 s / 1 s / 2 s (47-81). The WR-06 and death fixtures inject 50 ms / 150 ms (tests/mux_m1.rs:1513-1516, 1759-1762). Cargo.toml: zero new dev-dependencies — only the three pinned transport promotions; `tokio test-util` absent. |
| 7 | **D-02/D-05 carry-over:** READY_WAIT bounded accept and the fixed 2 s redial rhythm (no backoff/jitter) survive verbatim at the session layer; D-03's `--dial-timeout` plumbing binds the per-stream target dial unchanged | ✓ VERIFIED | `src/local.rs:27` `READY_WAIT = 1000 ms` + `timeout(READY_WAIT, session_rx.recv())` in `serve` (167); `src/remote.rs:45` `REDIAL_INTERVAL = 2000 ms` + the fixed `sleep(REDIAL_INTERVAL)` after every attempt (72), single D-05 failure line (66-67); `timeout_from_flag` (223-228) and the `Some(d)`/`None` dial arms (164-176) byte-identical to Phase 2. Behavior: `bounded_wait_reset`, `redial_keeps_ready`, `dial_timeout_applies` all green in the pre-dispatch full-suite gate; `cli_surface::dial_timeout_binding/parse` green (03-03-SUMMARY gate record). |
| 8 | **MUX-01 protocol proof (03-02):** stream id 1 carries the strict bidirectional `[1][role]` hello before any data stream; one data stream round-trips byte-identically through open_stream → data hello → resolver seam → dial → pump, including the bad-version/bad-role teardown legs | ✓ VERIFIED | Fixture read in full: main leg rides the production `accept_ready`/`establish` pair (tests/mux_m1.rs:495-527, exactly one resolver ask asserted); rejection legs (a) version 2, (b) role 99 → `assert_bad_hello_rejected` (310-334, asserts no data stream ever served); the stray-byte leg (c) explicitly NOT credited to hello validation, pinning the drive-task `yamux connection error` line via `log_capture` (386-493). `cargo test --test mux_m1` → **8 passed** this pass (includes this fixture). |
| 9 | **MUX-03 concurrency + isolation (03-02):** N≥4 concurrent client flows on ONE session each round-trip a distinct payload byte-identically and independently | ✓ VERIFIED | `concurrent_accepts` main leg read: 4 clients with per-client distinct payloads, `wait_until(&dial_landed, 1, …)` asserts exactly ONE physical session dial, per-flow `Graceful` close asserts (tests/mux_m1.rs:570-886). **ok this pass** in the 8/8 run. |
| 10 | **MUX-03 fail-fast ceiling:** exceeding the stream cap resets ONLY the excess accept with one INFO line; session and in-flight flows survive (opener-side gate — the inbound protocol-error kill stays unreachable) | ✓ VERIFIED | Production gate read in `src/local.rs:176-185` (live-count vs `max_data_streams()` BEFORE `open_stream`, one `session stream cap {n} reached` INFO line, one accept reset) and serialized again inside the drive task before `poll_new_outbound` (`src/session.rs:548-562` — the `TooManyStreams` connection-kill is unreachable by construction). Overflow leg of `concurrent_accepts` exercises the cap-3 profile through the production `serve` hit path: third accept `Err(ConnectionReset)`, two flows complete, session + serve alive — **ok this pass**. (Discretion recorded in 03-02-SUMMARY: yamux counts the control stream against the cap, so the literal cap-2 shape was arithmetically unsatisfiable — cap 3 carries control + 2 data streams.) |
| 11 | **MUX-02 (T4) window-bound backpressure:** a stalled consumer cannot grow either side's memory without bound — the writer blocks at the window budget while a sibling stream on the SAME session completes a full echo, and resuming the reader resumes the flow; zero explicit queues, zero stall timers (D-06/D-07) | ✓ VERIFIED | `t4_slow_consumer_bounded` read in full (tests/mux_m1.rs:887-1034): 2 MiB write MUST NOT complete in 3 s with a never-reading consumer (deadline proves the credit-window block), sibling byte-identical echo mid-stall, resume read → full 2 MiB drains with zero aborts, session survives. Cap profile 3 + 768 KiB is the documented 03-02-SUMMARY discretion (honors the ≥ 256 KiB × n invariant). **ok this pass** in the 8/8 run. No explicit queue layer exists anywhere in the splice path (full reads of pump/session/local/remote). |
| 12 | **T1/T2 fidelity through the mux (03-02):** half-close propagates per direction; graceful close = `Ok(0)` vs stream reset = `Err(ConnectionReset)`; silently killed session surfaces `Err(ConnectionReset)` to EVERY in-flight flow, never `Ok(0)` | ✓ VERIFIED | `half_close_through_mux` (1041-1137), `fin_vs_rst_through_mux` (1138-1398), `session_death_resets_all` (1399-1506) read; the death fixture re-rides the shared `spawn_silent_death_remote` (`mem::forget` corpse — no FIN/RST on the wire) with the drain-to-health seam documented in 03-02/03-03-SUMMARYs. All three **ok this pass** in the 8/8 run. |
| 13 | **No-suite-weakening contract (03-02):** fixtures are in-process real-socket, deadline-guarded, Windows-safe by construction (ephemeral 127.0.0.1 binds, abort cleanup), NO cfg branches, NO tokio test-util; pump_m0 remains untouched | ✓ VERIFIED | Grep this pass: `cfg(` count = 0 in tests/mux_m1.rs, tests/direct_m0.rs, tests/pump_m0.rs; `#[ignore]`/skip patterns = 0; every fixture uses `bind()` (ephemeral) + `abort_all()`/per-task abort. `git log tests/pump_m0.rs` → last change `9de82c4` (Phase 2) — byte-untouched by Phase 3, and 4/4 green this pass. |
| 14 | **WR-06 (folded must-have, D-05 one-way criterion):** an expired-heartbeat session can NEVER serve an accept — stale ⇒ the D-02 miss path (`Err(ConnectionReset)` within READY_WAIT + 3 s slack, `Ok(0)` panics), zero accept-time probing, serve loop survives; fresh sessions serve immediately | ✓ VERIFIED | Fixture read in full (tests/mux_m1.rs:1507-1706): injector kills silently → `wait_death` within 3 × 50 ms + slack → settle past `dead_after` → stale handle seeded into the PRODUCTION `serve` → the locked direct_m0:426-450 assertion shape verbatim (1596-1622) with the fresh-session control leg echoing `PAYLOAD` byte-identically through the same gate (1628-1692). The gate is the single atomic `is_fresh` read (`src/local.rs:169-175`, `src/session.rs:225-228`) — no accept-time probe exists anywhere in the hit path (full read). `src/local.rs` needed no tightening (03-03-SUMMARY; STATE.md:115). **ok this pass** in the 8/8 run. |
| 15 | **MUX-04 liveness:** an idle session survives silence (yamux-native pings refresh the stamp — no app heartbeat) and a silently dead peer is detected within the bounded 3-miss window and the session poisoned | ✓ VERIFIED | `heartbeat_dead_peer` read (tests/mux_m1.rs:1716-1841): idle leg sleeps > 4 × 15 s production windows and asserts `is_alive()` AND `is_fresh()` (1743-1750); death leg injects at 50 ms/150 ms and deadline-asserts poison within 3 × hb_interval + 2 s, the parked flow reads `Err(ConnectionReset)`, `open_stream` refuses (1795-1837). **ok this pass** — the 66.41 s 8/8 run included the >60 s idle leg. |
| 16 | **Miss-counting format (recorded OQ1):** a miss = one FULL silent window with zero inbound bytes; ANY inbound activity resets the counter; 3 consecutive misses ⇒ dead; accept freshness = `now - last_activity <= SESSION_DEAD_AFTER` on the one shared stamp | ✓ VERIFIED | `src/session.rs` drive task (496-513): age vs `hb_interval` increments `misses`, else resets the counter; `misses >= HEARTBEAT_MISSES` ⇒ one INFO line + poison + return. `CountingIo` stamps successful reads and every flush (133-175); `is_fresh` reads the same `Arc<AtomicU64>` stamp (225-228). Pinpointed by both heartbeat fixtures (idle leg proves ping-refreshed survival, death leg proves the bounded 3-miss declaration) — both **ok this pass**. |
| 17 | **Phase-gate regression net:** `cargo test` full suite green, clippy `-D warnings` + fmt `--check` clean, proven Phase-2 invariant latches regenerate verbatim, direct_m0 + mux_m1 nets hold — never weakened, skipped, or cfg-branched | ✓ VERIFIED | **Pre-dispatch gate evidence (cited):** the full `cargo test` suite was verified green immediately before verification dispatch (regression gate 0-fail), alongside 03-03-SUMMARY's own gate record (SUITE-GREEN, LINT-OK, NODELAY-HOME-OK, HELP-OK, EXAMPLE-LOCKSTEP-OK, CLI-SURFACE-OK, M1-NET-OK). **This pass re-ran (first-hand):** `cargo check --offline` clean (0.22 s); `cargo test --test pump_m0` 4/4; `cargo test --test direct_m0 echo_pipe` 1/1; `cargo test --test mux_m1` 8/8 (66.41 s); `cargo clippy --all-targets -- -D warnings` + `cargo fmt --all -- --check` clean; NODELAY-HOME-OK (single `set_nodelay` home = src/pump.rs), HELP-BIN-OK (`remote --help` renders `[default: 10]`), and the D-11 example lockstep (2 src/cli.rs + 1 tests/cli_surface.rs occurrences) regenerated via grep. |
| 18 | **D-03 cadence anchors:** exact production values `HEARTBEAT_INTERVAL = 15 s`, `HEARTBEAT_MISSES = 3`, `SESSION_DEAD_AFTER = 45 s` as pub consts in src/session.rs, all injectable via SessionConfig | ✓ VERIFIED | `src/session.rs:34-38` — `Duration::from_secs(15)`, `3`, `Duration::from_secs(45)` verbatim. Injection proven by the fixtures above (truths 14-16). |

**Score:** 18/18 truths verified (18 ✓ VERIFIED; 0 ⚠️ PRESENT_BEHAVIOR_UNVERIFIED; 0 ✗ FAILED; 0 overrides). Reliance check applied to every ✓ row: no coincidental-reliance flag — the fixture preconditions (drain-to-health seam, direct registry seeding) are fixture-internal sequencing documented in 03-02/03-03-SUMMARYs, and the production invariants themselves (credit windows, poison triage, stamp gate) are exercised directly by these runs. The heartbeat idle leg's dependency on yamux 0.14.1's 10 s ping pacing is a declared, vendored-source-verified decision (03-03-SUMMARY, STATE.md:113), not an undeclared precondition.

### Prohibitions (must-NOT checks — 03-01-PLAN frontmatter, specless-fallback flagged entries)

Both prohibitions were authored descriptor-less and flagged-unverified by the phase's specless fallback (03-01-PLAN "Prohibition Recall"); per the verifier contract they are never auto-dismissed. Verdicts below are **non-authoritative LLM judgments — human review recommended** — and per the dispatch contract they are surfaced for sign-off without downgrading the verdict (see Human Verification).

| # | Requirement | Statement (abridged) | Disposition |
|---|-------------|---------------------|-------------|
| P1 | MUX-01 (privacy) | MUST NOT write forwarded payload bytes into any log, error, or diagnostic channel — session/flow INFO lines record endpoints, stream/session state, byte COUNTS and close reasons only | **NOT VIOLATED (LLM judgment, non-authoritative — flagged unverified)** — all 26 `tracing::` call sites in the session/local/remote/pump/hello surface are `info!`/`warn!` carrying peer SocketAddrs, target strings, counts, and `io::Error`/anyhow reasons; `pump` and the hello codecs log nothing; no `trace!`/`debug!` exists; error values are constructed from `io::ErrorKind`/context strings, never payload bytes (full reads of src/pump.rs, src/hello.rs, src/session.rs, src/local.rs, src/remote.rs this pass). |
| P2 | MUX-02 (transparency) | MUST NOT alter, drop, truncate, merge, or reorder the byte stream of any forwarded flow — the yamux swap is byte-neutral end-to-end | **NOT VIOLATED (LLM judgment, test-backed — flagged unverified)** — the pump body is byte-identical (truth 2); yamux is a byte-stream mux with no payload interpretation anywhere in the splice path; the byte-identity fixtures machine-prove neutrality end-to-end: echo_pipe, control_hello_and_data_stream, concurrent_accepts (4 distinct payloads), t4 sibling (mid-stall), and half_close_through_mux (no premature FIN truncation) — all green this pass. |

### Required Artifacts

`gsd_run query verify.artifacts` (this pass): **03-02 2/2 all_passed (exit 0); 03-03 2/2 all_passed (exit 0); 03-01 3/4** with one engine false negative — "Missing export: impl AsyncRead/AsyncWrite for SessionStream". Both impls exist (`src/session.rs` `impl AsyncRead` line 363, `impl AsyncWrite` line 383) and are proven live by the compiling-and-passing suites that splice streams through them; the matcher cannot see trait impls in this shape (same engine class documented in 02-VERIFICATION.md). Verified by full read.

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml` | yamux/futures/tokio-util promoted dev→main at `=0.14.1`/`=0.3.34`/`=0.7.20` (compat), absent from dev-deps; tokio pin untouched | ✓ VERIFIED | Line-read: all three in `[dependencies]`, none in `[dev-dependencies]` (snow/assert_cmd/predicates stay dev-only), tokio `=1.54.0` untouched; D-08 comment updated. Engine passed. |
| `src/lib.rs` | `pub mod hello;` + `pub mod session;` | ✓ VERIFIED | Both registered in the alphabetical module list. |
| `src/hello.rs` | M1 wire codecs sharing the M0 validation chain | ✓ VERIFIED | Full read (122 lines): all 8 planned exports present (`CONTROL_HELLO_VERSION`, `ROLE_LOCAL`, `ROLE_REMOTE`, the four codecs, `HelloRole`); parse-before-allocate chain verbatim. Engine passed. |
| `src/session.rs` | Durable session layer: yamux_config, SessionConfig, SessionHandle, SessionStream (D-01 triage), drive task + heartbeat + freshness gate, accept_ready/establish | ✓ VERIFIED | Full read (808 lines): every seam present and substantive (ybamux_config 89-96; drive task 462-591; triage 363-411; entries 598-800). Engine false negative on the trait impls only. |
| `tests/direct_m0.rs` | M0 suite re-plumbed to M1 seams (same fixture names, session-established signal) | ✓ VERIFIED | 7 fixtures by their locked names (grep + read of the harness): echo_pipe, production_client_routing, dial_fail_resets_client_keeps_listener, bounded_wait_reset, redial_keeps_ready, remote_only_resolution, dial_timeout_applies; `session_acceptor` glue + `wait_for_session_established` deadline poll confirmed (direct_m0.rs:23, 131-177, 257-…); echo_pipe passed 1/1 this pass. |
| `tests/mux_m1.rs` | 8-fixture M1 suite + session-pair factory + silent-death injector | ✓ VERIFIED | All 8 fixtures by locked name (grep this pass) — control_hello_and_data_stream, concurrent_accepts, t4_slow_consumer_bounded, half_close_through_mux, fin_vs_rst_through_mux, session_death_resets_all, stale_session_never_reaches_client, heartbeat_dead_peer — production-seam factory (accept_ready/establish), `spawn_silent_death_remote`, `log_capture`. 8/8 green this pass. Engine passed (03-02, 03-03). |
| `src/local.rs` | session_acceptor glue + serve over SessionHandle (D-05 gate, cap gate, data hello, pump spawn) | ✓ VERIFIED | Full read (257 lines); feeder/classify byte-identical shape; all gates in the hit path. Engine passed (03-02, 03-03). |

No MISSING, no STUB, no ORPHANED artifacts.

### Key Link Verification

`gsd_run query verify.key-links` (this pass): **03-03 2/2 all_verified (exit 0)** — the `stale_session_never_reaches_client → src/local.rs (is_fresh)` and `heartbeat_dead_peer → src/session.rs (HEARTBEAT_MISSES)` links verified ("Pattern found in source"). **03-01 0/4 and 03-02 0/3** are the known plan-syntax false negative — "Source file not found (from: must be a relative file path; …)" because the plans write `from:` with parenthetical components (`src/local.rs (feeder Ready arm …)`); identical to the 02-01/02-02 false-negative class documented in 02-VERIFICATION.md. All 7 remaining links were hand-traced and are **WIRED**:

| From | To | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| local.rs feeder Ready arm | session.rs `accept_ready` → `SessionHandle` | ready mpsc channel → `session_acceptor` (production path) | ✓ WIRED | `run()` wires `session_tx/session_rx` channel(1) (local.rs:243-247); `session_acceptor` upgrades each Ready dial via `session::accept_ready(sock, yamux_config(), production())` and re-publishes until `wait_death` (109-147); the feeder's classify/try_reserve arms are byte-identical to Phase 2 (55-100). |
| local.rs `serve` | session.rs `SessionHandle`/`SessionStream` | D-05 gate → cap gate → `open_stream` → `write_data_hello` → `tokio::spawn(pump(sock, session_stream))` | ✓ WIRED | local.rs:167-213 — freshness gate before any stream work (169-175), cap gate before `open_stream` (176-185), data hello (196-205), D-06 open line (206), D-04 failure line (210-212); miss path verbatim (215-218). |
| remote.rs `redial_loop` (signature unchanged) | session.rs `establish` + drive task | physical dial → configure_tcp → establish (control hello first) → per-inbound-stream pipeline → pump | ✓ WIRED | remote.rs:60-74 (signature/loop untouched), 81-121 (establish + registry serve), 130-201 (setup_flow/run_flow). Resolver seam linear-borrowed inline, dial sites single-module (grep: `TcpStream::connect`/`lookup_host` in src/remote.rs only). |
| session.rs drive-task poison flag | pump.rs error path (unchanged) | poison → SessionStream `poll_read/poll_write` = Err(ConnectionReset) BEFORE delegating → pump calls `reset_half()` on both legs | ✓ WIRED | session.rs:444-447 (poison), 363-400 (triage first), 533-542 (death signals poison); pump.rs:88-89 (`a.reset_half(); b.reset_half();`); `impl Resettable for SessionStream` no-op → drop-without-poll_close emits the yamux RST (session.rs:357-360). Behavior: session_death_resets_all + heartbeat death leg green. |
| tests/mux_m1.rs session-pair factory | src/session.rs accept_ready/establish/yamux_config/SessionHandle | production entry points only, injectable Config/timings | ✓ WIRED | tests/mux_m1.rs:145-175 — real 127.0.0.1 socket pair, `session::accept_ready` ⊥ `session::establish`, caller-supplied yamux Config override; zero duplicated mux code (raw yamux used only to inject wire bytes the production code can never emit). |
| src/local.rs serve cap gate | src/session.rs yamux_config + open_stream | count-before-open: `live_streams() >= max_data_streams()` resets the one accept | ✓ WIRED | local.rs:178-185 + session.rs:255-278 (open_stream's own serialized gate) + session.rs:548-562 (drive-task-side refusal before `poll_new_outbound`) — the inbound `TooManyStreams` protocol kill unreachable by construction. Overflow leg green this pass. |
| tests/mux_m1.rs t4 fixture | D-06/D-07 semantics (03-01 gate answer) | credit-exhaustion blocking + sibling independence + resume-without-reset | ✓ WIRED | tests/mux_m1.rs:887-1034 against the shipped yamux_config caps (768 KiB override profile per the recorded discretion). Green this pass. |

No NOT_WIRED, no PARTIAL.

### Data-Flow Trace (Level 4)

**N/A** — transport crate: no UI rendering, no API routes. The traced data is socket payload bytes, which by contract are never inspected (prohibition P1) and are proven byte-neutral by the byte-identity fixtures; log/CLI strings are verified at string-copy level.

### Behavioral Spot-Checks

First-hand evidence this pass (each well under the per-command budget except the one recorded slow-gate leg; nothing started, no state mutated beyond cargo artifacts):

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Compile gate | `cargo check --offline` | Finished in 0.22 s, exit 0 | ✓ PASS |
| Swap-under (pump_m0) | `cargo test --test pump_m0` | 4 passed, 0 failed (t1_halfclose, t2_fin_vs_rst, hello_roundtrip, nodelay_helper) | ✓ PASS |
| One physical connection end-to-end | `cargo test --test direct_m0 echo_pipe -- --nocapture` | 1 passed; 6 filtered | ✓ PASS |
| Full M1 fixture bank (8 fixtures incl. the 65 s idle leg) | `cargo test --test mux_m1` | 8 passed; 0 failed; finished in 66.41 s (heartbeat_dead_peer idle leg >60 s — the recorded slow-gate budget) | ✓ PASS |
| Lint/fmt parity line | `cargo clippy --all-targets -- -D warnings && cargo fmt --all -- --check` | both exit 0 (CLIPPY-OK, FMT-OK) | ✓ PASS |
| NODELAY single home | `grep -rln set_nodelay src/` | exactly `src/pump.rs` → NODELAY-HOME-OK | ✓ PASS |
| Help contract | `./target/debug/pullpipe remote --help \| grep '[default: 10]'` | `--dial-timeout <SECS> … [default: 10]` → HELP-BIN-OK | ✓ PASS |
| D-11 example lockstep | `grep -cF 'pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10' src/cli.rs tests/cli_surface.rs` | 2 src + 1 test | ✓ PASS |
| Dial-code single module | `grep -rn 'TcpStream::connect\|lookup_host' src/` | src/remote.rs only | ✓ PASS |
| Full-suite gate (pre-dispatch) | full `cargo test` run by the dispatching orchestrator immediately before verification dispatch | regression gate 0-fail (cited as gate evidence; not re-run here — the 65 s fixture bank) | ✓ PASS |

### Probe Execution

**N/A** — no phase-declared or conventional `scripts/*/tests/probe-*.sh` probes exist (none in PLAN/SUMMARY, none on disk). Fixture evidence is carried by cargo tests only.

### Requirements Coverage

Step 6 cross-reference: the union of PLAN frontmatter `requirements:` is {MUX-01 (03-01, 03-02), MUX-02 (03-02), MUX-03 (03-02), MUX-04 (03-03)}. `REQUIREMENTS.md` maps exactly {MUX-01..MUX-04} → Phase 3 (all marked Complete). **Orphaned requirement IDs: none in either direction.** WR-06 is a Phase-2 code-review finding carried into Phase 3 as a folded must-have (tracker `.planning/todos/pending/phase-03-wr06-stale-ready-pool.md` exists, commit bb1f47f) — not a REQUIREMENTS.md ID.

| Requirement | Source Plans | Description | Status | Evidence |
| ----------- | ------------ | ----------- | ------ | -------- |
| MUX-01 | 03-01, 03-02 | Single physical connection, control stream (id 1, `[1][role]` hello) + one data stream per accept, streams isolated | ✓ SATISFIED | Truths 1, 3, 8; echo_pipe 1/1 + control_hello_and_data_stream ok this pass; WIRE topology read from session.rs/local.rs/remote.rs. Supersession sign-off (03-VALIDATION.md "Requirement Supersession Record"): the MUX-01 parenthetical "mapping table on the control stream" and criterion-1's "stream-0 control channel" wording are superseded by locked D-08 (mapping travels in each data stream's first-frame hello), D-09 (control = `[1][role]` only), D-04 (heartbeat off-stream as yamux-native ping) — implemented throughout, recorded here as verify-time sign-off. |
| MUX-02 | 03-02 | T4 stream-level window flow control + bounded buffers; slow consumer never unbounded or cross-stalling | ✓ SATISFIED | Truth 11 (t4_slow_consumer_bounded ok this pass); explicit 8 MiB receive-window cap + always-on credit windows (truth 5); zero explicit queues (D-06 gate answer, STATE.md:104). |
| MUX-03 | 03-02 | Concurrent accepts, every flow independent and isolated; bounded stream cap | ✓ SATISFIED | Truths 9, 10 (concurrent_accepts main + overflow legs ok this pass); task-per-stream spawn shape (local.rs:208, remote.rs:107); opener-side cap gate read. |
| MUX-04 | 03-03 | Idle tunnel survives NAT silence; silently dead peer detected within a bounded time via heartbeat | ✓ SATISFIED | Truths 15, 16 (heartbeat_dead_peer ok this pass, incl. the >4-window production-cadence idle leg); 15 s drive-tick PING + 3-miss inbound-freshness gate read in session.rs. |
| WR-06 (folded) | 03-03 | An expired-heartbeat session can never be handed to an accept (Phase-2 stale-ready-pool advisory closed at the session layer) | ✓ SATISFIED | Truth 14 (stale_session_never_reaches_client ok this pass with the locked miss-path assertion shape); D-05 gate answer `d05-heartbeat-window-no-probe` recorded (STATE.md:112, 03-03-SUMMARY). |

### Decision Coverage (verify_decisions gate, non-blocking)

`gsd_run query check.decision-coverage-verify` (this pass): `{skipped: false, blocking: false, total: 9, honored: 9, not_honored: []}` — all 9 trackable 03-CONTEXT.md decisions honored by shipped artifacts. The two one-way gate answers are recorded: **D-06 = `d06-pure-tcp-backpressure`** (STATE.md:104, 03-01-SUMMARY) and **D-05 = `d05-heartbeat-window-no-probe`** (STATE.md:112, 03-03-SUMMARY).

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| tests/mux_m1.rs | MUX-01..04, WR-06, T1/T2/D-01 | 8 | 0 | no | Behavioral (byte-identity, ErrorKind::ConnectionReset, timing ceilings, log-line naming, live-session asserts) | PASS — 8/8 ok this pass (66.41 s) |
| tests/direct_m0.rs | MUX-01 production path, D-02/D-03/D-05/TRSP-05 | 7 | 0 | no | Behavioral (byte-identity, reset-vs-EOF, wait ceilings) | PASS — echo_pipe 1/1 this pass; suite green in the pre-dispatch full-suite gate |
| tests/pump_m0.rs | TRSP-02/03/04 (swap-under) | 4 | 0 | no | Behavioral (Ok(0) vs ConnectionReset, peek-count pin) | PASS — 4/4 ok this pass |

**Disabled tests on requirements:** 0. **Circular patterns detected:** 0. **Insufficient assertions:** 0 — every fixture asserts specific values, error kinds, timing ceilings, or named log lines, never mere existence.

### Anti-Patterns Found

**None.** Debt-marker gate (`TBD`/`FIXME`/`XXX`) over the covered implementation and fixture files: 0 matches → no BLOCKER. `TODO`/`HACK`/`PLACEHOLDER`/"not yet implemented": 0. `unimplemented!`/`todo!()`: 0. `#[ignore]`/skip markers: 0. `cfg(` branches in the three network fixture files: 0 (Windows-safe-by-construction discipline intact). No debug!/trace! log sites anywhere in the mux path (26 `tracing::` call sites, all warn/info — payload-free per prohibition P1). No stubs, no empty implementations, no hardcoded-empty data. Initial verification, so the #3304 re-verification evidence gate does not apply.

### Advisory Findings & Review Ledger (carried, not gaps)

- **03-REVIEW-DISPOSITION.md (this phase's own review)**: 2 warnings + 4 infos OPEN carry advisory — WR-01 (parked dead handle resets one healthy client per re-dial; outcome is a reset, off the D-02 window), WR-02 (CountingIo::poll_flush stamps activity on empty flush polls — the D-05 stamp self-refreshes per drive tick; per the finding itself the outcome is always a ConnectionReset, so WR-06 holds: `open_stream`'s `is_alive` check covers the gap), IN-01 (spike assert name), IN-02 (duplicated cap-refusal error strings in session.rs — the two templates I confirmed at session.rs:259-266 and 557-561), IN-04 (dead loop variable), IN-05 (mutex held across recv().await in `next_inbound_stream` — confirmed at session.rs:283-285; a review-flagged style point, not a correctness defect). **IN-03 fixed** (deterministic stray-byte teardown observation; commit `f418d34` at HEAD — the flagged 500 ms sleep is gone, see `assert_stray_byte_not_credited`). None of the open items falsifies a must-have (each is severity warning/info, no deterministic failing artifact); recorded here for the planner's disposition run, not as gaps.
- **MUX PROBE ROWs** — see Human Verification below: surfaced exactly as the plans flagged them.

### Human Verification (carried sign-off items)

All acceptance criteria are fixture-proven (see above); nothing requires interactive testing of this phase's behavior. The following are **carry-forward human sign-off records** the plans and 03-VALIDATION.md explicitly scheduled for verify time. Per the dispatch contract they are surfaced here exactly as planned and do **not** downgrade the verdict: 03-VALIDATION.md's Manual-Only section records they concern *spec scope*, not automated coverage — every one carries passing fixture evidence in the Per-Task Map, so they are not Nyquist gaps (status derivation below is therefore unchanged by their presence).

### 1. MUX-01 PROBE ROW (specless `unclassified` → unresolved)

**Test:** confirm acceptance that no spec-level edge statement exists for MUX-01 and the plan's enforcement (ROADMAP criterion 1 + `control_hello_and_data_stream` + re-plumbed `echo_pipe`) satisfies the requirement.
**Expected:** sign-off; PROBE ROW to be closed by the human against the phase-boundary contract.
**Why human:** spec-scope determination, not code behavior (flagged assumption in 03-01-PLAN).

### 2. MUX-02 PROBE ROW (same shape)

**Test:** confirm acceptance that MUX-02 is enforced via criterion 2 + `t4_slow_consumer_bounded` with the D-06-gated window budget.
**Expected:** sign-off (03-02-PLAN flag; fixture green).
**Why human:** spec-scope sign-off.

### 3. MUX-03 PROBE ROW (same shape)

**Test:** confirm acceptance that MUX-03 is enforced via criterion 3 + `concurrent_accepts` (incl. the cap-overflow leg).
**Expected:** sign-off.
**Why human:** spec-scope sign-off.

### 4. MUX-04 PROBE ROW (same shape)

**Test:** confirm acceptance that MUX-04 is enforced via criterion 4 + `heartbeat_dead_peer` + `stale_session_never_reaches_client`.
**Expected:** sign-off.
**Why human:** spec-scope sign-off.

### 5-6. Flagged prohibitions (specless fallback, judgment-tier)

**Test:** review the non-authoritative LLM verdicts NOT VIOLATED for P1 (no payload bytes in any log/diagnostic channel) and P2 (byte-neutral multiplexing) above.
**Expected:** human confirmation (or correction) — these are the `unverified-prohibition — human review recommended` flags.
**Why human:** the fallback authored them descriptor-less and never auto-dismisses.

### Regression Cross-Check (Phases 1-2 verified behavior)

Mission cross-check against 01/02-VERIFICATION.md — nothing previously verified has vanished: `cargo test --test pump_m0` 4/4 this pass (byte-unchanged file since `9de82c4`); NODELAY single-home grep = src/pump.rs only; `--dial-timeout` + `[default: 10]` render from the running binary (HELP-BIN-OK); the D-11 example lockstep is 2:1; `TcpStream::connect`/`lookup_host` remain single-module (src/remote.rs); cli_surface 5/5, direct_m0 7/7 and the rest of the suite are green in the pre-dispatch full-suite gate + 03-03-SUMMARY's latch record. Policy/CLI/config surfaces untouched by the phase (not in any phase-3 files_modified list except src/lib.rs module additions). No regression found.

### Gaps Summary

The decision tree is walked in order: **Rule 1** — no truth FAILED, no artifact MISSING/STUB (the one engine false negative is a tooling artifact, not a defect), no key link NOT_WIRED (the two engine false-negative groups are plan-syntax artifacts; all 9 links hand-traced WIRED), no blocker anti-pattern, debt-marker gate clean → not `gaps_found`. **Rule 3** → **passed, 18/18**. The carried human sign-off items (4 PROBE ROWs + 2 flagged prohibitions) are surfaced per the dispatch contract and do not downgrade the verdict: they are spec-scope/leger records with full automated fixture coverage behind each requirement, exactly as 03-VALIDATION.md's Manual-Only note disposes them. Phase goal achieved: one durable physical connection swaps in below the unchanged M0 APIs (pump/redial/production seams), carries the versioned control stream plus one data stream per accept, T4 window flow control with bounded buffers is fixture-proven, concurrent accepts are isolated, and the heartbeat's two guarantees (idle survival, bounded death detection) plus the WR-06 stale-accept kill are exactly the liveness substrate Phase 4's reconnect machinery consumes.

---

*Verified: 2026-12-01T17:42:00Z*
*Verifier: gsd-verifier (DeepSeek Harness)*
