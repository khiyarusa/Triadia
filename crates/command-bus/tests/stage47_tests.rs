use command_bus::{Actor, Command, CommandBus};
use ir::content_hash;
use ir::profiles_saves::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s47-bus", "ذخیره", "Profiles bus");
    p.settings.preset = Preset::Balanced;
    p
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage47_profile_save_command_preview_diff_undo_redo_and_invalid() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let cfg = profile_save_preset("starter_offline").unwrap();
    let cmd = Command::SetProfileSaveConfig {
        config: cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview
        .diff
        .summary_en
        .contains("Profiles changed from 0 to 1"));
    assert!(preview.diff.summary_fa.contains("پروفایل"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    let out = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(out.diff.summary_en.contains("Achievements changed"));
    assert_eq!(bus.project().profile_save, cfg);
    let h1 = content_hash(bus.project()).unwrap();
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    // Invalid config rejected (duplicate achievement id / bad slots), hash unchanged.
    let mut bad = cfg.clone();
    bad.save.slots = 0;
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetProfileSaveConfig { config: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "SAVE_BAD_SLOTS");
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    let family = profile_save_preset("family_two_profiles").unwrap();
    let out = bus
        .apply_batch(
            actor(),
            vec![Command::SetProfileSaveConfig {
                config: family.clone(),
            }],
            true,
            None,
        )
        .unwrap();
    assert!(out.diff.summary_en.contains("Profiles changed from 1 to 2"));
    assert_eq!(bus.project().profile_save, family);
    while bus.undo().is_ok() {}
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage47_undo_all_after_profile_sequences_restores_hash(
        steps in prop::collection::vec(0u8..5, 1..7),
    ) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let presets = ["starter_offline", "family_two_profiles"];
        for step in steps {
            let id = presets[(step as usize) % presets.len()];
            if let Some(cfg) = profile_save_preset(id) {
                let _ = bus.apply_batch(actor(), vec![Command::SetProfileSaveConfig { config: cfg }], true, None);
            }
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
