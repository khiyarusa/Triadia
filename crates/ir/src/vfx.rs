//! Stage 26 particles and VFX: emitter IR, 10 presets, curves, trails/decals
//! stubs, weather, accessibility flash caps and weak/balanced/ultra budgets.

use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const VFX_TEMPLATE_ID: &str = "vfx-board-v1";
pub const VFX_TEMPLATE_VERSION: u32 = 1;
pub const VFX_PRESETS: [&str; 10] = [
    "fire",
    "smoke",
    "sparks",
    "magic",
    "rain",
    "snow",
    "dust",
    "explosion",
    "heal",
    "confetti",
];
pub const EMITTER_SHAPES: [&str; 5] = ["point", "sphere", "box", "cone", "ring"];
pub const EASINGS: [&str; 4] = ["linear", "ease_in", "ease_out", "ease_in_out"];
pub const PARTICLE_MODES: [&str; 2] = ["gpu", "cpu"];
pub const WEATHER_KINDS: [&str; 4] = ["clear", "rain", "snow", "fog"];
pub const WEATHER_HOOKS: [&str; 6] = [
    "wet_ground",
    "rain_splash",
    "reduced_traction",
    "cold_damage",
    "visibility_fog",
    "audio_rain",
];

fn default_version() -> u32 {
    VFX_TEMPLATE_VERSION
}
fn default_true() -> bool {
    true
}
fn default_preset() -> String {
    "fire".into()
}
fn default_shape() -> String {
    "sphere".into()
}
fn default_shape_size() -> [f64; 3] {
    [0.4, 0.4, 0.4]
}
fn default_radius() -> f64 {
    0.4
}
fn default_amount() -> u32 {
    24
}
fn default_lifetime() -> f64 {
    1.2
}
fn default_rate() -> f64 {
    18.0
}
fn default_velocity() -> [f64; 3] {
    [0.0, 1.6, 0.0]
}
fn default_spread() -> f64 {
    35.0
}
fn default_gravity() -> [f64; 3] {
    [0.0, 0.0, 0.0]
}
fn default_color_start() -> String {
    "#ffb347".into()
}
fn default_color_end() -> String {
    "#d64545".into()
}
fn default_curve_start() -> f64 {
    0.6
}
fn default_curve_end() -> f64 {
    1.0
}
fn default_alpha_start() -> f64 {
    1.0
}
fn default_mode() -> String {
    "gpu".into()
}
fn default_seed() -> u32 {
    26
}
fn default_flash() -> f64 {
    0.2
}
fn default_weather_kind() -> String {
    "rain".into()
}
fn default_density() -> f64 {
    0.6
}
fn default_fog_density() -> f64 {
    0.02
}
fn default_flash_cap() -> f64 {
    0.35
}
fn default_trail_width_start() -> f64 {
    0.3
}
fn default_trail_width_end() -> f64 {
    0.02
}
fn default_trail_lifetime() -> f64 {
    0.35
}
fn default_decal_size() -> [f64; 3] {
    [0.8, 0.8, 0.8]
}
fn default_decal_lifetime() -> f64 {
    6.0
}
fn default_decal_max() -> u32 {
    12
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxCurve {
    #[serde(default = "default_curve_start")]
    pub start: f64,
    #[serde(default = "default_curve_end")]
    pub end: f64,
    #[serde(default = "default_easing")]
    pub easing: String,
}
fn default_easing() -> String {
    "ease_out".into()
}
impl Default for VfxCurve {
    fn default() -> Self {
        Self {
            start: 0.6,
            end: 1.0,
            easing: "ease_out".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxEmitter {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default)]
    pub position: [f64; 3],
    #[serde(default = "default_shape")]
    pub shape: String,
    #[serde(default = "default_shape_size")]
    pub shape_size: [f64; 3],
    #[serde(default = "default_radius")]
    pub radius: f64,
    #[serde(default = "default_amount")]
    pub amount: u32,
    #[serde(default = "default_lifetime")]
    pub lifetime: f64,
    #[serde(default = "default_rate")]
    pub rate: f64,
    #[serde(default = "default_velocity")]
    pub velocity: [f64; 3],
    #[serde(default = "default_spread")]
    pub spread_deg: f64,
    #[serde(default = "default_gravity")]
    pub gravity: [f64; 3],
    #[serde(default = "default_color_start")]
    pub color_start: String,
    #[serde(default = "default_color_end")]
    pub color_end: String,
    #[serde(default)]
    pub size_curve: VfxCurve,
    #[serde(default = "default_alpha_start")]
    pub alpha_start: f64,
    #[serde(default)]
    pub alpha_end: f64,
    #[serde(default)]
    pub size_start: f64,
    #[serde(default)]
    pub emissive: bool,
    #[serde(default)]
    pub additive: bool,
    #[serde(default)]
    pub sub_emitter_stub: bool,
    #[serde(default)]
    pub collision: bool,
    #[serde(default)]
    pub collision_cost: u32,
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_seed")]
    pub seed: u32,
    #[serde(default)]
    pub trail_id: Option<String>,
    #[serde(default)]
    pub decal_stub: bool,
    #[serde(default = "default_flash")]
    pub flash_intensity: f64,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub one_shot: bool,
}
impl Default for VfxEmitter {
    fn default() -> Self {
        vfx_preset("fire")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxTrail {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default = "default_trail_width_start")]
    pub width_start: f64,
    #[serde(default = "default_trail_width_end")]
    pub width_end: f64,
    #[serde(default = "default_trail_lifetime")]
    pub lifetime: f64,
    #[serde(default = "default_color_start")]
    pub color_start: String,
    #[serde(default = "default_color_end")]
    pub color_end: String,
    #[serde(default = "default_true")]
    pub ribbon: bool,
}
impl Default for VfxTrail {
    fn default() -> Self {
        Self {
            id: "trail-0".into(),
            name_fa: "رد دنباله".into(),
            name_en: "Motion trail".into(),
            node_id: None,
            width_start: default_trail_width_start(),
            width_end: default_trail_width_end(),
            lifetime: default_trail_lifetime(),
            color_start: "#7fe7ff".into(),
            color_end: "#ffffff".into(),
            ribbon: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxDecal {
    pub id: String,
    #[serde(default)]
    pub texture_asset_id: Option<String>,
    #[serde(default = "default_decal_size")]
    pub size: [f64; 3],
    #[serde(default = "default_decal_lifetime")]
    pub lifetime: f64,
    #[serde(default = "default_decal_max")]
    pub max_count: u32,
    #[serde(default = "default_true")]
    pub stub: bool,
}
impl Default for VfxDecal {
    fn default() -> Self {
        Self {
            id: "decal-0".into(),
            texture_asset_id: None,
            size: default_decal_size(),
            lifetime: default_decal_lifetime(),
            max_count: default_decal_max(),
            stub: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_weather_kind")]
    pub kind: String,
    #[serde(default = "default_density")]
    pub density: f64,
    #[serde(default)]
    pub wind: [f64; 3],
    #[serde(default = "default_fog_density")]
    pub fog_density: f64,
    #[serde(default)]
    pub splash_collision: bool,
    #[serde(default)]
    pub gameplay_hooks: Vec<String>,
    #[serde(default)]
    pub audio_asset_id: Option<String>,
}
impl Default for WeatherConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            kind: default_weather_kind(),
            density: default_density(),
            wind: [0.6, 0.0, 0.2],
            fog_density: default_fog_density(),
            splash_collision: true,
            gameplay_hooks: vec!["wet_ground".into(), "rain_splash".into()],
            audio_asset_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxAccessibility {
    #[serde(default = "default_true")]
    pub flashing_enabled: bool,
    #[serde(default = "default_flash_cap")]
    pub flash_intensity_cap: f64,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default = "default_true")]
    pub keep_gameplay_visible: bool,
}
impl Default for VfxAccessibility {
    fn default() -> Self {
        Self {
            flashing_enabled: true,
            flash_intensity_cap: default_flash_cap(),
            reduce_motion: false,
            keep_gameplay_visible: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emitters: Vec<VfxEmitter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trails: Vec<VfxTrail>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decals: Vec<VfxDecal>,
    #[serde(default)]
    pub weather: WeatherConfig,
    #[serde(default)]
    pub accessibility: VfxAccessibility,
}
impl Default for VfxConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: VFX_TEMPLATE_VERSION,
            variant: String::new(),
            emitters: Vec::new(),
            trails: Vec::new(),
            decals: Vec::new(),
            weather: WeatherConfig::default(),
            accessibility: VfxAccessibility::default(),
        }
    }
}
impl VfxConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.emitters.is_empty()
            && self.trails.is_empty()
            && self.decals.is_empty()
            && self.weather == WeatherConfig::default()
            && self.accessibility == VfxAccessibility::default()
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty() || !self.emitters.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxBudget {
    pub preset: String,
    pub max_particles: u32,
    pub max_emitters: u32,
    pub max_trails: u32,
    pub max_weather_particles: u32,
    pub max_collision_emitters: u32,
    pub max_overdraw_layers: u32,
}

pub fn vfx_budget(preset: Preset) -> VfxBudget {
    match preset {
        Preset::Weak => VfxBudget {
            preset: "weak".into(),
            max_particles: 260,
            max_emitters: 10,
            max_trails: 4,
            max_weather_particles: 180,
            max_collision_emitters: 1,
            max_overdraw_layers: 2,
        },
        Preset::Balanced => VfxBudget {
            preset: "balanced".into(),
            max_particles: 900,
            max_emitters: 18,
            max_trails: 8,
            max_weather_particles: 500,
            max_collision_emitters: 2,
            max_overdraw_layers: 4,
        },
        Preset::Ultra => VfxBudget {
            preset: "ultra".into(),
            max_particles: 3000,
            max_emitters: 32,
            max_trails: 16,
            max_weather_particles: 1400,
            max_collision_emitters: 4,
            max_overdraw_layers: 16,
        },
    }
}

pub fn vfx_preset(name: &str) -> VfxEmitter {
    let preset = if VFX_PRESETS.contains(&name) {
        name
    } else {
        "fire"
    };
    let (
        fa,
        en,
        shape,
        amount,
        lifetime,
        rate,
        vel,
        spread,
        gravity,
        c0,
        c1,
        size0,
        additive,
        emissive,
        collision,
        flash,
        one_shot,
    ) = match preset {
        "smoke" => (
            "دود",
            "Smoke",
            "sphere",
            60,
            2.6,
            18.0,
            [0.0, 1.2, 0.0],
            28.0,
            [0.0, 0.35, 0.0],
            "#8b8f96",
            "#3c4046",
            0.7,
            false,
            false,
            false,
            0.0,
            false,
        ),
        "sparks" => (
            "جرقه",
            "Sparks",
            "cone",
            70,
            0.55,
            42.0,
            [0.0, 4.2, 0.0],
            55.0,
            [0.0, -9.0, 0.0],
            "#fff2a8",
            "#ff7a1a",
            0.16,
            true,
            true,
            true,
            0.55,
            false,
        ),
        "magic" => (
            "جادو",
            "Magic",
            "ring",
            70,
            1.4,
            24.0,
            [0.0, 1.1, 0.0],
            180.0,
            [0.0, 0.4, 0.0],
            "#b388ff",
            "#39d5ff",
            0.22,
            true,
            true,
            false,
            0.3,
            false,
        ),
        "rain" => (
            "باران",
            "Rain",
            "box",
            60,
            0.9,
            60.0,
            [0.0, -9.0, 0.0],
            4.0,
            [0.0, -6.0, 0.0],
            "#9fd7ff",
            "#5f9ed6",
            0.08,
            false,
            false,
            false,
            0.0,
            false,
        ),
        "snow" => (
            "برف",
            "Snow",
            "box",
            60,
            3.0,
            20.0,
            [0.0, -1.0, 0.0],
            60.0,
            [0.0, -0.08, 0.0],
            "#ffffff",
            "#bfe6ff",
            0.14,
            false,
            false,
            false,
            0.0,
            false,
        ),
        "dust" => (
            "گرد و خاک",
            "Dust",
            "box",
            50,
            1.8,
            14.0,
            [0.2, 0.5, 0.0],
            70.0,
            [0.0, -0.15, 0.0],
            "#c9b48a",
            "#8f7c5a",
            0.2,
            false,
            false,
            false,
            0.0,
            false,
        ),
        "explosion" => (
            "انفجار",
            "Explosion",
            "sphere",
            70,
            0.8,
            0.0,
            [0.0, 2.4, 0.0],
            180.0,
            [0.0, -5.0, 0.0],
            "#fff1b8",
            "#ff4d1c",
            0.5,
            true,
            true,
            false,
            0.8,
            true,
        ),
        "heal" => (
            "درمان",
            "Heal",
            "ring",
            50,
            1.6,
            16.0,
            [0.0, 0.9, 0.0],
            90.0,
            [0.0, 0.8, 0.0],
            "#8dffb0",
            "#2bd67b",
            0.26,
            true,
            true,
            false,
            0.1,
            false,
        ),
        "confetti" => (
            "کاغذرنگی",
            "Confetti",
            "box",
            70,
            2.2,
            26.0,
            [0.0, 3.2, 0.0],
            80.0,
            [0.0, -3.2, 0.0],
            "#ff5fa2",
            "#42c7ff",
            0.18,
            false,
            true,
            false,
            0.25,
            false,
        ),
        _ => (
            "آتش",
            "Fire",
            "sphere",
            80,
            1.0,
            28.0,
            [0.0, 1.8, 0.0],
            35.0,
            [0.0, 0.6, 0.0],
            "#ffd166",
            "#e63946",
            0.42,
            true,
            true,
            false,
            0.35,
            false,
        ),
    };
    VfxEmitter {
        id: format!("vfx-{preset}"),
        name_fa: fa.into(),
        name_en: en.into(),
        preset: preset.into(),
        node_id: None,
        position: [0.0, 1.2, 0.0],
        shape: shape.into(),
        shape_size: [1.6, 0.3, 1.2],
        radius: 0.4,
        amount,
        lifetime,
        rate,
        velocity: vel,
        spread_deg: spread,
        gravity,
        color_start: c0.into(),
        color_end: c1.into(),
        size_curve: VfxCurve {
            start: size0,
            end: if preset == "explosion" || preset == "smoke" {
                size0 * 2.2
            } else {
                size0 * 0.4
            },
            easing: if preset == "explosion" {
                "ease_out".into()
            } else {
                "linear".into()
            },
        },
        alpha_start: 1.0,
        alpha_end: if preset == "smoke" { 0.0 } else { 0.2 },
        size_start: size0,
        emissive,
        additive,
        sub_emitter_stub: preset == "explosion" || preset == "fire",
        collision,
        collision_cost: if collision { 2 } else { 0 },
        mode: if preset == "snow" || preset == "dust" {
            "cpu".into()
        } else {
            "gpu".into()
        },
        seed: 26 + VFX_PRESETS.iter().position(|p| *p == preset).unwrap_or(0) as u32,
        trail_id: None,
        decal_stub: false,
        flash_intensity: flash,
        enabled: true,
        one_shot,
    }
}

pub fn weather_particles(weather: &WeatherConfig, preset: Preset) -> u32 {
    if !weather.enabled || weather.kind == "clear" || weather.kind == "fog" {
        return 0;
    }
    let requested = (weather.density.clamp(0.0, 1.0) * 300.0).round() as u32;
    requested.min(vfx_budget(preset).max_weather_particles)
}

pub fn effective_flash(emitter: &VfxEmitter, access: &VfxAccessibility) -> f64 {
    if !access.flashing_enabled || emitter.flash_intensity <= 0.0 {
        return 0.0;
    }
    let mut v = emitter
        .flash_intensity
        .min(access.flash_intensity_cap.clamp(0.0, 1.0));
    if access.reduce_motion {
        v *= 0.5;
    }
    (v * 1000.0).round() / 1000.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VfxStats {
    pub preset: String,
    pub emitter_count: usize,
    pub requested_particles: u32,
    pub capped_particles: u32,
    pub weather_particles: u32,
    pub trail_count: usize,
    pub collision_emitters: u32,
    pub overdraw_layers: u32,
    pub budget: VfxBudget,
    pub within_budget: bool,
    pub caps_applied: Vec<String>,
    pub message_fa: String,
    pub message_en: String,
}

/// Deterministically clamps emitter/weather/trail counts to the active
/// graphics preset budget. Returns a capped copy plus human-readable caps.
pub fn enforce_vfx_budget(
    config: &VfxConfig,
    preset: Preset,
) -> (VfxConfig, Vec<String>, VfxBudget) {
    let budget = vfx_budget(preset);
    let mut out = config.clone();
    let mut caps = Vec::new();
    if out.emitters.len() > budget.max_emitters as usize {
        caps.push(format!(
            "emitters {}>{}",
            out.emitters.len(),
            budget.max_emitters
        ));
        for (i, e) in out.emitters.iter_mut().enumerate() {
            if i >= budget.max_emitters as usize {
                e.enabled = false;
            }
        }
    }
    let total: u32 = out
        .emitters
        .iter()
        .filter(|e| e.enabled)
        .map(|e| e.amount)
        .sum();
    if total > budget.max_particles {
        caps.push(format!("particles {}>{}", total, budget.max_particles));
        let scale = budget.max_particles as f64 / total as f64;
        for e in out.emitters.iter_mut() {
            if e.enabled {
                e.amount = ((e.amount as f64 * scale).floor() as u32).max(1);
            }
        }
        let mut capped_total: u32 = out
            .emitters
            .iter()
            .filter(|e| e.enabled)
            .map(|e| e.amount)
            .sum();
        while capped_total > budget.max_particles {
            for e in out.emitters.iter_mut() {
                if capped_total <= budget.max_particles {
                    break;
                }
                if e.enabled && e.amount > 1 {
                    e.amount -= 1;
                    capped_total -= 1;
                }
            }
        }
    }
    let mut collision = 0u32;
    for e in out.emitters.iter_mut().filter(|e| e.enabled) {
        if e.collision {
            collision += 1;
            if collision > budget.max_collision_emitters {
                e.collision = false;
                caps.push("collision".into());
            }
        }
    }
    let mut additive = 0u32;
    for e in out.emitters.iter_mut().filter(|e| e.enabled) {
        if e.additive {
            additive += 1;
            if additive > budget.max_overdraw_layers {
                e.additive = false;
                caps.push("overdraw".into());
            }
        }
    }
    if out.trails.len() > budget.max_trails as usize {
        caps.push(format!("trails {}>{}", out.trails.len(), budget.max_trails));
        out.trails.truncate(budget.max_trails as usize);
    }
    caps.sort();
    caps.dedup();
    (out, caps, budget)
}

pub fn vfx_stats(project: &Project) -> VfxStats {
    let cfg = &project.vfx;
    let preset = project.settings.preset;
    let budget = vfx_budget(preset);
    let requested: u32 = cfg
        .emitters
        .iter()
        .filter(|e| e.enabled)
        .map(|e| e.amount)
        .sum();
    let (capped, caps, _) = enforce_vfx_budget(cfg, preset);
    let capped_total: u32 = capped
        .emitters
        .iter()
        .filter(|e| e.enabled)
        .map(|e| e.amount)
        .sum();
    let weather = weather_particles(&cfg.weather, preset);
    let within = capped_total <= budget.max_particles
        && weather <= budget.max_weather_particles
        && capped.emitters.iter().filter(|e| e.enabled).count() <= budget.max_emitters as usize
        && capped.trails.len() <= budget.max_trails as usize;
    let message_fa = if within {
        format!(
            "بودجهٔ VFX رعایت شد: {} ذره از سقف {}، آب‌وهوا {} ذره، {} افکت.",
            capped_total,
            budget.max_particles,
            weather,
            capped.emitters.iter().filter(|e| e.enabled).count()
        )
    } else {
        "بودجهٔ VFX از سقف حالت گرافیکی بیشتره؛ تعدادها خودکار محدود می‌شن.".into()
    };
    let message_en = if within {
        format!(
            "VFX budget OK: {}/{} particles, {} weather particles, {} emitters.",
            capped_total,
            budget.max_particles,
            weather,
            capped.emitters.iter().filter(|e| e.enabled).count()
        )
    } else {
        "VFX exceeds the graphics preset budget; counts are capped automatically.".into()
    };
    VfxStats {
        preset: budget.preset.clone(),
        emitter_count: capped.emitters.iter().filter(|e| e.enabled).count(),
        requested_particles: requested,
        capped_particles: capped_total,
        weather_particles: weather,
        trail_count: capped.trails.len(),
        collision_emitters: capped.emitters.iter().filter(|e| e.collision).count() as u32,
        overdraw_layers: capped.emitters.iter().filter(|e| e.additive).count() as u32,
        budget,
        within_budget: within,
        caps_applied: caps,
        message_fa,
        message_en,
    }
}

pub fn vfx_library() -> Value {
    let presets: Vec<Value> = VFX_PRESETS
        .iter()
        .map(|p| {
            let e = vfx_preset(p);
            serde_json::json!({
                "id": p,
                "nameFa": e.name_fa,
                "nameEn": e.name_en,
                "shape": e.shape,
                "amount": e.amount,
                "lifetime": e.lifetime,
                "rate": e.rate,
                "mode": e.mode,
                "colorStart": e.color_start,
                "colorEnd": e.color_end,
                "additive": e.additive,
                "collision": e.collision,
                "collisionCost": e.collision_cost,
                "flashIntensity": e.flash_intensity,
                "oneShot": e.one_shot,
                "subEmitterStub": e.sub_emitter_stub,
            })
        })
        .collect();
    serde_json::json!({
        "templateId": VFX_TEMPLATE_ID,
        "templateVersion": VFX_TEMPLATE_VERSION,
        "variants": [{
            "id": "board",
            "nameFa": "تختهٔ نمایش VFX",
            "nameEn": "VFX board",
            "summaryFa": "ده امیتر (آتش، دود، جرقه، جادو، باران، برف، گرد، انفجار، درمان، کاغذرنگی) روی سکو، آب‌وهوای بارانی و صحنهٔ شب؛ قابل مقایسه روی سبک و فوق‌العاده.",
            "summaryEn": "Ten emitters (fire, smoke, sparks, magic, rain, snow, dust, explosion, heal, confetti) on pedestals with rainy weather and night lighting; comparable on weak and ultra."
        }],
        "presets": presets,
        "shapes": EMITTER_SHAPES,
        "easings": EASINGS,
        "modes": PARTICLE_MODES,
        "weatherKinds": WEATHER_KINDS,
        "weatherHooks": WEATHER_HOOKS,
        "budgets": {
            "weak": vfx_budget(Preset::Weak),
            "balanced": vfx_budget(Preset::Balanced),
            "ultra": vfx_budget(Preset::Ultra),
        },
        "godotMapping": [
            {"field": "amount/rate", "godot": "GPUParticles3D.amount / process_material particle_flag_align_y"},
            {"field": "lifetime", "godot": "GPUParticles3D.lifetime + CPUParticles3D.lifetime"},
            {"field": "shape/shapeSize/radius", "godot": "ParticleProcessMaterial emission_shape + emission_box_extents / emission_sphere_radius"},
            {"field": "velocity/spreadDeg/gravity", "godot": "ParticleProcessMaterial direction, initial_velocity_min/max, spread, gravity"},
            {"field": "sizeCurve/alpha", "godot": "ParticleProcessMaterial scale_min/max + color_ramp alpha"},
            {"field": "colorStart/End", "godot": "ParticleProcessMaterial color + color_ramp"},
            {"field": "collision", "godot": "GPUParticles3D.collision_base_size + GPUParticlesCollisionBox3D child"},
            {"field": "mode", "godot": "GPUParticles3D / CPUParticles3D"},
        ],
        "defaultAccessibility": VfxAccessibility::default(),
        "defaultWeather": WeatherConfig::default(),
        "weakTargetFps": 30,
    })
}

fn issue(code: &str, sev: IssueSeverity, path: String, fa: String, en: String) -> ValidationIssue {
    ValidationIssue {
        severity: sev,
        code: code.into(),
        node_id: None,
        path,
        message_fa: fa,
        message_en: en,
    }
}
fn hex_ok(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}
fn finite3(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

pub fn validate_vfx(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let c = &project.vfx;
    if c.is_default() {
        return out;
    }
    let nodes: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let assets: BTreeSet<&str> = project.assets.iter().map(|a| a.id.as_str()).collect();
    if c.template_version > 99 {
        out.push(issue(
            "VFX_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "vfx.templateVersion".into(),
            "نسخهٔ قالب VFX نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "VFX template version cannot exceed 99.".into(),
        ));
    }
    let trail_ids: BTreeSet<&str> = c.trails.iter().map(|t| t.id.as_str()).collect();
    let mut ids = BTreeSet::new();
    for (i, e) in c.emitters.iter().enumerate() {
        let base = format!("vfx.emitters[{i}]");
        let mut bad = e.id.trim().is_empty()
            || !ids.insert(e.id.as_str())
            || !VFX_PRESETS.contains(&e.preset.as_str())
            || !EMITTER_SHAPES.contains(&e.shape.as_str())
            || !PARTICLE_MODES.contains(&e.mode.as_str())
            || !(1..=2000).contains(&e.amount)
            || !(0.05..=20.0).contains(&e.lifetime)
            || !(0.0..=300.0).contains(&e.rate)
            || !finite3(e.position)
            || !finite3(e.velocity)
            || !finite3(e.gravity)
            || !(0.0..=180.0).contains(&e.spread_deg)
            || !(0.0..=10.0).contains(&e.radius)
            || !finite3(e.shape_size)
            || !hex_ok(&e.color_start)
            || !hex_ok(&e.color_end)
            || !(0.0..=20.0).contains(&e.size_curve.start)
            || !(0.0..=20.0).contains(&e.size_curve.end)
            || !EASINGS.contains(&e.size_curve.easing.as_str())
            || !(0.0..=1.0).contains(&e.alpha_start)
            || !(0.0..=1.0).contains(&e.alpha_end)
            || !(0.0..=1.0).contains(&e.flash_intensity)
            || e.name_fa.trim().is_empty()
            || e.name_en.trim().is_empty();
        if bad {
            out.push(issue(
                "VFX_EMITTER",
                IssueSeverity::Error,
                base.clone(),
                format!("امیتر «{}» شناسه، نوع، شکل، تعداد، عمر، رنگ یا کمان نامعتبر داره.", e.id),
                format!("Emitter \"{}\" has an invalid id, preset, shape, count, lifetime, colour or curve.", e.id),
            ));
        }
        if let Some(nid) = &e.node_id {
            if !nid.is_empty() && !nodes.contains(nid.as_str()) {
                bad = true;
                out.push(issue(
                    "VFX_EMITTER_NODE",
                    IssueSeverity::Error,
                    format!("{base}.nodeId"),
                    format!("امیتر «{}» به گرهٔ ناموجود «{nid}» وصل شده.", e.id),
                    format!(
                        "Emitter \"{}\" is attached to missing node \"{nid}\".",
                        e.id
                    ),
                ));
            }
        }
        if let Some(tid) = &e.trail_id {
            if !tid.is_empty() && !trail_ids.contains(tid.as_str()) {
                out.push(issue(
                    "VFX_TRAIL",
                    IssueSeverity::Error,
                    format!("{base}.trailId"),
                    format!("دنبالهٔ «{tid}» برای امیتر «{}» تعریف نشده.", e.id),
                    format!("Trail \"{tid}\" on emitter \"{}\" is not defined.", e.id),
                ));
            }
        }
        if e.collision && e.collision_cost == 0 {
            out.push(issue(
                "VFX_COLLISION_COST",
                IssueSeverity::Warning,
                format!("{base}.collisionCost"),
                format!(
                    "برخورد ذرات برای «{}» باید هزینهٔ مشخص داشته باشه (مثلاً ۲).",
                    e.id
                ),
                format!(
                    "Particle collision on \"{}\" should carry an explicit cost label (e.g. 2).",
                    e.id
                ),
            ));
        }
        if project.settings.preset == Preset::Weak && e.collision {
            out.push(issue(
                "VFX_COLLISION_COST",
                IssueSeverity::Warning,
                format!("{base}.collision"),
                format!("ذرات برخوردی «{}» روی حالت سبک گران‌ترن و در سقف بودجه شمرده می‌شن.", e.id),
                format!("Collision particles on \"{}\" are costlier on the weak preset and count toward the budget cap.", e.id),
            ));
        }
        let flash_cap = if (0.0..=1.0).contains(&c.accessibility.flash_intensity_cap) {
            c.accessibility.flash_intensity_cap
        } else {
            0.35
        };
        if e.flash_intensity > flash_cap {
            out.push(issue(
                "VFX_FLASH_CAP",
                IssueSeverity::Warning,
                format!("{base}.flashIntensity"),
                format!(
                    "فلاش «{}» از سقف دسترس‌پذیری {} بیشتره و در Play تا سقف کم می‌شه.",
                    e.id, flash_cap
                ),
                format!(
                    "Flash on \"{}\" is above the accessibility cap {} and is clamped in Play.",
                    e.id, flash_cap
                ),
            ));
        }
        if e.additive {
            // counted below against overdraw
        }
    }
    let mut tids = BTreeSet::new();
    for (i, t) in c.trails.iter().enumerate() {
        let p = format!("vfx.trails[{i}]");
        if t.id.trim().is_empty()
            || !tids.insert(t.id.as_str())
            || t.name_fa.trim().is_empty()
            || t.name_en.trim().is_empty()
            || !(0.01..=5.0).contains(&t.width_start)
            || !(0.0..=5.0).contains(&t.width_end)
            || !(0.05..=10.0).contains(&t.lifetime)
            || !hex_ok(&t.color_start)
            || !hex_ok(&t.color_end)
        {
            out.push(issue(
                "VFX_TRAIL",
                IssueSeverity::Error,
                p,
                format!("دنبالهٔ «{}» نام یا عرض/عمر/رنگ نامعتبر داره.", t.id),
                format!(
                    "Trail \"{}\" has an invalid name, width, lifetime or colour.",
                    t.id
                ),
            ));
        }
        if let Some(nid) = &t.node_id {
            if !nid.is_empty() && !nodes.contains(nid.as_str()) {
                out.push(issue(
                    "VFX_TRAIL",
                    IssueSeverity::Error,
                    format!("vfx.trails[{i}].nodeId"),
                    format!("دنبالهٔ «{}» به گرهٔ ناموجود وصل شده.", t.id),
                    format!("Trail \"{}\" is attached to a missing node.", t.id),
                ));
            }
        }
    }
    let mut decal_ids = BTreeSet::new();
    for (i, d) in c.decals.iter().enumerate() {
        let p = format!("vfx.decals[{i}]");
        if d.id.trim().is_empty()
            || !decal_ids.insert(d.id.as_str())
            || !finite3(d.size)
            || !(0.05..=120.0).contains(&d.lifetime)
            || !(1..=64).contains(&d.max_count)
        {
            out.push(issue(
                "VFX_DECAL",
                IssueSeverity::Error,
                p,
                format!("دکال «{}» اندازه/عمر/تعداد نامعتبر داره.", d.id),
                format!("Decal \"{}\" has invalid size, lifetime or count.", d.id),
            ));
        }
        if let Some(aid) = &d.texture_asset_id {
            if !aid.is_empty() && !assets.contains(aid.as_str()) {
                out.push(issue(
                    "VFX_DECAL_LICENCE",
                    IssueSeverity::Error,
                    format!("vfx.decals[{i}].textureAssetId"),
                    format!("بافت دکال «{aid}» در دارایی‌های پروژه با منبع و مجوز نیست."),
                    format!("Decal texture \"{aid}\" is not a project asset with recorded source and licence."),
                ));
            }
        }
    }
    let w = &c.weather;
    if !WEATHER_KINDS.contains(&w.kind.as_str())
        || !(0.0..=1.0).contains(&w.density)
        || !(0.0..=0.2).contains(&w.fog_density)
        || !finite3(w.wind)
        || w.gameplay_hooks
            .iter()
            .any(|h| !WEATHER_HOOKS.contains(&h.as_str()))
    {
        out.push(issue(
            "VFX_WEATHER",
            IssueSeverity::Error,
            "vfx.weather".into(),
            "نوع آب‌وهوا، چگالی، مه، باد یا قلاب‌های گیم‌پلی نامعتبره.".into(),
            "Weather kind, density, fog density, wind or gameplay hooks are invalid.".into(),
        ));
    }
    if let Some(aid) = &w.audio_asset_id {
        if !aid.is_empty() && !assets.contains(aid.as_str()) {
            out.push(issue(
                "VFX_WEATHER_AUDIO",
                IssueSeverity::Error,
                "vfx.weather.audioAssetId".into(),
                format!("صدای آب‌وهوای «{aid}» در دارایی‌های پروژه نیست."),
                format!("Weather audio \"{aid}\" is not in the project assets."),
            ));
        }
    }
    let a = &c.accessibility;
    if !(0.0..=1.0).contains(&a.flash_intensity_cap) {
        out.push(issue(
            "VFX_ACCESSIBILITY",
            IssueSeverity::Error,
            "vfx.accessibility.flashIntensityCap".into(),
            "سقف شدت فلاش باید بین ۰ تا ۱ باشه.".into(),
            "Flash intensity cap must be between 0 and 1.".into(),
        ));
    }
    if !a.keep_gameplay_visible && !c.emitters.is_empty() {
        out.push(issue(
            "VFX_OCCLUSION",
            IssueSeverity::Error,
            "vfx.accessibility.keepGameplayVisible".into(),
            "VFX نباید اطلاعات حیاتی گیم‌پلی رو پنهان کنه.".into(),
            "VFX must not hide gameplay-critical information by default.".into(),
        ));
    }
    let stats = vfx_stats(project);
    if stats.requested_particles > stats.budget.max_particles
        || stats.weather_particles > stats.budget.max_weather_particles
        || stats.emitter_count > stats.budget.max_emitters as usize
    {
        out.push(issue(
            "VFX_OVER_BUDGET",
            IssueSeverity::Warning,
            "vfx".into(),
            format!(
                "{} ذره درخواست شده ولی سقف {} برای حالت {} کم‌تره؛ تعدادها خودکار به {} محدود می‌شن.",
                stats.requested_particles,
                stats.budget.max_particles,
                stats.preset,
                stats.capped_particles
            ),
            format!(
                "{} particles requested but the {} budget is {}; Play caps them to {} automatically.",
                stats.requested_particles,
                stats.preset,
                stats.budget.max_particles,
                stats.capped_particles
            ),
        ));
    }
    let additive = c
        .emitters
        .iter()
        .filter(|e| e.enabled && e.additive)
        .count() as u32;
    if additive > stats.budget.max_overdraw_layers {
        out.push(issue(
            "VFX_OVERDRAW",
            IssueSeverity::Warning,
            "vfx.emitters".into(),
            format!(
                "{} لایهٔ افزایشی (additive) از سقف {} در حالت {} بیشتره؛ لایه‌های اضافه شفاف می‌شن.",
                additive, stats.budget.max_overdraw_layers, stats.preset
            ),
            format!(
                "{} additive layers exceed the {} budget cap of {}; extra layers become alpha-blended.",
                additive, stats.preset, stats.budget.max_overdraw_layers
            ),
        ));
    }
    out
}

pub fn upgrade_vfx_template_preserving_edits(project: &mut Project) -> Vec<String> {
    let mut changes = Vec::new();
    if project.vfx.template_version < VFX_TEMPLATE_VERSION {
        project.vfx.template_version = VFX_TEMPLATE_VERSION;
        changes.push("templateVersion".into());
    }
    changes
}

pub struct VfxTemplateRecipe {
    pub scene: Scene,
    pub state_ui: crate::state_ui::StateUiConfig,
    pub vfx: VfxConfig,
}

pub fn build_vfx_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    _seed: u64,
) -> VfxTemplateRecipe {
    let variant = if variant.is_empty() { "board" } else { variant };
    let sid =
        |name: &str| crate::templates::stable_id(&format!("{project_id}:vfx-{variant}"), name);
    let mut nodes = Vec::new();
    nodes.push(Node {
        id: sid("ground"),
        parent_id: None,
        name: "VFX stage ground".into(),
        transform: Transform::at(0.0, -0.3, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [26.0, 0.6, 11.0],
                },
            },
            Component::Material {
                color: "#202733".into(),
                roughness: 0.55,
                metalness: 0.15,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
            Component::Collider {
                shape: "box".into(),
                size: [26.0, 0.6, 11.0],
                radius: 0.0,
                height: 0.6,
                trigger: false,
                layer: "World".into(),
            },
            Component::RigidBody {
                body_type: "static".into(),
                mass: 1.0,
                friction: 0.8,
                gravity_scale: 1.0,
                moving: None,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["vfx_ground".into(), "ground".into()],
    });
    nodes.push(Node {
        id: sid("backdrop"),
        parent_id: None,
        name: "VFX backdrop".into(),
        transform: Transform::at(0.0, 3.2, -5.2),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [26.0, 7.0, 0.5],
                },
            },
            Component::Material {
                color: "#131a26".into(),
                roughness: 0.9,
                metalness: 0.0,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["vfx_backdrop".into()],
    });
    nodes.push(Node {
        id: sid("sun"),
        parent_id: None,
        name: "Night moon light".into(),
        transform: Transform::default(),
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "directional".into(),
            color: [0.55, 0.66, 0.95],
            intensity: 0.4,
            range: 60.0,
            shadows: true,
            direction: [-35.0, -48.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec!["vfx_light".into()],
    });
    let mut emitters = Vec::new();
    for (i, name) in VFX_PRESETS.iter().enumerate() {
        let x = -9.0 + i as f64 * 2.0;
        nodes.push(Node {
            id: sid(&format!("pedestal-{i}")),
            parent_id: None,
            name: format!("Pedestal {name}"),
            transform: Transform::at(x, 0.28, 0.2),
            kind: NodeKind::Prop,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Box {
                        size: [1.25, 0.56, 1.25],
                    },
                },
                Component::Material {
                    color: "#4a5568".into(),
                    roughness: 0.6,
                    metalness: 0.2,
                    emissive: "#000000".into(),
                    emissive_strength: 0.0,
                    texture_asset_id: None,
                    transparency: 0.0,
                    uv_scale: 1.0,
                },
            ],
            visible: true,
            locked: false,
            tags: vec!["vfx_pedestal".into()],
        });
        let mut e = vfx_preset(name);
        e.id = sid(&format!("emitter-{name}"));
        e.position = [x, 1.55, 0.2];
        if *name == "sparks" {
            e.trail_id = Some("board-trail".into());
            e.decal_stub = true;
        }
        emitters.push(e);
    }
    let config = VfxConfig {
        template_id: VFX_TEMPLATE_ID.into(),
        template_version: VFX_TEMPLATE_VERSION,
        variant: variant.into(),
        emitters,
        trails: vec![VfxTrail {
            id: "board-trail".into(),
            name_fa: "دنبالهٔ جرقه".into(),
            name_en: "Spark trail".into(),
            node_id: None,
            width_start: 0.24,
            width_end: 0.02,
            lifetime: 0.4,
            color_start: "#fff2a8".into(),
            color_end: "#ff7a1a".into(),
            ribbon: true,
        }],
        decals: vec![VfxDecal {
            id: "board-impact".into(),
            texture_asset_id: None,
            size: [0.9, 0.9, 0.9],
            lifetime: 6.0,
            max_count: 12,
            stub: true,
        }],
        weather: WeatherConfig {
            enabled: true,
            kind: "rain".into(),
            density: 0.7,
            wind: [0.7, 0.0, 0.25],
            fog_density: 0.03,
            splash_collision: true,
            gameplay_hooks: vec![
                "wet_ground".into(),
                "rain_splash".into(),
                "visibility_fog".into(),
            ],
            audio_asset_id: None,
        },
        accessibility: VfxAccessibility::default(),
    };
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "تختهٔ نمایش جلوه‌ها".into(),
        name_en: "VFX showcase board".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "night".into(),
            ambient_color: [0.28, 0.34, 0.5],
            ambient_energy: 0.38,
            sun_energy: 0.4,
            sun_color: [0.55, 0.66, 0.95],
            sun_direction_deg: [-35.0, -48.0, 0.0],
            fog_enabled: true,
            fog_color: [0.16, 0.2, 0.3],
            fog_density: 0.025,
            time_of_day: 21.0,
            stars: true,
            glow_enabled: true,
            glow_strength: 0.6,
            ..Environment::default()
        },
        spawn_points: Vec::new(),
        terrain: None,
    };
    VfxTemplateRecipe {
        scene,
        state_ui: crate::state_ui::StateUiConfig::default(),
        vfx: config,
    }
}
