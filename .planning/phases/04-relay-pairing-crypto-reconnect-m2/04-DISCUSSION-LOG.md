# Phase 04: Relay + Pairing + Crypto + Reconnect (M2) - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-02
**Phase:** 04-relay-pairing-crypto-reconnect-m2
**Areas discussed:** Relay topology & data plane, Crypto envelope, Pairing UX & abuse control, Reconnect

**Mode:** Autonomous — the operator pre-authorized this phase to run fully autonomously (2026-12-02): "采纳你的推荐选项即可…除非遇到你认为非得我决策不可的点". No questions were presented; every hard-to-reverse question below was answered with the recommendation that would have been presented, recorded here with its alternatives.

---

## Relay topology & data plane (RELY-01)

| Option | Description | Selected |
|--------|-------------|----------|
| Both ends dial the relay; relay splices matching code hashes | Local and remote each keep one live inbound connection to the relay; relay matches role+hash and byte-splices. Relay never dials. | ✓ |
| Relay dials both ends (call-home) | Requires per-deployment endpoint registries; more state, no crypto gain | |
| Local listens on UPNP/rendezvous | Whole subsystem neither REQUIREMENTS nor roadmap asks for | |

**User's choice:** Operator delegation — recommendation adopted (see CONTEXT.md Reversibility: costly rationale).

**Notes:** One relay port; fixed-width pairing hello `[magic][role][hash16]` before the splice.

---

## Crypto envelope (CRYP-01..CRYP-04)

| Option | Description | Selected |
|--------|-------------|----------|
| Noise under yamux, XXpsk0 first contact → KK reconnect (Phase-1 locked constants), argon2id(code)→PSK, statics persisted 0600 | Code never feeds primitives raw; relay holds only a fast blake2 hash that is NOT the PSK; reconnect needs no code. | ✓ |
| Raw code as PSK | Violates CRYP-02's "低熵码永不直接喂给加密原语" constraint | |
| TLS termination at relay + inner crypto | Relay sees/mixes plaintext handshakes; violates dumb-relay principle | |
| No PFS statics (ephemeral-only) | Forces re-pairing on every reconnect — violates RELY-03's no-re-pair | |

**User's choice:** Operator delegation — recommendation adopted.

**Notes:** Direct mode: XXpsk0 per connection with a 32-byte keyfile PSK (auto-generated 0600, zero-config encrypted-by-default, `--no-encrypt` explicit escape hatch). Deps: snow promoted dev→main at the locked `=0.10.0` pin; argon2 + rand added exact-pinned.

---

## Pairing UX & abuse control (RELY-02 / CRYP-02)

| Option | Description | Selected |
|--------|-------------|----------|
| `pullpipe pair-code` subcommand prints an 8-digit code; both ends take `--pair-code`/env | One deterministic code lifecycle; relay matches hashes. | ✓ |
| Local auto-generates and prints per run | Side-generated codes complicate re-join and pairing intent | |
| QR code display | Deferred — REQUIREMENTS OPS-11 is v1.x | |

**User's choice:** Operator delegation — recommendation adopted.

**Notes:** Relay anti-abuse: 15 min TTL, ≤4 pending pairings per source IP, single-use deletion on match, 10 conn/min/IP acceptance cap, constant-time identical failure feedback.

---

## Reconnect (RELY-03 / T6)

| Option | Description | Selected |
|--------|-------------|----------|
| Local + remote each run a relay maintainer loop (fixed 2 s rhythm, D-05); local listener never dies; KK reconnects without re-pairing | The only coherent shape under locked both-dial-relay; reuses ready pool + redial loop machinery. | ✓ |
| Remote-redial-only (local waits statically) | Local's relay connection loss goes unrepaired until remote re-appears; violates listener-always-ready | |
| Exponential backoff/jitter | Deferred — locked D-05 fixed rhythm carries verbatim | |

**User's choice:** Operator delegation — recommendation adopted.

**Notes:** In-flight flows reset with ConnectionReset (D-01); new accepts during outage fail fast after bounded READY_WAIT with the existing clear diagnostic; recovery is immediate on the next published session.

---

## Decided autonomously

- [auto] [Relay data plane] — Q: "How do the two NAT-ed ends meet through the relay?" → Selected: "both dial the relay; relay matches code hashes and byte-splices" (reversible technical — decided autonomously: alternative adds a whole subsystem; undo cheap pre-release, CLI surfaces identical)
- [auto] [Relay data plane] — Q: "One relay port or separate pairing/data ports?" → Selected: "one port, fixed-width pairing hello then raw splice" (reversible technical — decided autonomously: local accept-loop change)
- [auto] [Crypto envelope] — Q: "Where do persisted static keyfiles live and how are they named?" → Selected: "XDG config keys/ dir, deterministic short-hash names" (reversible technical — decided autonomously: file layout, re-creatable)
- [auto] [Pairing UX] — Q: "Code format?" → Selected: "8 digits grouped 1234-5678" (reversible technical — decided autonomously: display constant)
- [auto] [Abuse control] — Q: "TTL/throttle constants?" → Selected: "15 min TTL, 4 pending/IP, single-use on match, 10 conn/min/IP, constant-time feedback" (reversible technical — decided autonomously: page-1 constants)
- [auto] [Reconnect] — Q: "Redial rhythm in relay mode?" → Selected: "fixed REDIAL_INTERVAL 2 s, both roles, no backoff/jitter" (reversible technical — decided autonomously: one constant)
- [auto] [Reconnect] — Q: "Outage semantics for in-flight and new flows?" → Selected: "D-01 poison reset in-flight; bounded READY_WAIT + clear-diagnostic reset for new accepts" (reversible technical — decided autonomously: M0/M1 semantics reused)
- [auto] [Relay dumbness gate] — Q: "How is relay-cannot-decrypt-or-dial enforced?" → Selected: "module-boundary isolation + CI grep gate" (reversible technical — decided autonomously: OPS-01 single-binary contract makes crate-split a heavier hammer than the invariant needs)

---

## Claude's Discretion

Whole phase by operator delegation (2026-12-02 autonomous mandate). Product/UX-adjacent shapes left to planner/executor discretion: subcommand and flag naming, log/warning wording, help-text examples, exact throttling message shape, keyfile path details.

## Deferred Ideas

- QR display of pairing codes — REQUIREMENTS OPS-11, v1.x
- Multi-mapping per pairing — REQUIREMENTS OPS-12, v1.x
- Backoff/jitter on redial — flagged if the fixed 2 s rhythm ever shows relay-side problems
- Key rotation ceremonies / relay federation / connection migration across outage — explicitly out of scope (REQUIREMENTS.md)
