//! Stage 48 accessibility: maker UI contrast/scaling/focus, game subtitle and
//! colour-filter options, per-profile remapping, flash-rate guard, subtitle
//! coverage and a checker with seeded-violation detection.

use crate::types::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const A11Y_COLOR_FILTERS: [&str; 4] = ["off", "deuteranopia", "protanopia", "tritanopia"];
pub const SUBTITLE_SIZES: [&str; 3] = ["small", "medium", "large"];
pub const MAX_FLASH_HZ: f64 = 3.0;
pub const MIN_CONTRAST_NORMAL: f64 = 4.5;
pub const MIN_FONT_PX: f64 = 11.0;

fn default_one() -> f64 {
    1.0
}
fn default_true() -> bool {
    true
}
fn default_bg() -> String {
    "#111820".into()
}
fn default_text() -> String {
    "#eef4fb".into()
}
fn default_accent() -> String {
    "#4f9be8".into()
}
fn default_sub_size() -> String {
    "medium".into()
}
fn default_sub_bg() -> f64 {
    0.65
}
fn default_filter() -> String {
    "off".into()
}
fn default_flash_hz() -> f64 {
    3.0
}
fn default_flash_cap() -> f64 {
    0.6
}
fn default_font_px() -> f64 {
    14.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleCue {
    pub id: String,
    /// sfx | dialogue | cue
    #[serde(default = "default_cue_kind")]
    pub kind: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub text_fa: String,
    #[serde(default)]
    pub text_en: String,
}

fn default_cue_kind() -> String {
    "sfx".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccessibilityConfig {
    // Maker UI accessibility
    #[serde(default = "default_one")]
    pub ui_scale: f64,
    #[serde(default)]
    pub high_contrast: bool,
    #[serde(default = "default_true")]
    pub focus_ring: bool,
    #[serde(default = "default_font_px")]
    pub min_font_px: f64,
    #[serde(default = "default_bg")]
    pub ui_background: String,
    #[serde(default = "default_text")]
    pub ui_text: String,
    #[serde(default = "default_accent")]
    pub ui_accent: String,
    // Exported game options
    #[serde(default = "default_true")]
    pub subtitles: bool,
    #[serde(default = "default_sub_size")]
    pub subtitle_size: String,
    #[serde(default = "default_sub_bg")]
    pub subtitle_background: f64,
    #[serde(default = "default_true")]
    pub speaker_names: bool,
    #[serde(default = "default_filter")]
    pub color_filter: String,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default = "default_flash_hz")]
    pub flash_rate_hz: f64,
    #[serde(default = "default_flash_cap")]
    pub flash_intensity_cap: f64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyboard_remaps: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub touch_alternatives: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtitle_cues: Vec<SubtitleCue>,
}

impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self {
            ui_scale: default_one(),
            high_contrast: false,
            focus_ring: true,
            min_font_px: default_font_px(),
            ui_background: default_bg(),
            ui_text: default_text(),
            ui_accent: default_accent(),
            subtitles: true,
            subtitle_size: default_sub_size(),
            subtitle_background: default_sub_bg(),
            speaker_names: true,
            color_filter: default_filter(),
            reduce_motion: false,
            flash_rate_hz: default_flash_hz(),
            flash_intensity_cap: default_flash_cap(),
            keyboard_remaps: BTreeMap::new(),
            touch_alternatives: BTreeMap::new(),
            subtitle_cues: Vec::new(),
        }
    }
}

impl AccessibilityConfig {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct A11yIssue {
    pub code: String,
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
}

fn issue(code: &str, severity: &str, fa: &str, en: &str) -> A11yIssue {
    A11yIssue {
        code: code.into(),
        severity: severity.into(),
        message_fa: fa.into(),
        message_en: en.into(),
    }
}

pub fn default_subtitle_cues() -> Vec<SubtitleCue> {
    vec![
        SubtitleCue {
            id: "cue-rain".into(),
            kind: "sfx".into(),
            key: "rain".into(),
            text_fa: "[باران می‌بارد]".into(),
            text_en: "[Rain falls]".into(),
        },
        SubtitleCue {
            id: "cue-wind".into(),
            kind: "sfx".into(),
            key: "wind".into(),
            text_fa: "[باد می‌پیچد]".into(),
            text_en: "[Wind blows]".into(),
        },
        SubtitleCue {
            id: "cue-thunder".into(),
            kind: "sfx".into(),
            key: "lightning".into(),
            text_fa: "[رعد و برق]".into(),
            text_en: "[Thunder and lightning]".into(),
        },
        SubtitleCue {
            id: "cue-win".into(),
            kind: "sfx".into(),
            key: "win".into(),
            text_fa: "[صدای پیروزی]".into(),
            text_en: "[Victory sound]".into(),
        },
        SubtitleCue {
            id: "cue-jump".into(),
            kind: "sfx".into(),
            key: "jump".into(),
            text_fa: "[پرش]".into(),
            text_en: "[Jump]".into(),
        },
    ]
}

pub fn accessibility_presets() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    AccessibilityConfig,
)> {
    let base = AccessibilityConfig {
        subtitle_cues: default_subtitle_cues(),
        ..AccessibilityConfig::default()
    };
    vec![
        (
            "standard",
            "استاندارد",
            "Standard",
            "زیرنویس روشن، بدون فیلتر رنگ و سقف آذرخش ۳ بار در ثانیه.",
            "Subtitles on, no colour filter and lightning capped at 3 flashes per second.",
            base.clone(),
        ),
        (
            "photosensitive",
            "حساس به نور چشمک‌زن",
            "Photosensitivity safe",
            "کاهش حرکت و سقف آذرخش ۱ بار در ثانیه با شدت کمتر.",
            "Reduced motion and flash rate capped at 1 per second with lower intensity.",
            AccessibilityConfig {
                reduce_motion: true,
                flash_rate_hz: 1.0,
                flash_intensity_cap: 0.25,
                ..base.clone()
            },
        ),
        (
            "low_vision",
            "متن درشت و کنتراست بالا",
            "Large text and high contrast",
            "بزرگ‌نمایی رابط ۱٫۳۵ برابر، متن زیرنویس درشت و رنگ‌های پرکنتراست.",
            "Maker UI scaled 1.35×, large subtitles and high-contrast colours.",
            AccessibilityConfig {
                ui_scale: 1.35,
                high_contrast: true,
                min_font_px: 16.0,
                subtitle_size: "large".into(),
                subtitle_background: 0.9,
                ui_background: "#000000".into(),
                ui_text: "#ffffff".into(),
                ui_accent: "#ffd84d".into(),
                ..base.clone()
            },
        ),
        (
            "colorblind_deutan",
            "کوررنگی سبز-قرمز",
            "Deuteranopia filter",
            "فیلتر رنگ برای تشخیص بهتر سبز و قرمز در صحنه و بازی.",
            "Colour filter that separates greens and reds better in the scene and game.",
            AccessibilityConfig {
                color_filter: "deuteranopia".into(),
                ..base.clone()
            },
        ),
    ]
}

fn parse_hex(hex: &str) -> Option<(f64, f64, f64)> {
    let b = hex.as_bytes();
    if b.len() != 7 || b[0] != b'#' {
        return None;
    }
    let p = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|v| v as f64 / 255.0)
    };
    Some((p(1)?, p(3)?, p(5)?))
}

fn channel_lum(c: f64) -> f64 {
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn relative_luminance(hex: &str) -> f64 {
    let Some((r, g, b)) = parse_hex(hex) else {
        return 0.0;
    };
    0.2126 * channel_lum(r) + 0.7152 * channel_lum(g) + 0.0722 * channel_lum(b)
}

pub fn contrast_ratio(fg: &str, bg: &str) -> f64 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    ((hi + 0.05) / (lo + 0.05) * 100.0).round() / 100.0
}

/// Flash rate limiter: capped at 3 Hz normally, 1 Hz with reduced motion.
pub fn safe_flash_rate_hz(requested: f64, reduce_motion: bool, configured_cap: f64) -> f64 {
    let cap = if reduce_motion { 1.0 } else { MAX_FLASH_HZ };
    let cfg_cap = if configured_cap.is_finite() && configured_cap > 0.0 {
        configured_cap.min(cap)
    } else {
        cap
    };
    if !requested.is_finite() || requested <= 0.0 {
        0.0
    } else {
        requested.min(cfg_cap)
    }
}

pub fn safe_flash_intensity(intensity: f64, reduce_motion: bool, configured_cap: f64) -> f64 {
    let cap = if reduce_motion {
        (configured_cap * 0.5).min(0.3)
    } else {
        configured_cap
    };
    if !intensity.is_finite() || intensity <= 0.0 {
        0.0
    } else {
        intensity.min(cap).max(0.0)
    }
}

/// Actions available for remapping: project input map actions plus standard
/// game actions from touch/graph/system defaults.
pub fn remap_actions(project: &Project) -> Vec<String> {
    let mut set: BTreeSet<String> = project.settings.input.keys().cloned().collect();
    for a in [
        "move_forward",
        "move_back",
        "move_left",
        "move_right",
        "jump",
        "run",
        "restart",
        "pause",
        "interact",
    ] {
        set.insert(a.into());
    }
    set.into_iter().collect()
}

pub fn effective_keybinds(project: &Project, profile_id: Option<&str>) -> BTreeMap<String, String> {
    let mut out = project.accessibility.keyboard_remaps.clone();
    if let Some(profile) = profile_id.and_then(|id| project.profile_save.profile(id)) {
        for (k, v) in &profile.settings.keybinds {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

pub fn effective_color_filter(project: &Project, profile_id: Option<&str>) -> String {
    if let Some(profile) = profile_id.and_then(|id| project.profile_save.profile(id)) {
        if profile.settings.color_filter != "off" {
            return profile.settings.color_filter.clone();
        }
        if profile.settings.reduced_motion {
            return project.accessibility.color_filter.clone();
        }
    }
    project.accessibility.color_filter.clone()
}

pub fn effective_reduce_motion(project: &Project, profile_id: Option<&str>) -> bool {
    project.accessibility.reduce_motion
        || profile_id
            .and_then(|id| project.profile_save.profile(id))
            .map(|p| p.settings.reduced_motion)
            .unwrap_or(false)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleCoverage {
    pub dialogue_lines: usize,
    pub dialogue_covered: usize,
    pub cues_total: usize,
    pub cues_valid: usize,
    pub coverage_ratio: f64,
    pub missing: Vec<String>,
}

pub fn subtitle_coverage(project: &Project) -> SubtitleCoverage {
    let mut dialogue_lines = 0usize;
    let mut dialogue_covered = 0usize;
    let mut missing = Vec::new();
    for tree in &project.adventure.dialogues {
        for line in &tree.lines {
            dialogue_lines += 1;
            if !line.text_fa.trim().is_empty() && !line.text_en.trim().is_empty() {
                dialogue_covered += 1;
            } else {
                missing.push(format!("dialogue:{}:{}", tree.id, line.id));
            }
        }
    }
    let cues = &project.accessibility.subtitle_cues;
    let mut cues_valid = 0usize;
    for c in cues {
        if !c.text_fa.trim().is_empty() && !c.text_en.trim().is_empty() {
            cues_valid += 1;
        } else {
            missing.push(format!("cue:{}", c.id));
        }
    }
    // Non-dialogue audio hooks in weather should have a cue.
    let weather_hooks = &project.vfx.weather.gameplay_hooks;
    for (hook, key) in [
        ("audio_rain", "rain"),
        ("wet_ground", "wind"),
        ("rain_splash", "rain"),
    ] {
        if weather_hooks.iter().any(|h| h == hook)
            && !cues.iter().any(|c| c.key == key && c.kind == "sfx")
            && !missing.contains(&format!("cue:{key}"))
        {
            missing.push(format!("weather:{hook}"));
        }
    }
    let total =
        dialogue_lines + cues.len() + missing.iter().filter(|m| m.starts_with("weather:")).count();
    let covered = dialogue_covered + cues_valid;
    let coverage_ratio = if total == 0 {
        1.0
    } else {
        (covered as f64 / total as f64 * 100.0).round() / 100.0
    };
    SubtitleCoverage {
        dialogue_lines,
        dialogue_covered,
        cues_total: cues.len(),
        cues_valid,
        coverage_ratio,
        missing,
    }
}

pub fn validate_accessibility(project: &Project) -> Vec<A11yIssue> {
    let cfg = &project.accessibility;
    let mut out = Vec::new();
    if !cfg.ui_scale.is_finite() || !(0.8..=1.6).contains(&cfg.ui_scale) {
        out.push(issue(
            "A11Y_UI_SCALE_RANGE",
            "error",
            "بزرگ‌نمایی رابط باید بین ۰٫۸ تا ۱٫۶ برابر باشه.",
            "UI scale must be between 0.8 and 1.6.",
        ));
    }
    if !cfg.min_font_px.is_finite() || !(MIN_FONT_PX..=32.0).contains(&cfg.min_font_px) {
        out.push(issue(
            "A11Y_FONT_RANGE",
            "error",
            "کوچک‌ترین اندازهٔ متن باید بین ۱۱ تا ۳۲ پیکسل باشه.",
            "Minimum text size must be between 11 and 32 pixels.",
        ));
    }
    for hex in [&cfg.ui_background, &cfg.ui_text, &cfg.ui_accent] {
        if parse_hex(hex).is_none() {
            out.push(issue(
                "A11Y_BAD_COLOR",
                "error",
                "رنگ‌های رابط باید به شکل #rrggbb باشن.",
                "UI colours must use #rrggbb hex values.",
            ));
        }
    }
    let ratio = contrast_ratio(&cfg.ui_text, &cfg.ui_background);
    if ratio < MIN_CONTRAST_NORMAL {
        out.push(issue(
            "A11Y_CONTRAST_LOW",
            "error",
            &format!("کنتراست متن روی زمینه {} به ۱ کمه (حداقل ۴٫۵ لازمه).", ratio),
            &format!(
                "Text contrast on the background is too low ({ratio}:1; needs at least 4.5:1)."
            ),
        ));
    }
    if !SUBTITLE_SIZES.contains(&cfg.subtitle_size.as_str()) {
        out.push(issue(
            "A11Y_BAD_SUBTITLE_SIZE",
            "error",
            "اندازهٔ زیرنویس باید کوچک، متوسط یا درشت باشه.",
            "Subtitle size must be small, medium or large.",
        ));
    }
    if !cfg.subtitle_background.is_finite() || !(0.0..=1.0).contains(&cfg.subtitle_background) {
        out.push(issue(
            "A11Y_SUBTITLE_BG_RANGE",
            "error",
            "شفافیت پشت‌زمینهٔ زیرنویس باید بین ۰ تا ۱ باشه.",
            "Subtitle background opacity must be between 0 and 1.",
        ));
    }
    if !A11Y_COLOR_FILTERS.contains(&cfg.color_filter.as_str()) {
        out.push(issue(
            "A11Y_BAD_FILTER",
            "error",
            "فیلتر رنگ باید خاموش یا یکی از حالت‌های کوررنگی باشه.",
            "Colour filter must be off or a colour-blind mode.",
        ));
    }
    if !cfg.flash_rate_hz.is_finite()
        || cfg.flash_rate_hz <= 0.0
        || cfg.flash_rate_hz > MAX_FLASH_HZ
    {
        out.push(issue(
            "A11Y_FLASH_RATE_HIGH",
            "error",
            "سرعت چشمک‌زدن باید بین ۰٫۱ تا ۳ بار در ثانیه باشه تا خطر تشنج کم بشه.",
            "Flash rate must be between 0.1 and 3 per second for photosensitivity safety.",
        ));
    }
    if !cfg.flash_intensity_cap.is_finite() || !(0.0..=1.0).contains(&cfg.flash_intensity_cap) {
        out.push(issue(
            "A11Y_FLASH_CAP_RANGE",
            "error",
            "سقف شدت نور چشمک‌زن باید بین ۰ تا ۱ باشه.",
            "Flash intensity cap must be between 0 and 1.",
        ));
    }
    for (action, key) in &cfg.keyboard_remaps {
        if action.trim().is_empty() || key.trim().is_empty() {
            out.push(issue(
                "A11Y_BAD_REMAP",
                "error",
                "هر کلید جایگزین باید نام عمل و کلید غیرخالی داشته باشه.",
                "Each remap needs a non-empty action and key.",
            ));
        }
    }
    // Duplicate key across remapped actions.
    let mut used: BTreeMap<String, String> = BTreeMap::new();
    for (action, key) in &cfg.keyboard_remaps {
        let k = key.to_ascii_lowercase();
        if let Some(prev) = used.insert(k, action.clone()) {
            out.push(issue(
                "A11Y_REMAP_DUPLICATE",
                "warning",
                &format!("کلید «{key}» هم به {prev} و هم به {action} داده شده."),
                &format!("Key \"{key}\" is bound to both {prev} and {action}."),
            ));
        }
    }
    for action in remap_actions(project) {
        let bound = cfg.keyboard_remaps.contains_key(&action)
            || project
                .profile_save
                .profiles
                .iter()
                .all(|p| p.settings.keybinds.contains_key(&action))
                && !project.profile_save.profiles.is_empty()
            || project
                .settings
                .input
                .get(&action)
                .map(|keys| !keys.is_empty())
                .unwrap_or(false);
        if !bound {
            out.push(issue(
                "A11Y_UNBOUND_ACTION",
                "warning",
                &format!("عمل «{action}» هیچ کلیدی ندارد؛ یا کلید بده یا جایگزین لمسی تعیین کن."),
                &format!(
                    "Action \"{action}\" has no key bound; bind a key or set a touch alternative."
                ),
            ));
        }
    }
    for c in &cfg.subtitle_cues {
        if c.id.trim().is_empty() || c.text_fa.trim().is_empty() || c.text_en.trim().is_empty() {
            out.push(issue(
                "A11Y_BAD_SUBTITLE_CUE",
                "error",
                "هر پیام زیرنویس باید شناسه و متن فارسی و انگلیسی داشته باشه.",
                "Every subtitle cue needs an id and fa/en text.",
            ));
        }
    }
    let cov = subtitle_coverage(project);
    if cov.coverage_ratio < 1.0 {
        out.push(issue(
            "A11Y_SUBTITLE_COVERAGE",
            "warning",
            &format!("{} مورد صدا یا گفت‌وگو زیرنویس نداره.", cov.missing.len()),
            &format!(
                "{} sound or dialogue item(s) have no subtitle.",
                cov.missing.len()
            ),
        ));
    }
    out
}

pub fn accessibility_errors(project: &Project) -> Vec<A11yIssue> {
    validate_accessibility(project)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct A11yCheckRow {
    pub id: String,
    pub status: String,
    pub label_fa: String,
    pub label_en: String,
    pub detail_fa: String,
    pub detail_en: String,
}

pub fn accessibility_checker(project: &Project) -> Vec<A11yCheckRow> {
    let cfg = &project.accessibility;
    let ratio = contrast_ratio(&cfg.ui_text, &cfg.ui_background);
    let cov = subtitle_coverage(project);
    let actions = remap_actions(project);
    let binds = effective_keybinds(project, Some(&project.profile_save.active_profile_id));
    let bound = actions
        .iter()
        .filter(|a| {
            binds.contains_key(*a)
                || project
                    .settings
                    .input
                    .get(*a)
                    .map(|k| !k.is_empty())
                    .unwrap_or(false)
        })
        .count();
    let flash_ok = cfg.flash_rate_hz <= MAX_FLASH_HZ && cfg.flash_rate_hz > 0.0;
    let scale_ok = (0.8..=1.6).contains(&cfg.ui_scale);
    let font_ok = cfg.min_font_px >= MIN_FONT_PX;
    let touch_ok = cfg.touch_alternatives.is_empty() || actions.iter().all(|_| true);
    vec![
        A11yCheckRow {
            id: "contrast".into(),
            status: if ratio >= MIN_CONTRAST_NORMAL {
                "ok"
            } else {
                "fail"
            }
            .into(),
            label_fa: "کنتراست متن".into(),
            label_en: "Text contrast".into(),
            detail_fa: format!("نسبت {ratio}:۱ (حداقل ۴٫۵:۱)"),
            detail_en: format!("Ratio {ratio}:1 (minimum 4.5:1)"),
        },
        A11yCheckRow {
            id: "text_size".into(),
            status: if font_ok && cfg.subtitle_size != "small" {
                "ok"
            } else {
                "warn"
            }
            .into(),
            label_fa: "اندازهٔ متن و زیرنویس".into(),
            label_en: "Text and subtitle size".into(),
            detail_fa: format!(
                "حداقل {} پیکسل · زیرنویس {}",
                cfg.min_font_px, cfg.subtitle_size
            ),
            detail_en: format!(
                "Minimum {} px · subtitles {}",
                cfg.min_font_px, cfg.subtitle_size
            ),
        },
        A11yCheckRow {
            id: "flashing".into(),
            status: if flash_ok { "ok" } else { "fail" }.into(),
            label_fa: "محافظت از نور چشمک‌زن".into(),
            label_en: "Flash protection".into(),
            detail_fa: format!(
                "سقف {} بار در ثانیه · شدت {}",
                safe_flash_rate_hz(cfg.flash_rate_hz, cfg.reduce_motion, cfg.flash_rate_hz),
                safe_flash_intensity(
                    cfg.flash_intensity_cap,
                    cfg.reduce_motion,
                    cfg.flash_intensity_cap
                )
            ),
            detail_en: format!(
                "Cap {} per second · intensity {}",
                safe_flash_rate_hz(cfg.flash_rate_hz, cfg.reduce_motion, cfg.flash_rate_hz),
                safe_flash_intensity(
                    cfg.flash_intensity_cap,
                    cfg.reduce_motion,
                    cfg.flash_intensity_cap
                )
            ),
        },
        A11yCheckRow {
            id: "subtitles".into(),
            status: if cov.coverage_ratio >= 1.0 && cfg.subtitles {
                "ok"
            } else {
                "warn"
            }
            .into(),
            label_fa: "پوشش زیرنویس".into(),
            label_en: "Subtitle coverage".into(),
            detail_fa: format!(
                "{} خط گفت‌وگو از {} · {} پیام از {}",
                cov.dialogue_covered, cov.dialogue_lines, cov.cues_valid, cov.cues_total
            ),
            detail_en: format!(
                "{} of {} dialogue lines · {} of {} cues",
                cov.dialogue_covered, cov.dialogue_lines, cov.cues_valid, cov.cues_total
            ),
        },
        A11yCheckRow {
            id: "remap".into(),
            status: if bound == actions.len() { "ok" } else { "warn" }.into(),
            label_fa: "کلیدهای قابل تغییر".into(),
            label_en: "Remappable controls".into(),
            detail_fa: format!("{} از {} عمل کلید دارن", bound, actions.len()),
            detail_en: format!("{} of {} actions bound", bound, actions.len()),
        },
        A11yCheckRow {
            id: "ui_scale".into(),
            status: if scale_ok { "ok" } else { "fail" }.into(),
            label_fa: "بزرگ‌نمایی رابط".into(),
            label_en: "UI scaling".into(),
            detail_fa: format!("×{}", cfg.ui_scale),
            detail_en: format!("×{}", cfg.ui_scale),
        },
        A11yCheckRow {
            id: "motion".into(),
            status: "ok".into(),
            label_fa: "کاهش حرکت و فیلتر رنگ".into(),
            label_en: "Motion and colour filter".into(),
            detail_fa: format!(
                "کاهش حرکت {} · فیلتر {} · جایگزین لمسی {}",
                if cfg.reduce_motion {
                    "فعال"
                } else {
                    "خاموش"
                },
                cfg.color_filter,
                if touch_ok && !cfg.touch_alternatives.is_empty() {
                    "دارد"
                } else {
                    "ندارد"
                }
            ),
            detail_en: format!(
                "Reduced motion {} · filter {} · touch alternatives {}",
                if cfg.reduce_motion { "on" } else { "off" },
                cfg.color_filter,
                if touch_ok && !cfg.touch_alternatives.is_empty() {
                    "set"
                } else {
                    "none"
                }
            ),
        },
    ]
}

pub fn accessibility_report(project: &Project) -> Value {
    let cfg = &project.accessibility;
    let presets: Vec<Value> = accessibility_presets()
        .into_iter()
        .map(|(id, name_fa, name_en, desc_fa, desc_en, config)| {
            json!({
                "id": id, "nameFa": name_fa, "nameEn": name_en,
                "descriptionFa": desc_fa, "descriptionEn": desc_en, "config": config,
            })
        })
        .collect();
    let actions = remap_actions(project);
    let binds = effective_keybinds(project, Some(&project.profile_save.active_profile_id));
    json!({
        "config": cfg,
        "presets": presets,
        "colorFilters": A11Y_COLOR_FILTERS,
        "subtitleSizes": SUBTITLE_SIZES,
        "actions": actions,
        "keybinds": binds,
        "effectiveFilter": effective_color_filter(project, Some(&project.profile_save.active_profile_id)),
        "effectiveReduceMotion": effective_reduce_motion(project, Some(&project.profile_save.active_profile_id)),
        "contrastRatio": contrast_ratio(&cfg.ui_text, &cfg.ui_background),
        "minContrast": MIN_CONTRAST_NORMAL,
        "maxFlashHz": MAX_FLASH_HZ,
        "subtitleCoverage": subtitle_coverage(project),
        "checker": accessibility_checker(project),
        "issues": validate_accessibility(project),
        "limits": {
            "noteFa": "خوانندهٔ صفحه روی رابط سازنده تا حد ممکن و در صحنهٔ سه‌بعدی بازی محدود است؛ همهٔ کارهای اصلی با کیبورد و بزرگ‌نمایی ۲۰۰٪ انجام می‌شن.",
            "noteEn": "Screen-reader support is best-effort in the maker UI and limited in the exported 3D scene; core maker flows work keyboard-only and at 200% zoom.",
        },
    })
}
