use ir::types::*;
use ir::vfx::*;
use ir::{content_hash, save_canonical, validate_project, IssueSeverity};

fn board(preset: Preset) -> Project {
    let mut p = ir::slice_project("proj-s26-ir", "جلوه‌ها", "VFX");
    p.settings.preset = preset;
    let build = build_vfx_template(&p.scenes[0].id, &p.id, "board", 26);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.vfx = build.vfx;
    p.behaviors.clear();
    p.template_origin = "vfx-board-v1".into();
    p
}

#[test]
fn board_template_deterministic_valid_and_budget_caps_weak_vs_ultra() {
    let a = board(Preset::Weak);
    let b = board(Preset::Weak);
    assert_eq!(content_hash(&a).unwrap(), content_hash(&b).unwrap());
    assert_eq!(a.vfx.template_id, VFX_TEMPLATE_ID);
    assert_eq!(a.vfx.emitters.len(), 10);
    let mut presets = std::collections::BTreeSet::new();
    for e in &a.vfx.emitters {
        presets.insert(e.preset.clone());
    }
    assert_eq!(presets.len(), 10);
    for name in VFX_PRESETS {
        assert!(presets.contains(name), "missing preset {name}");
    }
    assert!(a.vfx.weather.enabled && a.vfx.weather.kind == "rain");
    assert_eq!(a.scenes[0].environment.time_of_day, 21.0);
    assert!(a.scenes[0].environment.fog_enabled);
    let issues = validate_project(&a);
    let errs: Vec<_> = issues
        .iter()
        .filter(|i| i.code.starts_with("VFX_") && i.severity == IssueSeverity::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    // Requested 640 emitter particles + 210 weather; weak caps automatically.
    let weak = vfx_stats(&a);
    assert_eq!(weak.preset, "weak");
    assert_eq!(weak.requested_particles, 640);
    assert!(weak.capped_particles <= weak.budget.max_particles);
    assert!(weak.capped_particles <= 260 && weak.capped_particles >= 200);
    assert_eq!(weak.weather_particles, 180);
    assert!(weak.within_budget);
    assert!(weak.caps_applied.iter().any(|c| c.starts_with("particles")));
    let mut u = a.clone();
    u.settings.preset = Preset::Ultra;
    let ultra = vfx_stats(&u);
    assert_eq!(ultra.preset, "ultra");
    assert_eq!(ultra.capped_particles, 640);
    assert_eq!(ultra.weather_particles, 210);
    assert!(ultra.within_budget);
    assert!(ultra.capped_particles > weak.capped_particles);
    let codes: Vec<String> = validate_project(&a).into_iter().map(|i| i.code).collect();
    assert!(codes.contains(&"VFX_OVER_BUDGET".to_string()));
}

#[test]
fn preset_catalogue_curves_flash_cap_and_weather_hooks() {
    let lib = vfx_library();
    assert_eq!(lib["presets"].as_array().unwrap().len(), 10);
    assert_eq!(lib["budgets"]["weak"]["maxParticles"], 260);
    for name in VFX_PRESETS {
        let e = vfx_preset(name);
        assert_eq!(e.preset, name);
        assert!(!e.name_fa.is_empty() && !e.name_en.is_empty());
        assert!(e.amount >= 40 && e.amount <= 100);
        let cap = VfxAccessibility {
            flashing_enabled: true,
            flash_intensity_cap: 0.35,
            reduce_motion: false,
            keep_gameplay_visible: true,
        };
        let eff = effective_flash(&e, &cap);
        assert!(eff <= 0.35 + 1e-9, "{name} flash {eff}");
        let off = VfxAccessibility {
            flashing_enabled: false,
            ..cap
        };
        assert_eq!(effective_flash(&e, &off), 0.0);
    }
    let w = WeatherConfig {
        enabled: true,
        kind: "rain".into(),
        density: 0.7,
        ..WeatherConfig::default()
    };
    assert_eq!(weather_particles(&w, Preset::Weak), 180);
    assert_eq!(weather_particles(&w, Preset::Ultra), 210);
    let f = WeatherConfig {
        kind: "fog".into(),
        enabled: true,
        ..WeatherConfig::default()
    };
    assert_eq!(weather_particles(&f, Preset::Ultra), 0);
}

#[test]
fn validation_flags_bad_emitter_weather_access_decal_and_node_refs() {
    let mut p = board(Preset::Ultra);
    p.vfx.emitters[0].amount = 0;
    p.vfx.emitters[0].color_start = "red".into();
    p.vfx.emitters[0].shape = "torus".into();
    p.vfx.emitters[0].node_id = Some("missing-node".into());
    p.vfx.emitters[0].trail_id = Some("missing-trail".into());
    p.vfx.emitters[1].collision_cost = 0;
    p.vfx.emitters[1].collision = true;
    p.vfx.weather.kind = "hail".into();
    p.vfx.weather.density = 2.0;
    p.vfx.weather.gameplay_hooks.push("bad_hook".into());
    p.vfx.accessibility.flash_intensity_cap = 3.0;
    p.vfx.accessibility.keep_gameplay_visible = false;
    p.vfx.decals[0].texture_asset_id = Some("unknown-texture".into());
    p.vfx.emitters[2].additive = true;
    p.vfx.emitters[3].additive = true;
    p.settings.preset = Preset::Weak;
    let codes: Vec<String> = validate_project(&p).into_iter().map(|i| i.code).collect();
    for c in [
        "VFX_EMITTER",
        "VFX_EMITTER_NODE",
        "VFX_TRAIL",
        "VFX_COLLISION_COST",
        "VFX_WEATHER",
        "VFX_ACCESSIBILITY",
        "VFX_OCCLUSION",
        "VFX_DECAL_LICENCE",
        "VFX_FLASH_CAP",
        "VFX_OVERDRAW",
    ] {
        assert!(codes.contains(&c.to_string()), "missing {c} in {codes:?}");
    }
}

#[test]
fn vfx_roundtrip_canonical_and_upgrade_preserves_edits() {
    let mut p = board(Preset::Weak);
    p.vfx.emitters.reverse();
    let bytes = save_canonical(&p).unwrap();
    let loaded = ir::parse_project_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(bytes, save_canonical(&loaded).unwrap());
    assert_eq!(content_hash(&p).unwrap(), content_hash(&loaded).unwrap());
    p.vfx.template_version = 0;
    p.vfx.weather.density = 0.4;
    let changes = upgrade_vfx_template_preserving_edits(&mut p);
    assert_eq!(changes, vec!["templateVersion".to_string()]);
    assert_eq!(p.vfx.weather.density, 0.4);
    let err = ir::parse_project_bytes(b"{oops").unwrap_err();
    assert!(!err.message_fa().is_empty() && !err.message_en().is_empty());
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(10))]
    #[test]
    fn weak_budget_always_caps_particles(count in 1u32..800, n in 1usize..12) {
        let mut cfg = VfxConfig::default();
        for i in 0..n {
            let mut e = vfx_preset(VFX_PRESETS[i % VFX_PRESETS.len()]);
            e.id = format!("e-{i}");
            e.amount = count;
            cfg.emitters.push(e);
        }
        let (capped, _, budget) = enforce_vfx_budget(&cfg, Preset::Weak);
        let total: u32 = capped.emitters.iter().filter(|e| e.enabled).map(|e| e.amount).sum();
        proptest::prop_assert!(total <= budget.max_particles);
        proptest::prop_assert!(capped.emitters.iter().filter(|e| e.enabled).count() <= budget.max_emitters as usize);
        proptest::prop_assert!(capped.emitters.iter().filter(|e| e.enabled && e.additive).count() <= budget.max_overdraw_layers as usize);
    }
}
