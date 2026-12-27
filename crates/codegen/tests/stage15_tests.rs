use codegen::generate_project;
use ir::cards::*;
use ir::types::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s15-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}
fn godot_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("TRIADIA_GODOT_BIN") {
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
        }
    }
    let home = std::env::var("HOME").ok()?;
    let p = PathBuf::from(home)
        .join(".cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}
fn read_tree(dir: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().and_then(|n| n.to_str()) == Some(".godot") {
                    continue;
                }
                walk(root, &p, out);
            } else if p.is_file() {
                out.insert(
                    p.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    fs::read(&p).unwrap(),
                );
            }
        }
    }
    walk(dir, dir, &mut out);
    out
}
fn card(id: &str, card_type: &str, params: &[(&str, serde_json::Value)]) -> CardDef {
    let mut merged = card_default_params(card_type);
    for (k, v) in params {
        merged.insert((*k).to_string(), v.clone());
    }
    CardDef {
        id: id.into(),
        card_type: card_type.into(),
        params: merged,
        enabled: true,
        breakpoint: false,
    }
}
fn card_slice() -> Project {
    let mut p = ir::slice_project("proj-cards-cg", "کارت‌ها", "Cards codegen");
    for b in p.behaviors.iter_mut() {
        if b.card_kind == "collectible" {
            b.cards = vec![
                card(
                    "t",
                    "on_area_enter",
                    &[("filter", serde_json::json!("player"))],
                ),
                card("c", "collect_self", &[("value", serde_json::json!(1))]),
                card("b", "add_score", &[("value", serde_json::json!(0))]),
            ];
            b.once = true;
        } else if b.card_kind == "goal_win" {
            b.cards = vec![
                card(
                    "t",
                    "on_area_enter",
                    &[("filter", serde_json::json!("player"))],
                ),
                card("a", "win_game", &[]),
            ];
            b.once = true;
            b.cards[1].breakpoint = true;
        }
    }
    p
}

#[test]
fn card_stack_codegen_is_deterministic_mapped_and_disabled_removes_code() {
    let dir = temp_dir("det");
    let project = card_slice();
    let (o1, o2) = (dir.join("a"), dir.join("b"));
    let r1 = generate_project(&project, None, &o1, None).unwrap();
    let r2 = generate_project(&project, None, &o2, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&o1), read_tree(&o2));
    assert!(r1.files.contains(&"scripts/card_stacks.gd".to_string()));
    let pg = fs::read_to_string(o1.join("project.godot")).unwrap();
    assert!(pg.contains("CardStacks=\"*res://scripts/card_stacks.gd\""));
    let script = fs::read_to_string(o1.join("scripts/card_stacks.gd")).unwrap();
    assert!(script.contains("add_to_group(\"collectible\")"));
    assert!(script.contains("add_to_group(\"goal\")"));
    assert!(script.contains("_card_add_score(1)"));
    assert!(script.contains("_card_win()"));
    assert!(script.contains("# CARD:"));
    assert!(script.contains("TRIADIA_CARD_BREAK:"));
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(o1.join("mapping.json")).unwrap()).unwrap();
    let cards = mapping["cards"].as_array().expect("cards mapping");
    assert_eq!(cards.len(), 11);
    for entry in cards {
        assert!(entry["sourceLine"].as_u64().is_some(), "{entry}");
        assert_eq!(
            entry["role"],
            if entry["order"] == 0 {
                "trigger"
            } else {
                "action"
            }
        );
    }
    // Legacy collectible/goal scripts must not be attached to card nodes.
    for (_, ent) in mapping["entities"].as_object().unwrap() {
        if ent["behaviors"].to_string().contains("collectible")
            || ent["behaviors"].to_string().contains("goal_win")
        {
            assert!(
                ent["script"].is_null(),
                "legacy script still attached: {ent}"
            );
        }
    }

    // Disabling one action card removes exactly its generated code.
    let mut disabled = project.clone();
    let star = disabled
        .behaviors
        .iter_mut()
        .find(|b| b.card_kind == "collectible")
        .unwrap();
    star.cards[1].enabled = false;
    let star_id = star.id.clone();
    let out_d = dir.join("disabled");
    generate_project(&disabled, None, &out_d, None).unwrap();
    let script_d = fs::read_to_string(out_d.join("scripts/card_stacks.gd")).unwrap();
    let enabled_lines: Vec<&str> = script.lines().collect();
    let disabled_lines: Vec<&str> = script_d.lines().collect();
    let marker = format!("# CARD:{}:c", star_id);
    assert!(enabled_lines.iter().any(|l| l.trim() == marker));
    assert!(!disabled_lines.iter().any(|l| l.trim() == marker));
    // Every line remaining in the disabled script still appears in order.
    let mut it = enabled_lines.iter();
    for line in &disabled_lines {
        assert!(
            it.any(|l| l == line),
            "disabled script added/changed a line: {line}"
        );
    }
    // Another collectible still has its generated action.
    assert!(disabled_lines
        .iter()
        .any(|l| l.contains("_card_add_score(1)")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rebuilt_slice_cards_win_headless_godot_playthrough() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 15");
        }
        return;
    };
    let dir = temp_dir("godot");
    let out = dir.join("godot");
    generate_project(&card_slice(), None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    let imp_text = format!(
        "{}{}",
        String::from_utf8_lossy(&imp.stdout),
        String::from_utf8_lossy(&imp.stderr)
    );
    assert!(imp.status.success(), "{imp_text}");
    let playthrough =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/godot-playthrough.gd");
    let run = Command::new(&godot)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--script")
        .arg(&playthrough)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(!text.contains("SCRIPT ERROR"), "{text}");
    assert!(text.contains("TRIADIA_PLAYTEST_SCORE:"), "{text}");
    assert!(text.contains("TRIADIA_PLAYTEST_WIN:"), "{text}");
    assert!(text.contains("TRIADIA_CARD_ACTION:"), "{text}");
    assert!(text.contains("TRIADIA_CARD_BREAK:"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
