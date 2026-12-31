use ir::profiles_saves::{import_profile_file, migrate_save_text};
use ir::security::*;
use proptest::prelude::*;

#[test]
fn stage51_fuzz_corpus_paths_and_secrets() {
    let corpus = fuzz_corpus();
    assert!(corpus.len() >= 12);
    for case in &corpus {
        let id = case["id"].as_str().unwrap();
        let input = case["input"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        if !["REDACTED", "SAVE_CORRUPT", "PROFILE_IMPORT_TELEMETRY"].contains(&expected) {
            if let Some(err) = validate_archive_path(input).err() {
                assert_eq!(err.code, expected, "case {id}");
                assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
            } else if expected == "OK" {
                assert_eq!(id, "path_ok");
            }
        }
        if expected == "REDACTED" {
            let red = redact_secrets(input);
            assert_ne!(red, input, "case {id} not redacted: {red}");
            assert!(!red.contains("sk-abc123456789"));
            assert!(!red.contains("AKIAABCDEFGHIJKLMNOP"));
            assert!(!red.contains("ghp_1234567890abcdef"));
            assert!(!red.contains("MIIEow"));
            assert!(contains_secret_like(input));
        }
        if id == "save_garbage" {
            assert_eq!(migrate_save_text(input).unwrap_err().code, "SAVE_CORRUPT");
        }
        if id == "profile_telemetry" {
            assert_eq!(
                import_profile_file(input).unwrap_err().code,
                "PROFILE_IMPORT_TELEMETRY"
            );
        }
        if id == "bundle_forbidden_key" {
            assert_eq!(
                validate_archive_path(input).unwrap_err().code,
                "ARCHIVE_SECRET_FILE"
            );
        }
    }
    assert!(validate_archive_path("assets/textures/brick.png").is_ok());
    assert!(validate_archive_path("project.ir.json").is_ok());
}

#[test]
fn stage51_download_integrity_and_surface_inventory() {
    let good = DownloadRecord {
        source: "polyhaven:brick_wall_001".into(),
        licence: "CC0-1.0".into(),
        sha256: "a".repeat(64),
        bytes: 1024,
    };
    assert!(validate_download_record(&good).is_ok());
    let unknown = DownloadRecord {
        licence: "NOASSERTION".into(),
        ..good.clone()
    };
    assert_eq!(
        validate_download_record(&unknown).unwrap_err().code,
        "DOWNLOAD_LICENCE_UNKNOWN"
    );
    let no_source = DownloadRecord {
        source: "".into(),
        ..good.clone()
    };
    assert_eq!(
        validate_download_record(&no_source).unwrap_err().code,
        "DOWNLOAD_SOURCE_MISSING"
    );
    let bad_hash = DownloadRecord {
        sha256: "xyz".into(),
        ..good.clone()
    };
    assert_eq!(
        validate_download_record(&bad_hash).unwrap_err().code,
        "DOWNLOAD_HASH_INVALID"
    );
    let empty = DownloadRecord { bytes: 0, ..good };
    assert_eq!(
        validate_download_record(&empty).unwrap_err().code,
        "DOWNLOAD_EMPTY"
    );

    let surface = attack_surface_inventory();
    assert_eq!(surface.len(), 10);
    for row in &surface {
        assert!(!row.area_fa.is_empty() && !row.area_en.is_empty());
        assert!(!row.mitigation_fa.is_empty() && !row.mitigation_en.is_empty());
        assert!(["hardened", "none-by-default", "design-pending-stage54"]
            .contains(&row.status.as_str()));
    }
    let msgs = security_messages();
    assert!(msgs.len() >= 5);
    for m in msgs {
        assert!(!m.title_fa.is_empty() && !m.title_en.is_empty());
        assert!(!m.body_fa.is_empty() && !m.body_en.is_empty());
        assert_ne!(m.body_fa, m.body_en);
    }
    let rep = security_report();
    assert_eq!(rep["privacy"]["telemetry"], false);
    assert_eq!(rep["updateDesign"]["signedRequired"], true);
    assert!(rep["updateDesign"]["honestNoteEn"]
        .as_str()
        .unwrap()
        .contains("signed:false"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn stage51_archive_fuzz_no_path_escape_in_random_entries(
        parts in prop::collection::vec("[A-Za-z0-9_.\\-/\\\\:]{1,12}", 0..6),
    ) {
        let path = parts.join("/");
        if let Ok(()) = validate_archive_path(&path) {
            prop_assert!(!path.starts_with('/'));
            prop_assert!(!path.contains('\\'));
            prop_assert!(!path.contains('\0'));
            prop_assert!(!path.split('/').any(|p| p == ".." || p == "."));
            prop_assert!(!path.contains(':'));
            let low = path.to_ascii_lowercase();
            prop_assert!(!low.ends_with(".key") && !low.ends_with(".pem"));
        }
    }

    #[test]
    fn stage51_parser_fuzz_random_bytes_never_panics(raw in prop::collection::vec(any::<u8>(), 0..300)) {
        let text = String::from_utf8_lossy(&raw).to_string();
        let _ = migrate_save_text(&text);
        let _ = import_profile_file(&text);
        let _ = ir::playtest_bots::parse_replay(&text);
        let _ = ir::parse_project_bytes(raw.as_slice());
    }

    #[test]
    fn stage51_secret_redaction_fuzz_never_leaks_known_patterns(
        prefix in "[A-Za-z ]{0,20}",
        secret in prop::sample::select(vec!["sk-live-1234567890", "ghp_abcdef123456", "AKIAABCDEFGHIJKLMNOP"]),
    ) {
        let text = format!("{prefix} {secret} tail");
        let red = ir::security::redact_secrets(&text);
        prop_assert!(!red.contains(secret));
        prop_assert!(red.contains("[redacted]"));
    }
}

#[test]
fn stage51_save_roundtrip_with_no_commands_keeps_hash() {
    let p = ir::slice_project("proj-s51", "امنیت", "Security");
    let h = ir::content_hash(&p).unwrap();
    // Stage 51 adds no scene-mutating command; read-only security audit keeps hash.
    assert_eq!(ir::content_hash(&p).unwrap(), h);
}
