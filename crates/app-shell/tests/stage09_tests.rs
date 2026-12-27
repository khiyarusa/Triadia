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

#[test]
fn export_gates_confirmation_missing_templates_and_never_mutates_ir() {
    let data = std::env::temp_dir().join(format!("triadia-s09-e2e-{}", std::process::id()));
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
        .env("TRIADIA_TEMPLATES_DIR", data.join("no-templates-here"))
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
    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(
            &serde_json::json!({
                "nameFa": "خروجی", "nameEn": "Export test", "template": "slice"
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 201, "create failed: {created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    // Bad target is a bilingual 400.
    let (status, bad) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/export/start"),
        Some(r#"{"target":"macos"}"#),
    );
    assert_eq!(status, 400);
    assert!(
        bad.contains("EXPORT_BAD_TARGET") && bad.contains("messageFa") && bad.contains("messageEn")
    );

    // Agent actions are confirmation-gated.
    let (status, ag) = request(port, "POST", &format!("/api/projects/{id}/export/start"), Some(&serde_json::json!({
        "target": "windows", "actor": { "kind": "agent", "tool": "export_build", "tokenCost": 20 }
    }).to_string()));
    assert_eq!(status, 409, "{ag}");
    assert!(ag.contains("CONFIRMATION_REQUIRED"));
    assert!(ag.contains("ایجنت") && ag.contains("confirmation"));

    // Existing build overwrite is confirmation-gated too.
    let out_dir = data.join(format!("projects/{id}.triadia/exports/windows/build"));
    std::fs::create_dir_all(&out_dir).unwrap();
    std::fs::write(out_dir.join("old.exe"), b"old").unwrap();
    let (status, ow) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/export/start"),
        Some(r#"{"target":"windows","actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 409, "{ow}");
    assert!(ow.contains("CONFIRMATION_REQUIRED"));

    // Confirmed export runs as a background job and reports missing templates fa/en.
    let (status, started) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/export/start"),
        Some(r#"{"target":"windows","confirmed":true,"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{started}");
    assert!(started.contains("jobId") && started.contains("\"status\":\"running\""));
    let mut snap = serde_json::Value::Null;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(100));
        let (_, s) = request(
            port,
            "GET",
            &format!("/api/projects/{id}/export/status"),
            None,
        );
        snap = serde_json::from_str::<serde_json::Value>(&s).unwrap();
        if snap["job"]["status"] != "running" {
            break;
        }
    }
    assert_eq!(snap["job"]["status"], "error", "{snap}");
    assert_eq!(snap["job"]["error"]["code"], "TEMPLATES_MISSING");
    assert!(snap["job"]["error"]["messageFa"]
        .as_str()
        .unwrap()
        .contains("قالب"));
    assert!(snap["job"]["error"]["messageEn"]
        .as_str()
        .unwrap()
        .contains("templates"));
    assert!(snap["job"]["error"]["suggestionFa"].as_str().unwrap().len() > 5);
    // The previous build survived the failed export (failure is atomic).
    assert!(out_dir.join("old.exe").exists());

    // Export never mutates IR.
    let (_, after) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let after_hash = serde_json::from_str::<serde_json::Value>(&after).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(before_hash, after_hash);

    // Agent export tool is catalogued with fa/en names, cost and Broad confirmation.
    let (status, tools) = request(port, "GET", "/api/agent/tools", None);
    assert_eq!(status, 200);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let t = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "export_build")
        .expect("export_build catalogued");
    assert!(!t["nameFa"].as_str().unwrap().is_empty() && !t["nameEn"].as_str().unwrap().is_empty());
    assert_eq!(t["confirmation"], "broad");
    assert!(t["costEstimateTokens"].as_u64().unwrap() > 0);

    // Export presets edit through Command Bus with preview Diff and exact Undo.
    let (_, proj) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let pj: serde_json::Value = serde_json::from_str(&proj).unwrap();
    let mut exp = pj["project"]["settings"]["export"].clone();
    exp["windows"]["name"] = "slice-v2".into();
    exp["android"]["packageId"] = "com.triadia.slice".into();
    let cmds = serde_json::json!([{ "type": "setExportSettings", "export": exp }]);
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&serde_json::json!({ "commands": cmds }).to_string()),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert_eq!(pvj["preview"]["diff"]["changed"], true);
    assert!(!pvj["preview"]["diff"]["summaryFa"]
        .as_str()
        .unwrap()
        .is_empty());
    assert!(pvj["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Export settings"));
    let (status, applied) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({
        "commands": cmds, "confirmed": true, "actor": { "kind": "agent", "tool": "export_build", "tokenCost": 15 }
    }).to_string()));
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["actorKind"], "agent");
    assert_ne!(aj["hash"].as_str().unwrap(), before_hash);
    let (status, undone) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{undone}");
    let uj: serde_json::Value = serde_json::from_str(&undone).unwrap();
    assert_eq!(uj["hash"].as_str().unwrap(), before_hash);
    let _ = std::fs::remove_dir_all(&data);
}
