//! Local role skeleton: config was resolved and validated before we run; bind mapping #0
//! and hold until SIGINT.

use tokio::net::TcpListener;

use crate::config::{Config, ConfigError};

/// Bind mapping #0 (D-03: single-mapping execution) and hold until Ctrl-C.
pub async fn run(config: Config) -> Result<(), ConfigError> {
    let mapping = config
        .mappings
        .first()
        .ok_or_else(|| ConfigError::Usage("no mappings to execute".into()))?;
    if config.mappings.len() > 1 {
        tracing::info!(
            "configured with {} mappings; executing mapping 1",
            config.mappings.len()
        );
    }
    let _listener = TcpListener::bind(mapping.listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {}: {e}", mapping.listen)))?;
    tracing::info!("listening on {} -> {}", mapping.listen, mapping.target);
    #[allow(clippy::never_loop)]
    // Phase 2 adds the accept/pump arm here; Ctrl-C is the only arm today
    loop {
        tokio::select! {
            // Phase 2 inserts the accept/pump arm here; keep the listener decoupled from
            // connection/tunnel lifetime (T6 groundwork)
            // Phase 2: apply set_nodelay to every accepted and dialed socket via one pump helper
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("received signal, shutting down");
                break;
            }
        }
    }
    Ok(())
}
