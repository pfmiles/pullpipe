//! Behavioral contract of the published CLI surface (OPS-01, D-11, D-09):
//! assert_cmd spawns the real binary and asserts exit codes and stdout/stderr copy.
//! Windows-safe by construction (Pitfall 6): string predicates and exit codes only,
//! no path literals, no shell assumptions.

use assert_cmd::Command;
use predicates::prelude::*;

// The `cli_surface` module wrapper keeps the discovery path `cli_surface::<test>` so the
// VALIDATION.md verify filters (`cargo test cli_surface::help_per_role`, `cargo test
// cli_surface::usage_errors`) resolve to real tests instead of filtering everything out.
mod cli_surface {
    use super::*;

    /// Per D-11 the shipped examples, one per role (byte-identical to src/cli.rs after_help).
    const LOCAL_EXAMPLE: &str = "pullpipe local --listen 127.0.0.1:5432 --target db.internal:5432";
    const REMOTE_EXAMPLE: &str = "pullpipe remote --connect 192.168.1.20:9000";
    const RELAY_EXAMPLE: &str = "pullpipe relay --listen 0.0.0.0:9000 --allow-non-loopback";

    /// The SEC-01/SEC-02 behavior statements every help surface ships (D-11).
    const SEC_DEFAULTS: &str = "SECURITY DEFAULTS";
    const OPTOUT_WORDING: &str = "--allow-non-loopback";
    const PRIVILEGED_CUTOFF: &str = "1024";

    fn pullpipe() -> Command {
        Command::new(assert_cmd::cargo::cargo_bin!("pullpipe"))
    }

    #[test]
    fn help_per_role() {
        // Top-level --help: all three role names, one usage example per role (D-11),
        // and the SEC-01/SEC-02 behavior statements.
        pullpipe().arg("--help").assert().success().stdout(
            predicate::str::contains("local")
                .and(predicate::str::contains("remote"))
                .and(predicate::str::contains("relay"))
                .and(predicate::str::contains(LOCAL_EXAMPLE))
                .and(predicate::str::contains(REMOTE_EXAMPLE))
                .and(predicate::str::contains(RELAY_EXAMPLE))
                .and(predicate::str::contains(SEC_DEFAULTS))
                .and(predicate::str::contains(OPTOUT_WORDING))
                .and(predicate::str::contains(PRIVILEGED_CUTOFF)),
        );

        // Each role's own --help: its role name, its own usage example, and the same
        // SEC-01/SEC-02 behavior statements (D-11 per-role help, not just top level).
        for (role, example) in [
            ("local", LOCAL_EXAMPLE),
            ("remote", REMOTE_EXAMPLE),
            ("relay", RELAY_EXAMPLE),
        ] {
            pullpipe()
                .arg(role)
                .arg("--help")
                .assert()
                .success()
                .stdout(
                    predicate::str::contains(role)
                        .and(predicate::str::contains(example))
                        .and(predicate::str::contains(SEC_DEFAULTS))
                        .and(predicate::str::contains(OPTOUT_WORDING))
                        .and(predicate::str::contains(PRIVILEGED_CUTOFF)),
                );
        }
    }

    #[test]
    fn usage_errors() {
        // (a) unknown subcommand → exit 2
        pullpipe()
            .arg("bogus")
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("unrecognized subcommand"));

        // (b) unknown flag on a role → exit 2, stderr names the flag
        pullpipe()
            .args(["local", "--nope"])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--nope"));

        // (c) dangling --listen (no target) → exit 2, stderr names --target
        pullpipe()
            .args(["local", "--listen", "127.0.0.1:54321"])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--target"));

        // (d) dangling --target (no listen) → exit 2, stderr names --listen
        pullpipe()
            .args(["local", "--target", "db.internal:5432"])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--listen"));

        // (e) relay with no --listen (OQ-1: relay requires at least one) → exit 2
        pullpipe()
            .arg("relay")
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--listen"));

        // (f) remote with no --connect → exit 2, stderr names --connect
        pullpipe()
            .arg("remote")
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--connect"));
    }
} // mod cli_surface
