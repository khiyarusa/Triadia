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
            let size_str = String::from_utf8_lossy(&rest[..pos]);
            let size = usize::from_str_radix(size_str.trim(), 16).unwrap_or(0);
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

#[test]
fn stage40_http_bundle_backup_integrity_repair_storage_and_migrations() {
    let data = std::env::temp_dir().join(format!("triadia-s40-e2e-{}", std::process::id()));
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
    // Migration report endpoint.
    let (status, raw) = request(port, "GET", "/api/migrations", None);
    assert_eq!(status, 200, "{raw}");
    let mj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(mj["supportedIrVersion"], 1);
    assert!(!mj["chain"].as_array().unwrap().is_empty());
    assert!(mj["downgradeMessageFa"]
        .as_str()
        .unwrap()
        .contains("جدیدتر"));
    // Create project and import a real CC0 fixture asset.
    let (status, created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"بسته","nameEn":"Bundle","template":"slice"}"#),
    );
    assert_eq!(status, 201, "{created}");
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let png = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../asset-pipeline/fixtures/material_set/albedo.png"),
    )
    .unwrap();
    let imp = serde_json::json!({
        "fileName": "albedo.png", "contentBase64": base64::engine::general_purpose::STANDARD.encode(&png),
        "rightsAcknowledged": true, "licence": "CC0 1.0 Universal", "actor": {"kind": "user"}
    });
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/assets/import"),
        Some(&imp.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let h_before = serde_json::from_str::<serde_json::Value>(&raw).unwrap()["hash"]
        .as_str()
        .unwrap()
        .to_string();
    // Bundle download excludes secret-looking file in project folder.
    let project_dir = data.join("projects").join(format!("{pid}.triadia"));
    std::fs::write(project_dir.join("private.key"), b"TOPSECRETKEY").unwrap();
    let (status, bundle) = request_raw(port, "GET", &format!("/api/projects/{pid}/bundle"), b"");
    assert_eq!(status, 200);
    assert!(!String::from_utf8_lossy(&bundle).contains("TOPSECRETKEY"));
    let files = match asset_pipeline::zip::extract_zip_files(&bundle, 20_000_000) {
        Ok(f) => f,
        Err(e) => panic!(
            "bundle len={} head={:?} err={}",
            bundle.len(),
            &bundle[..bundle.len().min(16)],
            e.message_en
        ),
    };
    let names: Vec<String> = files.iter().map(|(n, _)| n.clone()).collect();
    assert!(names.contains(&"bundle.json".to_string()));
    assert!(names.contains(&"project.ir.json".to_string()));
    assert!(names.contains(&"assets.manifest.json".to_string()));
    assert!(names.iter().any(|n| n.starts_with("assets/")));
    // Corrupted bundle rejected cleanly (422), no project created.
    let mut bad = files.clone();
    for (n, b) in &mut bad {
        if n == "project.ir.json" {
            b.push(b' ');
        }
    }
    let mut bad_zip = Vec::new();
    app_shell::export::write_zip_store_to_vec(&mut bad_zip, &bad);
    let bad_body = serde_json::json!({"contentBase64": base64::engine::general_purpose::STANDARD.encode(&bad_zip)}).to_string();
    let (status, raw) = request(port, "POST", "/api/bundles/import", Some(&bad_body));
    assert_eq!(status, 422, "{raw}");
    assert!(raw.contains("BUNDLE_INVALID"));
    // Valid bundle import reproduces hash exactly (same project overwritten after pre-import backup).
    let good_body = serde_json::json!({"contentBase64": base64::engine::general_purpose::STANDARD.encode(&bundle)}).to_string();
    let (status, raw) = request(port, "POST", "/api/bundles/import", Some(&good_body));
    assert_eq!(status, 200, "{raw}");
    let ij: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(ij["hash"].as_str().unwrap(), h_before);
    assert_eq!(ij["projectId"], pid);
    // Backups: pre-import/manual/restore/integrity/repair.
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/backups"),
        Some(r#"{"reason":"manual"}"#),
    );
    assert_eq!(status, 200, "{raw}");
    let bj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let backup_name = bj["name"].as_str().unwrap().to_string();
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/integrity"), None);
    assert_eq!(status, 200, "{raw}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&raw).unwrap()["ok"],
        true
    );
    assert!(
        std::fs::read_dir(project_dir.join("backups"))
            .unwrap()
            .count()
            >= 2
    );
    // Restore manual backup endpoint.
    let restore_body = serde_json::json!({"name": backup_name}).to_string();
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/backups/restore"),
        Some(&restore_body),
    );
    assert_eq!(status, 200, "{raw}");
    let rj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(rj["hash"].as_str().unwrap(), h_before);
    // Corrupt project.ir.json on disk; integrity detects, repair restores backup.
    std::fs::write(project_dir.join("project.ir.json"), b"{broken").unwrap();
    let (status, raw) = request(port, "GET", &format!("/api/projects/{pid}/integrity"), None);
    assert_eq!(status, 200);
    let bad_rep: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(bad_rep["ok"], false);
    assert!(bad_rep["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "PROJECT_CORRUPT"));
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/repair"),
        Some("{}"),
    );
    assert_eq!(status, 200, "{raw}");
    let rp: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(rp["repair"]["report"]["ok"], true, "{rp}");
    assert!(rp["repair"]["repaired"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["action"] == "restore_backup"));
    // Storage audit + cache-only cleanup.
    std::fs::create_dir_all(data.join("cache/registry_thumbs")).unwrap();
    std::fs::write(data.join("cache/registry_thumbs/x.img"), vec![7u8; 2048]).unwrap();
    let (status, raw) = request(port, "GET", "/api/storage/report", None);
    assert_eq!(status, 200);
    let sr: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(sr["cleanableCacheBytes"].as_u64().unwrap() >= 2048);
    let projects_before = sr["projectsBytes"].as_u64().unwrap();
    let (status, raw) = request(port, "POST", "/api/storage/cleanup", Some("{}"));
    assert_eq!(status, 200, "{raw}");
    let cj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert!(cj["freedBytes"].as_u64().unwrap() >= 2048);
    assert!(cj["report"]["projectsBytes"].as_u64().unwrap() >= projects_before);
    assert!(project_dir.join("project.ir.json").exists());
    let _ = std::fs::remove_dir_all(&data);
}
