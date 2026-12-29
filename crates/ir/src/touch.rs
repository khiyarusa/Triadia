//! Stage 36: mobile touch controls — presets, editable layout, safe-area and
//! HUD checks, touch→input-action mapping, haptics, interruption and stuck
//! input state. Shared by UI layout editor, Three.js preview emulation and
//! generated Godot touch runtime.

use crate::types::Project;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const TOUCH_PRESETS: [&str; 4] = [
    "twin_stick",
    "joystick_buttons",
    "tap_to_move",
    "swipe_camera",
];
pub const TOUCH_CONTROL_KINDS: [&str; 5] =
    ["joystick", "look_pad", "button", "tap_zone", "swipe_zone"];
pub const TOUCH_ORIENTATIONS: [&str; 3] = ["auto", "landscape", "portrait"];
pub const TOUCH_MAX_CONTROLS: usize = 16;
pub const TOUCH_MIN_SIZE_PX: f64 = 48.0;
pub const TOUCH_MAX_SIZE_PX: f64 = 180.0;
pub const TOUCH_MAX_SAFE_MARGIN_PX: u32 = 80;

/// Reference phone viewports used by validation, tests and the UI matrix.
pub const TOUCH_MATRIX: [(&str, &str, f64, f64); 5] = [
    ("small_portrait", "portrait", 320.0, 568.0),
    ("phone_portrait", "portrait", 390.0, 844.0),
    ("large_portrait", "portrait", 430.0, 932.0),
    ("phone_landscape", "landscape", 844.0, 390.0),
    ("large_landscape", "landscape", 932.0, 430.0),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TouchControl {
    pub id: String,
    /// joystick | look_pad | button | tap_zone | swipe_zone
    pub kind: String,
    /// Input actions driven by this control (same names as keyboard/gamepad).
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub label_fa: String,
    #[serde(default)]
    pub label_en: String,
    /// Normalised centre position 0..1 inside the screen.
    pub x: f64,
    pub y: f64,
    /// Base diameter/size in density-independent pixels before controlScale.
    pub size: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default = "default_true")]
    pub haptic: bool,
    #[serde(default = "default_true")]
    pub visible: bool,
}

fn default_true() -> bool {
    true
}
fn default_opacity() -> f64 {
    0.72
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TouchConfig {
    /// Empty means touch controls are not configured for this project.
    #[serde(default)]
    pub preset: String,
    #[serde(default = "default_orientation")]
    pub orientation: String,
    #[serde(default)]
    pub left_handed: bool,
    #[serde(default = "default_safe_margin")]
    pub safe_margin_px: u32,
    #[serde(default = "default_scale")]
    pub control_scale: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub haptics: bool,
    #[serde(default = "default_true")]
    pub swipe_camera: bool,
    #[serde(default = "default_sensitivity")]
    pub camera_sensitivity: f64,
    #[serde(default = "default_deadzone")]
    pub deadzone: f64,
    #[serde(default)]
    pub tap_to_move: bool,
    #[serde(default)]
    pub controls: Vec<TouchControl>,
    #[serde(default)]
    pub pause_on_interruption: bool,
}

fn default_orientation() -> String {
    "auto".into()
}
fn default_safe_margin() -> u32 {
    12
}
fn default_scale() -> f64 {
    1.0
}
fn default_sensitivity() -> f64 {
    1.0
}
fn default_deadzone() -> f64 {
    0.15
}

impl Default for TouchConfig {
    fn default() -> Self {
        Self {
            preset: String::new(),
            orientation: default_orientation(),
            left_handed: false,
            safe_margin_px: default_safe_margin(),
            control_scale: default_scale(),
            opacity: default_opacity(),
            haptics: false,
            swipe_camera: true,
            camera_sensitivity: default_sensitivity(),
            deadzone: default_deadzone(),
            tap_to_move: false,
            controls: Vec::new(),
            pause_on_interruption: true,
        }
    }
}

impl TouchConfig {
    pub fn is_default(&self) -> bool {
        self.preset.is_empty()
            && self.controls.is_empty()
            && self.orientation == default_orientation()
            && !self.left_handed
            && self.safe_margin_px == default_safe_margin()
            && (self.control_scale - default_scale()).abs() < 1e-9
            && (self.opacity - default_opacity()).abs() < 1e-9
            && !self.haptics
            && self.swipe_camera
            && (self.camera_sensitivity - default_sensitivity()).abs() < 1e-9
            && (self.deadzone - default_deadzone()).abs() < 1e-9
            && !self.tap_to_move
            && self.pause_on_interruption
    }
    pub fn is_active(&self) -> bool {
        !self.preset.is_empty() && !self.controls.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TouchPresetInfo {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
}

pub fn touch_presets() -> Vec<TouchPresetInfo> {
    vec![
        TouchPresetInfo {
            id: "twin_stick".into(),
            name_fa: "دو آنالوگ".into(),
            name_en: "Twin-stick".into(),
            description_fa: "جوی‌استیک حرکت سمت چپ و پد نگاه سمت راست، با دکمه‌های پرتاب/تعامل."
                .into(),
            description_en: "Left movement joystick and right look pad, plus jump/action buttons."
                .into(),
        },
        TouchPresetInfo {
            id: "joystick_buttons".into(),
            name_fa: "جوی‌استیک + دکمه‌ها".into(),
            name_en: "Joystick + buttons".into(),
            description_fa: "جوی‌استیک حرکت، کشیدن برای دوربین و دکمه‌های بزرگ برای همهٔ کارها."
                .into(),
            description_en: "Movement joystick, swipe camera and large buttons for every action."
                .into(),
        },
        TouchPresetInfo {
            id: "tap_to_move".into(),
            name_fa: "لمس برای راه رفتن".into(),
            name_en: "Tap to move".into(),
            description_fa:
                "روی صحنه بزن تا شخصیت بره؛ کشیدن برای چرخش دوربین و دکمه‌ها برای کارها.".into(),
            description_en:
                "Tap the scene to walk there, swipe to turn the camera and buttons for actions."
                    .into(),
        },
        TouchPresetInfo {
            id: "swipe_camera".into(),
            name_fa: "دوربین کشیدنی".into(),
            name_en: "Swipe camera".into(),
            description_fa: "جوی‌استیک حرکت، ناحیهٔ کشیدن برای دوربین و دکمه‌های عمل.".into(),
            description_en: "Movement joystick, swipe camera zone and action buttons.".into(),
        },
    ]
}

fn action_label(action: &str) -> (String, String) {
    let (fa, en) = match action {
        "jump" => ("پرش", "Jump"),
        "run" => ("دویدن", "Run"),
        "fire" => ("شلیک", "Fire"),
        "reload" => ("خشاب", "Reload"),
        "weapon_next" => ("اسلحهٔ بعدی", "Next weapon"),
        "interact" => ("تعامل", "Interact"),
        "use" => ("استفاده", "Use"),
        "restart" => ("شروع دوباره", "Restart"),
        "dash" => ("جاخالی", "Dash"),
        "accelerate" => ("گاز", "Throttle"),
        "brake" => ("ترمز", "Brake"),
        "steer_left" => ("فرمان چپ", "Steer left"),
        "steer_right" => ("فرمان راست", "Steer right"),
        "reset_vehicle" => ("برگشت خودرو", "Reset car"),
        "look_left" => ("نگاه چپ", "Look left"),
        "look_right" => ("نگاه راست", "Look right"),
        "look_up" => ("نگاه بالا", "Look up"),
        "look_down" => ("نگاه پایین", "Look down"),
        "move_left" => ("حرکت چپ", "Move left"),
        "move_right" => ("حرکت راست", "Move right"),
        "move_forward" => ("جلو", "Forward"),
        "move_back" => ("عقب", "Back"),
        _ => ("", ""),
    };
    if en.is_empty() {
        (action.to_string(), action.to_string())
    } else {
        (fa.to_string(), en.to_string())
    }
}

/// Gameplay actions that the game binds: input map keys plus actions required
/// by active templates and behaviour cards. Used to warn about keyboard-only
/// actions and to add touch buttons for any extra action.
pub fn gameplay_actions(project: &Project) -> Vec<String> {
    let mut set: BTreeSet<String> = project.settings.input.keys().cloned().collect();
    if project.combat.is_active() || project.fps.is_active() {
        set.insert("fire".into());
        set.insert("reload".into());
        set.insert("weapon_next".into());
    }
    if project.fps.is_active() {
        for a in ["look_left", "look_right", "look_up", "look_down"] {
            set.insert(a.into());
        }
    }
    if project.racing.is_active() {
        for a in [
            "accelerate",
            "brake",
            "steer_left",
            "steer_right",
            "reset_vehicle",
        ] {
            set.insert(a.into());
        }
    }
    if project.platformer.is_active() {
        set.insert("dash".into());
    }
    if project.adventure.is_active() {
        set.insert("interact".into());
    }
    for b in &project.behaviors {
        for card in &b.cards {
            if let Some(act) = card.params.get("action").and_then(|v| v.as_str()) {
                if !act.trim().is_empty() {
                    set.insert(act.trim().to_string());
                }
            }
        }
    }
    set.into_iter().collect()
}

pub fn covered_actions(cfg: &TouchConfig) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for c in &cfg.controls {
        if !c.visible {
            continue;
        }
        for a in &c.actions {
            if !a.trim().is_empty() {
                out.insert(a.clone());
            }
        }
    }
    out
}

pub fn uncovered_actions(project: &Project, cfg: &TouchConfig) -> Vec<String> {
    let covered = covered_actions(cfg);
    gameplay_actions(project)
        .into_iter()
        .filter(|a| !covered.contains(a))
        .collect()
}

fn control(id: &str, kind: &str, actions: &[&str], x: f64, y: f64, size: f64) -> TouchControl {
    let (label_fa, label_en) = if actions.len() == 1 {
        action_label(actions[0])
    } else {
        match kind {
            "joystick" => ("حرکت".into(), "Move".into()),
            "look_pad" => ("دوربین".into(), "Look".into()),
            "tap_zone" => ("لمس برای حرکت".into(), "Tap to move".into()),
            "swipe_zone" => ("کشیدن دوربین".into(), "Swipe camera".into()),
            _ => ("کنترل".into(), "Control".into()),
        }
    };
    TouchControl {
        id: id.into(),
        kind: kind.into(),
        actions: actions.iter().map(|a| a.to_string()).collect(),
        label_fa,
        label_en,
        x,
        y,
        size,
        opacity: default_opacity(),
        haptic: true,
        visible: true,
    }
}

/// Build a complete preset layout for the project's gameplay actions.
pub fn build_touch_preset(
    project: &Project,
    preset: &str,
    orientation: &str,
    left_handed: bool,
) -> TouchConfig {
    let preset = if TOUCH_PRESETS.contains(&preset) {
        preset
    } else {
        "joystick_buttons"
    };
    let mut controls: Vec<TouchControl> = Vec::new();
    let movement = ["move_forward", "move_back", "move_left", "move_right"];
    let look = ["look_left", "look_right", "look_up", "look_down"];
    match preset {
        "twin_stick" => {
            controls.push(control(
                "move_joystick",
                "joystick",
                &movement,
                0.30,
                0.60,
                112.0,
            ));
            controls.push(control("look_pad", "look_pad", &look, 0.70, 0.38, 104.0));
        }
        "tap_to_move" => {
            controls.push(control("tap_zone", "tap_zone", &movement, 0.5, 0.48, 160.0));
            controls.push(control("swipe_zone", "swipe_zone", &look, 0.5, 0.35, 160.0));
        }
        "swipe_camera" => {
            controls.push(control(
                "move_joystick",
                "joystick",
                &movement,
                0.30,
                0.60,
                112.0,
            ));
            controls.push(control(
                "swipe_zone",
                "swipe_zone",
                &look,
                0.55,
                0.38,
                160.0,
            ));
        }
        _ => {
            controls.push(control(
                "move_joystick",
                "joystick",
                &movement,
                0.30,
                0.60,
                112.0,
            ));
            controls.push(control(
                "swipe_zone",
                "swipe_zone",
                &look,
                0.55,
                0.38,
                160.0,
            ));
        }
    }
    // Action buttons cover every remaining gameplay action (jump, fire, etc.).
    let required = gameplay_actions(project);
    let mut covered: BTreeSet<String> = controls
        .iter()
        .flat_map(|c| c.actions.iter().cloned())
        .collect();
    let mut remaining: Vec<String> = required
        .into_iter()
        .filter(|a| !covered.contains(a))
        .collect();
    // Always offer jump on touch layouts even if input map omitted it.
    if !covered.contains("jump") && !remaining.contains(&"jump".to_string()) {
        remaining.insert(0, "jump".into());
    }
    covered.extend(remaining.iter().cloned());
    let slots: [(f64, f64); 8] = [
        (0.76, 0.82),
        (0.58, 0.82),
        (0.40, 0.82),
        (0.22, 0.82),
        (0.76, 0.66),
        (0.58, 0.66),
        (0.40, 0.66),
        (0.22, 0.66),
    ];
    for (n, action) in remaining.into_iter().enumerate() {
        if controls.len() >= TOUCH_MAX_CONTROLS - 2 {
            break;
        }
        let (x, y) = slots[n % slots.len()];
        let size = 56.0;
        controls.push(control(
            &format!("btn_{action}"),
            "button",
            &[action.as_str()],
            x,
            y,
            size,
        ));
    }
    let mut cfg = TouchConfig {
        preset: preset.into(),
        orientation: if TOUCH_ORIENTATIONS.contains(&orientation) {
            orientation.into()
        } else {
            "auto".into()
        },
        left_handed,
        controls,
        tap_to_move: preset == "tap_to_move",
        swipe_camera: preset != "twin_stick",
        ..TouchConfig::default()
    };
    if left_handed {
        mirror_left_handed(&mut cfg);
    }
    cfg
}

pub fn mirror_left_handed(cfg: &mut TouchConfig) {
    for c in &mut cfg.controls {
        // Swap left/right clusters but keep main action buttons reachable.
        c.x = 1.0 - c.x;
    }
    cfg.left_handed = true;
}

pub fn notch_inset_px(w: f64, _h: f64) -> f64 {
    // Conservative notch/cutout reserve on both sides in landscape or top/side in portrait.
    if w > _h {
        28.0
    } else {
        24.0
    }
}

pub fn effective_safe_inset(cfg: &TouchConfig, w: f64, h: f64) -> f64 {
    cfg.safe_margin_px as f64 + notch_inset_px(w, h)
}

pub fn hud_band_px(w: f64, h: f64) -> f64 {
    if w > h {
        h * 0.14
    } else {
        h * 0.13
    }
}

pub fn effective_size_px(c: &TouchControl, cfg: &TouchConfig) -> f64 {
    (c.size * cfg.control_scale).clamp(TOUCH_MIN_SIZE_PX, TOUCH_MAX_SIZE_PX)
}

/// Rect in pixels: [x0, y0, x1, y1] for a control centre.
pub fn control_rect_px(c: &TouchControl, cfg: &TouchConfig, w: f64, h: f64) -> [f64; 4] {
    let s = effective_size_px(c, cfg);
    let cx = c.x * w;
    let cy = c.y * h;
    [cx - s * 0.5, cy - s * 0.5, cx + s * 0.5, cy + s * 0.5]
}

pub fn clamp_controls(cfg: &mut TouchConfig, w: f64, h: f64) {
    let inset = effective_safe_inset(cfg, w, h);
    let hud = hud_band_px(w, h);
    let min_y_limit = inset.max(hud);
    let scale = cfg.control_scale.clamp(0.7, 1.6);
    let min_y_limit = min_y_limit.max(0.0);
    let avail_w = (w - 2.0 * inset).max(TOUCH_MIN_SIZE_PX);
    let avail_h = (h - inset - min_y_limit).max(TOUCH_MIN_SIZE_PX);
    for c in &mut cfg.controls {
        let mut s = (c.size * scale).clamp(TOUCH_MIN_SIZE_PX, TOUCH_MAX_SIZE_PX);
        if s > avail_w || s > avail_h {
            s = s
                .min(avail_w)
                .min(avail_h)
                .max(TOUCH_MIN_SIZE_PX.min(avail_w).min(avail_h));
            c.size = (s / scale).clamp(TOUCH_MIN_SIZE_PX, TOUCH_MAX_SIZE_PX);
        }
        let half = s * 0.5;
        let min_x = inset + half;
        let max_x = (w - inset - half).max(min_x);
        let min_y = min_y_limit + half;
        let max_y = (h - inset - half).max(min_y);
        let cx = (c.x * w).clamp(min_x, max_x);
        let cy = (c.y * h).clamp(min_y, max_y);
        c.x = if w > 0.0 {
            (cx / w).clamp(0.0, 1.0)
        } else {
            0.5
        };
        c.y = if h > 0.0 {
            (cy / h).clamp(0.0, 1.0)
        } else {
            0.5
        };
    }
}

pub fn control_inside_safe(c: &TouchControl, cfg: &TouchConfig, w: f64, h: f64) -> (bool, bool) {
    let r = control_rect_px(c, cfg, w, h);
    let inset = effective_safe_inset(cfg, w, h);
    let hud = hud_band_px(w, h);
    let inside = r[0] >= inset - 0.01
        && r[1] >= inset - 0.01
        && r[2] <= w - inset + 0.01
        && r[3] <= h - inset + 0.01;
    let hud_overlap = r[1] < hud - 0.01;
    (inside, hud_overlap)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TouchMatrixCase {
    pub id: String,
    pub orientation: String,
    pub width: f64,
    pub height: f64,
    pub controls: usize,
    pub safe_area_ok: bool,
    pub hud_overlap: bool,
    pub tiny_controls: usize,
    pub min_size_px: f64,
}

pub fn touch_matrix(cfg: &TouchConfig) -> Vec<TouchMatrixCase> {
    let mut out = Vec::new();
    for (id, orientation, w, h) in TOUCH_MATRIX {
        let mut safe_ok = true;
        let mut hud_overlap = false;
        let mut tiny = 0usize;
        let mut min_size = f64::INFINITY;
        for c in cfg.controls.iter().filter(|c| c.visible) {
            let (inside, hud) = control_inside_safe(c, cfg, w, h);
            if !inside {
                safe_ok = false;
            }
            if hud {
                hud_overlap = true;
            }
            let size = effective_size_px(c, cfg);
            if size < TOUCH_MIN_SIZE_PX - 0.01 {
                tiny += 1;
            }
            min_size = min_size.min(size);
        }
        if !min_size.is_finite() {
            min_size = 0.0;
        }
        out.push(TouchMatrixCase {
            id: id.into(),
            orientation: orientation.into(),
            width: w,
            height: h,
            controls: cfg.controls.iter().filter(|c| c.visible).count(),
            safe_area_ok: safe_ok,
            hud_overlap,
            tiny_controls: tiny,
            min_size_px: min_size,
        });
    }
    out
}

/// Clamp the same layout for every matrix viewport and check whether any
/// control overlaps another touch control (crowding warning).
pub fn overlapping_controls(cfg: &TouchConfig, w: f64, h: f64) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let visible: Vec<&TouchControl> = cfg.controls.iter().filter(|c| c.visible).collect();
    for i in 0..visible.len() {
        for j in (i + 1)..visible.len() {
            let a = visible[i];
            let b = visible[j];
            if a.kind == "tap_zone"
                || a.kind == "swipe_zone"
                || b.kind == "tap_zone"
                || b.kind == "swipe_zone"
            {
                continue;
            }
            let ra = control_rect_px(a, cfg, w, h);
            let rb = control_rect_px(b, cfg, w, h);
            if ra[0] < rb[2] && ra[2] > rb[0] && ra[1] < rb[3] && ra[3] > rb[1] {
                out.push((a.id.clone(), b.id.clone()));
            }
        }
    }
    out
}

fn touch_issue(
    severity: IssueSeverity,
    code: &str,
    path: String,
    fa: String,
    en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        node_id: None,
        path,
        message_fa: fa,
        message_en: en,
    }
}

pub fn validate_touch(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let cfg = &project.touch;
    if cfg.is_default() {
        return out;
    }
    if !TOUCH_PRESETS.contains(&cfg.preset.as_str()) {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_PRESET",
            "project.touch.preset".into(),
            format!("پریست کنترل لمسی «{}» شناخته‌شده نیست.", cfg.preset),
            format!("Unknown touch control preset \"{}\".", cfg.preset),
        ));
    }
    if !TOUCH_ORIENTATIONS.contains(&cfg.orientation.as_str()) {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_ORIENTATION",
            "project.touch.orientation".into(),
            "جهت صفحه باید auto، portrait یا landscape باشه.".into(),
            "Orientation must be auto, portrait or landscape.".into(),
        ));
    }
    if cfg.safe_margin_px > TOUCH_MAX_SAFE_MARGIN_PX {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_SAFE_MARGIN",
            "project.touch.safeMarginPx".into(),
            format!(
                "حاشیهٔ امن نباید بیشتر از {} پیکسل باشه.",
                TOUCH_MAX_SAFE_MARGIN_PX
            ),
            format!(
                "Safe-area margin cannot exceed {} px.",
                TOUCH_MAX_SAFE_MARGIN_PX
            ),
        ));
    }
    if !(0.7..=1.6).contains(&cfg.control_scale) || !cfg.control_scale.is_finite() {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_SCALE",
            "project.touch.controlScale".into(),
            "اندازهٔ کنترل‌ها باید بین ۰٫۷ تا ۱٫۶ باشه.".into(),
            "Control scale must be between 0.7 and 1.6.".into(),
        ));
    }
    if !(0.2..=1.0).contains(&cfg.opacity) || !cfg.opacity.is_finite() {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_OPACITY",
            "project.touch.opacity".into(),
            "شفافیت کنترل‌ها باید بین ۰٫۲ تا ۱ باشه.".into(),
            "Control opacity must be between 0.2 and 1.0.".into(),
        ));
    }
    if !(0.3..=3.0).contains(&cfg.camera_sensitivity) || !cfg.camera_sensitivity.is_finite() {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_SENSITIVITY",
            "project.touch.cameraSensitivity".into(),
            "حساسیت دوربین باید بین ۰٫۳ تا ۳ باشه.".into(),
            "Camera sensitivity must be between 0.3 and 3.0.".into(),
        ));
    }
    if !(0.0..0.6).contains(&cfg.deadzone) || !cfg.deadzone.is_finite() {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_DEADZONE",
            "project.touch.deadzone".into(),
            "ناحیهٔ مردهٔ جوی‌استیک باید بین ۰ تا ۰٫۶ باشه.".into(),
            "Joystick deadzone must be between 0 and 0.6.".into(),
        ));
    }
    if cfg.controls.len() > TOUCH_MAX_CONTROLS {
        out.push(touch_issue(
            IssueSeverity::Error,
            "TOUCH_CONTROL_CAP",
            "project.touch.controls".into(),
            format!("تعداد کنترل‌ها از سقف {} بیشتره.", TOUCH_MAX_CONTROLS),
            format!("Too many touch controls (max {}).", TOUCH_MAX_CONTROLS),
        ));
    }
    let mut ids = BTreeSet::new();
    for (i, c) in cfg.controls.iter().enumerate() {
        let path = format!("project.touch.controls[{i}]");
        if c.id.trim().is_empty() || !ids.insert(c.id.as_str()) {
            out.push(touch_issue(
                IssueSeverity::Error,
                "TOUCH_CONTROL_ID",
                format!("{path}.id"),
                "شناسهٔ کنترل خالیه یا تکراریه.".into(),
                "Touch control id is empty or duplicated.".into(),
            ));
        }
        if !TOUCH_CONTROL_KINDS.contains(&c.kind.as_str()) {
            out.push(touch_issue(
                IssueSeverity::Error,
                "TOUCH_CONTROL_KIND",
                format!("{path}.kind"),
                format!("نوع کنترل «{}» شناخته‌شده نیست.", c.kind),
                format!("Unknown touch control kind \"{}\".", c.kind),
            ));
        }
        if c.actions.iter().all(|a| a.trim().is_empty()) {
            out.push(touch_issue(
                IssueSeverity::Error,
                "TOUCH_CONTROL_ACTIONS",
                format!("{path}.actions"),
                format!("کنترل «{}» به هیچ عمل ورودی وصل نیست.", c.id),
                format!("Touch control \"{}\" maps to no input action.", c.id),
            ));
        }
        if !(TOUCH_MIN_SIZE_PX..=TOUCH_MAX_SIZE_PX).contains(&c.size) || !c.size.is_finite() {
            out.push(touch_issue(
                IssueSeverity::Error,
                "TOUCH_CONTROL_SIZE",
                format!("{path}.size"),
                format!(
                    "اندازهٔ کنترل باید بین {} تا {} پیکسل باشه.",
                    TOUCH_MIN_SIZE_PX, TOUCH_MAX_SIZE_PX
                ),
                format!(
                    "Control size must be between {} and {} px.",
                    TOUCH_MIN_SIZE_PX, TOUCH_MAX_SIZE_PX
                ),
            ));
        }
        if !c.x.is_finite() || !c.y.is_finite() || c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0
        {
            out.push(touch_issue(
                IssueSeverity::Error,
                "TOUCH_CONTROL_POSITION",
                format!("{path}.x"),
                format!("موقعیت کنترل «{}» باید داخل صفحه (۰ تا ۱) باشه.", c.id),
                format!(
                    "Control \"{}\" position must stay inside the screen (0..1).",
                    c.id
                ),
            ));
        }
        if !(0.2..=1.0).contains(&c.opacity) || !c.opacity.is_finite() {
            out.push(touch_issue(
                IssueSeverity::Error,
                "TOUCH_CONTROL_OPACITY",
                format!("{path}.opacity"),
                format!("شفافیت کنترل «{}» باید بین ۰٫۲ تا ۱ باشه.", c.id),
                format!("Control \"{}\" opacity must be between 0.2 and 1.0.", c.id),
            ));
        }
    }
    for case in touch_matrix(cfg) {
        if !case.safe_area_ok || case.hud_overlap {
            out.push(touch_issue(
                IssueSeverity::Warning,
                "TOUCH_SAFE_AREA",
                format!("project.touch.controls@{}", case.id),
                format!(
                    "در صفحهٔ {}×{} ({}) کنترل‌ها از حاشیهٔ امن بیرون می‌زنن یا روی HUD می‌افتن.",
                    case.width, case.height, case.orientation
                ),
                format!(
                    "Controls leave the safe area or cover the HUD at {}×{} ({}).",
                    case.width, case.height, case.orientation
                ),
            ));
        }
        if case.tiny_controls > 0 || case.min_size_px < TOUCH_MIN_SIZE_PX {
            out.push(touch_issue(
                IssueSeverity::Warning,
                "TOUCH_TINY",
                format!("project.touch.controls@{}", case.id),
                format!(
                    "در صفحهٔ {}×{} دکمه‌ها کوچک‌تر از {} پیکسل می‌شن.",
                    case.width, case.height, TOUCH_MIN_SIZE_PX
                ),
                format!(
                    "Buttons get smaller than {} px at {}×{}.",
                    TOUCH_MIN_SIZE_PX, case.width, case.height
                ),
            ));
        }
        let overlaps = overlapping_controls(cfg, case.width, case.height);
        if !overlaps.is_empty() {
            out.push(touch_issue(
                IssueSeverity::Warning,
                "TOUCH_OVERLAP",
                format!("project.touch.controls@{}", case.id),
                format!(
                    "در صفحهٔ {}×{} کنترل‌ها روی هم افتادن: {} و {}.",
                    case.width, case.height, overlaps[0].0, overlaps[0].1
                ),
                format!(
                    "Touch controls overlap at {}×{}: {} and {}.",
                    case.width, case.height, overlaps[0].0, overlaps[0].1
                ),
            ));
        }
    }
    for action in uncovered_actions(project, cfg) {
        out.push(touch_issue(
            IssueSeverity::Warning,
            "TOUCH_KEYBOARD_ONLY",
            "project.touch.controls".into(),
            format!("عمل «{action}» فقط با کیبورد/دسته‌ست و روی لمسی دکمه‌ای نداره؛ یه دکمه به چیدمان اضافه کن."),
            format!("Action \"{action}\" is keyboard/gamepad only and has no touch control; add a button to the layout."),
        ));
    }
    out
}

/// Deterministic multi-touch state model used by tests and emulation:
/// press/release/cancel/interrupt always leaves no stuck action.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TouchInputState {
    /// pointer id -> control id (latest control held by pointer)
    pub pointers: BTreeMap<i64, String>,
    /// pointer id -> actions held by that pointer
    pub pointer_actions: BTreeMap<i64, Vec<String>>,
    pub smoothed: BTreeMap<String, bool>,
    pub paused: bool,
    pub haptic_events: u32,
}

impl TouchInputState {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn press(&mut self, pointer: i64, control: &TouchControl, cfg: &TouchConfig) -> bool {
        if self.paused || !control.visible {
            return false;
        }
        self.pointers.insert(pointer, control.id.clone());
        self.pointer_actions
            .insert(pointer, control.actions.clone());
        self.recompute();
        if cfg.haptics && control.haptic {
            self.haptic_events += 1;
        }
        true
    }
    pub fn release(&mut self, pointer: i64) {
        self.pointers.remove(&pointer);
        self.pointer_actions.remove(&pointer);
        self.recompute();
    }
    pub fn cancel_control(&mut self, control_id: &str) {
        let ids: Vec<i64> = self
            .pointers
            .iter()
            .filter(|(_, cid)| cid.as_str() == control_id)
            .map(|(p, _)| *p)
            .collect();
        for p in ids {
            self.pointers.remove(&p);
            self.pointer_actions.remove(&p);
        }
        self.recompute();
    }
    pub fn cancel_all(&mut self) {
        self.pointers.clear();
        self.pointer_actions.clear();
        self.smoothed.clear();
    }
    /// Call/notification interruption: pause and release every held touch.
    pub fn interrupt(&mut self) {
        self.cancel_all();
        self.paused = true;
    }
    /// Focus returns: stay paused cleared state, then resume without stuck keys.
    pub fn resume(&mut self) {
        self.paused = false;
        self.cancel_all();
    }
    fn recompute(&mut self) {
        let mut held: BTreeSet<String> = BTreeSet::new();
        for acts in self.pointer_actions.values() {
            for a in acts {
                held.insert(a.clone());
            }
        }
        self.smoothed.clear();
        for a in held {
            self.smoothed.insert(a, true);
        }
    }
    pub fn pressed_actions(&self) -> Vec<String> {
        self.smoothed.keys().cloned().collect()
    }
    pub fn is_idle(&self) -> bool {
        self.smoothed.is_empty()
    }
}

/// Guide shown in UI: list keyboard-only actions for the current layout.
pub fn touch_guidance(project: &Project) -> Vec<String> {
    let cfg = &project.touch;
    if cfg.is_default() {
        return gameplay_actions(project);
    }
    uncovered_actions(project, cfg)
}

pub fn action_is_covered(cfg: &TouchConfig, action: &str) -> bool {
    covered_actions(cfg).contains(action)
}
