#![allow(clippy::field_reassign_with_default)]
//! Stage 13 lighting, sky, mood presets and day/night sun math.

use crate::types::*;

pub const MOOD_PRESETS: [&str; 5] = ["clear_day", "sunset", "night", "horror", "underwater"];
pub const TONEMAPS: [&str; 4] = ["linear", "reinhard", "filmic", "aces"];
pub const LIGHT_LAYERS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunAngles {
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
    /// DirectionalLight3D rotation euler degrees [pitch, yaw, roll].
    pub rotation_deg: [f64; 3],
}

pub fn normalize_hour(hour: f64) -> f64 {
    let mut h = hour % 24.0;
    if h < 0.0 {
        h += 24.0;
    }
    h
}

/// Shared sun math: day sun arc (6..18) and a readable moon arc at night.
pub fn sun_angles(hour: f64) -> SunAngles {
    let h = normalize_hour(hour);
    let phase = (h - 6.0) / 12.0 * std::f64::consts::PI;
    let day = phase.sin();
    let elevation = if day >= 0.0 {
        day * 70.0
    } else {
        28.0 + (-day) * 38.0
    };
    let azimuth = (h / 24.0) * 360.0 - 180.0;
    SunAngles {
        elevation_deg: elevation,
        azimuth_deg: azimuth,
        rotation_deg: [-elevation, azimuth, 0.0],
    }
}

pub fn energy_scale(hour: f64) -> f64 {
    let h = normalize_hour(hour);
    let day = ((h - 6.0) / 12.0 * std::f64::consts::PI).sin();
    if day > 0.05 {
        (0.35 + 0.65 * day).clamp(0.35, 1.0)
    } else {
        0.28 + 0.12 * day.max(0.0)
    }
}

pub fn ambient_scale(hour: f64) -> f64 {
    let h = normalize_hour(hour);
    let day = ((h - 6.0) / 12.0 * std::f64::consts::PI).sin().max(0.0);
    0.55 + 0.45 * day
}

pub fn effective_sun_energy(env: &Environment) -> f64 {
    env.sun_energy.max(0.0) * energy_scale(env.time_of_day)
}

pub fn effective_ambient_energy(env: &Environment) -> f64 {
    env.ambient_energy.max(0.0) * ambient_scale(env.time_of_day)
}

pub fn shadow_light_budget(preset: Preset) -> u32 {
    match preset {
        Preset::Weak => 0,
        Preset::Balanced => 2,
        Preset::Ultra => 4,
    }
}

pub fn shadow_quality_for_preset(preset: Preset) -> &'static str {
    match preset {
        Preset::Weak => "blob",
        Preset::Balanced => "pcf",
        Preset::Ultra => "soft",
    }
}

/// True when the environment exercises stage 13 fields; default/legacy
/// environments keep byte-identical codegen (golden fixtures stay unchanged).
pub fn env_uses_stage13(env: &Environment) -> bool {
    env.time_of_day != 12.0
        || env.exposure != 1.0
        || env.tonemap != "filmic"
        || env.glow_enabled
        || env.clouds
        || env.stars
        || env.fog_height != 0.0
        || env.fog_volumetric
        || !env.lightmap_mode.is_empty()
        || !env.probes.is_empty()
        || env.day_night.is_some()
}

pub fn mood_environment(preset: &str) -> Result<Environment, String> {
    let mut e = Environment::default();
    e.sky_preset = preset.to_string();
    match preset {
        "clear_day" => {
            e.time_of_day = 12.0;
            e.sky_top_color = [0.28, 0.55, 0.85];
            e.sky_bottom_color = [0.85, 0.92, 1.0];
            e.ground_color = [0.32, 0.44, 0.36];
            e.ambient_color = [0.62, 0.72, 0.9];
            e.ambient_energy = 0.45;
            e.sun_color = [1.0, 0.94, 0.82];
            e.sun_energy = 1.2;
            e.exposure = 1.0;
            e.tonemap = "filmic".into();
            e.clouds = true;
            e.stars = false;
            e.fog_enabled = false;
            e.glow_enabled = false;
        }
        "sunset" => {
            e.time_of_day = 18.0;
            e.sky_top_color = [0.23, 0.29, 0.55];
            e.sky_bottom_color = [1.0, 0.6, 0.42];
            e.ground_color = [0.42, 0.29, 0.25];
            e.ambient_color = [0.95, 0.72, 0.62];
            e.ambient_energy = 0.65;
            e.sun_color = [1.0, 0.7, 0.48];
            e.sun_energy = 1.35;
            e.fog_enabled = true;
            e.fog_color = [0.95, 0.64, 0.48];
            e.fog_density = 0.015;
            e.exposure = 1.05;
            e.tonemap = "filmic".into();
            e.glow_enabled = true;
            e.glow_strength = 0.8;
            e.clouds = true;
        }
        "night" => {
            e.time_of_day = 22.0;
            e.sky_top_color = [0.03, 0.07, 0.15];
            e.sky_bottom_color = [0.11, 0.17, 0.29];
            e.ground_color = [0.05, 0.08, 0.13];
            e.ambient_color = [0.45, 0.55, 0.78];
            e.ambient_energy = 0.9;
            e.sun_color = [0.72, 0.8, 1.0];
            e.sun_energy = 0.85;
            e.exposure = 1.15;
            e.tonemap = "filmic".into();
            e.glow_enabled = true;
            e.glow_strength = 0.5;
            e.stars = true;
        }
        "horror" => {
            e.time_of_day = 1.0;
            e.sky_top_color = [0.08, 0.04, 0.09];
            e.sky_bottom_color = [0.17, 0.08, 0.13];
            e.ground_color = [0.07, 0.06, 0.08];
            e.ambient_color = [0.5, 0.38, 0.48];
            e.ambient_energy = 0.65;
            e.sun_color = [0.65, 0.55, 0.78];
            e.sun_energy = 0.6;
            e.exposure = 0.95;
            e.tonemap = "filmic".into();
            e.fog_enabled = true;
            e.fog_color = [0.23, 0.17, 0.23];
            e.fog_density = 0.04;
            e.fog_height = 1.5;
            e.fog_volumetric = true;
            e.glow_enabled = true;
            e.glow_strength = 0.4;
        }
        "underwater" => {
            e.time_of_day = 11.0;
            e.sky_top_color = [0.04, 0.29, 0.42];
            e.sky_bottom_color = [0.12, 0.56, 0.66];
            e.ground_color = [0.07, 0.24, 0.26];
            e.ambient_color = [0.3, 0.72, 0.78];
            e.ambient_energy = 0.9;
            e.sun_color = [0.55, 0.9, 0.92];
            e.sun_energy = 0.8;
            e.exposure = 1.0;
            e.tonemap = "linear".into();
            e.fog_enabled = true;
            e.fog_color = [0.12, 0.56, 0.66];
            e.fog_density = 0.06;
            e.fog_volumetric = true;
            e.glow_enabled = true;
            e.glow_strength = 0.3;
        }
        other => return Err(format!("unknown mood preset \"{other}\"")),
    }
    e.sun_direction_deg = sun_angles(e.time_of_day).rotation_deg;
    Ok(e)
}

pub fn interior_light_kit(center: [f64; 3]) -> (Node, LightProbe) {
    let node = Node {
        id: "interior-omni".into(),
        parent_id: None,
        name: "Interior omni light".into(),
        transform: Transform {
            position: [center[0], center[1] + 2.5, center[2]],
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "omni".into(),
            color: [1.0, 0.78, 0.55],
            intensity: 1.4,
            range: 12.0,
            shadows: false,
            direction: [0.0, 0.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec!["interior-kit".into()],
    };
    let probe = LightProbe {
        id: "probe-interior".into(),
        kind: "omni".into(),
        position: [center[0], center[1] + 1.8, center[2]],
        range: 10.0,
    };
    (node, probe)
}
