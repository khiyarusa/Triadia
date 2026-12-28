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
fn adventure_template_http_library_apply_agent_story_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s24-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/adventure/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "adventure-template-v1");
    assert_eq!(lj["icons"].as_array().unwrap().len(), 4);
    assert_eq!(lj["itemPresets"].as_array().unwrap().len(), 4);
    assert_eq!(lj["dialogueSpeeds"].as_array().unwrap().len(), 4);
    for icon in lj["icons"].as_array().unwrap() {
        assert!(icon["licence"].as_str().unwrap().contains("CC0"));
        assert_eq!(icon["hash"].as_str().unwrap().len(), 64);
    }

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"دهکده","nameEn":"Adventure test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    let cmds = r#"{"commands":[{"type":"applyAdventureTemplate","variant":"village","seed":24}]}"#;
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["summaryFa"]
        .as_str()
        .unwrap()
        .contains("ماجراجویی"));
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyAdventureTemplate","variant":"village","seed":24}],"actor":{"kind":"agent","tool":"adventure_build_village","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyAdventureTemplate","variant":"village","seed":24}],"confirmed":true,"actor":{"kind":"agent","tool":"adventure_build_village","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["tool"], "adventure_build_village");
    assert_eq!(
        aj["outcome"]["project"]["adventure"]["dialogues"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        aj["outcome"]["project"]["adventure"]["quests"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        aj["outcome"]["project"]["adventure"]["items"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert_eq!(
        aj["outcome"]["project"]["templateOrigin"],
        "adventure-village-v1"
    );

    let (status, av) = request(port, "GET", &format!("/api/projects/{id}/adventure"), None);
    assert_eq!(status, 200, "{av}");
    let avj: serde_json::Value = serde_json::from_str(&av).unwrap();
    assert_eq!(avj["dialogues"], 3);
    assert_eq!(avj["quests"], 1);
    assert_eq!(avj["items"], 4);
    assert_eq!(avj["npcs"], 3);
    assert_eq!(avj["story"]["valid"], true, "{avj}");
    assert_eq!(avj["missingTranslations"].as_array().unwrap().len(), 0);

    let (status, sv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/adventure/validate-story"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{sv}");
    let svj: serde_json::Value = serde_json::from_str(&sv).unwrap();
    assert_eq!(svj["story"]["valid"], true);
    assert_eq!(svj["story"]["questSimulations"][0]["completed"], true);
    assert_eq!(svj["story"]["questSimulations"][0]["stagesCompleted"], 3);

    // Draft dialogue + inventory edits as agent tool (confirmed), then update version.
    let mut cfg = avj["config"].clone();
    cfg["accessibility"]["textSpeedPreset"] = serde_json::json!("fast");
    cfg["accessibility"]["textSpeedCharsPerSec"] = serde_json::json!(66.0);
    cfg["inventory"]["layout"] = serde_json::json!("list");
    cfg["inventory"]["capacity"] = serde_json::json!(24);
    cfg["dialogues"][0]["lines"][0]["textFa"] = serde_json::json!("سلام تازه، مسافر دهکده!");
    cfg["templateVersion"] = serde_json::json!(0);
    let (status, denied_cfg) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({
                "commands": [{"type": "setAdventureConfig", "adventure": cfg}],
                "actor": {"kind": "agent", "tool": "adventure_draft_dialogue", "tokenCost": 12}
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 409, "{denied_cfg}");
    let (status, set) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({
                "commands": [{"type": "setAdventureConfig", "adventure": cfg}],
                "confirmed": true,
                "actor": {"kind": "agent", "tool": "adventure_draft_dialogue", "tokenCost": 12}
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 200, "{set}");
    let (status, upd) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"updateAdventureTemplate"}],"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{upd}");
    let uj: serde_json::Value = serde_json::from_str(&upd).unwrap();
    assert_eq!(uj["outcome"]["project"]["adventure"]["templateVersion"], 1);
    assert_eq!(
        uj["outcome"]["project"]["adventure"]["accessibility"]["textSpeedPreset"],
        "fast"
    );
    assert_eq!(
        uj["outcome"]["project"]["adventure"]["inventory"]["layout"],
        "list"
    );

    // Bad dialogue edit is rejected atomically with a bilingual message.
    let mut bad = uj["outcome"]["project"]["adventure"].clone();
    bad["dialogues"][0]["lines"][0]["choices"][0]["nextLineId"] = serde_json::json!("missing-line");
    let (status, bad_res) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({
                "commands": [{"type": "setAdventureConfig", "adventure": bad}],
                "actor": {"kind": "user"}
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 422, "{bad_res}");
    assert!(bad_res.contains("messageFa") && bad_res.contains("messageEn"));

    // Undo update, set config, apply template -> exact original hash.
    for _ in 0..2 {
        let (st, _) = request(
            port,
            "POST",
            &format!("/api/projects/{id}/undo"),
            Some("{}"),
        );
        assert_eq!(st, 200);
    }
    let (status, undone) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{undone}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&undone).unwrap()["hash"],
        before_hash
    );

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for t in [
        "adventure_build_village",
        "adventure_draft_dialogue",
        "adventure_build_quest",
        "adventure_create_items",
        "adventure_validate_story",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
