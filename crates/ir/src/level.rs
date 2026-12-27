//! Stage 11 level building: prefabs and overrides, expansion, bounds,
//! deterministic snapping, seeded scatter and spatial indexing.

use crate::terrain::splitmix64;
use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const PREFAB_MAX_DEPTH: u32 = 8;

pub fn supported_override_fields() -> &'static [&'static str] {
    &[
        "name",
        "visible",
        "locked",
        "tags",
        "transform.position",
        "transform.rotationEulerDeg",
        "transform.scale",
        "material.color",
        "material.roughness",
        "material.metalness",
        "material.emissive",
        "material.emissiveStrength",
        "material.transparency",
        "material.uvScale",
        "mesh.size",
        "mesh.radius",
        "mesh.height",
        "collider.size",
        "collider.radius",
        "collider.height",
        "light.intensity",
        "light.color",
        "light.energy",
        "light.range",
    ]
}

fn parse_vec3(value: &Value) -> Result<[f64; 3], String> {
    let arr = value
        .as_array()
        .ok_or_else(|| "value must be an array of three numbers".to_string())?;
    if arr.len() != 3 {
        return Err("value must have exactly three numbers".into());
    }
    let mut out = [0.0f64; 3];
    for (i, v) in arr.iter().enumerate() {
        let f = v
            .as_f64()
            .filter(|f| f.is_finite())
            .ok_or_else(|| "vec3 values must be finite numbers".to_string())?;
        out[i] = f;
    }
    Ok(out)
}

/// Apply one prefab override path to a prefab-local node clone.
pub fn apply_override_to_node(node: &mut Node, field: &str, value: &Value) -> Result<(), String> {
    match field {
        "name" => {
            let s = value
                .as_str()
                .ok_or_else(|| "name override must be a string".to_string())?;
            node.name = s.to_string();
        }
        "visible" => {
            node.visible = value
                .as_bool()
                .ok_or_else(|| "visible override must be a bool".to_string())?;
        }
        "locked" => {
            node.locked = value
                .as_bool()
                .ok_or_else(|| "locked override must be a bool".to_string())?;
        }
        "tags" => {
            let arr = value
                .as_array()
                .ok_or_else(|| "tags override must be an array of strings".to_string())?;
            let mut tags = Vec::new();
            for t in arr {
                tags.push(
                    t.as_str()
                        .ok_or_else(|| "tags override must contain strings".to_string())?
                        .to_string(),
                );
            }
            node.tags = tags;
        }
        "transform.position" => node.transform.position = parse_vec3(value)?,
        "transform.rotationEulerDeg" => node.transform.rotation_euler_deg = parse_vec3(value)?,
        "transform.scale" => node.transform.scale = parse_vec3(value)?,
        other => {
            let (comp_type, field_name) = other
                .split_once('.')
                .ok_or_else(|| format!("unsupported prefab override field \"{other}\""))?;
            let Some(comp) = node.components.iter_mut().find(|c| {
                serde_json::to_value(&**c)
                    .ok()
                    .and_then(|v| {
                        v.get("type")
                            .and_then(|t| t.as_str())
                            .map(|s| s.to_string())
                    })
                    .as_deref()
                    == Some(comp_type)
            }) else {
                return Err(format!(
                    "override field \"{other}\" needs a {comp_type} component"
                ));
            };
            match (comp_type, field_name) {
                ("mesh", "size") => {
                    let v = parse_vec3(value)?;
                    match comp {
                        Component::Mesh { shape } => match shape {
                            MeshShape::Box { size }
                            | MeshShape::Plane { size }
                            | MeshShape::Ramp { size } => *size = v,
                            _ => return Err("mesh.size needs a box/plane/ramp shape".into()),
                        },
                        _ => unreachable!(),
                    }
                }
                ("mesh", "radius") => {
                    let r = value
                        .as_f64()
                        .filter(|f| f.is_finite() && *f > 0.0)
                        .ok_or_else(|| "mesh.radius must be a positive number".to_string())?;
                    match comp {
                        Component::Mesh { shape } => match shape {
                            MeshShape::Sphere { radius }
                            | MeshShape::Cylinder { radius, .. }
                            | MeshShape::Capsule { radius, .. }
                            | MeshShape::Cone { radius, .. } => *radius = r,
                            _ => return Err("mesh.radius needs a round shape".into()),
                        },
                        _ => unreachable!(),
                    }
                }
                ("mesh", "height") => {
                    let h = value
                        .as_f64()
                        .filter(|f| f.is_finite() && *f > 0.0)
                        .ok_or_else(|| "mesh.height must be a positive number".to_string())?;
                    match comp {
                        Component::Mesh { shape } => match shape {
                            MeshShape::Cylinder { height, .. }
                            | MeshShape::Capsule { height, .. }
                            | MeshShape::Cone { height, .. } => *height = h,
                            _ => return Err("mesh.height needs a cylinder/capsule/cone".into()),
                        },
                        _ => unreachable!(),
                    }
                }
                ("material", "color") => {
                    if let Component::Material { color, .. } = comp {
                        *color = value
                            .as_str()
                            .ok_or_else(|| "material.color must be a hex string".to_string())?
                            .to_string();
                    }
                }
                ("material", "emissive") => {
                    if let Component::Material { emissive, .. } = comp {
                        *emissive = value
                            .as_str()
                            .ok_or_else(|| "material.emissive must be a hex string".to_string())?
                            .to_string();
                    }
                }
                ("material", f) => {
                    let num = value
                        .as_f64()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("material.{f} must be a number"))?;
                    if let Component::Material {
                        roughness,
                        metalness,
                        emissive_strength,
                        transparency,
                        uv_scale,
                        ..
                    } = comp
                    {
                        match f {
                            "roughness" => *roughness = num.clamp(0.0, 1.0),
                            "metalness" => *metalness = num.clamp(0.0, 1.0),
                            "emissiveStrength" => *emissive_strength = num.max(0.0),
                            "transparency" => *transparency = num.clamp(0.0, 1.0),
                            "uvScale" => *uv_scale = num.max(0.01),
                            _ => return Err(format!("unsupported material override \"{f}\"")),
                        }
                    }
                }
                ("collider", "size") => {
                    if let Component::Collider { size, .. } = comp {
                        *size = parse_vec3(value)?;
                    }
                }
                ("collider", "radius") => {
                    if let Component::Collider { radius, .. } = comp {
                        *radius = value
                            .as_f64()
                            .filter(|f| f.is_finite() && *f > 0.0)
                            .ok_or_else(|| "collider.radius must be positive".to_string())?;
                    }
                }
                ("collider", "height") => {
                    if let Component::Collider { height, .. } = comp {
                        *height = value
                            .as_f64()
                            .filter(|f| f.is_finite() && *f > 0.0)
                            .ok_or_else(|| "collider.height must be positive".to_string())?;
                    }
                }
                ("light", "color") => {
                    if let Component::Light { color, .. } = comp {
                        *color = parse_vec3(value)?;
                    }
                }
                ("light", "intensity") | ("light", "energy") | ("light", "range") => {
                    let num = value
                        .as_f64()
                        .filter(|f| f.is_finite() && *f >= 0.0)
                        .ok_or_else(|| {
                            format!("light.{field_name} must be a non-negative number")
                        })?;
                    if let Component::Light {
                        intensity, range, ..
                    } = comp
                    {
                        if field_name == "intensity" || field_name == "energy" {
                            *intensity = num;
                        } else {
                            *range = num.max(0.1);
                        }
                    }
                }
                _ => return Err(format!("unsupported prefab override field \"{other}\"")),
            }
        }
    }
    Ok(())
}

/// Read the current value of a supported override path.
pub fn get_override_value(node: &Node, field: &str) -> Result<Value, String> {
    if !supported_override_fields().contains(&field) {
        return Err(format!("unsupported prefab override field \"{field}\""));
    }
    read_override_value(node, field)
}

fn read_override_value(node: &Node, field: &str) -> Result<Value, String> {
    match field {
        "name" => Ok(Value::String(node.name.clone())),
        "visible" => Ok(Value::Bool(node.visible)),
        "locked" => Ok(Value::Bool(node.locked)),
        "tags" => serde_json::to_value(&node.tags).map_err(|e| e.to_string()),
        "transform.position" => {
            serde_json::to_value(node.transform.position).map_err(|e| e.to_string())
        }
        "transform.rotationEulerDeg" => {
            serde_json::to_value(node.transform.rotation_euler_deg).map_err(|e| e.to_string())
        }
        "transform.scale" => serde_json::to_value(node.transform.scale).map_err(|e| e.to_string()),
        other => {
            let (comp_type, field_name) = other
                .split_once('.')
                .ok_or_else(|| format!("unsupported prefab override field \"{other}\""))?;
            let comp = node.components.iter().find(|c| {
                serde_json::to_value(*c)
                    .ok()
                    .and_then(|v| {
                        v.get("type")
                            .and_then(|t| t.as_str())
                            .map(|s| s.to_string())
                    })
                    .as_deref()
                    == Some(comp_type)
            });
            let Some(comp) = comp else {
                return Err(format!("no {comp_type} component for \"{other}\""));
            };
            let json = serde_json::to_value(comp).map_err(|e| e.to_string())?;
            if let Some(v) = json.get(field_name) {
                Ok(v.clone())
            } else if let Some(v) = json.get("shape").and_then(|s| s.get(field_name)) {
                Ok(v.clone())
            } else {
                Err(format!("component has no field \"{field_name}\""))
            }
        }
    }
}

/// Expand all scene nodes with prefab instances resolved into child nodes.
/// Instance group nodes stay in the list; prefab nodes become children with
/// ids `<instance>:<local>` (nested: `<outer>:<inner>:<local>`).
pub fn expand_scene_nodes(project: &Project, scene: &Scene) -> Result<Vec<Node>, String> {
    let mut out = Vec::new();
    expand_node_list(project, &scene.nodes, None, "", 0, &mut out)?;
    Ok(out)
}

fn expand_node_list(
    project: &Project,
    nodes: &[Node],
    parent_prefix: Option<&str>,
    prefix: &str,
    depth: u32,
    out: &mut Vec<Node>,
) -> Result<(), String> {
    if depth > PREFAB_MAX_DEPTH {
        return Err("prefab nesting is too deep or forms a cycle".into());
    }
    let full = |id: &str| -> String {
        if prefix.is_empty() {
            id.to_string()
        } else {
            format!("{prefix}{id}")
        }
    };
    for node in nodes {
        let mut clone = node.clone();
        clone.id = full(&node.id);
        clone.parent_id = match &node.parent_id {
            Some(pid) => Some(full(pid)),
            None => parent_prefix.map(|p| p.to_string()),
        };
        let prefab_ref = node.components.iter().find_map(|c| match c {
            Component::PrefabInstance {
                prefab_id,
                overrides,
            } => Some((prefab_id.clone(), overrides.clone())),
            _ => None,
        });
        out.push(clone);
        if let Some((prefab_id, overrides)) = prefab_ref {
            let Some(prefab) = project.prefabs.iter().find(|p| p.id == prefab_id) else {
                return Err(format!("prefab \"{prefab_id}\" does not exist"));
            };
            let mut children: Vec<Node> = prefab.nodes.clone();
            for ov in &overrides {
                let Some(target) = children.iter_mut().find(|n| n.id == ov.node_id) else {
                    return Err(format!(
                        "override targets missing prefab node \"{}\" in \"{prefab_id}\"",
                        ov.node_id
                    ));
                };
                apply_override_to_node(target, &ov.field, &ov.value)?;
            }
            let child_prefix = format!("{}:", full(&node.id));
            expand_node_list(
                project,
                &children,
                Some(&full(&node.id)),
                &child_prefix,
                depth + 1,
                out,
            )?;
        }
    }
    Ok(())
}

/// Remove local overrides that are redundant? Kept for UI reset operations.
pub fn reset_overrides(node: &mut Node, prefab_node_id: &str, field: Option<&str>) {
    for comp in &mut node.components {
        if let Component::PrefabInstance { overrides, .. } = comp {
            overrides
                .retain(|o| o.node_id != prefab_node_id || field.is_some_and(|f| o.field != f));
        }
    }
}

// ---- Transform composition & bounds ----------------------------------------

pub fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0f64; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
    }
    out
}

pub fn mat3_vec(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// Rotation matrix from YXZ euler degrees (matches Godot codegen basis order).
pub fn rotation_matrix(rot_deg: [f64; 3]) -> [[f64; 3]; 3] {
    let d = std::f64::consts::PI / 180.0;
    let (sx, cx) = (rot_deg[0] * d).sin_cos();
    let (sy, cy) = (rot_deg[1] * d).sin_cos();
    let (sz, cz) = (rot_deg[2] * d).sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    mat3_mul(mat3_mul(ry, rx), rz)
}

pub fn euler_from_matrix(r: [[f64; 3]; 3]) -> [f64; 3] {
    let sx = (-r[1][2]).clamp(-1.0, 1.0);
    let cx = (r[1][0] * r[1][0] + r[1][1] * r[1][1]).sqrt();
    let x = sx.asin();
    let (y, z) = if cx > 1e-6 {
        (r[0][2].atan2(r[2][2]), r[1][0].atan2(r[1][1]))
    } else {
        (0.0, (-r[0][1]).atan2(r[0][0]))
    };
    [x, y, z].map(|v| v.to_degrees())
}

pub fn compose_transforms(parent: &Transform, child: &Transform) -> Transform {
    let rp = rotation_matrix(parent.rotation_euler_deg);
    let rc = rotation_matrix(child.rotation_euler_deg);
    let scaled_pos = [
        child.position[0] * parent.scale[0],
        child.position[1] * parent.scale[1],
        child.position[2] * parent.scale[2],
    ];
    let rot_pos = mat3_vec(rp, scaled_pos);
    let position = [
        parent.position[0] + rot_pos[0],
        parent.position[1] + rot_pos[1],
        parent.position[2] + rot_pos[2],
    ];
    let scale = [
        parent.scale[0] * child.scale[0],
        parent.scale[1] * child.scale[1],
        parent.scale[2] * child.scale[2],
    ];
    let rotation_euler_deg = euler_from_matrix(mat3_mul(rp, rc));
    Transform {
        position,
        rotation_euler_deg,
        scale,
    }
}

pub fn world_transform_of(nodes: &[Node], node_id: &str) -> Transform {
    let Some(node) = nodes.iter().find(|n| n.id == node_id) else {
        return Transform::default();
    };
    // Guard against accidental cycles.
    let mut chain = Vec::new();
    let mut cursor = Some(node.clone());
    let mut guard = 0usize;
    while let Some(current) = cursor {
        guard += 1;
        if guard > 64 {
            break;
        }
        let parent_id = current.parent_id.clone();
        chain.push(current);
        cursor = parent_id.and_then(|pid| nodes.iter().find(|n| n.id == pid).cloned());
    }
    let mut world = Transform::default();
    for t in chain.into_iter().rev() {
        world = compose_transforms(&world, &t.transform);
    }
    world
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Aabb {
    pub fn center(&self) -> [f64; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }
    pub fn size(&self) -> [f64; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
    pub fn union(&self, other: &Aabb) -> Aabb {
        Aabb {
            min: [
                self.min[0].min(other.min[0]),
                self.min[1].min(other.min[1]),
                self.min[2].min(other.min[2]),
            ],
            max: [
                self.max[0].max(other.max[0]),
                self.max[1].max(other.max[1]),
                self.max[2].max(other.max[2]),
            ],
        }
    }
    pub fn overlaps(&self, other: &Aabb, eps: f64) -> bool {
        self.min[0] + eps < other.max[0]
            && self.max[0] - eps > other.min[0]
            && self.min[1] + eps < other.max[1]
            && self.max[1] - eps > other.min[1]
            && self.min[2] + eps < other.max[2]
            && self.max[2] - eps > other.min[2]
    }
}

pub fn local_half_extents(node: &Node) -> [f64; 3] {
    for comp in &node.components {
        if let Component::Mesh { shape } = comp {
            return match shape {
                MeshShape::Box { size } | MeshShape::Plane { size } | MeshShape::Ramp { size } => [
                    size[0].abs() * 0.5,
                    size[1].abs() * 0.5,
                    size[2].abs() * 0.5,
                ],
                MeshShape::Sphere { radius } => [*radius, *radius, *radius],
                MeshShape::Cylinder { radius, height } => [*radius, height * 0.5, *radius],
                MeshShape::Capsule { radius, height } => [*radius, height * 0.5, *radius],
                MeshShape::Cone { radius, height } => [*radius, height * 0.5, *radius],
            };
        }
    }
    for comp in &node.components {
        if let Component::Collider {
            shape,
            size,
            radius,
            height,
            ..
        } = comp
        {
            return match shape.as_str() {
                "sphere" => [*radius, *radius, *radius],
                "capsule" | "cylinder" => [*radius, height * 0.5, *radius],
                _ => [
                    size[0].abs() * 0.5,
                    size[1].abs() * 0.5,
                    size[2].abs() * 0.5,
                ],
            };
        }
    }
    [0.5, 0.5, 0.5]
}

/// World-space AABB of a node using its hierarchy world transform.
pub fn node_world_bounds(nodes: &[Node], node_id: &str) -> Option<Aabb> {
    let node = nodes.iter().find(|n| n.id == node_id)?;
    let world = world_transform_of(nodes, node_id);
    let half = local_half_extents(node);
    let r = rotation_matrix(world.rotation_euler_deg);
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for &sx in &[-1.0, 1.0] {
        for &sy in &[-1.0, 1.0] {
            for &sz in &[-1.0, 1.0] {
                let local = [
                    half[0] * sx * world.scale[0],
                    half[1] * sy * world.scale[1],
                    half[2] * sz * world.scale[2],
                ];
                let w = mat3_vec(r, local);
                for i in 0..3 {
                    let v = world.position[i] + w[i];
                    min[i] = min[i].min(v);
                    max[i] = max[i].max(v);
                }
            }
        }
    }
    Some(Aabb { min, max })
}

/// Selection bounds over nodes in the scene (world space).
pub fn selection_bounds(nodes: &[Node], node_ids: &[String]) -> Option<Aabb> {
    let mut out: Option<Aabb> = None;
    for id in node_ids {
        if let Some(b) = node_world_bounds(nodes, id) {
            out = Some(match out {
                Some(cur) => cur.union(&b),
                None => b,
            });
        }
    }
    out
}

// ---- Spatial indexing & scatter --------------------------------------------

pub struct SpatialGrid {
    pub cell: f64,
    cells: HashMap<(i64, i64, i64), Vec<usize>>,
    points: Vec<[f64; 3]>,
}

impl SpatialGrid {
    pub fn new(cell: f64) -> Self {
        Self {
            cell: cell.max(0.01),
            cells: HashMap::new(),
            points: Vec::new(),
        }
    }

    fn key(&self, p: [f64; 3]) -> (i64, i64, i64) {
        (
            (p[0] / self.cell).floor() as i64,
            (p[1] / self.cell).floor() as i64,
            (p[2] / self.cell).floor() as i64,
        )
    }

    pub fn insert(&mut self, p: [f64; 3]) -> usize {
        let idx = self.points.len();
        let k = self.key(p);
        self.cells.entry(k).or_default().push(idx);
        self.points.push(p);
        idx
    }

    pub fn any_within(&self, p: [f64; 3], radius: f64) -> Option<usize> {
        let (cx, cy, cz) = self.key(p);
        let r = (radius / self.cell).ceil() as i64;
        let r2 = radius * radius;
        for dx in -r..=r {
            for dy in -r..=r {
                for dz in -r..=r {
                    if let Some(list) = self.cells.get(&(cx + dx, cy + dy, cz + dz)) {
                        for &idx in list {
                            let q = self.points[idx];
                            let d2 = (q[0] - p[0]).powi(2)
                                + (q[1] - p[1]).powi(2)
                                + (q[2] - p[2]).powi(2);
                            if d2 < r2 {
                                return Some(idx);
                            }
                        }
                    }
                }
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }
}

fn prng_unit(seed: u64, counter: u64) -> f64 {
    let h = splitmix64(seed.wrapping_add(counter.wrapping_mul(0x9e3779b97f4a7c15)));
    (h >> 11) as f64 / ((1u64 << 53) as f64)
}

/// Deterministic min-spaced scatter positions in a disc on XZ; y is caller's
/// job (terrain surface or centre height). Same seed + params = identical order.
pub fn scatter_positions(
    center: [f64; 3],
    radius: f64,
    count: u32,
    seed: u64,
    min_spacing: f64,
) -> Vec<[f64; 3]> {
    let mut grid = SpatialGrid::new(min_spacing.max(0.2));
    let mut out = Vec::with_capacity(count as usize);
    let mut counter = 0u64;
    let max_attempts = (count as u64).saturating_mul(40).max(40);
    while out.len() < count as usize && counter < max_attempts {
        let a = prng_unit(seed, counter * 2);
        let b = prng_unit(seed, counter * 2 + 1);
        counter += 1;
        let r = radius * a.sqrt();
        let angle = b * std::f64::consts::TAU;
        let p = [
            center[0] + r * angle.cos(),
            center[1],
            center[2] + r * angle.sin(),
        ];
        if min_spacing > 0.0 && grid.any_within(p, min_spacing).is_some() {
            continue;
        }
        grid.insert(p);
        out.push(p);
    }
    out
}

/// Deterministic PRNG unit helper for rotation/scale jitter.
pub fn scatter_jitter(seed: u64, index: usize, salt: u64) -> f64 {
    prng_unit(seed ^ salt.wrapping_mul(0x9e3779b9), index as u64)
}

// ---- Snap engine ------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnapRequest {
    pub point: [f64; 3],
    #[serde(default = "default_snap_grid")]
    pub grid: f64,
    #[serde(default = "default_snap_angle")]
    pub angle_step: f64,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub grid_enabled: bool,
    #[serde(default)]
    pub surface: bool,
    /// Candidate vertex positions for vertex snapping.
    #[serde(default)]
    pub candidates: Vec<[f64; 3]>,
    #[serde(default = "default_vertex_threshold")]
    pub vertex_threshold: f64,
    /// Optional terrain height samples encoded as [x, z, height] triplets (flat
    /// array) for surface snapping in the shared endpoint.
    #[serde(default)]
    pub terrain_points: Vec<[f64; 3]>,
}

fn default_snap_grid() -> f64 {
    0.5
}
fn default_snap_angle() -> f64 {
    15.0
}
fn default_vertex_threshold() -> f64 {
    0.35
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnapResult {
    pub point: [f64; 3],
    pub angle_deg: f64,
    pub snapped_to: String,
    pub guides: Vec<String>,
}

pub fn snap_grid(value: f64, step: f64) -> f64 {
    if !step.is_finite() || step <= 0.0 {
        return value;
    }
    (value / step).round() * step
}

pub fn snap_angle(value_deg: f64, step_deg: f64) -> f64 {
    if !step_deg.is_finite() || step_deg <= 0.0 {
        return value_deg;
    }
    (value_deg / step_deg).round() * step_deg
}

pub fn snap_point(req: &SnapRequest) -> SnapResult {
    let mut p = req.point;
    let mut snapped_to = "free".to_string();
    let mut guides = Vec::new();
    if req.mode == "vertex" || !req.candidates.is_empty() {
        let mut best: Option<(f64, [f64; 3])> = None;
        for c in &req.candidates {
            if c.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let d = ((c[0] - p[0]).powi(2) + (c[1] - p[1]).powi(2) + (c[2] - p[2]).powi(2)).sqrt();
            if d <= req.vertex_threshold && best.map(|(bd, _)| d < bd).unwrap_or(true) {
                best = Some((d, *c));
            }
        }
        if let Some((_, c)) = best {
            p = c;
            snapped_to = "vertex".into();
            guides.push(format!("vertex:{:.3},{:.3},{:.3}", c[0], c[1], c[2]));
        }
    }
    if req.surface {
        if !req.terrain_points.is_empty() {
            // Nearest terrain sample in XZ (linear interpolation on the two
            // closest samples would need full grid; endpoint clients pass a
            // dense sample set, so nearest within half-step is faithful).
            let mut best: Option<(f64, f64)> = None;
            for t in &req.terrain_points {
                if t[0].is_nan() || t[2].is_nan() {
                    continue;
                }
                let d2 = (t[0] - p[0]).powi(2) + (t[2] - p[2]).powi(2);
                if best.map(|(bd, _)| d2 < bd).unwrap_or(true) {
                    best = Some((d2, t[1]));
                }
            }
            if let Some((_, y)) = best {
                p[1] = y;
                snapped_to = "surface".into();
                guides.push(format!("surface:y={:.3}", y));
            }
        } else if req.mode == "surface" {
            snapped_to = "surface".into();
            guides.push("surface".into());
        }
    }
    if req.mode == "grid" || req.grid_enabled {
        p[0] = snap_grid(p[0], req.grid);
        p[1] = snap_grid(p[1], req.grid);
        p[2] = snap_grid(p[2], req.grid);
        if snapped_to == "free" {
            snapped_to = "grid".into();
        }
        guides.push(format!("grid:{:.2}", req.grid));
    }
    if !req.angle_step.is_finite() || req.angle_step <= 0.0 {
        return SnapResult {
            point: p,
            angle_deg: 0.0,
            snapped_to,
            guides,
        };
    }
    let dx = p[0];
    let dz = p[2];
    let raw_angle = dx.atan2(dz).to_degrees();
    let angle = snap_angle(raw_angle, req.angle_step);
    SnapResult {
        point: p,
        angle_deg: angle,
        snapped_to,
        guides,
    }
}
