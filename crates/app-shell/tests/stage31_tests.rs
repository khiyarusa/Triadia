use base64::Engine;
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
        .set_read_timeout(Some(Duration::from_secs(120)))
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
fn godot_present() -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::Path::new(&home)
        .join(".cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64")
        .exists()
}

#[test]
fn scene_tools_http_registry_strict_validation_preview_execute_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s31-tools-{}", std::process::id()));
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
    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"ابزار","nameEn":"Tools","template":"slice"}"#),
    );
    assert!(status == 200 || status == 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let pid = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, init_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let initj: serde_json::Value = serde_json::from_str(&init_raw).unwrap();
    let h0 = initj["hash"].as_str().unwrap().to_string();
    let player = initj["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["tags"].as_array().unwrap().iter().any(|t| t == "player"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, tools) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/tools"),
        None,
    );
    assert_eq!(status, 200, "{tools}");
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    assert!(tj["tools"].as_array().unwrap().len() >= 9);
    assert!(tj["viewpoints"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v == "top"));
    assert_eq!(tj["maxIterations"], 5);

    let (status, vps) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/vision/viewpoints"),
        None,
    );
    assert_eq!(status, 200, "{vps}");
    let vj: serde_json::Value = serde_json::from_str(&vps).unwrap();
    assert_eq!(vj["viewpoints"].as_array().unwrap().len(), 4);

    // Out-of-range rejected bilingually, never clamped, hash unchanged.
    let bad = serde_json::json!({"tool":"place_box","args":{"name":"Big","position":[0,1,0],"size":[500,1,1]}});
    let (status, err) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 422, "{err}");
    let ej: serde_json::Value = serde_json::from_str(&err).unwrap();
    assert_eq!(ej["error"]["code"], "AGENT_TOOL_RANGE");
    assert!(!ej["error"]["messageFa"].as_str().unwrap().is_empty());
    assert!(ej["error"]["messageEn"]
        .as_str()
        .unwrap()
        .contains("rejected"));
    let (_, unchanged) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&unchanged).unwrap()["hash"],
        h0
    );

    // Preview then execute place_box through Command Bus, undo exact.
    let good = serde_json::json!({"tool":"place_box","args":{"name":"Brief platform","position":[0,1,0],"size":[4,0.4,3],"color":"#4dd4c6"}});
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&serde_json::json!({"tool":"place_box","args":{"name":"Brief platform","position":[0,1,0],"size":[4,0.4,3],"color":"#4dd4c6"},"preview":true}).to_string()),
    );
    assert_eq!(status, 200, "{pv}");
    assert!(serde_json::from_str::<serde_json::Value>(&pv).unwrap()["preview"].is_object());
    let (status, run) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&good.to_string()),
    );
    assert_eq!(status, 200, "{run}");
    let rj: serde_json::Value = serde_json::from_str(&run).unwrap();
    assert_eq!(rj["ok"], true);
    assert_eq!(rj["audit"]["actorKind"], "agent");
    assert_eq!(rj["audit"]["tool"], "place_box");
    assert_eq!(rj["audit"]["tokenCost"], 4);
    assert!(!rj["diff"]["addedNodes"].as_array().unwrap().is_empty());
    let (_, after_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let afterj: serde_json::Value = serde_json::from_str(&after_raw).unwrap();
    assert_eq!(
        afterj["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        17
    );
    let (status, mv) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&serde_json::json!({"tool":"move_entity","args":{"nodeId":player,"position":[1.5,2.0,3.0]}}).to_string()),
    );
    assert_eq!(status, 200, "{mv}");
    let (status, mat) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&serde_json::json!({"tool":"set_material","args":{"nodeId":player,"color":"#ffb703","roughness":0.4}}).to_string()),
    );
    assert_eq!(status, 200, "{mat}");
    // Terrain broad tool needs confirmation.
    let terr = serde_json::json!({"tool":"generate_terrain","args":{"preset":"hills","seed":7,"amplitude":6.0}});
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&terr.to_string()),
    );
    assert_eq!(status, 409, "{denied}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&denied).unwrap()["error"]["code"],
        "CONFIRMATION_REQUIRED"
    );
    let mut terr_ok = terr.clone();
    terr_ok["confirmed"] = serde_json::json!(true);
    let (status, ok) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&terr_ok.to_string()),
    );
    assert_eq!(status, 200, "{ok}");
    // Undo all tool transactions -> exact initial hash.
    loop {
        let (status, u) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/undo"),
            Some("{}"),
        );
        if status != 200 {
            break;
        }
        let uj: serde_json::Value = serde_json::from_str(&u).unwrap();
        if uj["hash"] == h0.as_str() {
            break;
        }
    }
    let (_, final_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&final_raw).unwrap()["hash"],
        h0
    );
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn vision_capture_preview_and_golden_room_loop_with_caps() {
    let data = std::env::temp_dir().join(format!("triadia-s31-vision-{}", std::process::id()));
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
        Some(r#"{"nameFa":"دید","nameEn":"Vision","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let pid = cj["project"]["id"].as_str().unwrap().to_string();

    // Three.js preview capture endpoint accepts a real PNG and logs its hash.
    let png_path_buf = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/evidence/stage-30/agent-empty-en.png");
    let png_path = png_path_buf.as_path();
    let png_bytes = std::fs::read(png_path).expect("fixture png");
    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/vision/capture"),
        Some(
            &serde_json::json!({"source":"preview","viewpoint":"top","pngBase64":b64}).to_string(),
        ),
    );
    assert_eq!(status, 200, "{pv}");
    let pj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert_eq!(pj["source"], "preview");
    assert_eq!(pj["bytes"], png_bytes.len());
    assert_eq!(pj["hash"].as_str().unwrap().len(), 64);
    // Bad PNG rejected bilingually.
    let (status, bad) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/vision/capture"),
        Some(r#"{"source":"preview","viewpoint":"top","pngBase64":"aGVsbG8="}"#),
    );
    assert_eq!(status, 422, "{bad}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&bad).unwrap()["error"]["code"],
        "AGENT_VISION_IMAGE"
    );
    // Caps/viewpoint/brief validation.
    for (body, code) in [
        (serde_json::json!({"brief":"  "}), "AGENT_VISION_BRIEF"),
        (
            serde_json::json!({"brief":"room","viewpoint":"roof"}),
            "AGENT_VISION_VIEWPOINT",
        ),
        (
            serde_json::json!({"brief":"room","maxIterations":99}),
            "AGENT_VISION_CAPS",
        ),
        (
            serde_json::json!({"brief":"room","budgetTokens":999}),
            "AGENT_VISION_CAPS",
        ),
    ] {
        let (status, e) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/agent/vision/loop"),
            Some(&body.to_string()),
        );
        assert_eq!(status, 422, "{e}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&e).unwrap()["error"]["code"],
            code
        );
    }
    if !godot_present() {
        let _ = std::fs::remove_dir_all(&data);
        return;
    }
    // Play capture at fixed viewpoint twice: pixel-stable exact hash for same IR+viewpoint.
    let (status, cap1) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/vision/capture"),
        Some(r#"{"source":"play","viewpoint":"orbit"}"#),
    );
    assert_eq!(status, 200, "{cap1}");
    let c1: serde_json::Value = serde_json::from_str(&cap1).unwrap();
    assert!(c1["bytes"].as_u64().unwrap() > 5000);
    let hash1 = c1["hash"].as_str().unwrap().to_string();
    let (status, cap2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/vision/capture"),
        Some(r#"{"source":"play","viewpoint":"orbit"}"#),
    );
    assert_eq!(status, 200, "{cap2}");
    let c2: serde_json::Value = serde_json::from_str(&cap2).unwrap();
    assert_eq!(c2["hash"].as_str().unwrap(), hash1);

    // Golden room brief: loop builds room through Command Bus within budget.
    let (status, loop_res) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/vision/loop"),
        Some(
            r#"{"brief":"یک اتاق کوچک ۴×۴ با نور و نقطهٔ شروع بساز","viewpoint":"orbit","maxIterations":3,"maxSteps":10,"budgetTokens":80}"#,
        ),
    );
    assert_eq!(status, 200, "{loop_res}");
    let lj: serde_json::Value = serde_json::from_str(&loop_res).unwrap();
    let run = &lj["run"];
    assert_eq!(run["status"], "done", "{loop_res}");
    assert!(run["iterations"].as_array().unwrap().len() >= 2);
    assert!(run["iterations"].as_array().unwrap().len() <= 4);
    assert_eq!(
        run["iterations"].as_array().unwrap().last().unwrap()["passed"],
        true
    );
    assert_eq!(run["totalTokens"], 28);
    assert!(lj["pixels"].as_array().unwrap().len() >= 2);
    let (_, proj_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let pj: serde_json::Value = serde_json::from_str(&proj_raw).unwrap();
    let nodes = pj["project"]["scenes"][0]["nodes"].as_array().unwrap();
    let room = nodes
        .iter()
        .filter(|n| {
            n["tags"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t == "agent_room")
        })
        .count();
    assert_eq!(room, 5);
    let lights = nodes
        .iter()
        .filter(|n| {
            n["tags"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t == "vision_light")
        })
        .count();
    assert_eq!(lights, 1);
    let spawns = nodes
        .iter()
        .filter(|n| {
            n["tags"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t == "vision_spawn")
        })
        .count();
    assert_eq!(spawns, 1);
    assert_eq!(
        pj["project"]["agent"]["visionRuns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        lj["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["severity"] == "error")
            .count(),
        0
    );
    // Decisions log records hashes and decisions.
    let decisions = std::fs::read_to_string(data.join(format!(
        "projects/{pid}.triadia/.triadia/vision/decisions.jsonl"
    )))
    .unwrap();
    assert!(decisions.contains("captureHash"));
    assert!(decisions.contains("tool_call"));
    assert!(decisions.contains("loop_finished"));
    // Budget cap stops early (budget 5 allows one 4-token tool then stops).
    let (_, created2) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"دید۲","nameEn":"Vision2","template":"slice"}"#),
    );
    let pid2 = serde_json::from_str::<serde_json::Value>(&created2).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, cap) = request(
        port,
        "POST",
        &format!("/api/projects/{pid2}/agent/vision/loop"),
        Some(
            r#"{"brief":"build a room with light and spawn","maxIterations":3,"maxSteps":10,"budgetTokens":5}"#,
        ),
    );
    assert_eq!(status, 200, "{cap}");
    let cj2: serde_json::Value = serde_json::from_str(&cap).unwrap();
    assert_eq!(cj2["run"]["status"], "budget_cap");
    assert_eq!(cj2["run"]["totalTokens"], 4);
    assert!(cj2["run"]["iterations"].as_array().unwrap().len() <= 3);
    let _ = std::fs::remove_dir_all(&data);
}
