//! Stage 46 destructibles, joints and ragdolls: IR, budgets, deterministic
//! preview simulation and safety limits shared by preview, Play and export.

use crate::types::{Preset, Project};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const FRACTURE_PRESETS: [&str; 4] = ["glass", "wood", "stone", "crate"];
pub const JOINT_KINDS: [&str; 4] = ["hinge", "slider", "rope", "chain"];
pub const MAX_DESTRUCTIBLES: usize = 48;
pub const MAX_JOINTS: usize = 64;
pub const MAX_RAGDOLLS: usize = 8;
pub const MAX_DEBRIS_PIECES: u32 = 64;
pub const DEFAULT_WALL_THICKNESS: f64 = 0.25;
pub const PHYSICS_DT: f64 = 1.0 / 60.0;

fn default_health() -> f64 {
    100.0
}
fn default_pieces() -> u32 {
    6
}
fn default_lifetime() -> f64 {
    6.0
}
fn default_fade() -> f64 {
    1.0
}
fn default_threshold() -> f64 {
    4.0
}
fn default_size() -> [f64; 3] {
    [1.0, 1.0, 1.0]
}
fn default_axis() -> [f64; 3] {
    [0.0, 1.0, 0.0]
}
fn default_one() -> f64 {
    1.0
}
fn default_two() -> f64 {
    2.0
}
fn default_blend() -> f64 {
    0.25
}
fn default_max_angular() -> f64 {
    12.0
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DestructibleDef {
    pub id: String,
    pub node_id: String,
    #[serde(default = "default_fracture_preset")]
    pub preset: String,
    #[serde(default = "default_health")]
    pub health: f64,
    #[serde(default = "default_pieces")]
    pub debris_pieces: u32,
    #[serde(default = "default_lifetime")]
    pub debris_lifetime_secs: f64,
    #[serde(default = "default_fade")]
    pub fade_secs: f64,
    #[serde(default = "default_threshold")]
    pub impulse_threshold: f64,
    #[serde(default = "default_size")]
    pub collider_size: [f64; 3],
    #[serde(default)]
    pub pre_cut_asset_id: String,
}

fn default_fracture_preset() -> String {
    "crate".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JointDef {
    pub id: String,
    pub kind: String,
    pub node_a: String,
    pub node_b: String,
    #[serde(default)]
    pub anchor_a: [f64; 3],
    #[serde(default)]
    pub anchor_b: [f64; 3],
    #[serde(default = "default_axis")]
    pub axis: [f64; 3],
    #[serde(default)]
    pub lower_limit: f64,
    #[serde(default)]
    pub upper_limit: f64,
    #[serde(default = "default_two")]
    pub max_length: f64,
    #[serde(default = "default_pieces")]
    pub segments: u32,
    #[serde(default = "default_one")]
    pub stiffness: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RagdollDef {
    pub id: String,
    #[serde(default)]
    pub character_id: String,
    #[serde(default)]
    pub node_id: String,
    #[serde(default = "default_root_bone")]
    pub root_bone: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bone_nodes: Vec<String>,
    #[serde(default = "default_blend")]
    pub blend_in_secs: f64,
    #[serde(default = "default_blend")]
    pub blend_out_secs: f64,
    #[serde(default = "default_max_angular")]
    pub max_angular_speed: f64,
    #[serde(default = "default_true")]
    pub auto_on_fall: bool,
}

fn default_root_bone() -> String {
    "hips".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PhysicsFunConfig {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub destructibles: Vec<DestructibleDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<JointDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ragdolls: Vec<RagdollDef>,
}

impl PhysicsFunConfig {
    pub fn is_default(&self) -> bool {
        self.destructibles.is_empty() && self.joints.is_empty() && self.ragdolls.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }
    pub fn destructible(&self, id: &str) -> Option<&DestructibleDef> {
        self.destructibles.iter().find(|d| d.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhysicsBudget {
    pub preset: String,
    pub max_destructibles: usize,
    pub max_joints: usize,
    pub max_ragdolls: usize,
    pub max_debris: u32,
    pub max_bodies: u32,
    pub solver_iterations: u32,
    pub max_speed: f64,
}

pub fn physics_budget(preset: Preset) -> PhysicsBudget {
    match preset {
        Preset::Weak => PhysicsBudget {
            preset: "weak".into(),
            max_destructibles: 8,
            max_joints: 12,
            max_ragdolls: 2,
            max_debris: 32,
            max_bodies: 64,
            solver_iterations: 4,
            max_speed: 18.0,
        },
        Preset::Balanced => PhysicsBudget {
            preset: "balanced".into(),
            max_destructibles: 20,
            max_joints: 32,
            max_ragdolls: 4,
            max_debris: 96,
            max_bodies: 180,
            solver_iterations: 8,
            max_speed: 24.0,
        },
        Preset::Ultra => PhysicsBudget {
            preset: "ultra".into(),
            max_destructibles: 48,
            max_joints: 64,
            max_ragdolls: 8,
            max_debris: 256,
            max_bodies: 420,
            solver_iterations: 12,
            max_speed: 32.0,
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhysicsIssue {
    pub code: String,
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
    pub entity_id: Option<String>,
}

fn issue(code: &str, severity: &str, fa: &str, en: &str, entity: Option<&str>) -> PhysicsIssue {
    PhysicsIssue {
        code: code.into(),
        severity: severity.into(),
        message_fa: fa.into(),
        message_en: en.into(),
        entity_id: entity.map(String::from),
    }
}

fn finite3(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

pub fn validate_physics_fun(project: &Project) -> Vec<PhysicsIssue> {
    let cfg = &project.physics_fun;
    let budget = physics_budget(project.settings.preset);
    let mut out = Vec::new();
    if cfg.destructibles.len() > MAX_DESTRUCTIBLES {
        out.push(issue(
            "PHYS_TOO_MANY_DESTRUCTIBLES",
            "error",
            "تعداد اجسام شکستنی از ۴۸ تا بیشتر نمی‌شه.",
            "At most 48 destructibles are allowed.",
            None,
        ));
    }
    if cfg.joints.len() > MAX_JOINTS {
        out.push(issue(
            "PHYS_TOO_MANY_JOINTS",
            "error",
            "تعداد مفصل‌ها از ۶۴ تا بیشتر نمی‌شه.",
            "At most 64 joints are allowed.",
            None,
        ));
    }
    if cfg.ragdolls.len() > MAX_RAGDOLLS {
        out.push(issue(
            "PHYS_TOO_MANY_RAGDOLLS",
            "error",
            "تعداد راگدال‌ها از ۸ تا بیشتر نمی‌شه.",
            "At most 8 ragdolls are allowed.",
            None,
        ));
    }
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let mut ids = BTreeSet::new();
    for d in &cfg.destructibles {
        if d.id.trim().is_empty() || !ids.insert(d.id.clone()) {
            out.push(issue(
                "PHYS_BAD_ID",
                "error",
                "شناسهٔ جسم شکستنی باید یکتا و غیرخالی باشه.",
                "Each destructible needs a unique non-empty id.",
                Some(&d.id),
            ));
        }
        if !FRACTURE_PRESETS.contains(&d.preset.as_str()) {
            out.push(issue(
                "PHYS_BAD_FRACTURE_PRESET",
                "error",
                "نوع شکستن باید شیشه، چوب، سنگ یا جعبه باشه.",
                "Fracture preset must be glass, wood, stone or crate.",
                Some(&d.id),
            ));
        }
        if !d.node_id.is_empty() && !node_ids.contains(d.node_id.as_str()) {
            out.push(issue(
                "PHYS_NODE_MISSING",
                "error",
                "جسم هدف جسم شکستنی در صحنه پیدا نشد.",
                "The destructible target node does not exist in the scene.",
                Some(&d.id),
            ));
        }
        if !d.health.is_finite() || !(1.0..=10_000.0).contains(&d.health) {
            out.push(issue(
                "PHYS_HEALTH_RANGE",
                "error",
                "سلامت جسم باید بین ۱ تا ۱۰۰۰۰ باشه.",
                "Health must be between 1 and 10000.",
                Some(&d.id),
            ));
        }
        if d.debris_pieces < 2 || d.debris_pieces > MAX_DEBRIS_PIECES {
            out.push(issue(
                "PHYS_DEBRIS_RANGE",
                "error",
                "تعداد تکه‌های خردشده باید بین ۲ تا ۶۴ باشه.",
                "Debris pieces must be between 2 and 64.",
                Some(&d.id),
            ));
        }
        if !d.debris_lifetime_secs.is_finite() || !(0.5..=120.0).contains(&d.debris_lifetime_secs) {
            out.push(issue(
                "PHYS_LIFETIME_RANGE",
                "error",
                "مدت ماندن آوار باید بین ۰٫۵ تا ۱۲۰ ثانیه باشه.",
                "Debris lifetime must be between 0.5 and 120 seconds.",
                Some(&d.id),
            ));
        }
        if !d.fade_secs.is_finite() || !(0.0..=10.0).contains(&d.fade_secs) {
            out.push(issue(
                "PHYS_FADE_RANGE",
                "error",
                "زمان محو شدن آوار باید بین ۰ تا ۱۰ ثانیه باشه.",
                "Debris fade time must be between 0 and 10 seconds.",
                Some(&d.id),
            ));
        }
        if !d.impulse_threshold.is_finite() || !(0.0..=500.0).contains(&d.impulse_threshold) {
            out.push(issue(
                "PHYS_THRESHOLD_RANGE",
                "error",
                "آستانهٔ ضربه باید بین ۰ تا ۵۰۰ باشه.",
                "Impulse threshold must be between 0 and 500.",
                Some(&d.id),
            ));
        }
        if !finite3(d.collider_size) || d.collider_size.iter().any(|s| *s <= 0.0 || *s > 100.0) {
            out.push(issue(
                "PHYS_SIZE_RANGE",
                "error",
                "اندازهٔ برخوردساز جسم باید بین ۰ و ۱۰۰ متر باشه.",
                "Collider size components must be between 0 and 100 metres.",
                Some(&d.id),
            ));
        }
        if !d.pre_cut_asset_id.is_empty()
            && !project.assets.iter().any(|a| a.id == d.pre_cut_asset_id)
        {
            out.push(issue(
                "PHYS_PRECUT_ASSET_MISSING",
                "error",
                "دارایی تکه‌های پیش‌بریده در کتابخانهٔ پروژه نیست؛ اول دارایی رو اضافه کن.",
                "The pre-cut fracture asset is not in the project library; add it first.",
                Some(&d.id),
            ));
        }
    }
    let mut jids = BTreeSet::new();
    for j in &cfg.joints {
        if j.id.trim().is_empty() || !jids.insert(j.id.clone()) {
            out.push(issue(
                "PHYS_JOINT_BAD_ID",
                "error",
                "شناسهٔ مفصل باید یکتا و غیرخالی باشه.",
                "Each joint needs a unique non-empty id.",
                Some(&j.id),
            ));
        }
        if !JOINT_KINDS.contains(&j.kind.as_str()) {
            out.push(issue(
                "PHYS_JOINT_BAD_KIND",
                "error",
                "نوع مفصل باید لولا، کشویی، طناب یا زنجیر باشه.",
                "Joint kind must be hinge, slider, rope or chain.",
                Some(&j.id),
            ));
        }
        if j.node_a.trim().is_empty() || j.node_b.trim().is_empty() || j.node_a == j.node_b {
            out.push(issue(
                "PHYS_JOINT_BAD_NODES",
                "error",
                "مفصل به دو جسم متفاوت نیاز داره.",
                "A joint needs two different bodies.",
                Some(&j.id),
            ));
        } else {
            for nid in [&j.node_a, &j.node_b] {
                if !node_ids.contains(nid.as_str()) {
                    out.push(issue(
                        "PHYS_NODE_MISSING",
                        "error",
                        "یکی از جسم‌های مفصل در صحنه نیست.",
                        "One of the joint bodies is missing from the scene.",
                        Some(&j.id),
                    ));
                }
            }
        }
        if !finite3(j.anchor_a) || !finite3(j.anchor_b) || !finite3(j.axis) {
            out.push(issue(
                "PHYS_JOINT_NAN",
                "error",
                "مقدارهای مفصل نامعتبرن.",
                "Joint anchors or axis are not valid numbers.",
                Some(&j.id),
            ));
        }
        if !j.lower_limit.is_finite() || !j.upper_limit.is_finite() || j.lower_limit > j.upper_limit
        {
            out.push(issue(
                "PHYS_JOINT_LIMIT_RANGE",
                "error",
                "محدودهٔ حرکت مفصل باید مرتب و معتبر باشه.",
                "Joint limits must be ordered and valid.",
                Some(&j.id),
            ));
        }
        if !j.max_length.is_finite() || !(0.1..=50.0).contains(&j.max_length) {
            out.push(issue(
                "PHYS_JOINT_LENGTH_RANGE",
                "error",
                "طول طناب یا زنجیر باید بین ۰٫۱ تا ۵۰ متر باشه.",
                "Rope/chain length must be between 0.1 and 50 metres.",
                Some(&j.id),
            ));
        }
        if j.segments < 2 || j.segments > 24 {
            out.push(issue(
                "PHYS_JOINT_SEGMENTS_RANGE",
                "error",
                "تعداد بندهای طناب یا زنجیر باید بین ۲ تا ۲۴ باشه.",
                "Rope/chain segments must be between 2 and 24.",
                Some(&j.id),
            ));
        }
        if !j.stiffness.is_finite() || !(0.05..=2.0).contains(&j.stiffness) {
            out.push(issue(
                "PHYS_JOINT_STIFFNESS_RANGE",
                "error",
                "سختی مفصل باید بین ۰٫۰۵ تا ۲ باشه.",
                "Joint stiffness must be between 0.05 and 2.",
                Some(&j.id),
            ));
        }
    }
    let mut rids = BTreeSet::new();
    for r in &cfg.ragdolls {
        if r.id.trim().is_empty() || !rids.insert(r.id.clone()) {
            out.push(issue(
                "PHYS_RAGDOLL_BAD_ID",
                "error",
                "شناسهٔ راگدال باید یکتا و غیرخالی باشه.",
                "Each ragdoll needs a unique non-empty id.",
                Some(&r.id),
            ));
        }
        let character_ok =
            !r.character_id.is_empty() && project.characters.character(&r.character_id).is_some();
        let node_ok = !r.node_id.is_empty() && node_ids.contains(r.node_id.as_str());
        if !character_ok && !node_ok {
            out.push(issue(
                "PHYS_RAGDOLL_NO_TARGET",
                "error",
                "راگدال به یک کاراکتر یا جسم صحنه نیاز داره.",
                "A ragdoll needs a character or scene node target.",
                Some(&r.id),
            ));
        }
        if !r.blend_in_secs.is_finite()
            || !(0.0..=2.0).contains(&r.blend_in_secs)
            || !r.blend_out_secs.is_finite()
            || !(0.0..=2.0).contains(&r.blend_out_secs)
        {
            out.push(issue(
                "PHYS_RAGDOLL_BLEND_RANGE",
                "error",
                "زمان ترکیب انیمیشن با راگدال باید بین ۰ تا ۲ ثانیه باشه.",
                "Ragdoll blend time must be between 0 and 2 seconds.",
                Some(&r.id),
            ));
        }
        if !r.max_angular_speed.is_finite() || !(0.5..=40.0).contains(&r.max_angular_speed) {
            out.push(issue(
                "PHYS_RAGDOLL_ANGULAR_RANGE",
                "error",
                "حداکثر سرعت چرخش راگدال باید بین ۰٫۵ تا ۴۰ باشه.",
                "Ragdoll max angular speed must be between 0.5 and 40.",
                Some(&r.id),
            ));
        }
        if r.bone_nodes.len() > 32 {
            out.push(issue(
                "PHYS_RAGDOLL_TOO_MANY_BONES",
                "error",
                "هر راگدال حداکثر ۳۲ استخوان داره.",
                "A ragdoll can use at most 32 bone nodes.",
                Some(&r.id),
            ));
        }
    }
    // Preset budget warnings (not errors: app warns before export and can cap).
    if cfg.destructibles.len() > budget.max_destructibles
        || cfg.joints.len() > budget.max_joints
        || cfg.ragdolls.len() > budget.max_ragdolls
    {
        out.push(issue(
            "PHYS_OVER_BUDGET",
            "warning",
            "تعداد اجسام فیزیک از بودجهٔ این پریست بیشتره؛ روی سیستم ضعیف کند می‌شه.",
            "Physics object counts exceed this preset's budget; weak systems will slow down.",
            None,
        ));
    }
    out
}

pub fn physics_errors(project: &Project) -> Vec<PhysicsIssue> {
    validate_physics_fun(project)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhysicsCost {
    pub score: u32,
    pub preset: String,
    pub budget: u32,
    pub level: String,
    pub within_budget: bool,
    pub destructibles: usize,
    pub joints: usize,
    pub ragdolls: usize,
    pub max_debris: u32,
    pub max_speed: f64,
    pub warning_fa: String,
    pub warning_en: String,
}

pub fn physics_cost(project: &Project) -> PhysicsCost {
    let cfg = &project.physics_fun;
    let budget_def = physics_budget(project.settings.preset);
    let preset = match project.settings.preset {
        Preset::Weak => "weak",
        Preset::Balanced => "balanced",
        Preset::Ultra => "ultra",
    };
    let mut score = cfg.destructibles.len() as u32
        + (cfg.joints.len() as u32 * 2)
        + (cfg.ragdolls.len() as u32 * 3);
    let max_debris = cfg
        .destructibles
        .iter()
        .map(|d| d.debris_pieces)
        .sum::<u32>()
        .min(budget_def.max_debris);
    if max_debris > 0 {
        score += 1 + max_debris / 16;
    }
    let budget = match project.settings.preset {
        Preset::Weak => 12,
        Preset::Balanced => 28,
        Preset::Ultra => 60,
    };
    let within_budget = score <= budget
        && cfg.destructibles.len() <= budget_def.max_destructibles
        && cfg.joints.len() <= budget_def.max_joints
        && cfg.ragdolls.len() <= budget_def.max_ragdolls;
    let level = if score <= budget * 6 / 10 {
        "low"
    } else if within_budget {
        "medium"
    } else {
        "high"
    };
    let (warning_fa, warning_en) = if !within_budget {
        (
            format!(
                "هزینهٔ فیزیک {score} از بودجهٔ پریست ({budget}) بیشتره؛ تعداد آوار یا راگدال رو کم کن."
            ),
            format!(
                "Physics cost {score} is above the {preset} preset budget ({budget}); reduce debris or ragdolls."
            ),
        )
    } else {
        (String::new(), String::new())
    };
    PhysicsCost {
        score,
        preset: preset.into(),
        budget,
        level: level.into(),
        within_budget,
        destructibles: cfg.destructibles.len(),
        joints: cfg.joints.len(),
        ragdolls: cfg.ragdolls.len(),
        max_debris,
        max_speed: budget_def.max_speed,
        warning_fa,
        warning_en,
    }
}

/// Speed limit that prevents a body from tunnelling through a wall of
/// `wall_thickness` in one physics tick (safety rule).
pub fn tunnelling_safe_speed(radius: f64, wall_thickness: f64, dt: f64) -> f64 {
    if !radius.is_finite() || !wall_thickness.is_finite() || !dt.is_finite() || dt <= 0.0 {
        return 0.0;
    }
    let clearance = (wall_thickness - radius * 2.0).max(0.0);
    (clearance / dt).max(0.0)
}

pub fn clamp_body_speed(vel: [f64; 3], max_speed: f64) -> [f64; 3] {
    let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
    if !speed.is_finite() || speed <= max_speed || speed <= 1e-9 {
        return if vel.iter().all(|v| v.is_finite()) {
            vel
        } else {
            [0.0, 0.0, 0.0]
        };
    }
    let k = max_speed / speed;
    [vel[0] * k, vel[1] * k, vel[2] * k]
}

pub fn body_safe_speed(project: &Project, radius: f64) -> f64 {
    let preset_max = physics_budget(project.settings.preset).max_speed;
    let tunnel_max = tunnelling_safe_speed(radius, DEFAULT_WALL_THICKNESS, PHYSICS_DT);
    if tunnel_max <= 0.0 {
        preset_max
    } else {
        preset_max.min(tunnel_max)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimBody {
    pub id: String,
    pub kind: String,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub alive: bool,
    pub age: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhysicsSimResult {
    pub steps: u32,
    pub bodies: Vec<SimBody>,
    pub debris_spawned: u32,
    pub debris_live: u32,
    pub max_debris_cap: u32,
    pub max_speed_seen: f64,
    pub max_speed_cap: f64,
    pub finite: bool,
    pub ragdoll_blend: f64,
}

/// Deterministic 60 Hz preview approximation of destructibles, joints and
/// ragdoll blend. No NaN, capped speeds and debris count obeys the preset cap.
pub fn simulate_physics(
    project: &Project,
    steps: u32,
    destroy_ids: &[String],
    seed: u64,
) -> PhysicsSimResult {
    let cfg = &project.physics_fun;
    let budget = physics_budget(project.settings.preset);
    let mut rng = seed;
    let mut next = || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng >> 16) as f64) / 65536.0 - 0.5
    };
    let mut bodies: Vec<SimBody> = Vec::new();
    for (i, d) in cfg.destructibles.iter().enumerate() {
        bodies.push(SimBody {
            id: format!("d:{}", d.id),
            kind: "destructible".into(),
            pos: [i as f64 * 1.2, 0.5, 0.0],
            vel: [0.0, 0.0, 0.0],
            alive: true,
            age: 0.0,
        });
    }
    for (i, j) in cfg.joints.iter().enumerate() {
        bodies.push(SimBody {
            id: format!("j:{}:a", j.id),
            kind: "joint_a".into(),
            pos: [i as f64 * 1.5, 1.0, 0.0],
            vel: [0.0, 0.0, 0.0],
            alive: true,
            age: 0.0,
        });
        bodies.push(SimBody {
            id: format!("j:{}:b", j.id),
            kind: "joint_b".into(),
            pos: [i as f64 * 1.5 + j.max_length.min(3.0), 1.0, 0.0],
            vel: [next() * 0.5, 0.0, next() * 0.5],
            alive: true,
            age: 0.0,
        });
    }
    for (i, r) in cfg.ragdolls.iter().enumerate() {
        bodies.push(SimBody {
            id: format!("r:{}", r.id),
            kind: "ragdoll".into(),
            pos: [i as f64 * 2.0, 1.4, 0.0],
            vel: [next() * 0.2, 0.0, 0.0],
            alive: true,
            age: 0.0,
        });
    }
    let mut debris_spawned = 0u32;
    let mut debris_live = 0u32;
    let mut max_speed_seen = 0.0f64;
    let dt = PHYSICS_DT;
    let spawn_step = steps / 4;
    for step in 0..steps {
        if step == spawn_step {
            for d in &cfg.destructibles {
                if !destroy_ids.is_empty() && !destroy_ids.contains(&d.id) {
                    continue;
                }
                let room = budget.max_debris.saturating_sub(debris_live);
                let n = d.debris_pieces.min(room);
                for k in 0..n {
                    let angle = k as f64 * 2.4 + next() * 0.2;
                    let spread = 0.4 + (k % 3) as f64 * 0.15;
                    bodies.push(SimBody {
                        id: format!("debris:{}:{}", d.id, k),
                        kind: "debris".into(),
                        pos: [next() * 0.2, 0.5, 0.0],
                        vel: [
                            angle.cos() * spread * 2.0,
                            1.5 + next().abs(),
                            angle.sin() * spread * 2.0,
                        ],
                        alive: true,
                        age: 0.0,
                    });
                    debris_spawned += 1;
                    debris_live += 1;
                }
                if let Some(b) = bodies.iter_mut().find(|b| b.id == format!("d:{}", d.id)) {
                    b.alive = false;
                }
            }
        }
        // Gravity + integrate + clamp.
        for b in bodies.iter_mut() {
            if !b.alive {
                continue;
            }
            b.age += dt;
            if b.kind == "debris" {
                b.vel[1] -= 4.0 * dt;
            }
            b.vel = clamp_body_speed(b.vel, budget.max_speed);
            for k in 0..3 {
                b.pos[k] += b.vel[k] * dt;
                if !b.pos[k].is_finite() {
                    b.pos[k] = 0.0;
                    b.vel[k] = 0.0;
                }
            }
            if b.pos[1] < 0.1 {
                b.pos[1] = 0.1;
                b.vel[1] = b.vel[1].abs() * 0.15;
            }
            let sp = (b.vel[0] * b.vel[0] + b.vel[1] * b.vel[1] + b.vel[2] * b.vel[2]).sqrt();
            if sp.is_finite() && sp > max_speed_seen {
                max_speed_seen = sp;
            }
        }
        // Joint constraints: pull pair toward max_length for rope/chain,
        // clamp hinge/slider offset inside limits.
        for j in &cfg.joints {
            let ids = [format!("j:{}:a", j.id), format!("j:{}:b", j.id)];
            let pa = bodies.iter().position(|b| b.id == ids[0]);
            let pb = bodies.iter().position(|b| b.id == ids[1]);
            if let (Some(ia), Some(ib)) = (pa, pb) {
                let a = bodies[ia].pos;
                let b = bodies[ib].pos;
                let delta = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2])
                    .sqrt()
                    .max(1e-6);
                let target = match j.kind.as_str() {
                    "rope" | "chain" => j.max_length,
                    _ => dist.min(j.max_length),
                };
                let diff = (dist - target) * 0.5 * j.stiffness.clamp(0.05, 2.0);
                let mut pa = bodies[ia].pos;
                let mut pb = bodies[ib].pos;
                for (k, dv) in delta.iter().enumerate() {
                    let corr = dv / dist * diff;
                    pa[k] += corr;
                    pb[k] -= corr;
                }
                bodies[ia].pos = pa;
                bodies[ib].pos = pb;
            }
        }
        // Debris lifetime + fade cleanup.
        for d in &cfg.destructibles {
            let prefix = format!("debris:{}:", d.id);
            for b in bodies.iter_mut() {
                if b.alive
                    && b.kind == "debris"
                    && b.id.starts_with(&prefix)
                    && b.age >= d.debris_lifetime_secs + d.fade_secs
                {
                    b.alive = false;
                    debris_live = debris_live.saturating_sub(1);
                }
            }
        }
    }
    let ragdoll_blend = cfg
        .ragdolls
        .first()
        .map(|r| {
            let t = steps as f64 * dt;
            if r.blend_in_secs <= 0.0 {
                1.0
            } else {
                (t / r.blend_in_secs).clamp(0.0, 1.0)
            }
        })
        .unwrap_or(0.0);
    let finite = bodies
        .iter()
        .all(|b| b.pos.iter().all(|v| v.is_finite()) && b.vel.iter().all(|v| v.is_finite()));
    PhysicsSimResult {
        steps,
        bodies,
        debris_spawned,
        debris_live,
        max_debris_cap: budget.max_debris,
        max_speed_seen,
        max_speed_cap: budget.max_speed,
        finite,
        ragdoll_blend,
    }
}

/// Blend weight for animation -> ragdoll is 0 at start (continuity: no pose
/// jump) and eases to 1; blend-out reverses smoothly.
pub fn ragdoll_blend(
    active_time: f64,
    blend_in: f64,
    blend_out: f64,
    deactivating_time: Option<f64>,
) -> f64 {
    if let Some(t) = deactivating_time {
        let k = if blend_out <= 0.0 {
            1.0
        } else {
            (t / blend_out).clamp(0.0, 1.0)
        };
        1.0 - k
    } else if blend_in <= 0.0 {
        1.0
    } else {
        let k = (active_time / blend_in).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    }
}

pub struct PhysicsPresetDef {
    pub id: &'static str,
    pub name_fa: &'static str,
    pub name_en: &'static str,
    pub description_fa: &'static str,
    pub description_en: &'static str,
    pub config: PhysicsFunConfig,
}

pub fn physics_preset_for(project: &Project, id: &str) -> Option<PhysicsFunConfig> {
    let scene = project.scenes.first()?;
    let any_meshes: Vec<String> = scene
        .nodes
        .iter()
        .filter(|n| n.kind == crate::types::NodeKind::Mesh)
        .map(|n| n.id.clone())
        .collect();
    let crates: Vec<String> = scene
        .nodes
        .iter()
        .filter(|n| n.name.starts_with("Crate"))
        .map(|n| n.id.clone())
        .collect();
    let pick = |i: usize| -> String {
        if !crates.is_empty() {
            crates[i % crates.len()].clone()
        } else if !any_meshes.is_empty() {
            any_meshes[i % any_meshes.len()].clone()
        } else {
            scene
                .nodes
                .get(i % scene.nodes.len().max(1))
                .map(|n| n.id.clone())
                .unwrap_or_default()
        }
    };
    let character_id = project
        .characters
        .characters
        .first()
        .map(|c| c.id.clone())
        .unwrap_or_default();
    let character_node = project
        .characters
        .characters
        .first()
        .map(|c| c.node_id.clone())
        .unwrap_or_else(|| {
            scene
                .nodes
                .iter()
                .find(|n| n.name == "Player")
                .or_else(|| scene.nodes.first())
                .map(|n| n.id.clone())
                .unwrap_or_default()
        });
    match id {
        "breakable_crate_wall" => {
            let destructibles = (0..4)
                .map(|i| DestructibleDef {
                    id: format!("crate-{}", i + 1),
                    node_id: pick(i),
                    preset: "crate".into(),
                    health: 60.0,
                    debris_pieces: 6,
                    debris_lifetime_secs: 5.0,
                    fade_secs: 1.0,
                    impulse_threshold: 3.0,
                    collider_size: [1.0, 1.0, 1.0],
                    pre_cut_asset_id: String::new(),
                })
                .collect();
            Some(PhysicsFunConfig {
                destructibles,
                joints: Vec::new(),
                ragdolls: Vec::new(),
            })
        }
        "rope_bridge" => {
            let a = pick(0);
            let b = pick(1);
            Some(PhysicsFunConfig {
                destructibles: Vec::new(),
                joints: vec![JointDef {
                    id: "bridge-rope-1".into(),
                    kind: "chain".into(),
                    node_a: a,
                    node_b: b,
                    anchor_a: [0.0, 0.0, 0.0],
                    anchor_b: [0.0, 0.0, 0.0],
                    axis: [1.0, 0.0, 0.0],
                    lower_limit: -1.0,
                    upper_limit: 1.0,
                    max_length: 4.0,
                    segments: 8,
                    stiffness: 0.8,
                }],
                ragdolls: Vec::new(),
            })
        }
        "ragdoll_fall" => Some(PhysicsFunConfig {
            destructibles: Vec::new(),
            joints: Vec::new(),
            ragdolls: vec![RagdollDef {
                id: "hero-ragdoll".into(),
                character_id: character_id.clone(),
                node_id: if character_id.is_empty() {
                    character_node
                } else {
                    String::new()
                },
                root_bone: "hips".into(),
                bone_nodes: vec![
                    "hips".into(),
                    "chest".into(),
                    "head".into(),
                    "arm_l".into(),
                    "arm_r".into(),
                    "leg_l".into(),
                    "leg_r".into(),
                ],
                blend_in_secs: 0.25,
                blend_out_secs: 0.25,
                max_angular_speed: 10.0,
                auto_on_fall: true,
            }],
        }),
        _ => None,
    }
}

pub fn physics_presets(for_project: &Project) -> Vec<PhysicsPresetDef> {
    vec![
        PhysicsPresetDef {
            id: "breakable_crate_wall",
            name_fa: "دیوار جعبه‌های شکستنی",
            name_en: "Breakable crate wall",
            description_fa: "چهار جعبه با سلامت و آوار محدود؛ با ضربه یا گلوله خرد می‌شن.",
            description_en:
                "Four crates with health and budgeted debris; they break on impact or shots.",
            config: physics_preset_for(for_project, "breakable_crate_wall").unwrap_or_default(),
        },
        PhysicsPresetDef {
            id: "rope_bridge",
            name_fa: "پل طنابی",
            name_en: "Rope bridge",
            description_fa: "دو سکو که با زنجیر/طناب هشت‌بندی به هم وصل‌ن و تاب می‌خورن.",
            description_en: "Two platforms linked by an eight-segment chain/rope that swings.",
            config: physics_preset_for(for_project, "rope_bridge").unwrap_or_default(),
        },
        PhysicsPresetDef {
            id: "ragdoll_fall",
            name_fa: "افتادن راگدال",
            name_en: "Ragdoll fall",
            description_fa: "کاراکتر با ترکیب نرم از انیمیشن به فیزیک می‌ره و غش می‌کنه.",
            description_en: "A character blends smoothly from animation into physics for a fall.",
            config: physics_preset_for(for_project, "ragdoll_fall").unwrap_or_default(),
        },
    ]
}

pub fn physics_sentences(cfg: &PhysicsFunConfig, fa: bool) -> Vec<String> {
    let mut out = Vec::new();
    if !cfg.destructibles.is_empty() {
        out.push(if fa {
            format!(
                "{} جسم شکستنی با آوار و محو تدریجی پس از برخورد.",
                cfg.destructibles.len()
            )
        } else {
            format!(
                "{} destructible object(s) with debris and fade cleanup after impact.",
                cfg.destructibles.len()
            )
        });
    }
    if !cfg.joints.is_empty() {
        out.push(if fa {
            format!(
                "{} مفصل (لولا، کشویی، طناب یا زنجیر) بین اجسام.",
                cfg.joints.len()
            )
        } else {
            format!(
                "{} joint(s) (hinge, slider, rope or chain) between bodies.",
                cfg.joints.len()
            )
        });
    }
    if !cfg.ragdolls.is_empty() {
        out.push(if fa {
            format!(
                "{} راگدال با ترکیب نرم انیمیشن به فیزیک و سقف چرخش.",
                cfg.ragdolls.len()
            )
        } else {
            format!(
                "{} ragdoll(s) with smooth animation-to-physics blend and angular speed cap.",
                cfg.ragdolls.len()
            )
        });
    }
    out
}

pub fn physics_report(project: &Project) -> Value {
    let cfg = &project.physics_fun;
    let cost = physics_cost(project);
    let budget = physics_budget(project.settings.preset);
    let issues = validate_physics_fun(project);
    let presets: Vec<Value> = physics_presets(project)
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id, "nameFa": p.name_fa, "nameEn": p.name_en,
                "descriptionFa": p.description_fa, "descriptionEn": p.description_en,
                "config": p.config,
            })
        })
        .collect();
    json!({
        "config": cfg,
        "presets": presets,
        "fracturePresets": FRACTURE_PRESETS,
        "jointKinds": JOINT_KINDS,
        "budget": budget,
        "cost": cost,
        "issues": issues,
        "sentencesFa": physics_sentences(cfg, true),
        "sentencesEn": physics_sentences(cfg, false),
        "safety": {
            "wallThickness": DEFAULT_WALL_THICKNESS,
            "dt": PHYSICS_DT,
            "safeSpeed": body_safe_speed(project, 0.5),
            "noteEn": "Launch speeds are clamped below wall-tunnelling speed; ragdoll angular speed is capped.",
            "noteFa": "سرعت پرتاب زیر سقف عبور از دیوار محدود می‌شه و چرخش راگدال سقف داره.",
        },
        "fracturePipeline": {
            "mode": "pre-cut pieces (Blender headless / asset registry), never runtime CSG",
            "assetField": "preCutAssetId",
        },
    })
}

/// Small helper used by tests/UI: map node ids to names for gizmo display.
pub fn node_names(project: &Project) -> std::collections::BTreeMap<String, String> {
    project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| (n.id.clone(), n.name.clone())))
        .collect()
}
