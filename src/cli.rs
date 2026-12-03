//! clap 4.6.7 derive surface: one binary, three roles, repeatable mapping pairs (D-02).

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::{ArgAction, Parser, Subcommand};

/// A target to dial on the remote machine. `host` stays a string so `db.internal:5432`
/// parses and resolution happens on the remote side (T5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetAddr {
    pub host: String,
    pub port: u16,
}

impl TargetAddr {
    pub fn parse_str(s: &str) -> Result<Self, String> {
        // try SocketAddr first (handles [v6]:port), else split at LAST ':' → host, port
        if let Ok(sa) = s.parse::<SocketAddr>() {
            let t = Self {
                host: sa.ip().to_string(),
                port: sa.port(),
            };
            if t.port == 0 {
                return Err("port must be 1..=65535".into());
            }
            return Ok(t);
        }
        let (h, p) = s
            .rsplit_once(':')
            .ok_or_else(|| format!("expected HOST:PORT, got {s:?}"))?;
        let host = h.trim_matches(['[', ']']);
        // T-2-01: an empty host resolves to loopback inside getaddrinfo (empirically
        // verified on macOS: getaddrinfo("") == 127.0.0.1/::1) — a ":5432" typo
        // would otherwise make the REMOTE dial its own loopback. Reject empty and
        // whitespace-padded hosts here so every parse path (CLI value_parser, TOML
        // config, remote hello re-parse) fails before any dial.
        if host.is_empty() || host.trim() != host {
            return Err(format!(
                "host must be non-empty and must not have surrounding whitespace, got {s:?}"
            ));
        }
        // IN-05 (the residual half of CR-01's typo surface, the CR-01 fix's own
        // optional clause): POSIX getaddrinfo still resolves legacy IPv4 numeric
        // shorthand with inet_aton semantics — "0" → 0.0.0.0, "127.1" /
        // "2130706433" → 127.0.0.1, "0x7f000001" → 127.0.0.1 (empirically
        // verified on the dev macOS host; Windows may error). A shorthand target
        // crosses the hello verbatim and silently makes the REMOTE dial
        // loopback/unspecified — the same misdelivery the empty-host CR-01
        // closed. Reject hosts made purely of ASCII digits and dots (a dotted
        // shorthand is not a full IP literal — those already returned via the
        // SocketAddr branch above) and 0x-prefixed hex shorthand; no legitimate
        // hostname is lost.
        let numeric_shorthand = host.chars().all(|c| c.is_ascii_digit() || c == '.');
        let hex_shorthand = host
            .strip_prefix("0x")
            .is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if numeric_shorthand || hex_shorthand {
            return Err(format!(
                "host must not be a legacy numeric shorthand — {host:?} resolves via inet_aton \
                 to a loopback/unspecified address; use a hostname or a full IP literal, got {s:?}"
            ));
        }
        let port: u16 = p.parse().map_err(|_| format!("invalid port {p:?}"))?;
        if port == 0 {
            return Err("port must be 1..=65535".into());
        }
        Ok(Self {
            host: host.to_string(),
            port,
        })
    }
}

impl std::fmt::Display for TargetAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}", self.host, self.port)
    }
}

#[derive(Parser)]
#[command(
    name = "pullpipe",
    version,
    about = "Transparent TCP port forwarder: map remote TCP sockets onto local ports",
    after_help = "EXAMPLES:\n  pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432\n  pullpipe relay --listen 0.0.0.0:9000 --allow-non-loopback\n  pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10\n\nSECURITY DEFAULTS:\n  - Binds default to loopback-only; use --allow-non-loopback to expose to other hosts.\n  - Ports below 1024 are rejected at startup."
)]
pub struct Cli {
    #[command(subcommand)]
    pub role: Role,
}

#[derive(Subcommand)]
pub enum Role {
    /// Maps a remote TCP service onto a local 127.0.0.1 port.
    #[command(
        after_help = "EXAMPLES:\n  pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432\n\nSECURITY DEFAULTS:\n  - Binds default to loopback-only; use --allow-non-loopback to expose to other hosts.\n  - Ports below 1024 are rejected at startup."
    )]
    Local(LocalArgs),
    /// Runs next to the service to expose; dials the target and forwards bytes.
    #[command(
        after_help = "EXAMPLES:\n  pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10\n\nSECURITY DEFAULTS:\n  - Binds default to loopback-only; use --allow-non-loopback to expose to other hosts.\n  - Ports below 1024 are rejected at startup."
    )]
    Remote(RemoteArgs),
    /// Runs the dumb relay that splices two encrypted tunnels together.
    #[command(
        after_help = "EXAMPLES:\n  pullpipe relay --listen 0.0.0.0:9000 --allow-non-loopback\n\nSECURITY DEFAULTS:\n  - Binds default to loopback-only; use --allow-non-loopback to expose to other hosts.\n  - Ports below 1024 are rejected at startup."
    )]
    Relay(RelayArgs),
    /// Print a fresh one-time pairing code (8 digits, grouped).
    PairCode(PairCodeArgs),
}

/// No fields: `pullpipe pair-code` generates and prints one fresh code (D-04-09).
#[derive(clap::Args)]
pub struct PairCodeArgs {}

/// D-04-09 / CRYP-02: the one-time pairing code is exactly 8 ASCII digits —
/// validated at parse time on every input surface (CLI flag, env, TOML) so the
/// low-entropy string only ever feeds the pairing KDF.
pub fn parse_pair_code(s: &str) -> Result<String, String> {
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        Ok(s.to_string())
    } else {
        Err(format!(
            "pairing code must be exactly 8 ASCII digits, got {s:?}"
        ))
    }
}

/// Maps a remote TCP service onto a local 127.0.0.1 port. (this doc line becomes --help text)
#[derive(clap::Args)]
pub struct LocalArgs {
    #[arg(long, value_name = "ADDR", action = ArgAction::Append, num_args = 1,
          help = "Local address to bind (default policy: loopback only)")]
    pub listen: Vec<SocketAddr>,
    #[arg(long, value_name = "HOST:PORT", action = ArgAction::Append, num_args = 1,
          value_parser = TargetAddr::parse_str,
          help = "Target to dial on the remote machine; may be a hostname (resolved remotely)")]
    pub target: Vec<TargetAddr>,
    #[arg(long, help = "Permit non-loopback listen addresses (prints a warning)")]
    pub allow_non_loopback: bool, // SEC-01 explicit opt-in
    #[arg(
        long,
        env = "PULLPIPE_CONFIG",
        value_name = "PATH",
        help = "TOML config file (default ~/.config/pullpipe/config.toml)"
    )]
    pub config: Option<PathBuf>, // D-04 (requires clap `env` feature)
    #[arg(
        long,
        env = "PULLPIPE_PAIR_CODE",
        value_name = "CODE",
        value_parser = parse_pair_code,
        help = "One-time pairing code (from `pullpipe pair-code`; feeds the pairing KDF only)"
    )]
    pub pair_code: Option<String>, // CRYP-02: code enters crypto through the KDF only
    #[arg(
        long,
        value_name = "HOST:PORT",
        value_parser = TargetAddr::parse_str,
        help = "Relay address to attach to when pairing with --pair-code (D-04-01 both-dial topology)"
    )]
    pub relay: Option<TargetAddr>,
    #[arg(
        long = "key-file",
        value_name = "PATH",
        help = "Direct-mode keyfile path (default: auto-generated 0600 under the XDG config dir)"
    )]
    pub key_file: Option<PathBuf>, // CRYP-03: explicit keyfile override
    #[arg(
        long = "no-encrypt",
        help = "Disable the Noise encryption layer (debugging only — prints a loud warning)"
    )]
    pub no_encrypt: bool, // CRYP-04 escape hatch, never the default
}

/// Runs next to the service to expose; dials the target through the ready
/// connection and forwards bytes (D-01/T5, D-03 --dial-timeout bounds the dial).
#[derive(clap::Args)]
pub struct RemoteArgs {
    #[arg(long, value_name = "HOST:PORT", value_parser = TargetAddr::parse_str,
          help = "Address of the local/relay end to connect to; syntax-validated this phase")]
    pub connect: TargetAddr,
    #[arg(
        long,
        value_name = "SECS",
        default_value_t = 10,
        allow_hyphen_values = true,
        help = "Dial timeout in seconds applied to remote target dials; 0 = no explicit timeout (OS default)"
    )]
    pub dial_timeout: u64,
    #[arg(
        long,
        env = "PULLPIPE_PAIR_CODE",
        value_name = "CODE",
        value_parser = parse_pair_code,
        help = "One-time pairing code (from `pullpipe pair-code`; feeds the pairing KDF only)"
    )]
    pub pair_code: Option<String>, // CRYP-02: code enters crypto through the KDF only
    #[arg(
        long = "key-file",
        value_name = "PATH",
        help = "Direct-mode keyfile path (default: auto-generated 0600 under the XDG config dir)"
    )]
    pub key_file: Option<PathBuf>, // CRYP-03: explicit keyfile override
    #[arg(
        long = "no-encrypt",
        help = "Disable the Noise encryption layer (debugging only — prints a loud warning)"
    )]
    pub no_encrypt: bool, // CRYP-04 escape hatch, never the default
    #[arg(
        long = "audit-file",
        value_name = "PATH",
        conflicts_with = "no_audit",
        help = "Audit log path (SEC-03; default: <XDG state dir>/pullpipe/audit.jsonl)"
    )]
    pub audit_file: Option<PathBuf>, // SEC-03: explicit trust-record destination
    #[arg(
        long = "no-audit",
        conflicts_with = "audit_file",
        help = "Disable the per-flow JSONL audit record (SEC-03 opt-out)"
    )]
    pub no_audit: bool, // SEC-03 explicit opt-out; on-by-default trust record
}

/// Runs the dumb relay that splices two encrypted tunnels together.
#[derive(clap::Args)]
pub struct RelayArgs {
    #[arg(long, value_name = "ADDR", action = ArgAction::Append, num_args = 1,
          help = "Local address to bind (default policy: loopback only)")]
    pub listen: Vec<SocketAddr>,
    #[arg(long, help = "Permit non-loopback listen addresses (prints a warning)")]
    pub allow_non_loopback: bool, // SEC-01 explicit opt-in
}
