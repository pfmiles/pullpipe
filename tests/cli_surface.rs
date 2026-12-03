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
    const REMOTE_EXAMPLE: &str = "pullpipe remote --connect 192.168.1.20:9000 --dial-timeout 10";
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
        // Remote arm carries the published D-03 flag (02-02): --dial-timeout names
        // the flag and annotates its default, remote-only per the locked contract.
        pullpipe()
            .arg("remote")
            .arg("--help")
            .assert()
            .success()
            .stdout(
                predicate::str::contains("--dial-timeout")
                    .and(predicate::str::contains("[default: 10]")),
            );
    }

    #[test]
    fn audit_flags_locked() {
        // (a) D-05-12: remote --help lists both audit flags with the path hint.
        pullpipe()
            .arg("remote")
            .arg("--help")
            .assert()
            .success()
            .stdout(
                predicate::str::contains("--audit-file <PATH>")
                    .and(predicate::str::contains("--no-audit"))
                    .and(predicate::str::contains("audit.jsonl")),
            );

        // (b) D-05-12: --audit-file and --no-audit are mutually exclusive —
        // exit 2, stderr names both flags (clap conflicts_with contract).
        pullpipe()
            .args([
                "remote",
                "--connect",
                "127.0.0.1:9000",
                "--no-encrypt",
                "--audit-file",
                "/tmp/pullpipe-audit-surface.jsonl",
                "--no-audit",
            ])
            .assert()
            .failure()
            .code(2)
            .stderr(
                predicate::str::contains("--no-audit")
                    .and(predicate::str::contains("--audit-file")),
            );

        // (c) D-05-12: --audit-file alone parses past arg validation — the
        // accepted-args observable the suite uses (help still exits 0).
        pullpipe()
            .args([
                "remote",
                "--connect",
                "127.0.0.1:9000",
                "--audit-file",
                "/tmp/pullpipe-audit-surface.jsonl",
            ])
            .arg("--help")
            .assert()
            .success();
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

    #[test]
    fn target_empty_host_rejected() {
        // CR-01 unit leg: the parser itself rejects empty and whitespace-padded
        // hosts, so no dial path (CLI value_parser, TOML config, remote hello
        // re-parse) can ever carry one — an empty host resolves to the dialing
        // machine's own loopback inside getaddrinfo.
        for bad in [":5432", ":443", " :443", "[ ]:80", "\t:1"] {
            assert!(
                pullpipe::cli::TargetAddr::parse_str(bad).is_err(),
                "CR-01: target {bad:?} must be rejected at parse time"
            );
        }

        // CR-01 CLI leg: --target ':5432' must fail at CLI parse time (clap usage
        // error, exit 2) — the typo never crosses the hello, never dials.
        pullpipe()
            .args(["local", "--listen", "127.0.0.1:54321", "--target", ":5432"])
            .assert()
            .failure()
            .code(2)
            .stderr(
                predicate::str::contains("--target")
                    .and(predicate::str::contains("host must be non-empty")),
            );
    }

    #[test]
    fn target_numeric_shorthand_rejected() {
        // IN-05 unit legs (the residual half of CR-01's typo surface): POSIX
        // getaddrinfo resolves legacy IPv4 numeric shorthand with inet_aton
        // semantics — "0" → 0.0.0.0, "127.1" / "2130706433" → 127.0.0.1,
        // "0x7f000001" → 127.0.0.1 — so a bare-number target would silently
        // make the REMOTE dial its own loopback. The parser rejects every
        // shorthand form; full IP literals (SocketAddr branch) and
        // alphanumeric hostnames (remote DNS) still parse.
        for bad in [
            "8888:5432",
            "0:5432",
            "2130706433:5432",
            "127.1:5432",
            "0x7f000001:5432",
        ] {
            match pullpipe::cli::TargetAddr::parse_str(bad) {
                Ok(_) => panic!("IN-05: numeric shorthand {bad:?} must be rejected"),
                Err(e) => assert!(
                    e.contains("numeric shorthand"),
                    "IN-05: rejection for {bad:?} must name the numeric shorthand, got {e:?}"
                ),
            }
        }

        // Full IP literals stay legal — they already parse in the SocketAddr branch.
        for ok in ["192.168.1.20:5432", "127.0.0.1:80", "[::1]:5432"] {
            pullpipe::cli::TargetAddr::parse_str(ok)
                .unwrap_or_else(|e| panic!("IN-05: IP literal {ok:?} must parse, got {e:?}"));
        }

        // Alphanumeric hosts still parse and still go to remote DNS.
        let t = pullpipe::cli::TargetAddr::parse_str("v246:5432")
            .expect("IN-05: alphanumeric host must parse");
        assert_eq!(t.host, "v246");
        assert_eq!(t.port, 5432);

        // IN-05 CLI leg: `--target 8888:5432` must fail at CLI parse time
        // (clap usage error, exit 2) — the shorthand never crosses the hello.
        pullpipe()
            .args([
                "local",
                "--listen",
                "127.0.0.1:54321",
                "--target",
                "8888:5432",
            ])
            .assert()
            .failure()
            .code(2)
            .stderr(
                predicate::str::contains("--target")
                    .and(predicate::str::contains("numeric shorthand")),
            );
    }

    #[test]
    fn dial_timeout_parse() {
        // (a) non-integer value → exit 2, stderr names --dial-timeout
        // (clap's u64 value_parser rejects it at parse time)
        pullpipe()
            .args([
                "remote",
                "--connect",
                "127.0.0.1:9000",
                "--dial-timeout",
                "abc",
            ])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--dial-timeout"));

        // (b) negative value → exit 2, stderr names --dial-timeout (u64 rejects it)
        pullpipe()
            .args([
                "remote",
                "--connect",
                "127.0.0.1:9000",
                "--dial-timeout",
                "-1",
            ])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains("--dial-timeout"));

        // (c) remote-only contract (D-03 + RESEARCH OQ2 default-no): local --help
        // never names --dial-timeout — no symmetric flag may leak onto the local role.
        pullpipe()
            .args(["local", "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("--dial-timeout").not());
    }

    #[test]
    fn dial_timeout_binding() {
        // D-03 pure binding legs: 0 ⇒ None (no timeout wrap — the OS default
        // connect timeout applies), n ⇒ Some(Duration::from_secs(n)) fed into
        // redial_loop's timeout wrap. run() itself is not unit-testable, so the
        // mapping is extracted as timeout_from_flag and behavior-tested here —
        // no async runtime, no process spawn (immune to the dev-machine spawn
        // SIGKILL limitation).
        use pullpipe::remote::timeout_from_flag;
        use std::time::Duration;

        assert_eq!(timeout_from_flag(0), None);
        assert_eq!(timeout_from_flag(1), Some(Duration::from_secs(1)));
        assert_eq!(timeout_from_flag(10), Some(Duration::from_secs(10)));
    }

    #[test]
    fn pair_code_subcommand_prints_grouped_code() {
        // CRYP-02 / D-04-09: `pullpipe pair-code` prints one fresh 8-digit code
        // grouped 1234-5678 on stdout and exits 0.
        let out = pullpipe()
            .arg("pair-code")
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let out = String::from_utf8(out).expect("stdout utf8");
        let code = out.trim();
        assert_eq!(
            code.len(),
            9,
            "pair-code stdout must be `1234-5678`-shaped, got {code:?}"
        );
        assert_eq!(
            code.as_bytes().get(4),
            Some(&b'-'),
            "pair-code stdout must group the digits at position 5, got {code:?}"
        );
        assert!(
            code.replace('-', "").bytes().all(|b| b.is_ascii_digit())
                && code.replace('-', "").len() == 8,
            "pair-code stdout must be exactly 8 digits, got {code:?}"
        );
    }

    #[test]
    fn pair_code_flags_parse_on_both_roles() {
        // `--pair-code CODE` on both roles (help exits 0 once the flag exists)
        for (role, extra) in [
            (
                "local",
                &[
                    "--listen",
                    "127.0.0.1:54321",
                    "--target",
                    "db.internal:5432",
                ][..],
            ),
            ("remote", &["--connect", "127.0.0.1:9000"][..]),
        ] {
            let mut cmd = pullpipe();
            cmd.arg(role)
                .args(extra)
                .args(["--pair-code", "12345678", "--help"]);
            cmd.assert().success();
        }
        // The env form PULLPIPE_PAIR_CODE also satisfies the code input.
        pullpipe()
            .args(["remote", "--connect", "127.0.0.1:9000", "--help"])
            .env("PULLPIPE_PAIR_CODE", "12345678")
            .assert()
            .success();
    }

    #[test]
    fn bad_pair_code_rejected_with_value_named() {
        // A malformed code (wrong length / non-digits) fails at parse time: exit
        // 2 and the stderr names the value-validation (the value_parser message).
        for bad in ["1234", "123456789", "1234567a", "1234-567"] {
            pullpipe()
                .args(["remote", "--connect", "127.0.0.1:9000", "--pair-code", bad])
                .assert()
                .failure()
                .code(2)
                .stderr(
                    predicate::str::contains("--pair-code")
                        .and(predicate::str::contains("8 ASCII digits")),
                );
        }
    }

    #[test]
    fn toml_pair_code_parses() {
        // TOML `pair_code = "12345678"` parses into Config.pair_code for the
        // local role; the strict schema must no longer reject it.
        let dir = std::env::temp_dir().join(format!("pullpipe-cli-fixture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join(format!(
            "pair-code-{}.toml",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(
            &path,
            "pair_code = \"12345678\"\n[[mappings]]\nlisten = \"127.0.0.1:5432\"\ntarget = \"db.internal:5432\"\n",
        )
        .expect("toml write");
        let args = pullpipe::cli::LocalArgs {
            listen: vec![],
            target: vec![],
            allow_non_loopback: false,
            config: Some(path.clone()),
            pair_code: None,
            key_file: None,
            no_encrypt: false,
            relay: None,
        };
        let routed = pullpipe::config::Config::resolve(&args);
        let parsed = routed.expect("TOML with pair_code must resolve for the local role");
        assert_eq!(
            parsed.pair_code.as_deref(),
            Some("12345678"),
            "Config.pair_code must carry the TOML value"
        );
        assert!(!parsed.allow_non_loopback, "sanity: defaults untouched");

        // Flags replace TOML (D-01): a CLI code wins over the file value.
        let flag_args = pullpipe::cli::LocalArgs {
            pair_code: Some("87654321".into()),
            ..args
        };
        let flag_resolved = pullpipe::config::Config::resolve(&flag_args)
            .expect("flags-path resolution must succeed");
        assert_eq!(
            flag_resolved.pair_code.as_deref(),
            Some("87654321"),
            "D-01: the --pair-code flag replaces the TOML pair_code"
        );

        // The strict schema still rejects unknown fields (deny_unknown_fields intact).
        let bad = dir.join("bogus.toml");
        std::fs::write(
            &bad,
            "[[mappings]]\nlisten = \"127.0.0.1:5432\"\ntarget = \"db.internal:5432\"\nunknown_field = true\n",
        )
        .expect("toml write");
        let bad_args = pullpipe::cli::LocalArgs {
            config: Some(bad),
            ..flag_args
        };
        assert!(
            pullpipe::config::Config::resolve(&bad_args).is_err(),
            "deny_unknown_fields must still reject unknown TOML keys"
        );
    }

    #[test]
    fn key_file_and_no_encrypt_flags_parse_on_both_roles() {
        // --key-file parses as a path and --no-encrypt as a bool on both roles
        // (help exits 0 once the flags exist).
        for (role, extra) in [
            (
                "local",
                &[
                    "--listen",
                    "127.0.0.1:54321",
                    "--target",
                    "db.internal:5432",
                ][..],
            ),
            ("remote", &["--connect", "127.0.0.1:9000"][..]),
        ] {
            let mut cmd = pullpipe();
            cmd.arg(role).args(extra).args([
                "--key-file",
                "/tmp/pp-test.key",
                "--no-encrypt",
                "--help",
            ]);
            cmd.assert().success();
        }
    }

    #[test]
    fn relay_flag_parses_on_local() {
        // D-04-01: the local role names the relay address it will attach to
        // when a pairing code is present (--relay REF on the local surface).
        pullpipe()
            .args([
                "local",
                "--listen",
                "127.0.0.1:54321",
                "--target",
                "db.internal:5432",
                "--relay",
                "relay.example:9000",
                "--help",
            ])
            .assert()
            .success();
    }
} // mod cli_surface
