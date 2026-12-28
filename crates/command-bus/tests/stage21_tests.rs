use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::characters::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s21-bus", "شخصیت", "Character bus")
}

fn hero_def() -> CharacterDef {
    default_character("char-hero", "node-hero", "قهرمان", "Hero", "hero")
}

#[test]
fn create_character_builds_real_outfit_prefab_and_undo_restores_exact_hash() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let def = hero_def();
    bus.apply(
        Actor::user(),
        Command::CreateCharacter {
            scene_id: None,
            character: def.clone(),
            position: [3.0, 0.9, 6.0],
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    assert_eq!(p.characters.characters.len(), 1);
    assert!(p.scenes[0].nodes.iter().any(|n| n.id == "node-hero"));
    assert!(p.scenes[0].nodes.iter().any(|n| n.id == "node-hero-outfit"));
    assert!(p.prefabs.iter().any(|pref| pref.id == "outfit-adventurer"));
    let expanded = ir::level::expand_scene_nodes(p, &p.scenes[0]).unwrap();
    assert!(expanded.iter().any(|n| n.id == "node-hero-outfit:torso"));
    assert!(expanded.iter().any(|n| n.id == "node-hero-outfit:eye_l"));
    let after_hash = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after_hash);

    // Inverse replay through apply_command also restores exact hash.
    let mut p2 = proj();
    let before2 = content_hash(&p2).unwrap();
    let inv = apply_command(
        &mut p2,
        &Command::CreateCharacter {
            scene_id: None,
            character: def,
            position: [3.0, 0.9, 6.0],
        },
    )
    .unwrap();
    for i in inv.into_iter().rev() {
        apply_command(&mut p2, &i).unwrap();
    }
    assert_eq!(content_hash(&p2).unwrap(), before2);
}

#[test]
fn update_character_swaps_outfit_prefab_applies_colours_and_inverse_is_exact() {
    let mut bus = CommandBus::new(proj());
    let def = hero_def();
    bus.apply(
        Actor::user(),
        Command::CreateCharacter {
            scene_id: None,
            character: def.clone(),
            position: [3.0, 0.9, 6.0],
        },
        true,
    )
    .unwrap();
    let before_update = bus.project_hash();
    let mut next = bus.project().characters.characters[0].clone();
    next.outfit_style = "guard".into();
    next.colors.primary = "#112233".into();
    next.proportions.height_m = 2.0;
    next.expression = "happy".into();
    bus.apply(
        Actor::user(),
        Command::UpdateCharacter {
            character: next.clone(),
        },
        true,
    )
    .unwrap();
    let p = bus.project();
    let stored = &p.characters.characters[0];
    assert_eq!(stored.outfit_prefab_id, "outfit-guard");
    assert_eq!(stored.expression, "happy");
    assert_eq!(stored.capsule.height, 2.0);
    let outfit = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.id == "node-hero-outfit")
        .unwrap();
    let prefab = outfit
        .components
        .iter()
        .find_map(|c| match c {
            Component::PrefabInstance {
                prefab_id,
                overrides,
            } => Some((prefab_id, overrides)),
            _ => None,
        })
        .unwrap();
    assert_eq!(prefab.0, "outfit-guard");
    assert!(prefab
        .1
        .iter()
        .any(|o| o.node_id == "torso" && o.value == serde_json::json!("#112233")));
    let after_update = bus.project_hash();
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before_update);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), after_update);
}

#[test]
fn delete_character_removes_nodes_prefabs_and_inverse_restores_exact() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let def = hero_def();
    let inv = apply_command(
        &mut p,
        &Command::CreateCharacter {
            scene_id: None,
            character: def,
            position: [3.0, 0.9, 6.0],
        },
    )
    .unwrap();
    assert!(!inv.is_empty());
    let after_create = p.clone();
    let before_delete = content_hash(&p).unwrap();
    let del_inv = apply_command(
        &mut p,
        &Command::DeleteCharacter {
            character_id: "char-hero".into(),
        },
    )
    .unwrap();
    assert!(p.characters.characters.is_empty());
    assert!(!p.scenes[0].nodes.iter().any(|n| n.id == "node-hero"));
    assert!(!p.prefabs.iter().any(|pref| pref.id.starts_with("outfit-")));
    for i in del_inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before_delete);
    assert_eq!(p.characters, after_create.characters);
    assert_eq!(content_hash(&proj()).unwrap(), before);
}

#[test]
fn validation_rejects_bad_colour_atomically_and_bilingual() {
    let mut def = hero_def();
    def.colors.primary = "not-a-colour".into();
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let err = bus
        .apply(
            Actor::user(),
            Command::CreateCharacter {
                scene_id: None,
                character: def,
                position: [3.0, 0.9, 6.0],
            },
            true,
        )
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);
    assert!(bus.project().characters.characters.is_empty());
}

#[test]
fn agent_character_commands_need_confirmation_and_are_audited() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let def = hero_def();
    let err = bus
        .apply(
            Actor::agent("character_create_procedural", 12),
            Command::CreateCharacter {
                scene_id: None,
                character: def.clone(),
                position: [3.0, 0.9, 6.0],
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("character_create_procedural", 12),
            Command::CreateCharacter {
                scene_id: None,
                character: def.clone(),
                position: [3.0, 0.9, 6.0],
            },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.actor_kind, "agent");
    assert_eq!(
        out.audit.tool.as_deref(),
        Some("character_create_procedural")
    );
    assert_eq!(out.audit.token_cost, Some(12));
    let mut next = bus.project().characters.characters[0].clone();
    next.colors.accent = "#ff00ff".into();
    let err = bus
        .apply(
            Actor::agent("character_set_colourway", 8),
            Command::UpdateCharacter {
                character: next.clone(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    let audit_hash = bus.project_hash();
    bus.apply(
        Actor::agent("character_set_colourway", 8),
        Command::UpdateCharacter { character: next },
        true,
    )
    .unwrap();
    assert_ne!(bus.project_hash(), audit_hash);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), audit_hash);
}

#[test]
fn set_character_config_saves_reusable_rig_profile_exact_inverse() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let mut cfg = p.characters.clone();
    let tpl = builtin_rig_templates().into_iter().next().unwrap();
    cfg.rig_profiles.push(tpl);
    let inv = apply_command(&mut p, &Command::SetCharacterConfig { characters: cfg }).unwrap();
    assert_eq!(p.characters.rig_profiles.len(), 1);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]
    #[test]
    fn random_character_ops_undo_redo_exact(height in 1.2f64..2.2, outfit in prop::sample::select(OUTFIT_STYLES.to_vec())) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let mut def = hero_def();
        def.proportions.height_m = height;
        bus.apply(Actor::user(), Command::CreateCharacter { scene_id: None, character: def, position: [2.0, 1.0, 4.0] }, true).unwrap();
        let h1 = bus.project_hash();
        let mut next = bus.project().characters.characters[0].clone();
        next.outfit_style = outfit.into();
        bus.apply(Actor::user(), Command::UpdateCharacter { character: next.clone() }, true).unwrap();
        let h2 = bus.project_hash();
        next.colors.primary = "#00aa88".into();
        bus.apply(Actor::user(), Command::UpdateCharacter { character: next }, true).unwrap();
        let h3 = bus.project_hash();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2.clone());
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), h1.clone());
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h2.clone());
        bus.redo().unwrap();
        prop_assert_eq!(bus.project_hash(), h3.clone());
        bus.undo().unwrap();
        bus.undo().unwrap();
        bus.undo().unwrap();
        prop_assert_eq!(bus.project_hash(), initial);
    }
}
