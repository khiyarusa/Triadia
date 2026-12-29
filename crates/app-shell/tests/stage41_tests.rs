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
fn stage41_http_plugin_sandbox_install_prompt_run_undo_revoke_and_agent_gate() {
    let data = std::env::temp_dir().join(format!("triadia-s41-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"افزونه","nameEn":"Plugins","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = j(&created)["project"]["id"].as_str().unwrap().to_string();
    let get_proj = || {
        let (s, r) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        assert_eq!(s, 200, "{r}");
        j(&r)
    };
    let nodes = || {
        get_proj()["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len()
    };
    let hash = || get_proj()["hash"].as_str().unwrap().to_string();
    let initial_hash = hash();
    let nodes0 = nodes();

    // GET plugins: catalog, sandbox honesty, limits, no missing.
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/plugins"), None);
    assert_eq!(status, 200, "{raw}");
    let pj = j(&raw);
    assert_eq!(pj["catalog"].as_array().unwrap().len(), 3);
    assert_eq!(pj["installed"].as_array().unwrap().len(), 0);
    assert_eq!(pj["sandbox"]["nativeCode"], false);
    assert_eq!(pj["sandbox"]["fileAccess"], false);
    assert_eq!(pj["sandbox"]["networkAccess"], false);
    assert_eq!(pj["sandbox"]["sceneAccess"], "command-bus-only");
    assert_eq!(pj["limits"]["maxSteps"], 2000);
    assert_eq!(pj["limits"]["maxWallMs"], 120);
    assert_eq!(pj["missing"].as_array().unwrap().len(), 0);
    let kinds: Vec<&str> = pj["catalog"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| c["entryPoints"].as_array().unwrap().iter())
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"generator"));
    assert!(kinds.contains(&"exporter_tweak"));
    assert!(kinds.contains(&"panel"));

    // Preview install: prompt with permissions, licence, hash, unsigned; hash unchanged.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/preview"),
        Some(r#"{"action":"install","pluginId":"starlight-generator"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert_eq!(pv["prompt"]["signature"], "unsigned");
    assert_eq!(pv["prompt"]["licence"], "MIT");
    assert_eq!(
        pv["prompt"]["requestedPermissions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(pv["prompt"]["requestedPermissions"][0]["id"], "edit_scene");
    assert!(pv["prompt"]["bilingualPromptFa"]
        .as_str()
        .unwrap()
        .contains("افزونه"));
    assert!(pv["prompt"]["bilingualPromptEn"]
        .as_str()
        .unwrap()
        .contains("Plugin"));
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("plugin"));
    assert_eq!(hash(), initial_hash);

    // Unknown permission is rejected before any change.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(
            r#"{"action":"install","pluginId":"starlight-generator","grantedPermissions":["network"],"confirmed":true}"#,
        ),
    );
    assert_eq!(status, 422, "{raw}");
    assert_eq!(j(&raw)["error"]["code"], "PLUGIN_PERMISSION_UNDECLARED");
    assert_eq!(hash(), initial_hash);

    // Unconfirmed install requires confirmation (409) and changes nothing.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(r#"{"action":"install","pluginId":"starlight-generator"}"#),
    );
    assert_eq!(status, 409, "{raw}");
    assert_eq!(hash(), initial_hash);

    // Confirmed install records source, licence, sha256, unsigned and audit.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(r#"{"action":"install","pluginId":"starlight-generator","confirmed":true}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let ap = j(&raw);
    let sha = ap["outcome"]["audit"]["assetHash"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(sha.len(), 64);
    assert_eq!(ap["outcome"]["audit"]["licence"], "MIT");
    assert_eq!(ap["prompt"]["signature"], "unsigned");
    let after_install_hash = hash();
    assert_ne!(after_install_hash, initial_hash);
    // Unknown plugin 404.
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/preview"),
        Some(r#"{"action":"install","pluginId":"nope-plugin"}"#),
    );
    assert_eq!(status, 404);

    // Run generator with preview -> diff but hash unchanged; then real run -> +4 nodes and Undo exact.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"starlight-generator","entryId":"lanterns","preview":true}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let rv = j(&raw);
    assert_eq!(rv["status"], "ok");
    assert_eq!(rv["sceneChanged"], false);
    assert_eq!(hash(), after_install_hash);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"starlight-generator","entryId":"lanterns"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let rr = j(&raw);
    assert_eq!(rr["status"], "ok");
    assert_eq!(rr["sceneChanged"], true);
    assert_eq!(rr["commands"], 4);
    assert_eq!(rr["outcome"]["audit"]["actorKind"], "plugin");
    assert_eq!(
        rr["outcome"]["audit"]["tool"],
        "starlight-generator:lanterns"
    );
    assert_eq!(nodes(), nodes0 + 4);
    let scene_hash = hash();
    assert_ne!(scene_hash, after_install_hash);
    let project = get_proj();
    let tagged = project["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| {
            n["tags"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t.as_str().unwrap() == "plugin:starlight-generator:lanterns")
        })
        .count();
    assert_eq!(tagged, 4);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(nodes(), nodes0);
    assert_eq!(hash(), after_install_hash);

    // Install panel and exporter tweak; run both.
    for id in ["scene-summary-panel", "export-credit-note"] {
        let (status, raw) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/plugins/apply"),
            Some(
                &serde_json::json!({"action":"install","pluginId":id,"confirmed":true}).to_string(),
            ),
        );
        assert_eq!(status, 200, "{raw}");
    }
    let before_panel = hash();
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"scene-summary-panel","entryId":"summary"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let panel = j(&raw);
    assert_eq!(panel["status"], "ok");
    assert_eq!(panel["panelRows"].as_array().unwrap().len(), 3);
    assert_eq!(panel["sceneChanged"], false);
    assert_eq!(hash(), before_panel);
    let count_row = panel["panelRows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "entities")
        .unwrap();
    assert!(count_row["valueEn"]
        .as_str()
        .unwrap()
        .contains(&nodes0.to_string()));
    assert!(count_row["valueFa"].as_str().unwrap().contains("تعداد"));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"export-credit-note","entryId":"credit_note"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let tw = j(&raw);
    assert_eq!(tw["status"], "ok");
    assert_eq!(tw["exportTweaks"].as_object().unwrap().len(), 3);
    assert!(tw["exportTweaks"]["shareNoteFa"]
        .as_str()
        .unwrap()
        .contains("افزونه"));

    // Revoke permissions: preview, apply, then run is denied cleanly; missing-plugin notice appears.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"starlight-generator","entryId":"lanterns"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(nodes(), nodes0 + 4);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/preview"),
        Some(r#"{"action":"revoke","pluginId":"starlight-generator"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    assert!(j(&raw)["preview"]["diff"]["humanEn"]
        .as_array()
        .unwrap()
        .iter()
        .any(|l| l.as_str().unwrap().contains("revoked")));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(r#"{"action":"revoke","pluginId":"starlight-generator","confirmed":true}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"starlight-generator","entryId":"lanterns"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let denied = j(&raw);
    assert_eq!(denied["status"], "disabled");
    assert_eq!(denied["sceneChanged"], false);
    assert!(denied["messageFa"].as_str().unwrap().contains("غیرفعال"));
    assert!(denied["messageEn"].as_str().unwrap().contains("disabled"));
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/plugins"), None);
    assert_eq!(status, 200, "{raw}");
    let pj = j(&raw);
    let missing = pj["missing"].as_array().unwrap();
    assert!(missing
        .iter()
        .any(|m| m["pluginId"] == "starlight-generator"));
    assert!(missing[0]["messageFa"].as_str().unwrap().contains("افزونه"));
    // Project still opens and integrity is healthy even with plugin removed.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(r#"{"action":"uninstall","pluginId":"starlight-generator","confirmed":true}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/integrity"), None);
    assert_eq!(status, 200, "{raw}");
    let integ = j(&raw);
    assert_eq!(integ["ok"], true, "{raw}");
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/run"),
        Some(r#"{"pluginId":"starlight-generator","entryId":"lanterns"}"#),
    );
    assert_eq!(status, 404);

    // Agent-proposed plugin needs confirmation and the download_install tier (off by default).
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(r#"{"action":"uninstall","pluginId":"scene-summary-panel","confirmed":true}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let agent_body = |confirmed: bool, perms: serde_json::Value| {
        serde_json::json!({
            "action": "install",
            "pluginId": "scene-summary-panel",
            "confirmed": confirmed,
            "actor": {"kind":"agent","tool":"install_plugin","tokenCost":24},
            "_perms": perms,
        })
    };
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(&agent_body(false, serde_json::Value::Null).to_string()),
    );
    assert_eq!(status, 403, "{raw}");
    assert_eq!(j(&raw)["error"]["tier"], "download_install");
    // Enable download_install tier via Command Bus agent config.
    let cfg = serde_json::json!({
        "commands": [{"type":"setAgentConfig","agent":{
            "schemaVersion":1,"plans":[],"activePlanId":"","visionRuns":[],
            "safety":{
                "permissions":{"read":true,"edit":true,"downloadInstall":true,"destructive":true,"spend":true},
                "budgets":{"projectTokens":2000,"sessionTokens":500,"sessionSecs":300}
            }
        }}],
        "actor":{"kind":"user"}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&cfg.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let before_agent = hash();
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(&agent_body(false, serde_json::Value::Null).to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(ce["error"]["tier"], "download_install");
    assert_eq!(ce["error"]["cost"], 24);
    assert_eq!(ce["error"]["prompt"]["pluginId"], "scene-summary-panel");
    assert_eq!(hash(), before_agent);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/plugins/apply"),
        Some(&agent_body(true, serde_json::Value::Null).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ar = j(&raw);
    let audit = &ar["outcome"]["audit"];
    assert_eq!(audit["actorKind"], "agent");
    assert_eq!(audit["tool"], "install_plugin");
    assert_eq!(audit["tokenCost"], 24);
    assert_eq!(audit["licence"], "MIT");
    assert_eq!(audit["assetHash"].as_str().unwrap().len(), 64);
}
