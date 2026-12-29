use ir::pc::*;
use ir::types::{Preset, Project};
use ir::*;
use proptest::prelude::*;

#[test]
fn stage39_pc_targets_packages_renderer_saves_and_share_sheet() {
    let targets = pc_targets();
    assert_eq!(targets.len(), 3);
    let win = targets.iter().find(|t| t.id == "windows").unwrap();
    let lin = targets.iter().find(|t| t.id == "linux").unwrap();
    let mac = targets.iter().find(|t| t.id == "macos").unwrap();
    assert!(win.available && win.unsigned && win.artifact_ext == "exe");
    assert!(lin.available && lin.unsigned && lin.artifact_ext == "x86_64");
    assert!(!mac.available);
    assert!(mac.notes_en.contains("notarization"));
    let formats = pc_package_formats();
    assert_eq!(formats.len(), 2);
    assert_eq!(validate_pc_package_format(""), Some("folder"));
    assert_eq!(validate_pc_package_format("folder"), Some("folder"));
    assert_eq!(validate_pc_package_format("zip"), Some("zip"));
    assert_eq!(validate_pc_package_format("archive"), Some("zip"));
    assert_eq!(validate_pc_package_format("rar"), None);
    assert_eq!(
        pc_renderer_guidance(Preset::Weak).recommended_renderer,
        "gl_compatibility"
    );
    assert_eq!(
        pc_renderer_guidance(Preset::Balanced).recommended_renderer,
        "forward_plus"
    );
    assert_eq!(
        pc_renderer_guidance(Preset::Ultra).recommended_renderer,
        "forward_plus"
    );
    let saves = save_locations("My Game");
    assert_eq!(saves.len(), 3);
    assert!(saves[0].path_en.contains("%APPDATA%"));
    assert!(saves[1]
        .path_en
        .contains(".local/share/godot/app_userdata/My Game/saves"));
    assert!(saves[2].path_en.contains("Library/Application Support"));
    let files = vec![
        ("game.exe".to_string(), 1000u64, "a".repeat(64)),
        ("game.pck".to_string(), 2000u64, "b".repeat(64)),
    ];
    let fa = share_sheet_fa("Demo", "1.2.3", "windows", "zip", &files);
    let en = share_sheet_en("Demo", "1.2.3", "windows", "zip", &files);
    assert!(
        fa.contains("game.exe") && fa.contains("game.pck") && fa.contains("۱٫۲٫۳")
            || fa.contains("1.2.3")
    );
    assert!(
        en.contains("send the generated ZIP")
            && en.contains("game.pck")
            && en.contains("b".repeat(64).as_str())
    );
    let folder = share_sheet_en("Demo", "1.0.0", "linux", "folder", &files[..1]);
    assert!(folder.contains("zip the whole output folder"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn property_random_build_metadata_round_trips_into_share_and_build_info(
        name in "[a-zA-Z0-9 _-]{1,20}",
        version in "[0-9]{1,2}\\.[0-9]{1,2}\\.[0-9]{1,2}",
        target in prop_oneof![Just("windows"), Just("linux")],
        package in prop_oneof![Just("zip"), Just("folder")],
        files in prop::collection::vec(("[a-z]{1,8}\\.[a-z]{1,4}", 1u64..100000, "[0-9a-f]{64}"), 1..5),
    ) {
        let owned: Vec<(String, u64, String)> = files.iter().map(|(n, b, s)| (n.clone(), *b, s.clone())).collect();
        let fa = share_sheet_fa(&name, &version, target, package, &owned);
        let en = share_sheet_en(&name, &version, target, package, &owned);
        prop_assert!(en.contains(&name) && en.contains(&version) && en.contains(target));
        for (n, b, s) in &owned {
            prop_assert!(en.contains(n) && en.contains(&b.to_string()) && en.contains(s));
            prop_assert!(fa.contains(n));
        }
        let p: Project = slice_project("proj-s39", &name, &name);
        let guidance = pc_renderer_guidance(p.settings.preset);
        prop_assert!(!guidance.reason_en.is_empty());
    }
}
