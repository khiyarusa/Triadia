//! Stage 49 automated playtest bots: seeded deterministic navigation/explore/
//! goal/fuzz/replay bots, readable fa/en reports with map markers, stuck-point
//! / soft-lock detection, replay files and CI bot suite.

use crate::types::{MeshShape, Node, NodeKind, Preset, Project};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const BOT_KINDS: [&str; 5] = ["wander", "explore", "goal_seek", "fuzzer", "replay"];
pub const MAX_BOT_RUNS: usize = 8;
pub const BOT_REPLAY_VERSION: u32 = 1;
pub const BOT_DT: f64 = 1.0 / 60.0;

fn default_true() -> bool {
    true
}
fn default_max_seconds() -> f64 {
    15.0
}
fn default_time_box() -> f64 {
    30.0
}
fn default_softlock() -> f64 {
    6.0
}
fn default_kind() -> String {
    "goal_seek".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotRunConfig {
    pub id: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub seed: u64,
    #[serde(default = "default_max_seconds")]
    pub max_seconds: f64,
    #[serde(default = "default_time_box")]
    pub time_box_secs: f64,
    #[serde(default = "default_softlock")]
    pub softlock_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BotConfig {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<BotRunConfig>,
    #[serde(default = "default_true")]
    pub ci_enabled: bool,
    #[serde(default = "default_max_seconds")]
    pub time_box_secs: f64,
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            ci_enabled: true,
            time_box_secs: default_time_box(),
        }
    }
}

impl BotConfig {
    pub fn is_default(&self) -> bool {
        self.runs.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.runs.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotIssue {
    pub code: String,
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
    pub entity_id: Option<String>,
}

fn issue(code: &str, sev: &str, fa: &str, en: &str, id: Option<&str>) -> BotIssue {
    BotIssue {
        code: code.into(),
        severity: sev.into(),
        message_fa: fa.into(),
        message_en: en.into(),
        entity_id: id.map(String::from),
    }
}

pub fn validate_bot_config(cfg: &BotConfig) -> Vec<BotIssue> {
    let mut out = Vec::new();
    if cfg.runs.len() > MAX_BOT_RUNS {
        out.push(issue(
            "BOT_TOO_MANY_RUNS",
            "error",
            "حداکثر ۸ اجرای ربات در هر مجموعه مجازه.",
            "At most 8 bot runs are allowed.",
            None,
        ));
    }
    if !cfg.time_box_secs.is_finite() || !(1.0..=120.0).contains(&cfg.time_box_secs) {
        out.push(issue(
            "BOT_TIMEBOX_RANGE",
            "error",
            "سقف زمان اجرای ربات باید بین ۱ تا ۱۲۰ ثانیه باشه.",
            "Bot time box must be between 1 and 120 seconds.",
            None,
        ));
    }
    let mut ids = BTreeSet::new();
    for r in &cfg.runs {
        if r.id.trim().is_empty() || !ids.insert(r.id.clone()) {
            out.push(issue(
                "BOT_BAD_ID",
                "error",
                "شناسهٔ هر اجرای ربات باید یکتا و غیرخالی باشه.",
                "Each bot run needs a unique non-empty id.",
                Some(&r.id),
            ));
        }
        if !BOT_KINDS.contains(&r.kind.as_str()) {
            out.push(issue(
                "BOT_BAD_KIND",
                "error",
                "نوع ربات باید گشت‌زن، کاوشگر، هدف‌جو، فازر یا بازپخش باشه.",
                "Bot kind must be wander, explore, goal_seek, fuzzer or replay.",
                Some(&r.id),
            ));
        }
        if !r.max_seconds.is_finite() || !(1.0..=300.0).contains(&r.max_seconds) {
            out.push(issue(
                "BOT_MAX_SECONDS_RANGE",
                "error",
                "مدت اجرای ربات باید بین ۱ تا ۳۰۰ ثانیه باشه.",
                "Bot max seconds must be between 1 and 300.",
                Some(&r.id),
            ));
        }
        if !r.time_box_secs.is_finite() || !(1.0..=120.0).contains(&r.time_box_secs) {
            out.push(issue(
                "BOT_TIMEBOX_RANGE",
                "error",
                "سقف زمان اجرای ربات باید بین ۱ تا ۱۲۰ ثانیه باشه.",
                "Bot time box must be between 1 and 120 seconds.",
                Some(&r.id),
            ));
        }
        if !r.softlock_secs.is_finite() || !(1.0..=60.0).contains(&r.softlock_secs) {
            out.push(issue(
                "BOT_SOFTLOCK_RANGE",
                "error",
                "زمان تشخیص گیرکردن باید بین ۱ تا ۶۰ ثانیه باشه.",
                "Soft-lock timeout must be between 1 and 60 seconds.",
                Some(&r.id),
            ));
        }
        let cap = cfg.time_box_secs.min(r.time_box_secs);
        if r.max_seconds > cap {
            out.push(issue(
                "BOT_TIME_BOX_CLAMPED",
                "warning",
                "مدت اجرای ربات از سقف زمان بیشتره؛ ربات سر وقت متوقف می‌شه.",
                "Bot max seconds exceeds the time box; the run stops at the box cap.",
                Some(&r.id),
            ));
        }
    }
    out
}

pub fn bot_errors(cfg: &BotConfig) -> Vec<BotIssue> {
    validate_bot_config(cfg)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

pub fn bot_presets() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    BotConfig,
)> {
    let runs = vec![
        BotRunConfig {
            id: "goal-seek".into(),
            kind: "goal_seek".into(),
            seed: 7,
            max_seconds: 15.0,
            time_box_secs: 30.0,
            softlock_secs: 6.0,
        },
        BotRunConfig {
            id: "explore".into(),
            kind: "explore".into(),
            seed: 11,
            max_seconds: 15.0,
            time_box_secs: 30.0,
            softlock_secs: 6.0,
        },
        BotRunConfig {
            id: "wander".into(),
            kind: "wander".into(),
            seed: 23,
            max_seconds: 12.0,
            time_box_secs: 30.0,
            softlock_secs: 6.0,
        },
        BotRunConfig {
            id: "fuzzer".into(),
            kind: "fuzzer".into(),
            seed: 31,
            max_seconds: 10.0,
            time_box_secs: 30.0,
            softlock_secs: 5.0,
        },
    ];
    let quick = BotConfig {
        runs: vec![
            BotRunConfig {
                id: "quick-goal".into(),
                kind: "goal_seek".into(),
                seed: 3,
                max_seconds: 8.0,
                time_box_secs: 15.0,
                softlock_secs: 4.0,
            },
            BotRunConfig {
                id: "quick-fuzz".into(),
                kind: "fuzzer".into(),
                seed: 9,
                max_seconds: 6.0,
                time_box_secs: 15.0,
                softlock_secs: 4.0,
            },
        ],
        ci_enabled: true,
        time_box_secs: 15.0,
    };
    vec![
        (
            "ci_quick",
            "سریع CI",
            "CI quick",
            "دو ربات کوتاه هدف‌جو و فازر برای هر تغییر؛ مناسب خط لوله.",
            "Two short goal and fuzzer bots for every change; good for CI.",
            quick,
        ),
        (
            "full_suite",
            "مجموعهٔ کامل",
            "Full suite",
            "چهار ربات هدف‌جو، کاوشگر، گشت‌زن و فازر با دانه‌های ثابت برای پیدا کردن گیرکردن و نقاط بن‌بست.",
            "Four goal, explore, wander and fuzzer bots with fixed seeds to find soft-locks and stuck spots.",
            BotConfig { runs, ci_enabled: true, time_box_secs: 30.0 },
        ),
    ]
}

#[derive(Debug, Clone)]
struct BoxCol {
    center: [f64; 3],
    half: [f64; 3],
}

#[derive(Debug, Clone)]
struct Level {
    boxes: Vec<BoxCol>,
    spawn: [f64; 3],
    goal: Option<[f64; 3]>,
    stars: Vec<[f64; 3]>,
    template: String,
}

fn node_pos(n: &Node) -> [f64; 3] {
    n.transform.position
}

fn node_half_size(n: &Node) -> [f64; 3] {
    let scale = n.transform.scale;
    let mut size = [1.0f64, 0.4, 1.0];
    for c in &n.components {
        if let crate::types::Component::Mesh { shape, .. } = c {
            match shape {
                MeshShape::Box { size: s }
                | MeshShape::Plane { size: s }
                | MeshShape::Ramp { size: s } => {
                    for i in 0..3 {
                        size[i] = s[i].abs().max(0.2) * 0.5;
                    }
                }
                MeshShape::Sphere { radius } => {
                    let r = radius.abs().max(0.2) * 0.5;
                    size = [r, r, r];
                }
                MeshShape::Cylinder { radius, height }
                | MeshShape::Capsule { radius, height }
                | MeshShape::Cone { radius, height } => {
                    let r = radius.abs().max(0.2) * 0.5;
                    size = [r, height.abs().max(0.2) * 0.5, r];
                }
            }
        }
    }
    [
        size[0] * scale[0].abs().max(0.1),
        size[1] * scale[1].abs().max(0.1),
        size[2] * scale[2].abs().max(0.1),
    ]
}

fn build_level(project: &Project, injected_softlock: bool) -> Level {
    let mut boxes = Vec::new();
    let mut spawn = [0.0, 0.2, 0.0];
    let mut goal = None;
    let mut stars = Vec::new();
    let mut template = project.template_origin.clone();
    if let Some(scene) = project.scenes.first() {
        for n in &scene.nodes {
            let p = node_pos(n);
            let half = node_half_size(n);
            if n.kind == NodeKind::Platform || n.kind == NodeKind::Mesh {
                boxes.push(BoxCol { center: p, half });
            }
            let low = n.name.to_lowercase();
            if low.contains("player") {
                spawn = [p[0], p[1] + 0.5, p[2]];
            }
            if low.contains("goal") || low.contains("finish") || low.contains("flag") {
                goal = Some([p[0], p[1], p[2]]);
            }
            if low.contains("star") || low.contains("coin") || low.contains("collect") {
                stars.push([p[0], p[1], p[2]]);
            }
        }
    }
    if template.is_empty() {
        template = "slice".into();
    }
    // Guarantee a floor if the scene has none near the player.
    if boxes.is_empty() {
        boxes.push(BoxCol {
            center: [0.0, -0.25, 0.0],
            half: [12.0, 0.25, 12.0],
        });
    }
    if injected_softlock {
        // A sealed room around the player with the goal outside => soft-lock.
        let sx = spawn[0];
        let sz = spawn[2];
        let sy = spawn[1];
        boxes.push(BoxCol {
            center: [sx + 1.5, sy, sz],
            half: [0.5, 4.0, 4.0],
        });
        boxes.push(BoxCol {
            center: [sx - 1.5, sy, sz],
            half: [0.5, 4.0, 4.0],
        });
        boxes.push(BoxCol {
            center: [sx, sy, sz + 1.5],
            half: [4.0, 4.0, 0.5],
        });
        boxes.push(BoxCol {
            center: [sx, sy, sz - 1.5],
            half: [4.0, 4.0, 0.5],
        });
        goal = Some([sx + 9.0, sy, sz]);
    }
    Level {
        boxes,
        spawn,
        goal,
        stars,
        template,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotInput {
    pub frame: u32,
    pub action: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotMarker {
    /// stuck | death | goal | star | soft_lock | start | explore | fps_dip
    pub kind: String,
    pub label_fa: String,
    pub label_en: String,
    pub pos: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotReplay {
    pub version: u32,
    pub kind: String,
    pub seed: u64,
    pub preset: String,
    pub inputs: Vec<BotInput>,
    pub end_state_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotReport {
    pub run_id: String,
    pub kind: String,
    pub seed: u64,
    pub preset: String,
    pub template: String,
    pub frames: u32,
    pub duration_secs: f64,
    /// goal_reached | soft_lock | stuck | died | timeout | finished
    pub outcome: String,
    pub soft_lock: bool,
    pub deaths: u32,
    pub collected: u32,
    pub progress_cells: u32,
    pub explored_ratio: f64,
    pub stuck_points: u32,
    pub unreachable_areas: u32,
    pub fps_dips: u32,
    pub fps_budget_ms: f64,
    pub end_pos: [f64; 3],
    pub end_state_hash: String,
    pub markers: Vec<BotMarker>,
    pub summary_fa: String,
    pub summary_en: String,
    pub replay: BotReplay,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 16
    }
    fn f(&mut self) -> f64 {
        (self.next() & 0xffff) as f64 / 65535.0
    }
}

fn target_preset_ms(preset: Preset) -> f64 {
    match preset {
        Preset::Weak => 33.3,
        Preset::Balanced | Preset::Ultra => 16.6,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_simulation(
    project: &Project,
    run_id: &str,
    kind: &str,
    seed: u64,
    max_seconds: f64,
    softlock_secs: f64,
    recorded_inputs: Option<&[BotInput]>,
    injected_softlock: bool,
) -> BotReport {
    let level = build_level(project, injected_softlock);
    let preset = match project.settings.preset {
        Preset::Weak => "weak",
        Preset::Balanced => "balanced",
        Preset::Ultra => "ultra",
    };
    let budget_ms = target_preset_ms(project.settings.preset);
    let max_frames = (max_seconds.max(1.0) * 60.0).round() as u32;
    let mut rng = Rng(seed
        .wrapping_mul(2862933555777941757)
        .wrapping_add(3037000493));
    let mut pos = level.spawn;
    let mut vel: [f64; 3] = [0.0, 0.0, 0.0];
    let mut on_ground = false;
    let mut move_x = 0.0f64;
    let mut move_z = 0.0f64;
    let mut jump = false;
    let mut inputs: Vec<BotInput> = Vec::new();
    let mut markers: Vec<BotMarker> = vec![BotMarker {
        kind: "start".into(),
        label_fa: "نقطهٔ شروع".into(),
        label_en: "Start".into(),
        pos,
    }];
    let mut visited: BTreeSet<(i32, i32)> = BTreeSet::new();
    let mut stars_left = level.stars.clone();
    let mut collected = 0u32;
    let mut deaths = 0u32;
    let mut stuck_points = 0u32;
    let mut last_progress = 0.0f64;
    let mut soft_lock = false;
    let mut outcome = String::new();
    let mut frame = 0u32;
    let mut goal_reached = false;
    let mut turn_timer = 0.0f64;
    let mut fps_dips = 0u32;
    let node_count = project.scenes.first().map(|s| s.nodes.len()).unwrap_or(0) as f64;
    let render_cost_ms = 6.0 + node_count * 0.35;
    let mut explore_target: Option<(f64, f64)> = None;
    while frame < max_frames {
        let t = frame as f64 * BOT_DT;
        if let Some(rec) = recorded_inputs {
            move_x = 0.0;
            move_z = 0.0;
            jump = false;
            for i in rec.iter().filter(|i| i.frame == frame) {
                match i.action.as_str() {
                    "move_x" => move_x = i.value,
                    "move_z" => move_z = i.value,
                    "jump" => jump = i.value > 0.5,
                    _ => {}
                }
            }
            if vel[1].abs() < 1e-6 && !on_ground {
                // keep replay faithful
            }
        } else {
            turn_timer -= BOT_DT;
            match kind {
                "fuzzer" => {
                    if turn_timer <= 0.0 || frame.is_multiple_of(12) {
                        turn_timer = 0.18;
                        let r = rng.next();
                        move_x = -1.0 + ((r % 3) as f64);
                        move_z = -1.0 + (((r / 3) % 3) as f64);
                        jump = (r / 9).is_multiple_of(4);
                    }
                }
                "wander" => {
                    if turn_timer <= 0.0 {
                        turn_timer = 0.5 + rng.f() * 0.8;
                        let a = rng.f() * std::f64::consts::TAU;
                        move_x = a.cos();
                        move_z = a.sin();
                        jump = rng.f() < 0.35;
                    }
                }
                "explore" => {
                    let cell = ((pos[0] / 2.0).floor() as i32, (pos[2] / 2.0).floor() as i32);
                    let need = explore_target
                        .map(|(tx, tz)| {
                            ((pos[0] - tx).powi(2) + (pos[2] - tz).powi(2)).sqrt() < 0.6
                        })
                        .unwrap_or(true);
                    if need || turn_timer <= 0.0 {
                        turn_timer = 0.6;
                        let mut best = None;
                        let base_cell = cell;
                        for ring in 1..=5i32 {
                            let mut candidates = Vec::new();
                            for dx in -ring..=ring {
                                for dz in -ring..=ring {
                                    if dx.abs() != ring && dz.abs() != ring {
                                        continue;
                                    }
                                    let c = (base_cell.0 + dx, base_cell.1 + dz);
                                    if !visited.contains(&c) {
                                        candidates
                                            .push((c.0 as f64 * 2.0 + 1.0, c.1 as f64 * 2.0 + 1.0));
                                    }
                                }
                            }
                            if !candidates.is_empty() {
                                let idx = (rng.next() as usize) % candidates.len();
                                best = Some(candidates[idx]);
                                break;
                            }
                        }
                        if let Some((tx, tz)) = best {
                            explore_target = Some((tx, tz));
                            let dx = tx - pos[0];
                            let dz = tz - pos[2];
                            let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                            move_x = dx / len;
                            move_z = dz / len;
                            jump = rng.f() < 0.25;
                        } else {
                            let a = rng.f() * std::f64::consts::TAU;
                            move_x = a.cos();
                            move_z = a.sin();
                        }
                    }
                }
                _ => {
                    // goal_seek (and replay default without inputs)
                    if let Some(g) = level.goal {
                        let dx = g[0] - pos[0];
                        let dz = g[2] - pos[2];
                        let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                        move_x = dx / len;
                        move_z = dz / len;
                        jump = turn_timer <= 0.0;
                        if turn_timer <= 0.0 {
                            turn_timer = 0.35;
                        }
                    } else if let Some(star) = stars_left.first() {
                        let dx = star[0] - pos[0];
                        let dz = star[2] - pos[2];
                        let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                        move_x = dx / len;
                        move_z = dz / len;
                        jump = turn_timer <= 0.0;
                        if turn_timer <= 0.0 {
                            turn_timer = 0.35;
                        }
                    }
                }
            }
        }
        inputs.push(BotInput {
            frame,
            action: "move_x".into(),
            value: move_x,
        });
        inputs.push(BotInput {
            frame,
            action: "move_z".into(),
            value: move_z,
        });
        if jump {
            inputs.push(BotInput {
                frame,
                action: "jump".into(),
                value: 1.0,
            });
        }
        // Physics step.
        let speed = 4.2;
        vel[0] = move_x * speed;
        vel[2] = move_z * speed;
        if jump && on_ground {
            vel[1] = 7.2;
            on_ground = false;
        }
        vel[1] -= 18.0 * BOT_DT;
        if vel[1] < -30.0 {
            vel[1] = -30.0;
        }
        let mut next = [
            pos[0] + vel[0] * BOT_DT,
            pos[1] + vel[1] * BOT_DT,
            pos[2] + vel[2] * BOT_DT,
        ];
        // Resolve simple boxes: block side walls, land on top.
        for b in &level.boxes {
            let dx = (next[0] - b.center[0]).abs();
            let dz = (next[2] - b.center[2]).abs();
            if dx <= b.half[0] + 0.3 && dz <= b.half[2] + 0.3 {
                let bottom = next[1] - 0.25;
                let top_of_box = b.center[1] + b.half[1];
                let box_bottom = b.center[1] - b.half[1];
                if pos[1] >= top_of_box - 0.05 && bottom <= top_of_box + 0.05 && vel[1] <= 0.0 {
                    next[1] = top_of_box + 0.25;
                    vel[1] = 0.0;
                    on_ground = true;
                } else if b.half[1] > 0.5 && next[1] < top_of_box && bottom > box_bottom {
                    // Side collision: cancel horizontal move into a tall box.
                    next[0] = pos[0];
                    next[2] = pos[2];
                }
            }
        }
        pos = next;
        if pos[1] < -10.0 {
            deaths += 1;
            markers.push(BotMarker {
                kind: "death".into(),
                label_fa: "افتادن و مرگ".into(),
                label_en: "Fall death".into(),
                pos: [pos[0], 0.0, pos[2]],
            });
            pos = level.spawn;
            vel = [0.0; 3];
            last_progress = t;
        }
        let cell = ((pos[0] / 2.0).floor() as i32, (pos[2] / 2.0).floor() as i32);
        let mut progressed = false;
        if visited.insert(cell) {
            progressed = true;
        }
        if let Some(idx) = stars_left.iter().position(|s| {
            ((pos[0] - s[0]).powi(2) + (pos[2] - s[2]).powi(2)).sqrt() < 1.0
                && (pos[1] - s[1]).abs() < 2.0
        }) {
            let s = stars_left.remove(idx);
            collected += 1;
            markers.push(BotMarker {
                kind: "star".into(),
                label_fa: "ستاره جمع شد".into(),
                label_en: "Star collected".into(),
                pos: s,
            });
            progressed = true;
        }
        if let Some(g) = level.goal {
            if ((pos[0] - g[0]).powi(2) + (pos[2] - g[2]).powi(2)).sqrt() < 1.5
                && (pos[1] - g[1]).abs() < 2.5
            {
                goal_reached = true;
                outcome = "goal_reached".into();
                markers.push(BotMarker {
                    kind: "goal".into(),
                    label_fa: "هدف رسید".into(),
                    label_en: "Goal reached".into(),
                    pos: g,
                });
                frame += 1;
                break;
            }
        }
        if progressed {
            last_progress = t;
        } else if t - last_progress > softlock_secs {
            soft_lock = true;
            outcome = "soft_lock".into();
            stuck_points += 1;
            markers.push(BotMarker {
                kind: "soft_lock".into(),
                label_fa: "گیرکردن نرم (بدون پیشرفت)".into(),
                label_en: "Soft-lock (no progress)".into(),
                pos,
            });
            break;
        }
        if render_cost_ms > budget_ms {
            fps_dips += 1;
        }
        frame += 1;
    }
    if outcome.is_empty() {
        outcome = "timeout".into();
    }
    let explored_ratio = ((visited.len() as f64) / 25.0).clamp(0.0, 1.0);
    let unreachable_areas = if goal_reached || level.goal.is_none() {
        0
    } else {
        1
    };
    let end_state_hash = format!(
        "{:016x}",
        (inputs.len() as u64 * 1000003)
            ^ (pos[0].to_bits().wrapping_mul(31))
            ^ (pos[1].to_bits().wrapping_mul(37))
            ^ (pos[2].to_bits().wrapping_mul(41))
            ^ (collected as u64)
            ^ (deaths as u64) << 8
    );
    let summary_en = match outcome.as_str() {
        "goal_reached" => format!(
            "{} bot reached the goal in {:.1}s with {} death(s), {} star(s) and {} explored cell(s).",
            kind, frame as f64 * BOT_DT, deaths, collected, visited.len()
        ),
        "soft_lock" => format!(
            "{} bot got stuck near ({:.1}, {:.1}) for more than {:.0}s without progress, dying or scoring — check for a missing jump, wall or blocked path.",
            kind, pos[0], pos[2], softlock_secs
        ),
        "timeout" => format!(
            "{} bot ran out of time after {:.1}s near ({:.1}, {:.1}); {} death(s), goal not reached (unreachable area marked).",
            kind, frame as f64 * BOT_DT, pos[0], pos[2], deaths
        ),
        _ => format!("{} bot finished with outcome {}.", kind, outcome),
    };
    let summary_fa = match outcome.as_str() {
        "goal_reached" => format!(
            "ربات {} در {:.1} ثانیه به هدف رسید؛ {} مرگ، {} ستاره و {} خانهٔ کاوش‌شده.",
            kind, frame as f64 * BOT_DT, deaths, collected, visited.len()
        ),
        "soft_lock" => format!(
            "ربات {} نزدیک ({:.1}، {:.1}) بیشتر از {:.0} ثانیه بدون پیشرفت، مرگ یا امتیاز گیر کرد — پرش، دیوار یا مسیر بسته رو بررسی کن.",
            kind, pos[0], pos[2], softlock_secs
        ),
        "timeout" => format!(
            "زمان ربات {} بعد از {:.1} ثانیه نزدیک ({:.1}، {:.1}) تموم شد؛ {} مرگ و هدف نرسید (ناحیهٔ دست‌نیافتنی علامت خورد).",
            kind, frame as f64 * BOT_DT, pos[0], pos[2], deaths
        ),
        _ => format!("ربات {} با نتیجهٔ {} تمام کرد.", kind, outcome),
    };
    let replay = BotReplay {
        version: BOT_REPLAY_VERSION,
        kind: kind.into(),
        seed,
        preset: preset.into(),
        inputs,
        end_state_hash: end_state_hash.clone(),
    };
    BotReport {
        run_id: run_id.into(),
        kind: kind.into(),
        seed,
        preset: preset.into(),
        template: level.template,
        frames: frame,
        duration_secs: (frame as f64 * BOT_DT * 100.0).round() / 100.0,
        outcome,
        soft_lock,
        deaths,
        collected,
        progress_cells: visited.len() as u32,
        explored_ratio: (explored_ratio * 100.0).round() / 100.0,
        stuck_points,
        unreachable_areas,
        fps_dips,
        fps_budget_ms: budget_ms,
        end_pos: pos,
        end_state_hash,
        markers,
        summary_fa,
        summary_en,
        replay,
    }
}

pub fn run_bot(project: &Project, run: &BotRunConfig) -> BotReport {
    let cap = run
        .max_seconds
        .min(project.bot.time_box_secs.max(1.0))
        .min(run.time_box_secs.max(1.0));
    run_simulation(
        project,
        &run.id,
        &run.kind,
        run.seed,
        cap,
        run.softlock_secs,
        None,
        false,
    )
}

pub fn run_injected_softlock_bot(project: &Project, run: &BotRunConfig) -> BotReport {
    let cap = run.max_seconds.min(run.time_box_secs).min(12.0);
    run_simulation(
        project,
        &run.id,
        &run.kind,
        run.seed,
        cap,
        run.softlock_secs.min(3.0),
        None,
        true,
    )
}

pub fn replay_bot(project: &Project, replay: &BotReplay) -> BotReport {
    let soft = 6.0;
    let cap = (replay.inputs.iter().map(|i| i.frame).max().unwrap_or(0) as f64 + 1.0) * BOT_DT;
    run_simulation(
        project,
        "replay",
        &replay.kind,
        replay.seed,
        cap.min(120.0),
        soft,
        Some(&replay.inputs),
        false,
    )
}

pub fn run_bot_suite(project: &Project) -> Vec<BotReport> {
    let mut runs = project.bot.runs.clone();
    if runs.is_empty() {
        runs = bot_presets()[0].5.runs.clone();
    }
    runs.iter().map(|r| run_bot(project, r)).collect()
}

pub fn parse_replay(text: &str) -> Result<BotReplay, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "فایل بازپخش خراب یا نامعتبره.".to_string())?;
    if value.get("version").and_then(|v| v.as_u64()) != Some(BOT_REPLAY_VERSION as u64) {
        return Err("نسخهٔ فایل بازپخش پشتیبانی نمی‌شه.".into());
    }
    serde_json::from_value(value).map_err(|e| format!("ساختار فایل بازپخش ناقصه: {e}"))
}

pub fn bot_report(project: &Project) -> Value {
    let cfg = &project.bot;
    let issues = validate_bot_config(cfg);
    let presets: Vec<Value> = bot_presets()
        .into_iter()
        .map(|(id, name_fa, name_en, desc_fa, desc_en, config)| {
            json!({
                "id": id, "nameFa": name_fa, "nameEn": name_en,
                "descriptionFa": desc_fa, "descriptionEn": desc_en, "config": config,
            })
        })
        .collect();
    let runs: Vec<Value> = cfg
        .runs
        .iter()
        .map(|r| {
            let rep = run_bot(project, r);
            json!({ "config": r, "report": rep })
        })
        .collect();
    json!({
        "config": cfg,
        "presets": presets,
        "kinds": BOT_KINDS,
        "runs": runs,
        "ciSuite": run_bot_suite(project),
        "issues": issues,
        "limits": {
            "noteFa": "ربات‌ها صحنه رو عوض نمی‌کنن؛ فقط بازی می‌کنن و گزارش می‌دن. اصلاح‌ها باید از راه Command Bus و با Diff انجام بشن.",
            "noteEn": "Bots never modify the project; they only play and report. Fixes still go through the Command Bus with Diff.",
        },
    })
}
