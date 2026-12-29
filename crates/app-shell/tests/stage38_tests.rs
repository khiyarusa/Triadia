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
fn stage38_android_wizard_environment_identity_permissions_errors_and_format_gate() {
    let data = std::env::temp_dir().join(format!("triadia-s38-e2e-{}", std::process::id()));
    let fake_home = std::env::temp_dir().join(format!("triadia-s38-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let _ = std::fs::remove_dir_all(&fake_home);
    std::fs::create_dir_all(&fake_home).unwrap();
    let port = free_port();
    let child = Command::new(env!("CARGO_BIN_EXE_app-shell"))
        .args([
            "--data-dir",
            data.to_str().unwrap(),
            "--port",
            &port.to_string(),
        ])
        .env("HOME", &fake_home)
        .env("TRIADIA_UI_DIR", "ui/dist")
        .env("TRIADIA_ANDROID_SDK", "")
        .env("ANDROID_HOME", "")
        .env("ANDROID_SDK_ROOT", "")
        .env("JAVA_HOME", "")
        .env("TRIADIA_JAVA_HOME", "")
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
        Some(r#"{"nameFa":"اندروید","nameEn":"Android Game","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    // Break the package id first via Command Bus, check wizard identity error + suggestion.
    let proj = {
        let (_, p) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        serde_json::from_str::<serde_json::Value>(&p).unwrap()["project"].clone()
    };
    let mut export = proj["settings"]["export"].clone();
    export["android"]["packageId"] = serde_json::json!("Bad..Package");
    let body = serde_json::json!({"commands": [{"type": "setExportSettings", "export": export}], "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/android/wizard"),
        None,
    );
    assert_eq!(status, 200, "{raw}");
    let wj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let wiz = &wj["wizard"];
    assert_eq!(wiz["identity"]["packageOk"], false);
    let suggested = wiz["identity"]["suggestedPackageId"].as_str().unwrap();
    assert!(suggested.split('.').count() >= 2, "{suggested}");
    assert!(wiz["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "jdk17" && c["ok"] == false));
    assert!(wiz["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "sdk36"));
    assert!(wiz["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == "templates"));
    assert_eq!(wiz["permissions"].as_array().unwrap().len(), 0);
    assert_eq!(wiz["permissionFlags"]["internet"], false);
    assert_eq!(wiz["permissionFlags"]["camera"], false);
    assert_eq!(wiz["keystore"]["mode"], "test_debug");
    assert!(wiz["keystore"]["backupWarningEn"]
        .as_str()
        .unwrap()
        .contains("lose"));
    assert_eq!(wiz["keystore"]["releaseEnvPresent"]["password"], false);
    assert!(wiz["secrets"].as_str().unwrap().contains("no keystore"));
    assert_eq!(
        wiz["identity"]["renderer"]["rendererMethod"],
        "gl_compatibility"
    );
    assert!(wiz["failureCatalogue"].as_array().unwrap().len() >= 8);
    assert!(wiz["pins"]["templatesSha256"].as_str().unwrap().len() == 64);
    // Fix package id and enable touch haptics -> wizard shows VIBRATE permission only.
    let mut export2 = export.clone();
    export2["android"]["packageId"] = serde_json::json!("com.triadia.androiddemo");
    let touch_cfg = {
        let (_, t) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/touch/preview"),
            Some(
                r#"{"preset":"joystick_buttons","orientation":"auto","resetLayout":true,"haptics":true}"#,
            ),
        );
        serde_json::from_str::<serde_json::Value>(&t).unwrap()["config"].clone()
    };
    let body2 = serde_json::json!({"commands": [
        {"type": "setExportSettings", "export": export2},
        {"type": "setTouchConfig", "touch": touch_cfg}
    ], "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&body2.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let (status, raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/android/wizard"),
        None,
    );
    assert_eq!(status, 200);
    let wj2: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(wj2["wizard"]["identity"]["packageOk"], true);
    let perms = wj2["wizard"]["permissions"].as_array().unwrap();
    assert_eq!(perms.len(), 1);
    assert_eq!(perms[0]["id"], "android.permission.VIBRATE");
    assert_eq!(wj2["wizard"]["permissionFlags"]["vibrate"], true);
    assert_eq!(wj2["wizard"]["permissionFlags"]["internet"], false);
    // Failure catalogue classification endpoint.
    for (log, code) in [
        ("java: not found", "JDK_MISSING_OR_WRONG"),
        ("Android SDK not found", "ANDROID_SDK_MISSING"),
        ("apksigner not found", "ANDROID_BUILD_TOOLS_MISSING"),
        ("keystore password wrong", "KEYSTORE_FAILED"),
        ("gradle build failed", "GRADLE_BUILD_FAILED"),
        ("template mismatch", "TEMPLATE_MISMATCH"),
        ("package unique_name invalid", "PACKAGE_ID_INVALID"),
        ("apksigner verify signature failed", "APK_VERIFY_FAILED"),
    ] {
        let (status, raw) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/android/classify-log"),
            Some(&serde_json::json!({"log": log}).to_string()),
        );
        assert_eq!(status, 200);
        let cj: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(cj["matched"], true);
        assert_eq!(cj["failure"]["code"], code);
    }
    // Bad export format rejected before starting a job.
    let bad_fmt =
        serde_json::json!({"target": "android", "format": "exe", "actor": {"kind": "user"}});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/export/start"),
        Some(&bad_fmt.to_string()),
    );
    assert_eq!(status, 400, "{raw}");
    assert!(raw.contains("EXPORT_BAD_FORMAT"));
    // AAB accepted format reaches the real job (will fail honestly without SDK on moz1, not silently succeed).
    let aab = serde_json::json!({"target": "android", "format": "aab", "actor": {"kind": "user"}, "confirmed": true});
    let (status, raw) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/export/start"),
        Some(&aab.to_string()),
    );
    assert_eq!(status, 200, "{raw}");
    let jj: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(jj["job"]["target"], "android");
    let _ = std::fs::remove_dir_all(&data);
}
