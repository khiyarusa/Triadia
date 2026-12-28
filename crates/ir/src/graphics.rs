#![allow(clippy::field_reassign_with_default)]
//! Stage 14 graphics presets: preset definitions as data, advanced per-knob
//! overrides, device auto-detection and scene-vs-budget analysis. One source
//! of truth for the editor preview, Godot codegen, in-game settings menu and
//! the agent optimization tool.

use crate::lighting::shadow_light_budget;
use crate::types::{
    budget_for, estimate_triangles, AdvancedGraphics, Component, Preset, PresetBudget, Project,
    Scene,
};
use serde::{Deserialize, Serialize};

pub const PRESETS: [&str; 3] = ["weak", "balanced", "ultra"];
pub const SHADOW_QUALITIES: [&str; 4] = ["blob", "low", "medium", "high"];
pub const AA_MODES: [&str; 4] = ["none", "fxaa", "msaa2x", "msaa4x"];
pub const EFFECTS_MODES: [&str; 3] = ["cheap", "standard", "full"];

pub fn preset_key(preset: Preset) -> &'static str {
    match preset {
        Preset::Weak => "weak",
        Preset::Balanced => "balanced",
        Preset::Ultra => "ultra",
    }
}

pub fn preset_from_key(key: &str) -> Option<Preset> {
    match key.trim().to_ascii_lowercase().as_str() {
        "weak" => Some(Preset::Weak),
        "balanced" => Some(Preset::Balanced),
        "ultra" => Some(Preset::Ultra),
        _ => None,
    }
}

fn renderer_for(preset: Preset) -> &'static str {
    match preset {
        Preset::Weak => "gl_compatibility",
        Preset::Balanced => "mobile",
        Preset::Ultra => "forward_plus",
    }
}

/// Public preset record exposed by `/api/graphics/presets` and embedded in
/// the generated in-game settings menu.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PresetProfile {
    pub key: String,
    pub name_fa: String,
    pub name_en: String,
    pub renderer: String,
    pub renderer_restart_required: bool,
    pub render_scale: f64,
    pub dynamic_resolution: bool,
    pub fps_target: u32,
    pub shadow_quality: String,
    pub shadow_distance: f64,
    pub max_lights: u32,
    pub max_shadow_lights: u32,
    pub texture_max: u32,
    pub particle_multiplier: f64,
    pub aa_mode: String,
    pub lod_far: f64,
    pub physics_tick_hz: u32,
    pub effects: String,
}

/// Balanced defaults match `AdvancedGraphics::default()` byte-for-byte so
/// existing projects/fixtures keep their canonical hashes.
pub fn advanced_for_preset(preset: Preset) -> AdvancedGraphics {
    let mut a = AdvancedGraphics::default();
    match preset {
        Preset::Weak => {
            a.render_scale = 0.85;
            a.shadow_quality = "low".into();
            a.max_lights = 4;
            a.texture_max = 512;
            a.particle_multiplier = 0.5;
            a.aa_mode = "none".into();
            a.shadow_distance = 20.0;
            a.lod_far = 60.0;
            a.physics_tick_hz = 60;
            a.effects = "cheap".into();
            a.dynamic_resolution = true;
            a.fps_target = 30;
        }
        Preset::Balanced => {}
        Preset::Ultra => {
            a.render_scale = 1.0;
            a.shadow_quality = "high".into();
            a.max_lights = 16;
            a.texture_max = 2048;
            a.particle_multiplier = 1.0;
            a.aa_mode = "msaa4x".into();
            a.shadow_distance = 80.0;
            a.lod_far = 180.0;
            a.physics_tick_hz = 60;
            a.effects = "full".into();
            a.dynamic_resolution = false;
            a.fps_target = 60;
        }
    }
    a
}

pub fn profile_for_preset(preset: Preset) -> PresetProfile {
    let a = advanced_for_preset(preset);
    let (name_fa, name_en) = match preset {
        Preset::Weak => ("سبک", "Weak"),
        Preset::Balanced => ("متعادل", "Balanced"),
        Preset::Ultra => ("فوق‌العاده", "Ultra"),
    };
    PresetProfile {
        key: preset_key(preset).into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        renderer: renderer_for(preset).into(),
        renderer_restart_required: true,
        render_scale: a.render_scale,
        dynamic_resolution: a.dynamic_resolution,
        fps_target: a.fps_target,
        shadow_quality: a.shadow_quality,
        shadow_distance: a.shadow_distance,
        max_lights: a.max_lights,
        max_shadow_lights: shadow_light_budget(preset),
        texture_max: a.texture_max,
        particle_multiplier: a.particle_multiplier,
        aa_mode: a.aa_mode,
        lod_far: a.lod_far,
        physics_tick_hz: a.physics_tick_hz,
        effects: a.effects,
    }
}

pub fn profile_for(key: &str) -> PresetProfile {
    profile_for_preset(preset_from_key(key).unwrap_or(Preset::Balanced))
}

pub fn all_profiles() -> Vec<PresetProfile> {
    [Preset::Weak, Preset::Balanced, Preset::Ultra]
        .into_iter()
        .map(profile_for_preset)
        .collect()
}

/// Preset resolved with the project's hidden advanced overrides.
pub fn effective_profile(preset: Preset, a: &AdvancedGraphics) -> PresetProfile {
    let mut p = profile_for_preset(preset);
    p.render_scale = a.render_scale;
    p.dynamic_resolution = a.dynamic_resolution;
    p.fps_target = a.fps_target;
    p.shadow_quality = a.shadow_quality.clone();
    p.shadow_distance = a.shadow_distance;
    p.max_lights = a.max_lights;
    p.texture_max = a.texture_max;
    p.particle_multiplier = a.particle_multiplier;
    p.aa_mode = a.aa_mode.clone();
    p.lod_far = a.lod_far;
    p.physics_tick_hz = a.physics_tick_hz;
    p.effects = a.effects.clone();
    p
}

/// Detailed resolved graphics settings used in API payloads and audits.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsPresetDef {
    pub name: Preset,
    pub name_fa: String,
    pub name_en: String,
    pub renderer: String,
    pub resolution_scale: f64,
    pub dynamic_resolution: bool,
    pub target_fps: u32,
    pub shadows: String,
    pub shadow_quality: String,
    pub shadow_distance: f64,
    pub max_lights: u32,
    pub max_shadow_lights: u32,
    pub texture_max: u32,
    pub texture_max_hero: u32,
    pub texture_compression: String,
    pub aa_mode: String,
    pub msaa: u32,
    pub max_triangles: u32,
    pub max_draw_calls: u32,
    pub max_particles: u32,
    pub bloom: bool,
    pub ssao: bool,
    pub volumetric_fog: bool,
    pub effects: String,
    pub lod_distances: [f64; 3],
    pub physics_tick_hz: u32,
}

pub fn effective_graphics(preset: Preset, a: &AdvancedGraphics) -> GraphicsPresetDef {
    let base = budget_for(preset);
    let shadows = match a.shadow_quality.as_str() {
        "blob" => "blob",
        "high" => "full",
        _ => "directional",
    };
    let msaa = match a.aa_mode.as_str() {
        "msaa2x" => 2,
        "msaa4x" => 4,
        _ => 0,
    };
    let (texture_max_hero, texture_compression) = match preset {
        Preset::Weak => ((a.texture_max * 2).min(2048), "etc2_astc"),
        Preset::Balanced => ((a.texture_max * 2).min(4096), "astc_s3tc"),
        Preset::Ultra => (a.texture_max.clamp(2048, 4096), "bc7_astc"),
    };
    let lod_near = (a.lod_far * 0.25).max(4.0);
    let lod_mid = (a.lod_far * 0.55).max(lod_near + 1.0);
    let (name_fa, name_en) = match preset {
        Preset::Weak => ("سبک", "Weak"),
        Preset::Balanced => ("متعادل", "Balanced"),
        Preset::Ultra => ("فوق‌العاده", "Ultra"),
    };
    GraphicsPresetDef {
        name: preset,
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        renderer: renderer_for(preset).into(),
        resolution_scale: a.render_scale,
        dynamic_resolution: a.dynamic_resolution,
        target_fps: a.fps_target,
        shadows: shadows.into(),
        shadow_quality: a.shadow_quality.clone(),
        shadow_distance: a.shadow_distance,
        max_lights: a.max_lights,
        max_shadow_lights: shadow_light_budget(preset),
        texture_max: a.texture_max,
        texture_max_hero,
        texture_compression: texture_compression.into(),
        aa_mode: a.aa_mode.clone(),
        msaa,
        max_triangles: base.max_triangles,
        max_draw_calls: base.max_draw_calls,
        max_particles: (base.max_particles as f64 * a.particle_multiplier).round() as u32,
        bloom: a.effects == "full",
        ssao: a.effects == "full",
        volumetric_fog: a.effects == "full",
        effects: a.effects.clone(),
        lod_distances: [lod_near, lod_mid, a.lod_far],
        physics_tick_hz: a.physics_tick_hz,
    }
}

pub fn effective_budget(preset: Preset, a: &AdvancedGraphics) -> PresetBudget {
    let base = budget_for(preset);
    PresetBudget {
        max_lights: a.max_lights,
        max_texture: a.texture_max,
        max_triangles: base.max_triangles,
        max_draw_calls: base.max_draw_calls,
        max_particles: ((base.max_particles as f64 * a.particle_multiplier).round() as u32),
        max_texture_maps: base.max_texture_maps,
        max_cards: base.max_cards,
        max_enemies: base.max_enemies,
        max_animated_characters: base.max_animated_characters,
        shadows: a.shadow_quality != "blob",
        shadow_quality: match a.shadow_quality.as_str() {
            "blob" => "blob",
            "low" => "low",
            "high" => "high",
            _ => "medium",
        },
        render_scale: a.render_scale,
        aa_mode: match a.aa_mode.as_str() {
            "none" => "none",
            "fxaa" => "fxaa",
            "msaa2x" => "msaa2x",
            "msaa4x" => "msaa4x",
            _ => "fxaa",
        },
    }
}

/// Number of distinct texture maps in the project (material slots, material
/// extension slots, terrain layers and library texture assets).
pub fn texture_map_count(project: &Project) -> usize {
    let mut ids = std::collections::BTreeSet::new();
    for asset in &project.assets {
        if matches!(asset.kind, crate::types::AssetKind::Texture) {
            ids.insert(asset.id.clone());
        }
    }
    for scene in &project.scenes {
        if let Some(t) = &scene.terrain {
            for layer in &t.layers {
                if let Some(id) = &layer.texture_asset_id {
                    ids.insert(id.clone());
                }
            }
        }
        for node in &scene.nodes {
            for c in &node.components {
                match c {
                    Component::Material {
                        texture_asset_id: Some(id),
                        ..
                    } => {
                        ids.insert(id.clone());
                    }
                    Component::MaterialExt {
                        normal_texture_asset_id,
                        roughness_texture_asset_id,
                        metallic_texture_asset_id,
                        ao_texture_asset_id,
                        height_texture_asset_id,
                        ..
                    } => {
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
                            ids.insert(id.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for node in project.prefabs.iter().flat_map(|p| p.nodes.iter()) {
        for c in &node.components {
            if let Component::Material {
                texture_asset_id: Some(id),
                ..
            } = c
            {
                ids.insert(id.clone());
            }
        }
    }
    ids.len()
}

// ---------------------------------------------------------------------------
// Auto-detect: GPU/CPU/RAM tier suggestion (user can always override)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceProfile {
    pub cpu_cores: u32,
    pub ram_mb: u64,
    #[serde(default)]
    pub gpu_renderer: String,
    #[serde(default)]
    pub gpu_class: String,
    #[serde(default)]
    pub mobile: bool,
    #[serde(default)]
    pub os: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PresetSuggestion {
    pub suggested: Preset,
    pub suggested_key: String,
    pub reason_fa: String,
    pub reason_en: String,
    pub battery_note_fa: String,
    pub battery_note_en: String,
}

pub fn classify_gpu(renderer: &str) -> &'static str {
    let r = renderer.to_ascii_lowercase();
    if r.is_empty() {
        return "unknown";
    }
    if r.contains("swiftshader")
        || r.contains("llvmpipe")
        || r.contains("software")
        || r.contains("simple-framebuffer")
        || r.contains("virtio")
        || r.contains("qemu")
        || r.contains("vmware")
    {
        return "software";
    }
    if r.contains("intel")
        || r.contains("uhd")
        || r.contains("hd graphics")
        || r.contains("mali")
        || r.contains("adreno")
        || r.contains("powervr")
    {
        return "integrated";
    }
    if r.contains("nvidia")
        || r.contains("geforce")
        || r.contains("rtx")
        || r.contains("radeon rx")
        || r.contains("apple m")
    {
        return "discrete";
    }
    "unknown"
}

pub fn suggest_preset(profile: &DeviceProfile) -> PresetSuggestion {
    let cores = profile.cpu_cores.max(1);
    let ram = profile.ram_mb.max(256);
    let gpu = if profile.gpu_class.is_empty() {
        classify_gpu(&profile.gpu_renderer)
    } else {
        profile.gpu_class.as_str()
    };
    let battery_note_fa = "روی اندروید پیش‌فرض «متعادل» است؛ اگه گوشی ۳ گیگ حافظه یا کمتر داره «سبک» رو انتخاب کن تا باتری کم‌تر خرج بشه و گرم نشه.".to_string();
    let battery_note_en = "On Android the default is Balanced; if the phone has 3 GB RAM or less choose Weak to save battery and avoid heat.".to_string();
    let (suggested, reason_fa, reason_en) = if cores <= 2
        || ram <= 4096
        || gpu == "software"
        || (profile.mobile && ram <= 3072)
    {
        let why_fa = if gpu == "software" {
            "پردازش گرافیکی این دستگاه نرم‌افزاریه".to_string()
        } else if ram <= 4096 {
            format!(
                "این دستگاه {} گیگ حافظه داره",
                (ram as f64 / 1024.0).round() as u64
            )
        } else {
            format!("این دستگاه {} هسته پردازشی داره", cores)
        };
        let why_en = if gpu == "software" {
            "graphics on this device are software-rendered".to_string()
        } else if ram <= 4096 {
            format!(
                "this device has {} GB of memory",
                (ram as f64 / 1024.0).round() as u64
            )
        } else {
            format!("this device has {} CPU cores", cores)
        };
        (
            Preset::Weak,
            format!("{why_fa}؛ حالت سبک پیشنهاد می‌شه تا بازی روون اجرا بشه."),
            format!("{why_en}; the Weak preset is suggested so the game runs smoothly."),
        )
    } else if !profile.mobile && cores >= 8 && ram >= 16_384 && gpu == "discrete" {
        (
            Preset::Ultra,
            "پردازنده، حافظه و کارت گرافیک این دستگاه قویه؛ حالت فوق‌العاده پیشنهاد می‌شه.".into(),
            "This device has a strong CPU, plenty of memory and a discrete GPU; Ultra is suggested.".into(),
        )
    } else {
        (
            Preset::Balanced,
            format!(
                "این دستگاه {} هسته و حدود {} گیگ حافظه داره؛ حالت متعادل پیشنهاد می‌شه.",
                cores,
                (ram as f64 / 1024.0).round() as u64
            ),
            format!(
                "This device has {} cores and about {} GB of memory; Balanced is suggested.",
                cores,
                (ram as f64 / 1024.0).round() as u64
            ),
        )
    };
    PresetSuggestion {
        suggested,
        suggested_key: preset_key(suggested).into(),
        reason_fa,
        reason_en,
        battery_note_fa,
        battery_note_en,
    }
}

// ---------------------------------------------------------------------------
// Scene vs budget analysis and optimization proposals
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsUsage {
    pub triangles: u32,
    pub lights: u32,
    pub shadow_lights: u32,
    pub particles: u32,
    pub meshes: u32,
    pub materials: u32,
    pub estimated_draw_calls: u32,
    pub material_texture_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsAuditIssue {
    pub code: String,
    pub current: u64,
    pub limit: u64,
    pub message_fa: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "action",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GraphicsFixAction {
    SetParticleAmount { node_id: String, amount: u32 },
    SetLightShadows { node_id: String, shadows: bool },
    SetNodeVisible { node_id: String, visible: bool },
    SetTerrainResolution { scene_id: String, resolution: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsFix {
    pub kind: String,
    pub label_fa: String,
    pub label_en: String,
    pub node_ids: Vec<String>,
    pub action: GraphicsFixAction,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsAudit {
    pub scene_id: String,
    pub preset: Preset,
    pub effective: GraphicsPresetDef,
    pub usage: GraphicsUsage,
    pub issues: Vec<GraphicsAuditIssue>,
    pub fixes: Vec<GraphicsFix>,
    pub notes_fa: Vec<String>,
    pub notes_en: Vec<String>,
}

impl GraphicsAudit {
    pub fn within_budget(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Analyse one scene against the effective preset budgets and build concrete
/// Command Bus fix actions (terrain decimation, particle reduction, overflow
/// light disable, shadow capping). Texture compression guidance points to the
/// existing material downscale action.
pub fn analyze_scene_budget(
    project: &Project,
    scene_id: Option<&str>,
    target_preset: Option<Preset>,
) -> Result<GraphicsAudit, String> {
    let scene: &Scene = match scene_id {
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
    let preset = target_preset.unwrap_or(project.settings.preset);
    let adv = if target_preset.is_some() {
        advanced_for_preset(preset)
    } else {
        project.settings.advanced.clone()
    };
    let effective = effective_graphics(preset, &adv);
    let expanded =
        crate::level::expand_scene_nodes(project, scene).unwrap_or_else(|_| scene.nodes.clone());

    let mut triangles = 0u32;
    let mut meshes = 0u32;
    let mut materials = 0u32;
    let mut particles = 0u32;
    let mut texture_bytes = 0u64;
    let mut light_nodes: Vec<(String, bool)> = Vec::new();
    for node in &expanded {
        if !node.visible {
            continue;
        }
        let mut is_light = false;
        let mut light_shadows = false;
        let mut particle_amount = 0u32;
        for c in &node.components {
            match c {
                Component::Mesh { shape } => {
                    triangles += estimate_triangles(shape);
                    meshes += 1;
                }
                Component::Particle {
                    amount, emitting, ..
                } if *emitting => {
                    particle_amount = *amount;
                }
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
                    is_light = true;
                    light_shadows = *shadows;
                }
                _ => {}
            }
        }
        if is_light {
            light_nodes.push((node.id.clone(), light_shadows));
        }
        if particle_amount > 0 {
            particles += particle_amount;
        }
    }
    let lights = light_nodes.len() as u32;
    let shadow_lights = light_nodes.iter().filter(|(_, s)| *s).count() as u32;
    let estimated_draw_calls = if meshes > 0 { meshes * 2 } else { 0 };
    let usage = GraphicsUsage {
        triangles,
        lights,
        shadow_lights,
        particles,
        meshes,
        materials,
        estimated_draw_calls,
        material_texture_bytes: texture_bytes,
    };

    let mut issues = Vec::new();
    let mut fixes = Vec::new();
    let mut notes_fa = Vec::new();
    let mut notes_en = Vec::new();
    let preset_fa = crate::validate::preset_name_fa(preset);
    let preset_en = crate::validate::preset_name_en(preset);

    if triangles > effective.max_triangles {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_TRIANGLES".into(),
            current: triangles as u64,
            limit: effective.max_triangles as u64,
            message_fa: format!(
                "حجم مش‌های صحنه حدود {} مثلثه و از حد {} برای حالت {} بیشتره.",
                triangles, effective.max_triangles, preset_fa
            ),
            message_en: format!(
                "Scene meshes total about {} triangles, over the {} limit for the {} preset.",
                triangles, effective.max_triangles, preset_en
            ),
        });
    }
    if lights > effective.max_lights {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_LIGHTS".into(),
            current: lights as u64,
            limit: effective.max_lights as u64,
            message_fa: format!(
                "تعداد نورهای صحنه {} تاست و از حد {} در حالت {} بیشتره.",
                lights, effective.max_lights, preset_fa
            ),
            message_en: format!(
                "Scene has {} lights, over the {} limit for the {} preset.",
                lights, effective.max_lights, preset_en
            ),
        });
        let mut ordered: Vec<(String, bool)> = Vec::new();
        for node in &expanded {
            if !node.visible {
                continue;
            }
            let mut is_light = false;
            let mut directional = false;
            for c in &node.components {
                if let Component::Light { light_type, .. } = c {
                    if light_type != "ambient" {
                        is_light = true;
                        directional = light_type == "directional";
                    }
                }
            }
            if is_light {
                ordered.push((node.id.clone(), directional));
            }
        }
        ordered.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (node_id, _) in ordered.into_iter().skip(effective.max_lights as usize) {
            fixes.push(GraphicsFix {
                kind: "disable_light".into(),
                label_fa: format!("خاموش‌کردن نور اضافهٔ {node_id}"),
                label_en: format!("Turn off extra light {node_id}"),
                node_ids: vec![node_id.clone()],
                action: GraphicsFixAction::SetNodeVisible {
                    node_id,
                    visible: false,
                },
            });
        }
    }
    if shadow_lights > effective.max_shadow_lights {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_SHADOW_LIGHTS".into(),
            current: shadow_lights as u64,
            limit: effective.max_shadow_lights as u64,
            message_fa: format!(
                "{} نور سایه‌دار داری ولی حالت {} حداکثر {} تا اجازه می‌ده.",
                shadow_lights, preset_fa, effective.max_shadow_lights
            ),
            message_en: format!(
                "{} shadow-casting lights used but {} allows {}; turn off extra shadows or pick a lighter preset.",
                shadow_lights, preset_en, effective.max_shadow_lights
            ),
        });
        let mut shadow_ids: Vec<String> = Vec::new();
        for node in &expanded {
            if !node.visible {
                continue;
            }
            let mut directional = false;
            let mut shadows = false;
            for c in &node.components {
                if let Component::Light {
                    light_type,
                    shadows: s,
                    ..
                } = c
                {
                    if light_type != "ambient" {
                        directional = light_type == "directional";
                        shadows = *s;
                    }
                }
            }
            if shadows {
                if directional {
                    shadow_ids.insert(0, node.id.clone());
                } else {
                    shadow_ids.push(node.id.clone());
                }
            }
        }
        let mut seen_shadow = std::collections::BTreeSet::new();
        shadow_ids.retain(|id| seen_shadow.insert(id.clone()));
        for node_id in shadow_ids
            .into_iter()
            .skip(effective.max_shadow_lights as usize)
        {
            fixes.push(GraphicsFix {
                kind: "cap_shadows".into(),
                label_fa: format!("خاموش‌کردن سایهٔ نور {node_id}"),
                label_en: format!("Turn off shadows on light {node_id}"),
                node_ids: vec![node_id.clone()],
                action: GraphicsFixAction::SetLightShadows {
                    node_id,
                    shadows: false,
                },
            });
        }
    }
    if particles > effective.max_particles {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_PARTICLES".into(),
            current: particles as u64,
            limit: effective.max_particles as u64,
            message_fa: format!(
                "تعداد ذره‌ها {} تاست و از حد {} در حالت {} بیشتره.",
                particles, effective.max_particles, preset_fa
            ),
            message_en: format!(
                "Scene has {} live particles, over the {} limit for the {} preset.",
                particles, effective.max_particles, preset_en
            ),
        });
        let limit = effective.max_particles.max(1);
        if particles > 0 {
            for node in &expanded {
                if !node.visible {
                    continue;
                }
                for c in &node.components {
                    if let Component::Particle {
                        amount, emitting, ..
                    } = c
                    {
                        if *emitting && *amount > 0 {
                            let scaled =
                                ((*amount as u64 * limit as u64) / particles as u64).max(1) as u32;
                            if scaled < *amount {
                                fixes.push(GraphicsFix {
                                    kind: "reduce_particles".into(),
                                    label_fa: format!(
                                        "کم‌کردن ذره‌های {} از {} به {}",
                                        node.name, amount, scaled
                                    ),
                                    label_en: format!(
                                        "Reduce particles on {} from {} to {}",
                                        node.name, amount, scaled
                                    ),
                                    node_ids: vec![node.id.clone()],
                                    action: GraphicsFixAction::SetParticleAmount {
                                        node_id: node.id.clone(),
                                        amount: scaled,
                                    },
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    if estimated_draw_calls > effective.max_draw_calls {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_DRAW_CALLS".into(),
            current: estimated_draw_calls as u64,
            limit: effective.max_draw_calls as u64,
            message_fa: format!(
                "تعداد تقریبی درخواست‌های رسم {} است و از حد {} در حالت {} بیشتره؛ مش‌های شبیه رو یکی کن.",
                estimated_draw_calls, effective.max_draw_calls, preset_fa
            ),
            message_en: format!(
                "Estimated draw calls {} exceed the {} limit for the {} preset; merge repeated meshes or instance them.",
                estimated_draw_calls, effective.max_draw_calls, preset_en
            ),
        });
    }
    let cap_bytes = crate::materials::material_texture_budget(preset);
    if texture_bytes > cap_bytes {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_MATERIAL_TEXTURE".into(),
            current: texture_bytes,
            limit: cap_bytes,
            message_fa: format!(
                "بافت‌های متریال‌ها حدود {} مگابایته و از سقف {} مگابایتی حالت {} بیشتره؛ از دکمهٔ کوچک‌کردن بافت استفاده کن.",
                texture_bytes / (1024 * 1024),
                cap_bytes / (1024 * 1024),
                preset_fa
            ),
            message_en: format!(
                "Material textures need about {} MB, over the {} MB limit for {} mode; use the texture downscale action.",
                texture_bytes / (1024 * 1024),
                cap_bytes / (1024 * 1024),
                preset_en
            ),
        });
    }
    let map_count = texture_map_count(project);
    let max_maps = budget_for(preset).max_texture_maps as usize;
    if map_count > max_maps {
        issues.push(GraphicsAuditIssue {
            code: "OVER_BUDGET_TEXTURES".into(),
            current: map_count as u64,
            limit: max_maps as u64,
            message_fa: format!(
                "تعداد نقشه‌های بافت {} تاست و از سقف {} در حالت {} بیشتره؛ بافت‌های اضافه یا تکراری رو کم کن.",
                map_count, max_maps, preset_fa
            ),
            message_en: format!(
                "Texture map count is {}, over the {} limit for the {} preset; remove or deduplicate extra textures.",
                map_count, max_maps, preset_en
            ),
        });
    }
    if let Some(terrain) = &scene.terrain {
        let tbudget = terrain.budget(preset);
        let terrain_tris = terrain.triangle_count(preset);
        if terrain.resolution > tbudget.effective_resolution || terrain_tris > tbudget.max_triangles
        {
            issues.push(GraphicsAuditIssue {
                code: "OVER_BUDGET_TERRAIN".into(),
                current: terrain_tris as u64,
                limit: tbudget.max_triangles as u64,
                message_fa: format!(
                    "زمین {} مثلث داره و رزولوشن {} برای حالت {} بالاست؛ رزولوشن {} پیشنهاد می‌شه.",
                    terrain_tris, terrain.resolution, preset_fa, tbudget.effective_resolution
                ),
                message_en: format!(
                    "Terrain has {} triangles and resolution {} is high for {}; resolution {} is suggested.",
                    terrain_tris, terrain.resolution, preset_en, tbudget.effective_resolution
                ),
            });
            let target_res = terrain
                .resolution
                .min(tbudget.effective_resolution)
                .max(crate::terrain::TERRAIN_MIN_RES);
            if target_res < terrain.resolution {
                fixes.push(GraphicsFix {
                    kind: "decimate_terrain".into(),
                    label_fa: format!(
                        "کم‌کردن رزولوشن زمین از {} به {}",
                        terrain.resolution, target_res
                    ),
                    label_en: format!(
                        "Decimate terrain resolution from {} to {}",
                        terrain.resolution, target_res
                    ),
                    node_ids: vec![scene.id.clone()],
                    action: GraphicsFixAction::SetTerrainResolution {
                        scene_id: scene.id.clone(),
                        resolution: target_res,
                    },
                });
            }
        }
    }
    if !fixes.is_empty() {
        notes_fa.push(format!(
            "{} پیشنهاد بهینه‌سازی آماده است؛ پیش‌نمایش Diff رو ببین و بعد ثبت کن.",
            fixes.len()
        ));
        notes_en.push(format!(
            "{} optimization fix(es) ready; review the Diff preview, then apply.",
            fixes.len()
        ));
    }
    notes_fa.push(
        "برای فشرده‌سازی بافت‌ها از دکمهٔ کوچک‌کردن بافت در پنل متریال یا تنظیمات بافت استفاده کن."
            .into(),
    );
    notes_en.push("For texture compression use the texture downscale action in the Materials panel or texture settings.".into());
    Ok(GraphicsAudit {
        scene_id: scene.id.clone(),
        preset,
        effective,
        usage,
        issues,
        fixes,
        notes_fa,
        notes_en,
    })
}

/// Probe the real machine (Linux /proc + /sys, with test overrides through
/// TRIADIA_DEVICE_RAM_MB, TRIADIA_DEVICE_CORES and TRIADIA_DEVICE_GPU).
pub fn probe_device() -> DeviceProfile {
    let ram_mb = std::env::var("TRIADIA_DEVICE_RAM_MB")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or_else(|| {
            std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|text| {
                    text.lines().find_map(|line| {
                        line.strip_prefix("MemTotal:")
                            .and_then(|rest| rest.split_whitespace().next())
                            .and_then(|kb| kb.parse::<u64>().ok())
                            .map(|kb| kb / 1024)
                    })
                })
                .unwrap_or(0)
        });
    let cpu_cores = std::env::var("TRIADIA_DEVICE_CORES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get() as u32)
                .unwrap_or(1)
        });
    let gpu_renderer = std::env::var("TRIADIA_DEVICE_GPU").unwrap_or_else(|_| {
        let mut found = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with("card") || name.contains('-') {
                    continue;
                }
                let dev = entry.path().join("device");
                let vendor = std::fs::read_to_string(dev.join("vendor"))
                    .map(|s| s.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let driver = std::fs::read_to_string(dev.join("uevent"))
                    .ok()
                    .and_then(|t| {
                        t.lines()
                            .find(|l| l.starts_with("DRIVER="))
                            .map(|l| l.trim_start_matches("DRIVER=").to_string())
                    })
                    .unwrap_or_default();
                let v = match vendor.as_str() {
                    "0x10de" => "NVIDIA",
                    "0x1002" => "AMD Radeon",
                    "0x8086" => "Intel",
                    "0x1af4" => "virtio software",
                    "0x1234" => "QEMU software",
                    "0x15ad" => "VMware software",
                    _ => "",
                };
                if !v.is_empty() || !driver.is_empty() {
                    found.push(format!("{v} {driver}").trim().to_string());
                }
            }
        }
        if found.is_empty() {
            // No DRM node on a headless host: treat as software floor unless
            // overridden via TRIADIA_DEVICE_GPU.
            "llvmpipe software (no DRM GPU)".to_string()
        } else {
            found.sort();
            found.dedup();
            found.join(", ")
        }
    });
    let gpu_class = classify_gpu(&gpu_renderer).to_string();
    let mobile = std::env::var("TRIADIA_DEVICE_MOBILE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or_else(|_| std::path::Path::new("/system/build.prop").exists());
    DeviceProfile {
        cpu_cores,
        ram_mb,
        gpu_renderer,
        gpu_class,
        mobile,
        os: std::env::consts::OS.to_string(),
    }
}
