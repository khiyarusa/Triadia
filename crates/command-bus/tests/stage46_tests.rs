use command_bus::{Actor, Command, CommandBus};
use ir::content_hash;
use ir::physics_fun::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s46-bus", "فیزیک", "Physics bus");
    p.settings.preset = Preset::Balanced;
    p
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage46_physics_command_preview_diff_undo_redo_and_invalid_rejected() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let cfg = physics_preset_for(bus.project(), "breakable_crate_wall").unwrap();
    let cmd = Command::SetPhysicsFunConfig {
        config: cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview
        .diff
        .summary_en
        .contains("Destructibles changed from 0 to 4"));
    assert!(preview.diff.summary_fa.contains("اجسام شکستنی"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    let out = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(out.diff.summary_en.contains("Destructibles changed"));
    assert_eq!(bus.project().physics_fun, cfg);
    let h1 = content_hash(bus.project()).unwrap();
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    // Joint preset diff + invalid rejected.
    let joint_cfg = physics_preset_for(bus.project(), "rope_bridge").unwrap();
    let out = bus
        .apply_batch(
            actor(),
            vec![Command::SetPhysicsFunConfig {
                config: joint_cfg.clone(),
            }],
            true,
            None,
        )
        .unwrap();
    assert!(out.diff.summary_en.contains("Joints changed"));
    let h2 = content_hash(bus.project()).unwrap();
    let mut bad = joint_cfg.clone();
    bad.joints[0].kind = "spring".into();
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetPhysicsFunConfig { config: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "PHYS_JOINT_BAD_KIND");
    assert_eq!(content_hash(bus.project()).unwrap(), h2);
    let rag = physics_preset_for(bus.project(), "ragdoll_fall").unwrap();
    let out = bus
        .apply_batch(
            actor(),
            vec![Command::SetPhysicsFunConfig {
                config: rag.clone(),
            }],
            true,
            None,
        )
        .unwrap();
    assert!(out.diff.summary_en.contains("Ragdolls changed"));
    while bus.undo().is_ok() {}
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage46_undo_all_after_physics_sequences_restores_hash(
        steps in prop::collection::vec(0u8..6, 1..7),
    ) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let ids = ["breakable_crate_wall", "rope_bridge", "ragdoll_fall"];
        for step in steps {
            let id = ids[(step as usize) % ids.len()];
            if let Some(cfg) = physics_preset_for(bus.project(), id) {
                let _ = bus.apply_batch(actor(), vec![Command::SetPhysicsFunConfig { config: cfg }], true, None);
            }
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
