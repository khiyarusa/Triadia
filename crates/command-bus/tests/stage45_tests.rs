use command_bus::{Actor, Command, CommandBus};
use ir::content_hash;
use ir::environment::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s45-bus", "محیط", "Environment bus");
    p.settings.preset = Preset::Balanced;
    p
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage45_environment_command_preview_diff_undo_redo_and_invalid_rejected() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let cfg = environment_preset("rain_storm").unwrap().dynamics;
    let cmd = Command::SetEnvironmentConfig {
        config: cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview.diff.summary_en.contains("Weather schedule added"));
    assert!(preview.diff.summary_fa.contains("برنامهٔ آب‌وهوا"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    let out = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(out.diff.summary_en.contains("Lightning turned on"));
    assert_eq!(bus.project().environment_dynamics, cfg);
    let h1 = content_hash(bus.project()).unwrap();
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);

    // Water add + diff, invalid config rejected, hash unchanged.
    let water = WaterConfig {
        enabled: true,
        preset: "ocean".into(),
        reflection: "screen".into(),
        ..WaterConfig::default()
    };
    let cfg2 = EnvironmentDynamics {
        water,
        schedule: cfg.schedule.clone(),
    };
    let out = bus
        .apply_batch(
            actor(),
            vec![Command::SetEnvironmentConfig {
                config: cfg2.clone(),
            }],
            true,
            None,
        )
        .unwrap();
    assert!(out.diff.summary_en.contains("Water \"ocean\" added"));
    let h2 = content_hash(bus.project()).unwrap();
    let mut bad = cfg2.clone();
    bad.water.wave_height = 99.0;
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetEnvironmentConfig { config: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "ENV_WATER_WAVE_RANGE");
    assert_eq!(content_hash(bus.project()).unwrap(), h2);

    // Day-night: moon/auto lamps round trip through commands and undo.
    let dn = DayNightCycle {
        auto_lamps: false,
        ..DayNightCycle::default()
    };
    let out = bus
        .apply_batch(
            actor(),
            vec![
                Command::SetTimeOfDay {
                    scene_id: None,
                    hour: 18.5,
                },
                Command::SetDayNight {
                    scene_id: None,
                    day_night: Some(dn.clone()),
                },
            ],
            true,
            None,
        )
        .unwrap();
    assert!(!out.diff.summary_en.is_empty());
    assert_eq!(bus.project().scenes[0].environment.time_of_day, 18.5);
    assert_eq!(bus.project().scenes[0].environment.day_night, Some(dn));
    while bus.undo().is_ok() {}
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage45_undo_all_after_environment_sequences_restores_hash(
        steps in prop::collection::vec((0u8..6, 0usize..10), 1..7),
    ) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let presets = environment_presets();
        for (preset_idx, _) in steps {
            let p = &presets[preset_idx as usize % presets.len()];
            let _ = bus.apply_batch(
                actor(),
                vec![Command::SetEnvironmentConfig { config: p.dynamics.clone() }],
                true,
                None,
            );
            let _ = bus.apply_batch(
                actor(),
                vec![Command::SetTimeOfDay { scene_id: None, hour: 1.0 + (preset_idx as f64) * 3.3 }],
                true,
                None,
            );
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
