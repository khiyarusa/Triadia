use ir::state_ui::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;

fn base() -> Project {
    slice_project("proj-s17-ir", "وضعیت", "State UI")
}

#[test]
fn defaults_are_valid_and_legacy_canonical_has_no_state_ui() {
    let mut p = base();
    let legacy = canonical_json(&p).unwrap();
    assert!(!legacy.contains("stateUi"));
    assert!(!has_errors(&validate_project(&p)));
    let menus = default_menus();
    p.state_ui.menus = menus;
    p.state_ui.variables.push(VariableDef {
        id: "v1".into(),
        name: "coins".into(),
        kind: "number".into(),
        default: json!(0),
        scope: "global".into(),
        entity_id: None,
        saveable: true,
        watched: true,
    });
    p.state_ui.hud.widgets.push(HudWidget {
        id: "w1".into(),
        kind: "counter".into(),
        variable: "coins".into(),
        label_fa: "سکه‌ها".into(),
        label_en: "Coins".into(),
        anchor: "top_right".into(),
        x: -200.0,
        y: 16.0,
        width: 180.0,
        height: 44.0,
        color: "#ffd166".into(),
        max: 100.0,
        icon: "★".into(),
        visible: true,
    });
    let issues = validate_project(&p);
    assert!(!has_errors(&issues), "{issues:#?}");
    let saved = canonical_json(&p).unwrap();
    assert!(saved.contains("\"stateUi\""));
    let reparsed = parse_project_bytes(saved.as_bytes()).unwrap();
    assert_eq!(canonical_json(&reparsed).unwrap(), saved);
}

#[test]
fn variables_hud_menus_and_save_validation_are_bilingual() {
    let mut p = base();
    let node = p.scenes[0].nodes[0].id.clone();
    p.state_ui.variables.push(VariableDef {
        id: "".into(),
        name: "1 bad".into(),
        kind: "weird".into(),
        default: json!("x"),
        scope: "entity".into(),
        entity_id: Some("missing".into()),
        saveable: true,
        watched: false,
    });
    p.state_ui.variables.push(VariableDef {
        id: "v2".into(),
        name: "good".into(),
        kind: "number".into(),
        default: json!("not num"),
        scope: "global".into(),
        entity_id: None,
        saveable: true,
        watched: false,
    });
    p.state_ui.hud.widgets.push(HudWidget {
        id: "w1".into(),
        kind: "sparkles".into(),
        variable: "missing_var".into(),
        label_fa: String::new(),
        label_en: String::new(),
        anchor: "middle".into(),
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: -2.0,
        color: "#fff".into(),
        max: -1.0,
        icon: String::new(),
        visible: true,
    });
    p.state_ui.menus.screens.push(MenuScreenDef {
        id: "s1".into(),
        kind: "weird".into(),
        title_fa: String::new(),
        title_en: String::new(),
        buttons: vec![MenuButtonDef {
            id: "b1".into(),
            label_fa: String::new(),
            label_en: String::new(),
            action: "explode".into(),
            args: Default::default(),
        }],
    });
    p.state_ui.menus.resume_countdown_secs = 99.0;
    p.state_ui.save.autosave_interval_secs = 0.0;
    p.state_ui.save.slots = 0;
    p.state_ui.save.format_version = 0;
    p.state_ui.save.saveable_entities = vec!["missing-node".into()];
    let issues = validate_project(&p);
    for code in [
        "VARIABLE_ID",
        "VARIABLE_NAME",
        "VARIABLE_KIND",
        "VARIABLE_DEFAULT",
        "VARIABLE_ENTITY",
        "HUD_WIDGET_KIND",
        "HUD_WIDGET_VARIABLE",
        "HUD_WIDGET_ANCHOR",
        "HUD_WIDGET_SIZE",
        "HUD_WIDGET_LABEL",
        "MENU_SCREEN_KIND",
        "MENU_SCREEN_TITLE",
        "MENU_BUTTON_ACTION",
        "MENU_BUTTON_LABEL",
        "MENU_COUNTDOWN_RANGE",
        "SAVE_INTERVAL_RANGE",
        "SAVE_SLOTS_RANGE",
        "SAVE_FORMAT_VERSION",
        "SAVE_ENTITY_MISSING",
    ] {
        assert!(
            issues.iter().any(|i| i.code == code),
            "missing {code}: {issues:#?}"
        );
    }
    for i in &issues {
        assert!(!i.message_fa.trim().is_empty());
        assert!(!i.message_en.trim().is_empty());
    }
    // Valid entity variable + saveable entity bindings pass.
    let mut ok = base();
    ok.state_ui.variables.push(VariableDef {
        id: "ve".into(),
        name: "door_open".into(),
        kind: "bool".into(),
        default: json!(false),
        scope: "entity".into(),
        entity_id: Some(node.clone()),
        saveable: true,
        watched: true,
    });
    ok.state_ui.save.saveable_entities = vec![node];
    assert!(!has_errors(&validate_project(&ok)));
}

proptest! {
    #[test]
    fn random_state_config_never_panics(
        slots in 0u32..20,
        interval in -5.0f64..4000.0,
        name in "[A-Za-z0-9_ ]{0,12}",
        kind in "[a-z]{0,10}",
        x in -2000.0f64..2000.0,
    ) {
        let mut p = base();
        p.state_ui.variables.push(VariableDef {
            id: "v".into(),
            name: name.clone(),
            kind: kind.clone(),
            default: json!(1),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: false,
        });
        p.state_ui.hud.widgets.push(HudWidget {
            id: "w".into(),
            kind: kind.clone(),
            variable: name,
            label_fa: "x".into(),
            label_en: "x".into(),
            anchor: kind,
            x,
            y: x,
            width: x,
            height: x,
            color: "#fff".into(),
            max: x,
            icon: String::new(),
            visible: true,
        });
        p.state_ui.save.slots = slots;
        p.state_ui.save.autosave_interval_secs = interval;
        let issues = validate_project(&p);
        for i in &issues {
            prop_assert!(!i.message_fa.is_empty() && !i.message_en.is_empty());
        }
        let canon = canonical_json(&p).unwrap();
        let reparsed = parse_project_bytes(canon.as_bytes()).unwrap();
        prop_assert_eq!(canonical_json(&reparsed).unwrap(), canon);
    }
}
