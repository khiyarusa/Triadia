use ir::environment::*;
use ir::types::*;
use ir::vfx::{vfx_budget, WeatherConfig};
use proptest::prelude::*;

fn project(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s45", "محیط", "Environment");
    p.settings.preset = preset;
    p
}

#[test]
fn stage45_presets_validate_compile_shaders_and_sentences_fa_en() {
    let presets = environment_presets();
    assert_eq!(presets.len(), 5);
    for p in presets {
        let mut proj = project(Preset::Weak);
        proj.environment_dynamics = p.dynamics.clone();
        proj.vfx.weather = p.weather.clone();
        let issues = validate_environment(&proj.environment_dynamics);
        assert!(
            !issues.iter().any(|i| i.severity == "error"),
            "{} preset invalid: {:?}",
            p.id,
            issues
        );
        let verrs: Vec<_> = ir::validate_project(&proj)
            .into_iter()
            .filter(|i| i.severity == ir::IssueSeverity::Error)
            .collect();
        assert!(
            verrs.is_empty(),
            "{} preset project errors: {:?}",
            p.id,
            verrs
        );
        let fa = environment_sentences(&proj.environment_dynamics, true);
        let en = environment_sentences(&proj.environment_dynamics, false);
        assert_eq!(fa.len(), en.len());
        if proj.environment_dynamics.water.enabled {
            assert!(!fa.is_empty() && fa[0] != en[0]);
            let shader = compile_water_shader(&proj.environment_dynamics.water, Preset::Weak);
            assert!(shader.contains("shader_type spatial;"));
            assert!(shader.contains("uniform float wave_height"));
            assert!(shader.contains("void fragment()"));
            if proj.environment_dynamics.water.refraction {
                assert!(!shader.contains("hint_screen_texture"));
            }
            let ultra = compile_water_shader(&proj.environment_dynamics.water, Preset::Ultra);
            if proj.environment_dynamics.water.refraction {
                assert!(ultra.contains("hint_screen_texture"));
            }
        }
    }
}

#[test]
fn stage45_validation_limits_schedules_colors_and_buoyancy_hooks() {
    let mut d = environment_presets()[0].dynamics.clone();
    assert!(validate_environment(&d).is_empty());
    d.water.preset = "swamp".into();
    d.water.size = [0.2, 18.0];
    d.water.wave_height = 9.0;
    d.water.shallow_color = "blue".into();
    let codes: Vec<String> = validate_environment(&d)
        .into_iter()
        .map(|i| i.code)
        .collect();
    for c in [
        "ENV_WATER_BAD_PRESET",
        "ENV_WATER_BAD_SIZE",
        "ENV_WATER_WAVE_RANGE",
        "ENV_WATER_BAD_COLOR",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c}: {codes:?}");
    }
    let mut s = WeatherSchedule {
        phases: vec![
            WeatherPhase {
                id: "b".into(),
                at_secs: 20.0,
                kind: "rain".into(),
                density: 0.8,
                fog_density: 0.01,
                wind: [0.6, 0.0, 0.2],
                duration_secs: 10.0,
            },
            WeatherPhase {
                id: "b".into(),
                at_secs: 10.0,
                kind: "hail".into(),
                density: 2.0,
                fog_density: 0.5,
                wind: [f64::NAN, 0.0, 0.0],
                duration_secs: 0.0,
            },
        ],
        looped: true,
        lightning: true,
        lightning_interval_secs: 0.1,
    };
    for _ in 0..11 {
        s.phases.push(WeatherPhase {
            id: format!("p{}", s.phases.len()),
            at_secs: 100.0,
            kind: "rain".into(),
            density: 0.5,
            fog_density: 0.01,
            wind: [0.0; 3],
            duration_secs: 5.0,
        });
    }
    let codes: Vec<String> = validate_environment(&EnvironmentDynamics {
        water: WaterConfig::default(),
        schedule: s,
    })
    .into_iter()
    .map(|i| i.code)
    .collect();
    for c in [
        "ENV_SCHEDULE_TOO_MANY",
        "ENV_SCHEDULE_BAD_ID",
        "ENV_SCHEDULE_BAD_KIND",
        "ENV_SCHEDULE_ORDER",
        "ENV_SCHEDULE_DENSITY_RANGE",
        "ENV_SCHEDULE_FOG_RANGE",
        "ENV_SCHEDULE_WIND",
        "ENV_SCHEDULE_DURATION",
        "ENV_LIGHTNING_INTERVAL",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c}: {codes:?}");
    }
}

#[test]
fn stage45_cost_budgets_and_weak_fallback() {
    let weak = project(Preset::Weak);
    let ocean = environment_preset("ocean_sunset").unwrap();
    let mut d = ocean.dynamics;
    d.water.reflection = "screen".into();
    d.water.refraction = true;
    let cost = environment_cost(&weak, &d.water, &d.schedule);
    assert_eq!(cost.reflection_effective, "none");
    assert!(cost.compatibility_fallback);
    assert!(!cost.warning_en.is_empty() && !cost.warning_fa.is_empty());
    let mut heavy = d.clone();
    heavy.schedule = WeatherSchedule {
        phases: (0..6)
            .map(|i| WeatherPhase {
                id: format!("p{i}"),
                at_secs: i as f64 * 10.0,
                kind: "rain".into(),
                density: 1.0,
                fog_density: 0.01,
                wind: [2.0, 0.0, 1.0],
                duration_secs: 10.0,
            })
            .collect(),
        looped: true,
        lightning: true,
        lightning_interval_secs: 5.0,
    };
    heavy.water.foam = true;
    let cost = environment_cost(&weak, &heavy.water, &heavy.schedule);
    assert!(cost.weather_particles <= vfx_budget(Preset::Weak).max_weather_particles);
    let ultra = project(Preset::Ultra);
    let ucost = environment_cost(&ultra, &heavy.water, &heavy.schedule);
    assert!(ucost.budget > cost.budget);
}

#[test]
fn stage45_save_load_roundtrip_and_day_night_defaults() {
    let mut p = project(Preset::Balanced);
    p.environment_dynamics = environment_preset("rain_storm").unwrap().dynamics;
    p.vfx.weather = environment_preset("rain_storm").unwrap().weather;
    p.scenes[0].environment.day_night = Some(DayNightCycle::default());
    let json = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p);
    let cycle = back.scenes[0].environment.day_night.as_ref().unwrap();
    assert!(cycle.moon_enabled && cycle.auto_lamps);
    assert_eq!(cycle.sky_top_day, "#4f9be8");
    let label_fa = day_night_summary(cycle, true);
    let label_en = day_night_summary(cycle, false);
    assert!(label_fa.contains("چرخه") && label_en.contains("Day-night"));
    assert_ne!(label_fa, label_en);
    assert!(
        ir::environment::environment_report(&back)["presets"]
            .as_array()
            .unwrap()
            .len()
            >= 5
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage45_random_schedules_never_exceed_particle_budget(
        preset_idx in 0usize..3,
        kind_idx in prop::collection::vec(0usize..4, 0..12),
        density in prop::collection::vec(0.0f64..1.0, 0..12),
        at in prop::collection::vec(0.0f64..500.0, 0..12),
    ) {
        let preset = [Preset::Weak, Preset::Balanced, Preset::Ultra][preset_idx];
        let kinds = ["clear", "rain", "snow", "fog"];
        let mut phases: Vec<WeatherPhase> = kind_idx
            .iter()
            .enumerate()
            .map(|(i, k)| WeatherPhase {
                id: format!("p{i}"),
                at_secs: at.get(i).copied().unwrap_or(i as f64 * 10.0),
                kind: kinds[*k % 4].into(),
                density: density.get(i).copied().unwrap_or(0.5).clamp(0.0, 1.0),
                fog_density: 0.01,
                wind: [0.5, 0.0, 0.2],
                duration_secs: 15.0,
            })
            .collect();
        phases.sort_by(|a, b| a.at_secs.partial_cmp(&b.at_secs).unwrap());
        for (i, p) in phases.iter_mut().enumerate() {
            p.id = format!("p{i}");
        }
        let d = EnvironmentDynamics {
            water: WaterConfig::default(),
            schedule: WeatherSchedule {
                phases,
                looped: true,
                lightning: false,
                lightning_interval_secs: 9.0,
            },
        };
        let proj = project(preset);
        let n = schedule_weather_particles(&d, &WeatherConfig::default(), preset);
        prop_assert!(n <= vfx_budget(preset).max_weather_particles);
        let cost = environment_cost(&proj, &d.water, &d.schedule);
        prop_assert!(cost.weather_particles <= vfx_budget(preset).max_weather_particles);
        prop_assert!(validate_environment(&d).iter().all(|i| i.code != "ENV_SCHEDULE_BAD_ID"));
    }
}
