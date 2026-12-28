use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s27-bus", "صدا", "Audio bus")
}

#[test]
fn apply_audio_template_single_transaction_undo_exact_inverse() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::ApplyAudioTemplate {
            variant: "showcase".into(),
            seed: Some(27),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.template_origin, "audio-showcase-v1");
    assert_eq!(p.audio.template_id, "audio-showcase-v1");
    assert_eq!(p.audio.buses.len(), 5);
    assert_eq!(p.audio.clips.len(), 23);
    assert_eq!(p.audio.emitters.len(), 4);
    assert_eq!(p.audio.music.states.len(), 4);
    let after = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after);
    let mut p2 = proj();
    let h0 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::ApplyAudioTemplate {
            variant: "showcase".into(),
            seed: Some(27),
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), h0);
}

#[test]
fn set_audio_config_inverse_exact_and_agent_confirmation() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyAudioTemplate {
            variant: "showcase".into(),
            seed: Some(27),
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let mut next = bus.project().audio.clone();
    next.buses[1].volume_db = -10.0;
    next.emitters[0].volume_db = -6.0;
    next.music.default_crossfade_secs = 2.0;
    let err = bus
        .apply(
            Actor::agent("audio_mix_levels", 8),
            Command::SetAudioConfig {
                audio: next.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("audio_mix_levels", 8),
            Command::SetAudioConfig {
                audio: next.clone(),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("audio_mix_levels"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(bus.project().audio.buses[1].volume_db, -10.0);
    assert_eq!(bus.project().audio.music.default_crossfade_secs, 2.0);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn audio_template_version_update_preserves_edits_and_undo_exact() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::ApplyAudioTemplate {
            variant: "showcase".into(),
            seed: Some(27),
        },
        true,
    )
    .unwrap();
    let mut cfg = bus.project().audio.clone();
    cfg.accessibility.subtitle_size = 1.3;
    cfg.hooks[0].volume_db = -5.0;
    cfg.template_version = 0;
    bus.apply(Actor::user(), Command::SetAudioConfig { audio: cfg }, true)
        .unwrap();
    let before = bus.project_hash();
    let scene_before = bus.project().scenes[0].clone();
    bus.apply(Actor::user(), Command::UpdateAudioTemplate {}, true)
        .unwrap();
    assert_eq!(bus.project().audio.template_version, 1);
    assert_eq!(bus.project().audio.accessibility.subtitle_size, 1.3);
    assert_eq!(bus.project().audio.hooks[0].volume_db, -5.0);
    assert_eq!(bus.project().scenes[0], scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn invalid_audio_config_and_agent_template_confirmations_are_atomic() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::agent("audio_apply_showcase", 16),
            Command::ApplyAudioTemplate {
                variant: "showcase".into(),
                seed: Some(27),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("audio_apply_showcase", 16),
            Command::ApplyAudioTemplate {
                variant: "showcase".into(),
                seed: Some(27),
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.tool.as_deref(), Some("audio_apply_showcase"));
    let before_bad = bus.project_hash();
    let mut bad = bus.project().audio.clone();
    bad.clips[0].peak_db = 1.0;
    bad.buses[0].volume_db = 30.0;
    let err = bus
        .apply(Actor::user(), Command::SetAudioConfig { audio: bad }, true)
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before_bad);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(5))]
    #[test]
    fn random_audio_ops_undo_redo_exact(vol in -40.0f64..0.0, emit in -20.0f64..0.0, fade in 0.0f64..5.0) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        bus.apply(Actor::user(), Command::ApplyAudioTemplate { variant: "showcase".into(), seed: Some(27) }, true).unwrap();
        let h1 = bus.project_hash();
        let mut cfg = bus.project().audio.clone();
        cfg.buses[1].volume_db = vol;
        bus.apply(Actor::user(), Command::SetAudioConfig { audio: cfg.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        cfg.emitters[0].volume_db = emit;
        cfg.music.default_crossfade_secs = fade;
        bus.apply(Actor::user(), Command::SetAudioConfig { audio: cfg }, true).unwrap();
        let h3 = bus.project_hash();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2.clone());
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h1.clone());
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2);
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h3);
        bus.undo().unwrap();
        bus.undo().unwrap();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), initial);
    }
}
