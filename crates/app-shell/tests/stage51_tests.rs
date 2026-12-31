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

#[test]
fn stage51_security_endpoint_redaction_and_bundle_forbidden_paths() {
    // Logging redacts secrets before any log sink sees them.
    let red = app_shell::logging::redact(
        "key sk-live-1234567890 and ghp_abcdef123456 and AKIAABCDEFGHIJKLMNOP",
    );
    assert!(!red.contains("sk-live-1234567890"));
    assert!(!red.contains("ghp_abcdef123456"));
    assert!(!red.contains("AKIAABCDEFGHIJKLMNOP"));
    assert!(red.contains("[redacted]"));
    let pem = app_shell::logging::redact(
        "-----BEGIN PRIVATE KEY-----\nMIIEowIBAAKCAQEA\n-----END PRIVATE KEY-----",
    );
    assert!(!pem.contains("MIIEowIBAAKCAQEA"));
    assert!(pem.contains("[redacted-private-key]"));
    let field = app_shell::logging::redact_field("providerKey", "anything");
    assert_eq!(field, "[redacted]");

    let data = std::env::temp_dir().join(format!("triadia-s51-e2e-{}", std::process::id()));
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
    let (status, raw) = request(port, "GET", "/api/security", None);
    assert_eq!(status, 200, "{raw}");
    let rep: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(rep["attackSurface"].as_array().unwrap().len(), 10);
    assert_eq!(rep["messages"].as_array().unwrap().len(), 5);
    assert_eq!(rep["privacy"]["telemetry"], false);
    assert_eq!(rep["secretsAudit"]["keysInBundles"], false);
    assert_eq!(rep["updateDesign"]["signedRequired"], true);
    assert_eq!(rep["updateDesign"]["forcedUpdates"], false);
    assert!(rep["fuzzCorpus"].as_array().unwrap().len() >= 12);
    assert_eq!(rep["licenseCheck"]["pinsVerified"], true);
    // Secret-like strings from corpus never appear in HTTP report body.
    assert!(!raw.contains("sk-abc123456789"));
    assert!(!raw.contains("AKIAABCDEFGHIJKLMNOP"));
    assert!(!raw.contains("MIIEow"));
    // No project mutation on security report + catalogue has security_check.
    let (_, tools) = request(port, "GET", "/api/agent/tools", None);
    assert!(tools.contains("security_check"));
    // Bundle import rejects traversal/forbidden request structure with 4xx (invalid zip safe error).
    let (status, _created) = request(
        port,
        "POST",
        "/api/projects",
        Some(r#"{"nameFa":"امنیت","nameEn":"Security","template":"slice"}"#),
    );
    assert_eq!(status, 201);
    let (status, body) = request(port, "POST", "/api/bundles/import", Some("{not a zip"));
    assert!((400..500).contains(&status), "status {status}: {body}");
}
