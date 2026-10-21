# Walking Skeleton — pullpipe

**Phase:** 1
**Generated:** 2026-10-21

## Capability Proven End-to-End

> One sentence: the smallest user-visible capability that exercises the full stack.

A self-hosting user runs one compiled `pullpipe` binary whose three role subcommands parse the final CLI contract, validate every mapping through the shared SEC-01/SEC-02 policy before any socket exists, bind `127.0.0.1` (or refuse/warn per policy), log a banner to stderr, and shut down cleanly on Ctrl-C — with the whole crate proven green by `cargo test --all-targets` on the 3-OS CI matrix plus a `file`-verified statically-linked musl build, and a rerunnable spike that pinned yamux 0.14.1 and the Noise pattern constants.

## Architectural Decisions

> The decisions Phase 2+ build on. These are the phase's locked outputs.

| Decision | Choice | Rationale |
|---|---|---|
| Language / runtime | Rust, MSRV 1.85 (`rust-toolchain.toml` channel 1.85 + `rust-version = "1.85"`), tokio 1.54.0 multi-thread | Pinned crates all declare MSRV 1.85; reproducible local/CI parity, one-line bumpable |
| Package shape | One flat crate `pullpipe`, lib + bin, no workspace | Single binary goal (OPS-01); lib facade keeps policy/config unit-testable |
| CLI framework | clap 4.6.7 derive; one `Cli` parser, `Role` subcommand enum (`local` / `remote` / `relay`), per-role Args | OPS-01 three roles in one binary; `Vec` `Append` + `num_args=1` repeated flags |
| CLI contract (D-02) | `--listen ADDR` + `--target HOST:PORT` repeatable pairs; `--target` is a custom `TargetAddr{host: String, port: u16}` (never SocketAddr) | T5 remote resolution keeps hostnames as strings; naming matches blueprint listener/dial wording |
| Config surface (D-01, D-04) | Mapping via CLI flags OR TOML (`PULLPIPE_CONFIG` env → `$XDG_CONFIG_HOME/pullpipe/config.toml` → `~/.config/pullpipe/config.toml`; Windows `%APPDATA%\pullpipe\config.toml`); flags replace TOML, never merge; schema strict (`deny_unknown_fields`) | Persisted multi-mapping for zero-arg restarts; deterministic precedence; TOML typos fail with file+line |
| Mapping model (D-03/OPS-12 groundwork) | N-capable `Mapping{listen: SocketAddr, target: TargetAddr}` / `MappingSet` modeled, parsed, validated for N across both surfaces; execution runs mapping #0 only | Zero restructuring when multi-mapping execution ships post-v1 |
| Security baseline (SEC-01/SEC-02) | One pure pre-bind `Config::validate()` in `src/policy.rs` shared by flags+TOML: loopback hard default + `--allow-non-loopback` opt-in with warning; ports 0 and below-1024 rejected with locked copy; no socket exists before validation | Identical failure behavior on both surfaces; OS bind remains the real control (TOCTOU accepted) |
| Logging (D-10) | tracing 0.1.44 + tracing-subscriber 0.3.23 to stderr only; `RUST_LOG` env-filter; ANSI on TTY via explicit `with_ansi(stderr.is_terminal())` (default is OFF); stdout reserved | Human-readable logs; stdout stays clean for future pairing/QR output; Phase-5 JSONL audit is a separate channel |
| Errors / exit codes | thiserror `ConfigError::Usage` (exit 2) vs `ConfigError::Runtime` (exit 1) in lib; anyhow only at `main` top level | Typed error head; scriptable exit-code contract |
| Role modules | `src/{cli,config,policy,logging,local,remote,relay}.rs`; roles are peers that never import each other; relay shares no crypto path | Relay dumbness enforced by construction |
| Release profile (OPS-03) | `[profile.release]` `panic="abort"`, `lto=true`, `codegen-units=1`, `strip=true` (ratos-style); NEVER in dev/test | Fast small static binary; test harness keeps unwinding |
| Build / deployment topology (D-05, D-06) | relay: x86_64-unknown-linux-musl via cargo-zigbuild 0.23.4 + zig 0.17.0 (static); daemon: aarch64-apple-darwin native; client: x86_64-pc-windows-msvc on CI windows-latest only (never local cross-build); 3-OS CI = fmt --check + clippy -D warnings + cargo test --all-targets + musl-static `file`-verified job | One zig install replaces Docker toolchains; Windows first-class via GitHub runners |
| Transport libraries (D4 + Noise pins, spike-verified) | yamux 0.14.1 (`poll_next_inbound`-driven `Connection`, explicit `Config` setters; FIN=poll_close, RST=drop-without-close → peer EOF + WriteZero); snow 0.10.0 `Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s` first contact / `Noise_KK_25519_ChaChaPoly_BLAKE2s` reconnect; u16-BE length framing valid up to MAXMSGLEN=65535 | Phase 3 mux glue and Phase 4 crypto build on these exact idioms; yamux/snow stay dev-deps (D-08) until used |
| Windows hygiene | `rustfmt.toml` `newline_style="Unix"` + `.gitattributes` `* text=auto`; case-exact module names; self-contained CI `run:` steps | `cargo fmt --check` green on CRLF checkouts (Pitfall 6) |

## Stack Touched in Phase 1

Translated from the skeleton template's web-shape list for this CLI project:

- [x] Project scaffold — crate, MSRV toolchain pin, .gitignore, lint/format/test toolchain (cargo native)
- [x] One real end-to-end path a user can run — `pullpipe local --listen 127.0.0.1:PORT --target HOST:PORT`: parse → resolve/validate (SEC-01/SEC-02) → bind loopback → log banner → clean Ctrl-C exit 0 (plus refusal paths exiting 2)
- [x] Build matrix — 3-OS CI (`ubuntu-latest` / `macos-latest` / `windows-latest` × fmt/clippy/test) + musl-static job with `file`-verified static link; local zigbuild recipe proven and documented in README
- [x] Decision-producing spike — `examples/spike.rs` with real `#[test]`s pinning yamux 0.14.1 FIN/RST semantics and snow 0.10.0 XXpsk0/KK handshakes; results recorded as locked sentences in PROJECT.md Key Decisions
- [x] Config persistence — TOML mapping surface with `PULLPIPE_CONFIG` override (the "one real write path" equivalent)

## Seams Recorded for Later Slices (never to be re-litigated)

- **Listener decoupled from tunnel lifetime (T6 groundwork):** `src/local.rs`'s `select!` Ctrl-C arm is final; Phase 2 inserts the accept/pump arm without touching it. The local listener must survive tunnel loss when reconnect (RELY-03, Phase 4) lands — the accept loop, dial-fail-fast, and byte pump are explicitly Phase 2 and were NOT planned here.
- **NODELAY contract:** Phase 2 centralizes `set_nodelay` in one pump helper applied to every accepted and dialed socket (comment-level shape reserved in the role modules — no dead code this phase).
- **Framing seed:** the spike's u16-BE length prefix is the seed of Phase 4's length-delimited Noise transport.
- **Control flow module isolation:** role modules import nothing from each other — Phase 3's control stream and Phase 4's crypto land without restructuring the skeleton.

## Out of Scope (Deferred to Later Slices)

> Explicit — prevents later phases from re-litigating Phase 1's minimalism.

- Actual byte forwarding / accept loops / dialing (Phase 2, TRSP-01..05)
- yamux control+data streams, window flow control, heartbeat (Phase 3, MUX-01..04)
- Relay data path, pairing, encryption-in-binary, reconnect (Phase 4, CRYP-*/RELY-*)
- JSONL audit log, systemd/launchd units, regression/chaos net, release publishing (Phase 5, SEC-03/OPS-02)
- ~500 KiB binary size target (Phase 5 checkpoint — Phase 1 gates on static + stripped + machine-verified link type, per RESEARCH A3)
- QR codes and multi-mapping execution (OPS-11/OPS-12, v1.x)
- The design blueprint stays outside the repo (PROJECT.md decision) — spike report lives in-repo at `.planning/research/SPIKE-yamux-snow.md`

## Subsequent Slice Plan

Each later phase adds one vertical slice on top of this skeleton without altering its architectural decisions:

- Phase 2: Direct Mode — bidirectional byte pump with T1/T2/T3/T5 semantics behind the existing listener seam
- Phase 3: Multiplexing — yamux control+data streams (spike-pinned idioms), T4 flow control, heartbeat
- Phase 4: Relay + pairing + end-to-end Noise (spike-pinned XXpsk0/KK) + T6 reconnect
- Phase 5: Trust record, service units, ~500 KiB static binaries, regression + security-net evidence
