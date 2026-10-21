//! tracing subscriber init (D-10): timestamps, color on TTY, plain when redirected,
//! RUST_LOG via EnvFilter. Everything goes to stderr — stdout is reserved.

use std::io::IsTerminal;

pub fn init() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr) // stdout stays clean for future pairing/QR output
        .with_ansi(std::io::stderr().is_terminal()) // verified: ANSI is OFF by default in 0.3.23
        .init();
}
