use crate::gdscript::escape_gd;
use base64::Engine;
use ir::terrain::*;
use ir::types::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NodeMapping {
    pub entity_id: String,
    pub node_name: String,
    pub node_path: String,
    pub godot_type: String,
    pub script: Option<String>,
    pub behaviors: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainMapping {
    pub authored_resolution: u32,
    pub effective_resolution: u32,
    pub triangles: u32,
    pub height_hash: String,
    pub layers: usize,
    pub node_path: String,
    pub layer_textures: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SceneMapping {
    pub scene_id: String,
    pub file: String,
    pub root: String,
    pub nodes: Vec<NodeMapping>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<TerrainMapping>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodegenWarning {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub entity_id: Option<String>,
}

impl CodegenWarning {
    pub fn new(
        code: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
        entity_id: Option<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            entity_id,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GeneratedAsset {
    pub generated_path: String,
    pub ext_type: &'static str,
    pub exists: bool,
}

pub struct SceneBuild {
    pub tscn: String,
    pub mapping: SceneMapping,
    pub warnings: Vec<CodegenWarning>,
}

pub fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let rounded = (v * 1_000_000.0).round() / 1_000_000.0;
    let v = if rounded.abs() < 1e-9 { 0.0 } else { rounded };
    let mut s = format!("{v:.6}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    if s == "-0" {
        s = "0".into();
    }
    s
}

pub fn vec3_expr(v: [f64; 3]) -> String {
    format!(
        "Vector3({}, {}, {})",
        fmt_num(v[0]),
        fmt_num(v[1]),
        fmt_num(v[2])
    )
}

pub fn color_expr(rgb: [f64; 3], alpha: f64) -> String {
    let c = |x: f64| fmt_num(x.clamp(0.0, 1.0));
    format!(
        "Color({}, {}, {}, {})",
        c(rgb[0]),
        c(rgb[1]),
        c(rgb[2]),
        c(alpha)
    )
}

pub fn hex_to_rgb(hex: &str) -> [f64; 3] {
    let s = hex.trim().trim_start_matches('#');
    let parse = |a: &str| u8::from_str_radix(a, 16).ok();
    match s.len() {
        6 => {
            if let (Some(r), Some(g), Some(b)) = (parse(&s[0..2]), parse(&s[2..4]), parse(&s[4..6]))
            {
                return [r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0];
            }
            [1.0, 1.0, 1.0]
        }
        3 => {
            if let (Some(r), Some(g), Some(b)) = (parse(&s[0..1]), parse(&s[1..2]), parse(&s[2..3]))
            {
                let f = |x: u8| (x * 17) as f64 / 255.0;
                return [f(r), f(g), f(b)];
            }
            [1.0, 1.0, 1.0]
        }
        _ => [1.0, 1.0, 1.0],
    }
}

fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

/// Godot basis from YXZ euler degrees, multiplied by local scale on columns.
pub fn basis_yxz(rot: [f64; 3], scale: [f64; 3]) -> [[f64; 3]; 3] {
    let d = std::f64::consts::PI / 180.0;
    let (sx, cx) = (rot[0] * d).sin_cos();
    let (sy, cy) = (rot[1] * d).sin_cos();
    let (sz, cz) = (rot[2] * d).sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let r = mat3_mul(mat3_mul(ry, rx), rz);
    [
        [r[0][0] * scale[0], r[0][1] * scale[1], r[0][2] * scale[2]],
        [r[1][0] * scale[0], r[1][1] * scale[1], r[1][2] * scale[2]],
        [r[2][0] * scale[0], r[2][1] * scale[1], r[2][2] * scale[2]],
    ]
}

/// Flatten a transform to the 12 numbers used by Godot's Transform3D(...).
pub fn transform_array(t: &Transform) -> [f64; 12] {
    let b = basis_yxz(t.rotation_euler_deg, t.scale);
    [
        b[0][0],
        b[0][1],
        b[0][2],
        b[1][0],
        b[1][1],
        b[1][2],
        b[2][0],
        b[2][1],
        b[2][2],
        t.position[0],
        t.position[1],
        t.position[2],
    ]
}

pub fn transform_expr(t: &Transform) -> String {
    let b = basis_yxz(t.rotation_euler_deg, t.scale);
    format!(
        "Transform3D({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})",
        fmt_num(b[0][0]),
        fmt_num(b[0][1]),
        fmt_num(b[0][2]),
        fmt_num(b[1][0]),
        fmt_num(b[1][1]),
        fmt_num(b[1][2]),
        fmt_num(b[2][0]),
        fmt_num(b[2][1]),
        fmt_num(b[2][2]),
        fmt_num(t.position[0]),
        fmt_num(t.position[1]),
        fmt_num(t.position[2])
    )
}

fn is_identity_transform(t: &Transform) -> bool {
    t.position.iter().all(|v| v.abs() < 1e-9)
        && t.rotation_euler_deg.iter().all(|v| v.abs() < 1e-9)
        && (t.scale[0] - 1.0).abs() < 1e-9
        && (t.scale[1] - 1.0).abs() < 1e-9
        && (t.scale[2] - 1.0).abs() < 1e-9
}

pub fn layer_bit(name: &str) -> u32 {
    match name.trim().to_ascii_lowercase().as_str() {
        "" | "world" => 1,
        "player" => 2,
        "enemy" => 4,
        "trigger" => 8,
        "pickup" => 16,
        _ => 1,
    }
}

fn node_kind_name(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Group => "group",
        NodeKind::Mesh => "mesh",
        NodeKind::Character => "character",
        NodeKind::Camera => "camera",
        NodeKind::Light => "light",
        NodeKind::Audio => "audio",
        NodeKind::Trigger => "trigger",
        NodeKind::Platform => "platform",
        NodeKind::Collectible => "collectible",
        NodeKind::Enemy => "enemy",
        NodeKind::Prop => "prop",
        NodeKind::UiAnchor => "uiAnchor",
        NodeKind::Spawn => "spawn",
        NodeKind::Checkpoint => "checkpoint",
    }
}

fn sanitize_name_part(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('_') {
            out.push('_');
        }
        if out.len() >= 18 {
            break;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "Node".into()
    } else {
        trimmed
    }
}

fn id_short(id: &str) -> String {
    let clean: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if clean.is_empty() {
        "0".into()
    } else {
        clean.chars().take(8).collect()
    }
}

fn base_node_name(node: &Node) -> String {
    format!("{}_{}", sanitize_name_part(&node.name), id_short(&node.id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScriptRole {
    PlayerController,
    RaceVehicle,
    PlatformerPlayer,
    ThirdPersonCamera,
    MovingPlatform,
    Collectible,
    GoalTrigger,
    Checkpoint,
    PatrolEnemy,
    EnemyAi,
}

impl ScriptRole {
    fn rel_path(self) -> &'static str {
        match self {
            ScriptRole::PlayerController => "scripts/player_controller.gd",
            ScriptRole::RaceVehicle => "scripts/race_vehicle.gd",
            ScriptRole::PlatformerPlayer => "scripts/platformer_player.gd",
            ScriptRole::ThirdPersonCamera => "scripts/third_person_camera.gd",
            ScriptRole::MovingPlatform => "scripts/moving_platform.gd",
            ScriptRole::Collectible => "scripts/collectible.gd",
            ScriptRole::GoalTrigger => "scripts/goal_trigger.gd",
            ScriptRole::Checkpoint => "scripts/checkpoint.gd",
            ScriptRole::PatrolEnemy => "scripts/patrol_enemy.gd",
            ScriptRole::EnemyAi => "scripts/enemy_ai.gd",
        }
    }
}

struct NodePlan<'a> {
    node: &'a Node,
    godot_type: &'static str,
    script: Option<ScriptRole>,
    props: Vec<(String, String)>,
    layer: u32,
    mask: u32,
    behaviors: Vec<String>,
    skip_mesh: bool,
    model_asset_id: Option<String>,
    model_scale: f64,
    model_facing_deg: f64,
}

fn plan_node<'a>(node: &'a Node, project: &'a Project) -> NodePlan<'a> {
    let imported_char = project
        .characters
        .by_node(&node.id)
        .filter(|c| c.kind == "imported");
    let model_asset_id = imported_char.and_then(|c| c.source_asset_id.clone());
    let skip_mesh = model_asset_id.is_some();
    let model_scale = imported_char
        .map(|c| {
            if c.measurements.scale_factor.is_finite() && c.measurements.scale_factor > 0.0 {
                c.measurements.scale_factor
            } else {
                1.0
            }
        })
        .unwrap_or(1.0);
    let model_facing_deg = imported_char
        .map(|c| c.measurements.facing_deg)
        .unwrap_or(0.0);
    let mesh = node.components.iter().find_map(|c| match c {
        Component::Mesh { shape } => Some(shape),
        _ => None,
    });
    let collider = node.components.iter().find_map(|c| match c {
        Component::Collider {
            shape,
            size,
            radius,
            height,
            trigger,
            layer,
        } => Some((shape, size, radius, height, *trigger, layer)),
        _ => None,
    });
    let rigid = node.components.iter().find_map(|c| match c {
        Component::RigidBody {
            body_type,
            mass,
            friction,
            gravity_scale,
            moving,
        } => Some((body_type, *mass, *friction, *gravity_scale, moving)),
        _ => None,
    });
    let character = node.components.iter().find_map(|c| match c {
        Component::Character {
            speed,
            run_speed,
            accel,
            jump_height,
            gravity,
            coyote_time,
            jump_buffer,
            step_offset,
            slope_limit_deg,
            camera_follow,
        } => Some((
            *speed,
            *run_speed,
            *accel,
            *jump_height,
            *gravity,
            *coyote_time,
            *jump_buffer,
            *step_offset,
            *slope_limit_deg,
            *camera_follow,
        )),
        _ => None,
    });
    let light = node.components.iter().find_map(|c| match c {
        Component::Light {
            light_type,
            color,
            intensity,
            range,
            shadows,
            direction,
        } => Some((light_type, color, *intensity, *range, *shadows, direction)),
        _ => None,
    });
    let audio = node.components.iter().find_map(|c| match c {
        Component::Audio {
            asset_id,
            autoplay,
            looped,
            volume_db,
        } => Some((asset_id, *autoplay, *looped, *volume_db)),
        _ => None,
    });
    let behaviors: Vec<&BehaviorDef> = project
        .behaviors
        .iter()
        .filter(|b| b.target_node_id == node.id)
        .collect();
    let behavior_kinds: Vec<String> = behaviors.iter().map(|b| b.card_kind.clone()).collect();
    // Legacy single-kind behavior cards keep their hand-written scripts; card
    // stacks compile to the shared CardStacks autoload instead.
    let has_behavior = |kind: &str| {
        behaviors
            .iter()
            .any(|b| b.card_kind == kind && b.cards.is_empty())
    };

    let mut props: Vec<(String, String)> = Vec::new();
    let mut layer = 1u32;
    let mut mask = 0u32;
    let mut script: Option<ScriptRole> = None;
    let is_trigger = collider.map(|c| c.4).unwrap_or(false) || node.kind == NodeKind::Trigger;

    let mut godot_type: &'static str;
    if character.is_some() || node.kind == NodeKind::Character {
        godot_type = "CharacterBody3D";
        script = Some(ScriptRole::PlayerController);
        if project.racing.is_active() && project.racing.player_node_id == node.id {
            script = Some(ScriptRole::RaceVehicle);
        }
        if project.platformer.is_active() && project.platformer.player_node_id == node.id {
            script = Some(ScriptRole::PlatformerPlayer);
        }
        if let Some((
            speed,
            run_speed,
            accel,
            jump_height,
            gravity,
            coyote,
            buffer,
            step,
            slope,
            _,
        )) = character
        {
            props.push(("walk_speed".into(), fmt_num(speed)));
            props.push(("run_speed".into(), fmt_num(run_speed)));
            props.push(("acceleration".into(), fmt_num(accel)));
            props.push(("jump_height".into(), fmt_num(jump_height)));
            props.push(("gravity".into(), fmt_num(gravity)));
            props.push(("coyote_time".into(), fmt_num(coyote)));
            props.push(("jump_buffer".into(), fmt_num(buffer)));
            props.push(("step_offset".into(), fmt_num(step)));
            props.push(("slope_limit_deg".into(), fmt_num(slope)));
        }
        if let Some(respawn) = behaviors
            .iter()
            .find(|b| b.card_kind == "respawn_fall" && b.cards.is_empty())
        {
            let fall_y = respawn
                .params
                .get("fall_y")
                .and_then(|v| v.as_f64())
                .unwrap_or(-8.0);
            props.push(("fall_y".into(), fmt_num(fall_y)));
        }
        layer = collider.map(|c| layer_bit(c.5)).unwrap_or(2);
        mask = 1;
    } else if node.kind == NodeKind::Camera
        || node
            .components
            .iter()
            .any(|c| matches!(c, Component::Camera { .. }))
    {
        godot_type = "Camera3D";
        script = Some(ScriptRole::ThirdPersonCamera);
        if let Some(Component::Camera {
            fov,
            active,
            distance,
            height,
            collision,
            smoothing,
        }) = node
            .components
            .iter()
            .find(|c| matches!(c, Component::Camera { .. }))
        {
            props.push(("fov".into(), fmt_num(*fov)));
            props.push(("distance".into(), fmt_num(*distance)));
            props.push(("height".into(), fmt_num(*height)));
            props.push(("smoothing".into(), fmt_num(*smoothing)));
            props.push(("avoid_walls".into(), collision.to_string()));
            props.push(("is_active".into(), active.to_string()));
            props.push(("current".into(), active.to_string()));
        }
    } else if has_behavior("moving_platform") || rigid.map(|r| r.4.is_some()).unwrap_or(false) {
        godot_type = "AnimatableBody3D";
        script = Some(ScriptRole::MovingPlatform);
        if let Some(rigid) = rigid {
            if let Some(mover) = rigid.4 {
                props.push(("target_position".into(), vec3_expr(mover.to)));
                props.push(("speed".into(), fmt_num(mover.speed)));
                props.push(("pause_time".into(), fmt_num(mover.pause)));
            }
        }
        layer = collider.map(|c| layer_bit(c.5)).unwrap_or(1);
        mask = 0;
    } else if is_trigger
        || has_behavior("collectible")
        || has_behavior("goal_win")
        || has_behavior("checkpoint")
    {
        godot_type = "Area3D";
        layer = collider.map(|c| layer_bit(c.5)).unwrap_or(8);
        mask = 2;
        props.push(("monitoring".into(), "true".into()));
        props.push(("monitorable".into(), "false".into()));
        if has_behavior("collectible") {
            script = Some(ScriptRole::Collectible);
            let value = behaviors
                .iter()
                .find(|b| b.card_kind == "collectible" && b.cards.is_empty())
                .and_then(|b| b.params.get("value"))
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            props.push(("value".into(), value.to_string()));
        } else if has_behavior("goal_win") {
            script = Some(ScriptRole::GoalTrigger);
        } else if has_behavior("checkpoint") {
            script = Some(ScriptRole::Checkpoint);
        }
    } else if let Some((body_type, mass, friction, gravity_scale, _)) = rigid {
        godot_type = match body_type.as_str() {
            "dynamic" => "RigidBody3D",
            "kinematic" => "AnimatableBody3D",
            _ => "StaticBody3D",
        };
        layer = collider.map(|c| layer_bit(c.5)).unwrap_or(1);
        mask = if godot_type == "RigidBody3D" { 1 } else { 0 };
        if godot_type == "RigidBody3D" {
            props.push(("mass".into(), fmt_num(mass)));
            props.push(("gravity_scale".into(), fmt_num(gravity_scale)));
        }
        let _ = friction;
    } else if light.is_some() || node.kind == NodeKind::Light {
        godot_type = match light.map(|l| l.0.as_str()).unwrap_or("omni") {
            "directional" => "DirectionalLight3D",
            "spot" => "SpotLight3D",
            _ => "OmniLight3D",
        };
        if let Some((_, color, intensity, range, shadows, _)) = light {
            props.push(("light_color".into(), color_expr(*color, 1.0)));
            props.push(("light_energy".into(), fmt_num(intensity)));
            props.push(("shadow_enabled".into(), shadows.to_string()));
            if godot_type == "OmniLight3D" {
                props.push(("omni_range".into(), fmt_num(range)));
            } else if godot_type == "SpotLight3D" {
                props.push(("spot_range".into(), fmt_num(range)));
                props.push(("spot_angle".into(), "38".into()));
            }
        }
    } else if audio.is_some() || node.kind == NodeKind::Audio {
        godot_type = "AudioStreamPlayer";
        script = None;
        if let Some((Some(asset_id), autoplay, _looped, volume_db)) = audio {
            props.push(("asset_id".into(), format!("\"{}\"", escape_gd(asset_id))));
            props.push(("autoplay".into(), autoplay.to_string()));
            props.push(("volume_db".into(), fmt_num(volume_db)));
        }
    } else if mesh.is_some() {
        godot_type = "MeshInstance3D";
        if has_behavior("patrol_enemy") {
            script = Some(ScriptRole::PatrolEnemy);
        }
    } else if collider.is_some() {
        godot_type = "StaticBody3D";
        layer = collider.map(|c| layer_bit(c.5)).unwrap_or(1);
        mask = 0;
    } else {
        godot_type = "Node3D";
        if has_behavior("patrol_enemy") {
            script = Some(ScriptRole::PatrolEnemy);
        }
    }
    let _ = (mesh, audio);

    // Stage 18 enemy AI brain overrides legacy patrol script when attached.
    if let Some(enemy) = project
        .ai
        .enemies
        .iter()
        .find(|e| e.node_id == node.id && e.enabled)
        .map(|e| ir::ai::resolve_enemy_with_cards(project, e))
    {
        // Real CharacterBody3D on the Enemy physics layer so hitscan/
        // projectile combat hits the same entity the AI moves.
        godot_type = "CharacterBody3D";
        layer = 4;
        mask = 1;
        script = Some(ScriptRole::EnemyAi);
        props.push(("enemy_id".into(), format!("\"{}\"", escape_gd(&enemy.id))));
        props.push((
            "archetype".into(),
            format!("\"{}\"", escape_gd(&enemy.archetype)),
        ));
        props.push(("move_speed".into(), fmt_num(enemy.speed)));
        props.push(("chase_speed".into(), fmt_num(enemy.chase_speed)));
        let pts: Vec<String> = enemy.patrol_points.iter().map(|p| vec3_expr(*p)).collect();
        props.push(("patrol_points".into(), format!("[{}]", pts.join(", "))));
        props.push(("patrol_loop".into(), enemy.patrol_loop.to_string()));
        props.push(("patrol_wait_secs".into(), fmt_num(enemy.patrol_wait_secs)));
        props.push(("sight_radius".into(), fmt_num(enemy.senses.sight_radius)));
        props.push((
            "sight_cone_deg".into(),
            fmt_num(enemy.senses.sight_cone_deg),
        ));
        props.push((
            "hearing_radius".into(),
            fmt_num(enemy.senses.hearing_radius),
        ));
        props.push(("memory_secs".into(), fmt_num(enemy.senses.memory_secs)));
        props.push(("reaction_secs".into(), fmt_num(enemy.senses.reaction_secs)));
        props.push((
            "attack_range".into(),
            fmt_num(enemy.difficulty.attack_range),
        ));
        props.push((
            "attack_cooldown".into(),
            fmt_num(enemy.difficulty.attack_cooldown),
        ));
        props.push(("damage".into(), fmt_num(enemy.difficulty.damage)));
        props.push(("accuracy".into(), fmt_num(enemy.difficulty.accuracy)));
        props.push(("lod_distance".into(), fmt_num(enemy.lod_distance)));
        props.push(("separation_radius".into(), fmt_num(enemy.separation_radius)));
        props.push(("max_health".into(), fmt_num(enemy.max_health)));
        props.push(("armor".into(), fmt_num(enemy.armor)));
        props.push((
            "damage_type".into(),
            format!("\"{}\"", escape_gd(&enemy.difficulty.damage_type)),
        ));
        props.push((
            "telegraph_secs".into(),
            fmt_num(enemy.difficulty.telegraph_secs),
        ));
        props.push((
            "path_update_secs".into(),
            fmt_num(project.ai.nav.time_slice_secs),
        ));
        props.push((
            "brain_csv".into(),
            format!("\"{}\"", escape_gd(&enemy.brain.join(","))),
        ));
    }
    // Non-character audio player has no layer properties.
    if godot_type == "AudioStreamPlayer" {
        layer = 0;
        mask = 0;
    }

    NodePlan {
        node,
        godot_type,
        script,
        props,
        layer,
        mask,
        behaviors: behavior_kinds,
        skip_mesh,
        model_asset_id,
        model_scale,
        model_facing_deg,
    }
}

struct Tscn {
    ext_resources: Vec<String>,
    sub_resources: Vec<String>,
    nodes: Vec<String>,
    counters: BTreeMap<&'static str, u32>,
}

impl Tscn {
    fn new() -> Self {
        Self {
            ext_resources: Vec::new(),
            sub_resources: Vec::new(),
            nodes: Vec::new(),
            counters: BTreeMap::new(),
        }
    }

    fn next_id(&mut self, prefix: &'static str) -> String {
        let c = self.counters.entry(prefix).or_insert(0);
        let id = format!("{prefix}_{c}");
        *c += 1;
        id
    }

    fn add_sub(&mut self, type_name: &str, prefix: &'static str, body: &[String]) -> String {
        let id = self.next_id(prefix);
        let mut block = format!("[sub_resource type=\"{type_name}\" id=\"{id}\"]");
        for line in body {
            block.push('\n');
            block.push_str(line);
        }
        self.sub_resources.push(block);
        id
    }

    fn add_ext(&mut self, type_name: &str, path: &str, id: &str) {
        self.ext_resources.push(format!(
            "[ext_resource type=\"{type_name}\" path=\"{path}\" id=\"{id}\"]"
        ));
    }

    fn add_node(&mut self, header: &str, props: &[(String, String)]) {
        let mut block = format!("[node {header}]");
        for (k, v) in props {
            block.push('\n');
            block.push_str(&format!("{k} = {v}"));
        }
        self.nodes.push(block);
    }

    fn finish(&self) -> String {
        let load_steps = self.ext_resources.len() + self.sub_resources.len() + 1;
        let mut out = String::from("; Generated by Triadia from IR — do not edit.\n");
        out.push_str(&format!("[gd_scene load_steps={load_steps} format=3]\n\n"));
        for line in &self.ext_resources {
            out.push_str(line);
            out.push_str("\n\n");
        }
        for block in &self.sub_resources {
            out.push_str(block);
            out.push_str("\n\n");
        }
        for block in &self.nodes {
            out.push_str(block);
            out.push_str("\n\n");
        }
        out.pop();
        out
    }
}

fn make_mesh_resource(t: &mut Tscn, shape: &MeshShape) -> String {
    match shape {
        MeshShape::Box { size } => {
            let id = t.add_sub("BoxMesh", "Mesh", &[format!("size = {}", vec3_expr(*size))]);
            id
        }
        MeshShape::Plane { size } => {
            let size = [size[0].max(0.04), size[1].max(0.04), size[2].max(0.04)];
            t.add_sub("BoxMesh", "Mesh", &[format!("size = {}", vec3_expr(size))])
        }
        MeshShape::Ramp { size } => {
            let id = t.add_sub("BoxMesh", "Mesh", &[format!("size = {}", vec3_expr(*size))]);
            id
        }
        MeshShape::Sphere { radius } => t.add_sub(
            "SphereMesh",
            "Mesh",
            &[
                format!("radius = {}", fmt_num(*radius)),
                format!("height = {}", fmt_num(radius * 2.0)),
                "radial_segments = 24".into(),
                "rings = 12".into(),
            ],
        ),
        MeshShape::Cylinder { radius, height } => t.add_sub(
            "CylinderMesh",
            "Mesh",
            &[
                format!("top_radius = {}", fmt_num(*radius)),
                format!("bottom_radius = {}", fmt_num(*radius)),
                format!("height = {}", fmt_num(*height)),
                "radial_segments = 24".into(),
            ],
        ),
        MeshShape::Capsule { radius, height } => t.add_sub(
            "CapsuleMesh",
            "Mesh",
            &[
                format!("radius = {}", fmt_num(*radius)),
                format!("height = {}", fmt_num(*height)),
                "radial_segments = 16".into(),
                "rings = 6".into(),
            ],
        ),
        MeshShape::Cone { radius, height } => t.add_sub(
            "CylinderMesh",
            "Mesh",
            &[
                "top_radius = 0".into(),
                format!("bottom_radius = {}", fmt_num(*radius)),
                format!("height = {}", fmt_num(*height)),
                "radial_segments = 24".into(),
            ],
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_material_resource(
    t: &mut Tscn,
    mat: &Component,
    ext: Option<&Component>,
    assets: &BTreeMap<String, GeneratedAsset>,
    ext_ids: &BTreeMap<String, String>,
    warnings: &mut Vec<CodegenWarning>,
    entity_id: &str,
    project: &Project,
    shader_ids: &BTreeMap<String, String>,
) -> String {
    if let Some(graph) = project.material_graph.graph_for_node(entity_id) {
        if let Some(shader_id) = shader_ids.get(&graph.id) {
            if graph.nodes.iter().any(|n| n.kind == "output") {
                let preset = ir::graphics::preset_key(project.settings.preset);
                let renderer = ir::shader_graph::renderer_for_project(project);
                let compiled =
                    ir::shader_graph::compile_graph(graph, preset, renderer, Some(project));
                let u = &compiled.three_uniforms;
                let hex = |key: &str| -> [f64; 3] {
                    let h = u[key].as_str().unwrap_or("#ffffff");
                    if h.len() == 7 && h.starts_with('#') {
                        let p = |a: usize, b: usize| {
                            u8::from_str_radix(&h[a..b], 16).unwrap_or(255) as f64 / 255.0
                        };
                        [p(1, 3), p(3, 5), p(5, 7)]
                    } else {
                        [1.0, 1.0, 1.0]
                    }
                };
                let base = hex("baseColor");
                let em = hex("emission");
                let mut body = vec![format!("shader = ExtResource(\"{shader_id}\")")];
                body.push(format!(
                    "shader_parameter/base_color = {}",
                    color_expr(base, 1.0)
                ));
                body.push(format!(
                    "shader_parameter/roughness_value = {}",
                    fmt_num(u["roughness"].as_f64().unwrap_or(0.5).clamp(0.0, 1.0))
                ));
                body.push(format!(
                    "shader_parameter/metallic_value = {}",
                    fmt_num(u["metallic"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0))
                ));
                body.push(format!(
                    "shader_parameter/emission_color = {}",
                    vec3_expr(em)
                ));
                body.push(format!(
                    "shader_parameter/emission_strength = {}",
                    fmt_num(u["emissionStrength"].as_f64().unwrap_or(0.0))
                ));
                body.push(format!(
                    "shader_parameter/fresnel_strength = {}",
                    fmt_num(u["fresnel"].as_f64().unwrap_or(0.0))
                ));
                body.push(format!(
                    "shader_parameter/noise_strength = {}",
                    fmt_num(u["noiseStrength"].as_f64().unwrap_or(0.0))
                ));
                body.push(format!(
                    "shader_parameter/noise_scale = {}",
                    fmt_num(u["noiseScale"].as_f64().unwrap_or(2.0))
                ));
                body.push(format!(
                    "shader_parameter/time_speed = {}",
                    fmt_num(u["timeSpeed"].as_f64().unwrap_or(0.0))
                ));
                body.push(format!(
                    "shader_parameter/refraction_strength = {}",
                    fmt_num(u["refraction"].as_f64().unwrap_or(0.0))
                ));
                body.push(format!(
                    "shader_parameter/surface_alpha = {}",
                    fmt_num(u["alpha"].as_f64().unwrap_or(1.0))
                ));
                if let Some(asset) = u["textureAssetId"].as_str() {
                    if let Some(ext_id) = ext_ids.get(asset) {
                        body.push(format!(
                            "shader_parameter/base_tex = ExtResource(\"{ext_id}\")"
                        ));
                    }
                }
                if let Some(asset) = u["normalAssetId"].as_str() {
                    if let Some(ext_id) = ext_ids.get(asset) {
                        body.push(format!(
                            "shader_parameter/normal_tex = ExtResource(\"{ext_id}\")"
                        ));
                    }
                }
                return t.add_sub("ShaderMaterial", "Material", &body);
            }
        }
    }
    if let Component::Material {
        color,
        roughness,
        metalness,
        emissive,
        emissive_strength,
        texture_asset_id,
        transparency,
        uv_scale,
    } = mat
    {
        let rgb = hex_to_rgb(color);
        let alpha = (1.0 - transparency).clamp(0.0, 1.0);
        let mut body = vec![
            format!("albedo_color = {}", color_expr(rgb, alpha)),
            format!("roughness = {}", fmt_num(roughness.clamp(0.0, 1.0))),
            format!("metallic = {}", fmt_num(metalness.clamp(0.0, 1.0))),
            format!("uv1_scale = {}", vec3_expr([*uv_scale, *uv_scale, 1.0])),
        ];
        if *transparency > 0.001 {
            body.push("transparency = 1".into());
        }
        let em = hex_to_rgb(emissive);
        if *emissive_strength > 0.0 || em.iter().any(|c| *c > 0.001) {
            body.push("emission_enabled = true".into());
            body.push(format!("emission = {}", color_expr(em, 1.0)));
            body.push(format!(
                "emission_energy_multiplier = {}",
                fmt_num(*emissive_strength)
            ));
        }
        if let Some(asset_id) = texture_asset_id {
            if let Some(ext_id) = ext_ids.get(asset_id) {
                body.push(format!("albedo_texture = ExtResource(\"{ext_id}\")"));
            } else {
                let exists = assets.get(asset_id).map(|a| a.exists).unwrap_or(false);
                warnings.push(CodegenWarning::new(
                    "TEXTURE_ASSET_MISSING",
                    format!("بافت دارایی «{asset_id}» در کتابخانه پیدا نشد؛ متریال با رنگ ساده ساخته شد."),
                    format!("Texture asset \"{asset_id}\" was not found in the library; the material uses its base colour."),
                    Some(entity_id.to_string()),
                ));
                let _ = exists;
            }
        }
        let mut slot_tex = |asset_opt: &Option<String>, prop: &str, body: &mut Vec<String>| {
            if let Some(asset_id) = asset_opt {
                if let Some(ext_id) = ext_ids.get(asset_id) {
                    body.push(format!("{prop} = ExtResource(\"{ext_id}\")"));
                } else {
                    warnings.push(CodegenWarning::new(
                        "TEXTURE_ASSET_MISSING",
                        format!("بافت دارایی «{asset_id}» در کتابخانه پیدا نشد؛ شکاف بافت رد شد."),
                        format!("Texture asset \"{asset_id}\" was not found in the library; the texture slot was skipped."),
                        Some(entity_id.to_string()),
                    ));
                }
            }
        };
        if let Some(Component::MaterialExt {
            normal_texture_asset_id,
            roughness_texture_asset_id,
            metallic_texture_asset_id,
            ao_texture_asset_id,
            height_texture_asset_id,
            parallax_depth,
            uv_offset,
            triplanar,
            toon,
            outline,
            outline_color,
            ..
        }) = ext
        {
            if uv_offset.iter().any(|v| v.abs() > 1e-9) {
                body.push(format!(
                    "uv1_offset = {}",
                    vec3_expr([uv_offset[0], uv_offset[1], 0.0])
                ));
            }
            if *triplanar {
                body.push("uv1_triplanar = true".into());
                body.push("uv1_triplanar_sharpness = 4.0".into());
            }
            if *toon {
                body.push("diffuse_mode = 3".into());
            }
            let mut tex_body: Vec<String> = Vec::new();
            if normal_texture_asset_id.is_some() {
                tex_body.push("normal_enabled = true".into());
                slot_tex(normal_texture_asset_id, "normal_texture", &mut tex_body);
            }
            slot_tex(
                roughness_texture_asset_id,
                "roughness_texture",
                &mut tex_body,
            );
            slot_tex(metallic_texture_asset_id, "metallic_texture", &mut tex_body);
            if ao_texture_asset_id.is_some() {
                tex_body.push("ao_enabled = true".into());
                slot_tex(ao_texture_asset_id, "ao_texture", &mut tex_body);
            }
            if height_texture_asset_id.is_some() {
                tex_body.push("heightmap_enabled = true".into());
                tex_body.push(format!(
                    "heightmap_scale = {}",
                    fmt_num(parallax_depth.clamp(0.0, 0.1))
                ));
                if *parallax_depth > 0.002 {
                    tex_body.push("heightmap_deep_parallax = true".into());
                }
                slot_tex(height_texture_asset_id, "heightmap_texture", &mut tex_body);
            }
            body.extend(tex_body);
            if *outline {
                let rgb_o = hex_to_rgb(outline_color);
                let outline_id = t.add_sub(
                    "StandardMaterial3D",
                    "Outline",
                    &[
                        format!("albedo_color = {}", color_expr(rgb_o, 1.0)),
                        "shading_mode = 0".into(),
                        "grow = true".into(),
                        "grow_amount = 0.04".into(),
                        "cull_mode = 1".into(),
                    ],
                );
                body.push(format!("next_pass = SubResource(\"{outline_id}\")"));
            }
        }
        t.add_sub("StandardMaterial3D", "Material", &body)
    } else {
        t.add_sub("StandardMaterial3D", "Material", &[])
    }
}

fn make_shape_resource(
    t: &mut Tscn,
    shape: &str,
    size: [f64; 3],
    radius: f64,
    height: f64,
) -> String {
    match shape {
        "sphere" => t.add_sub(
            "SphereShape3D",
            "Shape",
            &[format!("radius = {}", fmt_num(radius))],
        ),
        "capsule" => t.add_sub(
            "CapsuleShape3D",
            "Shape",
            &[
                format!("radius = {}", fmt_num(radius)),
                format!("height = {}", fmt_num(height)),
            ],
        ),
        _ => t.add_sub(
            "BoxShape3D",
            "Shape",
            &[format!("size = {}", vec3_expr(size))],
        ),
    }
}

fn emit_environment(
    t: &mut Tscn,
    env: &Environment,
    font_script_id: &str,
    extended: bool,
    preset: Preset,
    hooks: (bool, bool),
) -> String {
    let top = env.sky_top_color;
    let bottom = env.sky_bottom_color;
    let horizon = [
        (top[0] + bottom[0]) * 0.5,
        (top[1] + bottom[1]) * 0.5,
        (top[2] + bottom[2]) * 0.5,
    ];
    let ground = env.ground_color;
    let sky_mat = t.add_sub(
        "ProceduralSkyMaterial",
        "SkyMaterial",
        &[
            format!("sky_top_color = {}", color_expr(top, 1.0)),
            format!("sky_horizon_color = {}", color_expr(horizon, 1.0)),
            format!("ground_bottom_color = {}", color_expr(ground, 1.0)),
            format!("ground_horizon_color = {}", color_expr(horizon, 1.0)),
            "sky_curve = 0.15".into(),
            "sky_energy_multiplier = 1".into(),
        ],
    );
    let sky = t.add_sub(
        "Sky",
        "Sky",
        &[format!("sky_material = SubResource(\"{sky_mat}\")")],
    );
    let mut env_body = vec![
        "background_mode = 2".into(),
        format!("sky = SubResource(\"{sky}\")"),
        "ambient_light_source = 2".into(),
        format!(
            "ambient_light_color = {}",
            color_expr(env.ambient_color, 1.0)
        ),
        format!("ambient_light_energy = {}", fmt_num(env.ambient_energy)),
        format!(
            "tonemap_mode = {}",
            match env.tonemap.as_str() {
                "linear" => 0,
                "reinhard" => 1,
                "aces" => 3,
                _ => 2,
            }
        ),
    ];
    if extended || env.tonemap != "filmic" {
        env_body.push(format!("tonemap_exposure = {}", fmt_num(env.exposure)));
    }
    if extended && env.glow_enabled {
        env_body.push("glow_enabled = true".into());
        env_body.push(format!("glow_intensity = {}", fmt_num(env.glow_strength)));
    }
    if env.fog_enabled {
        env_body.push("fog_enabled = true".into());
        env_body.push(format!(
            "fog_light_color = {}",
            color_expr(env.fog_color, 1.0)
        ));
        env_body.push(format!("fog_density = {}", fmt_num(env.fog_density)));
        if extended {
            if env.fog_height != 0.0 {
                env_body.push(format!("fog_height = {}", fmt_num(env.fog_height)));
                env_body.push("fog_height_density = 0.2".into());
            }
            if env.fog_volumetric {
                env_body.push("volumetric_fog_enabled = true".into());
                env_body.push(format!(
                    "volumetric_fog_density = {}",
                    fmt_num(env.fog_density)
                ));
            }
        }
    }
    if extended && env.lightmap_mode == "voxelgi" {
        env_body.push("sdfgi_enabled = true".into());
    }
    let environment = t.add_sub("Environment", "Environment", &env_body);
    let mut we_props: Vec<(String, String)> = vec![(
        "environment".into(),
        format!("SubResource(\"{environment}\")"),
    )];
    if extended {
        we_props.push(("script".into(), "ExtResource(\"script_sky_cycle\")".into()));
        we_props.push(("time_of_day".into(), fmt_num(env.time_of_day)));
        if let Some(d) = &env.day_night {
            we_props.push(("cycle_enabled".into(), d.enabled.to_string()));
            we_props.push(("cycle_duration".into(), fmt_num(d.duration_secs)));
            we_props.push(("cycle_start".into(), fmt_num(d.start_hour)));
            we_props.push(("dawn_hour".into(), fmt_num(d.dawn_hour)));
            we_props.push(("dusk_hour".into(), fmt_num(d.dusk_hour)));
            we_props.push(("cycle_loops".into(), d.loops.to_string()));
            we_props.push(("moon_enabled".into(), d.moon_enabled.to_string()));
            we_props.push(("auto_lamps".into(), d.auto_lamps.to_string()));
            we_props.push(("sky_top_day".into(), format!("\"{}\"", d.sky_top_day)));
            we_props.push(("sky_top_night".into(), format!("\"{}\"", d.sky_top_night)));
            we_props.push((
                "sky_horizon_dusk".into(),
                format!("\"{}\"", d.sky_horizon_dusk),
            ));
        }
        we_props.push(("sun_energy_peak".into(), fmt_num(env.sun_energy)));
        we_props.push(("ambient_energy_peak".into(), fmt_num(env.ambient_energy)));
        we_props.push(("clouds".into(), env.clouds.to_string()));
        we_props.push(("stars".into(), env.stars.to_string()));
        we_props.push((
            "fog_volumetric".into(),
            (env.fog_enabled && env.fog_volumetric).to_string(),
        ));
        we_props.push(("hook_dawn".into(), hooks.0.to_string()));
        we_props.push(("hook_dusk".into(), hooks.1.to_string()));
    }
    t.add_node(
        "name=\"WorldEnvironment\" type=\"WorldEnvironment\" parent=\".\"",
        &we_props,
    );
    let _ = preset;
    t.add_node(
        "name=\"HUD\" type=\"CanvasLayer\" parent=\".\"",
        &[(
            "script".into(),
            format!("ExtResource(\"{font_script_id}\")"),
        )],
    );
    if extended {
        if env.lightmap_mode == "lightmapgi" {
            t.add_node("name=\"LightmapGI\" type=\"LightmapGI\" parent=\".\"", &[]);
        } else if env.lightmap_mode == "voxelgi" {
            t.add_node("name=\"VoxelGI\" type=\"VoxelGI\" parent=\".\"", &[]);
        }
        for (i, probe) in env.probes.iter().enumerate() {
            let safe: String = probe
                .id
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            t.add_node(
                &format!("name=\"LightProbe_{safe}_{i}\" type=\"Marker3D\" parent=\".\""),
                &[
                    (
                        "transform".into(),
                        transform_expr(&Transform::at(
                            probe.position[0],
                            probe.position[1],
                            probe.position[2],
                        )),
                    ),
                    (
                        "probe_kind".into(),
                        format!("\"{}\"", escape_gd(&probe.kind)),
                    ),
                    ("probe_range".into(), fmt_num(probe.range)),
                ],
            );
        }
    }
    env.sky_preset.clone()
}

/// Build one Godot `.tscn` scene file and its entity mapping.
#[allow(clippy::too_many_arguments)]
fn emit_terrain_node(
    t: &mut Tscn,
    project: &Project,
    _scene: &Scene,
    terrain: &Terrain,
    assets: &BTreeMap<String, GeneratedAsset>,
    warnings: &mut Vec<CodegenWarning>,
) -> Option<TerrainMapping> {
    let preset = project.settings.preset;
    let eff = terrain.effective_resolution(preset);
    let heights = resampled_heights(terrain, eff).ok()?;
    let layers = terrain.layers.len();
    let src_splat = terrain.splat(layers).ok()?;
    let src_holes = terrain.holes().ok()?;
    let authored = terrain.resolution as usize;
    let n = eff as usize;
    let nearest = |nx: usize, nz: usize| -> (usize, usize) {
        let fx = if n <= 1 {
            0
        } else {
            ((nx as f64 * (authored - 1) as f64 / (n - 1) as f64).round() as usize)
                .min(authored - 1)
        };
        let fz = if n <= 1 {
            0
        } else {
            ((nz as f64 * (authored - 1) as f64 / (n - 1) as f64).round() as usize)
                .min(authored - 1)
        };
        (fx, fz)
    };
    let mut splat = vec![0u8; n * n * layers];
    let mut holes = vec![0u8; n * n];
    for nz in 0..n {
        for nx in 0..n {
            let (fx, fz) = nearest(nx, nz);
            for l in 0..layers {
                splat[(nz * n + nx) * layers + l] = src_splat[(fz * authored + fx) * layers + l];
            }
            holes[nz * n + nx] = if src_holes[fz * authored + fx] != 0 {
                1
            } else {
                0
            };
        }
    }
    let mut heights_raw = Vec::with_capacity(heights.len() * 4);
    for h in &heights {
        heights_raw.extend_from_slice(&h.to_le_bytes());
    }
    let b64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
    let mut layer_textures: Vec<String> = Vec::new();
    for layer in &terrain.layers {
        let mut path = String::new();
        if let Some(id) = &layer.texture_asset_id {
            if let Some(asset) = assets.get(id) {
                if asset.exists {
                    path = format!("res://{}", asset.generated_path);
                } else {
                    warnings.push(CodegenWarning::new(
                        "TERRAIN_TEXTURE_MISSING",
                        format!(
                            "فایل بافت لایهٔ زمین «{}» روی دیسک نیست و با رنگ ساده رسم می‌شه.",
                            layer.name_fa
                        ),
                        format!(
                            "The texture file for terrain layer \"{}\" is missing; its flat colour is used instead.",
                            layer.name_en
                        ),
                        None,
                    ));
                }
            }
        }
        layer_textures.push(path);
    }
    let colors = terrain
        .layers
        .iter()
        .map(|l| {
            format!(
                "{}, {}, {}, 1",
                fmt_num(l.color[0].clamp(0.0, 1.0)),
                fmt_num(l.color[1].clamp(0.0, 1.0)),
                fmt_num(l.color[2].clamp(0.0, 1.0))
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let tilings = terrain
        .layers
        .iter()
        .map(|l| fmt_num(l.tiling))
        .collect::<Vec<_>>()
        .join(", ");
    let roughs = terrain
        .layers
        .iter()
        .map(|l| fmt_num(l.roughness))
        .collect::<Vec<_>>()
        .join(", ");
    let normals = terrain
        .layers
        .iter()
        .map(|l| fmt_num(l.normal_detail))
        .collect::<Vec<_>>()
        .join(", ");
    let scatter_kinds = terrain
        .layers
        .iter()
        .map(|l| format!("\"{}\"", escape_gd(&l.scatter_kind)))
        .collect::<Vec<_>>()
        .join(", ");
    let textures_arr = layer_textures
        .iter()
        .map(|p| format!("\"{}\"", escape_gd(p)))
        .collect::<Vec<_>>()
        .join(", ");
    let props = vec![
        ("collision_layer".into(), "1".into()),
        ("collision_mask".into(), "0".into()),
        (
            "script".into(),
            format!("ExtResource(\"{}\")", "script_terrain"),
        ),
        ("resolution".into(), eff.to_string()),
        ("authored_resolution".into(), terrain.resolution.to_string()),
        (
            "size".into(),
            format!(
                "Vector2({}, {})",
                fmt_num(terrain.size[0]),
                fmt_num(terrain.size[1])
            ),
        ),
        ("height_scale".into(), fmt_num(terrain.height_scale)),
        ("heights_b64".into(), format!("\"{}\"", b64(&heights_raw))),
        ("splat_b64".into(), format!("\"{}\"", b64(&splat))),
        ("holes_b64".into(), format!("\"{}\"", b64(&holes))),
        ("layer_count".into(), layers.to_string()),
        ("layer_colors".into(), format!("PackedColorArray({colors})")),
        (
            "layer_tilings".into(),
            format!("PackedFloat32Array({tilings})"),
        ),
        (
            "layer_roughness".into(),
            format!("PackedFloat32Array({roughs})"),
        ),
        (
            "layer_normal".into(),
            format!("PackedFloat32Array({normals})"),
        ),
        (
            "layer_textures".into(),
            format!("PackedStringArray({textures_arr})"),
        ),
        (
            "layer_scatter".into(),
            format!("PackedStringArray({scatter_kinds})"),
        ),
        (
            "scatter_enabled".into(),
            terrain.scatter.enabled.to_string(),
        ),
        (
            "scatter_grass".into(),
            fmt_num(terrain.scatter.grass_density),
        ),
        ("scatter_rock".into(), fmt_num(terrain.scatter.rock_density)),
        ("scatter_seed".into(), terrain.scatter.seed.to_string()),
    ];
    t.add_node(
        "name=\"TerrainGround\" type=\"StaticBody3D\" parent=\".\"",
        &props,
    );
    let triangle_count = resampled_triangles(&heights, &holes, n);
    Some(TerrainMapping {
        authored_resolution: terrain.resolution,
        effective_resolution: eff,
        triangles: triangle_count,
        height_hash: terrain.heightmap.hash.clone(),
        layers,
        node_path: "Main/TerrainGround".into(),
        layer_textures,
    })
}

fn resampled_triangles(heights: &[f32], holes: &[u8], n: usize) -> u32 {
    let _ = heights;
    let mut tris = 0u32;
    for z in 0..n.saturating_sub(1) {
        for x in 0..n.saturating_sub(1) {
            let i0 = z * n + x;
            let i1 = i0 + 1;
            let i2 = i0 + n;
            let i3 = i2 + 1;
            if holes[i0] == 0 && holes[i1] == 0 && holes[i2] == 0 {
                tris += 1;
            }
            if holes[i1] == 0 && holes[i3] == 0 && holes[i2] == 0 {
                tris += 1;
            }
        }
    }
    tris
}

pub fn build_scene(
    project: &Project,
    scene: &Scene,
    scene_file: &str,
    assets: &BTreeMap<String, GeneratedAsset>,
) -> SceneBuild {
    let expanded_scene = Scene {
        nodes: ir::level::expand_scene_nodes(project, scene)
            .unwrap_or_else(|_| scene.nodes.clone()),
        ..scene.clone()
    };
    let scene = &expanded_scene;
    let mut warnings: Vec<CodegenWarning> = Vec::new();
    let mut plans: BTreeMap<String, NodePlan> = BTreeMap::new();
    for node in &scene.nodes {
        plans.insert(node.id.clone(), plan_node(node, project));
    }

    // Scripts used in this scene.
    let mut scripts_used: BTreeSet<&'static str> = BTreeSet::new();
    scripts_used.insert("scripts/hud.gd");
    for plan in plans.values() {
        if let Some(role) = plan.script {
            scripts_used.insert(role.rel_path());
        }
    }
    if scene.terrain.is_some() {
        scripts_used.insert("scripts/terrain.gd");
    }
    let env_extended = ir::lighting::env_uses_stage13(&scene.environment);
    if env_extended {
        scripts_used.insert("scripts/sky_cycle.gd");
    }
    let mut ext_script_ids: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut t = Tscn::new();
    for rel in &scripts_used {
        let stem = rel.trim_start_matches("scripts/").trim_end_matches(".gd");
        let id = format!("script_{stem}");
        ext_script_ids.insert(*rel, id.clone());
        t.add_ext("Script", &format!("res://{rel}"), &id);
    }
    if ext_script_ids.contains_key("scripts/player_controller.gd")
        || ext_script_ids.contains_key("scripts/third_person_camera.gd")
        || ext_script_ids.contains_key("scripts/hud.gd")
    {
        t.add_ext(
            "FontFile",
            "res://fonts/Vazirmatn-Regular.ttf",
            "font_vazirmatn",
        );
    }

    // Asset ext_resources referenced by materials/audio in this scene.
    let mut referenced_assets: BTreeSet<String> = BTreeSet::new();
    for plan in plans.values() {
        if let Some(asset_id) = &plan.model_asset_id {
            referenced_assets.insert(asset_id.clone());
        }
    }
    if let Some(terrain) = &scene.terrain {
        for layer in &terrain.layers {
            if let Some(id) = &layer.texture_asset_id {
                referenced_assets.insert(id.clone());
            }
        }
    }
    for node in &scene.nodes {
        if let Some(graph) = project.material_graph.graph_for_node(&node.id) {
            for n in &graph.nodes {
                if (n.kind == "texture" || n.kind == "normal") && !n.asset_id.is_empty() {
                    referenced_assets.insert(n.asset_id.clone());
                }
            }
        }
        for comp in &node.components {
            if let Component::Material {
                texture_asset_id: Some(id),
                ..
            } = comp
            {
                referenced_assets.insert(id.clone());
            }
            if let Component::Audio {
                asset_id: Some(id), ..
            } = comp
            {
                referenced_assets.insert(id.clone());
            }
            if let Component::MaterialExt {
                normal_texture_asset_id,
                roughness_texture_asset_id,
                metallic_texture_asset_id,
                ao_texture_asset_id,
                height_texture_asset_id,
                ..
            } = comp
            {
                for id in [
                    normal_texture_asset_id,
                    roughness_texture_asset_id,
                    metallic_texture_asset_id,
                    ao_texture_asset_id,
                    height_texture_asset_id,
                ]
                .into_iter()
                .flatten()
                {
                    referenced_assets.insert(id.to_string());
                }
            }
        }
    }
    let mut ext_asset_ids: BTreeMap<String, String> = BTreeMap::new();
    for (i, asset_id) in referenced_assets.iter().enumerate() {
        if let Some(asset) = assets.get(asset_id) {
            if asset.exists {
                let id = format!("asset_{i}");
                t.add_ext(
                    asset.ext_type,
                    &format!("res://{}", asset.generated_path),
                    &id,
                );
                ext_asset_ids.insert(asset_id.clone(), id);
            } else {
                warnings.push(CodegenWarning::new(
                    "ASSET_FILE_MISSING",
                    format!("فایل دارایی «{asset_id}» روی دیسک نیست؛ ارجاعش از صحنه حذف شد."),
                    format!("Asset \"{asset_id}\" file is missing on disk; its reference was omitted from the scene."),
                    None,
                ));
            }
        } else {
            warnings.push(CodegenWarning::new(
                "ASSET_NOT_IN_PROJECT",
                format!("دارایی «{asset_id}» در فهرست پروژه نیست؛ ارجاعش حذف شد."),
                format!("Asset \"{asset_id}\" is not in the project library; its reference was omitted."),
                None,
            ));
        }
    }

    // Material/shader graph shader ext_resources for assigned nodes.
    let mut used_shader_ids: BTreeMap<String, String> = BTreeMap::new();
    for node in &scene.nodes {
        if let Some(graph) = project.material_graph.graph_for_node(&node.id) {
            if !graph.nodes.iter().any(|n| n.kind == "output") {
                continue;
            }
            if !used_shader_ids.contains_key(&graph.id) {
                let safe: String = graph
                    .id
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '_' {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let sid = format!("shader_{safe}");
                t.add_ext(
                    "Shader",
                    &format!("res://shaders/mat-{safe}.gdshader"),
                    &sid,
                );
                used_shader_ids.insert(graph.id.clone(), sid);
            }
            let preset = ir::graphics::preset_key(project.settings.preset);
            let renderer = ir::shader_graph::renderer_for_project(project);
            let compiled = ir::shader_graph::compile_graph(graph, preset, renderer, Some(project));
            if !compiled.cost.within_budget {
                warnings.push(CodegenWarning::new(
                    "MATERIAL_GRAPH_BUDGET",
                    compiled.cost.warning_fa.clone(),
                    compiled.cost.warning_en.clone(),
                    Some(node.id.clone()),
                ));
            } else if compiled.cost.compatibility_fallback {
                warnings.push(CodegenWarning::new(
                    "MATERIAL_COMPAT_FALLBACK",
                    compiled.cost.warning_fa.clone(),
                    compiled.cost.warning_en.clone(),
                    Some(node.id.clone()),
                ));
            }
        }
    }

    // Root node must be emitted first; then environment + HUD children.
    t.add_node("name=\"Main\" type=\"Node3D\"", &[]);
    let hud_script_id = ext_script_ids
        .get("scripts/hud.gd")
        .cloned()
        .unwrap_or_else(|| "script_hud".into());
    let has_dawn_hook = project.behaviors.iter().any(|b| {
        b.card_kind == "day_night_hook"
            && b.params.get("event").and_then(|v| v.as_str()) == Some("dawn")
    });
    let has_dusk_hook = project.behaviors.iter().any(|b| {
        b.card_kind == "day_night_hook"
            && b.params.get("event").and_then(|v| v.as_str()) == Some("dusk")
    });
    let _ = emit_environment(
        &mut t,
        &scene.environment,
        &hud_script_id,
        env_extended,
        project.settings.preset,
        (has_dawn_hook, has_dusk_hook),
    );

    // Node names: unique among siblings.
    let mut children_of: BTreeMap<Option<String>, Vec<String>> = BTreeMap::new();
    for node in &scene.nodes {
        let parent = node.parent_id.clone().filter(|pid| plans.contains_key(pid));
        children_of.entry(parent).or_default().push(node.id.clone());
    }
    for list in children_of.values_mut() {
        list.sort();
    }
    let mut used_names: BTreeMap<Option<String>, BTreeSet<String>> = BTreeMap::new();
    let mut node_names: BTreeMap<String, String> = BTreeMap::new();
    let mut node_paths: BTreeMap<String, String> = BTreeMap::new();
    let mut mapping_nodes: Vec<NodeMapping> = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn emit_children(
        t: &mut Tscn,
        scene: &Scene,
        parent_key: Option<String>,
        parent_path: &str,
        children_of: &BTreeMap<Option<String>, Vec<String>>,
        plans: &BTreeMap<String, NodePlan>,
        used_names: &mut BTreeMap<Option<String>, BTreeSet<String>>,
        node_names: &mut BTreeMap<String, String>,
        node_paths: &mut BTreeMap<String, String>,
        mapping_nodes: &mut Vec<NodeMapping>,
        ext_script_ids: &BTreeMap<&'static str, String>,
        ext_asset_ids: &BTreeMap<String, String>,
        assets: &BTreeMap<String, GeneratedAsset>,
        warnings: &mut Vec<CodegenWarning>,
        env_extended: bool,
        preset: Preset,
        project: &Project,
        used_shader_ids: &BTreeMap<String, String>,
    ) {
        let Some(ids) = children_of.get(&parent_key) else {
            return;
        };
        for id in ids {
            let plan = &plans[id];
            let node = plan.node;
            let base = base_node_name(node);
            let names = used_names.entry(parent_key.clone()).or_default();
            let mut candidate = base.clone();
            let mut suffix = 2;
            while names.contains(&candidate) {
                candidate = format!("{base}_{suffix}");
                suffix += 1;
            }
            names.insert(candidate.clone());
            node_names.insert(id.clone(), candidate.clone());
            let path = if parent_path == "." {
                candidate.clone()
            } else {
                format!("{parent_path}/{candidate}")
            };
            node_paths.insert(id.clone(), path.clone());

            let mut props: Vec<(String, String)> = Vec::new();
            let spatial = !matches!(plan.godot_type, "AudioStreamPlayer");
            if spatial {
                let transform = if plan.godot_type == "DirectionalLight3D" {
                    let dir = if env_extended {
                        env_sun_dir(&scene.environment)
                    } else {
                        node.components
                            .iter()
                            .find_map(|c| match c {
                                Component::Light { direction, .. } => Some(*direction),
                                _ => None,
                            })
                            .unwrap_or(env_sun_dir(&scene.environment))
                    };
                    Transform {
                        position: node.transform.position,
                        rotation_euler_deg: dir,
                        scale: [1.0, 1.0, 1.0],
                    }
                } else {
                    node.transform
                };
                if !is_identity_transform(&transform) {
                    props.push(("transform".into(), transform_expr(&transform)));
                }
            }
            if !node.visible
                || node
                    .tags
                    .iter()
                    .any(|t| t == "proc_instance" || t.starts_with("instanced:"))
            {
                props.push(("visible".into(), "false".into()));
            }
            if let Some(role) = plan.script {
                if let Some(sid) = ext_script_ids.get(role.rel_path()) {
                    props.push(("script".into(), format!("ExtResource(\"{sid}\")")));
                }
            }
            if plan.godot_type == "Area3D"
                || plan.godot_type == "StaticBody3D"
                || plan.godot_type == "RigidBody3D"
                || plan.godot_type == "AnimatableBody3D"
                || plan.godot_type == "CharacterBody3D"
            {
                props.push(("collision_layer".into(), plan.layer.to_string()));
                props.push(("collision_mask".into(), plan.mask.to_string()));
            }
            if plan.godot_type == "AudioStreamPlayer" {
                if let Some(Component::Audio {
                    asset_id: Some(asset_id),
                    autoplay,
                    volume_db,
                    ..
                }) = node
                    .components
                    .iter()
                    .find(|c| matches!(c, Component::Audio { .. }))
                {
                    if let Some(ext_id) = ext_asset_ids.get(asset_id) {
                        props.push(("stream".into(), format!("ExtResource(\"{ext_id}\")")));
                    }
                    props.push(("autoplay".into(), autoplay.to_string()));
                    props.push(("volume_db".into(), fmt_num(*volume_db)));
                }
            }
            for (k, v) in &plan.props {
                if k == "asset_id" {
                    continue;
                }
                // Avoid duplicating autoplay/volume_db inserted above.
                if plan.godot_type == "AudioStreamPlayer" && (k == "autoplay" || k == "volume_db") {
                    continue;
                }
                let mut val = v.clone();
                if k == "light_energy" && plan.godot_type == "DirectionalLight3D" && env_extended {
                    val = fmt_num(
                        scene.environment.sun_energy.max(0.0)
                            * ir::lighting::energy_scale(scene.environment.time_of_day),
                    );
                }
                if k == "shadow_enabled" && preset == Preset::Weak {
                    val = "false".into();
                }
                props.push((k.clone(), val));
            }
            if plan.godot_type == "DirectionalLight3D" && env_extended {
                props.retain(|(k, _)| k != "shadow_enabled");
                props.push((
                    "shadow_enabled".into(),
                    if preset == Preset::Weak {
                        "false".into()
                    } else if scene.environment.time_of_day >= 6.0
                        && scene.environment.time_of_day < 18.0
                    {
                        "true".into()
                    } else {
                        "false".into()
                    },
                ));
            }
            if plan.godot_type == "RigidBody3D" {
                if let Some((_, _, friction, _, _)) = node.components.iter().find_map(|c| match c {
                    Component::RigidBody {
                        mass,
                        friction,
                        gravity_scale,
                        moving,
                        body_type,
                    } => Some((body_type, *mass, *friction, *gravity_scale, moving)),
                    _ => None,
                }) {
                    let pm = t.add_sub(
                        "PhysicsMaterial",
                        "PhysicsMaterial",
                        &[format!("friction = {}", fmt_num(friction.clamp(0.0, 1.0)))],
                    );
                    props.push((
                        "physics_material_override".into(),
                        format!("SubResource(\"{pm}\")"),
                    ));
                }
            }

            // Mesh at root for plain MeshInstance3D, or as child for bodies/areas.
            let mesh_comp = node.components.iter().find_map(|c| match c {
                Component::Mesh { shape } => Some(shape),
                _ => None,
            });
            let mat_comp = node
                .components
                .iter()
                .find(|c| matches!(c, Component::Material { .. }));
            let mut root_mesh_id: Option<String> = None;
            if plan.godot_type == "MeshInstance3D" {
                if let Some(shape) = mesh_comp {
                    let mesh_id = make_mesh_resource(t, shape);
                    props.push(("mesh".into(), format!("SubResource(\"{mesh_id}\")")));
                    if let Some(mat) = mat_comp {
                        let mat_id = make_material_resource(
                            t,
                            mat,
                            node.components
                                .iter()
                                .find(|c| matches!(c, Component::MaterialExt { .. })),
                            assets,
                            ext_asset_ids,
                            warnings,
                            id,
                            project,
                            used_shader_ids,
                        );
                        props.push((
                            "material_override".into(),
                            format!("SubResource(\"{mat_id}\")"),
                        ));
                    }
                    root_mesh_id = Some(mesh_id);
                }
            }
            let _ = &root_mesh_id;

            // Collider on root body/area or child shape.
            let collider_comp = node.components.iter().find_map(|c| match c {
                Component::Collider {
                    shape,
                    size,
                    radius,
                    height,
                    trigger,
                    layer,
                } => Some((
                    shape.clone(),
                    *size,
                    *radius,
                    *height,
                    *trigger,
                    layer.clone(),
                )),
                _ => None,
            });

            // LightExt: light layer mask (cookie/gobo is an IR stub documented in LIGHTING.md).
            if plan.godot_type.contains("Light3D") {
                if let Some(Component::LightExt { light_layer, .. }) = node
                    .components
                    .iter()
                    .find(|c| matches!(c, Component::LightExt { .. }))
                {
                    let mask: u32 = 1u32 << light_layer.saturating_sub(1).min(19);
                    if let Some((_, v)) = props.iter_mut().find(|(k, _)| k == "light_cull_mask") {
                        *v = mask.to_string();
                    } else {
                        props.push(("light_cull_mask".into(), mask.to_string()));
                    }
                }
            }
            t.add_node(
                &format!(
                    "name=\"{}\" type=\"{}\" parent=\"{}\"",
                    escape_gd(&candidate),
                    plan.godot_type,
                    escape_gd(parent_path)
                ),
                &props,
            );

            // Built-in child nodes.
            if plan.godot_type != "MeshInstance3D" {
                if let Some(shape) = mesh_comp.filter(|_| !plan.skip_mesh) {
                    let mesh_id = make_mesh_resource(t, shape);
                    let child_name = "MeshShape";
                    let mut child_props =
                        vec![("mesh".to_string(), format!("SubResource(\"{mesh_id}\")"))];
                    if let Some(mat) = mat_comp {
                        let mat_id = make_material_resource(
                            t,
                            mat,
                            node.components
                                .iter()
                                .find(|c| matches!(c, Component::MaterialExt { .. })),
                            assets,
                            ext_asset_ids,
                            warnings,
                            id,
                            project,
                            used_shader_ids,
                        );
                        child_props.push((
                            "material_override".into(),
                            format!("SubResource(\"{mat_id}\")"),
                        ));
                    }
                    t.add_node(
                        &format!(
                            "name=\"{child_name}\" type=\"MeshInstance3D\" parent=\"{}\"",
                            escape_gd(&path)
                        ),
                        &child_props,
                    );
                }
            }
            if let Some(asset_id) = &plan.model_asset_id {
                if let Some(ext_id) = ext_asset_ids.get(asset_id) {
                    let mut mprops: Vec<(String, String)> = Vec::new();
                    let scale = plan.model_scale.clamp(0.0001, 100000.0);
                    if (scale - 1.0).abs() > 1e-9 || plan.model_facing_deg.abs() > 1e-9 {
                        let t = Transform {
                            position: [0.0, 0.0, 0.0],
                            rotation_euler_deg: [0.0, plan.model_facing_deg, 0.0],
                            scale: [scale, scale, scale],
                        };
                        mprops.push(("transform".into(), transform_expr(&t)));
                    }
                    t.add_node(
                        &format!(
                            "name=\"Model\" parent=\"{}\" instance=ExtResource(\"{}\")",
                            escape_gd(&path),
                            ext_id
                        ),
                        &mprops,
                    );
                } else {
                    warnings.push(CodegenWarning::new(
                        "CHARACTER_MODEL_MISSING",
                        format!("فایل مدل شخصیت «{asset_id}» در دسترس نیست؛ فقط کپسول برخورد کشیده شد."),
                        format!("The character model file \"{asset_id}\" is unavailable; only the collision capsule was emitted."),
                        Some(id.clone()),
                    ));
                }
            }
            if let Some((shape, size, radius, height, _trigger, _layer)) = collider_comp {
                if matches!(
                    plan.godot_type,
                    "CharacterBody3D"
                        | "StaticBody3D"
                        | "RigidBody3D"
                        | "AnimatableBody3D"
                        | "Area3D"
                ) {
                    let shape_id = make_shape_resource(t, &shape, size, radius, height);
                    t.add_node(
                        &format!(
                            "name=\"CollisionShape\" type=\"CollisionShape3D\" parent=\"{}\"",
                            escape_gd(&path)
                        ),
                        &[("shape".into(), format!("SubResource(\"{shape_id}\")"))],
                    );
                }
            }

            if preset == Preset::Weak
                && node
                    .components
                    .iter()
                    .any(|c| matches!(c, Component::Character { .. }))
            {
                let blob_mesh = t.add_sub(
                    "CylinderMesh",
                    "BlobMesh",
                    &[
                        "top_radius = 0.42".into(),
                        "bottom_radius = 0.42".into(),
                        "height = 0.02".into(),
                        "radial_segments = 16".into(),
                    ],
                );
                let blob_mat = t.add_sub(
                    "StandardMaterial3D",
                    "BlobMat",
                    &[
                        "albedo_color = Color(0, 0, 0, 0.45)".into(),
                        "shading_mode = 0".into(),
                        "transparency = 1".into(),
                    ],
                );
                t.add_node(
                    &format!(
                        "name=\"BlobShadow\" type=\"MeshInstance3D\" parent=\"{}\"",
                        escape_gd(&path)
                    ),
                    &[
                        (
                            "transform".into(),
                            transform_expr(&Transform::at(0.0, -0.8, 0.0)),
                        ),
                        ("mesh".into(), format!("SubResource(\"{blob_mesh}\")")),
                        (
                            "material_override".into(),
                            format!("SubResource(\"{blob_mat}\")"),
                        ),
                        ("cast_shadow".into(), "0".into()),
                    ],
                );
            }
            let mut behavior_kinds = plan.behaviors.clone();
            behavior_kinds.sort();
            mapping_nodes.push(NodeMapping {
                entity_id: id.clone(),
                node_name: candidate.clone(),
                node_path: format!("Main/{path}"),
                godot_type: plan.godot_type.to_string(),
                script: plan.script.map(|r| format!("res://{}", r.rel_path())),
                behaviors: behavior_kinds,
            });

            let next_parent_key = Some(id.clone());
            emit_children(
                t,
                scene,
                next_parent_key,
                &path,
                children_of,
                plans,
                used_names,
                node_names,
                node_paths,
                mapping_nodes,
                ext_script_ids,
                ext_asset_ids,
                assets,
                warnings,
                env_extended,
                preset,
                project,
                used_shader_ids,
            );
        }
    }

    let terrain_mapping = scene.terrain.as_ref().and_then(|terrain| {
        emit_terrain_node(&mut t, project, scene, terrain, assets, &mut warnings)
    });

    emit_children(
        &mut t,
        scene,
        None,
        ".",
        &children_of,
        &plans,
        &mut used_names,
        &mut node_names,
        &mut node_paths,
        &mut mapping_nodes,
        &ext_script_ids,
        &ext_asset_ids,
        assets,
        &mut warnings,
        env_extended,
        project.settings.preset,
        project,
        &used_shader_ids,
    );

    // Deduplicate identical warnings (e.g. missing asset reported per material).
    let mut seen = BTreeSet::new();
    warnings.retain(|w| seen.insert((w.code.clone(), w.message_en.clone(), w.entity_id.clone())));
    mapping_nodes.sort_by(|a, b| a.entity_id.cmp(&b.entity_id));

    SceneBuild {
        tscn: t.finish(),
        mapping: SceneMapping {
            scene_id: scene.id.clone(),
            file: scene_file.to_string(),
            root: "Main".into(),
            nodes: mapping_nodes,
            terrain: terrain_mapping,
        },
        warnings,
    }
}

fn env_sun_dir(env: &Environment) -> [f64; 3] {
    env.sun_direction_deg
}

pub fn sanitize_scene_filename(scene_id: &str) -> String {
    let clean: String = scene_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if clean.is_empty() {
        "scene".into()
    } else {
        format!("scene_{clean}.tscn")
    }
}

pub fn _unused_kind_name(kind: NodeKind) -> &'static str {
    node_kind_name(kind)
}
