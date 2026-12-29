use command_bus::{Actor, Command, CommandBus};
use ir::adventure::build_adventure_template;
use ir::localisation::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;
use std::collections::BTreeMap;

fn village() -> Project {
    let mut p = slice_project("proj-s35-bus", "زبان", "Localisation bus");
    let build = build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.adventure = build.adventure;
    p.behaviors.clear();
    p.template_origin = "adventure-village-v1".into();
    p
}

#[test]
fn stage35_translation_import_roundtrip_undo_and_unknown_key_rejection() {
    let mut bus = CommandBus::new(village());
    let h0 = bus.project_hash();
    let mut entries = export_translations(bus.project());
    entries
        .iter_mut()
        .find(|e| e.key == "strings.game.title")
        .unwrap()
        .fa = "سرزمین فانوس".into();
    entries
        .iter_mut()
        .find(|e| e.key.ends_with(".text") && e.key.starts_with("dialogue."))
        .unwrap()
        .fa = "سلام تازه از فایل ترجمه".into();
    let out = bus
        .apply(
            Actor::user(),
            Command::ImportTranslations {
                entries: entries.clone(),
            },
            true,
        )
        .unwrap();
    let h1 = out.hash.clone();
    assert_ne!(h0, h1);
    assert_eq!(bus.project().strings["fa"]["game.title"], "سرزمین فانوس");
    // Undo restores exact prior strings + adventure; redo returns imported state.
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), h0);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), h1);
    // Re-importing the same file is idempotent.
    let out2 = bus
        .apply(Actor::user(), Command::ImportTranslations { entries }, true)
        .unwrap();
    assert_eq!(out2.hash, h1);
    // Unknown key rejected with bilingual error and hash unchanged.
    let bad = vec![TranslationEntry {
        key: "dialogue.missing.text".into(),
        fa: "x".into(),
        en: "y".into(),
        source: "dialogue".into(),
    }];
    let err = bus
        .apply(
            Actor::user(),
            Command::ImportTranslations { entries: bad },
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, "LOC_IMPORT_INVALID");
    assert_eq!(bus.project_hash(), h1);
    // Save/load round-trip identity.
    let json = serde_json::to_string(bus.project()).unwrap();
    let loaded: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&loaded).unwrap(), json);
    assert_eq!(bus.project_hash(), CommandBus::new(loaded).project_hash());
    // Undo all returns initial hash.
    while bus.undo().is_ok() {}
    assert_eq!(bus.project_hash(), h0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn property_string_and_dialogue_edits_undo_exact(
        fa in "[a-z0-9 ]{1,20}",
        en in "[a-z0-9 ]{1,20}",
        line_idx in 0usize..8,
    ) {
        let mut bus = CommandBus::new(village());
        let h0 = bus.project_hash();
        let mut fa_map: BTreeMap<String, String> = bus.project().strings["fa"].clone();
        fa_map.insert("test.prop".into(), fa.clone());
        bus.apply(Actor::user(), Command::SetStrings { locale: "fa".into(), entries: fa_map }, true).unwrap();
        let mut en_map: BTreeMap<String, String> = bus.project().strings["en"].clone();
        en_map.insert("test.prop".into(), en.clone());
        bus.apply(Actor::user(), Command::SetStrings { locale: "en".into(), entries: en_map }, true).unwrap();
        let mut adv = bus.project().adventure.clone();
        let lines = &mut adv.dialogues[0].lines;
        let idx = line_idx % lines.len();
        lines[idx].text_en = format!("edited {en}");
        lines[idx].text_fa = format!("ویرایش {fa}");
        bus.apply(Actor::user(), Command::SetAdventureConfig { adventure: adv }, true).unwrap();
        let h1 = bus.project_hash();
        prop_assert!(h1 != h0);
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h0);
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h1.clone());
    }
}
