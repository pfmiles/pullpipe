//! SEC-03 machine evidence (D-05-01..04/12): the remote-side JSONL audit
//! trail — one record per completed inbound flow, default state-dir path,
//! `--audit-file` override, `--no-audit` opt-out, and fail-fast on an
//! unwritable path. Every leg drives the PRODUCTION `remote::run` wiring
//! (not a fixture shortcut), over the in-process L1/L2 session assembly
//! established by the direct-mode fixtures.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use pullpipe::cli::RemoteArgs;
use pullpipe::keys::ensure_keyfile;
use pullpipe::local::{AcceptKind, feeder, serve, session_acceptor};

/// Serializes process-wide env mutation (XDG_STATE_HOME) across the parallel
/// tests of this binary — tokio-flavored because the guard spans awaits
/// (clippy await_holding_lock).
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn temp_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pullpipe-audit-m3-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    dir
}

/// The in-process direct-mode assembly (direct_m0 shape): L1 accepts the
/// client, L2 receives the remote's ready dial, an echo server answers the
/// flow, and a shared keyfile carries the direct-mode PSK.
struct Fixture {
    l1_addr: SocketAddr,
    l2_addr: SocketAddr,
    key_file: PathBuf,
    _handles: Vec<JoinHandle<()>>,
}

async fn spawn_fixture() -> Fixture {
    // Echo target: the remote dials it per flow (T5 resolution is exercised
    // through GetAddrInfo on the numeric 127.0.0.1 loopback).
    let echo = TcpListener::bind("127.0.0.1:0").await.expect("echo bind");
    let echo_addr = echo.local_addr().expect("echo addr");
    let echo_handle = tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = echo.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                loop {
                    match sock.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if sock.write_all(&buf[..n]).await.is_err() {
                                break;
                            }
                        }
                    }
                }
                let _ = sock.shutdown().await;
            });
        }
    });

    let key_dir = temp_dir("keys");
    let key_file = key_dir.join("pullpipe-audit.key");
    let _ = ensure_keyfile(&key_file).expect("keyfile provisions");

    let l1 = TcpListener::bind("127.0.0.1:0").await.expect("l1 bind");
    let l1_addr = l1.local_addr().expect("l1 addr");
    let l2 = TcpListener::bind("127.0.0.1:0").await.expect("l2 bind");
    let l2_addr = l2.local_addr().expect("l2 addr");

    let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
    let (session_tx, session_rx) =
        mpsc::channel::<std::sync::Arc<pullpipe::session::SessionHandle>>(1);
    let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);

    let dial_landed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let l2_count = dial_landed.clone();
    let client_tx2 = client_tx.clone();
    let feed_l1 = tokio::spawn(feeder(
        l1,
        ready_tx.clone(),
        client_tx,
        pullpipe::local::classify,
    ));
    let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| {
        l2_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        AcceptKind::Ready
    }));

    // The session acceptor upgrades the ready dial into a durable session
    // under the SAME PSK the remote's --key-file carries (ensure_keyfile
    // returns identical bytes on every call).
    let psk = ensure_keyfile(&key_file).expect("psk reads back");
    let acceptor = tokio::spawn(session_acceptor(
        ready_rx,
        session_tx,
        pullpipe::crypto::EnvelopeKey::Psk(psk),
    ));
    let serve_handle = tokio::spawn(serve(
        client_rx,
        session_rx,
        pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{}", echo_addr.port()))
            .expect("target parses"),
    ));

    Fixture {
        l1_addr,
        l2_addr,
        key_file,
        _handles: vec![feed_l1, feed_l2, acceptor, serve_handle, echo_handle],
    }
}

/// Builds production RemoteArgs: the remote dials the fixture's L2 as its
/// ready end and carries the fixture's keyfile (encrypted-by-default).
fn remote_args(
    l2_addr: SocketAddr,
    key_file: PathBuf,
    no_audit: bool,
    audit_file: Option<PathBuf>,
) -> RemoteArgs {
    RemoteArgs {
        connect: pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
            .expect("fixture connect parses"),
        dial_timeout: 10,
        pair_code: None,
        key_file: Some(key_file),
        no_encrypt: false,
        audit_file,
        no_audit,
    }
}

/// Bounded connect-retry until one flow round-trips — the remote's session is
/// up only then (the ready pool's bounded-wait discipline).
async fn one_flow(l1_addr: SocketAddr, payload: &[u8]) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let result: Result<(), tokio::io::Error> = async {
            let mut client = TcpStream::connect(l1_addr).await?;
            client.write_all(payload).await?;
            let mut got = vec![0u8; payload.len()];
            client.read_exact(&mut got).await?;
            assert_eq!(&got[..], payload, "echo must be byte-identical");
            drop(client); // graceful close → pump ends Graceful
            Ok(())
        }
        .await;
        if result.is_ok() {
            return;
        }
        if tokio::time::Instant::now() > deadline {
            panic!("remote session never established within 20 s");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Bounded poll for the audit file to contain at least `want` lines.
async fn wait_for_lines(path: &std::path::Path, want: usize) -> Vec<String> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(text) = std::fs::read_to_string(path) {
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            if lines.len() >= want {
                return lines;
            }
        }
        if tokio::time::Instant::now() > deadline {
            panic!("audit file {} never reached {want} line(s)", path.display());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// A multi-thread runtime with an explicit 8 MiB worker stack: `remote::run`
/// registers the ctrl_c arm (signal driver needs multi-thread) and the debug
/// (opt-0) production startup chain needs the same stack budget as the main
/// thread on every OS (/STACK lesson). Plain `#[test]` fns own the runtime.
fn build_rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_stack_size(8 * 1024 * 1024)
        .enable_all()
        .build()
        .expect("multi-thread runtime")
}

/// SEC-03/D-05-01/02: one completed flow produces EXACTLY one parseable JSONL
/// record with the eight fixed fields, real byte counts, and the Graceful
/// close reason.
#[test]
fn flow_writes_audit_record() {
    let rt = build_rt();
    rt.block_on(async {
        let dir = temp_dir("record");
        let audit_path = dir.join("audit.jsonl");
        let fx = spawn_fixture().await;

        let remote = tokio::spawn(pullpipe::remote::run(remote_args(
            fx.l2_addr,
            fx.key_file.clone(),
            false,
            Some(audit_path.clone()),
        )));

        one_flow(fx.l1_addr, b"audit-m3-payload-123").await;
        let lines = wait_for_lines(&audit_path, 1).await;
        assert_eq!(lines.len(), 1, "exactly one record per completed flow");

        let value: serde_json::Value =
            serde_json::from_str(&lines[0]).expect("record parses as JSON");
        let obj = value.as_object().expect("object");
        let mut keys: Vec<String> = obj.keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "bytes_down",
                "bytes_up",
                "close_reason",
                "duration_ms",
                "event",
                "source",
                "target",
                "ts"
            ],
            "D-05-02 fixed schema — no secret field can exist"
        );
        assert_eq!(obj["event"], "flow");
        assert!(
            obj["bytes_up"].as_u64().unwrap_or(0) >= 20,
            "real upward traffic recorded"
        );
        assert!(
            obj["close_reason"]
                .as_str()
                .unwrap_or("")
                .contains("Graceful"),
            "graceful close reason recorded, got {:?}",
            obj["close_reason"]
        );
        assert!(
            obj["ts"].as_str().unwrap_or("").contains('T'),
            "RFC3339 timestamp present: {}",
            obj["ts"]
        );
        assert!(
            !obj["source"].as_str().unwrap_or("").is_empty(),
            "source (tunnel peer) recorded: {:?}",
            obj["source"]
        );

        remote.abort();
        for h in fx._handles {
            h.abort();
        }
    });
}

/// D-05-03: with no --audit-file the record lands at XDG_STATE_HOME/pullpipe/
/// audit.jsonl (the default state-dir path).
#[test]
fn default_state_dir_path_used_when_flag_absent() {
    let rt = build_rt();
    rt.block_on(async {
        let _guard = ENV_LOCK.lock().await;
        let state = temp_dir("state");
        let saved = std::env::var_os("XDG_STATE_HOME");
        unsafe { std::env::set_var("XDG_STATE_HOME", &state) };

        let fx = spawn_fixture().await;
        let remote = tokio::spawn(pullpipe::remote::run(remote_args(
            fx.l2_addr,
            fx.key_file.clone(),
            false,
            None,
        )));

        one_flow(fx.l1_addr, b"state-dir-path").await;
        let audit_path = state.join("pullpipe/audit.jsonl");
        let lines = wait_for_lines(&audit_path, 1).await;
        assert_eq!(lines.len(), 1, "default-path record exists");

        remote.abort();
        for h in fx._handles {
            h.abort();
        }
        unsafe {
            match saved {
                Some(v) => std::env::set_var("XDG_STATE_HOME", v),
                None => std::env::remove_var("XDG_STATE_HOME"),
            }
        }
    });
}

/// D-05-03/D-05-12: --no-audit disables the record even though the default
/// path would be writable.
#[test]
fn no_audit_writes_nothing() {
    let rt = build_rt();
    rt.block_on(async {
        let _guard = ENV_LOCK.lock().await;
        let state = temp_dir("noaudit");
        let saved = std::env::var_os("XDG_STATE_HOME");
        unsafe { std::env::set_var("XDG_STATE_HOME", &state) };

        let fx = spawn_fixture().await;
        let remote = tokio::spawn(pullpipe::remote::run(remote_args(
            fx.l2_addr,
            fx.key_file.clone(),
            true, // no_audit
            None,
        )));

        one_flow(fx.l1_addr, b"no-audit-hop").await;
        // Grace window: no writer is ever opened, so the file must never appear.
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(
            !state.join("pullpipe/audit.jsonl").exists(),
            "--no-audit must not create the default audit file"
        );

        remote.abort();
        for h in fx._handles {
            h.abort();
        }
        unsafe {
            match saved {
                Some(v) => std::env::set_var("XDG_STATE_HOME", v),
                None => std::env::remove_var("XDG_STATE_HOME"),
            }
        }
    });
}

/// D-05-03: an unwritable audit path fails the remote's startup fast — the
/// trust record must never silently vanish.
#[test]
fn unwritable_audit_path_fails_fast() {
    let dir = temp_dir("failfast");
    let parent_is_a_file = dir.join("not-a-dir");
    std::fs::write(&parent_is_a_file, b"file").expect("blocker file");
    let bad = parent_is_a_file.join("audit.jsonl");

    let mut cmd = assert_cmd::Command::cargo_bin("pullpipe").expect("binary builds");
    let assert = cmd
        .args([
            "remote",
            "--connect",
            "127.0.0.1:9",
            "--no-encrypt",
            "--audit-file",
            bad.to_str().expect("utf8 path"),
        ])
        .assert()
        .failure()
        .code(1);
    let output = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        output.contains("cannot open audit log") && output.contains("audit"),
        "stderr must name the audit failure, got: {output}"
    );
}

/// R-05-07 (the keys.rs CRYP-03 precedent): a FRESH audit file is created
/// 0600 owner-only on unix — the schema is secret-free, but flow metadata
/// (peer addresses, targets, byte counts) must not sit world-readable on
/// CLI/launchd runs that lack the systemd template's UMask=0077.
#[test]
fn audit_file_created_0600_owner_only() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp_dir("mode");
        let path = dir.join("audit.jsonl");
        let writer = pullpipe::audit::AuditWriter::open(&path).expect("out-of-the-box open");
        let mode = std::fs::metadata(&path)
            .expect("audit file exists after open")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "a fresh audit file must be created 0600 owner-only (got {mode:o})"
        );
        drop(writer);
    }
}
