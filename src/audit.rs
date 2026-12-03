//! Remote-side JSONL audit trail (SEC-03, D-05-01..05): one machine-readable
//! record per completed inbound flow, appended at flow close by the remote's
//! pump task. Default destination `<XDG_STATE_HOME|~/.local/state|temp>/pullpipe/
//! audit.jsonl` (D-05-03 — same XDG→home→temp precedence discipline as
//! `keys::keys_dir`), overridable via `--audit-file PATH`, opt-out `--no-audit`;
//! an unwritable path fails the remote's startup fast (the trust record must
//! never silently vanish).
//!
//! The schema (`AuditEntry`) is FIXED to the eight SEC-03 fields — no code,
//! PSK, or key material is representable, so the audit file cannot become a
//! secret channel (D-05-02/D-05-11).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::Serialize;

/// The audit file name under the state directory (exposed for tests/flags help).
pub const AUDIT_FILE_NAME: &str = "audit.jsonl";
/// The reserved `event` value for every flow record.
pub const EVENT_FLOW: &str = "flow";

/// One JSONL record (SEC-03's letter: source, target, bytes, close reason —
/// plus the timestamp, event tag, and duration the trust record needs to be
/// useful). The field set is fixed; unit legs assert the serialized keys.
/// `Deserialize` rides along for the fixtures' parse-back assertions only —
/// it never widens the schema.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct AuditEntry {
    pub ts: String,
    pub event: &'static str,
    pub source: String,
    pub target: String,
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub close_reason: String,
    pub duration_ms: u64,
}

/// Append-only, flush-per-record sink shared across the remote's flow tasks.
/// The inner `File` lives in a plain `std::sync::Mutex`: the critical section
/// is one synchronous `write_all`+`flush` with no awaits, so no async lock is
/// needed (D-05-03).
pub struct AuditWriter {
    file: Mutex<std::fs::File>,
    path: PathBuf,
}

impl AuditWriter {
    /// Create parent directories and open for append; `create(true)` so a
    /// first run produces an empty file the tests can assert on. On unix a
    /// FRESH file is created 0600 owner-only (the keys.rs CRYP-03 precedent:
    /// `OpenOptionsExt::mode` before the open — no umask-perms window), so
    /// flow metadata never lands world-readable on CLI/launchd runs the way
    /// the systemd template's UMask=0077 already makes it (R-05-07).
    pub fn open(path: &Path) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut opts = std::fs::OpenOptions::new();
        opts.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let file = opts.open(path)?;
        Ok(Self {
            file: Mutex::new(file),
            path: path.to_path_buf(),
        })
    }

    /// Serialize one record as one JSON line, append, and flush — a crashed
    /// process loses at most the record it was writing (D-05-03).
    pub fn record(&self, entry: &AuditEntry) -> std::io::Result<()> {
        let mut line = serde_json::to_string(entry).map_err(std::io::Error::other)?;
        line.push('\n');
        let mut file = self
            .file
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        file.write_all(line.as_bytes())?;
        file.flush()
    }

    /// The path this writer appends to (diagnostics + tests).
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The pullpipe state directory: XDG_STATE_HOME → `~/.local/state` → temp
/// fallback, plus the `pullpipe` subdir — the D-05-03 mirror of `keys_dir`.
pub fn audit_state_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_STATE_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("pullpipe");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home).join(".local/state/pullpipe");
        }
    }
    std::env::temp_dir().join("pullpipe")
}

/// The default audit file (D-05-03): `audit.jsonl` in the state directory.
pub fn default_audit_file() -> PathBuf {
    audit_state_dir().join(AUDIT_FILE_NAME)
}

/// RFC 3339 UTC with milliseconds (`YYYY-MM-DDTHH:MM:SS.mmmZ`) for a
/// `SystemTime`. Pure civil-from-days arithmetic (Howard Hinnant's algorithm)
/// — no chrono dependency for a single field (D-05-04 research note).
pub fn rfc3339_ms(t: SystemTime) -> String {
    const SECS_PER_DAY: u64 = 86_400;
    let dur = match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => d,
        Err(_) => return "pre-epoch".to_string(), // clock set before 1970: honest marker
    };
    let secs = dur.as_secs();
    let millis = dur.subsec_millis();
    let days = secs / SECS_PER_DAY;
    let rem = secs % SECS_PER_DAY;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);

    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mth = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if mth <= 2 { y + 1 } else { y };

    format!("{year:04}-{mth:02}-{d:02}T{h:02}:{m:02}:{s:02}.{millis:03}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-05-02 gate: the serialized record carries EXACTLY the eight published
    /// keys — no `code`/`psk`/`key` field can ever appear (structurally
    /// incapable of leaking secret material).
    #[test]
    fn audit_entry_serializes_exact_field_set() {
        let entry = AuditEntry {
            ts: "2026-12-03T00:00:00.000Z".to_string(),
            event: EVENT_FLOW,
            source: "127.0.0.1:55123".to_string(),
            target: "db.internal:5432".to_string(),
            bytes_up: 12,
            bytes_down: 34,
            close_reason: "Graceful".to_string(),
            duration_ms: 5,
        };
        let value: serde_json::Value = serde_json::to_value(&entry).expect("serializes");
        let obj = value.as_object().expect("object");
        let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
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
                "ts",
            ],
            "the audit schema is a fixed, secret-free field set (D-05-02)"
        );
        assert_eq!(entry.event, EVENT_FLOW);
    }

    /// The RFC3339-ms formatter is correct at the epoch and for a known instant.
    #[test]
    fn rfc3339_ms_epoch_and_known_instant() {
        assert_eq!(
            rfc3339_ms(SystemTime::UNIX_EPOCH),
            "1970-01-01T00:00:00.000Z"
        );
        // 2026-12-17T12:00:00.123Z = 1797508800.123 (OS-verified: date -r 1797508800).
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(1_797_508_800_123);
        assert_eq!(rfc3339_ms(t), "2026-12-17T12:00:00.123Z");
        // A leap-second-free sanity: the year after 1970 is 1971.
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(366 * 86400);
        assert_eq!(&rfc3339_ms(t)[..5], "1971-");
    }

    /// D-05-03: the state dir honors XDG_STATE_HOME first, then HOME's
    /// .local/state (env mutation is guarded by a mutex because std env is
    /// process-global and tests run in parallel).
    #[test]
    fn audit_state_dir_precedence() {
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        let saved_xdg = std::env::var_os("XDG_STATE_HOME");
        let saved_home = std::env::var_os("HOME");
        unsafe {
            std::env::set_var("XDG_STATE_HOME", "/tmp/pp-xdg");
            std::env::set_var("HOME", "/tmp/pp-home");
        }
        assert_eq!(
            audit_state_dir(),
            PathBuf::from("/tmp/pp-xdg/pullpipe"),
            "XDG_STATE_HOME wins"
        );
        unsafe { std::env::remove_var("XDG_STATE_HOME") };
        assert_eq!(
            audit_state_dir(),
            PathBuf::from("/tmp/pp-home/.local/state/pullpipe"),
            "HOME fallback"
        );
        unsafe { std::env::remove_var("HOME") };
        assert_eq!(
            audit_state_dir(),
            std::env::temp_dir().join("pullpipe"),
            "temp fallback when both are unset"
        );
        // Restore.
        unsafe {
            if let Some(v) = saved_xdg {
                std::env::set_var("XDG_STATE_HOME", v);
            }
            if let Some(v) = saved_home {
                std::env::set_var("HOME", v);
            }
        }
    }

    /// Append+flush semantics: two records land as two lines, nothing lost.
    #[test]
    fn writer_appends_lines_with_flush() {
        let dir = std::env::temp_dir().join(format!(
            "pullpipe-audit-fixture-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("fixture dir");
        let path = dir.join(AUDIT_FILE_NAME);
        let writer = AuditWriter::open(&path).expect("opens");
        let base = AuditEntry {
            ts: "2026-12-03T00:00:00.000Z".to_string(),
            event: EVENT_FLOW,
            source: "s".to_string(),
            target: "t".to_string(),
            bytes_up: 1,
            bytes_down: 2,
            close_reason: "Graceful".to_string(),
            duration_ms: 3,
        };
        writer.record(&base).expect("record 1");
        let second = AuditEntry {
            target: "t2".to_string(),
            ..base.clone()
        };
        writer.record(&second).expect("record 2");
        std::mem::drop(writer);
        let text = std::fs::read_to_string(&path).expect("reads back");
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        assert_eq!(lines.len(), 2, "one line per record");
        assert!(
            lines[1].contains("\"target\":\"t2\""),
            "record 2 must carry the second target verbatim, got: {}",
            lines[1]
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
