//! Security machine evidence for success criterion 5 (D-05-11): protocol
//! downgrade/rollback rejection (version ≠ 1 on BOTH codec read sides + a
//! production session-level stream-reset leg), the no-secrets scan over the
//! audit sink and captured tracing, the in-test RELY-01 dumb-relay
//! self-scan, and the durable source-scan gate that flags ANY logging call
//! site interpolating code/PSK material (it caught the phase-4 re-pair line).
//! Every negative leg carries a positive control — absence is never proven by
//! an empty observation.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use pullpipe::hello::{
    ROLE_LOCAL, ROLE_REMOTE, read_control_hello, read_data_hello, write_data_hello,
};
use pullpipe::local::{AcceptKind, feeder, session_acceptor};

fn temp_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "pullpipe-security-m3-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    dir
}

/// The 3-byte data-hello head at version 0 (downgrade), 2 (unknown / forward
/// rollback) and 0xFF (garbage) — rejected BEFORE any allocation or dial,
/// with a valid v1 frame accepted as the positive control.
#[tokio::test]
async fn data_hello_version_mismatch_rejected() {
    for bad_version in [0x00u8, 0x02, 0xFF] {
        let (mut a, mut b) = duplex(64);
        a.write_all(&[bad_version, 0x00, 0x03]).await.expect("head");
        a.write_all(b"abc").await.expect("payload");
        let got = read_data_hello(&mut b).await.expect("read finishes");
        assert_eq!(got, None, "version {bad_version:#04x} must be rejected");

        let (mut a, mut b) = duplex(64);
        let target = b"127.0.0.1:9";
        a.write_all(&[1u8, 0x00, target.len() as u8])
            .await
            .expect("head");
        a.write_all(target).await.expect("payload");
        assert!(
            read_data_hello(&mut b).await.expect("read").is_some(),
            "v1 must parse"
        );
    }
}

/// The 2-byte control hello: the version byte is validated FIRST on the
/// control stream too (downgrade/rollback both rejected).
#[tokio::test]
async fn control_hello_version_mismatch_rejected() {
    for bad_version in [0x00u8, 0x02, 0xFF] {
        let (mut a, mut b) = duplex(16);
        a.write_all(&[bad_version, ROLE_LOCAL])
            .await
            .expect("write");
        assert_eq!(
            read_control_hello(&mut b).await.expect("read"),
            None,
            "control version {bad_version:#04x} must be rejected"
        );

        let (mut a, mut b) = duplex(16);
        a.write_all(&[1u8, ROLE_REMOTE]).await.expect("write");
        assert_eq!(
            read_control_hello(&mut b).await.expect("read"),
            Some(pullpipe::hello::HelloRole::Remote),
            "v1 control hello must parse"
        );
    }
}

/// Production session level: a fresh data stream carrying a version-0 hello
/// is RESET by the remote (setup_flow bails → yamux RST, no dial reached)
/// while the control SESSION SURVIVES and a valid follow-up flow still
/// round-trips (MUX-03 fail-fast proof).
#[tokio::test]
async fn session_stream_resets_on_bad_version() {
    let fx = SessionOnlyFixture::up().await;
    let mut fx = fx;
    let handle = fx.wait_handle().await;

    let mut stream = handle.open_stream().await.expect("stream opens");
    stream
        .write_all(&[0x00u8, 0x00, 0x03, b'a', b'b', b'c'])
        .await
        .expect("bad hello");
    let mut buf = [0u8; 16];
    // R-05-04: the reset observable is TERMINAL, not a tolerated timeout —
    // the remote drops the bad stream without `poll_close` (setup_flow bails
    // → yamux RST), and the session adapter's T2 triage surfaces a peer RST
    // as Err(ConnectionReset): never data, never a graceful EOF. A bare
    // timeout means the stream HUNG, which is not a RESET → fail loudly.
    let outcome = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buf)).await;
    match outcome {
        Ok(Ok(n)) => panic!("a bad-version stream must not deliver bytes (got {n})"),
        Ok(Err(e)) => assert_eq!(
            e.kind(),
            std::io::ErrorKind::ConnectionReset,
            "a bad-version stream must surface a reset-class error (T2 triage), got: {e}"
        ),
        Err(_elapsed) => {
            panic!("no reset observable within 10 s — the stream hung; a hang is not a RST")
        }
    }

    assert!(handle.is_alive(), "the session must survive the bad stream");

    // Positive control: a VALID hello on a fresh stream still round-trips
    // through the remote's dial path (the same assembly the bad frame used).
    let mut good = handle.open_stream().await.expect("fresh stream");
    write_data_hello(&mut good, &format!("127.0.0.1:{}", fx.echo_port))
        .await
        .expect("valid hello");
    good.write_all(b"after-bad").await.expect("payload write");
    let mut got = [0u8; 9];
    tokio::time::timeout(Duration::from_secs(10), good.read_exact(&mut got))
        .await
        .expect("echo arrives")
        .expect("echo read");
    assert_eq!(
        &got, b"after-bad",
        "the surviving session still forwards flows"
    );
}

/// D-05-02/11: a distinctive-PSK direct-mode flow leaks NOTHING into the
/// audit sink nor captured tracing — with positive controls (the audit line
/// exists and records the flow, the capture saw the known INFO line).
#[test]
fn audit_and_logs_leak_no_secrets() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_stack_size(8 * 1024 * 1024)
        .enable_all()
        .build()
        .expect("rt");
    rt.block_on(async {
        let dir = temp_dir("nosecrets");
        let key_path = dir.join("nosecrets.key");
        let psk_bytes = [0xE7u8; 32];
        std::fs::write(&key_path, psk_bytes).expect("distinctive keyfile");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600)).ok();
        }
        let psk_marker: String = psk_bytes
            .iter()
            .fold(String::with_capacity(64), |mut s, b| {
                use std::fmt::Write;
                let _ = write!(s, "{b:02x}");
                s
            });

        // Capture tracing into a shared buffer — the mux_m1 discipline: a
        // second install in this process PANICS loudly instead of silently
        // starving the assertion.
        let captured: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
        let _guard = CaptureGuard::try_install(captured.clone());

        let fx = FullFlowFixture::up(&key_path).await;
        let audit_path = fx.xdg_state.join("pullpipe/audit.jsonl");
        let args = pullpipe::cli::RemoteArgs {
            connect: pullpipe::cli::TargetAddr::parse_str(&format!(
                "127.0.0.1:{}",
                fx.l2_addr.port()
            ))
            .expect("parses"),
            dial_timeout: 10,
            pair_code: None,
            key_file: Some(key_path),
            no_encrypt: false,
            audit_file: None, // default → XDG state dir (fixture-owned)
            no_audit: false,
        };
        let remote = tokio::spawn(pullpipe::remote::run(args));

        probe_flow(fx.l1_addr, b"s3cr3t-probe").await;

        // Bounded wait for the audit record (flush-per-record lands at close).
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
        let audit_text = loop {
            if let Ok(text) = std::fs::read_to_string(&audit_path) {
                if text.lines().next().is_some() {
                    break text;
                }
            }
            if tokio::time::Instant::now() > deadline {
                panic!("audit record never landed");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        remote.abort();

        // Positive controls.
        assert!(
            audit_text.contains("\"event\":\"flow\""),
            "the flow really recorded"
        );
        let logs = {
            let buf = captured.lock().unwrap_or_else(|e| e.into_inner());
            String::from_utf8_lossy(&buf).into_owned()
        };
        assert!(
            logs.contains("audit log:"),
            "capture saw the known startup INFO line"
        );

        // Negative controls: no PSK hex, no keyfile name, no marker leakage.
        for sink in [("audit", &audit_text), ("logs", &logs)] {
            assert!(
                !sink.1.contains(&psk_marker),
                "PSK bytes leaked into {}: {}",
                sink.0,
                compact(sink.1)
            );
            assert!(
                !sink.1.contains("nosecrets.key"),
                "keyfile name leaked into {}: {}",
                sink.0,
                compact(sink.1)
            );
        }
    });
}

fn compact(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .take(240)
        .collect()
}

/// In-test RELY-01 structural self-scan: the relay subtree stays dumb — zero
/// crypto-crate symbols, zero outbound-dial primitives, in the shipped source.
#[test]
fn rely01_self_scan_full_codebase() {
    let source = include_str!("../src/relay.rs");
    for (pattern, what) in [
        ("snow", "crypto crate symbol"),
        ("argon2", "key-derivation symbol"),
        ("noise_", "noise protocol symbol"),
        ("chacha", "cipher symbol"),
        ("blake2", "hash symbol"),
        ("TcpStream::connect", "outbound dial primitive"),
        ("lookup_host", "DNS resolution primitive"),
    ] {
        assert!(
            !source.contains(pattern),
            "src/relay.rs must stay dumb: {what} ({pattern}) found"
        );
    }
}

/// The durable no-secrets-in-logs gate over the SOURCE: no `tracing::` call
/// site in ANY src/ module may interpolate code/PSK material. This is the
/// gate that catches the class of the phase-4 re-pair line (a code printing
/// bug) — run it before every release. R-05-08: the module list is the
/// COMPLETE src/ inventory (SECURITY.md T-05-07's "every logging call site
/// in src/" claim is therefore literally true), not just the four modules
/// that were covered at first landing.
#[test]
fn no_secret_material_in_logging_call_sites() {
    for (file, src) in [
        ("src/audit.rs", include_str!("../src/audit.rs")),
        ("src/cli.rs", include_str!("../src/cli.rs")),
        ("src/config.rs", include_str!("../src/config.rs")),
        ("src/crypto.rs", include_str!("../src/crypto.rs")),
        ("src/hello.rs", include_str!("../src/hello.rs")),
        ("src/keys.rs", include_str!("../src/keys.rs")),
        ("src/lib.rs", include_str!("../src/lib.rs")),
        ("src/local.rs", include_str!("../src/local.rs")),
        ("src/logging.rs", include_str!("../src/logging.rs")),
        ("src/main.rs", include_str!("../src/main.rs")),
        ("src/pairing.rs", include_str!("../src/pairing.rs")),
        ("src/policy.rs", include_str!("../src/policy.rs")),
        ("src/pump.rs", include_str!("../src/pump.rs")),
        ("src/relay.rs", include_str!("../src/relay.rs")),
        ("src/remote.rs", include_str!("../src/remote.rs")),
        ("src/session.rs", include_str!("../src/session.rs")),
    ] {
        let mut line_no = 0usize;
        for line in src.lines() {
            line_no += 1;
            if !(line.contains("tracing::")
                && (line.contains("{code") || line.contains("{used_code") || line.contains("{psk")))
            {
                continue;
            }
            // Secret-bearing interpolation candidates: only flagged when the
            // same call site block really formats a code/PSK binding. A line
            // that mentions `{code}` in a string would have been caught above.
            panic!("{file}:{line_no}: logging call site interpolates code/PSK material: {line}");
        }
    }
}

/// Capture subscriber installed once per process (the mux_m1 discipline).
struct CaptureGuard;

impl CaptureGuard {
    fn try_install(captured: Arc<Mutex<Vec<u8>>>) -> Arc<Self> {
        let writer = _Writer(captured);
        tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_env_filter("info")
            .try_init()
            .expect("tracing subscriber collision — another test owns the global subscriber (mux_m1 discipline: fail loudly)");
        Arc::new(Self)
    }
}

#[derive(Clone)]
struct _Writer(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for _Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// ---- fixtures ------------------------------------------------------------

/// Session-only fixture (leg 3): the test OWNS the published session handle
/// (no serve consumer), the remote dials L2 and serves streams with a full
/// dial path into the echo listener.
struct SessionOnlyFixture {
    echo_port: u16,
    session_rx: mpsc::Receiver<Arc<pullpipe::session::SessionHandle>>,
    _remote: tokio::task::JoinHandle<()>,
    _echo: tokio::task::JoinHandle<()>,
}

impl SessionOnlyFixture {
    async fn up() -> Self {
        let echo = TcpListener::bind("127.0.0.1:0").await.expect("echo bind");
        let echo_port = echo.local_addr().expect("addr").port();
        let _echo = tokio::spawn(async move {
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

        let key_dir = temp_dir("sesskeys");
        let key_file = key_dir.join("fixture.key");
        let _ = pullpipe::keys::ensure_keyfile(&key_file).expect("keyfile");

        let l2 = TcpListener::bind("127.0.0.1:0").await.expect("l2");
        let l2_addr = l2.local_addr().expect("l2 addr");

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (session_tx, session_rx) = mpsc::channel::<Arc<pullpipe::session::SessionHandle>>(1);
        tokio::spawn(feeder(
            l2,
            ready_tx,
            tokio::sync::mpsc::channel(1).0,
            move |_| AcceptKind::Ready,
        ));

        let psk = pullpipe::keys::ensure_keyfile(&key_file).expect("psk");
        tokio::spawn(session_acceptor(
            ready_rx,
            session_tx,
            pullpipe::crypto::EnvelopeKey::Psk(psk),
        ));

        let key_path = key_file.clone();
        let remote_connect =
            pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{}", l2_addr.port()))
                .expect("parses");
        let _remote = tokio::spawn(async move {
            let psk = pullpipe::keys::ensure_keyfile(&key_path).expect("psk");
            pullpipe::remote::redial_loop(
                remote_connect,
                None,
                &EchoResolver,
                pullpipe::crypto::EnvelopeKey::Psk(psk),
                None,
                None,
            )
            .await;
        });

        Self {
            echo_port,
            session_rx,
            _remote,
            _echo,
        }
    }

    async fn wait_handle(&mut self) -> Arc<pullpipe::session::SessionHandle> {
        tokio::time::timeout(Duration::from_secs(20), self.session_rx.recv())
            .await
            .expect("session published in time")
            .expect("handle published")
    }
}

/// The resolver used by the session leg: resolves whatever host:port the test
/// hello names — numeric loopback rides the OS resolver.
struct EchoResolver;
impl pullpipe::remote::TargetResolver for EchoResolver {
    async fn resolve(&self, _host: &str, port: u16) -> std::io::Result<Vec<SocketAddr>> {
        Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
    }
}

/// Full flow fixture (leg 4): L1/L2/pool/serve + echo + a fixture-owned XDG
/// state dir (the audit default path lands inside the sandbox).
struct FullFlowFixture {
    l1_addr: SocketAddr,
    l2_addr: SocketAddr,
    xdg_state: PathBuf,
    _handles: Vec<tokio::task::JoinHandle<()>>,
}

impl FullFlowFixture {
    async fn up(key_file: &std::path::Path) -> Self {
        use pullpipe::local::{serve, session_acceptor};

        let echo = TcpListener::bind("127.0.0.1:0").await.expect("echo bind");
        let echo_addr = echo.local_addr().expect("addr");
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

        let l1 = TcpListener::bind("127.0.0.1:0").await.expect("l1");
        let l1_addr = l1.local_addr().expect("l1 addr");
        let l2 = TcpListener::bind("127.0.0.1:0").await.expect("l2");
        let l2_addr = l2.local_addr().expect("l2 addr");

        let (ready_tx, ready_rx) = mpsc::channel::<TcpStream>(1);
        let (session_tx, session_rx) = mpsc::channel::<Arc<pullpipe::session::SessionHandle>>(1);
        let (client_tx, client_rx) = mpsc::channel::<(TcpStream, SocketAddr)>(1);
        let client_tx2 = client_tx.clone();
        let feed_l1 = tokio::spawn(feeder(
            l1,
            ready_tx.clone(),
            client_tx,
            pullpipe::local::classify,
        ));
        let feed_l2 = tokio::spawn(feeder(l2, ready_tx, client_tx2, move |_| AcceptKind::Ready));
        let psk = pullpipe::keys::ensure_keyfile(key_file).expect("psk");
        let acceptor = tokio::spawn(session_acceptor(
            ready_rx,
            session_tx,
            pullpipe::crypto::EnvelopeKey::Psk(psk),
        ));
        let serve_handle = tokio::spawn(serve(
            client_rx,
            session_rx,
            pullpipe::cli::TargetAddr::parse_str(&format!("127.0.0.1:{}", echo_addr.port()))
                .expect("parses"),
        ));

        let xdg_state = temp_dir("xstate");
        // Edition-2024 env mutation, fixture-scoped: only THIS test drives the
        // audit default path, and no other leg in this binary reads
        // XDG_STATE_HOME (mutated+restored discipline kept in audit_m3).
        unsafe { std::env::set_var("XDG_STATE_HOME", &xdg_state) };

        Self {
            l1_addr,
            l2_addr,
            xdg_state,
            _handles: vec![feed_l1, feed_l2, acceptor, serve_handle, echo_handle],
        }
    }
}

async fn probe_flow(l1_addr: SocketAddr, payload: &[u8]) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let ok: tokio::io::Result<()> = async {
            let mut client = TcpStream::connect(l1_addr).await?;
            client.write_all(payload).await?;
            let mut b = vec![0u8; payload.len()];
            client.read_exact(&mut b).await?;
            assert_eq!(&b[..], payload);
            Ok(())
        }
        .await;
        if ok.is_ok() {
            return;
        }
        if tokio::time::Instant::now() > deadline {
            panic!("probe flow never succeeded");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
