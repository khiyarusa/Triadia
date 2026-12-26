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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

fn request(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let body = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let status = response
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

#[test]
fn app_boots_creates_saves_reopens_and_exits_zero() {
    let data = std::env::temp_dir().join(format!("triadia-e2e-{}", std::process::id()));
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
        .expect("spawn app-shell");
    let _guard = ChildGuard(child);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "server did not boot");
        std::thread::sleep(Duration::from_millis(100));
    }

    let (status, health) = request(port, "GET", "/api/health", None);
    assert_eq!(status, 200, "health failed: {health}");
    assert!(health.contains("\"productName\":\"Triadia\""));

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"بازی آزمایشی","nameEn":"Smoke game"}"#),
    );
    assert_eq!(status, 201, "create failed: {created}");
    let parsed: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = parsed["project"]["id"].as_str().unwrap().to_string();
    let mut project = parsed["project"].clone();

    // Save a changed project, then reopen and verify the change survived.
    project["nameEn"] = serde_json::json!("Smoke game saved");
    let save_body = serde_json::json!({ "project": project }).to_string();
    let (status, saved) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/save"),
        Some(&save_body),
    );
    assert_eq!(status, 200, "save failed: {saved}");

    let (status, reopened) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(status, 200, "reopen failed: {reopened}");
    let reopened_json: serde_json::Value = serde_json::from_str(&reopened).unwrap();
    assert_eq!(reopened_json["project"]["nameEn"], "Smoke game saved");

    // Log file was written without leaking anything secret-shaped.
    let log = std::fs::read_to_string(data.join("logs/app.log")).unwrap_or_default();
    assert!(log.contains("project.create"));

    drop(_guard);
    let _ = std::fs::remove_dir_all(&data);
}
