//! Stage 12 PBR materials: presets, material library/variants resolution,
//! parameter extraction from nodes/components and budget hints.

use crate::types::*;
use serde_json::Value;

pub const MATERIAL_PRESETS: [&str; 7] = [
    "metal", "wood", "stone", "plastic", "glass", "emissive", "toon",
];

pub const MATERIAL_PARAM_FIELDS: [&str; 20] = [
    "color",
    "roughness",
    "metalness",
    "emissive",
    "emissiveStrength",
    "textureAssetId",
    "transparency",
    "uvScale",
    "normalTextureAssetId",
    "roughnessTextureAssetId",
    "metallicTextureAssetId",
    "aoTextureAssetId",
    "heightTextureAssetId",
    "parallaxDepth",
    "uvOffset",
    "triplanar",
    "toon",
    "outline",
    "outlineColor",
    "materialPreset",
];

pub fn default_material_ext() -> Component {
    Component::MaterialExt {
        normal_texture_asset_id: None,
        roughness_texture_asset_id: None,
        metallic_texture_asset_id: None,
        ao_texture_asset_id: None,
        height_texture_asset_id: None,
        parallax_depth: 0.0,
        uv_offset: [0.0, 0.0],
        triplanar: false,
        toon: false,
        outline: false,
        outline_color: "#1b1b1b".into(),
        material_preset: String::new(),
        material_id: None,
        material_variant: None,
        material_overrides: Default::default(),
    }
}

/// Preset parameters derived from one table; thumbnails in the UI are drawn
/// from these exact values, not from fake images.
pub fn preset_params(preset: &str) -> Result<MaterialParams, String> {
    let mut p = MaterialParams {
        material_preset: preset.to_string(),
        ..Default::default()
    };
    match preset {
        "metal" => {
            p.color = "#bfc6d1".into();
            p.roughness = 0.28;
            p.metalness = 1.0;
        }
        "wood" => {
            p.color = "#8a5a2b".into();
            p.roughness = 0.78;
            p.metalness = 0.0;
        }
        "stone" => {
            p.color = "#8c8a84".into();
            p.roughness = 0.9;
            p.metalness = 0.02;
        }
        "plastic" => {
            p.color = "#2f80ed".into();
            p.roughness = 0.32;
            p.metalness = 0.0;
        }
        "glass" => {
            p.color = "#cfe8ff".into();
            p.roughness = 0.05;
            p.metalness = 0.0;
            p.transparency = 0.72;
        }
        "emissive" => {
            p.color = "#ffb347".into();
            p.roughness = 0.5;
            p.metalness = 0.0;
            p.emissive = "#ff8a3d".into();
            p.emissive_strength = 2.5;
        }
        "toon" => {
            p.color = "#ff7a59".into();
            p.roughness = 0.85;
            p.metalness = 0.0;
            p.toon = true;
            p.outline = true;
            p.outline_color = "#2b1a12".into();
        }
        other => return Err(format!("unknown material preset \"{other}\"")),
    }
    Ok(p)
}

/// Read the current inline material parameters from a node (Material +
/// optional MaterialExt).
pub fn params_from_node(node: &Node) -> Option<MaterialParams> {
    let mut out = MaterialParams::default();
    let mut found = false;
    for comp in &node.components {
        match comp {
            Component::Material {
                color,
                roughness,
                metalness,
                emissive,
                emissive_strength,
                texture_asset_id,
                transparency,
                uv_scale,
            } => {
                found = true;
                out.color = color.clone();
                out.roughness = *roughness;
                out.metalness = *metalness;
                out.emissive = emissive.clone();
                out.emissive_strength = *emissive_strength;
                out.texture_asset_id = texture_asset_id.clone();
                out.transparency = *transparency;
                out.uv_scale = *uv_scale;
            }
            Component::MaterialExt {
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
                material_preset,
                ..
            } => {
                out.normal_texture_asset_id = normal_texture_asset_id.clone();
                out.roughness_texture_asset_id = roughness_texture_asset_id.clone();
                out.metallic_texture_asset_id = metallic_texture_asset_id.clone();
                out.ao_texture_asset_id = ao_texture_asset_id.clone();
                out.height_texture_asset_id = height_texture_asset_id.clone();
                out.parallax_depth = *parallax_depth;
                out.uv_offset = *uv_offset;
                out.triplanar = *triplanar;
                out.toon = *toon;
                out.outline = *outline;
                out.outline_color = outline_color.clone();
                out.material_preset = material_preset.clone();
            }
            _ => {}
        }
    }
    if found {
        Some(out)
    } else {
        None
    }
}

/// Write parameters onto a node: updates Material and creates/updates
/// MaterialExt (preserving library link/override metadata).
pub fn apply_params_to_node(
    node: &mut Node,
    params: &MaterialParams,
    material_id: Option<&str>,
    variant: Option<&str>,
    overrides: Option<&std::collections::BTreeMap<String, Value>>,
) -> Result<(), String> {
    let Some(mat) = node
        .components
        .iter_mut()
        .find(|c| matches!(c, Component::Material { .. }))
    else {
        return Err("entity has no material component".into());
    };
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
        *color = params.color.clone();
        *roughness = params.roughness.clamp(0.0, 1.0);
        *metalness = params.metalness.clamp(0.0, 1.0);
        *emissive = params.emissive.clone();
        *emissive_strength = params.emissive_strength.max(0.0);
        *texture_asset_id = params.texture_asset_id.clone();
        *transparency = params.transparency.clamp(0.0, 1.0);
        *uv_scale = params.uv_scale.max(0.01);
    }
    let (existing_id, existing_variant, existing_overrides) = node
        .components
        .iter()
        .find_map(|c| match c {
            Component::MaterialExt {
                material_id,
                material_variant,
                material_overrides,
                ..
            } => Some((
                material_id.clone(),
                material_variant.clone(),
                material_overrides.clone(),
            )),
            _ => None,
        })
        .unwrap_or((None, None, Default::default()));
    let next_id = material_id.map(|s| s.to_string()).or(existing_id);
    let next_variant = variant.map(|s| s.to_string()).or(existing_variant);
    let next_overrides = overrides.cloned().unwrap_or(existing_overrides);
    let ext = Component::MaterialExt {
        normal_texture_asset_id: params.normal_texture_asset_id.clone(),
        roughness_texture_asset_id: params.roughness_texture_asset_id.clone(),
        metallic_texture_asset_id: params.metallic_texture_asset_id.clone(),
        ao_texture_asset_id: params.ao_texture_asset_id.clone(),
        height_texture_asset_id: params.height_texture_asset_id.clone(),
        parallax_depth: params.parallax_depth.clamp(0.0, 0.1),
        uv_offset: [
            params.uv_offset[0].clamp(-64.0, 64.0),
            params.uv_offset[1].clamp(-64.0, 64.0),
        ],
        triplanar: params.triplanar,
        toon: params.toon,
        outline: params.outline,
        outline_color: if params.outline_color.trim().is_empty() {
            "#1b1b1b".into()
        } else {
            params.outline_color.clone()
        },
        material_preset: params.material_preset.clone(),
        material_id: next_id,
        material_variant: next_variant,
        material_overrides: next_overrides,
    };
    if let Some(existing) = node
        .components
        .iter_mut()
        .find(|c| matches!(c, Component::MaterialExt { .. }))
    {
        *existing = ext;
    } else {
        node.components.push(ext);
    }
    let _ = default_material_ext;
    Ok(())
}

/// Apply variant override map to base params; unknown keys are rejected.
pub fn apply_param_overrides(
    params: &MaterialParams,
    overrides: &std::collections::BTreeMap<String, Value>,
) -> Result<MaterialParams, String> {
    let mut value = serde_json::to_value(params).map_err(|e| e.to_string())?;
    let Some(obj) = value.as_object_mut() else {
        return Err("material params are not an object".into());
    };
    for (key, val) in overrides {
        if !MATERIAL_PARAM_FIELDS.contains(&key.as_str()) {
            return Err(format!("unknown material parameter \"{key}\""));
        }
        if !obj.contains_key(key) {
            return Err(format!("unknown material parameter \"{key}\""));
        }
        obj.insert(key.clone(), val.clone());
    }
    serde_json::from_value(value).map_err(|e| format!("material override value is invalid: {e}"))
}

/// Resolve library base + named variant + instance overrides.
pub fn resolve_material(
    def: &MaterialDef,
    variant: Option<&str>,
    overrides: &std::collections::BTreeMap<String, Value>,
) -> Result<MaterialParams, String> {
    let mut params = def.params.clone();
    if let Some(vid) = variant {
        if let Some(v) = def.variants.iter().find(|v| v.id == vid) {
            params = apply_param_overrides(&params, &v.overrides)?;
        }
    }
    apply_param_overrides(&params, overrides)
}

/// Texture memory estimate for a material at a preset's texture cap.
pub fn estimated_texture_bytes(params: &MaterialParams, preset: Preset) -> u64 {
    let side = match preset {
        Preset::Weak => 512u64,
        Preset::Balanced => 1024,
        Preset::Ultra => 2048,
    };
    let count = [
        params.texture_asset_id.as_ref(),
        params.normal_texture_asset_id.as_ref(),
        params.roughness_texture_asset_id.as_ref(),
        params.metallic_texture_asset_id.as_ref(),
        params.ao_texture_asset_id.as_ref(),
        params.height_texture_asset_id.as_ref(),
    ]
    .iter()
    .filter(|o| o.is_some())
    .count() as u64;
    count * side * side * 4
}

pub fn material_texture_budget(preset: Preset) -> u64 {
    match preset {
        Preset::Weak => 4 * 1024 * 1024,
        Preset::Balanced => 16 * 1024 * 1024,
        Preset::Ultra => 64 * 1024 * 1024,
    }
}
