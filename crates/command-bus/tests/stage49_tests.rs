use command_bus::{Actor, Command, CommandBus};
use ir::content_hash;
use ir::playtest_bots::*;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s49-bus", "ربات", "Bots bus");
    p.settings.preset = Preset::Weak;
    p
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage49_bot_config_command_preview_diff_undo_redo_and_invalid() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let cfg = bot_presets()[1].5.clone();
    let cmd = Command::SetBotConfig {
        config: cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview
        .diff
        .summary_en
        .contains("Bot runs changed from 0 to 4"));
    assert!(preview.diff.summary_fa.contains("اجراهای ربات"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    let out = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(out.diff.summary_en.contains("Bot runs changed"));
    assert_eq!(bus.project().bot, cfg);
    let h1 = content_hash(bus.project()).unwrap();
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    let mut bad = cfg.clone();
    bad.runs[0].kind = "cheater".into();
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetBotConfig { config: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "BOT_BAD_KIND");
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    let quick = bot_presets()[0].5.clone();
    let out = bus
        .apply_batch(
            actor(),
            vec![Command::SetBotConfig {
                config: quick.clone(),
            }],
            true,
            None,
        )
        .unwrap();
    assert!(out.diff.summary_en.contains("Bot runs changed from 4 to 2"));
    while bus.undo().is_ok() {}
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage49_undo_all_after_bot_sequences_restores_hash(steps in prop::collection::vec(0u8..4, 1..7)) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let presets = bot_presets();
        for step in steps {
            let cfg = presets[(step as usize) % presets.len()].5.clone();
            let _ = bus.apply_batch(actor(), vec![Command::SetBotConfig { config: cfg }], true, None);
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
