use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::state_ui::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use serde_json::json;
use std::collections::BTreeMap;

fn proj() -> Project {
    slice_project("proj-s17", "وضعیت", "State UI")
}
fn var(id: &str, name: &str, kind: &str, default: serde_json::Value) -> VariableDef {
    VariableDef {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        default,
        scope: "global".into(),
        entity_id: None,
        saveable: true,
        watched: true,
    }
}
fn widget(id: &str, variable: &str) -> HudWidget {
    HudWidget {
        id: id.into(),
        kind: "counter".into(),
        variable: variable.into(),
        label_fa: "سکه".into(),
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
    }
}

#[test]
fn state_commands_invert_exactly() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let v = var("v1", "coins", "number", json!(0));
    let inv = apply_command(
        &mut p,
        &Command::AddVariable {
            variable: v.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.state_ui.variables.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);

    apply_command(
        &mut p,
        &Command::AddVariable {
            variable: v.clone(),
        },
    )
    .unwrap();
    let mut v2 = v.clone();
    v2.default = json!(10);
    let inv = apply_command(
        &mut p,
        &Command::UpdateVariable {
            variable: v2.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.state_ui.variables[0].default, json!(10));
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    let with_var = content_hash(&p).unwrap();
    assert_ne!(with_var, before);
    let inv = apply_command(
        &mut p,
        &Command::RemoveVariable {
            variable_id: "v1".into(),
        },
    )
    .unwrap();
    assert!(p.state_ui.variables.is_empty());
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_var);

    let hud = HudConfig {
        widgets: vec![widget("w1", "coins")],
    };
    let inv = apply_command(&mut p, &Command::SetHudConfig { hud: hud.clone() }).unwrap();
    assert_eq!(p.state_ui.hud.widgets.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_var);

    let menus = default_menus();
    let inv = apply_command(
        &mut p,
        &Command::SetMenus {
            menus: menus.clone(),
        },
    )
    .unwrap();
    assert_eq!(p.state_ui.menus.screens.len(), 5);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_var);

    let save = SaveConfig {
        enabled: true,
        autosave: false,
        autosave_interval_secs: 120.0,
        slots: 4,
        saveable_entities: vec![],
        format_version: 2,
    };
    let inv = apply_command(&mut p, &Command::SetSaveConfig { save: save.clone() }).unwrap();
    assert_eq!(p.state_ui.save.slots, 4);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), with_var);
}

#[test]
fn removing_bound_variable_is_rejected_and_removal_confirms() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::AddVariable {
            variable: var("v1", "coins", "number", json!(0)),
        },
        true,
    )
    .unwrap();
    bus.apply(
        Actor::user(),
        Command::SetHudConfig {
            hud: HudConfig {
                widgets: vec![widget("w1", "coins")],
            },
        },
        true,
    )
    .unwrap();
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::RemoveVariable {
                variable_id: "v1".into(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert!(err.message_fa.contains("HUD") || err.message_fa.contains("متغیر"));
    assert!(!err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    // Removing widget then variable requires user confirmation for delete.
    bus.apply(
        Actor::user(),
        Command::SetHudConfig {
            hud: HudConfig::default(),
        },
        true,
    )
    .unwrap();
    let h = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::RemoveVariable {
                variable_id: "v1".into(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), h);
    bus.apply(
        Actor::user(),
        Command::RemoveVariable {
            variable_id: "v1".into(),
        },
        true,
    )
    .unwrap();
    assert!(bus.project().state_ui.variables.is_empty());
}

#[test]
fn agent_state_config_needs_confirmation_and_audits() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let cmds = vec![
        Command::AddVariable {
            variable: var("v1", "coins", "number", json!(0)),
        },
        Command::SetHudConfig {
            hud: HudConfig {
                widgets: vec![widget("w1", "coins")],
            },
        },
        Command::SetMenus {
            menus: default_menus(),
        },
        Command::SetSaveConfig {
            save: SaveConfig::default(),
        },
    ];
    for ((cmd, tool), cost) in cmds
        .into_iter()
        .zip([
            "state_create_variable",
            "state_bind_hud_widget",
            "state_build_menus",
            "state_configure_save",
        ])
        .zip([8u64, 10, 12, 8])
    {
        let err = bus
            .apply(Actor::agent(tool, cost), cmd.clone(), false)
            .unwrap_err();
        assert_eq!(err.code, "CONFIRMATION_REQUIRED", "{tool}");
        let out = bus.apply(Actor::agent(tool, cost), cmd, true).unwrap();
        assert_eq!(out.audit.actor_kind, "agent");
        assert_eq!(out.audit.tool.as_deref(), Some(tool));
        assert_eq!(out.audit.token_cost, Some(cost));
    }
    let added = bus.project_hash();
    assert_ne!(added, before);
    while bus.can_undo() {
        bus.undo().unwrap();
    }
    assert_eq!(bus.project_hash(), before);
}

#[test]
fn invalid_state_commands_rejected_atomically_bilingual() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let bad_var = var("v", "bad name", "number", json!(1));
    let err = bus
        .apply(
            Actor::user(),
            Command::AddVariable { variable: bad_var },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    let err = bus
        .apply(
            Actor::user(),
            Command::SetMenus {
                menus: MenusConfig {
                    screens: vec![MenuScreenDef {
                        id: "s".into(),
                        kind: "bogus".into(),
                        title_fa: "x".into(),
                        title_en: "x".into(),
                        buttons: vec![],
                    }],
                    ..MenusConfig::default()
                },
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "VALIDATION_FAILED");
    assert_eq!(bus.project_hash(), before);
    let _ = BTreeMap::<String, serde_json::Value>::new();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn random_state_ops_undo_redo_exact(coins in -100.0f64..100.0, slots in 1u32..8, countdown in 0.0f64..10.0) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let mut menus = default_menus();
        menus.resume_countdown_secs = countdown;
        menus.show_main_on_start = coins > 0.0;
        let cmds = vec![
            Command::AddVariable { variable: var("v1", "coins", "number", json!(coins)) },
            Command::SetHudConfig { hud: HudConfig { widgets: vec![widget("w1", "coins")] } },
            Command::SetMenus { menus },
            Command::SetSaveConfig { save: SaveConfig { slots, ..SaveConfig::default() } },
        ];
        let mut hashes = Vec::new();
        for cmd in cmds {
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
