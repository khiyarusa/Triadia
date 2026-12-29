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
fn stage35_localisation_reports_shaping_overflow_export_import_and_undo() {
    let data = std::env::temp_dir().join(format!("triadia-s35-e2e-{}", std::process::id()));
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
        Some(r#"{"nameFa":"ترجمه","nameEn":"Translations","template":"slice"}"#),
    );
    let pid = serde_json::from_str::<serde_json::Value>(&created).unwrap()["project"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let get_proj = || {
        let (_, p) = request(port, "GET", &format!("/api/projects/{pid}"), None);
        serde_json::from_str::<serde_json::Value>(&p).unwrap()
    };
    // Apply the village adventure template through the Command Bus.
    let apply = serde_json::json!({
        "commands": [{"type": "applyAdventureTemplate", "variant": "village", "seed": 24}],
        "actor": {"kind": "user"}
    });
    let (status, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/commands"),
        Some(&apply.to_string()),
    );
    assert!(status == 200 || status == 409, "apply template failed: {r}");
    if status == 409 {
        let mut c = apply.clone();
        c["commands"] = apply["commands"].clone();
        let mut body = apply.clone();
        body["confirmed"] = serde_json::Value::Bool(true);
        let (s2, r2) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/commands"),
            Some(&body.to_string()),
        );
        assert_eq!(s2, 200, "{r2}");
        let _ = c;
    }
    let p_after_template = get_proj();
    assert_eq!(
        p_after_template["project"]["adventure"]["dialogues"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let h_template = p_after_template["hash"].as_str().unwrap().to_string();
    // Show template in the UI reader: report + graph + variables.
    let (status, loc_raw) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/localisation"),
        None,
    );
    assert_eq!(status, 200, "{loc_raw}");
    let loc: serde_json::Value = serde_json::from_str(&loc_raw).unwrap();
    assert_eq!(loc["dialogues"].as_array().unwrap().len(), 3);
    assert_eq!(loc["report"]["ok"], true);
    assert!(loc["dialogues"][0]["nodes"][0]["speakerFa"].is_string());
    assert!(loc["dialogues"][0]["edges"].as_array().unwrap().len() >= 2);
    // Shaping and overflow checks through Rust core.
    let (status, chk) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/localisation/check"),
        Some(r#"{"text":"سلام \uFE8D\uFE8E","locale":"fa","widthChars":20,"maxLines":2}"#),
    );
    assert_eq!(status, 200, "{chk}");
    let cj: serde_json::Value = serde_json::from_str(&chk).unwrap();
    assert_eq!(cj["shaping"]["ok"], false);
    assert!(cj["shaping"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["code"] == "SHAPING_PRESENTATION_FORM"));
    let (status, chk2) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/localisation/check"),
        Some(r#"{"text":"سلام دنیا ۱۲۳","locale":"fa","widthChars":20,"maxLines":2}"#),
    );
    assert_eq!(status, 200);
    let cj2: serde_json::Value = serde_json::from_str(&chk2).unwrap();
    assert_eq!(cj2["shaping"]["ok"], true);
    assert_eq!(cj2["shaping"]["baseDirection"], "rtl");
    assert_eq!(cj2["overflow"]["overflow"], false);
    let long_text = "این یک متن خیلی طولانی برای یک کادر خیلی کوچک است و باید سرریز تشخیص داده شود";
    let (status, chk3) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/localisation/check"),
        Some(
            &serde_json::json!({"text": long_text, "locale": "fa", "widthChars": 12, "maxLines": 1})
                .to_string(),
        ),
    );
    assert_eq!(status, 200);
    let cj3: serde_json::Value = serde_json::from_str(&chk3).unwrap();
    assert_eq!(cj3["overflow"]["overflow"], true);
    // Import new UI string entries through the Command Bus.
    let imp = serde_json::json!({
        "entries": [
            {"key": "strings.test.greeting", "fa": "سلام ۱۲۳", "en": "Hello 123", "source": "strings"}
        ],
        "actor": {"kind": "user"}
    });
    let (status, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/translations/import"),
        Some(&imp.to_string()),
    );
    assert_eq!(status, 200, "{r}");
    let rj: serde_json::Value = serde_json::from_str(&r).unwrap();
    assert_eq!(
        rj["outcome"]["audit"]["commandKinds"][0],
        "importTranslations"
    );
    assert_eq!(
        rj["outcome"]["project"]["strings"]["fa"]["test.greeting"],
        "سلام ۱۲۳"
    );
    let h_before_roundtrip = get_proj()["hash"].as_str().unwrap().to_string();
    // Export JSON then re-import same content: hash identity.
    let (status, json_text) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/translations/export?format=json"),
        None,
    );
    assert_eq!(status, 200);
    let exported: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(exported["format"], "triadia-translations-v1");
    let entries = exported["entries"].as_array().unwrap();
    assert!(entries.iter().any(|e| e["key"] == "strings.test.greeting"));
    assert!(entries
        .iter()
        .any(|e| e["key"].as_str().unwrap().starts_with("dialogue.")));
    let (status, csv_text) = request(
        port,
        "GET",
        &format!("/api/projects/{pid}/translations/export?format=csv"),
        None,
    );
    assert_eq!(status, 200);
    assert!(csv_text.starts_with("key,fa,en,source"));
    assert!(csv_text.contains("dialogue."));
    for format in ["json", "csv"] {
        let content = if format == "json" {
            json_text.clone()
        } else {
            csv_text.clone()
        };
        let body =
            serde_json::json!({"format": format, "content": content, "actor": {"kind": "user"}});
        let (s, r) = request(
            port,
            "POST",
            &format!("/api/projects/{pid}/translations/import"),
            Some(&body.to_string()),
        );
        assert_eq!(s, 200, "{format} roundtrip: {r}");
        assert_eq!(
            get_proj()["hash"].as_str().unwrap(),
            h_before_roundtrip,
            "{format} roundtrip identity"
        );
    }
    // Modify exported JSON: drop en on one key and put long dialogue text,
    // import -> report missing + overflow issue, then Undo exact.
    let mut mod_json = exported.clone();
    let mut changed_dialogue = false;
    for e in mod_json["entries"].as_array_mut().unwrap() {
        if e["key"] == "strings.test.greeting" {
            e["en"] = serde_json::Value::String(String::new());
        }
        if !changed_dialogue
            && e["key"].as_str().unwrap().starts_with("dialogue.")
            && e["key"].as_str().unwrap().ends_with(".text")
        {
            e["fa"] = serde_json::Value::String(format!("{long_text} {long_text} {long_text}"));
            changed_dialogue = true;
        }
    }
    assert!(changed_dialogue);
    let body = serde_json::json!({
        "format": "json",
        "content": mod_json.to_string(),
        "actor": {"kind": "user"}
    });
    let (status, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/translations/import"),
        Some(&body.to_string()),
    );
    assert_eq!(status, 200, "{r}");
    let rj: serde_json::Value = serde_json::from_str(&r).unwrap();
    assert!(rj["report"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["key"] == "strings.test.greeting" && m["locale"] == "en"));
    assert!(rj["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["code"] == "LOC_OVERFLOW"));
    let h_modified = get_proj()["hash"].as_str().unwrap().to_string();
    assert_ne!(h_modified, h_before_roundtrip);
    let (status, r) = request(port, "POST", &format!("/api/projects/{pid}/undo"), None);
    assert_eq!(status, 200, "{r}");
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h_before_roundtrip);
    // Undo the remaining idempotent imports returns the template hash.
    for _ in 0..5 {
        if get_proj()["hash"].as_str().unwrap() == h_template {
            break;
        }
        let (status, _) = request(port, "POST", &format!("/api/projects/{pid}/undo"), None);
        assert_eq!(status, 200);
    }
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h_template);
    // Malformed CSV -> 422 LOC_PARSE; unknown key -> bilingual error, no change.
    let bad_csv = serde_json::json!({"format": "csv", "content": "key,fa,en\na,1\n"});
    let (status, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/translations/import"),
        Some(&bad_csv.to_string()),
    );
    assert_eq!(status, 422, "{r}");
    assert!(r.contains("LOC_PARSE"));
    let bad_key =
        serde_json::json!({"entries": [{"key": "dialogue.nope.text", "fa": "x", "en": "y"}]});
    let (status, r) = request(
        port,
        "POST",
        &format!("/api/projects/{pid}/translations/import"),
        Some(&bad_key.to_string()),
    );
    assert!(status >= 400, "{r}");
    assert!(r.contains("LOC_IMPORT_INVALID"));
    assert_eq!(get_proj()["hash"].as_str().unwrap(), h_template);
    let _ = std::fs::remove_dir_all(&data);
}
