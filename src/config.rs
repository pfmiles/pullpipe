//! Mapping model (D-03: N-capable, single-mapping execution) and CLI/TOML resolution
//! with the locked D-01/D-04 precedence.

use std::path::PathBuf;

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
    /// One-time pairing code for the local role (CRYP-02/D-04-09): CLI/env wins
    /// over TOML (D-01 flags-replace-TOML), never absent-and-forgotten silently.
    pub pair_code: Option<String>,
    /// Direct-mode keyfile override (CRYP-03; default: XDG keys/ auto-generated).
    pub key_file: Option<PathBuf>,
    /// Explicit --no-encrypt bypass (CRYP-04 escape hatch, warned, never default).
    pub no_encrypt: bool,
    /// Relay address the local role attaches to when pairing (D-04-01).
    pub relay: Option<TargetAddr>,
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
                pair_code: args.pair_code.clone(),
                key_file: args.key_file.clone(),
                no_encrypt: args.no_encrypt,
                relay: args.relay.clone(),
            });
        }
        Self::from_config_file(args)
    }

    fn from_config_file(args: &LocalArgs) -> Result<Config, ConfigError> {
        let explicit = args.config.as_deref();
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
        // CRYP-02: the TOML code rides the SAME strict 8-digit validation as
        // the CLI/env surface — one parser, one error shape.
        let pair_code =
            match file.pair_code.clone() {
                Some(code) => Some(crate::cli::parse_pair_code(&code).map_err(|e| {
                    ConfigError::Usage(format!("config file {}: {e}", path.display()))
                })?),
                None => None,
            };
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
        // The relay address rides the same TargetAddr parser as the CLI path.
        let relay = match file.relay.clone() {
            Some(r) => Some(TargetAddr::parse_str(&r).map_err(|e| {
                ConfigError::Usage(format!(
                    "config file {}: invalid relay address {:?}: {e}",
                    path.display(),
                    r
                ))
            })?),
            None => None,
        };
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
            // D-01 flags-replace-TOML: a CLI/env code wins over the file value.
            pair_code: args.pair_code.clone().or(pair_code),
            key_file: args.key_file.clone(),
            no_encrypt: args.no_encrypt,
            relay: args.relay.clone().or(relay),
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
    #[serde(default)]
    pair_code: Option<String>,
    #[serde(default)]
    relay: Option<String>,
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

#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
fn temp_toml_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "pullpipe-test-{name}-{}-{nanos}.toml",
        std::process::id()
    ))
}

#[cfg(test)]
fn empty_args() -> LocalArgs {
    LocalArgs {
        listen: vec![],
        target: vec![],
        allow_non_loopback: false,
        config: None,
        pair_code: None,
        key_file: None,
        no_encrypt: false,
        relay: None,
    }
}

#[test]
fn n_mappings_flag_and_toml() {
    // CLI flags: 3 repeated pairs, modeled and kept in declaration order (D-03).
    let args = LocalArgs {
        listen: vec![
            "127.0.0.1:1024".parse().unwrap(),
            "127.0.0.1:1025".parse().unwrap(),
            "127.0.0.1:1026".parse().unwrap(),
        ],
        target: vec![
            TargetAddr::parse_str("db.internal:5432").unwrap(),
            TargetAddr::parse_str("db.internal:5433").unwrap(),
            TargetAddr::parse_str("db.internal:5434").unwrap(),
        ],
        ..empty_args()
    };
    let cfg = Config::resolve(&args).expect("3 flag pairs resolve");
    assert_eq!(cfg.mappings.len(), 3);
    for (i, expect_port) in [1024u16, 1025, 1026].iter().enumerate() {
        assert_eq!(cfg.mappings.0[i].listen.port(), *expect_port);
        assert_eq!(
            cfg.mappings.0[i].target,
            TargetAddr::parse_str(&format!("db.internal:{}", *expect_port + 4408)).unwrap()
        );
    }

    // TOML: 2 entries, order preserved, mapping[0] equals entry 0.
    let path = temp_toml_path("n-mappings");
    std::fs::write(
            &path,
            "allow_non_loopback = false\n\n[[mappings]]\nlisten = \"127.0.0.1:2048\"\ntarget = \"one.internal:1111\"\n\n[[mappings]]\nlisten = \"127.0.0.1:2049\"\ntarget = \"two.internal:2222\"\n",
        )
        .unwrap();
    let toml_args = LocalArgs {
        config: Some(path.clone()),
        ..empty_args()
    };
    let from_toml = Config::resolve(&toml_args).expect("TOML config resolves");
    assert_eq!(from_toml.mappings.len(), 2);
    assert_eq!(
        from_toml.mappings.0[0].listen,
        "127.0.0.1:2048".parse().unwrap()
    );
    assert_eq!(
        from_toml.mappings.0[0].target,
        TargetAddr::parse_str("one.internal:1111").unwrap()
    );
    assert_eq!(
        from_toml.mappings.0[1].listen,
        "127.0.0.1:2049".parse().unwrap()
    );
    assert_eq!(
        from_toml.mappings.0[1].target,
        TargetAddr::parse_str("two.internal:2222").unwrap()
    );
    assert!(!from_toml.allow_non_loopback);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn precedence_flags_replace_toml() {
    // D-01: a mapping flag present + a config path pointing at a file that would
    // hard-error (it does not exist) ⇒ flags-only; the TOML is never consulted.
    let missing = temp_toml_path("never-read");
    let args = LocalArgs {
        listen: vec!["127.0.0.1:1024".parse().unwrap()],
        target: vec![TargetAddr::parse_str("db.internal:5432").unwrap()],
        config: Some(missing),
        ..empty_args()
    };
    let cfg = Config::resolve(&args).expect("flags replace TOML — no merge, no read");
    assert_eq!(cfg.mappings.len(), 1);
    assert_eq!(cfg.mappings.0[0].target.host, "db.internal");

    // Dangling single flag ⇒ usage error naming both flags.
    let dangling = LocalArgs {
        listen: vec!["127.0.0.1:1024".parse().unwrap()],
        ..empty_args()
    };
    let err = Config::resolve(&dangling).expect_err("dangling --listen is a usage error");
    assert!(err.is_usage());
    let msg = err.to_string();
    assert!(
        msg.contains("--listen") && msg.contains("--target"),
        "usage error names both flags: {msg}"
    );
}

#[test]
fn strict_toml_rejects_unknown_field() {
    let path = temp_toml_path("typo");
    std::fs::write(
            &path,
            "allow_non_loopback = false\n\n[[mappings]]\nlistne = \"127.0.0.1:2048\"\ntarget = \"db.internal:5432\"\n",
        )
        .unwrap();
    let args = LocalArgs {
        config: Some(path.clone()),
        ..empty_args()
    };
    let err = Config::resolve(&args).expect_err("typo field must be rejected");
    assert!(err.is_usage());
    let msg = err.to_string();
    assert!(
        msg.contains(&path.display().to_string()),
        "error names the config file path: {msg}"
    );
    assert!(
        msg.to_lowercase().contains("line"),
        "error carries a line number: {msg}"
    );
    let _ = std::fs::remove_file(&path);
}
