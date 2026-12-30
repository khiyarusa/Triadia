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
fn stage44_http_material_graph_report_preview_apply_undo_fallback_and_agent() {
    let data = std::env::temp_dir().join(format!("triadia-s44-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"متریال","nameEn":"Material","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = j(&created)["project"]["id"].as_str().unwrap().to_string();
    let hash = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)["hash"].as_str().unwrap().to_string()
    };
    let h0 = hash();
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/material-graph"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let mr = j(&raw);
    assert_eq!(mr["templates"].as_array().unwrap().len(), 6);
    assert_eq!(mr["nodeCatalog"].as_array().unwrap().len(), 12);
    assert_eq!(mr["limits"]["maxNodes"], 32);
    assert_eq!(mr["renderer"], "mobile");
    assert!(mr["srgbNoteEn"].as_str().unwrap().contains("sRGB"));
    assert!(mr["meshNodes"].as_array().unwrap().len() > 5);
    let node_id = mr["meshNodes"][1]["id"].as_str().unwrap().to_string();
    let lava = mr["templates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "lava")
        .unwrap()
        .clone();
    let mk_cfg = |g: serde_json::Value, node: &str| {
        serde_json::json!({
            "schemaVersion": 1,
            "activeGraphId": g["id"],
            "graphs": [g],
            "assignments": [{"nodeId": node, "graphId": "lava"}]
        })
    };
    let cfg = mk_cfg(lava.clone(), &node_id);
    // Preview: diff, compiled shader, cost, sentences fa/en, hash unchanged.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/preview"),
        Some(&serde_json::json!({"materialGraphConfig": cfg}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("material graph(s) added"));
    assert!(pv["compiled"]["godotShader"]
        .as_str()
        .unwrap()
        .contains("shader_type spatial;"));
    assert!(pv["compiled"]["cost"]["withinBudget"].as_bool().unwrap());
    assert_eq!(pv["compiled"]["cost"]["noiseLayers"], 1);
    assert_eq!(pv["sentencesFa"].as_array().unwrap().len(), 1);
    assert_eq!(pv["sentencesEn"].as_array().unwrap().len(), 1);
    assert!(pv["sentencesFa"][0]
        .as_str()
        .unwrap()
        .contains("سطح متریال"));
    assert_ne!(pv["sentencesFa"][0], pv["sentencesEn"][0]);
    assert_eq!(hash(), h0);
    // Invalid edge 422 with node-level fa/en hint.
    let mut bad = cfg.clone();
    bad["graphs"][0]["edges"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "bad", "from": "r", "fromPin": "roughness", "to": "out", "toPin": "emission"
        }));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/preview"),
        Some(&serde_json::json!({"materialGraphConfig": bad}).to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    let be = j(&raw);
    assert_eq!(be["error"]["code"], "MATERIAL_GRAPH_BAD_EDGE");
    assert!(be["error"]["messageFa"].as_str().unwrap().contains("نوع"));
    assert!(!be["error"]["hintEn"].as_str().unwrap().is_empty());
    assert_eq!(hash(), h0);
    // Unconfirmed apply 409, confirmed apply audit + report.
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/apply"),
        Some(&serde_json::json!({"materialGraphConfig": cfg}).to_string()),
    );
    assert_eq!(status, 409);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/apply"),
        Some(&serde_json::json!({"materialGraphConfig": cfg, "confirmed": true}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ap = j(&raw);
    assert_eq!(
        ap["outcome"]["audit"]["commandKinds"][0],
        "setMaterialGraphConfig"
    );
    let h1 = hash();
    assert_ne!(h1, h0);
    // Undo restores hash.
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200);
    assert_eq!(hash(), h0);
    // Weak preset glass -> Compatibility fallback warning.
    let _ = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(
            r#"{"commands":[{"type":"setPreset","preset":"weak"}],"confirmed":true,"actor":{"kind":"user"}}"#,
        ),
    );
    let glass = mr["templates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "glass")
        .unwrap()
        .clone();
    let mut gcfg = mk_cfg(glass, &node_id);
    gcfg["graphs"][0]["id"] = serde_json::json!("glass");
    gcfg["activeGraphId"] = serde_json::json!("glass");
    gcfg["assignments"][0]["graphId"] = serde_json::json!("glass");
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/preview"),
        Some(&serde_json::json!({"materialGraphConfig": gcfg}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let gp = j(&raw);
    assert_eq!(gp["compiled"]["cost"]["compatibilityFallback"], true);
    assert!(!gp["compiled"]["godotShader"]
        .as_str()
        .unwrap()
        .contains("hint_screen_texture"));
    // Agent apply needs confirmation with preview and edit tier; confirmed succeeds with audit.
    let h2 = hash();
    let agent_un = serde_json::json!({"materialGraphConfig": gcfg, "confirmed": false, "actor": {"kind": "agent", "tool": "material_graph_write", "tokenCost": 12}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/apply"),
        Some(&agent_un.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(ce["error"]["tool"], "material_graph_write");
    assert_eq!(ce["error"]["cost"], 12);
    assert!(ce["error"]["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("material graph(s) added"));
    assert_eq!(hash(), h2);
    let agent_ok = serde_json::json!({"materialGraphConfig": gcfg, "confirmed": true, "actor": {"kind": "agent", "tool": "material_graph_write", "tokenCost": 12}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/material-graph/apply"),
        Some(&agent_ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ao = j(&raw);
    assert_eq!(ao["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(ao["outcome"]["audit"]["tool"], "material_graph_write");
    let (_, traw) = request(port, "GET", "/api/agent/tools", None);
    assert!(traw.contains("material_graph_read") && traw.contains("material_graph_write"));
}
