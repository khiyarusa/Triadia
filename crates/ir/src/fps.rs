//! Stage 22 first-person template: FPS controller/viewmodel/crosshair/tuning IR,
//! one-transaction arena recipes (waves / target range), tutorial cards and
//! template versioning that preserves user edits.

use crate::ai::AiConfig;
use crate::anim::AnimConfig;
use crate::combat::CombatConfig;
use crate::state_ui::StateUiConfig;
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const FPS_TEMPLATE_VERSION: u32 = 1;
pub const FPS_VARIANTS: [&str; 2] = ["waves", "range"];
pub const CROSSHAIR_STYLES: [&str; 4] = ["dot", "cross", "ring", "none"];
pub const FPS_TEMPLATE_ID: &str = "fps-template-v1";

fn default_true() -> bool {
    true
}
fn default_version() -> u32 {
    FPS_TEMPLATE_VERSION
}
fn default_sensitivity() -> f64 {
    1.0
}
fn default_fov() -> f64 {
    75.0
}
fn default_sprint() -> f64 {
    1.45
}
fn default_crouch() -> f64 {
    0.95
}
fn default_stand() -> f64 {
    1.9
}
fn default_bob() -> f64 {
    0.04
}
fn default_ads_fov() -> f64 {
    52.0
}
fn default_sway() -> f64 {
    0.35
}
fn default_offset() -> [f64; 3] {
    [0.26, -0.24, -0.46]
}
fn default_crosshair_size() -> f64 {
    14.0
}
fn default_crosshair_gap() -> f64 {
    6.0
}
fn default_crosshair_color() -> String {
    "#e8f7ff".into()
}
fn default_crosshair_opacity() -> f64 {
    0.9
}
fn default_wave_size() -> u32 {
    4
}
fn default_total_waves() -> u32 {
    3
}
fn default_spawn_interval() -> f64 {
    2.5
}
fn default_target_count() -> u32 {
    5
}
fn default_target_distance() -> f64 {
    14.0
}
fn default_score_goal() -> u32 {
    12
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FpsController {
    #[serde(default = "default_sensitivity")]
    pub mouse_sensitivity: f64,
    #[serde(default = "default_fov")]
    pub fov: f64,
    #[serde(default)]
    pub invert_y: bool,
    #[serde(default = "default_true")]
    pub head_bob: bool,
    #[serde(default = "default_bob")]
    pub head_bob_amount: f64,
    #[serde(default = "default_sprint")]
    pub sprint_multiplier: f64,
    #[serde(default = "default_crouch")]
    pub crouch_height: f64,
    #[serde(default = "default_stand")]
    pub stand_height: f64,
    #[serde(default)]
    pub lean_stub: bool,
    #[serde(default = "default_true")]
    pub footstep_hooks: bool,
    #[serde(default = "default_true")]
    pub controller_support: bool,
    #[serde(default = "default_true")]
    pub touch_controls: bool,
}
impl Default for FpsController {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 1.0,
            fov: default_fov(),
            invert_y: false,
            head_bob: true,
            head_bob_amount: default_bob(),
            sprint_multiplier: default_sprint(),
            crouch_height: default_crouch(),
            stand_height: default_stand(),
            lean_stub: false,
            footstep_hooks: true,
            controller_support: true,
            touch_controls: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FpsViewmodel {
    #[serde(default = "default_sway")]
    pub sway: f64,
    #[serde(default = "default_true")]
    pub ads_stub: bool,
    #[serde(default = "default_ads_fov")]
    pub ads_fov: f64,
    #[serde(default = "default_true")]
    pub muzzle_flash: bool,
    #[serde(default = "default_true")]
    pub reload_hooks: bool,
    #[serde(default = "default_offset")]
    pub offset: [f64; 3],
}
impl Default for FpsViewmodel {
    fn default() -> Self {
        Self {
            sway: default_sway(),
            ads_stub: true,
            ads_fov: default_ads_fov(),
            muzzle_flash: true,
            reload_hooks: true,
            offset: default_offset(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FpsCrosshair {
    #[serde(default = "default_crosshair_style")]
    pub style: String,
    #[serde(default = "default_crosshair_size")]
    pub size: f64,
    #[serde(default = "default_crosshair_gap")]
    pub gap: f64,
    #[serde(default = "default_crosshair_color")]
    pub color: String,
    #[serde(default = "default_crosshair_opacity")]
    pub opacity: f64,
    #[serde(default = "default_true")]
    pub hit_marker: bool,
}
fn default_crosshair_style() -> String {
    "cross".into()
}
impl Default for FpsCrosshair {
    fn default() -> Self {
        Self {
            style: default_crosshair_style(),
            size: default_crosshair_size(),
            gap: default_crosshair_gap(),
            color: default_crosshair_color(),
            opacity: default_crosshair_opacity(),
            hit_marker: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FpsWaves {
    /// waves | range
    #[serde(default = "default_waves_mode")]
    pub mode: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_wave_size")]
    pub wave_size: u32,
    #[serde(default = "default_total_waves")]
    pub total_waves: u32,
    #[serde(default = "default_spawn_interval")]
    pub spawn_interval_secs: f64,
    #[serde(default = "default_target_count")]
    pub target_count: u32,
    #[serde(default = "default_target_distance")]
    pub target_distance: f64,
    #[serde(default = "default_score_goal")]
    pub score_goal: u32,
}
fn default_waves_mode() -> String {
    "waves".into()
}
impl Default for FpsWaves {
    fn default() -> Self {
        Self {
            mode: default_waves_mode(),
            enabled: false,
            wave_size: default_wave_size(),
            total_waves: default_total_waves(),
            spawn_interval_secs: default_spawn_interval(),
            target_count: default_target_count(),
            target_distance: default_target_distance(),
            score_goal: default_score_goal(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FpsTutorialCard {
    pub id: String,
    #[serde(default)]
    pub title_fa: String,
    #[serde(default)]
    pub title_en: String,
    #[serde(default)]
    pub body_fa: String,
    #[serde(default)]
    pub body_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_node_id: Option<String>,
    #[serde(default)]
    pub tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FpsConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_node_id: String,
    #[serde(default)]
    pub controller: FpsController,
    #[serde(default)]
    pub viewmodel: FpsViewmodel,
    #[serde(default)]
    pub crosshair: FpsCrosshair,
    #[serde(default)]
    pub waves: FpsWaves,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tutorial_cards: Vec<FpsTutorialCard>,
}

impl Default for FpsConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: FPS_TEMPLATE_VERSION,
            variant: String::new(),
            player_node_id: String::new(),
            controller: FpsController::default(),
            viewmodel: FpsViewmodel::default(),
            crosshair: FpsCrosshair::default(),
            waves: FpsWaves::default(),
            tutorial_cards: Vec::new(),
        }
    }
}

impl FpsConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.player_node_id.is_empty()
            && self.controller == FpsController::default()
            && self.viewmodel == FpsViewmodel::default()
            && self.crosshair == FpsCrosshair::default()
            && self.waves == FpsWaves::default()
            && self.tutorial_cards.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty()
    }
    pub fn tutorial(&self, id: &str) -> Option<&FpsTutorialCard> {
        self.tutorial_cards.iter().find(|t| t.id == id)
    }
}

pub fn tutorial_cards(
    player_id: &str,
    pickup_health: &str,
    enemy_id: &str,
) -> Vec<FpsTutorialCard> {
    vec![
        FpsTutorialCard {
            id: "tut-controller".into(),
            title_fa: "کنترل اول‌شخص".into(),
            title_en: "First-person controller".into(),
            body_fa: "با ماوس بچرخ، Shift برای دویدن و C برای خم‌شدن. حساسیت، FOV و invert-Y از همین IR و پنل FPS عوض می‌شن؛ هر تغییر با Undo برمی‌گرده.".into(),
            body_en: "Look with the mouse, hold Shift to sprint and C to crouch. Sensitivity, FOV and invert-Y live in this IR and the FPS panel; every edit is undoable.".into(),
            target_node_id: Some(player_id.into()),
            tag: "controller".into(),
        },
        FpsTutorialCard {
            id: "tut-viewmodel".into(),
            title_fa: "ویومدل و شلیک".into(),
            title_en: "Viewmodel and firing".into(),
            body_fa: "اسلحه به دوربین وصله: sway، نشانه‌گیری ADS (کلیک راست)، فلش دهانه و قلاب بارگذاری. تیراندازی و جان از سامانهٔ رزم مرحلهٔ ۱۹ میان.".into(),
            body_en: "The weapon rides the camera with sway, ADS (right mouse), muzzle flash and reload hooks. Firing and health come from the stage 19 combat system.".into(),
            target_node_id: Some(player_id.into()),
            tag: "viewmodel".into(),
        },
        FpsTutorialCard {
            id: "tut-waves".into(),
            title_fa: "موج دشمن و هدف".into(),
            title_en: "Enemy waves and targets".into(),
            body_fa: "حالت موج دشمن‌ها رو با بودجهٔ حالت گرافیکی می‌چینه و با رسیدن به امتیاز هدف می‌بری؛ حالت تیراندازی هدف ثابت داره. دشمن‌ها همون مغز AI مرحلهٔ ۱۸ هستن.".into(),
            body_en: "Waves mode spaces enemies within the graphics-preset budget and wins at the score goal; target-range mode uses static targets. Enemies use the stage 18 AI brain.".into(),
            target_node_id: Some(enemy_id.into()),
            tag: "waves".into(),
        },
        FpsTutorialCard {
            id: "tut-pickups".into(),
            title_fa: "جان، مهمات و برداشتنی‌ها".into(),
            title_en: "Health, ammo and pickups".into(),
            body_fa: "جعبه‌های جان و مهمات و اسلحهٔ زمینی از جدول برداشتنی‌های رزم میان؛ کنار هرکدوم برو تا برداشته بشه.".into(),
            body_en: "Health, ammo and ground-weapon pickups come from the combat pickup table; walk into one to collect it.".into(),
            target_node_id: Some(pickup_health.into()),
            tag: "pickups".into(),
        },
        FpsTutorialCard {
            id: "tut-hud".into(),
            title_fa: "HUD، منو و ذخیره".into(),
            title_en: "HUD, menus and saving".into(),
            body_fa: "نشانگر جان، مهمات، امتیاز و موج از ویجت‌های HUD مرحلهٔ ۱۷ میان؛ منو/تنظیمات/ذخیره هم از همون IR ساخته می‌شن.".into(),
            body_en: "Health, ammo, score and wave indicators are stage 17 HUD widgets; menus, settings and saving come from the same IR.".into(),
            target_node_id: None,
            tag: "hud".into(),
        },
        FpsTutorialCard {
            id: "tut-accessibility".into(),
            title_fa: "دسترس‌پذیری و دستگاه ضعیف".into(),
            title_en: "Accessibility and weak devices".into(),
            body_fa: "سبک نشانه‌گذاری، لرزش و فلش ضربه از پنل‌های FPS و رزم خاموش/تنظیم می‌شن؛ حالت سبک بودجهٔ دشمن و روشنایی رو محدود می‌کنه.".into(),
            body_en: "Crosshair style, shake and hit flash are toggled from the FPS and Combat panels; the weak preset caps enemies and lighting.".into(),
            target_node_id: None,
            tag: "accessibility".into(),
        },
    ]
}

fn mesh_box(w: f64, h: f64, d: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Box { size: [w, h, d] },
    }
}
fn mesh_capsule(r: f64, h: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Capsule {
            radius: r,
            height: h,
        },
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
fn collider(shape: &str, size: [f64; 3], radius: f64, height: f64, layer: &str) -> Component {
    Component::Collider {
        shape: shape.into(),
        size,
        radius,
        height,
        trigger: false,
        layer: layer.into(),
    }
}
fn rigid(body_type: &str, mass: f64) -> Component {
    Component::RigidBody {
        body_type: body_type.into(),
        mass,
        friction: 0.6,
        gravity_scale: 1.0,
        moving: None,
    }
}
fn light(kind: &str, color: [f64; 3], intensity: f64, range: f64) -> Component {
    Component::Light {
        light_type: kind.into(),
        color,
        intensity,
        range,
        shadows: kind == "directional",
        direction: [-50.0, -35.0, 0.0],
    }
}

pub struct FpsTemplateRecipe {
    pub scene: Scene,
    pub combat: CombatConfig,
    pub ai: AiConfig,
    pub state_ui: StateUiConfig,
    pub anim: AnimConfig,
    pub fps: FpsConfig,
}

pub fn build_fps_template(scene_id: &str, project_id: &str, variant: &str) -> FpsTemplateRecipe {
    let v = if FPS_VARIANTS.contains(&variant) {
        variant
    } else {
        "waves"
    };
    let sid = |name: &str| crate::templates::stable_id(&format!("{project_id}:fps-{v}"), name);
    let mut nodes = Vec::new();
    // Warehouse arena shell.
    nodes.push(Node {
        id: sid("floor"),
        parent_id: None,
        name: "Warehouse floor".into(),
        transform: Transform::at(0.0, -0.25, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            mesh_box(24.0, 0.5, 24.0),
            mat("#3d4652", 0.88, 0.05),
            collider("box", [24.0, 0.5, 24.0], 0.5, 2.0, "World"),
            rigid("static", 1.0),
        ],
        visible: true,
        locked: false,
        tags: vec!["fps_arena".into(), "ground".into()],
    });
    let walls = [
        ("wall_n", [0.0, 2.0, -12.0], [24.0, 4.0, 0.5]),
        ("wall_s", [0.0, 2.0, 12.0], [24.0, 4.0, 0.5]),
        ("wall_w", [-12.0, 2.0, 0.0], [0.5, 4.0, 23.0]),
        ("wall_e", [12.0, 2.0, 0.0], [0.5, 4.0, 23.0]),
    ];
    for (id, pos, size) in walls {
        nodes.push(Node {
            id: sid(id),
            parent_id: None,
            name: id.replace('_', " ").to_uppercase(),
            transform: Transform::at(pos[0], pos[1], pos[2]),
            kind: NodeKind::Platform,
            components: vec![
                mesh_box(size[0], size[1], size[2]),
                mat("#5b6470", 0.82, 0.08),
                collider("box", size, 0.5, 2.0, "World"),
                rigid("static", 1.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["fps_arena".into(), "wall".into()],
        });
    }
    // Roof beams (visual warehouse kit; no collider needed).
    for i in 0..4 {
        let x = -8.0 + i as f64 * 5.3;
        nodes.push(Node {
            id: sid(&format!("beam-{i}")),
            parent_id: None,
            name: format!("Roof beam {}", i + 1),
            transform: Transform::at(x, 4.1, 0.0),
            kind: NodeKind::Prop,
            components: vec![mesh_box(0.4, 0.35, 24.0), mat("#2c333d", 0.7, 0.35)],
            visible: true,
            locked: false,
            tags: vec!["fps_arena".into(), "beam".into()],
        });
    }
    // Cover crates and pillars.
    for (i, (x, z)) in [(-5.0, 2.0), (5.0, 2.0), (-3.5, -5.0), (4.0, -5.5)]
        .into_iter()
        .enumerate()
    {
        nodes.push(Node {
            id: sid(&format!("crate-{i}")),
            parent_id: None,
            name: format!("Cover crate {}", i + 1),
            transform: Transform::at(x, 0.8, z),
            kind: NodeKind::Prop,
            components: vec![
                mesh_box(1.6, 1.6, 1.6),
                mat("#8a6a45", 0.85, 0.02),
                collider("box", [1.6, 1.6, 1.6], 0.5, 2.0, "World"),
                rigid("static", 1.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["fps_arena".into(), "cover".into()],
        });
    }
    for (i, x) in [-7.0f64, 7.0].into_iter().enumerate() {
        nodes.push(Node {
            id: sid(&format!("pillar-{i}")),
            parent_id: None,
            name: format!("Pillar {}", i + 1),
            transform: Transform::at(x, 2.0, -1.0),
            kind: NodeKind::Platform,
            components: vec![
                mesh_box(0.9, 4.0, 0.9),
                mat("#6d7480", 0.75, 0.12),
                collider("box", [0.9, 4.0, 0.9], 0.5, 2.0, "World"),
                rigid("static", 1.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["fps_arena".into(), "cover".into()],
        });
    }
    // Lights: one sun + two warehouse lamps (3 total, weak-light budget safe).
    nodes.push(Node {
        id: sid("sun"),
        parent_id: None,
        name: "Warehouse sun".into(),
        transform: Transform::default(),
        kind: NodeKind::Light,
        components: vec![light("directional", [1.0, 0.95, 0.86], 1.0, 40.0)],
        visible: true,
        locked: false,
        tags: vec!["fps_arena".into(), "light".into()],
    });
    for (i, (x, z)) in [(-5.0, -5.0), (5.0, 4.0)].into_iter().enumerate() {
        nodes.push(Node {
            id: sid(&format!("lamp-{i}")),
            parent_id: None,
            name: format!("Warehouse lamp {}", i + 1),
            transform: Transform::at(x, 3.4, z),
            kind: NodeKind::Light,
            components: vec![light("omni", [1.0, 0.82, 0.58], 2.4, 12.0)],
            visible: true,
            locked: false,
            tags: vec!["fps_arena".into(), "light".into()],
        });
    }
    // Player first-person body.
    let player_id = sid("player");
    nodes.push(Node {
        id: player_id.clone(),
        parent_id: None,
        name: "FPS Player".into(),
        transform: Transform::at(0.0, 0.98, 8.0),
        kind: NodeKind::Character,
        components: vec![
            mesh_capsule(0.35, 1.9),
            mat("#3d9ad6", 0.6, 0.05),
            collider("capsule", [0.7, 1.9, 0.7], 0.35, 1.9, "Player"),
            Component::Character {
                speed: 4.5,
                run_speed: 7.0,
                accel: 18.0,
                jump_height: 1.2,
                gravity: 20.0,
                coyote_time: 0.12,
                jump_buffer: 0.12,
                step_offset: 0.35,
                slope_limit_deg: 45.0,
                camera_follow: false,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["player".into(), "fps_player".into()],
    });
    // Pickups wired into combat.pickups.
    let pickup_specs = [
        (
            "pickup-health",
            "Health pickup",
            "health",
            "#4cc38a",
            [-6.0, 0.5, 2.0],
            25.0,
            "",
        ),
        (
            "pickup-ammo",
            "Ammo pickup",
            "ammo",
            "#f2b134",
            [6.0, 0.5, 2.0],
            24.0,
            "",
        ),
        (
            "pickup-weapon",
            "Rifle pickup",
            "weapon",
            "#c77dff",
            [0.0, 0.5, -4.0],
            0.0,
            "rifle",
        ),
    ];
    let mut pickups = Vec::new();
    for (pid, name, kind, color, pos, amount, weapon) in pickup_specs {
        let nid = sid(pid);
        nodes.push(Node {
            id: nid.clone(),
            parent_id: None,
            name: name.into(),
            transform: Transform::at(pos[0], pos[1], pos[2]),
            kind: NodeKind::Collectible,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Box {
                        size: [0.6, 0.6, 0.6],
                    },
                },
                mat(color, 0.4, 0.2),
                Component::Collider {
                    shape: "box".into(),
                    size: [0.9, 0.9, 0.9],
                    radius: 0.5,
                    height: 1.0,
                    trigger: true,
                    layer: "Pickup".into(),
                },
            ],
            visible: true,
            locked: false,
            tags: vec!["fps_pickup".into(), kind.into()],
        });
        pickups.push(crate::combat::PickupDef {
            id: sid(&format!("{pid}-def")),
            node_id: nid,
            kind: kind.into(),
            amount,
            weapon_id: weapon.into(),
            respawn_secs: 20.0,
        });
    }
    // Spawn points for waves.
    for (i, (x, z)) in [(-8.0, -8.0), (8.0, -8.0), (-8.0, 7.0), (8.0, 7.0)]
        .into_iter()
        .enumerate()
    {
        nodes.push(Node {
            id: sid(&format!("spawn-{i}")),
            parent_id: None,
            name: format!("Enemy spawn {}", i + 1),
            transform: Transform::at(x, 0.1, z),
            kind: NodeKind::Spawn,
            components: vec![],
            visible: true,
            locked: false,
            tags: vec!["fps_arena".into(), "enemy_spawn".into()],
        });
    }
    // Enemies for waves, static targets for range.
    let mut enemies = Vec::new();
    let mut first_enemy = String::new();
    if v == "waves" {
        let positions = [(-4.0, -2.0), (4.0, -2.0), (-7.0, 6.0), (7.0, 6.0)];
        for (i, (x, z)) in positions.into_iter().enumerate() {
            let nid = sid(&format!("enemy-{i}"));
            if i == 0 {
                first_enemy = nid.clone();
            }
            nodes.push(Node {
                id: nid.clone(),
                parent_id: None,
                name: format!("Arena enemy {}", i + 1),
                transform: Transform::at(x, 0.95, z),
                kind: NodeKind::Enemy,
                components: vec![
                    mesh_capsule(0.35, 1.7),
                    mat("#c0392b", 0.55, 0.05),
                    collider("capsule", [0.7, 1.7, 0.7], 0.35, 1.7, "Enemy"),
                    Component::Character {
                        speed: 2.4,
                        run_speed: 4.2,
                        accel: 16.0,
                        jump_height: 1.0,
                        gravity: 20.0,
                        coyote_time: 0.1,
                        jump_buffer: 0.1,
                        step_offset: 0.3,
                        slope_limit_deg: 45.0,
                        camera_follow: false,
                    },
                ],
                visible: true,
                locked: false,
                tags: vec!["enemy".into(), "fps_enemy".into()],
            });
            let mut agent = crate::ai::archetype_agent(if i % 2 == 0 { "chaser" } else { "guard" });
            agent.id = sid(&format!("enemy-agent-{i}"));
            agent.node_id = nid;
            agent.patrol_points = vec![[x - 2.0, 0.0, z], [x + 2.0, 0.0, z]];
            agent.max_health = 60.0;
            agent.difficulty.damage = 6.0;
            enemies.push(agent);
        }
    } else {
        let positions = [(-6.0, 3.0), (6.0, 3.0), (0.0, 1.0), (-8.0, 0.0), (8.0, 0.0)];
        for (i, (x, z)) in positions.into_iter().enumerate() {
            let nid = sid(&format!("target-{i}"));
            if i == 0 {
                first_enemy = nid.clone();
            }
            nodes.push(Node {
                id: nid.clone(),
                parent_id: None,
                name: format!("Range target {}", i + 1),
                transform: Transform::at(x, 0.8, z),
                kind: NodeKind::Enemy,
                components: vec![
                    mesh_box(0.8, 1.5, 0.25),
                    mat("#e67e22", 0.6, 0.05),
                    collider("box", [0.8, 1.5, 0.25], 0.5, 2.0, "Enemy"),
                    rigid("static", 1.0),
                ],
                visible: true,
                locked: false,
                tags: vec!["enemy".into(), "fps_target".into()],
            });
        }
    }
    let spawn_points = vec![SpawnPoint {
        id: sid("spawn-player"),
        node_id: player_id.clone(),
        name: "Player start".into(),
    }];

    // Combat/HUD/menu state from stages 17/19.
    let mut combat = crate::combat::starter_combat();
    combat.pickups = pickups;
    combat.health.max_hp = 100.0;
    combat.health.armor = 25.0;
    combat.feedback.shake_enabled = true;
    combat.feedback.flash_enabled = true;
    let mut ai = AiConfig {
        nav: crate::ai::NavMeshConfig {
            enabled: true,
            bake_on_start: true,
            ..crate::ai::NavMeshConfig::default()
        },
        enemies,
        difficulty: crate::ai::AiDifficulty::default(),
    };
    if v == "range" {
        ai.enemies.clear();
    }
    let mut state_ui = StateUiConfig::default();
    state_ui.variables = vec![
        crate::state_ui::VariableDef {
            id: sid("var-health"),
            name: "player_health".into(),
            kind: "number".into(),
            default: serde_json::json!(100.0),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: true,
        },
        crate::state_ui::VariableDef {
            id: sid("var-ammo"),
            name: "ammo".into(),
            kind: "number".into(),
            default: serde_json::json!(12.0),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: true,
        },
        crate::state_ui::VariableDef {
            id: sid("var-score"),
            name: "score".into(),
            kind: "number".into(),
            default: serde_json::json!(0.0),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: true,
        },
        crate::state_ui::VariableDef {
            id: sid("var-wave"),
            name: "wave".into(),
            kind: "number".into(),
            default: serde_json::json!(1.0),
            scope: "global".into(),
            entity_id: None,
            saveable: true,
            watched: true,
        },
    ];
    state_ui.hud.widgets = vec![
        crate::state_ui::HudWidget {
            id: sid("hud-health"),
            kind: "bar".into(),
            variable: "player_health".into(),
            label_fa: "جان".into(),
            label_en: "Health".into(),
            anchor: "bottom_left".into(),
            x: 24.0,
            y: 24.0,
            width: 240.0,
            height: 22.0,
            color: "#4cc38a".into(),
            max: 100.0,
            icon: "♥".into(),
            visible: true,
        },
        crate::state_ui::HudWidget {
            id: sid("hud-ammo"),
            kind: "counter".into(),
            variable: "ammo".into(),
            label_fa: "مهمات".into(),
            label_en: "Ammo".into(),
            anchor: "bottom_right".into(),
            x: 24.0,
            y: 24.0,
            width: 120.0,
            height: 48.0,
            color: "#f2b134".into(),
            max: 999.0,
            icon: "▮".into(),
            visible: true,
        },
        crate::state_ui::HudWidget {
            id: sid("hud-score"),
            kind: "counter".into(),
            variable: "score".into(),
            label_fa: "امتیاز".into(),
            label_en: "Score".into(),
            anchor: "top_right".into(),
            x: 24.0,
            y: 24.0,
            width: 120.0,
            height: 40.0,
            color: "#e8f7ff".into(),
            max: 999.0,
            icon: "★".into(),
            visible: true,
        },
        crate::state_ui::HudWidget {
            id: sid("hud-wave"),
            kind: "counter".into(),
            variable: "wave".into(),
            label_fa: "موج".into(),
            label_en: "Wave".into(),
            anchor: "top_left".into(),
            x: 24.0,
            y: 24.0,
            width: 120.0,
            height: 40.0,
            color: "#e8f7ff".into(),
            max: 99.0,
            icon: "◎".into(),
            visible: true,
        },
    ];
    let mut menus = crate::state_ui::default_menus();
    if let Some(main) = menus.screens.iter_mut().find(|s| s.kind == "main") {
        main.title_fa = "میدان تیراندازی".into();
        main.title_en = "Firing range".into();
    }
    state_ui.menus = menus;
    state_ui.save = crate::state_ui::SaveConfig {
        enabled: true,
        autosave: true,
        autosave_interval_secs: 60.0,
        slots: 3,
        saveable_entities: vec![player_id.clone()],
        format_version: 1,
    };
    let mut fps = FpsConfig {
        template_id: FPS_TEMPLATE_ID.into(),
        template_version: FPS_TEMPLATE_VERSION,
        variant: v.into(),
        player_node_id: player_id.clone(),
        controller: FpsController::default(),
        viewmodel: FpsViewmodel::default(),
        crosshair: FpsCrosshair::default(),
        waves: FpsWaves {
            mode: v.into(),
            enabled: true,
            ..FpsWaves::default()
        },
        tutorial_cards: tutorial_cards(&player_id, &sid("pickup-health"), &first_enemy),
    };
    if v == "range" {
        fps.waves.target_count = 5;
        fps.waves.score_goal = 5;
        fps.waves.wave_size = 0;
        fps.waves.total_waves = 1;
    }
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: if v == "range" {
            "میدان تیراندازی هدف".into()
        } else {
            "میدان موج دشمن".into()
        },
        name_en: if v == "range" {
            "Target range arena".into()
        } else {
            "Enemy waves warehouse".into()
        },
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "dusk".into(),
            ambient_color: [0.45, 0.52, 0.62],
            ambient_energy: 0.55,
            sun_energy: 0.8,
            fog_enabled: false,
            ..Environment::default()
        },
        spawn_points,
        terrain: None,
    };
    let mut tmp = Project {
        id: project_id.to_string(),
        scenes: vec![scene.clone()],
        ..Project::default()
    };
    let anim = crate::anim::starter_anim(&tmp);
    tmp.anim = anim.clone();
    FpsTemplateRecipe {
        scene,
        combat,
        ai,
        state_ui,
        anim,
        fps,
    }
}

pub fn fps_library() -> Value {
    serde_json::json!({
        "templateId": FPS_TEMPLATE_ID,
        "templateVersion": FPS_TEMPLATE_VERSION,
        "variants": [
            {
                "id": "waves",
                "nameFa": "میدان موج دشمن",
                "nameEn": "Enemy waves arena",
                "summaryFa": "انبار ۲۴×۲۴ با ۴ دشمن AI، ۴ نقطهٔ ظهور، برداشتنی‌ها، HUD و منو/ذخیره؛ با رسیدن به امتیاز هدف برنده می‌شی.",
                "summaryEn": "24×24 warehouse with 4 AI enemies, 4 spawn points, pickups, HUD and menus/save; clear the score goal to win."
            },
            {
                "id": "range",
                "nameFa": "میدان تیراندازی هدف",
                "nameEn": "Target range",
                "summaryFa": "همون انبار با ۵ هدف ثابت برای تنظیم حساسیت، FOV و نشانه‌گذاری بدون دشمن.",
                "summaryEn": "Same warehouse with 5 static targets for tuning sensitivity, FOV and crosshair without enemies."
            }
        ],
        "crosshairStyles": CROSSHAIR_STYLES,
        "controllerDefaults": FpsController::default(),
        "viewmodelDefaults": FpsViewmodel::default(),
        "crosshairDefaults": FpsCrosshair::default(),
        "wavesDefaults": FpsWaves::default(),
        "tutorialCards": tutorial_cards("player", "pickup-health", "enemy-0"),
        "weakTargetFps": 30,
    })
}

fn v_issue(
    code: &str,
    severity: IssueSeverity,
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

pub fn validate_fps(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let cfg = &project.fps;
    if cfg.is_default() {
        return issues;
    }
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    if cfg.template_version > 99 {
        issues.push(v_issue(
            "FPS_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "fps.templateVersion".into(),
            "نسخهٔ قالب FPS نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "FPS template version cannot be greater than 99.".into(),
        ));
    }
    if cfg.is_active() {
        if !FPS_VARIANTS.contains(&cfg.variant.as_str()) {
            issues.push(v_issue(
                "FPS_TEMPLATE_VARIANT",
                IssueSeverity::Error,
                "fps.variant".into(),
                format!(
                    "حالت قالب FPS «{}» شناخته نشد (موج دشمن یا میدان هدف).",
                    cfg.variant
                ),
                format!(
                    "FPS template variant \"{}\" is not recognised (waves or range).",
                    cfg.variant
                ),
            ));
        }
        if cfg.player_node_id.is_empty() || !node_ids.contains(cfg.player_node_id.as_str()) {
            issues.push(v_issue(
                "FPS_TEMPLATE_PLAYER",
                IssueSeverity::Error,
                "fps.playerNodeId".into(),
                "شخصیت بازیکن قالب FPS در صحنه پیدا نشد.".into(),
                "The FPS template player entity was not found in the scene.".into(),
            ));
        }
        let c = &cfg.controller;
        if !(0.1..=10.0).contains(&c.mouse_sensitivity)
            || !(50.0..=120.0).contains(&c.fov)
            || !(0.0..=0.2).contains(&c.head_bob_amount)
            || !(1.0..=3.0).contains(&c.sprint_multiplier)
            || !(0.4..=1.6).contains(&c.crouch_height)
            || !(0.8..=3.0).contains(&c.stand_height)
            || c.crouch_height >= c.stand_height
        {
            issues.push(v_issue(
                "FPS_CONTROLLER_RANGE",
                IssueSeverity::Error,
                "fps.controller".into(),
                "تنظیمات کنترل FPS خارج از محدوده‌ست (حساسیت ۰٫۱ تا ۱۰، FOV ۵۰ تا ۱۲۰، قد خم‌شده کمتر از ایستاده).".into(),
                "FPS controller settings are out of range (sensitivity 0.1–10, FOV 50–120, crouch height below stand height).".into(),
            ));
        }
        let v = &cfg.viewmodel;
        if !(0.0..=2.0).contains(&v.sway)
            || !(30.0..=100.0).contains(&v.ads_fov)
            || !v.offset.iter().all(|x| x.is_finite())
            || v.offset.iter().any(|x| x.abs() > 3.0)
        {
            issues.push(v_issue(
                "FPS_VIEWMODEL_RANGE",
                IssueSeverity::Error,
                "fps.viewmodel".into(),
                "تنظیمات ویومدل FPS نامعتبره (sway بین ۰ تا ۲، FOV نشانه‌گیری ۳۰ تا ۱۰۰).".into(),
                "FPS viewmodel settings are invalid (sway 0–2, ADS FOV 30–100).".into(),
            ));
        }
        let ch = &cfg.crosshair;
        let color_ok = ch.color.len() == 7
            && ch.color.starts_with('#')
            && ch.color[1..].chars().all(|x| x.is_ascii_hexdigit());
        if !CROSSHAIR_STYLES.contains(&ch.style.as_str())
            || !(2.0..=64.0).contains(&ch.size)
            || !(0.0..=32.0).contains(&ch.gap)
            || !(0.1..=1.0).contains(&ch.opacity)
            || !color_ok
        {
            issues.push(v_issue(
                "FPS_CROSSHAIR",
                IssueSeverity::Error,
                "fps.crosshair".into(),
                "تنظیمات نشانه‌گذاری نامعتبره (سبک، اندازه، فاصله، رنگ هگز یا شفافیت).".into(),
                "Crosshair settings are invalid (style, size, gap, hex colour or opacity).".into(),
            ));
        }
        let w = &cfg.waves;
        if !FPS_VARIANTS.contains(&w.mode.as_str())
            || w.wave_size > 64
            || w.total_waves == 0
            || w.total_waves > 50
            || !(0.2..=60.0).contains(&w.spawn_interval_secs)
            || w.target_count > 50
            || !(2.0..=100.0).contains(&w.target_distance)
            || w.score_goal == 0
            || w.score_goal > 10_000
        {
            issues.push(v_issue(
                "FPS_WAVES_RANGE",
                IssueSeverity::Error,
                "fps.waves".into(),
                "تنظیمات موج/هدف FPS خارج از محدوده‌ست.".into(),
                "FPS waves/target settings are out of range.".into(),
            ));
        }
        if w.mode == "waves"
            && w.wave_size as usize > crate::ai::enemy_budget(project.settings.preset)
        {
            issues.push(v_issue(
                "FPS_ENEMY_BUDGET",
                IssueSeverity::Warning,
                "fps.waves.waveSize".into(),
                format!(
                    "هر موج {} دشمن داره ولی سقف حالت {} {} تاست؛ توی حالت ضعیف تعداد موج رو کم کن.",
                    w.wave_size,
                    crate::validate::preset_name_fa(project.settings.preset),
                    crate::ai::enemy_budget(project.settings.preset)
                ),
                format!(
                    "A wave spawns {} enemies but the {} budget is {}; lower the wave size on weak devices.",
                    w.wave_size,
                    crate::validate::preset_name_en(project.settings.preset),
                    crate::ai::enemy_budget(project.settings.preset)
                ),
            ));
        }
        let mut card_ids = BTreeSet::new();
        for (i, card) in cfg.tutorial_cards.iter().enumerate() {
            let path = format!("fps.tutorialCards[{i}]");
            if card.id.trim().is_empty()
                || !card_ids.insert(card.id.as_str())
                || card.title_fa.trim().is_empty()
                || card.title_en.trim().is_empty()
                || card.body_fa.trim().is_empty()
                || card.body_en.trim().is_empty()
                || card
                    .target_node_id
                    .as_deref()
                    .is_some_and(|id| !id.is_empty() && !node_ids.contains(id))
            {
                issues.push(v_issue(
                    "FPS_TUTORIAL",
                    IssueSeverity::Error,
                    path,
                    "کارت آموزشی FPS باید شناسهٔ یکتا، عنوان و متن فارسی/انگلیسی و جسم هدف معتبر داشته باشه.".into(),
                    "An FPS tutorial card needs a unique id, fa/en title and body, and a valid target entity.".into(),
                ));
            }
        }
    }
    issues
}

/// Version bump that never overwrites user edits: only increments the stored
/// template version and appends any tutorial cards missing by id.
pub fn upgrade_template_preserving_edits(project: &mut Project) -> Vec<String> {
    let mut changes = Vec::new();
    if project.fps.template_version < FPS_TEMPLATE_VERSION {
        project.fps.template_version = FPS_TEMPLATE_VERSION;
        changes.push("templateVersion".into());
    }
    if let Some(player) = Some(project.fps.player_node_id.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            project
                .scenes
                .iter()
                .flat_map(|s| s.nodes.iter())
                .find(|n| n.kind == NodeKind::Character)
                .map(|n| n.id.clone())
        })
    {
        let cards = tutorial_cards(
            &player,
            &crate::templates::stable_id(
                &format!("{}:fps-{}", project.id, project.fps.variant),
                "pickup-health",
            ),
            &crate::templates::stable_id(
                &format!("{}:fps-{}", project.id, project.fps.variant),
                if project.fps.variant == "range" {
                    "target-0"
                } else {
                    "enemy-0"
                },
            ),
        );
        for card in cards {
            if project.fps.tutorial(&card.id).is_none() {
                project.fps.tutorial_cards.push(card);
                changes.push("tutorialCard".into());
            }
        }
    }
    changes
}

pub fn template_snapshot_hash(project: &Project) -> String {
    let mut map = BTreeMap::new();
    map.insert("variant", project.fps.variant.clone());
    map.insert("version", project.fps.template_version.to_string());
    crate::hash_bytes(serde_json::to_string(&map).unwrap_or_default().as_bytes())
}
