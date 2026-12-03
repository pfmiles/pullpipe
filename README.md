# pullpipe

A transparent TCP port forwarder in one static binary with three roles (`local` / `remote` / `relay`) and loopback-hard-default security policy. Map a remote TCP service onto a local `127.0.0.1:PORT` as if the socket lived on this machine, with TCP-semantics fidelity (per-direction half-close, FIN/RST distinction, TCP_NODELAY) built in from the start.

Quick start:

```console
pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432
```

## Build matrix

One-time prerequisites:

```console
brew install zig cargo-zigbuild
rustup target add x86_64-unknown-linux-musl
rustup target add x86_64-pc-windows-msvc
```

Cross-builds use the version-pinned pair **zig 0.17.0 + cargo-zigbuild 0.23.4** — do not upgrade zig past 0.17.0 without re-checking compatibility (linker-flag drift). Verify the pair before cross-building:

```console
zig version                  # must print 0.17.0
cargo zigbuild --version     # must print 0.23.4
```

If the Homebrew `cargo-zigbuild` formula has drifted away from 0.23.4, pin it with
`cargo install cargo-zigbuild@0.23.4 --locked` and invoke the installed binary by full path
(e.g. `~/.cargo/bin/cargo-zigbuild zigbuild ...`; `cargo zigbuild` resolves the one on `PATH`).

The three build-matrix commands, as proven on the dev machine:

| Target | Command |
| ------ | ------- |
| Host (native)  | `cargo build --release` |
| Linux x86_64 relay (musl-static) | `cargo zigbuild --release --target x86_64-unknown-linux-musl` |
| Windows x86_64 client (compile check) | `cargo check --target x86_64-pc-windows-msvc` |

Release Windows (`x86_64-pc-windows-msvc`) binaries build in CI on the `windows-latest` (x64 MSVC) GitHub Actions runner — never a local cross-build. CI runs `cargo fmt --check`, `cargo clippy -D warnings`, and `cargo test --all-targets` on ubuntu/macos/windows, and a musl-static ubuntu job whose `file` check machine-verifies the `statically linked` claim of the Linux artifact.

## Direct mode (M0)

Connections to the local listener must come from 127.0.0.1 — the remote role must run on another machine, and same-host remote forwarding is unsupported in direct mode (M0). A connection arriving from a non-loopback address (only reachable with --allow-non-loopback) is classified as a ready connection and logged, never silently dropped.

## Deployment

The remote agent runs unprivileged out of the box via the shipped deploy templates
(`deploy/pullpipe-remote@.service` for systemd/Linux, `deploy/com.pullpipe.remote.plist`
for launchd/macOS). The audit log (SEC-03) records every inbound flow as one JSONL line
at `<XDG state dir>/pullpipe/audit.jsonl` by default (override: `--audit-file PATH`;
opt-out: `--no-audit`) — the systemd unit rebinds the state dir into its `StateDirectory`.

### systemd (Linux relay-side remote)

```console
# The group must exist for the unit's Group=pullpipe: Debian/Ubuntu create a
# same-name group with useradd automatically, the RHEL family does not —
# create it explicitly so the recipe works on both.
sudo groupadd -r pullpipe
sudo useradd --system --home-dir /var/lib/pullpipe --create-home pullpipe
sudo cp deploy/pullpipe-remote@.service /etc/systemd/system/
```

Copy `pullpipe` to `/usr/local/bin/pullpipe`, edit `RELAY_HOST:9000` in the unit, replace
the one-time `--pair-code` value with a fresh `pullpipe pair-code` output, then:

```console
sudo systemctl enable --now pullpipe-remote@home.service
```

The unit runs as the dedicated unprivileged `pullpipe` user with `Restart=on-failure`
hardening (`NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome=read-only`, …). After
the first pairing the statics persist under the `StateDirectory`, so the `--pair-code`
flag can be dropped — reconnects then run with no code.

### launchd (macOS)

```console
cp deploy/com.pullpipe.remote.plist ~/Library/LaunchAgents/
launchctl bootstrap gui/$UID ~/Library/LaunchAgents/com.pullpipe.remote.plist
```

Edit the plist first (relay address, one-time pairing code, home-directory paths). As a
per-user LaunchAgent it is unprivileged by construction, with `KeepAlive` restart
hardening and throttled respawns. Remove with `launchctl bootout gui/$UID/com.pullpipe.remote`.

## License

Apache-2.0 — see [LICENSE](LICENSE).