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
fn cutscene_http_library_template_agent_build_validate_sample_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s28-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/cutscene/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "cutscene-intro-v1");
    assert_eq!(lj["trackKinds"].as_array().unwrap().len(), 6);
    assert_eq!(lj["shotPresets"].as_array().unwrap().len(), 4);
    assert_eq!(lj["easings"].as_array().unwrap().len(), 5);
    assert_eq!(lj["budgets"]["weak"]["maxShotsPerCutscene"], 4);
    assert_eq!(lj["skipRules"]["watchAndSkipStateHashEqual"], true);
    assert_eq!(lj["parity"]["positionToleranceMeters"], 0.05);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"سینمایی","nameEn":"Cutscene","template":"slice"}"#),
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

    // Preview, then unconfirmed agent must be rejected atomically.
    let apply_cmd = r#"{"commands":[{"type":"applyCutsceneTemplate","variant":"intro","seed":28}],"actor":{"kind":"user"}}"#;
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands/preview"),
        Some(apply_cmd),
    );
    assert_eq!(status, 200, "{pv}");
    let agent_cmd = r#"{"commands":[{"type":"applyCutsceneTemplate","variant":"intro","seed":28}],"actor":{"kind":"agent","tool":"cutscene_apply_template","tokenCost":16}}"#;
    let (status, un) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(agent_cmd),
    );
    assert_eq!(status, 409, "{un}");
    let uj: serde_json::Value = serde_json::from_str(&un).unwrap();
    assert_eq!(uj["error"]["code"], "CONFIRMATION_REQUIRED");
    assert!(!uj["error"]["messageFa"].as_str().unwrap().is_empty());
    assert!(!uj["error"]["messageEn"].as_str().unwrap().is_empty());
    let (_, same_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let same: serde_json::Value = serde_json::from_str(&same_raw).unwrap();
    assert_eq!(same["hash"].as_str().unwrap(), before_hash);

    let confirmed = r#"{"commands":[{"type":"applyCutsceneTemplate","variant":"intro","seed":28}],"confirmed":true,"actor":{"kind":"agent","tool":"cutscene_apply_template","tokenCost":16}}"#;
    let (status, ok) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(confirmed),
    );
    assert_eq!(status, 200, "{ok}");
    let oj: serde_json::Value = serde_json::from_str(&ok).unwrap();
    assert_eq!(oj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(oj["outcome"]["audit"]["tool"], "cutscene_apply_template");
    assert_eq!(oj["outcome"]["audit"]["tokenCost"], 16);
    let after_hash = oj["outcome"]["hash"].as_str().unwrap().to_string();
    assert_ne!(after_hash, before_hash);

    let (status, got) = request(port, "GET", &format!("/api/projects/{pid}/cutscene"), None);
    assert_eq!(status, 200, "{got}");
    let gj: serde_json::Value = serde_json::from_str(&got).unwrap();
    assert_eq!(gj["templateActive"], true);
    assert_eq!(gj["config"]["cutscenes"].as_array().unwrap().len(), 1);
    assert_eq!(
        gj["config"]["cutscenes"][0]["shots"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(gj["stats"]["withinBudget"], true);
    assert_eq!(gj["report"]["valid"], true);
    assert_eq!(gj["issues"].as_array().unwrap().len(), 0);

    // Validate endpoint: valid, skip hash equal.
    let (status, val) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/cutscene/validate"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{val}");
    let vj: serde_json::Value = serde_json::from_str(&val).unwrap();
    assert_eq!(vj["valid"], true);
    assert_eq!(vj["report"]["cutscenes"][0]["skipHashEqual"], true);
    assert_eq!(
        vj["report"]["cutscenes"][0]["preload"]
            .as_array()
            .unwrap()
            .len(),
        8
    );

    // Sample endpoint returns deterministic camera + dialogue fa/en.
    let (status, sample) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/cutscene/sample"),
        Some(r#"{"time":2.0}"#),
    );
    assert_eq!(status, 200, "{sample}");
    let sj: serde_json::Value = serde_json::from_str(&sample).unwrap();
    assert_eq!(sj["sample"]["dialogue"]["speakerFa"], "راوی");
    assert_eq!(
        sj["sample"]["dialogue"]["textEn"],
        "The gate of light opens ahead; this is your first step."
    );
    assert_eq!(sj["sample"]["letterbox"], true);
    let pos1 = sj["sample"]["camera"]["position"].clone();
    let (_, sample2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/cutscene/sample"),
        Some(r#"{"time":2.0}"#),
    );
    let sj2: serde_json::Value = serde_json::from_str(&sample2).unwrap();
    assert_eq!(pos1, sj2["sample"]["camera"]["position"]);
    let (status, nf) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/cutscene/sample"),
        Some(r#"{"time":2.0,"cutsceneId":"missing"}"#),
    );
    assert_eq!(status, 404, "{nf}");
    let nfj: serde_json::Value = serde_json::from_str(&nf).unwrap();
    assert!(!nfj["error"]["messageFa"].as_str().unwrap().is_empty());
    assert!(!nfj["error"]["messageEn"].as_str().unwrap().is_empty());

    // Invalid actor in description: bilingual error, project hash unchanged.
    let (_, scene_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let proj: serde_json::Value = serde_json::from_str(&scene_raw).unwrap();
    let hero = proj["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["tags"].as_array().unwrap().iter().any(|t| t == "hero"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let bad_body = serde_json::json!({
        "commands": [{"type": "buildCutsceneFromDescription", "description": "orbit around @ghost-actor", "seed": 4}],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "cutscene_build_shots", "tokenCost": 14}
    });
    let (status, bad) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&bad_body.to_string()),
    );
    assert!(status >= 400, "{bad}");
    let bj: serde_json::Value = serde_json::from_str(&bad).unwrap();
    assert_eq!(bj["error"]["code"], "CUTSCENE_ACTOR");
    assert!(bj["error"]["messageFa"]
        .as_str()
        .unwrap()
        .contains("ghost-actor"));
    let (_, unchanged_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let unchanged: serde_json::Value = serde_json::from_str(&unchanged_raw).unwrap();
    assert_eq!(unchanged["hash"].as_str().unwrap(), after_hash);

    // Build shot list from description through the agent tool (confirmed).
    let good_body = serde_json::json!({
        "commands": [{"type": "buildCutsceneFromDescription", "description": format!("dolly in, orbit around @{hero}, crane up"), "seed": 9}],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "cutscene_build_shots", "tokenCost": 14}
    });
    let (status, built) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&good_body.to_string()),
    );
    assert_eq!(status, 200, "{built}");
    let bj: serde_json::Value = serde_json::from_str(&built).unwrap();
    assert_eq!(bj["outcome"]["audit"]["tool"], "cutscene_build_shots");
    assert_eq!(bj["outcome"]["audit"]["tokenCost"], 14);
    let built_hash = bj["outcome"]["hash"].as_str().unwrap().to_string();
    let (status, val2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/cutscene/validate"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{val2}");
    let vj2: serde_json::Value = serde_json::from_str(&val2).unwrap();
    assert_eq!(vj2["valid"], true);
    assert_eq!(vj2["report"]["cutscenes"].as_array().unwrap().len(), 2);

    // Place camera + accessibility config edit via agent tool (confirmed) and undo.
    let (_, got2) = request(port, "GET", &format!("/api/projects/{pid}/cutscene"), None);
    let gj2: serde_json::Value = serde_json::from_str(&got2).unwrap();
    let mut next_cfg = gj2["config"].clone();
    next_cfg["accessibility"]["subtitleSize"] = serde_json::json!(1.3);
    next_cfg["accessibility"]["letterbox"] = serde_json::json!(false);
    next_cfg["accessibility"]["motionSickness"]["enabled"] = serde_json::json!(true);
    let edit_body = serde_json::json!({
        "commands": [{"type": "setCutsceneConfig", "cutscene": next_cfg}],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "cutscene_tune_accessibility", "tokenCost": 6}
    });
    let (status, edited) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&edit_body.to_string()),
    );
    assert_eq!(status, 200, "{edited}");
    let ej: serde_json::Value = serde_json::from_str(&edited).unwrap();
    assert_eq!(
        ej["outcome"]["audit"]["tool"],
        "cutscene_tune_accessibility"
    );
    let (_, got3) = request(port, "GET", &format!("/api/projects/{pid}/cutscene"), None);
    let gj3: serde_json::Value = serde_json::from_str(&got3).unwrap();
    assert_eq!(gj3["config"]["accessibility"]["subtitleSize"], 1.3);
    assert_eq!(gj3["config"]["accessibility"]["letterbox"], false);
    assert_eq!(
        gj3["config"]["accessibility"]["motionSickness"]["enabled"],
        true
    );
    // Undo exact pre-edit hash, then undo build, then undo template.
    let (status, u1) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{u1}");
    let u1j: serde_json::Value = serde_json::from_str(&u1).unwrap();
    assert_eq!(u1j["hash"].as_str().unwrap(), built_hash);
    let (_, u2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    let u2j: serde_json::Value = serde_json::from_str(&u2).unwrap();
    assert_eq!(u2j["hash"].as_str().unwrap(), after_hash);
    let (_, u3) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    let u3j: serde_json::Value = serde_json::from_str(&u3).unwrap();
    // presets command was between create and template; template undo returns to state right after preset.
    assert_ne!(u3j["hash"].as_str().unwrap(), after_hash);
    let (_, hist) = request(port, "GET", &format!("/api/projects/{pid}/history"), None);
    let hj: serde_json::Value = serde_json::from_str(&hist).unwrap();
    assert!(hj["audit"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["actorKind"] == "agent" && a["tool"] == "cutscene_build_shots"));
    let _ = std::fs::remove_dir_all(&data);
}
