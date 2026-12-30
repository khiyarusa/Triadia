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
fn stage49_http_bots_report_preview_apply_run_replay_and_agent() {
    let data = std::env::temp_dir().join(format!("triadia-s49-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"ربات","nameEn":"Bots","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = j(&created)["project"]["id"].as_str().unwrap().to_string();
    let hash = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)["hash"].as_str().unwrap().to_string()
    };
    let h0 = hash();
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/bots"), None);
    assert_eq!(status, 200, "{raw}");
    let rep = j(&raw);
    assert_eq!(rep["presets"].as_array().unwrap().len(), 2);
    assert_eq!(rep["kinds"].as_array().unwrap().len(), 5);
    assert_eq!(rep["ciSuite"].as_array().unwrap().len(), 2);
    let quick = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "ci_quick")
        .unwrap()["config"]
        .clone();
    let body = serde_json::json!({ "botConfig": quick });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/preview"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    assert!(j(&raw)["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Bot runs changed from 0 to 2"));
    assert_eq!(hash(), h0);
    // Invalid bot kind 422.
    let mut bad = quick.clone();
    bad["runs"][0]["kind"] = serde_json::json!("cheater");
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/preview"),
        Some(&serde_json::json!({"botConfig": bad}).to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    assert_eq!(j(&raw)["error"]["code"], "BOT_BAD_KIND");
    // Unconfirmed apply 409, confirmed audit, undo.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/apply"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let mut confirmed = body.clone();
    confirmed["confirmed"] = serde_json::json!(true);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/apply"),
        Some(&confirmed.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(
        j(&raw)["outcome"]["audit"]["commandKinds"][0],
        "setBotConfig"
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
    // Run bots read-only; seeded twice identical; report has fa/en summaries/markers/replay.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/run"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{raw}");
    let run1 = j(&raw);
    assert_eq!(run1["readOnly"], true);
    assert_eq!(run1["reports"].as_array().unwrap().len(), 2);
    assert_eq!(hash(), h0);
    let (status, raw2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/run"),
        Some("{}"),
    );
    assert_eq!(status, 200);
    let run2 = j(&raw2);
    assert_eq!(run1["reports"], run2["reports"]);
    let first = run1["reports"][0].clone();
    assert!(!first["summaryEn"].as_str().unwrap().is_empty());
    assert!(!first["summaryFa"].as_str().unwrap().is_empty());
    assert_ne!(first["summaryFa"], first["summaryEn"]);
    assert!(!first["markers"].as_array().unwrap().is_empty());
    // Replay returns same end state hash.
    let replay = first["replay"].clone();
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/replay"),
        Some(&serde_json::json!({"replay": replay}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let rep = j(&raw);
    assert_eq!(rep["readOnly"], true);
    assert_eq!(rep["report"]["endStateHash"], first["endStateHash"]);
    assert_eq!(rep["report"]["outcome"], first["outcome"]);
    // Injected soft-lock detected with stuck marker.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/run"),
        Some(
            r#"{"kind":"goal_seek","seed":5,"maxSeconds":10,"softlockSecs":3,"injectedSoftlock":true}"#,
        ),
    );
    assert_eq!(status, 200, "{raw}");
    let soft = j(&raw);
    assert_eq!(soft["reports"][0]["outcome"], "soft_lock");
    assert_eq!(soft["reports"][0]["softLock"], true);
    assert!(soft["reports"][0]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("stuck"));
    // Bad replay 422.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/bots/replay"),
        Some(r#"{"replay":"{}"}"#),
    );
    assert_eq!(status, 422, "{raw}");
    assert_eq!(j(&raw)["error"]["code"], "BOT_REPLAY_INVALID");
    let (_, traw) = request(port, "GET", "/api/agent/tools", None);
    assert!(traw.contains("run_bots"));
}
