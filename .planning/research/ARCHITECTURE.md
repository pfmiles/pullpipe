# Architecture Research

**Domain:** Transparent TCP port-forwarding / reverse tunneling (NAT traversal), single-user CLI in Rust
**Researched:** 2026-10-20
**Confidence:** HIGH — the structures of all four reference systems (frp, rathole, chisel, bore) are grounded in their repositories/docs; MEDIUM on the exact Rust multiplexing library choice, flagged inline.

## Standard Architecture

### System Overview

Every tool in this domain converges on the same role split, dictated not by taste but by NAT reachability: the side that **binds and accepts** and the side that **dials and exits** are different processes, and **all physical TCP connections are initiated by the side behind NAT** (or by both sides toward a public rendezvous). Anyone building the "obvious" thing — public side dials back to the NAT side — hits symmetric-NAT reality and dies.

Canonical topology shared by frp / rathole / bore (and chisel's `R:` reverse mode):

```
  public-reachable host (server role)             behind-NAT host (client/agent role)
  ┌────────────────────────────────┐    conns    ┌────────────────────────────────┐
  │ bind public port :5202         │◄─────────── │ dial 127.0.0.1:22 (exit node) │
  │ accept loop → one flow each    │  (every TCP │ copy bytes both ways,          │
  │ session token (borne)          │   originates │ NODELAY on, half-close aw.    │
  └────────────────────────────────┘   from NAT)  └────────────────────────────────┘
               ▲                                            │
    consumer connects here                          target lives here; address
                                                    resolved and dialed HERE only
```

The three sub-models the ecosystem uses to move a *flow* from the accept side to the exit side:

1. **One TCP per flow (bore, frp default, rathole's data channels).** Control connection announces "new flow"; the NAT side dials a fresh TCP connection back; public side splices accept socket ↔ that connection. Simple, handshake per flow, port/NAT-mapping churn.
2. **Multiplexed channels over one long-lived connection (chisel, frp `tcp_mux`, yamux).** One physical connection, all flows as framed streams. Humble framing cost, amortized handshake, head-of-line blocking on one TCP (QUIC is the universal evolution note — also pullpipe's D4).
3. **Pure relay splice (DERP in Tailscale).** When both ends are NAT'd, both dial a public relay that *routes* packets between two encrypted legs it cannot read.

pullpipe's intended shape (direct mode, then relay mode) — note it **inverts** the canonical binding-dial pairing: the *local* machine binds the exposed port and the *remote* agent is the exit node that dials the target:

```
  DIRECT MODE (remote machine can reach local machine)
  ┌──────────────────────────────┐          ┌──────────────────────────────┐
  │  local-side role             │          │  remote agent role           │
  │  127.0.0.1:5432 listener     │◄───────── │  dials OUT to local side     │
  │  accept → stream per connect │  (remote  │  then dials 127.0.0.1:5432  │
  │  TCP_NODELAY, FIN/RST aware  │   dials)  │  (target resolved remotely) │
  └──────────────────────────────┘          └──────────────────────────────┘

  RELAY MODE (both machines behind NAT — the product's main form)
  ┌─────────────────┐      encrypted leg A      ┌─────────────────┐      encrypted leg B      ┌─────────────────┐
  │ local-side role │ ────────────────────────► │  DUMB RELAY     │ ◄──────────────────────── │ remote agent    │
  │ listener + mux  │        (dialed out)       │ pair-code table │       (dialed out)        │ exit dialer     │
  └─────────────────┘                          │ splice A↔B by   │                           └─────────────────┘
                                               │ stream metadata │
                                               │ zero decryption │
                                               └─────────────────┘
```

**Role asymmetry is a property of the transport, not the codebase.** The ecosystem precedent (rathole, chisel) is one binary with role dispatch by subcommand/config, and that is the right shape for pullpipe too — three roles behind one binary, with role modules that never import each other.

### Component Responsibilities

| Component | Responsibility | Typical implementation (grounded in references) |
|-----------|----------------|------------------------------------------------|
| CLI & config | Role selection (local / remote / relay), address & mapping validation, bind policy (loopback-by-default + explicit opt-out with warning), privileged-port rejection | rathole: one binary, mode auto-detected from `[server]` vs `[client]` blocks; chisel: `chisel server` / `chisel client` subcommands, single executable |
| Public listener | Bind the exposed address, run the accept loop, allocate a stream per accepted socket; **lives at process scope, not connection scope** (survives transport loss) | frp server binds per-proxy on `RegisterProxy`; bore server binds only after client "Hello"; chisel server binds `R:` remotes; all keep the listener across client disconnects |
| Stream session | Per-accept lifecycle: stream id, per-direction state (open → local-FIN / remote-FIN → closed), buffer bounds, join/teardown | rathole: data-channel per flow; bore: UUID per flow + 10 s pending-accept cap (flow dropped if client never accepts it — leak control) |
| Physical connection & mux | One TCP connection carrying a control stream + N data streams; framing with `stream_id`, length, FIN flag, RST flag, window-credit updates | chisel: N tunnels multiplexed as SSH channels over one HTTP/WebSocket connection; frp `tcp_mux`: yamux (hashicorp) — yamux frame flags are exactly SYN/ACK/FIN/RST + window updates; rust-yamux exists in the libp2p ecosystem |
| Control plane | Login/pairing, heartbeat, mapping table, new-flow signaling. Must be **outbound** from the reachable side-reversed roles | rathole `ControlChannelCmd`: `HeartBeat` \| `CreateDataChannel` over the control channel, token-authenticated (SHA-256 digest); bore: control port 7835, client "Hello" → server replies UUID per new connection; frp: control connection + `StartWorkConn` messages |
| Exit dialer | The only place target addresses/DNS are resolved and dialed — per flow, one dial, with a timeout that fails the flow fast instead of presenting a dead connection | frp: client dials `local_port`; chisel: `remote-host:remote-port` resolved/dialed at the exit node (docs state destination names are resolved at the exit node, incl. UDP); rathole: client dials `local_addr` |
| Relay (optional, dumb) | Route pairs of encrypted legs by opaque metadata (pair code, stream ids, sizes); hold no keys, decrypt nothing; expire pair state when either leg dies | DERP (Tailscale): relays forward encrypted WireGuard packets between peers, addressable by key, unable to read content — the production precedent. **Counter-example to avoid:** bore/frp servers terminate secrets/TLS and see plaintext (trusted-MITM model) |
| Pairing | One-time code → key exchange → per-tunnel session keys; zero config-file key copying | Tailscale-style OTC pairing; chisel's heavier alternative (SSH server fingerprint pinned by client) shows the UX pullpipe deliberately skips |
| Crypto | Static identity/long-term keys + fresh per-tunnel session keys; AEAD framing around the muxed byte stream | rathole supports `Noise_NK_25519_ChaChaPoly_BLAKE2s` transport; chisel: SSH layer; Rust ecosystem: `noise-protocol` / `snow` |
| Audit | Per-flow record at the exit side: source, target, byte counts | chisel logs session opens/closes (user + source + remotes) and failed logins at info level |

## Recommended Project Structure

```
src/
├── main.rs           # entrypoint: parse args → dispatch to role
├── cli.rs            # clap definitions, role subcommands, validation; polish lands here (M3)
├── config.rs         # profile: role, bind/dial addresses, mapping table, key material
├── local.rs          # LOCAL role: listener, accept loop, stream registry, reconnect state
├── remote.rs         # REMOTE role: outbound tunnel, target dial per flow, join loops
├── relay.rs          # RELAY role: pair-code table, ciphertext splice (M2)
├── tunnel/
│   ├── mod.rs        # physical connection lifecycle, session keys, reconnect
│   ├── mux.rs        # stream multiplexing (crate or hand-rolled)
│   └── frames.rs     # frame defs: stream_id, length, flags (FIN/RST), window
├── pump.rs           # bidirectional splice with half-close semantics — shared by every role
└── audit.rs          # exit-side per-flow audit log (M3)
```

### Structure Rationale

- **`local.rs` / `remote.rs` / `relay.rs` are peers, never importing each other.** This structurally enforces the relay's dumbness: the relay module is *incapable* of referencing target-dialing or crypto-key code. A compiler-checked relay boundary is stronger than a comment promising it.
- **`pump.rs` is the single home of TCP truth.** FIN-vs-RST mapping, per-direction shutdown, `TCP_NODELAY` — the T1/T2/T3 acceptance tests all target one module instead of being sprinkled across three roles.
- **`tunnel/` isolates the M0→M1 transport swap.** M0 uses it only for the raw connection; M1 adds mux + frames; listener and dialer logic doesn't change. This is the frp "default work connections → tcpmux" evolution compressed into one refactor, made cheap by the boundary.
- **One flat crate, one binary.** Single-user tool; a workspace would be ceremony. Split only if the relay ever needs independent deployment for the orchestration layer.

## Architectural Patterns

### Pattern 1: Per-accept stream task with bidirectional splice

**What:** The listener owns the accept loop; each accepted socket becomes a task owning the socket and its stream handle, copying both directions until both are done — with EOF handled **per direction**, never globally.

**When to use:** Always. This is the entire core of the tool.

**Trade-offs:** Task-per-stream is the simplest correct model and scales fine for this target (chisel/bore/rathole all do per-connection goroutines/tasks; rathole's benchmark shows the bounded-memory benefit). The classic bug is a hand-rolled loop that breaks on the first read-EOF and tears down the other direction — tokio's `copy_bidirectional` propagates EOF by shutting down only the write half of the other side, which is exactly T1. On a muxed stream, read-EOF additionally emits a FIN frame toward the peer rather than closing the whole physical connection.

**Example** (tokio):
```rust
// per accepted flow — EOF on one direction shuts down only the opposite write half
let (mut local_r, mut local_w) = tokio::io::split(local_socket);
let (mut mux_r, mut mux_w)   = tokio::io::split(mux_stream);
tokio::io::copy_bidirectional(&mut local_r, &mut mux_r, &mut local_w, &mut mux_w).await?;
// over the mux: EOF read   → send FIN frame (peer may still respond)
//              RST signal  → both sides abort immediately (T2, never invisible in TCP)
```

### Pattern 2: Control channel + dialed-out data paths (NAT-friendly construction)

**What:** The reachable side keeps a control connection alive; new flows are *announced* over it; the data path is then **opened by the side behind NAT** (or by both sides toward a relay). No component ever dials inbound into a NAT.

**When to use:** Direct mode — remote agent dials the local side, then data flows are set up over/inside that connection. Relay mode — both sides dial the relay.

**Trade-offs:** Fresh TCP per flow (bore, rathole data channels, frp default work connections) costs a handshake per flow and churns ports/NAT mappings, but is trivially debuggable. A single muxed connection (chisel SSH channels, frp yamux tcpmux) amortizes handshakes and protects precious NAT mappings, at the price of framing + head-of-line blocking (QUIC is the noted evolution). pullpipe's blueprint already commits to the muxed form; ground its semantics in the yamux flag vocabulary (SYN/ACK/FIN/RST/window-credit) whether or not the crate is used.

**Example** (the control vocabulary rathole proves sufficient):
```
control channel messages:   HeartBeat  |  CreateDataChannel(token)   // reachable side → NAT side
data channel messages:      Hello(token)  then  StartForwardTcp(target) // then raw bytes
```

### Pattern 3: Exit-node target resolution — the side that holds the target dials it

**What:** All hostnames/DNS are resolved by the machine where the target physically exists; the other side never sees the name, so `127.0.0.1:5432` in config means "the remote machine's own 5432" by construction (T5). This is universal: frp's client `local_port`, rathole's client `local_addr`, chisel's remotes — chisel even documents it for UDP ("destination names are resolved at the exit node").

**When to use:** Every flow, every mode. The relay never dials anything.

**Trade-offs:** A dial failure happens far from the accepting socket, so failure must round-trip over the control plane to fail the flow fast. Chisel added exactly this: `CHISEL_DIAL_TIMEOUT` (~30 s) and "unreachable targets reject the tunnel instead of presenting a dead connection". pullpipe's T6 fail-fast requirement is the same fix, with the pending-accept cap in bore (10 s) as a second containment line on the accept side.

### Pattern 4: Dumb relay — route by opaque metadata only

**What:** The relay stores `pair code → two leg handles`, splices frames between them keyed by stream metadata (ids, lengths, routing code), and is *cryptographically incapable* of reading content. Compromise loss = metadata + ciphertext, nothing else. Tailscale's DERP relays are the shipped proof this model works at scale (encrypted WireGuard packets forwarded between peers; the relay cannot read them).

**When to use:** When both ends are behind NAT and the relay's trust must be minimal (a borrowed VPS).

**Trade-offs:** Costs two legs with double framing/encryption envelopes; relay-side operations get no diagnostics beyond byte counters; pairing burden moves entirely onto the clients (OTC). The tempting inverse — terminate TLS at the relay so it can debug/inspect (bore's secret model, frp's trusted server) — has to be a non-goal here or the security baseline collapses into the trusted-MITM pattern.

### Pattern 5: Half-close and RST through a long-lived mux

**What:** On a raw TCP socket, FIN/RST are socket-level and free; through a mux they must be **frames**. The mux must carry: per-direction FIN (T1), an explicit RST distinct from FIN (T2), and per-stream flow-control window credits (T4). Yamux already defines exactly these flags and window updates; per-direction half-close at the proxy layer is what frp's `CloseWrite` calls do (issue #4992) and what chisel's v1.10+ "TCP half-close is propagated through tunnels" refers to.

**When to use:** M0 — socket-level shutdown per direction using `AsyncWriteExt::shutdown()`/`copy_bidirectional`. M1 — the same semantics re-encoded as frames over the mux.

**Trade-offs:** If a third-party mux crate is adopted, audit its FIN/RST exposure carefully (a crate that silently swallows an RST or can't emit FIN per direction fails T1/T2); if hand-rolled, framing is small (id + len + flags + window) but heartbeats and keepalive become yours. Either way, **encode a protocol version in the hello** — rathole rejects version mismatch explicitly, and versionless framing is how long-lived tunnels rot.

### Pattern 6: Persistent listener, reconnectable tunnel, fail-fast flows

**What:** Binding/listening is tied to process lifetime, not transport lifetime; transport loss kills in-flight flows fast (they fail, rather than hang), the listener stays, and redial happens with bounded backoff. Dead-connection detection uses heartbeats because NAT idle timeouts and laptop sleep/wake kill TCP silently: chisel pings with a timeout that forces reconnect, then exponential backoff 1 s → 5 m (`--min/max-retry-interval`, `--max-retry-count`); rathole pairs `heartbeat_interval` with `heartbeat_timeout` and `retry_interval`.

**When to use:** M2, for T6 — plus the tame version (no reconnect, just fail cleanly) already at M0.

**Trade-offs:** Fail-fast during an outage departs from TCP's silent-stall behavior — deliberate for this tool, but it means flow setup must carry a dial-timeout cap and accept-pending connections need an expiry (bore's 10 s) or they leak forever.

## Data Flow

### Flow establishment, direct mode (M0 shape)

```
consumer  ──TCP SYN──►  127.0.0.1:5432 listener (local role, always up)
   listener accept  →  new stream task  →  [M0: one TCP conn per flow / M1: open mux stream]
   local side  ──"new flow, mapping X"──►  remote agent
   remote agent: resolve+Dial target addr in the REMOTE environment (T5)  ──►  target socket
   on dial failure:  RST back to consumer (fast fail, no dead connection)
```

### Flow establishment, relay mode (M2 shape)

```
local role ──dial(relay, pair code)──► relay ◄──dial(relay, pair code)── remote agent
   relay: match pair code → bind the two legs (one entry in routing table)
   both peers: key exchange THROUGH the relay (relay sees only ciphertext handshake)
   session keys derived per tunnel → muxed streams flow end-to-end
   relay per frame: read stream_id/size header → splice to the other leg
```

### Byte relay and stream closure

```
consumer→target:  read local sock → AES frame(stream_id, data, win) → relay splice → remote decrypt → write target sock
target→consumer:  symmetric, independent task — the two directions are peers, never coupled
EOF (graceful):   read-EOF on one side → shutdown(WR) of the paired socket AND a FIN frame over the mux
                  other direction keeps flowing until its own FIN (T1: request-EOF-delimited protocols survive)
RST (abort):      error/reset anywhere → RST frame → both sockets dropped, stream id reclaimed (T2)
flow control:     each read-EOF/shutdown emits window credits; a stalled consumer's credits dry up
                  → peer's writes buffer only to the bound → memory stays bounded (T4)
```

### State

| State | Owner | Contents / notes |
|-------|-------|------------------|
| Mapping table | local role | exposed port → target descriptor; static per profile (single-user scope) |
| Stream table | local + remote roles | stream_id → socket/task handle + per-direction window credits | 
| Tunnel state | tunnel/ | phase (dialing / paired / live / reconnecting), backoff counter, session keys |
| Pair table | relay | pair code → two leg handles; any leg close or idle timeout purges the entry |

## Scaling Considerations

Single-user, few ports: the scaling axis is **concurrent streams**, not users.

| Scale | Architecture adjustments |
|-------|--------------------------|
| 1–100 concurrent flows | Task-per-stream, default mux windows, no tuning. bore proves ~400 lines of async Rust covers the core correctly |
| 100–1,000 concurrent flows | Bounded per-stream buffers (T4) become the make-or-break; tune mux window sizes; cap pending accepts (bore-style expiry); fan-in on the relay needs a concurrent-leg cap |
| Multi-user / agent fleets | Explicitly out of scope — never design for it now, but keep relay dumbness as the property that would make a shared relay safe later |

### Scaling Priorities

1. **First bottleneck:** unbounded buffering on a slow consumer (memory, not CPU). Fix: per-stream window accounting + a hard pending-accept cap, built at M1, not bolted on later.
2. **Second bottleneck:** per-flow TCP handshake churn under M0-style transport. Fix: the M1 mux — that is precisely why the blueprint sequences it there.
3. **Third bottleneck:** relay memory/timeouts with idle or half-dead pairs. Fix: pair expiry on leg close + idle timeout (relay code is small enough that this is an hour, not a project).

## Anti-Patterns

### Anti-Pattern 1: EOF kills both directions

**What people do:** hand-rolled copy loop, `break` on first read-EOF, close everything. **Why it's wrong:** request/response protocols where EOF delimits the request then a response streams back (redis CLI, postgres, HTTP/1.0-style) get their response cut — the literal T1 death point. **Do this instead:** per-direction splice (`copy_bidirectional` / explicit `shutdown(WR)`), plus FIN frames over the mux.

### Anti-Pattern 2: Nagle left on

**What people do:** accept the OS default on both inner sockets. **Why it's wrong:** Nagle + delayed-ACK interaction adds ~40 ms per RTT to short request/response exchanges — the T3 death point. rathole turned `TCP_NODELAY` on by default (v0.4.7) for exactly the rdp/minecraft-latency reasons. **Do this instead:** set it on every tunneled socket at both ends, from M0, and make it a tested invariant rather than a config knob.

### Anti-Pattern 3: Trusted-relay creep

**What people do:** let the relay terminate encryption/debug traffic "for the first version", since that's what bore/frp servers do. **Why it's wrong:** it permanently makes the relay a MITM-capable party — a whole class of secrets walks through a borrowed VPS. DERP proves dumbness is viable. **Do this instead:** enforce the boundary structurally (relay module can't import crypto key types; relay sees only length-prefixed ciphertext frames), and keep that property when the orchestration layer wants "relay observability" later — byte counters and pair stats only.

### Anti-Pattern 4: Fresh TCP per flow with no caps

**What people do:** default-style per-flow connections (frp without tcpmux) for everything at scale. **Why it's wrong:** handshake cost per flow, port exhaustion, and NAT-mapping churn; also acceptance-time state can leak if the peer never picks the flow up (bore needed the 10 s expiry). **Do this instead:** mux at M1 as planned; where a per-flow connection exists in M0, bound and expire pending states from day one.

### Anti-Pattern 5: Wrong-side dialing

**What people do:** dial/re-resolve the target address on the machine that accepted the flow. **Why it's wrong:** `localhost:5432` silently points at the wrong machine; remote DNS names (internal zones) stop resolving. **Do this instead:** dial memory belongs in exactly one module (remote-side), tested by the remote-hosts scenario (T5).

### Anti-Pattern 6: Reconnect hammering / listener death

**What people do:** redial in a tight loop on transport loss, or tie the listener's lifetime to the transport and tear the whole thing down. **Why it's wrong:** hammering the relay/peer; and dropping the listener forces every consumer to re-establish trust in the port. chisel: bounded exponential backoff + ping timeouts; listener persistence is the T6 contract. **Do this instead:** listener outlives transport; backoff with jitter; flows fail fast during outage.

## Integration Points

### External Services

| Service | Integration Pattern | Notes |
|---------|---------------------|-------|
| None required | — | Deliberate: zero cloud dependencies, self-hosted relay is the only infra |

### Internal Boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| local role ↔ remote role | Control frames over the mux (direct) / through relay (relay mode) | Mapping table, flow open/close, heartbeats |
| Roles ↔ pump | Rust task / fn | The only place FIN/RST/NODELAY semantics live; all T1–T3 tests land here |
| Relay ↔ two legs | Opaque length-prefixed ciphertext frames | Relay reads routing headers (pair code, stream_id, size) only — never plaintext, never keys |
| Frames ↔ crypto | Frames envelope AEAD records below the mux | Design the envelope so crypto wraps the leg once (M2), not per-stream — per-tunnel session keys, not per-stream |
| M0 transport ↔ M1 mux | Rework boundary isolated in tunnel/ | The planned, contained refactor; listener/dialer/pump APIs stay stable |

## Suggested Build Order (M0 → M3)

Dependencies drive the order; each milestone is a shippable vertical slice with its own acceptance tests.

| Stage | Components built | Depends on | Verifies |
|-------|------------------|------------|----------|
| **M0** direct mode, single port | cli skeleton + config + `pump.rs` + local listener + remote dialer; one TCP per flow (bore-minimal shape, roles reversed) | nothing | T1 half-close, T2 FIN/RST, T3 NODELAY — the "thing that forwards at all" is where the two deadliest bugs live, so they're first, not later |
| **M1** mux + concurrency + flow control | `tunnel/mux.rs` + `tunnel/frames.rs` + control stream (heartbeat, flow-open) + window credits per stream + concurrent accepts | M0 roles & pump (only the transport between them changes) | T4 bounded memory under stalled consumers; real workload concurrency |
| **M2** relay + pairing + E2E crypto + reconnect | `relay.rs` + OTC pairing + static/session keys (noise-style) + reconnect with backoff + fail-fast flows | M1 (relay routes by mux headers; relay needs only frames + pump, never the dialer) — crypto develops in parallel with pairing | T6 reconnect / fail-fast; relay-compromise loss = metadata + ciphertext |
| **M3** polish | `audit.rs` remote-side logs, CLI help/validation, systemd/launchd units, hardening | M2 (audit logs flows only reachable end-to-end in real topologies) | long-run: service restarts, log hygiene |

Key build-order implications:

- **Pump and roles before mux.** Every later stage reuses the splice/EOF semantics; the mux only replaces what sits between listener and dialer. Do not build the mux first.
- **Relay is additive, not a fork.** Because relay = pair table + frame splicing, it depends only on pump + framing — none of M1's window bookkeeping even needs to live in the relay (windows are end-to-end between local and remote). M2 thus extends rather than restructures M1.
- **Crypto slots into the leg, not the streams.** Session keys are per-tunnel (per the security baseline), so the AEAD envelope is one wrapper below the mux — orthogonal to M1's stream logic and safe to land in M2 without revisiting frames.
- **M3 must not be allowed to leak forward.** Audit logging and service files tempt M0/M1 engineers; deferring keeps M0's definition razor-sharp ("can it forward one port transparently enough to satisfy T1–T3?").

## Sources

- rathole — [README](https://github.com/rathole-org/rathole) (asymmetric server/client roles, mandatory service tokens, Noise transport, default `TCP_NODELAY` since v0.4.7, heartbeat + retry tuning); [`src/protocol.rs`](https://raw.githubusercontent.com/rathole-org/rathole/main/src/protocol.rs) (Hello/Auth/Ack, `ControlChannelCmd::{HeartBeat, CreateDataChannel}`, `DataChannelCmd::StartForwardTcp`, proto-version check); source layout `cli / config(+watcher) / client / server / protocol / transport`
- frp — [README + repo layout](https://github.com/fatedier/frp) (frpc/frps asymmetry, control connection login + `RegisterProxy`, work connections per flow, `tcp_mux` (yamux) option); [issue #4992](https://github.com/fatedier/frp/issues/4992) and [issue #5391](https://github.com/fatedier/frp/issues/5391) (per-direction `CloseWrite` half-close; tcpMux control-session lifecycle bugs as evidence of the control/work connection split)
- chisel — [README](https://github.com/jpillora/chisel) (SSH channels multiplexed over one HTTP/WebSocket connection; v1.12 changelog: propagated TCP half-close, dial-timeout fast-fail, ping-timeout dead-connection detection, exponential backoff reconnect, ssh-ish fingerprint auth, exit-node name resolution for UDP; `share` / `server` / `client` package split)
- bore — [README](https://github.com/ekzhang/bore) (control port + Hello/Accept UUID handshake, per-flow dedicated TCP, 10 s pending-accept expiry, HMAC-challenge secret auth on handshake only, no traffic encryption, ~400 lines of async Rust, split control/tunnel bind addresses)
- Tailscale DERP — [DERP servers reference](https://tailscale.com/docs/reference/derp-servers) and [Tailscale encryption](https://tailscale.com/docs/concepts/tailscale-encryption) (relays forward encrypted packets between peers without reading them — the dumb-relay precedent)
- yamux — hashicorp yamux framing (SYN/ACK/FIN/RST flags, window updates); [libp2p/rust-yamux](https://github.com/libp2p/rust-yamux) (Rust implementation, flow-control credit handling per PR #221)

---

*Architecture research for: pullpipe (transparent TCP port-forwarding / reverse tunneling)*
*Researched: 2026-10-20*