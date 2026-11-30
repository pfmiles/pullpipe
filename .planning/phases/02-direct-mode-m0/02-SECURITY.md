---
phase: "2"
slug: "direct-mode-m0"
status: verified
threats_open: 0
asvs_level: 1
created: "2026-10-26"
---

# Phase 2 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Local client → listener L1 | Same-host client connects to the 127.0.0.1 mapping (SEC-01 binding scope) | Client payload bytes (byte-identical by contract) |
| Remote ready dial → listener L1 | Remote connection arrives over the LAN; M0 has no authentication — the hello frame is untrusted network input | 3-byte versioned hello + target string |
| Hello frame → remote dial path | Target string crosses the trust boundary; remote dials it — validate before allocate, before dial | Target string (host:port) |
| Classification boundary | peer-IP classifies a connection as Client vs Ready; non-loopback source is treated as Ready (documented, logged) | Peer IP → AcceptKind |
| Remote → target | Remote-side dial carries the flow to the real service | Flow bytes (cleartext, M0) |
| Operator argv → clap parse | Operator types the flag on their own machine — typed parsing only | --dial-timeout u64 |
| Fixture-only: injected resolver/classifier | Test seams substituting the production classify/resolve paths | Test doubles |
| README content | User-facing documentation of the classification boundary — must equal the shipped production rule | Documentation, no secrets |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-2-01 | Spoofing/Tampering | hello frame (src/pump.rs read_hello) | high | mitigate | Full hello validation chain in read_hello: version byte == 1, length 1..=MAX_TARGET_LEN checked BEFORE any payload allocation, UTF-8, TargetAddr::parse_str (host non-empty and free of surrounding whitespace — enforced inside parse_str, so an empty host is rejected at CLI parse time by the --target/--connect value_parser and by the TOML config parse, and re-validated when the remote re-parses the hello — port 1..=65535, port 0 rejected); every rejection returns Ok(None) and the caller resets + logs, never dials. Verified against the post-fix tree: read_hello src/pump.rs:127-147 (parse_str re-validation at :143-146); empty/whitespace-host guard src/cli.rs:32-42; port-0 rejection src/cli.rs:24-27 and :44-46; hello re-parse with reset-on-divergence src/remote.rs:116-122; CLI/TOML entry points src/cli.rs:98,116 and src/config.rs:123; locked by tests/cli_surface.rs:130 target_empty_host_rejected and tests/pump_m0.rs hello_roundtrip | closed |
| T-2-02 | DoS | hello length claim (src/pump.rs read_hello) | medium | mitigate | MAX_TARGET_LEN = 512 (src/pump.rs:21) caps every allocation before the Vec is built; oversized/zero length ⇒ Ok(None) + linger-0 close; the write side enforces the same cap (WR-01: src/pump.rs:107-115 returns InvalidInput before the stack buffer is touched); no amplification, no persistent state | closed |
| T-2-03 | DoS | ready pool (src/local.rs feeder) | medium | mitigate | Pool capacity exactly 1 (mpsc::channel::<TcpStream>(1), src/local.rs:158); a dial-in while the pool is full is reset + logged via try_reserve (src/local.rs:66-72), never queued unbounded; the client handoff queue carries the same capacity-1 ceiling with reset + log instead of a blocking send (WR-03, src/local.rs:74-89 — the accept loop is never frozen out of accepting) | closed |
| T-2-04 | DoS | serve loop task hygiene (src/local.rs serve/feeder) | medium | mitigate | Each flow in its own tokio::spawn whose error cannot exit the accept loop (src/local.rs:124); accept errors warn + 50 ms backoff and `continue` (WR-04, src/local.rs:57-61); READY_WAIT ≈1s caps the client-side hanging window and the miss path resets the client (src/local.rs:110,131-134 — locked by direct_m0 bounded_wait_reset, green 2026-11-30); the remote's ready-leg awaits (ready connect + hello read) are bounded by READY_OP_TIMEOUT 15 s so a stalling peer costs one attempt, never the re-dial loop (WR-02, src/remote.rs:42-49,85-110) — no unbounded pending accepts and no frozen re-dial | closed |
| T-2-05 | Information Disclosure | D-06 flow logging (src/local.rs/remote.rs) | medium | mitigate | The INFO lines log only client source, target string, byte COUNTS and close reason (src/local.rs:122,127; src/remote.rs:62,127-151,161-166) — a full src/ grep of every tracing/eprintln call finds no payload-bearing log path (TRSP-01 prohibition; JSONL audit is Phase 5 SEC-03) | closed |
| T-2-06 | Tampering (SSRF-class) | remote dial target (src/remote.rs) | medium | mitigate | The dial happens ONLY in src/remote.rs behind the validated hello parse (src/remote.rs:17-27 seam comment; src/ grep shows all three TcpStream::connect sites — src/remote.rs:87,132,147 — inside dial_ready_and_serve after the hello validation at :96-110; local.rs imports no resolver, remote.rs binds no listener); one dial per flow; remote-side resolve + dial marked by the D-03 timeout; no amplification loop | closed |
| T-2-07 | Information Disclosure / Tampering | cleartext wire: hello + traffic over the LAN | medium | accept | M0 direct mode is plaintext by locked design (02-CONTEXT; encryption is Phase 4 CRYP-04, which covers direct mode too). LAN observer/RST-injector can read or kill flows — documented residual for M0's trusted-LAN scope | closed |
| T-2-08 | DoS (operator error) | --dial-timeout parse (src/cli.rs) | low | accept | Absurd durations are the operator's own choice on the operator's own machine; malformed input (non-integer, negative) cannot type through the clap u64 value_parser (exit 2) — operator-local risk with the typed-parser guard as the control | closed |
| T-2-09 | Information Disclosure | README "Direct mode (M0)" section | low | accept | The two canonical sentences warn that M0 offers no authentication and name the exact classification rule; no secrets or addresses disclosed (README.md:42). Transparency about plaintext M0 is intentional — T-2-07 is already accepted | closed |
| T-2-SC | Tampering | cargo installs | high | mitigate | Package-legitimacy gate satisfied: Phase 2 added exactly one dependency (socket2 =0.6.5, verdict OK in RESEARCH's Package Legitimacy Audit with no [ASSUMED]/[SUS] rows); tokio stays yank-aware pinned =1.54.0; all pins exact; Cargo.lock committed | closed |

*Status: open · closed · open — below {block_on} threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-2-01 | T-2-07 | M0 direct mode is plaintext by locked design (trusted-LAN scope); mitigation timeline is the Phase-4 CRYP-04 envelope, not a half-measure here — no partial auth, no fake sense of security | 02-CONTEXT (D-02 / Deferred Ideas) | 2026-10-26 |
| R-2-02 | T-2-08 | Absurd --dial-timeout values are operator-local, guarded by the typed clap parser (exit 2 on malformed) | 02-02-PLAN.md T-2-08 | 2026-10-26 |
| R-2-03 | T-2-09 | README discloses the M0 classification boundaries; exposure of "M0 is plaintext" is intentional transparency (T-2-07) | 02-03-PLAN.md T-2-09 | 2026-10-26 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-10-26 | 10 | 10 | 0 | gsd-orchestrator (secure-phase L1, ASVS-1 short-circuit) |

---

## Security Audit 2026-11-30

| Metric | Count |
|---|---|
| Threats found | 10 |
| Closed | 10 |
| Open | 0 |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-10-26
