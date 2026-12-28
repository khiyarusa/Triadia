//! Stage 21 character import, rig profiles, creator-lite procedural characters
//! and pre-Play character validation. All mutations happen through Command Bus
//! commands in `command-bus`; helpers here are pure and deterministic.

use crate::types::{
    budget_for, estimate_triangles, Component, MeshShape, Node, NodeKind, PrefabDef,
    PrefabOverride, Preset, Project, Transform,
};
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const CHARACTER_KINDS: [&str; 2] = ["procedural", "imported"];
pub const OUTFIT_STYLES: [&str; 3] = ["adventurer", "guard", "casual"];
pub const EXPRESSION_KINDS: [&str; 6] = ["neutral", "happy", "sad", "angry", "surprised", "scared"];
pub const CHARACTER_PRESET_IDS: [&str; 3] = ["hero", "enemy", "npc"];

fn default_true() -> bool {
    true
}
fn default_one() -> f64 {
    1.0
}
fn default_expression() -> String {
    "neutral".into()
}
fn default_character_colors() -> CharacterColors {
    CharacterColors::default()
}
fn default_proportions() -> CharacterProportions {
    CharacterProportions::default()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterColors {
    #[serde(default = "default_skin_color")]
    pub skin: String,
    #[serde(default = "default_primary_color")]
    pub primary: String,
    #[serde(default = "default_secondary_color")]
    pub secondary: String,
    #[serde(default = "default_accent_color")]
    pub accent: String,
    #[serde(default = "default_hair_color")]
    pub hair: String,
    #[serde(default = "default_eye_color")]
    pub eye: String,
}

fn default_skin_color() -> String {
    "#e0ac69".into()
}
fn default_primary_color() -> String {
    "#2f6f8f".into()
}
fn default_secondary_color() -> String {
    "#37474f".into()
}
fn default_accent_color() -> String {
    "#f2b134".into()
}
fn default_hair_color() -> String {
    "#3b2a20".into()
}
fn default_eye_color() -> String {
    "#1c1c1c".into()
}

impl Default for CharacterColors {
    fn default() -> Self {
        Self {
            skin: default_skin_color(),
            primary: default_primary_color(),
            secondary: default_secondary_color(),
            accent: default_accent_color(),
            hair: default_hair_color(),
            eye: default_eye_color(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterProportions {
    #[serde(default = "default_height")]
    pub height_m: f64,
    #[serde(default = "default_shoulders")]
    pub shoulder_width_m: f64,
    #[serde(default = "default_one")]
    pub torso_scale: f64,
    #[serde(default = "default_one")]
    pub head_scale: f64,
    #[serde(default = "default_one")]
    pub arm_length: f64,
    #[serde(default = "default_one")]
    pub leg_length: f64,
    #[serde(default)]
    pub belly: f64,
}

fn default_height() -> f64 {
    1.8
}
fn default_shoulders() -> f64 {
    0.42
}

impl Default for CharacterProportions {
    fn default() -> Self {
        Self {
            height_m: 1.8,
            shoulder_width_m: 0.42,
            torso_scale: 1.0,
            head_scale: 1.0,
            arm_length: 1.0,
            leg_length: 1.0,
            belly: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterCapsule {
    #[serde(default = "default_capsule_radius")]
    pub radius: f64,
    #[serde(default = "default_height")]
    pub height: f64,
    #[serde(default = "default_camera_height")]
    pub camera_height: f64,
    #[serde(default = "default_foot_offset")]
    pub foot_offset: f64,
}

fn default_capsule_radius() -> f64 {
    0.25
}
fn default_camera_height() -> f64 {
    1.48
}
fn default_foot_offset() -> f64 {
    0.02
}

impl Default for CharacterCapsule {
    fn default() -> Self {
        fit_capsule(1.8, 0.42)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterMeasurements {
    #[serde(default = "default_height")]
    pub height_m: f64,
    #[serde(default)]
    pub triangles: u64,
    #[serde(default)]
    pub bones: u32,
    #[serde(default = "default_true")]
    pub weights_normalized: bool,
    #[serde(default)]
    pub facing_deg: f64,
    #[serde(default = "default_one")]
    pub scale_factor: f64,
    #[serde(default)]
    pub test_animation: bool,
    #[serde(default)]
    pub weighted_vertices: u64,
}

impl Default for CharacterMeasurements {
    fn default() -> Self {
        Self {
            height_m: 1.8,
            triangles: 0,
            bones: 0,
            weights_normalized: true,
            facing_deg: 0.0,
            scale_factor: 1.0,
            test_animation: false,
            weighted_vertices: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterDef {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub node_id: String,
    /// procedural | imported
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_preset_id")]
    pub preset: String,
    #[serde(default = "default_colorway")]
    pub colorway: String,
    #[serde(default = "default_outfit_style")]
    pub outfit_style: String,
    #[serde(default = "default_outfit_style")]
    pub outfit_prefab_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rig_profile_id: String,
    #[serde(default = "default_proportions")]
    pub proportions: CharacterProportions,
    #[serde(default = "default_character_colors")]
    pub colors: CharacterColors,
    #[serde(default)]
    pub capsule: CharacterCapsule,
    #[serde(default = "default_expression")]
    pub expression: String,
    #[serde(default)]
    pub measurements: CharacterMeasurements,
}

fn default_kind() -> String {
    "procedural".into()
}
fn default_preset_id() -> String {
    "hero".into()
}
fn default_colorway() -> String {
    "classic".into()
}
fn default_outfit_style() -> String {
    "adventurer".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterRigProfile {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_asset_id: Option<String>,
    #[serde(default)]
    pub bone_map: BTreeMap<String, String>,
    #[serde(default = "default_height")]
    pub height_m: f64,
    #[serde(default)]
    pub bone_count: u32,
    #[serde(default)]
    pub triangles: u64,
    #[serde(default = "default_true")]
    pub weights_normalized: bool,
    #[serde(default)]
    pub facing_deg: f64,
    #[serde(default = "default_one")]
    pub scale_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CharacterConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<CharacterDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rig_profiles: Vec<CharacterRigProfile>,
}

impl CharacterConfig {
    pub fn is_default(&self) -> bool {
        self.characters.is_empty() && self.rig_profiles.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }
    pub fn character(&self, id: &str) -> Option<&CharacterDef> {
        self.characters.iter().find(|c| c.id == id)
    }
    pub fn by_node(&self, node_id: &str) -> Option<&CharacterDef> {
        self.characters.iter().find(|c| c.node_id == node_id)
    }
    pub fn rig_profile(&self, id: &str) -> Option<&CharacterRigProfile> {
        self.rig_profiles.iter().find(|p| p.id == id)
    }
}

pub fn fit_capsule(height_m: f64, shoulder_width_m: f64) -> CharacterCapsule {
    let h = height_m.clamp(0.4, 4.0);
    let r = (shoulder_width_m * 0.6)
        .clamp(0.18, 0.6)
        .min((h * 0.5 - 0.01).max(0.12));
    CharacterCapsule {
        radius: r,
        height: h,
        camera_height: (h * 0.82).clamp(0.6, 4.5),
        foot_offset: 0.02,
    }
}

pub fn character_bone_budget(preset: Preset) -> u32 {
    match preset {
        Preset::Weak => 32,
        Preset::Balanced => 64,
        Preset::Ultra => 128,
    }
}

pub fn character_triangle_budget(preset: Preset) -> u32 {
    match preset {
        Preset::Weak => 6_000,
        Preset::Balanced => 12_000,
        Preset::Ultra => 25_000,
    }
}

pub fn budget_report(project: &Project) -> Value {
    let preset = project.settings.preset;
    let max_bones = character_bone_budget(preset);
    let max_triangles = character_triangle_budget(preset);
    let mut rows = Vec::new();
    let mut total_triangles = 0u64;
    let mut total_bones = 0u32;
    let mut over = 0u32;
    for c in &project.characters.characters {
        let bone_over = c.measurements.bones > max_bones;
        let tri_over = c.measurements.triangles > max_triangles as u64;
        if bone_over || tri_over {
            over += 1;
        }
        total_triangles += c.measurements.triangles;
        total_bones += c.measurements.bones;
        rows.push(serde_json::json!({
            "id": c.id,
            "nameFa": c.name_fa,
            "nameEn": c.name_en,
            "nodeId": c.node_id,
            "kind": c.kind,
            "preset": c.preset,
            "bones": c.measurements.bones,
            "maxBones": max_bones,
            "triangles": c.measurements.triangles,
            "maxTriangles": max_triangles,
            "weightsNormalized": c.measurements.weights_normalized,
            "overBudget": bone_over || tri_over,
            "boneOver": bone_over,
            "triangleOver": tri_over,
        }));
    }
    serde_json::json!({
        "preset": crate::validate::preset_name_en(preset),
        "presetFa": crate::validate::preset_name_fa(preset),
        "maxBonesPerCharacter": max_bones,
        "maxTrianglesPerCharacter": max_triangles,
        "maxAnimatedCharacters": budget_for(preset).max_animated_characters,
        "characters": rows,
        "totals": { "characters": project.characters.characters.len(), "bones": total_bones, "triangles": total_triangles },
        "overBudgetCount": over,
    })
}

pub fn is_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 7 || b.len() == 4) && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn material(color: &str, roughness: f64) -> Component {
    Component::Material {
        color: color.into(),
        roughness,
        metalness: 0.05,
        emissive: "#000000".into(),
        emissive_strength: 0.0,
        texture_asset_id: None,
        transparency: 0.0,
        uv_scale: 1.0,
    }
}

fn part(
    id: &str,
    name: &str,
    shape: MeshShape,
    position: [f64; 3],
    color: &str,
    roughness: f64,
) -> Node {
    Node {
        id: id.into(),
        parent_id: None,
        name: name.into(),
        transform: Transform {
            position,
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Mesh,
        components: vec![Component::Mesh { shape }, material(color, roughness)],
        visible: true,
        locked: false,
        tags: vec!["character-part".into()],
    }
}

fn maple_style_color(style: &str) -> (&'static str, &'static str, &'static str) {
    match style {
        "guard" => ("#4a5d6e", "#263238", "#b0bec5"),
        "casual" => ("#8d6e63", "#4e342e", "#ffb74d"),
        _ => ("#2f6f8f", "#37474f", "#f2b134"),
    }
}

/// Generic built-in outfit prefab (one per style). Parts are real IR nodes;
/// per-character colours are stored as prefab instance overrides.
pub fn outfit_prefab(style: &str) -> Option<PrefabDef> {
    if !OUTFIT_STYLES.contains(&style) {
        return None;
    }
    let (primary, secondary, accent) = maple_style_color(style);
    let mut nodes = vec![
        part(
            "torso",
            "Torso",
            MeshShape::Box {
                size: [0.38, 0.52, 0.24],
            },
            [0.0, 0.18, 0.0],
            primary,
            0.78,
        ),
        part(
            "belt",
            "Belt",
            MeshShape::Box {
                size: [0.4, 0.07, 0.26],
            },
            [0.0, -0.12, 0.0],
            accent,
            0.55,
        ),
        part(
            "sleeve_l",
            "Sleeve L",
            MeshShape::Box {
                size: [0.12, 0.46, 0.14],
            },
            [-0.28, 0.16, 0.0],
            secondary,
            0.72,
        ),
        part(
            "sleeve_r",
            "Sleeve R",
            MeshShape::Box {
                size: [0.12, 0.46, 0.14],
            },
            [0.28, 0.16, 0.0],
            secondary,
            0.72,
        ),
        part(
            "leg_l",
            "Leg L",
            MeshShape::Box {
                size: [0.15, 0.62, 0.17],
            },
            [-0.11, -0.46, 0.0],
            secondary,
            0.8,
        ),
        part(
            "leg_r",
            "Leg R",
            MeshShape::Box {
                size: [0.15, 0.62, 0.17],
            },
            [0.11, -0.46, 0.0],
            secondary,
            0.8,
        ),
        part(
            "boot_l",
            "Boot L",
            MeshShape::Box {
                size: [0.16, 0.14, 0.26],
            },
            [-0.11, -0.8, -0.03],
            accent,
            0.6,
        ),
        part(
            "boot_r",
            "Boot R",
            MeshShape::Box {
                size: [0.16, 0.14, 0.26],
            },
            [0.11, -0.8, -0.03],
            accent,
            0.6,
        ),
        part(
            "head",
            "Head",
            MeshShape::Sphere { radius: 0.19 },
            [0.0, 0.68, 0.0],
            "#e0ac69",
            0.65,
        ),
        part(
            "hair",
            "Hair",
            MeshShape::Sphere { radius: 0.195 },
            [0.0, 0.74, 0.03],
            "#3b2a20",
            0.85,
        ),
        part(
            "eye_l",
            "Eye L",
            MeshShape::Sphere { radius: 0.032 },
            [-0.07, 0.7, -0.17],
            "#1c1c1c",
            0.3,
        ),
        part(
            "eye_r",
            "Eye R",
            MeshShape::Sphere { radius: 0.032 },
            [0.07, 0.7, -0.17],
            "#1c1c1c",
            0.3,
        ),
    ];
    let accessory = match style {
        "guard" => part(
            "accessory",
            "Shoulder guard",
            MeshShape::Box {
                size: [0.2, 0.12, 0.26],
            },
            [-0.3, 0.38, 0.0],
            accent,
            0.5,
        ),
        "casual" => part(
            "accessory",
            "Satchel",
            MeshShape::Box {
                size: [0.18, 0.2, 0.12],
            },
            [0.26, -0.08, 0.05],
            accent,
            0.7,
        ),
        _ => part(
            "accessory",
            "Scarf",
            MeshShape::Box {
                size: [0.3, 0.1, 0.22],
            },
            [0.0, 0.44, 0.0],
            accent,
            0.7,
        ),
    };
    nodes.push(accessory);
    let (fa, en) = match style {
        "guard" => ("لباس نگهبان", "Guard outfit"),
        "casual" => ("لباس روزمره", "Casual outfit"),
        _ => ("لباس ماجراجو", "Adventurer outfit"),
    };
    Some(PrefabDef {
        id: format!("outfit-{style}"),
        name_fa: fa.into(),
        name_en: en.into(),
        nodes,
    })
}

pub fn builtin_outfit_prefabs() -> Vec<PrefabDef> {
    OUTFIT_STYLES
        .iter()
        .filter_map(|s| outfit_prefab(s))
        .collect()
}

/// Insert the built-in outfit prefabs that are not yet in the project.
/// Returns the ids that were added.
pub fn ensure_outfit_prefabs(project: &mut Project) -> Vec<String> {
    let mut added = Vec::new();
    for prefab in builtin_outfit_prefabs() {
        if !project.prefabs.iter().any(|p| p.id == prefab.id) {
            added.push(prefab.id.clone());
            project.prefabs.push(prefab);
        }
    }
    added
}

pub fn outfit_overrides(def: &CharacterDef) -> Vec<PrefabOverride> {
    let c = &def.colors;
    let mut out = Vec::new();
    let mut push = |node_id: &str, field: &str, value: String| {
        out.push(PrefabOverride {
            node_id: node_id.into(),
            field: field.into(),
            value: Value::String(value),
        });
    };
    push("torso", "material.color", c.primary.clone());
    push("belt", "material.color", c.accent.clone());
    push("sleeve_l", "material.color", c.secondary.clone());
    push("sleeve_r", "material.color", c.secondary.clone());
    push("leg_l", "material.color", c.secondary.clone());
    push("leg_r", "material.color", c.secondary.clone());
    push("boot_l", "material.color", c.accent.clone());
    push("boot_r", "material.color", c.accent.clone());
    push("head", "material.color", c.skin.clone());
    push("hair", "material.color", c.hair.clone());
    push("eye_l", "material.color", c.eye.clone());
    push("eye_r", "material.color", c.eye.clone());
    push("accessory", "material.color", c.accent.clone());
    out
}

pub fn outfit_instance_node(def: &CharacterDef) -> Node {
    let width_scale = (def.proportions.shoulder_width_m / 0.42).clamp(0.5, 2.2);
    let height_scale = (def.proportions.height_m / 1.8).clamp(0.4, 2.5);
    Node {
        id: format!("{}-outfit", def.node_id),
        parent_id: Some(def.node_id.clone()),
        name: "Outfit".into(),
        transform: Transform {
            position: [0.0, 0.0, 0.0],
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [width_scale, height_scale, width_scale],
        },
        kind: NodeKind::Group,
        components: vec![Component::PrefabInstance {
            prefab_id: def.outfit_prefab_id.clone(),
            overrides: outfit_overrides(def),
        }],
        visible: true,
        locked: false,
        tags: vec!["outfit".into(), def.outfit_style.clone()],
    }
}

pub fn character_scene_node(def: &CharacterDef, position: [f64; 3]) -> Node {
    let is_enemy = def.preset == "enemy";
    Node {
        id: def.node_id.clone(),
        parent_id: None,
        name: if def.name_en.trim().is_empty() {
            def.name_fa.clone()
        } else {
            def.name_en.clone()
        },
        transform: Transform {
            position,
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Character,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: (def.capsule.radius * 0.78).max(0.12),
                    height: def.capsule.height.max(0.4),
                },
            },
            material(&def.colors.skin, 0.68),
            Component::Collider {
                shape: "capsule".into(),
                size: [
                    def.capsule.radius * 2.0,
                    def.capsule.height,
                    def.capsule.radius * 2.0,
                ],
                radius: def.capsule.radius,
                height: def.capsule.height,
                trigger: false,
                layer: if is_enemy {
                    "Enemy".into()
                } else {
                    "Player".into()
                },
            },
            Component::Character {
                speed: 4.5,
                run_speed: 7.0,
                accel: 18.0,
                jump_height: 1.6,
                gravity: 20.0,
                coyote_time: 0.12,
                jump_buffer: 0.12,
                step_offset: 0.35,
                slope_limit_deg: 45.0,
                camera_follow: true,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["character".into(), def.preset.clone(), def.kind.clone()],
    }
}

pub fn procedural_triangles(style: &str) -> u64 {
    let mut total = estimate_triangles(&MeshShape::Capsule {
        radius: 0.3,
        height: 1.8,
    }) as u64;
    if let Some(prefab) = outfit_prefab(style) {
        for node in prefab.nodes {
            for comp in node.components {
                if let Component::Mesh { shape } = comp {
                    total += estimate_triangles(&shape) as u64;
                }
            }
        }
    }
    total
}

pub fn colors_for_preset(preset: &str) -> CharacterColors {
    match preset {
        "enemy" => CharacterColors {
            skin: "#b98b6b".into(),
            primary: "#7b1f2b".into(),
            secondary: "#2b2b2f".into(),
            accent: "#d84315".into(),
            hair: "#1b1b1b".into(),
            eye: "#ffcc00".into(),
        },
        "npc" => CharacterColors {
            skin: "#d9a37a".into(),
            primary: "#6a8f5f".into(),
            secondary: "#5d4037".into(),
            accent: "#ffe082".into(),
            hair: "#5d4037".into(),
            eye: "#283593".into(),
        },
        _ => CharacterColors::default(),
    }
}

pub fn proportions_for_preset(preset: &str) -> CharacterProportions {
    match preset {
        "enemy" => CharacterProportions {
            height_m: 1.95,
            shoulder_width_m: 0.56,
            torso_scale: 1.12,
            head_scale: 0.92,
            arm_length: 1.08,
            leg_length: 1.02,
            belly: 0.05,
        },
        "npc" => CharacterProportions {
            height_m: 1.68,
            shoulder_width_m: 0.38,
            torso_scale: 0.96,
            head_scale: 1.04,
            arm_length: 0.95,
            leg_length: 0.98,
            belly: 0.0,
        },
        _ => CharacterProportions::default(),
    }
}

pub fn outfit_for_preset(preset: &str) -> &'static str {
    match preset {
        "enemy" => "guard",
        "npc" => "casual",
        _ => "adventurer",
    }
}

pub fn refit_procedural(def: &mut CharacterDef) {
    let p = &def.proportions;
    def.capsule = fit_capsule(p.height_m, p.shoulder_width_m);
    def.measurements.height_m = p.height_m;
    def.measurements.triangles = procedural_triangles(&def.outfit_style);
    def.measurements.bones = 0;
    def.measurements.weights_normalized = true;
    def.measurements.scale_factor = 1.0;
    def.measurements.facing_deg = 0.0;
    if def.outfit_prefab_id.trim().is_empty() {
        def.outfit_prefab_id = format!("outfit-{}", def.outfit_style);
    }
}

pub fn default_character(
    id: &str,
    node_id: &str,
    name_fa: &str,
    name_en: &str,
    preset_id: &str,
) -> CharacterDef {
    let preset = if CHARACTER_PRESET_IDS.contains(&preset_id) {
        preset_id
    } else {
        "hero"
    };
    let mut def = CharacterDef {
        id: id.into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        node_id: node_id.into(),
        kind: "procedural".into(),
        preset: preset.into(),
        colorway: "classic".into(),
        outfit_style: outfit_for_preset(preset).into(),
        outfit_prefab_id: format!("outfit-{}", outfit_for_preset(preset)),
        source_asset_id: None,
        rig_profile_id: String::new(),
        proportions: proportions_for_preset(preset),
        colors: colors_for_preset(preset),
        capsule: CharacterCapsule::default(),
        expression: default_expression(),
        measurements: CharacterMeasurements::default(),
    };
    def.measurements.test_animation = true;
    refit_procedural(&mut def);
    def
}

#[allow(clippy::too_many_arguments)]
pub fn rig_profile_from_retarget(
    id: &str,
    name_fa: &str,
    name_en: &str,
    bone_map: BTreeMap<String, String>,
    height_m: f64,
    bone_count: u32,
    triangles: u64,
    weights_normalized: bool,
    facing_deg: f64,
    scale_factor: f64,
) -> CharacterRigProfile {
    CharacterRigProfile {
        id: id.into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        source_asset_id: None,
        bone_map,
        height_m,
        bone_count,
        triangles,
        weights_normalized,
        facing_deg,
        scale_factor,
    }
}

pub fn builtin_rig_templates() -> Vec<CharacterRigProfile> {
    crate::anim::builtin_profiles()
        .into_iter()
        .map(|p| {
            let count = p.bone_map.len() as u32;
            rig_profile_from_retarget(
                &p.id, &p.name_fa, &p.name_en, p.bone_map, 1.8, count, 0, true, 0.0, 1.0,
            )
        })
        .collect()
}

pub fn character_library() -> Value {
    let mut preset_defs = Vec::new();
    for id in CHARACTER_PRESET_IDS {
        let def = default_character("template", "node", "", "", id);
        preset_defs.push(serde_json::json!({
            "id": id,
            "nameFa": match id { "hero" => "قهرمان", "enemy" => "دشمن", _ => "شخصیت غیربازیکن" },
            "nameEn": match id { "hero" => "Hero", "enemy" => "Enemy", _ => "NPC" },
            "def": def,
        }));
    }
    let outfits: Vec<Value> = OUTFIT_STYLES
        .iter()
        .map(|s| {
            let (fa, en) = match *s {
                "guard" => ("نگهبان", "Guard"),
                "casual" => ("روزمره", "Casual"),
                _ => ("ماجراجو", "Adventurer"),
            };
            serde_json::json!({
                "style": s,
                "prefabId": format!("outfit-{s}"),
                "nameFa": fa,
                "nameEn": en,
                "parts": outfit_prefab(s).map(|p| p.nodes.len()).unwrap_or(0),
            })
        })
        .collect();
    let budgets: Vec<Value> = [Preset::Weak, Preset::Balanced, Preset::Ultra]
        .iter()
        .map(|p| {
            serde_json::json!({
                "preset": crate::validate::preset_name_en(*p),
                "maxBones": character_bone_budget(*p),
                "maxTriangles": character_triangle_budget(*p),
                "maxAnimatedCharacters": budget_for(*p).max_animated_characters,
            })
        })
        .collect();
    let expressions: Vec<Value> = EXPRESSION_KINDS
        .iter()
        .map(|e| {
            serde_json::json!({
                "id": e,
                "nameFa": match *e {
                    "happy" => "شاد",
                    "sad" => "غمگین",
                    "angry" => "عصبانی",
                    "surprised" => "شگفت‌زده",
                    "scared" => "ترسیده",
                    _ => "معمولی",
                },
                "nameEn": match *e {
                    "happy" => "Happy",
                    "sad" => "Sad",
                    "angry" => "Angry",
                    "surprised" => "Surprised",
                    "scared" => "Scared",
                    _ => "Neutral",
                },
            })
        })
        .collect();
    serde_json::json!({
        "kinds": CHARACTER_KINDS,
        "outfitStyles": OUTFIT_STYLES,
        "expressions": expressions,
        "presets": preset_defs,
        "outfits": outfits,
        "budgets": budgets,
        "rigTemplates": builtin_rig_templates(),
        "faceStub": {
            "method": "expression state + generated set_expression marker (blendshape/texture swap lands in stage 24/35)",
            "expressions": EXPRESSION_KINDS,
        },
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RigCheckInput {
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub height_m: f64,
    #[serde(default)]
    pub bones: u32,
    #[serde(default)]
    pub triangles: u64,
    #[serde(default = "default_true")]
    pub weights_normalized: bool,
    #[serde(default)]
    pub animations: Vec<String>,
    #[serde(default)]
    pub morph_targets: u32,
    #[serde(default)]
    pub scale_factor: f64,
    #[serde(default)]
    pub facing_deg: f64,
    #[serde(default)]
    pub mapped_bones: usize,
    #[serde(default)]
    pub unit_guess: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RigCheckItem {
    pub id: String,
    pub ok: bool,
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RigCheckReport {
    pub ok: bool,
    pub checks: Vec<RigCheckItem>,
    pub fixes_fa: Vec<String>,
    pub fixes_en: Vec<String>,
    pub capsule: CharacterCapsule,
    pub suggested_scale: f64,
    pub suggested_facing_deg: f64,
    pub max_bones: u32,
    pub max_triangles: u32,
}

pub fn rig_check(preset: Preset, input: &RigCheckInput) -> RigCheckReport {
    let max_bones = character_bone_budget(preset);
    let max_triangles = character_triangle_budget(preset);
    let mut checks = Vec::new();
    let mut fixes_fa = Vec::new();
    let mut fixes_en = Vec::new();
    let mut push = |id: &str, ok: bool, severity: &str, fa: String, en: String| {
        if !ok && severity == "error" {
            fixes_fa.push(fa.clone());
            fixes_en.push(en.clone());
        }
        checks.push(RigCheckItem {
            id: id.into(),
            ok,
            severity: severity.into(),
            message_fa: fa,
            message_en: en,
        });
    };
    let height = if input.height_m.is_finite() && input.height_m > 0.0 {
        input.height_m
    } else {
        1.8
    };
    let suggestion = if input.unit_guess == "centimetres" || height > 100.0 {
        0.01
    } else if input.unit_guess == "tiny" || height < 0.01 {
        100.0
    } else {
        1.0
    };
    let scale_ok = input.scale_factor > 0.0
        && (input.scale_factor - suggestion).abs() <= suggestion.max(0.0001) * 0.5;
    push(
        "scale",
        scale_ok,
        if scale_ok { "ok" } else { "error" },
        if scale_ok {
            format!(
                "مقیاس {:.3} به متر می‌خوره (قد {:.2} متر).",
                input.scale_factor,
                height * input.scale_factor
            )
        } else {
            format!(
                "مقیاس {:.3} با اندازهٔ مدل نمی‌خونه؛ پیشنهاد {:.3} برای رسیدن به متر.",
                input.scale_factor, suggestion
            )
        },
        if scale_ok {
            format!(
                "Scale {:.3} fits metres (height {:.2} m).",
                input.scale_factor,
                height * input.scale_factor
            )
        } else {
            format!(
                "Scale {:.3} does not fit the model size; use {:.3} to reach metres.",
                input.scale_factor, suggestion
            )
        },
    );
    let facing_ok = [0.0, 90.0, 180.0, 270.0, -90.0].contains(&input.facing_deg);
    let suggested_facing = if facing_ok { input.facing_deg } else { 0.0 };
    push(
        "facing",
        facing_ok,
        if facing_ok { "ok" } else { "error" },
        if facing_ok {
            format!("جهت مدل {:.0} درجه ثبت شد.", input.facing_deg)
        } else {
            format!(
                "جهت {:.0} درجه با محورهای اصلی نمی‌خونه؛ پیشنهاد ۰ یا ۹۰ یا ۱۸۰ یا ۲۷۰.",
                input.facing_deg
            )
        },
        if facing_ok {
            format!("Model facing {:.0}° recorded.", input.facing_deg)
        } else {
            format!(
                "Facing {:.0}° is not on a main axis; use 0, 90, 180 or 270.",
                input.facing_deg
            )
        },
    );
    let rig_ok = input.bones > 0;
    push(
        "skeleton",
        rig_ok,
        "error",
        if rig_ok {
            format!("اسکلت پیدا شد: {} استخوان.", input.bones)
        } else {
            "این مدل اسکلت (skin/bones) نداره؛ برای انیمیشن باید اسکلت اضافه کنی یا از ربات سادهٔ خودکار استفاده کنی.".into()
        },
        if rig_ok {
            format!("Skeleton found: {} bones.", input.bones)
        } else {
            "This model has no skeleton (skin/bones); add a rig or use the simple auto-rig helper."
                .into()
        },
    );
    let weights_ok = input.weights_normalized;
    push(
        "weights",
        weights_ok,
        "error",
        if weights_ok {
            "وزن‌های اسکینینگ نرمال‌اند (جمع هر رأس ۱).".into()
        } else {
            "وزن‌های اسکینینگ نرمال نیستن؛ قبل از استفاده وزن‌ها رو در برنامهٔ مدل‌سازی نرمال کن."
                .into()
        },
        if weights_ok {
            "Skinning weights are normalized (each vertex sums to 1).".into()
        } else {
            "Skinning weights are not normalized; normalize weights in a modelling tool before use."
                .into()
        },
    );
    let bones_ok = input.bones <= max_bones;
    push(
        "boneBudget",
        bones_ok,
        "warning",
        if bones_ok {
            format!(
                "{} استخوان در سقف حالت {} ({} تاست).",
                input.bones,
                crate::validate::preset_name_fa(preset),
                max_bones
            )
        } else {
            format!(
                "این ریگ {} استخوان داره ولی سقف حالت {} {} تاست؛ تعداد استخوان‌ها رو کم کن.",
                input.bones,
                crate::validate::preset_name_fa(preset),
                max_bones
            )
        },
        if bones_ok {
            format!(
                "{} bones within the {} budget ({}).",
                input.bones,
                crate::validate::preset_name_en(preset),
                max_bones
            )
        } else {
            format!(
                "This rig has {} bones but the {} budget is {}; reduce the bone count.",
                input.bones,
                crate::validate::preset_name_en(preset),
                max_bones
            )
        },
    );
    let tri_ok = input.triangles <= max_triangles as u64;
    push(
        "triangleBudget",
        tri_ok,
        "warning",
        if tri_ok {
            format!(
                "{} مثلث در سقف شخصیت حالت {} ({} تاست).",
                input.triangles,
                crate::validate::preset_name_fa(preset),
                max_triangles
            )
        } else {
            format!(
                "این مدل {} مثلث داره ولی سقف شخصیت حالت {} {} تاست؛ مش رو ساده‌تر کن.",
                input.triangles,
                crate::validate::preset_name_fa(preset),
                max_triangles
            )
        },
        if tri_ok {
            format!(
                "{} triangles within the {} character budget ({}).",
                input.triangles,
                crate::validate::preset_name_en(preset),
                max_triangles
            )
        } else {
            format!(
                "This model has {} triangles but the {} character budget is {}; simplify the mesh.",
                input.triangles,
                crate::validate::preset_name_en(preset),
                max_triangles
            )
        },
    );
    let anim_ok = !input.animations.is_empty();
    push(
        "clips",
        anim_ok,
        "warning",
        if anim_ok {
            format!(
                "{} انیمیشن داخل فایل هست: {}.",
                input.animations.len(),
                input.animations.join("، ")
            )
        } else {
            "داخل فایل انیمیشنی نبود؛ کلیپ‌های داخلی ایستاده/راه/دویدن یا کلیپ واردشده لازمه.".into()
        },
        if anim_ok {
            format!(
                "{} animations inside the file: {}.",
                input.animations.len(),
                input.animations.join(", ")
            )
        } else {
            "No animations inside the file; built-in idle/walk/run clips or an imported clip are needed.".into()
        },
    );
    let bones_mapped_ok = input.mapped_bones > 0;
    push(
        "boneMap",
        bones_mapped_ok,
        "warning",
        if bones_mapped_ok {
            format!(
                "{} استخوان در پروفایل نقشهٔ استخوان نقشه شده.",
                input.mapped_bones
            )
        } else {
            "هنوز پروفایل نقشهٔ استخوان انتخاب نشده؛ برای انتقال انیمیشن یک نقشه بساز یا پروفایل آماده رو انتخاب کن.".into()
        },
        if bones_mapped_ok {
            format!(
                "{} bones are mapped in the retarget/rig profile.",
                input.mapped_bones
            )
        } else {
            "No bone-map profile selected yet; create a mapping or pick a ready profile to retarget animations.".into()
        },
    );
    let ok = checks.iter().all(|c| c.ok || c.severity == "warning");
    RigCheckReport {
        ok,
        checks,
        fixes_fa,
        fixes_en,
        capsule: fit_capsule(
            height * input.scale_factor,
            0.42 * input.scale_factor.min(4.0),
        ),
        suggested_scale: suggestion,
        suggested_facing_deg: suggested_facing,
        max_bones,
        max_triangles,
    }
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

pub fn validate_characters(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let cfg = &project.characters;
    if cfg.is_default() {
        return issues;
    }
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let asset_ids: BTreeSet<&str> = project.assets.iter().map(|a| a.id.as_str()).collect();
    let prefab_ids: BTreeSet<&str> = project.prefabs.iter().map(|p| p.id.as_str()).collect();
    let profile_ids: BTreeSet<&str> = cfg.rig_profiles.iter().map(|p| p.id.as_str()).collect();
    let mut def_ids = BTreeSet::new();
    let mut nodes_seen = BTreeSet::new();
    let bone_budget = character_bone_budget(project.settings.preset);
    let tri_budget = character_triangle_budget(project.settings.preset) as u64;
    for (i, c) in cfg.characters.iter().enumerate() {
        let path = format!("characters.characters[{i}]");
        if c.id.trim().is_empty() || !def_ids.insert(c.id.as_str()) {
            issues.push(v_issue(
                "CHAR_ID",
                IssueSeverity::Error,
                format!("{path}.id"),
                format!("شناسهٔ شخصیت «{}» خالی یا تکراریه.", c.id),
                format!("Character id \"{}\" is empty or duplicated.", c.id),
            ));
        }
        if c.name_fa.trim().is_empty() || c.name_en.trim().is_empty() {
            issues.push(v_issue(
                "CHAR_NAME",
                IssueSeverity::Error,
                format!("{path}.name"),
                "هر شخصیت باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Every character needs Persian and English names.".into(),
            ));
        }
        if !CHARACTER_KINDS.contains(&c.kind.as_str()) {
            issues.push(v_issue(
                "CHAR_KIND",
                IssueSeverity::Error,
                format!("{path}.kind"),
                format!("نوع شخصیت «{}» شناخته نشد.", c.kind),
                format!("Character kind \"{}\" is not recognised.", c.kind),
            ));
        }
        if c.node_id.trim().is_empty() || !node_ids.contains(c.node_id.as_str()) {
            issues.push(v_issue(
                "CHAR_NODE",
                IssueSeverity::Error,
                format!("{path}.nodeId"),
                format!("شخصیت «{}» به جسمی در صحنه وصل نیست.", c.id),
                format!(
                    "Character \"{}\" is not attached to an entity in the scene.",
                    c.id
                ),
            ));
        } else if !nodes_seen.insert(c.node_id.as_str()) {
            issues.push(v_issue(
                "CHAR_DUPLICATE_NODE",
                IssueSeverity::Error,
                format!("{path}.nodeId"),
                "برای یک جسم فقط یک شخصیت می‌شه تعریف کرد.".into(),
                "An entity can only have one character definition.".into(),
            ));
        }
        if c.kind == "imported" {
            match c.source_asset_id.as_deref() {
                Some(id) if asset_ids.contains(id) => {}
                _ => issues.push(v_issue(
                    "CHAR_SOURCE_ASSET",
                    IssueSeverity::Error,
                    format!("{path}.sourceAssetId"),
                    format!("شخصیت واردشده «{}» به دارایی مدل معتبر وصل نیست.", c.id),
                    format!(
                        "Imported character \"{}\" is not linked to a valid model asset.",
                        c.id
                    ),
                )),
            }
            if !c.measurements.weights_normalized {
                issues.push(v_issue(
                    "CHAR_WEIGHTS_UNNORMALIZED",
                    IssueSeverity::Error,
                    format!("{path}.measurements.weightsNormalized"),
                    "وزن‌های اسکینینگ این شخصیت نرمال نیستن؛ قبل از انیمیشن درستش کن.".into(),
                    "Skinning weights for this character are not normalized; fix them before animating.".into(),
                ));
            }
        }
        if !c.rig_profile_id.is_empty() && !profile_ids.contains(c.rig_profile_id.as_str()) {
            issues.push(v_issue(
                "CHAR_RIG_PROFILE",
                IssueSeverity::Error,
                format!("{path}.rigProfileId"),
                format!("پروفایل اسکلت «{}» برای شخصیت پیدا نشد.", c.rig_profile_id),
                format!(
                    "Rig profile \"{}\" for the character was not found.",
                    c.rig_profile_id
                ),
            ));
        }
        let cap = &c.capsule;
        if !cap.radius.is_finite()
            || !cap.height.is_finite()
            || !cap.camera_height.is_finite()
            || !cap.foot_offset.is_finite()
            || !(0.1..=1.2).contains(&cap.radius)
            || !(0.4..=4.0).contains(&cap.height)
            || cap.radius * 2.0 > cap.height + 1e-6
            || !(0.4..=5.0).contains(&cap.camera_height)
            || !(-0.5..=0.5).contains(&cap.foot_offset)
        {
            issues.push(v_issue(
                "CHAR_CAPSULE_RANGE",
                IssueSeverity::Error,
                format!("{path}.capsule"),
                format!("کپسول برخورد شخصیت «{}» معتبر نیست.", c.id),
                format!("Collision capsule of character \"{}\" is invalid.", c.id),
            ));
        }
        let p = &c.proportions;
        if !p.height_m.is_finite()
            || !(0.4..=4.0).contains(&p.height_m)
            || !p.shoulder_width_m.is_finite()
            || !(0.15..=1.5).contains(&p.shoulder_width_m)
            || !(0.4..=2.5).contains(&p.torso_scale)
            || !(0.4..=2.5).contains(&p.head_scale)
            || !(0.4..=2.5).contains(&p.arm_length)
            || !(0.4..=2.5).contains(&p.leg_length)
            || !(-0.5..=0.8).contains(&p.belly)
        {
            issues.push(v_issue(
                "CHAR_PROPORTIONS_RANGE",
                IssueSeverity::Error,
                format!("{path}.proportions"),
                format!("تناسب اندام شخصیت «{}» خارج از محدوده‌ست.", c.id),
                format!(
                    "Body proportions of character \"{}\" are out of range.",
                    c.id
                ),
            ));
        }
        for (field, color) in [
            ("skin", &c.colors.skin),
            ("primary", &c.colors.primary),
            ("secondary", &c.colors.secondary),
            ("accent", &c.colors.accent),
            ("hair", &c.colors.hair),
            ("eye", &c.colors.eye),
        ] {
            if !is_hex_color(color) {
                issues.push(v_issue(
                    "CHAR_COLOUR",
                    IssueSeverity::Error,
                    format!("{path}.colors.{field}"),
                    format!("رنگ «{field}» برای شخصیت «{}» کد هگز معتبر (#rrggbb) نیست.", c.id),
                    format!("Colour \"{field}\" for character \"{}\" is not a valid hex value (#rrggbb).", c.id),
                ));
            }
        }
        if !EXPRESSION_KINDS.contains(&c.expression.as_str()) {
            issues.push(v_issue(
                "CHAR_EXPRESSION",
                IssueSeverity::Error,
                format!("{path}.expression"),
                format!(
                    "حالت چهرهٔ «{}» برای شخصیت «{}» شناخته نشد.",
                    c.expression, c.id
                ),
                format!(
                    "Expression \"{}\" for character \"{}\" is not recognised.",
                    c.expression, c.id
                ),
            ));
        }
        if !c.outfit_prefab_id.is_empty() && !prefab_ids.contains(c.outfit_prefab_id.as_str()) {
            issues.push(v_issue(
                "CHAR_OUTFIT",
                IssueSeverity::Error,
                format!("{path}.outfitPrefabId"),
                format!(
                    "پیش‌ساز لباس «{}» برای شخصیت «{}» پیدا نشد.",
                    c.outfit_prefab_id, c.id
                ),
                format!(
                    "Outfit prefab \"{}\" for character \"{}\" was not found.",
                    c.outfit_prefab_id, c.id
                ),
            ));
        }
        if c.kind == "procedural" && !OUTFIT_STYLES.contains(&c.outfit_style.as_str()) {
            issues.push(v_issue(
                "CHAR_OUTFIT",
                IssueSeverity::Error,
                format!("{path}.outfitStyle"),
                format!(
                    "سبک لباس «{}» برای شخصیت «{}» شناخته نشد.",
                    c.outfit_style, c.id
                ),
                format!(
                    "Outfit style \"{}\" for character \"{}\" is not recognised.",
                    c.outfit_style, c.id
                ),
            ));
        }
        if c.measurements.bones > bone_budget {
            issues.push(v_issue(
                "CHAR_BONE_BUDGET",
                IssueSeverity::Warning,
                format!("{path}.measurements.bones"),
                format!(
                    "شخصیت «{}» {} استخوان داره ولی سقف حالت {} {} تاست.",
                    c.id,
                    c.measurements.bones,
                    crate::validate::preset_name_fa(project.settings.preset),
                    bone_budget
                ),
                format!(
                    "Character \"{}\" has {} bones but the {} budget is {}.",
                    c.id,
                    c.measurements.bones,
                    crate::validate::preset_name_en(project.settings.preset),
                    bone_budget
                ),
            ));
        }
        if c.measurements.triangles > tri_budget {
            issues.push(v_issue(
                "CHAR_TRIANGLE_BUDGET",
                IssueSeverity::Warning,
                format!("{path}.measurements.triangles"),
                format!(
                    "شخصیت «{}» {} مثلث داره ولی سقف شخصیت حالت {} {} تاست.",
                    c.id,
                    c.measurements.triangles,
                    crate::validate::preset_name_fa(project.settings.preset),
                    tri_budget
                ),
                format!(
                    "Character \"{}\" has {} triangles but the {} character budget is {}.",
                    c.id,
                    c.measurements.triangles,
                    crate::validate::preset_name_en(project.settings.preset),
                    tri_budget
                ),
            ));
        }
        let has_graph = project.anim.graphs.iter().any(|g| g.node_id == c.node_id);
        if !has_graph {
            issues.push(v_issue(
                "CHAR_CLIPS_MISSING",
                IssueSeverity::Warning,
                format!("{path}.nodeId"),
                format!("شخصیت «{}» هنوز گراف انیمیشن/کلیپ نداره؛ قبل از Play یک گراف حالت اضافه کن.", c.id),
                format!("Character \"{}\" has no animation graph/clips yet; add a state graph before Play.", c.id),
            ));
        }
        if !c.measurements.test_animation && has_graph {
            issues.push(v_issue(
                "CHAR_TEST_ANIMATION",
                IssueSeverity::Warning,
                format!("{path}.measurements.testAnimation"),
                format!("تست انیمیشن شخصیت «{}» هنوز انجام نشده.", c.id),
                format!(
                    "Test animation for character \"{}\" has not been checked yet.",
                    c.id
                ),
            ));
        }
    }
    for (i, p) in cfg.rig_profiles.iter().enumerate() {
        let path = format!("characters.rigProfiles[{i}]");
        if p.id.trim().is_empty() || p.name_fa.trim().is_empty() || p.name_en.trim().is_empty() {
            issues.push(v_issue(
                "CHAR_RIG_PROFILE",
                IssueSeverity::Error,
                path.clone(),
                "پروفایل اسکلت باید شناسه و نام فارسی و انگلیسی داشته باشه.".into(),
                "A rig profile needs an id plus Persian and English names.".into(),
            ));
        }
        if p.bone_map.is_empty() {
            issues.push(v_issue(
                "CHAR_RIG_BONES",
                IssueSeverity::Error,
                format!("{path}.boneMap"),
                format!("پروفایل «{}» هیچ نقشهٔ استخوانی نداره.", p.id),
                format!("Rig profile \"{}\" has no bone mappings.", p.id),
            ));
        }
        let mut targets = BTreeSet::new();
        for (src, dst) in &p.bone_map {
            if src.trim().is_empty() || dst.trim().is_empty() || !targets.insert(dst.as_str()) {
                issues.push(v_issue(
                    "CHAR_RIG_BONES",
                    IssueSeverity::Error,
                    format!("{path}.boneMap.{src}"),
                    format!(
                        "نقشهٔ استخوان «{src}» در پروفایل «{}» ناقص یا تکراریه.",
                        p.id
                    ),
                    format!(
                        "Bone mapping \"{src}\" in rig profile \"{}\" is empty or duplicated.",
                        p.id
                    ),
                ));
            }
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capsule_fit_derives_from_measured_height() {
        let short = fit_capsule(1.4, 0.34);
        let tall = fit_capsule(2.1, 0.52);
        assert!(short.height < tall.height);
        assert!(short.camera_height < tall.camera_height);
        assert!(short.radius < tall.radius);
    }

    #[test]
    fn outfit_prefabs_are_ir_nodes_with_parts() {
        for style in OUTFIT_STYLES {
            let prefab = outfit_prefab(style).unwrap();
            assert!(prefab.nodes.len() >= 12);
            assert!(prefab.nodes.iter().all(|n| !n.components.is_empty()));
        }
    }
}
