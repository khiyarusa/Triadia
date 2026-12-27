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
        .set_read_timeout(Some(Duration::from_secs(20)))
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
    let mut parts = response.splitn(2, "\r\n\r\n");
    let head = parts.next().unwrap_or("");
    let raw = parts.next().unwrap_or("");
    let body = if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        let mut out = String::new();
        let mut rest = raw;
        loop {
            let Some((len_hex, tail)) = rest.split_once("\r\n") else {
                break;
            };
            let Ok(len) = usize::from_str_radix(len_hex.trim(), 16) else {
                break;
            };
            if len == 0 {
                break;
            }
            if tail.len() < len {
                break;
            }
            out.push_str(&tail[..len]);
            rest = tail[len..].strip_prefix("\r\n").unwrap_or(&tail[len..]);
        }
        out
    } else {
        raw.to_string()
    };
    (status, body)
}

#[test]
fn snap_endpoint_and_prefab_agent_flow_through_http() {
    let data = std::env::temp_dir().join(format!("triadia-s11-e2e-{}", std::process::id()));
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
    // Shared Rust snap endpoint.
    let (status, snap) = request(
        port,
        "POST",
        "/api/snap",
        Some(
            r#"{"point":[1.24,0.3,-2.76],"grid":0.5,"gridEnabled":true,"mode":"grid","angleStep":15}"#,
        ),
    );
    assert_eq!(status, 200, "{snap}");
    let sj: serde_json::Value = serde_json::from_str(&snap).unwrap();
    assert_eq!(sj["result"]["point"], serde_json::json!([1.0, 0.5, -3.0]));
    assert_eq!(sj["result"]["snappedTo"], "grid");
    let (status, bad) = request(port, "POST", "/api/snap", Some(r#"{"point":"oops"}"#));
    assert_eq!(status, 422);
    assert!(bad.contains("SNAP_INVALID") && bad.contains("messageFa") && bad.contains("messageEn"));

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"چیدمان","nameEn":"Level test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let scene_id = cj["project"]["scenes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let first_node = cj["project"]["scenes"][0]["nodes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, before_load) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before_load).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    // Create prefab from entity via Command Bus.
    let cmds = serde_json::json!({
        "commands": [{
            "type": "createPrefabFromNodes", "sceneId": scene_id,
            "nodeIds": [first_node], "nameFa": "پایه", "nameEn": "Pillar", "prefabId": "prefab-pillar"
        }],
        "confirmed": false, "actor": { "kind": "user" }
    })
    .to_string();
    let (status, res) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&cmds),
    );
    assert_eq!(status, 200, "{res}");
    let rj: serde_json::Value = serde_json::from_str(&res).unwrap();
    assert!(rj["outcome"]["diff"]["humanFa"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("پیش‌ساز")));
    assert!(rj["outcome"]["diff"]["humanEn"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("Prefab")));

    // Insert instance + override; Diff shows Prefab override clearly.
    let inst_cmd = serde_json::json!({
        "commands": [{
            "type": "insertPrefabInstance", "sceneId": scene_id, "prefabId": "prefab-pillar",
            "position": [4.0, 0.5, 0.0], "nodeId": "inst-ui"
        }],
        "confirmed": false, "actor": { "kind": "user" }
    })
    .to_string();
    let (status, inst) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&inst_cmd),
    );
    assert_eq!(status, 200, "{inst}");
    let instj: serde_json::Value = serde_json::from_str(&inst).unwrap();
    let hash_after_inst = instj["hash"].as_str().unwrap().to_string();
    let pf_node = instj["outcome"]["project"]["prefabs"][0]["nodes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let ov_cmd = serde_json::json!({
        "commands": [{
            "type": "setPrefabOverride", "nodeId": "inst-ui",
            "prefabNodeId": pf_node, "field": "visible", "value": false
        }]
    })
    .to_string();
    let (status, ov) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&ov_cmd),
    );
    assert_eq!(status, 200, "{ov}");
    let ovj: serde_json::Value = serde_json::from_str(&ov).unwrap();
    assert!(ovj["preview"]["diff"]["changedFields"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |f| f["field"].as_str().unwrap().starts_with("prefabOverride:")
                && f["labelEn"] == "Prefab override"
                && f["labelFa"] == "بازنویسی پیش‌ساز"
        ));
    assert!(ovj["preview"]["diff"]["humanEn"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s.as_str().unwrap().contains(r#"Prefab override "visible""#)));
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&ov_cmd),
    );
    assert_eq!(status, 200);

    // Agent scatter is broad -> 409, confirmed -> succeeds, undo restores exact hash.
    let scatter = serde_json::json!({
        "commands": [{
            "type": "scatterPlace", "sceneId": scene_id, "prefabId": "prefab-pillar",
            "count": 14, "center": [0.0, 0.0, 0.0], "radius": 8.0, "seed": 3,
            "minSpacing": 1.5, "scaleMin": 0.8, "scaleMax": 1.2,
            "randomRotation": true, "groupTag": "scatter-http"
        }],
        "confirmed": false, "actor": { "kind": "agent", "tool": "scatter_prefabs", "tokenCost": 18 }
    })
    .to_string();
    let (status, gate) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&scatter),
    );
    assert_eq!(status, 409, "{gate}");
    assert!(
        gate.contains("CONFIRMATION_REQUIRED")
            && gate.contains("مطمئنی")
            && gate.contains("Are you sure")
    );
    let confirmed = scatter.replace("\"confirmed\":false", "\"confirmed\":true");
    let (status, sc) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&confirmed),
    );
    assert_eq!(status, 200, "{sc}");
    let scj: serde_json::Value = serde_json::from_str(&sc).unwrap();
    assert_eq!(scj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(scj["outcome"]["audit"]["tool"], "scatter_prefabs");
    let scatter_count = scj["outcome"]["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| {
            n["tags"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t.as_str() == Some("scatter-http"))
        })
        .count();
    assert_eq!(scatter_count, 14);
    let (status, un) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{un}");
    let _ = before_hash;
    let _ = hash_after_inst;
    let unj: serde_json::Value = serde_json::from_str(&un).unwrap();
    assert_eq!(
        unj["hash"].as_str().unwrap(),
        scj["outcome"]["audit"]["beforeHash"].as_str().unwrap()
    );
    // Delete prefab in use fails with bilingual message and leaves hash untouched.
    let before_del = unj["hash"].as_str().unwrap().to_string();
    let del = serde_json::json!({
        "commands": [{ "type": "deletePrefab", "prefabId": "prefab-pillar" }],
        "confirmed": true, "actor": { "kind": "user" }
    })
    .to_string();
    let (status, derr) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&del),
    );
    assert_eq!(status, 400, "{derr}");
    assert!(
        derr.contains("PREFAB_IN_USE") && derr.contains("messageFa") && derr.contains("messageEn")
    );
    let (_, still) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&still).unwrap()["hash"],
        before_del
    );
    // Agent catalogue contains all stage 11 tools.
    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for id in [
        "place_objects",
        "array_objects",
        "scatter_prefabs",
        "align_objects",
        "prefab_create",
        "prefab_insert",
        "prefab_override",
    ] {
        assert!(ids.contains(&id), "missing tool {id}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
