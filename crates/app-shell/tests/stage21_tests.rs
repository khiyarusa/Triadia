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
fn character_library_import_wizard_and_agent_config_through_http() {
    use base64::Engine;
    let data = std::env::temp_dir().join(format!("triadia-s21-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/characters/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["presets"].as_array().unwrap().len(), 3);
    assert_eq!(lj["outfits"].as_array().unwrap().len(), 3);
    assert_eq!(lj["expressions"].as_array().unwrap().len(), 6);
    assert_eq!(lj["budgets"].as_array().unwrap().len(), 3);
    let hero_template = lj["presets"][0]["def"].clone();

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"شخصیت","nameEn":"Character test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();

    // Import the CC0 rigged test corpus glTF through the real asset route.
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../asset-pipeline/fixtures/rigged_anim.gltf");
    let bytes = std::fs::read(&fixture).unwrap();
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    let import_body = serde_json::json!({
        "fileName": "rigged_anim.gltf",
        "contentBase64": b64,
        "rightsAcknowledged": true,
        "licence": "CC0 1.0 Universal",
        "author": "Triadia test corpus",
        "sourceUrl": "https://example.invalid/fixtures/rigged_anim.gltf",
        "actor": {"kind": "user"}
    })
    .to_string();
    let (status, imported) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/assets/import"),
        Some(&import_body),
    );
    assert_eq!(status, 200, "{imported}");
    let ij: serde_json::Value = serde_json::from_str(&imported).unwrap();
    let asset_id = ij["asset"]["id"].as_str().unwrap().to_string();
    assert_eq!(ij["record"]["rigBones"], 2);
    assert_eq!(ij["record"]["weightsNormalized"], true);

    let (status, rc) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/characters/rig-check"),
        Some(&serde_json::json!({"assetId": asset_id, "scaleFactor": 1.0, "facingDeg": 0.0, "profileId": "mixamo_to_godot"}).to_string()),
    );
    assert_eq!(status, 200, "{rc}");
    let rcj: serde_json::Value = serde_json::from_str(&rc).unwrap();
    assert_eq!(rcj["report"]["ok"], true, "{rcj}");
    assert!(rcj["report"]["capsule"]["height"].as_f64().unwrap() > 0.4);
    assert!(rcj["report"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "weights" && c["ok"] == true));
    assert!(rcj["report"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "skeleton" && c["ok"] == true));

    // Create a procedural character with agent confirmation/audit/undo exact.
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let mut def = hero_template.clone();
    def["id"] = serde_json::json!("char-hero");
    def["nodeId"] = serde_json::json!("char-node-hero");
    def["nameFa"] = serde_json::json!("قهرمان");
    def["nameEn"] = serde_json::json!("Hero");
    let cmd = serde_json::json!({"commands":[{"type":"createCharacter","character":def,"position":[3.0,0.9,6.0]}]}).to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands": serde_json::from_str::<serde_json::Value>(&cmd).unwrap()["commands"], "actor":{"kind":"agent","tool":"character_create_procedural","tokenCost":12}}).to_string()),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (_, unchanged) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&unchanged).unwrap()["hash"],
        before_hash
    );
    let preview = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&cmd),
    );
    assert_eq!(preview.0, 200, "{}", preview.1);
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands": serde_json::from_str::<serde_json::Value>(&cmd).unwrap()["commands"], "confirmed":true, "actor":{"kind":"agent","tool":"character_create_procedural","tokenCost":12}}).to_string()),
    );
    assert_eq!(status, 200, "{applied}");
    let apj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(
        apj["outcome"]["audit"]["tool"],
        "character_create_procedural"
    );
    assert_eq!(
        apj["outcome"]["project"]["characters"]["characters"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(apj["outcome"]["project"]["prefabs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == "outfit-adventurer"));

    // Update outfit + colours + expression via UpdateCharacter; Undo exact.
    let mut next = apj["outcome"]["project"]["characters"]["characters"][0].clone();
    next["outfitStyle"] = serde_json::json!("guard");
    next["expression"] = serde_json::json!("happy");
    next["colors"]["primary"] = serde_json::json!("#112233");
    let before_update_hash = apj["outcome"]["hash"].as_str().unwrap().to_string();
    let upd = serde_json::json!({"commands":[{"type":"updateCharacter","character":next}],"actor":{"kind":"user"}}).to_string();
    let (status, updated) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&upd),
    );
    assert_eq!(status, 200, "{updated}");
    let uj: serde_json::Value = serde_json::from_str(&updated).unwrap();
    let stored = &uj["outcome"]["project"]["characters"]["characters"][0];
    assert_eq!(stored["outfitPrefabId"], "outfit-guard");
    assert_eq!(stored["expression"], "happy");
    assert_eq!(stored["colors"]["primary"], "#112233");
    let (status, undone) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{undone}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&undone).unwrap()["hash"],
        before_update_hash
    );

    let (status, chars) = request(port, "GET", &format!("/api/projects/{id}/characters"), None);
    assert_eq!(status, 200, "{chars}");
    let chj: serde_json::Value = serde_json::from_str(&chars).unwrap();
    assert_eq!(chj["config"]["characters"].as_array().unwrap().len(), 1);
    assert_eq!(chj["budgetReport"]["totals"]["characters"], 1);
    assert!(chj["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "CHAR_CLIPS_MISSING"));
    let (status, report) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/characters/budget-report"),
        None,
    );
    assert_eq!(status, 200, "{report}");
    let rj: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(rj["report"]["maxBonesPerCharacter"], 64);

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for t in [
        "character_search_cc0",
        "character_install_cc0",
        "character_rig_check",
        "character_create_procedural",
        "character_assemble_outfit",
        "character_set_colourway",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
