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
fn animation_library_retarget_and_agent_config_through_http() {
    let data = std::env::temp_dir().join(format!("triadia-s20-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/anim/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["builtinClips"].as_array().unwrap().len(), 7);
    assert_eq!(lj["builtinProfiles"].as_array().unwrap().len(), 2);
    let mixamo = lj["builtinProfiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "mixamo_to_godot")
        .unwrap();
    let mut pose = serde_json::Map::new();
    for k in mixamo["boneMap"].as_object().unwrap().keys() {
        pose.insert(k.clone(), serde_json::json!(10.0));
    }
    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"انیمیشن","nameEn":"Anim test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let player_id = cj["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "character")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, rt) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/anim/retarget"),
        Some(&serde_json::json!({"profileId":"mixamo_to_godot","sourcePose":pose}).to_string()),
    );
    assert_eq!(status, 200, "{rt}");
    let rtj: serde_json::Value = serde_json::from_str(&rt).unwrap();
    assert_eq!(rtj["ok"], true);
    assert_eq!(rtj["mappedCount"], 18);
    assert!(rtj["messageFa"].as_str().unwrap().contains("استخوان"));
    let (_, bad) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/anim/retarget"),
        Some(r#"{"profileId":"mixamo_to_godot","sourcePose":{"extra:Bone":1.0}}"#),
    );
    let bj: serde_json::Value = serde_json::from_str(&bad).unwrap();
    assert_eq!(bj["ok"], false);
    assert!(bj["missing"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!("extra:Bone")));
    assert!(bj["messageEn"].as_str().unwrap().contains("extra:Bone"));

    // Build starter config via agent-like commands with preview/audit/undo exact.
    let clips = lj["builtinClips"].clone();
    let profiles = lj["builtinProfiles"].clone();
    let mut graph = lj["starterGraph"].clone();
    graph["nodeId"] = serde_json::json!(player_id);
    let anim = serde_json::json!({"clips": clips, "retargetProfiles": profiles, "graphs": [graph], "defaultRetargetProfile": "mixamo_to_godot"});
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let cmds = serde_json::json!({"commands":[{"type":"setAnimConfig","anim":anim}]}).to_string();
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["humanFa"]
        .to_string()
        .contains("انیمیشن"));
    let (status, denied) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setAnimConfig","anim":anim}],"actor":{"kind":"agent","tool":"anim_build_graph","tokenCost":14}}).to_string()));
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setAnimConfig","anim":anim}],"confirmed":true,"actor":{"kind":"agent","tool":"anim_build_graph","tokenCost":14}}).to_string()));
    assert_eq!(status, 200, "{applied}");
    let apj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(apj["outcome"]["audit"]["tool"], "anim_build_graph");
    assert_eq!(
        apj["outcome"]["project"]["anim"]["graphs"][0]["states"][0]["id"],
        "idle"
    );
    let (_, g) = request(port, "GET", &format!("/api/projects/{id}/anim"), None);
    let gj: serde_json::Value = serde_json::from_str(&g).unwrap();
    assert_eq!(gj["presetFps"], 30);
    assert_eq!(gj["config"]["clips"].as_array().unwrap().len(), 7);
    let (_, un) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un).unwrap()["hash"],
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
        "anim_add_starter",
        "anim_build_graph",
        "anim_retarget",
        "anim_validate",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
