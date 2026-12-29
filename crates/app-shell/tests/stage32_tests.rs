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
fn safety_tiers_budgets_hard_stops_kill_switch_audit_chain_rollback_and_preview_cost() {
    let data = std::env::temp_dir().join(format!("triadia-s32-e2e-{}", std::process::id()));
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
        .env("TRIADIA_AGENT_API_KEY", "local-test-key")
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
    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"ایمنی","nameEn":"Safety","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let get_proj = || {
        let (_, p) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        serde_json::from_str::<serde_json::Value>(&p).unwrap()
    };
    let p0 = get_proj();
    let h0 = p0["hash"].as_str().unwrap().to_string();
    let nodes0 = p0["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .len();

    // Defaults: tiers + budgets + empty verified audit.
    let (status, safety_raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/safety"),
        None,
    );
    assert_eq!(status, 200, "{safety_raw}");
    let sj: serde_json::Value = serde_json::from_str(&safety_raw).unwrap();
    assert_eq!(sj["permissions"]["read"], true);
    assert_eq!(sj["permissions"]["edit"], true);
    assert_eq!(sj["permissions"]["downloadInstall"], false);
    assert_eq!(sj["permissions"]["destructive"], true);
    assert_eq!(sj["permissions"]["spend"], true);
    assert_eq!(sj["budgets"]["projectTokens"], 2000);
    assert_eq!(sj["budgets"]["sessionTokens"], 500);
    assert_eq!(sj["budgets"]["sessionSecs"], 300.0);
    assert_eq!(sj["tiers"].as_array().unwrap().len(), 5);
    assert_eq!(sj["warningThresholds"], serde_json::json!([50, 80, 100]));
    assert_eq!(sj["audit"]["verified"], true);
    assert_eq!(sj["audit"]["count"], 0);
    assert_eq!(sj["session"]["killed"], false);

    // Two tools for rollback checkpoint + chained audit.
    let box1 = serde_json::json!({"tool":"place_box","args":{"name":"Box A","position":[0,1,0],"size":[2,1,2],"color":"#4dd4c6"}});
    let box2 = serde_json::json!({"tool":"place_box","args":{"name":"Box B","position":[4,1,0],"size":[2,1,2],"color":"#ffb703"}});
    let (status, r1) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&box1.to_string()),
    );
    assert_eq!(status, 200, "{r1}");
    let r1j: serde_json::Value = serde_json::from_str(&r1).unwrap();
    let checkpoint_hash = r1j["hash"].as_str().unwrap().to_string();
    let (_, audit1_raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/audit"),
        None,
    );
    let audit1: serde_json::Value = serde_json::from_str(&audit1_raw).unwrap();
    assert_eq!(audit1["verified"], true);
    assert_eq!(audit1["entries"].as_array().unwrap().len(), 1);
    let entry1 = audit1["entries"][0].clone();
    assert_eq!(entry1["actorKind"], "agent");
    assert_eq!(entry1["tool"], "place_box");
    assert_eq!(entry1["tokenCost"], 4);
    assert_eq!(entry1["tier"], "edit");
    assert_eq!(entry1["prevHash"], "genesis");
    assert!(!entry1["entryHash"].as_str().unwrap().is_empty());
    assert_eq!(entry1["afterHash"], checkpoint_hash);
    let entry1_id = entry1["id"].as_str().unwrap().to_string();
    let (status, r2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&box2.to_string()),
    );
    assert_eq!(status, 200, "{r2}");
    assert_eq!(
        get_proj()["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        nodes0 + 2
    );

    // Usage and 50% warning: budgets 8/100, spent 8 after two calls.
    let cfg = |perms: serde_json::Value, budgets: serde_json::Value| {
        serde_json::json!({
            "commands": [{"type":"setAgentConfig","agent":{
                "schemaVersion":1,"plans":[],"activePlanId":"","visionRuns":[],
                "safety":{"permissions":perms,"budgets":budgets}
            }}],
            "actor":{"kind":"user"}
        })
    };
    let set_cfg = |body: serde_json::Value| {
        request(
            port,
            "POST",
            &format!("/api/projects/{pid}/commands"),
            Some(&body.to_string()),
        )
    };
    let perms_all = serde_json::json!({"read":true,"edit":true,"downloadInstall":false,"destructive":true,"spend":true});
    let (status, _) = set_cfg(cfg(
        perms_all.clone(),
        serde_json::json!({"projectTokens":8,"sessionTokens":100,"sessionSecs":300}),
    ));
    assert_eq!(status, 200);
    let (_, safety2_raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/safety"),
        None,
    );
    let s2: serde_json::Value = serde_json::from_str(&safety2_raw).unwrap();
    assert_eq!(s2["projectUsedTokens"], 8);
    assert_eq!(s2["sessionUsedTokens"], 8);
    assert_eq!(s2["projectPercent"], 100.0);
    assert!(s2["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["scope"] == "project" && w["threshold"] == 50));
    assert!(s2["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["scope"] == "project" && w["threshold"] == 100));
    // Third call pre-check hard stop, no spend/hash/nodes change.
    let h_before_block = get_proj()["hash"].as_str().unwrap().to_string();
    let box3 = serde_json::json!({"tool":"place_box","args":{"name":"Box C","position":[8,1,0],"size":[2,1,2]}});
    let (status, blocked) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&box3.to_string()),
    );
    assert_eq!(status, 409, "{blocked}");
    let bj: serde_json::Value = serde_json::from_str(&blocked).unwrap();
    assert_eq!(bj["error"]["code"], "AGENT_BUDGET_HARD_STOP");
    assert!(!bj["error"]["messageFa"].as_str().unwrap().is_empty());
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h_before_block);
    assert_eq!(
        get_proj()["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        nodes0 + 2
    );

    // Tier gating: turn edit off -> TIER_DENIED; download_install off -> download tier denied.
    let perms_no_edit = serde_json::json!({"read":true,"edit":false,"downloadInstall":false,"destructive":true,"spend":true});
    let (status, _) = set_cfg(cfg(
        perms_no_edit,
        serde_json::json!({"projectTokens":1000,"sessionTokens":500,"sessionSecs":300}),
    ));
    assert_eq!(status, 200);
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&box3.to_string()),
    );
    assert_eq!(status, 403, "{denied}");
    let dj: serde_json::Value = serde_json::from_str(&denied).unwrap();
    assert_eq!(dj["error"]["code"], "TIER_DENIED");
    assert_eq!(dj["error"]["tier"], "edit");
    // Restore permissions, set destructive false -> terrain tool denied.
    let perms_no_dest = serde_json::json!({"read":true,"edit":true,"downloadInstall":false,"destructive":false,"spend":true});
    let (status, _) = set_cfg(cfg(
        perms_no_dest,
        serde_json::json!({"projectTokens":1000,"sessionTokens":500,"sessionSecs":300}),
    ));
    assert_eq!(status, 200);
    let terr = serde_json::json!({"tool":"generate_terrain","args":{"preset":"hills","seed":7,"amplitude":6.0},"confirmed":true});
    let (status, denied2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&terr.to_string()),
    );
    assert_eq!(status, 403, "{denied2}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&denied2).unwrap()["error"]["tier"],
        "destructive"
    );
    // Spend false -> chat request denied.
    let perms_no_spend = serde_json::json!({"read":true,"edit":true,"downloadInstall":false,"destructive":true,"spend":false});
    let (_, _) = set_cfg(cfg(
        perms_no_spend,
        serde_json::json!({"projectTokens":1000,"sessionTokens":500,"sessionSecs":300}),
    ));
    let (status, denied3) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/chat"),
        Some(r#"{"message":"add a platform","locale":"en"}"#),
    );
    assert_eq!(status, 403, "{denied3}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&denied3).unwrap()["error"]["tier"],
        "spend"
    );
    // Restore defaults.
    let (_, _) = set_cfg(cfg(
        perms_all.clone(),
        serde_json::json!({"projectTokens":2000,"sessionTokens":500,"sessionSecs":300}),
    ));

    // Kill switch: instant denial; reset session restores.
    let (status, kill) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/kill"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{kill}");
    let kj: serde_json::Value = serde_json::from_str(&kill).unwrap();
    assert_eq!(kj["killed"], true);
    assert!(
        !kj["messageFa"].as_str().unwrap().is_empty()
            && !kj["messageEn"].as_str().unwrap().is_empty()
    );
    let (status, killed) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&box3.to_string()),
    );
    assert_eq!(status, 403, "{killed}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&killed).unwrap()["error"]["code"],
        "AGENT_KILLED"
    );
    let (status, reset) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/session/reset"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{reset}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&reset).unwrap()["killed"],
        false
    );

    // Preview response exposes cost estimate + licence impact for confirm dialogs.
    let (status, prev_raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands/preview"),
        Some(
            &serde_json::json!({
                "commands":[{"type":"setProjectName","nameFa":"ت","nameEn":"T"}],
                "actor":{"kind":"agent","tool":"x","tokenCost":9}
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 200, "{prev_raw}");
    let pj: serde_json::Value = serde_json::from_str(&prev_raw).unwrap();
    assert_eq!(pj["costEstimateTokens"], 9);
    assert!(pj["licenceImpact"].is_array());

    // Audit export, verify, tamper detection, rollback with confirmation.
    let (status, exp_raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/audit/export"),
        None,
    );
    assert_eq!(status, 200, "{exp_raw}");
    let ej: serde_json::Value = serde_json::from_str(&exp_raw).unwrap();
    assert_eq!(ej["format"], "triadia-audit-v1");
    assert_eq!(ej["hashChain"], "blake3");
    assert_eq!(ej["verified"], true);
    let count_before = ej["entries"].as_array().unwrap().len();
    assert!(count_before >= 4);
    let (status, ver) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/audit/verify"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{ver}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&ver).unwrap()["verified"],
        true
    );
    // Rollback unconfirmed rejected; confirmed restores checkpoint hash.
    let (status, unconf) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/audit/rollback"),
        Some(&serde_json::json!({"entryId": entry1_id}).to_string()),
    );
    assert_eq!(status, 409, "{unconf}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&unconf).unwrap()["error"]["code"],
        "CONFIRMATION_REQUIRED"
    );
    let (status, rb) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/audit/rollback"),
        Some(&serde_json::json!({"entryId": entry1_id, "confirmed": true}).to_string()),
    );
    assert_eq!(status, 200, "{rb}");
    let rbj: serde_json::Value = serde_json::from_str(&rb).unwrap();
    assert_eq!(rbj["hash"], checkpoint_hash);
    assert!(rbj["undone"].as_u64().unwrap() >= 1);
    assert_eq!(
        get_proj()["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        nodes0 + 1
    );
    // Undo transactions from rollback appended chained entries; still verified.
    let (_, ver2_raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/audit/verify"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&ver2_raw).unwrap()["verified"],
        true
    );
    // Tamper with the audit log file -> verification fails (hash chain).
    let audit_file = data.join(format!("projects/{pid}.triadia/.triadia/audit.jsonl"));
    let mut text = std::fs::read_to_string(&audit_file).unwrap();
    text = text.replacen("\"tool\":\"place_box\"", "\"tool\":\"tampered\"", 1);
    std::fs::write(&audit_file, text).unwrap();
    let (_, tampered_raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/audit/verify"),
        Some("{}"),
    );
    let tj: serde_json::Value = serde_json::from_str(&tampered_raw).unwrap();
    assert_eq!(tj["verified"], false);
    assert!(tj["brokenIndex"].is_number());
    assert!(!tj["messageEn"].as_str().unwrap().is_empty());

    // Session time cap enforced pre-check (shift session start back beyond cap).
    let sess_file = data.join(format!(
        "projects/{pid}.triadia/.triadia/agent_session.json"
    ));
    let mut sf: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&sess_file).unwrap()).unwrap();
    sf["startedMs"] = serde_json::json!(command_bus::now_ms().saturating_sub(400_000));
    std::fs::write(&sess_file, serde_json::to_string(&sf).unwrap()).unwrap();
    let (status, timed) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/tools/run"),
        Some(&box3.to_string()),
    );
    assert_eq!(status, 409, "{timed}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&timed).unwrap()["error"]["code"],
        "AGENT_SESSION_TIME"
    );
    let _ = h0;
    let _ = std::fs::remove_dir_all(&data);
}
