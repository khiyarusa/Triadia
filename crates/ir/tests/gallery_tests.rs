use ir::gallery::*;
use ir::types::*;
use proptest::prelude::*;

#[test]
fn stage52_onboarding_resume_skip_progress_and_local_only() {
    let steps = onboarding_steps();
    assert_eq!(steps.len(), 6);
    for s in &steps {
        assert!(!s.title_fa.is_empty() && !s.title_en.is_empty());
        assert!(!s.tip_fa.is_empty() && !s.tip_en.is_empty());
        assert_ne!(s.title_fa, s.title_en);
    }
    let mut st = OnboardingState::default();
    assert_eq!(onboarding_progress(&st), 0.0);
    assert!(complete_onboarding_step(&mut st, "open_project"));
    assert!(complete_onboarding_step(&mut st, "place_object"));
    assert!(!complete_onboarding_step(&mut st, "no_such_step"));
    assert_eq!(st.completed.len(), 2);
    assert_eq!(st.step_index, 2);
    assert!((onboarding_progress(&st) - 0.33).abs() < 0.01);
    // Resume identity through local JSON.
    let text = serde_json::to_string(&st).unwrap();
    let back = parse_onboarding_state(&text);
    assert_eq!(back, st);
    st.skipped = true;
    let text = serde_json::to_string(&st).unwrap();
    assert!(parse_onboarding_state(&text).skipped);
    // Corrupt / future state falls back safely, no telemetry field.
    assert_eq!(parse_onboarding_state("not json").step_index, 0);
    assert_eq!(parse_onboarding_state(r#"{"version":99}"#).version, 1);
    let report = onboarding_gallery_report();
    assert!(report["onboarding"]["storage"]
        .as_str()
        .unwrap()
        .contains("no telemetry"));
    assert_eq!(report["onboarding"]["skippable"], true);
    assert_eq!(report["onboarding"]["resumable"], true);
}

#[test]
fn stage52_gallery_samples_build_validate_licences_and_bot_suite() {
    let samples = gallery_samples();
    assert_eq!(samples.len(), 5);
    let ids: Vec<&str> = samples.iter().map(|s| s.id).collect();
    for required in [
        "puzzle_coins",
        "platformer_hop",
        "racer_circuit",
        "story_village",
        "weather_lake",
    ] {
        assert!(ids.contains(&required), "missing sample {required}");
    }
    for s in &samples {
        assert!(!s.title_fa.is_empty() && !s.title_en.is_empty());
        assert!(!s.teaches_fa.is_empty() && !s.teaches_en.is_empty());
        assert!(!s.licence.is_empty() && s.licence.contains("procedural"));
        assert!(!s.source.is_empty());
        let p = build_sample_project("proj-s52-test", s.id, s.title_fa, s.title_en).unwrap();
        assert_eq!(
            p.meta
                .creator_corner
                .get("sampleLicence")
                .map(|x| x.as_str()),
            Some(s.licence)
        );
        assert_eq!(
            p.meta
                .creator_corner
                .get("sampleSource")
                .map(|x| x.as_str()),
            Some(s.source)
        );
        let issues = ir::validate_project(&p);
        assert!(!ir::has_errors(&issues), "{} invalid: {:?}", s.id, issues);
        let json = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p);
        // Sample runs on weak preset without errors and bots can play it.
        let mut weak = p.clone();
        weak.settings.preset = Preset::Weak;
        weak.bot = ir::playtest_bots::bot_presets()[0].5.clone();
        let reports = ir::playtest_bots::run_bot_suite(&weak);
        assert!(!reports.is_empty());
        assert!(reports.iter().all(|r| !r.summary_en.is_empty()));
    }
    assert!(build_sample_project("proj-s52-bad", "nope", "x", "y").is_err());
}

#[test]
fn stage52_gallery_report_fa_en_licences_and_hash_unchanged() {
    let r = onboarding_gallery_report();
    assert_eq!(r["gallery"].as_array().unwrap().len(), 5);
    for g in r["gallery"].as_array().unwrap() {
        assert!(!g["titleFa"].as_str().unwrap().is_empty());
        assert!(!g["titleEn"].as_str().unwrap().is_empty());
        assert!(!g["licence"].as_str().unwrap().is_empty());
    }
    assert!(r["licenceNoteFa"].as_str().unwrap().contains("مجوز"));
    assert!(r["licenceNoteEn"].as_str().unwrap().contains("licence"));
    let p = ir::slice_project("proj-s52-hash", "گالری", "Gallery");
    let h = ir::content_hash(&p).unwrap();
    assert_eq!(ir::content_hash(&p).unwrap(), h);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage52_onboarding_random_actions_resume_identity(
        actions in prop::collection::vec((0usize..6, any::<bool>()), 1..20),
    ) {
        let steps = onboarding_steps();
        let mut st = OnboardingState::default();
        for (idx, skip) in actions {
            st.skipped = skip;
            complete_onboarding_step(&mut st, &steps[idx % steps.len()].id);
            let text = serde_json::to_string(&st).unwrap();
            let back = parse_onboarding_state(&text);
            prop_assert_eq!(back, st.clone());
            prop_assert!((0.0..=1.0).contains(&onboarding_progress(&st)));
        }
    }
}
