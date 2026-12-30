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
fn stage47_http_profiles_saves_report_preview_apply_undo_export_import_agent() {
    let data = std::env::temp_dir().join(format!("triadia-s47-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"ذخیره","nameEn":"Saves","template":"slice"}"#),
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
        &format!("/api/projects/{pid}/profiles-saves"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let rep = j(&raw);
    assert_eq!(rep["presets"].as_array().unwrap().len(), 2);
    assert_eq!(rep["privacy"]["telemetry"], false);
    assert_eq!(rep["saveFormat"], "triadia-save-v2");
    let starter = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "starter_offline")
        .unwrap()["config"]
        .clone();
    let body = serde_json::json!({ "profileSaveConfig": starter });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/preview"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let pv = j(&raw);
    assert!(pv["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Profiles changed from 0 to 1"));
    assert_eq!(pv["slotPreviews"].as_array().unwrap().len(), 3);
    assert_eq!(pv["telemetry"], false);
    assert!(pv["toastFa"].as_str().unwrap().contains("دستاورد"));
    assert!(pv["toastEn"].as_str().unwrap().contains("Achievement"));
    assert_eq!(hash(), h0);
    // Invalid config 422.
    let mut bad = starter.clone();
    bad["save"]["slots"] = serde_json::json!(0);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/preview"),
        Some(&serde_json::json!({"profileSaveConfig": bad}).to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    assert_eq!(j(&raw)["error"]["code"], "SAVE_BAD_SLOTS");
    // Unconfirmed apply 409 then confirmed audit; undo restores hash.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/apply"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    assert_eq!(hash(), h0);
    let mut confirmed = body.clone();
    confirmed["confirmed"] = serde_json::json!(true);
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/apply"),
        Some(&confirmed.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(
        j(&raw)["outcome"]["audit"]["commandKinds"][0],
        "setProfileSaveConfig"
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
    // Re-apply for export/import and test-unlock evidence.
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/apply"),
        Some(&confirmed.to_string()),
    );
    assert_eq!(status, 200);
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/profiles-saves/export"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let exp = j(&raw);
    let text = exp["text"].as_str().unwrap().to_string();
    assert!(text.contains("triadia-profile-v1") && text.contains("\"telemetry\": false"));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/import"),
        Some(&serde_json::json!({"text": text}).to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(j(&raw)["profile"]["id"], "player");
    let bad_tel = text.replace("\"telemetry\": false", "\"telemetry\": true");
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/import"),
        Some(&serde_json::json!({"text": bad_tel}).to_string()),
    );
    assert_eq!(status, 422, "{raw}");
    assert_eq!(j(&raw)["error"]["code"], "PROFILE_IMPORT_TELEMETRY");
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/test-unlock"),
        Some(r#"{"achievementId":"first_score"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let tu = j(&raw);
    assert_eq!(tu["oncePerProfile"], true);
    assert!(tu["toastFa"].as_str().unwrap().contains("اولین امتیاز"));
    // Agent add_achievement unconfirmed 409 with tool/preview, confirmed audit.
    let family = rep["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "family_two_profiles")
        .unwrap()["config"]
        .clone();
    let agent_un = serde_json::json!({ "profileSaveConfig": family, "confirmed": false, "actor": {"kind":"agent","tool":"add_achievement","tokenCost":12} });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/apply"),
        Some(&agent_un.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    let ce = j(&raw);
    assert_eq!(ce["error"]["tool"], "add_achievement");
    assert_eq!(ce["error"]["cost"], 12);
    assert_eq!(hash(), h1);
    let agent_ok = serde_json::json!({ "profileSaveConfig": family, "confirmed": true, "actor": {"kind":"agent","tool":"add_achievement","tokenCost":12} });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/apply"),
        Some(&agent_ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    assert_eq!(j(&raw)["outcome"]["audit"]["tool"], "add_achievement");
    // Agent test_unlock unconfirmed 409 then confirmed.
    let tu_un = serde_json::json!({ "achievementId": "win_game", "confirmed": false, "actor": {"kind":"agent","tool":"test_unlock","tokenCost":8} });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/test-unlock"),
        Some(&tu_un.to_string()),
    );
    assert_eq!(status, 409, "{raw}");
    assert_eq!(j(&raw)["error"]["tool"], "test_unlock");
    let tu_ok = serde_json::json!({ "achievementId": "win_game", "confirmed": true, "actor": {"kind":"agent","tool":"test_unlock","tokenCost":8} });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiles-saves/test-unlock"),
        Some(&tu_ok.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    assert!(j(&raw)["toastEn"].as_str().unwrap().contains("Winner"));
    let (_, traw) = request(port, "GET", "/api/agent/tools", None);
    assert!(traw.contains("add_achievement") && traw.contains("test_unlock"));
}
