#![allow(clippy::field_reassign_with_default)]
use ir::lighting::*;
use ir::types::*;
use ir::*;
use std::collections::BTreeMap;

fn base_scene() -> Project {
    slice_project("proj-light", "نور", "Light")
}

#[test]
fn moods_are_complete_distinct_and_night_is_readable_on_weak() {
    let mut seen = std::collections::BTreeSet::new();
    for name in MOOD_PRESETS {
        let e = mood_environment(name).unwrap();
        assert_eq!(e.sky_preset, name);
        assert!(e.time_of_day >= 0.0 && e.time_of_day <= 24.0);
        assert!(TONEMAPS.contains(&e.tonemap.as_str()));
        assert!(e.exposure > 0.1 && e.exposure <= 8.0);
        assert_eq!(e.sun_direction_deg, sun_angles(e.time_of_day).rotation_deg);
        seen.insert(serde_json::to_string(&e).unwrap());
    }
    assert_eq!(seen.len(), MOOD_PRESETS.len());
    assert!(mood_environment("nope").is_err());
    let night = mood_environment("night").unwrap();
    assert!(night.stars);
    let night_sun = effective_sun_energy(&night);
    let night_ambient = effective_ambient_energy(&night);
    assert!(night_sun >= 0.15, "weak night sun readable: {night_sun}");
    assert!(
        night_ambient >= 0.3,
        "weak night ambient readable: {night_ambient}"
    );
    let sunset = mood_environment("sunset").unwrap();
    assert!(sunset.fog_enabled && sunset.glow_enabled);
    let underwater = mood_environment("underwater").unwrap();
    assert!(underwater.fog_volumetric);
    let horror = mood_environment("horror").unwrap();
    assert!(horror.fog_volumetric && horror.fog_height > 0.0);
}

#[test]
fn sun_math_is_deterministic_and_preview_play_sharable() {
    assert_eq!(sun_angles(12.0), sun_angles(12.0));
    let noon = sun_angles(12.0);
    let midnight = sun_angles(0.0);
    assert!((noon.elevation_deg - 70.0).abs() < 1e-6);
    assert!(
        midnight.elevation_deg > 20.0,
        "moon stays above horizon: {midnight:?}"
    );
    assert_eq!(sun_angles(-1.0).rotation_deg, sun_angles(23.0).rotation_deg);
    assert_eq!(sun_angles(25.0).rotation_deg, sun_angles(1.0).rotation_deg);
    assert!(energy_scale(12.0) > 0.9);
    assert!(energy_scale(0.0) > 0.2 && energy_scale(0.0) < 0.4);
    assert!(ambient_scale(12.0) > ambient_scale(0.0));
    assert!((ambient_scale(0.0) - 0.55).abs() < 1e-6);
    assert_eq!(shadow_light_budget(Preset::Weak), 0);
    assert_eq!(shadow_light_budget(Preset::Balanced), 2);
    assert_eq!(shadow_light_budget(Preset::Ultra), 4);
    assert_eq!(shadow_quality_for_preset(Preset::Weak), "blob");
}

#[test]
fn legacy_environment_codegen_trigger_and_validation_warnings() {
    assert!(!env_uses_stage13(&Environment::default()));
    let mut slice_env = Environment::default();
    slice_env.sky_preset = "sunset".into();
    assert!(!env_uses_stage13(&slice_env));
    assert!(env_uses_stage13(&mood_environment("clear_day").unwrap()));
    let mut p = base_scene();
    p.settings.preset = Preset::Weak;
    p.scenes[0].environment = mood_environment("night").unwrap();
    p.scenes[0].environment.exposure = 99.0;
    p.scenes[0].environment.probes.push(LightProbe {
        id: "p1".into(),
        kind: "weird".into(),
        position: [0.0, f64::NAN, 0.0],
        range: -1.0,
    });
    p.behaviors.push(BehaviorDef {
        id: "b-hook".into(),
        target_node_id: p.scenes[0].nodes[0].id.clone(),
        card_kind: "day_night_hook".into(),
        params: BTreeMap::from([("event".into(), serde_json::json!("noon"))]),
        sentence_fa: "x".into(),
        sentence_en: "x".into(),

        cards: Vec::new(),
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    });
    let issues = validate_project(&p);
    for code in [
        "LIGHTING_RANGE",
        "LIGHT_PROBE_INVALID",
        "OVER_BUDGET_SHADOW_LIGHTS",
        "DAY_NIGHT_HOOK_EVENT",
    ] {
        assert!(
            issues.iter().any(|i| i.code == code),
            "missing {code}: {issues:#?}"
        );
    }
    // Valid hook + LightExt errors.
    p.scenes[0].environment.exposure = 1.0;
    p.scenes[0].environment.probes[0] = LightProbe {
        id: "p1".into(),
        kind: "omni".into(),
        position: [0.0, 1.0, 0.0],
        range: 8.0,
    };
    if let Some(b) = p.behaviors.last_mut() {
        b.params.insert("event".into(), serde_json::json!("dawn"));
    }
    p.scenes[0].nodes[0].components.push(Component::LightExt {
        cookie_asset_id: Some("missing".into()),
        light_layer: 9,
        shadow_quality: "ultra".into(),
        bake_mode: "magic".into(),
    });
    let issues2 = validate_project(&p);
    assert!(issues2.iter().any(|i| i.code == "LIGHT_EXT_RANGE"));
    assert!(issues2.iter().any(|i| i.code == "DANGLING_ASSET_REF"));
    assert!(!issues2.iter().any(|i| i.code == "DAY_NIGHT_HOOK_EVENT"));
}

#[test]
fn lighting_core_round_trips_canonically_and_keeps_legacy_hash() {
    let canonical_before = canonical_json(&base_scene()).unwrap();
    let mut p = base_scene();
    p.scenes[0].environment = mood_environment("sunset").unwrap();
    p.scenes[0].environment.day_night = Some(DayNightCycle::default());
    p.scenes[0].environment.probes.push(LightProbe {
        id: "probe-1".into(),
        kind: "omni".into(),
        position: [1.0, 2.0, 3.0],
        range: 8.0,
    });
    let json = canonical_json(&p).unwrap();
    let back = parse_project_bytes(json.as_bytes()).unwrap();
    assert_eq!(canonical_json(&back).unwrap(), json);
    assert_eq!(canonical_json(&base_scene()).unwrap(), canonical_before);
}
