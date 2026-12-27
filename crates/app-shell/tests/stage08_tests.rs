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
        .set_read_timeout(Some(Duration::from_secs(10)))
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

fn boot(data: &std::path::Path) -> (u16, ChildGuard) {
    let _ = std::fs::remove_dir_all(data);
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
    let guard = ChildGuard(child);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline, "server did not boot");
        std::thread::sleep(Duration::from_millis(100));
    }
    (port, guard)
}

#[test]
fn play_tweak_is_non_persistent_and_parity_errors_are_bilingual() {
    let data = std::env::temp_dir().join(format!("triadia-s08-e2e-{}", std::process::id()));
    let (port, _guard) = boot(&data);
    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(
            &serde_json::json!({
                "nameFa": "آزمایش اجرا",
                "nameEn": "Play test",
                "template": "slice"
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 201, "create failed: {created}");
    let created_json: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = created_json["project"]["id"].as_str().unwrap().to_string();
    let node_id = created_json["project"]["scenes"][0]["nodes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_json: serde_json::Value = serde_json::from_str(&before).unwrap();
    let hash_before = before_json["hash"].as_str().unwrap().to_string();

    // Live tweak writes only the non-persistent channel, never IR.
    let (status, tweaked) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/play/tweak"),
        Some(
            &serde_json::json!({
                "entityId": node_id,
                "property": "position_y",
                "value": 2.5
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 200, "tweak failed: {tweaked}");
    let tweaked_json: serde_json::Value = serde_json::from_str(&tweaked).unwrap();
    assert_eq!(tweaked_json["tweak"]["applied"], true);
    assert_eq!(tweaked_json["tweak"]["persistent"], false);
    assert!(tweaked_json["tweak"]["noteFa"].as_str().unwrap().len() > 5);
    let (_, after) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let after_json: serde_json::Value = serde_json::from_str(&after).unwrap();
    assert_eq!(after_json["hash"].as_str().unwrap(), hash_before);

    let (status, bad_prop) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/play/tweak"),
        Some(
            &serde_json::json!({
                "entityId": node_id,
                "property": "script",
                "value": "evil"
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 422);
    assert!(bad_prop.contains("TWEAK_PROPERTY_NOT_ALLOWED"));
    assert!(bad_prop.contains("messageFa") && bad_prop.contains("messageEn"));

    let (status, bad_entity) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/play/tweak"),
        Some(
            &serde_json::json!({
                "entityId": "missing-entity",
                "property": "position_y",
                "value": 1.0
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 404);
    assert!(bad_entity.contains("ENTITY_NOT_FOUND"));

    // Status when idle is bilingual and reports no session.
    let (status, idle) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/play/status"),
        None,
    );
    assert_eq!(status, 200);
    let idle_json: serde_json::Value = serde_json::from_str(&idle).unwrap();
    assert_eq!(idle_json["running"], false);
    assert!(idle_json["messageFa"].as_str().unwrap().contains("اجرا"));
    assert!(idle_json["messageEn"].as_str().unwrap().contains("Play"));

    // Parity rejects corrupt editor input with bilingual errors.
    let (status, bad_b64) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/play/parity"),
        Some(&serde_json::json!({ "editorPngBase64": "@@@" }).to_string()),
    );
    assert_eq!(status, 400);
    assert!(bad_b64.contains("PARITY_BAD_BASE64"));
    let (status, bad_png) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/play/parity"),
        Some(&serde_json::json!({ "editorPngBase64": "bm90IGEgcG5n" }).to_string()),
    );
    assert_eq!(status, 422);
    assert!(bad_png.contains("PARITY_BAD_PNG"));
    assert!(bad_png.contains("messageFa") && bad_png.contains("messageEn"));

    // Agent Play tool is catalogued with fa/en name and no confirmation needed.
    let (status, tools) = request(port, "GET", "/api/agent/tools", None);
    assert_eq!(status, 200);
    let tools_json: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let play_tool = tools_json["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "play_test")
        .expect("play_test tool catalogued");
    assert!(!play_tool["nameFa"].as_str().unwrap().is_empty());
    assert!(!play_tool["nameEn"].as_str().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&data);
}
