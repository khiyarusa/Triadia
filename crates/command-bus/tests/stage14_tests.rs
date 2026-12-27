use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::graphics::advanced_for_preset;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn hash(p: &Project) -> String {
    content_hash(p).unwrap()
}
fn proj() -> Project {
    slice_project("proj-s14", "گرافیک", "Graphics")
}

#[test]
fn graphics_commands_invert_exactly_and_keep_scene_hash() {
    let mut p = proj();
    let before = hash(&p);
    let scene_before = scene_hash(&p.scenes[0]).unwrap();

    let inv = apply_command(
        &mut p,
        &Command::SetPreset {
            preset: Preset::Weak,
        },
    )
    .unwrap();
    assert_eq!(p.settings.preset, Preset::Weak);
    assert_eq!(p.settings.advanced, advanced_for_preset(Preset::Weak));
    assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let mut custom = p.settings.advanced.clone();
    custom.render_scale = 0.72;
    custom.max_lights = 6;
    custom.shadow_quality = "high".into();
    let inv = apply_command(
        &mut p,
        &Command::SetAdvancedGraphics {
            advanced: custom.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.settings.advanced, custom);
    assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    // Keep-advanced switch preserves custom knobs; reset restores defaults.
    apply_command(
        &mut p,
        &Command::SetAdvancedGraphics {
            advanced: custom.clone(),
        },
    )
    .unwrap();
    let inv = apply_command(
        &mut p,
        &Command::SetPresetKeepAdvanced {
            preset: Preset::Ultra,
        },
    )
    .unwrap();
    assert_eq!(p.settings.preset, Preset::Ultra);
    assert_eq!(p.settings.advanced, custom);
    assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
    let inv2 = apply_command(&mut p, &Command::ResetAdvancedGraphics {}).unwrap();
    assert_eq!(p.settings.advanced, advanced_for_preset(Preset::Ultra));
    for i in inv2.into_iter().rev().chain(inv.into_iter().rev()) {
        apply_command(&mut p, &i).unwrap();
    }
    // Back to custom; undo again back to balanced defaults.
    assert_eq!(p.settings.preset, Preset::Balanced);
    assert_eq!(p.settings.advanced, custom);
}

#[test]
fn preset_switch_diff_and_invalid_advanced_are_bilingual() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let scene_before = scene_hash(&bus.project().scenes[0]).unwrap();
    let preview = bus
        .preview_transaction(&[Command::SetPreset {
            preset: Preset::Weak,
        }])
        .unwrap();
    assert!(preview.diff.changed);
    assert!(preview.diff.human_fa.join(" ").contains("کیفیت گرافیک"));
    assert!(preview.diff.human_en.join(" ").contains("Graphics preset"));
    assert!(preview
        .diff
        .changed_fields
        .iter()
        .any(|f| f.field == "preset"));
    let out = bus
        .apply(
            Actor::user(),
            Command::SetPreset {
                preset: Preset::Weak,
            },
            true,
        )
        .unwrap();
    assert_eq!(scene_hash(&bus.project().scenes[0]).unwrap(), scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    let _ = out;

    let mut bad = bus.project().settings.advanced.clone();
    bad.render_scale = 9.0;
    let err = bus
        .apply(
            Actor::user(),
            Command::SetAdvancedGraphics { advanced: bad },
            true,
        )
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn agent_preset_change_needs_confirmation_and_audits() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let scene_before = scene_hash(&bus.project().scenes[0]).unwrap();
    let err = bus
        .apply(
            Actor::agent("graphics_set_preset", 8),
            Command::SetPreset {
                preset: Preset::Weak,
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);

    let out = bus
        .apply(
            Actor::agent("graphics_set_preset", 8),
            Command::SetPreset {
                preset: Preset::Weak,
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.actor_kind, "agent");
    assert_eq!(out.audit.tool.as_deref(), Some("graphics_set_preset"));
    assert_eq!(out.audit.token_cost, Some(8));
    assert_eq!(scene_hash(&bus.project().scenes[0]).unwrap(), scene_before);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);

    // Advanced tuning by an agent also needs confirmation; reset too.
    let mut custom = bus.project().settings.advanced.clone();
    custom.fps_target = 45;
    let err = bus
        .apply(
            Actor::agent("graphics_tune_advanced", 8),
            Command::SetAdvancedGraphics {
                advanced: custom.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    bus.apply(
        Actor::user(),
        Command::SetAdvancedGraphics { advanced: custom },
        true,
    )
    .unwrap();
    // Human preset switch is not confirmation-gated (undo is enough).
    let out = bus
        .apply(
            Actor::user(),
            Command::SetPreset {
                preset: Preset::Ultra,
            },
            false,
        )
        .unwrap();
    assert_eq!(out.audit.actor_kind, "user");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]
    #[test]
    fn random_graphics_ops_undo_redo_exact_with_scene_invariant(
        preset_i in 0usize..3,
        scale in 0.5f64..1.5,
        fps in 15u32..240,
        keep in prop::bool::ANY,
    ) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let scene_before = scene_hash(&bus.project().scenes[0]).unwrap();
        let mut hashes = Vec::new();
        let mut adv = bus.project().settings.advanced.clone();
        adv.render_scale = scale;
        adv.fps_target = fps;
        for cmd in [
            Command::SetAdvancedGraphics { advanced: adv.clone() },
            Command::SetPresetKeepAdvanced { preset: [Preset::Weak, Preset::Balanced, Preset::Ultra][preset_i] },
            if keep {
                Command::SetPreset { preset: Preset::Weak }
            } else {
                Command::ResetAdvancedGraphics {}
            },
        ] {
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
            prop_assert_eq!(scene_hash(&bus.project().scenes[0]).unwrap(), scene_before.clone());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
