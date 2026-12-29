//! Stage 34: seeded procedural generation for city blocks, forests and
//! interior rooms. Every generated item is a normal editable IR node; batches
//! stay one undoable Command Bus transaction with per-preset caps, lockable
//! groups and instancing metadata for repeated props.

use crate::templates::stable_id;
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PROC_MAX_SEED: u64 = 999_999_999;
pub const PROC_GENERATORS: [&str; 3] = ["city", "forest", "room"];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcCaps {
    pub max_nodes: usize,
    pub max_instances: usize,
    pub max_triangles: u64,
}

pub fn preset_caps(preset: Preset) -> ProcCaps {
    match preset {
        Preset::Weak => ProcCaps {
            max_nodes: 70,
            max_instances: 45,
            max_triangles: 60_000,
        },
        Preset::Balanced => ProcCaps {
            max_nodes: 180,
            max_instances: 120,
            max_triangles: 180_000,
        },
        Preset::Ultra => ProcCaps {
            max_nodes: 450,
            max_instances: 320,
            max_triangles: 500_000,
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcParams {
    #[serde(default = "default_proc_size")]
    pub size: f64,
    #[serde(default = "default_proc_density")]
    pub density: f64,
    #[serde(default = "default_proc_floors")]
    pub floors: u32,
    #[serde(default = "default_room_width")]
    pub width: f64,
    #[serde(default = "default_room_depth")]
    pub depth: f64,
    #[serde(default = "default_room_height")]
    pub height: f64,
}

fn default_proc_size() -> f64 {
    60.0
}
fn default_proc_density() -> f64 {
    0.6
}
fn default_proc_floors() -> u32 {
    2
}
fn default_room_width() -> f64 {
    10.0
}
fn default_room_depth() -> f64 {
    8.0
}
fn default_room_height() -> f64 {
    3.0
}

impl Default for ProcParams {
    fn default() -> Self {
        Self {
            size: default_proc_size(),
            density: default_proc_density(),
            floors: default_proc_floors(),
            width: default_room_width(),
            depth: default_room_depth(),
            height: default_room_height(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProcStats {
    pub nodes: usize,
    pub instanced: usize,
    pub buildings: usize,
    pub trees: usize,
    pub rocks: usize,
    pub furniture: usize,
    pub estimated_triangles: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcInstanceGroup {
    pub id: String,
    pub shape: String,
    pub size: [f64; 3],
    pub color: String,
    pub transforms: Vec<Transform>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcBatch {
    pub id: String,
    pub generator: String,
    pub seed: u64,
    pub params: ProcParams,
    pub preset: Preset,
    pub root_node_id: String,
    pub node_ids: Vec<String>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub warnings_fa: Vec<String>,
    #[serde(default)]
    pub warnings_en: Vec<String>,
    #[serde(default)]
    pub stats: ProcStats,
    #[serde(default)]
    pub instance_groups: Vec<ProcInstanceGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProcGenConfig {
    #[serde(default)]
    pub batches: Vec<ProcBatch>,
}

impl ProcGenConfig {
    pub fn is_default(&self) -> bool {
        self.batches.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.batches.is_empty()
    }
    pub fn batch(&self, id: &str) -> Option<&ProcBatch> {
        self.batches.iter().find(|b| b.id == id)
    }
    pub fn locked_for(&self, generator: &str) -> Vec<&ProcBatch> {
        self.batches
            .iter()
            .filter(|b| b.generator == generator && b.locked)
            .collect()
    }
}

impl ProcStats {
    fn zero() -> Self {
        Self {
            nodes: 0,
            instanced: 0,
            buildings: 0,
            trees: 0,
            rocks: 0,
            furniture: 0,
            estimated_triangles: 0,
        }
    }
}

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(
            seed.wrapping_mul(0x9E3779B97F4A7C15)
                .wrapping_add(0xDEADBEEF1234567),
        )
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }
    fn usize(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            lo
        } else {
            lo + (self.next_u64() as usize) % (hi - lo + 1)
        }
    }
}

fn mesh_box(w: f64, h: f64, d: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Box { size: [w, h, d] },
    }
}
fn mesh_cylinder(r: f64, h: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Cylinder {
            radius: r,
            height: h,
        },
    }
}
fn mesh_cone(r: f64, h: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Cone {
            radius: r,
            height: h,
        },
    }
}
fn mesh_sphere(r: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Sphere { radius: r },
    }
}
fn material(color: &str, roughness: f64, metalness: f64) -> Component {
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
fn collider_box(size: [f64; 3]) -> Component {
    Component::Collider {
        shape: "box".into(),
        size,
        radius: 0.5,
        height: 2.0,
        trigger: false,
        layer: "World".into(),
    }
}
fn rigid_static() -> Component {
    Component::RigidBody {
        body_type: "static".into(),
        mass: 1.0,
        friction: 0.6,
        gravity_scale: 1.0,
        moving: None,
    }
}

struct Builder<'a> {
    namespace: String,
    generator: &'a str,
    seed: u64,
    batch_id: String,
    preset: Preset,
    caps: ProcCaps,
    rng: Rng,
    root_id: String,
    nodes: Vec<Node>,
    instance_groups: Vec<ProcInstanceGroup>,
    stats: ProcStats,
    warnings_fa: Vec<String>,
    warnings_en: Vec<String>,
    capped: bool,
}

impl<'a> Builder<'a> {
    fn new(
        project_id: &str,
        generator: &'a str,
        seed: u64,
        params: &ProcParams,
        preset: Preset,
        ordinal: usize,
    ) -> Self {
        let params_key = format!(
            "{:.2}:{:.2}:{}:{:.2}:{:.2}:{:.2}",
            params.size, params.density, params.floors, params.width, params.depth, params.height
        );
        let base = stable_id(
            project_id,
            &format!("procgen:{generator}:{seed}:{params_key}"),
        );
        let batch_id = if ordinal == 0 {
            base
        } else {
            stable_id(
                project_id,
                &format!("procgen:{generator}:{seed}:{params_key}:{ordinal}"),
            )
        };
        let root_id = stable_id(project_id, &format!("procgen-root:{batch_id}"));
        Self {
            namespace: format!("{project_id}:procgen:{batch_id}"),
            generator,
            seed,
            batch_id,
            preset,
            caps: preset_caps(preset),
            rng: Rng::new(seed ^ 0xA5A5_5A5A),
            root_id,
            nodes: Vec::new(),
            instance_groups: Vec::new(),
            stats: ProcStats::zero(),
            warnings_fa: Vec::new(),
            warnings_en: Vec::new(),
            capped: false,
        }
    }

    fn id(&self, index: usize, label: &str) -> String {
        stable_id(&self.namespace, &format!("{label}:{index}"))
    }

    fn has_room(&self, extra: usize) -> bool {
        self.nodes.len() + extra < self.caps.max_nodes
    }

    fn note_cap(&mut self) {
        if !self.capped {
            self.capped = true;
            self.warnings_fa.push(format!(
                "به سقف پریست ({}) رسیدیم؛ بقیهٔ آیتم‌ها ساخته نشدند.",
                crate::validate::preset_name_fa(self.preset)
            ));
            self.warnings_en.push(format!(
                "Reached the {} preset cap; remaining items were skipped.",
                crate::validate::preset_name_en(self.preset)
            ));
        }
    }

    fn finish_root(&mut self, name_fa: &str, name_en: &str) {
        let root = Node {
            id: self.root_id.clone(),
            parent_id: None,
            name: name_en.into(),
            transform: Transform::default(),
            kind: NodeKind::Group,
            components: Vec::new(),
            visible: true,
            locked: false,
            tags: vec![
                "procgen".into(),
                format!("procgen:{}", self.generator),
                format!("proc_batch:{}", self.batch_id),
                format!("proc_seed:{}", self.seed),
                format!("proc_name_fa:{name_fa}"),
            ],
        };
        self.nodes.insert(0, root);
    }

    fn push_node(&mut self, node: Node, _kind_label: &str) -> Option<String> {
        if self.nodes.len() + 2 > self.caps.max_nodes {
            self.note_cap();
            return None;
        }
        let tris: u64 = node
            .components
            .iter()
            .filter_map(|c| match c {
                Component::Mesh { shape } => Some(estimate_triangles(shape) as u64),
                _ => None,
            })
            .sum();
        if self.stats.estimated_triangles + tris > self.caps.max_triangles {
            self.note_cap();
            return None;
        }
        let id = node.id.clone();
        self.stats.estimated_triangles += tris;
        self.stats.nodes += 1;
        self.nodes.push(node);
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    fn add_node(
        &mut self,
        index: usize,
        label: &str,
        display: &str,
        position: [f64; 3],
        rotation: [f64; 3],
        kind: NodeKind,
        components: Vec<Component>,
        tags: Vec<String>,
    ) -> Option<String> {
        if self.nodes.len() + 2 > self.caps.max_nodes {
            self.note_cap();
            return None;
        }
        let id = self.id(index, label);
        let mut all_tags = vec![
            "procgen".into(),
            format!("procgen:{}", self.generator),
            format!("proc_batch:{}", self.batch_id),
        ];
        all_tags.extend(tags);
        let node = Node {
            id,
            parent_id: Some(self.root_id.clone()),
            name: display.into(),
            transform: Transform {
                position,
                rotation_euler_deg: rotation,
                scale: [1.0, 1.0, 1.0],
            },
            kind,
            components,
            visible: true,
            locked: false,
            tags: all_tags,
        };
        self.push_node(node, label)
    }

    fn add_instance_group(
        &mut self,
        group: &str,
        shape: &str,
        size: [f64; 3],
        color: &str,
        transform: Transform,
    ) {
        if self.stats.instanced + 1 > self.caps.max_instances {
            self.note_cap();
            return;
        }
        if let Some(existing) = self
            .instance_groups
            .iter_mut()
            .find(|g| g.id == group && g.color == color)
        {
            existing.transforms.push(transform);
        } else {
            let id = stable_id(&self.namespace, &format!("instance:{group}:{color}"));
            self.instance_groups.push(ProcInstanceGroup {
                id,
                shape: shape.into(),
                size,
                color: color.into(),
                transforms: vec![transform],
            });
        }
        self.stats.instanced += 1;
    }
}

const BUILDING_COLORS: [&str; 6] = [
    "#c8b6a6", "#a89f91", "#d9c5b2", "#9aa7b0", "#b7a99a", "#cfd2d6",
];
const ROOF_COLORS: [&str; 4] = ["#6b4f4f", "#5b6770", "#7a6a58", "#4e5d6c"];
const TREE_COLORS: [&str; 5] = ["#3f7d4a", "#4c8c52", "#2f6b3f", "#5a9a57", "#3b7355"];
const TRUNK_COLOR: &str = "#6b4a2f";
const ROCK_COLORS: [&str; 3] = ["#7d7d78", "#8f8d86", "#6f706c"];
const ROOM_COLORS: [&str; 5] = ["#d8c3a5", "#c7b299", "#b9c2c9", "#e0d6c3", "#a9b4a0"];

fn generate_city(b: &mut Builder, params: &ProcParams) {
    let size = params.size;
    let density = params.density;
    // Ground slab + collider.
    let g_id = b.id(0, "ground");
    let ground = Node {
        id: g_id.clone(),
        parent_id: Some(b.root_id.clone()),
        name: "City ground".into(),
        transform: Transform {
            position: [0.0, -0.1, 0.0],
            ..Default::default()
        },
        kind: NodeKind::Platform,
        components: vec![
            mesh_box(size, 0.2, size),
            material("#5c6258", 0.95, 0.0),
            collider_box([size, 0.2, size]),
            rigid_static(),
        ],
        visible: true,
        locked: false,
        tags: vec![
            "procgen".into(),
            "procgen:city".into(),
            format!("proc_batch:{}", b.batch_id),
            "city_ground".into(),
        ],
    };
    b.push_node(ground, "ground");
    // Road grid.
    let cells = ((2.0 + density * 3.0).round() as usize).clamp(2, 5);
    let step = size / cells as f64;
    let road_w = 2.4_f64.min(step * 0.32);
    let mut road_idx = 1usize;
    for i in 1..cells {
        let coord = -size / 2.0 + i as f64 * step;
        if let Some(id) = b.add_node(
            100 + road_idx,
            "road_x",
            &format!("Road X {road_idx}"),
            [coord, 0.02, 0.0],
            [0.0, 0.0, 0.0],
            NodeKind::Prop,
            vec![mesh_box(road_w, 0.06, size), material("#3b3d40", 0.9, 0.0)],
            vec!["city_road".into()],
        ) {
            let _ = id;
            b.stats.buildings += 0;
        }
        road_idx += 1;
        b.add_node(
            100 + road_idx,
            "road_z",
            &format!("Road Z {road_idx}"),
            [0.0, 0.021, coord],
            [0.0, 0.0, 0.0],
            NodeKind::Prop,
            vec![mesh_box(size, 0.06, road_w), material("#3b3d40", 0.9, 0.0)],
            vec!["city_road".into()],
        );
        road_idx += 1;
    }
    // Buildings per grid cell.
    let margin = (step - road_w) * 0.5 - 0.7;
    let mut bidx = 0usize;
    'cells: for cx in 0..cells {
        for cz in 0..cells {
            let center_x = -size / 2.0 + (cx as f64 + 0.5) * step;
            let center_z = -size / 2.0 + (cz as f64 + 0.5) * step;
            let per_cell = 1 + if density > 0.65 { 1 } else { 0 };
            for k in 0..per_cell {
                if b.rng.f64() > density * 0.95 {
                    continue;
                }
                let sub = if per_cell == 1 {
                    0.0
                } else {
                    (k as f64 - 0.5) * margin * 0.55
                };
                let w = (margin * b.rng.range(0.55, 0.95)).clamp(2.0, 12.0);
                let d = (margin * b.rng.range(0.55, 0.95)).clamp(2.0, 12.0);
                let floors = (b.rng.usize(1, params.floors.max(1) as usize)).max(1);
                let h = floors as f64 * 3.0 + b.rng.range(0.0, 0.6);
                let px = center_x + if k == 0 { -sub * 0.5 } else { sub * 0.5 };
                let pz = center_z + sub;
                if !b.has_room(1) {
                    b.note_cap();
                    break 'cells;
                }
                let color = BUILDING_COLORS[bidx % BUILDING_COLORS.len()];
                let roof = ROOF_COLORS[bidx % ROOF_COLORS.len()];
                bidx += 1;
                let idx = 1000 + bidx;
                b.add_node(
                    idx,
                    "building",
                    &format!("Building {bidx}"),
                    [px, h * 0.5, pz],
                    [0.0, 0.0, 0.0],
                    NodeKind::Prop,
                    vec![
                        mesh_box(w, h, d),
                        material(color, 0.82, 0.05),
                        collider_box([w, h, d]),
                        rigid_static(),
                    ],
                    vec!["city_building".into()],
                );
                if b.has_room(1) {
                    b.add_node(
                        2000 + bidx,
                        "roof",
                        &format!("Roof {bidx}"),
                        [px, h + 0.22, pz],
                        [0.0, 0.0, 0.0],
                        NodeKind::Prop,
                        vec![mesh_box(w + 0.4, 0.4, d + 0.4), material(roof, 0.7, 0.1)],
                        vec!["city_roof".into()],
                    );
                }
                b.stats.buildings += 1;
            }
        }
    }
    // Street lamps along intersections (lights capped separately).
    let lamp_count = ((2.0 + density * 4.0).round() as usize).clamp(2, 5);
    for i in 0..lamp_count {
        let t = (i as f64 + 0.5) / lamp_count as f64 - 0.5;
        let px = t * size * 0.8;
        let pz = -size * 0.12;
        if let Some(id) = b.add_node(
            3000 + i,
            "lamp",
            &format!("Street lamp {i}"),
            [px, 1.9, pz],
            [0.0, 0.0, 0.0],
            NodeKind::Prop,
            vec![
                mesh_cylinder(0.09, 3.8),
                material("#2f3134", 0.5, 0.6),
                collider_box([0.3, 3.8, 0.3]),
                rigid_static(),
            ],
            vec!["city_lamp".into(), "proc_instance".into()],
        ) {
            let _ = id;
            b.add_instance_group(
                "city_lamp_pole",
                "cylinder",
                [0.18, 3.8, 0.18],
                "#2f3134",
                Transform {
                    position: [px, 1.9, pz],
                    ..Default::default()
                },
            );
        }
        if i < 4 {
            b.add_node(
                3500 + i,
                "lamp_light",
                &format!("Street light {i}"),
                [px, 4.1, pz],
                [0.0, 0.0, 0.0],
                NodeKind::Light,
                vec![Component::Light {
                    light_type: "omni".into(),
                    color: [1.0, 0.86, 0.62],
                    intensity: 1.1,
                    range: 9.0,
                    shadows: false,
                    direction: [0.0, -90.0, 0.0],
                }],
                vec!["city_light".into()],
            );
        }
    }
}

fn generate_forest(b: &mut Builder, params: &ProcParams) {
    let size = params.size;
    let density = params.density;
    let g_id = b.id(0, "ground");
    let ground = Node {
        id: g_id.clone(),
        parent_id: Some(b.root_id.clone()),
        name: "Forest ground".into(),
        transform: Transform {
            position: [0.0, -0.1, 0.0],
            ..Default::default()
        },
        kind: NodeKind::Platform,
        components: vec![
            mesh_box(size, 0.2, size),
            material("#4a7a3e", 0.95, 0.0),
            collider_box([size, 0.2, size]),
            rigid_static(),
        ],
        visible: true,
        locked: false,
        tags: vec![
            "procgen".into(),
            "procgen:forest".into(),
            format!("proc_batch:{}", b.batch_id),
            "forest_ground".into(),
        ],
    };
    b.push_node(ground, "ground");
    // Winding path down the middle.
    let path_w = 2.4;
    b.add_node(
        20,
        "path",
        "Forest path",
        [0.0, 0.04, 0.0],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![
            mesh_box(path_w, 0.08, size * 0.92),
            material("#8a7355", 0.95, 0.0),
        ],
        vec!["forest_path".into()],
    );
    let tree_target = ((size * size * 0.004 * density).round() as usize).clamp(4, 120);
    let mut tree_idx = 0usize;
    let mut tries = 0usize;
    while tree_idx < tree_target && tries < tree_target * 6 {
        tries += 1;
        if !b.has_room(2) {
            b.note_cap();
            break;
        }
        let px = b.rng.range(-size * 0.46, size * 0.46);
        let pz = b.rng.range(-size * 0.46, size * 0.46);
        if px.abs() < path_w * 0.9 {
            continue;
        }
        let scale = b.rng.range(0.75, 1.35);
        let trunk_h = 2.6 * scale;
        let canopy_h = 1.9 * scale;
        let canopy_r = 1.0 * scale;
        let rot_y = b.rng.range(0.0, 360.0);
        tree_idx += 1;
        let color = TREE_COLORS[tree_idx % TREE_COLORS.len()];
        let idx = 100 + tree_idx * 2;
        if b.add_node(
            idx,
            "trunk",
            &format!("Tree {tree_idx} trunk"),
            [px, trunk_h * 0.5, pz],
            [0.0, rot_y, 0.0],
            NodeKind::Prop,
            vec![
                mesh_cylinder(0.22 * scale, trunk_h),
                material(TRUNK_COLOR, 0.9, 0.0),
                collider_box([0.5 * scale, trunk_h, 0.5 * scale]),
                rigid_static(),
            ],
            vec!["forest_tree".into(), "proc_instance".into()],
        )
        .is_some()
        {
            b.add_instance_group(
                "tree_trunk",
                "cylinder",
                [0.44 * scale, trunk_h, 0.44 * scale],
                TRUNK_COLOR,
                Transform {
                    position: [px, trunk_h * 0.5, pz],
                    rotation_euler_deg: [0.0, rot_y, 0.0],
                    scale: [1.0, 1.0, 1.0],
                },
            );
            b.add_node(
                idx + 1,
                "canopy",
                &format!("Tree {tree_idx} canopy"),
                [px, trunk_h + canopy_h * 0.45, pz],
                [0.0, rot_y, 0.0],
                NodeKind::Prop,
                vec![mesh_cone(canopy_r, canopy_h), material(color, 0.85, 0.0)],
                vec!["forest_tree".into(), "proc_instance".into()],
            );
            b.add_instance_group(
                "tree_canopy",
                "cone",
                [canopy_r * 2.0, canopy_h, canopy_r * 2.0],
                color,
                Transform {
                    position: [px, trunk_h + canopy_h * 0.45, pz],
                    rotation_euler_deg: [0.0, rot_y, 0.0],
                    scale: [1.0, 1.0, 1.0],
                },
            );
            b.stats.trees += 1;
        }
    }
    let rock_target = ((size * density * 0.12).round() as usize).clamp(2, 40);
    for i in 0..rock_target {
        if !b.has_room(1) {
            b.note_cap();
            break;
        }
        let px = b.rng.range(-size * 0.45, size * 0.45);
        let pz = b.rng.range(-size * 0.45, size * 0.45);
        if px.abs() < path_w {
            continue;
        }
        let r = b.rng.range(0.35, 0.95);
        let rock_rot = b.rng.range(0.0, 360.0);
        let color = ROCK_COLORS[i % ROCK_COLORS.len()];
        let idx = 5000 + i;
        if b.add_node(
            idx,
            "rock",
            &format!("Rock {}", i + 1),
            [px, r * 0.45, pz],
            [0.0, rock_rot, 0.0],
            NodeKind::Prop,
            vec![
                mesh_sphere(r),
                material(color, 0.92, 0.0),
                collider_box([r * 1.5, r * 1.2, r * 1.5]),
                rigid_static(),
            ],
            vec!["forest_rock".into(), "proc_instance".into()],
        )
        .is_some()
        {
            b.add_instance_group(
                "forest_rock",
                "sphere",
                [r * 2.0, r * 2.0, r * 2.0],
                color,
                Transform {
                    position: [px, r * 0.45, pz],
                    scale: [1.0, 0.85, 1.0],
                    ..Default::default()
                },
            );
            b.stats.rocks += 1;
        }
    }
}

fn generate_room(b: &mut Builder, params: &ProcParams) {
    let w = params.width;
    let d = params.depth;
    let h = params.height;
    let thickness = 0.25;
    // Floor and ceiling.
    let floor_id = b.id(0, "floor");
    let floor = Node {
        id: floor_id,
        parent_id: Some(b.root_id.clone()),
        name: "Room floor".into(),
        transform: Transform {
            position: [0.0, -0.1, 0.0],
            ..Default::default()
        },
        kind: NodeKind::Platform,
        components: vec![
            mesh_box(w, 0.2, d),
            material("#9a866b", 0.85, 0.02),
            collider_box([w, 0.2, d]),
            rigid_static(),
        ],
        visible: true,
        locked: false,
        tags: vec![
            "procgen".into(),
            "procgen:room".into(),
            format!("proc_batch:{}", b.batch_id),
            "room_floor".into(),
        ],
    };
    b.push_node(floor, "floor");
    b.add_node(
        2,
        "ceiling",
        "Room ceiling",
        [0.0, h + 0.1, 0.0],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![
            mesh_box(w, 0.2, d),
            material("#e6dfd3", 0.9, 0.0),
            collider_box([w, 0.2, d]),
            rigid_static(),
        ],
        vec!["room_ceiling".into()],
    );
    // Walls: left/right/back solid, front split around a door gap.
    let wall_mat = "#d6c7b2";
    b.add_node(
        10,
        "wall_left",
        "Wall left",
        [-w * 0.5, h * 0.5, 0.0],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![
            mesh_box(thickness, h, d),
            material(wall_mat, 0.9, 0.0),
            collider_box([thickness, h, d]),
            rigid_static(),
        ],
        vec!["room_wall".into()],
    );
    b.add_node(
        11,
        "wall_right",
        "Wall right",
        [w * 0.5, h * 0.5, 0.0],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![
            mesh_box(thickness, h, d),
            material(wall_mat, 0.9, 0.0),
            collider_box([thickness, h, d]),
            rigid_static(),
        ],
        vec!["room_wall".into()],
    );
    b.add_node(
        12,
        "wall_back",
        "Wall back",
        [0.0, h * 0.5, -d * 0.5],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![
            mesh_box(w, h, thickness),
            material(wall_mat, 0.9, 0.0),
            collider_box([w, h, thickness]),
            rigid_static(),
        ],
        vec!["room_wall".into()],
    );
    let door_w = 1.35_f64.min(w * 0.3);
    let door_x = b.rng.range(-w * 0.22, w * 0.22);
    let gap_l = (door_x - door_w * 0.5) - (-w * 0.5);
    let gap_r = (w * 0.5) - (door_x + door_w * 0.5);
    if gap_l > 0.2 {
        let len = gap_l;
        b.add_node(
            13,
            "wall_front_l",
            "Wall front left",
            [-w * 0.5 + len * 0.5, h * 0.5, d * 0.5],
            [0.0, 0.0, 0.0],
            NodeKind::Prop,
            vec![
                mesh_box(len, h, thickness),
                material(wall_mat, 0.9, 0.0),
                collider_box([len, h, thickness]),
                rigid_static(),
            ],
            vec!["room_wall".into()],
        );
    }
    if gap_r > 0.2 {
        let len = gap_r;
        b.add_node(
            14,
            "wall_front_r",
            "Wall front right",
            [w * 0.5 - len * 0.5, h * 0.5, d * 0.5],
            [0.0, 0.0, 0.0],
            NodeKind::Prop,
            vec![
                mesh_box(len, h, thickness),
                material(wall_mat, 0.9, 0.0),
                collider_box([len, h, thickness]),
                rigid_static(),
            ],
            vec!["room_wall".into()],
        );
    }
    let lintel_h = (h - 2.15).max(0.25);
    b.add_node(
        15,
        "door_lintel",
        "Door lintel",
        [door_x, h - lintel_h * 0.5, d * 0.5],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![
            mesh_box(door_w + 0.2, lintel_h, thickness + 0.08),
            material("#8a6c4c", 0.8, 0.02),
            collider_box([door_w + 0.2, lintel_h, thickness]),
            rigid_static(),
        ],
        vec!["room_door".into()],
    );
    b.add_node(
        16,
        "door_mat",
        "Door mat",
        [door_x, 0.015, d * 0.5 - 0.6],
        [0.0, 0.0, 0.0],
        NodeKind::Prop,
        vec![mesh_box(door_w, 0.03, 0.7), material("#7a3e3e", 0.95, 0.0)],
        vec!["room_door".into()],
    );
    // Furniture arranged on a deterministic grid.
    let target = ((3.0 + params.density * 8.0).round() as usize).clamp(4, 14);
    let cols = (w / 2.2).floor().max(2.0) as usize;
    let rows = (d / 2.2).floor().max(2.0) as usize;
    let mut placed = 0usize;
    let mut tries = 0usize;
    while placed < target && tries < 40 {
        tries += 1;
        if !b.has_room(1) {
            b.note_cap();
            break;
        }
        let cx = tries % cols;
        let cz = (tries / cols) % rows;
        let px = -w * 0.5 + (cx as f64 + 0.5) * (w / cols as f64) + b.rng.range(-0.25, 0.25);
        let pz = -d * 0.5 + (cz as f64 + 0.5) * (d / rows as f64) + b.rng.range(-0.25, 0.25);
        if pz > d * 0.5 - 1.3 && (px - door_x).abs() < 1.6 {
            continue;
        }
        if px.abs() < 0.7 && pz.abs() < 0.7 {
            continue;
        }
        let kind = placed % 5;
        let color = ROOM_COLORS[placed % ROOM_COLORS.len()];
        let idx = 100 + placed;
        match kind {
            0 => {
                b.add_node(
                    idx,
                    "table",
                    &format!("Table {}", placed + 1),
                    [px, 0.38, pz],
                    [0.0, 0.0, 0.0],
                    NodeKind::Prop,
                    vec![
                        mesh_box(1.4, 0.75, 0.85),
                        material("#7b5a3a", 0.75, 0.02),
                        collider_box([1.4, 0.75, 0.85]),
                        rigid_static(),
                    ],
                    vec!["room_furniture".into()],
                );
                b.stats.furniture += 1;
            }
            1 => {
                b.add_node(
                    idx,
                    "chair",
                    &format!("Chair {}", placed + 1),
                    [px, 0.43, pz],
                    [0.0, 0.0, 0.0],
                    NodeKind::Prop,
                    vec![
                        mesh_box(0.55, 0.86, 0.55),
                        material(color, 0.82, 0.02),
                        collider_box([0.55, 0.86, 0.55]),
                        rigid_static(),
                    ],
                    vec!["room_furniture".into()],
                );
                b.stats.furniture += 1;
            }
            2 => {
                b.add_node(
                    idx,
                    "shelf",
                    &format!("Shelf {}", placed + 1),
                    [px, 0.9, pz],
                    [0.0, 0.0, 0.0],
                    NodeKind::Prop,
                    vec![
                        mesh_box(1.3, 1.8, 0.4),
                        material("#6f5338", 0.85, 0.02),
                        collider_box([1.3, 1.8, 0.4]),
                        rigid_static(),
                    ],
                    vec!["room_furniture".into()],
                );
                b.stats.furniture += 1;
            }
            3 => {
                b.add_node(
                    idx,
                    "bed",
                    &format!("Bed {}", placed + 1),
                    [px, 0.3, pz],
                    [0.0, 0.0, 0.0],
                    NodeKind::Prop,
                    vec![
                        mesh_box(1.25, 0.55, 2.0),
                        material("#8b97a8", 0.9, 0.0),
                        collider_box([1.25, 0.55, 2.0]),
                        rigid_static(),
                    ],
                    vec!["room_furniture".into()],
                );
                b.stats.furniture += 1;
            }
            _ => {
                b.add_node(
                    idx,
                    "rug",
                    &format!("Rug {}", placed + 1),
                    [px, 0.015, pz],
                    [0.0, 0.0, 0.0],
                    NodeKind::Prop,
                    vec![mesh_box(1.7, 0.03, 1.2), material(color, 0.95, 0.0)],
                    vec!["room_furniture".into()],
                );
                b.stats.furniture += 1;
            }
        }
        placed += 1;
    }
    // Ceiling lights.
    let light_count = if w * d > 70.0 { 2 } else { 1 };
    for i in 0..light_count {
        let lx = if light_count == 1 {
            0.0
        } else if i == 0 {
            -w * 0.25
        } else {
            w * 0.25
        };
        b.add_node(
            5000 + i,
            "light",
            &format!("Room light {}", i + 1),
            [lx, h - 0.25, 0.0],
            [0.0, 0.0, 0.0],
            NodeKind::Light,
            vec![Component::Light {
                light_type: "omni".into(),
                color: [1.0, 0.9, 0.75],
                intensity: 1.4,
                range: (w.max(d) * 0.75).max(5.0),
                shadows: i == 0,
                direction: [0.0, -90.0, 0.0],
            }],
            vec!["room_light".into()],
        );
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProcGenError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub suggestion_fa: String,
    pub suggestion_en: String,
}

pub fn normalize_generator(generator: &str) -> Option<&'static str> {
    match generator.trim().to_ascii_lowercase().as_str() {
        "city" => Some("city"),
        "forest" => Some("forest"),
        "room" | "rooms" => Some("room"),
        _ => None,
    }
}

pub fn validate_proc_params(params: &ProcParams) -> Result<(), ProcGenError> {
    let err = |code: &str, fa: String, en: String, sfa: &str, sen: &str| ProcGenError {
        code: code.into(),
        message_fa: fa,
        message_en: en,
        suggestion_fa: sfa.into(),
        suggestion_en: sen.into(),
    };
    if !params.size.is_finite() || !(12.0..=200.0).contains(&params.size) {
        return Err(err(
            "PROCGEN_SIZE",
            "اندازهٔ محیط باید بین ۱۲ تا ۲۰۰ متر باشه.".into(),
            "Area size must be between 12 and 200 metres.".into(),
            "یک اندازهٔ در این بازه وارد کن.",
            "Enter a size inside that range.",
        ));
    }
    if !params.density.is_finite() || !(0.1..=1.0).contains(&params.density) {
        return Err(err(
            "PROCGEN_DENSITY",
            "چگالی باید بین ۰٫۱ تا ۱ باشه.".into(),
            "Density must be between 0.1 and 1.0.".into(),
            "چگالی رو در بازهٔ درست تنظیم کن.",
            "Set density inside the valid range.",
        ));
    }
    if !(1..=8).contains(&params.floors) {
        return Err(err(
            "PROCGEN_FLOORS",
            "تعداد طبقه باید بین ۱ تا ۸ باشه.".into(),
            "Floors must be between 1 and 8.".into(),
            "تعداد طبقه رو در بازهٔ درست تنظیم کن.",
            "Set floors inside the valid range.",
        ));
    }
    if !params.width.is_finite() || !(4.0..=40.0).contains(&params.width) {
        return Err(err(
            "PROCGEN_ROOM_SIZE",
            "عرض اتاق باید بین ۴ تا ۴۰ متر باشه.".into(),
            "Room width must be between 4 and 40 metres.".into(),
            "عرض اتاق رو در بازهٔ درست وارد کن.",
            "Enter a room width inside the range.",
        ));
    }
    if !params.depth.is_finite() || !(4.0..=40.0).contains(&params.depth) {
        return Err(err(
            "PROCGEN_ROOM_SIZE",
            "عمق اتاق باید بین ۴ تا ۴۰ متر باشه.".into(),
            "Room depth must be between 4 and 40 metres.".into(),
            "عمق اتاق رو در بازهٔ درست وارد کن.",
            "Enter a room depth inside the range.",
        ));
    }
    if !params.height.is_finite() || !(2.2..=6.0).contains(&params.height) {
        return Err(err(
            "PROCGEN_ROOM_HEIGHT",
            "ارتفاع اتاق باید بین ۲٫۲ تا ۶ متر باشه.".into(),
            "Room height must be between 2.2 and 6 metres.".into(),
            "ارتفاع اتاق رو در بازهٔ درست وارد کن.",
            "Enter a room height inside the range.",
        ));
    }
    Ok(())
}

#[derive(Debug)]
pub struct GeneratedProc {
    pub batch: ProcBatch,
    pub nodes: Vec<Node>,
}

pub fn generate_proc(
    project: &Project,
    generator: &str,
    seed: u64,
    params: &ProcParams,
    ordinal: usize,
) -> Result<GeneratedProc, ProcGenError> {
    let Some(gen) = normalize_generator(generator) else {
        return Err(ProcGenError {
            code: "PROCGEN_GENERATOR".into(),
            message_fa: "نوع ساخت باید city، forest یا rooms باشه.".into(),
            message_en: "Generator must be city, forest or rooms.".into(),
            suggestion_fa: "یکی از سه حالت شهر، جنگل یا اتاق رو انتخاب کن.".into(),
            suggestion_en: "Pick city, forest or room.".into(),
        });
    };
    if seed > PROC_MAX_SEED {
        return Err(ProcGenError {
            code: "PROCGEN_SEED".into(),
            message_fa: "دانه باید عدد صحیح بین ۰ تا ۹۹۹٬۹۹۹٬۹۹۹ باشه.".into(),
            message_en: "Seed must be an integer between 0 and 999,999,999.".into(),
            suggestion_fa: "یه دانهٔ معتبر وارد کن.".into(),
            suggestion_en: "Enter a valid seed.".into(),
        });
    }
    validate_proc_params(params)?;
    let preset = project.settings.preset;
    let defaults = ProcParams::default();
    let (normalized, _) = match gen {
        "city" => (
            ProcParams {
                width: defaults.width,
                depth: defaults.depth,
                height: defaults.height,
                ..params.clone()
            },
            (),
        ),
        "forest" => (
            ProcParams {
                floors: defaults.floors,
                width: defaults.width,
                depth: defaults.depth,
                height: defaults.height,
                ..params.clone()
            },
            (),
        ),
        _ => (
            ProcParams {
                size: defaults.size,
                floors: defaults.floors,
                ..params.clone()
            },
            (),
        ),
    };
    let mut b = Builder::new(&project.id, gen, seed, &normalized, preset, ordinal);
    match gen {
        "city" => generate_city(&mut b, &normalized),
        "forest" => generate_forest(&mut b, &normalized),
        _ => generate_room(&mut b, &normalized),
    }
    let (name_fa, name_en) = match gen {
        "city" => ("شهر", "City"),
        "forest" => ("جنگل", "Forest"),
        _ => ("اتاق", "Room"),
    };
    b.finish_root(name_fa, name_en);
    let node_ids: Vec<String> = b.nodes.iter().map(|n| n.id.clone()).collect();
    let batch = ProcBatch {
        id: b.batch_id.clone(),
        generator: gen.into(),
        seed,
        params: normalized,
        preset,
        root_node_id: b.root_id.clone(),
        node_ids,
        locked: false,
        warnings_fa: b.warnings_fa.clone(),
        warnings_en: b.warnings_en.clone(),
        stats: b.stats.clone(),
        instance_groups: b.instance_groups.clone(),
    };
    Ok(GeneratedProc {
        batch,
        nodes: b.nodes,
    })
}

fn p_issue(
    severity: IssueSeverity,
    code: &str,
    path: String,
    message_fa: String,
    message_en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        node_id: None,
        path,
        message_fa,
        message_en,
    }
}

/// Validate procedural batches, caps per active preset and node references.
pub fn validate_procgen(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let cfg = &project.procedural;
    if cfg.is_default() {
        return out;
    }
    let caps = preset_caps(project.settings.preset);
    let scene = project.scenes.first();
    let node_ids: BTreeSet<&str> = scene
        .map(|s| s.nodes.iter().map(|n| n.id.as_str()).collect())
        .unwrap_or_default();
    let mut seen_batches = BTreeSet::new();
    for (bi, batch) in cfg.batches.iter().enumerate() {
        let path = format!("project.procedural.batches[{bi}]");
        if !seen_batches.insert(batch.id.as_str()) {
            out.push(p_issue(
                IssueSeverity::Error,
                "PROCGEN_DUPLICATE_BATCH",
                format!("{path}.id"),
                "شناسهٔ دستهٔ ساخت تکراریه.".into(),
                "Duplicate procedural batch id.".into(),
            ));
        }
        if normalize_generator(&batch.generator).is_none() {
            out.push(p_issue(
                IssueSeverity::Error,
                "PROCGEN_GENERATOR",
                format!("{path}.generator"),
                format!("نوع ساخت «{}» شناخته‌شده نیست.", batch.generator),
                format!("Unknown procedural generator \"{}\".", batch.generator),
            ));
        }
        if batch.seed > PROC_MAX_SEED {
            out.push(p_issue(
                IssueSeverity::Error,
                "PROCGEN_SEED",
                format!("{path}.seed"),
                "دانهٔ ساخت از بیشینه بیشتره.".into(),
                "Procedural seed is above the maximum.".into(),
            ));
        }
        if let Err(err) = validate_proc_params(&batch.params) {
            out.push(p_issue(
                IssueSeverity::Error,
                &err.code,
                format!("{path}.params"),
                err.message_fa,
                err.message_en,
            ));
        }
        if !node_ids.contains(batch.root_node_id.as_str()) {
            out.push(p_issue(
                IssueSeverity::Error,
                "PROCGEN_ROOT_MISSING",
                format!("{path}.rootNodeId"),
                "گروه ریشهٔ ساخت در صحنه پیدا نشد.".into(),
                "The procedural root group is missing from the scene.".into(),
            ));
        }
        for nid in &batch.node_ids {
            if !node_ids.contains(nid.as_str()) {
                out.push(p_issue(
                    IssueSeverity::Error,
                    "PROCGEN_NODE_MISSING",
                    format!("{path}.nodeIds"),
                    format!("جسم «{nid}» که ساخت ساخته بود در صحنه نیست."),
                    format!("Generated node \"{nid}\" is missing from the scene."),
                ));
                break;
            }
        }
        if batch.node_ids.len() > caps.max_nodes || batch.stats.nodes > caps.max_nodes {
            out.push(p_issue(
                IssueSeverity::Error,
                "PROCGEN_BUDGET",
                format!("{path}.stats.nodes"),
                format!(
                    "دستهٔ ساخت {} جسم داره که از سقف {} پریست {} بیشتره.",
                    batch.stats.nodes.max(batch.node_ids.len()),
                    caps.max_nodes,
                    crate::validate::preset_name_fa(batch.preset)
                ),
                format!(
                    "Procedural batch has {} entities, over the {} preset cap of {}.",
                    batch.stats.nodes.max(batch.node_ids.len()),
                    crate::validate::preset_name_en(batch.preset),
                    caps.max_nodes
                ),
            ));
        }
        if batch.stats.estimated_triangles > caps.max_triangles {
            out.push(p_issue(
                IssueSeverity::Warning,
                "PROCGEN_TRIANGLES",
                format!("{path}.stats.estimatedTriangles"),
                format!(
                    "برآورد مثلث‌های این دسته ({}) از سقف {} پریست بیشتره؛ با پریست قوی‌تر یا چگالی کمتر دوباره بساز.",
                    batch.stats.estimated_triangles, caps.max_triangles
                ),
                format!(
                    "This batch estimates {} triangles, over the preset cap of {}; regenerate with a stronger preset or lower density.",
                    batch.stats.estimated_triangles, caps.max_triangles
                ),
            ));
        }
        for (wfa, wen) in batch.warnings_fa.iter().zip(batch.warnings_en.iter()) {
            out.push(p_issue(
                IssueSeverity::Warning,
                "PROCGEN_CAPPED",
                format!("{path}.warnings"),
                wfa.clone(),
                wen.clone(),
            ));
        }
    }
    out
}
