//! OPS-02 packaging contract (D-05-06/07): the shipped deploy templates carry
//! the unprivileged-run + restart-hardening directive inventory. This test is
//! the machine gate — removing a directive from either template turns it red
//! on every OS (portable include_str! checks, no platform gating, no root).

/// The full required inventory of the systemd unit (D-05-06): dedicated
/// unprivileged user, state-dir + XDG rebinding, hardening set, restart
/// hardening, and the install target.
#[test]
fn service_unit_exists_with_required_directives() {
    let text = include_str!("../deploy/pullpipe-remote@.service");
    for required in [
        "[Unit]",
        "Wants=network-online.target",
        "After=network-online.target",
        "[Service]",
        "User=pullpipe",
        "Group=pullpipe",
        "sudo groupadd -r pullpipe",
        "StateDirectory=pullpipe",
        "Environment=XDG_CONFIG_HOME=/var/lib/pullpipe/config",
        "Environment=XDG_STATE_HOME=/var/lib/pullpipe/state",
        "ExecStart=/usr/local/bin/pullpipe remote --connect",
        "NoNewPrivileges=true",
        "PrivateTmp=true",
        "ProtectSystem=strict",
        "ProtectHome=read-only",
        "RestrictSUIDSGID=true",
        "LockPersonality=true",
        "MemoryDenyWriteExecute=true",
        "SystemCallArchitectures=native",
        "Restart=on-failure",
        "RestartSec=5",
        "UMask=0077",
        "[Install]",
        "WantedBy=multi-user.target",
    ] {
        assert!(
            text.contains(required),
            "systemd unit must carry {required:?} (D-05-06 hardening inventory)"
        );
    }
}

/// The launchd plist: a per-user LaunchAgent (unprivileged by construction)
/// with KeepAlive restart-on-failure, run-at-load, and log paths.
#[test]
fn plist_exists_with_required_keys() {
    let text = include_str!("../deploy/com.pullpipe.remote.plist");
    for required in [
        "Label",
        "com.pullpipe.remote",
        "ProgramArguments",
        "/usr/local/bin/pullpipe",
        "remote",
        "--connect",
        "RunAtLoad",
        "KeepAlive",
        "SuccessfulExit",
        "ThrottleInterval",
        "ProcessType",
        "Background",
        "WorkingDirectory",
        "StandardOutPath",
        "StandardErrorPath",
    ] {
        assert!(
            text.contains(required),
            "launchd plist must carry {required:?} (OPS-02 restart/hardening story)"
        );
    }
    // KeepAlive restart semantics: restart on abnormal exit, not on clean
    // shutdown (restart hardening without a respawn loop on graceful stop).
    assert!(
        text.contains("<false/>"),
        "KeepAlive.SuccessfulExit must be false"
    );
}
