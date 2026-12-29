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
fn stage33_library_browse_preview_licence_block_and_agent_tools() {
    let data = std::env::temp_dir().join(format!("triadia-s33-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    // Seed a cached snapshot with an unknown-licence asset to prove the block.
    let reg_dir = data.join("cache").join("registry");
    std::fs::create_dir_all(&reg_dir).unwrap();
    let bad_snapshot = r#"{
      "verifiedAt": "2026-12-29",
      "items": [{
        "id": "polyhaven:unknown_licence_test",
        "source": "polyhaven",
        "sourceName": "Poly Haven",
        "name": "Unknown Licence Test",
        "kind": "texture",
        "sourceUrl": "https://polyhaven.com/a/unknown_licence_test",
        "author": "Tester",
        "licence": "Unknown",
        "licenceUrl": "",
        "licenceEvidence": "none",
        "thumbnailUrl": "",
        "downloadUrl": "https://dl.polyhaven.org/file/test.png",
        "downloadFormat": "png",
        "downloadSize": 10,
        "description": "test",
        "tags": [],
        "resolution": "1k",
        "polycount": null,
        "downloadable": true,
        "style": "realistic",
        "sha256": "",
        "includeFiles": []
      }]
    }"#;
    std::fs::write(reg_dir.join("snapshot.json"), bad_snapshot).unwrap();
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
        Some(r#"{"nameFa":"کتابخانه","nameEn":"Library","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let enc = |s: &str| -> String { s.bytes().map(|b| format!("%{:02X}", b)).collect::<String>() };
    // Persian synonym search finds the armchair model.
    let (status, res) = request(
        port,
        "GET",
        &format!("/api/registry/search?q={}&kind=model", enc("صندلی")),
        None,
    );
    assert_eq!(status, 200, "{res}");
    let rj: serde_json::Value = serde_json::from_str(&res).unwrap();
    assert!(rj["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["id"].as_str().unwrap().contains("ArmChair")));
    // Filters: audio + attribution + small -> CC-BY bell only.
    let (status, res) = request(
        port,
        "GET",
        "/api/registry/search?kind=audio&licence=attribution&size=small",
        None,
    );
    assert_eq!(status, 200, "{res}");
    let rj: serde_json::Value = serde_json::from_str(&res).unwrap();
    assert_eq!(rj["items"].as_array().unwrap().len(), 1);
    assert_eq!(rj["items"][0]["id"], "opengameart:distant_tolling_bell");
    // Sources list includes non-CC0 obligations.
    let (status, src) = request(port, "GET", "/api/registry/sources", None);
    assert_eq!(status, 200);
    let sj: serde_json::Value = serde_json::from_str(&src).unwrap();
    let sources = sj["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 6);
    assert!(sources
        .iter()
        .all(|s| s["obligationsEn"].as_str().unwrap().len() > 5));
    assert!(sources.iter().any(|s| s["nonCc0"] == true));
    assert!(sources.iter().any(|s| s["browseOnly"] == true));
    // Preview endpoint returns obligations/attribution and caches JSON.
    let (status, pv) = request(
        port,
        "GET",
        "/api/registry/preview?id=opengameart:distant_tolling_bell",
        None,
    );
    assert_eq!(status, 200, "{pv}");
    let pj: serde_json::Value = serde_json::from_str(&pv).unwrap();
    assert_eq!(pj["licenceClass"], "attribution");
    assert!(pj["obligationsEn"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("credit"));
    assert!(pj["obligationsFa"].as_str().unwrap().contains("اعتبار"));
    assert!(pj["attribution"]
        .as_str()
        .unwrap()
        .contains("Fun Gi Development"));
    assert!(pj["offlineAvailable"] == true);
    assert!(data
        .join("cache/previews/opengameart_distant_tolling_bell.json")
        .exists());
    // Unknown licence asset is blocked before confirmation.
    let (status, blocked) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/assets/install"),
        Some(r#"{"assetId":"polyhaven:unknown_licence_test","confirmed":true}"#),
    );
    assert_eq!(status, 422, "{blocked}");
    assert!(blocked.contains("REGISTRY_LICENCE_BLOCKED"));
    assert!(blocked.contains("messageFa"));
    // CC-BY asset confirmation gate includes obligations + attribution + hash.
    let (status, gate) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/assets/install"),
        Some(r#"{"assetId":"opengameart:distant_tolling_bell"}"#),
    );
    assert_eq!(status, 409, "{gate}");
    let gj: serde_json::Value = serde_json::from_str(&gate).unwrap();
    assert_eq!(gj["error"]["code"], "CONFIRMATION_REQUIRED");
    assert!(gj["error"]["details"]["obligationsFa"]
        .as_str()
        .unwrap()
        .contains("اعتبار"));
    assert!(gj["error"]["details"]["attribution"]
        .as_str()
        .unwrap()
        .contains("Fun Gi Development"));
    assert_eq!(
        gj["error"]["details"]["expectedSha256"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    // Agent catalogue exposes search_assets, preview_asset and install_asset.
    let (status, cat) = request(port, "GET", "/api/agent/tools", None);
    assert_eq!(status, 200);
    let cj: serde_json::Value = serde_json::from_str(&cat).unwrap();
    let ids: Vec<String> = cj["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_string())
        .collect();
    for want in ["search_assets", "preview_asset", "install_asset"] {
        assert!(ids.contains(&want.to_string()), "missing tool {want}");
    }
    // Licence report lists exactly installed set (empty project here, blocked
    // installs left it untouched).
    let (status, proj) = request(port, "GET", &format!("/api/projects/{pid}"), None);
    assert_eq!(status, 200);
    let pj: serde_json::Value = serde_json::from_str(&proj).unwrap();
    assert_eq!(pj["project"]["assets"].as_array().unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(&data);
}
