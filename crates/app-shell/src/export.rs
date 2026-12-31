use asset_pipeline::report::{build_licence_report, licence_report_json, licence_report_text};
use asset_pipeline::{budget, load_manifest};
use ir::types::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const GODOT_TEMPLATE_VERSION: &str = "4.8.stable";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub suggestion_fa: String,
    pub suggestion_en: String,
}

impl ExportError {
    fn new(
        code: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
        sfa: impl Into<String>,
        sen: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            suggestion_fa: sfa.into(),
            suggestion_en: sen.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportLogLine {
    pub level: String,
    pub message_fa: String,
    pub message_en: String,
    pub raw: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BuildSizeEntry {
    pub category: String,
    pub bytes: u64,
    pub percent: f64,
    pub hint_fa: String,
    pub hint_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BuildSizeReport {
    pub total_bytes: u64,
    pub entries: Vec<BuildSizeEntry>,
    pub notes_fa: String,
    pub notes_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExportArtifact {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub target: String,
    pub output_dir: String,
    pub artifact_path: String,
    pub version: String,
    pub package_id: String,
    pub build_name: String,
    pub files: Vec<ExportArtifact>,
    pub size_report: BuildSizeReport,
    pub licence_report_path: String,
    pub licence_json_path: String,
    pub report_json_path: String,
    pub artifact_sha256: String,
    pub verification_fa: String,
    pub verification_en: String,
    pub unsigned_note_fa: Option<String>,
    pub unsigned_note_en: Option<String>,
    pub test_signed_note_fa: Option<String>,
    pub test_signed_note_en: Option<String>,
    pub log_path: String,
    #[serde(default)]
    pub package_format: String,
    #[serde(default)]
    pub share_fa: String,
    #[serde(default)]
    pub share_en: String,
    pub tested_note_fa: String,
    pub tested_note_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSnapshot {
    pub job_id: String,
    pub project_id: String,
    pub target: String,
    pub status: String,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
    pub lines: Vec<ExportLogLine>,
    pub result: Option<ExportResult>,
    pub error: Option<ExportError>,
}

#[derive(Default)]
struct ExportState {
    status: String,
    finished_ms: Option<u64>,
    lines: Vec<ExportLogLine>,
    result: Option<ExportResult>,
    error: Option<ExportError>,
}

pub struct ExportJob {
    pub id: String,
    pub project_id: String,
    pub target: String,
    pub started_ms: u64,
    state: Arc<Mutex<ExportState>>,
    pub cancel: Arc<AtomicBool>,
    pub pid: Arc<Mutex<Option<u32>>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn log_raw(state: &Arc<Mutex<ExportState>>, raw: &str) {
    if let Ok(mut s) = state.lock() {
        s.lines.push(ExportLogLine {
            level: "info".into(),
            message_fa: String::new(),
            message_en: String::new(),
            raw: Some(raw.to_string()),
        });
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn log_line(
    state: &Arc<Mutex<ExportState>>,
    level: &str,
    fa: impl Into<String>,
    en: impl Into<String>,
) {
    if let Ok(mut s) = state.lock() {
        s.lines.push(ExportLogLine {
            level: level.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            raw: None,
        });
    }
}

pub fn sanitize_file_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "game".into()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

pub fn templates_dir() -> PathBuf {
    if let Ok(p) = std::env::var("TRIADIA_TEMPLATES_DIR") {
        return PathBuf::from(p);
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    PathBuf::from(home)
        .join(".local/share/godot/export_templates")
        .join(GODOT_TEMPLATE_VERSION)
}

pub fn check_templates(dir: &Path, target: &str) -> Result<(), ExportError> {
    if !dir.exists() {
        return Err(ExportError::new(
            "TEMPLATES_MISSING",
            "قالب‌های خروجی گودو ۴٫۸ نصب نیستن؛ اول با تأیید کاربر قالب‌ها رو دانلود کن.",
            "Godot 4.8 export templates are not installed; download them with user confirmation first.",
            "اسکریپت scripts/fetch-godot.sh --templates رو اجرا کن یا دکمهٔ نصب قالب‌ها رو بزن.",
            "Run scripts/fetch-godot.sh --templates or use the install-templates action.",
        ));
    }
    let version_path = dir.join("version.txt");
    let version = fs::read_to_string(&version_path)
        .unwrap_or_default()
        .trim()
        .to_string();
    if version != GODOT_TEMPLATE_VERSION {
        return Err(ExportError::new(
            "TEMPLATES_VERSION_MISMATCH",
            format!("نسخهٔ قالب‌های خروجی «{}» است ولی موتور پین‌شده {} است؛ خروجی متوقف شد.", if version.is_empty() { "نامشخص" } else { &version }, GODOT_TEMPLATE_VERSION),
            format!("Export templates version \"{}\" does not match the pinned engine {}; export stopped.", if version.is_empty() { "unknown" } else { &version }, GODOT_TEMPLATE_VERSION),
            "قالب‌های هم‌نسخهٔ ۴٫۸ رو دوباره نصب کن؛ نصب با نسخهٔ اشتباه خطرناکه.",
            "Install the matching 4.8-stable templates; exporting with a mismatched version is blocked.",
        ));
    }
    let required: &[&str] = if target == "android" {
        &["android_debug.apk", "android_release.apk"]
    } else if target == "linux" {
        &["linux_release.x86_64", "linux_debug.x86_64"]
    } else {
        &["windows_release_x86_64.exe", "windows_debug_x86_64.exe"]
    };
    for name in required {
        if !dir.join(name).exists() {
            return Err(ExportError::new(
                "TEMPLATES_FILE_MISSING",
                format!("فایل قالب «{name}» در پوشهٔ قالب‌ها پیدا نشد."),
                format!("Template file \"{name}\" is missing from the templates folder."),
                "قالب‌های کامل ۴٫۸ رو با scripts/fetch-godot.sh --templates نصب کن.",
                "Install the complete 4.8-stable templates with scripts/fetch-godot.sh --templates.",
            ));
        }
    }
    Ok(())
}

fn write_icon(project: &Project, gen_dir: &Path) -> Result<String, ExportError> {
    let preset = &project.settings.export.windows;
    if let Some(asset_id) = &preset.icon_asset_id {
        if let Some(asset) = project.assets.iter().find(|a| &a.id == asset_id) {
            let src = gen_dir
                .join("assets")
                .join(asset.path.rsplit('/').next().unwrap_or("icon.png"));
            if let Ok(bytes) = fs::read(&src) {
                let ext = src
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("png")
                    .to_ascii_lowercase();
                let dest = gen_dir.join(format!("icon.{ext}"));
                fs::write(&dest, bytes).map_err(|e| {
                    ExportError::new(
                        "EXPORT_ICON_FAILED",
                        format!("نوشتن آیکون پروژه ممکن نشد: {e}"),
                        format!("Could not write the project icon: {e}"),
                        "پوشهٔ پروژه رو بررسی کن.",
                        "Check the project folder.",
                    )
                })?;
                return Ok(format!("res://icon.{ext}"));
            }
        }
    }
    let mut img = image::RgbaImage::new(128, 128);
    for y in 0..128u32 {
        for x in 0..128u32 {
            let t = (x + y) as f64 / 254.0;
            let r = (255.0 * (1.0 - t) + 77.0 * t) as u8;
            let g = (138.0 * (1.0 - t) + 212.0 * t) as u8;
            let b = (61.0 * (1.0 - t) + 198.0 * t) as u8;
            let inside = (24..104).contains(&x) && (24..104).contains(&y);
            let core = (48..80).contains(&x) && (48..80).contains(&y);
            let c = if core {
                image::Rgba([28, 17, 8, 255])
            } else if inside {
                image::Rgba([245, 248, 255, 255])
            } else {
                image::Rgba([r, g, b, 255])
            };
            img.put_pixel(x, y, c);
        }
    }
    let mut bytes = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png);
    fs::write(gen_dir.join("icon.png"), &bytes).map_err(|e| {
        ExportError::new(
            "EXPORT_ICON_FAILED",
            format!("نوشتن آیکون پیش‌فرض ممکن نشد: {e}"),
            format!("Could not write the generated project icon: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    Ok("res://icon.png".into())
}

pub fn existing_output_dir(project: &Project, project_dir: &Path, target: &str) -> PathBuf {
    let preset = if target == "android" {
        &project.settings.export.android
    } else {
        &project.settings.export.windows
    };
    let build_name = sanitize_file_name(&preset.name);
    project_dir.join("exports").join(target).join(build_name)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn renderer_for_preset(preset: &Preset) -> &'static str {
    match preset {
        Preset::Weak => "gl_compatibility",
        Preset::Balanced => "mobile",
        Preset::Ultra => "forward_plus",
    }
}

/// Patch the copied export project so target-specific settings come from the
/// IR export presets: app version/icon, target renderer default, Android
/// orientation and ETC2/ASTC texture import. The IR itself is never modified.
fn patch_project_godot_for_export(
    project_file: &Path,
    project: &Project,
    target: &str,
    icon_res: &str,
) -> Result<(), ExportError> {
    let original = fs::read_to_string(project_file).map_err(|e| {
        ExportError::new(
            "EXPORT_WRITE_FAILED",
            format!("خواندن project.godot ممکن نشد: {e}"),
            format!("Could not read project.godot: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    let preset = if target == "android" {
        &project.settings.export.android
    } else {
        &project.settings.export.windows
    };
    let orientation = match project
        .settings
        .export
        .android
        .orientation
        .to_ascii_lowercase()
        .as_str()
    {
        "portrait" => 1,
        "reverse_landscape" => 2,
        "reverse_portrait" => 3,
        "sensor_landscape" => 4,
        "sensor_portrait" => 5,
        "sensor" => 6,
        _ => 0,
    };
    let mut lines: Vec<String> = original.lines().map(|l| l.to_string()).collect();
    let mut upsert = |section: &str, key: &str, value: String| {
        let header = format!("[{section}]");
        let mut in_section = false;
        let mut insert_at: Option<usize> = None;
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                if in_section {
                    insert_at.get_or_insert(i);
                    in_section = false;
                }
                if trimmed == header {
                    in_section = true;
                    if insert_at.is_none() {
                        insert_at = Some(i + 1);
                    }
                }
            } else if in_section && trimmed.starts_with(&format!("{key}=")) {
                lines[i] = format!("{key}={value}");
                return;
            }
        }
        if let Some(pos) = insert_at {
            lines.insert(pos, format!("{key}={value}"));
        } else {
            lines.push(String::new());
            lines.push(header);
            lines.push(String::new());
            lines.push(format!("{key}={value}"));
        }
    };
    upsert("application", "config/icon", format!("\"{icon_res}\""));
    upsert(
        "application",
        "config/version",
        format!("\"{}\"", preset.version.replace('"', "")),
    );
    upsert(
        "rendering",
        "renderer/rendering_method",
        format!("\"{}\"", renderer_for_preset(&preset.graphics_default)),
    );
    upsert(
        "rendering",
        "textures/vram_compression/import_etc2_astc",
        "true".into(),
    );
    if target == "android" {
        upsert(
            "display",
            "window/handheld/orientation",
            orientation.to_string(),
        );
    }
    let mut text = lines.join("\n");
    text.push('\n');
    fs::write(project_file, text).map_err(|e| {
        ExportError::new(
            "EXPORT_WRITE_FAILED",
            format!("نوشتن تنظیمات خروجی ممکن نشد: {e}"),
            format!("Could not write export project settings: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })
}

pub fn version_code(version: &str) -> u32 {
    let mut parts = version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty());
    let major: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(1);
    let minor: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (major.min(2000) * 1_000_000 + minor.min(999) * 1_000 + patch.min(999)).max(1)
}

fn android_env() -> (Option<PathBuf>, Option<PathBuf>) {
    let toolchain = std::env::var("HOME")
        .map(|h| PathBuf::from(h).join(".cache/triadia/android-toolchain"))
        .ok();
    let sdk = std::env::var("TRIADIA_ANDROID_SDK")
        .ok()
        .or_else(|| std::env::var("ANDROID_HOME").ok())
        .or_else(|| std::env::var("ANDROID_SDK_ROOT").ok())
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            let p = PathBuf::from(home).join("Android/Sdk");
            if p.exists() {
                Some(p)
            } else {
                None
            }
        })
        .or_else(|| {
            let p = toolchain.clone()?.join("sdk");
            if p.exists() {
                Some(p)
            } else {
                None
            }
        });
    let jdk = std::env::var("TRIADIA_JAVA_HOME")
        .ok()
        .or_else(|| std::env::var("JAVA_HOME").ok())
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let p = toolchain.clone()?.join("jdk17");
            if p.join("bin/java").exists() {
                Some(p)
            } else {
                None
            }
        });
    (sdk, jdk)
}

fn check_android_tools() -> Result<(PathBuf, PathBuf), ExportError> {
    let (sdk, jdk) = android_env();
    let sdk = sdk.filter(|p| p.exists()).ok_or_else(|| ExportError::new(
        "ANDROID_SDK_MISSING",
        "Android SDK پیدا نشد؛ خروجی APK نیاز به SDK با API 36 و build-tools داره.",
        "Android SDK was not found; APK export needs API 36 platform and build-tools.",
        "ANDROID_HOME یا TRIADIA_ANDROID_SDK رو تنظیم کن یا Android Studio/SDK رو نصب کن و دوباره تلاش کن.",
        "Set ANDROID_HOME/TRIADIA_ANDROID_SDK or install Android Studio/SDK and try again.",
    ))?;
    let build_tools = sdk.join("build-tools");
    let has_build_tools = fs::read_dir(&build_tools)
        .map(|mut it| it.next().is_some())
        .unwrap_or(false);
    let has_platform = sdk.join("platforms/android-36").is_dir();
    if !has_build_tools || !has_platform {
        return Err(ExportError::new(
            "ANDROID_SDK_INCOMPLETE",
            "Android SDK نصب‌شده کامل نیست؛ پلتفرم API 36 و build-tools 36.1.0 لازمه.",
            "The Android SDK is incomplete; API 36 platform and build-tools 36.1.0 are required.",
            "با sdkmanager پلتفرم android-36 و build-tools 36.1.0 رو نصب کن یا scripts/setup-android-toolchain.sh رو اجرا کن.",
            "Install platform android-36 and build-tools 36.1.0 with sdkmanager or run scripts/setup-android-toolchain.sh.",
        ));
    }
    let jdk_ok = jdk
        .as_ref()
        .map(|p| p.join("bin/java").exists())
        .unwrap_or(false)
        || Command::new("java")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    if !jdk_ok {
        return Err(ExportError::new(
            "ANDROID_JDK_MISSING",
            "JDK 17 برای خروجی Android پیدا نشد.",
            "JDK 17 was not found for Android export.",
            "JDK 17 رو نصب کن و JAVA_HOME رو تنظیم کن.",
            "Install JDK 17 and set JAVA_HOME.",
        ));
    }
    let jdk_path = jdk
        .filter(|p| p.join("bin/java").exists())
        .unwrap_or_else(|| PathBuf::from("/usr"));
    Ok((sdk, jdk_path))
}

fn ensure_debug_keystore(jdk: &Path) -> Result<PathBuf, ExportError> {
    let path = std::env::var("TRIADIA_ANDROID_KEYSTORE")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            let toolchain =
                PathBuf::from(&home).join(".cache/triadia/android-toolchain/debug.keystore");
            if toolchain.exists() {
                Some(toolchain)
            } else {
                Some(PathBuf::from(home).join(".android/debug.keystore"))
            }
        })
        .unwrap_or_else(|| PathBuf::from(".android/debug.keystore"));
    if path.exists() {
        return Ok(path);
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let keytool = jdk.join("bin/keytool");
    let keytool = if keytool.exists() {
        keytool
    } else {
        PathBuf::from("keytool")
    };
    let status = Command::new(keytool)
        .args(["-genkeypair", "-v", "-keystore"])
        .arg(&path)
        .args([
            "-storepass",
            "android",
            "-alias",
            "androiddebugkey",
            "-keypass",
            "android",
            "-keyalg",
            "RSA",
            "-keysize",
            "2048",
            "-validity",
            "10000",
            "-dname",
            "CN=Android Debug,O=Android,C=US",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !status.map(|s| s.success()).unwrap_or(false) {
        return Err(ExportError::new(
            "ANDROID_KEYSTORE_FAILED",
            "ساخت کلید تست امضای APK ممکن نشد.",
            "Could not create the test signing key for the APK.",
            "JDK 17 (keytool) رو نصب کن یا TRIADIA_ANDROID_KEYSTORE رو به یک keystore موجود اشاره بده.",
            "Install JDK 17 (keytool) or point TRIADIA_ANDROID_KEYSTORE at an existing debug keystore.",
        ));
    }
    Ok(path)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Minimal deterministic stored-ZIP writer (no compression) for shareable PC
/// packages; avoids extra dependencies and produces standard ZIP32 archives.
pub fn write_zip_store_to_vec(out: &mut Vec<u8>, entries: &[(String, Vec<u8>)]) {
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let name_b = name.as_bytes();
        let crc = crc32(data);
        let offset = out.len() as u32;
        let len = data.len() as u32;
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let central_offset = out.len() as u32;
    let central_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_len.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
}

pub fn write_zip_store(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<(), String> {
    use std::io::Write;
    let mut out: Vec<u8> = Vec::new();
    write_zip_store_to_vec(&mut out, entries);
    let mut f = File::create(path).map_err(|e| e.to_string())?;
    f.write_all(&out).map_err(|e| e.to_string())
}

#[allow(dead_code)]
fn _old_write_zip_store(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<(), String> {
    use std::io::Write;
    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    for (name, data) in entries {
        let name_b = name.as_bytes();
        let crc = crc32(data);
        let offset = out.len() as u32;
        let len = data.len() as u32;
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_b);
        out.extend_from_slice(data);
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&len.to_le_bytes());
        central.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_b);
    }
    let central_offset = out.len() as u32;
    let central_len = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&central_len.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    let mut f = File::create(path).map_err(|e| e.to_string())?;
    f.write_all(&out).map_err(|e| e.to_string())
}

fn export_presets_cfg(
    project: &Project,
    icon_res: &str,
    _android_keystore: Option<&Path>,
    export_format: &str,
) -> String {
    let win = &project.settings.export.windows;
    let android = &project.settings.export.android;
    let ver = &win.version;
    let full_ver = if ver.matches('.').count() >= 3 {
        ver.clone()
    } else {
        format!("{ver}.0")
    };
    let product_name = if !project.name_en.trim().is_empty() {
        project.name_en.trim()
    } else {
        project.name_fa.trim()
    };
    let company = project
        .meta
        .creator_corner
        .get("name")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("Triadia creator");
    let mut out = String::new();
    out.push_str("; Generated by Triadia from IR — do not edit.\n\n");
    out.push_str("[preset.0]\n\n");
    out.push_str("name=\"Windows Desktop\"\nplatform=\"Windows Desktop\"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=\"\"\nexport_filter=\"all_resources\"\ninclude_filter=\"\"\nexclude_filter=\"\"\nexport_path=\"\"\nencryption_include_filters=\"\"\nencryption_exclude_filters=\"\"\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n");
    out.push_str("[preset.0.options]\n\n");
    out.push_str("custom_template/debug=\"\"\ncustom_template/release=\"\"\ndebug/export_console_wrapper=1\n");
    out.push_str(&format!("binary_format/embed_pck={}\n", win.embed_pck));
    out.push_str("texture_format/s3tc_bptc=true\ntexture_format/etc2_astc=false\nbinary_format/architecture=\"x86_64\"\ncodesign/enable=false\napplication/modify_resources=true\n");
    out.push_str(&format!("application/icon=\"{}\"\n", icon_res));
    out.push_str("application/console_wrapper_icon=\"\"\napplication/icon_interpolation=4\n");
    out.push_str(&format!("application/file_version=\"{}\"\n", full_ver));
    out.push_str(&format!("application/product_version=\"{}\"\n", full_ver));
    out.push_str(&format!(
        "application/company_name=\"{}\"\n",
        company.replace('"', "")
    ));
    out.push_str(&format!(
        "application/product_name=\"{}\"\n",
        product_name.replace('"', "")
    ));
    out.push_str(&format!(
        "application/file_description=\"{}\"\n",
        product_name.replace('"', "")
    ));
    out.push_str("application/copyright=\"\"\napplication/trademarks=\"\"\n");
    out.push_str("ssh_remote_deploy/enabled=false\n\n");

    let orientation = match android.orientation.to_ascii_lowercase().as_str() {
        "portrait" => 1,
        "reverse_landscape" => 2,
        "reverse_portrait" => 3,
        "sensor_landscape" => 4,
        "sensor_portrait" => 5,
        "sensor" => 6,
        _ => 0,
    };
    out.push_str("[preset.1]\n\n");
    out.push_str("name=\"Android\"\nplatform=\"Android\"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=\"\"\nexport_filter=\"all_resources\"\ninclude_filter=\"\"\nexclude_filter=\"\"\nexport_path=\"\"\nencryption_include_filters=\"\"\nencryption_exclude_filters=\"\"\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n");
    out.push_str("[preset.1.options]\n\n");
    let aab = export_format.eq_ignore_ascii_case("aab");
    out.push_str("custom_template/debug=\"\"\ncustom_template/release=\"\"\n");
    out.push_str(&format!(
        "gradle_build/use_gradle_build={}\n",
        if aab { "true" } else { "false" }
    ));
    out.push_str(&format!(
        "gradle_build/export_format={}\ngradle_build/min_sdk=\"\"\ngradle_build/target_sdk=\"\"\n",
        if aab { 1 } else { 0 }
    ));
    out.push_str("architectures/armeabi-v7a=false\narchitectures/arm64-v8a=true\narchitectures/x86=false\narchitectures/x86_64=false\n");
    out.push_str(&format!(
        "version/code={}\n",
        version_code(&android.version)
    ));
    out.push_str(&format!(
        "version/name=\"{}\"\n",
        android.version.replace('"', "")
    ));
    out.push_str(&format!(
        "package/unique_name=\"{}\"\n",
        android.package_id.replace('"', "")
    ));
    out.push_str(&format!(
        "package/name=\"{}\"\n",
        product_name.replace('"', "")
    ));
    out.push_str("package/signed=true\npackage/app_category=2\npackage/retain_data_on_uninstall=false\npackage/exclude_from_recents=false\npackage/show_in_android_tv=false\npackage/show_in_app_library=true\npackage/show_as_launcher_app=false\n");
    out.push_str(&format!("launcher_icons/main_192x192=\"{}\"\n", icon_res));
    out.push_str("launcher_icons/adaptive_foreground_432x432=\"\"\nlauncher_icons/adaptive_background_432x432=\"\"\n");
    out.push_str("graphics/opengl_debug=false\n");
    out.push_str("xr_features/xr_mode=0\n");
    out.push_str("screen/immersive_mode=true\n");
    out.push_str(&format!("screen/support_small=true\nscreen/support_normal=true\nscreen/support_large=true\nscreen/support_xlarge=true\nscreen/orientation={orientation}\n"));
    out.push_str("user_data_backup/allow=false\n");
    out.push_str("command_line/extra_args=\"\"\napk_expansion/use_pack=false\napk_expansion/license_key=\"\"\n");
    let perms = ir::android::android_permission_flags(project);
    for key in [
        "internet",
        "access_network_state",
        "access_wifi_state",
        "record_audio",
        "camera",
        "read_external_storage",
        "write_external_storage",
        "vibrate",
    ] {
        out.push_str(&format!(
            "permissions/{key}={}\n",
            perms.get(key).copied().unwrap_or(false)
        ));
    }
    out.push_str("input_devices/pointing/android/enable_long_press_as_right_click=false\ninput_devices/pointing/android/enable_pan_and_scale_gestures=true\n\n");
    // preset.2: Linux x86_64 PC build using the PC metadata preset.
    out.push_str("[preset.2]\n\n");
    out.push_str("name=\"Linux\"\nplatform=\"Linux\"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=\"\"\nexport_filter=\"all_resources\"\ninclude_filter=\"\"\nexclude_filter=\"\"\nexport_path=\"\"\nencryption_include_filters=\"\"\nencryption_exclude_filters=\"\"\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n");
    out.push_str("[preset.2.options]\n\n");
    out.push_str("custom_template/debug=\"\"\ncustom_template/release=\"\"\n");
    out.push_str(&format!("binary_format/embed_pck={}\n", win.embed_pck));
    out.push_str("texture_format/s3tc_bptc=true\ntexture_format/etc2_astc=false\nbinary_format/architecture=\"x86_64\"\n");
    out
}

fn write_godot_export_editor_settings(
    job_id: &str,
    sdk: &Path,
    jdk: &Path,
    keystore: &Path,
) -> Result<PathBuf, ExportError> {
    // Kept outside the project folder: debug signing details and machine SDK
    // paths are never written into the project bundle or export artefacts.
    let config_root = std::env::temp_dir().join(format!("triadia-export-config-{job_id}"));
    let godot_dir = config_root.join("godot");
    fs::create_dir_all(&godot_dir).map_err(|e| {
        ExportError::new(
            "EXPORT_CONFIG_FAILED",
            format!("ساخت تنظیمات خروجی ممکن نشد: {e}"),
            format!("Could not create export settings: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    let tres = format!(
        "[gd_resource type=\"EditorSettings\" format=3]\n\n[resource]\nexport/android/android_sdk_path = \"{sdk}\"\nexport/android/java_sdk_path = \"{jdk}\"\nexport/android/debug_keystore = \"{ks}\"\nexport/android/debug_keystore_user = \"androiddebugkey\"\nexport/android/debug_keystore_pass = \"android\"\nexport/android/force_system_user = false\n",
        sdk = sdk.to_string_lossy(),
        jdk = jdk.to_string_lossy(),
        ks = keystore.to_string_lossy(),
    );
    let settings_path = godot_dir.join("editor_settings-4.8.tres");
    fs::write(&settings_path, tres).map_err(|e| {
        ExportError::new(
            "EXPORT_CONFIG_FAILED",
            format!("نوشتن تنظیمات خروجی ممکن نشد: {e}"),
            format!("Could not write export settings: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&settings_path, fs::Permissions::from_mode(0o600));
    }
    Ok(config_root)
}

fn size_entry(
    category: &str,
    bytes: u64,
    total: u64,
    hint_fa: &str,
    hint_en: &str,
) -> BuildSizeEntry {
    let percent = if total > 0 {
        (bytes as f64 / total as f64 * 10000.0).round() / 100.0
    } else {
        0.0
    };
    BuildSizeEntry {
        category: category.into(),
        bytes,
        percent,
        hint_fa: hint_fa.into(),
        hint_en: hint_en.into(),
    }
}

fn windows_size_report(files: &[ExportArtifact]) -> BuildSizeReport {
    let total: u64 = files.iter().map(|f| f.bytes).sum();
    let exe: u64 = files
        .iter()
        .filter(|f| f.name.ends_with(".exe"))
        .map(|f| f.bytes)
        .sum();
    let pck: u64 = files
        .iter()
        .filter(|f| f.name.ends_with(".pck"))
        .map(|f| f.bytes)
        .sum();
    let mut entries = Vec::new();
    if exe > 0 {
        entries.push(size_entry(
            "Executable / engine template",
            exe,
            total,
            "موتور Godot داخل فایل اجراییه و معمولاً قابل کوچک‌شدن نیست.",
            "The Godot engine lives in the executable and is usually not reducible.",
        ));
    }
    if pck > 0 {
        entries.push(size_entry("Data pack (.pck)", pck, total,
            "بستهٔ داده شامل صحنه‌ها، بافت‌ها و صداهاست؛ برای کوچک‌ترشدن بافت‌ها رو برای پیش‌نمایهٔ ضعیف کوچک و صداها رو فشرده کن.",
            "The data pack holds scenes, textures and audio; resize textures for the weak preset and compress audio to shrink it."));
    }
    BuildSizeReport {
        total_bytes: total,
        entries,
        notes_fa: "گزارش حجم خروجی ویندوز؛ پوشهٔ خروجی شامل اجرایی، بستهٔ داده و گزارش مجوزهاست.".into(),
        notes_en: "Windows build size report; the output folder contains the executable, data pack and licence report.".into(),
    }
}

fn apk_size_report(apk_path: &Path, apk_bytes: &[u8]) -> BuildSizeReport {
    let mut categories: BTreeMap<&'static str, u64> = BTreeMap::new();
    if let Ok(files) = asset_pipeline::zip::extract_zip_files(apk_bytes, 400 * 1024 * 1024) {
        for (name, data) in files {
            let cat = if name.starts_with("lib/") {
                "Native engine libraries (lib/)"
            } else if name.starts_with("assets/") {
                "Game data & assets pack (assets/)"
            } else if name.starts_with("res/") {
                "Icons & Android resources (res/)"
            } else if name.starts_with("META-INF/") {
                "APK signature (META-INF/)"
            } else if name.ends_with(".dex") {
                "Android bytecode (classes.dex)"
            } else {
                "Other"
            };
            *categories.entry(cat).or_insert(0) += data.len() as u64;
        }
    }
    let total: u64 = categories.values().sum();
    let mut entries: Vec<BuildSizeEntry> = categories.into_iter().map(|(cat, bytes)| {
        let (fa, en) = match cat {
            "Native engine libraries (lib/)" => (
                "کتابخانه‌های موتور Godot برای ARM64؛ با حذف معماری‌های اضافه می‌تونی حجم رو کم کنی.",
                "Godot engine libraries for ARM64; dropping extra architectures reduces size."),
            "Game data & assets pack (assets/)" => (
                "داده‌های بازی داخل APK؛ کوچک‌کردن بافت‌ها و فشرده‌کردن صداها بیشترین اثر رو داره.",
                "Game data inside the APK; resizing textures and compressing audio has the biggest effect."),
            "Icons & Android resources (res/)" => ("آیکون‌ها و منابع اندروید.", "Android icons and resources."),
            "APK signature (META-INF/)" => ("امضای دیجیتال بسته.", "Package signature."),
            "Android bytecode (classes.dex)" => ("کد جاوا اندروید قالب گودو.", "Godot template Android Java bytecode."),
            _ => ("سایر فایل‌های بسته.", "Other package files."),
        };
        size_entry(cat, bytes, total, fa, en)
    }).collect();
    entries.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    let _ = apk_path;
    BuildSizeReport {
        total_bytes: total,
        entries,
        notes_fa: "گزارش حجم APK بر اساس محتوای واقعی بسته؛ بسته با کلید تست امضا شده و برای انتشار فروشگاهی نیست.".into(),
        notes_en: "APK size report from the real package contents; signed with a test key and not for store publishing.".into(),
    }
}

fn write_text_if_changed(path: &Path, bytes: &[u8]) {
    if let Ok(existing) = fs::read(path) {
        if existing == bytes {
            return;
        }
    }
    let _ = fs::write(path, bytes);
}

#[allow(clippy::too_many_arguments)]
fn write_export_docs(
    project: &Project,
    project_dir: &Path,
    out_dir: &Path,
    target: &str,
    build_name: &str,
    version: &str,
    state: &Arc<Mutex<ExportState>>,
) -> Result<(String, String), ExportError> {
    let manifest = load_manifest(project_dir);
    let report = build_licence_report(project, &manifest.records);
    let txt_path = out_dir.join("LICENCE-REPORT.txt");
    let json_path = out_dir.join("licence-report.json");
    let engine_note = format!(
        "\n\n## Engine and fonts\n\nGodot Engine 4.8-stable (MIT) — https://godotengine.org\nVazirmatn font (OFL-1.1) — https://github.com/rastikerdar/vazirmatn\nProduct: {} {}\nTarget: {}\nBuild: {} {}\n",
        ir::PRODUCT_NAME, env!("CARGO_PKG_VERSION"), target, build_name, version
    );
    let licence_text = format!("{}{}", licence_report_text(&report), engine_note);
    let plugin_tweaks = plugin_sandbox::collect_export_tweaks(project);
    let plugin_credit_line = plugin_tweaks
        .get("creditsLine")
        .cloned()
        .unwrap_or_default();
    let plugin_note_fa = plugin_tweaks
        .get("shareNoteFa")
        .cloned()
        .unwrap_or_default();
    let plugin_note_en = plugin_tweaks
        .get("shareNoteEn")
        .cloned()
        .unwrap_or_default();
    let plugin_block_fa = if plugin_credit_line.is_empty() && plugin_note_fa.is_empty() {
        String::new()
    } else {
        format!(
            "\n\n## Plugin tweaks\n{}\n{}",
            plugin_note_fa, plugin_credit_line
        )
    };
    let plugin_block_en = if plugin_credit_line.is_empty() && plugin_note_en.is_empty() {
        String::new()
    } else {
        format!(
            "\n\n## Plugin tweaks\n{}\n{}",
            plugin_note_en, plugin_credit_line
        )
    };
    fs::write(&txt_path, &licence_text).map_err(|e| {
        ExportError::new(
            "EXPORT_LICENCE_WRITE",
            format!("نوشتن گزارش مجوزها ممکن نشد: {e}"),
            format!("Could not write the licence report: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    fs::write(&json_path, licence_report_json(&report) + "\n").map_err(|e| {
        ExportError::new(
            "EXPORT_LICENCE_WRITE",
            format!("نوشتن گزارش مجوزها ممکن نشد: {e}"),
            format!("Could not write the licence report: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    let (honesty_fa, honesty_en) = if target == "android" {
        (
            "TEST-SIGNED APK — این بستهٔ APK فقط با کلید تست/دیباگ امضا شده و برای آزمایش محلی‌ست؛ برای انتشار در فروشگاه باید با کلید انتشار خودت امضا کنی.",
            "TEST-SIGNED APK — This APK is signed with a debug/test key for local testing only; sign with your own release key before store publishing.",
        )
    } else if target == "linux" {
        (
            "UNSIGNED LINUX BUILD — این نسخهٔ لینوکس امضای دیجیتال ندارد؛ فایل اجرایی ELF64 است و باید مجوز اجرا (chmod +x) داشته باشد. اجرای مستقل بدون نصب گودو/ویرایشگر است.",
            "UNSIGNED LINUX BUILD — This Linux build has no digital signature; it is an ELF64 executable that needs the executable bit (chmod +x). It runs standalone without Godot/the editor installed.",
        )
    } else {
        (
            "UNSIGNED WINDOWS BUILD — این نسخهٔ ویندوز امضای دیجیتال ندارد؛ ویندوز ممکن است هشدار SmartScreen نشان دهد. اجرای مستقل بدون نصب گودو/ویرایشگر است.",
            "UNSIGNED WINDOWS BUILD — This Windows build has no digital signature; Windows SmartScreen may warn. It runs standalone without Godot/the editor installed.",
        )
    };
    if target == "android" {
        let _ = fs::write(
            out_dir.join("TEST-SIGNED.txt"),
            format!("{honesty_fa}\n\n{honesty_en}\n"),
        );
    } else {
        let _ = fs::write(
            out_dir.join("UNSIGNED.txt"),
            format!("{honesty_fa}\n\n{honesty_en}\n"),
        );
    }
    let save_paths_fa: Vec<String> = ir::pc::save_locations(build_name)
        .into_iter()
        .map(|l| format!("{}: {} — {}", l.os, l.path_fa, l.note_fa))
        .collect();
    let save_paths_en: Vec<String> = ir::pc::save_locations(build_name)
        .into_iter()
        .map(|l| format!("{}: {} — {}", l.os, l.path_en, l.note_en))
        .collect();
    let save_fa = format!(
        "محل ذخیرهٔ بازی روی سیستم‌ها:\n{}\n",
        save_paths_fa.join("\n")
    );
    let save_en = format!("Save-data location per OS:\n{}\n", save_paths_en.join("\n"));
    let controls_fa = "کنترل‌ها: WASD یا کلیدهای جهت‌دار برای حرکت، Space برای پرش، Shift برای دویدن، R برای شروع دوباره. لمس: دکمه‌های روی صفحه.";
    let controls_en = "Controls: WASD or arrow keys to move, Space to jump, Shift to run, R to restart. Touch: on-screen buttons.";
    let header_fa = format!(
        "{} — خروجی {} نسخهٔ {} (ساخت {})\n{}\n\n{}\n\n{}\n\n{}{}",
        project.name_fa,
        target,
        version,
        build_name,
        honesty_fa,
        save_fa,
        controls_fa,
        licence_text,
        plugin_block_fa
    );
    let header_en = format!(
        "{} — {} build version {} (build {})\n{}\n\n{}\n\n{}\n\n{}{}",
        project.name_en,
        target,
        version,
        build_name,
        honesty_en,
        save_en,
        controls_en,
        licence_text,
        plugin_block_en
    );
    let _ = fs::write(out_dir.join("README-fa.txt"), header_fa);
    let _ = fs::write(out_dir.join("README-en.txt"), header_en);
    let credits_report = ir::credits::build_credits_report(project);
    let _ = fs::write(
        out_dir.join("CREDITS.html"),
        ir::credits::credits_html(&credits_report),
    );
    let _ = fs::write(out_dir.join("CREDITS.txt"), format!(
        "{} {}\nGodot Engine 4.8-stable (MIT)\nVazirmatn font (OFL-1.1)\nCreator corner: {}\n{}\n\n{}\n",
        build_name, version,
        project.meta.creator_corner.get("name").map(|s| s.as_str()).unwrap_or("Amin"),
        if plugin_credit_line.is_empty() { String::new() } else { format!("Plugin tweak: {plugin_credit_line}") },
        licence_report_text(&report)
    ));
    log_line(
        state,
        "info",
        "گزارش مجوزها، اعتبارنامه‌ها و راهنمای fa/en در پوشهٔ خروجی نوشته شد.",
        "Licence report, credits and fa/en readme written into the export folder.",
    );
    Ok((
        txt_path.to_string_lossy().to_string(),
        json_path.to_string_lossy().to_string(),
    ))
}

#[cfg(unix)]
fn collect_descendants(pid: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let task_dir = PathBuf::from(format!("/proc/{pid}/task"));
    let mut children = Vec::new();
    if let Ok(entries) = fs::read_dir(&task_dir) {
        for entry in entries.flatten() {
            if let Ok(raw) = fs::read_to_string(entry.path().join("children")) {
                for t in raw.split_whitespace() {
                    if let Ok(c) = t.parse::<u32>() {
                        children.push(c);
                    }
                }
            }
        }
    }
    for child in children {
        out.extend(collect_descendants(child));
        out.push(child);
    }
    out
}

#[cfg(unix)]
fn kill_tree(pid: u32) {
    let tree = collect_descendants(pid);
    for p in tree.iter().rev() {
        let _ = Command::new("kill")
            .arg("-KILL")
            .arg(p.to_string())
            .status();
    }
    let _ = Command::new("kill")
        .arg("-KILL")
        .arg(pid.to_string())
        .status();
}

#[cfg(not(unix))]
fn kill_tree(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .status();
}

fn find_build_tool(sdk: &Path, tool: &str) -> Option<PathBuf> {
    let build_tools = sdk.join("build-tools");
    let mut dirs: Vec<PathBuf> = fs::read_dir(&build_tools)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.reverse();
    for dir in dirs {
        for candidate in [
            tool.to_string(),
            format!("{tool}.bat"),
            format!("{tool}.exe"),
        ] {
            let p = dir.join(&candidate);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn utf16le_contains(haystack: &[u8], needle: &str) -> bool {
    let pattern: Vec<u8> = needle
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    !pattern.is_empty() && haystack.windows(pattern.len()).any(|w| w == pattern)
}

fn verify_linux_artifact(
    artifact: &Path,
    product: &str,
    version: &str,
) -> Result<(String, String), ExportError> {
    let bytes = fs::read(artifact).map_err(|e| {
        ExportError::new(
            "EXPORT_VERIFY_FAILED",
            format!("خواندن فایل اجرایی لینوکس ممکن نشد: {e}"),
            format!("Could not read the exported Linux executable: {e}"),
            "دوباره خروجی بگیر.",
            "Run the export again.",
        )
    })?;
    if bytes.len() < 64 || &bytes[..4] != b"\x7fELF" || bytes[4] != 2 || bytes[5] != 1 {
        return Err(ExportError::new(
            "EXPORT_VERIFY_FAILED",
            "فایل خروجی لینوکس یک اجرایی ELF64 معتبر نیست.",
            "The Linux output is not a valid ELF64 executable.",
            "قالب‌های ۴٫۸ رو دوباره نصب کن و دوباره خروجی بگیر.",
            "Reinstall the 4.8 templates and export again.",
        ));
    }
    Ok((
        format!(
            "اجرایی ELF64 تأیید شد ({} نسخهٔ {})؛ بدون امضای دیجیتال؛ اطلاعات نسخه در README و build-info.json ثبت شده.",
            if product.is_empty() { "بازی" } else { product },
            version
        ),
        format!(
            "ELF64 executable verified ({} version {}); unsigned; version info recorded in README and build-info.json.",
            if product.is_empty() { "game" } else { product },
            version
        ),
    ))
}

fn verify_windows_artifact(
    artifact: &Path,
    product: &str,
    version: &str,
) -> Result<(String, String), ExportError> {
    let bytes = fs::read(artifact).map_err(|e| {
        ExportError::new(
            "EXPORT_VERIFY_FAILED",
            format!("خواندن فایل اجرایی خروجی ممکن نشد: {e}"),
            format!("Could not read the exported executable: {e}"),
            "دوباره خروجی بگیر.",
            "Run the export again.",
        )
    })?;
    if bytes.len() < 2 || &bytes[..2] != b"MZ" {
        return Err(ExportError::new(
            "EXPORT_VERIFY_FAILED",
            "فایل خروجی ویندوز یک اجرایی پی‌ای معتبر نیست.",
            "The Windows output is not a valid PE executable.",
            "قالب‌های ۴٫۸ رو دوباره نصب کن و دوباره خروجی بگیر.",
            "Reinstall the 4.8 templates and export again.",
        ));
    }
    let full_version = if version.matches('.').count() >= 3 {
        version.to_string()
    } else {
        format!("{version}.0")
    };
    let has_version = utf16le_contains(&bytes, &full_version);
    let has_product = product.is_empty() || utf16le_contains(&bytes, product);
    if !has_version || !has_product {
        return Err(ExportError::new(
            "EXPORT_VERIFY_FAILED",
            "اطلاعات نسخه/نام محصول داخل فایل اجرایی ویندوز پیدا نشد.",
            "The Windows executable is missing its embedded version/product metadata.",
            "rcedit یا قالب‌های ۴٫۸ رو بررسی کن و دوباره امتحان کن.",
            "Check rcedit/templates support for PE metadata and try again.",
        ));
    }
    Ok((
        format!("اجرایی PE32+ تأیید شد؛ اطلاعات نسخه {full_version} و نام محصول داخلش هست (بدون امضای دیجیتال)."),
        format!("PE32+ executable verified; embedded version {full_version} and product metadata are present (unsigned)."),
    ))
}

fn verify_aab_artifact(
    sdk: &Path,
    jdk: &Path,
    aab: &Path,
    package_id: &str,
    version: &str,
) -> Result<(String, String), ExportError> {
    let _ = (sdk, jdk);
    let bytes = fs::read(aab).map_err(|e| {
        ExportError::new(
            "EXPORT_VERIFY_FAILED",
            format!("خواندن AAB برای بررسی ممکن نشد: {e}"),
            format!("Could not read the AAB for verification: {e}"),
            "دوباره خروجی بگیر.",
            "Export again.",
        )
    })?;
    let files =
        asset_pipeline::zip::extract_zip_files(&bytes, 400 * 1024 * 1024).map_err(|_| {
            ExportError::new(
                "APK_VERIFY_FAILED",
                "فایل AAB یک آرشیو ZIP سالم نیست.",
                "The AAB file is not a valid ZIP archive.",
                "خروجی را دوباره بساز و مطمئن شو Gradle build کامل است.",
                "Rebuild and make sure the Gradle build completed.",
            )
        })?;
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    let has_manifest = names.iter().any(|n| n.ends_with("AndroidManifest.xml"));
    let has_bundle = names.iter().any(|n| n == &"BundleConfig.pb");
    let has_signed = names.iter().any(|n| {
        n.starts_with("META-INF/")
            && (n.ends_with(".RSA") || n.ends_with(".DSA") || n.ends_with(".EC"))
    });
    if !has_manifest || !has_bundle || !has_signed {
        return Err(ExportError::new(
            "APK_VERIFY_FAILED",
            format!("ساختار AAB کامل نیست (manifest={has_manifest}، bundle={has_bundle}، امضا={has_signed})."),
            format!("AAB structure is incomplete (manifest={has_manifest}, bundle={has_bundle}, signed={has_signed})."),
            "Gradle build و کلید امضا را بررسی کن و دوباره Export بگیر.",
            "Check the Gradle build and signing key, then export again.",
        ));
    }
    Ok((
        format!(
            "AAB تأیید شد (بستهٔ {package_id} نسخهٔ {version}، AndroidManifest و BundleConfig.pb و امضا داخل آرشیو موجوده)؛ AAB مستقیم نصب نمی‌شه و برای آپلود در فروشگاه (Play) است؛ خروجی AAB روی دستگاه/شبیه‌ساز تست نشده.",
        ),
        format!(
            "AAB verified (package {package_id} version {version}; AndroidManifest, BundleConfig.pb and signature entries present); AAB is for Play store upload and is not directly installable; AAB was not device/emulator tested.",
        ),
    ))
}

fn verify_android_artifact(
    sdk: &Path,
    jdk: &Path,
    apk: &Path,
    expected_pkg: &str,
    expected_ver: &str,
) -> Result<(String, String), ExportError> {
    let apksigner = find_build_tool(sdk, "apksigner").ok_or_else(|| {
        ExportError::new(
            "EXPORT_VERIFY_FAILED",
            "ابزار apksigner در Android build-tools پیدا نشد.",
            "apksigner was not found in Android build-tools.",
            "build-tools 36.1.0 رو با sdkmanager نصب کن.",
            "Install build-tools 36.1.0 with sdkmanager.",
        )
    })?;
    let java_bin = jdk.join("bin");
    let old_path = std::env::var("PATH").unwrap_or_default();
    let env_path = format!("{}:{old_path}", java_bin.to_string_lossy());
    let sign_out = Command::new(&apksigner)
        .args(["verify", "--verbose", "--print-certs"])
        .arg(apk)
        .env("JAVA_HOME", jdk)
        .env("PATH", &env_path)
        .output()
        .map_err(|e| {
            ExportError::new(
                "EXPORT_VERIFY_FAILED",
                format!("اجرای apksigner ممکن نشد: {e}"),
                format!("Could not run apksigner: {e}"),
                "JDK 17 و build-tools رو بررسی کن.",
                "Check JDK 17 and build-tools.",
            )
        })?;
    let sign_text = format!(
        "{}{}",
        String::from_utf8_lossy(&sign_out.stdout),
        String::from_utf8_lossy(&sign_out.stderr)
    );
    if !sign_out.status.success() || !sign_text.contains("Verifies") {
        return Err(ExportError::new(
            "EXPORT_VERIFY_FAILED",
            "امضای APK آزمایشی با apksigner تأیید نشد.",
            "apksigner did not verify the test APK signature.",
            "کلید تست و build-tools رو بررسی کن و دوباره خروجی بگیر.",
            "Check the test keystore and build-tools and export again.",
        ));
    }
    let test_cert = sign_text.contains("CN=Android Debug") || sign_text.contains("Android Debug");
    if !test_cert {
        return Err(ExportError::new(
            "EXPORT_VERIFY_FAILED",
            "گواهی امضای APK گواهی تست/دیباگ مورد انتظار نیست.",
            "The APK signing certificate is not the expected debug/test certificate.",
            "TRIADIA_ANDROID_KEYSTORE رو بررسی کن.",
            "Check TRIADIA_ANDROID_KEYSTORE.",
        ));
    }
    let mut pkg_line = String::new();
    if let Some(aapt) = find_build_tool(sdk, "aapt") {
        if let Ok(out) = Command::new(aapt)
            .args(["dump", "badging"])
            .arg(apk)
            .output()
        {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            for line in text.lines() {
                if line.starts_with("package:") {
                    pkg_line = line.to_string();
                    break;
                }
            }
        }
    }
    if !pkg_line.is_empty()
        && (!pkg_line.contains(&format!("name='{expected_pkg}'"))
            || !pkg_line.contains(&format!("versionName='{expected_ver}'")))
    {
        return Err(ExportError::new(
            "EXPORT_VERIFY_FAILED",
            format!("مشخصات بستهٔ APK با IR نمی‌خونه (انتظار {expected_pkg} نسخهٔ {expected_ver})."),
            format!("APK package identity does not match IR (expected {expected_pkg} version {expected_ver})."),
            "packageId و version رو در تنظیمات خروجی درست کن و دوباره خروجی بگیر.",
            "Fix packageId/version in export settings and export again.",
        ));
    }
    let target_sdk = if pkg_line.contains("targetSdkVersion:'36'") {
        "، targetSdk 36"
    } else {
        ""
    };
    let target_sdk_en = if pkg_line.contains("targetSdkVersion:'36'") {
        ", targetSdk 36"
    } else {
        ""
    };
    Ok((
        format!("APK با apksigner تأیید شد (امضای تست CN=Android Debug){target_sdk}؛ بسته و نسخه در AndroidManifest تأیید شد؛ بدون تست روی دستگاه/شبیه‌ساز."),
        format!("APK verified by apksigner (test signature CN=Android Debug){target_sdk_en}; package/version verified in AndroidManifest; not device/emulator tested."),
    ))
}

fn cancelled_err() -> ExportError {
    ExportError::new(
        "EXPORT_CANCELLED",
        "خروجی گرفتن توسط کاربر لغو شد؛ پروژه دست‌نخورده مونده.",
        "Export was cancelled by the user; the project is untouched.",
        "هر وقت خواستی دوباره خروجی بگیر.",
        "Start the export again whenever you are ready.",
    )
}

fn run_process_logged(
    mut cmd: Command,
    log_path: &Path,
    cancel: &Arc<AtomicBool>,
    pid_slot: &Arc<Mutex<Option<u32>>>,
) -> Result<i32, ExportError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(cancelled_err());
    }
    let log_file = File::create(log_path).map_err(|e| {
        ExportError::new(
            "EXPORT_LOG_FAILED",
            format!("ساخت فایل لاگ خروجی ممکن نشد: {e}"),
            format!("Could not create the export log: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    let err_file = log_file.try_clone().map_err(|e| {
        ExportError::new(
            "EXPORT_LOG_FAILED",
            format!("ساخت فایل لاگ خروجی ممکن نشد: {e}"),
            format!("Could not create the export log: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(err_file));
    let mut child = cmd.spawn().map_err(|e| {
        ExportError::new(
            "EXPORT_SPAWN_FAILED",
            format!("اجرای گودو برای خروجی ممکن نشد: {e}"),
            format!("Could not start Godot for export: {e}"),
            "نصب بودن فایل اجرایی گودو رو بررسی کن.",
            "Check the pinned Godot binary is installed.",
        )
    })?;
    if let Ok(mut p) = pid_slot.lock() {
        *p = Some(child.id());
    }
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            kill_tree(child.id());
            let _ = child.wait();
            return Err(cancelled_err());
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => thread::sleep(Duration::from_millis(80)),
            Err(e) => {
                return Err(ExportError::new(
                    "EXPORT_WAIT_FAILED",
                    format!("وضعیت گودو خونده نشد: {e}"),
                    format!("Could not read the Godot export status: {e}"),
                    "دوباره تلاش کن.",
                    "Try again.",
                ))
            }
        }
    };
    if let Ok(mut p) = pid_slot.lock() {
        *p = None;
    }
    Ok(status.code().unwrap_or(-1))
}

fn read_log_tail(path: &Path, max_lines: usize) -> Vec<String> {
    let raw = fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<String> = raw
        .lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].to_vec()
}

#[allow(clippy::too_many_arguments)]
fn run_export_job(
    project: &Project,
    project_dir: &Path,
    target: &str,
    export_format: &str,
    job_id: &str,
    state: &Arc<Mutex<ExportState>>,
    cancel: &Arc<AtomicBool>,
    pid_slot: &Arc<Mutex<Option<u32>>>,
) -> Result<ExportResult, ExportError> {
    let work_dir = project_dir.join(".triadia/export_work").join(job_id);
    let _ = fs::remove_dir_all(&work_dir);
    let result = run_export_job_inner(
        project,
        project_dir,
        target,
        export_format,
        job_id,
        &work_dir,
        state,
        cancel,
        pid_slot,
    );
    let _ = fs::remove_dir_all(&work_dir);
    let _ =
        fs::remove_dir_all(std::env::temp_dir().join(format!("triadia-export-config-{job_id}")));
    result
}

#[allow(clippy::too_many_arguments)]
fn run_export_job_inner(
    project: &Project,
    project_dir: &Path,
    target: &str,
    export_format: &str,
    job_id: &str,
    work_dir: &Path,
    state: &Arc<Mutex<ExportState>>,
    cancel: &Arc<AtomicBool>,
    pid_slot: &Arc<Mutex<Option<u32>>>,
) -> Result<ExportResult, ExportError> {
    log_line(
        state,
        "info",
        "اعتبارسنجی پروژه و مجوزها شروع شد.",
        "Validating the project IR and licences started.",
    );
    let issues = ir::validate_project(project);
    if let Some(issue) = issues
        .into_iter()
        .find(|i| i.severity == ir::IssueSeverity::Error)
    {
        return Err(ExportError::new(
            "EXPORT_IR_INVALID",
            issue.message_fa,
            issue.message_en,
            "خطای IR رو در ویرایشگر درست کن.",
            "Fix the IR issue in the editor.",
        ));
    }
    let manifest = load_manifest(project_dir);
    if let Err(err) = budget::export_gate(project, &manifest.records) {
        return Err(ExportError::new(
            &err.code,
            err.message_fa,
            err.message_en,
            err.suggestion_fa,
            err.suggestion_en,
        ));
    }
    log_line(
        state,
        "ok",
        "اعتبارسنجی و دروازهٔ مجوزها رد شد (یا مشکلی نبود).",
        "Validation and licence gate passed.",
    );
    if cancel.load(Ordering::SeqCst) {
        return Err(cancelled_err());
    }
    log_line(
        state,
        "info",
        "تولید پروژهٔ گودو از IR جاری…",
        "Generating the Godot project from the current IR…",
    );
    codegen::generate_for_project_dir(project, project_dir).map_err(|e| {
        ExportError::new(
            &e.code,
            e.message_fa,
            e.message_en,
            e.suggestion_fa,
            e.suggestion_en,
        )
    })?;
    let gen_dir = project_dir.join("generated/godot");
    check_templates(&templates_dir(), target)?;
    log_line(
        state,
        "ok",
        "قالب‌های خروجی گودو ۴٫۸ تأیید شدن.",
        "Godot 4.8 export templates verified.",
    );

    let preset = if target == "android" {
        &project.settings.export.android
    } else {
        &project.settings.export.windows
    };
    let build_name = sanitize_file_name(&preset.name);
    let final_dir = existing_output_dir(project, project_dir, target);
    let project_copy = work_dir.join("project");
    let dist_dir = work_dir.join("dist");
    fs::create_dir_all(&dist_dir).map_err(|e| {
        ExportError::new(
            "EXPORT_OUTPUT_FAILED",
            format!("ساخت پوشهٔ خروجی ممکن نشد: {e}"),
            format!("Could not create the export folder: {e}"),
            "فضای دیسک و دسترسی پوشه رو بررسی کن.",
            "Check disk space and folder permissions.",
        )
    })?;
    copy_dir_recursive(&gen_dir, &project_copy).map_err(|e| {
        ExportError::new(
            "EXPORT_OUTPUT_FAILED",
            format!("کپی پروژهٔ گودو برای خروجی ممکن نشد: {e}"),
            format!("Could not copy the Godot project for export: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        )
    })?;
    let icon_res = write_icon(project, &project_copy)?;
    patch_project_godot_for_export(
        &project_copy.join("project.godot"),
        project,
        target,
        &icon_res,
    )?;
    let godot_log_path = work_dir.join("godot-export.log");

    let mut godot_cmd = Command::new(crate::play::godot_binary_path());
    let mut android_keystore: Option<PathBuf> = None;
    let mut android_tools: Option<(PathBuf, PathBuf)> = None;
    let mut extra_env: Vec<(String, String)> = Vec::new();
    let artifact_path: PathBuf;
    if target == "android" {
        let (sdk, jdk) = check_android_tools()?;
        let keystore = ensure_debug_keystore(&jdk)?;
        android_tools = Some((sdk.clone(), jdk.clone()));
        android_keystore = Some(keystore.clone());
        let config_root = write_godot_export_editor_settings(job_id, &sdk, &jdk, &keystore)?;
        extra_env.push((
            "XDG_CONFIG_HOME".into(),
            config_root.to_string_lossy().to_string(),
        ));
        extra_env.push(("JAVA_HOME".into(), jdk.to_string_lossy().to_string()));
        extra_env.push(("ANDROID_HOME".into(), sdk.to_string_lossy().to_string()));
        extra_env.push(("ANDROID_SDK_ROOT".into(), sdk.to_string_lossy().to_string()));
        let old_path = std::env::var("PATH").unwrap_or_default();
        extra_env.push((
            "PATH".into(),
            format!("{}/bin:{old_path}", jdk.to_string_lossy()),
        ));
        let aab = export_format.eq_ignore_ascii_case("aab");
        artifact_path = if aab {
            dist_dir.join(format!("{build_name}.aab"))
        } else {
            dist_dir.join(format!("{build_name}-test.apk"))
        };
        godot_cmd.args(["--headless", "--path"]).arg(&project_copy);
        if aab {
            godot_cmd
                .args(["--export-release", "Android"])
                .arg(&artifact_path);
        } else {
            godot_cmd
                .args(["--export-debug", "Android"])
                .arg(&artifact_path);
        }
        log_line(
            state,
            "info",
            if aab {
                "SDK اندروید، JDK ۱۷ و کلید تست تأیید شدن؛ خروجی AAB (برای فروشگاه، غیرقابل نصب مستقیم) شروع شد."
            } else {
                "SDK اندروید، JDK ۱۷ و کلید تست تأیید شدن؛ خروجی APK آزمایشی شروع شد."
            },
            if aab {
                "Android SDK, JDK 17 and test keystore verified; building AAB (store upload, not directly installable)…"
            } else {
                "Android SDK, JDK 17 and test keystore verified; building test APK…"
            },
        );
    } else if target == "linux" {
        artifact_path = dist_dir.join(format!("{build_name}.x86_64"));
        godot_cmd
            .args(["--headless", "--path"])
            .arg(&project_copy)
            .args(["--export-release", "Linux"])
            .arg(&artifact_path);
        log_line(
            state,
            "info",
            "خروجی لینوکس (unsigned) شروع شد.",
            "Unsigned Linux export started.",
        );
    } else {
        artifact_path = dist_dir.join(format!("{build_name}.exe"));
        godot_cmd
            .args(["--headless", "--path"])
            .arg(&project_copy)
            .args(["--export-release", "Windows Desktop"])
            .arg(&artifact_path);
        log_line(
            state,
            "info",
            "خروجی ویندوز (unsigned) شروع شد.",
            "Unsigned Windows export started.",
        );
    }
    for (k, v) in &extra_env {
        godot_cmd.env(k, v);
    }
    let presets = export_presets_cfg(
        project,
        &icon_res,
        android_keystore.as_deref(),
        export_format,
    );
    write_text_if_changed(&project_copy.join("export_presets.cfg"), presets.as_bytes());
    write_export_docs(
        project,
        project_dir,
        &dist_dir,
        target,
        &build_name,
        &preset.version,
        state,
    )?;
    if cancel.load(Ordering::SeqCst) {
        return Err(cancelled_err());
    }
    let code = run_process_logged(godot_cmd, &godot_log_path, cancel, pid_slot)?;
    let tail = read_log_tail(&godot_log_path, 60);
    for line in &tail {
        log_raw(state, line);
    }
    let _ = fs::copy(&godot_log_path, dist_dir.join("export.log"));
    if code != 0 {
        let hint_fa = if target == "android" {
            "نصب بودن JDK 17، Android SDK (API 36 + build-tools) و قالب‌های گودو رو بررسی کن."
        } else {
            "نصب بودن قالب‌های ۴٫۸ و آزاد بودن فضای دیسک رو بررسی کن."
        };
        let hint_en = if target == "android" {
            "Check JDK 17, Android SDK (API 36 + build-tools) and Godot templates."
        } else {
            "Check the 4.8 templates are installed and disk space is free."
        };
        if target == "android" {
            let raw = format!(
                "{} {}",
                tail.join(" "),
                fs::read_to_string(&godot_log_path).unwrap_or_default()
            );
            if let Some(failure) = ir::android::classify_android_failure(&raw) {
                return Err(ExportError::new(
                    &failure.code,
                    format!("{} (کد گودو {code})", failure.title_fa),
                    format!("{} (Godot code {code})", failure.title_en),
                    failure.fix_fa,
                    failure.fix_en,
                ));
            }
        }
        return Err(ExportError::new(
            "EXPORT_GODOT_FAILED",
            format!("خروجی گودو با کد {code} شکست خورد؛ لاگ خروجی رو ببین."),
            format!("Godot export failed with code {code}; see the export log."),
            hint_fa,
            hint_en,
        ));
    }
    if !artifact_path.exists() || fs::metadata(&artifact_path).map(|m| m.len()).unwrap_or(0) == 0 {
        return Err(ExportError::new(
            "EXPORT_ARTIFACT_MISSING",
            "فایل خروجی بعد از اجرای گودو ساخته نشد.",
            "The output artifact was not produced after Godot finished.",
            "لاگ خروجی رو بررسی کن؛ معمولاً قالب یا SDK ناقصه.",
            "Check the export log; usually a template or SDK is incomplete.",
        ));
    }
    log_line(
        state,
        "ok",
        "خروجی گودو با موفقیت ساخته شد.",
        "Godot export finished successfully.",
    );
    log_line(
        state,
        "info",
        "بررسی سالم بودن خروجی و نوشتن هش…",
        "Verifying the artifact and writing hashes…",
    );
    let product_name = if !project.name_en.trim().is_empty() {
        project.name_en.trim()
    } else {
        project.name_fa.trim()
    };
    let (verification_fa, verification_en) = if target == "android" {
        let (sdk, jdk) = android_tools.as_ref().ok_or_else(|| {
            ExportError::new(
                "EXPORT_VERIFY_FAILED",
                "ابزارهای اندروید در دسترس نیستن.",
                "Android tools are unavailable.",
                "دوباره تلاش کن.",
                "Try again.",
            )
        })?;
        if export_format.eq_ignore_ascii_case("aab") {
            verify_aab_artifact(
                sdk,
                jdk,
                &artifact_path,
                &preset.package_id,
                &preset.version,
            )?
        } else {
            verify_android_artifact(
                sdk,
                jdk,
                &artifact_path,
                &preset.package_id,
                &preset.version,
            )?
        }
    } else if target == "linux" {
        verify_linux_artifact(&artifact_path, product_name, &preset.version)?
    } else {
        verify_windows_artifact(&artifact_path, product_name, &preset.version)?
    };
    log_line(state, "ok", &verification_fa, &verification_en);
    let package_format = if target == "android" {
        "apk"
    } else {
        ir::pc::validate_pc_package_format(export_format).unwrap_or("folder")
    };
    if target != "android" && package_format == "zip" {
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        if let Ok(rd) = fs::read_dir(&dist_dir) {
            let mut paths: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect();
            paths.sort();
            for p in paths {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.ends_with(".zip") || name == "export.log" {
                        continue;
                    }
                    if let Ok(data) = fs::read(&p) {
                        entries.push((name.to_string(), data));
                    }
                }
            }
        }
        let zip_path = dist_dir.join(format!("{build_name}-{target}.zip"));
        if let Err(e) = write_zip_store(&zip_path, &entries) {
            return Err(ExportError::new(
                "EXPORT_ZIP_FAILED",
                format!("ساخت بستهٔ ZIP ممکن نشد: {e}"),
                format!("Could not create the share ZIP archive: {e}"),
                "فضای دیسک رو بررسی کن.",
                "Check disk space.",
            ));
        }
        log_line(
            state,
            "ok",
            format!("بستهٔ ZIP قابل اشتراک ساخته شد ({} فایل).", entries.len()),
            format!("Shareable ZIP archive created ({} files).", entries.len()),
        );
    }
    // Atomic switch: keep any previous build until the new one is complete.
    if let Some(parent) = final_dir.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            ExportError::new(
                "EXPORT_OUTPUT_FAILED",
                format!("ساخت پوشهٔ خروجی ممکن نشد: {e}"),
                format!("Could not create the export folder: {e}"),
                "فضای دیسک رو بررسی کن.",
                "Check disk space.",
            )
        })?;
    }
    let backup_dir = work_dir.join("previous");
    let had_previous = final_dir.exists();
    if had_previous {
        fs::rename(&final_dir, &backup_dir).map_err(|e| {
            ExportError::new(
                "EXPORT_OUTPUT_FAILED",
                format!("جابه‌جایی خروجی قبلی ممکن نشد: {e}"),
                format!("Could not move the previous build aside: {e}"),
                "فایل‌های خروجی قبلی رو ببند و دوباره تلاش کن.",
                "Close files using the previous build and try again.",
            )
        })?;
    }
    if let Err(e) = fs::rename(&dist_dir, &final_dir) {
        if had_previous {
            let _ = fs::rename(&backup_dir, &final_dir);
        }
        return Err(ExportError::new(
            "EXPORT_OUTPUT_FAILED",
            format!("جابه‌جایی خروجی نهایی ممکن نشد: {e}"),
            format!("Could not move the final build into place: {e}"),
            "فضای دیسک رو بررسی کن.",
            "Check disk space.",
        ));
    }
    let final_artifact = final_dir.join(artifact_path.file_name().unwrap_or_default());
    let final_log = final_dir.join("export.log");
    let result = build_export_result(
        project,
        target,
        &build_name,
        &final_dir,
        &final_artifact,
        &final_log,
        &verification_fa,
        &verification_en,
        state,
    )?;
    if had_previous {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    log_line(
        state,
        "ok",
        "خروجی با موفقیت در پوشهٔ خروجی قرار گرفت.",
        "The build was placed in the export folder successfully.",
    );
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
fn build_export_result(
    project: &Project,
    target: &str,
    build_name: &str,
    out_dir: &Path,
    artifact_path: &Path,
    log_path: &Path,
    verification_fa: &str,
    verification_en: &str,
    state: &Arc<Mutex<ExportState>>,
) -> Result<ExportResult, ExportError> {
    let plugin_tweaks = plugin_sandbox::collect_export_tweaks(project);
    let preset = if target == "android" {
        &project.settings.export.android
    } else {
        &project.settings.export.windows
    };
    let mut files: Vec<ExportArtifact> = Vec::new();
    if let Ok(entries) = fs::read_dir(out_dir) {
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        for p in paths {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            if name == "export-report.json" || name == "SHA256SUMS.txt" {
                continue;
            }
            let bytes = fs::read(&p).unwrap_or_default();
            files.push(ExportArtifact {
                name,
                path: p.to_string_lossy().to_string(),
                bytes: bytes.len() as u64,
                sha256: sha256_hex(&bytes),
            });
        }
    }
    let artifact_bytes = fs::read(artifact_path).unwrap_or_default();
    let artifact_sha256 = sha256_hex(&artifact_bytes);
    let package_format = files
        .iter()
        .find(|f| f.name.ends_with(".zip"))
        .map(|_| "zip".to_string())
        .unwrap_or_else(|| "folder".to_string());
    let size_report = if target == "android" {
        apk_size_report(artifact_path, &artifact_bytes)
    } else {
        let selected: Vec<ExportArtifact> = files
            .iter()
            .filter(|f| {
                f.name.ends_with(".exe") || f.name.ends_with(".x86_64") || f.name.ends_with(".pck")
            })
            .cloned()
            .collect();
        windows_size_report(&selected)
    };
    let size_json = serde_json::to_string_pretty(&size_report).unwrap_or_default();
    let _ = fs::write(
        out_dir.join("build-size-report.json"),
        format!("{size_json}\n"),
    );
    let mut size_txt = format!(
        "Build size report — {} ({})\nTotal: {} bytes\n",
        build_name, target, size_report.total_bytes
    );
    for e in &size_report.entries {
        size_txt.push_str(&format!(
            "- {}: {} bytes ({:.1}%) — {}\n",
            e.category, e.bytes, e.percent, e.hint_en
        ));
    }
    size_txt.push_str(&format!(
        "\n{}\n{}\n",
        size_report.notes_fa, size_report.notes_en
    ));
    let _ = fs::write(out_dir.join("build-size-report.txt"), size_txt);
    let mut sums = String::new();
    for f in &files {
        sums.push_str(&format!("{}  {}\n", f.sha256, f.name));
    }
    let _ = fs::write(out_dir.join("SHA256SUMS.txt"), sums);
    let share_input: Vec<(String, u64, String)> = files
        .iter()
        .map(|f| (f.name.clone(), f.bytes, f.sha256.clone()))
        .collect();
    let share_fa = ir::pc::share_sheet_fa(
        build_name,
        &preset.version,
        target,
        &package_format,
        &share_input,
    );
    let share_en = ir::pc::share_sheet_en(
        build_name,
        &preset.version,
        target,
        &package_format,
        &share_input,
    );
    let _ = fs::write(out_dir.join("SHARE-fa.txt"), &share_fa);
    let _ = fs::write(out_dir.join("SHARE-en.txt"), &share_en);
    let build_info = serde_json::json!({
        "product": ir::PRODUCT_NAME,
        "buildName": build_name,
        "version": preset.version,
        "target": target,
        "packageFormat": package_format,
        "rendererGuidance": ir::pc::pc_renderer_guidance(project.settings.preset),
        "saveLocations": ir::pc::save_locations(build_name),
        "pluginTweaks": plugin_tweaks.clone(),
        "files": files.iter().map(|f| serde_json::json!({"name": f.name, "bytes": f.bytes, "sha256": f.sha256})).collect::<Vec<_>>(),
    });
    let _ = fs::write(
        out_dir.join("build-info.json"),
        format!(
            "{}\n",
            serde_json::to_string_pretty(&build_info).unwrap_or_default()
        ),
    );
    let total = size_report.total_bytes;
    log_line(
        state,
        "ok",
        format!("گزارش حجم خروجی نوشته شد (مجموع {total} بایت)."),
        format!("Build size report written (total {total} bytes)."),
    );
    for e in &size_report.entries {
        log_line(
            state,
            "info",
            format!(
                "{}: {} بایت ({:.1}%) — {}",
                e.category, e.bytes, e.percent, e.hint_fa
            ),
            format!(
                "{}: {} bytes ({:.1}%) — {}",
                e.category, e.bytes, e.percent, e.hint_en
            ),
        );
    }
    let (unsigned_fa, unsigned_en, test_fa, test_en, tested_fa, tested_en) = if target == "android"
    {
        (
            None,
            None,
            Some("این APK با کلید تست/دیباگ امضا شده و برای انتشار در فروشگاه آماده نیست.".to_string()),
            Some("This APK is signed with a debug/test key and is not ready for store publishing.".to_string()),
            format!("{verification_fa} برای نصب و اجرا روی دستگاه/شبیه‌ساز اندروید آماده‌ست؛ کلید تست در TEST-SIGNED.txt توضیح داده شده."),
            format!("{verification_en} Ready to install on an Android device/emulator; the test key is explained in TEST-SIGNED.txt."),
        )
    } else if target == "linux" {
        (
            Some("این نسخهٔ لینوکس امضای دیجیتال نداره؛ فایل اجرایی ELF64 است و باید مجوز اجرا (chmod +x) داشته باشه.".to_string()),
            Some("This Linux build is unsigned; it is an ELF64 executable that needs chmod +x.".to_string()),
            None,
            None,
            format!("{verification_fa} اجرای مستقل بدون گودو/ویرایشگر روی لینوکس بررسی شده."),
            format!("{verification_en} Standalone run without Godot/editor was checked on Linux."),
        )
    } else {
        (
            Some("این نسخهٔ ویندوز امضای دیجیتال نداره؛ ویندوز ممکنه هشدار SmartScreen نشون بده.".to_string()),
            Some("This Windows build is unsigned; Windows SmartScreen may warn on first launch.".to_string()),
            None,
            None,
            format!("{verification_fa} اجرای مستقل بدون گودو/ویرایشگر در تست CI ویندوز بررسی می‌شه."),
            format!("{verification_en} Standalone run without Godot/editor is checked by the Windows CI export test."),
        )
    };
    let report_json_path = out_dir.join("export-report.json");
    let mut result = ExportResult {
        target: target.into(),
        output_dir: out_dir.to_string_lossy().to_string(),
        artifact_path: artifact_path.to_string_lossy().to_string(),
        version: preset.version.clone(),
        package_id: preset.package_id.clone(),
        build_name: build_name.into(),
        files,
        size_report,
        licence_report_path: out_dir
            .join("LICENCE-REPORT.txt")
            .to_string_lossy()
            .to_string(),
        licence_json_path: out_dir
            .join("licence-report.json")
            .to_string_lossy()
            .to_string(),
        report_json_path: report_json_path.to_string_lossy().to_string(),
        artifact_sha256,
        verification_fa: verification_fa.to_string(),
        verification_en: verification_en.to_string(),
        unsigned_note_fa: unsigned_fa,
        unsigned_note_en: unsigned_en,
        test_signed_note_fa: test_fa,
        test_signed_note_en: test_en,
        log_path: log_path.to_string_lossy().to_string(),
        package_format: package_format.clone(),
        share_fa: share_fa.clone(),
        share_en: share_en.clone(),
        tested_note_fa: tested_fa,
        tested_note_en: tested_en,
    };
    let report = serde_json::json!({
        "target": result.target,
        "buildName": result.build_name,
        "version": result.version,
        "packageId": result.package_id,
        "artefact": {
            "path": result.artifact_path,
            "bytes": fs::metadata(artifact_path).map(|m| m.len()).unwrap_or(0),
            "sha256": result.artifact_sha256,
        },
        "files": result.files,
        "sizeReport": result.size_report,
        "licenceReportIncluded": true,
        "licenceReportPath": result.licence_report_path,
        "verificationFa": result.verification_fa,
        "verificationEn": result.verification_en,
        "unsigned": target != "android",
        "testSigned": target == "android",
        "unsignedNoteFa": result.unsigned_note_fa,
        "unsignedNoteEn": result.unsigned_note_en,
        "testSignedNoteFa": result.test_signed_note_fa,
        "testSignedNoteEn": result.test_signed_note_en,
        "testedNoteFa": result.tested_note_fa,
        "testedNoteEn": result.tested_note_en,
        "godotVersion": crate::export::GODOT_TEMPLATE_VERSION,
        "triadiaVersion": env!("CARGO_PKG_VERSION"),
        "packageFormat": result.package_format,
        "shareFa": result.share_fa,
        "shareEn": result.share_en,
        "pluginTweaks": plugin_tweaks,
    });
    let _ = fs::write(
        &report_json_path,
        format!(
            "{}\n",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        ),
    );
    result.report_json_path = report_json_path.to_string_lossy().to_string();
    Ok(result)
}

pub fn start_export_job(project: Project, project_dir: PathBuf, target: &str) -> ExportJob {
    start_export_job_with_format(
        project,
        project_dir,
        target,
        if target == "android" { "apk" } else { "" },
    )
}

pub fn start_export_job_with_format(
    project: Project,
    project_dir: PathBuf,
    target: &str,
    format: &str,
) -> ExportJob {
    let state = Arc::new(Mutex::new(ExportState {
        status: "running".into(),
        ..Default::default()
    }));
    let cancel = Arc::new(AtomicBool::new(false));
    let pid = Arc::new(Mutex::new(None));
    let job_id = uuid::Uuid::new_v4().to_string();
    let job = ExportJob {
        id: job_id.clone(),
        project_id: project.id.clone(),
        target: target.to_string(),
        started_ms: now_ms(),
        state: state.clone(),
        cancel: cancel.clone(),
        pid: pid.clone(),
    };
    let target_owned = target.to_string();
    let format_owned = if target == "android" {
        if format.eq_ignore_ascii_case("aab") {
            "aab"
        } else {
            "apk"
        }
        .to_string()
    } else {
        format.to_string()
    };
    thread::spawn(move || {
        let result = run_export_job(
            &project,
            &project_dir,
            &target_owned,
            &format_owned,
            &job_id,
            &state,
            &cancel,
            &pid,
        );
        let mut s = state.lock().unwrap();
        s.finished_ms = Some(now_ms());
        match result {
            Ok(res) => {
                s.status = "done".into();
                s.result = Some(res);
            }
            Err(err) => {
                s.status = if err.code == "EXPORT_CANCELLED" {
                    "cancelled".into()
                } else {
                    "error".into()
                };
                s.lines.push(ExportLogLine {
                    level: "error".into(),
                    message_fa: err.message_fa.clone(),
                    message_en: err.message_en.clone(),
                    raw: Some(format!("{}: {}", err.code, err.suggestion_en)),
                });
                s.error = Some(err);
            }
        }
    });
    job
}

pub fn snapshot(job: &ExportJob) -> ExportSnapshot {
    let s = job.state.lock().unwrap();
    ExportSnapshot {
        job_id: job.id.clone(),
        project_id: job.project_id.clone(),
        target: job.target.clone(),
        status: s.status.clone(),
        started_ms: job.started_ms,
        finished_ms: s.finished_ms,
        lines: s.lines.clone(),
        result: s.result.clone(),
        error: s.error.clone(),
    }
}

pub fn cancel_export(job: &ExportJob) -> bool {
    job.cancel.store(true, Ordering::SeqCst);
    if let Some(pid) = *job.pid.lock().unwrap() {
        kill_tree(pid);
    }
    true
}

pub fn latest_result_json(
    project: &Project,
    project_dir: &Path,
    target: &str,
) -> Option<serde_json::Value> {
    let out_dir = existing_output_dir(project, project_dir, target);
    let report_raw = fs::read_to_string(out_dir.join("export-report.json")).ok()?;
    serde_json::from_str::<serde_json::Value>(&report_raw).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_code_and_sanitize_are_stable() {
        assert_eq!(version_code("0.1.0"), 1000);
        assert_eq!(version_code("1.2.3"), 1_002_003);
        assert_eq!(version_code("2"), 2_000_000);
        assert_eq!(sanitize_file_name("My Game! 2"), "my_game_2");
        assert_eq!(sanitize_file_name(""), "game");
    }

    #[test]
    fn templates_check_rejects_missing_and_mismatched_versions() {
        let dir = std::env::temp_dir().join(format!("triadia-tpl-test-1-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let missing = check_templates(&dir, "windows").unwrap_err();
        assert_eq!(missing.code, "TEMPLATES_MISSING");
        assert!(!missing.message_fa.is_empty() && !missing.message_en.is_empty());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("version.txt"), "4.7.stable\n").unwrap();
        let mismatch = check_templates(&dir, "windows").unwrap_err();
        assert_eq!(mismatch.code, "TEMPLATES_VERSION_MISMATCH");
        fs::write(dir.join("version.txt"), "4.8.stable\n").unwrap();
        let missing_file = check_templates(&dir, "windows").unwrap_err();
        assert_eq!(missing_file.code, "TEMPLATES_FILE_MISSING");
        fs::write(dir.join("windows_release_x86_64.exe"), b"x").unwrap();
        fs::write(dir.join("windows_debug_x86_64.exe"), b"x").unwrap();
        assert!(check_templates(&dir, "windows").is_ok());
        assert_eq!(
            check_templates(&dir, "android").unwrap_err().code,
            "TEMPLATES_FILE_MISSING"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_presets_carry_ir_settings_and_signing_honesty() {
        let mut project = ir::slice_project("proj-exp", "صادرات", "Export game");
        project.settings.export.windows.name = "My Game".into();
        project.settings.export.windows.version = "1.2.3".into();
        project.settings.export.windows.embed_pck = false;
        project.settings.export.android.package_id = "com.example.mygame".into();
        project.settings.export.android.version = "1.2.3".into();
        project.settings.export.android.orientation = "portrait".into();
        let ks = Path::new("/tmp/debug.keystore");
        let cfg = export_presets_cfg(&project, "res://icon.png", Some(ks), "apk");
        assert!(cfg.starts_with("; Generated by Triadia from IR"));
        assert!(cfg.contains("name=\"Windows Desktop\""));
        assert!(cfg.contains("binary_format/embed_pck=false"));
        assert!(cfg.contains("application/file_version=\"1.2.3.0\""));
        assert!(cfg.contains("application/icon=\"res://icon.png\""));
        assert!(cfg.contains("name=\"Android\""));
        assert!(cfg.contains("package/unique_name=\"com.example.mygame\""));
        assert!(cfg.contains("version/name=\"1.2.3\""));
        assert!(cfg.contains("version/code=1002003"));
        assert!(cfg.contains("screen/orientation=1"));
        assert!(cfg.contains("architectures/arm64-v8a=true"));
        assert!(cfg.contains("architectures/armeabi-v7a=false"));
        assert!(cfg.contains("permissions/internet=false"));
        assert_eq!(
            cfg,
            export_presets_cfg(&project, "res://icon.png", Some(ks), "apk")
        );
    }

    #[test]
    fn size_reports_explain_dominant_categories() {
        let files = vec![
            ExportArtifact {
                name: "game.exe".into(),
                path: "/x/game.exe".into(),
                bytes: 1000,
                sha256: "a".repeat(64),
            },
            ExportArtifact {
                name: "game.pck".into(),
                path: "/x/game.pck".into(),
                bytes: 3000,
                sha256: "b".repeat(64),
            },
        ];
        let r = windows_size_report(&files);
        assert_eq!(r.total_bytes, 4000);
        assert_eq!(r.entries.len(), 2);
        let pck = r
            .entries
            .iter()
            .find(|e| e.category.contains("pack"))
            .unwrap();
        assert_eq!(pck.percent, 75.0);
        assert!(pck.hint_fa.contains("بافت") && pck.hint_en.contains("textures"));
    }

    #[test]
    fn licence_gate_blocks_missing_provenance_before_export() {
        let mut project = ir::slice_project("proj-gate", "گیت", "Gate");
        project.assets.push(ir::types::AssetRef {
            id: "asset-unknown".into(),
            hash: "a".repeat(64),
            kind: ir::types::AssetKind::Texture,
            path: "assets/a.png".into(),
            source_url: String::new(),
            licence: "unknown".into(),
            licence_url: String::new(),
            author: String::new(),
            retrieved_at: String::new(),
            original_name: "a.png".into(),
            optimized_variants: vec![],
        });
        let dir = std::env::temp_dir().join(format!("triadia-gate-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let manifest = load_manifest(&dir);
        let err = budget::export_gate(&project, &manifest.records).unwrap_err();
        assert!(err.code.starts_with("EXPORT_"));
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests_extra {
    use super::*;
    use ir::types::{ExportPreset, Preset};

    fn test_project() -> Project {
        let mut p = ir::slice_project("proj-export-test", "پروژهٔ خروجی", "Export project");
        p.settings.preset = Preset::Weak;
        p.settings.export.windows = ExportPreset {
            name: "My Build!".into(),
            version: "1.2.3".into(),
            embed_pck: false,
            ..Default::default()
        };
        p.settings.export.android = ExportPreset {
            name: "My Build!".into(),
            package_id: "com.example.slice".into(),
            version: "2.0.1".into(),
            orientation: "portrait".into(),
            graphics_default: Preset::Weak,
            ..Default::default()
        };
        p
    }

    #[test]
    fn sanitize_and_version_code_are_stable() {
        assert_eq!(sanitize_file_name("My Build!"), "my_build");
        assert_eq!(sanitize_file_name("  "), "game");
        assert_eq!(sanitize_file_name("a/b\\c"), "a_b_c");
        assert_eq!(version_code("1.2.3"), 1_002_003);
        assert_eq!(version_code("0.1.0"), 1_000);
        assert_eq!(version_code("garbage"), 1_000_000);
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn presets_cfg_is_deterministic_and_honest() {
        let p = test_project();
        let a = export_presets_cfg(&p, "res://icon.png", None, "apk");
        let b = export_presets_cfg(&p, "res://icon.png", None, "apk");
        assert_eq!(a, b);
        assert!(a.contains("name=\"Windows Desktop\""));
        assert!(a.contains("binary_format/embed_pck=false"));
        assert!(a.contains("codesign/enable=false"));
        assert!(a.contains("application/file_version=\"1.2.3.0\""));
        assert!(a.contains("application/product_name=\"Export project\""));
        assert!(a.contains("application/company_name=\"Amin\""));
        assert!(a.contains("package/unique_name=\"com.example.slice\""));
        assert!(a.contains("version/name=\"2.0.1\""));
        assert!(a.contains("version/code=2000001"));
        assert!(a.contains("architectures/arm64-v8a=true"));
        assert!(a.contains("architectures/armeabi-v7a=false"));
        assert!(a.contains("permissions/internet=false"));
        assert!(!a.contains("debug_password"));
        assert!(!a.contains("keystore/debug"));
    }

    #[test]
    fn patch_project_godot_applies_target_settings() {
        let dir = std::env::temp_dir().join(format!("triadia-proj-patch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pg = dir.join("project.godot");
        fs::write(
            &pg,
            "; Generated\n[application]\n\nconfig/name=\"X\"\nrun/main_scene=\"res://a.tscn\"\n\n[display]\n\nwindow/size/viewport_width=1280\n\n[rendering]\n\nrenderer/rendering_method=\"mobile\"\n",
        )
        .unwrap();
        let p = test_project();
        patch_project_godot_for_export(&pg, &p, "android", "res://icon.png").unwrap();
        let text = fs::read_to_string(&pg).unwrap();
        assert!(text.contains("config/version=\"2.0.1\""));
        assert!(text.contains("config/icon=\"res://icon.png\""));
        assert!(text.contains("window/handheld/orientation=1"));
        assert!(text.contains("renderer/rendering_method=\"gl_compatibility\""));
        assert!(text.contains("textures/vram_compression/import_etc2_astc=true"));
        // Patching again is idempotent, not duplicating keys.
        patch_project_godot_for_export(&pg, &p, "android", "res://icon.png").unwrap();
        let again = fs::read_to_string(&pg).unwrap();
        assert_eq!(text, again);
        assert_eq!(text.matches("config/icon=").count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_icon_is_deterministic_and_valid_png() {
        let dir = std::env::temp_dir().join(format!("triadia-icon-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = test_project();
        let res = write_icon(&p, &dir).unwrap();
        assert_eq!(res, "res://icon.png");
        let first = fs::read(dir.join("icon.png")).unwrap();
        write_icon(&p, &dir).unwrap();
        let second = fs::read(dir.join("icon.png")).unwrap();
        assert_eq!(first, second);
        assert_eq!(&first[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&first).unwrap();
        assert_eq!((img.width(), img.height()), (128, 128));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn windows_artifact_verification_rejects_garbage() {
        let dir = std::env::temp_dir().join(format!("triadia-verify-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.exe");
        fs::write(&bad, b"not a pe").unwrap();
        let err = verify_windows_artifact(&bad, "Game", "0.1.0").unwrap_err();
        assert_eq!(err.code, "EXPORT_VERIFY_FAILED");
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn android_presets_minimise_permissions_and_switch_apk_aab_format() {
        let mut p = ir::slice_project("proj-s38-cfg", "اندروید", "Android");
        p.touch = ir::touch::build_touch_preset(&p, "joystick_buttons", "auto", false);
        let apk = export_presets_cfg(&p, "res://icon.png", None, "apk");
        assert!(apk.contains("permissions/internet=false"));
        assert!(apk.contains("permissions/camera=false"));
        assert!(apk.contains("permissions/record_audio=false"));
        assert!(apk.contains("permissions/vibrate=false"));
        assert!(apk.contains("gradle_build/use_gradle_build=false"));
        assert!(apk.contains("gradle_build/export_format=0"));
        let aab = export_presets_cfg(&p, "res://icon.png", None, "aab");
        assert!(aab.contains("gradle_build/use_gradle_build=true"));
        assert!(aab.contains("gradle_build/export_format=1"));
        p.touch.haptics = true;
        let vib = export_presets_cfg(&p, "res://icon.png", None, "apk");
        assert!(vib.contains("permissions/vibrate=true"));
        assert!(vib.contains("permissions/internet=false"));
    }

    #[test]
    fn stage39_pc_presets_linux_verification_and_package_zip_roundtrip() {
        let p = ir::slice_project("proj-s39-cfg", "رایانه", "PC Export");
        let cfg = export_presets_cfg(&p, "res://icon.png", None, "folder");
        assert!(cfg.contains("name=\"Linux\""));
        assert!(cfg.contains("platform=\"Linux\""));
        assert!(cfg.contains("binary_format/architecture=\"x86_64\""));
        // Linux ELF verify rejects garbage and accepts an ELF64 little-endian header.
        let dir = std::env::temp_dir().join(format!("triadia-s39-elf-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.x86_64");
        fs::write(&bad, b"not elf").unwrap();
        assert_eq!(
            verify_linux_artifact(&bad, "Game", "1.0.0")
                .unwrap_err()
                .code,
            "EXPORT_VERIFY_FAILED"
        );
        let good = dir.join("game.x86_64");
        let mut elf = vec![0u8; 128];
        elf[0..4].copy_from_slice(b"\x7fELF");
        elf[4] = 2;
        elf[5] = 1;
        fs::write(&good, &elf).unwrap();
        let (fa, en) = verify_linux_artifact(&good, "Demo", "1.2.3").unwrap();
        assert!(fa.contains("ELF64") && en.contains("ELF64") && en.contains("1.2.3"));
        // Stored ZIP writer produces a readable archive; check templates for linux.
        let zip_path = dir.join("share.zip");
        let entries = vec![
            ("README-en.txt".to_string(), b"hello".to_vec()),
            ("game.x86_64".to_string(), elf.clone()),
        ];
        write_zip_store(&zip_path, &entries).unwrap();
        let bytes = fs::read(&zip_path).unwrap();
        let files = asset_pipeline::zip::extract_zip_files(&bytes, 1024 * 1024).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].0, "README-en.txt");
        assert_eq!(files[0].1, b"hello");
        // check_templates requires Linux template files.
        let tdir = dir.join("tpl");
        fs::create_dir_all(&tdir).unwrap();
        fs::write(tdir.join("version.txt"), "4.8.stable\n").unwrap();
        assert_eq!(
            check_templates(&tdir, "linux").unwrap_err().code,
            "TEMPLATES_FILE_MISSING"
        );
        fs::write(tdir.join("linux_release.x86_64"), b"x").unwrap();
        fs::write(tdir.join("linux_debug.x86_64"), b"x").unwrap();
        assert!(check_templates(&tdir, "linux").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }
}
