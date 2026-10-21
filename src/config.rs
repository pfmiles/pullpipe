//! Mapping model (D-03: N-capable, single-mapping execution) and CLI/TOML resolution
//! with the locked D-01/D-04 precedence.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::cli::{LocalArgs, TargetAddr};

pub use std::net::SocketAddr;

/// Typed error head: `Usage` (exit 2) vs `Runtime` (exit 1).
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    Usage(String),
    #[error("{0}")]
    Runtime(String),
}

impl ConfigError {
    pub fn is_usage(&self) -> bool {
        matches!(self, ConfigError::Usage(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    pub listen: SocketAddr,
    pub target: TargetAddr,
}

/// N-capable mapping list; execution runs mapping #0 only (D-03).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MappingSet(pub Vec<Mapping>);

impl MappingSet {
    pub fn iter(&self) -> impl Iterator<Item = &Mapping> {
        self.0.iter()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn first(&self) -> Option<&Mapping> {
        self.0.first()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Config {
    pub mappings: MappingSet,
    pub allow_non_loopback: bool,
}

impl Config {
    /// D-01 resolution, locked precedence: any `--listen`/`--target` present ⇒ flags only
    /// (the TOML file is not read at all); otherwise resolve the config path in the
    /// PULLPIPE_CONFIG → XDG → ~/.config order (Windows: %APPDATA%).
    pub fn resolve(args: &LocalArgs) -> Result<Config, ConfigError> {
        let flags_present = !args.listen.is_empty() || !args.target.is_empty();
        if flags_present {
            if args.listen.len() != args.target.len() {
                return Err(ConfigError::Usage(format!(
                    "`--listen` and `--target` must be provided in matching pairs: got {} `--listen` \
                     and {} `--target` value(s); every `--listen` needs a matching `--target`",
                    args.listen.len(),
                    args.target.len()
                )));
            }
            let mappings = args
                .listen
                .iter()
                .cloned()
                .zip(args.target.iter().cloned())
                .map(|(listen, target)| Mapping { listen, target })
                .collect();
            return Ok(Config {
                mappings: MappingSet(mappings),
                allow_non_loopback: args.allow_non_loopback,
            });
        }
        Self::from_config_file(args.config.as_deref())
    }

    fn from_config_file(explicit: Option<&Path>) -> Result<Config, ConfigError> {
        let (path, is_explicit) = match explicit {
            Some(p) => (p.to_path_buf(), true),
            None => (default_config_path()?, false),
        };
        let raw = std::fs::read_to_string(&path).map_err(|e| {
            if is_explicit {
                // explicit path missing = hard error (env/flag named the file)
                ConfigError::Runtime(format!(
                    "failed to read config file {}: {e}",
                    path.display()
                ))
            } else {
                ConfigError::Usage(format!(
                    "no config file at {} (default path); provide `--listen`/`--target` \
                     mappings or see `pullpipe local --help`",
                    path.display()
                ))
            }
        })?;
        let file: TomlConfig = toml::from_str(&raw).map_err(|e| {
            ConfigError::Usage(format!("invalid config file {}: {e}", path.display()))
        })?;
        let mut mappings = Vec::with_capacity(file.mappings.len());
        for entry in file.mappings {
            let listen = entry.listen.parse::<SocketAddr>().map_err(|e| {
                ConfigError::Usage(format!(
                    "config file {}: invalid listen address {:?}: {e}",
                    path.display(),
                    entry.listen
                ))
            })?;
            let target = TargetAddr::parse_str(&entry.target).map_err(|e| {
                ConfigError::Usage(format!(
                    "config file {}: invalid target {:?}: {e}",
                    path.display(),
                    entry.target
                ))
            })?;
            mappings.push(Mapping { listen, target });
        }
        if mappings.is_empty() {
            return Err(ConfigError::Usage(format!(
                "config file {} defines no [[mappings]] entries; add at least one mapping or \
                 provide `--listen`/`--target`",
                path.display()
            )));
        }
        Ok(Config {
            mappings: MappingSet(mappings),
            allow_non_loopback: file.allow_non_loopback,
        })
    }
}

/// D-01 TOML schema: strict (deny_unknown_fields), parsed to typed values through the
/// same parse functions as the CLI path (same parser, same errors).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlConfig {
    #[serde(default)]
    allow_non_loopback: bool,
    #[serde(default)]
    mappings: Vec<TomlMapping>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TomlMapping {
    listen: String,
    target: String,
}

/// D-04 default path: unix = $XDG_CONFIG_HOME/pullpipe/config.toml, else
/// ~/.config/pullpipe/config.toml; Windows = %APPDATA%/pullpipe/config.toml.
fn default_config_path() -> Result<PathBuf, ConfigError> {
    if cfg!(windows) {
        let appdata = std::env::var_os("APPDATA").ok_or_else(|| {
            ConfigError::Runtime(
                "APPDATA is not set; cannot resolve the default config path \
                 (set PULLPIPE_CONFIG instead)"
                    .into(),
            )
        })?;
        return Ok(PathBuf::from(appdata).join("pullpipe").join("config.toml"));
    }
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or_else(|| {
            ConfigError::Runtime(
                "neither XDG_CONFIG_HOME nor HOME is set; cannot resolve the default config \
                 path (set PULLPIPE_CONFIG instead)"
                    .into(),
            )
        })?;
    Ok(dir.join("pullpipe").join("config.toml"))
}