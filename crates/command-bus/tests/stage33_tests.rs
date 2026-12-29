use command_bus::{Actor, Command, CommandBus};
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s33-bus", "دارایی", "Assets bus")
}

fn asset(n: usize) -> AssetRef {
    AssetRef {
        id: format!("asset-{n}"),
        hash: format!("{:064x}", n + 1),
        kind: AssetKind::Texture,
        path: format!("assets/{:064x}.png", n + 1),
        source_url: "https://opengameart.org/content/coin-drop".into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        author: "Vinrax".into(),
        retrieved_at: "2026-12-29".into(),
        original_name: format!("texture-{n}.png"),
        optimized_variants: vec![],
    }
}

#[test]
fn stage33_install_remove_returns_to_prior_hash_and_undo_all_restores() {
    let mut bus = CommandBus::new(proj());
    let h0 = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::InstallAsset { asset: asset(1) },
        true,
    )
    .unwrap();
    assert_eq!(bus.project().assets.len(), 1);
    let h1 = bus.project_hash();
    bus.apply(
        Actor::user(),
        Command::RemoveAsset {
            asset_id: "asset-1".into(),
        },
        true,
    )
    .unwrap();
    assert_eq!(
        bus.project_hash(),
        h0,
        "install then remove restores prior hash"
    );
    assert!(bus.project().assets.is_empty());
    // Undo restores the installed asset exactly, redo removes it again.
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), h1);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), h0);
    while bus.undo().is_ok() {}
    assert_eq!(bus.project_hash(), h0);
}

#[test]
fn stage33_save_load_round_trip_identity_with_assets() {
    let mut bus = CommandBus::new(proj());
    bus.apply(
        Actor::user(),
        Command::InstallAsset { asset: asset(7) },
        true,
    )
    .unwrap();
    let json = serde_json::to_string(bus.project()).unwrap();
    let loaded: Project = serde_json::from_str(&json).unwrap();
    let json2 = serde_json::to_string(&loaded).unwrap();
    assert_eq!(json, json2);
    assert_eq!(bus.project_hash(), CommandBus::new(loaded).project_hash());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn property_install_remove_sequences_undo_exact(n in 1usize..8) {
        let mut bus = CommandBus::new(proj());
        let h0 = bus.project_hash();
        for i in 0..n {
            bus.apply(Actor::user(), Command::InstallAsset { asset: asset(i) }, true).unwrap();
            if i % 2 == 0 {
                bus.apply(Actor::user(), Command::RemoveAsset { asset_id: format!("asset-{i}") }, true).unwrap();
            }
        }
        let h1 = bus.project_hash();
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h0);
        // Redo all returns to the same final hash (deterministic state).
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h1);
    }
}
