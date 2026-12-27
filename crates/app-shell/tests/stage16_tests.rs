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
fn sentences_catalogue_http_insert_edit_agent_and_errors() {
    let data = std::env::temp_dir().join(format!("triadia-s16-e2e-{}", std::process::id()));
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

    let (status, cat) = request(port, "GET", "/api/sentences/catalogue", None);
    assert_eq!(status, 200, "{cat}");
    let cj: serde_json::Value = serde_json::from_str(&cat).unwrap();
    assert!(cj["templates"].as_array().unwrap().len() >= 13);
    assert!(cj["templates"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["id"] == "collect_coin" && t["slots"].as_array().unwrap().len() == 2));

    let (status, search) = request(
        port,
        "GET",
        "/api/sentences/search?q=%D8%B3%D9%83%D9%87",
        None,
    );
    assert_eq!(status, 200, "{search}");
    let sj: serde_json::Value = serde_json::from_str(&search).unwrap();
    assert_eq!(sj["results"][0]["id"], "collect_coin");
    let (_, search2) = request(
        port,
        "GET",
        "/api/sentences/search?q=%D8%B5%D8%AF%D8%A7",
        None,
    );
    let s2: serde_json::Value = serde_json::from_str(&search2).unwrap();
    assert_eq!(s2["results"][0]["id"], "collect_with_sound");

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"جمله‌ها","nameEn":"Sentences test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, loaded) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let loaded: serde_json::Value = serde_json::from_str(&loaded).unwrap();
    let hash0 = loaded["hash"].as_str().unwrap().to_string();
    let first_node = loaded["project"]["scenes"][0]["nodes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let nodes_before = loaded["project"]["scenes"][0]["nodes"].clone();

    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/sentences/preview"),
        Some(&serde_json::json!({"templateId":"collect_coin","slots":{"who":first_node,"amount":10},"faDigits":true}).to_string()),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["sentenceFa"].as_str().unwrap().contains('۱'));
    assert!(pvj["sentenceEn"].as_str().unwrap().contains("10"));

    // Preview + commit InsertSentence via Command Bus.
    let insert = serde_json::json!({
        "type": "insertSentence",
        "templateId": "collect_coin",
        "slots": {"who": first_node, "amount": 10},
        "seed": "http-1"
    });
    let (_, cpv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&serde_json::json!({"commands":[insert]}).to_string()),
    );
    let cpvj: serde_json::Value = serde_json::from_str(&cpv).unwrap();
    assert!(cpvj["preview"]["diff"]["changed"].as_bool().unwrap());
    assert!(
        cpvj["preview"]["diff"]["humanEn"]
            .to_string()
            .contains("When the player reaches")
            || cpvj["preview"]["diff"]["humanEn"]
                .to_string()
                .contains("behavior")
    );
    let insert_body =
        serde_json::json!({"commands":[insert],"confirmed":true,"actor":{"kind":"user"}})
            .to_string();
    let (status, rb) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&insert_body),
    );
    assert_eq!(status, 200, "{rb}");
    let rbj: serde_json::Value = serde_json::from_str(&rb).unwrap();
    let hash1 = rbj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash1, hash0);
    assert_eq!(
        rbj["outcome"]["project"]["scenes"][0]["nodes"],
        nodes_before
    );
    let behaviors = rbj["outcome"]["project"]["behaviors"].as_array().unwrap();
    let added = behaviors
        .iter()
        .find(|b| {
            b["cardKind"] == "collectible"
                && b["cards"].as_array().map(|a| a.len() == 2).unwrap_or(false)
        })
        .unwrap();
    let bid = added["id"].as_str().unwrap().to_string();
    assert!(added["sentenceFa"].as_str().unwrap().contains('۱'));
    assert!(added["sentenceEn"].as_str().unwrap().contains("10"));
    assert_eq!(added["cards"][1]["params"]["value"], 10.0);

    // Project sentence analysis endpoint sees it back as template projection.
    let (status, an) = request(port, "GET", &format!("/api/projects/{id}/sentences"), None);
    assert_eq!(status, 200, "{an}");
    let anj: serde_json::Value = serde_json::from_str(&an).unwrap();
    let mine = anj["sentences"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["behaviorId"] == bid.as_str())
        .unwrap();
    assert_eq!(mine["matched"], true);
    assert_eq!(mine["templateId"], "collect_coin");
    assert_eq!(mine["slots"]["amount"], 10.0);
    assert_eq!(mine["slots"]["who"], first_node);

    // Card edit updates sentence in IR (bidirectional sync) and undo exact.
    let update_card = serde_json::json!({
        "commands": [{
            "type": "updateCard",
            "behaviorId": bid,
            "card": {"id":"c2","cardType":"collect_self","params":{"value":7.0},"enabled":true,"breakpoint":false}
        }],
        "confirmed": true,
        "actor": {"kind":"user"}
    }).to_string();
    let (status, uc) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&update_card),
    );
    assert_eq!(status, 200, "{uc}");
    let ucj: serde_json::Value = serde_json::from_str(&uc).unwrap();
    let uc_b = ucj["outcome"]["project"]["behaviors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == bid.as_str())
        .unwrap();
    assert!(uc_b["sentenceFa"].as_str().unwrap().contains('۷'));
    assert!(uc_b["sentenceEn"].as_str().unwrap().contains('7'));
    let (_, un) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un).unwrap()["hash"],
        hash1
    );

    // SetSentence replaces cards + text; undo exact.
    let set_sentence = serde_json::json!({
        "commands": [{
            "type": "setSentence",
            "behaviorId": bid,
            "templateId": "dialogue_intro",
            "slots": {"who": first_node, "message_fa": "سلام دنیا", "message_en": "Hello world", "seconds": 2.5}
        }],
        "confirmed": true,
        "actor": {"kind":"user"}
    }).to_string();
    let (status, ss) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&set_sentence),
    );
    assert_eq!(status, 200, "{ss}");
    let ssj: serde_json::Value = serde_json::from_str(&ss).unwrap();
    let ss_b = ssj["outcome"]["project"]["behaviors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == bid.as_str())
        .unwrap();
    assert_eq!(ss_b["cards"][0]["cardType"], "on_start");
    assert_eq!(ss_b["cards"][1]["cardType"], "show_dialogue");
    assert_eq!(ss_b["cards"][1]["params"]["text_fa"], "سلام دنیا");
    assert!(ss_b["sentenceFa"].as_str().unwrap().contains("سلام دنیا"));
    assert!(ss_b["sentenceEn"].as_str().unwrap().contains("Hello world"));
    let (_, un2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un2).unwrap()["hash"],
        hash1
    );

    // Invalid slot values are atomic bilingual errors.
    let bad_insert = serde_json::json!({
        "commands": [{"type":"insertSentence","templateId":"collect_coin","slots":{"who":first_node,"amount":99999},"seed":"bad"}],
        "confirmed": true,
        "actor": {"kind":"user"}
    }).to_string();
    let (status, bad) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&bad_insert),
    );
    assert_eq!(status, 400, "{bad}");
    assert!(bad.contains("SLOT_RANGE") && bad.contains("messageFa") && bad.contains("messageEn"));
    let (_, cur) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&cur).unwrap()["hash"],
        hash1
    );

    // Agent compose requires confirmation, audits, and undoes exactly.
    let agent_cmd = serde_json::json!({
        "commands": [{
            "type": "insertSentence", "templateId": "jump_pad",
            "slots": {"who": first_node, "power": 12}, "seed": "agent-1"
        }],
        "actor": {"kind": "agent", "tool": "sentences_compose", "tokenCost": 10}
    })
    .to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&agent_cmd),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(
        denied.contains("CONFIRMATION_REQUIRED")
            && denied.contains("messageFa")
            && denied.contains("messageEn")
    );
    let agent_ok = serde_json::json!({
        "commands": [{
            "type": "insertSentence", "templateId": "jump_pad",
            "slots": {"who": first_node, "power": 12}, "seed": "agent-1"
        }],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "sentences_compose", "tokenCost": 10}
    })
    .to_string();
    let (status, ok) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&agent_ok),
    );
    assert_eq!(status, 200, "{ok}");
    let okj: serde_json::Value = serde_json::from_str(&ok).unwrap();
    assert_eq!(okj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(okj["outcome"]["audit"]["tool"], "sentences_compose");
    assert_eq!(okj["outcome"]["audit"]["tokenCost"], 10);
    let (_, un3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un3).unwrap()["hash"],
        hash1
    );

    // Codegen includes sentence-built card stack mapping.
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
    assert!(cards.iter().any(|c| c["behaviorId"] == bid.as_str()));

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for tool in [
        "sentences_list_templates",
        "sentences_search",
        "sentences_compose",
    ] {
        assert!(ids.contains(&tool), "missing tool {tool}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
