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

fn enemy_node(id: &str, x: f64, z: f64) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "parentId": null,
        "name": "Test enemy",
        "transform": {"position": [x, 0.05, z], "rotationEulerDeg": [0, 0, 0], "scale": [1, 1, 1]},
        "kind": "enemy",
        "components": [
            {"type": "mesh", "shape": {"kind": "capsule", "radius": 0.4, "height": 1.7}},
            {"type": "collider", "shape": "capsule", "size": [0.8, 1.7, 0.8], "radius": 0.4, "height": 1.7, "trigger": false, "layer": "Enemy"}
        ],
        "visible": true,
        "locked": false,
        "tags": ["enemy"]
    })
}

#[test]
fn enemy_ai_http_commands_reachability_agent_and_codegen() {
    let data = std::env::temp_dir().join(format!("triadia-s18-e2e-{}", std::process::id()));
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

    let (status, lib) = request(port, "GET", "/api/ai/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["archetypes"].as_array().unwrap().len(), 4);
    assert_eq!(lj["alertStates"].as_array().unwrap().len(), 3);
    assert_eq!(lj["difficultyVariables"].as_array().unwrap().len(), 3);
    assert_eq!(lj["maxPerPreset"]["weak"], 12);
    assert!(lj["archetypes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["archetype"] == "ranged"));

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"دشمن‌ها","nameEn":"Enemy test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, loaded) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let loaded: serde_json::Value = serde_json::from_str(&loaded).unwrap();
    let hash0 = loaded["hash"].as_str().unwrap().to_string();
    let nodes_before = loaded["project"]["scenes"][0]["nodes"].clone();

    // Create enemy entity + brain in one transaction.
    let enemy1 = serde_json::json!({
        "id": "enemy-1", "nodeId": "enemy-1", "archetype": "patroller", "enabled": true,
        "speed": 2.0, "chaseSpeed": 3.6,
        "patrolPoints": [[-4.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
        "patrolLoop": true, "patrolWaitSecs": 1.0,
        "senses": {"sightRadius": 14.0, "sightConeDeg": 80.0, "hearingRadius": 6.0, "memorySecs": 4.0, "reactionSecs": 0.45},
        "difficulty": {"accuracy": 0.8, "damage": 10.0, "attackRange": 1.7, "attackCooldown": 1.4},
        "brain": ["patrol", "search"],
        "lodDistance": 35.0, "separationRadius": 1.4
    });
    let setup = vec![
        serde_json::json!({"type":"createNode","sceneId": loaded["project"]["scenes"][0]["id"],"node": enemy_node("enemy-1", 0.0, 0.0)}),
        serde_json::json!({"type":"addEnemyAgent","enemy": enemy1}),
    ];
    let (_, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&serde_json::json!({"commands":setup}).to_string()),
    );
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["changed"].as_bool().unwrap());
    assert!(pvj["preview"]["diff"]["summaryFa"]
        .as_str()
        .unwrap()
        .contains("دشمن"));
    assert!(pvj["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Enemy"));
    let (status, commit) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({"commands":setup,"confirmed":true,"actor":{"kind":"user"}})
                .to_string(),
        ),
    );
    assert_eq!(status, 200, "{commit}");
    let cmj: serde_json::Value = serde_json::from_str(&commit).unwrap();
    let hash1 = cmj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash1, hash0);
    assert_eq!(
        cmj["outcome"]["project"]["ai"]["enemies"][0]["id"],
        "enemy-1"
    );
    let nodes_after = cmj["outcome"]["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(
        nodes_after.len(),
        nodes_before.as_array().unwrap().len() + 1
    );
    // Existing scene nodes untouched.
    for old_node in nodes_before.as_array().unwrap() {
        let nid = old_node["id"].as_str().unwrap();
        assert!(nodes_after.iter().any(|n| n["id"] == nid));
    }

    // Rebake navmesh + stale detection after geometry moves.
    let (status, bake) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"rebakeNav"}],"confirmed":true,"actor":{"kind":"user"}}).to_string()),
    );
    assert_eq!(status, 200, "{bake}");
    let bj: serde_json::Value = serde_json::from_str(&bake).unwrap();
    let baked_sig = bj["outcome"]["project"]["ai"]["nav"]["bakedSignature"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!baked_sig.is_empty());
    let hash_baked = bj["hash"].as_str().unwrap().to_string();

    let (status, reach) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/ai/reachability"),
        Some(r#"{"sceneId": null}"#),
    );
    assert_eq!(status, 200, "{reach}");
    let rj: serde_json::Value = serde_json::from_str(&reach).unwrap();
    assert_eq!(rj["stale"], false, "{reach}");
    assert_eq!(rj["enemies"][0]["patrolPoints"][0]["onNavmesh"], true);
    assert!(rj["walkableCells"].as_u64().unwrap() > 100);
    assert!(rj["issues"].as_array().unwrap().is_empty(), "{reach}");

    // Move the ground: reachability reports stale bake with bilingual warning.
    let ground_id = nodes_before
        .as_array()
        .unwrap()
        .iter()
        .find(|n| {
            n["name"]
                .as_str()
                .map(|name| name == "Ground" || name.starts_with("Ground_"))
                .unwrap_or(false)
        })
        .unwrap_or_else(|| {
            nodes_before
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["kind"] == "platform")
                .unwrap()
        })["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut moved_node = enemy_node("tmp", 0.0, 0.0);
    let _ = &mut moved_node;
    let ground_before = nodes_before
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == ground_id)
        .cloned()
        .unwrap();
    let mut ground_after = ground_before.clone();
    ground_after["transform"]["position"][0] = serde_json::json!(0.25);
    let (status, moved) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setTransform","nodeId":ground_id,"transform":ground_after["transform"]}],"confirmed":true}).to_string()),
    );
    assert_eq!(status, 200, "{moved}");
    let moved_hash = serde_json::from_str::<serde_json::Value>(&moved).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, reach2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/ai/reachability"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{reach2}");
    let r2: serde_json::Value = serde_json::from_str(&reach2).unwrap();
    assert_eq!(r2["stale"], true, "{reach2}");
    assert!(r2["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "AI_NAV_STALE"));
    let stale_issue = r2["issues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["code"] == "AI_NAV_STALE")
        .unwrap();
    assert!(!stale_issue["messageFa"].as_str().unwrap().is_empty());
    assert!(!stale_issue["messageEn"].as_str().unwrap().is_empty());
    // Undo geometry move -> back to baked hash.
    let (_, u0) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u0).unwrap()["hash"],
        hash_baked
    );
    let _ = moved_hash;

    // Invalid off-navmesh patrol point rejected atomically with bilingual errors.
    let mut bad_enemy = enemy1.clone();
    bad_enemy["patrolPoints"] = serde_json::json!([[-4.0, 0.0, 0.0], [80.0, 0.0, 0.0]]);
    let (status, bad) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"updateEnemyAgent","enemy":bad_enemy}],"confirmed":true}).to_string()),
    );
    assert_eq!(status, 422, "{bad}");
    assert!(
        bad.contains("AI_PATROL_OFF_NAV") && bad.contains("messageFa") && bad.contains("messageEn")
    );
    let (_, cur) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&cur).unwrap()["hash"],
        hash_baked
    );

    // Agent path: unconfirmed 409 + confirmed audit + undo exact per action.
    let pre_hash = hash_baked.clone();
    let enemy2 = serde_json::json!({
        "id": "enemy-2", "nodeId": "enemy-2", "archetype": "chaser", "enabled": true,
        "speed": 2.4, "chaseSpeed": 4.2, "patrolPoints": [[2.0, 0.0, 2.0], [3.0, 0.0, 2.0]],
        "patrolLoop": true, "patrolWaitSecs": 1.0,
        "senses": {"sightRadius": 15.0, "sightConeDeg": 90.0, "hearingRadius": 8.0, "memorySecs": 5.0, "reactionSecs": 0.45},
        "difficulty": {"accuracy": 0.8, "damage": 10.0, "attackRange": 1.7, "attackCooldown": 1.4},
        "brain": ["patrol", "chase", "attack"], "lodDistance": 35.0, "separationRadius": 1.4
    });
    let place_cmds = vec![
        serde_json::json!({"type":"createNode","sceneId": loaded["project"]["scenes"][0]["id"],"node": enemy_node("enemy-2", 2.0, 2.0)}),
        serde_json::json!({"type":"addEnemyAgent","enemy": enemy2}),
    ];
    let un = serde_json::json!({"commands":place_cmds,"actor":{"kind":"agent","tool":"ai_place_enemy","tokenCost":10}}).to_string();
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
    let ok = serde_json::json!({"commands":place_cmds,"confirmed":true,"actor":{"kind":"agent","tool":"ai_place_enemy","tokenCost":10}}).to_string();
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok),
    );
    assert_eq!(status, 200, "{ap}");
    let apj: serde_json::Value = serde_json::from_str(&ap).unwrap();
    assert_eq!(apj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(apj["outcome"]["audit"]["tool"], "ai_place_enemy");
    assert_eq!(apj["outcome"]["audit"]["tokenCost"], 10);
    let (_, u1) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u1).unwrap()["hash"],
        pre_hash
    );

    // Agent tune senses on enemy-1.
    let mut tuned = enemy1.clone();
    tuned["senses"]["sightRadius"] = serde_json::json!(20.0);
    let un2 = serde_json::json!({"commands":[{"type":"updateEnemyAgent","enemy":tuned}],"actor":{"kind":"agent","tool":"ai_tune_senses","tokenCost":8}}).to_string();
    let (status, d2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un2),
    );
    assert_eq!(status, 409, "{d2}");
    let ok2 = serde_json::json!({"commands":[{"type":"updateEnemyAgent","enemy":tuned}],"confirmed":true,"actor":{"kind":"agent","tool":"ai_tune_senses","tokenCost":8}}).to_string();
    let (status, a2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok2),
    );
    assert_eq!(status, 200, "{a2}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&a2).unwrap()["outcome"]["audit"]["tool"],
        "ai_tune_senses"
    );
    let (_, u2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u2).unwrap()["hash"],
        pre_hash
    );

    // Agent configure nav (set config + rebake).
    let nav = loaded["project"]["ai"]["nav"].clone();
    let mut nav2 = nav.clone();
    nav2["agentRadius"] = serde_json::json!(0.55);
    let un3 = serde_json::json!({"commands":[{"type":"setNavConfig","nav":nav2},{"type":"rebakeNav"}],"actor":{"kind":"agent","tool":"ai_configure_nav","tokenCost":8}}).to_string();
    let (status, d3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un3),
    );
    assert_eq!(status, 409, "{d3}");
    let ok3 = serde_json::json!({"commands":[{"type":"setNavConfig","nav":nav2},{"type":"rebakeNav"}],"confirmed":true,"actor":{"kind":"agent","tool":"ai_configure_nav","tokenCost":8}}).to_string();
    let (status, a3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok3),
    );
    assert_eq!(status, 200, "{a3}");
    let a3j: serde_json::Value = serde_json::from_str(&a3).unwrap();
    assert_eq!(a3j["outcome"]["audit"]["tool"], "ai_configure_nav");
    assert_eq!(a3j["outcome"]["project"]["ai"]["nav"]["agentRadius"], 0.55);
    let (_, u3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u3).unwrap()["hash"],
        pre_hash
    );

    // Agent configure difficulty.
    let diff = serde_json::json!({"reactionSecs": 0.7, "accuracy": 0.65, "damageMultiplier": 1.4});
    let un4 = serde_json::json!({"commands":[{"type":"setAiDifficulty","difficulty":diff}],"actor":{"kind":"agent","tool":"ai_configure_difficulty","tokenCost":6}}).to_string();
    let (status, d4) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&un4),
    );
    assert_eq!(status, 409, "{d4}");
    let ok4 = serde_json::json!({"commands":[{"type":"setAiDifficulty","difficulty":diff}],"confirmed":true,"actor":{"kind":"agent","tool":"ai_configure_difficulty","tokenCost":6}}).to_string();
    let (status, a4) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ok4),
    );
    assert_eq!(status, 200, "{a4}");
    let a4j: serde_json::Value = serde_json::from_str(&a4).unwrap();
    assert_eq!(a4j["outcome"]["audit"]["tool"], "ai_configure_difficulty");
    assert_eq!(
        a4j["outcome"]["project"]["ai"]["difficulty"]["accuracy"],
        0.65
    );
    let (_, u4) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&u4).unwrap()["hash"],
        pre_hash
    );

    // History audit records each agent tool.
    let (_, hist) = request(port, "GET", &format!("/api/projects/{id}/history"), None);
    let hj: serde_json::Value = serde_json::from_str(&hist).unwrap();
    for tool in [
        "ai_place_enemy",
        "ai_tune_senses",
        "ai_configure_nav",
        "ai_configure_difficulty",
    ] {
        assert!(
            hj["audit"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["actorKind"] == "agent" && a["tool"] == tool),
            "missing audit for {tool}: {hist}"
        );
    }

    // GET /api/ai?debug=1 exposes deterministic grid + config + issues.
    let (status, aiget) = request(port, "GET", &format!("/api/projects/{id}/ai?debug=1"), None);
    assert_eq!(status, 200, "{aiget}");
    let agj: serde_json::Value = serde_json::from_str(&aiget).unwrap();
    assert_eq!(agj["config"]["enemies"][0]["id"], "enemy-1");
    assert_eq!(agj["grid"]["gridDebug"]["width"], 80);
    assert_eq!(agj["grid"]["walkableCells"], 6400);

    // Codegen emits NavBaker + enemy_ai scripts, enemy props and difficulty vars.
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
    assert!(files.iter().any(|f| f == "scripts/nav_baker.gd"));
    assert!(files.iter().any(|f| f == "scripts/enemy_ai.gd"));
    assert!(files.iter().any(|f| f == "scripts/game_state.gd"));
    assert!(files.iter().any(|f| f == "mapping.json"));
    let gen_dir = data
        .join("projects")
        .join(format!("{id}.triadia"))
        .join("generated")
        .join("godot");
    let pg = std::fs::read_to_string(gen_dir.join("project.godot")).unwrap();
    assert!(pg.contains("NavBaker=\"*res://scripts/nav_baker.gd\""));
    assert!(pg.contains("GameState=\"*res://scripts/game_state.gd\""));
    let mapping = std::fs::read_to_string(gen_dir.join("mapping.json")).unwrap();
    let mj: serde_json::Value = serde_json::from_str(&mapping).unwrap();
    assert_eq!(mj["ai"]["enemies"][0]["id"], "enemy-1");
    assert_eq!(mj["ai"]["bakedSignature"], mj["ai"]["navSignature"]);
    let gs_script = std::fs::read_to_string(gen_dir.join("scripts/game_state.gd")).unwrap();
    assert!(gs_script.contains("\"ai_reaction_time\""));
    assert!(gs_script.contains("\"ai_accuracy\""));
    assert!(gs_script.contains("\"ai_damage\""));
    let nav_script = std::fs::read_to_string(gen_dir.join("scripts/nav_baker.gd")).unwrap();
    assert!(nav_script.contains("NAV_TRIS"));
    assert!(nav_script.contains("add_faces"));
    assert!(nav_script.contains("TRIADIA_AI_SOAK"));
    assert!(nav_script.contains("--ai-demo="));
    let enemy_script = std::fs::read_to_string(gen_dir.join("scripts/enemy_ai.gd")).unwrap();
    assert!(enemy_script.contains("ai_reaction_time"));
    assert!(enemy_script.contains("apply_tuning"));
    assert!(enemy_script.contains("TRIADIA_AI_ANIM"));
    let _ = std::fs::remove_dir_all(&data);
}
