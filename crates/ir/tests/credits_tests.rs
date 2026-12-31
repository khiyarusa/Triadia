use ir::credits::*;
use ir::types::*;
use proptest::prelude::*;

fn asset(id: &str, licence: &str) -> AssetRef {
    AssetRef {
        id: id.into(),
        hash: "a".repeat(64),
        kind: AssetKind::Texture,
        path: format!("assets/{id}.png"),
        source_url: format!("https://example.org/{id}"),
        licence: licence.into(),
        licence_url: String::new(),
        author: "Artist".into(),
        retrieved_at: "2026-12-30".into(),
        original_name: format!("{id}.png"),
        optimized_variants: Vec::new(),
    }
}

#[test]
fn stage53_creator_corner_tools_credits_and_html_fa_en_rtl() {
    let c = creator_corner();
    assert_eq!(c["name"], "Amin");
    assert_eq!(c["product"], "Triadia");
    assert_eq!(c["tentativeName"], true);
    assert_eq!(c["links"].as_array().unwrap().len(), 0);
    assert!(c["linksNoteEn"].as_str().unwrap().contains("Amin approves"));
    let tools = tool_notices();
    assert!(tools
        .iter()
        .any(|t| t.name == "Godot Engine" && t.licence == "MIT"));
    assert!(tools
        .iter()
        .any(|t| t.name == "Vazirmatn" && t.licence == "OFL-1.1"));
    assert!(tools
        .iter()
        .any(|t| t.name == "Three.js" && t.licence == "MIT"));
    let mut p = ir::slice_project("proj-s53", "بازی من", "My game");
    // Empty assets still produce a complete report with tools.
    let r = build_credits_report(&p);
    assert!(r.ok);
    assert!(r.assets.is_empty());
    assert_eq!(r.creator, "Amin");
    let txt_fa = credits_text(&r, true);
    let txt_en = credits_text(&r, false);
    assert!(txt_fa.contains("اعتبارنامه") && txt_en.contains("Asset credits"));
    assert!(txt_en.contains("Godot Engine 4.8-stable (MIT)"));
    assert!(txt_en.contains("tentative name"));
    let html = credits_html(&r);
    assert!(html.contains("dir=\"rtl\" lang=\"fa\" data-credits-fa"));
    assert!(html.contains("dir=\"ltr\" lang=\"en\" data-credits-en"));
    assert!(html.contains("Triadia (tentative name)"));
    assert!(html.contains("Godot Engine"));
    // Assets with CC0 and CC-BY produce attribution obligation before export.
    p.assets.push(asset("wall", "CC0-1.0"));
    p.assets.push(asset("hero", "CC-BY-4.0"));
    let r = build_credits_report(&p);
    assert!(r.ok);
    assert_eq!(r.assets.len(), 2);
    assert_eq!(r.obligations_en.len(), 1);
    assert!(r.obligations_en[0].contains("hero") && r.obligations_en[0].contains("CC-BY-4.0"));
    assert!(r.obligations_fa[0].contains("پدیدآور"));
    let html = credits_html(&r);
    assert!(html.contains("hero"));
    assert!(html.contains("CC-BY-4.0"));
    // Missing licence / source / hash blocks export with clear fa/en.
    p.assets.push(asset("mystery", "unknown"));
    p.assets.last_mut().unwrap().source_url = String::new();
    let r = build_credits_report(&p);
    assert!(!r.ok);
    let err = validate_credits(&p).unwrap_err();
    assert_eq!(err.code, "CREDITS_MISSING_LICENCE");
    assert!(err.message_fa.contains("مجوز") && err.message_en.contains("licence"));
    // JSON roundtrip stable.
    let json = serde_json::to_string(&r).unwrap();
    let back: CreditsReport = serde_json::from_str(&json).unwrap();
    assert_eq!(back, r);
    let notices = third_party_notices();
    assert!(notices.contains("Godot Engine 4.8-stable — MIT"));
    assert!(notices.contains("Vazirmatn 33.003 — OFL-1.1"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn stage53_random_install_remove_report_equals_installed_set(
        ops in prop::collection::vec((0usize..8, any::<bool>()), 1..30),
    ) {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let mut p = ir::slice_project("proj-s53-p", "پ", "P");
        let mut installed = std::collections::BTreeSet::new();
        for (idx, add) in ops {
            let id = names[idx % names.len()];
            if add {
                if installed.insert(id.to_string()) {
                    p.assets.push(asset(id, "CC0-1.0"));
                }
            } else {
                installed.remove(id);
                p.assets.retain(|a| a.id != id);
            }
            let r = build_credits_report(&p);
            let got: std::collections::BTreeSet<String> = r.assets.iter().map(|a| a.id.clone()).collect();
            prop_assert_eq!(got.clone(), installed.clone());
            prop_assert!(r.ok);
        }
        let report: CreditsReport = build_credits_report(&p);
        prop_assert_eq!(report.assets.len(), p.assets.len());
    }

    #[test]
    fn stage53_report_diff_add_remove_exact(
        kept in prop::collection::vec(0usize..4, 0..4),
        added in prop::collection::vec(4usize..8, 0..4),
    ) {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let mut old = ir::slice_project("proj-s53-d", "پ", "P");
        let mut new = old.clone();
        for k in &kept { old.assets.push(asset(names[*k % 8], "CC0-1.0")); }
        new.assets = old.assets.clone();
        let mut added_ids = std::collections::BTreeSet::new();
        for a in &added {
            let id = names[*a % 8];
            if !new.assets.iter().any(|x| x.id == id) {
                new.assets.push(asset(id, "CC0-1.0"));
                added_ids.insert(id.to_string());
            }
        }
        let diff = credits_diff(&build_credits_report(&old), &build_credits_report(&new));
        let diff_added: std::collections::BTreeSet<String> = diff["added"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        prop_assert_eq!(diff_added, added_ids);
        prop_assert!(diff["removed"].as_array().unwrap().is_empty());
    }
}
