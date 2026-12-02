//! Keyfile hygiene (CRYP-03 / D-04-07): XDG-config-dir `keys/` resolution,
//! 0600 create-new auto-generation of the 32-byte direct-mode keyfile, and
//! owner-only load validation. The GREEN for this task replaces the RED
//! stubs below; every test here pins the contract first.

use std::path::{Path, PathBuf};

use zeroize::Zeroizing;

/// The keys directory: `<XDG_CONFIG_HOME|~/.config|%APPDATA%>/pullpipe/keys`
/// with the same precedence shape as config.rs's default config path.
pub fn keys_dir() -> PathBuf {
    unimplemented!("keys_dir (RED) — GREEN resolves the XDG/APPDATA branch")
}

/// The default direct-mode keyfile path: `pullpipe-direct.key` inside keys_dir.
pub fn default_keyfile() -> PathBuf {
    unimplemented!("default_keyfile (RED)")
}

/// Load-or-create the keyfile: an existing file must hold exactly 32 bytes and
/// be owner-only readable; otherwise the file is created NEW (create_new —
/// never overwriting an existing one) with 0600 permissions and 32 random
/// bytes. Idempotent: the second call returns the SAME bytes.
pub fn ensure_keyfile(_path: &Path) -> std::io::Result<Zeroizing<[u8; 32]>> {
    unimplemented!("ensure_keyfile (RED) — GREEN creates 0600 create-new and loads")
}

/// Load a keyfile for use as the direct-mode PSK. Fails loudly (naming the
/// path) when the file is not owner-only on unix; Windows accepts (user-scoped).
pub fn load_keyfile(_path: &Path) -> std::io::Result<Zeroizing<[u8; 32]>> {
    unimplemented!("load_keyfile (RED) — GREEN enforces owner-only reads")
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
        let err = load_keyfile(&path).expect_err("31-byte keyfile must fail");
        assert!(err.to_string().contains("32"), "the failure must name the size: {err}");
    }
}
