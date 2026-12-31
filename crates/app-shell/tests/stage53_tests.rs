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
    let bytes = body.unwrap_or("").as_bytes();
    let head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(bytes).unwrap();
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
    (status, String::from_utf8_lossy(&body).into_owned())
}
#[test]
fn stage53_http_credits_report_and_export_credits_html() {
    let data = std::env::temp_dir().join(format!("triadia-s53-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"بازی من","nameEn":"My Game","template":"slice"}"#),
    );
    assert_eq!(status, 201);
    let created_json: serde_json::Value = serde_json::from_str(&created).unwrap();
    let pid = created_json["project"]["id"].as_str().unwrap().to_string();
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/credits"), None);
    assert_eq!(status, 200, "{raw}");
    let rep: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(rep["report"]["creator"], "Amin");
    assert_eq!(rep["report"]["ok"], true);
    assert_eq!(rep["creatorCorner"]["links"].as_array().unwrap().len(), 0);
    assert!(rep["creatorCorner"]["bioEn"]
        .as_str()
        .unwrap()
        .contains("weak computers"));
    assert!(rep["report"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "Godot Engine" && t["licence"] == "MIT"));
    assert!(rep["report"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "Vazirmatn" && t["licence"] == "OFL-1.1"));
    assert!(
        rep["html"].as_str().unwrap().contains("data-credits-fa")
            && rep["html"].as_str().unwrap().contains("data-credits-en")
    );
    assert!(rep["html"]
        .as_str()
        .unwrap()
        .contains("dir=\"rtl\" lang=\"fa\""));
    assert!(rep["textFa"].as_str().unwrap().contains("اعتبارنامه"));
    assert!(rep["textEn"].as_str().unwrap().contains("Tools:"));
    assert!(rep["thirdPartyNotices"]
        .as_str()
        .unwrap()
        .contains("Godot Engine 4.8-stable — MIT"));
    assert!(rep["licenceReportJson"]["assets"].is_array());
}
