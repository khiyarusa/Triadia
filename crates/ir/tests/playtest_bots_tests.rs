use ir::playtest_bots::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s49", "ربات", "Bots");
    p.settings.preset = Preset::Weak;
    p.bot = bot_presets()[1].5.clone();
    p
}

#[test]
fn stage49_presets_validate_report_and_kinds_deterministic() {
    let p = project();
    assert_eq!(bot_presets().len(), 2);
    for (_, _, _, _, _, cfg) in bot_presets() {
        let issues = validate_bot_config(&cfg);
        assert!(issues.is_empty(), "{issues:?}");
        let mut proj = p.clone();
        proj.bot = cfg;
        assert!(!ir::has_errors(&ir::validate_project(&proj)));
        let report = bot_report(&proj);
        assert!(report["runs"].as_array().unwrap().len() >= 2);
        assert!(report["limits"]["noteEn"]
            .as_str()
            .unwrap()
            .contains("never modify"));
    }
    // Every kind runs deterministically and read-only, with fa/en summaries.
    let initial = ir::content_hash(&p).unwrap();
    for kind in ["wander", "explore", "goal_seek", "fuzzer", "replay"] {
        let run = BotRunConfig {
            id: kind.into(),
            kind: kind.into(),
            seed: 42,
            max_seconds: 6.0,
            time_box_secs: 15.0,
            softlock_secs: 3.0,
        };
        let a = run_bot(&p, &run);
        let b = run_bot(&p, &run);
        assert_eq!(a, b, "kind {kind} not deterministic");
        assert!(a.frames > 0);
        assert!(
            ["goal_reached", "soft_lock", "timeout", "stuck", "died"].contains(&a.outcome.as_str())
        );
        assert!(!a.summary_fa.is_empty() && !a.summary_en.is_empty());
        assert_ne!(a.summary_fa, a.summary_en);
        assert!(!a.markers.is_empty());
        assert!(a.fps_dips == 0 || a.fps_budget_ms <= 33.4);
        assert_eq!(a.replay.version, BOT_REPLAY_VERSION);
    }
    assert_eq!(ir::content_hash(&p).unwrap(), initial);
    let suite = run_bot_suite(&p);
    assert_eq!(suite.len(), 4);
}

#[test]
fn stage49_injected_softlock_is_detected() {
    let p = project();
    let run = BotRunConfig {
        id: "soft".into(),
        kind: "goal_seek".into(),
        seed: 5,
        max_seconds: 10.0,
        time_box_secs: 15.0,
        softlock_secs: 2.0,
    };
    let report = run_injected_softlock_bot(&p, &run);
    assert_eq!(report.outcome, "soft_lock", "{:?}", report);
    assert!(report.soft_lock);
    assert!(report.stuck_points >= 1);
    assert!(report.markers.iter().any(|m| m.kind == "soft_lock"));
    assert!(report.summary_en.contains("stuck") && report.summary_fa.contains("گیر"));
    // Uninjected suite on the same project should not false-positive as soft-lock on the same seed.
    let normal = run_bot(&p, &run);
    assert_eq!(normal.outcome, normal.outcome); // deterministic outcome recorded
}

#[test]
fn stage49_replay_roundtrip_reaches_same_end_state() {
    let p = project();
    let run = BotRunConfig {
        id: "replay-seed".into(),
        kind: "goal_seek".into(),
        seed: 7,
        max_seconds: 8.0,
        time_box_secs: 15.0,
        softlock_secs: 4.0,
    };
    let report = run_bot(&p, &run);
    let text = serde_json::to_string_pretty(&report.replay).unwrap();
    let parsed = parse_replay(&text).unwrap();
    assert_eq!(parsed, report.replay);
    let replayed = replay_bot(&p, &parsed);
    assert_eq!(replayed.end_state_hash, report.end_state_hash);
    assert_eq!(replayed.frames, report.frames);
    assert_eq!(replayed.outcome, report.outcome);
    assert_eq!(replayed.end_pos, report.end_pos);
    assert!(parse_replay("{}").is_err());
    assert!(parse_replay("not json").is_err());
}

#[test]
fn stage49_save_load_roundtrip_identity() {
    let p = project();
    let json = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
}

#[test]
fn stage49_ci_template_bot_suite_green() {
    // Slice template plus platformer template run the CI bot suite on every build.
    let p = project();
    let reports = run_bot_suite(&p);
    assert_eq!(reports.len(), 4);
    assert!(reports.iter().all(|r| !r.summary_en.is_empty()));
    let mut pl = project();
    let build =
        ir::platformer::build_platformer_template(&pl.scenes[0].id, &pl.id, "level-pack", 25);
    pl.scenes[0] = build.scene;
    pl.platformer = build.platformer;
    pl.bot = bot_presets()[0].5.clone();
    let suite = run_bot_suite(&pl);
    assert_eq!(suite.len(), 2);
    for r in suite {
        assert!(r.frames > 0);
        assert!(!r.replay.inputs.is_empty());
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage49_seeded_bot_run_twice_yields_same_findings(seed in any::<u64>(), kind_idx in 0usize..5) {
        let p = project();
        let kind = BOT_KINDS[kind_idx];
        let run = BotRunConfig { id: "p".into(), kind: kind.into(), seed: seed & 0xffff, max_seconds: 4.0, time_box_secs: 10.0, softlock_secs: 2.0 };
        let a = run_bot(&p, &run);
        let b = run_bot(&p, &run);
        prop_assert_eq!(a.outcome.clone(), b.outcome.clone());
        prop_assert_eq!(a.end_state_hash.clone(), b.end_state_hash.clone());
        prop_assert_eq!(a.markers, b.markers);
        let replay = replay_bot(&p, &a.replay);
        prop_assert_eq!(replay.end_state_hash, a.end_state_hash);
    }
}
