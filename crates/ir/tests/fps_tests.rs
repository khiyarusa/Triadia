use ir::fps::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn template_project(variant: &str) -> Project {
    let mut p = slice_project("proj-s22", "اول‌شخص", "FPS");
    let build = build_fps_template(&p.scenes[0].id, &p.id, variant);
    p.scenes[0] = build.scene;
    p.combat = build.combat;
    p.ai = build.ai;
    p.state_ui = build.state_ui;
    p.anim = build.anim;
    p.fps = build.fps;
    p.behaviors.clear();
    p.template_origin = format!("fps-{variant}-v{FPS_TEMPLATE_VERSION}");
    p
}

#[test]
fn fps_waves_and_range_templates_build_valid_ir() {
    for variant in FPS_VARIANTS {
        let p = template_project(variant);
        assert!(p.fps.is_active());
        assert_eq!(p.fps.variant, variant);
        assert_eq!(p.fps.template_version, FPS_TEMPLATE_VERSION);
        assert!(p.scenes[0]
            .nodes
            .iter()
            .any(|n| n.id == p.fps.player_node_id));
        assert_eq!(p.fps.tutorial_cards.len(), 6);
        assert!(p
            .fps
            .tutorial_cards
            .iter()
            .all(|c| !c.title_fa.is_empty() && !c.body_en.is_empty()));
        assert!(p.state_ui.hud.widgets.len() >= 4);
        assert!(!p.state_ui.menus.screens.is_empty());
        assert!(p.combat.pickups.len() == 3);
        if variant == "waves" {
            assert_eq!(p.ai.enemies.len(), 4);
            assert!(p.fps.waves.enabled);
        } else {
            assert!(p.ai.enemies.is_empty());
            assert_eq!(p.fps.waves.mode, "range");
            assert_eq!(
                p.scenes[0]
                    .nodes
                    .iter()
                    .filter(|n| n.tags.contains(&"fps_target".to_string()))
                    .count(),
                5
            );
        }
        let errors: Vec<_> = validate_project(&p)
            .into_iter()
            .filter(|i| i.severity == ir::IssueSeverity::Error)
            .collect();
        assert!(errors.is_empty(), "{variant} errors: {errors:#?}");
    }
}

#[test]
fn template_recipe_is_deterministic_and_weak_budget_safe() {
    let a = build_fps_template("scene-1", "proj-1", "waves").scene;
    let b = build_fps_template("scene-1", "proj-1", "waves").scene;
    assert_eq!(a, b);
    let p = template_project("waves");
    assert_eq!(p.ai.enemies.len(), 4);
    assert!(p.ai.enemies.len() <= ir::ai::enemy_budget(Preset::Weak));
    let lights = p.scenes[0]
        .nodes
        .iter()
        .filter(|n| {
            n.components
                .iter()
                .any(|c| matches!(c, Component::Light { .. }))
        })
        .count();
    assert!(lights <= ir::budget_for(Preset::Weak).max_lights as usize);
}

#[test]
fn validation_flags_bad_controller_crosshair_and_waves() {
    let mut p = template_project("waves");
    p.fps.controller.mouse_sensitivity = 99.0;
    p.fps.controller.fov = 10.0;
    p.fps.crosshair.style = "star".into();
    p.fps.crosshair.color = "red".into();
    p.fps.waves.total_waves = 0;
    p.fps.waves.wave_size = 99;
    p.fps.tutorial_cards[0].title_fa.clear();
    let issues = validate_fps(&p);
    let codes: Vec<&str> = issues.iter().map(|i| i.code.as_str()).collect();
    for code in [
        "FPS_CONTROLLER_RANGE",
        "FPS_CROSSHAIR",
        "FPS_WAVES_RANGE",
        "FPS_ENEMY_BUDGET",
        "FPS_TUTORIAL",
    ] {
        assert!(codes.contains(&code), "missing {code}: {codes:?}");
    }
}

#[test]
fn template_version_update_never_overwrites_user_edits() {
    let mut p = template_project("waves");
    p.fps.controller.mouse_sensitivity = 2.75;
    p.fps.crosshair.style = "ring".into();
    p.fps.template_version = 0;
    p.fps.tutorial_cards.retain(|c| c.id != "tut-hud");
    let title = p.scenes[0].nodes[0].name.clone();
    let changes = upgrade_template_preserving_edits(&mut p);
    assert!(changes.iter().any(|c| c == "templateVersion"));
    assert!(changes.iter().any(|c| c == "tutorialCard"));
    assert_eq!(p.fps.template_version, FPS_TEMPLATE_VERSION);
    assert_eq!(p.fps.controller.mouse_sensitivity, 2.75);
    assert_eq!(p.fps.crosshair.style, "ring");
    assert!(p.fps.tutorial("tut-hud").is_some());
    assert_eq!(p.scenes[0].nodes[0].name, title);
}

#[test]
fn fps_config_roundtrips_canonically_and_old_projects_unchanged() {
    let mut p = template_project("range");
    let json = canonical_json(&p).unwrap();
    let parsed: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(content_hash(&p).unwrap(), content_hash(&parsed).unwrap());
    p.fps.tutorial_cards.reverse();
    assert_eq!(canonical_json(&p).unwrap(), json);
    let old = blank_project("proj-old", "قدیمی", "Old");
    assert!(!json.contains("\"proj-old\""));
    let old_json = canonical_json(&old).unwrap();
    assert!(!old_json.contains("\"fps\""));
}

proptest! {
    #[test]
    fn random_valid_fps_settings_validate(
        sens in 0.1f64..10.0,
        fov in 50.0f64..120.0,
        sway in 0.0f64..2.0,
        style in prop::sample::select(CROSSHAIR_STYLES.to_vec()),
        wave_size in 1u32..6,
    ) {
        let mut p = template_project("waves");
        p.fps.controller.mouse_sensitivity = sens;
        p.fps.controller.fov = fov;
        p.fps.viewmodel.sway = sway;
        p.fps.crosshair.style = style.into();
        p.fps.waves.wave_size = wave_size;
        let errors: Vec<_> = validate_fps(&p).into_iter().filter(|i| i.severity == ir::IssueSeverity::Error).collect();
        prop_assert!(errors.is_empty(), "{errors:#?}");
    }
}
