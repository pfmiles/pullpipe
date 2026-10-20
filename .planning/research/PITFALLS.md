# Pitfalls Research

**Domain:** Transparent TCP port-forwarding / reverse tunneling (Rust + tokio; rathole / frp / chisel / yamux / smux ecosystem)
**Researched:** 2026-10-20
**Confidence:** HIGH

Scope: greenfield pitfall research for **pullpipe** — local listener maps to a remote TCP server socket, in direct mode and via a dumb relay. Phase map used throughout: **Phase 0** scaffold; **Phase 1** direct-mode single port (M0); **Phase 2** multiplexing + concurrency + flow control (M1); **Phase 3** relay + pairing + encryption + reconnect (M2); **Phase 4** polish (M3). The transparency checklist (T1 half-close, T2 FIN-vs-RST, T3 TCP_NODELAY, T4 flow control, T5 remote-side resolution, T6 reconnect) is the project's quality definition, so each pitfall maps back to it. Grounded in real post-mortems, CVE advisories, and library changelogs cited in [Sources](#sources).

---

## Critical Pitfalls

### Pitfall 1: Treating the first EOF as a full close — half-close death point #1 (T1)

**What goes wrong:**
The proxy sees EOF in one direction (a client that sent its request, then `shutdown(WR)`) and tears down both legs. The remote's still-flowing response is never delivered. Any protocol whose requests are EOF-delimited but whose responses stream (HTTP/1.0, redis inline commands, MySQL command phase, Docker API) either deadlocks, truncates, or times out through the tunnel while working fine without it.

**Why it happens:**
Full-close is *easier* than half-close: one "done" flag instead of two independent directions. The naive pattern — two copy loops where whichever finishes first closes the connection, or a helper wrapper whose `shutdown()` closes both halves — is what tutorials teach. Half-close is so systematically missed that mature stacks added it late: rust-yamux only gained half-closed streams in PR #38 (v0.1.7), smux only has `CloseWrite` as a later addition, and even TCP-sandbox proxies needed dedicated commits to propagate half-close between their proxy tasks (tailscale-rs commit `ca99cd1`, microsandbox PR #1181).

**How to avoid:**
Model each direction independently. In direction A, `read() == Ok(0)` (FIN) → shut down **only the write side** of the opposite socket, and let direction B keep flowing until its own EOF/RST. `tokio::io::copy_bidirectional` already implements exactly this: on EOF on one stream it calls `shutdown()` on the other and continues copying in the opposite direction; on an *error* (not EOF) it aborts and may drop buffered data — which is the correct RST behavior, so pair it with careful error classification (Pitfall 2). In Phase 2, the mux must translate a local half-close into a FIN **flag** on the stream (yamux FIN = half-close; smux `CloseWrite`), and full close only when both directions are done. Write a single `CopyTask` module so the semantics live in one place that Phase 2 and 3 reuse.

**Warning signs:**
"Proxy works, but my HTTP client hangs until timeout"; redis `PING` works but any two-phase command doesn't; one shared `done` flag in the copy code; `Stream::close()` called from a write-task error path; half-close only works on localhost tests.

**Phase to address:**
**Phase 1 (M0)** — core copy loop must pass the shutdown(WR) test. Re-verify in Phase 2 (FIN flag mapping survives mux) and Phase 3 (FIN survives the relay hop end-to-end).

---

### Pitfall 2: Conflating FIN with RST (T2)

**What goes wrong:**
Graceful shutdown and abort get collapsed into one "connection ended" event. If RST is surfaced as clean EOF: a remote that crashed mid-response looks like it finished — truncated responses pass silently upstream (the worst possible silent data corruption in a "transparent" tool). If FIN is converted into an abortive close: peers get `ECONNRESET` where a clean EOF is expected, apps log spurious errors, and buffered-but-unread data may be discarded. Additionally, a remote dial failure (ECONNREFUSED) on an already-accepted local connection must close the local socket promptly — a hang there is worse than either.

**Why it happens:**
TCP distinguishes read-EOF (FIN) from `ECONNRESET` (RST), but proxy error enums rarely keep the distinction, and mux libraries historically blurred it too: rust-yamux 0.8.1/0.9.0 fixed "premature stream resets" where late frames for properly-closed, already-dropped streams triggered a reset for the remote — a genuine FIN/RST race shipped in a mainstream mux.

**How to avoid:**
Two explicit paths in the copy loop: EOF → half-close the counterpart write side (Pitfall 1). `ConnectionReset`/RST → teardown now; optionally close the local side with `SO_LINGER(0)` to emit a real RST so the local app can distinguish. At the frame layer use FIN vs RST as separate flags (yamux spec: FIN = half-close, RST = immediate teardown with buffered data discarded; smux sends FIN via `CloseWrite`/`Close`). For "dial refused mid-accept": close the local socket immediately (a refused dial has no error channel back through established TCP — immediacy is the only honest signal), log it on the remote side.

**Warning signs:**
Apps see resets where they normally close cleanly; log spam of "connection reset by peer"; truncated replies accepted silently; local sockets hanging after remote dial failure; frame-level code with a single "close stream" function.

**Phase to address:**
**Phase 1 (M0)** — error classification in the direct-mode copy loop, plus the T2-style test (remote abort vs `close()` must produce distinguishable local behavior). Phase 2 wires FIN/RST into the mux adapter; Phase 3 adds the dial-failure fast-close path (overlaps T6).

---

### Pitfall 3: Nagle × delayed-ACK stall — TCP_NODELAY on every socket of every hop (T3)

**What goes wrong:**
Interactive middle-of-protocol latency dies: the classic Nagle+delayed-ACK interaction adds ~40 ms per RTT whenever a small final segment waits for an acknowledgment that the peer delays. Every added hop multiplies the chance. Symptoms: +40 ms redis `PING`, sluggish SSH keystrokes over the tunnel, request/response protocols with small trailing writes stalling.

**Why it happens:**
Three compounding reasons:
1. Proxies add hops, and **every** socket at **every** hop needs NODELAY: local app ↔ local proxy socket, the tunnel/transport connection, remote proxy ↔ service socket — a single missing one stalls that hop.
2. Accepted sockets do **not** inherit TCP_NODELAY from the listening socket — it must be set per-accept (the common Stack Overflow question title is literally "Does TCP_NODELAY get inherited through accept?" — the answer is no on Linux).
3. It's never noticed in benchmarks (bulk traffic fills buffers and masks the stall), so it ships broken.

Real confirmations: rathole only enabled TCP_NODELAY by default in v0.4.7, explicitly for "latency and interactive applications like rdp, Minecraft servers"; NVIDIA's OpenShell (an SSH-sandbox proxy) shipped with "high interactive latency" and fixed it by setting TCP_NODELAY on latency-sensitive TCP hops (issue #9 → PR #2220).

**How to avoid:**
One helper — e.g. `fn configure_tcp(stream: &TcpStream)` — called at every socket acquisition point: each accept at the local listener, each dial at the remote side, each tunnel/transport connection in both direct and relay modes. Never rely on listener inheritance; make it a code-level invariant (a lint/grep check that `set_nodelay` appears next to every accept/dial). Provide an opt-out per mapping for pure-bulk transfers (rathole's `nodelay = false` precedent) but default it on everywhere.

**Warning signs:**
Constant ~40 ms latency offsets on small request/response; latency that *disappears* under heavy load (batching masks it); latency scaling with number of hops; keystroke echo stutter.

**Phase to address:**
**Phase 1 (M0)** — all direct-mode sockets, both hops. Extend in Phase 2 (mux transport connection) and Phase 3 (relay-mode tunnel sockets); Phase 4 adds a latency regression test (redis ping-style) to CI.

---

### Pitfall 4: Unbounded buffering and missing backpressure (T4)

**What goes wrong:**
A slow consumer pauses; the proxy keeps buffering until OOM — or the opposite failure, bounded buffers with no pause logic that drop data or busy-spin. The relay is the amplifier: streams × per-stream buffers × peers. Conversely, over-aggressive window semantics can deadlock a healthy transfer.

**Why it happens:**
The natural async structure is `read → channel → write` with spawneked tasks, and unbounded channels are the tutorial default. Mux libraries genuinely differ in whether flow control stops the sender: yamux's `WindowUpdateMode::OnReceive` sends window updates the moment the window hits 0 — "window updates merely prevent head of line blocking but do not effectively exercise back pressure on senders" (buffer then grows until the max-buffer limit, then *resets the stream* — which was yamux 0.10's documented failure mode before OnRead became default). `WindowUpdateMode::OnRead` does backpressure, but its docs carry the explicit deadlock warning: both endpoints writing more than the receiver's window without reading → deadlock. smux's v2 writes literally block until the peer's window update arrives — backpressure propagated up into the application by design.

**How to avoid:**
- Every buffer is **bounded and attributable to a stream**; global memory bound = per-stream cap × max streams, and the relay enforces a connection cap too.
- Backpressure must propagate closed-loop through every hop: stream window → app copy loop stops reading the local socket → TCP receive window shrinks all the way to the original client. Silent drops violate byte-transparency; pushing back is always the default, drop only as an explicit last-resort policy.
- Choose the mux window mode deliberately (OnRead; and keep in mind its deadlock contract — fine for pullpipe because the copy loops always drain reads concurrently).
- Watch for the lost-wakeup pattern: `try_send` failures must pause the reader task, never drop bytes silently.

**Warning signs:**
Monotonically growing RSS with one paused client; stream resets in logs under slow consumers; window-update floods; a single stalled stream wedging everyone; deadlock when one stream payload exceeds the window with no concurrent read.

**Phase to address:**
**Phase 2 (M1)** mandatory (T4 acceptance: stall the far read side, observe bounded memory). Phase 3 re-audits the relay (its buffers are the amplification point). Phase 4: soak test with a stalled consumer.

---

### Pitfall 5: Mux frame-protocol design mistakes (stream-id reuse, FIN/RST ambiguity, window semantics)

**What goes wrong:**
Four classic sub-failures, all visible in yamux/smux history:
- **Stream-ID reuse / exhaustion.** 32-bit IDs split by initiator parity (yamux: client=odd, server=even, 0 reserved for the session). Wrapping or reusing an ID the peer still knows corrupts streams in undetectable ways; and when IDs run toward exhaustion the session must be torn down, not wrapped. Even without reuse, late frames addressed to a dropped stream used to trigger reset storms (yamux 0.8.1/0.9.0: "incoming frames for unknown streams are now ignored, instead of triggering a stream reset").
- **FIN/RST ambiguity at the frame layer.** Protocols with only a "close" primitive silently destroy half-close through the mux — this is exactly how T1 dies in Phase 2 even when Phase 1 was correct.
- **Window semantics.** The meaning of the *initial* window update (absolute vs additive) differed between yamux implementations so badly that fixing interop required four transitional releases with version flags (0.5.0→0.8.0) — a warning about how hard these semantics are to get right after the fact. Update cadence matters too: sending updates only when the window empties stalls single-dominant-stream transfers (yamux 0.9.0: "send window updates earlier, when half of the window has been consumed"). And yamux has per-stream windows but **no session-level window** — a design decision to copy or deliberately patch.
- **Frame size / interleaving.** One bulk stream's big frames starve interactive streams behind it (head-of-line). yamux 0.9.0 split frames at 16 KiB by default explicitly "for better interleaving of reads and writes between different substreams". Control frames must not queue behind data (smux sends window updates on a separate control channel class).

**Why it happens:**
These semantics look trivial until measured under load and mixed traffic; every hand-rolled "minimal mux" re-discovers each bug in production, usually after interop with the other end drifts.

**How to avoid:**
Adopt the library-with-history instead of writing a mux (decision D4): rust yamux has already lived through all of the above. Configure everything explicitly rather than relying on defaults: window-update mode, max stream window, max buffer size, max concurrent streams, keepalive ping, frame cap (16 KiB), read-after-close. Write one thin adapter that maps TCP-visible semantics (half-close, reset) onto mux flags — the control stream inside the mux is opened first and is the only privileged stream. If a custom control protocol (pairing/heartbeat/mapping table) rides the mux, keep it versioned with an explicit wire version from day one.

**Warning signs:**
Interop breakage between two builds of the same project; RST storms; transfers stalling behind bulk streams; ID counters approaching saturation in long-running sessions; "works locally, fails at load" reports.

**Phase to address:**
**Phase 0** — spike the mux library choice (yamux) and pin configuration. **Phase 2 (M1)** — FIN/RST adapter, window and limits configuration, mixed-traffic interleaving test. Phase 4 audits ID exhaustion and chaos behavior.

---

### Pitfall 6: Noise handshake pitfalls (pattern choice, key confirmation, PSKs)

**What goes wrong:**
A tunnel that is "encrypted" but not mutually authenticated, or actively exploitable:
- **Pattern choice silently decides who authenticates whom.** rathole's default `Noise_NK_25519_ChaChaPoly_BLAKE2s` authenticates only the *responder* (agent's static key is known to the initiator); the `N` in the initiator slot means the agent has no cryptographic knowledge of who is calling — which is why rathole layers mandatory per-service tokens on top. NN authenticates nobody. A paired tunnel needs both directions authenticated.
- **Invalid-ephemeral / zeros-key attack without key confirmation.** Noise spec §14 "Misusing public keys as secrets": an initiator can send an invalid ephemeral that forces an all-zeros DH output and complete a "successful" handshake without knowing the responder's static key. Key confirmation (an application-level proof, or a PSK/PAKE mix-in) is what closes this.
- **Static-to-static only, or reused ephemerals** → no forward secrecy, and the spec is explicit that ephemerals must be fresh every handshake.
- **PSK misuse.** Noise PSKs are fixed 32-byte, 256-bit-entropy secrets (§9, §14: "Pre-shared symmetric keys must be secret values with 256 bits of entropy"). Feeding a human pairing code in as the PSK yields an offline dictionary attack against the captured handshake. The psk pattern validity rules (no encrypted data after a `psk` token before an ephemeral has been sent) exist precisely to prevent catastrophic key reuse — don't improvise around them.
- **Truncation.** An attacker can truncate the transport-message stream; ending the session "when TCP closes" is attacker-controlled. Noise explicitly leaves termination signaling to the application (§13).

**How to avoid:**
Pick the pattern as a product decision, in writing: mutual static keys with per-tunnel ephemerals (e.g. `Noise_KK`/`Noise_XX` with pinned keys, or `KKpsk` variants) → both ends authenticated with forward secrecy. Derive a fresh session per tunnel (Noise's `ck` → `Split()` per direction — this is the "static keys + per-tunnel random session keys" requirement made concrete). Include the protocol name/version in the prologue to block rollback/downgrade (§14). If the pairing code is the only shared secret, do PAKE or channel-binding — never PSK-feed it. Handle handshake failure as connection-deny (fail closed), and count failures for rate limiting (Pitfall 8). Frame transport messages with the spec-recommended 2-byte length prefix (§13, §15.3 big-endian).

**Warning signs:**
"Encrypted" tunnel that any client binary can join; invalid keys accepted; ephemeral key generation stubbed in tests; someone suggests "just use the code as the shared key"; transport ends implicitly at FIN with no length framing.

**Phase to address:**
**Phase 3 (M2)** — handshake pattern decision + key-confirmation test (a wrong-keyed peer must not be able to distinguish handshake failure from success cheaply, and must never open the tunnel). Phase 4: security review and downgrade/rollback tests.

---

### Pitfall 7: Key management (static keys, session keys, forward secrecy)

**What goes wrong:**
- Static keys used as bulk-transport keys → one captured session key decrypts everything forever (no forward secrecy).
- Keys in config files copy-pasted and committed (rathole's noise config is base64 keys in TOML — fine as *generated* per-install identities, disastrous when a shared sample gets copied verbatim; also `remote_public_key` is *optional* there: omitting it degrades to unauthenticated encryption).
- Session state cloned across reconnects (reusing handshake/nonce state → catastrophic nonce-or-key reuse).
- Relay given key material "for debugging", defeating the dumb-relay property.
- No rotation story: a leaked static key is permanent.

**Why it happens:**
Static=long-term and session=transient are different lifecycles that get merged because "it encrypts" passes the checklist. Default-plaintext transports in the ecosystem (rathole `type = "tcp"` default, frp default no TLS) normalize skimping on the whole layer.

**How to avoid:**
Implement the blueprint's own requirement literally: static keys are *identity keys only* — used exclusively in handshakes; every tunnel performs fresh ephemeral DH and derives fresh session keys (forward secrecy both directions); handshake state and CipherStates are never persisted or resumed across reconnects. Generate static keys on first run into a `0600` file with a `keygen` subcommand; pin the peer's static public key at pairing time (trust-on-first-use as an explicit logged event). Support rotation: accept a small set of pinned keys during a window. The relay binary contains zero key-handling code paths — make it a compile-time absence, not a config flag. Respect nonce exhaustion (Noise `Rekey()` / session teardown).

**Warning signs:**
"keys" directory in the relay deployment; `remote_public_key` left default/empty in docs; same ciphertext on reconnect; rotation marked TODO; base64 blobs matching across hosts.

**Phase to address:**
**Phase 3 (M2)** — keygen, storage, pinning, per-tunnel session keys. Phase 4 — audit (git history scan for committed keys, redaction rules).

---

### Pitfall 8: Pairing-code security (one-time codes, brute-force resistance)

**What goes wrong:**
The zero-config pairing path — the product's main mode — gets brute-forced or silently undermined:
- Short codes (4–6 digits) with unlimited attempts at the relay: online guessing wins in minutes.
- Codes that are reusable: a second participant can join the same pairing later (or an attacker waits for reuse).
- Codes used as low-entropy PSKs: offline dictionary attack once a handshake is captured (Pitfall 6).
- Codes leaked into logs, QR screenshots, scrollback.
- Code-burn races: an attacker sends guesses as fast as the user's peer appears, or DoSes by burning the code.
- Unauthenticated failure feedback makes guessing statistically confirmable.

**Why it happens:**
Usability pushes codes short, and quick-tunnel tooling (trycloudflare-style one-time addresses, Codespaces SSH one-time codes) normalizes low friction. Pairing code = both the credential and (temptingly) the keying material, so designers overload it.

**How to avoid:**
- Entropy: ≥ 8 random decimal digits or a wordlist code (5–6 words); the space need not resist offline attacks if the handshake design is right — but make that explicit.
- One-time + TTL (e.g. 10 min): store only a hash server-side, delete on successful use.
- Rate limiting per NIST 800-63B-style rules: cap consecutive failed attempts per code, add per-IP cooldown/backoff, independent failure counters; make success/failure feedback identical in timing (constant-time compare).
- Bind the code into the handshake via channel binding / PAKE (e.g. mix a derived value into the prologue or use SPAKE2), never as the Noise PSK.
- Never log codes; `--quiet` pairing output; QR rendering not echoed to stdout scrollback.
- Alert on code-generation and on failed attempts at both ends.

**Warning signs:**
Unlimited retries with uniform responses; code still valid after successful pairing; code visible in debug logs; no expiry column in the pairing store.

**Phase to address:**
**Phase 3 (M2)** — pairing protocol with all of the above. Phase 4 — brute-force/TTL/rate-limit tests against the relay, leakage audit.

---

### Pitfall 9: Reconnection races, stale tunnels, listener lifecycle, fast-fail (T6)

**What goes wrong:**
Session lifetime > connection lifetime, and every stage of that transition has races:
- **Stale tunnels:** one end sees the connection die while the other still routes into a dead mux (TCP keepalive default is ~2 h — far beyond any NAT mapping lifetime). New local accepts succeed, then hang inside a zombie.
- **Duplicate sessions:** both ends reconnect after a NAT flap → two live tunnels, old one never evicted, streams randomly split across both; relay session table leaks.
- **Listener entangled with tunnel:** restarting the listener on tunnel loss causes bind races, port flaps, and bursts of local connection-refused. T6 requires the opposite: the listener survives the tunnel.
- **No fast-fail:** during an outage, accepts keep succeeding and connects hang until app timeout, instead of failing immediately.
- **Retry storms:** constant-interval retries (rathole's default `retry_interval = 1 s`) become reconnect churn that hammers the relay during outages and destabilizes NAT state.

**Why it happens:**
Heartbeats and session identity are bolted on late; NAT-reaped connections are impossible to see in local testing. The ecosystem is full of this pain: rathole documents explicit heartbeat knobs (`heartbeat_interval = 30`, `heartbeat_timeout = 40`, with timeout required to exceed interval), and Teleport needed a dedicated fix for stale reversetunnel connections (PR #62531, "agent side stale conn timeout").

**How to avoid:**
- App-layer heartbeat (ping) with timeout as the single liveness authority; a mutation-safe "session epoch" that increments per re-establishment.
- On tunnel death: RST every in-flight stream and its local socket; **do not** migrate streams in v1 (decide and document: no migration).
- Listener is bound once at startup and owned by the process, not by the tunnel; accepts during outage fail fast (immediate close — see Pitfall 2's dial-failure path) with the last tunnel error kept for diagnostics ("tunnel down 3 s — new connections refused").
- Reconnect with exponential backoff + jitter, capped; relay rejects sessions whose epoch is older than the current one for that pairing (newest wins), which also resolves simultaneous reconnects.
- Keepalive/backoff constants configurable, defaults conservative (interval < timeout, backoff >> 1 s).

**Warning signs:**
"Process alive but proxy dead" reports; duplicated sessions per pairing visible at the relay; hangs only during brief network flips; load spike at the relay right after an outage (thundering herd).

**Phase to address:**
**Phase 3 (M2)** mandatory (T6). Phase 1 lays groundwork: listener decoupled from connection lifecycle and a fail-fast accept path from day one. Phase 4: chaos tests (`kill -9` peer, `tc` loss, simulated NAT idle).

---

### Pitfall 10: Relay trust and abuse boundaries

**What goes wrong:**
"Dumb relay" is a property that must be *enforced*, or it becomes a MITM/disclosure point:
- Any plaintext or key material reaching the relay breaks the security model; the accepted loss from relay compromise must stay exactly: metadata + ciphertext (timing, sizes, identities, IPs).
- Mux framing (FIN/RST/control) that is *not* end-to-end protected lets the relay inject resets/truncations — an attacker at the relay manufactures "service is down" and nobody can tell it from a network fault.
- The relay's pairing surface is public: unlimited code guesses, handshake-processing DoS, connection floods, slow clients holding sessions, stream/mux exhaustion.
- The ecosystem's cautionary tale: chisel's server silently ignored its documented `AUTH` env var — "allows any unauthenticated user to connect … an attacker could MITM requests by connecting to a Chisel server and requesting to forward traffic" (CVE-2024-43798, CVSS 8.6, fixed in 1.10.0). A tunneling server that doesn't truly enforce identity becomes a public MITM platform, and the failure was invisible *even to operators who configured auth*.

**Why it happens:**
"Own infra" convenience; proving a negative (relay can't read) is hard without code-level review; pairing-surface threat models are rarely written down; auth bypasses of this kind ship without any observable user-facing symptom.

**How to avoid:**
- Relay routing works on opaque, non-decipherable IDs; cryptography crates behind `cfg` absent from the relay binary; commit to it in tests (a test/CI check that relay builds contain no private-key APIs).
- All mux/control framing rides inside the e2e-encrypted channel (Noise transport messages), so the relay can truncate but never forge or reorder undetected — and truncation remains distinguishable via authenticated termination (Pitfall 6).
- Pairing endpoint: code hashing + rate limiting (Pitfall 8), plus per-IP connection caps, max streams/sessions per pairing, handshake CPU budgets, and read timeouts on parked connections.
- Policy: per-service identity is mandatory and *checked at startup* — refuse config with no identity rather than silently skipping auth (the chisel lesson inverted).
- Remote-side audit logging covers what the relay legitimately cannot: source, target, byte counts (blueprint baseline).

**Warning signs:**
Key files present in relay deploy bundles; "can't connect due to key" issues being fixed *at the relay*; relay restarts that silently kill tunnels; pairing-failure rate anomalies.

**Phase to address:**
**Phase 3 (M2)** core. Phase 2's stream/buffer limits (Pitfall 5) already set the relay's DoS surface. Phase 4: adversarial review + caps tuning.

---

### Pitfall 11: DNS / address resolution on the wrong side (T5)

**What goes wrong:**
- A name resolved on the local machine instead of the remote agent forwards to the *wrong host*: internal DNS names, `/etc/hosts` entries, and most insidiously "127.0.0.1"/"localhost" — each end's loopback is a different machine, and in single-machine development the bug is invisible.
- Resolving once at startup pins stale IPs and breaks dynamic DNS/hosts changes.
- IPv4/IPv6 mismatch between the two environments ("localhost" may prefer `::1`, listener tied to `127.0.0.1` only).

**Why it happens:**
The pipeline looks symmetric; frameworks differ historically (frp resolves `local_ip` on the frpc/remote side, which trips people up — the "frp 通过IP代理的一些坑" articles exist precisely because operators assume client-side resolution; `ssh -L` documents that the destination host is resolved by the remote machine). Tests that run both ends on one host can never catch it.

**How to avoid:**
Hard rule: the mapping's target is an *opaque string* to the local side. The remote agent resolves it (with the remote host's resolver, search domains and hosts file) **at each dial** — no startup caching beyond the OS resolver. Log the resolved address per dial (feeds the audit log). The local side only enumerates ports. Test fixture: a hosts-file/DNS entry that resolves differently on the two ends; assert connections land on the remote meaning (this is T5's acceptance verbatim).

**Warning signs:**
Config targets named `localhost`/`127.0.0.1` that "work on my machine" but fail deployed; users asking why dynamic DNS changes need a restart; hostnames resolving differently after migration to another network.

**Phase to address:**
**Phase 1 (M0)** — resolution happens in the remote dial path by construction (plus the dual-meaning hosts test). Regression re-check in Phase 3 (agent-side dialing) and Phase 4.

---

### Pitfall 12: Binding & privilege security (127.0.0.1 default, privileged ports)

**What goes wrong:**
- Default wildcard bind (0.0.0.0) turns the tool into an open proxy into whatever the remote mapping points at — with byte-transparent forwarding this is arbitrary access to a private service. The ecosystem normalizes it (rathole's README examples bind `0.0.0.0`), but in a no-auth direct mode the *bind scope is the access control*.
- Privileged ports (< 1024): bind fails as non-root; the three bad responses are running as root forever, wrong/half-applied setcap, or an opaque permission error that wastes an hour.
- IPv4-only `127.0.0.1` binding while peers resolve `localhost` to `::1`.
- Restart fights TIME_WAIT without `SO_REUSEADDR`.

**Why it happens:**
Demo-first defaults; privilege handling arrives only at first real deployment; examples mutate into configs.

**How to avoid:**
- Hard default bind `127.0.0.1` (and `::1` alongside, or document the v4-only choice). Explicit `--host`/`--bind` opt-in for anything wider, with a warning that mentions the access-control implications.
- Startup validation: privileged port + no capability → fail early with an actionable error listing the three sanctioned options (run via `sudo` for the bind only is not one of them; point at `setcap cap_net_bind_service=+ep` on the binary, or systemd's `AmbientCapabilities=CAP_NET_BIND_SERVICE` / `CapabilityBoundingSet`, or socket activation). Never default to root.
- `SO_REUSEADDR` on the listener (restart friendliness); document the M0 fact: direct mode has no pairing, so binding 0.0.0.0 in direct mode = intentionally open.
- Same policy at the relay's public listens (caps + loud warnings).

**Warning signs:**
Tutorials/examples in-tree that bind 0.0.0.0; startup errors for ports < 1024 that don't name the port/privilege cause; scanners finding an open relay; ports refusing reuse on restart.

**Phase to address:**
**Phase 0/1** — defaults + startup validation live in the scaffold and M0's listener code. **Phase 4 (M3)** — systemd/launchd units with hardening (AmbientCapabilities, NoNewPrivileges, ProtectSystem), privilege documentation, privileged-port UX polish.

---

### Pitfall 13: Copy-loop and acceptor lifecycle robustness

**What goes wrong:**
The "small" errors that kill long-running tools:
- A per-stream error unwinds the accept loop (or the process) → one malicious/broken client downs the whole service.
- EMFILE/resource exhaustion at accept → hot error loop, log flood.
- Task leaks: clients connect and never send; streams pile up with no idle limits (the public internet *will* scan any non-loopback bind).
- Half-open dials (Pitfall 2/9): accepted local socket that never gets a dial result.
- Shutdown ordering: dropping the write task without flushing loses the response tail; finishing "both directions done" before both are flushed truncates cleanly.
- Heartbeat/control traffic sharing one ordered stream with bulk data → control stalls behind it.

**Why it happens:**
Happy-path tests; "one task per stream" makes error-per-stream isolation non-obvious; async cancel-on-drop silently abandons buffered state; copier helpers hide their error semantics (e.g. `copy_bidirectional` returns on first error while the other direction may still hold unflushed data).

**How to avoid:**
- Listener task owns only accepting; per-stream work is spawned and *isolated*; accept errors are logged at a throttled rate, never fatal.
- Every stream leg gets a timeout policy: dial timeout, idle read timeout, mux keepalive — and a drop guard that half-closes properly (Pitfall 1) rather than abandoning.
- Errors are always classified (EOF vs RST vs timeout) and mapped to the right teardown (Pitfall 2); instrument per-stream byte counts for the audit log (double duty: leak detection).
- Tests that kill each side at every lifecycle stage (mid-handshake, mid-copy, post-FIN, during dial).

**Warning signs:**
"Proxy dies when client aborts mid-request"; task/fd growth under scanner traffic; log floods on resource exhaustion; telemetry showing streams that never close.

**Phase to address:**
**Phase 1 (M0)** — hardened accept/copy skeleton (it is the foundation everything else reuses). Phase 2 extends teardown through the mux; Phase 3 adds dial-fail fast-close and heartbeat; Phase 4: soak + chaos.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Unbounded `mpsc` channels between copy tasks | 10 minutes saved in M0 | OOM/slow-consumer death at the relay; usually survives dev but fails in the field where it's hardest to debug | Never (bounded + pause is ~5 extra lines with tokio) |
| Hand-rolled "minimal" mux instead of yamux | No dependency, full control | Re-learns Pitfall 5's entire history (FIN flags, window semantics, interleave, reset storms) | Only if a spike proves yamux can't express half-close; otherwise never |
| Plaintext-default transport with optional crypto | Ships fast, debugs easily | Permanent downgrade path, undefends the dumb-relay property, "it was encrypted in dev" confusion | Direct mode on a trusted LAN only, and never silently — a startup warning must say it |
| Resolve the target address at config load | One less allocation | Stale/hosts-wrong dials, violates T5 | Never — per-dial resolution is the requirement |
| Heartbeat disabled "we're same-machine anyway" | One less timer | NAT reaps the idle connection at first real deployment; zombie tunnel | Never ship a default-off heartbeat in relay mode |
| `unwrap()`/`expect` on accept/read paths | Clean prototype code | Process abort on network noise; the tool's whole value is uptime | Phase 0 spikes only; banned from Phase 1 |
| One global 8 KiB buffer for the copy loops | Reuses helper defaults | Buffers/flow state shared across streams when mux lands; conflation bugs | Never past Phase 1; per-stream buffers required for T4 |
| Migrating in-flight streams across reconnects | "Seamless" outages | Enormous state machine: replay, dedup, ordering — weeks of work for a niche win | Not in v1; RST-in-flight streams and document it (Pitfall 9) |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| `tokio::io::copy_bidirectional` | Assuming it handles everything; not classifying the returned error (on error it aborts, and "some data may be lost") | Use it in M0 for the TCP↔TCP legs, but inspect the error: EOF-vs-reset classification drives the teardown (Pitfalls 1–2); for mux-backed endpoints write the two-loop variant that calls the mux stream's half-close |
| rust `yamux` config | Defaults assumed safe: `WindowUpdateMode::OnRead` deadlocks if both ends write > window without reading; late frames to dropped streams historically reset the peer; initial window semantics differed from hashicorp-yamux | Set explicit `Configuration`: window mode, max window, max buffer, max streams, keepalive, frame cap; interop-test against a second implementation if interop ever matters |
| `smux` (if selected instead) | Assuming half-close; concurrent writes | Half-close via `CloseWrite` (FIN); one writer per stream (concurrent `Write` interleaves frames non-deterministically); flow control blocks `Write` — that *is* the backpressure |
| `snow` / Noise crates | Pattern string typos silently select a weaker pattern; PSK handed a non-32-byte/low-entropy value | Pattern names from constants; assert PSK length/entropy; keep the handshake-hash channel binding (§11.2) for post-pairing proof |
| `tokio::net::TcpListener` | Assuming accepted sockets inherit TCP_NODELAY | Set NODELAY per accept in the shared `configure_tcp` helper (Pitfall 3) |
| systemd (Phase 4) | Running as root for port 80; service restart flaps the listener | `AmbientCapabilities=CAP_NET_BIND_SERVICE` or socket activation; hardening (`NoNewPrivileges`, `ProtectSystem`); listener owned by the long-lived service |
| Relay deployment | Tunnels share the relay's keychain "for TLS termination" | Relay does no termination; e2e encryption means relay transports can be raw — keep the pairing control channel TLS-only if the relay exposes anything over the web |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Nagle × delayed-ACK (Pitfall 3) | Fixed ~40 ms stalls on short request/response | NODELAY on every socket of every hop | Immediately: first interactive/small-write protocol |
| Head-of-line blocking in the mux | Interactive streams stutter behind bulk transfers | 16 KiB frame cap + early window updates; control frames on a separate class | Second concurrent service / mixed traffic |
| Unbounded buffering (Pitfall 4) | RSS grows with slowest consumer; stream resets at buffer cap | Bounded per-stream buffers, closed-loop backpressure | First slow consumer (mobile, chained hops) — often the user's own |
| Reconnect churn (Pitfall 9) | Relay CPU + session-table growth after outages | Exponential backoff + jitter, epoch, stale-session eviction | First network flap (wifi handoff, NAT reboot) |
| Per-byte work on the relay path | Relay CPU ceiling far below wire speed | Relay = header-strip + counter + forward; zero parsing | High-bandwidth single-stream transfers through relay |
| Resolution at startup (Pitfall 11) | Stale or wrong-host dials | Per-dial resolution on the agent | DNS/hosts changes, then only diagnosed after redeploys |

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| Silent plaintext fallback when crypto config fails | Complete MITM, invisible to users | Fail closed; refuse to start; rathole's plaintext *default* is the anti-example |
| Wildcard default bind (0.0.0.0) | Open proxy into the private network | Hard default `127.0.0.1`; explicit opt-in + warning |
| Low-entropy pairing code, unlimited tries | Tunnel hijack in minutes | ≥ 8 digits/word codes, one-time, TTL, per-code + per-IP throttling (NIST 800-63B style) |
| Pairing code used as Noise PSK | Offline dictionary attack on captured handshake | 256-bit PSKs only; PAKE/channel-binding for the code |
| Optional/ignored auth config | Silent no-auth (CVE-2024-43798: any user could connect and hijack forwards) | Identity mandatory, validated at startup, refusal loud |
| Static-only transport keys / reused ephemerals | No forward secrecy; replay | Fresh ephemeral DH per tunnel; static keys handshake-only |
| Keys on the relay; codes in logs | Relay compromise = plaintext; code leak = pairing hijack | Compile-time keyless relay; redaction rules; `--quiet` pairing |
| Accepting invalid/malformed handshake keys | "Successful" handshake without knowing the peer (zeros-key attack) | Key confirmation; treat auth failure as counted, rate-limited event |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Opaque startup error for privileged ports | Hour-long "why won't it bind" | Error names the port and the sanctioned fixes (setcap / systemd capability / socket activation) |
| Silent tunnel death | "Worked yesterday" mysteries | Status line with heartbeat age and outage fast-fail semantics; last-error on the listener |
| Pairing code scrolled into terminal history/QR in screenshots | Credential leak by habit | `--quiet` pairing output, one-time display, expiry stated, log redaction |
| Cannot tell which end failed mid-stream | Fault attribution impossible | Remote-side audit log (source, target, bytes) + classified teardown reasons |

## "Looks Done But Isn't" Checklist

- [ ] **M0 half-close (T1):** shutdown(WR) test passes — but verify it again after the mux lands; the mux is where it silently dies.
- [ ] **M0 NODELAY (T3):** set on dialed sockets — but is it set on the **accepted** sockets and the tunnel connection, i.e. *every* socket on *every* hop?
- [ ] **M0 FIN/RST (T2):** remote `close()` vs remote RST produce distinct local behavior; dial-refusal closes the local socket fast rather than hanging.
- [ ] **M1 mux:** data flows — but does FIN map to FIN (not full close), RST to RST, and are window mode/buffer caps set explicitly?
- [ ] **M1 flow control (T4):** stalled far-side reader → memory stays bounded; verification includes the relay path, not just direct mode.
- [ ] **M2 encryption:** handshake completes — but with key confirmation? fresh ephemerals? pattern that authenticates *both* ends? protocol name in prologue?
- [ ] **M2 pairing:** code is one-time with TTL and throttling; stored as a hash; never appears in logs; not PSK-fed.
- [ ] **M2 reconnect (T6):** listener survives tunnel death; outage accepts fail fast; heartbeat exists and its timeout exceeds its interval; stale sessions evicted; duplicate reconnects resolve to one winner.
- [ ] **M2 relay:** relay binary builds with no crypto-key APIs; framing integrity-tested against relay injection/truncation.
- [ ] **M3 polish:** units run unprivileged with capabilities/socket activation; audit logs show source/target/bytes; startup validation covers ports, resolves, and required identity.

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| Half-close mishandling (1) | MEDIUM | Rebuild the copy loop around directional shutdown; re-run T1 tests at every phase boundary |
| FIN/RST conflation (2) | MEDIUM | Introduce a classified teardown enum through every layer; add remote-abort tests |
| Nagle stall (3) | LOW if caught pre-ship, HIGH as reputation damage | Audit every socket acquisition point; latency regression test |
| Unbounded buffering (4) | MEDIUM (design affects all layers) | Bound the buffers, add the stalled-consumer test, re-audit relay |
| Mux design mistakes (5) | HIGH once interop drifts | Adopt a library w/ history (yamux); pin config; wire-version the control protocol |
| Noise/keys (6–7) | HIGH if keys leaked | Fail closed, rotate keys, rebuild pairing trust; key hygiene audit |
| Pairing-code bypass (8) | LOW-MEDIUM | Correct in relay: single-use enforcement + throttle metrics already visible |
| Reconnection races (9) | MEDIUM | Add heartbeat + epoch; evict stale sessions; chaos tests |
| Relay trust (10) | MEDIUM | Audit relay surface, caps, and keyless build; write the relay threat model |
| Wrong-side resolution (11) | LOW | Move resolution into the agent dial path; add the dual-hosts fixture |
| Binding/privilege (12) | LOW | Default-bind fix + startup validation + docs; update examples |
| Copy-loop robustness (13) | MEDIUM | Isolate accept loop; classify errors; drop guards; soak tests |

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| 1. Half-close as full close (T1) | Phase 1 (M0) core | shutdown(WR) client still reads full response; re-run in M1/M2 |
| 2. FIN vs RST conflation (T2) | Phase 1 (M0) | Remote `close()` vs RST → distinguishable local outcome; dial-fail closes fast |
| 3. Nagle × delayed-ACK (T3) | Phase 1 (M0) | redis-ping-style latency before/after; grep that every accept/dial sets NODELAY |
| 4. Unbounded buffering (T4) | Phase 2 (M1) | Pause far read side → bounded RSS/queue depth; deadlock-free window mode |
| 5. Mux frame-protocol mistakes | Phase 0 spike + Phase 2 config | Mixed-traffic interleave test; FIN/RST adapter tests; explicit config audit |
| 6. Noise handshake pitfalls | Phase 3 (M2) | Key-confirmation test; wrong-key peer cannot complete; prologue/version binding |
| 7. Key management | Phase 3 (M2) | keygen/0600 storage; fresh session keys per tunnel; no keys on relay build |
| 8. Pairing-code security | Phase 3 (M2) | Throttle/lockout tests; single-use + TTL enforced at relay; no code in logs |
| 9. Reconnection races (T6) | Phase 3 (M2) (+ Phase 1 groundwork) | Kill tunnel → fast fail → restore; stale eviction; no duplicate sessions |
| 10. Relay trust boundaries | Phase 3 (M2) (+ Phase 2 caps) | Keyless relay build check; injection/truncation tests; pairing abuse caps |
| 11. Remote-side resolution (T5) | Phase 1 (M0) | Dual-meaning hosts fixture lands connections remotely |
| 12. Binding/privilege security | Phase 0/1 (defaults) + Phase 4 (M3) | 127.0.0.1 default; 0.0.0.0 requires explicit flag+warning; privileged-port UX |
| 13. Copy-loop/acceptor robustness | Phase 1 (M0) | Kill-at-every-stage tests; EMFILE/log-flood tests; no task leaks under scanner noise |

---

## Sources

**Half-close / FIN / RST:**
- tokio `copy_bidirectional` docs — EOF → `shutdown()` on counterpart, other direction continues; on error aborts, data may be lost: https://docs.rs/tokio/latest/tokio/io/fn.copy_bidirectional.html
- rust-yamux CHANGELOG — half-closed streams support (PR #38 / v0.1.7); premature stream resets on late frames fixed in 0.8.1/0.9.0: https://docs.rs/crate/yamux/0.10.2/source/CHANGELOG.md
- tailscale-rs commit: "propagate TCP half-close via a ShutdownWrite command": https://github.com/GeiserX/tailscale-rs/commit/ca99cd1c6b3c51f3861020a26396165c5cdd0bb1
- microsandbox PR #1181: "propagate guest TCP half-close to proxy tasks": https://github.com/superradcompany/microsandbox/pull/1181

**TCP_NODELAY / Nagle:**
- rathole README — "From v0.4.7, rathole enables TCP_NODELAY by default" for interactive apps (RDP/Minecraft); `nodelay` per-transport/per-service knobs: https://raw.githubusercontent.com/rapiz1/rathole/main/README.md
- NVIDIA OpenShell issue #9 ("high interactive latency due to missing TCP_NODELAY") fixed by PR #2220 ("set TCP_NODELAY on latency-sensitive TCP hops"): https://github.com/NVIDIA/OpenShell/issues/9 / https://github.com/NVIDIA/OpenShell/commit/8c7dd148a9e6360c9d5b2830e339a0dc4b3f3032
- Stack Overflow: "Does TCP_NODELAY get inherited through accept?" (accepted sockets must be configured individually): https://stackoverflow.com/questions/47976215/does-tcp-nodelay-get-inherited-through-accept
- Stuart Cheshire, "It's the Latency, Stupid" — canonical Nagle/delayed-ACK 40 ms interaction analysis (1996): rescomp.stanford.edu

**Mux / flow control:**
- yamux specification — SYN/ACK/FIN/RST flags; 32-bit stream IDs split by initiator parity, 0 reserved; 256 KiB initial per-stream window; no session window: https://raw.githubusercontent.com/hashicorp/yamux/master/spec.md
- yamux `WindowUpdateMode` docs — OnReceive does not exercise backpressure; OnRead deadlock contract when both ends write > window: https://docs.rs/yamux/0.9.0/yamux/enum.WindowUpdateMode.html
- rust-yamux CHANGELOG — initial-window-update absolute-vs-additive interop migration (0.5.0→0.8.0, issue #92); half-consumed-window updates and 16 KiB frame splitting in 0.9.0; OnRead default in 0.10.0: https://docs.rs/crate/yamux/0.10.2/source/CHANGELOG.md
- smux `stream.go` — `CloseWrite` half-close (FIN), v2 sliding-window flow control with blocking `Write` propagating backpressure, control-channel window updates: https://raw.githubusercontent.com/xtaci/smux/master/stream.go

**Crypto / Noise:**
- Noise Protocol Framework spec (rev 32/34) — §9 PSK mode & validity rule; §11.2 channel binding via handshake hash; §13 application responsibilities (truncation, 65535-byte messages, 2-byte length prefix); §14 security considerations (PSKs must be 256-bit entropy; invalid-ephemeral zeros-key attack; fresh ephemerals; nonce reuse; rollback/prologue); §15.3 big-endian lengths: https://git.zx2c4.com/noise/plain/noise.md
- rathole README transport docs — default pattern `Noise_NK_25519_ChaChaPoly_BLAKE2s`, pinned `local_private_key`/`remote_public_key` (base64, optional → degrades), default transport plaintext TCP: https://raw.githubusercontent.com/rapiz1/rathole/main/README.md
- NIST SP 800-63B — OTP/verifier throttling: limiting consecutive failed attempts, lockout/cooldown semantics: https://pages.nist.gov/800-63-3/sp800-63b.html

**Auth / pairing / relay / reconnect:**
- CVE-2024-43798 (GHSA-38jh-8h67-m7mj) — chisel server never read documented `AUTH` env var → unauthenticated connect, MITM via forwarded ports; fixed 1.10.0; CVSS 8.6: https://vulnerability.circl.lu/vuln/cve-2024-43798
- Teleport PR #62531 — "[v18][reversetunnel] agent side stale conn timeout" (stale reverse-tunnel connection eviction): https://github.com/gravitational/teleport/pull/62531
- rathole README — heartbeat (`heartbeat_interval` 30 s / `heartbeat_timeout` 40 s, timeout must exceed interval) and `retry_interval` 1 s default (reconnect churn baseline): https://raw.githubusercontent.com/rapiz1/rathole/main/README.md
- Tailscale security docs — relay (DERP) sees metadata + ciphertext only; WireGuard end-to-end encryption: https://tailscale.com/security

**Resolution / binding / ops:**
- OpenSSH `ssh(1)` — `-L` destination resolved by the remote machine: https://man.openbsd.org/ssh#L
- frp docs — `local_ip`/domain resolution semantics on the frpc side: https://gofrp.org/en/docs/ — plus practitioner write-up of resolution pitfalls: https://developer.aliyun.com/article/1477037
- Linux `capabilities(7)` / systemd.exec — `CAP_NET_BIND_SERVICE`, `AmbientCapabilities`, socket activation for privileged ports: https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html#Capabilities=

---

*Pitfalls research for: pullpipe (transparent TCP port-forwarding / reverse tunneling)*
*Researched: 2026-10-20*