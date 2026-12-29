use codegen::generate_project;
use ir::adventure::build_adventure_template;
use ir::types::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s35-test-{tag}-{}-{}",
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
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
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
fn village() -> Project {
    let mut p = ir::slice_project("proj-s35-codegen", "زبان", "Localisation codegen");
    let build = build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
    p.scenes[0] = build.scene;
    p.state_ui = build.state_ui;
    p.adventure = build.adventure;
    p.behaviors.clear();
    p.template_origin = "adventure-village-v1".into();
    p.strings
        .get_mut("fa")
        .unwrap()
        .insert("test.key".into(), "سلام ۱۲۳".into());
    p.strings
        .get_mut("en")
        .unwrap()
        .insert("test.key".into(), "Hello 123".into());
    p
}

#[test]
fn stage35_codegen_compiles_dialogue_resources_and_mapping() {
    let dir = temp_dir("det");
    let project = village();
    assert!(!ir::has_errors(&ir::validate_project(&project)));
    let a = dir.join("a");
    let b = dir.join("b");
    let r1 = generate_project(&project, None, &a, None).unwrap();
    let r2 = generate_project(&project, None, &b, None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert!(r1.files.contains(&"scripts/dialogue_graph.gd".to_string()));
    for tree in &project.adventure.dialogues {
        let rel = format!(
            "dialogues/{}.tres",
            codegen::dialogue_resource::safe_dialogue_filename(&tree.id)
        );
        assert!(r1.files.contains(&rel), "missing {rel}");
        let text = fs::read_to_string(a.join(&rel)).unwrap();
        assert!(text.contains("TriadiaDialogueGraph"));
        assert!(text.contains(&tree.id));
        assert!(text.contains("locale_default = \"fa\""));
    }
    let mapping: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(a.join("mapping.json")).unwrap()).unwrap();
    assert_eq!(mapping["localisation"]["format"], "triadia-translations-v1");
    assert_eq!(mapping["localisation"]["defaultLocale"], "fa");
    assert_eq!(
        mapping["localisation"]["dialogueResources"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(mapping["localisation"]["missingTranslations"], 0);
    assert!(mapping["localisation"]["stringCountFa"].as_u64().unwrap() >= 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn stage35_headless_godot_loads_dialogue_resources_with_fa_en_and_conditions() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 35");
        }
        return;
    };
    let dir = temp_dir("godot");
    let project = village();
    let out = dir.join("godot");
    let report = generate_project(&project, None, &out, None).unwrap();
    let imp = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-import"))
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--import")
        .output()
        .unwrap();
    assert!(imp.status.success());
    let first_tree = &project.adventure.dialogues[0];
    let first_rel = format!(
        "dialogues/{}.tres",
        codegen::dialogue_resource::safe_dialogue_filename(&first_tree.id)
    );
    let script = format!(
        "extends SceneTree\nfunc _init() -> void:\n\tvar res = load(\"res://{}\")\n\tif res == null:\n\t\tprint(\"DIALOGUE_LOAD_FAIL\")\n\t\tquit(1)\n\t\treturn\n\tvar lines: Array = res.lines()\n\tvar fa := \"\"\n\tvar en := \"\"\n\tif lines.size() > 0:\n\t\tfa = str(lines[0].get(\"textFa\", \"\"))\n\t\ten = str(lines[0].get(\"textEn\", \"\"))\n\tprint(\"DIALOGUE_RESOURCE_OK:%s:%d:%d:%s:%s\" % [res.tree_id, res.line_count, lines.size(), res.locale_default, str(fa != \"\" and en != \"\")])\n\tquit(0)\n",
        first_rel
    );
    fs::write(out.join("test_dialogue_load.gd"), script).unwrap();
    let run = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("xdg-run"))
        .args([
            "--headless",
            "--path",
            out.to_str().unwrap(),
            "--script",
            "res://test_dialogue_load.gd",
        ])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(
        !text.contains("SCRIPT ERROR") && !text.contains("Parse Error"),
        "{text}"
    );
    assert!(text.contains("DIALOGUE_RESOURCE_OK:"), "{text}");
    assert!(text.contains(&first_tree.id), "{text}");
    assert!(text.contains(":fa:true"), "{text}");
    let _ = report;
    let _ = fs::remove_dir_all(&dir);
}
