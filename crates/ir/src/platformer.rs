//! Stage 25 platformer deep: movement feel presets, dynamic platforms,
//! hazards, collectibles/economy, reachability validation, level flow and a
//! deterministic 3-level template.

use crate::state_ui::{default_menus, HudWidget, SaveConfig, StateUiConfig, VariableDef};
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const PLATFORMER_TEMPLATE_ID: &str = "platformer-template-v1";
pub const PLATFORMER_TEMPLATE_VERSION: u32 = 1;
pub const FEEL_PRESETS: [&str; 3] = ["tight", "floaty", "classic"];
pub const PLATFORM_KINDS: [&str; 5] = ["moving", "falling", "rotating", "bounce", "conveyor"];
pub const HAZARD_KINDS: [&str; 5] = ["spikes", "lava", "water", "crusher", "laser"];
pub const COLLECTIBLE_KINDS: [&str; 3] = ["coin", "star", "secret"];
pub const GRADES: [&str; 5] = ["S", "A", "B", "C", "fail"];

fn default_version() -> u32 {
    PLATFORMER_TEMPLATE_VERSION
}
fn default_true() -> bool {
    true
}
fn default_preset() -> String {
    "tight".into()
}
fn default_walk() -> f64 {
    4.5
}
fn default_run() -> f64 {
    7.4
}
fn default_accel() -> f64 {
    32.0
}
fn default_decel() -> f64 {
    28.0
}
fn default_jump_height() -> f64 {
    3.0
}
fn default_gravity() -> f64 {
    26.0
}
fn default_coyote() -> f64 {
    0.12
}
fn default_buffer() -> f64 {
    0.12
}
fn default_jump_cut() -> f64 {
    0.45
}
fn default_wall_slide() -> f64 {
    2.4
}
fn default_wall_jump_height() -> f64 {
    2.4
}
fn default_wall_push() -> f64 {
    5.5
}
fn default_dash_speed() -> f64 {
    18.0
}
fn default_dash_dist() -> f64 {
    5.0
}
fn default_air_control() -> f64 {
    0.65
}
fn default_max_fall() -> f64 {
    22.0
}
fn default_cam_dist() -> f64 {
    9.0
}
fn default_cam_height() -> f64 {
    3.2
}
fn default_lookahead() -> f64 {
    2.4
}
fn default_dead_zone_x() -> f64 {
    1.2
}
fn default_dead_zone_y() -> f64 {
    1.4
}
fn default_catchup() -> f64 {
    6.0
}
fn default_smoothing() -> f64 {
    8.0
}
fn default_fov() -> f64 {
    55.0
}
fn default_lives() -> u32 {
    3
}
fn default_damage() -> f64 {
    25.0
}
fn default_respawn_delay() -> f64 {
    0.6
}
fn default_speed() -> f64 {
    2.0
}
fn default_gap() -> f64 {
    4.0
}
fn default_grade_s() -> f64 {
    90.0
}
fn default_grade_a() -> f64 {
    70.0
}
fn default_grade_b() -> f64 {
    50.0
}
fn default_grade_c() -> f64 {
    25.0
}
fn default_par() -> f64 {
    30.0
}
fn default_coin_value() -> u32 {
    10
}
fn default_star_value() -> u32 {
    50
}
fn default_secret_value() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MovementTuning {
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default = "default_walk")]
    pub walk_speed: f64,
    #[serde(default = "default_run")]
    pub run_speed: f64,
    #[serde(default = "default_accel")]
    pub accel: f64,
    #[serde(default = "default_decel")]
    pub decel: f64,
    #[serde(default = "default_jump_height")]
    pub jump_height: f64,
    #[serde(default = "default_gravity")]
    pub gravity: f64,
    #[serde(default = "default_coyote")]
    pub coyote_time: f64,
    #[serde(default = "default_buffer")]
    pub jump_buffer: f64,
    #[serde(default = "default_true")]
    pub variable_jump: bool,
    #[serde(default = "default_jump_cut")]
    pub jump_cut_multiplier: f64,
    #[serde(default = "default_wall_slide")]
    pub wall_slide_speed: f64,
    #[serde(default = "default_wall_jump_height")]
    pub wall_jump_height: f64,
    #[serde(default = "default_wall_push")]
    pub wall_jump_push: f64,
    #[serde(default = "default_true")]
    pub dash_stub: bool,
    #[serde(default = "default_dash_speed")]
    pub dash_speed: f64,
    #[serde(default = "default_dash_dist")]
    pub dash_distance: f64,
    #[serde(default = "default_air_control")]
    pub air_control: f64,
    #[serde(default = "default_max_fall")]
    pub max_fall_speed: f64,
}
impl Default for MovementTuning {
    fn default() -> Self {
        movement_preset("tight")
    }
}

pub fn movement_preset(preset: &str) -> MovementTuning {
    let p = if FEEL_PRESETS.contains(&preset) {
        preset
    } else {
        "tight"
    };
    let mut m = MovementTuning {
        preset: p.into(),
        walk_speed: default_walk(),
        run_speed: default_run(),
        accel: default_accel(),
        decel: default_decel(),
        jump_height: default_jump_height(),
        gravity: default_gravity(),
        coyote_time: default_coyote(),
        jump_buffer: default_buffer(),
        variable_jump: true,
        jump_cut_multiplier: default_jump_cut(),
        wall_slide_speed: default_wall_slide(),
        wall_jump_height: default_wall_jump_height(),
        wall_jump_push: default_wall_push(),
        dash_stub: true,
        dash_speed: default_dash_speed(),
        dash_distance: default_dash_dist(),
        air_control: default_air_control(),
        max_fall_speed: default_max_fall(),
    };
    match preset {
        "floaty" => {
            m.walk_speed = 4.0;
            m.run_speed = 6.4;
            m.accel = 20.0;
            m.decel = 16.0;
            m.jump_height = 3.3;
            m.gravity = 16.0;
            m.coyote_time = 0.16;
            m.jump_buffer = 0.16;
            m.air_control = 0.8;
            m.jump_cut_multiplier = 0.55;
        }
        "classic" => {
            m.walk_speed = 4.2;
            m.run_speed = 7.0;
            m.accel = 36.0;
            m.decel = 36.0;
            m.jump_height = 2.8;
            m.gravity = 22.0;
            m.coyote_time = 0.1;
            m.jump_buffer = 0.1;
            m.air_control = 0.5;
            m.wall_jump_height = 2.2;
        }
        _ => {}
    }
    m
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformerCamera {
    #[serde(default = "default_true")]
    pub side_follow: bool,
    #[serde(default = "default_cam_dist")]
    pub distance: f64,
    #[serde(default = "default_cam_height")]
    pub height: f64,
    #[serde(default = "default_lookahead")]
    pub lookahead: f64,
    #[serde(default = "default_dead_zone_x")]
    pub dead_zone_x: f64,
    #[serde(default = "default_dead_zone_y")]
    pub dead_zone_y: f64,
    #[serde(default = "default_catchup")]
    pub vertical_catchup_speed: f64,
    #[serde(default = "default_smoothing")]
    pub smoothing: f64,
    #[serde(default = "default_fov")]
    pub fov: f64,
}
impl Default for PlatformerCamera {
    fn default() -> Self {
        Self {
            side_follow: true,
            distance: default_cam_dist(),
            height: default_cam_height(),
            lookahead: default_lookahead(),
            dead_zone_x: default_dead_zone_x(),
            dead_zone_y: default_dead_zone_y(),
            vertical_catchup_speed: default_catchup(),
            smoothing: default_smoothing(),
            fov: default_fov(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformDef {
    pub id: String,
    #[serde(default)]
    pub node_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub axis: [f64; 3],
    #[serde(default)]
    pub move_distance: f64,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default)]
    pub pause_secs: f64,
    #[serde(default)]
    pub path: Vec<[f64; 3]>,
    #[serde(default)]
    pub loop_path: bool,
    #[serde(default)]
    pub fall_delay: f64,
    #[serde(default)]
    pub respawn_secs: f64,
    #[serde(default)]
    pub rotate_speed_deg: f64,
    #[serde(default)]
    pub bounce_power: f64,
    #[serde(default)]
    pub conveyor_speed: f64,
    #[serde(default = "default_true")]
    pub carry_player: bool,
}
impl Default for PlatformDef {
    fn default() -> Self {
        Self {
            id: "plat-0".into(),
            node_id: String::new(),
            kind: "moving".into(),
            axis: [1.0, 0.0, 0.0],
            move_distance: 4.0,
            speed: 2.0,
            pause_secs: 0.4,
            path: Vec::new(),
            loop_path: false,
            fall_delay: 0.6,
            respawn_secs: 2.0,
            rotate_speed_deg: 20.0,
            bounce_power: 14.0,
            conveyor_speed: 2.5,
            carry_player: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HazardDef {
    pub id: String,
    #[serde(default)]
    pub node_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_damage")]
    pub damage: f64,
    #[serde(default = "default_true")]
    pub respawn: bool,
    #[serde(default)]
    pub knockback: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub active_secs: f64,
    #[serde(default)]
    pub period_secs: f64,
}
impl Default for HazardDef {
    fn default() -> Self {
        Self {
            id: "hazard-0".into(),
            node_id: String::new(),
            kind: "spikes".into(),
            damage: default_damage(),
            respawn: true,
            knockback: 3.0,
            width: 1.5,
            height: 0.8,
            active_secs: 0.8,
            period_secs: 2.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectibleDef {
    pub id: String,
    #[serde(default)]
    pub node_id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default = "default_coin_value")]
    pub value: u32,
    #[serde(default)]
    pub secret: bool,
}
impl Default for CollectibleDef {
    fn default() -> Self {
        Self {
            id: "pickup-0".into(),
            node_id: String::new(),
            kind: "coin".into(),
            value: 10,
            secret: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LevelGap {
    pub id: String,
    #[serde(default)]
    pub from_node_id: String,
    #[serde(default)]
    pub to_node_id: String,
    #[serde(default = "default_gap")]
    pub gap_x: f64,
    #[serde(default)]
    pub rise_y: f64,
    #[serde(default)]
    pub width: f64,
}
impl Default for LevelGap {
    fn default() -> Self {
        Self {
            id: "gap-0".into(),
            from_node_id: String::new(),
            to_node_id: String::new(),
            gap_x: default_gap(),
            rise_y: 0.0,
            width: 3.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformLevel {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub order: u32,
    #[serde(default)]
    pub difficulty: u32,
    #[serde(default)]
    pub seed: u64,
    #[serde(default = "default_par")]
    pub par_time_secs: f64,
    #[serde(default)]
    pub time_limit_secs: Option<f64>,
    #[serde(default)]
    pub unlock_after: Option<String>,
    #[serde(default)]
    pub start_node_id: String,
    #[serde(default)]
    pub goal_node_id: String,
    #[serde(default)]
    pub checkpoint_node_ids: Vec<String>,
    #[serde(default)]
    pub gaps: Vec<LevelGap>,
    #[serde(default)]
    pub platforms: Vec<PlatformDef>,
    #[serde(default)]
    pub hazards: Vec<HazardDef>,
    #[serde(default)]
    pub collectibles: Vec<CollectibleDef>,
    #[serde(default)]
    pub segment_count: u32,
    #[serde(default)]
    pub dense: bool,
}
impl Default for PlatformLevel {
    fn default() -> Self {
        Self {
            id: "level-1".into(),
            name_fa: "مرحلهٔ ۱".into(),
            name_en: "Level 1".into(),
            order: 1,
            difficulty: 1,
            seed: 25,
            par_time_secs: default_par(),
            time_limit_secs: None,
            unlock_after: None,
            start_node_id: String::new(),
            goal_node_id: String::new(),
            checkpoint_node_ids: Vec::new(),
            gaps: Vec::new(),
            platforms: Vec::new(),
            hazards: Vec::new(),
            collectibles: Vec::new(),
            segment_count: 0,
            dense: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EconomyConfig {
    #[serde(default = "default_coin_value")]
    pub coin_value: u32,
    #[serde(default = "default_star_value")]
    pub star_value: u32,
    #[serde(default = "default_secret_value")]
    pub secret_value: u32,
    #[serde(default = "default_grade_s")]
    pub grade_s: f64,
    #[serde(default = "default_grade_a")]
    pub grade_a: f64,
    #[serde(default = "default_grade_b")]
    pub grade_b: f64,
    #[serde(default = "default_grade_c")]
    pub grade_c: f64,
    #[serde(default = "default_true")]
    pub show_counter: bool,
    #[serde(default)]
    pub currency_fa: String,
    #[serde(default)]
    pub currency_en: String,
}
impl Default for EconomyConfig {
    fn default() -> Self {
        Self {
            coin_value: default_coin_value(),
            star_value: default_star_value(),
            secret_value: default_secret_value(),
            grade_s: default_grade_s(),
            grade_a: default_grade_a(),
            grade_b: default_grade_b(),
            grade_c: default_grade_c(),
            show_counter: true,
            currency_fa: "سکه".into(),
            currency_en: "Coins".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FlowConfig {
    #[serde(default = "default_true")]
    pub world_map_stub: bool,
    #[serde(default = "default_true")]
    pub level_select: bool,
    #[serde(default = "default_true")]
    pub speedrun_mode: bool,
    #[serde(default = "default_true")]
    pub timer_visible: bool,
    #[serde(default = "default_true")]
    pub ghost_stub: bool,
    #[serde(default = "default_true")]
    pub ghost_reuse_racing_model: bool,
    #[serde(default = "default_lives")]
    pub max_lives: u32,
    #[serde(default = "default_respawn_delay")]
    pub respawn_delay: f64,
    #[serde(default)]
    pub speedrun_target_secs: f64,
}
impl Default for FlowConfig {
    fn default() -> Self {
        Self {
            world_map_stub: true,
            level_select: true,
            speedrun_mode: true,
            timer_visible: true,
            ghost_stub: true,
            ghost_reuse_racing_model: true,
            max_lives: default_lives(),
            respawn_delay: default_respawn_delay(),
            speedrun_target_secs: 30.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatformerConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_node_id: String,
    #[serde(default)]
    pub movement: MovementTuning,
    #[serde(default)]
    pub camera: PlatformerCamera,
    #[serde(default)]
    pub levels: Vec<PlatformLevel>,
    #[serde(default)]
    pub economy: EconomyConfig,
    #[serde(default)]
    pub flow: FlowConfig,
    #[serde(default = "default_true")]
    pub touch_controls: bool,
}
impl Default for PlatformerConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: PLATFORMER_TEMPLATE_VERSION,
            variant: String::new(),
            player_node_id: String::new(),
            movement: MovementTuning::default(),
            camera: PlatformerCamera::default(),
            levels: Vec::new(),
            economy: EconomyConfig::default(),
            flow: FlowConfig::default(),
            touch_controls: true,
        }
    }
}
impl PlatformerConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.player_node_id.is_empty()
            && self.movement == MovementTuning::default()
            && self.camera == PlatformerCamera::default()
            && self.levels.is_empty()
            && self.economy == EconomyConfig::default()
            && self.flow == FlowConfig::default()
            && self.touch_controls
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JumpArc {
    pub jump_velocity: f64,
    pub air_time_secs: f64,
    pub max_height: f64,
    pub distance_flat: f64,
    pub walk_distance: f64,
}

/// Closed-form jump arc used by PlayerController/reachability validation.
/// `platformer_player.gd` measures the same constants through its real
/// physics step so validation and Play stay in sync.
pub fn simulate_jump(m: &MovementTuning) -> JumpArc {
    let gravity = m.gravity.max(0.1);
    let v = (2.0 * gravity * m.jump_height.max(0.1)).sqrt();
    // Mirror platformer_player.gd's fixed 60 Hz semi-implicit integration so
    // reachability validation equals the measured controller arc.
    let dt = 1.0 / 60.0;
    let mut vy = v;
    let mut y = 0.0f64;
    let mut max_y = 0.0f64;
    let mut t = 0.0f64;
    for _ in 0..900 {
        t += dt;
        vy -= gravity * dt;
        y += vy * dt;
        if y > max_y {
            max_y = y;
        }
        if vy < 0.0 && y <= 0.0 {
            break;
        }
    }
    JumpArc {
        jump_velocity: v,
        air_time_secs: t,
        max_height: max_y,
        distance_flat: m.run_speed * t,
        walk_distance: m.walk_speed * t,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CarryResult {
    pub platform_pos: [f64; 3],
    pub player_pos: [f64; 3],
    pub drift: f64,
    pub ok: bool,
}

/// Deterministic carrying rule: the player receives the exact platform
/// delta every step, so accumulated drift is zero by construction.
pub fn simulate_platform_carry(
    platform: &PlatformDef,
    start_offset: [f64; 3],
    steps: u32,
    dt: f64,
) -> CarryResult {
    let mut pp = [0.0f64; 3];
    let mut pl = start_offset;
    let dir = if platform.path.len() >= 2 {
        let a = platform.path[0];
        let b = platform.path[1];
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
    } else {
        platform.axis
    };
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let unit = if len > 0.0001 {
        [dir[0] / len, dir[1] / len, dir[2] / len]
    } else {
        [1.0, 0.0, 0.0]
    };
    let total = platform.move_distance.max(0.0);
    let period = (2.0 * total / platform.speed.max(0.1)).max(0.1);
    for i in 0..steps {
        let t = (i as f64 * dt) % period;
        let half = period * 0.5;
        let d = if t <= half {
            (t / half) * total
        } else {
            (1.0 - (t - half) / half) * total
        };
        let np = [unit[0] * d, unit[1] * d, unit[2] * d];
        if platform.carry_player {
            // Carry the exact platform offset so float accumulation cannot drift.
            pl = [
                start_offset[0] + np[0],
                start_offset[1] + np[1],
                start_offset[2] + np[2],
            ];
        }
        pp = np;
    }
    let expected = [
        start_offset[0] + pp[0],
        start_offset[1] + pp[1],
        start_offset[2] + pp[2],
    ];
    let drift = if platform.carry_player {
        ((pl[0] - expected[0]).powi(2)
            + (pl[1] - expected[1]).powi(2)
            + (pl[2] - expected[2]).powi(2))
        .sqrt()
    } else {
        0.0
    };
    CarryResult {
        platform_pos: pp,
        player_pos: pl,
        drift,
        ok: drift < 1e-9,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GradeResult {
    pub score: u32,
    pub percent: f64,
    pub time_bonus: u32,
    pub grade: String,
    pub message_fa: String,
    pub message_en: String,
}

pub fn simulate_grade(
    eco: &EconomyConfig,
    coin_count: u32,
    star_count: u32,
    secret_count: u32,
    max_score: u32,
    time_secs: f64,
    par_secs: f64,
) -> GradeResult {
    let base =
        coin_count * eco.coin_value + star_count * eco.star_value + secret_count * eco.secret_value;
    let bonus = if par_secs > 0.0 && time_secs < par_secs {
        (((par_secs - time_secs) / par_secs) * 20.0).round() as u32
    } else {
        0
    };
    let score = base + bonus;
    let max = max_score.max(1) as f64;
    let percent = ((score as f64 / max) * 100.0).clamp(0.0, 100.0);
    let grade = if percent >= eco.grade_s {
        "S"
    } else if percent >= eco.grade_a {
        "A"
    } else if percent >= eco.grade_b {
        "B"
    } else if percent >= eco.grade_c {
        "C"
    } else {
        "fail"
    };
    GradeResult {
        score,
        percent: (percent * 10.0).round() / 10.0,
        time_bonus: bonus,
        grade: grade.into(),
        message_fa: format!(
            "نمرهٔ مرحله: {} از ۱۰۰، رتبهٔ {} (پاداش زمان {}).",
            percent.round(),
            grade,
            bonus
        ),
        message_en: format!(
            "Level grade: {}/100, rank {} (time bonus {}).",
            percent.round(),
            grade,
            bonus
        ),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LevelReachability {
    pub level_id: String,
    pub valid: bool,
    pub checked_gaps: usize,
    pub unreachable_gaps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReachabilityReport {
    pub valid: bool,
    pub jump: JumpArc,
    pub margin: f64,
    pub levels: Vec<LevelReachability>,
    pub message_fa: String,
    pub message_en: String,
}

pub fn reachability_report(project: &Project) -> ReachabilityReport {
    let p = &project.platformer;
    let jump = simulate_jump(&p.movement);
    let margin = 0.92;
    let mut levels = Vec::new();
    let mut total_bad = 0usize;
    for lv in &p.levels {
        let mut bad = Vec::new();
        for g in &lv.gaps {
            let reach = g.gap_x <= jump.distance_flat * margin
                && g.rise_y <= jump.max_height * 0.9
                && g.gap_x >= 0.0
                && g.rise_y >= -8.0;
            if !reach {
                bad.push(g.id.clone());
            }
        }
        total_bad += bad.len();
        levels.push(LevelReachability {
            level_id: lv.id.clone(),
            valid: bad.is_empty(),
            checked_gaps: lv.gaps.len(),
            unreachable_gaps: bad,
        });
    }
    let valid = total_bad == 0;
    ReachabilityReport {
        valid,
        jump: jump.clone(),
        margin,
        levels,
        message_fa: if valid {
            format!(
                "همهٔ پرش‌ها قابل انجامن: حداکثر ارتفاع {} متر، حداکثر فاصله {} متر.",
                jump.max_height, jump.distance_flat
            )
        } else {
            format!(
                "{} پرش غیرقابل‌انجامه؛ ارتفاع مجاز {} متر و فاصلهٔ مجاز {} متر هنوز کمه.",
                total_bad, jump.max_height, jump.distance_flat
            )
        },
        message_en: if valid {
            format!(
                "All jumps are reachable: max height {} m, max distance {} m.",
                jump.max_height, jump.distance_flat
            )
        } else {
            format!(
                "{} jump(s) are unreachable; allowed height {} m and distance {} m are not enough.",
                total_bad, jump.max_height, jump.distance_flat
            )
        },
    }
}

pub fn upgrade_platformer_template_preserving_edits(project: &mut Project) -> Vec<String> {
    let mut changes = Vec::new();
    if project.platformer.template_version < PLATFORMER_TEMPLATE_VERSION {
        project.platformer.template_version = PLATFORMER_TEMPLATE_VERSION;
        changes.push("templateVersion".into());
    }
    changes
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

pub fn validate_platformer(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let p = &project.platformer;
    if p.is_default() {
        return out;
    }
    let nodes: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    if p.template_version > 99 {
        out.push(issue(
            "PF_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "platformer.templateVersion".into(),
            "نسخهٔ قالب پلتفرمر نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Platformer template version cannot exceed 99.".into(),
        ));
    }
    let m = &p.movement;
    if p.is_active() && !nodes.contains(p.player_node_id.as_str()) {
        out.push(issue(
            "PF_PLAYER",
            IssueSeverity::Error,
            "platformer.playerNodeId".into(),
            "بازیکن پلتفرمر در صحنه پیدا نشد.".into(),
            "The platformer player was not found in the scene.".into(),
        ));
    }
    if !FEEL_PRESETS.contains(&m.preset.as_str())
        || !(1.0..=12.0).contains(&m.walk_speed)
        || !(2.0..=16.0).contains(&m.run_speed)
        || m.walk_speed > m.run_speed
        || !(5.0..=100.0).contains(&m.accel)
        || !(5.0..=100.0).contains(&m.decel)
        || !(0.5..=8.0).contains(&m.jump_height)
        || !(6.0..=60.0).contains(&m.gravity)
        || !(0.02..=0.4).contains(&m.coyote_time)
        || !(0.02..=0.4).contains(&m.jump_buffer)
        || !(0.1..=0.9).contains(&m.jump_cut_multiplier)
        || !(0.0..=10.0).contains(&m.wall_slide_speed)
        || !(0.5..=6.0).contains(&m.wall_jump_height)
        || !(0.0..=14.0).contains(&m.wall_jump_push)
        || !(5.0..=40.0).contains(&m.dash_speed)
        || !(1.0..=15.0).contains(&m.dash_distance)
        || !(0.0..=1.0).contains(&m.air_control)
        || !(5.0..=50.0).contains(&m.max_fall_speed)
    {
        out.push(issue(
            "PF_MOVEMENT_RANGE",
            IssueSeverity::Error,
            "platformer.movement".into(),
            "تنظیمات حرکت (سرعت، پرش، گرانش، کایوتی، بافر یا دش) خارج از محدوده‌ست.".into(),
            "Movement tuning (speed, jump, gravity, coyote, buffer or dash) is out of range."
                .into(),
        ));
    }
    let c = &p.camera;
    if !(3.0..=30.0).contains(&c.distance)
        || !(0.5..=12.0).contains(&c.height)
        || !(0.0..=8.0).contains(&c.lookahead)
        || !(0.0..=6.0).contains(&c.dead_zone_x)
        || !(0.0..=6.0).contains(&c.dead_zone_y)
        || !(1.0..=20.0).contains(&c.vertical_catchup_speed)
        || !(1.0..=20.0).contains(&c.smoothing)
        || !(30.0..=90.0).contains(&c.fov)
    {
        out.push(issue(
            "PF_CAMERA_RANGE",
            IssueSeverity::Error,
            "platformer.camera".into(),
            "تنظیمات دوربین پهلو‌به‌پهلو (فاصله، lookahead، ناحیهٔ مرده یا بالا آمدن) نامعتبره.".into(),
            "Side-follow camera settings (distance, lookahead, dead zone or vertical catch-up) are invalid.".into(),
        ));
    }
    let e = &p.economy;
    if e.coin_value == 0
        || e.star_value == 0
        || e.secret_value == 0
        || !(e.grade_s > e.grade_a && e.grade_a > e.grade_b && e.grade_b > e.grade_c)
        || e.grade_c <= 0.0
        || e.grade_s > 100.0
        || e.currency_fa.trim().is_empty()
        || e.currency_en.trim().is_empty()
    {
        out.push(issue(
            "PF_ECONOMY_RANGE",
            IssueSeverity::Error,
            "platformer.economy".into(),
            "ارزش سکه/ستاره/راز یا آستانه‌های رتبه‌بندی نامعتبره.".into(),
            "Collectible values or grade thresholds are invalid.".into(),
        ));
    }
    let f = &p.flow;
    if !(1..=9).contains(&f.max_lives) || !(0.1..=5.0).contains(&f.respawn_delay) {
        out.push(issue(
            "PF_FLOW_RANGE",
            IssueSeverity::Error,
            "platformer.flow".into(),
            "تعداد جان یا مکث بازگشت نامعتبره.".into(),
            "Lives count or respawn delay is invalid.".into(),
        ));
    }
    if p.levels.is_empty() && p.is_active() {
        out.push(issue(
            "PF_LEVELS",
            IssueSeverity::Error,
            "platformer.levels".into(),
            "قالب پلتفرمر باید حداقل یک مرحله داشته باشه.".into(),
            "An active platformer template needs at least one level.".into(),
        ));
    }
    if p.levels.len() > 12 {
        out.push(issue(
            "PF_LEVELS",
            IssueSeverity::Error,
            "platformer.levels".into(),
            "تعداد مرحله‌ها از ۱۲ بیشتر نمی‌تونه باشه.".into(),
            "The level pack cannot exceed 12 levels.".into(),
        ));
    }
    let jump = simulate_jump(&p.movement);
    let mut level_ids = BTreeSet::new();
    for (li, lv) in p.levels.iter().enumerate() {
        let base = format!("platformer.levels[{li}]");
        if lv.id.trim().is_empty() || !level_ids.insert(lv.id.as_str()) {
            out.push(issue(
                "PF_LEVEL",
                IssueSeverity::Error,
                base.clone(),
                "شناسهٔ مرحله خالی یا تکراریه.".into(),
                "Level id is empty or duplicated.".into(),
            ));
        }
        if lv.name_fa.trim().is_empty() || lv.name_en.trim().is_empty() {
            out.push(issue(
                "PF_TRANSLATION",
                IssueSeverity::Warning,
                format!("{base}.name"),
                "نام فارسی/انگلیسی مرحله کامل نیست.".into(),
                "Level fa/en name is incomplete.".into(),
            ));
        }
        if !(1..=99).contains(&lv.difficulty)
            || !(0.5..=3600.0).contains(&lv.par_time_secs)
            || lv
                .time_limit_secs
                .is_some_and(|t| !(1.0..=3600.0).contains(&t))
        {
            out.push(issue(
                "PF_LEVEL_RANGE",
                IssueSeverity::Error,
                base.clone(),
                "سختی، زمان پار یا محدودیت زمان مرحله نامعتبره.".into(),
                "Level difficulty, par time or time limit is invalid.".into(),
            ));
        }
        for (label, nid) in [
            ("startNodeId", &lv.start_node_id),
            ("goalNodeId", &lv.goal_node_id),
        ] {
            if !nodes.contains(nid.as_str()) {
                out.push(issue(
                    "PF_LEVEL_NODE",
                    IssueSeverity::Error,
                    format!("{base}.{label}"),
                    format!("مرحلهٔ «{}» به گرهٔ ناموجود «{nid}» اشاره می‌کنه.", lv.name_fa),
                    format!("Level \"{}\" points to missing node \"{nid}\".", lv.name_en),
                ));
            }
        }
        for nid in &lv.checkpoint_node_ids {
            if !nodes.contains(nid.as_str()) {
                out.push(issue(
                    "PF_CHECKPOINT",
                    IssueSeverity::Error,
                    format!("{base}.checkpoints"),
                    format!("چک‌پوینت «{nid}» در صحنه نیست."),
                    format!("Checkpoint \"{nid}\" is not in the scene."),
                ));
            }
        }
        if let Some(prev) = &lv.unlock_after {
            let earlier = p
                .levels
                .iter()
                .any(|o| o.id == *prev && o.order < lv.order && level_ids.contains(o.id.as_str()));
            if !earlier {
                out.push(issue(
                    "PF_UNLOCK",
                    IssueSeverity::Error,
                    format!("{base}.unlockAfter"),
                    format!("مرحلهٔ «{}» به مرحلهٔ قبلی نامعتبر «{prev}» وصل شده.", lv.id),
                    format!(
                        "Level \"{}\" unlocks after an invalid earlier level \"{prev}\".",
                        lv.id
                    ),
                ));
            }
        }
        let mut gap_ids = BTreeSet::new();
        for (gi, g) in lv.gaps.iter().enumerate() {
            if g.id.trim().is_empty() || !gap_ids.insert(g.id.as_str()) {
                out.push(issue(
                    "PF_GAP",
                    IssueSeverity::Error,
                    format!("{base}.gaps[{gi}]"),
                    "شناسهٔ شکاف خالی یا تکراریه.".into(),
                    "Gap id is empty or duplicated.".into(),
                ));
            }
            if !nodes.contains(g.from_node_id.as_str()) || !nodes.contains(g.to_node_id.as_str()) {
                out.push(issue(
                    "PF_GAP",
                    IssueSeverity::Error,
                    format!("{base}.gaps[{gi}]"),
                    "شکاف به سکوی ناموجود وصل شده.".into(),
                    "Gap references a missing platform node.".into(),
                ));
            }
            let too_far = g.gap_x > jump.distance_flat * 0.92;
            let too_high = g.rise_y > jump.max_height * 0.9;
            if too_far || too_high || g.gap_x < 0.0 || g.rise_y < -8.0 {
                out.push(issue(
                    "PF_UNREACHABLE_GAP",
                    IssueSeverity::Error,
                    format!("{base}.gaps[{gi}]"),
                    format!(
                        "شکاف «{}» با پرش فعلی قابل عبور نیست (شکاف {} متر، ارتفاع {} متر؛ حد مجاز {} / {}).",
                        g.id, g.gap_x, g.rise_y, jump.distance_flat, jump.max_height
                    ),
                    format!(
                        "Gap \"{}\" is not reachable with the current jump (gap {} m, rise {} m; limit {} / {}).",
                        g.id, g.gap_x, g.rise_y, jump.distance_flat, jump.max_height
                    ),
                ));
            }
        }
        for (pi, pl) in lv.platforms.iter().enumerate() {
            if pl.id.trim().is_empty()
                || !nodes.contains(pl.node_id.as_str())
                || !PLATFORM_KINDS.contains(&pl.kind.as_str())
                || !(0.0..=60.0).contains(&pl.move_distance)
                || !(0.1..=30.0).contains(&pl.speed)
                || !(0.0..=10.0).contains(&pl.pause_secs)
                || !(0.0..=360.0).contains(&pl.rotate_speed_deg)
                || !(0.0..=60.0).contains(&pl.bounce_power)
                || !(0.0..=20.0).contains(&pl.conveyor_speed)
            {
                out.push(issue(
                    "PF_PLATFORM",
                    IssueSeverity::Error,
                    format!("{base}.platforms[{pi}]"),
                    format!("سکوی «{}» نوع یا گره یا مقدار نامعتبر داره.", pl.id),
                    format!(
                        "Platform \"{}\" has an invalid kind, node or tuning.",
                        pl.id
                    ),
                ));
            }
        }
        for (hi, h) in lv.hazards.iter().enumerate() {
            if h.id.trim().is_empty()
                || !nodes.contains(h.node_id.as_str())
                || !HAZARD_KINDS.contains(&h.kind.as_str())
                || !(1.0..=100.0).contains(&h.damage)
                || !(0.0..=20.0).contains(&h.knockback)
                || !(0.0..=20.0).contains(&h.period_secs)
            {
                out.push(issue(
                    "PF_HAZARD",
                    IssueSeverity::Error,
                    format!("{base}.hazards[{hi}]"),
                    format!("خطر «{}» نوع یا گره یا مقدار نامعتبر داره.", h.id),
                    format!("Hazard \"{}\" has an invalid kind, node or tuning.", h.id),
                ));
            }
        }
        for (ci, co) in lv.collectibles.iter().enumerate() {
            if co.id.trim().is_empty()
                || !nodes.contains(co.node_id.as_str())
                || !COLLECTIBLE_KINDS.contains(&co.kind.as_str())
                || !(1..=1000).contains(&co.value)
            {
                out.push(issue(
                    "PF_COLLECTIBLE",
                    IssueSeverity::Error,
                    format!("{base}.collectibles[{ci}]"),
                    format!("آیتم جمع‌کردنی «{}» نامعتبره.", co.id),
                    format!("Collectible \"{}\" is invalid.", co.id),
                ));
            }
        }
        if lv.dense && !p.levels.is_empty() {
            let count = project.scenes.first().map(|s| s.nodes.len()).unwrap_or(0);
            if project.settings.preset == Preset::Weak && count > 180 {
                out.push(issue(
                    "PF_BUDGET",
                    IssueSeverity::Warning,
                    base.clone(),
                    format!("صحنهٔ فشرده {} جسم داره و بودجهٔ سبک ۱۸۰ تاست.", count),
                    format!(
                        "Dense scene has {} nodes, over the weak budget of 180.",
                        count
                    ),
                ));
            }
        }
    }
    let mut orders: Vec<u32> = p.levels.iter().map(|l| l.order).collect();
    orders.sort_unstable();
    orders.dedup();
    if orders.len() != p.levels.len() && !p.levels.is_empty() {
        out.push(issue(
            "PF_LEVEL",
            IssueSeverity::Error,
            "platformer.levels".into(),
            "ترتیب مرحله‌ها باید یکتا باشه.".into(),
            "Level order values must be unique.".into(),
        ));
    }
    out
}

pub fn platformer_library() -> Value {
    serde_json::json!({
        "templateId": PLATFORMER_TEMPLATE_ID,
        "templateVersion": PLATFORMER_TEMPLATE_VERSION,
        "variants": [{
            "id": "level-pack",
            "nameFa": "بستهٔ سه‌مرحله‌ای پلتفرمر",
            "nameEn": "Three-level platformer pack",
            "summaryFa": "سه مرحلهٔ پرشی با سختی فزاینده: سکوهای متحرک/افتان/جهنده/نوار نقاله، خطرها، چک‌پوینت، سکه/ستاره/راز، تایمر سرعت و نجات.",
            "summaryEn": "Three jumping levels of rising difficulty: moving/falling/bounce/conveyor platforms, hazards, checkpoints, coins/stars/secrets, speedrun timer and saving."
        }],
        "feelPresets": FEEL_PRESETS,
        "platformKinds": PLATFORM_KINDS,
        "hazardKinds": HAZARD_KINDS,
        "collectibleKinds": COLLECTIBLE_KINDS,
        "grades": GRADES,
        "movementDefaults": MovementTuning::default(),
        "movementPresets": {
            "tight": movement_preset("tight"),
            "floaty": movement_preset("floaty"),
            "classic": movement_preset("classic"),
        },
        "cameraDefaults": PlatformerCamera::default(),
        "economyDefaults": EconomyConfig::default(),
        "flowDefaults": FlowConfig::default(),
        "jumpArcTight": simulate_jump(&movement_preset("tight")),
        "weakBudget": {"nodes": 180, "platforms": 24, "hazards": 16, "collectibles": 48},
        "weakTargetFps": 30,
    })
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
fn rigid(body_type: &str) -> Component {
    Component::RigidBody {
        body_type: body_type.into(),
        mass: 1.0,
        friction: 0.8,
        gravity_scale: 1.0,
        moving: None,
    }
}
fn node(
    id: String,
    name: &str,
    pos: [f64; 3],
    kind: NodeKind,
    comps: Vec<Component>,
    tags: Vec<String>,
) -> Node {
    Node {
        id,
        parent_id: None,
        name: name.into(),
        transform: Transform::at(pos[0], pos[1], pos[2]),
        kind,
        components: comps,
        visible: true,
        locked: false,
        tags,
    }
}

pub struct PlatformerTemplateRecipe {
    pub scene: Scene,
    pub state_ui: StateUiConfig,
    pub platformer: PlatformerConfig,
}

pub fn build_platformer_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    _seed: u64,
) -> PlatformerTemplateRecipe {
    let variant = if variant.is_empty() {
        "level-pack"
    } else {
        variant
    };
    let sid = |name: &str| {
        crate::templates::stable_id(&format!("{project_id}:platformer-{variant}"), name)
    };
    let mut nodes = Vec::new();
    let mut levels = Vec::new();
    let seg_counts = [3u32, 4, 5];
    let gaps = [3.8f64, 4.8, 5.6];
    let rises = [0.4f64, 0.9, 1.2];
    let widths = [6.5f64, 5.4, 4.8];
    let names_fa = [
        "مرحلهٔ ۱ — تپهٔ آروم",
        "مرحلهٔ ۲ — پل‌های باد",
        "مرحلهٔ ۳ — برج آتش",
    ];
    let names_en = [
        "Level 1 - Calm hill",
        "Level 2 - Wind bridges",
        "Level 3 - Fire tower",
    ];
    let pars = [24.0f64, 32.0, 42.0];
    let mut level1_start = [0.0f64, 1.0, 0.0];
    for li in 0..3usize {
        let base_x = (li as f64) * 90.0;
        let seg_count = seg_counts[li];
        let gap = gaps[li];
        let rise = rises[li];
        let width = widths[li];
        let lvl_tag = format!("pf_level:{}", li + 1);
        let mut seg_x = base_x;
        let mut seg_y = 0.0;
        let mut level_nodes: Vec<String> = Vec::new();
        let mut gaps_list = Vec::new();
        let mut platforms = Vec::new();
        let mut hazards = Vec::new();
        let mut collectibles = Vec::new();
        let mut checkpoints = Vec::new();
        let mut prev_id = String::new();
        let mut last_x = base_x;
        let mut last_y = 0.0;
        let mut last_w = width;
        for si in 0..seg_count {
            let seg_id = sid(&format!("l{}-seg-{}", li + 1, si + 1));
            let cx = seg_x + width * 0.5;
            let dyn_kind: Option<&str> = match (li, si) {
                (0, 1) => Some("moving"),
                (1, 1) => Some("moving"),
                (1, 2) => Some("falling"),
                (2, 1) => Some("moving"),
                (2, 2) => Some("falling"),
                (2, 3) => Some("bounce"),
                (2, 4) => Some("conveyor"),
                _ => None,
            };
            let plat_color = match dyn_kind {
                Some("moving") => "#5aa9e6",
                Some("falling") => "#d9a441",
                Some("bounce") => "#67c97a",
                Some("conveyor") => "#b07ade",
                _ => "#7a8899",
            };
            if si == 0 && li == 0 {
                level1_start = [base_x + 1.0, 1.0, 0.0];
            }
            nodes.push(node(
                seg_id.clone(),
                &format!("L{} segment {}", li + 1, si + 1),
                [cx, seg_y - 0.4, 0.0],
                NodeKind::Platform,
                vec![
                    box_mesh(width, 0.8, 3.2),
                    mat(plat_color, 0.7, 0.15),
                    collider_box([width, 0.8, 3.2], false, "World"),
                    rigid(if dyn_kind.is_some() {
                        "kinematic"
                    } else {
                        "static"
                    }),
                ],
                vec![
                    "pf_platform".into(),
                    lvl_tag.clone(),
                    format!("pf_seg:{}", si),
                    "platform".into(),
                    "ground".into(),
                ],
            ));
            level_nodes.push(seg_id.clone());
            if let Some(kind) = dyn_kind {
                let mut pd = PlatformDef {
                    id: sid(&format!("l{}-plat-{}", li + 1, si + 1)),
                    node_id: seg_id.clone(),
                    kind: kind.into(),
                    ..PlatformDef::default()
                };
                match kind {
                    "moving" => {
                        pd.axis = [1.0, 0.0, 0.0];
                        pd.move_distance = 2.4;
                        pd.speed = 1.7;
                        pd.path = vec![[0.0, 0.0, 0.0], [2.4, 0.0, 0.0], [0.0, 0.0, 0.0]];
                        pd.loop_path = true;
                    }
                    "falling" => {
                        pd.fall_delay = 0.55;
                        pd.respawn_secs = 2.0;
                    }
                    "bounce" => {
                        pd.bounce_power = 18.0;
                    }
                    "conveyor" => {
                        pd.conveyor_speed = 2.6;
                    }
                    _ => {}
                }
                platforms.push(pd);
            }
            if !prev_id.is_empty() {
                let mut g = LevelGap {
                    id: sid(&format!("l{}-gap-{}-{}", li + 1, si, si + 1)),
                    from_node_id: prev_id.clone(),
                    to_node_id: seg_id.clone(),
                    gap_x: gap,
                    rise_y: rise,
                    width,
                };
                if li == 2 && si == 1 {
                    g.rise_y = rise * 0.6;
                }
                gaps_list.push(g);
            }
            if si >= 1 {
                let cid = sid(&format!("l{}-checkpoint-{}", li + 1, si));
                nodes.push(node(
                    cid.clone(),
                    &format!("L{} checkpoint {}", li + 1, si),
                    [cx, seg_y + 1.1, 0.0],
                    NodeKind::Checkpoint,
                    vec![
                        box_mesh(0.5, 2.2, 0.5),
                        mat("#ffd54f", 0.4, 0.2),
                        collider_box([1.2, 2.4, 1.2], true, "Trigger"),
                    ],
                    vec!["pf_checkpoint".into(), lvl_tag.clone()],
                ));
                level_nodes.push(cid.clone());
                if si == 1 || (li == 2 && si == 3) {
                    checkpoints.push(cid);
                }
            }
            // Collectibles floating over this platform.
            let n_coins = 1;
            for k in 0..n_coins {
                let coin_id = sid(&format!("l{}-coin-{}-{}", li + 1, si, k));
                let coin_x = seg_x + width * (0.3 + 0.4 * k as f64);
                nodes.push(node(
                    coin_id.clone(),
                    &format!("L{} coin {} {}", li + 1, si, k),
                    [coin_x, seg_y + 1.7, 0.0],
                    NodeKind::Collectible,
                    vec![
                        Component::Mesh {
                            shape: MeshShape::Sphere { radius: 0.32 },
                        },
                        mat("#ffd54f", 0.3, 0.5),
                        collider_box([0.9, 0.9, 0.9], true, "Trigger"),
                    ],
                    vec!["pf_collectible".into(), "coin".into(), lvl_tag.clone()],
                ));
                level_nodes.push(coin_id.clone());
                collectibles.push(CollectibleDef {
                    id: sid(&format!("l{}-coin-def-{}-{}", li + 1, si, k)),
                    node_id: coin_id,
                    kind: "coin".into(),
                    value: 10,
                    secret: false,
                });
            }
            if (si == 2 && li <= 1) || (li == 2 && si == 3) {
                let star_id = sid(&format!("l{}-star-{}", li + 1, si));
                nodes.push(node(
                    star_id.clone(),
                    &format!("L{} star {}", li + 1, si),
                    [cx, seg_y + 2.5, 0.0],
                    NodeKind::Collectible,
                    vec![
                        Component::Mesh {
                            shape: MeshShape::Cone {
                                radius: 0.45,
                                height: 0.3,
                            },
                        },
                        mat("#7fe7ff", 0.25, 0.4),
                        collider_box([1.0, 1.0, 1.0], true, "Trigger"),
                    ],
                    vec!["pf_collectible".into(), "star".into(), lvl_tag.clone()],
                ));
                level_nodes.push(star_id.clone());
                collectibles.push(CollectibleDef {
                    id: sid(&format!("l{}-star-def-{}", li + 1, si)),
                    node_id: star_id,
                    kind: "star".into(),
                    value: 50,
                    secret: false,
                });
            }
            if (li == 1 && si == 3) || (li == 2 && si == 2) {
                let sec_id = sid(&format!("l{}-secret-{}", li + 1, si));
                nodes.push(node(
                    sec_id.clone(),
                    &format!("L{} secret {}", li + 1, si),
                    [cx - 1.2, seg_y + 3.0, -0.2],
                    NodeKind::Collectible,
                    vec![
                        box_mesh(0.45, 0.45, 0.45),
                        mat("#e17cff", 0.35, 0.3),
                        collider_box([0.9, 0.9, 0.9], true, "Trigger"),
                    ],
                    vec!["pf_collectible".into(), "secret".into(), lvl_tag.clone()],
                ));
                level_nodes.push(sec_id.clone());
                collectibles.push(CollectibleDef {
                    id: sid(&format!("l{}-secret-def-{}", li + 1, si)),
                    node_id: sec_id,
                    kind: "secret".into(),
                    value: 100,
                    secret: true,
                });
            }
            // Hazards: spikes on later platforms, water/lava in gaps, crusher/laser on level 3.
            if si >= 1 && (li == 0 || si >= 2) {
                let hz_id = sid(&format!("l{}-spikes-{}", li + 1, si));
                let kind = if li == 2 && si == 4 { "lash" } else { "spikes" };
                let hz_kind = if li == 2 && si == 4 {
                    "laser"
                } else {
                    "spikes"
                };
                nodes.push(node(
                    hz_id.clone(),
                    &format!("L{} hazard {} {}", li + 1, si, hz_kind),
                    [seg_x + width * 0.78, seg_y + 0.28, 0.0],
                    NodeKind::Prop,
                    vec![
                        box_mesh(1.25, 0.55, 1.4),
                        mat(
                            if hz_kind == "laser" {
                                "#ff4d6d"
                            } else {
                                "#c8ccd4"
                            },
                            0.4,
                            0.4,
                        ),
                        collider_box([1.25, 0.55, 1.4], true, "Hazard"),
                    ],
                    vec!["pf_hazard".into(), hz_kind.into(), lvl_tag.clone()],
                ));
                level_nodes.push(hz_id.clone());
                hazards.push(HazardDef {
                    id: sid(&format!("l{}-spikes-def-{}-{}", li + 1, si, kind.len())),
                    node_id: hz_id,
                    kind: hz_kind.into(),
                    damage: if li == 0 { 20.0 } else { 25.0 },
                    respawn: true,
                    knockback: 3.5,
                    width: 1.25,
                    height: 0.55,
                    active_secs: if hz_kind == "laser" { 1.2 } else { 0.0 },
                    period_secs: if hz_kind == "laser" { 2.4 } else { 0.0 },
                });
            }
            if si == 1 && li >= 1 {
                let hk = if li == 1 { "water" } else { "lava" };
                let hz_id = sid(&format!("l{}-pool-{}", li + 1, si));
                nodes.push(node(
                    hz_id.clone(),
                    &format!("L{} {} pool", li + 1, hk),
                    [seg_x - gap * 0.5, seg_y - 2.2, 0.0],
                    NodeKind::Trigger,
                    vec![
                        box_mesh(gap + width * 0.5, 0.5, 3.0),
                        mat(if hk == "lava" { "#ff5a1f" } else { "#2f8fd6" }, 0.25, 0.1),
                        collider_box([gap + width * 0.5, 0.6, 3.0], true, "Hazard"),
                    ],
                    vec!["pf_hazard".into(), hk.into(), lvl_tag.clone()],
                ));
                level_nodes.push(hz_id.clone());
                hazards.push(HazardDef {
                    id: sid(&format!("l{}-pool-def-{}", li + 1, si)),
                    node_id: hz_id,
                    kind: hk.into(),
                    damage: if hk == "lava" { 50.0 } else { 20.0 },
                    respawn: true,
                    knockback: 2.0,
                    width: gap + width * 0.5,
                    height: 0.5,
                    active_secs: 0.0,
                    period_secs: 0.0,
                });
            }
            if li == 2 && si == 3 {
                let hz_id = sid("l3-crusher");
                nodes.push(node(
                    hz_id.clone(),
                    "L3 crusher",
                    [cx, seg_y + 3.0, 0.0],
                    NodeKind::Prop,
                    vec![
                        box_mesh(1.6, 1.0, 2.0),
                        mat("#9aa3ad", 0.5, 0.5),
                        collider_box([1.6, 1.0, 2.0], true, "Hazard"),
                    ],
                    vec!["pf_hazard".into(), "crusher".into(), lvl_tag.clone()],
                ));
                level_nodes.push(hz_id.clone());
                hazards.push(HazardDef {
                    id: sid("l3-crusher-def"),
                    node_id: hz_id,
                    kind: "crusher".into(),
                    damage: 35.0,
                    respawn: true,
                    knockback: 4.0,
                    width: 1.6,
                    height: 1.0,
                    active_secs: 0.7,
                    period_secs: 2.6,
                });
            }
            prev_id = seg_id;
            last_x = cx;
            last_y = seg_y;
            last_w = width;
            seg_x += width + gap;
            seg_y += rise;
        }
        // Rotating bonus platform for level 3 (path/rotate model).
        if li == 2 {
            let rot_id = sid("l3-rotating-plat");
            let rot_x = base_x + 8.5;
            let rot_y = 5.6;
            nodes.push(node(
                rot_id.clone(),
                "L3 rotating platform",
                [rot_x, rot_y, 0.4],
                NodeKind::Platform,
                vec![
                    box_mesh(2.6, 0.4, 2.6),
                    mat("#e6a15a", 0.5, 0.25),
                    collider_box([2.6, 0.4, 2.6], false, "World"),
                    rigid("kinematic"),
                ],
                vec!["pf_platform".into(), "pf_rotating".into(), lvl_tag.clone()],
            ));
            level_nodes.push(rot_id.clone());
            platforms.push(PlatformDef {
                id: sid("l3-rotating-def"),
                node_id: rot_id,
                kind: "rotating".into(),
                rotate_speed_deg: 60.0,
                ..PlatformDef::default()
            });
        }
        // Start and goal markers.
        let start_id = sid(&format!("l{}-start", li + 1));
        nodes.push(node(
            start_id.clone(),
            &format!("L{} start", li + 1),
            [base_x + 1.0, 0.9, 0.0],
            NodeKind::Spawn,
            vec![],
            vec!["pf_start".into(), lvl_tag.clone()],
        ));
        level_nodes.push(start_id.clone());
        let goal_id = sid(&format!("l{}-goal", li + 1));
        let goal_x = last_x + last_w * 0.5 - 0.5;
        nodes.push(node(
            goal_id.clone(),
            &format!("L{} goal", li + 1),
            [goal_x, last_y + 1.3, 0.0],
            NodeKind::Trigger,
            vec![
                box_mesh(0.7, 2.2, 2.4),
                mat("#4fd18b", 0.3, 0.2),
                collider_box([1.0, 2.4, 2.8], true, "Trigger"),
            ],
            vec!["pf_goal".into(), lvl_tag.clone()],
        ));
        level_nodes.push(goal_id.clone());
        // Level backdrop slab (visual only, non-colliding) for a clear side view.
        nodes.push(node(
            sid(&format!("l{}-backdrop", li + 1)),
            &format!("L{} backdrop", li + 1),
            [base_x + 15.0, -4.4, -4.0],
            NodeKind::Prop,
            vec![box_mesh(46.0, 0.5, 5.0), mat("#4f7a52", 0.9, 0.0)],
            vec!["pf_backdrop".into(), lvl_tag.clone()],
        ));
        let lvl = PlatformLevel {
            id: format!("level-{}", li + 1),
            name_fa: names_fa[li].into(),
            name_en: names_en[li].into(),
            order: li as u32 + 1,
            difficulty: li as u32 + 1,
            seed: 25 + li as u64,
            par_time_secs: pars[li],
            time_limit_secs: if li == 2 { Some(90.0) } else { None },
            unlock_after: if li == 0 {
                None
            } else {
                Some(format!("level-{}", li))
            },
            start_node_id: start_id,
            goal_node_id: goal_id,
            checkpoint_node_ids: checkpoints,
            gaps: gaps_list,
            platforms,
            hazards,
            collectibles,
            segment_count: seg_count,
            dense: li == 2,
        };
        levels.push(lvl);
    }
    // Player character (platformer controller).
    let player_id = sid("player");
    nodes.push(node(
        player_id.clone(),
        "Platformer player",
        level1_start,
        NodeKind::Character,
        vec![
            box_mesh(0.8, 1.6, 0.8),
            mat("#3d7ed6", 0.5, 0.1),
            collider_box([0.8, 1.7, 0.8], false, "Player"),
            Component::Character {
                speed: 4.5,
                run_speed: 7.4,
                accel: 32.0,
                jump_height: 3.0,
                gravity: 26.0,
                coyote_time: 0.12,
                jump_buffer: 0.12,
                step_offset: 0.25,
                slope_limit_deg: 50.0,
                camera_follow: true,
            },
        ],
        vec!["pf_player".into(), "player".into(), "pf_level:1".into()],
    ));
    nodes.push(node(
        sid("sun"),
        "Platformer sun",
        [0.0, 0.0, 0.0],
        NodeKind::Light,
        vec![Component::Light {
            light_type: "directional".into(),
            color: [1.0, 0.95, 0.86],
            intensity: 1.15,
            range: 90.0,
            shadows: true,
            direction: [-42.0, -46.0, 0.0],
        }],
        vec!["pf_light".into()],
    ));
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
        mkvar("pf_level", serde_json::json!(1.0)),
        mkvar("pf_coins", serde_json::json!(0.0)),
        mkvar("pf_stars", serde_json::json!(0.0)),
        mkvar("pf_secrets", serde_json::json!(0.0)),
        mkvar("pf_lives", serde_json::json!(3.0)),
        mkvar("pf_time", serde_json::json!(0.0)),
        mkvar("pf_best_time", serde_json::json!(0.0)),
        mkvar("pf_unlocked", serde_json::json!(1.0)),
        mkvar("pf_grade", serde_json::json!(0.0)),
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
        width: 170.0,
        height: 42.0,
        color: color.into(),
        max,
        icon: String::new(),
        visible: true,
    };
    state_ui.hud.widgets = vec![
        mkw(
            "hud-coins",
            "counter",
            "pf_coins",
            "سکه",
            "Coins",
            "top_left",
            24.0,
            24.0,
            "#ffd54f",
            200.0,
        ),
        mkw(
            "hud-stars",
            "counter",
            "pf_stars",
            "ستاره",
            "Stars",
            "top_left",
            200.0,
            24.0,
            "#7fe7ff",
            12.0,
        ),
        mkw(
            "hud-lives",
            "counter",
            "pf_lives",
            "جان",
            "Lives",
            "top_right",
            24.0,
            24.0,
            "#ff8a8a",
            9.0,
        ),
        mkw(
            "hud-time",
            "counter",
            "pf_time",
            "زمان",
            "Time",
            "top_right",
            200.0,
            24.0,
            "#c8f7c5",
            999.0,
        ),
    ];
    let mut menus = default_menus();
    if let Some(main) = menus.screens.iter_mut().find(|s| s.kind == "main") {
        main.title_fa = "پلتفرمر داستان".into();
        main.title_en = "Platformer run".into();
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
    let platformer = PlatformerConfig {
        template_id: PLATFORMER_TEMPLATE_ID.into(),
        template_version: PLATFORMER_TEMPLATE_VERSION,
        variant: variant.into(),
        player_node_id: player_id,
        movement: MovementTuning::default(),
        camera: PlatformerCamera::default(),
        levels,
        economy: EconomyConfig::default(),
        flow: FlowConfig::default(),
        touch_controls: true,
    };
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "بستهٔ مرحله‌های پلتفرمر".into(),
        name_en: "Platformer level pack".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "day".into(),
            ambient_color: [0.62, 0.74, 0.92],
            ambient_energy: 0.55,
            sun_energy: 1.15,
            fog_enabled: false,
            ..Environment::default()
        },
        spawn_points: Vec::new(),
        terrain: None,
    };
    PlatformerTemplateRecipe {
        scene,
        state_ui,
        platformer,
    }
}
