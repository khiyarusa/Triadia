use ir::audio::*;
use ir::types::*;
use ir::{content_hash, save_canonical, validate_project, IssueSeverity};

fn plaza(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s27-ir", "صدا", "Audio");
    p.settings.preset = preset;
    let build = build_audio_template(&p.scenes[0].id, &p.id, "showcase", 27);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.audio = build.audio;
    p.behaviors.clear();
    p.template_origin = "audio-showcase-v1".into();
    p
}

#[test]
fn template_deterministic_valid_mixer_music_footsteps_hooks() {
    let a = plaza(Preset::Weak);
    let b = plaza(Preset::Weak);
    assert_eq!(content_hash(&a).unwrap(), content_hash(&b).unwrap());
    assert_eq!(a.audio.template_id, AUDIO_TEMPLATE_ID);
    assert_eq!(a.audio.buses.len(), 5);
    assert_eq!(a.audio.clips.len(), 23);
    assert_eq!(a.audio.emitters.len(), 4);
    assert_eq!(a.audio.music.states.len(), 4);
    assert_eq!(a.audio.footsteps.len(), 6);
    assert_eq!(a.audio.hooks.len(), 12);
    assert_eq!(a.audio.reverb_zones.len(), 2);
    for c in &a.audio.clips {
        assert!(c.licence.contains("CC0"));
        assert_eq!(c.hash.len(), 64);
        assert!(c.source_url.starts_with("procedural:"));
        assert!(c.procedural.is_some());
    }
    let issues = validate_project(&a);
    let errs: Vec<_> = issues
        .iter()
        .filter(|i| i.code.starts_with("AUDIO_") && i.severity == IssueSeverity::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let warnings: Vec<_> = issues
        .iter()
        .filter(|i| i.code == "AUDIO_MISSING_CLIP" || i.code == "AUDIO_LOUDNESS")
        .collect();
    assert!(warnings.is_empty(), "{warnings:?}");
    let report = audio_loudness_report(&a);
    assert!(report.valid, "{report:?}");
    assert!(!report.clipping);
    assert!(report.mix_peak_db <= 0.0);
    assert!(report.mono_compatible);
    assert_eq!(report.clips.len(), 23);
    assert!(report.mix_peak_voice_duck_db <= report.mix_peak_db + 0.01);
    // Footstep lookup by surface tag, data-only.
    assert_eq!(
        footstep_clip_for_tags(&a.audio, &["surface:water".to_string()]),
        Some("sfx_footstep_water")
    );
    assert_eq!(
        footstep_clip_for_tags(&a.audio, &["wood".to_string()]),
        Some("sfx_footstep_wood")
    );
    assert_eq!(
        footstep_clip_for_tags(&a.audio, &[]),
        Some("sfx_footstep_grass")
    );
    // Weak budget keeps all template voices; priority schedule orders high priority first.
    let stats = audio_stats(&a);
    assert_eq!(stats.preset, "weak");
    assert_eq!(stats.active_emitters, 4);
    assert_eq!(stats.active_spatial, 2);
    assert!(stats.within_budget);
    assert_eq!(stats.priority_schedule[0], a.audio.emitters[2].id);
    let mut crowded = a.clone();
    for i in 0..20 {
        let mut e = a.audio.emitters[0].clone();
        e.id = format!("extra-{i}");
        e.priority = 1;
        crowded.audio.emitters.push(e);
    }
    let cs = audio_stats(&crowded);
    assert!(cs.active_emitters <= 12 && cs.active_emitters >= 4);
    assert!(cs.active_spatial <= 4);
    assert!(cs.within_budget);
    let codes: Vec<String> = validate_project(&crowded)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"AUDIO_BUDGET".to_string()));
}

#[test]
fn validation_flags_bad_buses_clips_emitters_music_hooks_clipping_silent() {
    let mut p = plaza(Preset::Ultra);
    p.audio.buses[1].volume_db = 30.0;
    p.audio.buses[2].duck_under = "Nope".into();
    p.audio.clips[0].peak_db = 0.5;
    p.audio.clips[0].loudness_lufs = Some(0.0);
    p.audio.clips[1].hash = "short".into();
    p.audio.clips[2].asset_id = Some("missing-audio".into());
    p.audio.clips[3].loop_end_secs = 99.0;
    p.audio.clips[3].looped = true;
    p.audio.emitters[0].clip_id = "missing-clip".into();
    p.audio.emitters[1].node_id = Some("missing-node".into());
    p.audio.emitters[1].max_distance = 999.0;
    p.audio.emitters[1].reverb_zone_id = Some("missing-zone".into());
    p.audio.music.states[0]
        .enter_events
        .push("bad_event".into());
    p.audio.music.states[1].layers[0].clip_id = "missing-music".into();
    p.audio.music.default_state = "nope".into();
    p.audio.reverb_zones[0].reverb_type = "void".into();
    p.audio.footsteps[0].surface = "lava".into();
    p.audio.hooks[0].hook = "bad_hook".into();
    p.audio.hooks.pop();
    p.audio.footsteps.pop();
    p.audio.accessibility.subtitle_size = 9.0;
    p.audio.export_audio.desktop_bitrate_kbps = 5;
    let codes: Vec<String> = validate_project(&p).into_iter().map(|i| i.code).collect();
    for c in [
        "AUDIO_BUS",
        "AUDIO_CLIP",
        "AUDIO_CLIP_LICENCE",
        "AUDIO_EMITTER",
        "AUDIO_MUSIC",
        "AUDIO_REVERB",
        "AUDIO_FOOTSTEP",
        "AUDIO_HOOK",
        "AUDIO_MISSING_CLIP",
        "AUDIO_CLIPPING",
        "AUDIO_LOUDNESS",
        "AUDIO_ACCESSIBILITY",
        "AUDIO_EXPORT",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c} in {codes:?}");
    }
    let mut empty = p.clone();
    empty.audio.clips.clear();
    empty.audio.emitters.clear();
    empty.audio.music.states.clear();
    empty.audio.footsteps.clear();
    empty.audio.hooks.clear();
    let codes: Vec<String> = validate_project(&empty)
        .into_iter()
        .map(|i| i.code)
        .collect();
    assert!(codes.contains(&"AUDIO_SILENT_GAME".to_string()));
    let report = audio_loudness_report(&p);
    assert!(!report.valid && report.clipping);
}

#[test]
fn audio_roundtrip_and_upgrade_preserves_edits() {
    let mut p = plaza(Preset::Weak);
    p.audio.clips.reverse();
    p.audio.emitters.reverse();
    let bytes = save_canonical(&p).unwrap();
    let loaded = ir::parse_project_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(bytes, save_canonical(&loaded).unwrap());
    assert_eq!(content_hash(&p).unwrap(), content_hash(&loaded).unwrap());
    p.audio.template_version = 0;
    p.audio.buses[1].volume_db = -10.0;
    let changes = upgrade_audio_template_preserving_edits(&mut p);
    assert_eq!(changes, vec!["templateVersion".to_string()]);
    assert_eq!(p.audio.buses[1].volume_db, -10.0);
    let err = ir::parse_project_bytes(b"{nope").unwrap_err();
    assert!(!err.message_fa().is_empty() && !err.message_en().is_empty());
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(10))]
    #[test]
    fn weak_audio_budget_always_limits_voices_and_spatial(extra in 0usize..30, gain in -30.0f64..0.0) {
        let mut p = plaza(Preset::Weak);
        for i in 0..extra {
            let mut e = p.audio.emitters[0].clone();
            e.id = format!("x-{i}");
            e.volume_db = gain;
            e.spatial = true;
            e.priority = (i % 10) as u32;
            p.audio.emitters.push(e);
        }
        for c in &mut p.audio.clips {
            c.peak_db = c.peak_db.min(-1.0);
        }
        let stats = audio_stats(&p);
        proptest::prop_assert!(stats.active_emitters <= stats.budget.max_voices as usize);
        proptest::prop_assert!(stats.active_spatial <= stats.budget.max_spatial as usize);
        proptest::prop_assert!(stats.within_budget);
        proptest::prop_assert!(audio_loudness_report(&p).mix_peak_db <= 0.0);
    }
}
