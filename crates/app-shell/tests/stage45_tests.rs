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
fn stage45_http_environment_report_preview_apply_undo_fallback_and_agent() {
    let data = std::env::temp_dir().join(format!("triadia-s45-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"محیط","nameEn":"Environment","template":"slice"}"#),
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
        &format!("/api/projects/{pid}/environment"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let rep = j(&raw);
    assert_eq!(rep["presets"].as_array().unwrap().len(), 5);
    assert_eq!(rep["waterPresets"].as_array().unwrap().len(), 3);
    assert_eq!(rep["weatherKinds"].as_array().unwrap().len(), 4);
    let lake = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "lake_noon")
        .unwrap()
        .clone();
    let body = serde_json::json!({
        "environmentConfig": lake["dynamics"],
        "weather": lake["weather"],
        "timeOfDay": lake["hour"],
        "dayNight": null
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/preview"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Water \"lake\" added"));
    assert!(pv["waterShader"]
        .as_str()
        .unwrap()
        .contains("shader_type spatial;"));
    assert_eq!(pv["cost"]["withinBudget"], true);
    assert_eq!(pv["cost"]["waterActive"], true);
    assert!(!pv["sentencesFa"][0].as_str().unwrap().is_empty());
    assert_ne!(pv["sentencesFa"][0], pv["sentencesEn"][0]);
    assert_eq!(hash(), h0);

    // Invalid water config 422 with translated message and hash unchanged.
    let mut bad = body.clone();
    bad["environmentConfig"]["water"]["waveHeight"] = serde_json::json!(99.0);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/preview"),
        Some(&bad.to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    let be = j(&raw);
    assert_eq!(be["error"]["code"], "ENV_WATER_WAVE_RANGE");
    assert!(be["error"]["messageFa"].as_str().unwrap().contains("موج"));
    assert_eq!(hash(), h0);

    // User apply requires confirmation (409), then succeeds with audit; undo restores hash.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/apply"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    assert_eq!(hash(), h0);
    let mut confirmed = body.clone();
    confirmed["confirmed"] = serde_json::json!(true);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/apply"),
        Some(&confirmed.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ap = j(&raw);
    assert_eq!(
        ap["outcome"]["audit"]["commandKinds"][0],
        "setEnvironmentConfig"
    );
    let h1 = hash();
    assert_ne!(h1, h0);
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200);
    assert_eq!(hash(), h0);

    // Weak preset ocean -> compatibility fallback warning and simplified shader.
    let (_, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(
            r#"{"commands":[{"type":"setPreset","preset":"weak"}],"confirmed":true,"actor":{"kind":"user"}}"#,
        ),
    );
    let ocean = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "ocean_sunset")
        .unwrap()
        .clone();
    let wbody = serde_json::json!({
        "environmentConfig": ocean["dynamics"],
        "weather": ocean["weather"],
        "timeOfDay": 18.2
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/preview"),
        Some(&wbody.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let wp = j(&raw);
    assert_eq!(wp["cost"]["compatibilityFallback"], true);
    assert_eq!(wp["cost"]["reflectionEffective"], "none");
    assert!(!wp["waterShader"]
        .as_str()
        .unwrap()
        .contains("hint_screen_texture"));
    assert!(!wp["cost"]["warningEn"].as_str().unwrap().is_empty());

    // Agent add_water needs confirmation with tool name + preview; confirmed audits tool/cost.
    let h2 = hash();
    let agent_un = serde_json::json!({
        "environmentConfig": ocean["dynamics"],
        "confirmed": false,
        "actor": {"kind": "agent", "tool": "add_water", "tokenCost": 12}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/apply"),
        Some(&agent_un.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(ce["error"]["tool"], "add_water");
    assert_eq!(ce["error"]["cost"], 12);
    assert!(ce["error"]["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Water \"ocean\" added"));
    assert_eq!(hash(), h2);
    let agent_ok = serde_json::json!({
        "environmentConfig": ocean["dynamics"],
        "confirmed": true,
        "actor": {"kind": "agent", "tool": "add_water", "tokenCost": 12}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/apply"),
        Some(&agent_ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let ao = j(&raw);
    assert_eq!(ao["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(ao["outcome"]["audit"]["tool"], "add_water");
    // Weather + time agent tools appear in catalogue.
    let (_, traw) = request(port, "GET", "/api/agent/tools", None);
    assert!(
        traw.contains("set_weather") && traw.contains("set_time") && traw.contains("add_water")
    );
    // Day-night extras apply and round trip.
    let dn_body = serde_json::json!({
        "timeOfDay": 19.5,
        "dayNight": {"enabled": true, "durationSecs": 90.0, "startHour": 19.0, "dawnHour": 6.0, "duskHour": 18.0, "loops": true, "moonEnabled": true, "autoLamps": true, "skyTopDay": "#4f9be8", "skyTopNight": "#071226", "skyHorizonDusk": "#ff8a4c"},
        "confirmed": true
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/environment/apply"),
        Some(&dn_body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let (_, rraw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/environment"),
        None,
    );
    let rr = j(&rraw);
    assert_eq!(rr["timeOfDay"], 19.5);
    assert_eq!(rr["dayNight"]["autoLamps"], true);
}
