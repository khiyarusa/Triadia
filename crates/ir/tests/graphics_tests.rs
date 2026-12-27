#![allow(clippy::field_reassign_with_default)]
use ir::graphics::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn stress_project() -> Project {
    let mut p = slice_project("proj-graphics", "گرافیک", "Graphics");
    p.settings.preset = Preset::Weak;
    p.settings.advanced = advanced_for_preset(Preset::Weak);
    let scene = &mut p.scenes[0];
    // 6 extra shadow lights, over weak limits (4 lights, 0 shadow lights).
    for i in 0..6 {
        scene.nodes.push(Node {
            id: format!("extra-light-{i}"),
            parent_id: None,
            name: format!("Extra light {i}"),
            transform: Transform::at(i as f64, 3.0, 0.0),
            kind: NodeKind::Light,
            components: vec![Component::Light {
                light_type: "omni".into(),
                color: [1.0, 0.8, 0.6],
                intensity: 1.2,
                range: 10.0,
                shadows: true,
                direction: [0.0, 0.0, 0.0],
            }],
            visible: true,
            locked: false,
            tags: vec![],
        });
    }
    scene.nodes.push(Node {
        id: "dust-storm".into(),
        parent_id: None,
        name: "Dust storm".into(),
        transform: Transform::at(0.0, 2.0, 0.0),
        kind: NodeKind::Prop,
        components: vec![Component::Particle {
            amount: 900,
            lifetime: 1.2,
            color: [1.0, 0.9, 0.7],
            emitting: true,
        }],
        visible: true,
        locked: false,
        tags: vec![],
    });
    p
}

#[test]
fn presets_are_distinct_and_advanced_defaults_match_balanced_hash() {
    let profiles: Vec<PresetProfile> = [Preset::Weak, Preset::Balanced, Preset::Ultra]
        .into_iter()
        .map(profile_for_preset)
        .collect();
    assert_eq!(profiles.len(), 3);
    let keys: Vec<String> = profiles.iter().map(|p| p.key.clone()).collect();
    assert_eq!(keys, vec!["weak", "balanced", "ultra"]);
    assert_ne!(
        serde_json::to_string(&profiles[0]).unwrap(),
        serde_json::to_string(&profiles[1]).unwrap()
    );
    assert_ne!(
        serde_json::to_string(&profiles[1]).unwrap(),
        serde_json::to_string(&profiles[2]).unwrap()
    );
    assert_eq!(
        advanced_for_preset(Preset::Balanced),
        AdvancedGraphics::default()
    );
    assert!(profiles[0].render_scale < profiles[1].render_scale);
    assert!(profiles[0].max_lights < profiles[1].max_lights);
    assert!(profiles[1].max_lights < profiles[2].max_lights);
    assert!(profiles[0].shadow_quality == "low" || profiles[0].shadow_quality == "blob");
    assert!(profiles[2].aa_mode == "msaa4x");
    assert!(profiles[0].dynamic_resolution);
    assert_eq!(profiles[0].fps_target, 30);
    // Unknown keys fall back deterministically.
    assert_eq!(profile_for("nope").key, "balanced");
    assert_eq!(preset_from_key("ULTRA"), Some(Preset::Ultra));
    assert_eq!(preset_from_key("nope"), None);
}

#[test]
fn switching_preset_changes_only_rendering_not_scene_hash() {
    let mut p = slice_project("proj-graphics", "گرافیک", "Graphics");
    let scene_before = scene_hash(&p.scenes[0]).unwrap();
    let project_before = content_hash(&p).unwrap();
    for preset in [Preset::Weak, Preset::Balanced, Preset::Ultra, Preset::Weak] {
        p.settings.preset = preset;
        p.settings.advanced = advanced_for_preset(preset);
        assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
        let issues = validate_project(&p);
        assert!(
            !has_errors(&issues),
            "preset {preset:?} invalid: {issues:#?}"
        );
    }
    assert_ne!(content_hash(&p).unwrap(), project_before);
    // Save -> load -> save is byte-identical with weak advanced fields.
    let canonical = canonical_json(&p).unwrap();
    let reparsed = parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(canonical_json(&reparsed).unwrap(), canonical);
    assert_eq!(reparsed.settings.preset, Preset::Weak);
    assert!(reparsed.settings.advanced.dynamic_resolution);
}

#[test]
fn budget_audit_is_deterministic_and_proposes_concrete_fixes() {
    let p = stress_project();
    let audit = analyze_scene_budget(&p, None, Some(Preset::Weak)).unwrap();
    let audit2 = analyze_scene_budget(&p, None, Some(Preset::Weak)).unwrap();
    assert_eq!(audit, audit2);
    assert!(!audit.within_budget());
    let codes: Vec<&str> = audit.issues.iter().map(|i| i.code.as_str()).collect();
    for code in [
        "OVER_BUDGET_LIGHTS",
        "OVER_BUDGET_SHADOW_LIGHTS",
        "OVER_BUDGET_PARTICLES",
    ] {
        assert!(codes.contains(&code), "missing {code}: {codes:?}");
    }
    for issue in &audit.issues {
        assert!(issue.message_fa.contains(' ') && issue.message_en.contains(' '));
        assert!(issue.current > issue.limit);
    }
    let kinds: Vec<&str> = audit.fixes.iter().map(|f| f.kind.as_str()).collect();
    assert!(kinds.contains(&"disable_light"));
    assert!(kinds.contains(&"cap_shadows"));
    assert!(kinds.contains(&"reduce_particles"));
    for fix in &audit.fixes {
        assert!(!fix.label_fa.trim().is_empty());
        assert!(!fix.label_en.trim().is_empty());
        assert!(!fix.node_ids.is_empty());
    }
    // Balanced has bigger budgets than weak: fewer issues.
    let balanced = analyze_scene_budget(&p, None, Some(Preset::Balanced)).unwrap();
    assert!(balanced.issues.len() <= audit.issues.len());
    // Unknown scene is an error, not a panic.
    assert!(analyze_scene_budget(&p, Some("missing"), None).is_err());
    // Validation also reports explicit warnings in fa/en.
    let issues = validate_project(&p);
    for code in [
        "OVER_BUDGET_LIGHTS",
        "OVER_BUDGET_SHADOW_LIGHTS",
        "OVER_BUDGET_PARTICLES",
    ] {
        assert!(issues.iter().any(|i| i.code == code), "missing warn {code}");
    }
}

#[test]
fn advanced_graphics_validation_and_messages() {
    let mut p = slice_project("proj-graphics", "گرافیک", "Graphics");
    p.settings.advanced.render_scale = 9.0;
    p.settings.advanced.max_lights = 99;
    p.settings.advanced.aa_mode = "magic".into();
    p.settings.advanced.effects = "ultra-secret".into();
    p.settings.advanced.texture_max = 300;
    p.settings.advanced.physics_tick_hz = 5;
    let issues = validate_project(&p);
    let issue = issues
        .iter()
        .find(|i| i.code == "ADVANCED_GRAPHICS_RANGE")
        .expect("range error");
    assert!(issue.message_fa.contains("گرافیک"));
    assert!(issue.message_en.contains("graphics"));
    assert_eq!(issue.severity, IssueSeverity::Error);
    // Over-preset custom values warn specifically.
    p.settings.advanced = advanced_for_preset(Preset::Weak);
    p.settings.advanced.max_lights = 12;
    p.settings.advanced.texture_max = 2048;
    let issues = validate_project(&p);
    assert!(issues
        .iter()
        .any(|i| i.code == "ADVANCED_OVER_PRESET_BUDGET"));
}

#[test]
fn device_detection_rules_cover_weak_balanced_ultra_and_battery_note() {
    let weak = suggest_preset(&DeviceProfile {
        cpu_cores: 2,
        ram_mb: 2048,
        gpu_renderer: "llvmpipe software".into(),
        gpu_class: "software".into(),
        mobile: false,
        os: "linux".into(),
    });
    assert_eq!(weak.suggested, Preset::Weak);
    assert!(weak.reason_fa.contains("سبک"));
    assert!(weak.reason_en.to_ascii_lowercase().contains("weak"));
    assert!(!weak.battery_note_fa.is_empty() && !weak.battery_note_en.is_empty());
    let mid = suggest_preset(&DeviceProfile {
        cpu_cores: 4,
        ram_mb: 8192,
        gpu_renderer: "Intel UHD".into(),
        gpu_class: "integrated".into(),
        mobile: false,
        os: "linux".into(),
    });
    assert_eq!(mid.suggested, Preset::Balanced);
    let ultra = suggest_preset(&DeviceProfile {
        cpu_cores: 16,
        ram_mb: 32768,
        gpu_renderer: "NVIDIA GeForce RTX 4070".into(),
        gpu_class: "discrete".into(),
        mobile: false,
        os: "linux".into(),
    });
    assert_eq!(ultra.suggested, Preset::Ultra);
    assert!(ultra.reason_en.to_ascii_lowercase().contains("ultra"));
    let low_phone = suggest_preset(&DeviceProfile {
        cpu_cores: 8,
        ram_mb: 3072,
        gpu_renderer: "Mali-G57".into(),
        gpu_class: "integrated".into(),
        mobile: true,
        os: "android".into(),
    });
    assert_eq!(low_phone.suggested, Preset::Weak);
    assert_eq!(classify_gpu("SwiftShader"), "software");
    assert_eq!(classify_gpu("Apple M2"), "discrete");
    // Real probe on this host (or env override) always returns a sane profile.
    let real = probe_device();
    assert!(real.cpu_cores >= 1);
    assert!(!real.os.is_empty());
}

proptest! {
    #[test]
    fn random_presets_and_advanced_values_never_panic(
        preset_i in 0usize..3,
        render in prop::bool::ANY,
        scale in 0.0f64..3.0,
        lights in 0u32..64,
        aa in "[a-z0-9]{1,8}",
        tex in 0u32..8192,
    ) {
        let preset = [Preset::Weak, Preset::Balanced, Preset::Ultra][preset_i];
        let mut p = slice_project("proj-prop", "آزمون", "Test");
        p.settings.preset = preset;
        let scene_before = scene_hash(&p.scenes[0]).unwrap();
        if render { p.settings.advanced.render_scale = scale; }
        p.settings.advanced.max_lights = lights;
        p.settings.advanced.aa_mode = aa;
        p.settings.advanced.texture_max = tex;
        let issues = validate_project(&p);
        // Validation never panics and all messages are bilingual.
        for issue in &issues {
            prop_assert!(!issue.message_fa.trim().is_empty());
            prop_assert!(!issue.message_en.trim().is_empty());
        }
        // Rendering settings never touch scene hash.
        prop_assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
        let audit = analyze_scene_budget(&p, None, Some(preset)).unwrap();
        prop_assert_eq!(audit.preset, preset);
    }
}
