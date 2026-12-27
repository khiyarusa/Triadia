use base64::Engine;
use std::io::{Cursor, Read, Write};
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
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    let body = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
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
    let raw_body = &raw[split..];
    let body_bytes: Vec<u8> = if head.contains("transfer-encoding: chunked") {
        let mut out = Vec::new();
        let mut rest = raw_body;
        loop {
            let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") else {
                break;
            };
            let len = usize::from_str_radix(String::from_utf8_lossy(&rest[..pos]).trim(), 16)
                .unwrap_or(0);
            if len == 0 || rest.len() < pos + 2 + len {
                break;
            }
            out.extend_from_slice(&rest[pos + 2..pos + 2 + len]);
            rest = &rest[pos + 2 + len..];
            if rest.starts_with(b"\r\n") {
                rest = &rest[2..];
            }
        }
        out
    } else {
        raw_body.to_vec()
    };
    (status, String::from_utf8_lossy(&body_bytes).into_owned())
}

#[test]
fn material_presets_library_extract_and_downscale_http() {
    let data = std::env::temp_dir().join(format!("triadia-s12-e2e-{}", std::process::id()));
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
    // Real preset table endpoint.
    let (status, presets) = request(port, "GET", "/api/materials/presets", None);
    assert_eq!(status, 200, "{presets}");
    let pj: serde_json::Value = serde_json::from_str(&presets).unwrap();
    assert_eq!(pj["presets"].as_array().unwrap().len(), 7);
    let metal = pj["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "metal")
        .unwrap();
    assert_eq!(metal["params"]["metalness"], 1.0);
    assert!(metal["params"]["color"].as_str().unwrap().starts_with('#'));

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"متریال","nameEn":"Material test","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let scene_id = cj["project"]["scenes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            r#"{"commands":[{"type":"setPreset","preset":"weak"}],"confirmed":true,"actor":{"kind":"user"}}"#,
        ),
    );
    assert_eq!(status, 200);
    let node_id = cj["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| {
            n["components"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["type"] == "material")
        })
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, before_load) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let before_hash = serde_json::from_str::<serde_json::Value>(&before_load).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();

    // Apply preset through Command Bus.
    let preset_cmds = serde_json::json!({
        "commands": [{ "type": "applyMaterialPreset", "sceneId": scene_id, "nodeIds": [node_id], "preset": "glass" }]
    }).to_string();
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&preset_cmds),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["changedFields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["field"].as_str().unwrap().contains("material")));
    let (status, ap) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&preset_cmds),
    );
    assert_eq!(status, 200, "{ap}");
    let (_, after_preset) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let hash_preset = serde_json::from_str::<serde_json::Value>(&after_preset).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(hash_preset, before_hash);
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

    // Import a glTF model with a real material, then extract it into IR through HTTP.
    let gltf = include_bytes!("../../asset-pipeline/fixtures/rigged_anim.gltf");
    let import_body = serde_json::json!({
        "fileName": "rigged_anim.gltf",
        "contentBase64": base64::engine::general_purpose::STANDARD.encode(gltf),
        "rightsAcknowledged": true,
        "kind": "model",
        "licence": "CC0",
        "author": "Tester",
        "sourceUrl": "https://example.invalid/rigged.gltf"
    })
    .to_string();
    let (status, imp) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/assets/import"),
        Some(&import_body),
    );
    assert_eq!(status, 200, "{imp}");
    let impj: serde_json::Value = serde_json::from_str(&imp).unwrap();
    let model_id = impj["asset"]["id"].as_str().unwrap().to_string();
    let before_extract = impj["hash"].as_str().unwrap().to_string();
    let extract_body = serde_json::json!({
        "nodeId": node_id, "assetId": model_id,
        "actor": { "kind": "agent", "tool": "material_extract", "tokenCost": 12 }
    })
    .to_string();
    let (status, ext) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/materials/extract"),
        Some(&extract_body),
    );
    assert_eq!(status, 200, "{ext}");
    let extj: serde_json::Value = serde_json::from_str(&ext).unwrap();
    assert_eq!(extj["extracted"]["color"], "#ff8040");
    assert_eq!(extj["extracted"]["metallic"], 0.3);
    assert_eq!(extj["extracted"]["roughness"], 0.7);
    assert_eq!(extj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(extj["outcome"]["audit"]["tool"], "material_extract");
    let hash_extract = extj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_extract, before_extract);
    let (_, un2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un2).unwrap()["hash"],
        before_extract
    );

    // Import a 700px PNG, assign it as albedo, downscale to weak cap (512) in one click.
    let img = image::RgbaImage::from_fn(700, 700, |x, y| {
        image::Rgba([(x % 256) as u8, (y % 256) as u8, 128, 255])
    });
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let tex_body = serde_json::json!({
        "fileName": "big.png",
        "contentBase64": base64::engine::general_purpose::STANDARD.encode(&png),
        "rightsAcknowledged": true,
        "kind": "texture",
        "licence": "CC0",
        "author": "Tester",
        "sourceUrl": "https://example.invalid/big.png"
    })
    .to_string();
    let (status, timp) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/assets/import"),
        Some(&tex_body),
    );
    assert_eq!(status, 200, "{timp}");
    let tex_id = serde_json::from_str::<serde_json::Value>(&timp).unwrap()["asset"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let set_tex = serde_json::json!({ "commands": [{ "type": "setComponentField", "nodeId": node_id, "componentType": "material", "field": "textureAssetId", "value": tex_id }] }).to_string();
    let (status, st) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&set_tex),
    );
    assert_eq!(status, 200, "{st}");
    let hash_tex = serde_json::from_str::<serde_json::Value>(&st).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, dsc) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/materials/downscale"),
        Some(&serde_json::json!({"nodeId": node_id}).to_string()),
    );
    assert_eq!(status, 200, "{dsc}");
    let dscj: serde_json::Value = serde_json::from_str(&dsc).unwrap();
    assert_eq!(dscj["resizedAssets"].as_array().unwrap().len(), 1, "{dsc}");
    assert_eq!(dscj["resizedAssets"][0]["width"], 512);
    assert!(dscj["updatedSlots"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s == "textureAssetId"));
    let hash_down = dscj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_down, hash_tex);
    let (_, un3) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&un3).unwrap()["hash"],
        hash_tex
    );

    // Agent tools catalogue includes the stage 12 material tools.
    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    let tj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = tj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for id in [
        "material_preset",
        "material_create",
        "material_apply",
        "material_override",
        "material_copy",
        "material_extract",
    ] {
        assert!(ids.contains(&id), "missing tool {id}");
    }
    let _ = std::fs::remove_dir_all(&data);
}
