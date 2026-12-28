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
fn platformer_http_library_apply_agent_reachability_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s25-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/platformer/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "platformer-template-v1");
    assert_eq!(lj["feelPresets"].as_array().unwrap().len(), 3);
    assert_eq!(lj["platformKinds"].as_array().unwrap().len(), 5);
    assert_eq!(lj["hazardKinds"].as_array().unwrap().len(), 5);
    assert!(lj["jumpArcTight"]["maxHeight"].as_f64().unwrap() > 2.8);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"پلتفرمر","nameEn":"Platformer test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let cmds =
        r#"{"commands":[{"type":"applyPlatformerTemplate","variant":"level-pack","seed":25}]}"#;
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
        .contains("Platformer"));
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyPlatformerTemplate","variant":"level-pack","seed":25}],"actor":{"kind":"agent","tool":"platformer_generate_levels","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyPlatformerTemplate","variant":"level-pack","seed":25}],"confirmed":true,"actor":{"kind":"agent","tool":"platformer_generate_levels","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["tool"], "platformer_generate_levels");
    assert_eq!(
        aj["outcome"]["project"]["platformer"]["levels"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        aj["outcome"]["project"]["templateOrigin"],
        "platformer-level-pack-v1"
    );

    let (status, pvj) = request(port, "GET", &format!("/api/projects/{id}/platformer"), None);
    assert_eq!(status, 200, "{pvj}");
    let pj: serde_json::Value = serde_json::from_str(&pvj).unwrap();
    assert_eq!(pj["levels"], 3);
    assert_eq!(pj["reachability"]["valid"], true, "{pj}");
    assert_eq!(pj["reachability"]["levels"][2]["checkedGaps"], 4);
    let (status, rv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/platformer/validate-reachability"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{rv}");
    let rj: serde_json::Value = serde_json::from_str(&rv).unwrap();
    assert_eq!(rj["report"]["valid"], true);
    assert!(rj["report"]["jump"]["distanceFlat"].as_f64().unwrap() > 6.5);

    // Wrong-way edit: unreachable gap rejected atomically, valid tune accepted via agent.
    let mut bad_cfg = pj["config"].clone();
    bad_cfg["levels"][0]["gaps"][0]["gapX"] = serde_json::json!(40.0);
    let (status, bad_res) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/platformer/validate-reachability"),
        Some(&serde_json::json!({"platformer": bad_cfg}).to_string()),
    );
    assert_eq!(status, 200);
    let bj: serde_json::Value = serde_json::from_str(&bad_res).unwrap();
    assert_eq!(bj["report"]["valid"], false);
    let (status, bad_cmd) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setPlatformerConfig","platformer":bad_cfg}],"actor":{"kind":"user"}}).to_string()),
    );
    assert_eq!(status, 422, "{bad_cmd}");
    assert!(bad_cmd.contains("messageFa") && bad_cmd.contains("messageEn"));

    let mut cfg = pj["config"].clone();
    cfg["movement"]["preset"] = serde_json::json!("floaty");
    cfg["movement"]["runSpeed"] = serde_json::json!(6.4);
    cfg["movement"]["jumpHeight"] = serde_json::json!(3.3);
    cfg["movement"]["gravity"] = serde_json::json!(16.0);
    cfg["movement"]["coyoteTime"] = serde_json::json!(0.16);
    cfg["movement"]["jumpBuffer"] = serde_json::json!(0.16);
    cfg["camera"]["lookahead"] = serde_json::json!(3.2);
    cfg["flow"]["maxLives"] = serde_json::json!(5);
    cfg["economy"]["gradeS"] = serde_json::json!(85.0);
    cfg["templateVersion"] = serde_json::json!(0);
    let (status, denied_cfg) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setPlatformerConfig","platformer":cfg}],"actor":{"kind":"agent","tool":"platformer_tune_movement","tokenCost":8}}).to_string()),
    );
    assert_eq!(status, 409, "{denied_cfg}");
    let (status, set) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&serde_json::json!({"commands":[{"type":"setPlatformerConfig","platformer":cfg}],"confirmed":true,"actor":{"kind":"agent","tool":"platformer_tune_movement","tokenCost":8}}).to_string()),
    );
    assert_eq!(status, 200, "{set}");
    let (status, upd) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"updatePlatformerTemplate"}],"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{upd}");
    let uj: serde_json::Value = serde_json::from_str(&upd).unwrap();
    assert_eq!(uj["outcome"]["project"]["platformer"]["templateVersion"], 1);
    assert_eq!(
        uj["outcome"]["project"]["platformer"]["movement"]["preset"],
        "floaty"
    );
    assert_eq!(
        uj["outcome"]["project"]["platformer"]["flow"]["maxLives"],
        5
    );

    for _ in 0..2 {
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
        "platformer_generate_levels",
        "platformer_tune_movement",
        "platformer_place_hazards",
        "platformer_configure_flow",
        "platformer_validate_reachability",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
