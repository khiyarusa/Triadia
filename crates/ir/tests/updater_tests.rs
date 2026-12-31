use ir::updater::*;
use proptest::prelude::*;

fn pkg(version: &str, artifact: &[u8]) -> UpdatePackage {
    UpdatePackage {
        format: UPDATE_FORMAT.into(),
        version: version.into(),
        channel: "stable".into(),
        platform: "linux-x86_64".into(),
        artifact_name: format!("triadia-{version}"),
        sha256: sha256_hex(artifact),
        size: artifact.len() as u64,
        signed: false,
        signature: String::new(),
        min_from_version: "0.1.0".into(),
        rollout_percent: 100.0,
        halted: false,
        changelog_fa: vec!["تازه".into()],
        changelog_en: vec!["New".into()],
    }
}

#[test]
fn stage54_opt_out_rollout_halt_beta_and_install_rollback() {
    let mut settings = UpdateSettings::default();
    assert!(!settings.auto_check && !settings.crash_reports_opt_in);
    assert_eq!(settings.channel, "stable");
    let bytes = b"fake update artifact bytes";
    let p = pkg("0.2.0", bytes);
    // Opt-out stops all network checks.
    let chk = check_for_update(&settings, "0.1.0", Some(&p)).unwrap();
    assert_eq!(chk["checked"], false);
    assert_eq!(chk["reason"], "network-opt-out");
    assert!(chk["messageEn"]
        .as_str()
        .unwrap()
        .contains("no network request"));
    settings.auto_check = true;
    let chk = check_for_update(&settings, "0.1.0", Some(&p)).unwrap();
    assert_eq!(chk["checked"], true);
    assert_eq!(chk["available"], true);
    // Beta requires opt-in.
    let mut beta = p.clone();
    beta.channel = "beta".into();
    let chk = check_for_update(&settings, "0.1.0", Some(&beta)).unwrap();
    assert_eq!(chk["available"], false);
    assert_eq!(chk["reason"], "beta-opt-in-required");
    let mut st = UpdateState::initial("0.1.0");
    let err = install_update(&mut st, &settings, &beta, bytes, true, "device-a").unwrap_err();
    assert_eq!(err.code, "UPDATE_BETA_OFF");
    settings.allow_beta = true;
    // Halt switch.
    let mut halted = p.clone();
    halted.halted = true;
    let err = install_update(&mut st, &settings, &halted, bytes, true, "device-a").unwrap_err();
    assert_eq!(err.code, "UPDATE_HALTED");
    // Staged rollout: deterministic buckets, find client outside 1%.
    let mut staged = p.clone();
    staged.rollout_percent = 1.0;
    let outsider = (0..200)
        .map(|i| format!("dev-{i}"))
        .find(|c| rollout_bucket(c) > 1.0)
        .unwrap();
    let err = install_update(&mut st, &settings, &staged, bytes, true, &outsider).unwrap_err();
    assert_eq!(err.code, "UPDATE_OUTSIDE_ROLLOUT");
    assert_eq!(st.installed_version, "0.1.0");
    // Unsigned needs explicit manual confirmation and labels signed:false.
    let err = install_update(&mut st, &settings, &p, bytes, false, "device-a").unwrap_err();
    assert_eq!(err.code, "UPDATE_UNSIGNED_CONFIRM");
    let prev_hash = st.state_hash.clone();
    let prev_artifact = st.artifact_sha256.clone();
    let out = install_update(&mut st, &settings, &p, bytes, true, "device-a").unwrap();
    assert_eq!(out["installedVersion"], "0.2.0");
    assert_eq!(out["signed"], false);
    assert_eq!(out["projectBackupBeforeUpdate"], true);
    let updated_hash = st.state_hash.clone();
    assert_eq!(st.previous.as_ref().unwrap().version, "0.1.0");
    // Rollback restores exact previous version + artifact hash + state hash.
    let rb = rollback_update(&mut st).unwrap();
    assert_eq!(rb["restoredVersion"], "0.1.0");
    assert_eq!(st.installed_version, "0.1.0");
    assert_eq!(st.artifact_sha256, prev_artifact);
    assert_eq!(
        st.state_hash, prev_hash,
        "rollback state hash differs from {prev_hash} / updated {updated_hash}"
    );
    let err = rollback_update(&mut st).unwrap_err();
    assert_eq!(err.code, "UPDATE_NO_ROLLBACK");
}

#[test]
fn stage54_corrupt_and_tampered_packages_rejected() {
    let settings = UpdateSettings {
        auto_check: true,
        ..UpdateSettings::default()
    };
    let bytes = b"artifact";
    let p = pkg("0.2.0", bytes);
    let mut st = UpdateState::initial("0.1.0");
    let before = st.state_hash.clone();
    // Corrupted bytes -> hash mismatch, state intact.
    let err = install_update(&mut st, &settings, &p, b"corrupted", true, "device-a").unwrap_err();
    assert_eq!(err.code, "UPDATE_HASH_MISMATCH");
    assert_eq!(st.state_hash, before);
    // Manifest tampered hash / size / format.
    let mut bad = p.clone();
    bad.sha256 = "0".repeat(64);
    assert_eq!(
        verify_update_package(&bad, bytes, None).unwrap_err().code,
        "UPDATE_HASH_MISMATCH"
    );
    let mut bad = p.clone();
    bad.size = 1;
    assert_eq!(
        verify_update_package(&bad, bytes, None).unwrap_err().code,
        "UPDATE_SIZE_MISMATCH"
    );
    let mut bad = p.clone();
    bad.format = "x".into();
    assert_eq!(
        verify_update_package(&bad, bytes, None).unwrap_err().code,
        "UPDATE_BAD_FORMAT"
    );
    // Signed package without trusted key is rejected, never auto-installs.
    let mut signed = p.clone();
    signed.signed = true;
    signed.signature = "sig:abc".into();
    assert_eq!(
        verify_update_package(&signed, bytes, None)
            .unwrap_err()
            .code,
        "UPDATE_SIGNATURE_UNVERIFIED"
    );
    let err = install_update(&mut st, &settings, &signed, bytes, true, "device-a").unwrap_err();
    assert_eq!(err.code, "UPDATE_SIGNATURE_UNVERIFIED");
    assert_eq!(st.state_hash, before);
}

#[test]
fn stage54_crash_reports_opt_in_scrubbed_and_feedback_pending() {
    let mut settings = UpdateSettings::default();
    let off = build_crash_report(
        &settings,
        "0.1.0",
        "err sk-secret123456",
        &["a".into()],
        &["/home/amin/proj".into()],
    );
    assert_eq!(off["enabled"], false);
    assert_eq!(off["uploaded"], false);
    settings.crash_reports_opt_in = true;
    let rep = build_crash_report(
        &settings,
        "0.1.0",
        "crash sk-secret123456 at /home/amin/proj",
        &["open /home/amin/proj".into(), "clicked thing".into()],
        &["/home/amin/proj".into()],
    );
    assert_eq!(rep["enabled"], true);
    assert_eq!(rep["uploaded"], false);
    assert_eq!(rep["preview"], true);
    let text = rep.to_string();
    assert!(!text.contains("sk-secret123456"));
    assert!(!text.contains("/home/amin/proj"));
    assert!(text.contains("[redacted]") || text.contains("[project-path]"));
    assert_eq!(rep["containsSecrets"], false);
    assert_eq!(rep["containsProjectFiles"], false);
    let fb = feedback_destination(None);
    assert_eq!(fb["configured"], false);
    assert!(fb["noteEn"].as_str().unwrap().contains("awaiting Amin"));
    let fb2 = feedback_destination(Some("https://example.org/feedback"));
    assert_eq!(fb2["configured"], true);
    let report = updater_report(&UpdateState::initial("0.1.0"), &settings, "0.1.0");
    assert_eq!(report["privacy"]["autoCheckOptIn"], true);
    assert_eq!(report["privacy"]["offlineUsable"], true);
    assert_eq!(
        report["updatePolicy"]["signedPackagesOnlyForAutoInstall"],
        true
    );
    assert!(report["failureCatalogue"].as_array().unwrap().len() >= 5);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage54_corrupted_package_always_rejected(data in prop::collection::vec(any::<u8>(), 1..80), version in "[0-9]+\\.[0-9]+\\.[0-9]+") {
        let settings = UpdateSettings { auto_check: true, ..UpdateSettings::default() };
        let good = pkg(&version, &data);
        let mut corrupt = data.clone();
        if let Some(first) = corrupt.first_mut() {
            *first ^= 0xff;
        }
        let mut st = UpdateState::initial("0.1.0");
        let before = st.state_hash.clone();
        let err = install_update(&mut st, &settings, &good, &corrupt, true, "device-a").unwrap_err();
        prop_assert_eq!(err.code, "UPDATE_HASH_MISMATCH");
        prop_assert_eq!(st.state_hash, before);
    }
}
