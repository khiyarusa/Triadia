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
fn racing_template_http_library_apply_agent_laps_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s23-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/racing/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "racing-template-v1");
    assert_eq!(lj["handlingPresets"].as_array().unwrap().len(), 3);
    assert_eq!(lj["vehicleKinds"].as_array().unwrap().len(), 3);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"مسابقه","nameEn":"Race test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    let cmds = r#"{"commands":[{"type":"applyRacingTemplate","variant":"circuit","seed":23}]}"#;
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
            r#"{"commands":[{"type":"applyRacingTemplate","variant":"circuit","seed":23}],"actor":{"kind":"agent","tool":"racing_generate_track","tokenCost":18}}"#,
        ),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyRacingTemplate","variant":"circuit","seed":23}],"confirmed":true,"actor":{"kind":"agent","tool":"racing_generate_track","tokenCost":18}}"#,
        ),
    );
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["tool"], "racing_generate_track");
    assert_eq!(aj["outcome"]["project"]["racing"]["track"]["seed"], 23);
    assert_eq!(
        aj["outcome"]["project"]["racing"]["track"]["checkpoints"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        aj["outcome"]["project"]["racing"]["aiRacers"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        aj["outcome"]["project"]["templateOrigin"],
        "racing-circuit-v1"
    );

    let (status, rv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/racing/validate-laps"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{rv}");
    let lv: serde_json::Value = serde_json::from_str(&rv).unwrap();
    assert_eq!(lv["validation"]["valid"], true, "{lv}");
    assert_eq!(lv["validation"]["lapsCompleted"], 3);
    assert_eq!(lv["validation"]["lapTimeSecs"], 6.0);
    let (status, rs) = request(port, "GET", &format!("/api/projects/{id}/racing"), None);
    assert_eq!(status, 200, "{rs}");
    let rj: serde_json::Value = serde_json::from_str(&rs).unwrap();
    assert_eq!(rj["samples"], 24);
    assert_eq!(rj["checkpoints"].as_array().unwrap().len(), 6);

    // Tune handling + validate custom wrong-way sequence.
    let mut cfg = rj["config"].clone();
    cfg["vehicle"]["preset"] = serde_json::json!("drift");
    cfg["vehicle"]["steering"] = serde_json::json!(2.1);
    cfg["camera"]["kickAmount"] = serde_json::json!(18.0);
    cfg["templateVersion"] = serde_json::json!(0);
    let (status, set) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setRacingConfig","racing":cfg}],"actor":{"kind":"user"}}).to_string()),
    );
    assert_eq!(status, 200, "{set}");
    let (status, upd) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"updateRacingTemplate"}],"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{upd}");
    let uj: serde_json::Value = serde_json::from_str(&upd).unwrap();
    assert_eq!(uj["outcome"]["project"]["racing"]["templateVersion"], 1);
    assert_eq!(
        uj["outcome"]["project"]["racing"]["vehicle"]["steering"],
        2.1
    );
    assert_eq!(
        uj["outcome"]["project"]["racing"]["camera"]["kickAmount"],
        18.0
    );

    let (_, badlap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/racing/validate-laps"),
        Some(r#"{"passed":[4,8,12,16,20,0],"laps":1,"stepSecs":0.5}"#),
    );
    let bj: serde_json::Value = serde_json::from_str(&badlap).unwrap();
    assert_eq!(bj["validation"]["valid"], true);
    let (_, shortcut) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/racing/validate-laps"),
        Some(r#"{"passed":[4,12,16,20,0],"laps":1,"stepSecs":0.5}"#),
    );
    let sj: serde_json::Value = serde_json::from_str(&shortcut).unwrap();
    assert_eq!(sj["validation"]["valid"], false);
    assert!(sj["validation"]["shortcutRejected"].as_u64().unwrap() > 0);

    // Undo update, set config, apply template -> exact original hash.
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

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for t in [
        "racing_generate_track",
        "racing_place_checkpoints",
        "racing_tune_handling",
        "racing_validate_laps",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
