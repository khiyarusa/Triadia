use ir::security::*;
use std::fs;
use std::path::Path;

fn main() {
    let root = std::env::current_dir().unwrap();
    let out = root.join("docs/evidence/stage-51");
    fs::create_dir_all(&out).unwrap();
    let report = security_report();
    fs::write(
        out.join("security-report.json"),
        serde_json::to_string_pretty(&report).unwrap() + "\n",
    )
    .unwrap();
    let mut lines = Vec::new();
    let mut failed = 0usize;
    for case in fuzz_corpus() {
        let id = case["id"].as_str().unwrap();
        let input = case["input"].as_str().unwrap();
        let expected = case["expected"].as_str().unwrap();
        let outcome = if expected == "REDACTED" {
            let red = redact_secrets(input);
            if red != input
                && !red.contains("sk-abc")
                && !red.contains("AKIA")
                && !red.contains("ghp_")
                && !red.contains("MIIEow")
            {
                "REDACTED"
            } else {
                "LEAK"
            }
        } else if expected == "SAVE_CORRUPT" {
            if ir::profiles_saves::migrate_save_text(input).is_err() {
                "SAVE_CORRUPT"
            } else {
                "OK"
            }
        } else if expected == "PROFILE_IMPORT_TELEMETRY" {
            if ir::profiles_saves::import_profile_file(input)
                .map(|f| f.telemetry)
                .unwrap_or(true)
            {
                "PROFILE_IMPORT_TELEMETRY"
            } else {
                "OK"
            }
        } else {
            match validate_archive_path(input) {
                Ok(()) => "OK",
                Err(e) => {
                    // report raw error code using owned match
                    match e.code.as_str() {
                        "ARCHIVE_TRAVERSAL" => "ARCHIVE_TRAVERSAL",
                        "ARCHIVE_ABSOLUTE_PATH" => "ARCHIVE_ABSOLUTE_PATH",
                        "ARCHIVE_DRIVE_PATH" => "ARCHIVE_DRIVE_PATH",
                        "ARCHIVE_BACKSLASH_PATH" => "ARCHIVE_BACKSLASH_PATH",
                        "ARCHIVE_SECRET_FILE" => "ARCHIVE_SECRET_FILE",
                        "ARCHIVE_BAD_CHAR" => "ARCHIVE_BAD_CHAR",
                        "ARCHIVE_EMPTY_PATH" => "ARCHIVE_EMPTY_PATH",
                        _ => "ARCHIVE_OTHER",
                    }
                }
            }
        };
        let ok = outcome == expected;
        if !ok {
            failed += 1;
        }
        lines.push(format!(
            "case={id} expected={expected} outcome={outcome} pass={ok}"
        ));
    }
    lines.push(format!(
        "fuzz corpus cases={} failed={} release={}",
        fuzz_corpus().len(),
        failed,
        env!("CARGO_PKG_VERSION")
    ));
    fs::write(out.join("fuzz-results.log"), lines.join("\n") + "\n").unwrap();
    println!(
        "security audit: cases={} failed={}",
        fuzz_corpus().len(),
        failed
    );
    let _ = Path::new(".");
}
