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
        .set_read_timeout(Some(Duration::from_secs(30)))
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
fn fps_template_http_library_apply_agent_and_versioning() {
    let data = std::env::temp_dir().join(format!("triadia-s22-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/fps/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateVersion"], 1);
    assert_eq!(lj["variants"].as_array().unwrap().len(), 2);
    assert_eq!(lj["tutorialCards"].as_array().unwrap().len(), 6);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"تیراندازی","nameEn":"FPS test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    // Preview + unconfirmed agent broad confirmation + confirmed apply + undo exact.
    let cmds = r#"{"commands":[{"type":"applyFpsTemplate","variant":"waves"}]}"#;
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["summaryFa"].as_str().unwrap().len() > 2);
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyFpsTemplate","variant":"waves"}],"actor":{"kind":"agent","tool":"fps_create_template","tokenCost":18}}"#,
        ),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyFpsTemplate","variant":"waves"}],"confirmed":true,"actor":{"kind":"agent","tool":"fps_create_template","tokenCost":18}}"#,
        ),
    );
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["tool"], "fps_create_template");
    assert_eq!(
        aj["outcome"]["project"]["fps"]["templateId"],
        "fps-template-v1"
    );
    assert_eq!(
        aj["outcome"]["project"]["fps"]["tutorialCards"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(aj["outcome"]["project"]["templateOrigin"], "fps-waves-v1");

    // Edit controller + crosshair; GET /fps reflects it; update version preserves edits.
    let mut cfg = aj["outcome"]["project"]["fps"].clone();
    cfg["controller"]["mouseSensitivity"] = serde_json::json!(2.1);
    cfg["controller"]["invertY"] = serde_json::json!(true);
    cfg["controller"]["touchControls"] = serde_json::json!(false);
    cfg["crosshair"]["style"] = serde_json::json!("ring");
    cfg["templateVersion"] = serde_json::json!(0);
    cfg["tutorialCards"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["id"] != "tut-hud");
    let (status, set) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setFpsConfig","fps":cfg}],"actor":{"kind":"user"}}).to_string()),
    );
    assert_eq!(status, 200, "{set}");
    let (status, fv) = request(port, "GET", &format!("/api/projects/{id}/fps"), None);
    assert_eq!(status, 200, "{fv}");
    let fj: serde_json::Value = serde_json::from_str(&fv).unwrap();
    assert_eq!(fj["config"]["controller"]["mouseSensitivity"], 2.1);
    assert_eq!(fj["config"]["crosshair"]["style"], "ring");
    assert_eq!(fj["templateActive"], true);
    let hash_before_update = fj["hash"].as_str().unwrap().to_string();
    let (status, updated) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"updateFpsTemplate"}],"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{updated}");
    let uj: serde_json::Value = serde_json::from_str(&updated).unwrap();
    assert_eq!(uj["outcome"]["project"]["fps"]["templateVersion"], 1);
    assert_eq!(
        uj["outcome"]["project"]["fps"]["controller"]["mouseSensitivity"],
        2.1
    );
    assert_eq!(
        uj["outcome"]["project"]["fps"]["crosshair"]["style"],
        "ring"
    );
    assert!(uj["outcome"]["project"]["fps"]["tutorialCards"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "tut-hud"));

    // Undo back through update, edit, template -> exact original hash.
    let (_, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    let (_, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    let (status, undone) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{undone}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&undone).unwrap()["hash"],
        before_hash
    );
    assert_ne!(hash_before_update, before_hash);

    // Range variant through direct user command.
    let (status, range) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyFpsTemplate","variant":"range"}],"actor":{"kind":"user"}}"#,
        ),
    );
    assert_eq!(status, 200, "{range}");
    let rj: serde_json::Value = serde_json::from_str(&range).unwrap();
    assert_eq!(rj["outcome"]["project"]["fps"]["variant"], "range");
    assert_eq!(
        rj["outcome"]["project"]["ai"]["enemies"]
            .as_array()
            .map(|a| a.len())
            .unwrap_or(0),
        0
    );

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for t in [
        "fps_create_template",
        "fps_configure_controller",
        "fps_configure_viewmodel",
        "fps_update_template",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
