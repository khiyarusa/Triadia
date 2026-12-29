//! Stage 37: profiler metrics, preset budgets with traffic lights, one-click
//! fixes and benchmark signatures shared by Rust core, Three.js preview and
//! Godot Play.

use crate::graphics::{
    advanced_for_preset, analyze_scene_budget, effective_graphics, GraphicsFix, GraphicsFixAction,
};
use crate::materials::material_texture_budget;
use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const PROFILER_ENTITY_LIMITS: [(Preset, u32); 3] = [
    (Preset::Weak, 300),
    (Preset::Balanced, 900),
    (Preset::Ultra, 2500),
];
/// Documented tolerance between Three.js preview and Godot Play metrics.
pub const RUNTIME_TOLERANCE_PCT: (f64, f64, f64) = (50.0, 50.0, 60.0);
pub const PLAY_TEXTURE_OVERHEAD_BYTES: u64 = 10 * 1_048_576;
pub const PLAY_ENTITY_OVERHEAD: u32 = 120;

pub fn entity_limit(preset: Preset) -> u32 {
    PROFILER_ENTITY_LIMITS
        .iter()
        .find(|(p, _)| *p == preset)
        .map(|(_, n)| *n)
        .unwrap_or(900)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfilerRuntime {
    pub source: String,
    pub fps: f64,
    pub frame_ms: f64,
    pub draw_calls: u32,
    pub triangles: u32,
    pub texture_bytes: u64,
    pub entities: u32,
}

impl Default for ProfilerRuntime {
    fn default() -> Self {
        Self {
            source: "preview".into(),
            fps: 60.0,
            frame_ms: 16.7,
            draw_calls: 0,
            triangles: 0,
            texture_bytes: 0,
            entities: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfilerRecount {
    pub entities: u32,
    pub triangles: u32,
    pub draw_calls: u32,
    pub texture_bytes: u64,
    pub lights: u32,
    pub shadow_lights: u32,
    pub particles: u32,
    pub meshes: u32,
    pub materials: u32,
    pub instanced_groups: u32,
}

/// Independent scene recount used for the budget rows and tests.
pub fn recount_scene(
    project: &Project,
    scene_id: Option<&str>,
    preset: Preset,
) -> Result<ProfilerRecount, String> {
    let scene = match scene_id {
        Some(id) => project
            .scenes
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| format!("scene \"{id}\" not found"))?,
        None => project
            .scenes
            .first()
            .ok_or_else(|| "project has no scenes".to_string())?,
    };
    let expanded =
        crate::level::expand_scene_nodes(project, scene).unwrap_or_else(|_| scene.nodes.clone());
    let mut entities = 0u32;
    let mut triangles = 0u32;
    let mut meshes = 0u32;
    let mut non_instanced_meshes = 0u32;
    let mut instanced_groups: BTreeSet<String> = BTreeSet::new();
    let mut materials = 0u32;
    let mut particles = 0u32;
    let mut texture_bytes = 0u64;
    let mut lights = 0u32;
    let mut shadow_lights = 0u32;
    for node in &expanded {
        if !node.visible {
            continue;
        }
        entities += 1;
        let instanced = node
            .tags
            .iter()
            .find(|t| t.starts_with("instanced:"))
            .cloned();
        let mut node_mesh = false;
        let mut node_light = false;
        let mut node_shadow = false;
        for c in &node.components {
            match c {
                Component::Mesh { shape } => {
                    triangles += estimate_triangles(shape);
                    meshes += 1;
                    node_mesh = true;
                }
                Component::Particle {
                    amount, emitting, ..
                } if *emitting => particles += *amount,
                Component::Material { .. } => {
                    materials += 1;
                    if let Some(params) = crate::materials::params_from_node(node) {
                        texture_bytes += crate::materials::estimated_texture_bytes(&params, preset);
                    }
                }
                Component::Light {
                    light_type,
                    shadows,
                    ..
                } if light_type != "ambient" => {
                    node_light = true;
                    node_shadow = *shadows;
                }
                _ => {}
            }
        }
        if node_light {
            lights += 1;
            if node_shadow {
                shadow_lights += 1;
            }
        }
        if node_mesh {
            if let Some(group) = instanced {
                instanced_groups.insert(group);
            } else {
                non_instanced_meshes += 1;
            }
        }
    }
    if let Some(terrain) = &scene.terrain {
        triangles += terrain.triangle_count(preset);
        texture_bytes += terrain.texture_memory_bytes(preset);
    }
    let draw_calls = non_instanced_meshes * 2 + instanced_groups.len() as u32;
    Ok(ProfilerRecount {
        entities,
        triangles,
        draw_calls,
        texture_bytes,
        lights,
        shadow_lights,
        particles,
        meshes,
        materials,
        instanced_groups: instanced_groups.len() as u32,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetRow {
    pub id: String,
    pub label_fa: String,
    pub label_en: String,
    pub actual: f64,
    pub limit: f64,
    pub unit: String,
    pub percent: f64,
    /// green | amber | red
    pub status: String,
    pub message_fa: String,
    pub message_en: String,
}

fn max_row(
    id: &str,
    label_fa: &str,
    label_en: &str,
    actual: f64,
    limit: f64,
    unit: &str,
) -> BudgetRow {
    let percent = if limit > 0.0 {
        (actual / limit) * 100.0
    } else if actual > 0.0 {
        1000.0
    } else {
        0.0
    };
    let status = if percent <= 80.0 {
        "green"
    } else if percent <= 100.0 {
        "amber"
    } else {
        "red"
    };
    let (fa, en) = match status {
        "green" => (
            format!(
                "{}: {} از {} {} — داخل بودجه (سبز).",
                label_fa,
                fmt_num(actual),
                fmt_num(limit),
                unit
            ),
            format!(
                "{}: {} of {} {} — within budget (green).",
                label_en,
                fmt_num(actual),
                fmt_num(limit),
                unit
            ),
        ),
        "amber" => (
            format!(
                "{}: {} از {} {} — نزدیک سقف (زرد)؛ یه بهینه‌سازی کوچک کافیه.",
                label_fa,
                fmt_num(actual),
                fmt_num(limit),
                unit
            ),
            format!(
                "{}: {} of {} {} — near the limit (amber); a small fix will help.",
                label_en,
                fmt_num(actual),
                fmt_num(limit),
                unit
            ),
        ),
        _ => (
            format!(
                "{}: {} از {} {} — بالای بودجه (قرمز)؛ یکی از راه‌حل‌های یک‌کلیکی رو بزن.",
                label_fa,
                fmt_num(actual),
                fmt_num(limit),
                unit
            ),
            format!(
                "{}: {} of {} {} — over budget (red); apply one of the one-click fixes.",
                label_en,
                fmt_num(actual),
                fmt_num(limit),
                unit
            ),
        ),
    };
    BudgetRow {
        id: id.into(),
        label_fa: label_fa.into(),
        label_en: label_en.into(),
        actual,
        limit,
        unit: unit.into(),
        percent: (percent * 10.0).round() / 10.0,
        status: status.into(),
        message_fa: fa,
        message_en: en,
    }
}

fn preset_target_fps(preset: Preset) -> f64 {
    match preset {
        Preset::Weak => 30.0,
        _ => 60.0,
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfilerFix {
    pub id: String,
    /// light_limits | lod | texture_resize | instancing
    pub kind: String,
    pub label_fa: String,
    pub label_en: String,
    pub node_ids: Vec<String>,
    /// Command Bus JSON commands for one transaction (empty for texture_resize,
    /// which uses the wireframe material downscale endpoint).
    pub commands: Vec<Value>,
    pub max_texture_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeComparison {
    pub available: bool,
    pub triangles_delta_pct: f64,
    pub draw_calls_delta_pct: f64,
    pub texture_delta_pct: f64,
    pub within_tolerance: bool,
    pub tolerance_pct: [f64; 3],
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfilerReport {
    pub scene_id: String,
    pub preset: String,
    pub preset_fa: String,
    pub preset_en: String,
    pub recount: ProfilerRecount,
    pub rows: Vec<BudgetRow>,
    pub green: usize,
    pub amber: usize,
    pub red: usize,
    pub overall: String,
    pub within_budget: bool,
    pub fixes: Vec<ProfilerFix>,
    pub notes_fa: Vec<String>,
    pub notes_en: Vec<String>,
    pub runtime: Option<ProfilerRuntime>,
    pub runtime_comparison: RuntimeComparison,
    pub benchmark: Value,
}

fn fnv_hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fix_commands(fix: &GraphicsFix) -> Vec<Value> {
    match &fix.action {
        GraphicsFixAction::SetParticleAmount { node_id, amount } => vec![json!({
            "type": "setComponentField", "nodeId": node_id,
            "componentType": "particle", "field": "amount", "value": amount
        })],
        GraphicsFixAction::SetLightShadows { node_id, shadows } => vec![json!({
            "type": "setComponentField", "nodeId": node_id,
            "componentType": "light", "field": "shadows", "value": shadows
        })],
        GraphicsFixAction::SetNodeVisible { node_id, visible } => vec![json!({
            "type": "setVisible", "nodeId": node_id, "visible": visible
        })],
        GraphicsFixAction::SetTerrainResolution {
            scene_id,
            resolution,
        } => vec![json!({
            "type": "terrainSetResolution", "sceneId": scene_id, "resolution": resolution
        })],
    }
}

fn fix_kind(fix: &GraphicsFix) -> &'static str {
    match fix.action {
        GraphicsFixAction::SetParticleAmount { .. }
        | GraphicsFixAction::SetTerrainResolution { .. } => "lod",
        GraphicsFixAction::SetLightShadows { .. } | GraphicsFixAction::SetNodeVisible { .. } => {
            "light_limits"
        }
    }
}

fn empty_comparison() -> RuntimeComparison {
    RuntimeComparison {
        available: false,
        triangles_delta_pct: 0.0,
        draw_calls_delta_pct: 0.0,
        texture_delta_pct: 0.0,
        within_tolerance: true,
        tolerance_pct: [
            RUNTIME_TOLERANCE_PCT.0,
            RUNTIME_TOLERANCE_PCT.1,
            RUNTIME_TOLERANCE_PCT.2,
        ],
        message_fa: "هنوز عدد اجرای واقعی (پیش‌نمایش/Play) ثبت نشده؛ برآورد صحنه نمایش داده می‌شه."
            .into(),
        message_en: "No runtime capture yet (preview/Play); showing the scene estimate.".into(),
    }
}

/// Compare two runtime samples (Three.js preview vs Godot Play). Triangle and
/// draw-call deltas allow the documented 50%/50%; Godot engine/UI overhead is
/// allowed up to +10 MB texture memory and +120 nodes before counting as drift.
pub fn compare_samples(preview: &ProfilerRuntime, play: &ProfilerRuntime) -> RuntimeComparison {
    let pct = |a: f64, b: f64| -> f64 {
        if a <= 0.0 && b <= 0.0 {
            0.0
        } else {
            ((a - b).abs() / a.max(b).max(1.0)) * 100.0
        }
    };
    let tri = pct(preview.triangles as f64, play.triangles as f64);
    let dc = pct(preview.draw_calls as f64, play.draw_calls as f64);
    let tex = if play.texture_bytes <= preview.texture_bytes + PLAY_TEXTURE_OVERHEAD_BYTES {
        0.0
    } else {
        pct(preview.texture_bytes as f64, play.texture_bytes as f64)
    };
    let ent = if play.entities <= preview.entities + PLAY_ENTITY_OVERHEAD {
        0.0
    } else {
        pct(preview.entities as f64, play.entities as f64)
    };
    let ok = tri <= RUNTIME_TOLERANCE_PCT.0
        && dc <= RUNTIME_TOLERANCE_PCT.1
        && tex <= RUNTIME_TOLERANCE_PCT.2
        && ent <= 50.0;
    RuntimeComparison {
        available: true,
        triangles_delta_pct: (tri * 10.0).round() / 10.0,
        draw_calls_delta_pct: (dc * 10.0).round() / 10.0,
        texture_delta_pct: (tex * 10.0).round() / 10.0,
        within_tolerance: ok,
        tolerance_pct: [
            RUNTIME_TOLERANCE_PCT.0,
            RUNTIME_TOLERANCE_PCT.1,
            RUNTIME_TOLERANCE_PCT.2,
        ],
        message_fa: if ok {
            format!(
                "پیش‌نمایش و Play هم‌خوان‌اند (اختلاف مثلث {:.1}٪، رسم {:.1}٪، بافت {:.1}٪، موجودیت {:.1}٪؛ سربار موتور تا ۱۰ مگابایت بافت و ۱۲۰ گره مجازه).",
                tri, dc, tex, ent
            )
        } else {
            format!(
                "پیش‌نمایش و Play از تلورانس مستند دورترند (مثلث {:.1}٪، رسم {:.1}٪، بافت {:.1}٪، موجودیت {:.1}٪).",
                tri, dc, tex, ent
            )
        },
        message_en: if ok {
            format!(
                "Preview and Play agree (triangle delta {:.1}%, draw {:.1}%, texture {:.1}%, entities {:.1}%; engine overhead up to 10 MB textures and 120 nodes is allowed).",
                tri, dc, tex, ent
            )
        } else {
            format!(
                "Preview and Play drift beyond the documented tolerance (triangle {:.1}%, draw {:.1}%, texture {:.1}%, entities {:.1}%).",
                tri, dc, tex, ent
            )
        },
    }
}

fn compare_runtime(
    recount: &ProfilerRecount,
    runtime: &Option<ProfilerRuntime>,
) -> RuntimeComparison {
    let Some(rt) = runtime else {
        return empty_comparison();
    };
    let preview = ProfilerRuntime {
        source: "preview".into(),
        fps: 60.0,
        frame_ms: 16.7,
        draw_calls: recount.draw_calls,
        triangles: recount.triangles,
        texture_bytes: recount.texture_bytes,
        entities: recount.entities,
    };
    compare_samples(&preview, rt)
}

/// Build the complete profiler budget report for one scene and preset.
pub fn analyze_profiler(
    project: &Project,
    scene_id: Option<&str>,
    target_preset: Option<Preset>,
    runtime: Option<ProfilerRuntime>,
) -> Result<ProfilerReport, String> {
    let audit = analyze_scene_budget(project, scene_id, target_preset)?;
    let preset = audit.preset;
    let recount = recount_scene(project, scene_id, preset)?;
    let scene_id = audit.scene_id.clone();
    let adv = if target_preset.is_some() {
        advanced_for_preset(preset)
    } else {
        project.settings.advanced.clone()
    };
    let effective = effective_graphics(preset, &adv);
    let tex_limit = material_texture_budget(preset);
    let mut rows = vec![
        max_row(
            "triangles",
            "مثلث‌ها",
            "Triangles",
            recount.triangles as f64,
            effective.max_triangles as f64,
            "tri",
        ),
        max_row(
            "drawCalls",
            "درخواست‌های رسم",
            "Draw calls",
            recount.draw_calls as f64,
            effective.max_draw_calls as f64,
            "call",
        ),
        max_row(
            "textureMb",
            "حافظهٔ بافت",
            "Texture memory",
            (recount.texture_bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0,
            (tex_limit as f64 / 1_048_576.0 * 10.0).round() / 10.0,
            "MB",
        ),
        max_row(
            "entities",
            "موجودیت‌ها",
            "Entities",
            recount.entities as f64,
            entity_limit(preset) as f64,
            "entity",
        ),
        max_row(
            "lights",
            "نورها",
            "Lights",
            recount.lights as f64,
            effective.max_lights as f64,
            "light",
        ),
        max_row(
            "shadowLights",
            "نورهای سایه‌دار",
            "Shadow lights",
            recount.shadow_lights as f64,
            effective.max_shadow_lights as f64,
            "light",
        ),
        max_row(
            "particles",
            "ذره‌ها",
            "Particles",
            recount.particles as f64,
            effective.max_particles as f64,
            "particle",
        ),
    ];
    if let Some(rt) = &runtime {
        let target_fps = preset_target_fps(preset);
        let fps_status = if rt.fps >= target_fps {
            "green"
        } else if rt.fps >= target_fps * 0.8 {
            "amber"
        } else {
            "red"
        };
        rows.push(BudgetRow {
            id: "runtimeFps".into(),
            label_fa: "نرخ فریم اجرا".into(),
            label_en: "Runtime FPS".into(),
            actual: (rt.fps * 10.0).round() / 10.0,
            limit: target_fps,
            unit: "fps".into(),
            percent: ((rt.fps / target_fps) * 1000.0).round() / 10.0,
            status: fps_status.into(),
            message_fa: format!(
                "نرخ فریم {}: {} از هدف {} فریم ({}).",
                rt.source,
                fmt_num(rt.fps),
                fmt_num(target_fps),
                if fps_status == "green" {
                    "سبز"
                } else if fps_status == "amber" {
                    "زرد"
                } else {
                    "قرمز"
                }
            ),
            message_en: format!(
                "{} FPS {} of target {} ({}).",
                rt.source,
                fmt_num(rt.fps),
                fmt_num(target_fps),
                if fps_status == "green" {
                    "green"
                } else if fps_status == "amber" {
                    "amber"
                } else {
                    "red"
                }
            ),
        });
        let frame_limit = 1000.0 / target_fps;
        rows.push(max_row(
            "runtimeFrameMs",
            "زمان فریم",
            "Frame time",
            (rt.frame_ms * 10.0).round() / 10.0,
            (frame_limit * 10.0).round() / 10.0,
            "ms",
        ));
    }
    let green = rows.iter().filter(|r| r.status == "green").count();
    let amber = rows.iter().filter(|r| r.status == "amber").count();
    let red = rows.iter().filter(|r| r.status == "red").count();
    let overall = if red > 0 {
        "red"
    } else if amber > 0 {
        "amber"
    } else {
        "green"
    };
    let within_budget = red == 0;

    let mut fixes: Vec<ProfilerFix> = Vec::new();
    for (i, f) in audit.fixes.iter().enumerate() {
        fixes.push(ProfilerFix {
            id: format!("graphics-{i}"),
            kind: fix_kind(f).into(),
            label_fa: f.label_fa.clone(),
            label_en: f.label_en.clone(),
            node_ids: f.node_ids.clone(),
            commands: fix_commands(f),
            max_texture_size: effective.texture_max,
        });
    }
    // Texture resize fixes for nodes that reference textures.
    let scene = project
        .scenes
        .iter()
        .find(|s| s.id == scene_id)
        .or_else(|| project.scenes.first());
    let mut textured_nodes: Vec<String> = Vec::new();
    if let Some(scene) = scene {
        for node in &scene.nodes {
            if !node.visible {
                continue;
            }
            let mut has_tex = false;
            for c in &node.components {
                match c {
                    Component::Material {
                        texture_asset_id: Some(_),
                        ..
                    } => has_tex = true,
                    Component::MaterialExt {
                        normal_texture_asset_id,
                        roughness_texture_asset_id,
                        metallic_texture_asset_id,
                        ao_texture_asset_id,
                        height_texture_asset_id,
                        ..
                    } => {
                        if normal_texture_asset_id.is_some()
                            || roughness_texture_asset_id.is_some()
                            || metallic_texture_asset_id.is_some()
                            || ao_texture_asset_id.is_some()
                            || height_texture_asset_id.is_some()
                        {
                            has_tex = true;
                        }
                    }
                    _ => {}
                }
            }
            if has_tex {
                textured_nodes.push(node.id.clone());
            }
        }
    }
    for node_id in textured_nodes.into_iter().take(4) {
        fixes.push(ProfilerFix {
            id: format!("texture-{node_id}"),
            kind: "texture_resize".into(),
            label_fa: format!(
                "کوچک‌کردن بافت‌های {node_id} تا سقف {} پیکسل",
                effective.texture_max
            ),
            label_en: format!(
                "Downscale textures on {node_id} to {} px cap",
                effective.texture_max
            ),
            node_ids: vec![node_id],
            commands: Vec::new(),
            max_texture_size: effective.texture_max,
        });
    }
    // LOD fixes: simplify high-triangle sphere/capsule meshes on small budgets.
    if let Some(scene) = scene {
        let mut lod_idx = 0usize;
        for node in &scene.nodes {
            if !node.visible {
                continue;
            }
            for c in &node.components {
                if let Component::Mesh { shape } = c {
                    let replacement = match shape {
                        MeshShape::Sphere { radius } if *radius > 0.05 => Some((
                            MeshShape::Cylinder {
                                radius: *radius,
                                height: radius * 2.0,
                            },
                            "sphere",
                            "cylinder",
                            estimate_triangles(shape),
                        )),
                        MeshShape::Capsule { radius, height } if *height > 0.1 => Some((
                            MeshShape::Cylinder {
                                radius: *radius,
                                height: *height,
                            },
                            "capsule",
                            "cylinder",
                            estimate_triangles(shape),
                        )),
                        _ => None,
                    };
                    if let Some((new_shape, from, to, tris)) = replacement {
                        let resolved = new_shape;
                        fixes.push(ProfilerFix {
                            id: format!("lod-{lod_idx}"),
                            kind: "lod".into(),
                            label_fa: format!(
                                "سبک‌سازی LOD: تبدیل {from} «{}» به {to} ({} مثلث کمتر)",
                                node.name, tris
                            ),
                            label_en: format!(
                                "LOD simplify: {from} on \"{}\" to {to} (removes {tris} tris)",
                                node.name
                            ),
                            node_ids: vec![node.id.clone()],
                            commands: vec![json!({
                                "type": "setComponentField",
                                "nodeId": node.id,
                                "componentType": "mesh",
                                "field": "shape",
                                "value": serde_json::to_value(&resolved).unwrap_or(Value::Null)
                            })],
                            max_texture_size: effective.texture_max,
                        });
                        lod_idx += 1;
                    }
                }
            }
        }
    }
    // Instancing fixes: repeated identical meshes/materials share a multimesh.
    if let Some(scene) = scene {
        let expanded = crate::level::expand_scene_nodes(project, scene)
            .unwrap_or_else(|_| scene.nodes.clone());
        let mut groups: BTreeMap<String, Vec<(String, Vec<String>)>> = BTreeMap::new();
        for node in &expanded {
            if !node.visible {
                continue;
            }
            let mesh = node.components.iter().find_map(|c| match c {
                Component::Mesh { shape } => Some(shape),
                _ => None,
            });
            let Some(shape) = mesh else { continue };
            let mat = node.components.iter().find_map(|c| match c {
                Component::Material {
                    color,
                    roughness,
                    metalness,
                    ..
                } => Some((color.clone(), roughness, metalness)),
                _ => None,
            });
            let key = format!(
                "{}|{}",
                serde_json::to_string(shape).unwrap_or_default(),
                mat.map(|(c, r, m)| format!("{c}:{r:.2}:{m:.2}"))
                    .unwrap_or_default()
            );
            groups
                .entry(key)
                .or_default()
                .push((node.id.clone(), node.tags.clone()));
        }
        let mut gi = 0usize;
        for (key, members) in groups {
            if members.len() < 3 {
                continue;
            }
            let tag = format!("instanced:{:08x}", fnv_hash(&key) as u32);
            let node_ids: Vec<String> = members.iter().map(|(id, _)| id.clone()).collect();
            let commands: Vec<Value> = members
                .iter()
                .map(|(id, tags)| {
                    let mut new_tags = tags.clone();
                    if !new_tags.iter().any(|t| t == &tag) {
                        new_tags.push(tag.clone());
                    }
                    json!({"type": "setTags", "nodeId": id, "tags": new_tags})
                })
                .collect();
            fixes.push(ProfilerFix {
                id: format!("instancing-{gi}"),
                kind: "instancing".into(),
                label_fa: format!(
                    "ایجاد نمونه‌سازی (Multimesh) برای {} مش تکراری",
                    members.len()
                ),
                label_en: format!(
                    "Enable Multimesh instancing for {} repeated meshes",
                    members.len()
                ),
                node_ids,
                commands,
                max_texture_size: effective.texture_max,
            });
            gi += 1;
        }
    }
    let runtime_comparison = compare_runtime(&recount, &runtime);
    let benchmark = json!({
        "sceneId": scene_id,
        "preset": crate::graphics::preset_key(preset),
        "entities": recount.entities,
        "triangles": recount.triangles,
        "drawCalls": recount.draw_calls,
        "textureBytes": recount.texture_bytes,
        "instancedGroups": recount.instanced_groups,
        "sceneHash": crate::canonical::scene_hash(scene.unwrap_or(&Scene {
            id: String::new(),
            name_fa: String::new(),
            name_en: String::new(),
            root_node_ids: vec![],
            nodes: vec![],
            environment: Environment::default(),
            spawn_points: vec![],
            terrain: None,
        })).unwrap_or_default(),
    });
    Ok(ProfilerReport {
        scene_id,
        preset: crate::graphics::preset_key(preset).into(),
        preset_fa: crate::validate::preset_name_fa(preset).into(),
        preset_en: crate::validate::preset_name_en(preset).into(),
        recount,
        rows,
        green,
        amber,
        red,
        overall: overall.into(),
        within_budget,
        fixes,
        notes_fa: audit.notes_fa,
        notes_en: audit.notes_en,
        runtime,
        runtime_comparison,
        benchmark,
    })
}

/// Authoring-time warnings specific to the profiler that are not already
/// covered by the stage-14 validation codes (entity count and texture memory).
pub fn validate_profiler(project: &Project) -> Vec<crate::validate::ValidationIssue> {
    use crate::validate::{IssueSeverity, ValidationIssue};
    let mut out = Vec::new();
    let preset = project.settings.preset;
    let Ok(rc) = recount_scene(project, None, preset) else {
        return out;
    };
    let eff = effective_graphics(preset, &project.settings.advanced);
    let preset_fa = crate::validate::preset_name_fa(preset);
    let preset_en = crate::validate::preset_name_en(preset);
    if rc.entities > entity_limit(preset) {
        out.push(ValidationIssue {
            severity: IssueSeverity::Warning,
            code: "PROFILE_ENTITIES_OVER".into(),
            node_id: None,
            path: "profiler.entities".into(),
            message_fa: format!(
                "صحنه {} موجودیت داره و از سقف {} برای حالت {} بیشتره؛ اجسام تزئینی رو ادغام یا نمونه‌سازی کن.",
                rc.entities,
                entity_limit(preset),
                preset_fa
            ),
            message_en: format!(
                "The scene has {} entities, over the {} limit for the {} preset; merge or instance decorative objects.",
                rc.entities,
                entity_limit(preset),
                preset_en
            ),
        });
    }
    let cap = material_texture_budget(preset);
    if rc.texture_bytes > cap {
        out.push(ValidationIssue {
            severity: IssueSeverity::Warning,
            code: "PROFILE_TEXTURE_OVER".into(),
            node_id: None,
            path: "profiler.textureBytes".into(),
            message_fa: format!(
                "حافظهٔ بافت‌ها {} مگابایته و از سقف {} مگابایتی حالت {} بیشتره؛ بافت‌ها رو کوچک‌تر کن.",
                rc.texture_bytes / 1_048_576,
                cap / 1_048_576,
                preset_fa
            ),
            message_en: format!(
                "Texture memory is {} MB, over the {} MB limit for {}; downscale textures.",
                rc.texture_bytes / 1_048_576,
                cap / 1_048_576,
                preset_en
            ),
        });
    }
    let _ = eff;
    out
}
