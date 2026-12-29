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
fn stage36_touch_preview_presets_matrix_warnings_and_command_bus_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s36-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"لمسی","nameEn":"Touch","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let get_proj = || {
        let (_, p) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        serde_json::from_str::<serde_json::Value>(&p).unwrap()
    };
    let h0 = get_proj()["hash"].as_str().unwrap().to_string();
    // Initial GET: 4 presets, 5 matrix sizes, touch inactive, guidance lists actions.
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/touch"), None);
    assert_eq!(status, 200, "{raw}");
    let tj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(tj["presets"].as_array().unwrap().len(), 4);
    assert_eq!(tj["matrixSizes"].as_array().unwrap().len(), 5);
    assert_eq!(tj["active"], false);
    assert!(!tj["guidance"].as_array().unwrap().is_empty());
    // Preview a preset through Rust core: controls cover all actions and matrix safe.
    let preview = serde_json::json!({
        "preset": "twin_stick",
        "orientation": "auto",
        "leftHanded": false,
        "safeMarginPx": 12,
        "controlScale": 1.0,
        "opacity": 0.72,
        "haptics": true,
        "swipeCamera": false,
        "cameraSensitivity": 1.2,
        "deadzone": 0.15,
        "pauseOnInterruption": true,
        "resetLayout": true
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/touch/preview"),
        Some(&preview.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(pj["config"]["preset"], "twin_stick");
    assert!(pj["config"]["controls"].as_array().unwrap().len() >= 3);
    assert_eq!(pj["uncovered"].as_array().unwrap().len(), 0);
    assert!(pj["matrix"]
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["safeAreaOk"] == true && m["hudOverlap"] == false));
    assert!(pj["issues"]
        .as_array()
        .unwrap()
        .iter()
        .all(|i| i["code"] != "TOUCH_SAFE_AREA"));
    // Apply through Command Bus and verify hash + persistence + undo exact.
    let cmd = serde_json::json!({"commands": [{"type": "setTouchConfig", "touch": pj["config"]}], "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&cmd.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let cj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(cj["outcome"]["audit"]["commandKinds"][0], "setTouchConfig");
    let h1 = get_proj()["hash"].as_str().unwrap().to_string();
    assert_ne!(h1, h0);
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    assert_eq!(status, 200);
    let pj2: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(pj2["project"]["touch"]["preset"], "twin_stick");
    assert_eq!(pj2["project"]["touch"]["haptics"], true);
    // Remove jump control -> keyboard-only warning in GET and preview validation.
    let mut cfg = pj["config"].clone();
    let controls = cfg["controls"].as_array_mut().unwrap();
    controls.retain(|c| !c["actions"].as_array().unwrap().iter().any(|a| a == "jump"));
    let bad = serde_json::json!({"config": cfg});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/touch/preview"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 200);
    let bj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(bj["uncovered"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a == "jump"));
    assert!(bj["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "TOUCH_KEYBOARD_ONLY"));
    // Undo restores initial hash.
    let (status, raw) = request(port, "POST", &format!("/api/projects/{pid}/undo"), None);
    assert_eq!(status, 200, "{raw}");
    let uj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(uj["hash"].as_str().unwrap(), h0);
    let _ = std::fs::remove_dir_all(&data);
}
