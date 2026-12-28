use command_bus::{apply_command, Actor, Command, CommandBus};
use ir::anim::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    let mut p = slice_project("proj-s20", "انیمیشن", "Animation");
    p.anim = starter_anim(&p);
    p
}

#[test]
fn set_anim_config_inverts_exactly_and_preserves_scene() {
    let mut p = proj();
    let before = content_hash(&p).unwrap();
    let scene_before = scene_hash(&p.scenes[0]).unwrap();
    let mut next = p.anim.clone();
    if let Some(g) = next.graphs.first_mut() {
        g.name_en = "Updated graph".into();
        if let Some(s) = g.states.iter_mut().find(|s| s.id == "idle") {
            s.speed = 1.25;
        }
    }
    let inv = apply_command(&mut p, &Command::SetAnimConfig { anim: next.clone() }).unwrap();
    assert_eq!(p.anim, next);
    assert_eq!(scene_hash(&p.scenes[0]).unwrap(), scene_before);
    for i in inv.into_iter().rev() {
        apply_command(&mut p, &i).unwrap();
    }
    assert_eq!(content_hash(&p).unwrap(), before);
}

#[test]
fn invalid_anim_is_atomic_bilingual_and_agent_needs_confirmation() {
    let mut bus = CommandBus::new(proj());
    let before = bus.project_hash();
    let mut bad = bus.project().anim.clone();
    bad.graphs[0].states[0].clip_id = "missing".into();
    let err = bus
        .apply(Actor::user(), Command::SetAnimConfig { anim: bad }, true)
        .unwrap_err();
    assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    assert_eq!(bus.project_hash(), before);

    let mut good = bus.project().anim.clone();
    good.graphs[0].name_en = "Agent graph".into();
    let err = bus
        .apply(
            Actor::agent("anim_build_graph", 14),
            Command::SetAnimConfig { anim: good.clone() },
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, "CONFIRMATION_REQUIRED");
    assert_eq!(bus.project_hash(), before);
    let out = bus
        .apply(
            Actor::agent("anim_build_graph", 14),
            Command::SetAnimConfig { anim: good },
            true,
        )
        .unwrap();
    assert_eq!(out.audit.actor_kind, "agent");
    assert_eq!(out.audit.tool.as_deref(), Some("anim_build_graph"));
    assert_eq!(out.audit.token_cost, Some(14));
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), before);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]
    #[test]
    fn random_anim_ops_undo_redo_exact(speed in 0.1f64..8.0, trim in 0.0f64..0.4) {
        let mut bus = CommandBus::new(proj());
        let initial = bus.project_hash();
        let mut hashes = Vec::new();
        let mut cfg = bus.project().anim.clone();
        if let Some(s) = cfg.graphs[0].states.iter_mut().find(|s| s.id == "walk") {
            s.speed = speed;
        }
        if let Some(c) = cfg.clips.iter_mut().find(|c| c.id == "idle") {
            c.trim_start = trim.min(c.duration * 0.5);
        }
        bus.apply(Actor::user(), Command::SetAnimConfig { anim: cfg.clone() }, true).unwrap();
        hashes.push(bus.project_hash());
        cfg.graphs[0].root_motion = true;
        bus.apply(Actor::user(), Command::SetAnimConfig { anim: cfg }, true).unwrap();
        hashes.push(bus.project_hash());
        let final_hash = hashes.last().unwrap().clone();
        while bus.can_undo() { bus.undo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), initial);
        while bus.can_redo() { bus.redo().unwrap(); }
        prop_assert_eq!(bus.project_hash(), final_hash);
    }
}
