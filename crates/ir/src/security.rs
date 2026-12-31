//! Stage 51 security hardening helpers: safe archive paths, secret redaction,
//! download-record integrity checks, attack-surface inventory, bilingual
//! security messages and deterministic fuzz corpus/report.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SecurityError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

fn err(code: &str, fa: &str, en: &str) -> SecurityError {
    SecurityError {
        code: code.into(),
        message_fa: fa.into(),
        message_en: en.into(),
    }
}

/// Reject archive entries that could escape the destination directory or
/// collide with project/system paths. Used by bundle import and update/asset
/// extraction as one shared contract.
pub fn validate_archive_path(path: &str) -> Result<(), SecurityError> {
    if path.trim().is_empty() {
        return Err(err(
            "ARCHIVE_EMPTY_PATH",
            "نام فایل داخل بسته خالیه.",
            "An archive entry has an empty path.",
        ));
    }
    if path.len() > 240 {
        return Err(err(
            "ARCHIVE_PATH_TOO_LONG",
            "نام فایل داخل بسته خیلی بلنده.",
            "An archive entry path is too long.",
        ));
    }
    if path.contains('\0') || path.chars().any(|c| c.is_control()) {
        return Err(err(
            "ARCHIVE_BAD_CHAR",
            "نام فایل داخل بسته کاراکتر کنترل‌شده یا نامعتبر داره.",
            "An archive entry path contains control or invalid characters.",
        ));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(err(
            "ARCHIVE_ABSOLUTE_PATH",
            "مسیر مطلق داخل بسته مجاز نیست.",
            "Absolute paths are not allowed inside packages.",
        ));
    }
    if path.contains('\\') {
        return Err(err(
            "ARCHIVE_BACKSLASH_PATH",
            "فایل‌های داخل بسته باید با / جدا بشن، نه \\.",
            "Package entry paths must use / separators, not backslashes.",
        ));
    }
    if path.len() >= 2 && path.as_bytes()[1] == b':' && path.as_bytes()[0].is_ascii_alphabetic() {
        return Err(err(
            "ARCHIVE_DRIVE_PATH",
            "مسیر با حرف درایو ویندوز داخل بسته مجاز نیست.",
            "Windows drive-letter paths are not allowed inside packages.",
        ));
    }
    if path.contains(':') {
        return Err(err(
            "ARCHIVE_COLON_PATH",
            "نام فایل داخل بسته کاراکتر : داره که در برخی سیستم‌ها ناامنه.",
            "An archive entry path contains ':', which is unsafe on some systems.",
        ));
    }
    for part in path.split('/') {
        if part == ".." || part == "." {
            return Err(err(
                "ARCHIVE_TRAVERSAL",
                "این بسته سعی می‌کنه از پوشهٔ پروژه بیرون بره؛ برای امنیت جلوش گرفته شد.",
                "This package tries to escape the project folder; it was blocked for your safety.",
            ));
        }
        if part.is_empty() && path != "/" {
            return Err(err(
                "ARCHIVE_EMPTY_PART",
                "نام فایل داخل بسته بخش خالی داره.",
                "An archive entry path has an empty segment.",
            ));
        }
    }
    let lowered = path.to_ascii_lowercase();
    if lowered.ends_with(".key")
        || lowered.ends_with(".pem")
        || lowered.ends_with(".p12")
        || lowered.ends_with(".pfx")
        || lowered.contains(".ssh/")
        || lowered.contains("id_rsa")
    {
        return Err(err(
            "ARCHIVE_SECRET_FILE",
            "فایل کلید یا گواهی خصوصی نباید داخل بسته یا خروجی باشه.",
            "Key or private certificate files must not be included in packages or builds.",
        ));
    }
    Ok(())
}

fn is_secret_token(token: &str) -> bool {
    let t = token.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}' | ':' | '<' | '>'
        )
    });
    let l = t.to_ascii_lowercase();
    l.starts_with("sk-")
        || l.starts_with("sk_")
        || l.starts_with("ghp_")
        || l.starts_with("github_pat_")
        || l.starts_with("aiza")
        || l.starts_with("xoxb-")
        || l.starts_with("akia")
        || l.starts_with("bearer")
}

/// Redact provider keys, tokens, AWS keys and PEM private keys from any text.
pub fn redact_secrets(input: &str) -> String {
    if input.contains("-----BEGIN") && input.contains("PRIVATE KEY-----") {
        let mut out = String::new();
        let mut in_key = false;
        for line in input.lines() {
            if line.contains("-----BEGIN") && line.contains("PRIVATE KEY-----") {
                in_key = true;
                out.push_str("[redacted-private-key]");
                out.push('\n');
                continue;
            }
            if in_key {
                if line.contains("-----END") {
                    in_key = false;
                }
                continue;
            }
            out.push_str(&redact_tokens(line));
            out.push('\n');
        }
        if input.ends_with('\n') {
            return out;
        }
        return out.trim_end_matches('\n').to_string();
    }
    redact_tokens(input)
}

fn redact_tokens(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if token.is_empty() {
            return;
        }
        if is_secret_token(token) {
            out.push_str("[redacted]");
        } else {
            out.push_str(token);
        }
        token.clear();
    };
    for ch in input.chars() {
        if ch.is_whitespace() || matches!(ch, '"' | ',' | ';' | '\'' | ')' | '(') {
            flush(&mut token, &mut out);
            out.push(ch);
        } else {
            token.push(ch);
        }
    }
    flush(&mut token, &mut out);
    out
}

pub fn contains_secret_like(input: &str) -> bool {
    redact_secrets(input) != input
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    pub source: String,
    pub licence: String,
    pub sha256: String,
    pub bytes: u64,
}

pub fn validate_download_record(record: &DownloadRecord) -> Result<(), SecurityError> {
    if record.source.trim().is_empty() {
        return Err(err(
            "DOWNLOAD_SOURCE_MISSING",
            "منبع دانلود ثبت نشده؛ هیچ فایلی بدون منبع نصب نمی‌شه.",
            "No download source is recorded; nothing installs without a source.",
        ));
    }
    let lic = record.licence.trim();
    if lic.is_empty()
        || lic.eq_ignore_ascii_case("unknown")
        || lic.eq_ignore_ascii_case("NOASSERTION")
        || lic.eq_ignore_ascii_case("none")
    {
        return Err(err(
            "DOWNLOAD_LICENCE_UNKNOWN",
            "مجوز این فایل مشخص نیست؛ برای امنیت نصبش متوقف شد.",
            "This item has no clear licence; installation is blocked for safety.",
        ));
    }
    let hash = record.sha256.trim();
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(err(
            "DOWNLOAD_HASH_INVALID",
            "هش SHA-256 این فایل کامل یا درست نیست.",
            "The SHA-256 hash for this download is missing or invalid.",
        ));
    }
    if record.bytes == 0 {
        return Err(err(
            "DOWNLOAD_EMPTY",
            "فایل دانلودشده خالیه.",
            "The downloaded file is empty.",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceRow {
    pub id: String,
    pub area_fa: String,
    pub area_en: String,
    pub exposure: String,
    pub mitigation_fa: String,
    pub mitigation_en: String,
    pub status: String,
}

pub fn attack_surface_inventory() -> Vec<SurfaceRow> {
    let row =
        |id: &str, afa: &str, aen: &str, exp: &str, mfa: &str, men: &str, st: &str| SurfaceRow {
            id: id.into(),
            area_fa: afa.into(),
            area_en: aen.into(),
            exposure: exp.into(),
            mitigation_fa: mfa.into(),
            mitigation_en: men.into(),
            status: st.into(),
        };
    vec![
        row("ir_parser", "خواندن فایل پروژه (IR)", "Project IR parser", "local-file", "اعتبارسنجی کامل، محدودیت اندازه، اعداد محدود، تست فاز و بازگردانی امن خطا.", "Full validation, size caps, finite numbers, fuzz tests and safe error recovery.", "hardened"),
        row("bundle_import", "ورود بستهٔ پروژه (ZIP)", "Project bundle import (ZIP)", "imported-file", "مسیر امن مشترک، رد .. و مسیر مطلق و کلیدها، تأیید هش هر ورودی، پشتیبان قبل از ورود.", "Shared safe-path contract rejecting .., absolute paths and keys; per-entry hash check; pre-import backup.", "hardened"),
        row("plugin_sandbox", "افزونه‌ها", "Plugins", "third-party-data", "زبان اعلانی محدود، بدون فایل/شبکه/کد بومی، سقف گام/حافظه/زمان، کلید قطع، هش SHA-256 هر بار و برچسب unsigned.", "Declarative allowlisted ops only, no file/network/native, step/memory/time caps, kill switch, SHA-256 every run, labelled unsigned.", "hardened"),
        row("asset_download", "دانلود دارایی", "Asset downloads", "network-opt-in", "فهرست منبع مجاز، مجوز اجباری، هش SHA-256 و منبع ثبت‌شده، مسدودسازی مجوز نامشخص.", "Allowlisted sources, mandatory licence, recorded SHA-256+source, unknown licence blocked.", "hardened"),
        row("agent_tools", "ابزارهای دستیار", "Agent tools", "model-output", "رده‌بندی سطح دسترسی، تأیید اجباری برای خرید/دانلود/ویرایش گسترده، خروجی ابزار به‌عنوان داده، حسابرسی زنجیره‌ای.", "Permission tiers, mandatory confirmation for spend/download/broad edits, tool output treated as data, hash-chained audit.", "hardened"),
        row("code_sandbox", "کد امن و گراف", "Safe code and graph", "authored-data", "زیرمجموعهٔ محدود GDScript، ممنوعیت فایل/شبکه/print، سقف ops/حلقه، ترجمهٔ خطاها.", "Restricted GDScript subset, no file/network/print, ops/loop caps, translated errors.", "hardened"),
        row("save_profile_parser", "فایل ذخیره و پروفایل", "Save/profile files", "local-user-file", "نسخه‌بندی، checksum، بازیابی از پشتیبان، رد telemetry، فاز ورودی نامعتبر.", "Versioning, checksum, backup recovery, telemetry rejection, fuzzed invalid input.", "hardened"),
        row("export_build", "خروجی بازی", "Game export", "local-build", "بدون کلید در بسته، برچسب صادقانهٔ unsigned، خروجی فقط داخل پوشهٔ پروژه، مسیر امن.", "No keys in packages, honest unsigned label, output confined to project folder, safe paths.", "hardened"),
        row("updater", "به‌روزرسانی خودکار", "Auto-update", "network-opt-in", "طراحی تأیید هش + امضا قبل از نصب، تغییر ناپذیر بدون تأیید، بازگشت به نسخهٔ قبل؛ پیاده‌سازی کامل مرحلهٔ ۵۴.", "Hash + signature verification design before install, no forced updates, rollback; full implementation stage 54.", "design-pending-stage54"),
        row("network_telemetry", "شبکه و تله‌متری", "Network and telemetry", "none-by-default", "هیچ تله‌متری یا حساب کاربری پیش‌فرض وجود نداره؛ هر قابلیت آنلاین آینده جدا و اختیاریه.", "No telemetry or accounts by default; any future online feature is separate and opt-in.", "none-by-default"),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityMessage {
    pub id: String,
    pub title_fa: String,
    pub title_en: String,
    pub body_fa: String,
    pub body_en: String,
}

pub fn security_messages() -> Vec<SecurityMessage> {
    vec![
        SecurityMessage {
            id: "download_blocked".into(),
            title_fa: "دانلود ناشناخته متوقف شد".into(),
            title_en: "Unknown download blocked".into(),
            body_fa: "فایل بدون منبع یا مجوز مشخص نصب نمی‌شه. منبع و مجوز رو بررسی کن یا از کتابخانهٔ مطمئن انتخاب کن.".into(),
            body_en: "Files without a clear source and licence cannot be installed. Check where it came from or pick a trusted library item.".into(),
        },
        SecurityMessage {
            id: "plugin_unsigned".into(),
            title_fa: "افزونه امضای دیجیتال نداره".into(),
            title_en: "Plugin is not digitally signed".into(),
            body_fa: "افزونه‌ها فعلاً امضای‌نشده (unsigned) هستن؛ هش محتواشون قبل از هر اجرا بررسی می‌شه و فقط به صحنه از راه Command Bus دست می‌زنن.".into(),
            body_en: "Plugins are currently unsigned; their content hash is checked before every run and they change the scene only through the Command Bus.".into(),
        },
        SecurityMessage {
            id: "bundle_blocked".into(),
            title_fa: "بستهٔ ناامن باز نشد".into(),
            title_en: "Unsafe package not opened".into(),
            body_fa: "این بسته فایلی داشت که می‌تونست از پوشهٔ پروژه بیرون بره یا کلید خصوصی داشت؛ برای امنیت باز نشد. از سازندهٔ بسته بخواه دوباره درستش کنه.".into(),
            body_en: "This package contained a file that could escape the project folder or a private key; it was not opened. Ask the creator to rebuild it.".into(),
        },
        SecurityMessage {
            id: "secret_not_logged".into(),
            title_fa: "کلیدها در گزارش‌ها ثبت نمی‌شن".into(),
            title_en: "Keys are never logged".into(),
            body_fa: "کلیدها و رمزها از لاگ‌ها، بستهٔ پروژه و گزارش حسابرسی حذف می‌شن. کلید واقعی رو فقط در حافظهٔ امن سیستم نگه دار.".into(),
            body_en: "Keys and passwords are stripped from logs, project bundles and audit reports. Keep real keys only in secure system storage.".into(),
        },
        SecurityMessage {
            id: "update_unsigned".into(),
            title_fa: "به‌روزرسانی بدون امضا نصب نمی‌شه".into(),
            title_en: "Unsigned updates cannot install".into(),
            body_fa: "نسخهٔ جدید قبل از نصب باید هش و امضای معتبر داشته باشه؛ اگه تأیید نشه نسخهٔ فعلی دست‌نخورده می‌مونه.".into(),
            body_en: "A new version must have a valid hash and signature before installing; if verification fails, your current version stays untouched.".into(),
        },
    ]
}

pub fn fuzz_corpus() -> Vec<Value> {
    vec![
        json!({"id": "path_traversal", "input": "assets/../../evil.png", "expected": "ARCHIVE_TRAVERSAL"}),
        json!({"id": "path_absolute", "input": "/etc/passwd", "expected": "ARCHIVE_ABSOLUTE_PATH"}),
        json!({"id": "path_windows_drive", "input": "C:/Windows/system.ini", "expected": "ARCHIVE_DRIVE_PATH"}),
        json!({"id": "path_backslash", "input": "assets\\..\\evil.png", "expected": "ARCHIVE_BACKSLASH_PATH"}),
        json!({"id": "path_private_key", "input": "assets/private.key", "expected": "ARCHIVE_SECRET_FILE"}),
        json!({"id": "path_nul", "input": "assets/ok\u{0000}.png", "expected": "ARCHIVE_BAD_CHAR"}),
        json!({"id": "path_empty", "input": "", "expected": "ARCHIVE_EMPTY_PATH"}),
        json!({"id": "path_ok", "input": "assets/textures/brick.png", "expected": "OK"}),
        json!({"id": "secret_sk", "input": "provider key sk-abc123456789 leaked", "expected": "REDACTED"}),
        json!({"id": "secret_aws", "input": "AKIAABCDEFGHIJKLMNOP", "expected": "REDACTED"}),
        json!({"id": "secret_github", "input": "ghp_1234567890abcdef", "expected": "REDACTED"}),
        json!({"id": "secret_pem", "input": "-----BEGIN PRIVATE KEY-----\nMIIEow\n-----END PRIVATE KEY-----", "expected": "REDACTED"}),
        json!({"id": "save_garbage", "input": "{not json", "expected": "SAVE_CORRUPT"}),
        json!({"id": "profile_telemetry", "input": "{\"format\":\"triadia-profile-v1\",\"version\":1,\"telemetry\":true,\"profile\":{\"id\":\"p\",\"name\":\"x\"}}", "expected": "PROFILE_IMPORT_TELEMETRY"}),
        json!({"id": "bundle_forbidden_key", "input": "config/private.key", "expected": "ARCHIVE_SECRET_FILE"}),
    ]
}

pub fn security_report() -> Value {
    let corpus: Vec<Value> = fuzz_corpus()
        .into_iter()
        .map(|c| {
            let id = c["id"].as_str().unwrap_or("");
            let expected = c["expected"].as_str().unwrap_or("");
            let raw = c["input"].as_str().unwrap_or("");
            let redacted = redact_secrets(raw);
            // Never echo secret-like sample strings over HTTP; describe them only.
            let is_secret = expected == "REDACTED";
            json!({
                "id": id,
                "expected": expected,
                "inputRedacted": if is_secret { "[redacted-sample]".to_string() } else { redacted },
            })
        })
        .collect();
    json!({
        "version": 1,
        "attackSurface": attack_surface_inventory(),
        "messages": security_messages(),
        "fuzzCorpus": corpus,
        "privacy": {
            "telemetry": false,
            "accounts": false,
            "networkByDefault": false,
        },
        "secretsAudit": {
            "redaction": ["sk-", "sk_", "ghp_", "github_pat_", "AKIA", "xoxb-", "Bearer", "PEM private key"],
            "keysInBundles": false,
            "allowedSecretVarsNoteFa": "کلیدها فقط از متغیر محیطی یا حافظهٔ امن سیستم خونده می‌شن و هرگز در لاگ، بسته یا حسابرسی نوشته نمی‌شن.",
            "allowedSecretVarsNoteEn": "Keys are read only from environment variables or secure system storage and are never written to logs, bundles or audit records.",
        },
        "downloadIntegrity": {
            "requiredFields": ["source", "licence", "sha256", "bytes"],
            "unknownLicenceBlocked": true,
            "hashAlgorithm": "SHA-256",
        },
        "updateDesign": {
            "signedRequired": true,
            "hashVerifiedBeforeInstall": true,
            "forcedUpdates": false,
            "rollbackOnFailure": true,
            "implementationStage": 54,
            "honestNoteFa": "تا وقتی امضای واقعی با گواهی امین تنظیم نشه، بسته‌ها رسماً signed:false هستن.",
            "honestNoteEn": "Until real signing with Amin's certificate is configured, packages are honestly signed:false.",
        },
    })
}
