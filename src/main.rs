use clap::Parser;

use pullpipe::cli::{Cli, Role};
use pullpipe::config::{Config, ConfigError};

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    pullpipe::logging::init();
    let code = match run(cli).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e:#}");
            if e.is_usage() { 2 } else { 1 }
        }
    };
    std::process::exit(code);
}

async fn run(cli: Cli) -> Result<(), ConfigError> {
    match cli.role {
        Role::Local(args) => {
            let config = Config::resolve(&args)?;
            // Policy runs before any role body: SEC-01/SEC-02 on both flag and TOML paths.
            config.validate()?;
            pullpipe::local::run(config).await
        }
        Role::Remote(args) => pullpipe::remote::run(args).await,
        Role::Relay(args) => pullpipe::relay::run(args).await,
        Role::PairCode(_) => pullpipe::pairing::run_pair_code(),
    }
}
