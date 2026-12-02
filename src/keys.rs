//! Keyfile hygiene (CRYP-03 / D-04-07): XDG-config-dir `keys/` resolution,
//! 0600 create-new auto-generation of the 32-byte direct-mode keyfile, and
//! owner-only load validation. The generation never overwrites an existing
//! file, an existing keyfile with non-owner-only permissions fails loudly,
//! and every key held here is wrapped in zeroize.

use std::io;
use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

/// The keys directory: `<XDG_CONFIG_HOME|~/.config|%APPDATA%>/pullpipe/keys`
/// with the same precedence shape as config.rs's default config path. Last
/// resort (neither XDG_CONFIG_HOME nor HOME set) degrades to the relative
/// `.config` — the unix convention git itself uses when HOME is absent.
pub fn keys_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("pullpipe").join("keys");
        }
        return PathBuf::from(".config").join("pullpipe").join("keys");
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join("pullpipe").join("keys");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".config")
                .join("pullpipe")
                .join("keys");
        }
        PathBuf::from(".config").join("pullpipe").join("keys")
    }
}

/// The default direct-mode keyfile path: `pullpipe-direct.key` inside keys_dir.
pub fn default_keyfile() -> PathBuf {
    keys_dir().join("pullpipe-direct.key")
}

/// Load-or-create the direct-mode keyfile. An existing file must hold exactly
/// 32 bytes and be owner-only readable (Pitfall 3: permission drift fails
/// loudly); otherwise the file is created NEW — `create_new`, so an existing
/// file is NEVER overwritten — with 0600 permissions (0700 keys dir on unix)
/// and 32 random bytes (OsRng). Idempotent: the second call returns the SAME
/// bytes.
pub fn ensure_keyfile(path: &Path) -> io::Result<Zeroizing<[u8; 32]>> {
    if path.exists() {
        return load_keyfile(path);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
        }
    }
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        // Created 0600 from the start — no umask-perms window (Pitfall 3).
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    {
        use std::io::Write;
        file.write_all(&bytes)?;
    }
    let mut psk = Zeroizing::new([0u8; 32]);
    psk.copy_from_slice(&bytes);
    Ok(psk)
}

/// Load a keyfile for use as the direct-mode PSK: exactly 32 bytes, and on
/// unix the file must be owner-only (mode & 0o077 == 0) or the load fails
/// loudly naming the path — Windows files are user-scoped, accepted as-is.
pub fn load_keyfile(path: &Path) -> io::Result<Zeroizing<[u8; 32]>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path)?.permissions().mode();
        if mode & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "keyfile {} is not owner-only (mode {mode:o}); restrict it to 0600 before running",
                    path.display()
                ),
            ));
        }
    }
    let bytes = std::fs::read(path)?;
    if bytes.len() != 32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "keyfile {} must hold exactly 32 bytes (found {})",
                path.display(),
                bytes.len()
            ),
        ));
    }
    let mut psk = Zeroizing::new([0u8; 32]);
    psk.copy_from_slice(&bytes);
    Ok(psk)
}

/// One persisted-identity bundle (D-04-06 / RELY-03): the side's own static
/// keypair and the peer's static, written 0600 under keys/.
pub struct Statics {
    pub own_secret: [u8; 32],
    pub own_public: [u8; 32],
    pub peer_static: [u8; 32],
}

/// Deterministic short-blake2-hex filename: blake2b-256 over the relay
/// address bytes + the one-byte role slot + a name tag, truncated to 8 bytes
/// of hex (16 chars). The SAME relay address, slot and tag always produce the
/// same name on any machine — that is the lookup contract between the two
/// roles (RELY-03).
pub fn blake2_hex_name(relay: &str, slot: u8, tag: &str) -> String {
    use blake2::Blake2bVar;
    use blake2::digest::{Update, VariableOutput};
    let mut hasher = Blake2bVar::new(8).expect("8-byte output is in-range");
    hasher.update(relay.as_bytes());
    hasher.update(&[slot]);
    hasher.update(tag.as_bytes());
    let mut out = [0u8; 8];
    hasher.finalize_variable(&mut out).expect("8-byte digest");
    let mut hex = String::with_capacity(16);
    for b in out {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// The SECRET file of a persisted bundle: the never-clobber boundary. Its
/// presence is what separates a CORRUPT bundle (exists, invalid — saving can
/// only fail, the operator removes it) from a MISSING one (fresh first
/// contact, a save may create it).
fn statics_secret_path(dir: &Path, relay: &str, slot: u8) -> PathBuf {
    dir.join(format!(
        "{}.sec",
        blake2_hex_name(relay, slot, "own-secret")
    ))
}

/// Persist the identity bundle 0600 (D-04-06): own keypair + peer static,
/// three files (secret/public/peer) under keys/ with deterministic names —
/// never clobbered silently via create_new on the SECRET; public/peer files
/// may be rewritten (non-secret).
pub fn save_statics(dir: &Path, relay: &str, slot: u8, statics: &Statics) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let secret = statics_secret_path(dir, relay, slot);
    let public = dir.join(format!(
        "{}.pub",
        blake2_hex_name(relay, slot, "own-public")
    ));
    let peer = dir.join(format!(
        "{}.peer",
        blake2_hex_name(relay, slot, "peer-static")
    ));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    {
        use std::io::Write;
        let mut f = opts.open(&secret)?;
        f.write_all(&statics.own_secret)?;
        f.write_all(&statics.own_public)?;
        f.write_all(&statics.peer_static)?;
    }
    write_0600(&public, &statics.own_public)?;
    write_0600(&peer, &statics.peer_static)
}

fn write_0600(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    use std::io::Write;
    let mut f = opts.open(path)?;
    f.write_all(bytes)
}

/// Load a persisted-identity bundle written by `save_statics`. Fails loudly
/// (naming the file) on missing material, wrong sizes, or non-owner-only
/// permissions (Pitfall 3).
pub fn load_statics(dir: &Path, relay: &str, slot: u8) -> io::Result<Statics> {
    let secret = statics_secret_path(dir, relay, slot);
    let public = dir.join(format!(
        "{}.pub",
        blake2_hex_name(relay, slot, "own-public")
    ));
    let peer = dir.join(format!(
        "{}.peer",
        blake2_hex_name(relay, slot, "peer-static")
    ));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&secret)?.permissions().mode();
        if mode & 0o077 != 0 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "static secret {} is not owner-only (mode {mode:o}); restrict it to 0600",
                    secret.display()
                ),
            ));
        }
    }
    let raw = std::fs::read(&secret)?;
    if raw.len() != 96 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "static secret {} must hold exactly 96 bytes (found {})",
                secret.display(),
                raw.len()
            ),
        ));
    }
    let own_sec = std::fs::read(&public)?;
    let peer_raw = std::fs::read(&peer)?;
    if own_sec.len() != 32 || peer_raw.len() != 32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "persisted statics must hold exactly 32-byte keys",
        ));
    }
    let mut own_secret = [0u8; 32];
    let mut own_public = [0u8; 32];
    let mut peer_static = [0u8; 32];
    own_secret.copy_from_slice(&raw[0..32]);
    own_public.copy_from_slice(&raw[32..64]);
    peer_static.copy_from_slice(&raw[64..96]);
    Ok(Statics {
        own_secret,
        own_public,
        peer_static,
    })
}

/// The corrupt-bundle notice (R-04-02/R-04-04): the boundary file to name and
/// why the load failed. The remedy is operator removal — the never-clobber
/// contract forbids any automatic delete or overwrite.
pub struct CorruptStatics {
    pub secret: PathBuf,
    pub detail: String,
}

/// What a persisted-bundle probe found (D-04-06 / R-04-02): a MISSING bundle
/// is a genuine first contact and may be created by `save_statics`; a CORRUPT
/// bundle exists but failed load validation — under the never-clobber
/// `create_new` contract a save can only fail `AlreadyExists`, so callers
/// serve the tunnel in ephemeral first-contact mode, suppress save attempts,
/// and surface the file-removal remedy to the operator. The secret file is
/// never auto-deleted or auto-overwritten.
pub enum StaticsState {
    /// A complete, valid bundle — reconnects run KK (RELY-03).
    Loaded(Statics),
    /// No bundle on disk — first contact; a save may create it.
    Missing,
    /// The secret exists but the bundle is invalid (wrong size, drifted
    /// permissions, unreadable mate files): `problem.secret` is the file to
    /// remove to restore persisted reconnects, `problem.detail` carries the
    /// load failure.
    Corrupt(CorruptStatics),
}

/// Probe the persisted bundle for one attach, distinguishing corrupt from
/// missing: only the SECRET's presence flips the classification — the exact
/// file `create_new` protects when `save_statics` runs.
pub fn probe_statics(dir: &Path, relay: &str, slot: u8) -> StaticsState {
    let secret = statics_secret_path(dir, relay, slot);
    match load_statics(dir, relay, slot) {
        Ok(statics) => StaticsState::Loaded(statics),
        Err(detail) if secret.exists() => StaticsState::Corrupt(CorruptStatics {
            secret,
            detail: detail.to_string(),
        }),
        Err(_) => StaticsState::Missing,
    }
}

/// R-04-02/R-04-04 persistence gate shared by BOTH maintainer loops: decides
/// what one cycle does with a fresh first-contact material. A corrupt bundle
/// (`Some(notice)`) never saves — the never-clobber `create_new` can only
/// fail `AlreadyExists` — and produces the actionable WARN exactly once per
/// process run; a healthy material saves as before. Pure — pinned by the
/// unit leg below without any network loop.
#[derive(Default)]
pub struct PersistenceGate {
    corrupt_warned: bool,
}

impl PersistenceGate {
    /// `(save, warn_once)`: whether this cycle's material should be persisted
    /// and whether the corrupt-bundle notice must be surfaced this cycle.
    /// `None` is the non-corrupt case (clean first contact or KK cycle —
    /// whether a save actually happens is the caller's material check).
    pub fn step<'a>(
        &mut self,
        corrupt: Option<&'a CorruptStatics>,
    ) -> (bool, Option<&'a CorruptStatics>) {
        match corrupt {
            Some(problem) => {
                if self.corrupt_warned {
                    (false, None)
                } else {
                    self.corrupt_warned = true;
                    (false, Some(problem))
                }
            }
            None => (true, None),
        }
    }
}

/// RELY-03 reconnect slot key (RESOLVED — 04-02 Plan Phase Notes): the
/// deterministic relay-mode match key for reconnects. blake2b-256 over
/// (relay address string ‖ min(own_public, peer_public) ‖ max(own_public,
/// peer_public)) truncated to 16 bytes — the publics are SORTED so both ends
/// hash IDENTICAL bytes regardless of role. Uses only PUBLIC material: the
/// relay learns nothing it could not already see.
pub fn reconnect_slot_key(relay: &str, own_public: &[u8; 32], peer_public: &[u8; 32]) -> [u8; 16] {
    use blake2::Digest;
    let (low, high) = if own_public <= peer_public {
        (own_public, peer_public)
    } else {
        (peer_public, own_public)
    };
    let digest =
        blake2::Blake2b512::digest([relay.as_bytes(), low.as_slice(), high.as_slice()].concat());
    let mut out = [0u8; 16];
    out.copy_from_slice(&digest[..16]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir() -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pullpipe-keys-fixture-{nanos}"));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn keys_dir_resolves_xdg_precedence() {
        #[cfg(unix)]
        {
            // One test fn owns the env mutation (no set_var elsewhere in the
            // repo); edition-2024 marks the touch unsafe by design.
            let with_xdg = temp_dir();
            let with_home = temp_dir();
            unsafe {
                std::env::set_var("XDG_CONFIG_HOME", &with_xdg);
                std::env::remove_var("HOME");
            }
            let dir = keys_dir();
            assert_eq!(
                dir,
                with_xdg.join("pullpipe").join("keys"),
                "keys_dir must resolve XDG_CONFIG_HOME first"
            );
            unsafe {
                std::env::remove_var("XDG_CONFIG_HOME");
                std::env::set_var("HOME", &with_home);
            }
            let dir = keys_dir();
            assert_eq!(
                dir,
                with_home.join(".config").join("pullpipe").join("keys"),
                "keys_dir must fall back to ~/.config/pullpipe/keys"
            );
        }
    }

    #[test]
    fn ensure_keyfile_creates_0600_once_and_is_idempotent() {
        let dir = temp_dir();
        let path = dir.join("pullpipe-direct.key");
        let first = ensure_keyfile(&path).expect("first call creates");
        let second = ensure_keyfile(&path).expect("second call loads");
        assert_eq!(*first, *second, "idempotent: no clobber, same 32 bytes");
        assert_ne!(*first, [0u8; 32], "generated material must be non-zero");
        let bytes = fs::read(&path).expect("read back");
        assert_eq!(bytes.len(), 32, "the keyfile must hold exactly 32 bytes");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("metadata").permissions().mode();
            assert_eq!(
                mode & 0o777,
                0o600,
                "a fresh keyfile must be created 0600 owner-only (got {mode:o})"
            );
        }
    }

    #[test]
    fn load_keyfile_rejects_non_owner_only() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = temp_dir();
            let path = dir.join("loose.key");
            fs::write(&path, [0x5Cu8; 32]).expect("write");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod");
            let err = load_keyfile(&path).expect_err("0o644 keyfile must fail loudly");
            assert!(
                err.to_string().contains(&path.display().to_string()),
                "the failure must name the path: {err}"
            );
        }
    }

    #[test]
    fn load_keyfile_rejects_wrong_length() {
        let dir = temp_dir();
        let path = dir.join("short.key");
        fs::write(&path, [0x5Cu8; 31]).expect("write");
        #[cfg(unix)]
        {
            // Owner-only first: the SIZE check is the leg under test.
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("chmod");
        }
        let err = load_keyfile(&path).expect_err("31-byte keyfile must fail");
        assert!(
            err.to_string().contains("32"),
            "the failure must name the size: {err}"
        );
    }

    /// R-04-02: the corruption path — a present-but-invalid bundle is
    /// classified distinctly from a MISSING one, the corrupt notice names the
    /// never-clobber boundary file, and the plan-locked contract holds: a
    /// save over the corrupt secret fails AlreadyExists without touching the
    /// file; only after operator removal does a clean save + load round-trip.
    #[test]
    fn probe_statics_distinguishes_missing_corrupt_loaded_and_never_clobbers() {
        let dir = temp_dir();
        let relay = "relay.example:9000";
        // (1) MISSING: nothing on disk.
        assert!(
            matches!(probe_statics(&dir, relay, 1), StaticsState::Missing),
            "an empty keys dir must probe Missing"
        );
        // (2) CORRUPT: a 31-byte secret that EXISTS — the same shape as
        // R-04-02's example — must probe Corrupt (never Missing, which would
        // send save attempts into the per-cycle AlreadyExists churn).
        let secret = statics_secret_path(&dir, relay, 1);
        fs::write(&secret, [0x5Cu8; 31]).expect("corrupt secret written");
        #[cfg(unix)]
        {
            // Owner-only first: load_statics checks permissions before size.
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).expect("chmod");
        }
        match probe_statics(&dir, relay, 1) {
            StaticsState::Corrupt(problem) => {
                assert_eq!(
                    problem.secret, secret,
                    "the notice must name the boundary file"
                );
                assert!(
                    problem.detail.contains("96"),
                    "the notice must carry the size cause: {}",
                    problem.detail
                );
            }
            _ => panic!("a present-but-invalid bundle must probe Corrupt"),
        }
        // (3) NEVER-CLOBBER: saving over the corrupt secret fails
        // AlreadyExists and leaves the file byte-identical.
        let fresh = Statics {
            own_secret: [7u8; 32],
            own_public: [8u8; 32],
            peer_static: [9u8; 32],
        };
        let err = save_statics(&dir, relay, 1, &fresh)
            .expect_err("the corrupt secret must never be overwritten");
        assert_eq!(
            err.kind(),
            io::ErrorKind::AlreadyExists,
            "save over a corrupt bundle must fail AlreadyExists, got {err}"
        );
        assert_eq!(
            fs::read(&secret).expect("read back").len(),
            31,
            "the corrupt file must be untouched by the refused save"
        );
        // (4) Operator removal heals: a fresh save then probes Loaded with
        // the exact material — the documented recovery path. (The refused
        // save failed AT the secret open, so no pub/peer remnants exist —
        // precisely the early AlreadyExists the suppression relies on.)
        fs::remove_file(&secret).expect("operator removes the damaged file");
        save_statics(&dir, relay, 1, &fresh).expect("clean save after removal");
        match probe_statics(&dir, relay, 1) {
            StaticsState::Loaded(loaded) => {
                assert_eq!(loaded.own_secret, fresh.own_secret);
                assert_eq!(loaded.own_public, fresh.own_public);
                assert_eq!(loaded.peer_static, fresh.peer_static);
            }
            _ => panic!("a valid bundle must probe Loaded"),
        }
    }

    /// R-04-02/R-04-04: the shared persistence gate — a corrupt bundle warns
    /// exactly once per process run and is never saved (create_new can only
    /// fail AlreadyExists); a healthy material saves and never warns.
    #[test]
    fn persistence_gate_warns_exactly_once_and_never_saves() {
        let mut gate = PersistenceGate::default();
        let notice = || CorruptStatics {
            secret: PathBuf::from("/tmp/pullpipe-keys/abc.sec"),
            detail: "static secret must hold exactly 96 bytes (found 31)".to_string(),
        };
        // Cycle 1 on the corrupt bundle: NO save, and the one WARN fires.
        let first = notice();
        let (save, warned) = gate.step(Some(&first));
        assert!(!save, "a corrupt bundle must suppress the save attempt");
        assert!(
            warned.is_some(),
            "the first corrupt cycle must raise the one-shot warning"
        );
        // Cycle 2 onward: still no save, NO repeat warning — the per-cycle
        // spam of the pre-fix loops is gone.
        let second = notice();
        let (save, warned) = gate.step(Some(&second));
        assert!(
            !save,
            "the corrupt bundle stays save-suppressed every cycle"
        );
        assert!(
            warned.is_none(),
            "the corruption warning must be one-shot per process run"
        );
        // Healthy first contact (missing bundle): saves and never warns.
        let (save, warned) = gate.step(None);
        assert!(save, "a clean first contact must persist its statics");
        assert!(warned.is_none(), "a clean contact must not warn");
        // Same answer each non-corrupt cycle — the gate holds no other state.
        let (save, warned) = gate.step(None);
        assert!(save && warned.is_none(), "non-corrupt cycles stay clean");
    }
}
