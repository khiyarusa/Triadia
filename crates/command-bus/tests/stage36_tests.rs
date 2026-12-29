use command_bus::{Actor, Command, CommandBus};
use ir::touch::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn proj() -> Project {
    slice_project("proj-s36-bus", "لمسی", "Touch bus")
}

#[test]
fn stage36_set_touch_config_undo_redo_and_save_load_identity() {
    let mut bus = CommandBus::new(proj());
    let h0 = bus.project_hash();
    let cfg = build_touch_preset(bus.project(), "twin_stick", "portrait", false);
    let out = bus
        .apply(
            Actor::user(),
            Command::SetTouchConfig { touch: cfg.clone() },
            true,
        )
        .unwrap();
    let h1 = out.hash.clone();
    assert_eq!(bus.project().touch.preset, "twin_stick");
    assert!(bus.project().touch.controls.len() >= 3);
    bus.undo().unwrap();
    assert_eq!(bus.project_hash(), h0);
    bus.redo().unwrap();
    assert_eq!(bus.project_hash(), h1);
    let json = serde_json::to_string(bus.project()).unwrap();
    let loaded: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(serde_json::to_string(&loaded).unwrap(), json);
    assert_eq!(bus.project_hash(), CommandBus::new(loaded).project_hash());
    // Apply a second preset, then undo all restores initial hash.
    let cfg2 = build_touch_preset(bus.project(), "tap_to_move", "landscape", true);
    bus.apply(Actor::user(), Command::SetTouchConfig { touch: cfg2 }, true)
        .unwrap();
    while bus.undo().is_ok() {}
    assert_eq!(bus.project_hash(), h0);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn property_touch_layouts_undo_exact(
        preset in prop_oneof![Just("twin_stick"), Just("joystick_buttons"), Just("tap_to_move"), Just("swipe_camera")],
        orientation in prop_oneof![Just("auto"), Just("portrait"), Just("landscape")],
        left in any::<bool>(),
        margin in 0u32..80,
        scale in 0.7f64..1.6,
    ) {
        let mut bus = CommandBus::new(proj());
        let h0 = bus.project_hash();
        let mut cfg = build_touch_preset(bus.project(), preset, orientation, left);
        cfg.safe_margin_px = margin;
        cfg.control_scale = scale;
        let out = bus.apply(Actor::user(), Command::SetTouchConfig { touch: cfg }, true).unwrap();
        let h1 = out.hash.clone();
        prop_assert!(h1 != h0);
        while bus.undo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h0);
        while bus.redo().is_ok() {}
        prop_assert_eq!(bus.project_hash(), h1.clone());
    }
}
