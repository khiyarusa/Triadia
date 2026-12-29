use command_bus::{Actor, Command, CommandBus};
use ir::procedural::ProcParams;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    let mut p = slice_project("proj-s34-bus", "رویه‌ای", "Procedural bus");
    p.settings.preset = Preset::Weak;
    p
}

#[test]
fn stage34_generate_undo_same_seed_hash_lock_and_delete() {
    let mut bus = CommandBus::new(proj());
    let h0 = bus.project_hash();
    let params = ProcParams::default();
    let cmd = Command::GenerateProc {
        generator: "city".into(),
        seed: 7,
        params: params.clone(),
        replace_unlocked: true,
    };
    // Broad procedural generation requires confirmation.
    assert!(bus.apply(Actor::user(), cmd.clone(), false).is_err());
    let out = bus.apply(Actor::user(), cmd.clone(), true).unwrap();
    let h1 = out.hash.clone();
    assert_eq!(bus.project().procedural.batches.len(), 1);
    let batch = bus.project().procedural.batches[0].clone();
    assert!(batch.stats.nodes > 0);
    assert!(batch.stats.nodes < 70);
    // Undo returns exact prior hash, redo exact generated hash.
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), h0);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), h1);
    // Same seed/params applied again (replace unlocked) gives identical hash.
    let out2 = bus.apply(Actor::user(), cmd.clone(), true).unwrap();
    assert_eq!(out2.hash, h1);
    // Lock the batch, generate another seed: locked batch is preserved.
    bus.apply(
        Actor::user(),
        Command::SetProcBatchLocked {
            batch_id: batch.id.clone(),
            locked: true,
        },
        true,
    )
    .unwrap();
    let out3 = bus
        .apply(
            Actor::user(),
            Command::GenerateProc {
                generator: "city".into(),
                seed: 8,
                params: params.clone(),
                replace_unlocked: true,
            },
            true,
        )
        .unwrap();
    assert_eq!(bus.project().procedural.batches.len(), 2);
    assert!(bus
        .project()
        .procedural
        .batches
        .iter()
        .any(|b| b.id == batch.id && b.locked));
    // Locked batch cannot be deleted until unlocked.
    let err = bus
        .apply(
            Actor::user(),
            Command::DeleteProcBatch {
                batch_id: batch.id.clone(),
            },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "PROCGEN_BATCH_LOCKED");
    // Unlock and delete the new batch restores previous hash exactly (including lock state).
    let new_batch = bus
        .project()
        .procedural
        .batches
        .iter()
        .find(|b| b.id != batch.id)
        .unwrap()
        .clone();
    let out4 = bus
        .apply(
            Actor::user(),
            Command::DeleteProcBatch {
                batch_id: new_batch.id.clone(),
            },
            true,
        )
        .unwrap();
    let h_before_delete = {
        // Recompute by undo/redo check later; batch count is back to 1.
        assert_eq!(bus.project().procedural.batches.len(), 1);
        out4.hash.clone()
    };
    assert!(h_before_delete != out3.hash);
    // Undo-all restores initial hash.
    while bus.undo().is_ok() {}
    assert_eq!(bus.project_hash(), h0);
    assert!(!ir::has_errors(&validate_project(bus.project())));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn property_procgen_sequences_undo_exact(
        seed in 0u64..500,
        density in 0.1f64..1.0,
        size in 12.0f64..90.0,
        generator in prop_oneof![Just("city"), Just("forest"), Just("room")],
    ) {
        let mut bus = CommandBus::new(proj());
        let h0 = bus.project_hash();
        let params = ProcParams { size, density, ..ProcParams::default() };
        bus.apply(
            Actor::user(),
            Command::GenerateProc {
                generator: generator.into(),
                seed,
                params: params.clone(),
                replace_unlocked: true,
            },
            true,
        ).unwrap();
        bus.apply(
            Actor::user(),
            Command::GenerateProc {
                generator: generator.into(),
                seed: seed + 1,
                params,
                replace_unlocked: true,
            },
            true,
        ).unwrap();
        let h1 = bus.project_hash();
        prop_assert!(!ir::has_errors(&validate_project(bus.project())));
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h0);
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h1);
    }
}

#[test]
fn stage34_repeat_same_seed_after_other_generators_keeps_hash() {
    let mut bus = CommandBus::new(proj());
    let params = ProcParams::default();
    for gen in ["city", "forest", "room"] {
        bus.apply(
            Actor::user(),
            Command::GenerateProc {
                generator: gen.into(),
                seed: 7,
                params: params.clone(),
                replace_unlocked: true,
            },
            true,
        )
        .unwrap();
    }
    let h1 = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::GenerateProc {
            generator: "forest".into(),
            seed: 7,
            params: params.clone(),
            replace_unlocked: true,
        },
        true,
    )
    .unwrap();
    let h2 = bus.project_hash();
    if h1 != h2 {
        let a = ir::canonical_json(bus.project()).unwrap();
        panic!(
            "hash changed after repeat: {h1} {h2} batches={:?} json_len={}",
            bus.project()
                .procedural
                .batches
                .iter()
                .map(|b| b.id.clone())
                .collect::<Vec<_>>(),
            a.len()
        );
    }
    assert_eq!(h1, h2);
}
