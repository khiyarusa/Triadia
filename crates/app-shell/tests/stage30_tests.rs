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
fn spawn_server(data: &std::path::Path, envs: &[(&str, &str)]) -> (u16, ChildGuard) {
    let port = free_port();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_app-shell"));
    cmd.args([
        "--data-dir",
        data.to_str().unwrap(),
        "--port",
        &port.to_string(),
    ])
    .env("TRIADIA_UI_DIR", "ui/dist")
    .env_remove("TRIADIA_AGENT_API_KEY")
    .env_remove("TRIADIA_AGENT_OFFLINE")
    .env_remove("TRIADIA_AGENT_RATE_LIMITED")
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let child = cmd.spawn().expect("spawn");
    let guard = ChildGuard(child);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(100));
    }
    (port, guard)
}
fn tmp(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-s30-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn agent_chat_plan_approve_run_pause_cancel_undo_chat_and_restart_persistence() {
    let data = tmp("flow");
    let (port, guard) = spawn_server(&data, &[("TRIADIA_AGENT_API_KEY", "local-test-key")]);
    let (status, st) = request(port, "GET", "/api/agent/status", None);
    assert_eq!(status, 200, "{st}");
    let sj: serde_json::Value = serde_json::from_str(&st).unwrap();
    assert_eq!(sj["state"], "ready");
    assert_eq!(sj["hasKey"], true);
    assert_eq!(sj["networkCall"], false);

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"دستیار","nameEn":"Agent","template":"slice"}"#),
    );
    assert!(status == 200 || status == 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let pid = cj["project"]["id"].as_str().unwrap().to_string();
    let nodes0 = cj["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .len();
    assert_eq!(nodes0, 16);
    let (_, init_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let initj: serde_json::Value = serde_json::from_str(&init_raw).unwrap();
    let init_hash = initj["hash"].as_str().unwrap().to_string();

    // Chat creates a draft plan only; scene nodes unchanged before approval.
    let (status, chat) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/chat"),
        Some(r#"{"message":"add a platform and a light","locale":"en"}"#),
    );
    assert_eq!(status, 200, "{chat}");
    let ch: serde_json::Value = serde_json::from_str(&chat).unwrap();
    assert_eq!(ch["state"], "ready");
    assert_eq!(ch["plan"]["status"], "draft");
    assert_eq!(ch["plan"]["approved"], false);
    assert_eq!(ch["plan"]["steps"].as_array().unwrap().len(), 2);
    assert_eq!(ch["audit"]["actorKind"], "agent");
    assert_eq!(ch["audit"]["tool"], "agent_plan");
    assert_eq!(ch["audit"]["tokenCost"], 4);
    assert!(!ch["chunksEn"].as_array().unwrap().is_empty());
    assert_eq!(ch["hashBefore"], init_hash);
    assert_ne!(ch["hash"], ch["hashBefore"]);
    let plan_id = ch["planId"].as_str().unwrap().to_string();
    let (_, proj_after) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let pj: serde_json::Value = serde_json::from_str(&proj_after).unwrap();
    assert_eq!(
        pj["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        16
    );
    assert_eq!(pj["project"]["agent"]["plans"].as_array().unwrap().len(), 1);
    assert_eq!(pj["project"]["agent"]["activePlanId"], plan_id);

    // Run before approval is refused and scene unchanged.
    let hash_before_run = pj["hash"].as_str().unwrap().to_string();
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/run-step"),
        Some("{}"),
    );
    assert_eq!(status, 409, "{denied}");
    let dj: serde_json::Value = serde_json::from_str(&denied).unwrap();
    assert_eq!(dj["error"]["code"], "PLAN_NOT_APPROVED");
    assert!(!dj["error"]["messageFa"].as_str().unwrap().is_empty());
    assert!(!dj["error"]["messageEn"].as_str().unwrap().is_empty());
    let (_, still) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let stillj: serde_json::Value = serde_json::from_str(&still).unwrap();
    assert_eq!(stillj["hash"].as_str().unwrap(), hash_before_run);

    // Approve via endpoint.
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/approve"),
        Some(&serde_json::json!({"planId": plan_id}).to_string()),
    );
    assert_eq!(status, 200, "{ap}");
    let apj: serde_json::Value = serde_json::from_str(&ap).unwrap();
    assert_eq!(apj["plan"]["status"], "approved");
    assert_eq!(apj["plan"]["approved"], true);

    // Step 1 runs through Command Bus: platform node added + progress in same transaction.
    let (status, r1) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/run-step"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{r1}");
    let r1j: serde_json::Value = serde_json::from_str(&r1).unwrap();
    assert_eq!(r1j["ok"], true);
    assert_eq!(r1j["plan"]["status"], "running");
    assert_eq!(r1j["plan"]["steps"][0]["status"], "done");
    assert_eq!(r1j["audit"]["actorKind"], "agent");
    assert_eq!(r1j["audit"]["tool"], "add_primitive");
    assert_eq!(r1j["audit"]["tokenCost"], 10);
    assert!(!r1j["diff"]["addedNodes"].as_array().unwrap().is_empty());
    let (_, p1) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let p1j: serde_json::Value = serde_json::from_str(&p1).unwrap();
    assert_eq!(
        p1j["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        17
    );
    assert_eq!(
        p1j["project"]["agent"]["plans"][0]["steps"][0]["status"],
        "done"
    );

    // Pause blocks running, resume unblocks, step 2 finishes the plan.
    let (status, pa) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/action"),
        Some(r#"{"action":"pause"}"#),
    );
    assert_eq!(status, 200, "{pa}");
    let (status, blocked) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/run-step"),
        Some("{}"),
    );
    assert_eq!(status, 409, "{blocked}");
    let bj: serde_json::Value = serde_json::from_str(&blocked).unwrap();
    assert_eq!(bj["error"]["code"], "PLAN_NOT_RUNNING");
    let (status, rs) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/action"),
        Some(r#"{"action":"resume"}"#),
    );
    assert_eq!(status, 200, "{rs}");
    let (status, r2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/run-step"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{r2}");
    let r2j: serde_json::Value = serde_json::from_str(&r2).unwrap();
    assert_eq!(r2j["plan"]["status"], "done");
    assert_eq!(r2j["plan"]["steps"][1]["status"], "done");
    let (_, p2) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let p2j: serde_json::Value = serde_json::from_str(&p2).unwrap();
    assert_eq!(
        p2j["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        18
    );

    // Second plan: approve, run first step, cancel, then undo-all restores scene to 18 nodes.
    let (status, chat2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/chat"),
        Some(r#"{"message":"add a platform and a light","locale":"fa"}"#),
    );
    assert_eq!(status, 200, "{chat2}");
    let c2: serde_json::Value = serde_json::from_str(&chat2).unwrap();
    let plan2 = c2["planId"].as_str().unwrap().to_string();
    assert_ne!(plan2, plan_id);
    let _ = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/approve"),
        Some(&serde_json::json!({"planId": plan2}).to_string()),
    );
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/run-step"),
        Some("{}"),
    );
    assert_eq!(status, 200);
    let (_, p3) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let p3j: serde_json::Value = serde_json::from_str(&p3).unwrap();
    assert_eq!(
        p3j["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        19
    );
    let (status, cancel) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/action"),
        Some(r#"{"action":"cancel"}"#),
    );
    assert_eq!(status, 200, "{cancel}");
    let cj2: serde_json::Value = serde_json::from_str(&cancel).unwrap();
    assert_eq!(cj2["plan"]["status"], "cancelled");
    assert_eq!(cj2["plan"]["steps"][0]["status"], "done");
    let (status, undo_all) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/action"),
        Some(r#"{"action":"undo-all"}"#),
    );
    assert_eq!(status, 200, "{undo_all}");
    let uj: serde_json::Value = serde_json::from_str(&undo_all).unwrap();
    assert!(uj["undone"].as_u64().unwrap() >= 1);
    let (_, p4) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let p4j: serde_json::Value = serde_json::from_str(&p4).unwrap();
    assert_eq!(
        p4j["project"]["scenes"][0]["nodes"]
            .as_array()
            .unwrap()
            .len(),
        18
    );
    assert_eq!(
        p4j["project"]["agent"]["plans"].as_array().unwrap().len(),
        2
    );

    // Chat persistence, export and delete.
    let (status, chat_get) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/chat"),
        None,
    );
    assert_eq!(status, 200, "{chat_get}");
    let cg: serde_json::Value = serde_json::from_str(&chat_get).unwrap();
    assert_eq!(cg["messages"].as_array().unwrap().len(), 4);
    let (status, exp) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/chat/export"),
        None,
    );
    assert_eq!(status, 200, "{exp}");
    let ej: serde_json::Value = serde_json::from_str(&exp).unwrap();
    assert_eq!(ej["format"], "triadia-agent-chat-v1");
    assert_eq!(ej["messageCount"], 4);

    // Restart server: checklist/plan persisted in project, chat persisted until deleted.
    drop(guard);
    let (port, guard2) = spawn_server(&data, &[("TRIADIA_AGENT_API_KEY", "local-test-key")]);
    let (_, changed_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    let chg: serde_json::Value = serde_json::from_str(&changed_raw).unwrap();
    assert_eq!(
        chg["project"]["agent"]["plans"].as_array().unwrap().len(),
        2
    );
    let saved_plan = chg["project"]["agent"]["plans"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == plan_id.as_str())
        .expect("first plan persisted");
    assert_eq!(saved_plan["steps"][0]["status"], "done");
    let (_, chat_after) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/chat"),
        None,
    );
    let ca: serde_json::Value = serde_json::from_str(&chat_after).unwrap();
    assert_eq!(ca["messages"].as_array().unwrap().len(), 4);
    let (status, del) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/agent/chat/delete"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{del}");
    let (_, chat_empty) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/agent/chat"),
        None,
    );
    let ce: serde_json::Value = serde_json::from_str(&chat_empty).unwrap();
    assert_eq!(ce["messages"].as_array().unwrap().len(), 0);
    let _ = guard2;
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn agent_empty_no_key_offline_rate_limited_states_are_bilingual_and_recoverable() {
    type StateCase<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
    let cases: [StateCase; 4] = [
        ("offline", &[("TRIADIA_AGENT_OFFLINE", "1")], "offline"),
        ("nokey", &[], "no_key"),
        (
            "rate",
            &[
                ("TRIADIA_AGENT_API_KEY", "k"),
                ("TRIADIA_AGENT_RATE_LIMITED", "1"),
            ],
            "rate_limited",
        ),
        ("ready", &[("TRIADIA_AGENT_API_KEY", "k")], "ready"),
    ];
    for (tag, envs, expected) in cases {
        let data = tmp(tag);
        let (port, guard) = spawn_server(&data, envs);
        let (status, st) = request(port, "GET", "/api/agent/status", None);
        assert_eq!(status, 200, "{st}");
        let sj: serde_json::Value = serde_json::from_str(&st).unwrap();
        assert_eq!(sj["state"], expected, "{sj}");
        assert!(!sj["messageFa"].as_str().unwrap().is_empty());
        assert!(!sj["messageEn"].as_str().unwrap().is_empty());
        let (_, created) = request(
            port,
            "POST",
            "/api/projects",
            Some(r#"{"nameFa":"وضعیت","nameEn":"State","template":"slice"}"#),
        );
        let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
        let pid = cj["project"]["id"].as_str().unwrap().to_string();
        let (_, init_raw) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        let initj: serde_json::Value = serde_json::from_str(&init_raw).unwrap();
        let h0 = initj["hash"].as_str().unwrap().to_string();
        if expected != "ready" {
            let (status, ch) = request(
                port,
                "POST",
                &format!("/api/projects/{pid}/agent/chat"),
                Some(r#"{"message":"add a platform","locale":"en"}"#),
            );
            assert_eq!(status, 200, "{ch}");
            let cj2: serde_json::Value = serde_json::from_str(&ch).unwrap();
            assert_eq!(cj2["state"], expected);
            assert!(cj2["plan"].is_null());
            assert!(!cj2["replyFa"].as_str().unwrap().is_empty());
            assert!(!cj2["replyEn"].as_str().unwrap().is_empty());
            let (_, p_after) = request(port, "GET", &format!("/api/projects/{pid}"), None);
            let pa: serde_json::Value = serde_json::from_str(&p_after).unwrap();
            assert_eq!(pa["hash"].as_str().unwrap(), h0);
            // Empty message rejected bilingually and chat can be deleted so recovery works.
            let (status, empty) = request(
                port,
                "POST",
                &format!("/api/projects/{pid}/agent/chat"),
                Some(r#"{"message":"   ","locale":"fa"}"#),
            );
            assert_eq!(status, 400, "{empty}");
            let ej: serde_json::Value = serde_json::from_str(&empty).unwrap();
            assert!(!ej["error"]["messageFa"].as_str().unwrap().is_empty());
            let (status, _del) = request(
                port,
                "POST",
                &format!("/api/projects/{pid}/agent/chat/delete"),
                Some("{}"),
            );
            assert_eq!(status, 200);
        }
        let _ = guard;
        let _ = std::fs::remove_dir_all(&data);
    }
}
