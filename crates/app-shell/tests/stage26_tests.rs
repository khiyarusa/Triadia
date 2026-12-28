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
fn vfx_http_library_apply_agent_budget_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s26-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/vfx/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "vfx-board-v1");
    assert_eq!(lj["presets"].as_array().unwrap().len(), 10);
    assert_eq!(lj["budgets"]["weak"]["maxParticles"], 260);
    assert_eq!(lj["godotMapping"].as_array().unwrap().len(), 8);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"جلوه‌ها","nameEn":"VFX test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    // Weak preset so budget caps are exercised.
    request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"setPreset","preset":"weak"}],"actor":{"kind":"user"}}"#),
    );
    let cmds = r#"{"commands":[{"type":"applyVfxTemplate","variant":"board","seed":26}]}"#;
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("VFX"));
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyVfxTemplate","variant":"board","seed":26}],"actor":{"kind":"agent","tool":"vfx_apply_board","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyVfxTemplate","variant":"board","seed":26}],"confirmed":true,"actor":{"kind":"agent","tool":"vfx_apply_board","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["tool"], "vfx_apply_board");
    assert_eq!(
        aj["outcome"]["project"]["vfx"]["emitters"]
            .as_array()
            .unwrap()
            .len(),
        10
    );
    assert_eq!(aj["outcome"]["project"]["vfx"]["weather"]["kind"], "rain");
    assert_eq!(aj["outcome"]["project"]["templateOrigin"], "vfx-board-v1");

    let (status, vj) = request(port, "GET", &format!("/api/projects/{id}/vfx"), None);
    assert_eq!(status, 200, "{vj}");
    let v: serde_json::Value = serde_json::from_str(&vj).unwrap();
    assert_eq!(v["stats"]["preset"], "weak");
    assert_eq!(v["stats"]["requestedParticles"], 640);
    assert_eq!(v["stats"]["cappedParticles"], 256);
    assert_eq!(v["stats"]["weatherParticles"], 180);
    assert_eq!(v["stats"]["withinBudget"], true);
    assert_eq!(v["budgets"]["ultra"]["maxParticles"], 3000);
    let (status, bc) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/vfx/budget-check"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{bc}");
    let bj: serde_json::Value = serde_json::from_str(&bc).unwrap();
    assert_eq!(bj["stats"]["cappedParticles"], 256);
    assert!(bj["messageFa"].as_str().unwrap().contains("VFX"));

    let mut cfg = v["config"].clone();
    cfg["emitters"][0]["amount"] = serde_json::json!(95);
    cfg["emitters"][0]["sizeCurve"]["easing"] = serde_json::json!("ease_in_out");
    cfg["weather"]["kind"] = serde_json::json!("snow");
    cfg["weather"]["density"] = serde_json::json!(0.4);
    cfg["accessibility"]["flashIntensityCap"] = serde_json::json!(0.2);
    cfg["templateVersion"] = serde_json::json!(0);
    let (status, denied_cfg) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setVfxConfig","vfx":cfg}],"actor":{"kind":"agent","tool":"vfx_tune_curves","tokenCost":8}}).to_string()));
    assert_eq!(status, 409, "{denied_cfg}");
    let (status, set) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setVfxConfig","vfx":cfg}],"confirmed":true,"actor":{"kind":"agent","tool":"vfx_tune_curves","tokenCost":8}}).to_string()));
    assert_eq!(status, 200, "{set}");
    let (status, upd) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"updateVfxTemplate"}],"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{upd}");
    let uj: serde_json::Value = serde_json::from_str(&upd).unwrap();
    assert_eq!(uj["outcome"]["project"]["vfx"]["templateVersion"], 1);
    assert_eq!(uj["outcome"]["project"]["vfx"]["weather"]["kind"], "snow");
    assert_eq!(
        uj["outcome"]["project"]["vfx"]["accessibility"]["flashIntensityCap"],
        0.2
    );

    let mut bad = uj["outcome"]["project"]["vfx"].clone();
    bad["emitters"][0]["amount"] = serde_json::json!(0);
    bad["weather"]["kind"] = serde_json::json!("hail");
    let (status, bad_res) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setVfxConfig","vfx":bad}],"actor":{"kind":"user"}}).to_string()));
    assert_eq!(status, 422, "{bad_res}");
    assert!(bad_res.contains("messageFa") && bad_res.contains("messageEn"));

    // Undo update, set config, apply template, set preset -> exact initial hash.
    for _ in 0..3 {
        let (st, _) = request(
            port,
            "POST",
            &format!("/api/projects/{id}/undo"),
            Some("{}"),
        );
        assert_eq!(st, 200);
    }
    let (status, undone) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{undone}");
    let uj2: serde_json::Value = serde_json::from_str(&undone).unwrap();
    // Note: setting preset was before apply; after 4 undos we are at before-hash (pre-setPreset was before_hash).
    assert_eq!(uj2["hash"], before_hash);

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for t in [
        "vfx_apply_board",
        "vfx_apply_preset",
        "vfx_tune_curves",
        "vfx_place_weather",
        "vfx_budget_check",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
