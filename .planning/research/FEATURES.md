# Feature Research

**Domain:** TCP port forwarding / reverse tunneling tools (single-user CLI, Rust, no GUI)
**Researched:** 2026-10-20
**Confidence:** HIGH

Scope note: this maps the feature landscape of the domain (rathole, bore, frp, chisel, ngrok, Tailscale, ssh -L) onto pullpipe's axes — table stakes, differentiators, anti-features — with complexity and inter-feature dependencies. For this tool, table stakes are defined by the blueprint's transparency checklist (six requirements T1–T6, paraphrased in the notes below): byte-stream fidelity *is* the product, not a bolt-on. Facts for the four open-source tools were verified against their READMEs fetched directly; ngrok/Tailscale doc hosts block non-browser fetches, so those columns rest on their official doc indexes plus long-established platform architecture and are corroborated by the internal blueprint's industry-reference section (see Sources).

## Feature Landscape

### Table Stakes (Users Expect These)

Features users assume exist. Missing these = the tool feels broken. For pullpipe, most of these are the T1–T6 transparency requirements — the two classic death points are half-close and Nagle's algorithm, both easy to miss in a quick implementation.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Transparent forwarding loop: local accept → remote dial → concurrent bidirectional copy | The core promise of every product in the landscape; nothing else matters without it | LOW | M0. tokio pump in both directions; the far address is dialed per accepted flow by the remote agent |
| Half-close propagated per direction (T1) | One side EOFing must not kill the reverse direction — EOF-delimited request/response protocols (postgres, redis, HTTP streaming) live on this | MEDIUM | chisel ships it explicitly (changelog); ssh -L has it; the most common naive-implementation death point |
| FIN vs RST kept distinct (T2) | A reset and a graceful close mean different things to the peer application; collapsing them corrupts semantics invisibly | LOW | Distinct frame kinds; verified by divergence tests against a real target socket |
| TCP_NODELAY on both inner sockets (T3) | Nagle × delayed-ACK compounds ~40 ms per request/response round trip on interactive/short-request protocols | LOW | rathole made it the default in v0.4.7; cheap to set, catastrophic to forget — the second classic death point |
| Target address resolved on the remote side (T5) | `127.0.0.1:5432` must mean the *remote* machine's service; remote hosts-file and intranet DNS names must work | LOW | Dial happens where the agent runs; frp resolves the same way. Easy to get wrong by pre-resolving locally |
| Stream-level flow control keeps buffers bounded (T4) | A slow consumer must not balloon memory; NAT/firewall stalls are routine in the target scenarios | MEDIUM | Per-stream window in the mux framing. chisel's pre-auth message-size cap and frp's bandwidth knobs are neighboring techniques, not the same guarantee |
| Reconnect with a persistent local listener (T6) | Tunnels must survive network flaps. chisel auto-reconnects with exponential backoff + keepalive ping timeout; ssh -L just dies (hence autossh exists) | MEDIUM | In-flight flows fail fast and loudly during an outage; the listener never closes; new flows work immediately after recovery |
| Encryption of tunneled traffic in relay mode | chisel encrypts always (SSH protocol); Tailscale is WireGuard end-to-end; bore encrypts nothing and documents that. An unencrypted relay is a data leak | MEDIUM | Static key + per-tunnel session key; hard prerequisite of both the dumb-relay guarantee and safe pairing |
| Authenticated endpoint registration | rathole makes per-service tokens mandatory; frp defaults to a shared token; nobody ships an open relay | MEDIUM | pullpipe's one-time-code pairing doubles as registration + auth — no config files to copy between machines |
| Loopback binding by default | ssh -R binds the remote side to loopback unless GatewayPorts is enabled; wider exposure turns a personal tool into a public service | LOW | Hard default `127.0.0.1`; non-loopback bind requires an explicit flag plus a warning; ports < 1024 fail at startup with a clear error |
| CLI with --help, one static binary covering all roles | bore's entire ergonomic is `bore local PORT --to HOST`; the install story is the adoption story | LOW | Same Rust binary runs as local, remote, or relay via a flag/arg |
| Logging; remote-side per-flow audit record | rathole is env-level driven; chisel logs sessions and failed logins. "Safe to expose at home" needs a record of what came through | LOW | Remote agent logs source, target, bytes per flow (security baseline; M3 polish) |
| Heartbeat / keepalive | Idle tunnels are silently reaped by NAT boxes (chisel: 25 s keepalive + ping timeout; rathole: 30 s heartbeat) | LOW | Required by reconnect detection; also keeps NAT mappings warm |

### Differentiators (Competitive Advantage)

The three edges pullpipe claims over the landscape: the exit port lives on the user's own machine (not on a server), the relay cannot read traffic by construction, and pairing needs no configuration files or accounts.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| Nomadic exit: listener lives on the user's own machine, bound to its 127.0.0.1 | Every other product lands the public port on the server or edge — rathole/frp/bore bind server-side, ngrok lands on its edge. pullpipe instead brings the far socket to whichever laptop you are using right now | MEDIUM | Inverts who dials vs who listens; pairs with the T6 listener-persists property; no public surface ever exists, no server-side port allocation |
| Dumb relay: zero plaintext visibility by construction | ngrok terminates TLS at its edge and therefore sees plaintext; rathole's default transport is unencrypted TCP. Here a relay compromise is worth metadata + ciphertext only | MEDIUM | End-to-end crypto on both legs; the relay only splices streams by routing ID — no keys, no termination, no content logging |
| Zero-config one-time-code pairing (optionally QR) | All competitors ship credentials: rathole two config files + per-service tokens, frp a token on both sides, chisel fingerprint pinning + authfile, ngrok an account authtoken. pullpipe requires reading a short code | MEDIUM–HIGH | Public-key exchange authenticated by the one-time code; the code must bind the exchanged keys or the relay can play man-in-the-middle — that binding is the delicate part |
| One protocol, two topologies: direct and relay are modes, not forks | frp needs frps even for its P2P mode; rathole is always server-mediated. "Direct when reachable, relay otherwise" is just a dial target here | MEDIUM | A protocol-design decision (blueprint D2) that is cheap at runtime: same mux + framing, relay simply unused |
| One binary, three roles, nothing sensitive to place on the server | rathole/bore/chisel are also single-binary, but still require pre-shared secrets on both sides; pairing + role flags means no key material is ever copied onto the relay | LOW | Hygiene feature that the pairing design makes possible; same artifact, different flag |

### Anti-Features (Commonly Requested, Often Problematic)

Deliberately not built. Grounded in frp's sprawling inventory (the cautionary tale), chisel's optional modes, rathole's explicit out-of-scope rationale, and ngrok's platform model.

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| HTTP/HTTPS virtual hosting, subdomains, header rewrite, URL routing (frp) | "Expose web services by name" | rathole's out-of-scope doc: this re-invents nginx inside a forwarder; L7 inspection breaks byte transparency | Run nginx/caddy next to the tunnel — the tool stays an L4 byte pipe |
| UDP / QUIC / KCP transport now | DNS, QUIC-only services, "lower latency" transports | frp ships three transports and chisel's UDP section alone (associations, deadlines, fragmentation, size caps) shows the real surface; multiplies state handling everywhere | Extension slot (blueprint D3): transport/endpoint type changes only, protocol untouched |
| STUN hole-punching direct P2P (frp xtcp) | Cut the relay out of the cheap path | frp's own docs admit it fails on many NAT types and suggest falling back; brings a discovery/STUN stack for marginal single-user value | Direct mode covers reachable cases; relay covers the rest |
| Dashboard, admin UI, dynamic-config API, Prometheus metrics | frp's dashboard is its most visible feature | rathole explicitly leaves dashboards out-of-scope to be built outside the daemon; violates the no-GUI single-user shape and is a maintenance magnet | Structured logs + a `status` subcommand |
| Multi-user auth, ACLs, OIDC (frp, chisel authfile, ngrok) | Team and enterprise use | chisel's authfile shows the real cost — regex ACLs, live-reload semantics, breaking changes between versions; a single-user tool has no second user to authorize | The loopback bind *is* the access control; trusted parties use SSH on the machine itself |
| Load balancing groups, health checks, connection pooling (frp) | High-availability fan-out | Pure configuration surface for one user with a handful of one-to-one mappings; per-flow dialing already isolates failures | Simplicity; restart is the failover strategy at this scale |
| Plugin system: socks5, static_file, http_proxy (frp, chisel SOCKS modes) | "One tool for everything" | Every plugin is a second product to maintain; SOCKS/stdio modes silently turn the tool into a generic proxy with different semantics | The one plugin-shaped need (remote unix socket endpoint, docker.sock-class) is a dedicated cheap extension slot (§0.1) |
| TLS-terminating edge / managed platform (ngrok model) | Reserved public addresses, zero server ops | Terminating TLS at a third party's edge means they see plaintext — the exact opposite of the dumb-relay guarantee; the real product there is the platform, not the tunnel | Self-host the dumb relay on any cheap VPS; the relay is dumb enough to trust |
| Certificate-management UX (frp pkcs12/CA chains, chisel LetsEncrypt) | Familiarity with TLS | This is exactly the operational friction zero-config pairing exists to remove; certificate lifecycle is the problem, not the feature | Noise-style key exchange bootstrapped by the one-time code |
| Surviving path changes for in-flight TCP flows | "Make reconnects invisible" | No product in the landscape actually migrates live TCP semantics across a dead link; attempting it produces a lying transport | Fast-fail design (T6): existing flows fail quickly and loudly, new flows are instant after recovery |

## Feature Dependencies

```
[copy loop: accept → dial → bidirectional pump]                      (M0)
    ├──requires──> [per-direction half-close (T1)]            *ship together*
    ├──requires──> [FIN-vs-RST framing (T2)]                  *ship together*
    └──requires──> [TCP_NODELAY on both sockets (T3)]         *ship together*

[multiplexing: 1 control stream + N data streams]                     (M1)
    ├──requires──> [frame format: stream_id | data | FIN | RST | window]
    └──enables──>  [flow control / bounded buffers (T4)]
                          └──requires──> [the mux framing above]

[keepalive / heartbeat]
    └──enables──>  [reconnect + persistent listener (T6)]
                          └──requires──> [session-key reuse across reconnects]

[pairing: one-time code/QR → public-key exchange]                     (M2)
    ══co-dependent══> [e2e encryption: static key + per-tunnel session key]
        the code authenticates the exchanged keys;
        without encryption the code protects nothing (the relay could MITM)

[relay mode]  ──requires──>  [mux] + [encryption] + [pairing rendezvous table on the relay]
[dumb-relay property]  ──requires──>  [e2e encryption]
[dumb-relay property]  ──conflicts──>  [TLS termination at the edge]

[QR rendering]  ──enhances──>  [pairing]      (display-only, can never gate a phase)

[remote-side audit log]  ──requires──>  [remote agent dial layer]
        (log at flow-lifecycle events)

[direct mode]  ──requires──>  only [copy loop + T1 + T2 + T3]     (M0; no mux, no crypto)

[L7 rewriting / pooling / TLS-at-edge]  ──conflicts──>  [byte transparency + dumb relay]
```

### Dependency Notes

- **Multiplexing precedes the relay.** The relay splices two multiplexed tunnels, and the frame format is where stream_id and window live — so all M0 semantic work is reused, not reworked. A bore-style separate-TCP-stream-per-flow hack is a legitimate M0 shortcut but must be treated as throwaway.
- **Pairing and encryption are co-dependent; encryption lands with or before pairing.** Pairing authenticates the key exchange; encryption is what makes the relay dumb and the pairing meaningful. Pairing without encryption = ngrok's model (the middle can read); encryption without pairing = rathole's model (config-file key distribution). They ship as one unit (M2).
- **Keepalive precedes reconnect.** T6's outage detection is heartbeat-timeout-driven — chisel's ping-timeout lesson: sleep/wake, NAT expiry, and server restart all look identical to a dead peer. Reconnect consumes that signal; session keys must persist across reconnects or recovery would force re-pairing.
- **M0 is the prefix of everything.** Direct mode hardens copy/T1/T2/T3 semantics with the smallest blast radius; relay mode reuses the same accept→dial core, so transparency bugs get fixed once, everywhere.
- **Audit logging lives on the remote agent.** Only the side that dials the target knows source/target/bytes; the relay records routing metadata only. This division of labor is what keeps the relay dumb.
- **Nothing depends on the QR.** It is pure UX sugar over displaying the pairing code, so it can land in any phase without blocking anything.

## MVP Definition

### Launch With (v1)

The v0.1.0 milestone (blueprint M0→M3 as one dependency chain):

- [ ] Direct-mode copy loop (M0) — the validation prefix every T-item is tested against
- [ ] T1/T2/T3 socket semantics — the survivability requirements of byte-transparent forwarding
- [ ] Multiplexing + concurrent accepts + flow control (T4) — real workloads with bounded memory
- [ ] Relay mode + one-time-code pairing + e2e encryption — the coffee-shop scenario, the product's main form
- [ ] Reconnect + persistent listener (T6) — session lifetime outlives connection lifetime
- [ ] Loopback-default bind, privileged-port startup error, CLI --help — security baseline and first-run experience
- [ ] Keepalive/heartbeat — silently required by T6
- [ ] Remote-side audit log — the "safe to expose at home" trust story (M3)

### Add After Validation (v1.x)

- [ ] QR display of the pairing code — trigger: copying codes by hand gets annoying
- [ ] Multiple simultaneous mappings in one invocation — trigger: regularly needing more than one service at once
- [ ] Opt-in static config mode for repeat deployments — trigger: re-pairing the same host pair routinely (opt-in keeps zero-config as the default)
- [ ] systemd/launchd unit templates — trigger: running as a resident service on real boxes (rest of M3)

### Future Consideration (v2+)

- [ ] QUIC transport (blueprint D4) — trigger: head-of-line-blocking pain on lossy paths; multi-stream fit was why it was preselected as the evolution
- [ ] UDP forwarding (blueprint D3) — trigger: a concrete DNS/QUIC-backed target appears; not before the protocol proves stable
- [ ] Remote unix-socket endpoint type (§0.1) — trigger: docker.sock-class use; a dial-type addition, not a protocol change
- [ ] One-time guest access codes for third parties — trigger: actually sharing with strangers; contradicts today's single-user shape
- [ ] Multi-user / org features — a recorded decision to exclude; revisit only if this ever becomes a served product for others

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| Copy loop (accept→dial→copy) | HIGH | LOW | P1 |
| Half-close per direction (T1) | HIGH | MEDIUM | P1 |
| FIN/RST distinction (T2) | MEDIUM | LOW | P1 |
| TCP_NODELAY (T3) | HIGH | LOW | P1 |
| Remote-side resolution (T5) | HIGH | LOW | P1 |
| Stream multiplexing (control + data) | MEDIUM | MEDIUM | P1 |
| Flow control, bounded buffers (T4) | MEDIUM | MEDIUM | P1 |
| E2E encryption (static + session keys) | HIGH | MEDIUM | P1 |
| One-time-code pairing | HIGH | MEDIUM | P1 |
| Relay data plane | HIGH | MEDIUM | P1 |
| Keepalive/heartbeat | MEDIUM | LOW | P1 |
| Reconnect, persistent listener (T6) | HIGH | MEDIUM | P1 |
| Loopback default bind + port UX | HIGH | LOW | P1 |
| CLI --help / arg validation | MEDIUM | LOW | P1 |
| Remote-side audit log | MEDIUM | LOW | P1 |
| QR rendering | LOW | LOW | P2 |
| Multi-mapping per invocation | MEDIUM | LOW | P2 |
| Static config mode (opt-in) | MEDIUM | LOW | P2 |
| Service unit templates | MEDIUM | LOW | P2 |
| Remote unix socket endpoint | MEDIUM | LOW | P3 |
| UDP forwarding | MEDIUM | HIGH | P3 |
| QUIC transport | MEDIUM | HIGH | P3 |
| Guest/public access codes | LOW | HIGH | P3 |

**Priority key:**
- P1: Must have for launch
- P2: Should have, add when possible
- P3: Nice to have, future consideration

## Competitor Feature Analysis

| Dimension | rathole | bore | frp | chisel | ngrok | Tailscale | ssh -L | Pullpipe (ours) |
|-----------|---------|------|-----|--------|-------|-----------|--------|-----------------|
| Where the exit port lands | Server side (public port) | Server side (random/assignable) | frps side | Reverse mode: server listens | ngrok edge (public URL/port) | Peers via tailnet; funnel via DERP relay | `-L` on client; `-R` on remote (loopback unless GatewayPorts) | User's own machine at 127.0.0.1 (nomadic exit) |
| Traffic encryption default | Off (plaintext TCP); Noise/TLS opt-in | None — secret only authenticates handshake | Off per service; transport TLS default since v0.50 | Always (SSH protocol, ECDSA) | TLS to edge; plaintext beyond edge | Always (WireGuard, e2e) | Always (SSH) | Always in relay mode (static + per-tunnel session keys) |
| Pairing / auth UX | Two TOML files, mandatory per-service token | Optional shared secret (HMAC challenges) | Token on both sides (+OIDC option) | users.json authfile or `--auth`; fingerprint pinning | Account + authtoken | Account login to coordination server | SSH key auth | One-time code / QR → key exchange, no files |
| Transport | TCP (TLS / Noise / WS optional) | TCP | TCP / KCP / QUIC | HTTP/WebSocket carrying SSH | TCP / TLS / HTTP | WireGuard over UDP, via DERP (TLS) | TCP | TCP + mux (QUIC as recorded evolution) |
| Stream multiplexing | Yes (control + data + heartbeat) | No — separate TCP stream per flow, UUID-keyed | Yes (tcpMux since v0.10) | Yes (multi-tunnel per HTTP conn) | Per-tunnel connections | WireGuard session | ControlMaster reuse | Yes: 1 control + N data streams |
| TCP_NODELAY | Default on since v0.4.7 | Not addressed | Configurable | Not addressed | n/a | n/a | n/a | Mandatory on both inner sockets (T3) |
| Half-close propagation | Not addressed | Not addressed | Not addressed | Yes (changelog) | Not addressed | n/a | Yes | Mandatory (T1) |
| Reconnect behavior | Heartbeat + ~1 s retry | None — rerun the client | Reconnect attempts | Auto, exponential backoff 1 s–5 m, keepalive ping timeout | Agent auto-reconnects | Mesh re-negotiates | None (autossh wraps it) | T6: listener persists, fast-fail then resume |
| Backpressure | Not addressed | 10 s pending-connection cap | Per-proxy bandwidth limit | Pre-auth message-size cap | Platform-level limits | n/a | SSH windowing | Per-stream window (T4) |
| Dashboard / UI | None (HTTP API WIP; dashboards deliberately external) | None | Dashboard + admin UI + Prometheus | None | Dashboard, observability | Admin console | None | None — structured logs only |
| L7 HTTP features | Out of scope ("use nginx") | None | vhost, subdomain, URL routing, header rewrite, basic auth | Backend reverse-proxy mode | Domain routing, OAuth, etc. | `tailscale serve` (in-tailnet proxy) | n/a | Absent by design |
| UDP | Yes | No | Yes | Yes | Yes (plans) | Yes | No | Extension slot (D3) |
| Config surface | TOML per side | Flags only (~400 lines of code total) | TOML/YAML/JSON + env templates + includes | Flags | Agent YAML + platform | Login + ACL policy | Flags | Flags + one-time code |
| Footprint / scope | Feature-rich, ~500 KiB minimal build | Minimal by positioning | Large; plugin-heavy; 3.5 MB "tiny" client | Moderate, single Go binary | Commercial agent | Daemon + clients | Ships with OS | Small static Rust binary, one binary covers all three roles |

## Sources

- [rathole README](https://github.com/rathole-org/rathole) — fetched raw 2026-10-20: feature list, full config spec, transport options (tcp/tls/noise/websocket), TCP_NODELAY default since v0.4.7, heartbeat/retry defaults, ~500 KiB minimal build
- [rathole out-of-scope rationale](https://github.com/rathole-org/rathole/blob/main/docs/out-of-scope.md) — fetched raw 2026-10-20: explicit anti-feature reasoning (HTTP vhost = re-inventing nginx; visitor-side config out; local-DNS caching dangers)
- [bore README](https://github.com/ekzhang/bore) — fetched raw 2026-10-20: CLI surface, control port 7835 + UUID-keyed per-flow streams, HMAC-challenge secret, no default traffic encryption (documented), 10 s pending-connection cap, "no more, no less" positioning
- [frp README](https://github.com/fatedier/frp) — fetched raw 2026-10-20: the comprehensive feature inventory used as the anti-feature reference (transports KCP/QUIC, L7 features, dashboard/metrics, plugins, load balancing, health checks, token/OIDC auth, encryption defaults)
- [chisel README](https://github.com/jpillora/chisel) — fetched raw 2026-10-20: SSH-protocol encryption, fingerprint pinning, authfile ACLs, reconnect backoff + keepalive timeout, SOCKS modes, half-close propagation in changelog, pre-auth message-size cap
- [ngrok agent documentation](https://ngrok.com/docs/gateway/agent/expose-a-service/) — direct fetch blocked by host bot protection; platform facts (edge TLS termination, authtoken, endpoints, dashboard) from the confirmed doc index and stable, widely documented platform architecture
- [Tailscale docs — DERP servers](https://tailscale.com/docs/reference/derp-servers) and [Tailscale encryption concepts](https://tailscale.com/docs/concepts/tailscale-encryption) — direct fetch blocked; DERP-as-encrypted-relay and WireGuard-e2e facts corroborated by the internal design blueprint's industry-reference section
- ssh(1) / autossh as the baseline (`-L`/`-R`/`-N`, GatewayPorts, ControlMaster, ServerAliveInterval, ExitOnForwardFailure) — standard UNIX knowledge, no fetch needed
- Internal references, paraphrased only, not copied: `/Users/yue.weny/finalanswer/pullpipe/port-forwarder-design.md` (T1–T6 transparency checklist, security baseline, D1–D4 decisions) and `pullpipe/.planning/PROJECT.md` (M0–M3 phases, in/out-of-scope)

---
*Feature research for: pullpipe — TCP port-forwarding / reverse tunneling (single-user CLI)*
*Researched: 2026-10-20*