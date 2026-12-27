use codegen::generate_project;
use ir::state_ui::*;
use ir::types::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s17-test-{tag}-{}-{}",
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
fn read_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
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

fn state_project() -> Project {
    let mut p = ir::slice_project("proj-s17", "وضعیت", "State UI");
    let player_id = p.scenes[0]
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Character)
        .unwrap()
        .id
        .clone();
    let ground_id = p.scenes[0].nodes[0].id.clone();
    p.state_ui.variables = vec![
        VariableDef {
            id: "v-coins".into(),
            name: "coins".into(),
            kind: "number".into(),
            default: json!(0),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: true,
        },
        VariableDef {
            id: "v-name".into(),
            name: "player_name".into(),
            kind: "text".into(),
            default: json!("Player"),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: false,
        },
        VariableDef {
            id: "v-mastered".into(),
            name: "mastered".into(),
            kind: "bool".into(),
            default: json!(false),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: false,
        },
    ];
    p.state_ui.hud.widgets = vec![
        HudWidget {
            id: "w-coins".into(),
            kind: "counter".into(),
            variable: "coins".into(),
            label_fa: "سکه‌ها".into(),
            label_en: "Coins".into(),
            anchor: "top_right".into(),
            x: -240.0,
            y: 16.0,
            width: 220.0,
            height: 44.0,
            color: "#ffd166".into(),
            max: 100.0,
            icon: "★".into(),
            visible: true,
        },
        HudWidget {
            id: "w-name".into(),
            kind: "text".into(),
            variable: "player_name".into(),
            label_fa: "بازیکن".into(),
            label_en: "Player".into(),
            anchor: "bottom_left".into(),
            x: 16.0,
            y: -72.0,
            width: 260.0,
            height: 40.0,
            color: "#ffffff".into(),
            max: 100.0,
            icon: String::new(),
            visible: true,
        },
        HudWidget {
            id: "w-bar".into(),
            kind: "bar".into(),
            variable: "coins".into(),
            label_fa: "پیشرفت".into(),
            label_en: "Progress".into(),
            anchor: "bottom_center".into(),
            x: -160.0,
            y: -80.0,
            width: 320.0,
            height: 46.0,
            color: "#4fb8ea".into(),
            max: 20.0,
            icon: String::new(),
            visible: true,
        },
        HudWidget {
            id: "w-map".into(),
            kind: "minimap_stub".into(),
            variable: String::new(),
            label_fa: "نقشهٔ کوچک".into(),
            label_en: "Minimap stub".into(),
            anchor: "top_left".into(),
            x: 16.0,
            y: 130.0,
            width: 140.0,
            height: 110.0,
            color: "#223344".into(),
            max: 100.0,
            icon: String::new(),
            visible: true,
        },
    ];
    let mut menus = default_menus();
    menus.show_main_on_start = false;
    p.state_ui.menus = menus;
    p.state_ui.save = SaveConfig {
        enabled: true,
        autosave: true,
        autosave_interval_secs: 30.0,
        slots: 3,
        saveable_entities: vec![player_id],
        format_version: 1,
    };
    // A card stack reacting to a variable change event.
    p.behaviors.push(BehaviorDef {
        id: "b-var-watch".into(),
        target_node_id: ground_id,
        card_kind: "card_stack".into(),
        params: BTreeMap::new(),
        sentence_fa: "وقتی متغیر coins به ۵ رسید، یک امتیاز اضافه شود".into(),
        sentence_en: "When coins reaches 5, add one score".into(),
        cards: vec![
            CardDef {
                id: "c1".into(),
                card_type: "on_variable_changed".into(),
                params: BTreeMap::from([
                    ("variable".into(), json!("coins")),
                    ("op".into(), json!("gte")),
                    ("value".into(), json!(5.0)),
                ]),
                enabled: true,
                breakpoint: false,
            },
            CardDef {
                id: "c2".into(),
                card_type: "add_score".into(),
                params: BTreeMap::from([("value".into(), json!(1.0))]),
                enabled: true,
                breakpoint: false,
            },
        ],
        enabled: true,
        once: false,
        cooldown_secs: 0.0,
        priority: 0,
    });
    p
}

#[test]
fn state_ui_codegen_generates_autoloads_and_is_deterministic() {
    let dir = temp_dir("det");
    let p = state_project();
    let issues = ir::validate_project(&p);
    assert!(!ir::has_errors(&issues), "{issues:#?}");
    let r1 = generate_project(&p, None, &dir.join("a"), None).unwrap();
    let r2 = generate_project(&p, None, &dir.join("b"), None).unwrap();
    assert_eq!(r1.generated_hash, r2.generated_hash);
    assert_eq!(read_tree(&dir.join("a")), read_tree(&dir.join("b")));
    for f in [
        "scripts/game_state.gd",
        "scripts/save_system.gd",
        "scripts/menu_system.gd",
        "scripts/hud.gd",
        "scripts/settings_menu.gd",
        "scripts/card_stacks.gd",
    ] {
        assert!(r1.files.contains(&f.to_string()), "missing {f}");
    }
    let pg = fs::read_to_string(dir.join("a/project.godot")).unwrap();
    for a in [
        "GameState=\"*res://scripts/game_state.gd\"",
        "SaveSystem=\"*res://scripts/save_system.gd\"",
        "MenuSystem=\"*res://scripts/menu_system.gd\"",
        "CardStacks=\"*res://scripts/card_stacks.gd\"",
        "SettingsMenu=\"*res://scripts/settings_menu.gd\"",
    ] {
        assert!(pg.contains(a), "missing autoload {a}");
    }
    let hud = fs::read_to_string(dir.join("a/scripts/hud.gd")).unwrap();
    assert!(hud.contains("_build_custom_widgets"));
    assert!(hud.contains("func set_score"));
    assert!(hud.contains("HudWidget_w_coins"));
    assert!(hud.contains("hud.minimapStub"));
    let save = fs::read_to_string(dir.join("a/scripts/save_system.gd")).unwrap();
    assert!(save.contains("SAVE_FORMAT: String = \"triadia-save-v1\""));
    assert!(save.contains("SAVE_DIR: String = \"user://saves\""));
    assert!(save.contains("SETTINGS_PATH: String = \"user://triadia_settings.json\""));
    assert!(save.contains("SAVE_CORRUPT"));
    assert!(save.contains("SAVE_TOO_NEW"));
    let settings = fs::read_to_string(dir.join("a/scripts/settings_menu.gd")).unwrap();
    assert!(settings.contains("SETTINGS_PATH: String = \"user://triadia_settings.json\""));
    assert!(settings.contains("DEFAULT_KEYBINDS"));
    assert!(settings.contains("func set_keybind"));
    assert!(settings.contains("func open_settings"));
    let menu = fs::read_to_string(dir.join("a/scripts/menu_system.gd")).unwrap();
    assert!(menu.contains("\"kind\": \"pause\""));
    assert!(menu.contains("\"kind\": \"win\""));
    assert!(menu.contains("\"kind\": \"game_over\""));
    assert!(menu.contains("func show_game_over"));
    let cards = fs::read_to_string(dir.join("a/scripts/card_stacks.gd")).unwrap();
    assert!(cards.contains("_on_var_changed_"));
    assert!(cards.contains("variable_changed.connect"));
    // Canonical roundtrip with state UI.
    let canonical = ir::canonical_json(&p).unwrap();
    let reparsed = ir::parse_project_bytes(canonical.as_bytes()).unwrap();
    assert_eq!(ir::canonical_json(&reparsed).unwrap(), canonical);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn generated_save_settings_menu_and_hud_work_in_headless_godot() {
    let Some(godot) = godot_binary() else {
        if std::env::var("TRIADIA_REQUIRE_GODOT").ok().as_deref() == Some("1") {
            panic!("Godot required for stage 17");
        }
        return;
    };
    let dir = temp_dir("godot");
    let out = dir.join("godot");
    generate_project(&state_project(), None, &out, None).unwrap();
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
    assert!(!imp_text.contains("SCRIPT ERROR"), "{imp_text}");
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/godot-save-test.gd");
    let user_home = dir.join("userdata");
    let run = Command::new(&godot)
        .env("XDG_DATA_HOME", &user_home)
        .args(["--headless", "--path"])
        .arg(&out)
        .arg("--script")
        .arg(&script)
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{text}");
    assert!(!text.contains("SCRIPT ERROR"), "{text}");
    assert!(
        text.contains("TRIADIA_SAVE_TEST_NODES:gs=true:ss=true:ms=true:sm=true"),
        "{text}"
    );
    assert!(
        text.contains(
            "TRIADIA_SAVE_ROUNDTRIP:ok=true/true:exact=true:coins=7.0:name=Amin:bool=true"
        ),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_SAVE_CORRUPT:ok=false:code=SAVE_CORRUPT"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_SAVE_NEWER:ok=false:code=SAVE_TOO_NEW"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_SAVE_MIGRATE:ok=true:coins=4.0"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_SETTINGS_PERSIST:exists=true:hasLanguage=true:hasKeybinds=true:survivesSaveDelete=true"), "{text}");
    assert!(text.contains("TRIADIA_HUD_WIDGETS:4"), "{text}");
    assert!(
        text.contains("TRIADIA_MENU_PAUSE:shown=true:treePaused=true"),
        "{text}"
    );
    assert!(
        text.contains("TRIADIA_MENU_RESUME:treePaused=false"),
        "{text}"
    );
    assert!(text.contains("TRIADIA_SAVE_TEST_DONE"), "{text}");
    // Menu open arg prints locale-aware menu marker and exits cleanly.
    let menu_run = Command::new(&godot)
        .env("XDG_DATA_HOME", dir.join("userdata-menu"))
        .args(["--headless", "--path"])
        .arg(&out)
        .args([
            "--language",
            "fa",
            "--quit-after",
            "3",
            "--",
            "--open-menu=pause",
        ])
        .output()
        .unwrap();
    let menu_text = format!(
        "{}{}",
        String::from_utf8_lossy(&menu_run.stdout),
        String::from_utf8_lossy(&menu_run.stderr)
    );
    assert!(menu_run.status.success(), "{menu_text}");
    assert!(!menu_text.contains("SCRIPT ERROR"), "{menu_text}");
    assert!(menu_text.contains("TRIADIA_MENU:pause:fa"), "{menu_text}");
    let _ = fs::remove_dir_all(&dir);
}
