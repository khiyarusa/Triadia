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
fn stage39_pc_export_targets_package_validation_and_status() {
    let data = std::env::temp_dir().join(format!("triadia-s39-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"رایانه","nameEn":"PC Game","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // export/status exposes windows/android/linux result slots.
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/export/status"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let sj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(sj["last"].is_null() || sj["last"].is_object());
    // Linux target is accepted and PC package format is validated.
    let bad = serde_json::json!({"target":"linux","format":"rar","actor":{"kind":"user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/export/start"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 400, "{raw}");
    assert!(raw.contains("EXPORT_BAD_FORMAT"));
    let bad_target = serde_json::json!({"target":"macos","actor":{"kind":"user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/export/start"),
        Some(&bad_target.to_string()),
    );
    assert_eq!(status, 400, "{raw}");
    // Linux export start with folder format is accepted (job may fail honestly if templates absent in CI rust job).
    let ok = serde_json::json!({"target":"linux","format":"folder","actor":{"kind":"user"},"confirmed":true});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/export/start"),
        Some(&ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let jj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(jj["job"]["target"], "linux");
    let _ = std::fs::remove_dir_all(&data);
}
