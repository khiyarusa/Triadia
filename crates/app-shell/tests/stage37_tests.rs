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
        .set_read_timeout(Some(Duration::from_secs(60)))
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
fn stage37_profiler_report_runtime_tolerance_one_click_fix_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s37-e2e-{}", std::process::id()));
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
    let (_, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"پروفایلر","nameEn":"Profiler","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let get_proj = || {
        let (_, p) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        serde_json::from_str::<serde_json::Value>(&p).unwrap()
    };
    // Create 4 identical repeated boxes + a sphere (LOD) + 6 extra omni lights via Command Bus.
    let mut cmds: Vec<serde_json::Value> = Vec::new();
    for i in 0..4 {
        cmds.push(serde_json::json!({"type":"createNode","node":{
            "id": format!("rep-{i}"), "parentId": null, "name": format!("Repeated box {i}"),
            "transform": {"position": [i as f64, 0.5, 0.0], "rotationEulerDeg": [0,0,0], "scale": [1,1,1]},
            "kind": "prop",
            "components": [
                {"type":"mesh","shape":{"kind":"box","size":[1,1,1]}},
                {"type":"material","color":"#4dd4c6","roughness":0.7,"metalness":0.0,"emissive":"#000000","emissiveStrength":0.0,"textureAssetId":null,"transparency":0.0,"uvScale":1.0}
            ],
            "visible": true, "locked": false, "tags": []
        }}));
    }
    cmds.push(serde_json::json!({"type":"createNode","node":{
        "id": "ball-1", "parentId": null, "name": "Ball",
        "transform": {"position": [4.0, 1.0, 0.0], "rotationEulerDeg": [0,0,0], "scale": [1,1,1]},
        "kind": "prop",
        "components": [
            {"type":"mesh","shape":{"kind":"sphere","radius":1.0}},
            {"type":"material","color":"#ffffff","roughness":0.5,"metalness":0.0,"emissive":"#000000","emissiveStrength":0.0,"textureAssetId":null,"transparency":0.0,"uvScale":1.0}
        ],
        "visible": true, "locked": false, "tags": []
    }}));
    for i in 0..6 {
        cmds.push(serde_json::json!({"type":"createNode","node":{
            "id": format!("lamp-{i}"), "parentId": null, "name": format!("Lamp {i}"),
            "transform": {"position": [i as f64 * 2.0, 3.0, 0.0], "rotationEulerDeg": [0,0,0], "scale": [1,1,1]},
            "kind": "light",
            "components": [
                {"type":"light","lightType":"omni","color":[1,1,1],"intensity":1.0,"range":8.0,"shadows":false,"direction":[0,-90,0]}
            ],
            "visible": true, "locked": false, "tags": []
        }}));
    }
    let body = serde_json::json!({"commands": cmds, "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let h0 = get_proj()["hash"].as_str().unwrap().to_string();
    // Profiler report at weak presets: traffic light rows, fixes and benchmark.
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/profiler?targetPreset=weak"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let pj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let report = &pj["report"];
    assert_eq!(report["preset"], "weak");
    let rows = report["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["id"] == "triangles"));
    assert!(rows.iter().any(|r| r["id"] == "drawCalls"));
    assert!(rows.iter().any(|r| r["id"] == "textureMb"));
    assert!(rows.iter().any(|r| r["id"] == "entities"));
    assert!(rows
        .iter()
        .all(|r| ["green", "amber", "red"].contains(&r["status"].as_str().unwrap())));
    assert!(report["benchmark"]["sceneHash"].as_str().unwrap().len() > 10);
    let fixes = report["fixes"].as_array().unwrap();
    let kinds: Vec<String> = fixes
        .iter()
        .map(|f| f["kind"].as_str().unwrap().to_string())
        .collect();
    assert!(kinds.contains(&"instancing".to_string()), "{kinds:?}");
    assert!(kinds.contains(&"light_limits".to_string()), "{kinds:?}");
    assert!(kinds.contains(&"lod".to_string()), "{kinds:?}");
    // Apply instancing fix one-click through Command Bus: hash changes, instancedGroups > 0, draw calls fall; Undo exact.
    let inst = fixes.iter().find(|f| f["kind"] == "instancing").unwrap();
    let fix_id = inst["id"].as_str().unwrap().to_string();
    let dc_before = report["recount"]["drawCalls"].as_u64().unwrap();
    let fix_body = serde_json::json!({"sceneId": report["sceneId"], "targetPreset": "weak", "fixId": fix_id, "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiler/fix/apply"),
        Some(&fix_body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let fj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(fj["outcome"]["audit"]["commandKinds"][0], "setTags");
    let h1 = get_proj()["hash"].as_str().unwrap().to_string();
    assert_ne!(h0, h1);
    assert!(fj["report"]["recount"]["instancedGroups"].as_u64().unwrap() >= 1);
    assert!(fj["report"]["recount"]["drawCalls"].as_u64().unwrap() < dc_before);
    let (status, raw) = request(port, "POST", &format!("/api/projects/{pid}/undo"), None);
    assert_eq!(status, 200, "{raw}");
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h0);
    // Apply LOD fix on sphere -> mesh shape changes via setComponentField, Undo exact.
    let lod_id = fixes.iter().find(|f| f["kind"] == "lod").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let lod_body = serde_json::json!({"sceneId": report["sceneId"], "targetPreset": "weak", "fixId": lod_id, "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/profiler/fix/apply"),
        Some(&lod_body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let lj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(
        lj["outcome"]["audit"]["commandKinds"][0],
        "setComponentField"
    );
    assert!(
        lj["report"]["recount"]["triangles"].as_u64().unwrap()
            < report["recount"]["triangles"].as_u64().unwrap()
    );
    let (status, raw) = request(port, "POST", &format!("/api/projects/{pid}/undo"), None);
    assert_eq!(status, 200, "{raw}");
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h0);
    // Runtime query adds FPS/frame rows and tolerance comparison.
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/profiler?source=play&fps=15&frameMs=66.6&drawCalls={dc_before}&triangles={}&entities={}", report["recount"]["triangles"], report["recount"]["entities"]),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let rj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(rj["report"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == "runtimeFps" && r["status"] == "red"));
    assert_eq!(rj["report"]["runtimeComparison"]["available"], true);
    // Texture fix (if present) requires material downscale endpoint.
    if let Some(tf) = fixes.iter().find(|f| f["kind"] == "texture_resize") {
        let tf_body = serde_json::json!({"fixId": tf["id"], "sceneId": report["sceneId"]});
        let (status, raw) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/profiler/fix/apply"),
            Some(&tf_body.to_string()),
        );
        assert_eq!(status, 400, "{raw}");
        assert!(raw.contains("USE_MATERIAL_DOWNSCALE"));
    }
    let _ = std::fs::remove_dir_all(&data);
}
