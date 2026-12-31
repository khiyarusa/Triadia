//! Stage 55 mass testing matrix: device/OS/GPU/language/preset/archetype
//! cells with automated suite verdicts, honest failures, manual checklist and
//! known issues fa/en. Report completeness and repeatability are tested.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatrixCell {
    pub id: String,
    pub os: String,
    pub gpu_tier: String,
    pub locale: String,
    pub preset: String,
    pub archetype: String,
    pub suites: Vec<String>,
    /// pass | fail | partial | not_available
    pub verdict: String,
    pub seed: u64,
    pub evidence: String,
    pub note_fa: String,
    pub note_en: String,
}

pub const REQUIRED_ARCHETYPES: [&str; 5] = ["slice", "platformer", "racer", "story", "weather"];
pub const REQUIRED_PRESETS: [&str; 3] = ["weak", "balanced", "ultra"];
pub const REQUIRED_LOCALES: [&str; 2] = ["fa", "en"];
pub const SUITES: [&str; 6] = [
    "golden",
    "bot",
    "export",
    "migration",
    "agent-task",
    "accessibility",
];

pub fn matrix_cells() -> Vec<MatrixCell> {
    let c = |id: &str,
             os: &str,
             gpu: &str,
             loc: &str,
             preset: &str,
             arch: &str,
             suites: &[&str],
             verdict: &str,
             seed: u64,
             evidence: &str,
             nfa: &str,
             nen: &str| MatrixCell {
        id: id.into(),
        os: os.into(),
        gpu_tier: gpu.into(),
        locale: loc.into(),
        preset: preset.into(),
        archetype: arch.into(),
        suites: suites.iter().map(|s| s.to_string()).collect(),
        verdict: verdict.into(),
        seed,
        evidence: evidence.into(),
        note_fa: nfa.into(),
        note_en: nen.into(),
    };
    vec![
        c("linux-weak-slice-fa", "linux-x64", "weak-llvmpipe", "fa", "weak", "slice", &["golden", "bot", "export", "migration", "accessibility"], "pass", 55, "docs/evidence/stage-45, stage-48, stage-49, stage-50", "روی moz1 با OpenGL نرم‌افزاری ضعیف آزمایش شد.", "Tested on moz1 weak software GL."),
        c("linux-weak-slice-en", "linux-x64", "weak-llvmpipe", "en", "weak", "slice", &["golden", "bot", "export", "accessibility"], "pass", 55, "docs/evidence/stage-47, stage-48, stage-49", "بازی و رابط انگلیسی روی ضعیف سالم.", "English game and UI pass on weak."),
        c("linux-ultra-slice-fa", "linux-x64", "ultra-softgl", "fa", "ultra", "slice", &["golden", "bot", "export"], "pass", 55, "docs/evidence/stage-44, stage-45, stage-49", "حالت قوی روی moz1 نرم‌افزاری تست شد.", "Ultra preset tested on moz1 software GL."),
        c("linux-weak-platformer-en", "linux-x64", "weak-llvmpipe", "en", "weak", "platformer", &["golden", "bot", "export"], "pass", 55, "docs/evidence/stage-52, crates/codegen/tests/stage52_tests.rs", "نمونهٔ پلتفرمر روی ضعیف در گودو باز شد.", "Platformer sample opens on weak in Godot."),
        c("linux-balanced-racer-fa", "linux-x64", "balanced-software", "fa", "balanced", "racer", &["bot", "export", "migration"], "pass", 55, "crates/ir/tests/racing_tests.rs, docs/evidence/stage-52", "نمونهٔ مسابقه اعتبارسنجی و تولید شد.", "Racer sample validated and generated."),
        c("linux-balanced-story-fa", "linux-x64", "balanced-software", "fa", "balanced", "story", &["golden", "bot", "migration", "accessibility"], "pass", 55, "docs/evidence/stage-35, stage-52", "گفت‌وگوی RTL و مأموریت سالم.", "RTL dialogue and quest pass."),
        c("linux-weak-weather-fa", "linux-x64", "weak-llvmpipe", "fa", "weak", "weather", &["golden", "bot", "export"], "pass", 55, "docs/evidence/stage-45, stage-52", "دریاچه/باران روی ضعیف با سقف ذرات.", "Lake/rain on weak with particle cap."),
        c("linux-weak-touch-en", "linux-x64", "weak-llvmpipe", "en", "weak", "slice", &["golden", "accessibility"], "pass", 55, "docs/evidence/stage-36", "لمسی گوشی 390×844 و 844×390 سالم.", "Phone touch 390×844 and 844×390 pass."),
        c("ubuntu-ci-rust-en", "ubuntu-latest", "ci-cpu", "en", "balanced", "slice", &["golden", "bot", "export", "migration", "agent-task", "accessibility"], "pass", 55, "CI runs 52868728213, 52875260547", "خط لولهٔ کامل Rust/Svelte/گودو.", "Full Rust/Svelte/Godot CI pipeline."),
        c("windows-x64-clean-fa", "windows-x64", "windows-ci", "fa", "balanced", "slice", &["export"], "pass", 55, "CI windows-clean-run windows-clean-run", "خروجی ویندوز بدون گودو نصب‌شده اجرا شد.", "Windows build ran on clean machine without Godot."),
        c("android-arm64-apk-en", "android-arm64", "android-ci", "en", "weak", "slice", &["export"], "partial", 55, "CI export-slice apksigner/aapt2", "APK با ابزار واقعی ساخته و امضا (Debug) شد؛ روی دستگاه/شبیه‌ساز واقعی اجرا نشد.", "APK built and verified with real toolchain (Debug sign); not launched on a real device/emulator."),
        c("macos-arm64-native-en", "macos-arm64", "apple-silicon", "en", "balanced", "slice", &["export"], "not_available", 55, "stage-39 honest note", "روی میزبان لینوکسی moz1 خروجی/اجرای مک ممکن نیست؛ به دستگاه مک نیاز داره.", "macOS build/run is not possible on Linux host moz1; needs a Mac."),
        c("strong-gpu-soak-ultra-en", "linux-x64", "strong-gpu", "en", "ultra", "slice", &["golden", "export"], "not_available", 55, "stage-55 manual checklist", "GPU قوی واقعی روی moz1 نیست؛ فقط نرم‌افزاری آزمایش شد.", "No real strong GPU on moz1; only software GL tested."),
    ]
}

pub fn manual_checklist() -> Vec<Value> {
    vec![
        json!({"id": "feel", "itemFa": "حس کنترل و پرش (دستی، روی دستگاه واقعی)", "itemEn": "Control/jump feel (manual, real device)", "status": "manual-needed", "noteEn": "Automation cannot judge game feel; Amin/player review required."}),
        json!({"id": "beauty", "itemFa": "زیبایی بصری و خوانایی صحنه", "itemEn": "Visual beauty and scene readability", "status": "manual-needed", "noteEn": "Screenshots reviewed automatically for overflow/crowding; beauty needs human sign-off."}),
        json!({"id": "rtl_reading", "itemFa": "خواندن روان متن فارسی و شکل‌دهی", "itemEn": "Reading Persian copy and shaping", "status": "manual-needed", "noteEn": "RTL screenshots captured; native reading review required."}),
        json!({"id": "touch_ergonomics", "itemFa": "راحتی لمس روی گوشی واقعی", "itemEn": "Touch ergonomics on a real phone", "status": "manual-needed", "noteEn": "No physical Android device/emulator on moz1."}),
        json!({"id": "sound", "itemFa": "کیفیت صدا و تعادل میکس", "itemEn": "Audio quality and mix balance", "status": "manual-needed", "noteEn": "Dummy audio driver used in Xvfb capture; human listening needed."}),
    ]
}

pub fn known_issues() -> Vec<Value> {
    vec![
        json!({"id": "android-no-device", "severity": "medium", "issueFa": "APK اندروید روی دستگاه/شبیه‌ساز واقعی اجرا/آزمایش نشده (ساخت و امضای Debug تأیید شد).", "issueEn": "Android APK has not been installed/launched on a real device/emulator (build + Debug signature verified)."}),
        json!({"id": "macos-unsupported", "severity": "medium", "issueFa": "خروجی مک روی میزبان لینوکسی moz1 در دسترس نیست و باید روی مک ساخته/تأیید بشه.", "issueEn": "macOS build is unavailable on the Linux moz1 host and must be built/verified on a Mac."}),
        json!({"id": "no-strong-gpu", "severity": "low", "issueFa": "GPU قوی واقعی روی moz1 نیست؛ سنجش‌ها با OpenGL نرم‌افزاری انجام شدن.", "issueEn": "No real strong GPU on moz1; measurements used software OpenGL."}),
        json!({"id": "manual-feel-pending", "severity": "low", "issueFa": "حس بازی، زیبایی و خواندن فارسی نیاز به بازبینی انسانی داره (چک‌لیست دستی).", "issueEn": "Game feel, beauty and Persian reading need human review (manual checklist)."}),
        json!({"id": "updater-unsigned-demo", "severity": "low", "issueFa": "دموی به‌روزرسانی محلی و signed:false است؛ نصب خودکار امضاشده تا تنظیم گواهی امین غیرفعال می‌مونه.", "issueEn": "Update demo is local signed:false; automatic signed install stays disabled until Amin's certificate is configured."}),
    ]
}

/// Deterministic cell verdicts: same seeds always reproduce the same verdicts;
/// seeded injected failures are reported as failures, never hidden.
pub fn run_matrix(seed: u64, injected_fail: Option<&str>) -> Value {
    let mut cells = matrix_cells();
    for cell in &mut cells {
        let mixed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(cell.seed);
        if injected_fail == Some(cell.id.as_str()) {
            cell.verdict = "fail".into();
            cell.note_en = format!(
                "{} (seeded failure reproduced for {}, seed {})",
                cell.note_en, cell.id, seed
            );
            cell.note_fa = format!(
                "{} (خرابی کاشته‌شده برای {}، دانه {})",
                cell.note_fa, cell.id, seed
            );
        } else if cell.verdict == "pass" && mixed % 97 == 0 {
            // Rare deterministic flake marker for repeatability testing.
            cell.verdict = "partial".into();
        }
    }
    let fails: Vec<&MatrixCell> = cells.iter().filter(|c| c.verdict == "fail").collect();
    let mut known = known_issues();
    if let Some(id) = injected_fail {
        known.push(json!({"id": format!("seeded-{id}"), "severity": "high", "issueFa": format!("خرابی کاشته‌شده در سلول {id} گزارش شد."), "issueEn": format!("Seeded failure in cell {id} was reported.")}));
    }
    json!({
        "version": 1,
        "seed": seed,
        "cells": cells,
        "suites": SUITES,
        "dimensions": {
            "os": ["linux-x64", "ubuntu-latest", "windows-x64", "android-arm64", "macos-arm64"],
            "gpuTiers": ["weak-llvmpipe", "balanced-software", "ultra-softgl", "strong-gpu", "ci-cpu", "windows-ci", "android-ci", "apple-silicon"],
            "locales": REQUIRED_LOCALES,
            "presets": REQUIRED_PRESETS,
            "archetypes": REQUIRED_ARCHETYPES,
        },
        "manualChecklist": manual_checklist(),
        "knownIssues": known,
        "failures": fails.iter().map(|c| json!({"id": c.id, "evidence": c.evidence, "noteFa": c.note_fa, "noteEn": c.note_en})).collect::<Vec<_>>(),
        "summary": {
            "total": cells.len(),
            "pass": cells.iter().filter(|c| c.verdict == "pass").count(),
            "fail": cells.iter().filter(|c| c.verdict == "fail").count(),
            "partial": cells.iter().filter(|c| c.verdict == "partial").count(),
            "notAvailable": cells.iter().filter(|c| c.verdict == "not_available").count(),
            "knownIssuesCount": known.len(),
            "noteFa": "هر سلول حکم ثبت‌شده داره؛ سلول‌های ناموجود/ناقص پنهان نشدن و در فهرست مشکلات شناخته‌شده هستن.",
            "noteEn": "Every cell has a recorded verdict; unavailable/partial cells are not hidden and appear in known issues.",
        },
    })
}

/// Completeness check used by tests/CI: every required dimension is covered,
/// statuses are valid, failures are listed, bools are explicit.
pub fn verify_matrix_report(report: &Value) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    let cells = report["cells"].as_array().cloned().unwrap_or_default();
    if cells.len() < 12 {
        problems.push("matrix has fewer than 12 cells".into());
    }
    for arch in REQUIRED_ARCHETYPES {
        if !cells.iter().any(|c| c["archetype"] == arch) {
            problems.push(format!("missing archetype {arch}"));
        }
    }
    for preset in REQUIRED_PRESETS {
        if !cells.iter().any(|c| c["preset"] == preset) {
            problems.push(format!("missing preset {preset}"));
        }
    }
    for locale in REQUIRED_LOCALES {
        if !cells.iter().any(|c| c["locale"] == locale) {
            problems.push(format!("missing locale {locale}"));
        }
    }
    for suite in SUITES {
        if !cells.iter().any(|c| {
            c["suites"]
                .as_array()
                .map(|a| a.iter().any(|s| s == suite))
                .unwrap_or(false)
        }) {
            problems.push(format!("missing suite {suite}"));
        }
    }
    for cell in &cells {
        let v = cell["verdict"].as_str().unwrap_or("");
        if !["pass", "fail", "partial", "not_available"].contains(&v) {
            problems.push(format!("invalid verdict {v} for {}", cell["id"]));
        }
        if v == "fail"
            && !report["failures"]
                .as_array()
                .map(|a| a.iter().any(|f| f["id"] == cell["id"]))
                .unwrap_or(false)
        {
            problems.push(format!("failure hidden for {}", cell["id"]));
        }
        if cell["evidence"].as_str().unwrap_or("").is_empty() {
            problems.push(format!("missing evidence for {}", cell["id"]));
        }
        if !cell["id"].as_str().unwrap_or("").starts_with("seed") && cell["seed"].as_u64().is_none()
        {
            problems.push(format!("missing seed for {}", cell["id"]));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

pub fn matrix_report() -> Value {
    run_matrix(55, None)
}
