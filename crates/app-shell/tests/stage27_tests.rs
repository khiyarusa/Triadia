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
fn audio_http_library_process_apply_agent_loudness_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s27-e2e-{}", std::process::id()));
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
    let (status, lib) = request(port, "GET", "/api/audio/library", None);
    assert_eq!(status, 200, "{lib}");
    let lj: serde_json::Value = serde_json::from_str(&lib).unwrap();
    assert_eq!(lj["templateId"], "audio-showcase-v1");
    assert_eq!(lj["buses"].as_array().unwrap().len(), 5);
    assert_eq!(lj["sfxHooks"].as_array().unwrap().len(), 12);
    assert_eq!(lj["voiceBudgets"]["weak"]["maxVoices"], 12);
    assert_eq!(lj["loudnessTargets"]["musicLufs"], -18.0);
    assert_eq!(
        lj["godotMapping"]["emitters"],
        "AudioStreamPlayer3D (spatial) / AudioStreamPlayer (2D)"
    );

    // Audio import process: normalize + trim + loop detect + WAV16 conversion + licence fields.
    let tone = include_bytes!("../../asset-pipeline/fixtures/audio/tone.wav");
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, tone);
    let body = serde_json::json!({
        "fileName": "tone.wav",
        "contentBase64": b64,
        "normalize": true,
        "trim": true,
        "detectLoop": true,
        "convertWav16": true,
        "sourceUrl": "user:fixture-tone",
        "licence": "CC0 1.0 Universal"
    });
    let (status, proc) = request(port, "POST", "/api/audio/process", Some(&body.to_string()));
    assert_eq!(status, 200, "{proc}");
    let pj: serde_json::Value = serde_json::from_str(&proc).unwrap();
    assert_eq!(pj["info"]["normalized"], true);
    assert_eq!(pj["info"]["loopDetected"], true);
    assert_eq!(pj["info"]["clipping"], false);
    assert!(pj["info"]["peak"].as_f64().unwrap() > 0.85);
    assert_eq!(pj["licence"], "CC0 1.0 Universal");
    assert_eq!(pj["hash"].as_str().unwrap().len(), 64);
    let bad_body = serde_json::json!({"fileName": "bad.wav", "contentBase64": "AAAA"});
    let (status, bad_proc) = request(
        port,
        "POST",
        "/api/audio/process",
        Some(&bad_body.to_string()),
    );
    assert_eq!(status, 422, "{bad_proc}");
    assert!(bad_proc.contains("messageFa") && bad_proc.contains("messageEn"));

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"صدا","nameEn":"Audio test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, before) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"setPreset","preset":"weak"}],"actor":{"kind":"user"}}"#),
    );
    let cmds = r#"{"commands":[{"type":"applyAudioTemplate","variant":"showcase","seed":27}]}"#;
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Audio"));
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyAudioTemplate","variant":"showcase","seed":27}],"actor":{"kind":"agent","tool":"audio_apply_showcase","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 409, "{denied}");
    assert!(denied.contains("CONFIRMATION_REQUIRED"));
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"applyAudioTemplate","variant":"showcase","seed":27}],"confirmed":true,"actor":{"kind":"agent","tool":"audio_apply_showcase","tokenCost":16}}"#,
        ),
    );
    assert_eq!(status, 200, "{applied}");
    let aj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(aj["outcome"]["audit"]["tool"], "audio_apply_showcase");
    assert_eq!(
        aj["outcome"]["project"]["audio"]["buses"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        aj["outcome"]["project"]["audio"]["clips"]
            .as_array()
            .unwrap()
            .len(),
        23
    );
    assert_eq!(
        aj["outcome"]["project"]["templateOrigin"],
        "audio-showcase-v1"
    );

    let (status, av) = request(port, "GET", &format!("/api/projects/{id}/audio"), None);
    assert_eq!(status, 200, "{av}");
    let v: serde_json::Value = serde_json::from_str(&av).unwrap();
    assert_eq!(v["stats"]["preset"], "weak");
    assert_eq!(v["stats"]["activeEmitters"], 4);
    assert_eq!(v["stats"]["withinBudget"], true);
    assert_eq!(v["loudness"]["valid"], true);
    assert_eq!(v["loudness"]["clipping"], false);
    assert_eq!(v["loudness"]["clips"].as_array().unwrap().len(), 23);
    assert!(v["loudness"]["mixPeakDb"].as_f64().unwrap() <= 0.0);
    assert_eq!(v["loudness"]["monoCompatible"], true);
    let (status, lr) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/audio/loudness"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{lr}");
    let lrj: serde_json::Value = serde_json::from_str(&lr).unwrap();
    assert_eq!(lrj["loudness"]["valid"], true);
    assert!(lrj["messageFa"].as_str().unwrap().contains("بلندی"));

    let mut cfg = v["config"].clone();
    cfg["buses"][1]["volumeDb"] = serde_json::json!(-9.0);
    cfg["emitters"][0]["volumeDb"] = serde_json::json!(-5.0);
    cfg["accessibility"]["subtitleSize"] = serde_json::json!(1.25);
    cfg["templateVersion"] = serde_json::json!(0);
    let (status, denied_cfg) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setAudioConfig","audio":cfg}],"actor":{"kind":"agent","tool":"audio_mix_levels","tokenCost":8}}).to_string()));
    assert_eq!(status, 409, "{denied_cfg}");
    let (status, set) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setAudioConfig","audio":cfg}],"confirmed":true,"actor":{"kind":"agent","tool":"audio_mix_levels","tokenCost":8}}).to_string()));
    assert_eq!(status, 200, "{set}");
    let (status, upd) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(r#"{"commands":[{"type":"updateAudioTemplate"}],"actor":{"kind":"user"}}"#),
    );
    assert_eq!(status, 200, "{upd}");
    let uj: serde_json::Value = serde_json::from_str(&upd).unwrap();
    assert_eq!(uj["outcome"]["project"]["audio"]["templateVersion"], 1);
    assert_eq!(
        uj["outcome"]["project"]["audio"]["buses"][1]["volumeDb"],
        -9.0
    );
    assert_eq!(
        uj["outcome"]["project"]["audio"]["accessibility"]["subtitleSize"],
        1.25
    );

    let mut bad = uj["outcome"]["project"]["audio"].clone();
    bad["clips"][0]["peakDb"] = serde_json::json!(0.5);
    bad["buses"][0]["volumeDb"] = serde_json::json!(30.0);
    let (status, bad_res) = request(port, "POST", &format!("/api/projects/{id}/commands"), Some(&serde_json::json!({"commands":[{"type":"setAudioConfig","audio":bad}],"actor":{"kind":"user"}}).to_string()));
    assert_eq!(status, 422, "{bad_res}");
    assert!(bad_res.contains("messageFa") && bad_res.contains("messageEn"));

    for _ in 0..3 {
        let (st, _) = request(
            port,
            "POST",
            &format!("/api/projects/{id}/undo"),
            Some("{}"),
        );
        assert_eq!(st, 200);
    }
    let (status, undone) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{undone}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&undone).unwrap()["hash"],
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
    for t in [
        "audio_apply_showcase",
        "audio_mix_levels",
        "audio_assign_hooks",
        "audio_place_music",
        "audio_validate_loudness",
    ] {
        assert!(ids.contains(&t), "missing tool {t}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
