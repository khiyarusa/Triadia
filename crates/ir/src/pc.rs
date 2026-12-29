//! Stage 39: PC export target guidance, package formats, share-sheet copy and
//! save-data locations (Windows/Linux/macOS honesty).

use crate::types::Preset;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PcTargetInfo {
    pub id: String,
    pub label_fa: String,
    pub label_en: String,
    pub artifact_ext: String,
    pub available: bool,
    pub unsigned: bool,
    pub notes_fa: String,
    pub notes_en: String,
}

pub fn pc_targets() -> Vec<PcTargetInfo> {
    vec![
        PcTargetInfo {
            id: "windows".into(),
            label_fa: "ویندوز (exe.)".into(),
            label_en: "Windows (.exe)".into(),
            artifact_ext: "exe".into(),
            available: true,
            unsigned: true,
            notes_fa: "فایل اجرایی PE64 بدون امضای دیجیتال؛ ویندوز ممکنه هشدار SmartScreen نشون بده.".into(),
            notes_en: "Unsigned PE64 executable; Windows SmartScreen may warn on first launch.".into(),
        },
        PcTargetInfo {
            id: "linux".into(),
            label_fa: "لینوکس (x86_64)".into(),
            label_en: "Linux (x86_64)".into(),
            artifact_ext: "x86_64".into(),
            available: true,
            unsigned: true,
            notes_fa: "فایل اجرایی ELF64 بدون امضا؛ روی هر توزیع لینوکس x86_64 با OpenGL/Vulkan اجرا می‌شه.".into(),
            notes_en: "Unsigned ELF64 executable; runs on x86_64 Linux distros with OpenGL/Vulkan.".into(),
        },
        PcTargetInfo {
            id: "macos".into(),
            label_fa: "مک (ارزیابی‌شده)".into(),
            label_en: "macOS (evaluated)".into(),
            artifact_ext: "app".into(),
            available: false,
            unsigned: true,
            notes_fa: "خروجی مک روی این میزبان (لینوکس) پشتیبانی نمی‌شه: Gatekeeper/notarization و امضای اپل به میزبان مک با گواهی خودت نیاز داره؛ ادعای پشتیبانی نمی‌کنیم.".into(),
            notes_en: "macOS export is not supported on this Linux host: Gatekeeper/notarization and Apple signing need a macOS host with your own certificate; we do not claim support.".into(),
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PcPackageFormat {
    pub id: String,
    pub label_fa: String,
    pub label_en: String,
    pub description_fa: String,
    pub description_en: String,
}

pub fn pc_package_formats() -> Vec<PcPackageFormat> {
    vec![
        PcPackageFormat {
            id: "folder".into(),
            label_fa: "پوشهٔ خروجی".into(),
            label_en: "Output folder".into(),
            description_fa: "همهٔ فایل‌ها توی یه پوشه‌ست؛ برای اشتراک، پوشه رو ZIP کن یا گزینهٔ ZIP رو انتخاب کن.".into(),
            description_en: "Everything lives in one folder; zip it yourself or pick the ZIP option.".into(),
        },
        PcPackageFormat {
            id: "zip".into(),
            label_fa: "بستهٔ ZIP قابل اشتراک".into(),
            label_en: "Shareable ZIP archive".into(),
            description_fa: "یک فایل ZIP شامل اجرایی، بستهٔ داده، راهنمای fa/en، مجوزها و کلیدهای SHA-256 می‌سازه که راحت به دوستت می‌دی.".into(),
            description_en: "Creates one ZIP with the executable, data pack, fa/en readme, licences and SHA-256 sums you can send to a friend.".into(),
        },
    ]
}

pub fn validate_pc_package_format(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "folder" | "dir" => Some("folder"),
        "zip" | "archive" => Some("zip"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PcRendererGuidance {
    pub preset: String,
    pub recommended_renderer: String,
    pub fallback_renderer: String,
    pub reason_fa: String,
    pub reason_en: String,
}

pub fn pc_renderer_guidance(preset: Preset) -> PcRendererGuidance {
    match preset {
        Preset::Weak => PcRendererGuidance {
            preset: "weak".into(),
            recommended_renderer: "gl_compatibility".into(),
            fallback_renderer: "gl_compatibility".into(),
            reason_fa: "برای سیستم‌های ضعیف/قدیمی سبک‌ترین و سازگارترین مسیره.".into(),
            reason_en: "Lightest and most compatible path for weak/old PCs.".into(),
        },
        Preset::Balanced => PcRendererGuidance {
            preset: "balanced".into(),
            recommended_renderer: "forward_plus".into(),
            fallback_renderer: "mobile".into(),
            reason_fa: "Forward+ برای کامپیوتر معمولی خوبه؛ اگه کارت گرافیک ضعیف بود Compatibility یا Mobile انتخاب کن.".into(),
            reason_en: "Forward+ is good for normal PCs; pick Compatibility or Mobile on a weak GPU.".into(),
        },
        Preset::Ultra => PcRendererGuidance {
            preset: "ultra".into(),
            recommended_renderer: "forward_plus".into(),
            fallback_renderer: "mobile".into(),
            reason_fa: "Forward+ برای کامپیوتر قوی با سایه/افکت کامل.".into(), 
            reason_en: "Forward+ for capable PCs with full shadows/effects.".into(),
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaveLocation {
    pub os: String,
    pub path_fa: String,
    pub path_en: String,
    pub note_fa: String,
    pub note_en: String,
}

/// Godot `user://` maps per OS; saves stay under `user://saves/slot_*.json`
/// and settings under `user://triadia_settings.json` for migration safety.
pub fn save_locations(game_name: &str) -> Vec<SaveLocation> {
    let safe = game_name.trim().replace(['/', '\\'], "_");
    let safe = if safe.is_empty() {
        "Game".to_string()
    } else {
        safe
    };
    vec![
        SaveLocation {
            os: "windows".into(),
            path_fa: format!("%APPDATA%\\Godot\\app_userdata\\{safe}\\saves"),
            path_en: format!("%APPDATA%\\Godot\\app_userdata\\{safe}\\saves"),
            note_fa: "فایل‌ها به‌صورت JSON با نسخهٔ ذخیره‌سازی‌ان؛ ارتقای بازی مسیر و نام فایل‌ها رو عوض نمی‌کنه.".into(),
            note_en: "JSON files carry a save format version; game upgrades keep the same folder and filenames.".into(),
        },
        SaveLocation {
            os: "linux".into(),
            path_fa: format!("~/.local/share/godot/app_userdata/{safe}/saves"),
            path_en: format!("~/.local/share/godot/app_userdata/{safe}/saves"),
            note_fa: "همین مسیر برای دسکتاپ/لپ‌تاپ لینوکسه؛ قبل از ارتقا از پوشهٔ saves نسخهٔ پشتیبان بگیر.".into(),
            note_en: "Same path on Linux desktops/laptops; back up the saves folder before upgrades.".into(),
        },
        SaveLocation {
            os: "macos".into(),
            path_fa: format!("~/Library/Application Support/Godot/app_userdata/{safe}/saves"),
            path_en: format!("~/Library/Application Support/Godot/app_userdata/{safe}/saves"),
            note_fa: "مسیر استاندارد مک؛ خروجی مک فقط روی میزبان مک با امضا/notarization ساخته می‌شه.".into(),
            note_en: "Standard macOS path; macOS builds require a macOS host with signing/notarization.".into(),
        },
    ]
}

pub fn share_sheet_fa(
    build_name: &str,
    version: &str,
    target: &str,
    package: &str,
    files: &[(String, u64, String)],
) -> String {
    let mut s = format!("— برگهٔ اشتراک بازی «{build_name}» نسخهٔ {version} ({target}) —\n\n");
    if package == "zip" {
        s.push_str("چه چیزی برای دوستت بفرستی: فایل ZIP ساخته‌شده رو بفرست؛ همه‌چیز (اجرایی، داده، راهنما، مجوزها و هش‌ها) داخلشه.\n\n");
    } else {
        s.push_str("چه چیزی برای دوستت بفرستی: کل پوشهٔ خروجی رو ZIP کن و بفرست؛ تک‌تک فایل‌های اجرایی و داده لازم‌ان.\n\n");
    }
    s.push_str("فایل‌ها، حجم و SHA-256:\n");
    for (name, bytes, sha) in files {
        s.push_str(&format!("- {name} — {bytes} بایت — sha256 {sha}\n"));
    }
    s.push_str("\nاین نسخهٔ رایانه امضای دیجیتال نداره؛ ویندوز ممکنه هشدار SmartScreen بده و لینوکس باید مجوز اجرا (chmod +x) داشته باشه. فایل‌های ذخیرهٔ بازی در پوشهٔ user://saves هر سیستم (راهنما در README-fa.txt) نگه داشته می‌شن.\n");
    s
}

pub fn share_sheet_en(
    build_name: &str,
    version: &str,
    target: &str,
    package: &str,
    files: &[(String, u64, String)],
) -> String {
    let mut s = format!("— Share sheet for \"{build_name}\" version {version} ({target}) —\n\n");
    if package == "zip" {
        s.push_str("What to send a friend: send the generated ZIP archive; it contains the executable, data, readmes, licences and checksums.\n\n");
    } else {
        s.push_str("What to send a friend: zip the whole output folder and send it; every executable and data file is required.\n\n");
    }
    s.push_str("Files, sizes and SHA-256:\n");
    for (name, bytes, sha) in files {
        s.push_str(&format!("- {name} — {bytes} bytes — sha256 {sha}\n"));
    }
    s.push_str("\nThis PC build is not digitally signed; Windows may show a SmartScreen warning and Linux needs the executable bit (chmod +x). Save files live under user://saves on each OS (paths in README-en.txt).\n");
    s
}
