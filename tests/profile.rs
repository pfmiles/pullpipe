//! OPS-03 release-profile contract, structurally asserted (no grep): the four locked
//! flags live under [profile.release] ONLY, and the dev/test profiles demonstrably
//! keep the unwind path the test harness runs on (Pitfall 3). Assigned home of
//! `profile::release_flags` per PATTERNS.md note 3 / VALIDATION.md's OPS-03 command.

// The `profile` module wrapper keeps the discovery path `profile::<test>` so the
// VALIDATION.md verify filters (`cargo test profile::release_flags`,
// `cargo test profile::panic_caught_in_dev_profile`) resolve to real tests.
mod profile {

    #[test]
    fn release_flags() {
        // Parse the in-repo manifest with the toml crate (normal dependency) — structural
        // assertions only, so value types (panic string, lto bool, codegen-units integer,
        // strip bool) are pinned, not just their textual presence.
        let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
            .expect("Cargo.toml must be readable from CARGO_MANIFEST_DIR");
        // toml 1.x API note: FromStr::parse parses a single TOML *value*; the
        // document-level entry point is toml::from_str, which is what's used here.
        let manifest: toml::Value =
            toml::from_str(&raw).expect("Cargo.toml must parse as TOML (toml 1.1.8)");

        assert_eq!(
            manifest
                .get("package")
                .and_then(|v| v.get("name"))
                .and_then(|v| v.as_str()),
            Some("pullpipe"),
            "package.name must be pullpipe"
        );

        let profile = manifest
            .get("profile")
            .and_then(|v| v.as_table())
            .expect("[profile] table required");
        let release = profile
            .get("release")
            .and_then(|v| v.as_table())
            .expect("[profile.release] table required");

        // The exact four locked flags (01-RESEARCH Pattern 5, rathole's proven config).
        assert_eq!(
            release.get("panic").and_then(|v| v.as_str()),
            Some("abort"),
            "[profile.release] panic must be \"abort\""
        );
        assert_eq!(
            release.get("lto").and_then(|v| v.as_bool()),
            Some(true),
            "[profile.release] lto must be true"
        );
        assert_eq!(
            release.get("codegen-units").and_then(|v| v.as_integer()),
            Some(1),
            "[profile.release] codegen-units must be 1"
        );
        assert_eq!(
            release.get("strip").and_then(|v| v.as_bool()),
            Some(true),
            "[profile.release] strip must be true"
        );

        // Pitfall 3: release-only. If dev/test sub-tables exist they must NOT carry a
        // `panic` key — the harness suite in this file runs on the unwind path.
        for sub in ["dev", "test"] {
            if let Some(t) = profile.get(sub).and_then(|v| v.as_table()) {
                assert!(
                    !t.contains_key("panic"),
                    "[profile.{sub}] must not declare panic"
                );
            }
        }
    }

    #[test]
    fn panic_caught_in_dev_profile() {
        // Machine-proof that panic=abort has NOT leaked into the dev/test profile:
        // this very suite runs under the profile being checked, and catch_unwind only
        // captures when panics unwind.
        let caught = std::panic::catch_unwind(|| panic!("profile probe: unwinding must work here"));
        assert!(
            caught.is_err(),
            "panic was not caught — panic=abort has leaked into the test profile"
        );
    }
} // mod profile
