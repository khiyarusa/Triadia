use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn free_port() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.local_addr().unwrap().port()
}
fn request(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let body = body.unwrap_or("");
    let req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(raw.len());
    let head = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, String::from_utf8_lossy(&raw[split..]).into_owned())
}

#[test]
fn state_ui_http_variables_hud_menus_save_agent_and_codegen() {
    let data = std::env::temp_dir().join(format!("triadia-s17-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let port = free_port();
    let child = Command::new(env!("CARGO_BIN_EXE_app-shell"))
        .args([
            "--data-dir",
            data.to_str().unwrap(),
            "--port",
            &port.to_string(),
        ])
        .env("TRIADIA_UI_DIR", "ui/dist")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let _guard = ChildGuard(child);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(100));
    }

    let (status, lib) = request(port, "GET", "/api/state/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["variableKinds"].as_array().unwrap().len(), 3);
    assert_eq!(lj["widgetKinds"].as_array().unwrap().len(), 4);
    assert_eq!(lj["anchors"].as_array().unwrap().len(), 6);
    assert_eq!(lj["defaultMenus"]["screens"].as_array().unwrap().len(), 5);
    assert!(lj["menuActions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a == "save_slot_1"));

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"وضعیت","nameEn":"State test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, loaded) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let loaded: serde_json::Value = serde_json::from_str(&loaded).unwrap();
    let hash0 = loaded["hash"].as_str().unwrap().to_string();
    let nodes_before = loaded["project"]["scenes"][0]["nodes"].clone();
    let player_id = nodes_before
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "character")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let var_cmd = |id: &str, name: &str| {
        serde_json::json!({
            "type": "addVariable",
            "variable": {"id": id, "name": name, "kind": "number", "default": 5, "scope": "global", "saveable": true, "watched": true}
        })
    };
    let widgets = serde_json::json!({"widgets": [
        {"id":"w-coins","kind":"counter","variable":"coins","labelFa":"سکه","labelEn":"Coins","anchor":"top_right","x":-200,"y":16,"width":180,"height":44,"color":"#ffd166","max":100,"icon":"★","visible":true},
        {"id":"w-bar","kind":"bar","variable":"coins","labelFa":"پیشرفت","labelEn":"Progress","anchor":"bottom_center","x":-150,"y":-70,"width":300,"height":44,"color":"#4fb8ea","max":20,"icon":"","visible":true},
        {"id":"w-map","kind":"minimap_stub","variable":"","labelFa":"نقشه","labelEn":"Minimap stub","anchor":"top_left","x":16,"y":120,"width":130,"height":100,"color":"#223344","max":100,"icon":"","visible":true}
    ]});
    let menus = lj["defaultMenus"].clone();
    let save_cfg = serde_json::json!({"enabled":true,"autosave":true,"autosaveIntervalSecs":30,"slots":3,"saveableEntities":[player_id],"formatVersion":1});
    let cmds = vec![
        var_cmd("v-coins", "coins"),
        var_cmd("v-name", "player_name"),
        serde_json::json!({"type":"updateVariable","variable":{"id":"v-name","name":"player_name","kind":"text","default":"Amin","scope":"global","saveable":true,"watched":false}}),
        serde_json::json!({"type":"setHudConfig","hud":widgets}),
        serde_json::json!({"type":"setMenus","menus":menus}),
        serde_json::json!({"type":"setSaveConfig","save":save_cfg}),
    ];
    let (_, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&serde_json::json!({"commands":cmds}).to_string()),
    );
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["changed"].as_bool().unwrap());
    let (status, commit) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({"commands":cmds,"confirmed":true,"actor":{"kind":"user"}})
                .to_string(),
        ),
    );
    assert_eq!(status, 200, "{commit}");
    let cmj: serde_json::Value = serde_json::from_str(&commit).unwrap();
    let hash1 = cmj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash1, hash0);
    assert_eq!(
        cmj["outcome"]["project"]["scenes"][0]["nodes"],
        nodes_before
    );
    let p_state = &cmj["outcome"]["project"]["stateUi"];
    assert_eq!(p_state["variables"].as_array().unwrap().len(), 2);
    assert_eq!(p_state["hud"]["widgets"].as_array().unwrap().len(), 3);
    assert_eq!(p_state["menus"]["screens"].as_array().unwrap().len(), 5);
    assert_eq!(p_state["save"]["saveableEntities"][0], player_id);

    // Validation: bad variable name rejected atomically.
    let bad = serde_json::json!({"commands":[{"type":"addVariable","variable":{"id":"vbad","name":"1 bad","kind":"number","default":1,"scope":"global"}}],"confirmed":true});
    let (status, err) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 422, "{err}");
    assert!(
        err.contains("VARIABLE_NAME") && err.contains("messageFa") && err.contains("messageEn")
    );

    // Save round-trip endpoint in Rust/IR domain.
    let (status, rt) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/state/save-roundtrip"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{rt}");
    let rtj: serde_json::Value = serde_json::from_str(&rt).unwrap();
    assert_eq!(rtj["ok"], true, "{rt}");
    assert_eq!(rtj["equal"], true);
    assert_eq!(rtj["corruptRejected"], true);
    assert_eq!(rtj["newerRejected"], true);
    assert_eq!(rtj["variableCount"], 2);
    assert_eq!(rtj["entityCount"], 1);

    // Agent tools require confirmation, audit and undo exact.
    let agent_var = var_cmd("v-extra", "extra_var");
    let un = serde_json::json!({"commands":[agent_var],"actor":{"kind":"agent","tool":"state_create_variable","tokenCost":8}}).to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(
        denied.contains("CONFIRMATION_REQUIRED")
            && denied.contains("messageFa")
            && denied.contains("messageEn")
    );
    let ok = serde_json::json!({"commands":[agent_var],"confirmed":true,"actor":{"kind":"agent","tool":"state_create_variable","tokenCost":8}}).to_string();
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok),
    );
    assert_eq!(status, 200, "{ap}");
    let apj: serde_json::Value = serde_json::from_str(&ap).unwrap();
    assert_eq!(apj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(apj["outcome"]["audit"]["tool"], "state_create_variable");
    assert_eq!(apj["outcome"]["audit"]["tokenCost"], 8);
    let (_, un1) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un1).unwrap()["hash"],
        hash1
    );

    // Agent binds HUD widget via setHudConfig.
    let w2 = serde_json::json!({"widgets":[{"id":"w-text","kind":"text","variable":"player_name","labelFa":"بازیکن","labelEn":"Player","anchor":"bottom_left","x":16,"y":-70,"width":200,"height":40,"color":"#fff","max":100,"icon":"","visible":true}]});
    let un2 = serde_json::json!({"commands":[{"type":"setHudConfig","hud":w2}],"actor":{"kind":"agent","tool":"state_bind_hud_widget","tokenCost":10}}).to_string();
    let (status, d2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un2),
    );
    assert_eq!(status, 409, "{d2}");
    let ok2 = serde_json::json!({"commands":[{"type":"setHudConfig","hud":w2}],"confirmed":true,"actor":{"kind":"agent","tool":"state_bind_hud_widget","tokenCost":10}}).to_string();
    let (status, a2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok2),
    );
    assert_eq!(status, 200, "{a2}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&a2).unwrap()["outcome"]["audit"]["tool"],
        "state_bind_hud_widget"
    );
    let (_, u2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u2).unwrap()["hash"],
        hash1
    );

    // Agent builds menus via default menus.
    let menus_agent = lj["defaultMenus"].clone();
    let un3 = serde_json::json!({"commands":[{"type":"setMenus","menus":menus_agent}],"actor":{"kind":"agent","tool":"state_build_menus","tokenCost":12}}).to_string();
    let (status, d3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un3),
    );
    assert_eq!(status, 409, "{d3}");
    let ok3 = serde_json::json!({"commands":[{"type":"setMenus","menus":menus_agent}],"confirmed":true,"actor":{"kind":"agent","tool":"state_build_menus","tokenCost":12}}).to_string();
    let (status, a3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok3),
    );
    assert_eq!(status, 200, "{a3}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&a3).unwrap()["outcome"]["audit"]["tool"],
        "state_build_menus"
    );
    let (_, u3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u3).unwrap()["hash"],
        hash1
    );

    // Agent configures save.
    let save_agent = serde_json::json!({"enabled":true,"autosave":true,"autosaveIntervalSecs":20,"slots":4,"saveableEntities":[player_id],"formatVersion":1});
    let ok4 = serde_json::json!({"commands":[{"type":"setSaveConfig","save":save_agent}],"confirmed":true,"actor":{"kind":"agent","tool":"state_configure_save","tokenCost":8}}).to_string();
    let (status, a4) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok4),
    );
    assert_eq!(status, 200, "{a4}");
    let (_, u4) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u4).unwrap()["hash"],
        hash1
    );

    // User delete variable requires confirmation.
    let add_extra = serde_json::json!({"commands":[var_cmd("v-del", "delete_me")],"confirmed":true,"actor":{"kind":"user"}}).to_string();
    let (_, added) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&add_extra),
    );
    let h_added = serde_json::from_str::<serde_json::Value>(&added).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let rm_un = serde_json::json!({"commands":[{"type":"removeVariable","variableId":"v-del"}],"actor":{"kind":"user"}}).to_string();
    let (status, drm) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&rm_un),
    );
    assert_eq!(status, 409, "{drm}");
    let rm_ok = serde_json::json!({"commands":[{"type":"removeVariable","variableId":"v-del"}],"confirmed":true,"actor":{"kind":"user"}}).to_string();
    let (status, rmo) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&rm_ok),
    );
    assert_eq!(status, 200, "{rmo}");
    let (_, u5) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u5).unwrap()["hash"],
        h_added
    );
    let (_, u6) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u6).unwrap()["hash"],
        hash1
    );

    // Regenerate codegen with final configured project and inspect generated files.
    let (status, cg) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/codegen"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{cg}");
    let gen_dir = data
        .join("projects")
        .join(format!("{id}.triadia"))
        .join("generated/godot");
    for f in [
        "scripts/game_state.gd",
        "scripts/save_system.gd",
        "scripts/menu_system.gd",
    ] {
        assert!(gen_dir.join(f).exists(), "missing {f}");
    }
    let pg = std::fs::read_to_string(gen_dir.join("project.godot")).unwrap();
    for a in [
        "GameState=\"*res://scripts/game_state.gd\"",
        "SaveSystem=\"*res://scripts/save_system.gd\"",
        "MenuSystem=\"*res://scripts/menu_system.gd\"",
    ] {
        assert!(pg.contains(a), "missing autoload {a}");
    }
    let hud = std::fs::read_to_string(gen_dir.join("scripts/hud.gd")).unwrap();
    assert!(hud.contains("_build_custom_widgets"));
    assert!(hud.contains("HudWidget_w-coins") || hud.contains("HudWidget_w_coins"));

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for tool in [
        "state_create_variable",
        "state_bind_hud_widget",
        "state_build_menus",
        "state_configure_save",
        "state_test_save_roundtrip",
    ] {
        assert!(ids.contains(&tool), "missing tool {tool}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
