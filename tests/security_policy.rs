//! SEC-01/SEC-02 startup contracts against the real binary: refusal, warning-then-bind,
//! and privileged-port rejection, identically on the CLI flag and PULLPIPE_CONFIG TOML
//! surfaces (D-01/D-04 parity). Match strings are the locked copy in 01-PATTERNS.md
//! §src/policy.rs. Windows-safe by construction (Pitfall 6): string predicates and
//! std-only process control, temp paths via std::env::temp_dir, no shell assumptions.

use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::process::{Command as StdCommand, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use assert_cmd::Command;
use predicates::prelude::*;

// The `security_policy` module wrapper keeps the discovery path
// `security_policy::<test>` so the VALIDATION.md verify filters
// (`cargo test security_policy::refuses_non_loopback`, ...) resolve to real tests.
mod security_policy {
    use super::*;

    fn pullpipe() -> Command {
        Command::new(assert_cmd::cargo::cargo_bin!("pullpipe"))
    }

    fn bin() -> &'static std::path::Path {
        assert_cmd::cargo::cargo_bin!("pullpipe")
    }

    /// Unique temp TOML path (Windows-safe: env temp dir; unique per pid+nanos).
    fn temp_toml(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "pullpipe-test-{name}-{}-{nanos}.toml",
            std::process::id()
        ))
    }

    /// The locked SEC-01 refusal copy (01-PATTERNS.md §src/policy.rs, byte-for-byte).
    const REFUSAL: &str = "non-loopback listen addresses require --allow-non-loopback";
    /// The locked SEC-02 privileged-port copy + the actionable hint.
    const PRIVILEGED: &str = "privileged port 80";
    const HINT: &str = "Choose a port in 1024..=65535";

    #[test]
    fn refuses_non_loopback() {
        // 0.0.0.0 is unspecified, hence non-loopback: refused without the opt-in flag.
        pullpipe()
            .args([
                "local",
                "--listen",
                "0.0.0.0:54321",
                "--target",
                "db.internal:5432",
            ])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains(REFUSAL));

        // The :: variant is its own case: unspecified IPv6 is refused identically.
        pullpipe()
            .args([
                "local",
                "--listen",
                "[::]:54321",
                "--target",
                "db.internal:5432",
            ])
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains(REFUSAL));
    }

    #[test]
    fn warns_then_binds_non_loopback() {
        // Reserve a free port, read it, drop it. TOCTOU between check and bind is
        // acceptable — the OS bind is the real control (RESEARCH L660).
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);

        let mut child = StdCommand::new(bin())
            .args([
                "local",
                "--allow-non-loopback",
                "--listen",
                &format!("0.0.0.0:{port}"),
                "--target",
                "db.internal:5432",
            ])
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        // Stream stderr to the wait loop (line-buffered reads from the read end; the
        // writer is std::io::Stderr behind tracing-subscriber — unbuffered).
        let (tx, rx) = mpsc::channel::<String>();
        let stderr = child.stderr.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                match line {
                    Ok(text) => {
                        if tx.send(text).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        // Bounded wait for the warning naming the bound address; fail on timeout or
        // early exit.
        let needle = format!("binding to non-loopback address 0.0.0.0:{port}");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut saw_warning = false;
        while Instant::now() < deadline {
            if let Some(status) = child.try_wait().unwrap() {
                panic!("pullpipe exited early ({status:?}) before printing the bind warning");
            }
            match rx.try_recv() {
                Ok(line) if line.to_lowercase().contains("warn") && line.contains(&needle) => {
                    saw_warning = true;
                    break;
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(20)),
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
        assert!(
            saw_warning,
            "no line carrying `{needle}` on stderr within 10s"
        );

        // The process must still be alive after warning (bind succeeded), then kill it.
        let alive = child.try_wait().unwrap().is_none();
        child.kill().unwrap();
        let _ = child.wait();
        assert!(
            alive,
            "pullpipe must stay alive after binding the warned non-loopback address"
        );
    }

    #[test]
    fn rejects_privileged_port() {
        // SEC-02: port 80 is rejected before any socket logic runs (Config::validate is
        // a pure pre-bind layer — structurally proven by policy::validate_is_io_free).
        // The assert() + 5s timeout proves the process terminates immediately; no socket
        // can be observable because validate() precedes every bind.
        pullpipe()
            .args([
                "local",
                "--listen",
                "127.0.0.1:80",
                "--target",
                "db.internal:5432",
            ])
            .timeout(Duration::from_secs(5))
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains(PRIVILEGED).and(predicate::str::contains(HINT)));
    }

    #[test]
    fn rejects_privileged_port_toml() {
        // SEC-02 on the persistence path (D-01/D-04 parity): a privileged mapping in a
        // PULLPIPE_CONFIG TOML file fails at startup with the identical locked copy.
        let path = temp_toml("privileged-toml");
        std::fs::write(
        &path,
        "allow_non_loopback = false\n\n[[mappings]]\nlisten = \"127.0.0.1:80\"\ntarget = \"db.internal:5432\"\n",
    )
    .unwrap();

        pullpipe()
            .env("PULLPIPE_CONFIG", &path)
            .arg("local")
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains(PRIVILEGED).and(predicate::str::contains(HINT)));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rejects_non_loopback_toml() {
        // SEC-01 parity: the TOML path refuses a non-loopback mapping with the same
        // refusal copy as the flags path — never silently weakened (SEC-02 transparency).
        let path = temp_toml("nonloopback-toml");
        std::fs::write(
        &path,
        "allow_non_loopback = false\n\n[[mappings]]\nlisten = \"0.0.0.0:54321\"\ntarget = \"db.internal:5432\"\n",
    )
    .unwrap();

        pullpipe()
            .env("PULLPIPE_CONFIG", &path)
            .arg("local")
            .assert()
            .failure()
            .code(2)
            .stderr(predicate::str::contains(REFUSAL));

        let _ = std::fs::remove_file(&path);
    }
} // mod security_policy
