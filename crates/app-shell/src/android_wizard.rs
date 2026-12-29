//! Stage 38: Android export wizard environment + identity + permissions +
//! signing guidance. Never returns or logs secrets.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

fn java_version(jdk: Option<&Path>) -> (Option<String>, bool) {
    let java = match jdk {
        Some(p) if p.join("bin/java").exists() => p.join("bin/java"),
        _ => PathBuf::from("java"),
    };
    let out = match Command::new(&java)
        .arg("-version")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(o) => o,
        Err(_) => return (None, false),
    };
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let first = text.lines().next().unwrap_or("").trim().to_string();
    let quoted = first.split('"').nth(1).unwrap_or("").to_string();
    let version = if !quoted.is_empty() { quoted } else { first };
    let ok = out.status.success() && version.starts_with("17");
    (
        if version.is_empty() {
            None
        } else {
            Some(version)
        },
        ok,
    )
}

fn disk_free_bytes(path: &Path) -> Option<u64> {
    let probe = if path.exists() {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    let out = Command::new("df")
        .args(["-Pk", &probe.to_string_lossy()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    let avail_kb: u64 = cols.get(3)?.parse().ok()?;
    Some(avail_kb * 1024)
}

pub fn wizard_report(project: &ir::types::Project) -> Value {
    let (sdk_opt, jdk_opt) = android_env();
    let (jdk_version, jdk_ok) = java_version(jdk_opt.as_deref());
    let jdk_item = json!({
        "id": "jdk17",
        "ok": jdk_ok,
        "detected": jdk_version,
        "expected": "JDK 17",
        "path": jdk_opt.as_ref().map(|p| p.to_string_lossy().to_string()),
        "messageFa": if jdk_ok { "JDK 17 پیدا شد." } else { "JDK 17 پیدا نشد یا نسخهٔ دیگری نصبه." },
        "messageEn": if jdk_ok { "JDK 17 was found." } else { "JDK 17 was not found or another version is installed." },
        "fixFa": "JDK 17 (مثلاً Eclipse Temurin 17) رو نصب کن و JAVA_HOME یا TRIADIA_JAVA_HOME رو تنظیم کن.",
        "fixEn": "Install JDK 17 (for example Eclipse Temurin 17) and set JAVA_HOME or TRIADIA_JAVA_HOME.",
    });
    let sdk_path = sdk_opt.as_ref();
    let platform_ok = sdk_path
        .map(|p| p.join("platforms/android-36").is_dir())
        .unwrap_or(false);
    let build_tools_dir = sdk_path.map(|p| p.join("build-tools/36.1.0"));
    let build_tools_ok = build_tools_dir
        .as_ref()
        .map(|p| p.is_dir())
        .unwrap_or(false);
    let apksigner_ok = build_tools_dir
        .as_ref()
        .map(|p| p.join("apksigner").exists() || p.join("apksigner.bat").exists())
        .unwrap_or(false);
    let sdk_ok = sdk_path.map(|p| p.exists()).unwrap_or(false)
        && platform_ok
        && build_tools_ok
        && apksigner_ok;
    let sdk_item = json!({
        "id": "sdk36",
        "ok": sdk_ok,
        "detected": sdk_path.map(|p| p.to_string_lossy().to_string()),
        "expected": "Android SDK API 36 + build-tools 36.1.0",
        "platform36": platform_ok,
        "buildTools3610": build_tools_ok,
        "apksigner": apksigner_ok,
        "messageFa": if sdk_ok { "Android SDK با API 36 و build-tools 36.1.0 آماده‌ست." } else { "Android SDK یا API 36 یا build-tools 36.1.0 کامل نیست." },
        "messageEn": if sdk_ok { "Android SDK with API 36 and build-tools 36.1.0 is ready." } else { "Android SDK, API 36 or build-tools 36.1.0 is missing/incomplete." },
        "fixFa": "با sdkmanager پلتفرم android-36 و build-tools 36.1.0 رو نصب کن یا scripts/setup-android-toolchain.sh رو اجرا کن.",
        "fixEn": "Install platforms;android-36 and build-tools;36.1.0 with sdkmanager or run scripts/setup-android-toolchain.sh.",
    });
    let templates_dir = crate::export::templates_dir();
    let templates_check = crate::export::check_templates(&templates_dir, "android");
    let templates_ok = templates_check.is_ok();
    let templates_install_dir = Some(templates_dir.clone());
    let free_bytes = disk_free_bytes(&templates_dir)
        .or_else(|| templates_dir.parent().and_then(disk_free_bytes));
    let disk_ok = free_bytes
        .map(|b| b >= ir::android::ANDROID_TEMPLATE_MIN_DISK_BYTES)
        .unwrap_or(true);
    let templates_item = json!({
        "id": "templates",
        "ok": templates_ok,
        "diskOk": disk_ok,
        "freeBytes": free_bytes,
        "requiredFreeBytes": ir::android::ANDROID_TEMPLATE_MIN_DISK_BYTES,
        "expected": "Godot 4.8.stable Android templates (hash verified at install)",
        "version": "4.8.stable",
        "messageFa": if templates_ok { "قالب‌های خروجی گودو ۴٫۸ برای اندروید نصب‌ان." } else { "قالب‌های خروجی گودو ۴٫۸ برای اندروید نصب نیستن یا نسخه‌شون نمی‌خونه." },
        "messageEn": if templates_ok { "Godot 4.8 Android export templates are installed." } else { "Godot 4.8 Android export templates are missing or mismatched." },
        "fixFa": "اسکریپت scripts/fetch-godot.sh --templates رو اجرا کن (حدود ۱٫۳ گیگابایت، با پردازش هش و ادامهٔ دانلود) و قبلش فضای دیسک رو چک کن.",
        "fixEn": "Run scripts/fetch-godot.sh --templates (about 1.3 GB, hash-checked and resumable) and check free disk space first.",
        "errorCode": templates_check.as_ref().err().map(|e| e.code.clone()),
        "errorFa": templates_check.as_ref().err().map(|e| e.message_fa.clone()),
        "errorEn": templates_check.as_ref().err().map(|e| e.message_en.clone()),
        "installDir": templates_install_dir.as_ref().map(|p| p.to_string_lossy().to_string()),
    });
    let pkg_raw = project.settings.export.android.package_id.clone();
    let pkg_check = ir::android::validate_package_id(&pkg_raw);
    let pkg_ok = pkg_check.is_ok();
    let version_check =
        ir::android::validate_version_name(&project.settings.export.android.version);
    let version_ok = version_check.is_ok();
    let suggested = ir::android::suggest_package_id(project);
    let identity = json!({
        "packageId": pkg_raw,
        "packageOk": pkg_ok,
        "suggestedPackageId": suggested,
        "packageMessageFa": pkg_check.as_ref().err().map(|e| e.0.clone()).unwrap_or_else(|| "شناسهٔ بسته معتبره.".into()),
        "packageMessageEn": pkg_check.as_ref().err().map(|e| e.1.clone()).unwrap_or_else(|| "Package id is valid.".into()),
        "versionName": project.settings.export.android.version,
        "versionOk": version_ok,
        "versionCode": crate::export::version_code(&project.settings.export.android.version),
        "versionMessageFa": version_check.as_ref().err().map(|e| e.0.clone()).unwrap_or_else(|| "نسخه معتبره.".into()),
        "versionMessageEn": version_check.as_ref().err().map(|e| e.1.clone()).unwrap_or_else(|| "Version is valid.".into()),
        "buildName": project.settings.export.android.name,
        "renderer": ir::android::renderer_guidance(project.settings.export.android.graphics_default),
        "projectPreset": ir::android::renderer_guidance(project.settings.preset),
    });
    let permissions = ir::android::android_permissions(project);
    let release_path = std::env::var("TRIADIA_ANDROID_KEYSTORE_RELEASE")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let release_user = std::env::var("TRIADIA_ANDROID_KEYSTORE_USER")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let release_pass = std::env::var("TRIADIA_ANDROID_KEYSTORE_PASSWORD")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let release_configured = release_path && release_user && release_pass;
    let keystore = ir::android::keystore_guidance(release_configured);
    let keystore_item = json!({
        "mode": keystore.mode,
        "releaseConfigured": release_configured,
        "releaseEnvPresent": {"path": release_path, "user": release_user, "password": release_pass},
        "backupWarningFa": keystore.backup_warning_fa,
        "backupWarningEn": keystore.backup_warning_en,
        "stepsFa": keystore.steps_fa,
        "stepsEn": keystore.steps_en,
        "notesFa": keystore.notes_fa,
        "notesEn": keystore.notes_en,
    });
    let budget = ir::profiler::analyze_profiler(project, None, None, None)
        .ok()
        .map(|r| {
            json!({
                "overall": r.overall,
                "red": r.red,
                "amber": r.amber,
                "rows": r.rows.iter().map(|row| json!({
                    "id": row.id, "status": row.status, "percent": row.percent,
                    "messageFa": row.message_fa, "messageEn": row.message_en
                })).collect::<Vec<_>>(),
            })
        });
    let checks = vec![jdk_item.clone(), sdk_item.clone(), templates_item.clone()];
    let ready_apk = jdk_ok && sdk_ok && templates_ok && pkg_ok && version_ok && disk_ok;
    let aab_available = ready_apk
        && templates_install_dir
            .as_ref()
            .map(|d| d.join("android_source.zip").exists())
            .unwrap_or(false);
    json!({
        "readyForApk": ready_apk,
        "aabAvailable": aab_available,
        "checks": checks,
        "jdk": jdk_item,
        "sdk": sdk_item,
        "templates": templates_item,
        "identity": identity,
        "permissions": permissions,
        "permissionFlags": ir::android::android_permission_flags(project),
        "keystore": keystore_item,
        "budget": budget,
        "failureCatalogue": ir::android::android_failure_catalogue(),
        "pins": {
            "godot": "4.8-stable (MIT)",
            "jdk": 17,
            "androidApi": 36,
            "buildTools": "36.1.0",
            "templatesSha256": "b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78",
        },
        "secrets": "Environment values are reported only as present/absent; no keystore path, user or password is returned.",
    })
}

/// Read-only helper used by the Android wizard error-state check and tests:
/// classify a pasted/raw export log into a plain fa/en failure entry.
pub fn classify_log(log: &str) -> Value {
    match ir::android::classify_android_failure(log) {
        Some(f) => json!({"matched": true, "failure": f}),
        None => {
            json!({"matched": false, "messageFa": "این خطا در فهرست خطاهای شناخته‌شده نبود؛ لاگ کامل رو ببین.", "messageEn": "This error is not in the known failure catalogue; read the full export log."})
        }
    }
}
