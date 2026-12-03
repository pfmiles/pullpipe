---
phase: "03"
slug: "multiplexing-concurrency-m1"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
block_on: high
created: "2026-12-02"
dispositions:
  T-3-01: mitigate
  T-3-02: mitigate
  T-3-03: mitigate
  T-3-04: accept
  T-3-05: mitigate
  T-3-06: mitigate
  T-3-07: mitigate
  T-3-08: mitigate
  T-3-09: mitigate
  T-3-10: mitigate
  T-3-11: mitigate
---

# Phase 03 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Client (local host) → listener | Same-host 127.0.0.1 binding (SEC-01 policy unchanged — M1 touches no bind surface) | connection open |
| Remote physical dial → listener | A reachable attacker can dial a non-loopback-bound listener; loopback default is the access control until Phase-4 crypto (accepted model) | untrusted network bytes |
| Hello frames (control + data) → mux parser | Untrusted network bytes: version byte and length cap validated BEFORE any allocation (parse-before-allocate) | hello frames |
| yamux frame stream → window accounting | yamux 0.14.1 parses frames (lineage carries the oversized-frame DoS fix, GHSA-vxx9-2994-q338); the receive-window cap is the memory bound | yamux frames |
| Session registry → accept path | WR-06: a poisoned/stale session must never serve an accept (D-05 freshness gate) | session handle |
| Stalled consumer → window accounting | The peer's receive-window budget is the memory boundary (D-06); zero explicit queues | stream data |
| Session → flows (mid-transfer) | Session death crosses here; flows must surface ConnectionReset, never EOF (D-01) | stream lifecycle |
| Silent-dead peer → session drive task | TCP half-open gives no prompt error; the 3-miss inbound-freshness gate is the only truth source | liveness stamp |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-3-01 | DoS | hello codecs (src/hello.rs) | medium | mitigate | parse-before-allocate: version byte checked first, len capped at MAX_TARGET_LEN 512 before any Vec, UTF-8 + TargetAddr::parse_str rejects → Ok(None) teardown — src/hello.rs:60,88-99; src/pump.rs:18,21 | closed |
| T-3-02 | Tampering | control hello (D-09 handshake) | medium | mitigate | strict bidirectional version+role check at byte 1 before any stream serves: local requires Some(HelloRole::Remote) (src/session.rs:648-663), remote requires Some(HelloRole::Local) (src/session.rs:757-770); mismatch tears session down with one diagnostic | closed |
| T-3-03 | DoS | yamux resource accounting (src/session.rs) | medium | mitigate | explicit Config, never defaults: max_num_streams 16, 8 MiB receive-window cap, read_after_close(true), split_send_size 16 KiB — src/session.rs:91-94; always-on credit windows, zero explicit queues (src/session.rs:6-12) | closed |
| T-3-04 | Information Disclosure | cleartext yamux wire (both roles) | medium | accept | documented accepted residual pre-Phase-4 (crypto lands in Phase 4, CRYP-04); exposure bounded by loopback-default bind + warn-gated --allow-non-loopback (src/cli.rs:101-102,136; tests/security_policy.rs:49,80) | closed — accepted risk (logged below) |
| T-3-05 | DoS | stream exhaustion (src/local.rs cap gate + session registry) | medium | mitigate | opener-side live-count gate vs yamux_config().max_num_streams (16; production data ceiling 15) resets ONE over-cap accept with one INFO line, session survives — src/local.rs:177; proven by tests/mux_m1.rs:concurrent_accepts | closed |
| T-3-06 | DoS | slow/stalled consumer (window accounting) | medium | mitigate | always-on yamux credit windows + explicit 8 MiB receive-window cap (Same cap as T-3-03); zero explicit queues (D-06), zero stall timers (D-07) — src/session.rs:92; proven by tests/mux_m1.rs:t4_slow_consumer_bounded | closed |
| T-3-07 | DoS / Availability | stale-session accept path (src/local.rs serve gate, WR-06 class) | medium | mitigate | D-05 freshness gate: single-atomic-read is_fresh vs SESSION_DEAD_AFTER (45 s) at accept, zero probing — src/session.rs:225, src/local.rs:169; stale ⇒ D-02 miss path; proven by tests/mux_m1.rs:stale_session_never_reaches_client | closed |
| T-3-08 | DoS / Availability | silently dead peer masking liveness (heartbeat) | medium | mitigate | 15 s drive-tick yamux-native ping (D-04) + 3-miss inbound-freshness counter ≈ 45 s ⇒ poisoned session ⇒ D-01 RST-all + redial — src/session.rs:34-38,496-506; proven by tests/mux_m1.rs:heartbeat_dead_peer | closed |
| T-3-09 | Tampering | cargo installs | high | mitigate | package-legitimacy gate: RESEARCH Audit table verifies yamux 0.14.1 verdict OK (registry + GSD gate OK, github_username_matches, build=false, no feature flags), exact pin `=0.14.1`, Cargo.lock committed (:1439-1440) — 03-RESEARCH.md:138-148 | closed |
| T-3-10 | Tampering | cargo installs | high | mitigate | package-legitimacy gate: futures 0.3.34 and tokio-util 0.7.20 verdict OK (in-tree promoted pins), zero [ASSUMED]/[SUS] rows (03-RESEARCH.md:143-144,153), exact pins Cargo.toml:20,25, Cargo.lock committed (:378,1100) | closed |
| T-3-11 | Tampering | cargo installs | high | mitigate | package-legitimacy gate: audit table verdict-OK rows, no [ASSUMED]/[SUS], exact pins + committed Cargo.lock, no cargo add/update drift (D-08) — Cargo.toml:20-29, 03-RESEARCH.md:138-153 | closed |

*Status: open · closed · open — below {block_on} threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| A-03-01 | T-3-04 | M1 direct mode is cleartext by locked roadmap design — crypto lands in Phase 4 (CRYP-04 covers direct mode too). Residual exposure is bounded: loopback-default binds are refused-warn-gated without `--allow-non-loopback`, and no partial auth is added that would fake security. Documented residual, not a silent assumption. | GSD Phase 03 threat model (03-01-PLAN.md) | 2026-12-02 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-02 | 11 | 11 | 0 | gsd-secure-phase (security auditor) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-02
