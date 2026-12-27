use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::lighting::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn hash(p: &Project) -> String {
    content_hash(p).unwrap()
}
fn proj() -> Project {
    slice_project("proj-s13", "نور", "Lighting")
}

#[test]
fn lighting_commands_invert_exactly_and_set_sun() {
    let mut p = proj();
    let before = hash(&p);
    let inv = apply_command(
        &mut p,
        &Command::ApplyMoodPreset {
            scene_id: None,
            preset: "night".into(),
        },
    )
    .unwrap();
    assert_eq!(p.scenes[0].environment.time_of_day, 22.0);
    assert!(p.scenes[0].environment.stars);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let inv = apply_command(
        &mut p,
        &Command::SetTimeOfDay {
            scene_id: None,
            hour: 6.5,
        },
    )
    .unwrap();
    assert_eq!(p.scenes[0].environment.time_of_day, 6.5);
    assert_eq!(
        p.scenes[0].environment.sun_direction_deg,
        sun_angles(6.5).rotation_deg
    );
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let cycle = DayNightCycle {
        duration_secs: 90.0,
        start_hour: 7.0,
        ..DayNightCycle::default()
    };
    let inv = apply_command(
        &mut p,
        &Command::SetDayNight {
            scene_id: None,
            day_night: Some(cycle.clone()),
        },
    )
    .unwrap();
    assert_eq!(
        p.scenes[0]
            .environment
            .day_night
            .as_ref()
            .unwrap()
            .duration_secs,
        90.0
    );
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);

    let probe = LightProbe {
        id: "p1".into(),
        kind: "omni".into(),
        position: [1.0, 2.0, 3.0],
        range: 10.0,
    };
    let inv = apply_command(
        &mut p,
        &Command::AddLightProbe {
            scene_id: None,
            probe: probe.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.scenes[0].environment.probes.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(hash(&p), before);
    apply_command(
        &mut p,
        &Command::AddLightProbe {
            scene_id: None,
            probe,
        },
    )
    .unwrap();
    let inv = apply_command(
        &mut p,
        &Command::RemoveLightProbe {
            scene_id: None,
            probe_id: "p1".into(),
        },
    )
    .unwrap();
    assert!(p.scenes[0].environment.probes.is_empty());
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(p.scenes[0].environment.probes.len(), 1);
}

#[test]
fn lighting_command_errors_are_bilingual() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    for cmd in [
        Command::ApplyMoodPreset {
            scene_id: None,
            preset: "disco".into(),
        },
        Command::SetTimeOfDay {
            scene_id: None,
            hour: 30.0,
        },
        Command::SetDayNight {
            scene_id: None,
            day_night: Some(DayNightCycle {
                duration_secs: 0.0,
                ..DayNightCycle::default()
            }),
        },
        Command::AddLightProbe {
            scene_id: None,
            probe: LightProbe {
                id: "".into(),
                kind: "omni".into(),
                position: [0.0, 0.0, 0.0],
                range: 8.0,
            },
        },
    ] {
        let err = bus.apply(Actor::user(), cmd, true).unwrap_err();
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
        assert_eq!(bus.project_hash(), before);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_lighting_ops_undo_redo_exact(hour in 0.0f64..24.0, mood in proptest::sample::select(vec!["clear_day", "sunset", "night", "horror", "underwater"])) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let mut hashes = Vec::new();
        for cmd in [
            Command::ApplyMoodPreset { scene_id: None, preset: mood.into() },
            Command::SetTimeOfDay { scene_id: None, hour },
            Command::SetDayNight { scene_id: None, day_night: Some(DayNightCycle::default()) },
            Command::AddLightProbe { scene_id: None, probe: LightProbe { id: "p".into(), kind: "reflection".into(), position: [0.0, 3.0, 0.0], range: 8.0 } },
        ] {
            bus.apply(Actor::user(), cmd, true).unwrap();
            hashes.push(bus.project_hash());
        }
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
