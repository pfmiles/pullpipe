//! Relay role skeleton: bind the first `--listen` address under the same uniform
//! SEC-01/SEC-02 policy and hold until SIGINT. The relay stays dumb by construction —
//! this module never imports the local/remote roles and shares no crypto path.

use tokio::net::TcpListener;

use crate::cli::RelayArgs;
use crate::config::ConfigError;

/// Policy-validate, bind mapping #0 of `--listen`, log the banner, hold until Ctrl-C.
pub async fn run(args: RelayArgs) -> Result<(), ConfigError> {
    let listen = *args.listen.first().ok_or_else(|| {
        ConfigError::Usage("relay requires at least one `--listen` address".into())
    })?;
    if args.listen.len() > 1 {
        tracing::info!(
            "configured with {} mappings; executing mapping 1",
            args.listen.len()
        );
    }
    args.validate()?;
    let _listener = TcpListener::bind(listen)
        .await
        .map_err(|e| ConfigError::Runtime(format!("failed to bind {listen}: {e}")))?;
    tracing::info!("relay listening on {listen}");
    #[allow(clippy::never_loop)]
    // Phase 2 adds the accept/pump arm here; Ctrl-C is the only arm today
    loop {
        tokio::select! {
            // Phase 2 inserts the accept/pump arm here; keep the listener decoupled from
            // connection/tunnel lifetime (T6 groundwork)
            // Phase 2: apply the TCP option to every accepted and dialed socket via the
            // one pump helper (src/pump.rs)
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("received signal, shutting down");
                break;
            }
        }
    }
    Ok(())
}
