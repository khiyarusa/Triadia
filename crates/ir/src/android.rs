//! Stage 38: Android export wizard helpers — package identity validation,
//! permission minimisation, renderer guidance per preset, keystore guidance
//! and plain-language failure catalogue.

use crate::types::{Preset, Project};
use serde::{Deserialize, Serialize};

pub const ANDROID_MIN_SDK: u32 = 24;
pub const ANDROID_TARGET_SDK: u32 = 36;
pub const ANDROID_BUILD_TOOLS: &str = "36.1.0";
pub const ANDROID_EFFECTIVE_JDK: u32 = 17;
pub const ANDROID_TEMPLATES_DIR: &str = "4.8.stable";
pub const ANDROID_TEMPLATE_MIN_DISK_BYTES: u64 = 1_450_000_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AndroidPermission {
    pub id: String,
    /// Godot export preset option key under permissions/
    pub option_key: String,
    pub reason_fa: String,
    pub reason_en: String,
    pub feature: String,
}

/// Permissions required by the project's actual exported features. The
/// exported game makes no network calls, so INTERNET is never requested.
pub fn android_permissions(project: &Project) -> Vec<AndroidPermission> {
    let mut out = Vec::new();
    if project.touch.haptics {
        out.push(AndroidPermission {
            id: "android.permission.VIBRATE".into(),
            option_key: "vibrate".into(),
            reason_fa: "لرزش لمسی برای کنترل‌های مرحلهٔ ۳۶ فعاله.".into(),
            reason_en: "Touch haptics from stage 36 are enabled.".into(),
            feature: "touch.haptics".into(),
        });
    }
    out
}

pub fn android_permission_flags(project: &Project) -> std::collections::BTreeMap<String, bool> {
    let mut flags = std::collections::BTreeMap::new();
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
        flags.insert(key.to_string(), false);
    }
    for p in android_permissions(project) {
        flags.insert(p.option_key, true);
    }
    flags
}

fn is_java_keyword(seg: &str) -> bool {
    matches!(
        seg,
        "abstract"
            | "assert"
            | "boolean"
            | "break"
            | "byte"
            | "case"
            | "catch"
            | "char"
            | "class"
            | "const"
            | "continue"
            | "default"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "extends"
            | "final"
            | "finally"
            | "float"
            | "for"
            | "goto"
            | "if"
            | "implements"
            | "import"
            | "instanceof"
            | "int"
            | "interface"
            | "long"
            | "native"
            | "new"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "return"
            | "short"
            | "static"
            | "strictfp"
            | "super"
            | "switch"
            | "synchronized"
            | "this"
            | "throw"
            | "throws"
            | "transient"
            | "try"
            | "void"
            | "volatile"
            | "while"
    )
}

/// Validate an Android application id (Java package): at least two dot
/// segments, each starting with a letter and containing only lowercase
/// letters/digits/underscore, no Java keywords.
pub fn validate_package_id(raw: &str) -> Result<String, (String, String)> {
    let id = raw.trim();
    let err = |reason_fa: String, reason_en: String| (reason_fa, reason_en);
    if id.is_empty() {
        return Err(err(
            "شناسهٔ بسته خالیه؛ مثل com.triadia.mygame وارد کن.".into(),
            "Package id is empty; enter something like com.triadia.mygame.".into(),
        ));
    }
    if id.len() > 120 {
        return Err(err(
            "شناسهٔ بسته خیلی بلنده.".into(),
            "Package id is too long.".into(),
        ));
    }
    let parts: Vec<&str> = id.split('.').collect();
    if parts.len() < 2 {
        return Err(err(
            "شناسهٔ بسته باید حداقل دو بخش با نقطه داشته باشه (مثل com.triadia.game).".into(),
            "Package id needs at least two dot-separated segments (e.g. com.triadia.game).".into(),
        ));
    }
    for seg in &parts {
        if seg.is_empty() {
            return Err(err(
                "بین دو نقطهٔ شناسهٔ بسته بخش خالی هست.".into(),
                "Package id contains an empty segment.".into(),
            ));
        }
        if seg
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(true)
        {
            return Err(err(
                format!("بخش «{seg}» باید با حرف شروع بشه."),
                format!("Segment \"{seg}\" must start with a letter."),
            ));
        }
        if !seg
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(err(
                format!("بخش «{seg}» فقط حروف کوچک انگلیسی، عدد و _ قبول می‌کنه."),
                format!("Segment \"{seg}\" may only contain lowercase letters, digits and _."),
            ));
        }
        if is_java_keyword(seg) {
            return Err(err(
                format!("بخش «{seg}» کلمهٔ رزروشدهٔ جاواست."),
                format!("Segment \"{seg}\" is a reserved Java keyword."),
            ));
        }
    }
    Ok(id.to_string())
}

fn slug_ascii(s: &str) -> String {
    let mut out = String::new();
    let mut last_underscore = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_underscore = false;
        } else if !last_underscore && !out.is_empty() {
            out.push('_');
            last_underscore = true;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "game".into()
    } else if trimmed.chars().next().unwrap().is_ascii_digit() {
        format!("g_{trimmed}")
    } else {
        trimmed
    }
}

/// Suggest a valid unique package id from the project's English name and
/// creator corner name.
pub fn suggest_package_id(project: &Project) -> String {
    let creator = project
        .meta
        .creator_corner
        .get("name")
        .map(|s| slug_ascii(s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "triadia".into());
    let name = if !project.name_en.trim().is_empty() {
        project.name_en.trim()
    } else {
        project.name_fa.trim()
    };
    let game = slug_ascii(name);
    let candidate = format!("com.{creator}.{game}");
    validate_package_id(&candidate).unwrap_or_else(|_| format!("com.triadia.{}", slug_ascii(name)))
}

pub fn validate_version_name(raw: &str) -> Result<String, (String, String)> {
    let v = raw.trim();
    if v.is_empty() || v.len() > 40 {
        return Err((
            "نسخه باید ۱ تا ۴۰ کاراکتر باشه (مثل 1.0.0).".into(),
            "Version must be 1–40 characters (for example 1.0.0).".into(),
        ));
    }
    if !v
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
    {
        return Err((
            "نسخه فقط عدد، حرف انگلیسی، نقطه، خط تیره و زیرخط قبول می‌کنه.".into(),
            "Version may only contain digits, Latin letters, dots, dashes and underscores.".into(),
        ));
    }
    if !v
        .chars()
        .next()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false)
    {
        return Err((
            "نسخه باید با عدد شروع بشه.".into(),
            "Version must start with a digit.".into(),
        ));
    }
    Ok(v.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RendererGuidance {
    pub preset: String,
    pub renderer_method: String,
    pub renderer_label: String,
    pub reason_fa: String,
    pub reason_en: String,
    pub weak_safe: bool,
}

pub fn renderer_guidance(preset: Preset) -> RendererGuidance {
    match preset {
        Preset::Weak => RendererGuidance {
            preset: "weak".into(),
            renderer_method: "gl_compatibility".into(),
            renderer_label: "Compatibility (OpenGL ES 3)".into(),
            reason_fa: "برای گوشی‌های ضعیف و قدیمی سبک‌ترین مسیره و کمترین حافظه رو می‌گیره.".into(),
            reason_en: "Lightest path for weak/old phones and the lowest memory use.".into(),
            weak_safe: true,
        },
        Preset::Balanced => RendererGuidance {
            preset: "balanced".into(),
            renderer_method: "mobile".into(),
            renderer_label: "Mobile (Vulkan)".into(),
            reason_fa: "تعادل خوب بین کیفیت و سرعت روی گوشی‌های میان‌رده.".into(),
            reason_en: "Good balance of quality and speed on mid-range phones.".into(),
            weak_safe: true,
        },
        Preset::Ultra => RendererGuidance {
            preset: "ultra".into(),
            renderer_method: "forward_plus".into(),
            renderer_label: "Forward+ (Vulkan)".into(),
            reason_fa: "برای گوشی‌های قوی و کامپیوتر؛ روی گوشی ضعیف سنگین می‌شه.".into(),
            reason_en: "For flagship phones and desktop; heavy on weak phones.".into(),
            weak_safe: false,
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KeystoreGuide {
    pub release_configured: bool,
    pub mode: String,
    pub backup_warning_fa: String,
    pub backup_warning_en: String,
    pub steps_fa: Vec<String>,
    pub steps_en: Vec<String>,
    pub notes_fa: Vec<String>,
    pub notes_en: Vec<String>,
}

pub fn keystore_guidance(release_configured: bool) -> KeystoreGuide {
    let mut steps_fa = vec![
        "برای تست محلی، برنامه خودش یه کلید دیباگ/تست می‌سازه و APK رو «TEST-SIGNED» علامت می‌زنه؛ این کلید برای انتشار در فروشگاه کافی نیست.".into(),
        "برای انتشار واقعی، با keytool روی کامپیوتر خودت یه keystore بساز (مثلاً: keytool -genkeypair -v -keystore amin-release.jks -alias release -keyalg RSA -keysize 2048 -validity 10000).".into(),
        "مسیر فایل keystore، نام کاربری و رمزش رو فقط توی متغیرهای محیطی خودت بذار: TRIADIA_ANDROID_KEYSTORE_RELEASE، TRIADIA_ANDROID_KEYSTORE_USER و TRIADIA_ANDROID_KEYSTORE_PASSWORD؛ برنامه هیچ‌وقت این‌ها رو توی پروژه، لاگ یا گزارش نمی‌نویسه.".into(),
        "از فایل keystore و رمزش نسخهٔ پشتیبان امن بگیر؛ اگه گم بشه دیگه نمی‌تونی نسخه‌های جدید بازی رو برای همون بسته به‌روزرسانی کنی.".into(),
    ];
    let mut steps_en = vec![
        "For local testing the app creates its own debug/test key and marks the APK TEST-SIGNED; that key is not enough for store publishing.".into(),
        "For a real release, create your own keystore with keytool on your computer (for example: keytool -genkeypair -v -keystore amin-release.jks -alias release -keyalg RSA -keysize 2048 -validity 10000).".into(),
        "Provide the keystore path, user and password only through your own environment variables: TRIADIA_ANDROID_KEYSTORE_RELEASE, TRIADIA_ANDROID_KEYSTORE_USER and TRIADIA_ANDROID_KEYSTORE_PASSWORD; the app never writes them into the project, logs or reports.".into(),
        "Back up the keystore file and password somewhere safe; losing them means you can never update the same package id again.".into(),
    ];
    if release_configured {
        steps_fa.push("کلید انتشار از متغیرهای محیطی شناسایی شد؛ خروجی با تأیید هویت خودت امضا می‌شه و رمزها جایی نمایش داده نمی‌شن.".into());
        steps_en.push("Release key environment variables were detected; builds are signed with your identity and secrets are never displayed.".into());
    } else {
        steps_fa
            .push("الان کلید انتشار تنظیم نشده؛ خروجی‌های فعلی فقط تستی و با امضای تست هستن.".into());
        steps_en.push(
            "No release key is configured right now; current builds are test-only and test-signed."
                .into(),
        );
    }
    KeystoreGuide {
        release_configured,
        mode: if release_configured {
            "release_env".into()
        } else {
            "test_debug".into()
        },
        backup_warning_fa: "فایل keystore و رمزش رو گم نکن؛ بدونش نمی‌تونی برای همین بسته به‌روزرسانی منتشر کنی.".into(),
        backup_warning_en: "Do not lose the keystore file or its password; without them you cannot publish updates for this package.".into(),
        steps_fa,
        steps_en,
        notes_fa: vec![
            "کلید هرگز داخل پوشهٔ پروژه، خروجی بازی، لاگ یا گزارش نوشته نمی‌شه.".into(),
            "خروجی APK پیش‌فرض قابل نصبه؛ AAB فقط برای آپلود در فروشگاه‌هاست و مستقیم نصب نمی‌شه.".into(),
        ],
        notes_en: vec![
            "The key is never written into the project folder, exported game, logs or reports.".into(),
            "The default APK is installable; AAB is for store upload only and cannot be installed directly.".into(),
        ],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AndroidFailure {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub fix_fa: String,
    pub fix_en: String,
}

pub fn android_failure_catalogue() -> Vec<AndroidFailure> {
    vec![
        AndroidFailure {
            code: "JDK_MISSING_OR_WRONG".into(),
            title_fa: "JDK 17 پیدا نشد یا نسخه‌اش درست نیست".into(),
            title_en: "JDK 17 is missing or the wrong version".into(),
            fix_fa: "JDK 17 (مثلاً Eclipse Temurin 17) رو نصب کن یا مسیر JAVA_HOME / TRIADIA_ANDROID_JAVA_HOME رو درست کن.".into(),
            fix_en: "Install JDK 17 (for example Eclipse Temurin 17) or fix JAVA_HOME / TRIADIA_ANDROID_JAVA_HOME.".into(),
        },
        AndroidFailure {
            code: "ANDROID_SDK_MISSING".into(),
            title_fa: "Android SDK یا پلتفرم API 36 نصب نیست".into(),
            title_en: "Android SDK or API 36 platform is missing".into(),
            fix_fa: "با sdkmanager پلتفرم android-36 و build-tools 36.1.0 رو نصب کن یا scripts/setup-android-toolchain.sh رو اجرا کن.".into(),
            fix_en: "Install platforms;android-36 and build-tools;36.1.0 with sdkmanager or run scripts/setup-android-toolchain.sh.".into(),
        },
        AndroidFailure {
            code: "ANDROID_BUILD_TOOLS_MISSING".into(),
            title_fa: "Android build-tools 36.1.0 یا apksigner پیدا نشد".into(),
            title_en: "Android build-tools 36.1.0 or apksigner is missing".into(),
            fix_fa: "build-tools;36.1.0 رو با sdkmanager نصب کن و مطمئن شو apksigner داخلش هست.".into(),
            fix_en: "Install build-tools;36.1.0 with sdkmanager and make sure apksigner is inside it.".into(),
        },
        AndroidFailure {
            code: "KEYSTORE_FAILED".into(),
            title_fa: "ساخت یا خواندن کلید امضا ناموفق بود".into(),
            title_en: "Signing key creation or signing failed".into(),
            fix_fa: "مطمئن شو JDK 17 نصب است و رمز/نام کاربری keystore درست وارد شده؛ رمزها را در لاگ ننویس.".into(),
            fix_en: "Make sure JDK 17 is installed and the keystore user/password are correct; never print secrets in logs.".into(),
        },
        AndroidFailure {
            code: "GRADLE_BUILD_FAILED".into(),
            title_fa: "ساخت Gradle برای AAB ناموفق بود".into(),
            title_en: "Gradle build for AAB failed".into(),
            fix_fa: "برای AAB باید قالب Android build template نصب باشه و JDK 17/SDK 36 کامل باشن؛ اول APK رو تست کن.".into(),
            fix_en: "AAB needs the Android build template installed with complete JDK 17/SDK 36; test the APK path first.".into(),
        },
        AndroidFailure {
            code: "TEMPLATE_MISMATCH".into(),
            title_fa: "قالب خروجی گودو با نسخهٔ ۴٫۸٫stable نمی‌خونه".into(),
            title_en: "Godot export templates do not match 4.8.stable".into(),
            fix_fa: "قالب‌های رسمی Godot 4.8-stable رو نصب کن؛ برنامه هش و نسخه رو دوباره چک می‌کنه.".into(),
            fix_en: "Install the official Godot 4.8-stable export templates; Triadia re-checks the hash and version.".into(),
        },
        AndroidFailure {
            code: "PACKAGE_ID_INVALID".into(),
            title_fa: "شناسهٔ بستهٔ اندروید نامعتبره".into(),
            title_en: "Android package id is invalid".into(),
            fix_fa: "یه شناسه مثل com.triadia.mygame با حروف کوچک انگلیسی و حداقل دو بخش انتخاب کن.".into(),
            fix_en: "Pick an id like com.triadia.mygame with lowercase Latin letters and at least two segments.".into(),
        },
        AndroidFailure {
            code: "APK_VERIFY_FAILED".into(),
            title_fa: "بررسی امضا یا ساختار APK ناموفق بود".into(),
            title_en: "APK signature or structure verification failed".into(),
            fix_fa: "خروجی رو با apksigner دوباره بررسی کن و کلید امضا رو چک کن؛ فایل ناقص رو حذف و دوباره Export کن.".into(),
            fix_en: "Re-check with apksigner and check the signing key; delete the incomplete artifact and export again.".into(),
        },
        AndroidFailure {
            code: "DISK_SPACE_LOW".into(),
            title_fa: "فضای دیسک برای قالب‌های خروجی کافی نیست".into(),
            title_en: "Not enough disk space for export templates".into(),
            fix_fa: "حداقل ۱٫۵ گیگابایت فضای خالی برای قالب‌های گودو آزاد کن.".into(),
            fix_en: "Free at least 1.5 GB for the Godot export templates.".into(),
        },
    ]
}

/// Map a raw export log fragment to a plain fa/en failure entry.
pub fn classify_android_failure(log: &str) -> Option<AndroidFailure> {
    let text = log.to_ascii_lowercase();
    let catalogue = android_failure_catalogue();
    let find = |code: &str| catalogue.iter().find(|e| e.code == code).cloned();
    if text.contains("java_home")
        || text.contains("jdk")
        || text.contains("keytool: not found")
        || text.contains("java: not found")
    {
        return find("JDK_MISSING_OR_WRONG");
    }
    if text.contains("apksigner") && (text.contains("not found") || text.contains("missing")) {
        return find("ANDROID_BUILD_TOOLS_MISSING");
    }
    if text.contains("build-tools") || text.contains("build_tools") {
        return find("ANDROID_BUILD_TOOLS_MISSING");
    }
    if text.contains("android sdk")
        || text.contains("android-36")
        || text.contains("sdkmanager")
        || text.contains("platforms/android")
    {
        return find("ANDROID_SDK_MISSING");
    }
    if text.contains("keystore")
        || text.contains("store password")
        || text.contains("key password")
        || text.contains("alias")
    {
        return find("KEYSTORE_FAILED");
    }
    if text.contains("gradle") || text.contains("bundle") || text.contains(".aab") {
        return find("GRADLE_BUILD_FAILED");
    }
    if text.contains("template") {
        return find("TEMPLATE_MISMATCH");
    }
    if text.contains("package")
        && (text.contains("invalid")
            || text.contains("unique_name")
            || text.contains("unique name"))
    {
        return find("PACKAGE_ID_INVALID");
    }
    if text.contains("signature")
        || text.contains("apksigner")
        || text.contains("verify")
        || text.contains("zip")
    {
        return find("APK_VERIFY_FAILED");
    }
    if text.contains("no space") || text.contains("disk full") || text.contains("not enough space")
    {
        return find("DISK_SPACE_LOW");
    }
    None
}
