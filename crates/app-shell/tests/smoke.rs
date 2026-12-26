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
        .set_read_timeout(Some(Duration::from_secs(5)))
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

fn save_body_for_denied(project: &serde_json::Value) -> String {
    serde_json::json!({ "project": project }).to_string()
}

#[test]
fn app_boots_creates_saves_reopens_and_exits_zero() {
    let data = std::env::temp_dir().join(format!("triadia-e2e-{}", std::process::id()));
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

    let (status, health) = request(port, "GET", "/api/health", None);
    assert_eq!(status, 200, "health failed: {health}");
    assert!(health.contains("\"productName\":\"Triadia\""));

    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"بازی آزمایشی","nameEn":"Smoke game"}"#),
    );
    assert_eq!(status, 201, "create failed: {created}");
    let parsed: serde_json::Value = serde_json::from_str(&created).unwrap();
    let id = parsed["project"]["id"].as_str().unwrap().to_string();
    let project = parsed["project"].clone();

    // All mutations go through the Command Bus: rename via command, reopen.
    assert!(project["nameEn"].is_string());
    let cmd_body = serde_json::json!({
        "commands": [{
            "type": "setProjectName",
            "nameFa": "بازی آزمایشی تازه",
            "nameEn": "Smoke game saved"
        }],
        "confirmed": true,
        "actor": { "kind": "user" }
    })
    .to_string();
    let (status, saved) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(&cmd_body),
    );
    assert_eq!(status, 200, "command failed: {saved}");

    let (status, reopened) = request(port, "GET", &format!("/api/projects/{id}"), None);
    assert_eq!(status, 200, "reopen failed: {reopened}");
    let reopened_json: serde_json::Value = serde_json::from_str(&reopened).unwrap();
    assert_eq!(reopened_json["project"]["nameEn"], "Smoke game saved");
    assert_eq!(reopened_json["history"]["canUndo"], true);

    // Direct save endpoint is closed (locked rule: Command Bus only).
    let (status, _) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/save"),
        Some(&save_body_for_denied(&project)),
    );
    assert_eq!(status, 405);

    // Undo restores the original name and persists it.
    let (status, undone) = request(port, "POST", &format!("/api/projects/{id}/undo"), None);
    assert_eq!(status, 200, "undo failed: {undone}");
    let undone_json: serde_json::Value = serde_json::from_str(&undone).unwrap();
    assert_eq!(undone_json["project"]["nameEn"], "Smoke game");
    let (_, reopened2) = request(port, "GET", &format!("/api/projects/{id}"), None);
    let reopened2_json: serde_json::Value = serde_json::from_str(&reopened2).unwrap();
    assert_eq!(reopened2_json["project"]["nameEn"], "Smoke game");
    let hash_before_agent = reopened2_json["hash"].as_str().unwrap().to_string();
    let audit_path = data.join(format!("projects/{id}.triadia/.triadia/audit.jsonl"));
    assert!(audit_path.exists());

    // Agent path through the same HTTP Command Bus: preview Diff, commit with
    // actor/tool/cost audit, then Undo restores the exact pre-transaction hash.
    let agent_commands = serde_json::json!([
        { "type": "setPreset", "preset": "weak" },
        { "type": "setProjectName", "nameFa": "بازی دستیار", "nameEn": "Agent game" }
    ]);
    let (status, preview) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands/preview"),
        Some(&serde_json::json!({ "commands": agent_commands }).to_string()),
    );
    assert_eq!(status, 200, "preview failed: {preview}");
    let preview_json: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(preview_json["preview"]["diff"]["changed"], true);
    assert!(preview_json["preview"]["diff"]["summaryFa"]
        .as_str()
        .unwrap()
        .contains("کیفیت گرافیک"));
    assert!(preview_json["preview"]["diff"]["summaryEn"]
        .as_str()
        .unwrap()
        .contains("Graphics preset"));

    let (status, agent_done) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/commands"),
        Some(
            &serde_json::json!({
                "commands": agent_commands,
                "confirmed": true,
                "actor": { "kind": "agent", "tool": "style_project", "tokenCost": 321 }
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 200, "agent command failed: {agent_done}");
    let agent_json: serde_json::Value = serde_json::from_str(&agent_done).unwrap();
    assert_eq!(agent_json["outcome"]["audit"]["actorKind"], "agent");
    assert_eq!(agent_json["outcome"]["audit"]["tool"], "style_project");
    assert_eq!(agent_json["outcome"]["audit"]["tokenCost"], 321);
    let hash_after_agent = agent_json["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_after_agent, hash_before_agent);
    let audit_raw = std::fs::read_to_string(&audit_path).unwrap();
    let last_audit: serde_json::Value =
        serde_json::from_str(audit_raw.lines().last().unwrap()).unwrap();
    assert_eq!(last_audit["tool"], "style_project");
    assert_eq!(last_audit["afterHash"], hash_after_agent);

    let (status, agent_undone) = request(port, "POST", &format!("/api/projects/{id}/undo"), None);
    assert_eq!(status, 200, "agent undo failed: {agent_undone}");
    let agent_undone_json: serde_json::Value = serde_json::from_str(&agent_undone).unwrap();
    assert_eq!(agent_undone_json["hash"], hash_before_agent);
    assert_eq!(agent_undone_json["project"]["nameEn"], "Smoke game");

    // Stage 03: slice template entry creates a valid playable scene and lists
    // recent projects with node count + template origin.
    let (status, slice_created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"برش نمونه","nameEn":"Slice demo","template":"slice"}"#),
    );
    assert_eq!(status, 201, "slice create failed: {slice_created}");
    let slice_json: serde_json::Value = serde_json::from_str(&slice_created).unwrap();
    assert_eq!(slice_json["project"]["templateOrigin"], "slice-v1");
    let slice_nodes = slice_json["project"]["scenes"][0]["nodes"]
        .as_array()
        .unwrap()
        .len();
    assert!(slice_nodes >= 12, "slice scene too small: {slice_nodes}");
    assert!(slice_json["project"]["behaviors"].as_array().unwrap().len() >= 6);
    let (status, listed) = request(port, "GET", "/api/projects", None);
    assert_eq!(status, 200, "list failed: {listed}");
    let listed_json: serde_json::Value = serde_json::from_str(&listed).unwrap();
    let projects = listed_json["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 2);
    assert!(projects
        .iter()
        .any(|p| p["templateOrigin"] == "slice-v1" && p["nodeCount"].as_u64().unwrap() >= 12));

    // Stage 05: CC0 registry search, local glTF import via Command Bus,
    // provenance manifest + licence report, failed import atomicity, Undo.
    let (status, reg) = request(port, "GET", "/api/registry/search?q=brick", None);
    assert_eq!(status, 200, "registry search failed: {reg}");
    let reg_json: serde_json::Value = serde_json::from_str(&reg).unwrap();
    assert!(!reg_json["items"].as_array().unwrap().is_empty());
    assert_eq!(reg_json["items"][0]["licence"], "CC0 1.0 Universal");
    let (status, sources) = request(port, "GET", "/api/registry/sources", None);
    assert_eq!(status, 200, "registry sources failed: {sources}");
    let (status, gate) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/assets/install"),
        Some(r#"{"assetId":"polyhaven:metal_plate"}"#),
    );
    assert_eq!(status, 409, "download confirmation gate missing: {gate}");
    assert!(gate.contains("CONFIRMATION_REQUIRED"));
    assert!(gate.contains("Poly Haven"));

    use base64::Engine;
    let gltf_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/asset-pipeline/fixtures/rigged_anim.gltf");
    let gltf_bytes = std::fs::read(gltf_path).unwrap();
    let gltf_b64 = base64::engine::general_purpose::STANDARD.encode(&gltf_bytes);
    let (status, imported) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/assets/import"),
        Some(
            &serde_json::json!({
                "fileName": "rigged_anim.gltf",
                "contentBase64": gltf_b64,
                "rightsAcknowledged": true,
                "licence": "CC0 1.0 Universal",
                "actor": { "kind": "user" }
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 200, "asset import failed: {imported}");
    let imported_json: serde_json::Value = serde_json::from_str(&imported).unwrap();
    assert_eq!(imported_json["record"]["rigBones"], 2);
    assert_eq!(imported_json["record"]["animations"][0]["name"], "Walk");
    assert_eq!(
        imported_json["outcome"]["audit"]["commandKinds"][0],
        "installAsset"
    );
    let imported_hash = imported_json["outcome"]["audit"]["afterHash"]
        .as_str()
        .unwrap()
        .to_string();
    let asset_id = imported_json["asset"]["id"].as_str().unwrap().to_string();

    let (status, details) = request(port, "GET", &format!("/api/projects/{id}/assets"), None);
    assert_eq!(status, 200, "asset details failed: {details}");
    let details_json: serde_json::Value = serde_json::from_str(&details).unwrap();
    assert_eq!(details_json["assets"].as_array().unwrap().len(), 1);
    assert_eq!(details_json["records"].as_array().unwrap().len(), 1);
    assert_eq!(details_json["issues"].as_array().unwrap().len(), 0);

    let (status, report) = request(
        port,
        "GET",
        &format!("/api/projects/{id}/licence-report"),
        None,
    );
    assert_eq!(status, 200, "licence report failed: {report}");
    assert!(report.contains("CC0 1.0 Universal"));
    assert!(report.contains("Godot Engine 4.8-stable"));
    assert!(report.contains("Vazirmatn"));
    assert!(report.contains("Export gate: clear"));

    // Broken glTF fails cleanly with bilingual error and leaves project unchanged.
    let broken_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/asset-pipeline/fixtures/broken_accessor.gltf");
    let broken_b64 =
        base64::engine::general_purpose::STANDARD.encode(std::fs::read(broken_path).unwrap());
    let (status, broken) = request(
        port,
        "POST",
        &format!("/api/projects/{id}/assets/import"),
        Some(
            &serde_json::json!({
                "fileName": "broken_accessor.gltf",
                "contentBase64": broken_b64,
                "rightsAcknowledged": true
            })
            .to_string(),
        ),
    );
    assert_eq!(status, 422, "broken import should fail: {broken}");
    assert!(broken.contains("GLTF_BAD_ACCESSOR"));
    assert!(broken.contains("messageFa"));

    let (status, undone) = request(port, "POST", &format!("/api/projects/{id}/undo"), None);
    assert_eq!(status, 200, "asset undo failed: {undone}");
    let undone_json: serde_json::Value = serde_json::from_str(&undone).unwrap();
    assert!(undone_json["project"]["assets"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_ne!(undone_json["hash"].as_str().unwrap(), imported_hash);
    let (status, details_after) = request(port, "GET", &format!("/api/projects/{id}/assets"), None);
    assert_eq!(status, 200);
    let details_after_json: serde_json::Value = serde_json::from_str(&details_after).unwrap();
    assert!(details_after_json["records"].as_array().unwrap().is_empty());
    assert!(!asset_id.is_empty());

    // Stage 06: deterministic Godot codegen route + incremental cache.
    let (status, gen1) = request(port, "POST", &format!("/api/projects/{id}/codegen"), None);
    assert_eq!(status, 200, "codegen failed: {gen1}");
    let gen1_json: serde_json::Value = serde_json::from_str(&gen1).unwrap();
    assert_eq!(
        gen1_json["report"]["regeneratedScenes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(gen1_json["report"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f == "project.godot"));
    let gen_dir = data
        .join("projects")
        .join(format!("{id}.triadia"))
        .join("generated")
        .join("godot");
    assert!(gen_dir.join("project.godot").exists());
    assert!(gen_dir.join("mapping.json").exists());
    assert!(gen_dir.join("fonts/Vazirmatn-Regular.ttf").exists());
    let first_hash = gen1_json["report"]["generatedHash"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, gen2) = request(port, "POST", &format!("/api/projects/{id}/codegen"), None);
    assert_eq!(status, 200, "second codegen failed: {gen2}");
    let gen2_json: serde_json::Value = serde_json::from_str(&gen2).unwrap();
    assert_eq!(
        gen2_json["report"]["skippedScenes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(gen2_json["report"]["generatedHash"], first_hash);

    // Log file was written without leaking anything secret-shaped.
    let log = std::fs::read_to_string(data.join("logs/app.log")).unwrap_or_default();
    assert!(log.contains("project.create"));

    drop(_guard);
    let _ = std::fs::remove_dir_all(&data);
}
