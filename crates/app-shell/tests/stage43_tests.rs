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
fn request_raw(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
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
            let size_str = String::from_utf8_lossy(&rest[..pos]);
            let size = usize::from_str_radix(size_str.trim(), 16).unwrap_or(0);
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
    (status, body)
}
fn request(port: u16, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let (s, b) = request_raw(port, method, path, body.unwrap_or("").as_bytes());
    (s, String::from_utf8_lossy(&b).into_owned())
}
fn j(raw: &str) -> serde_json::Value {
    serde_json::from_str(raw).unwrap()
}

#[test]
fn stage43_http_code_report_preview_translated_errors_apply_history_agent_and_hybrid_sim() {
    let data = std::env::temp_dir().join(format!("triadia-s43-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"کد","nameEn":"Code","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = j(&created)["project"]["id"].as_str().unwrap().to_string();
    let hash = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)["hash"].as_str().unwrap().to_string()
    };
    let h0 = hash();
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/code"), None);
    assert_eq!(status, 200, "{raw}");
    let cr = j(&raw);
    assert_eq!(cr["language"], "gdscript-safe-subset");
    assert_eq!(cr["snippets"].as_array().unwrap().len(), 3);
    assert_eq!(cr["apiHelp"].as_array().unwrap().len(), 7);
    assert_eq!(cr["limits"]["maxRuntimeOps"], 5000);
    assert!(cr["runtimeErrors"]["syntax"]["fa"]
        .as_str()
        .unwrap()
        .contains("خطا"));
    assert!(cr["runtimeErrors"]["syntax"]["en"]
        .as_str()
        .unwrap()
        .contains("syntax"));
    // Malicious code rejected with translated beginner error + hint, no raw compiler text.
    let bad = serde_json::json!({
        "codeConfig": {"schemaVersion": 1, "modules": [{
            "id": "bad", "nameFa": "بد", "nameEn": "Bad", "language": "gdscript-safe-subset",
            "source": "func on_start():\n    FileAccess.open(\"secret.txt\")\n",
            "enabled": true
        }]}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/preview"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    let be = j(&raw);
    assert_eq!(be["error"]["code"], "CODE_BANNED_API");
    assert_eq!(be["error"]["line"], 2);
    assert!(be["error"]["messageFa"].as_str().unwrap().contains("فایل"));
    assert!(be["error"]["messageEn"].as_str().unwrap().contains("file"));
    assert!(!be["error"]["hintFa"].as_str().unwrap().is_empty());
    assert!(!be["error"]["hintEn"].as_str().unwrap().is_empty());
    assert!(!raw.contains("Parser Error"));
    assert_eq!(hash(), h0);
    // Apply hybrid demo graph template from graph report.
    let (_, graw) = request(port, "GET", &format!("/api/projects/{pid}/graph"), None);
    let gr = j(&graw);
    let hybrid = gr["templates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "hybrid-demo")
        .unwrap()
        .clone();
    let gcfg = serde_json::json!({
        "schemaVersion": 1, "activeGraphId": "hybrid-demo", "layoutRtl": false, "graphs": [hybrid]
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/apply"),
        Some(&serde_json::json!({"graphConfig": gcfg, "confirmed": true}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    // Preview safe hybrid code module.
    let snippet = cr["snippets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "graph-bridge")
        .unwrap();
    let code_cfg = serde_json::json!({
        "schemaVersion": 1,
        "modules": [{
            "id": "hybrid-demo-code", "nameFa": "کد نمایشی ترکیبی", "nameEn": "Hybrid demo code",
            "language": "gdscript-safe-subset", "source": snippet["source"],
            "enabled": true, "history": []
        }]
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/preview"),
        Some(&serde_json::json!({"codeConfig": code_cfg}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("code module(s) added"));
    assert!(pv["preview"]["confirmation"]["required"].as_bool().unwrap());
    assert_eq!(pv["analyses"][0]["analysis"]["valid"], true);
    assert_eq!(
        pv["analyses"][0]["analysis"]["functions"][0]["name"],
        "award_coin"
    );
    // Unconfirmed apply 409, confirmed apply records audit; agent gate.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/apply"),
        Some(&serde_json::json!({"codeConfig": code_cfg}).to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/apply"),
        Some(&serde_json::json!({"codeConfig": code_cfg, "confirmed": true}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ap = j(&raw);
    assert_eq!(ap["outcome"]["audit"]["commandKinds"][0], "setCodeConfig");
    assert_eq!(ap["report"]["modules"][0]["analysis"]["valid"], true);
    let h1 = hash();
    // Simulate hybrid graph+code: same state as graph-only behaviour demo.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/simulate"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{raw}");
    let sim = j(&raw);
    assert_eq!(sim["summary"]["score"], 24.0);
    assert_eq!(sim["summary"]["won"], true);
    assert_eq!(sim["summary"]["sounds"].as_array().unwrap().len(), 2);
    assert_eq!(sim["summary"]["spawned"].as_array().unwrap().len(), 1);
    assert_eq!(sim["summary"]["messages"][0], "mission");
    assert_eq!(sim["summary"]["codeErrors"].as_array().unwrap().len(), 0);
    // Change module -> history snapshot captured; undo restores exact hash.
    let mut code_cfg2 = code_cfg.clone();
    code_cfg2["modules"][0]["source"] = serde_json::json!(
        "func award_coin():\n    api_add_score(15)\n    api_set_var(\"coins\", api_get_var(\"coins\") + 1)\n    api_play_sound(\"pickup\")\n    api_trigger_graph(\"start_timer\")\n"
    );
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/apply"),
        Some(&serde_json::json!({"codeConfig": code_cfg2, "confirmed": true}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ap2 = j(&raw);
    assert!(ap2["outcome"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("changed"));
    let hist = ap2["report"]["modules"][0]["history"].as_array().unwrap();
    assert_eq!(hist.len(), 1);
    assert!(hist[0]["source"]
        .as_str()
        .unwrap()
        .contains("api_add_score(12)"));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(hash(), h1);
    // Agent code_write gate: unconfirmed 409 with preview, confirmed audit actor agent.
    let mut agent_cfg = code_cfg.clone();
    agent_cfg["modules"][0]["source"] = serde_json::json!(
        "func award_coin():\n    api_add_score(12)\n    api_set_var(\"coins\", api_get_var(\"coins\") + 1)\n    api_play_sound(\"pickup\")\n    api_trigger_graph(\"start_timer\")\n    api_log(\"agent\")\n"
    );
    let agent = serde_json::json!({
        "codeConfig": agent_cfg,
        "confirmed": false,
        "actor": {"kind": "agent", "tool": "code_write", "tokenCost": 12}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/apply"),
        Some(&agent.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(ce["error"]["tool"], "code_write");
    assert_eq!(ce["error"]["cost"], 12);
    assert!(ce["error"]["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("code module"));
    assert_eq!(hash(), h1);
    let agent_ok = serde_json::json!({
        "codeConfig": agent_cfg,
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "code_write", "tokenCost": 12}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/code/apply"),
        Some(&agent_ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ao = j(&raw);
    assert_eq!(ao["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(ao["outcome"]["audit"]["tool"], "code_write");
    let (_, traw) = request(port, "GET", "/api/agent/tools", None);
    assert!(traw.contains("code_read") && traw.contains("code_write"));
}
