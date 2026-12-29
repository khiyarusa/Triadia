use ir::touch::*;
use ir::types::*;
use ir::*;
use proptest::prelude::*;

fn slice() -> Project {
    slice_project("proj-s36-ir", "لمسی", "Touch")
}

#[test]
fn stage36_presets_cover_actions_and_matrix_is_safe() {
    for preset in TOUCH_PRESETS {
        for orientation in TOUCH_ORIENTATIONS {
            let cfg = build_touch_preset(&slice(), preset, orientation, false);
            assert!(cfg.is_active(), "{preset}");
            assert!(cfg.controls.len() <= TOUCH_MAX_CONTROLS);
            let uncovered = uncovered_actions(&slice(), &cfg);
            assert!(uncovered.is_empty(), "{preset}: {uncovered:?}");
            for case in touch_matrix(&cfg) {
                assert!(case.safe_area_ok, "{preset} {} unsafe", case.id);
                assert!(!case.hud_overlap, "{preset} {} hud", case.id);
                assert!(case.min_size_px >= TOUCH_MIN_SIZE_PX, "{preset} tiny");
                assert!(
                    overlapping_controls(&cfg, case.width, case.height).is_empty(),
                    "{preset} overlaps at {}: {:?}",
                    case.id,
                    overlapping_controls(&cfg, case.width, case.height)
                );
            }
            let mut vp = slice();
            vp.touch = cfg.clone();
            let vi = validate_project(&vp);
            assert!(
                !ir::has_errors(&vi),
                "{preset} {orientation}: {:?}",
                vi.iter()
                    .filter(|i| i.severity == ir::IssueSeverity::Error)
                    .collect::<Vec<_>>()
            );
        }
    }
    let mut p = slice();
    p.touch = build_touch_preset(&p, "twin_stick", "auto", false);
    let conf_issues = validate_touch(&p);
    assert!(
        conf_issues
            .iter()
            .all(|i| i.severity != ir::IssueSeverity::Error
                && i.code != "TOUCH_SAFE_AREA"
                && i.code != "TOUCH_TINY"),
        "{:?}",
        conf_issues
    );
    // Leaving a gameplay action unmapped produces the keyboard-only warning.
    p.touch
        .controls
        .retain(|c| !c.actions.contains(&"jump".to_string()));
    assert!(validate_touch(&p)
        .iter()
        .any(|i| i.code == "TOUCH_KEYBOARD_ONLY"));
    // Left-handed mirror maps actions identically and still passes matrix.
    let mut left = build_touch_preset(&slice(), "joystick_buttons", "auto", true);
    assert!(left.left_handed);
    assert_eq!(
        covered_actions(&left),
        covered_actions(&build_touch_preset(
            &slice(),
            "joystick_buttons",
            "auto",
            false
        ))
    );
    // Clamp random layouts into safe area on all matrix viewports.
    left.controls[0].x = -0.5;
    left.controls[0].y = 2.0;
    clamp_controls(&mut left, 390.0, 844.0);
    let (inside, hud) = control_inside_safe(&left.controls[0], &left, 390.0, 844.0);
    assert!(inside && !hud);
}

#[test]
fn stage36_touch_state_releases_and_interrupts_without_stuck_actions() {
    let cfg = build_touch_preset(&slice(), "joystick_buttons", "auto", false);
    let mut state = TouchInputState::new();
    let btn = cfg.controls.iter().find(|c| c.kind == "button").unwrap();
    assert!(state.press(1, btn, &cfg));
    assert!(state.pressed_actions().contains(&btn.actions[0]));
    state.release(1);
    assert!(state.is_idle());
    // Multi-touch: releasing one pointer keeps the other action.
    let btn2 = cfg
        .controls
        .iter()
        .filter(|c| c.kind == "button")
        .nth(1)
        .unwrap();
    state.press(1, btn, &cfg);
    state.press(2, btn2, &cfg);
    state.release(1);
    assert!(!state.is_idle());
    state.cancel_control(&btn2.id);
    assert!(state.is_idle());
    // Interruption pauses and clears; resume must not resurrect input.
    state.press(3, btn, &cfg);
    state.interrupt();
    assert!(state.paused && state.is_idle());
    assert!(!state.press(4, btn, &cfg));
    state.resume();
    assert!(!state.paused && state.is_idle());
    assert!(state.press(5, btn, &cfg));
    state.cancel_all();
    assert!(state.is_idle());
}

#[test]
fn stage36_haptics_are_opt_in_per_control() {
    let mut cfg = build_touch_preset(&slice(), "joystick_buttons", "auto", false);
    let btn = cfg
        .controls
        .iter()
        .find(|c| c.kind == "button")
        .unwrap()
        .clone();
    let mut state = TouchInputState::new();
    state.press(1, &btn, &cfg);
    assert_eq!(state.haptic_events, 0);
    state.release(1);
    cfg.haptics = true;
    state.press(2, &btn, &cfg);
    assert_eq!(state.haptic_events, 1);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn property_random_layouts_clamp_safe_and_random_action_sets_covered(
        xs in prop::collection::vec((-0.5f64..1.5, -0.5f64..1.5, 48.0f64..180.0), 1..8),
        margin in 0u32..80,
        scale in 0.7f64..1.6,
        action_pick in prop::collection::vec(prop::sample::select(vec!["move_forward", "jump", "fire", "interact", "dash", "custom_skill", "restart"]), 0..5),
    ) {
        let mut p = slice();
        p.settings.input.clear();
        for a in &action_pick {
            p.settings.input.insert(a.to_string(), vec!["Key".into()]);
        }
        let preset = match xs.len() % 4 { 0 => "twin_stick", 1 => "joystick_buttons", 2 => "tap_to_move", _ => "swipe_camera" };
        let mut cfg = build_touch_preset(&p, preset, "auto", false);
        cfg.safe_margin_px = margin;
        cfg.control_scale = scale;
        for (i, c) in cfg.controls.iter_mut().enumerate() {
            if let Some((x, y, s)) = xs.get(i) {
                c.x = *x;
                c.y = *y;
                c.size = *s;
            }
        }
        prop_assert!(uncovered_actions(&p, &cfg).is_empty(), "preset {} must cover {:?}", preset, uncovered_actions(&p, &cfg));
        for (_, _, w, h) in TOUCH_MATRIX {
            let mut clone = cfg.clone();
            clamp_controls(&mut clone, w, h);
            for c in clone.controls.iter().filter(|c| c.visible) {
                let (inside, hud) = control_inside_safe(c, &clone, w, h);
                prop_assert!(inside, "control {} outside safe at {}x{}", c.id, w, h);
                prop_assert!(!hud, "control {} over HUD at {}x{}", c.id, w, h);
            }
        }
    }

    #[test]
    fn property_stuck_input_release_and_cancel_always_clear(
        ops in prop::collection::vec((0u8..4, any::<u64>(), 0usize..8), 1..20)
    ) {
        let cfg = build_touch_preset(&slice(), "joystick_buttons", "auto", false);
        let mut state = TouchInputState::new();
        for (op, pointer, ci) in ops {
            let c = &cfg.controls[ci % cfg.controls.len()];
            match op {
                0 => { state.press(pointer as i64 % 5, c, &cfg); }
                1 => { state.release(pointer as i64 % 5); }
                2 => { state.cancel_control(&c.id); }
                _ => { state.interrupt(); state.resume(); }
            }
        }
        state.release(0);
        state.cancel_all();
        prop_assert!(state.is_idle());
        state.interrupt();
        prop_assert!(state.is_idle() && state.paused);
        state.resume();
        prop_assert!(state.is_idle() && !state.paused);
    }
}
