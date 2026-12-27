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
fn combat_http_library_balance_commands_agent_and_codegen() {
    let data = std::env::temp_dir().join(format!("triadia-s19-e2e-{}", std::process::id()));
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

    let (status, lib) = request(port, "GET", "/api/combat/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["weaponPresets"].as_array().unwrap().len(), 4);
    assert_eq!(lj["weaponKinds"].as_array().unwrap().len(), 4);
    assert_eq!(lj["pickupKinds"].as_array().unwrap().len(), 3);
    assert_eq!(lj["starter"]["weapons"].as_array().unwrap().len(), 4);
    assert_eq!(lj["starter"]["defaultWeaponId"], "pistol");
    assert!(lj["formulaEn"].as_str().unwrap().contains("Hit damage"));
    assert!(lj["formulaFa"].as_str().unwrap().contains("آسیب"));

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"رزم","nameEn":"Combat test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, loaded) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let loaded: serde_json::Value = serde_json::from_str(&loaded).unwrap();
    let hash0 = loaded["hash"].as_str().unwrap().to_string();
    let scene_id = loaded["project"]["scenes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let nodes_before = loaded["project"]["scenes"][0]["nodes"].clone();
    let prop_id = nodes_before
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "prop")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Build a starter combat config with pickup/feedback changes.
    let mut combat = lj["starter"].clone();
    combat["health"]["maxHp"] = serde_json::json!(150.0);
    combat["health"]["armor"] = serde_json::json!(30.0);
    combat["health"]["regenPerSec"] = serde_json::json!(4.0);
    combat["health"]["respawnSecs"] = serde_json::json!(1.5);
    combat["feedback"]["intensity"] = serde_json::json!("reduced");
    combat["feedback"]["shakeEnabled"] = serde_json::json!(false);
    combat["death"]["lootDrops"] = serde_json::json!([{
        "id": "loot-ammo", "targetTag": "enemy", "pickupKind": "ammo", "amount": 15.0, "weaponId": "", "chance": 1.0
    }]);
    combat["pickups"] = serde_json::json!([{
        "id": "pk-health", "nodeId": prop_id, "kind": "health", "amount": 25.0, "weaponId": "", "respawnSecs": 4.0
    }]);
    combat["resistances"] = serde_json::json!([{
        "id": "res-fire", "targetTag": "enemy", "damageType": "fire", "multiplier": 0.5
    }]);
    let cfg_cmd = serde_json::json!({"type":"setCombatConfig","combat":combat});
    let (_, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&serde_json::json!({"commands":[cfg_cmd]}).to_string()),
    );
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["changed"].as_bool().unwrap());
    assert!(pvj["preview"]["diff"]["summaryFa"]
        .as_str()
        .unwrap()
        .contains("رزم"));
    assert!(pvj["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Combat"));
    let (status, commit) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({"commands":[cfg_cmd],"confirmed":true,"actor":{"kind":"user"}})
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
    assert_eq!(
        cmj["outcome"]["project"]["combat"]["health"]["maxHp"],
        150.0
    );
    assert_eq!(
        cmj["outcome"]["project"]["combat"]["weapons"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        cmj["outcome"]["project"]["combat"]["feedback"]["intensity"],
        "reduced"
    );

    // Invalid config rejected atomically with bilingual errors.
    let mut bad = combat.clone();
    bad["health"]["maxHp"] = serde_json::json!(0.0);
    bad["weapons"][0]["damageType"] = serde_json::json!("laser");
    let (status, err) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setCombatConfig","combat":bad}],"confirmed":true}).to_string()),
    );
    assert_eq!(status, 422, "{err}");
    assert!(
        err.contains("COMBAT_HEALTH_RANGE")
            && err.contains("COMBAT_WEAPON_DAMAGE_TYPE")
            && err.contains("messageFa")
            && err.contains("messageEn")
    );
    let (_, cur) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&cur).unwrap()["hash"],
        hash1
    );

    // Balance sheet endpoint matches Rust math and IR data.
    let (status, bal) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/combat/balance"),
        None,
    );
    assert_eq!(status, 200, "{bal}");
    let bj: serde_json::Value = serde_json::from_str(&bal).unwrap();
    assert_eq!(bj["balance"]["targets"][0]["id"], "player");
    assert_eq!(bj["balance"]["targets"][0]["hp"], 150.0);
    assert_eq!(bj["balance"]["targets"][0]["armor"], 30.0);
    let rows = bj["balance"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4 * 2); // 4 weapons × (player + standard)
    let pistol_std = rows
        .iter()
        .find(|r| r["weaponId"] == "pistol" && r["targetId"] == "standard")
        .unwrap();
    assert!((pistol_std["expectedHitDamage"].as_f64().unwrap() - 17.8).abs() < 1e-9);
    assert_eq!(pistol_std["hitsToKill"], 6);
    assert!((pistol_std["ttkSecs"].as_f64().unwrap() - 5.0 / 3.0).abs() < 1e-9);
    // Player target now has 150 hp + 30 armor = 180 pool; 180 / 17.8 = 10.11 -> 11 hits.
    let pistol_player = rows
        .iter()
        .find(|r| r["weaponId"] == "pistol" && r["targetId"] == "player")
        .unwrap();
    assert_eq!(pistol_player["hitsToKill"], 11);

    // Agent path: unconfirmed 409, confirmed audit, undo exact for each tool.
    let mut tuned_cfg = combat.clone();
    tuned_cfg["weapons"][0]["damage"] = serde_json::json!(22.0);
    let tune_cmd = serde_json::json!({"type":"setCombatConfig","combat":tuned_cfg});
    let un = serde_json::json!({"commands":[tune_cmd],"actor":{"kind":"agent","tool":"combat_tune_weapon","tokenCost":8}}).to_string();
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
    let ok = serde_json::json!({"commands":[tune_cmd],"confirmed":true,"actor":{"kind":"agent","tool":"combat_tune_weapon","tokenCost":8}}).to_string();
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok),
    );
    assert_eq!(status, 200, "{ap}");
    let apj: serde_json::Value = serde_json::from_str(&ap).unwrap();
    assert_eq!(apj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(apj["outcome"]["audit"]["tool"], "combat_tune_weapon");
    assert_eq!(apj["outcome"]["audit"]["tokenCost"], 8);
    assert_eq!(
        apj["outcome"]["project"]["combat"]["weapons"][0]["damage"],
        22.0
    );
    let (_, u1) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u1).unwrap()["hash"],
        hash1
    );

    // Agent equip preset (keep config but add/change default to rifle).
    let mut fp = combat.clone();
    fp["defaultWeaponId"] = serde_json::json!("rifle");
    let fp_cmd = serde_json::json!({"type":"setCombatConfig","combat":fp});
    let un2 = serde_json::json!({"commands":[fp_cmd],"actor":{"kind":"agent","tool":"combat_equip_preset","tokenCost":10}}).to_string();
    let (status, d2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un2),
    );
    assert_eq!(status, 409, "{d2}");
    let ok2 = serde_json::json!({"commands":[fp_cmd],"confirmed":true,"actor":{"kind":"agent","tool":"combat_equip_preset","tokenCost":10}}).to_string();
    let (status, a2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok2),
    );
    assert_eq!(status, 200, "{a2}");
    let a2j: serde_json::Value = serde_json::from_str(&a2).unwrap();
    assert_eq!(a2j["outcome"]["audit"]["tool"], "combat_equip_preset");
    assert_eq!(
        a2j["outcome"]["project"]["combat"]["defaultWeaponId"],
        "rifle"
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

    // Agent configure health/feedback.
    let mut hf = combat.clone();
    hf["health"]["maxHp"] = serde_json::json!(200.0);
    hf["feedback"]["intensity"] = serde_json::json!("family");
    hf["feedback"]["damageNumbers"] = serde_json::json!(false);
    let hf_cmd = serde_json::json!({"type":"setCombatConfig","combat":hf});
    let un3 = serde_json::json!({"commands":[hf_cmd],"actor":{"kind":"agent","tool":"combat_configure_health_feedback","tokenCost":8}}).to_string();
    let (status, d3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un3),
    );
    assert_eq!(status, 409, "{d3}");
    let ok3 = serde_json::json!({"commands":[hf_cmd],"confirmed":true,"actor":{"kind":"agent","tool":"combat_configure_health_feedback","tokenCost":8}}).to_string();
    let (status, a3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok3),
    );
    assert_eq!(status, 200, "{a3}");
    let a3j: serde_json::Value = serde_json::from_str(&a3).unwrap();
    assert_eq!(
        a3j["outcome"]["audit"]["tool"],
        "combat_configure_health_feedback"
    );
    assert_eq!(
        a3j["outcome"]["project"]["combat"]["health"]["maxHp"],
        200.0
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

    // Read-only simulate DPS tool path + history audit.
    let (status, bal2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/combat/balance"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{bal2}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&bal2).unwrap()["hash"],
        hash1
    );
    let (_, hist) = request(port, "GET", &format!("/api/projects/{id}/history"), None);
    let hj: serde_json::Value = serde_json::from_str(&hist).unwrap();
    for tool in [
        "combat_tune_weapon",
        "combat_equip_preset",
        "combat_configure_health_feedback",
    ] {
        assert!(
            hj["audit"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["actorKind"] == "agent" && a["tool"] == tool),
            "missing audit for {tool}"
        );
    }

    // Codegen emits combat runtime, GameState defaults and mapping block.
    let (status, cg) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/codegen"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{cg}");
    let cgj: serde_json::Value = serde_json::from_str(&cg).unwrap();
    let files: Vec<String> = cgj["report"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap().to_string())
        .collect();
    assert!(files.iter().any(|f| f == "scripts/combat_runtime.gd"));
    assert!(files.iter().any(|f| f == "scripts/game_state.gd"));
    let gen_dir = data
        .join("projects")
        .join(format!("{id}.triadia"))
        .join("generated")
        .join("godot");
    let pg = std::fs::read_to_string(gen_dir.join("project.godot")).unwrap();
    assert!(pg.contains("Combat=\"*res://scripts/combat_runtime.gd\""));
    let gs_script = std::fs::read_to_string(gen_dir.join("scripts/game_state.gd")).unwrap();
    for var in [
        "player_health",
        "player_armor",
        "player_ammo",
        "player_reserve",
        "player_weapon",
        "player_dead",
    ] {
        assert!(gs_script.contains(&format!("\"{var}\"")), "{var}");
    }
    let runtime = std::fs::read_to_string(gen_dir.join("scripts/combat_runtime.gd")).unwrap();
    assert!(runtime.contains("TRIADIA_COMBAT_READY"));
    assert!(runtime.contains("FEEDBACK_INTENSITY: String = \"reduced\""));
    assert!(runtime.contains("SHAKE_ENABLED: bool = false"));
    assert!(!runtime.contains("\"plasma\""));
    assert!(runtime.contains("pk-health"));
    let mapping: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(gen_dir.join("mapping.json")).unwrap())
            .unwrap();
    assert_eq!(mapping["combat"]["defaultWeaponId"], "pistol");
    assert_eq!(mapping["combat"]["weapons"].as_array().unwrap().len(), 4);
    let _ = scene_id;
    let _ = std::fs::remove_dir_all(&data);
}
