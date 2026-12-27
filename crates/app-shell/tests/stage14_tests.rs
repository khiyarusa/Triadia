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
fn graphics_presets_audit_optimize_agent_and_undo_through_http() {
    let data = std::env::temp_dir().join(format!("triadia-s14-e2e-{}", std::process::id()));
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
        .env("TRIADIA_DEVICE_RAM_MB", "2048")
        .env("TRIADIA_DEVICE_CORES", "2")
        .env("TRIADIA_DEVICE_GPU", "llvmpipe software")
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

    let (status, presets) = request(port, "GET", "/api/graphics/presets", None);
    assert_eq!(status, 200, "{presets}");
    let pj: serde_json::Value = serde_json::from_str(&presets).unwrap();
    assert_eq!(pj["presets"].as_array().unwrap().len(), 3);
    assert_eq!(pj["presets"][0]["key"], "weak");
    assert_eq!(pj["device"]["ramMb"], 2048);
    assert_eq!(pj["device"]["cpuCores"], 2);
    assert_eq!(pj["suggestion"]["suggested"], "weak");
    assert!(pj["suggestion"]["reasonFa"]
        .as_str()
        .unwrap()
        .contains("سبک"));
    assert!(pj["suggestion"]["reasonEn"]
        .as_str()
        .unwrap()
        .contains("Weak"));
    assert!(pj["suggestion"]["batteryNoteFa"]
        .as_str()
        .unwrap()
        .contains("اندروید"));

    let (status, detected) = request(port, "GET", "/api/graphics/detect", None);
    assert_eq!(status, 200, "{detected}");
    let dj: serde_json::Value = serde_json::from_str(&detected).unwrap();
    assert_eq!(dj["device"]["gpuClass"], "software");

    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"گرافیک","nameEn":"Graphics test","template":"slice"}"#),
    );
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let scene_id = cj["project"]["scenes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, before_load) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before: serde_json::Value = serde_json::from_str(&before_load).unwrap();
    let before_hash = before["hash"].as_str().unwrap().to_string();
    let scene_before = before["project"]["scenes"][0].clone();

    // GET graphics overview.
    let (status, g) = request(port, "GET", &format!("/api/projects/{id}/graphics"), None);
    assert_eq!(status, 200, "{g}");
    let gj: serde_json::Value = serde_json::from_str(&g).unwrap();
    assert_eq!(gj["preset"], "balanced");
    assert_eq!(gj["custom"], false);
    assert_eq!(gj["presets"].as_array().unwrap().len(), 3);
    assert!(gj["audit"]["usage"]["triangles"].as_u64().unwrap() > 0);

    // Preview preset switch: Diff shows graphics impact; scene IR unchanged.
    let preset_cmd = r#"{"commands":[{"type":"setPreset","preset":"weak"}]}"#;
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(preset_cmd),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["humanFa"]
        .to_string()
        .contains("کیفیت گرافیک"));
    assert!(pvj["preview"]["diff"]["changedFields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["field"] == "preset"));
    assert!(pvj["preview"]["diff"]["afterHash"].as_str().is_some());
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(preset_cmd),
    );
    assert_eq!(status, 200, "{ap}");
    let apj: serde_json::Value = serde_json::from_str(&ap).unwrap();
    assert_eq!(apj["outcome"]["project"]["settings"]["preset"], "weak");
    assert_eq!(
        apj["outcome"]["project"]["settings"]["advanced"]["maxLights"],
        4
    );
    assert_eq!(apj["outcome"]["project"]["scenes"][0], scene_before);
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
    // Agent preset change requires confirmation, then audits + undo exact.
    let agent_preset = r#"{"commands":[{"type":"setPreset","preset":"weak"}],"actor":{"kind":"agent","tool":"graphics_set_preset","tokenCost":8}}"#;
    let (status, err) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(agent_preset),
    );
    assert_eq!(status, 409, "{err}");
    let ej: serde_json::Value = serde_json::from_str(&err).unwrap();
    assert_eq!(ej["error"]["code"], "CONFIRMATION_REQUIRED");
    assert!(ej["error"]["messageFa"]
        .as_str()
        .unwrap()
        .contains("گرافیک"));
    assert!(ej["error"]["messageEn"]
        .as_str()
        .unwrap()
        .contains("graphics"));
    let agent_preset_confirmed = r#"{"commands":[{"type":"setPreset","preset":"weak"}],"confirmed":true,"actor":{"kind":"agent","tool":"graphics_set_preset","tokenCost":8}}"#;
    let (status, cm) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(agent_preset_confirmed),
    );
    assert_eq!(status, 200, "{cm}");
    let cmj: serde_json::Value = serde_json::from_str(&cm).unwrap();
    assert_eq!(cmj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(cmj["outcome"]["audit"]["tool"], "graphics_set_preset");
    assert_eq!(cmj["outcome"]["project"]["scenes"][0], scene_before);
    let (_, un_agent) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un_agent).unwrap()["hash"],
        before_hash
    );

    // Custom advanced knob + keep on preset switch + reset.
    let custom = r#"{"commands":[{"type":"setAdvancedGraphics","advanced":{"renderScale":0.7,"shadowQuality":"medium","maxLights":8,"textureMax":1024,"particleMultiplier":1.0,"aaMode":"fxaa","shadowDistance":45,"lodFar":100,"physicsTickHz":60,"effects":"standard","dynamicResolution":false,"fpsTarget":60}}],"confirmed":true,"actor":{"kind":"user"}}"#;
    let (status, cadv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(custom),
    );
    assert_eq!(status, 200, "{cadv}");
    let (_, g2) = request(port, "GET", &format!("/api/projects/{id}/graphics"), None);
    let g2j: serde_json::Value = serde_json::from_str(&g2).unwrap();
    assert_eq!(g2j["custom"], true);
    assert_eq!(g2j["advanced"]["renderScale"], 0.7);
    let keep = r#"{"commands":[{"type":"setPresetKeepAdvanced","preset":"ultra"}],"confirmed":true,"actor":{"kind":"user"}}"#;
    let (status, kept) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(keep),
    );
    assert_eq!(status, 200, "{kept}");
    let keptj: serde_json::Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(keptj["outcome"]["project"]["settings"]["preset"], "ultra");
    assert_eq!(
        keptj["outcome"]["project"]["settings"]["advanced"]["renderScale"],
        0.7
    );
    let reset = r#"{"commands":[{"type":"resetAdvancedGraphics"}],"confirmed":true,"actor":{"kind":"user"}}"#;
    let (status, reset_r) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(reset),
    );
    assert_eq!(status, 200, "{reset_r}");
    let resetj: serde_json::Value = serde_json::from_str(&reset_r).unwrap();
    assert_eq!(
        resetj["outcome"]["project"]["settings"]["advanced"]["renderScale"],
        1.0
    );
    assert_eq!(
        resetj["outcome"]["project"]["settings"]["advanced"]["aaMode"],
        "msaa4x"
    );
    // Invalid advanced rejected atomically with bilingual validation error.
    let bad = r#"{"commands":[{"type":"setAdvancedGraphics","advanced":{"renderScale":9.0,"shadowQuality":"medium","maxLights":8,"textureMax":1024,"particleMultiplier":1.0,"aaMode":"fxaa"}}],"confirmed":true}"#;
    let (status, bad_r) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(bad),
    );
    assert_eq!(status, 422, "{bad_r}");
    assert!(bad_r.contains("ADVANCED_GRAPHICS_RANGE") || bad_r.contains("messageFa"));
    // Reset back to balanced/clean state for optimize test.
    let reset_balanced = r#"{"commands":[{"type":"setPreset","preset":"weak"}],"confirmed":true,"actor":{"kind":"user"}}"#;
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(reset_balanced),
    );
    assert_eq!(status, 200);

    // Build an over-budget scene through the Command Bus.
    let mut nodes = Vec::new();
    for i in 0..6 {
        nodes.push(serde_json::json!({
            "type": "createNode",
            "sceneId": scene_id,
            "node": {
                "id": format!("s14-light-{i}"),
                "parentId": null,
                "name": format!("Extra light {i}"),
                "transform": {"position": [i as f64, 3.0, 0.0], "rotationEulerDeg": [0,0,0], "scale": [1,1,1]},
                "kind": "light",
                "components": [{"type":"light","lightType":"omni","color":[1,0.8,0.6],"intensity":1.0,"range":8,"shadows":true,"direction":[0,0,0]}],
                "visible": true,
                "locked": false,
                "tags": []
            }
        }));
    }
    nodes.push(serde_json::json!({
        "type": "createNode",
        "sceneId": scene_id,
        "node": {
            "id": "s14-dust",
            "parentId": null,
            "name": "Dust storm",
            "transform": {"position": [0,2,0], "rotationEulerDeg": [0,0,0], "scale": [1,1,1]},
            "kind": "prop",
            "components": [{"type":"particle","amount":900,"lifetime":1.2,"color":[1,0.9,0.7],"emitting":true}],
            "visible": true,
            "locked": false,
            "tags": []
        }
    }));
    let stress_body =
        serde_json::json!({"commands": nodes, "confirmed": true, "actor": {"kind":"user"}})
            .to_string();
    let (status, stress) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&stress_body),
    );
    assert_eq!(status, 200, "{stress}");
    let pre_opt_hash = serde_json::from_str::<serde_json::Value>(&stress).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, audit_r) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/audit"),
        Some(&serde_json::json!({"sceneId": scene_id, "targetPreset": "weak"}).to_string()),
    );
    assert_eq!(status, 200, "{audit_r}");
    let aj: serde_json::Value = serde_json::from_str(&audit_r).unwrap();
    let codes: Vec<&str> = aj["audit"]["issues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["code"].as_str().unwrap())
        .collect();
    for code in [
        "OVER_BUDGET_LIGHTS",
        "OVER_BUDGET_SHADOW_LIGHTS",
        "OVER_BUDGET_PARTICLES",
    ] {
        assert!(codes.contains(&code), "missing {code}: {codes:?}");
    }
    assert!(!aj["audit"]["fixes"].as_array().unwrap().is_empty());
    let (status, bad_audit) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/audit"),
        Some(r#"{"targetPreset":"potato"}"#),
    );
    assert_eq!(status, 400);
    assert!(bad_audit.contains("GRAPHICS_PRESET_INVALID") && bad_audit.contains("messageFa"));

    let (status, opt) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/optimize"),
        Some(&serde_json::json!({"sceneId": scene_id}).to_string()),
    );
    assert_eq!(status, 200, "{opt}");
    let oj: serde_json::Value = serde_json::from_str(&opt).unwrap();
    assert!(!oj["commands"].as_array().unwrap().is_empty());
    assert_eq!(oj["preview"]["diff"]["changed"], true);

    // Agent optimization requires confirmation and leaves hash untouched.
    let apply_unconfirmed = format!(
        r#"{{"sceneId":"{scene_id}","actor":{{"kind":"agent","tool":"graphics_optimize_budget","tokenCost":14}}}}"#
    );
    let (status, denied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/optimize/apply"),
        Some(&apply_unconfirmed),
    );
    assert_eq!(status, 409, "{denied}");
    let denj: serde_json::Value = serde_json::from_str(&denied).unwrap();
    assert_eq!(denj["error"]["code"], "CONFIRMATION_REQUIRED");
    assert!(denj["error"]["messageFa"]
        .as_str()
        .unwrap()
        .contains("بهینه‌سازی"));
    assert!(denj["error"]["messageEn"]
        .as_str()
        .unwrap()
        .contains("Optimizing"));
    assert!(denj["error"]["details"]["fixCount"].as_u64().unwrap() >= 1);
    let (_, after_deny) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&after_deny).unwrap()["hash"],
        pre_opt_hash
    );

    let apply_confirmed = format!(
        r#"{{"sceneId":"{scene_id}","confirmed":true,"actor":{{"kind":"agent","tool":"graphics_optimize_budget","tokenCost":14}}}}"#
    );
    let (status, applied) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/optimize/apply"),
        Some(&apply_confirmed),
    );
    assert_eq!(status, 200, "{applied}");
    let apj: serde_json::Value = serde_json::from_str(&applied).unwrap();
    assert_eq!(apj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(apj["outcome"]["audit"]["tool"], "graphics_optimize_budget");
    assert_eq!(apj["outcome"]["audit"]["tokenCost"], 14);
    assert!(apj["applied"].as_array().unwrap().len() >= 2);
    assert_ne!(apj["hash"], pre_opt_hash);
    let (_, after_opt) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/audit"),
        Some(&serde_json::json!({"sceneId": scene_id, "targetPreset": "weak"}).to_string()),
    );
    let after_aj: serde_json::Value = serde_json::from_str(&after_opt).unwrap();
    assert!(
        after_aj["audit"]["issues"].as_array().unwrap().is_empty(),
        "{after_aj}"
    );
    let (_, un_opt) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un_opt).unwrap()["hash"],
        pre_opt_hash
    );
    // Second optimize apply with no fixes -> 400 NO_FIXES after applying? undo restored over budget.
    let (_, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/redo"),
        Some("{}"),
    );
    let (status, nofix) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/graphics/optimize/apply"),
        Some(&format!(
            r#"{{"sceneId":"{scene_id}","confirmed":true,"actor":{{"kind":"user"}}}}"#
        )),
    );
    assert_eq!(status, 400, "{nofix}");
    assert!(nofix.contains("NO_FIXES") && nofix.contains("messageFa"));

    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for tool in [
        "graphics_set_preset",
        "graphics_tune_advanced",
        "graphics_optimize_budget",
        "graphics_detect_device",
    ] {
        assert!(ids.contains(&tool), "missing tool {tool}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
