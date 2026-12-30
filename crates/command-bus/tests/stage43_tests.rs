use command_bus::{Actor, Command, CommandBus};
use ir::code::*;
use ir::content_hash;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    ir::slice_project("proj-s43-bus", "کد", "Code bus")
}
fn code_cfg(source: &str) -> CodeConfig {
    CodeConfig {
        schema_version: CODE_SCHEMA_VERSION,
        modules: vec![CodeModule {
            id: "main".into(),
            name_fa: "کد اصلی".into(),
            name_en: "Main code".into(),
            language: CODE_LANGUAGE.into(),
            source: source.into(),
            enabled: true,
            history: vec![],
        }],
    }
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage43_code_command_preview_history_undo_redo_and_invalid_rejected() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let c1 = code_cfg("func on_start():\n    api_add_score(1)\n");
    let cmd1 = Command::SetCodeConfig { code: c1.clone() };
    let preview = bus
        .preview_transaction(std::slice::from_ref(&cmd1))
        .unwrap();
    assert!(preview.diff.summary_en.contains("code module"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.apply_batch(actor(), vec![cmd1], true, None).unwrap();
    assert_eq!(bus.project().code.modules[0].source, c1.modules[0].source);
    assert!(bus.project().code.modules[0].history.is_empty());
    let h1 = content_hash(bus.project()).unwrap();
    // Second version captures history and Diff includes line count.
    let c2 = code_cfg("func on_start():\n    api_add_score(2)\n    api_log(\"two\")\n");
    let out2 = bus
        .apply_batch(
            actor(),
            vec![Command::SetCodeConfig { code: c2.clone() }],
            true,
            None,
        )
        .unwrap();
    assert!(out2.diff.summary_en.contains("changed"));
    let m = &bus.project().code.modules[0];
    assert_eq!(m.history.len(), 1);
    assert!(m.history[0].source.contains("api_add_score(1)"));
    let h2 = content_hash(bus.project()).unwrap();
    assert_ne!(h2, h1);
    // Undo exact restores old source and empty history, redo exact restores new.
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    assert!(bus.project().code.modules[0].history.is_empty());
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h2);
    assert_eq!(bus.project().code.modules[0].history.len(), 1);
    // Invalid unsafe code rejected before mutation.
    let bad = code_cfg("func on_start():\n    FileAccess.open(\"x\")\n");
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetCodeConfig { code: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "CODE_BANNED_API");
    assert_eq!(content_hash(bus.project()).unwrap(), h2);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage43_undo_all_after_code_command_sequence_restores_hash(
        steps in prop::collection::vec((0u8..4, 1u8..12), 1..8),
    ) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let mut amount = 1u8;
        for (kind, delta) in steps {
            amount = amount.saturating_add(delta);
            let cfg = match kind {
                0 => code_cfg(&format!("func on_start():\n    api_add_score({amount})\n")),
                1 => code_cfg(&format!("func on_start():\n    api_add_score({amount})\n    api_log(\"x\")\n")),
                2 => CodeConfig {
                    schema_version: CODE_SCHEMA_VERSION,
                    modules: vec![
                        code_cfg(&format!("func on_start():\n    api_add_score({amount})\n")).modules[0].clone(),
                        CodeModule {
                            id: "helper".into(),
                            name_fa: "کمکی".into(),
                            name_en: "Helper".into(),
                            language: CODE_LANGUAGE.into(),
                            source: "func bump():\n    api_spawn(\"spark\")\n".into(),
                            enabled: true,
                            history: vec![],
                        },
                    ],
                },
                _ => CodeConfig::default(),
            };
            let _ = bus.apply_batch(actor(), vec![Command::SetCodeConfig { code: cfg }], true, None);
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
