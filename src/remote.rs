//! Remote role skeleton: `--connect` is already parsed as the typed `TargetAddr`, so
//! this phase validates syntax (clap) and awaits Ctrl-C only; real dialing is Phase 2.

use crate::cli::RemoteArgs;
use crate::config::ConfigError;

/// Log the connect target and hold until Ctrl-C (no listener this phase).
pub async fn run(args: RemoteArgs) -> Result<(), ConfigError> {
    tracing::info!(
        "remote role started (connect target {}); waiting for Ctrl-C",
        args.connect
    );
    #[allow(clippy::never_loop)]
    // Phase 2 adds the dial/pump arm here; Ctrl-C is the only arm today
    loop {
        tokio::select! {
            // Phase 2 inserts the dial/pump arm here; keep the tunnel lifetime decoupled
            // from the local listener (T6 groundwork)
            // Phase 2: apply set_nodelay to every accepted and dialed socket via one pump helper
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("received signal, shutting down");
                break;
            }
        }
    }
    Ok(())
}
