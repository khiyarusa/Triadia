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
        .set_read_timeout(Some(Duration::from_secs(60)))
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
fn stage34_procgen_agent_tools_caps_confirmation_determinism_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s34-e2e-{}", std::process::id()));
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
    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"رویه‌ای","nameEn":"Procedural","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let get_proj = || {
        let (_, p) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        serde_json::from_str::<serde_json::Value>(&p).unwrap()
    };
    let p0 = get_proj();
    let h0 = p0["hash"].as_str().unwrap().to_string();
    let nodes0 = p0["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .len();
    // Scene tool registry exposes the three generators with broad confirmation.
    let (status, tools_raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/tools"),
        None,
    );
    assert_eq!(status, 200);
    let tools: serde_json::Value = serde_json::from_str(&tools_raw).unwrap();
    for id in ["generate_city", "generate_forest", "generate_rooms"] {
        let t = tools["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap_or_else(|| panic!("missing scene tool {id}"));
        assert_eq!(t["confirmation"], "broad");
        assert_eq!(t["commandKinds"][0], "generateProc");
    }
    // Catalogue exposes the same tools.
    let (_, cat_raw) = request(port, "GET", "/api/agent/tools", None);
    let cat: serde_json::Value = serde_json::from_str(&cat_raw).unwrap();
    for id in ["generate_city", "generate_forest", "generate_rooms"] {
        let t = cat["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == id)
            .unwrap_or_else(|| panic!("missing catalogue tool {id}"));
        assert_eq!(t["confirmation"], "broad");
    }
    // Preview is read-only and shows the Diff.
    let call = |args: serde_json::Value, confirmed: bool, preview: bool| {
        serde_json::json!({
            "tool": "generate_city",
            "args": args,
            "confirmed": confirmed,
            "preview": preview
        })
        .to_string()
    };
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&call(
            serde_json::json!({"seed": 11, "size": 40}),
            false,
            true,
        )),
    );
    assert_eq!(status, 200, "{pv}");
    assert!(pv.contains("preview"));
    assert!(get_proj()["hash"].as_str().unwrap() == h0);
    // Unconfirmed broad generation is refused; confirmed succeeds.
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&call(
            serde_json::json!({"seed": 11, "size": 40}),
            false,
            false,
        )),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h0);
    let (status, confirmed) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&call(
            serde_json::json!({"seed": 11, "size": 40}),
            true,
            false,
        )),
    );
    assert_eq!(status, 200, "{confirmed}");
    let p1 = get_proj();
    let h1 = p1["hash"].as_str().unwrap().to_string();
    assert_ne!(h1, h0);
    let batch = p1["project"]["procedural"]["batches"][0].clone();
    assert_eq!(batch["generator"], "city");
    let n1 = p1["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .len();
    assert!(n1 > nodes0);
    // Determinism: same seed + params again yields the same project hash.
    let (s, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&call(
            serde_json::json!({"seed": 11, "size": 40}),
            true,
            false,
        )),
    );
    assert_eq!(s, 200, "{r}");
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h1);
    // Switch to weak preset via Command Bus, then generate forest/room within caps.
    let weak = serde_json::json!({
        "commands": [{"type":"setPreset","preset":"weak"}],
        "actor": {"kind": "user"}
    });
    let (s, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&weak.to_string()),
    );
    assert_eq!(s, 200, "{r}");
    let forest = serde_json::json!({
        "tool": "generate_forest",
        "args": {"seed": 3, "size": 60, "density": 1.0},
        "confirmed": true
    });
    let (s, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&forest.to_string()),
    );
    assert_eq!(s, 200, "{r}");
    let pf = get_proj();
    let fb = pf["project"]["procedural"]["batches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["generator"] == "forest")
        .unwrap()
        .clone();
    assert!(fb["stats"]["nodes"].as_u64().unwrap() < 70);
    assert!(fb["nodeIds"].as_array().unwrap().len() <= 70);
    assert!(fb["stats"]["instanced"].as_u64().unwrap() <= 45);
    assert!(fb["stats"]["estimatedTriangles"].as_u64().unwrap() <= 60000);
    let room = serde_json::json!({
        "tool": "generate_rooms",
        "args": {"seed": 5, "width": 9, "depth": 7},
        "confirmed": true
    });
    let h_before_room = get_proj()["hash"].as_str().unwrap().to_string();
    let (s, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&room.to_string()),
    );
    assert_eq!(s, 200, "{r}");
    assert_eq!(
        get_proj()["project"]["procedural"]["batches"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(!get_proj()["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["severity"] == "error"));
    // Undo restores the exact hash before the room generation.
    let (s, r) = request(port, "POST", &format!("/api/projects/{pid}/undo"), None);
    assert_eq!(s, 200, "{r}");
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h_before_room);
    // Tier gating: destructive off denies generate_forest with TIER_DENIED.
    let safety = serde_json::json!({
        "commands": [{"type":"setAgentConfig","agent":{
            "schemaVersion":1,"plans":[],"activePlanId":"","visionRuns":[],
            "safety":{
                "permissions":{"read":true,"edit":true,"downloadInstall":false,"destructive":false,"spend":true},
                "budgets":{"projectTokens":2000,"sessionTokens":500,"sessionSecs":300}
            }
        }}],
        "actor":{"kind":"user"}
    });
    let (s, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&safety.to_string()),
    );
    assert_eq!(s, 200);
    let (s, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&forest.to_string()),
    );
    assert_eq!(s, 403, "{denied}");
    assert!(denied.contains("TIER_DENIED"));
    let _ = std::fs::remove_dir_all(&data);
}
