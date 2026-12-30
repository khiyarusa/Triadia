use command_bus::{Actor, Command, CommandBus};
use ir::accessibility::*;
use ir::content_hash;
use ir::types::*;
use proptest::prelude::*;

fn project() -> Project {
    let mut p = ir::slice_project("proj-s48-bus", "دسترس‌پذیری", "Accessibility bus");
    p.settings.preset = Preset::Balanced;
    p
}
fn actor() -> Actor {
    Actor::user()
}

#[test]
fn stage48_accessibility_command_preview_diff_undo_redo_and_invalid() {
    let mut bus = CommandBus::new(project());
    let initial = content_hash(bus.project()).unwrap();
    let cfg = accessibility_presets()[2].5.clone(); // low_vision
    let cmd = Command::SetAccessibilityConfig {
        config: cfg.clone(),
    };
    let preview = bus.preview_transaction(std::slice::from_ref(&cmd)).unwrap();
    assert!(preview.diff.summary_en.contains("UI scale ×1.35"));
    assert!(preview.diff.summary_fa.contains("بزرگ‌نمایی رابط"));
    assert!(preview.confirmation.required);
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    let out = bus.apply_batch(actor(), vec![cmd], true, None).unwrap();
    assert!(out.diff.summary_en.contains("Subtitles"));
    assert_eq!(bus.project().accessibility, cfg);
    let h1 = content_hash(bus.project()).unwrap();
    bus.undo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
    bus.redo().unwrap();
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    // Invalid low contrast rejected, hash unchanged.
    let mut bad = cfg.clone();
    bad.ui_text = "#202020".into();
    bad.ui_background = "#252525".into();
    let err = bus
        .apply_batch(
            actor(),
            vec![Command::SetAccessibilityConfig { config: bad }],
            true,
            None,
        )
        .unwrap_err();
    assert_eq!(err.code, "A11Y_CONTRAST_LOW");
    assert_eq!(content_hash(bus.project()).unwrap(), h1);
    // Photosensitive preset changes motion/flash diff.
    let photo = accessibility_presets()[1].5.clone();
    let out = bus
        .apply_batch(
            actor(),
            vec![Command::SetAccessibilityConfig { config: photo }],
            true,
            None,
        )
        .unwrap();
    assert!(out.diff.summary_en.contains("reduced motion on"));
    while bus.undo().is_ok() {}
    assert_eq!(content_hash(bus.project()).unwrap(), initial);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn stage48_undo_all_after_accessibility_sequences_restores_hash(
        steps in prop::collection::vec(0u8..4, 1..7),
    ) {
        let mut bus = CommandBus::new(project());
        let initial = content_hash(bus.project()).unwrap();
        let presets = accessibility_presets();
        for step in steps {
            let cfg = presets[(step as usize) % presets.len()].5.clone();
            let _ = bus.apply_batch(actor(), vec![Command::SetAccessibilityConfig { config: cfg }], true, None);
        }
        while bus.undo().is_ok() {}
        prop_assert_eq!(content_hash(bus.project()).unwrap(), initial);
    }
}
