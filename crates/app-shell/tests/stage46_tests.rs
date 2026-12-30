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
fn request_raw(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(raw.len());
    let h = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    let status = h
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut body = raw[split..].to_vec();
    if h.contains("transfer-encoding: chunked") {
        let mut decoded = Vec::new();
        let mut rest: &[u8] = &body;
        while let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
            let size = usize::from_str_radix(String::from_utf8_lossy(&rest[..pos]).trim(), 16)
                .unwrap_or(0);
            rest = &rest[pos + 2..];
            if size == 0 {
                break;
            }
            let take = size.min(rest.len());
            decoded.extend_from_slice(&rest[..take]);
            rest = &rest[take..];
            if rest.starts_with(b"\r\n") {
                rest = &rest[2..];
            }
        }
        body = decoded;
    }
    (status, body)
}
fn request(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let (s, b) = request_raw(port, method, path, body.unwrap_or("").as_bytes());
    (s, String::from_utf8_lossy(&b).into_owned())
}
fn j(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap()
}

#[test]
fn stage46_http_physics_fun_report_preview_apply_undo_and_agent() {
    let data = std::env::temp_dir().join(format!("triadia-s46-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"فیزیک","nameEn":"Physics","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = j(&created)["project"]["id"].as_str().unwrap().to_string();
    let hash = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)["hash"].as_str().unwrap().to_string()
    };
    let h0 = hash();
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/physics-fun"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let rep = j(&raw);
    assert_eq!(rep["presets"].as_array().unwrap().len(), 3);
    assert_eq!(rep["fracturePresets"].as_array().unwrap().len(), 4);
    assert!(rep["safety"]["safeSpeed"].as_f64().unwrap() > 0.0);
    let crates = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "breakable_crate_wall")
        .unwrap()["config"]
        .clone();
    let body = serde_json::json!({ "physicsFunConfig": crates });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/physics-fun/preview"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Destructibles changed from 0 to 4"));
    assert_eq!(pv["cost"]["withinBudget"], true);
    assert!(pv["cost"]["maxDebris"].as_u64().unwrap() <= 96);
    assert!(!pv["sentencesFa"][0].as_str().unwrap().is_empty());
    assert_ne!(pv["sentencesFa"][0], pv["sentencesEn"][0]);
    assert_eq!(hash(), h0);
    // Invalid joint 422 translated, hash unchanged.
    let mut bad = crates.clone();
    bad["joints"] = serde_json::json!([{ "id": "bad", "kind": "spring", "nodeA": "a", "nodeB": "b", "anchorA": [0,0,0], "anchorB": [0,0,0], "axis": [0,1,0], "lowerLimit": -1, "upperLimit": 1, "maxLength": 2, "segments": 4, "stiffness": 1 }]);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/physics-fun/preview"),
        Some(&serde_json::json!({"physicsFunConfig": bad}).to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    let be = j(&raw);
    assert_eq!(be["error"]["code"], "PHYS_JOINT_BAD_KIND");
    assert!(be["error"]["messageFa"].as_str().unwrap().contains("مفصل"));
    assert_eq!(hash(), h0);
    // Unconfirmed user apply 409 then confirmed audit; undo restores hash.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/physics-fun/apply"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    assert_eq!(hash(), h0);
    let mut confirmed = body.clone();
    confirmed["confirmed"] = serde_json::json!(true);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/physics-fun/apply"),
        Some(&confirmed.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ap = j(&raw);
    assert_eq!(
        ap["outcome"]["audit"]["commandKinds"][0],
        "setPhysicsFunConfig"
    );
    let h1 = hash();
    assert_ne!(h1, h0);
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200);
    assert_eq!(hash(), h0);
    // Agent ragdoll setup needs confirmation with tool name + preview; confirmed audit.
    let rag = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "ragdoll_fall")
        .unwrap()["config"]
        .clone();
    let agent_un = serde_json::json!({ "physicsFunConfig": rag, "confirmed": false, "actor": {"kind":"agent","tool":"ragdoll_setup","tokenCost":12} });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/physics-fun/apply"),
        Some(&agent_un.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["tool"], "ragdoll_setup");
    assert_eq!(ce["error"]["cost"], 12);
    assert!(ce["error"]["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Ragdolls changed"));
    assert_eq!(hash(), h0);
    let agent_ok = serde_json::json!({ "physicsFunConfig": rag, "confirmed": true, "actor": {"kind":"agent","tool":"ragdoll_setup","tokenCost":12} });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/physics-fun/apply"),
        Some(&agent_ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ao = j(&raw);
    assert_eq!(ao["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(ao["outcome"]["audit"]["tool"], "ragdoll_setup");
    let (_, traw) = request(port, "GET", "/api/agent/tools", None);
    assert!(
        traw.contains("make_destructible")
            && traw.contains("add_joint")
            && traw.contains("ragdoll_setup")
    );
}
