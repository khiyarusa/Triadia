use base64::Engine;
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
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
    let body = response.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

#[test]
fn terrain_http_route_commands_diff_agent_and_undo_exact_hash() {
    let data = std::env::temp_dir().join(format!("triadia-s10-e2e-{}", std::process::id()));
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
    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(
            &serde_json::json!({
                "nameFa": "زمین آزمایشی", "nameEn": "Terrain test", "template": "blank"
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 201, "create failed: {created}");
    let cj: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = cj["project"]["id"].as_str().unwrap().to_string();
    let (_, load) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let lj: serde_json::Value = serde_json::from_str(&load).unwrap();
    let scene_id = lj["project"]["scenes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Before creation the route reports terrain:null.
    let (status, t0) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/terrain?sceneId={scene_id}"),
        None,
    );
    assert_eq!(status, 200, "{t0}");
    let t0j: serde_json::Value = serde_json::from_str(&t0).unwrap();
    assert!(t0j["terrain"].is_null());

    // Create through Command Bus with weak preset cap on 64? authored 64 balanced.
    let create_cmd = serde_json::json!({
        "commands": [{ "type": "createTerrain", "sceneId": scene_id, "resolution": 32, "size": [64, 64], "heightScale": 6, "seed": 7 }],
        "confirmed": false,
        "actor": { "kind": "agent", "tool": "terrain_create", "tokenCost": 12 }
    })
    .to_string();
    let (status, res) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&create_cmd),
    );
    assert_eq!(status, 200, "create terrain failed: {res}");
    let rj: serde_json::Value = serde_json::from_str(&res).unwrap();
    let hash_after_create = rj["hash"].as_str().unwrap().to_string();
    assert_eq!(rj["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(rj["outcome"]["audit"]["tool"], "terrain_create");
    assert!(rj["outcome"]["diff"]["humanFa"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("زمین")));
    assert!(rj["outcome"]["diff"]["humanEn"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("Terrain added")));

    // Terrain route returns decoded arrays, layers, budget and scatter preview.
    let (status, t1) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/terrain?sceneId={scene_id}"),
        None,
    );
    assert_eq!(status, 200, "{t1}");
    let t1j: serde_json::Value = serde_json::from_str(&t1).unwrap();
    let terrain = &t1j["terrain"];
    assert_eq!(terrain["resolution"], 32);
    assert_eq!(terrain["layersCount"], 3);
    assert_eq!(terrain["budget"]["triangles"], 1922);
    let heights = base64::engine::general_purpose::STANDARD
        .decode(terrain["heightsBase64"].as_str().unwrap())
        .unwrap();
    assert_eq!(heights.len(), 32 * 32 * 4);
    let splat = base64::engine::general_purpose::STANDARD
        .decode(terrain["splatBase64"].as_str().unwrap())
        .unwrap();
    assert_eq!(splat.len(), 32 * 32 * 3);
    let holes = base64::engine::general_purpose::STANDARD
        .decode(terrain["holesBase64"].as_str().unwrap())
        .unwrap();
    assert_eq!(holes.len(), 32 * 32);

    // Preview sculpt gives human fa/en diff before applying.
    let sculpt = serde_json::json!({
        "commands": [{
            "type": "terrainSculpt",
            "sceneId": scene_id,
            "stroke": { "mode": "raise", "dabs": [{ "center": [0, 0], "radius": 10, "strength": 0.5, "falloff": 0.5 }] }
        }]
    })
    .to_string();
    let (status, pv) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&sculpt),
    );
    assert_eq!(status, 200, "{pv}");
    let pvj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert!(pvj["preview"]["diff"]["humanFa"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("ارتفاع")));
    assert!(pvj["preview"]["diff"]["humanEn"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v.as_str().unwrap().contains("Terrain heights change")));
    assert_ne!(
        pvj["preview"]["beforeHash"].as_str().unwrap(),
        pvj["preview"]["afterHash"].as_str().unwrap()
    );

    // Agent broad generate requires confirmation (409), then works with confirmation.
    let generate = serde_json::json!({
        "commands": [{
            "type": "terrainGenerate",
            "sceneId": scene_id,
            "preset": "hills",
            "seed": 5,
            "amplitude": 0.8,
            "erosionPasses": 1
        }],
        "confirmed": false,
        "actor": { "kind": "agent", "tool": "terrain_generate", "tokenCost": 16 }
    })
    .to_string();
    let (status, err) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&generate),
    );
    assert_eq!(status, 409, "{err}");
    assert!(err.contains("CONFIRMATION_REQUIRED"));
    assert!(err.contains("تأیید") || err.contains("مطمئنی"));
    assert!(err.contains("Are you sure"));
    let (_, still) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let stillj: serde_json::Value = serde_json::from_str(&still).unwrap();
    assert_eq!(stillj["hash"].as_str().unwrap(), hash_after_create);

    let confirmed = generate.replace("\"confirmed\":false", "\"confirmed\":true");
    let (status, gen) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&confirmed),
    );
    assert_eq!(status, 200, "{gen}");
    let genj: serde_json::Value = serde_json::from_str(&gen).unwrap();
    let hash_after_generate = genj["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_after_generate, hash_after_create);

    // Undo generate then create restores exact pre-terrain hash.
    let (status, u1) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{u1}");
    let u1j: serde_json::Value = serde_json::from_str(&u1).unwrap();
    assert_eq!(u1j["hash"].as_str().unwrap(), hash_after_create);
    let (status, u2) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/undo"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{u2}");
    let u2j: serde_json::Value = serde_json::from_str(&u2).unwrap();
    let (_, t_after) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/terrain?sceneId={scene_id}"),
        None,
    );
    assert!(serde_json::from_str::<serde_json::Value>(&t_after).unwrap()["terrain"].is_null());
    assert_eq!(u2j["hash"].as_str().unwrap(), lj["hash"].as_str().unwrap());

    // Agent tool catalogue lists all terrain tools bilingually.
    let (status, tools) = request(port, "GET", "/api/agent/tools", None);
    assert_eq!(status, 200);
    let toolsj: serde_json::Value = serde_json::from_str(&tools).unwrap();
    let ids: Vec<&str> = toolsj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    for id in [
        "terrain_create",
        "terrain_generate",
        "terrain_sculpt",
        "terrain_paint",
        "terrain_flatten_pad",
        "terrain_auto_paint",
        "terrain_set_layers",
    ] {
        assert!(ids.contains(&id), "missing tool {id}: {ids:?}");
    }
    let terrain_tool = toolsj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "terrain_generate")
        .unwrap();
    assert_eq!(terrain_tool["confirmation"], "broad");
    assert!(!terrain_tool["nameFa"].as_str().unwrap().is_empty());
    assert!(!terrain_tool["nameEn"].as_str().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&data);
}
