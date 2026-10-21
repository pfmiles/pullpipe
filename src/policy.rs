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