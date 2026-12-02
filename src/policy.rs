//! SEC-01/SEC-02 pre-bind validation. Pure module: no sockets, no I/O, no address
//! construction — every listen address flows through `Config::validate()` (flag and
//! TOML paths alike) or `RelayArgs::validate()` before any binding code runs.

use crate::cli::RelayArgs;
use crate::config::{Config, ConfigError, SocketAddr};

fn check_listen(listen: SocketAddr, allow_non_loopback: bool) -> Result<(), ConfigError> {
    let p = listen.port();
    if p == 0 {
        return Err(ConfigError::Usage(format!(
            "listen {}: port 0 is not valid",
            listen
        )));
    }
    if p < 1024 {
        return Err(ConfigError::Usage(format!(
            "listen address {} uses privileged port {} (<1024). Choose a port in 1024..=65535, \
             or run with elevated privileges (root on unix, administrator on Windows).",
            listen, p
        )));
    }
    let ip = listen.ip();
    if !ip.is_loopback() && !allow_non_loopback {
        return Err(ConfigError::Usage(format!(
            "refusing to bind {}: non-loopback listen addresses require --allow-non-loopback \
             (pullpipe defaults to loopback-only binding — SEC-01)",
            listen
        )));
    }
    if !ip.is_loopback() {
        tracing::warn!(
            "binding to non-loopback address {} — connections from other hosts will be \
             accepted. Ensure only trusted networks can reach this port.",
            listen
        );
    }
    Ok(())
}

impl Config {
    /// SEC-01/SEC-02, shared by the flag and TOML paths, runs before any socket exists.
    pub fn validate(&self) -> Result<(), ConfigError> {
        for m in self.mappings.iter() {
            check_listen(m.listen, self.allow_non_loopback)?;
        }
        Ok(())
    }
}

impl RelayArgs {
    /// The same uniform policy for the relay role — no role carve-outs in v0.1.0.
    pub fn validate(&self) -> Result<(), ConfigError> {
        for &listen in &self.listen {
            check_listen(listen, self.allow_non_loopback)?;
        }
        Ok(())
    }
}

#[cfg(test)]
use crate::cli::TargetAddr;
#[cfg(test)]
use crate::config::{Mapping, MappingSet};

#[cfg(test)]
fn mapping(listen: &str) -> Mapping {
    Mapping {
        listen: listen.parse().unwrap(),
        target: TargetAddr::parse_str("db.internal:5432").unwrap(),
    }
}

#[cfg(test)]
fn config(listen: &str, allow_non_loopback: bool) -> Config {
    Config {
        mappings: MappingSet(vec![mapping(listen)]),
        allow_non_loopback,
        pair_code: None,
        key_file: None,
        no_encrypt: false,
        relay: None,
    }
}

#[test]
fn loopback_range_ok() {
    // IpAddr::is_loopback covers 127.0.0.0/8 (incl. 127.0.0.2) and ::1 — allowed
    // without the opt-in flag.
    config("127.0.0.2:5432", false)
        .validate()
        .expect("127.0.0.2 is in the loopback range");
    config("[::1]:5432", false)
        .validate()
        .expect("::1 is loopback");

    // 0.0.0.0 and :: are non-loopback — refused without the opt-in flag.
    for bad in ["0.0.0.0:5432", "[::]:5432"] {
        let err = config(bad, false)
            .validate()
            .expect_err("non-loopback must be refused without the flag");
        assert!(err.is_usage());
        assert!(
            err.to_string()
                .contains("non-loopback listen addresses require --allow-non-loopback")
        );
    }

    // The same addresses pass with the flag (warning-only, kept per-mapping).
    config("0.0.0.0:5432", true)
        .validate()
        .expect("non-loopback is allowed with the explicit opt-in");
}

#[test]
fn validate_is_io_free() {
    // validate() is a pure method (&self → Result): calling it twice on the same
    // Config gives identical outcomes — idempotent, no state.
    for c in [
        config("127.0.0.1:5432", false),
        config("0.0.0.0:5432", false),
    ] {
        let first = c.validate().map(|_| ()).map_err(|e| e.to_string());
        let second = c.validate().map(|_| ()).map_err(|e| e.to_string());
        assert_eq!(first, second, "validate() must be idempotent and stateless");
    }

    // Structural guard: policy.rs stays pre-bind by construction — no listener
    // references and no socket-layer imports, ever. (Needles are concatenated so the
    // guard's own source does not smuggle the tokens into the file it scans.)
    let src =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/policy.rs")).unwrap();
    let listener_token = ["Tcp", "Listener"].concat();
    let net_token = ["std::", "net"].concat();
    assert!(
        !src.contains(&listener_token),
        "policy.rs must never name a listener"
    );
    assert!(!src.contains(&net_token), "policy.rs must stay socket-free");
}

#[test]
fn port_zero_rejected() {
    let err = config("127.0.0.1:0", false)
        .validate()
        .expect_err("port 0 is a usage error before any socket logic");
    assert!(err.is_usage());
    assert!(err.to_string().contains("port 0 is not valid"));
}
