#![allow(clippy::field_reassign_with_default)]
//! Stage 18 enemy AI and navigation: deterministic walk-grid navmesh from
//! level IR, enemy archetypes/senses/difficulty, validation and library data.

use crate::types::{budget_for, Component, NodeKind, Preset, Project, Scene};
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

pub const ENEMY_ARCHETYPES: [&str; 4] = ["patroller", "chaser", "guard", "ranged"];
pub const ALERT_STATES: [&str; 3] = ["idle", "suspicious", "combat"];
pub const AI_PRIMITIVES: [&str; 5] = ["patrol", "search", "chase", "attack", "ranged_attack"];
pub const NAV_MAX_CELLS: usize = 160;

fn default_true() -> bool {
    true
}
fn default_speed() -> f64 {
    2.0
}
fn default_chase_speed() -> f64 {
    3.6
}
fn default_patrol_wait() -> f64 {
    1.0
}
fn default_sight_radius() -> f64 {
    12.0
}
fn default_sight_cone() -> f64 {
    70.0
}
fn default_hearing_radius() -> f64 {
    6.0
}
fn default_memory() -> f64 {
    4.0
}
fn default_reaction() -> f64 {
    0.45
}
fn default_accuracy() -> f64 {
    0.8
}
fn default_damage() -> f64 {
    10.0
}
fn default_attack_range() -> f64 {
    1.7
}
fn default_attack_cooldown() -> f64 {
    1.4
}
fn default_agent_radius() -> f64 {
    0.45
}
fn default_agent_height() -> f64 {
    1.8
}
fn default_cell_size() -> f64 {
    0.5
}
fn default_cell_height() -> f64 {
    0.25
}
fn default_max_climb() -> f64 {
    0.5
}
fn default_time_slice() -> f64 {
    0.35
}
fn default_lod_distance() -> f64 {
    35.0
}
fn default_separation() -> f64 {
    1.4
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnemySenses {
    #[serde(default = "default_sight_radius")]
    pub sight_radius: f64,
    #[serde(default = "default_sight_cone")]
    pub sight_cone_deg: f64,
    #[serde(default = "default_hearing_radius")]
    pub hearing_radius: f64,
    #[serde(default = "default_memory")]
    pub memory_secs: f64,
    #[serde(default = "default_reaction")]
    pub reaction_secs: f64,
}

impl Default for EnemySenses {
    fn default() -> Self {
        Self {
            sight_radius: default_sight_radius(),
            sight_cone_deg: default_sight_cone(),
            hearing_radius: default_hearing_radius(),
            memory_secs: default_memory(),
            reaction_secs: default_reaction(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnemyDifficulty {
    #[serde(default = "default_accuracy")]
    pub accuracy: f64,
    #[serde(default = "default_damage")]
    pub damage: f64,
    #[serde(default = "default_attack_range")]
    pub attack_range: f64,
    #[serde(default = "default_attack_cooldown")]
    pub attack_cooldown: f64,
    #[serde(default = "default_enemy_damage_type")]
    pub damage_type: String,
    #[serde(default = "default_telegraph_secs")]
    pub telegraph_secs: f64,
}

fn default_enemy_damage_type() -> String {
    "physical".into()
}
fn default_telegraph_secs() -> f64 {
    0.35
}

impl Default for EnemyDifficulty {
    fn default() -> Self {
        Self {
            accuracy: default_accuracy(),
            damage: default_damage(),
            attack_range: default_attack_range(),
            attack_cooldown: default_attack_cooldown(),
            damage_type: default_enemy_damage_type(),
            telegraph_secs: default_telegraph_secs(),
        }
    }
}

/// Global difficulty knobs exposed to generated GameState as the variables
/// `ai_reaction_time`, `ai_accuracy` and `ai_damage` (user variables with the
/// same names override these defaults).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiDifficulty {
    #[serde(default = "default_reaction")]
    pub reaction_secs: f64,
    #[serde(default = "default_accuracy")]
    pub accuracy: f64,
    #[serde(default = "default_damage_multiplier")]
    pub damage_multiplier: f64,
}

fn default_damage_multiplier() -> f64 {
    1.0
}

impl Default for AiDifficulty {
    fn default() -> Self {
        Self {
            reaction_secs: default_reaction(),
            accuracy: default_accuracy(),
            damage_multiplier: default_damage_multiplier(),
        }
    }
}

pub const AI_DIFFICULTY_VARIABLES: [(&str, &str, &str); 3] = [
    (
        "ai_reaction_time",
        "زمان واکنش دشمن (ثانیه)",
        "Enemy reaction time (seconds)",
    ),
    (
        "ai_accuracy",
        "دقت دشمن (۰ تا ۱)",
        "Enemy accuracy (0 to 1)",
    ),
    ("ai_damage", "ضریب آسیب دشمن", "Enemy damage multiplier"),
];

/// Difficulty defaults exposed as GameState variables when AI is present.
pub fn difficulty_variables(
    project: &Project,
) -> Vec<(&'static str, f64, &'static str, &'static str)> {
    vec![
        (
            AI_DIFFICULTY_VARIABLES[0].0,
            project.ai.difficulty.reaction_secs,
            AI_DIFFICULTY_VARIABLES[0].1,
            AI_DIFFICULTY_VARIABLES[0].2,
        ),
        (
            AI_DIFFICULTY_VARIABLES[1].0,
            project.ai.difficulty.accuracy,
            AI_DIFFICULTY_VARIABLES[1].1,
            AI_DIFFICULTY_VARIABLES[1].2,
        ),
        (
            AI_DIFFICULTY_VARIABLES[2].0,
            project.ai.difficulty.damage_multiplier,
            AI_DIFFICULTY_VARIABLES[2].1,
            AI_DIFFICULTY_VARIABLES[2].2,
        ),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnemyAgent {
    pub id: String,
    pub node_id: String,
    #[serde(default = "default_archetype")]
    pub archetype: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default = "default_chase_speed")]
    pub chase_speed: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patrol_points: Vec<[f64; 3]>,
    #[serde(default = "default_true")]
    pub patrol_loop: bool,
    #[serde(default = "default_patrol_wait")]
    pub patrol_wait_secs: f64,
    #[serde(default)]
    pub senses: EnemySenses,
    #[serde(default)]
    pub difficulty: EnemyDifficulty,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brain: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_point: Option<[f64; 3]>,
    #[serde(default = "default_lod_distance")]
    pub lod_distance: f64,
    #[serde(default = "default_separation")]
    pub separation_radius: f64,
    #[serde(default = "default_enemy_health")]
    pub max_health: f64,
    #[serde(default)]
    pub armor: f64,
}

fn default_enemy_health() -> f64 {
    100.0
}

fn default_archetype() -> String {
    "patroller".into()
}

impl Default for EnemyAgent {
    fn default() -> Self {
        let mut e = archetype_agent("patroller");
        e.id = String::new();
        e.node_id = String::new();
        e
    }
}

pub fn archetype_agent(archetype: &str) -> EnemyAgent {
    let mut e = EnemyAgent {
        id: String::new(),
        node_id: String::new(),
        archetype: archetype.to_string(),
        enabled: true,
        speed: default_speed(),
        chase_speed: default_chase_speed(),
        patrol_points: Vec::new(),
        patrol_loop: true,
        patrol_wait_secs: default_patrol_wait(),
        senses: EnemySenses::default(),
        difficulty: EnemyDifficulty::default(),
        brain: Vec::new(),
        goal_point: None,
        lod_distance: default_lod_distance(),
        separation_radius: default_separation(),
        max_health: default_enemy_health(),
        armor: 0.0,
    };
    match archetype {
        "chaser" => {
            e.speed = 2.4;
            e.chase_speed = 4.2;
            e.senses.sight_radius = 15.0;
            e.senses.sight_cone_deg = 90.0;
            e.senses.hearing_radius = 8.0;
            e.senses.memory_secs = 5.0;
            e.brain = vec!["patrol".into(), "chase".into(), "attack".into()];
        }
        "guard" => {
            e.speed = 1.7;
            e.chase_speed = 3.2;
            e.senses.sight_radius = 13.0;
            e.senses.sight_cone_deg = 110.0;
            e.senses.hearing_radius = 7.0;
            e.senses.memory_secs = 6.0;
            e.difficulty.attack_range = 2.0;
            e.brain = vec!["search".into(), "chase".into(), "attack".into()];
        }
        "ranged" => {
            e.speed = 1.6;
            e.chase_speed = 2.8;
            e.senses.sight_radius = 18.0;
            e.senses.sight_cone_deg = 75.0;
            e.senses.hearing_radius = 7.0;
            e.senses.memory_secs = 5.0;
            e.senses.reaction_secs = 0.6;
            e.difficulty.attack_range = 10.0;
            e.difficulty.attack_cooldown = 2.0;
            e.difficulty.accuracy = 0.72;
            e.difficulty.damage = 8.0;
            e.brain = vec!["search".into(), "chase".into(), "ranged_attack".into()];
        }
        _ => {
            e.brain = vec!["patrol".into(), "search".into()];
        }
    }
    e
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OffMeshLink {
    pub id: String,
    pub from: [f64; 3],
    pub to: [f64; 3],
    #[serde(default = "default_true")]
    pub bidirectional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NavMeshConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_agent_radius")]
    pub agent_radius: f64,
    #[serde(default = "default_agent_height")]
    pub agent_height: f64,
    #[serde(default = "default_cell_size")]
    pub cell_size: f64,
    #[serde(default = "default_cell_height")]
    pub cell_height: f64,
    #[serde(default = "default_max_climb")]
    pub max_climb: f64,
    #[serde(default = "default_true")]
    pub bake_on_start: bool,
    #[serde(default = "default_time_slice")]
    pub time_slice_secs: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off_mesh_links: Vec<OffMeshLink>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub baked_signature: String,
}

impl Default for NavMeshConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            agent_radius: default_agent_radius(),
            agent_height: default_agent_height(),
            cell_size: default_cell_size(),
            cell_height: default_cell_height(),
            max_climb: default_max_climb(),
            bake_on_start: true,
            time_slice_secs: default_time_slice(),
            off_mesh_links: Vec::new(),
            baked_signature: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiConfig {
    #[serde(default)]
    pub nav: NavMeshConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enemies: Vec<EnemyAgent>,
    #[serde(default)]
    pub difficulty: AiDifficulty,
}

impl AiConfig {
    pub fn is_default(&self) -> bool {
        self.enemies.is_empty()
            && self.nav == NavMeshConfig::default()
            && self.difficulty == AiDifficulty::default()
    }
    pub fn has_ai(&self) -> bool {
        !self.enemies.is_empty()
    }
}

pub fn enemy_budget(preset: Preset) -> usize {
    budget_for(preset).max_enemies as usize
}

// ---------------------------------------------------------------------------
// Deterministic walk-grid navmesh from level IR
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WalkBox {
    pub min_x: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_z: f64,
    pub top_y: f64,
    pub height: f64,
    #[serde(default)]
    pub top_center: [f64; 3],
    #[serde(default)]
    pub normal: [f64; 3],
}

impl WalkBox {
    /// Surface height at a world x/z inside this box's top face.
    pub fn top_at(&self, x: f64, z: f64) -> f64 {
        let ny = self.normal[1];
        if ny.abs() < 0.2 {
            return self.top_y;
        }
        self.top_center[1]
            - (self.normal[0] * (x - self.top_center[0])
                + self.normal[2] * (z - self.top_center[2]))
                / ny
    }
}

/// Static collider tops from scene/monster-free IR. Deterministic order.
pub fn walk_boxes(project: &Project, scene: &Scene) -> Vec<WalkBox> {
    let expanded =
        crate::level::expand_scene_nodes(project, scene).unwrap_or_else(|_| scene.nodes.clone());
    let mut nodes: Vec<&crate::types::Node> = expanded.iter().collect();
    nodes.sort_by(|a, b| a.id.cmp(&b.id));
    let mut out = Vec::new();
    for node in nodes {
        if !node.visible
            || matches!(
                node.kind,
                NodeKind::Trigger
                    | NodeKind::Character
                    | NodeKind::Enemy
                    | NodeKind::Collectible
                    | NodeKind::Spawn
                    | NodeKind::Checkpoint
            )
        {
            continue;
        }
        if let Some(Component::RigidBody { body_type, .. }) = node
            .components
            .iter()
            .find(|c| matches!(c, Component::RigidBody { .. }))
        {
            if body_type != "static" {
                continue;
            }
        }
        let world = crate::level::world_transform_of(&expanded, &node.id);
        let rot = crate::level::rotation_matrix(world.rotation_euler_deg);
        for c in &node.components {
            if let Component::Collider {
                shape,
                size,
                radius,
                height,
                trigger: false,
                ..
            } = c
            {
                let sx = world.scale[0].abs().max(0.01);
                let sy = world.scale[1].abs().max(0.01);
                let sz = world.scale[2].abs().max(0.01);
                let (hx, hy, hz) = match shape.as_str() {
                    "box" | "plane" | "ramp" => (
                        size[0].abs() * sx * 0.5,
                        size[1].abs() * sy * 0.5,
                        size[2].abs() * sz * 0.5,
                    ),
                    "capsule" | "cylinder" => (
                        radius.abs() * sx,
                        height.abs() * sy * 0.5,
                        radius.abs() * sz,
                    ),
                    "sphere" => (radius.abs() * sx, radius.abs() * sy, radius.abs() * sz),
                    _ => (
                        size[0].abs() * sx * 0.5,
                        size[1].abs() * sy * 0.5,
                        size[2].abs() * sz * 0.5,
                    ),
                };
                if hx <= 0.0001 || hy <= 0.0001 || hz <= 0.0001 {
                    continue;
                }
                let p = world.position;
                // World-space AABB of the oriented box.
                let mut min_x = f64::INFINITY;
                let mut max_x = f64::NEG_INFINITY;
                let mut min_z = f64::INFINITY;
                let mut max_z = f64::NEG_INFINITY;
                for ix in [-1.0f64, 1.0] {
                    for iy in [-1.0f64, 1.0] {
                        for iz in [-1.0f64, 1.0] {
                            let lx = ix * hx;
                            let ly = iy * hy;
                            let lz = iz * hz;
                            let wx = p[0] + rot[0][0] * lx + rot[0][1] * ly + rot[0][2] * lz;
                            let wz = p[2] + rot[2][0] * lx + rot[2][1] * ly + rot[2][2] * lz;
                            min_x = min_x.min(wx);
                            max_x = max_x.max(wx);
                            min_z = min_z.min(wz);
                            max_z = max_z.max(wz);
                        }
                    }
                }
                // Top face centre and normal in world space.
                let top_center = [
                    p[0] + rot[0][1] * hy,
                    p[1] + rot[1][1] * hy,
                    p[2] + rot[2][1] * hy,
                ];
                let normal = [rot[0][1], rot[1][1], rot[2][1]];
                if normal[1] < 0.35 {
                    continue;
                }
                out.push(WalkBox {
                    min_x,
                    max_x,
                    min_z,
                    max_z,
                    top_y: top_center[1],
                    height: hy * 2.0,
                    top_center,
                    normal,
                });
            }
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WalkGrid {
    pub sign_x: i32,
    pub sign_z: i32,
    pub min_x: f64,
    pub min_z: f64,
    pub cell: f64,
    pub max_climb: f64,
    pub width: usize,
    pub height: usize,
    pub ground_y: Vec<f64>,
    pub walkable: Vec<bool>,
    pub signature: String,
}

impl WalkGrid {
    pub fn cell_of(&self, p: [f64; 3]) -> Option<(usize, usize)> {
        let gx = ((p[0] - self.min_x) / self.cell).floor() as i64;
        let gz = ((p[2] - self.min_z) / self.cell).floor() as i64;
        if gx < 0 || gz < 0 || gx >= self.width as i64 || gz >= self.height as i64 {
            return None;
        }
        Some((gx as usize, gz as usize))
    }
    pub fn idx(&self, x: usize, z: usize) -> usize {
        z * self.width + x
    }
    pub fn point_on_navmesh(&self, p: [f64; 3]) -> bool {
        match self.cell_of(p) {
            Some((x, z)) => {
                let i = self.idx(x, z);
                self.walkable[i] && (p[1] - self.ground_y[i]).abs() <= 2.0
            }
            None => false,
        }
    }
    pub fn reachable(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let (Some((sx, sz)), Some((tx, tz))) = (self.cell_of(a), self.cell_of(b)) else {
            return false;
        };
        if !self.walkable[self.idx(sx, sz)] || !self.walkable[self.idx(tx, tz)] {
            return false;
        }
        if (sx, sz) == (tx, tz) {
            return true;
        }
        let mut seen = vec![false; self.width * self.height];
        let mut queue = VecDeque::new();
        seen[self.idx(sx, sz)] = true;
        queue.push_back((sx, sz));
        while let Some((x, z)) = queue.pop_front() {
            for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                    continue;
                }
                let (nx, nz) = (nx as usize, nz as usize);
                let i = self.idx(nx, nz);
                let from = self.idx(x, z);
                if self.walkable[i]
                    && !seen[i]
                    && (self.ground_y[i] - self.ground_y[from]).abs() <= self.max_climb + 1e-6
                {
                    seen[i] = true;
                    if (nx, nz) == (tx, tz) {
                        return true;
                    }
                    queue.push_back((nx, nz));
                }
            }
        }
        false
    }
    pub fn walkable_cells(&self) -> usize {
        self.walkable.iter().filter(|w| **w).count()
    }

    /// Deterministic BFS path between two world positions (cell-centre points).
    pub fn find_path(&self, a: [f64; 3], b: [f64; 3]) -> Option<Vec<[f64; 3]>> {
        let (sx, sz) = self.cell_of(a)?;
        let (tx, tz) = self.cell_of(b)?;
        let start = self.idx(sx, sz);
        let goal = self.idx(tx, tz);
        if !self.walkable[start] || !self.walkable[goal] {
            return None;
        }
        let n = self.width * self.height;
        let mut prev = vec![usize::MAX; n];
        let mut seen = vec![false; n];
        let mut queue = VecDeque::new();
        seen[start] = true;
        queue.push_back((sx, sz));
        let mut found = start == goal;
        while let Some((x, z)) = queue.pop_front() {
            if found {
                break;
            }
            let from = self.idx(x, z);
            for (dx, dz) in [
                (-1i32, 0i32),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let nx = x as i32 + dx;
                let nz = z as i32 + dz;
                if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                    continue;
                }
                let (nx, nz) = (nx as usize, nz as usize);
                let i = self.idx(nx, nz);
                if !self.walkable[i] || seen[i] {
                    continue;
                }
                if (self.ground_y[i] - self.ground_y[from]).abs() > self.max_climb + 1e-6 {
                    continue;
                }
                // Do not cut corners diagonally through blocked cells.
                if dx != 0 && dz != 0 {
                    let ox = self.idx((x as i32 + dx) as usize, z);
                    let oz = self.idx(x, (z as i32 + dz) as usize);
                    if !self.walkable[ox] || !self.walkable[oz] {
                        continue;
                    }
                }
                seen[i] = true;
                prev[i] = from;
                if i == goal {
                    found = true;
                    break;
                }
                queue.push_back((nx, nz));
            }
        }
        if !found {
            return None;
        }
        let mut cells = Vec::new();
        let mut cur = goal;
        loop {
            let x = cur % self.width;
            let z = cur / self.width;
            cells.push([
                self.min_x + (x as f64 + 0.5) * self.cell,
                self.ground_y[cur],
                self.min_z + (z as f64 + 0.5) * self.cell,
            ]);
            if cur == start {
                break;
            }
            cur = prev[cur];
            if cur == usize::MAX {
                return None;
            }
        }
        cells.reverse();
        Some(cells)
    }

    /// Closest walkable cell centre to a world position (deterministic scan).
    pub fn closest_walkable(&self, p: [f64; 3]) -> Option<[f64; 3]> {
        let mut best: Option<([f64; 3], f64)> = None;
        for z in 0..self.height {
            for x in 0..self.width {
                let i = self.idx(x, z);
                if !self.walkable[i] {
                    continue;
                }
                let c = [
                    self.min_x + (x as f64 + 0.5) * self.cell,
                    self.ground_y[i],
                    self.min_z + (z as f64 + 0.5) * self.cell,
                ];
                let dx = c[0] - p[0];
                let dz = c[2] - p[2];
                let dy = c[1] - p[1];
                let d = dx * dx + dz * dz + dy * dy * 0.01;
                if d <= self.cell * self.cell * 0.5 {
                    return Some(c);
                }
                if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                    best = Some((c, d));
                }
            }
        }
        best.map(|(c, _)| c)
    }
}

pub fn navmesh_signature(project: &Project, scene: &Scene, nav: &NavMeshConfig) -> String {
    let boxes = walk_boxes(project, scene);
    let payload = serde_json::json!({
        "boxes": boxes,
        "agentRadius": nav.agent_radius,
        "agentHeight": nav.agent_height,
        "cellSize": nav.cell_size,
        "cellHeight": nav.cell_height,
        "maxClimb": nav.max_climb,
        "offMesh": nav.off_mesh_links,
    });
    let text = serde_json::to_string(&payload).unwrap_or_default();
    crate::hash_bytes(text.as_bytes())
}

pub fn bake_walk_grid(project: &Project, scene: &Scene, nav: &NavMeshConfig) -> WalkGrid {
    let boxes = walk_boxes(project, scene);
    let signature = navmesh_signature(project, scene, nav);
    let (mut min_x, mut min_z, mut max_x, mut max_z) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for b in &boxes {
        min_x = min_x.min(b.min_x);
        min_z = min_z.min(b.min_z);
        max_x = max_x.max(b.max_x);
        max_z = max_z.max(b.max_z);
    }
    if !min_x.is_finite() || max_x <= min_x || max_z <= min_z {
        return WalkGrid {
            sign_x: 1,
            sign_z: 1,
            min_x: 0.0,
            min_z: 0.0,
            cell: nav.cell_size.max(0.25),
            max_climb: nav.max_climb.max(0.1),
            width: 0,
            height: 0,
            ground_y: Vec::new(),
            walkable: Vec::new(),
            signature,
        };
    }
    let mut cell = nav.cell_size.clamp(0.2, 4.0);
    let span_x = max_x - min_x;
    let span_z = max_z - min_z;
    let max_span = span_x.max(span_z);
    if max_span / cell > NAV_MAX_CELLS as f64 {
        cell = max_span / NAV_MAX_CELLS as f64;
    }
    let width = ((span_x / cell).ceil() as usize).clamp(1, NAV_MAX_CELLS);
    let height = ((span_z / cell).ceil() as usize).clamp(1, NAV_MAX_CELLS);
    let mut ground_y = vec![f64::NAN; width * height];
    let mut walkable = vec![false; width * height];
    for gz in 0..height {
        for gx in 0..width {
            let cx = min_x + (gx as f64 + 0.5) * cell;
            let cz = min_z + (gz as f64 + 0.5) * cell;
            let mut best: Option<f64> = None;
            for b in &boxes {
                if cx >= b.min_x && cx <= b.max_x && cz >= b.min_z && cz <= b.max_z {
                    let top = b.top_at(cx, cz);
                    best = Some(best.map_or(top, |prev| prev.max(top)));
                }
            }
            let i = gz * width + gx;
            if let Some(top) = best {
                ground_y[i] = top;
                walkable[i] = true;
            } else {
                ground_y[i] = 0.0;
            }
        }
    }
    WalkGrid {
        sign_x: 1,
        sign_z: 1,
        min_x,
        min_z,
        cell,
        max_climb: nav.max_climb.max(0.05),
        width,
        height,
        ground_y,
        walkable,
        signature,
    }
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn issue(
    severity: IssueSeverity,
    code: &str,
    node_id: Option<String>,
    path: String,
    fa: String,
    en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        node_id,
        path,
        message_fa: fa,
        message_en: en,
    }
}

pub fn validate_ai(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let cfg = &project.ai;
    let nav = &cfg.nav;
    if !nav.agent_radius.is_finite() || !(0.1..=5.0).contains(&nav.agent_radius) {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_RANGE",
            None,
            "ai.nav.agentRadius".into(),
            "شعاع عامل مسیر باید بین ۰٫۱ تا ۵ متر باشه.".into(),
            "Navmesh agent radius must be between 0.1 and 5 metres.".into(),
        ));
    }
    if !nav.agent_height.is_finite() || !(0.5..=6.0).contains(&nav.agent_height) {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_RANGE",
            None,
            "ai.nav.agentHeight".into(),
            "قد عامل مسیر باید بین ۰٫۵ تا ۶ متر باشه.".into(),
            "Navmesh agent height must be between 0.5 and 6 metres.".into(),
        ));
    }
    if !nav.cell_size.is_finite() || !(0.1..=2.0).contains(&nav.cell_size) {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_RANGE",
            None,
            "ai.nav.cellSize".into(),
            "اندازهٔ خانهٔ نقشهٔ مسیر باید بین ۰٫۱ تا ۲ متر باشه.".into(),
            "Navmesh cell size must be between 0.1 and 2 metres.".into(),
        ));
    }
    if !nav.cell_height.is_finite() || !(0.05..=1.0).contains(&nav.cell_height) {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_RANGE",
            None,
            "ai.nav.cellHeight".into(),
            "ارتفاع خانهٔ نقشهٔ مسیر باید بین ۰٫۰۵ تا ۱ متر باشه.".into(),
            "Navmesh cell height must be between 0.05 and 1 metre.".into(),
        ));
    }
    if !nav.max_climb.is_finite() || !(0.0..=2.0).contains(&nav.max_climb) {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_RANGE",
            None,
            "ai.nav.maxClimb".into(),
            "حد بالا رفتن پله باید بین ۰ تا ۲ متر باشه.".into(),
            "Max climb must be between 0 and 2 metres.".into(),
        ));
    }
    if !nav.time_slice_secs.is_finite() || !(0.05..=5.0).contains(&nav.time_slice_secs) {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_RANGE",
            None,
            "ai.nav.timeSliceSecs".into(),
            "فاصلهٔ به‌روزرسانی مسیر باید بین ۰٫۰۵ تا ۵ ثانیه باشه.".into(),
            "Path update slice must be between 0.05 and 5 seconds.".into(),
        ));
    }
    if !cfg.enemies.is_empty() && !nav.enabled {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_NAV_DISABLED",
            None,
            "ai.nav.enabled".into(),
            "وقتی دشمن توی صحنه هست، نقشهٔ مسیر باید روشن باشه؛ وگرنه دشمن راه پیدا نمی‌کنه.".into(),
            "Navigation must stay enabled while enemies exist in the scene, otherwise they cannot path.".into(),
        ));
    }
    let gd = &cfg.difficulty;
    if !gd.reaction_secs.is_finite()
        || !(0.0..=10.0).contains(&gd.reaction_secs)
        || !gd.accuracy.is_finite()
        || !(0.0..=1.0).contains(&gd.accuracy)
        || !gd.damage_multiplier.is_finite()
        || !(0.0..=100.0).contains(&gd.damage_multiplier)
    {
        issues.push(issue(
            IssueSeverity::Error,
            "AI_DIFFICULTY_RANGE",
            None,
            "ai.difficulty".into(),
            "تنظیم سختی کلی (زمان واکنش، دقت و ضریب آسیب) بیرون از محدوده‌ست.".into(),
            "Global difficulty (reaction time, accuracy or damage multiplier) is outside the allowed range.".into(),
        ));
    }
    let mut link_ids = BTreeSet::new();
    for link in &nav.off_mesh_links {
        if link.id.trim().is_empty() || !link_ids.insert(link.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_OFFMESH_ID",
                None,
                "ai.nav.offMeshLinks".into(),
                "شناسهٔ پیوند خارج‌شبکه خالی یا تکراریه.".into(),
                "Off-mesh link id is empty or duplicated.".into(),
            ));
        }
        if !link.from.iter().all(|v| v.is_finite()) || !link.to.iter().all(|v| v.is_finite()) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_OFFMESH_LINK",
                None,
                format!("ai.nav.offMeshLinks[{}]", link.id),
                format!("مختصات پیوند «{}» معتبر نیست.", link.id),
                format!("Off-mesh link \"{}\" coordinates are invalid.", link.id),
            ));
        }
    }
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let node_kinds: std::collections::BTreeMap<&str, NodeKind> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| (n.id.as_str(), n.kind)))
        .collect();
    let scene_for_enemy = |node_id: &str| -> Option<&Scene> {
        project
            .scenes
            .iter()
            .find(|s| s.nodes.iter().any(|n| n.id == node_id))
    };
    let grids: Vec<(String, WalkGrid)> = if cfg.enemies.is_empty() {
        Vec::new()
    } else {
        project
            .scenes
            .iter()
            .map(|sc| (sc.id.clone(), bake_walk_grid(project, sc, nav)))
            .collect()
    };
    let mut enemy_ids = BTreeSet::new();
    let mut enemy_nodes = BTreeSet::new();
    for (i, e) in cfg.enemies.iter().enumerate() {
        let path = format!("ai.enemies[{i}]");
        if e.id.trim().is_empty() || !enemy_ids.insert(e.id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_ENEMY_ID",
                Some(e.node_id.clone()),
                format!("{path}.id"),
                format!("شناسهٔ دشمن «{}» خالی یا تکراریه.", e.id),
                format!("Enemy id \"{}\" is empty or duplicated.", e.id),
            ));
        }
        if !node_ids.contains(e.node_id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_ENEMY_NODE",
                Some(e.node_id.clone()),
                format!("{path}.nodeId"),
                format!("دشمن «{}» به جسمی وصل نیست که در صحنه باشه.", e.id),
                format!(
                    "Enemy \"{}\" is not attached to an entity in the scene.",
                    e.id
                ),
            ));
            continue;
        }
        if !enemy_nodes.insert(e.node_id.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_ENEMY_DUPLICATE_NODE",
                Some(e.node_id.clone()),
                format!("{path}.nodeId"),
                "برای یک جسم فقط یک مغز دشمن می‌شه گذاشت.".into(),
                "An entity can only have one enemy brain.".into(),
            ));
        }
        if node_kinds.get(e.node_id.as_str()).copied() != Some(NodeKind::Enemy) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_ENEMY_NODE_KIND",
                Some(e.node_id.clone()),
                format!("{path}.nodeId"),
                format!("جسم دشمن «{}» باید از نوع دشمن (Enemy) باشه.", e.id),
                format!("Enemy \"{}\" must target an entity of kind Enemy.", e.id),
            ));
        }
        if !ENEMY_ARCHETYPES.contains(&e.archetype.as_str()) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_ARCHETYPE",
                Some(e.node_id.clone()),
                format!("{path}.archetype"),
                format!("نوع دشمن «{}» شناخته نشد؛ باید patroller، chaser، guard یا ranged باشه.", e.archetype),
                format!("Enemy archetype \"{}\" is not recognised; use patroller, chaser, guard or ranged.", e.archetype),
            ));
        }
        for b in &e.brain {
            if !AI_PRIMITIVES.contains(&b.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "AI_BRAIN_PRIMITIVE",
                    Some(e.node_id.clone()),
                    format!("{path}.brain"),
                    format!("کار اولیهٔ مغز «{b}» شناخته نشد."),
                    format!("Brain primitive \"{b}\" is not recognised."),
                ));
            }
        }
        if !e.speed.is_finite() || !(0.1..=20.0).contains(&e.speed) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_SPEED_RANGE",
                Some(e.node_id.clone()),
                format!("{path}.speed"),
                "سرعت گشت دشمن باید بین ۰٫۱ تا ۲۰ متر بر ثانیه باشه.".into(),
                "Enemy patrol speed must be between 0.1 and 20 m/s.".into(),
            ));
        }
        if !e.chase_speed.is_finite() || !(0.1..=20.0).contains(&e.chase_speed) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_SPEED_RANGE",
                Some(e.node_id.clone()),
                format!("{path}.chaseSpeed"),
                "سرعت تعقیب دشمن باید بین ۰٫۱ تا ۲۰ متر بر ثانیه باشه.".into(),
                "Enemy chase speed must be between 0.1 and 20 m/s.".into(),
            ));
        }
        let s = &e.senses;
        if !s.sight_radius.is_finite()
            || !(1.0..=100.0).contains(&s.sight_radius)
            || !s.sight_cone_deg.is_finite()
            || !(10.0..=180.0).contains(&s.sight_cone_deg)
            || !s.hearing_radius.is_finite()
            || !(0.0..=50.0).contains(&s.hearing_radius)
            || !s.memory_secs.is_finite()
            || !(0.0..=60.0).contains(&s.memory_secs)
            || !s.reaction_secs.is_finite()
            || !(0.0..=10.0).contains(&s.reaction_secs)
        {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_SENSES_RANGE",
                Some(e.node_id.clone()),
                format!("{path}.senses"),
                "تنظیمات حس دشمن (دید، زاویه، شنوایی، حافظه یا زمان واکنش) بیرون از محدوده‌ست.".into(),
                "Enemy senses (sight, cone, hearing, memory or reaction) are outside the allowed range.".into(),
            ));
        }
        let d = &e.difficulty;
        if !d.accuracy.is_finite()
            || !(0.0..=1.0).contains(&d.accuracy)
            || !d.damage.is_finite()
            || !(0.0..=1000.0).contains(&d.damage)
            || !d.attack_range.is_finite()
            || !(0.2..=50.0).contains(&d.attack_range)
            || !d.attack_cooldown.is_finite()
            || !(0.1..=60.0).contains(&d.attack_cooldown)
            || d.damage_type.trim().is_empty()
            || !d.telegraph_secs.is_finite()
            || !(0.0..=5.0).contains(&d.telegraph_secs)
            || !e.max_health.is_finite()
            || !(1.0..=100000.0).contains(&e.max_health)
            || !e.armor.is_finite()
            || !(0.0..=100000.0).contains(&e.armor)
        {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_DIFFICULTY_RANGE",
                Some(e.node_id.clone()),
                format!("{path}.difficulty"),
                "تنظیمات سختی دشمن (دقت، آسیب، برد حمله یا فاصلهٔ حمله) بیرون از محدوده‌ست.".into(),
                "Enemy difficulty (accuracy, damage, attack range or cooldown) is outside the allowed range.".into(),
            ));
        }
        if e.patrol_points.len() > 16 {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_PATROL_TOO_LONG",
                Some(e.node_id.clone()),
                format!("{path}.patrolPoints"),
                "مسیر گشت دشمن حداکثر ۱۶ نقطه می‌تونه داشته باشه.".into(),
                "An enemy patrol route supports at most 16 points.".into(),
            ));
        }
        if e.archetype == "patroller" && e.patrol_points.len() < 2 {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_PATROL_REQUIRED",
                Some(e.node_id.clone()),
                format!("{path}.patrolPoints"),
                format!(
                    "دشمن گشتی «{}» حداقل دو نقطهٔ گشت لازم داره تا بین‌شون رفت‌وبرگشت کنه.",
                    e.id
                ),
                format!(
                    "Patroller \"{}\" needs at least two patrol points to walk between.",
                    e.id
                ),
            ));
        }
        if !e
            .patrol_points
            .iter()
            .all(|p| p.iter().all(|v| v.is_finite()))
            || e.goal_point
                .map(|p| !p.iter().all(|v| v.is_finite()))
                .unwrap_or(false)
        {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_PATROL_POINT",
                Some(e.node_id.clone()),
                format!("{path}.patrolPoints"),
                "مختصات نقطهٔ گشت یا هدف دشمن عدد معتبر نیست.".into(),
                "Enemy patrol or goal coordinates are not finite numbers.".into(),
            ));
            continue;
        }
        if !e.patrol_wait_secs.is_finite() || !(0.0..=60.0).contains(&e.patrol_wait_secs) {
            issues.push(issue(
                IssueSeverity::Error,
                "AI_PATROL_WAIT",
                Some(e.node_id.clone()),
                format!("{path}.patrolWaitSecs"),
                "توقف بین نقطه‌های گشت باید بین ۰ تا ۶۰ ثانیه باشه.".into(),
                "Patrol wait must be between 0 and 60 seconds.".into(),
            ));
        }
        if let Some(scene) = scene_for_enemy(&e.node_id) {
            let Some(grid) = grids
                .iter()
                .find(|(sid, _)| sid == &scene.id)
                .map(|(_, g)| g)
            else {
                continue;
            };
            let start_pos = scene
                .nodes
                .iter()
                .find(|n| n.id == e.node_id)
                .map(|n| n.transform.position)
                .unwrap_or([0.0, 0.0, 0.0]);
            if !grid.point_on_navmesh(start_pos) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "AI_ENEMY_OFF_NAV",
                    Some(e.node_id.clone()),
                    format!("{path}.nodeId"),
                    format!(
                        "خود دشمن «{}» روی نقشهٔ مسیر نیست؛ جاش رو روی زمین صاف بگذار.",
                        e.id
                    ),
                    format!(
                        "Enemy \"{}\" itself is off the navmesh; place it on walkable ground.",
                        e.id
                    ),
                ));
            }
            let mut prev = start_pos;
            for (pi, pt) in e.patrol_points.iter().enumerate() {
                if !grid.point_on_navmesh(*pt) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "AI_PATROL_OFF_NAV",
                        Some(e.node_id.clone()),
                        format!("{path}.patrolPoints[{pi}]"),
                        format!(
                            "نقطهٔ گشت {} دشمن «{}» روی نقشهٔ مسیر نیست؛ جاش رو روی زمین صاف بگذار.",
                            pi + 1,
                            e.id
                        ),
                        format!(
                            "Patrol point {} of enemy \"{}\" is off the navmesh; place it on walkable ground.",
                            pi + 1,
                            e.id
                        ),
                    ));
                } else if !grid.reachable(prev, *pt) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "AI_UNREACHABLE",
                        Some(e.node_id.clone()),
                        format!("{path}.patrolPoints[{pi}]"),
                        format!(
                            "مسیر دشمن «{}» به نقطهٔ گشت {} نمی‌رسه؛ یه مانع جلوشه.",
                            e.id,
                            pi + 1
                        ),
                        format!(
                            "Enemy \"{}\" cannot reach patrol point {} on the navmesh; an obstacle blocks it.",
                            e.id,
                            pi + 1
                        ),
                    ));
                }
                prev = *pt;
            }
            if let Some(goal) = e.goal_point {
                if !grid.point_on_navmesh(goal) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "AI_GOAL_OFF_NAV",
                        Some(e.node_id.clone()),
                        format!("{path}.goalPoint"),
                        format!("نقطهٔ هدف دشمن «{}» روی نقشهٔ مسیر نیست.", e.id),
                        format!("Goal point of enemy \"{}\" is off the navmesh.", e.id),
                    ));
                } else if !grid.reachable(start_pos, goal) {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "AI_UNREACHABLE",
                        Some(e.node_id.clone()),
                        format!("{path}.goalPoint"),
                        format!("دشمن «{}» نمی‌تونه به نقطهٔ هدف برسه.", e.id),
                        format!("Enemy \"{}\" cannot reach its goal point.", e.id),
                    ));
                }
            }
        }
    }
    if cfg.enemies.is_empty() {
        // Navigation config can be edited ahead of placing enemies; no bake
        // staleness warning until an enemy actually uses the navmesh.
    } else {
        let mut warned_scenes = BTreeSet::new();
        for e in &cfg.enemies {
            let Some(scene) = scene_for_enemy(&e.node_id) else {
                continue;
            };
            if !warned_scenes.insert(scene.id.clone()) {
                continue;
            }
            let Some((_, grid)) = grids.iter().find(|(sid, _)| sid == &scene.id) else {
                continue;
            };
            if nav.baked_signature.is_empty() {
                issues.push(issue(
                    IssueSeverity::Warning,
                    "AI_NAV_NOT_BAKED",
                    None,
                    "ai.nav.bakedSignature".into(),
                    "نقشهٔ مسیر هنوز پخته نشده؛ قبل از بازی دکمهٔ «پخت نقشهٔ مسیر» رو بزن.".into(),
                    "The navmesh has not been baked yet; press \"Bake navmesh\" before playing."
                        .into(),
                ));
            } else if nav.baked_signature != grid.signature {
                issues.push(issue(
                    IssueSeverity::Warning,
                    "AI_NAV_STALE",
                    None,
                    "ai.nav.bakedSignature".into(),
                    "هندسهٔ صحنه از آخرین پخت نقشهٔ مسیر عوض شده؛ نقشه رو دوباره پخته کن.".into(),
                    "Level geometry changed since the last navmesh bake; rebake the navmesh."
                        .into(),
                ));
            }
        }
    }
    if cfg.enemies.len() > enemy_budget(project.settings.preset) {
        issues.push(issue(
            IssueSeverity::Warning,
            "OVER_BUDGET_ENEMIES",
            None,
            "ai.enemies".into(),
            format!(
                "این صحنه {} دشمن داره و از سقف {} دشمن برای حالت {} بیشتره؛ تعداد دشمن‌ها رو کم کن.",
                cfg.enemies.len(),
                enemy_budget(project.settings.preset),
                crate::validate::preset_name_fa(project.settings.preset)
            ),
            format!(
                "This scene has {} enemies, over the {} enemy budget for {} mode; reduce the enemy count.",
                cfg.enemies.len(),
                enemy_budget(project.settings.preset),
                crate::validate::preset_name_en(project.settings.preset)
            ),
        ));
    }
    issues
}

/// Resolve an enemy's runtime tuning with `enemy_ai_brain` behavior cards
/// attached to its entity (created by the AI sentence templates or the card
/// editor). Enabled cards apply in deterministic behavior priority/id order.
pub fn resolve_enemy_with_cards(project: &Project, enemy: &EnemyAgent) -> EnemyAgent {
    let mut out = enemy.clone();
    let mut behaviors: Vec<&crate::types::BehaviorDef> = project
        .behaviors
        .iter()
        .filter(|b| b.enabled && b.target_node_id == enemy.node_id)
        .collect();
    behaviors.sort_by(|a, b| a.priority.cmp(&b.priority).then(a.id.cmp(&b.id)));
    for b in behaviors {
        for card in &b.cards {
            if card.enabled && card.card_type == "enemy_ai_brain" {
                apply_card_tuning(&mut out, &card.params);
            }
        }
    }
    out
}

/// Apply `enemy_ai_brain` card parameters onto an enemy agent. Shared by
/// codegen resolution and runtime `CardStacks` tuning so card/sentence edits
/// and direct AI panel edits agree.
pub fn apply_card_tuning(
    enemy: &mut EnemyAgent,
    params: &std::collections::BTreeMap<String, serde_json::Value>,
) {
    if let Some(a) = params.get("archetype").and_then(|v| v.as_str()) {
        if ENEMY_ARCHETYPES.contains(&a) {
            let old_id = enemy.id.clone();
            let old_node = enemy.node_id.clone();
            let old_points = enemy.patrol_points.clone();
            let mut template = archetype_agent(a);
            template.id = old_id;
            template.node_id = old_node;
            template.patrol_points = old_points;
            *enemy = template;
        }
    }
    let num = |keys: &[&str]| -> Option<f64> {
        keys.iter()
            .find_map(|k| params.get(*k).and_then(|v| v.as_f64()))
    };
    if let Some(v) = num(&["speed"]) {
        enemy.speed = v;
    }
    if let Some(v) = num(&["chase_speed", "chaseSpeed"]) {
        enemy.chase_speed = v;
    }
    if let Some(v) = num(&["patrol_wait_secs", "patrolWaitSecs"]) {
        enemy.patrol_wait_secs = v;
    }
    if let Some(v) = num(&["sight_radius", "sightRadius"]) {
        enemy.senses.sight_radius = v;
    }
    if let Some(v) = num(&["sight_cone_deg", "sightConeDeg"]) {
        enemy.senses.sight_cone_deg = v;
    }
    if let Some(v) = num(&["hearing_radius", "hearingRadius"]) {
        enemy.senses.hearing_radius = v;
    }
    if let Some(v) = num(&["memory_secs", "memorySecs"]) {
        enemy.senses.memory_secs = v;
    }
    if let Some(v) = num(&["reaction_secs", "reactionSecs"]) {
        enemy.senses.reaction_secs = v;
    }
    if let Some(v) = num(&["accuracy"]) {
        enemy.difficulty.accuracy = v;
    }
    if let Some(v) = num(&["damage"]) {
        enemy.difficulty.damage = v;
    }
    if let Some(v) = num(&["attack_range", "attackRange"]) {
        enemy.difficulty.attack_range = v;
    }
    if let Some(v) = num(&["attack_cooldown", "attackCooldown"]) {
        enemy.difficulty.attack_cooldown = v;
    }
    if let Some(v) = params.get("damage_type").and_then(|v| v.as_str()) {
        if !v.trim().is_empty() {
            enemy.difficulty.damage_type = v.to_string();
        }
    }
    if let Some(v) = num(&["telegraph_secs", "telegraphSecs"]) {
        enemy.difficulty.telegraph_secs = v;
    }
    if let Some(v) = num(&["max_health", "maxHealth"]) {
        enemy.max_health = v;
    }
    if let Some(v) = num(&["armor"]) {
        enemy.armor = v;
    }
    if let Some(v) = num(&["lod_distance", "lodDistance"]) {
        enemy.lod_distance = v;
    }
    if let Some(v) = num(&["separation_radius", "separationRadius"]) {
        enemy.separation_radius = v;
    }
    if let Some(v) = params
        .get("patrol_loop")
        .or_else(|| params.get("patrolLoop"))
        .and_then(|v| v.as_bool())
    {
        enemy.patrol_loop = v;
    }
}

/// Deterministic patrol trace used by property tests and offline checks:
/// same IR + same scene reproduces byte-identical positions for the same
/// enemy route, speed and time step. Uses the baked walk grid for routing.
pub fn simulate_patrol_trace(
    project: &Project,
    scene: &Scene,
    enemy_id: &str,
    seconds: f64,
    dt: f64,
) -> Vec<[f64; 3]> {
    let Some(agent) = project.ai.enemies.iter().find(|e| e.id == enemy_id) else {
        return Vec::new();
    };
    let agent = resolve_enemy_with_cards(project, agent);
    let grid = bake_walk_grid(project, scene, &project.ai.nav);
    let start = scene
        .nodes
        .iter()
        .find(|n| n.id == agent.node_id)
        .map(|n| n.transform.position)
        .unwrap_or([0.0, 0.0, 0.0]);
    let route: Vec<[f64; 3]> = if agent.patrol_points.len() >= 2 {
        agent.patrol_points.clone()
    } else {
        vec![start]
    };
    let mut pos = start;
    let mut idx = 0usize;
    let mut dir = 1i32;
    let mut wait = 0.0;
    let mut path: Vec<[f64; 3]> = Vec::new();
    let mut wp = 0usize;
    let mut trace = Vec::new();
    let steps = if dt > 0.0 && seconds > 0.0 {
        (seconds / dt).floor() as usize
    } else {
        0
    };
    for _ in 0..steps {
        let target = route.get(idx).copied().unwrap_or(pos);
        if wait > 0.0 {
            wait -= dt;
            trace.push(pos);
            continue;
        }
        let dx = target[0] - pos[0];
        let dz = target[2] - pos[2];
        let dist = (dx * dx + dz * dz).sqrt();
        if dist <= agent.speed * dt + 1e-6 {
            pos = target;
            if route.len() > 1 {
                if agent.patrol_loop {
                    idx = (idx + 1) % route.len();
                } else {
                    if idx as i32 + dir >= route.len() as i32 || idx == 0 && dir < 0 {
                        dir = -dir;
                    }
                    idx = (idx as i32 + dir).unsigned_abs() as usize;
                }
            }
            wait = agent.patrol_wait_secs.max(0.0);
            path.clear();
        } else {
            let step = agent.speed * dt;
            let nx = pos[0] + dx / dist * step;
            let nz = pos[2] + dz / dist * step;
            let grounded = grid
                .cell_of([nx, pos[1], nz])
                .map(|(x, z)| {
                    let i = grid.idx(x, z);
                    if grid.walkable[i] {
                        grid.ground_y[i]
                    } else {
                        pos[1]
                    }
                })
                .unwrap_or(pos[1]);
            pos = [nx, grounded, nz];
            let _ = (&mut path, &mut wp);
        }
        trace.push(pos);
    }
    trace
}

/// Hash of a deterministic patrol trace for equality assertions.
pub fn patrol_trace_hash(
    project: &Project,
    scene: &Scene,
    enemy_id: &str,
    seconds: f64,
    dt: f64,
) -> String {
    let trace = simulate_patrol_trace(project, scene, enemy_id, seconds, dt);
    let mut payload = String::new();
    for p in trace {
        payload.push_str(&format!("{:.4},{:.4},{:.4};", p[0], p[1], p[2]));
    }
    crate::hash_bytes(payload.as_bytes())
}

/// Library payload for `/api/ai/library`.
pub fn ai_library() -> serde_json::Value {
    let archetypes: Vec<serde_json::Value> = ENEMY_ARCHETYPES
        .iter()
        .map(|name| {
            let e = archetype_agent(name);
            serde_json::json!({
                "archetype": name,
                "nameFa": match *name {
                    "patroller" => "گشتی",
                    "chaser" => "تعقیب‌کننده",
                    "guard" => "نگهبان",
                    "ranged" => "تیرانداز (نمایشی)",
                    _ => name,
                },
                "nameEn": match *name {
                    "patroller" => "Patroller",
                    "chaser" => "Chaser",
                    "guard" => "Guard",
                    "ranged" => "Ranged (stub)",
                    _ => name,
                },
                "icon": match *name {
                    "patroller" => "⇄",
                    "chaser" => "➤",
                    "guard" => "🛡",
                    "ranged" => "➶",
                    _ => "●",
                },
                "summaryFa": match *name {
                    "patroller" => "بین دو نقطه گشت می‌زنه و تا دشمن رو ببینه آرومه.",
                    "chaser" => "به‌محض دیدن بازیکن تعقیب می‌کنه و نزدیک شد حمله می‌کنه.",
                    "guard" => "دور پستش می‌مونه، زاویهٔ دید بازتر داره و حافظهٔ بیشتری نگه می‌داره.",
                    "ranged" => "از دور با گلولهٔ نمایشی حمله می‌کنه و از نزدیک فاصله می‌گیره.",
                    _ => "",
                },
                "summaryEn": match *name {
                    "patroller" => "Patrols between points and stays calm until it sees the player.",
                    "chaser" => "Chases the player as soon as it sees them and attacks up close.",
                    "guard" => "Holds its post with a wider sight cone and longer memory.",
                    "ranged" => "Attacks from a distance with a stub projectile and keeps spacing.",
                    _ => "",
                },
                "defaults": e,
            })
        })
        .collect();
    serde_json::json!({
        "archetypes": archetypes,
        "alertStates": ALERT_STATES,
        "brainPrimitives": AI_PRIMITIVES,
        "navDefaults": NavMeshConfig::default(),
        "difficultyDefaults": AiDifficulty::default(),
        "difficultyVariables": difficulty_variables(&Project::default())
            .into_iter()
            .map(|(name, default, label_fa, label_en)| serde_json::json!({
                "name": name,
                "default": default,
                "labelFa": label_fa,
                "labelEn": label_en,
            }))
            .collect::<Vec<_>>(),
        "maxPerPreset": {
            "weak": budget_for(Preset::Weak).max_enemies,
            "balanced": budget_for(Preset::Balanced).max_enemies,
            "ultra": budget_for(Preset::Ultra).max_enemies,
        },
        "ranges": {
            "agentRadius": [0.1, 5.0],
            "agentHeight": [0.5, 6.0],
            "cellSize": [0.1, 2.0],
            "maxClimb": [0.0, 2.0],
            "sightRadius": [1.0, 100.0],
            "sightConeDeg": [10.0, 180.0],
            "hearingRadius": [0.0, 50.0],
            "memorySecs": [0.0, 60.0],
            "reactionSecs": [0.0, 10.0],
        }
    })
}
