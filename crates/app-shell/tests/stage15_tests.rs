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
fn cards_library_http_cards_rebuild_agent_and_log_mapping() {
    let data = std::env::temp_dir().join(format!("triadia-s15-e2e-{}", std::process::id()));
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

    let (status, lib) = request(port, "GET", "/api/cards/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["schema"], "triadia-card-recipe-v1");
    assert_eq!(lj["recipes"].as_array().unwrap().len(), 10);
    assert!(lj["library"].as_array().unwrap().len() >= 30);

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"کارت‌ها","nameEn":"Cards test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, loaded) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let loaded: serde_json::Value = serde_json::from_str(&loaded).unwrap();
    let hash0 = loaded["hash"].as_str().unwrap().to_string();
    let nodes_before = loaded["project"]["scenes"][0]["nodes"].clone();
    let first_node = nodes_before[0]["id"].as_str().unwrap().to_string();
    let mut cmds = Vec::new();
    let mut first_star_behavior = String::new();
    for b in loaded["project"]["behaviors"].as_array().unwrap() {
        let kind = b["cardKind"].as_str().unwrap();
        if kind == "collectible" {
            let bid = b["id"].as_str().unwrap().to_string();
            if first_star_behavior.is_empty() {
                first_star_behavior = bid.clone();
            }
            cmds.push(serde_json::json!({
                "type": "setBehaviorCard",
                "behavior": {
                    "id": bid,
                    "targetNodeId": b["targetNodeId"],
                    "cardKind": "collectible",
                    "params": {},
                    "sentenceFa": b["sentenceFa"],
                    "sentenceEn": b["sentenceEn"],
                    "cards": [
                        {"id": "t", "cardType": "on_area_enter", "params": {"filter": "player", "radius": 1.0}, "enabled": true, "breakpoint": false},
                        {"id": "a", "cardType": "collect_self", "params": {"value": 1}, "enabled": true, "breakpoint": false}
                    ],
                    "enabled": true,
                    "once": true
                }
            }));
        } else if kind == "goal_win" {
            cmds.push(serde_json::json!({
                "type": "setBehaviorCard",
                "behavior": {
                    "id": b["id"],
                    "targetNodeId": b["targetNodeId"],
                    "cardKind": "goal_win",
                    "params": {},
                    "sentenceFa": b["sentenceFa"],
                    "sentenceEn": b["sentenceEn"],
                    "cards": [
                        {"id": "t", "cardType": "on_area_enter", "params": {"filter": "player", "radius": 1.0}, "enabled": true, "breakpoint": false},
                        {"id": "a", "cardType": "win_game", "params": {}, "enabled": true, "breakpoint": false}
                    ],
                    "enabled": true,
                    "once": true
                }
            }));
        }
    }
    let rebuild_body =
        serde_json::json!({"commands": cmds, "confirmed": true, "actor": {"kind": "user"}})
            .to_string();
    let (_, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&rebuild_body),
    );
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["humanEn"]
        .to_string()
        .contains("Card stack"));
    let (status, rb) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&rebuild_body),
    );
    assert_eq!(status, 200, "{rb}");
    let rbj: serde_json::Value = serde_json::from_str(&rb).unwrap();
    let rebuilt_hash = rbj["hash"].as_str().unwrap().to_string();
    assert_ne!(rebuilt_hash, hash0);
    assert_eq!(
        rbj["outcome"]["project"]["scenes"][0]["nodes"],
        nodes_before
    );
    assert_eq!(
        rbj["outcome"]["project"]["behaviors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["cards"].as_array().map(|a| a.len() == 2).unwrap_or(false))
            .count(),
        4
    );

    // Server-side validation endpoint: valid stack and detailed invalid stack.
    let (status, val) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/cards/validate"),
        Some(&serde_json::json!({"behaviorId": first_star_behavior}).to_string()),
    );
    assert_eq!(status, 200, "{val}");
    let vj: serde_json::Value = serde_json::from_str(&val).unwrap();
    assert_eq!(vj["valid"], true, "{val}");
    let bad = serde_json::json!({
        "behavior": {
            "id": "bad-1", "targetNodeId": first_node, "cardKind": "card_stack",
            "params": {}, "sentenceFa": "بد", "sentenceEn": "Bad",
            "cards": [
                {"id": "t", "cardType": "on_tick", "params": {"interval": 0}, "enabled": true},
                {"id": "a", "cardType": "spawn_entity", "params": {"entity": first_node}, "enabled": true}
            ]
        }
    });
    let (status, badv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/cards/validate"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 200, "{badv}");
    let bvj: serde_json::Value = serde_json::from_str(&badv).unwrap();
    assert_eq!(bvj["valid"], false);
    let codes: Vec<&str> = bvj["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"CARD_LOOP_RISK"), "{codes:?}");
    assert!(codes.contains(&"CARD_PER_FRAME_WARNING"), "{codes:?}");
    assert!(badv.contains("messageFa") && badv.contains("messageEn"));

    // Invalid HTTP card stack is rejected atomically with validation error.
    let (status, errb) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"addBehaviorCard","behavior":bad["behavior"]}],"confirmed":true}).to_string()),
    );
    assert_eq!(status, 422, "{errb}");
    assert!(errb.contains("CARD_LOOP_RISK") || errb.contains("VALIDATION_FAILED"));

    // Codegen maps cards to source lines and emits the CardStacks autoload.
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
    let mapping: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(gen_dir.join("mapping.json")).unwrap())
            .unwrap();
    let cards = mapping["cards"].as_array().expect("cards mapping");
    assert_eq!(cards.len(), 8);
    assert!(cards.iter().all(|c| c["sourceLine"].as_u64().is_some()));
    let pg = std::fs::read_to_string(gen_dir.join("project.godot")).unwrap();
    assert!(pg.contains("CardStacks=\"*res://scripts/card_stacks.gd\""));

    // Agent composite stack: preview Diff, unconfirmed 409, confirmed audit, undo exact.
    let composed = serde_json::json!({
        "id": "b-agent-compose", "targetNodeId": first_node, "cardKind": "card_stack",
        "params": {}, "sentenceFa": "معرفی بازیکن", "sentenceEn": "Player intro",
        "cards": [
            {"id": "t", "cardType": "on_start", "params": {}, "enabled": true, "breakpoint": false},
            {"id": "a", "cardType": "show_dialogue", "params": {"text_fa": "سلام", "text_en": "Hello", "seconds": 2.0}, "enabled": true, "breakpoint": false}
        ],
        "enabled": true
    });
    let compose_body = serde_json::json!({"commands":[{"type":"addBehaviorCard","behavior":composed}],"confirmed":true,"actor":{"kind":"agent","tool":"cards_compose_stack","tokenCost":16}}).to_string();
    let (_, cpv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(
            &serde_json::json!({"commands":[{"type":"addBehaviorCard","behavior":composed}]})
                .to_string(),
        ),
    );
    let cpvj: serde_json::Value = serde_json::from_str(&cpv).unwrap();
    assert!(
        cpvj["preview"]["diff"]["humanFa"]
            .to_string()
            .contains("دفتر")
            || cpvj["preview"]["diff"]["humanFa"]
                .to_string()
                .contains("کارت")
            || cpvj["preview"]["diff"]["humanFa"]
                .to_string()
                .contains("رفتار")
    );
    let unconfirmed = serde_json::json!({"commands":[{"type":"addBehaviorCard","behavior":composed}],"actor":{"kind":"agent","tool":"cards_compose_stack","tokenCost":16}}).to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&unconfirmed),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(
        denied.contains("CONFIRMATION_REQUIRED")
            && denied.contains("messageFa")
            && denied.contains("messageEn")
    );
    let (_, after_deny) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&after_deny).unwrap()["hash"],
        rebuilt_hash
    );
    let (status, cm) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&compose_body),
    );
    assert_eq!(status, 200, "{cm}");
    let cmj: serde_json::Value = serde_json::from_str(&cm).unwrap();
    assert_eq!(cmj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(cmj["outcome"]["audit"]["tool"], "cards_compose_stack");
    assert_eq!(cmj["outcome"]["audit"]["tokenCost"], 16);
    let (_, un) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un).unwrap()["hash"],
        rebuilt_hash
    );

    // Agent recipe insert requires confirmation and audited undo exact.
    let recipe_cmd = serde_json::json!({"commands":[{"type":"insertCardRecipe","recipeId":"jump_pad","targetNodeId":first_node,"seed":"http-1"}],"actor":{"kind":"agent","tool":"cards_insert_recipe","tokenCost":12}}).to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&recipe_cmd),
    );
    assert_eq!(status, 409, "{denied}");
    let recipe_ok = serde_json::json!({"commands":[{"type":"insertCardRecipe","recipeId":"jump_pad","targetNodeId":first_node,"seed":"http-1"}],"confirmed":true,"actor":{"kind":"agent","tool":"cards_insert_recipe","tokenCost":12}}).to_string();
    let (status, rr) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&recipe_ok),
    );
    assert_eq!(status, 200, "{rr}");
    let rrj: serde_json::Value = serde_json::from_str(&rr).unwrap();
    assert_eq!(rrj["outcome"]["audit"]["tool"], "cards_insert_recipe");
    assert!(rrj["outcome"]["project"]["behaviors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|b| b["cardKind"] == "card_stack"
            && b["cards"].as_array().map(|a| a.len() == 2).unwrap_or(false)));
    let (_, un2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un2).unwrap()["hash"],
        rebuilt_hash
    );

    // Agent remove stack confirmation and undo exact.
    let add_simple = serde_json::json!({"commands":[{"type":"addBehaviorCard","behavior":composed}],"confirmed":true,"actor":{"kind":"user"}}).to_string();
    let (_, added) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&add_simple),
    );
    let added_hash = serde_json::from_str::<serde_json::Value>(&added).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let rm = serde_json::json!({"commands":[{"type":"removeBehaviorCard","behaviorId":"b-agent-compose"}],"actor":{"kind":"agent","tool":"cards_remove_stack","tokenCost":6}}).to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&rm),
    );
    assert_eq!(status, 409, "{denied}");
    let rm_ok = serde_json::json!({"commands":[{"type":"removeBehaviorCard","behaviorId":"b-agent-compose"}],"confirmed":true,"actor":{"kind":"agent","tool":"cards_remove_stack","tokenCost":6}}).to_string();
    let (status, rmres) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&rm_ok),
    );
    assert_eq!(status, 200, "{rmres}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&rmres).unwrap()["outcome"]["audit"]["tool"],
        "cards_remove_stack"
    );
    let (_, un3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un3).unwrap()["hash"],
        added_hash
    );

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for tool in [
        "cards_list_library",
        "cards_validate_stack",
        "cards_insert_recipe",
        "cards_compose_stack",
        "cards_remove_stack",
    ] {
        assert!(ids.contains(&tool), "missing tool {tool}");
    }

    // Play log mapping: card runtime errors and breakpoints map to exact card ids.
    let mapping = serde_json::json!({
        "entities": {"star-1": {"nodePath": "Main/Star", "script": null}},
        "cards": [
            {"behaviorId": "b1", "cardId": "c1", "cardType": "collect_self", "targetNodeId": "star-1", "nodePath": "Main/Star", "sourceLine": 10},
            {"behaviorId": "b1", "cardId": "c2", "cardType": "show_dialogue", "targetNodeId": "star-1", "nodePath": "Main/Star", "sourceLine": 14}
        ]
    }).to_string();
    let lines = vec![
        "ERROR: TRIADIA_CARD_ERROR:b1:c1:missing node".to_string(),
        " at: res://scripts/card_stacks.gd:10".to_string(),
        "TRIADIA_CARD_BREAK:b1:c2".to_string(),
    ];
    let mapped = app_shell::play::map_log_lines(&lines, &mapping);
    assert_eq!(mapped[0].severity, "error");
    assert_eq!(mapped[0].behavior_id.as_deref(), Some("b1"));
    assert_eq!(mapped[0].card_id.as_deref(), Some("c1"));
    assert_eq!(mapped[0].card_type.as_deref(), Some("collect_self"));
    assert_eq!(mapped[0].entity_id.as_deref(), Some("star-1"));
    assert!(mapped[0].message_en.contains("c1") && mapped[0].message_fa.contains("c1"));
    assert_eq!(mapped[2].card_id.as_deref(), Some("c2"));
    assert!(mapped[2].message_en.contains("breakpoint"));

    let _ = std::fs::remove_dir_all(&data);
}
