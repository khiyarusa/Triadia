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
fn lighting_endpoints_and_commands_through_http() {
    let data = std::env::temp_dir().join(format!("triadia-s13-e2e-{}", std::process::id()));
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
    let (status, moods) = request(port, "GET", "/api/lighting/moods", None);
    assert_eq!(status, 200, "{moods}");
    let mj: serde_json::Value = serde_json::from_str(&moods).unwrap();
    assert_eq!(mj["moods"].as_array().unwrap().len(), 5);
    let night = mj["moods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "night")
        .unwrap();
    assert_eq!(night["environment"]["stars"], true);
    let (status, sun) = request(port, "GET", "/api/lighting/sun?hour=12", None);
    assert_eq!(status, 200, "{sun}");
    let sj: serde_json::Value = serde_json::from_str(&sun).unwrap();
    assert_eq!(sj["sun"]["elevationDeg"], 70.0);
    assert_eq!(sj["sun"]["rotationDeg"][0], -70.0);
    let (status, bad) = request(port, "GET", "/api/lighting/sun?hour=30", None);
    assert_eq!(status, 400);
    assert!(bad.contains("TIME_OF_DAY") && bad.contains("messageFa") && bad.contains("messageEn"));

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"نور","nameEn":"Light test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let scene_id = cj["project"]["scenes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, before_load) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before_load).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    let mood_cmds = serde_json::json!({ "commands": [{ "type": "applyMoodPreset", "sceneId": scene_id, "preset": "night" }] }).to_string();
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&mood_cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["changedFields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["field"] == "environment"));
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&mood_cmds),
    );
    assert_eq!(status, 200, "{ap}");
    let apj: serde_json::Value = serde_json::from_str(&ap).unwrap();
    let hash_mood = apj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_mood, before_hash);
    let env = &apj["outcome"]["project"]["scenes"][0]["environment"];
    assert_eq!(env["timeOfDay"], 22.0);
    assert_eq!(env["stars"], true);
    let (_, un) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un).unwrap()["hash"],
        before_hash
    );

    // Agent places light + probe + cycle via Command Bus, audit, undo exact.
    let light = serde_json::json!({"commands": [
        {"type":"createNode","sceneId":scene_id,"node":{"id":"agent-lamp","parentId":null,"name":"Agent lamp","transform":{"position":[1,3,1],"rotationEulerDeg":[0,0,0],"scale":[1,1,1]},"kind":"light","components":[{"type":"light","lightType":"omni","color":[1,0.8,0.6],"intensity":1.5,"range":9,"shadows":false,"direction":[0,0,0]}],"visible":true,"locked":false,"tags":[]}},
        {"type":"addLightProbe","sceneId":scene_id,"probe":{"id":"agent-probe","kind":"omni","position":[1,2,1],"range":8}}
    ], "confirmed": true, "actor": {"kind":"agent","tool":"lighting_place_light","tokenCost":10}}).to_string();
    let (status, cm) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&light),
    );
    assert_eq!(status, 200, "{cm}");
    let cmj: serde_json::Value = serde_json::from_str(&cm).unwrap();
    assert_eq!(cmj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(cmj["outcome"]["audit"]["tool"], "lighting_place_light");
    let hash_agent = cmj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_agent, before_hash);
    let (_, un2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un2).unwrap()["hash"],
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
    for id in [
        "lighting_mood_preset",
        "lighting_place_light",
        "lighting_tune_exposure",
        "lighting_interior_kit",
    ] {
        assert!(ids.contains(&id), "missing {id}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
