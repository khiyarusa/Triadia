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
fn stage42_http_graph_catalogue_preview_apply_simulate_undo_and_agent_tools() {
    let data = std::env::temp_dir().join(format!("triadia-s42-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"گراف","nameEn":"Graph","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = j(&created)["project"]["id"].as_str().unwrap().to_string();
    let get_proj = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)
    };
    let hash = || get_proj()["hash"].as_str().unwrap().to_string();
    let get_graph = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}/graph"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)
    };
    let initial_hash = hash();
    let g = get_graph();
    assert_eq!(g["active"], false);
    assert_eq!(g["graphs"].as_array().unwrap().len(), 0);
    assert_eq!(g["catalogue"].as_array().unwrap().len(), 18);
    assert_eq!(g["templates"].as_array().unwrap().len(), 4);
    assert_eq!(g["budget"]["maxNodesPerFrame"], 64);
    assert_eq!(g["limits"]["maxNodes"], 64);
    assert_eq!(g["pinKinds"].as_array().unwrap().len(), 4);
    assert_eq!(g["issues"].as_array().unwrap().len(), 0);
    // Balanced preset budget from template: build behaviour-demo config.
    let demo = g["templates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "behaviour-demo")
        .unwrap()
        .clone();
    let cfg = serde_json::json!({
        "schemaVersion": 1,
        "activeGraphId": "behaviour-demo",
        "layoutRtl": false,
        "graphs": [demo],
    });
    // Preview: sentences fa/en, Diff, hash unchanged.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/preview"),
        Some(&serde_json::json!({"graphConfig": cfg}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Graph nodes changed"));
    assert!(pv["preview"]["confirmation"]["required"].as_bool().unwrap());
    assert_eq!(pv["sentencesFa"].as_array().unwrap().len(), 3);
    assert_eq!(pv["sentencesEn"].as_array().unwrap().len(), 3);
    assert!(pv["sentencesFa"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s.as_str().unwrap().contains("سکه")));
    assert_eq!(pv["budget"]["withinBudget"], true);
    assert_eq!(hash(), initial_hash);
    // Unconfirmed apply 409.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/apply"),
        Some(&serde_json::json!({"graphConfig": cfg}).to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    assert_eq!(hash(), initial_hash);
    // Confirmed apply.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/apply"),
        Some(&serde_json::json!({"graphConfig": cfg, "confirmed": true}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let applied_hash = hash();
    assert_ne!(applied_hash, initial_hash);
    let g2 = get_graph();
    assert_eq!(g2["active"], true);
    assert_eq!(g2["activeGraphId"], "behaviour-demo");
    assert_eq!(g2["sentencesFa"].as_array().unwrap().len(), 3);
    assert_eq!(g2["issues"].as_array().unwrap().len(), 0);
    // Simulate demo timeline (for UI live debug). Balanced budget 64.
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
    assert_eq!(sim["summary"]["maxNodesInFrame"], 6);
    assert!(sim["frames"].as_array().unwrap().len() >= 4);
    assert!(sim["fires"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["nodeId"] == "n_check"));
    // Invalid graph (wrong pin type) rejected 422, hash unchanged.
    let mut bad_cfg = cfg.clone();
    bad_cfg["graphs"][0]["edges"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "bad", "from": "n_start", "fromPin": "exec", "to": "n_hello", "toPin": "text"
        }));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/preview"),
        Some(&serde_json::json!({"graphConfig": bad_cfg}).to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    assert_eq!(j(&raw)["error"]["code"], "GRAPH_BAD_EDGE");
    assert_eq!(hash(), applied_hash);
    // Undo apply restores initial hash exactly.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(hash(), initial_hash);
    // Agent tool catalogue includes graph_read / graph_write; agent write needs confirmation.
    let (status, raw) = request(port, "GET", "/api/agent/tools", None);
    assert_eq!(status, 200, "{raw}");
    assert!(raw.contains("graph_read") && raw.contains("graph_write"));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/apply"),
        Some(
            &serde_json::json!({
                "graphConfig": cfg,
                "confirmed": false,
                "actor": {"kind": "agent", "tool": "graph_write", "tokenCost": 12}
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(ce["error"]["tier"], "edit");
    assert_eq!(ce["error"]["cost"], 12);
    assert_eq!(ce["error"]["tool"], "graph_write");
    assert_eq!(hash(), initial_hash);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/graph/apply"),
        Some(
            &serde_json::json!({
                "graphConfig": cfg,
                "confirmed": true,
                "actor": {"kind": "agent", "tool": "graph_write", "tokenCost": 12}
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 200, "{raw}");
    let ar = j(&raw);
    let audit = &ar["outcome"]["audit"];
    assert_eq!(audit["actorKind"], "agent");
    assert_eq!(audit["tool"], "graph_write");
    assert_eq!(audit["tokenCost"], 12);
    assert_eq!(audit["commandKinds"][0], "setGraphConfig");
}
