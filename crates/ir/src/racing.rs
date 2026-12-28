//! Stage 23 racing template: arcade vehicle tuning, seeded spline track/checkpoints,
//! racing-line AI metadata, lap simulation, camera/touch settings and template recipe.

use crate::state_ui::{default_menus, HudWidget, SaveConfig, StateUiConfig, VariableDef};
use crate::terrain::splitmix64;
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const RACING_TEMPLATE_ID: &str = "racing-template-v1";
pub const RACING_TEMPLATE_VERSION: u32 = 1;
pub const HANDLING_PRESETS: [&str; 3] = ["arcade", "drift", "sim_lite"];
pub const VEHICLE_KINDS: [&str; 3] = ["car", "bike", "kart"];
pub const CAMERA_MODES: [&str; 2] = ["chase", "hood"];

fn default_true() -> bool {
    true
}
fn default_v() -> u32 {
    RACING_TEMPLATE_VERSION
}
fn default_preset() -> String {
    "arcade".into()
}
fn default_kind() -> String {
    "car".into()
}
fn default_max_speed() -> f64 {
    34.0
}
fn default_accel() -> f64 {
    15.0
}
fn default_brake() -> f64 {
    24.0
}
fn default_steer() -> f64 {
    1.6
}
fn default_grip() -> f64 {
    7.0
}
fn default_drift_grip() -> f64 {
    2.0
}
fn default_boost_force() -> f64 {
    14.0
}
fn default_boost_energy() -> f64 {
    100.0
}
fn default_air_control() -> f64 {
    0.25
}
fn default_reset_height() -> f64 {
    -4.0
}
fn default_track_seed() -> u64 {
    23
}
fn default_road_width() -> f64 {
    9.0
}
fn default_banking() -> f64 {
    6.0
}
fn default_samples() -> u32 {
    24
}
fn default_laps() -> u32 {
    3
}
fn default_countdown() -> f64 {
    3.0
}
fn default_checkpoint_radius() -> f64 {
    9.0
}
fn default_wrong_way_dot() -> f64 {
    -0.25
}
fn default_shortcut_ratio() -> f64 {
    0.75
}
fn default_cam_distance() -> f64 {
    6.5
}
fn default_cam_height() -> f64 {
    2.4
}
fn default_cam_fov() -> f64 {
    65.0
}
fn default_kick_amount() -> f64 {
    12.0
}
fn default_ai_skill() -> f64 {
    0.82
}
fn default_ai_offset() -> f64 {
    2.0
}
fn default_rubber_band() -> f64 {
    0.35
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VehicleTuning {
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_max_speed")]
    pub max_speed: f64,
    #[serde(default = "default_accel")]
    pub acceleration: f64,
    #[serde(default = "default_brake")]
    pub braking: f64,
    #[serde(default = "default_steer")]
    pub steering: f64,
    #[serde(default = "default_grip")]
    pub grip: f64,
    #[serde(default = "default_drift_grip")]
    pub drift_grip: f64,
    #[serde(default = "default_boost_force")]
    pub boost_force: f64,
    #[serde(default = "default_boost_energy")]
    pub boost_energy: f64,
    #[serde(default = "default_air_control")]
    pub airborne_control: f64,
    #[serde(default = "default_reset_height")]
    pub reset_below_y: f64,
    #[serde(default = "default_color_body")]
    pub body_color: String,
    #[serde(default = "default_color_accent")]
    pub accent_color: String,
    #[serde(default = "default_color_wheel")]
    pub wheel_color: String,
    #[serde(default)]
    pub model_asset_id: Option<String>,
    #[serde(default)]
    pub engine_audio_asset_id: Option<String>,
}
fn default_color_body() -> String {
    "#d64545".into()
}
fn default_color_accent() -> String {
    "#f5f5f5".into()
}
fn default_color_wheel() -> String {
    "#1f2328".into()
}
impl Default for VehicleTuning {
    fn default() -> Self {
        vehicle_preset("arcade", "car")
    }
}

pub fn vehicle_preset(preset: &str, kind: &str) -> VehicleTuning {
    let kind = if VEHICLE_KINDS.contains(&kind) {
        kind
    } else {
        "car"
    };
    let (body, accent, wheel) = match kind {
        "bike" => ("#2f8f6b", "#e8f5e9", "#111111"),
        "kart" => ("#f2b134", "#c0392b", "#222222"),
        _ => ("#d64545", "#f5f5f5", "#1f2328"),
    };
    let mut v = VehicleTuning {
        preset: if HANDLING_PRESETS.contains(&preset) {
            preset
        } else {
            "arcade"
        }
        .into(),
        kind: kind.into(),
        max_speed: default_max_speed(),
        acceleration: default_accel(),
        braking: default_brake(),
        steering: default_steer(),
        grip: default_grip(),
        drift_grip: default_drift_grip(),
        boost_force: default_boost_force(),
        boost_energy: default_boost_energy(),
        airborne_control: default_air_control(),
        reset_below_y: default_reset_height(),
        body_color: body.into(),
        accent_color: accent.into(),
        wheel_color: wheel.into(),
        model_asset_id: None,
        engine_audio_asset_id: None,
    };
    match preset {
        "drift" => {
            v.max_speed = 31.0;
            v.acceleration = 13.0;
            v.steering = 1.9;
            v.grip = 5.2;
            v.drift_grip = 1.2;
            v.boost_force = 12.0;
        }
        "sim_lite" => {
            v.max_speed = 37.0;
            v.acceleration = 11.0;
            v.braking = 28.0;
            v.steering = 1.35;
            v.grip = 8.5;
            v.drift_grip = 4.0;
            v.boost_force = 10.0;
            v.airborne_control = 0.15;
        }
        _ => {}
    }
    if kind == "bike" {
        v.max_speed += 2.0;
        v.steering = (v.steering * 1.12).min(2.6);
        v.grip -= 0.4;
    } else if kind == "kart" {
        v.max_speed -= 3.0;
        v.acceleration += 2.0;
        v.steering = (v.steering * 1.15).min(2.6);
    }
    v
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RaceCheckpoint {
    pub id: String,
    #[serde(default)]
    pub sample_index: u32,
    #[serde(default = "default_checkpoint_radius")]
    pub radius: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackConfig {
    #[serde(default = "default_track_seed")]
    pub seed: u64,
    #[serde(default = "default_road_width")]
    pub road_width: f64,
    #[serde(default = "default_banking")]
    pub banking_deg: f64,
    #[serde(default = "default_samples")]
    pub sample_count: u32,
    #[serde(default = "default_true")]
    pub closed_loop: bool,
    #[serde(default = "default_true")]
    pub flatten_terrain: bool,
    pub control_points: Vec<[f64; 3]>,
    #[serde(default)]
    pub checkpoints: Vec<RaceCheckpoint>,
    #[serde(default)]
    pub start_finish_sample: u32,
    #[serde(default = "default_laps")]
    pub laps: u32,
    #[serde(default = "default_countdown")]
    pub countdown_secs: f64,
    #[serde(default = "default_wrong_way_dot")]
    pub wrong_way_dot: f64,
    #[serde(default = "default_shortcut_ratio")]
    pub shortcut_guard_ratio: f64,
}
impl Default for TrackConfig {
    fn default() -> Self {
        generate_track(
            default_track_seed(),
            default_road_width(),
            default_banking(),
            default_samples(),
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiRacer {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub node_id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_ai_skill")]
    pub skill: f64,
    /// Lateral offset from the centre racing line in metres.
    #[serde(default = "default_ai_offset")]
    pub line_offset: f64,
    #[serde(default = "default_rubber_band")]
    pub rubber_band: f64,
    #[serde(default = "default_color_body")]
    pub color: String,
}
impl Default for AiRacer {
    fn default() -> Self {
        Self {
            id: "ai-0".into(),
            name_fa: "راننده".into(),
            name_en: "Racer".into(),
            node_id: String::new(),
            kind: "car".into(),
            skill: 0.82,
            line_offset: 2.0,
            rubber_band: 0.35,
            color: "#3d7ed6".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RaceFlow {
    #[serde(default = "default_laps")]
    pub laps: u32,
    #[serde(default = "default_countdown")]
    pub countdown_secs: f64,
    #[serde(default = "default_true")]
    pub results_screen: bool,
    #[serde(default = "default_true")]
    pub ghost_stub: bool,
    #[serde(default)]
    pub difficulty_variable: String,
}
impl Default for RaceFlow {
    fn default() -> Self {
        Self {
            laps: default_laps(),
            countdown_secs: default_countdown(),
            results_screen: true,
            ghost_stub: true,
            difficulty_variable: "ai_difficulty".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RaceCamera {
    #[serde(default = "default_cam_mode")]
    pub mode: String,
    #[serde(default = "default_cam_distance")]
    pub distance: f64,
    #[serde(default = "default_cam_height")]
    pub height: f64,
    #[serde(default = "default_cam_fov")]
    pub fov: f64,
    #[serde(default = "default_true")]
    pub speed_fov_kick: bool,
    #[serde(default = "default_kick_amount")]
    pub kick_amount: f64,
    #[serde(default = "default_true")]
    pub replay_stub: bool,
}
fn default_cam_mode() -> String {
    "chase".into()
}
impl Default for RaceCamera {
    fn default() -> Self {
        Self {
            mode: "chase".into(),
            distance: default_cam_distance(),
            height: default_cam_height(),
            fov: default_cam_fov(),
            speed_fov_kick: true,
            kick_amount: default_kick_amount(),
            replay_stub: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RaceTouch {
    #[serde(default = "default_true")]
    pub buttons: bool,
    #[serde(default = "default_true")]
    pub tilt_stub: bool,
}
impl Default for RaceTouch {
    fn default() -> Self {
        Self {
            buttons: true,
            tilt_stub: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RacingConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_v")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_node_id: String,
    #[serde(default)]
    pub vehicle: VehicleTuning,
    #[serde(default)]
    pub track: TrackConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ai_racers: Vec<AiRacer>,
    #[serde(default)]
    pub race: RaceFlow,
    #[serde(default)]
    pub camera: RaceCamera,
    #[serde(default)]
    pub touch: RaceTouch,
}
impl Default for RacingConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: RACING_TEMPLATE_VERSION,
            variant: String::new(),
            player_node_id: String::new(),
            vehicle: VehicleTuning::default(),
            track: TrackConfig::default(),
            ai_racers: Vec::new(),
            race: RaceFlow::default(),
            camera: RaceCamera::default(),
            touch: RaceTouch::default(),
        }
    }
}
impl RacingConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.player_node_id.is_empty()
            && self.vehicle == VehicleTuning::default()
            && self.track == TrackConfig::default()
            && self.ai_racers.is_empty()
            && self.race == RaceFlow::default()
            && self.camera == RaceCamera::default()
            && self.touch == RaceTouch::default()
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty()
    }
}

pub fn generate_track(
    seed: u64,
    road_width: f64,
    banking_deg: f64,
    sample_count: u32,
) -> TrackConfig {
    let mut s = seed ^ 0x9e3779b97f4a7c15;
    let mut control_points = Vec::new();
    let ctrl = 8u32;
    for i in 0..ctrl {
        let a = (i as f64 / ctrl as f64) * std::f64::consts::TAU;
        s = splitmix64(s);
        let r = 30.0 + (s % 1000) as f64 / 1000.0 * 9.0;
        let x = a.cos() * r;
        let z = a.sin() * r * 0.68;
        control_points.push([
            (x * 1000.0).round() / 1000.0,
            0.0,
            (z * 1000.0).round() / 1000.0,
        ]);
    }
    let sc = sample_count.clamp(8, 64);
    let mut checkpoints = Vec::new();
    let cp_count = 6u32;
    for k in 0..cp_count {
        let idx = (k * sc) / cp_count;
        checkpoints.push(RaceCheckpoint {
            id: format!("cp-{k}"),
            sample_index: idx,
            radius: (road_width * 0.85).max(4.0),
        });
    }
    TrackConfig {
        seed,
        road_width: road_width.clamp(4.0, 24.0),
        banking_deg: banking_deg.clamp(-12.0, 12.0),
        sample_count: sc,
        closed_loop: true,
        flatten_terrain: true,
        control_points,
        checkpoints,
        start_finish_sample: 0,
        laps: default_laps(),
        countdown_secs: default_countdown(),
        wrong_way_dot: default_wrong_way_dot(),
        shortcut_guard_ratio: default_shortcut_ratio(),
    }
}

pub fn catmull(p0: [f64; 3], p1: [f64; 3], p2: [f64; 3], p3: [f64; 3], t: f64) -> [f64; 3] {
    let t2 = t * t;
    let t3 = t2 * t;
    let mut out = [0.0; 3];
    for i in 0..3 {
        out[i] = 0.5
            * ((2.0 * p1[i])
                + (-p0[i] + p2[i]) * t
                + (2.0 * p0[i] - 5.0 * p1[i] + 4.0 * p2[i] - p3[i]) * t2
                + (-p0[i] + 3.0 * p1[i] - 3.0 * p2[i] + p3[i]) * t3);
    }
    out
}

/// Closed Catmull-Rom samples along the track control polygon.
pub fn track_samples(track: &TrackConfig) -> Vec<[f64; 3]> {
    let n = track.control_points.len();
    if n < 4 {
        return Vec::new();
    }
    let count = track.sample_count.clamp(8, 64) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let u = i as f64 / count as f64 * n as f64;
        let seg = u.floor() as usize;
        let t = u - seg as f64;
        let p0 = track.control_points[(seg + n - 1) % n];
        let p1 = track.control_points[seg % n];
        let p2 = track.control_points[(seg + 1) % n];
        let p3 = track.control_points[(seg + 2) % n];
        out.push(catmull(p0, p1, p2, p3, t));
    }
    out
}

pub fn race_samples(track: &TrackConfig) -> Vec<[f64; 3]> {
    track_samples(track)
}

pub fn race_checkpoint_indices(track: &TrackConfig) -> Vec<u32> {
    track.checkpoints.iter().map(|c| c.sample_index).collect()
}

pub fn racing_line(track: &TrackConfig, offset: f64) -> Vec<[f64; 3]> {
    let pts = track_samples(track);
    let n = pts.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let dx = next[0] - prev[0];
        let dz = next[2] - prev[2];
        let len = (dx * dx + dz * dz).sqrt().max(0.0001);
        let nx = -dz / len;
        let nz = dx / len;
        out.push([pts[i][0] + nx * offset, 0.0, pts[i][2] + nz * offset]);
    }
    out
}

pub fn track_hash(track: &TrackConfig) -> String {
    crate::hash_bytes(serde_json::to_string(track).unwrap_or_default().as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LapValidation {
    pub valid: bool,
    pub laps_completed: u32,
    pub expected_checkpoints: Vec<u32>,
    pub passed: Vec<u32>,
    pub wrong_way_events: u32,
    pub shortcut_rejected: u32,
    pub lap_time_secs: f64,
    pub total_time_secs: f64,
    pub message_fa: String,
    pub message_en: String,
}

/// Exact checkpoint-order simulation: checkpoints must be passed in cyclic
/// increasing order; skipping ahead is rejected as a shortcut and a backwards
/// step counts as a wrong-way event. A completed cycle increments lap count
/// and records cumulative time computed from `step_secs`.
pub fn simulate_lap(
    track: &TrackConfig,
    passed: &[u32],
    step_secs: f64,
    laps: u32,
) -> LapValidation {
    let expected: Vec<u32> = track.checkpoints.iter().map(|c| c.sample_index).collect();
    let mut valid = expected.len() >= 2;
    let mut wrong_way = 0u32;
    let mut shortcuts = 0u32;
    // The car starts on the start/finish line, so the first checkpoint to
    // cross is the one after start; crossing cp0 later completes a lap.
    let mut next_cp: usize = if expected.len() >= 2 { 1 } else { 0 };
    let mut laps_done = 0u32;
    let mut lap_time = 0.0;
    let mut lapsed_steps = 0u32;
    let mut total = 0.0;
    let mut step = 0u32;
    for &idx in passed {
        step += 1;
        total += step_secs;
        if expected.is_empty() {
            valid = false;
            break;
        }
        let exp_pos = expected.iter().position(|&e| e == idx);
        let Some(pos) = exp_pos else {
            valid = false;
            continue;
        };
        if pos == next_cp {
            if pos == 0 && step > 1 {
                laps_done += 1;
                let dur_steps = step - lapsed_steps;
                lapsed_steps = step;
                if laps_done <= laps {
                    lap_time = dur_steps as f64 * step_secs;
                }
            }
            next_cp = (next_cp + 1) % expected.len();
        } else if pos == (next_cp + expected.len() - 1) % expected.len() {
            wrong_way += 1;
        } else {
            shortcuts += 1;
            valid = false;
        }
    }
    let ok = valid && laps_done >= laps && shortcuts == 0;
    LapValidation {
        valid: ok,
        laps_completed: laps_done,
        expected_checkpoints: expected,
        passed: passed.to_vec(),
        wrong_way_events: wrong_way,
        shortcut_rejected: shortcuts,
        lap_time_secs: if ok { lap_time } else { 0.0 },
        total_time_secs: if ok { total } else { 0.0 },
        message_fa: if ok {
            format!(
                "دور کامل شد: {} دور، زمان آخرین دور {} ثانیه، ترتیب ایست بازرسی درست.",
                laps_done, lap_time
            )
        } else {
            format!(
                "دور کامل نیست ({} دور، میان‌بر ردشده {}، مسیر اشتباه {}).",
                laps_done, shortcuts, wrong_way
            )
        },
        message_en: if ok {
            format!(
                "Lap valid: {} laps, last lap {} s, checkpoint order exact.",
                laps_done, lap_time
            )
        } else {
            format!(
                "Lap invalid ({} laps, shortcuts rejected {}, wrong-way {}).",
                laps_done, shortcuts, wrong_way
            )
        },
    }
}

pub fn racing_library() -> Value {
    serde_json::json!({
        "templateId": RACING_TEMPLATE_ID,
        "templateVersion": RACING_TEMPLATE_VERSION,
        "variants": [
            {
                "id": "circuit",
                "nameFa": "پیست مدار بسته",
                "nameEn": "Closed circuit",
                "summaryFa": "پیست پیوستهٔ ساخته‌شده از spline با ۶ ایست بازرسی، خط شروع/پایان، ۳ رقیب هوش مصنوعی، HUD و منوی مسابقه.",
                "summaryEn": "Continuous spline circuit with 6 checkpoints, start/finish, 3 AI racers, HUD and race menu."
            }
        ],
        "handlingPresets": HANDLING_PRESETS,
        "vehicleKinds": VEHICLE_KINDS,
        "cameraModes": CAMERA_MODES,
        "vehicleDefaults": VehicleTuning::default(),
        "cameraDefaults": RaceCamera::default(),
        "raceDefaults": RaceFlow::default(),
        "touchDefaults": RaceTouch::default(),
        "weakAiBudget": 4,
        "weakTargetFps": 30,
    })
}

fn issue(code: &str, sev: IssueSeverity, path: String, fa: String, en: String) -> ValidationIssue {
    ValidationIssue {
        severity: sev,
        code: code.into(),
        node_id: None,
        path,
        message_fa: fa,
        message_en: en,
    }
}

fn hex_ok(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

pub fn validate_track(track: &TrackConfig) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    if !(4.0..=24.0).contains(&track.road_width) || !(-12.0..=12.0).contains(&track.banking_deg) {
        out.push(issue(
            "RACE_TRACK_WIDTH",
            IssueSeverity::Error,
            "racing.track".into(),
            "عرض جاده باید ۴ تا ۲۴ متر و شیب پیچ ۱۲- تا ۱۲+ درجه باشه.".into(),
            "Road width must be 4–24 m and banking between -12° and 12°.".into(),
        ));
    }
    if track.control_points.len() < 4 || !(8..=64).contains(&track.sample_count) {
        out.push(issue(
            "RACE_TRACK_POINTS",
            IssueSeverity::Error,
            "racing.track".into(),
            "مسیر باید حداقل ۴ نقطهٔ کنترل و ۸ تا ۶۴ نمونه داشته باشه.".into(),
            "Track needs at least 4 control points and 8–64 samples.".into(),
        ));
    } else {
        let first = track.control_points[0];
        let last = *track.control_points.last().unwrap();
        let gap = ((first[0] - last[0]).powi(2) + (first[2] - last[2]).powi(2)).sqrt();
        if !track.closed_loop || gap > 80.0 {
            out.push(issue(
                "RACE_TRACK_CLOSED",
                IssueSeverity::Error,
                "racing.track.closedLoop".into(),
                "مسیر مسابقه باید حلقهٔ بسته باشه.".into(),
                "The race track must be a closed loop.".into(),
            ));
        }
    }
    if track.checkpoints.len() < 2 {
        out.push(issue(
            "RACE_CHECKPOINTS",
            IssueSeverity::Error,
            "racing.track.checkpoints".into(),
            "پیست باید حداقل دو ایست بازرسی داشته باشه.".into(),
            "The track needs at least two checkpoints.".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut prev = 0u32;
    for (i, cp) in track.checkpoints.iter().enumerate() {
        if cp.id.trim().is_empty()
            || !seen.insert(cp.sample_index)
            || cp.sample_index >= track.sample_count
            || (i > 0 && cp.sample_index <= prev)
            || !(2.0..=30.0).contains(&cp.radius)
        {
            out.push(issue(
                "RACE_CHECKPOINT_ORDER",
                IssueSeverity::Error,
                format!("racing.track.checkpoints[{i}]"),
                format!(
                    "ایست بازرسی «{}» نامعتبره یا ترتیبان با spline نمی‌خونه.",
                    cp.id
                ),
                format!(
                    "Checkpoint \"{}\" is invalid or out of spline order.",
                    cp.id
                ),
            ));
        }
        prev = cp.sample_index;
    }
    if track.start_finish_sample >= track.sample_count {
        out.push(issue(
            "RACE_START_FINISH",
            IssueSeverity::Error,
            "racing.track.startFinishSample".into(),
            "خط شروع/پایان خارج از محدودهٔ spline است.".into(),
            "Start/finish sample is outside the spline range.".into(),
        ));
    }
    if track.laps == 0 || track.laps > 99 || !(0.5..=10.0).contains(&track.countdown_secs) {
        out.push(issue(
            "RACE_FLOW_RANGE",
            IssueSeverity::Error,
            "racing.track".into(),
            "تعداد دور یا زمان شمارش معکوس نامعتبره.".into(),
            "Lap count or countdown duration is invalid.".into(),
        ));
    }
    if !(-1.0..=0.0).contains(&track.wrong_way_dot)
        || !(0.3..=1.0).contains(&track.shortcut_guard_ratio)
    {
        out.push(issue(
            "RACE_GUARDS",
            IssueSeverity::Error,
            "racing.track".into(),
            "آستانهٔ مسیر اشتباه یا نگهبان میان‌بر نامعتبره.".into(),
            "Wrong-way threshold or shortcut guard is invalid.".into(),
        ));
    }
    out
}

pub fn validate_racing(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let c = &project.racing;
    if c.is_default() {
        return out;
    }
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    if c.template_version > 99 {
        out.push(issue(
            "RACE_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "racing.templateVersion".into(),
            "نسخهٔ قالب مسابقه نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Racing template version cannot exceed 99.".into(),
        ));
    }
    if c.is_active() {
        if !node_ids.contains(c.player_node_id.as_str()) || c.player_node_id.is_empty() {
            out.push(issue(
                "RACE_PLAYER",
                IssueSeverity::Error,
                "racing.playerNodeId".into(),
                "خودروی بازیکن در صحنه پیدا نشد.".into(),
                "The player vehicle was not found in the scene.".into(),
            ));
        }
        let v = &c.vehicle;
        if !HANDLING_PRESETS.contains(&v.preset.as_str())
            || !VEHICLE_KINDS.contains(&v.kind.as_str())
            || !(8.0..=90.0).contains(&v.max_speed)
            || !(2.0..=60.0).contains(&v.acceleration)
            || !(4.0..=80.0).contains(&v.braking)
            || !(0.5..=3.0).contains(&v.steering)
            || !(1.0..=16.0).contains(&v.grip)
            || !(0.3..=12.0).contains(&v.drift_grip)
            || !(0.0..=60.0).contains(&v.boost_force)
            || !(10.0..=300.0).contains(&v.boost_energy)
            || !(0.0..=1.0).contains(&v.airborne_control)
            || !(-50.0..=-1.0).contains(&v.reset_below_y)
            || !hex_ok(&v.body_color)
            || !hex_ok(&v.accent_color)
            || !hex_ok(&v.wheel_color)
        {
            out.push(issue(
                "RACE_VEHICLE_RANGE",
                IssueSeverity::Error,
                "racing.vehicle".into(),
                "تنظیمات خودرو خارج از محدوده یا رنگ‌هاش نامعتبره.".into(),
                "Vehicle tuning is out of range or its colours are invalid.".into(),
            ));
        }
        if let Some(id) = &v.model_asset_id {
            if !id.is_empty() && !project.assets.iter().any(|a| a.id == *id) {
                out.push(issue(
                    "RACE_VEHICLE_ASSET",
                    IssueSeverity::Error,
                    "racing.vehicle.modelAssetId".into(),
                    format!("دارایی مدل خودرو «{id}» در پروژه نیست."),
                    format!("Vehicle model asset \"{id}\" is not in the project."),
                ));
            }
        }
        if let Some(id) = &v.engine_audio_asset_id {
            if !id.is_empty() && !project.assets.iter().any(|a| a.id == *id) {
                out.push(issue(
                    "RACE_VEHICLE_ASSET",
                    IssueSeverity::Error,
                    "racing.vehicle.engineAudioAssetId".into(),
                    format!("دارایی صدای موتور «{id}» در پروژه نیست."),
                    format!("Engine audio asset \"{id}\" is not in the project."),
                ));
            }
        }
        out.extend(validate_track(&c.track));
        let mut ai_ids = BTreeSet::new();
        for (i, r) in c.ai_racers.iter().enumerate() {
            if r.id.trim().is_empty()
                || !ai_ids.insert(r.id.as_str())
                || !node_ids.contains(r.node_id.as_str())
                || !(0.1..=1.0).contains(&r.skill)
                || !(-(c.track.road_width * 0.45)..=(c.track.road_width * 0.45))
                    .contains(&r.line_offset)
                || !(0.0..=1.0).contains(&r.rubber_band)
                || !hex_ok(&r.color)
            {
                out.push(issue(
                    "RACE_AI_RACER",
                    IssueSeverity::Error,
                    format!("racing.aiRacers[{i}]"),
                    format!("رقیب «{}» تنظیمات یا جسم نامعتبر داره.", r.id),
                    format!("AI racer \"{}\" has invalid settings or entity.", r.id),
                ));
            }
        }
        if c.ai_racers.len() > 4 {
            out.push(issue(
                "RACE_AI_BUDGET",
                IssueSeverity::Warning,
                "racing.aiRacers".into(),
                format!(
                    "{} رقیب هوش مصنوعی داری ولی بودجهٔ سبک ۴ تاست.",
                    c.ai_racers.len()
                ),
                format!(
                    "{} AI racers exceeds the weak budget of 4.",
                    c.ai_racers.len()
                ),
            ));
        }
        let cam = &c.camera;
        if !CAMERA_MODES.contains(&cam.mode.as_str())
            || !(3.0..=15.0).contains(&cam.distance)
            || !(0.8..=8.0).contains(&cam.height)
            || !(40.0..=110.0).contains(&cam.fov)
            || !(0.0..=30.0).contains(&cam.kick_amount)
        {
            out.push(issue(
                "RACE_CAMERA_RANGE",
                IssueSeverity::Error,
                "racing.camera".into(),
                "تنظیمات دوربین مسابقه نامعتبره.".into(),
                "Race camera settings are invalid.".into(),
            ));
        }
        if c.race.laps != c.track.laps {
            out.push(issue(
                "RACE_LAPS_MISMATCH",
                IssueSeverity::Warning,
                "racing.race.laps".into(),
                "تعداد دور جریان مسابقه با پیست یکسان نیست؛ مقدار پیست استفاده می‌شه.".into(),
                "Race flow laps differ from track laps; the track value is used.".into(),
            ));
        }
    }
    out
}

pub fn upgrade_racing_template_preserving_edits(project: &mut Project) -> Vec<String> {
    let mut changes = Vec::new();
    if project.racing.template_version < RACING_TEMPLATE_VERSION {
        project.racing.template_version = RACING_TEMPLATE_VERSION;
        changes.push("templateVersion".into());
    }
    changes
}

fn box_mesh(w: f64, h: f64, d: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Box { size: [w, h, d] },
    }
}
fn mat(color: &str, roughness: f64, metalness: f64) -> Component {
    Component::Material {
        color: color.into(),
        roughness,
        metalness,
        emissive: "#000000".into(),
        emissive_strength: 0.0,
        texture_asset_id: None,
        transparency: 0.0,
        uv_scale: 1.0,
    }
}
fn collider_box(size: [f64; 3], trigger: bool, layer: &str) -> Component {
    Component::Collider {
        shape: "box".into(),
        size,
        radius: size[0].min(size[2]) * 0.5,
        height: size[1],
        trigger,
        layer: layer.into(),
    }
}
fn static_body() -> Component {
    Component::RigidBody {
        body_type: "static".into(),
        mass: 1.0,
        friction: 0.8,
        gravity_scale: 1.0,
        moving: None,
    }
}

pub struct RacingTemplateRecipe {
    pub scene: Scene,
    pub state_ui: StateUiConfig,
    pub racing: RacingConfig,
}

pub fn build_racing_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    seed: u64,
) -> RacingTemplateRecipe {
    let variant = if variant.is_empty() {
        "circuit"
    } else {
        variant
    };
    let sid =
        |name: &str| crate::templates::stable_id(&format!("{project_id}:race-{variant}"), name);
    let track = generate_track(seed, 9.0, 6.0, 24);
    let samples = track_samples(&track);
    let n = samples.len();
    let width = track.road_width;
    let mut nodes = Vec::new();
    // Grass ground beneath the circuit.
    nodes.push(Node {
        id: sid("ground"),
        parent_id: None,
        name: "Race ground".into(),
        transform: Transform::at(0.0, -0.55, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            box_mesh(160.0, 0.5, 160.0),
            mat("#3f6d44", 0.9, 0.0),
            collider_box([160.0, 0.5, 160.0], false, "World"),
            static_body(),
        ],
        visible: true,
        locked: false,
        tags: vec!["race_ground".into(), "ground".into()],
    });
    // Road segments + barriers from the closed spline.
    for i in 0..n {
        let a = samples[i];
        let b = samples[(i + 1) % n];
        let dx = b[0] - a[0];
        let dz = b[2] - a[2];
        let len = (dx * dx + dz * dz).sqrt().max(0.5);
        let mx = (a[0] + b[0]) * 0.5;
        let mz = (a[2] + b[2]) * 0.5;
        let yaw = dx.atan2(dz).to_degrees();
        nodes.push(Node {
            id: sid(&format!("road-{i}")),
            parent_id: None,
            name: format!("Road {i}"),
            transform: Transform {
                position: [mx, 0.05, mz],
                rotation_euler_deg: [0.0, yaw, track.banking_deg * 0.35],
                scale: [1.0, 1.0, 1.0],
            },
            kind: NodeKind::Platform,
            components: vec![
                box_mesh(width, 0.3, len + 0.35),
                mat("#3c3f46", 0.86, 0.05),
                collider_box([width, 0.3, len + 0.35], false, "World"),
                static_body(),
            ],
            visible: true,
            locked: false,
            tags: vec!["race_road".into()],
        });
        let nx = -dz / len;
        let nz = dx / len;
        for (side, sign) in [("l", -1.0), ("r", 1.0)] {
            let off = width * 0.5 + 0.28;
            nodes.push(Node {
                id: sid(&format!("barrier-{i}-{side}")),
                parent_id: None,
                name: format!("Barrier {i}{side}"),
                transform: Transform {
                    position: [mx + nx * off * sign, 0.55, mz + nz * off * sign],
                    rotation_euler_deg: [0.0, yaw, 0.0],
                    scale: [1.0, 1.0, 1.0],
                },
                kind: NodeKind::Platform,
                components: vec![
                    box_mesh(0.32, 0.8, len + 0.3),
                    mat(if i % 2 == 0 { "#f5f5f5" } else { "#d64545" }, 0.55, 0.05),
                    collider_box([0.32, 0.8, len + 0.3], false, "World"),
                    static_body(),
                ],
                visible: true,
                locked: false,
                tags: vec!["race_barrier".into()],
            });
        }
    }
    // Checkpoint trigger gates and start/finish gantry.
    for (i, cp) in track.checkpoints.iter().enumerate() {
        let idx = (cp.sample_index as usize) % n;
        let p = samples[idx];
        let next = samples[(idx + 1) % n];
        let yaw = (next[0] - p[0]).atan2(next[2] - p[2]).to_degrees();
        let is_start = cp.sample_index == track.start_finish_sample;
        nodes.push(Node {
            id: sid(&format!("checkpoint-{i}")),
            parent_id: None,
            name: if is_start {
                format!("Start finish {i}")
            } else {
                format!("Checkpoint {i}")
            },
            transform: Transform {
                position: [p[0], 1.0, p[2]],
                rotation_euler_deg: [0.0, yaw, 0.0],
                scale: [1.0, 1.0, 1.0],
            },
            kind: NodeKind::Trigger,
            components: vec![
                box_mesh(width, 0.12, 0.3),
                mat(if is_start { "#ffd54f" } else { "#4fc3f7" }, 0.4, 0.1),
                collider_box([width, 2.2, 0.8], true, "Trigger"),
            ],
            visible: true,
            locked: false,
            tags: vec![
                if is_start {
                    "race_start_finish".into()
                } else {
                    "race_checkpoint".into()
                },
                format!("cp:{i}"),
                format!("sample:{}", cp.sample_index),
            ],
        });
        if is_start {
            let dx = next[0] - p[0];
            let dz = next[2] - p[2];
            let dl = (dx * dx + dz * dz).sqrt().max(0.001);
            let nx = -dz / dl;
            let nz = dx / dl;
            for (name, sign) in [("post-l", -1.0), ("post-r", 1.0)] {
                nodes.push(Node {
                    id: sid(name),
                    parent_id: None,
                    name: name.to_string(),
                    transform: Transform::at(
                        p[0] + nx * width * 0.5 * sign,
                        2.0,
                        p[2] + nz * width * 0.5 * sign,
                    ),
                    kind: NodeKind::Prop,
                    components: vec![box_mesh(0.35, 4.0, 0.35), mat("#ffd54f", 0.5, 0.2)],
                    visible: true,
                    locked: false,
                    tags: vec!["race_gantry".into()],
                });
            }
        }
    }
    // Lighting.
    nodes.push(Node {
        id: sid("sun"),
        parent_id: None,
        name: "Race sun".into(),
        transform: Transform::default(),
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "directional".into(),
            color: [1.0, 0.95, 0.85],
            intensity: 1.1,
            range: 80.0,
            shadows: true,
            direction: [-48.0, -32.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec!["race_light".into()],
    });
    // Player vehicle.
    let start = samples[track.start_finish_sample as usize % n];
    let next = samples[(track.start_finish_sample as usize + 1) % n];
    let start_yaw = (next[0] - start[0]).atan2(next[2] - start[2]).to_degrees();
    let player_id = sid("player-car");
    let vehicle = vehicle_preset("arcade", "car");
    nodes.push(Node {
        id: player_id.clone(),
        parent_id: None,
        name: "Player car".into(),
        transform: Transform {
            position: [start[0], 0.65, start[2]],
            rotation_euler_deg: [0.0, start_yaw, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Character,
        components: vec![
            box_mesh(1.7, 0.65, 3.4),
            mat(&vehicle.body_color, 0.35, 0.35),
            collider_box([1.7, 0.8, 3.4], false, "Player"),
            Component::Character {
                speed: 12.0,
                run_speed: 20.0,
                accel: 18.0,
                jump_height: 1.0,
                gravity: 22.0,
                coyote_time: 0.1,
                jump_buffer: 0.1,
                step_offset: 0.2,
                slope_limit_deg: 45.0,
                camera_follow: false,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["race_player".into(), "player".into()],
    });
    // AI racers as visible vehicle entities; RaceRuntime follows the spline line.
    let ai_colors = ["#3d7ed6", "#7ac74f", "#f2b134"];
    let mut ai_racers = Vec::new();
    for i in 0..3usize {
        let node_id = sid(&format!("ai-car-{i}"));
        let p = samples[(i * 3 + 3) % n];
        let q = samples[(i * 3 + 4) % n];
        let yaw = (q[0] - p[0]).atan2(q[2] - p[2]).to_degrees();
        nodes.push(Node {
            id: node_id.clone(),
            parent_id: None,
            name: format!("AI racer {}", i + 1),
            transform: Transform {
                position: [p[0], 0.65, p[2]],
                rotation_euler_deg: [0.0, yaw, 0.0],
                scale: [1.0, 1.0, 1.0],
            },
            kind: NodeKind::Prop,
            components: vec![box_mesh(1.5, 0.55, 2.9), mat(ai_colors[i], 0.4, 0.25)],
            visible: true,
            locked: false,
            tags: vec!["race_ai".into()],
        });
        ai_racers.push(AiRacer {
            id: sid(&format!("ai-racer-{i}")),
            name_fa: format!("رقیب {}", i + 1),
            name_en: format!("Racer {}", i + 1),
            node_id,
            kind: if i == 1 { "kart".into() } else { "car".into() },
            skill: 0.78 + (i as f64) * 0.06,
            line_offset: (i as f64 - 1.0) * 2.2,
            rubber_band: 0.35,
            color: ai_colors[i].into(),
        });
    }
    // State UI HUD/menus/save from stage 17.
    let mut state_ui = StateUiConfig::default();
    let mkvar = |name: &str, default: Value| VariableDef {
        id: sid(&format!("var-{name}")),
        name: name.into(),
        kind: "number".into(),
        default,
        scope: "global".into(),
        entity_id: None,
        saveable: true,
        watched: true,
    };
    state_ui.variables = vec![
        mkvar("race_speed", serde_json::json!(0.0)),
        mkvar("race_lap", serde_json::json!(0.0)),
        mkvar("race_position", serde_json::json!(1.0)),
        mkvar("race_boost", serde_json::json!(100.0)),
        mkvar("ai_difficulty", serde_json::json!(0.82)),
    ];
    let mkw = |id: &str,
               kind: &str,
               var: &str,
               fa: &str,
               en: &str,
               anchor: &str,
               x: f64,
               y: f64,
               color: &str,
               max: f64| HudWidget {
        id: sid(id),
        kind: kind.into(),
        variable: var.into(),
        label_fa: fa.into(),
        label_en: en.into(),
        anchor: anchor.into(),
        x,
        y,
        width: 180.0,
        height: 44.0,
        color: color.into(),
        max,
        icon: String::new(),
        visible: true,
    };
    state_ui.hud.widgets = vec![
        mkw(
            "hud-lap", "counter", "race_lap", "دور", "Lap", "top_left", 24.0, 24.0, "#e8f7ff", 99.0,
        ),
        mkw(
            "hud-position",
            "counter",
            "race_position",
            "جایگاه",
            "Position",
            "top_left",
            220.0,
            24.0,
            "#ffd54f",
            8.0,
        ),
        mkw(
            "hud-speed",
            "counter",
            "race_speed",
            "سرعت",
            "Speed",
            "bottom_right",
            24.0,
            24.0,
            "#4fc3f7",
            999.0,
        ),
        mkw(
            "hud-boost",
            "bar",
            "race_boost",
            "بوست",
            "Boost",
            "bottom_left",
            24.0,
            24.0,
            "#ff8a3d",
            100.0,
        ),
    ];
    let mut menus = default_menus();
    if let Some(main) = menus.screens.iter_mut().find(|s| s.kind == "main") {
        main.title_fa = "روز مسابقه".into();
        main.title_en = "Race day".into();
    }
    state_ui.menus = menus;
    state_ui.save = SaveConfig {
        enabled: true,
        autosave: true,
        autosave_interval_secs: 60.0,
        slots: 3,
        saveable_entities: vec![player_id.clone()],
        format_version: 1,
    };
    let racing = RacingConfig {
        template_id: RACING_TEMPLATE_ID.into(),
        template_version: RACING_TEMPLATE_VERSION,
        variant: variant.into(),
        player_node_id: player_id,
        vehicle,
        track: track.clone(),
        ai_racers,
        race: RaceFlow {
            laps: track.laps,
            ..RaceFlow::default()
        },
        camera: RaceCamera::default(),
        touch: RaceTouch::default(),
    };
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "پیست مسابقه".into(),
        name_en: "Race circuit".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "day".into(),
            ambient_color: [0.62, 0.72, 0.9],
            ambient_energy: 0.55,
            sun_energy: 1.1,
            fog_enabled: false,
            ..Environment::default()
        },
        spawn_points: Vec::new(),
        terrain: None,
    };
    RacingTemplateRecipe {
        scene,
        state_ui,
        racing,
    }
}
