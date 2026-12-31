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
    let body_bytes = body.unwrap_or("").as_bytes();
    let head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body_bytes.len());
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body_bytes).unwrap();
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
fn stage52_http_onboarding_gallery_and_remix() {
    let data = std::env::temp_dir().join(format!("triadia-s52-e2e-{}", std::process::id()));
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
    let (status, raw) = request(port, "GET", "/api/onboarding", None);
    assert_eq!(status, 200, "{raw}");
    let rep: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(rep["onboarding"]["steps"].as_array().unwrap().len(), 6);
    assert_eq!(rep["gallery"].as_array().unwrap().len(), 5);
    assert!(rep["onboarding"]["storage"]
        .as_str()
        .unwrap()
        .contains("no telemetry"));
    assert!(rep["gallery"][0]["licence"]
        .as_str()
        .unwrap()
        .contains("procedural"));
    for sample in [
        "puzzle_coins",
        "platformer_hop",
        "racer_circuit",
        "story_village",
        "weather_lake",
    ] {
        let (status, raw) = request(
            port,
            "POST",
            "/api/gallery/remix",
            Some(
                &serde_json::json!({"sampleId": sample, "nameFa": "نمونه", "nameEn": "Sample"})
                    .to_string(),
            ),
        );
        assert_eq!(status, 201, "{}: {}", sample, raw);
        let res: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(res["sampleId"], sample);
        assert!(res["project"]["id"].as_str().unwrap().starts_with("proj-"));
        assert!(res["project"]["meta"]["creatorCorner"]["sampleLicence"]
            .as_str()
            .unwrap()
            .contains("procedural"));
        let pid = res["project"]["id"].as_str().unwrap();
        let (s, body) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{body}");
    }
    let (status, raw) = request(
        port,
        "POST",
        "/api/gallery/remix",
        Some(r#"{"sampleId":"missing","nameFa":"x","nameEn":"y"}"#),
    );
    assert_eq!(status, 404, "{raw}");
    let (_, list) = request(port, "GET", "/api/projects", None);
    let list: serde_json::Value = serde_json::from_str(&list).unwrap();
    assert_eq!(list["projects"].as_array().unwrap().len(), 5);
}
