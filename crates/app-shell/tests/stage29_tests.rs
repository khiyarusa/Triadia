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
fn coop_http_library_template_validate_save_agent_convert_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s29-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/coop/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "coop-showcase-v1");
    assert_eq!(lj["modes"].as_array().unwrap().len(), 2);
    assert_eq!(lj["devices"].as_array().unwrap().len(), 4);
    assert_eq!(lj["onlineMultiplayer"], false);
    assert_eq!(lj["budgets"]["weak"]["maxPlayers"], 2);
    assert_eq!(lj["budgets"]["weak"]["preferSharedCamera"], true);
    assert_eq!(lj["accessibility"]["colorblindMarkers"], true);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"دونفره","nameEn":"Co-op","template":"slice"}"#),
    );
    assert!(status == 200 || status == 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let pid = cj["project"]["id"].as_str().unwrap().to_string();
    let _ = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(r#"{"commands":[{"type":"setPreset","preset":"weak"}],"actor":{"kind":"user"}}"#),
    );
    let (_, before_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let before: serde_json::Value = serde_json::from_str(&before_raw).unwrap();
    let before_hash = before["hash"].as_str().unwrap().to_string();

    // Template preview + unconfirmed agent 409 + confirmed audited apply.
    let pv = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands/preview"),
        Some(r#"{"commands":[{"type":"applyCoopTemplate","variant":"platformer","seed":29}]}"#),
    );
    assert_eq!(pv.0, 200, "{}", pv.1);
    let un = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(
            r#"{"commands":[{"type":"applyCoopTemplate","variant":"platformer","seed":29}],"actor":{"kind":"agent","tool":"coop_apply_template","tokenCost":16}}"#,
        ),
    );
    assert_eq!(un.0, 409, "{}", un.1);
    let uj: serde_json::Value = serde_json::from_str(&un.1).unwrap();
    assert_eq!(uj["error"]["code"], "CONFIRMATION_REQUIRED");
    assert!(!uj["error"]["messageFa"].as_str().unwrap().is_empty());
    let (_, same_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let same: serde_json::Value = serde_json::from_str(&same_raw).unwrap();
    assert_eq!(same["hash"].as_str().unwrap(), before_hash);
    let ok = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(
            r#"{"commands":[{"type":"applyCoopTemplate","variant":"platformer","seed":29}],"confirmed":true,"actor":{"kind":"agent","tool":"coop_apply_template","tokenCost":16}}"#,
        ),
    );
    assert_eq!(ok.0, 200, "{}", ok.1);
    let oj: serde_json::Value = serde_json::from_str(&ok.1).unwrap();
    assert_eq!(oj["outcome"]["audit"]["tool"], "coop_apply_template");
    assert_eq!(oj["outcome"]["audit"]["tokenCost"], 16);
    let after_hash = oj["outcome"]["hash"].as_str().unwrap().to_string();
    assert_ne!(after_hash, before_hash);

    let (status, got) = request(port, "GET", &format!("/api/projects/{pid}/coop"), None);
    assert_eq!(status, 200, "{got}");
    let gj: serde_json::Value = serde_json::from_str(&got).unwrap();
    assert_eq!(gj["templateActive"], true);
    assert_eq!(gj["config"]["slots"].as_array().unwrap().len(), 2);
    assert_eq!(gj["config"]["slots"][0]["input"]["device"], "keyboard");
    assert_eq!(gj["config"]["slots"][1]["input"]["device"], "gamepad");
    assert_eq!(gj["config"]["mode"], "shared");
    assert_eq!(gj["stats"]["withinBudget"], true);
    assert_eq!(gj["report"]["valid"], true);
    assert_eq!(gj["report"]["dropoutPreservesRemaining"], true);
    assert_eq!(gj["issues"].as_array().unwrap().len(), 0);

    let (status, val) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/coop/validate"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{val}");
    let vj: serde_json::Value = serde_json::from_str(&val).unwrap();
    assert_eq!(vj["valid"], true);
    assert_eq!(vj["report"]["dropoutPreservesRemaining"], true);

    let (status, save) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/coop/save-roundtrip"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{save}");
    let sj: serde_json::Value = serde_json::from_str(&save).unwrap();
    assert_eq!(sj["ok"], true);
    assert_eq!(sj["format"], "triadia-coop-save-v1");
    assert_eq!(sj["players"], 2);
    assert_eq!(sj["corruptRejected"], true);

    // Agent edits camera/rules (unconfirmed 409, confirmed audit, undo exact).
    let mut next_cfg = gj["config"].clone();
    next_cfg["camera"]["sharedLeashRadius"] = serde_json::json!(11.0);
    next_cfg["rules"]["friendlyFire"] = serde_json::json!(true);
    next_cfg["slots"][1]["input"]["gamepadId"] = serde_json::json!(2);
    let edit = serde_json::json!({
        "commands": [{"type": "setCoopConfig", "coop": next_cfg}],
        "actor": {"kind": "agent", "tool": "coop_assign_devices", "tokenCost": 8}
    });
    let un2 = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&edit.to_string()),
    );
    assert_eq!(un2.0, 409, "{}", un2.1);
    let mut edit_ok = edit.clone();
    edit_ok["confirmed"] = serde_json::json!(true);
    let ok2 = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&edit_ok.to_string()),
    );
    assert_eq!(ok2.0, 200, "{}", ok2.1);
    let oj2: serde_json::Value = serde_json::from_str(&ok2.1).unwrap();
    assert_eq!(oj2["outcome"]["audit"]["tool"], "coop_assign_devices");
    assert_eq!(
        oj2["outcome"]["project"]["coop"]["camera"]["sharedLeashRadius"],
        11.0
    );
    assert_eq!(
        oj2["outcome"]["project"]["coop"]["slots"][1]["input"]["gamepadId"],
        2
    );
    let edited_hash = oj2["outcome"]["hash"].as_str().unwrap().to_string();
    let (_, undo) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    let uj: serde_json::Value = serde_json::from_str(&undo).unwrap();
    assert_eq!(uj["hash"].as_str().unwrap(), after_hash);

    // Convert slice scene to co-op via agent command, validate, undo.
    let (_, proj_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let _ = proj_raw;
    let conv_body = serde_json::json!({
        "commands": [{"type": "convertSceneToCoop", "mode": "split"}],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "coop_convert_scene", "tokenCost": 12}
    });
    // Undo first? template scene already has 2 players; converting again should still be fine and add another P2? skip on template; test invalid mode instead.
    let bad_body = serde_json::json!({
        "commands": [{"type": "convertSceneToCoop", "mode": "online"}],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "coop_convert_scene", "tokenCost": 12}
    });
    let bad = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&bad_body.to_string()),
    );
    assert!(bad.0 >= 400, "{}", bad.1);
    let bj: serde_json::Value = serde_json::from_str(&bad.1).unwrap();
    assert_eq!(bj["error"]["code"], "COOP_CONVERT");
    assert!(bj["error"]["messageFa"]
        .as_str()
        .unwrap()
        .contains("online"));
    let (_, still_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let still: serde_json::Value = serde_json::from_str(&still_raw).unwrap();
    assert_eq!(still["hash"].as_str().unwrap(), after_hash);

    // Convert on a fresh slice project to prove duplication + undo.
    let (_, created2) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"تبدیل","nameEn":"Convert","template":"slice"}"#),
    );
    let c2: serde_json::Value = serde_json::from_str(&created2).unwrap();
    let pid2 = c2["project"]["id"].as_str().unwrap().to_string();
    let (_, before2_raw) = request(port, "GET", &format!("/api/projects/{pid2}"), None);
    let before2: serde_json::Value = serde_json::from_str(&before2_raw).unwrap();
    let h2 = before2["hash"].as_str().unwrap().to_string();
    let conv = request(
        port,
        "POST",
        &format!("/api/projects/{pid2}/commands"),
        Some(&conv_body.to_string()),
    );
    assert_eq!(conv.0, 200, "{}", conv.1);
    let cj2: serde_json::Value = serde_json::from_str(&conv.1).unwrap();
    assert_eq!(
        cj2["outcome"]["project"]["coop"]["slots"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(cj2["outcome"]["audit"]["tool"], "coop_convert_scene");
    let chars = cj2["outcome"]["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["kind"] == "character")
        .count();
    assert_eq!(chars, 2);
    let (_, undo2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid2}/undo"),
        Some("{}"),
    );
    let uj2: serde_json::Value = serde_json::from_str(&undo2).unwrap();
    assert_eq!(uj2["hash"].as_str().unwrap(), h2);
    let _ = edited_hash;
    let _ = std::fs::remove_dir_all(&data);
}
