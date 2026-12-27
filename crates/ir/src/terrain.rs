//! Stage 10 heightmap terrain: compressed grids, deterministic brush engine,
//! seeded generators, auto-paint rules, scatter hook and preset budgets.

use crate::types::Preset;
use base64::Engine;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

pub const TERRAIN_MAX_LAYERS: usize = 8;
pub const TERRAIN_MIN_RES: u32 = 16;
pub const TERRAIN_MAX_RES: u32 = 128;
pub const TERRAIN_PRESET_RESOLUTIONS: [u32; 3] = [32, 64, 128];
pub const TERRAIN_DEFAULT_SIZE: [f64; 2] = [64.0, 64.0];
pub const TERRAIN_DEFAULT_HEIGHT_SCALE: f64 = 6.0;
pub const TERRAIN_MAX_BRUSH_RADIUS: f64 = 64.0;
pub const TERRAIN_WEAK_MAX_TRIANGLES: u32 = 4096;
pub const TERRAIN_BALANCED_MAX_TRIANGLES: u32 = 10000;
pub const TERRAIN_ULTRA_MAX_TRIANGLES: u32 = 40000;
pub const TERRAIN_WEAK_MAX_TEXTURE_BYTES: u64 = 4 * 1024 * 1024;
pub const TERRAIN_BALANCED_MAX_TEXTURE_BYTES: u64 = 32 * 1024 * 1024;
pub const TERRAIN_ULTRA_MAX_TEXTURE_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Terrain {
    #[serde(default = "default_terrain_id")]
    pub id: String,
    /// Authored heightmap samples per side (square grid). Presets may cap the
    /// effective resolution shown/exported without losing authored data.
    pub resolution: u32,
    /// World extent [x, z] in metres, centred on the scene origin.
    pub size: [f64; 2],
    /// Normalised height -1..1 maps to +/- heightScale metres.
    pub height_scale: f64,
    pub heightmap: EncodedGrid,
    /// Interleaved layer weights, u8 0..255 per cell, resolution^2 * layers.
    pub splat: EncodedGrid,
    /// Hole mask, u8 0/1 per sample.
    pub holes: EncodedGrid,
    pub layers: Vec<TerrainLayer>,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub scatter: TerrainScatter,
}

fn default_terrain_id() -> String {
    "terrain-main".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncodedGrid {
    pub encoding: String,
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    /// Base64 of the zlib-compressed little-endian payload.
    pub data: String,
    /// BLAKE3 hash of the raw uncompressed payload.
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainLayer {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default)]
    pub texture_asset_id: Option<String>,
    pub color: [f64; 3],
    #[serde(default = "default_tiling")]
    pub tiling: f64,
    #[serde(default = "default_normal_detail")]
    pub normal_detail: f64,
    #[serde(default = "default_roughness")]
    pub roughness: f64,
    /// Empty, "grass" or "rock" (or "sand"): drives the scatter hook.
    #[serde(default)]
    pub scatter_kind: String,
}

fn default_tiling() -> f64 {
    4.0
}
fn default_normal_detail() -> f64 {
    0.5
}
fn default_roughness() -> f64 {
    0.85
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainScatter {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_scatter_density")]
    pub grass_density: f64,
    #[serde(default = "default_scatter_density")]
    pub rock_density: f64,
    #[serde(default)]
    pub seed: u64,
}

fn default_true() -> bool {
    true
}
fn default_scatter_density() -> f64 {
    0.5
}

impl Default for TerrainScatter {
    fn default() -> Self {
        Self {
            enabled: true,
            grass_density: default_scatter_density(),
            rock_density: default_scatter_density(),
            seed: 1,
        }
    }
}

impl Default for TerrainLayer {
    fn default() -> Self {
        Self {
            id: "layer-0".into(),
            name_fa: "چمن".into(),
            name_en: "Grass".into(),
            texture_asset_id: None,
            color: [0.36, 0.55, 0.27],
            tiling: default_tiling(),
            normal_detail: default_normal_detail(),
            roughness: default_roughness(),
            scatter_kind: "grass".into(),
        }
    }
}

pub fn default_layers() -> Vec<TerrainLayer> {
    vec![
        TerrainLayer {
            id: "layer-grass".into(),
            name_fa: "چمن".into(),
            name_en: "Grass".into(),
            texture_asset_id: None,
            color: [0.36, 0.55, 0.27],
            tiling: 4.0,
            normal_detail: 0.35,
            roughness: 0.9,
            scatter_kind: "grass".into(),
        },
        TerrainLayer {
            id: "layer-rock".into(),
            name_fa: "سنگ".into(),
            name_en: "Rock".into(),
            texture_asset_id: None,
            color: [0.47, 0.44, 0.40],
            tiling: 3.0,
            normal_detail: 0.65,
            roughness: 0.8,
            scatter_kind: "rock".into(),
        },
        TerrainLayer {
            id: "layer-sand".into(),
            name_fa: "شن".into(),
            name_en: "Sand".into(),
            texture_asset_id: None,
            color: [0.82, 0.74, 0.53],
            tiling: 5.0,
            normal_detail: 0.15,
            roughness: 0.95,
            scatter_kind: "sand".into(),
        },
    ]
}

// Encoding helpers

pub fn encode_f32_grid(cols: u32, rows: u32, values: &[f32]) -> EncodedGrid {
    let expected = (cols as usize) * (rows as usize);
    assert_eq!(values.len(), expected, "f32 grid length mismatch");
    let mut raw = Vec::with_capacity(expected * 4);
    for v in values {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    encode_raw("f32le-zlib-b64", cols, rows, 1, &raw)
}

pub fn encode_u8_grid(cols: u32, rows: u32, channels: u32, values: &[u8]) -> EncodedGrid {
    let expected = (cols as usize) * (rows as usize) * (channels as usize);
    assert_eq!(values.len(), expected, "u8 grid length mismatch");
    encode_raw("u8-zlib-b64", cols, rows, channels, values)
}

fn encode_raw(encoding: &str, cols: u32, rows: u32, channels: u32, raw: &[u8]) -> EncodedGrid {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::new(6));
    enc.write_all(raw).expect("zlib encode memory writer");
    let compressed = enc.finish().expect("zlib finish memory writer");
    EncodedGrid {
        encoding: encoding.into(),
        width: cols,
        height: rows,
        channels,
        data: base64::engine::general_purpose::STANDARD.encode(compressed),
        hash: crate::hash_bytes(raw),
    }
}

fn decode_raw(grid: &EncodedGrid, expected_encoding: &str) -> Result<Vec<u8>, String> {
    if grid.encoding != expected_encoding {
        return Err(format!(
            "unexpected terrain grid encoding \"{}\"",
            grid.encoding
        ));
    }
    if grid.width == 0 || grid.height == 0 || grid.channels == 0 {
        return Err("terrain grid has zero dimension".into());
    }
    let compressed = base64::engine::general_purpose::STANDARD
        .decode(grid.data.as_bytes())
        .map_err(|e| format!("terrain grid base64 invalid: {e}"))?;
    let mut dec = ZlibDecoder::new(compressed.as_slice());
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw)
        .map_err(|e| format!("terrain grid zlib invalid: {e}"))?;
    let actual = crate::hash_bytes(&raw);
    if actual != grid.hash {
        return Err("terrain grid content hash mismatch".into());
    }
    let bytes_per = if expected_encoding == "f32le-zlib-b64" {
        4usize
    } else {
        1usize
    };
    let expected_len = (grid.width as usize)
        .checked_mul(grid.height as usize)
        .and_then(|v| v.checked_mul(grid.channels as usize))
        .and_then(|v| v.checked_mul(bytes_per))
        .ok_or_else(|| "terrain grid dimensions overflow".to_string())?;
    if raw.len() != expected_len {
        return Err(format!(
            "terrain grid payload is {} bytes, expected {}",
            raw.len(),
            expected_len
        ));
    }
    Ok(raw)
}

pub fn decode_f32_grid(grid: &EncodedGrid) -> Result<Vec<f32>, String> {
    if grid.channels != 1 {
        return Err("f32 terrain grid must have one channel".into());
    }
    let raw = decode_raw(grid, "f32le-zlib-b64")?;
    let mut out = Vec::with_capacity(raw.len() / 4);
    for chunk in raw.chunks_exact(4) {
        let v = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if !v.is_finite() {
            return Err("terrain heightmap contains a non-finite value".into());
        }
        out.push(v);
    }
    Ok(out)
}

pub fn decode_u8_grid(grid: &EncodedGrid) -> Result<Vec<u8>, String> {
    decode_raw(grid, "u8-zlib-b64")
}

impl Terrain {
    /// Create a fresh flat terrain with deterministic layout and layers.
    pub fn flat(resolution: u32, size: [f64; 2], height_scale: f64, seed: u64) -> Self {
        let res = resolution.clamp(TERRAIN_MIN_RES, TERRAIN_MAX_RES);
        let n = (res * res) as usize;
        let layers = default_layers();
        let heights = vec![0.0f32; n];
        let splat = default_splat(res, layers.len());
        let holes = vec![0u8; n];
        Self {
            id: "terrain-main".into(),
            resolution: res,
            size: [size[0].abs().max(4.0), size[1].abs().max(4.0)],
            height_scale: height_scale.abs().max(0.5),
            heightmap: encode_f32_grid(res, res, &heights),
            splat: encode_u8_grid(res, res, layers.len() as u32, &splat),
            holes: encode_u8_grid(res, res, 1, &holes),
            layers,
            seed,
            scatter: TerrainScatter::default(),
        }
    }

    pub fn heights(&self) -> Result<Vec<f32>, String> {
        let v = decode_f32_grid(&self.heightmap)?;
        if v.len() != (self.resolution * self.resolution) as usize {
            return Err("heightmap size does not match terrain resolution".into());
        }
        Ok(v)
    }

    pub fn splat(&self, layer_count: usize) -> Result<Vec<u8>, String> {
        let v = decode_u8_grid(&self.splat)?;
        if v.len() != (self.resolution as usize) * (self.resolution as usize) * layer_count {
            return Err("splat size does not match terrain resolution and layers".into());
        }
        Ok(v)
    }

    pub fn holes(&self) -> Result<Vec<u8>, String> {
        let v = decode_u8_grid(&self.holes)?;
        if v.len() != (self.resolution * self.resolution) as usize {
            return Err("hole mask size does not match terrain resolution".into());
        }
        Ok(v)
    }

    /// Cell spacing in metres along x and z (samples span the extent).
    pub fn spacing(&self) -> [f64; 2] {
        let d = (self.resolution.saturating_sub(1)).max(1) as f64;
        [self.size[0] / d, self.size[1] / d]
    }

    pub fn sample_height(&self, heights: &[f32], x: f64, z: f64) -> f64 {
        let res = self.resolution as usize;
        let hx = heights.len();
        if res == 0 || hx != res * res {
            return 0.0;
        }
        let u = ((x / self.size[0]) + 0.5).clamp(0.0, 1.0) * (res - 1) as f64;
        let v = ((z / self.size[1]) + 0.5).clamp(0.0, 1.0) * (res - 1) as f64;
        let x0 = u.floor() as usize;
        let z0 = v.floor() as usize;
        let x1 = (x0 + 1).min(res - 1);
        let z1 = (z0 + 1).min(res - 1);
        let tx = u - x0 as f64;
        let tz = v - z0 as f64;
        let h = |ix: usize, iz: usize| heights[iz * res + ix] as f64 * self.height_scale;
        let a = h(x0, z0) * (1.0 - tx) + h(x1, z0) * tx;
        let b = h(x0, z1) * (1.0 - tx) + h(x1, z1) * tx;
        a * (1.0 - tz) + b * tz
    }

    /// Height in metres at world x/z (bilinear, deterministic).
    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        match self.heights() {
            Ok(h) => self.sample_height(&h, x, z),
            Err(_) => 0.0,
        }
    }

    /// Effective resolution for a graphics preset: weak safely caps to 32.
    pub fn effective_resolution(&self, preset: Preset) -> u32 {
        let cap = match preset {
            Preset::Weak => 32,
            Preset::Balanced => 64,
            Preset::Ultra => TERRAIN_MAX_RES,
        };
        self.resolution.min(cap).max(TERRAIN_MIN_RES)
    }

    /// Terrain triangles at the preset's effective resolution (holes skipped).
    pub fn triangle_count(&self, preset: Preset) -> u32 {
        let res = self.effective_resolution(preset);
        let cells = res.saturating_sub(1);
        let mut tris = cells * cells * 2;
        if let Ok(holes) = self.holes() {
            let stride = ((self.resolution / res).max(1)) as usize;
            let r = self.resolution as usize;
            for cz in 0..cells {
                for cx in 0..cells {
                    let x0 = (cx as usize * stride).min(r - 1);
                    let x1 = (((cx + 1) as usize * stride).min(r - 1)).max((x0 + 1).min(r - 1));
                    let z0 = (cz as usize * stride).min(r - 1);
                    let z1 = (((cz + 1) as usize * stride).min(r - 1)).max((z0 + 1).min(r - 1));
                    let all_hole = [(x0, z0), (x1, z0), (x0, z1), (x1, z1)]
                        .iter()
                        .all(|(x, z)| holes[z * r + x] != 0);
                    if all_hole && tris >= 2 {
                        tris -= 2;
                    }
                }
            }
        }
        tris
    }

    /// Texture memory estimate for layer albedo textures at a preset's cap.
    pub fn texture_memory_bytes(&self, preset: Preset) -> u64 {
        let max_side = match preset {
            Preset::Weak => 512u64,
            Preset::Balanced => 1024,
            Preset::Ultra => 2048,
        };
        let textured = self
            .layers
            .iter()
            .filter(|l| l.texture_asset_id.is_some())
            .count() as u64;
        textured * max_side * max_side * 4
    }

    pub fn budget(&self, preset: Preset) -> TerrainBudget {
        let max_triangles = match preset {
            Preset::Weak => TERRAIN_WEAK_MAX_TRIANGLES,
            Preset::Balanced => TERRAIN_BALANCED_MAX_TRIANGLES,
            Preset::Ultra => TERRAIN_ULTRA_MAX_TRIANGLES,
        };
        let max_texture_bytes = match preset {
            Preset::Weak => TERRAIN_WEAK_MAX_TEXTURE_BYTES,
            Preset::Balanced => TERRAIN_BALANCED_MAX_TEXTURE_BYTES,
            Preset::Ultra => TERRAIN_ULTRA_MAX_TEXTURE_BYTES,
        };
        let effective_resolution = self.effective_resolution(preset);
        let triangles = self.triangle_count(preset);
        let texture_bytes = self.texture_memory_bytes(preset);
        TerrainBudget {
            preset,
            authored_resolution: self.resolution,
            effective_resolution,
            triangles,
            max_triangles,
            texture_bytes,
            max_texture_bytes,
            triangles_over: triangles > max_triangles,
            texture_over: texture_bytes > max_texture_bytes,
        }
    }
}

pub fn default_splat(res: u32, layers: usize) -> Vec<u8> {
    let n = (res * res) as usize;
    let mut out = vec![0u8; n * layers.max(1)];
    for cell in 0..n {
        out[cell * layers.max(1)] = 255;
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainBudget {
    pub preset: Preset,
    pub authored_resolution: u32,
    pub effective_resolution: u32,
    pub triangles: u32,
    pub max_triangles: u32,
    pub texture_bytes: u64,
    pub max_texture_bytes: u64,
    pub triangles_over: bool,
    pub texture_over: bool,
}

impl TerrainBudget {
    pub fn warnings(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let preset_fa = crate::validate::preset_name_fa(self.preset);
        let preset_en = crate::validate::preset_name_en(self.preset);
        if self.triangles_over {
            out.push((
                format!(
                    "زمین در حالت {} {} مثلث داره که از سقف {} بیشتره؛ رزولوشن رو کم کن.",
                    preset_fa, self.triangles, self.max_triangles
                ),
                format!(
                    "Terrain has {} triangles in {} mode, over the {} cap; lower the resolution.",
                    self.triangles, preset_en, self.max_triangles
                ),
            ));
        }
        if self.texture_over {
            out.push((
                format!(
                    "بافت لایه‌های زمین حدود {} مگابایت حافظه می‌گیره که از سقف {} مگابایتی حالت {} بیشتره.",
                    self.texture_bytes / (1024 * 1024),
                    self.max_texture_bytes / (1024 * 1024),
                    preset_fa
                ),
                format!(
                    "Terrain layer textures need about {} MB, over the {} MB limit for {} mode.",
                    self.texture_bytes / (1024 * 1024),
                    self.max_texture_bytes / (1024 * 1024),
                    preset_en
                ),
            ));
        }
        out
    }
}

/// Deterministic brush engine (heights are normalised -1..1, stored f32).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainDab {
    /// World position [x, z] in metres.
    pub center: [f64; 2],
    pub radius: f64,
    pub strength: f64,
    #[serde(default = "default_falloff")]
    pub falloff: f64,
    #[serde(default)]
    pub mirror_x: bool,
}

fn default_falloff() -> f64 {
    0.5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainRamp {
    pub start: [f64; 2],
    pub end: [f64; 2],
    pub width: f64,
    pub height_start: f64,
    pub height_end: f64,
    #[serde(default = "default_falloff")]
    pub falloff: f64,
    #[serde(default = "default_one")]
    pub strength: f64,
}

fn default_one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainSculptStroke {
    /// raise | lower | smooth | flatten | ramp
    pub mode: String,
    #[serde(default)]
    pub dabs: Vec<TerrainDab>,
    #[serde(default)]
    pub flatten_height: Option<f64>,
    #[serde(default)]
    pub ramp: Option<TerrainRamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainPaintStroke {
    pub layer: u32,
    #[serde(default)]
    pub dabs: Vec<TerrainDab>,
    #[serde(default)]
    pub erase: bool,
    #[serde(default = "default_one")]
    pub opacity: f64,
}

pub fn falloff_weight(t: f64, falloff: f64) -> f64 {
    if t >= 1.0 {
        return 0.0;
    }
    let base = 1.0 - t * t;
    let exponent = 1.0 + falloff.clamp(0.0, 1.0) * 3.0;
    base.max(0.0).powf(exponent)
}

fn validate_dab(dab: &TerrainDab) -> Result<(), String> {
    if !dab.center[0].is_finite() || !dab.center[1].is_finite() {
        return Err("brush center must be finite".into());
    }
    if !dab.radius.is_finite() || dab.radius <= 0.0 || dab.radius > TERRAIN_MAX_BRUSH_RADIUS {
        return Err(format!(
            "brush radius must be between 0 and {TERRAIN_MAX_BRUSH_RADIUS} m"
        ));
    }
    if !dab.strength.is_finite() || dab.strength < 0.0 || dab.strength > 2.0 {
        return Err("brush strength must be between 0 and 2".into());
    }
    if !dab.falloff.is_finite() {
        return Err("brush falloff must be finite".into());
    }
    Ok(())
}

fn world_grid(terrain: &Terrain) -> (f64, f64, f64, f64, f64) {
    let res = terrain.resolution as usize;
    let dx = terrain.size[0] / (res.saturating_sub(1).max(1)) as f64;
    let dz = terrain.size[1] / (res.saturating_sub(1).max(1)) as f64;
    (
        -terrain.size[0] / 2.0,
        -terrain.size[1] / 2.0,
        dx,
        dz,
        res as f64,
    )
}

fn dab_weight(dab: &TerrainDab, x: f64, z: f64, size_x: f64) -> f64 {
    let d1 = ((x - dab.center[0]).powi(2) + (z - dab.center[1]).powi(2)).sqrt();
    let mut t = d1 / dab.radius;
    if dab.mirror_x {
        let mx = -dab.center[0];
        let _ = size_x;
        let d2 = ((x - mx).powi(2) + (z - dab.center[1]).powi(2)).sqrt();
        t = t.min(d2 / dab.radius);
    }
    falloff_weight(t, dab.falloff)
}

/// Apply a sculpt stroke in place; deterministic for identical inputs.
pub fn apply_sculpt(terrain: &mut Terrain, stroke: &TerrainSculptStroke) -> Result<(), String> {
    let mode = stroke.mode.as_str();
    if !matches!(mode, "raise" | "lower" | "smooth" | "flatten" | "ramp") {
        return Err(format!("unknown sculpt mode \"{mode}\""));
    }
    if stroke.dabs.len() > 4096 {
        return Err("a sculpt stroke may contain at most 4096 brush dabs".into());
    }
    for dab in &stroke.dabs {
        validate_dab(dab)?;
    }
    let mut heights = terrain.heights()?;
    let res = terrain.resolution as usize;
    let (ox, oz, dx, dz, _) = world_grid(terrain);
    if mode == "ramp" {
        let ramp = stroke
            .ramp
            .as_ref()
            .ok_or_else(|| "ramp mode needs ramp start/end".to_string())?;
        for p in [ramp.start, ramp.end] {
            if !p[0].is_finite() || !p[1].is_finite() {
                return Err("ramp endpoints must be finite".into());
            }
        }
        if !ramp.width.is_finite() || ramp.width <= 0.0 || ramp.width > TERRAIN_MAX_BRUSH_RADIUS {
            return Err("ramp width must be between 0 and 64 m".into());
        }
        let sx = ramp.start[0];
        let sz = ramp.start[1];
        let ex = ramp.end[0] - sx;
        let ez = ramp.end[1] - sz;
        let len2 = (ex * ex + ez * ez).max(1e-9);
        for iz in 0..res {
            for ix in 0..res {
                let wx = ox + ix as f64 * dx;
                let wz = oz + iz as f64 * dz;
                let px = wx - sx;
                let pz = wz - sz;
                let t = ((px * ex + pz * ez) / len2).clamp(0.0, 1.0);
                let cx = sx + ex * t;
                let cz = sz + ez * t;
                let dist = ((wx - cx).powi(2) + (wz - cz).powi(2)).sqrt();
                let w =
                    falloff_weight(dist / ramp.width, ramp.falloff) * ramp.strength.clamp(0.0, 1.0);
                if w <= 0.0 {
                    continue;
                }
                let target = ramp.height_start + (ramp.height_end - ramp.height_start) * t;
                let idx = iz * res + ix;
                let h = heights[idx] as f64;
                let next = h + (target - h) * w;
                heights[idx] = next.clamp(-1.0, 1.0) as f32;
            }
        }
        terrain.heightmap = encode_f32_grid(terrain.resolution, terrain.resolution, &heights);
        return Ok(());
    }
    let flatten_target = stroke.flatten_height.unwrap_or(0.0);
    if !flatten_target.is_finite() {
        return Err("flatten height must be finite".into());
    }
    for dab in &stroke.dabs {
        let r_cells = (dab.radius / dx.min(dz)).ceil() as isize + 1;
        let cx_i = ((dab.center[0] - ox) / dx).round() as isize;
        let cz_i = ((dab.center[1] - oz) / dz).round() as isize;
        let mut x_lo = cx_i - r_cells;
        let mut x_hi = cx_i + r_cells;
        if dab.mirror_x {
            let mcx = ((-dab.center[0] - ox) / dx).round() as isize;
            x_lo = x_lo.min(mcx - r_cells);
            x_hi = x_hi.max(mcx + r_cells);
        }
        let snapshot = if mode == "smooth" {
            Some(heights.clone())
        } else {
            None
        };
        let x_range = x_lo.max(0)..=x_hi.min(res as isize - 1);
        let z_range = (cz_i - r_cells).max(0)..=(cz_i + r_cells).min(res as isize - 1);
        for iz in z_range {
            for ix in x_range.clone() {
                let wx = ox + ix as f64 * dx;
                let wz = oz + iz as f64 * dz;
                let w = dab_weight(dab, wx, wz, terrain.size[0]);
                if w <= 0.0 {
                    continue;
                }
                let idx = iz as usize * res + ix as usize;
                let h = heights[idx] as f64;
                let next = match mode {
                    "raise" => h + dab.strength * w,
                    "lower" => h - dab.strength * w,
                    "flatten" => {
                        let a = (dab.strength * w).clamp(0.0, 1.0);
                        h + (flatten_target - h) * a
                    }
                    "smooth" => {
                        let src = snapshot.as_ref().expect("smooth snapshot");
                        let mut sum = 0.0;
                        let mut count = 0.0;
                        for nz in (iz - 1).max(0)..=(iz + 1).min(res as isize - 1) {
                            for nx in (ix - 1).max(0)..=(ix + 1).min(res as isize - 1) {
                                sum += src[nz as usize * res + nx as usize] as f64;
                                count += 1.0;
                            }
                        }
                        let avg = if count > 0.0 { sum / count } else { h };
                        let a = (dab.strength * w).clamp(0.0, 1.0);
                        h + (avg - h) * a
                    }
                    _ => h,
                };
                heights[idx] = next.clamp(-1.0, 1.0) as f32;
            }
        }
    }
    terrain.heightmap = encode_f32_grid(terrain.resolution, terrain.resolution, &heights);
    Ok(())
}

fn quantize_splat(weights: &mut [f32], layers: usize) {
    for cell in weights.chunks_exact_mut(layers) {
        let mut sum = 0.0f64;
        for w in cell.iter_mut() {
            let c = (*w).clamp(0.0, 1.0) as f64;
            *w = c as f32;
            sum += c;
        }
        if sum <= 1e-9 {
            cell[0] = 1.0;
            for w in cell.iter_mut().skip(1) {
                *w = 0.0;
            }
            continue;
        }
        let mut scaled: Vec<i32> = cell
            .iter()
            .map(|w| ((*w as f64 / sum) * 255.0).round() as i32)
            .collect();
        let mut diff = 255 - scaled.iter().sum::<i32>();
        let max_idx = scaled
            .iter()
            .enumerate()
            .max_by_key(|(_, v)| **v)
            .map(|(i, _)| i)
            .unwrap_or(0);
        scaled[max_idx] += diff;
        diff = 0;
        let _ = diff;
        for (i, w) in cell.iter_mut().enumerate() {
            *w = (scaled[i].clamp(0, 255) as f64 / 255.0) as f32;
        }
    }
}

/// Paint one splat layer with falloff; other layers renormalise to keep sum 1.
pub fn apply_paint(terrain: &mut Terrain, stroke: &TerrainPaintStroke) -> Result<(), String> {
    let layers = terrain.layers.len();
    if layers == 0 || stroke.layer as usize >= layers {
        return Err("paint layer index is out of range".into());
    }
    if stroke.dabs.len() > 4096 {
        return Err("a paint stroke may contain at most 4096 brush dabs".into());
    }
    for dab in &stroke.dabs {
        validate_dab(dab)?;
    }
    if !stroke.opacity.is_finite() || stroke.opacity < 0.0 || stroke.opacity > 1.0 {
        return Err("paint opacity must be between 0 and 1".into());
    }
    let raw = terrain.splat(layers)?;
    let res = terrain.resolution as usize;
    let n = res * res;
    let mut weights: Vec<f32> = raw.iter().map(|b| *b as f32 / 255.0).collect();
    let (ox, oz, dx, dz, _) = world_grid(terrain);
    for dab in &stroke.dabs {
        let r_cells = (dab.radius / dx.min(dz)).ceil() as isize + 1;
        let cx_i = ((dab.center[0] - ox) / dx).round() as isize;
        let cz_i = ((dab.center[1] - oz) / dz).round() as isize;
        let mut x_lo = cx_i - r_cells;
        let mut x_hi = cx_i + r_cells;
        if dab.mirror_x {
            let mcx = ((-dab.center[0] - ox) / dx).round() as isize;
            x_lo = x_lo.min(mcx - r_cells);
            x_hi = x_hi.max(mcx + r_cells);
        }
        let x_range = x_lo.max(0)..=x_hi.min(res as isize - 1);
        let z_range = (cz_i - r_cells).max(0)..=(cz_i + r_cells).min(res as isize - 1);
        for iz in z_range {
            for ix in x_range.clone() {
                let wx = ox + ix as f64 * dx;
                let wz = oz + iz as f64 * dz;
                let w = dab_weight(dab, wx, wz, terrain.size[0]);
                if w <= 0.0 {
                    continue;
                }
                let alpha = (w * dab.strength * stroke.opacity).clamp(0.0, 1.0) as f32;
                if alpha <= 0.0 {
                    continue;
                }
                let base = (iz as usize * res + ix as usize) * layers;
                let layer = stroke.layer as usize;
                let old = weights[base + layer];
                let new_v = if stroke.erase {
                    old * (1.0 - alpha)
                } else {
                    old + (1.0 - old) * alpha
                };
                let remaining = (1.0 - new_v).max(0.0);
                let others_sum: f32 = (0..layers)
                    .filter(|i| *i != layer)
                    .map(|i| weights[base + i])
                    .sum();
                if others_sum > 1e-6 {
                    let scale = remaining / others_sum;
                    for i in 0..layers {
                        if i != layer {
                            weights[base + i] *= scale;
                        }
                    }
                } else if remaining > 0.0 {
                    let fallback = (0..layers).find(|i| *i != layer);
                    if let Some(fb) = fallback {
                        weights[base + fb] = remaining;
                    } else {
                        weights[base + layer] = 1.0;
                        continue;
                    }
                }
                weights[base + layer] = new_v;
            }
        }
    }
    quantize_splat(&mut weights, layers);
    let bytes: Vec<u8> = weights
        .iter()
        .map(|w| (w.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8)
        .collect();
    let _ = n;
    terrain.splat = encode_u8_grid(
        terrain.resolution,
        terrain.resolution,
        layers as u32,
        &bytes,
    );
    Ok(())
}

/// Hole brush: marks or clears holes inside the dab falloff.
pub fn apply_hole_brush(
    terrain: &mut Terrain,
    dabs: &[TerrainDab],
    hole: bool,
) -> Result<(), String> {
    if dabs.len() > 4096 {
        return Err("a hole stroke may contain at most 4096 brush dabs".into());
    }
    for dab in dabs {
        validate_dab(dab)?;
    }
    let mut holes = terrain.holes()?;
    let res = terrain.resolution as usize;
    let (ox, oz, dx, dz, _) = world_grid(terrain);
    for dab in dabs {
        let r_cells = (dab.radius / dx.min(dz)).ceil() as isize + 1;
        let cx_i = ((dab.center[0] - ox) / dx).round() as isize;
        let cz_i = ((dab.center[1] - oz) / dz).round() as isize;
        let mut x_lo = cx_i - r_cells;
        let mut x_hi = cx_i + r_cells;
        if dab.mirror_x {
            let mcx = ((-dab.center[0] - ox) / dx).round() as isize;
            x_lo = x_lo.min(mcx - r_cells);
            x_hi = x_hi.max(mcx + r_cells);
        }
        for iz in (cz_i - r_cells).max(0)..=(cz_i + r_cells).min(res as isize - 1) {
            for ix in x_lo.max(0)..=x_hi.min(res as isize - 1) {
                let wx = ox + ix as f64 * dx;
                let wz = oz + iz as f64 * dz;
                let w = dab_weight(dab, wx, wz, terrain.size[0]);
                if w >= 0.5 {
                    holes[iz as usize * res + ix as usize] = if hole { 1 } else { 0 };
                }
            }
        }
    }
    terrain.holes = encode_u8_grid(terrain.resolution, terrain.resolution, 1, &holes);
    Ok(())
}

/// Update layer configuration (max 8 layers), preserving weights by layer id.
pub fn set_layers(terrain: &mut Terrain, layers: Vec<TerrainLayer>) -> Result<(), String> {
    if layers.is_empty() || layers.len() > TERRAIN_MAX_LAYERS {
        return Err(format!(
            "terrain must have between 1 and {TERRAIN_MAX_LAYERS} layers"
        ));
    }
    let mut seen_ids = std::collections::BTreeSet::new();
    for layer in &layers {
        if layer.id.trim().is_empty() || !seen_ids.insert(layer.id.clone()) {
            return Err("terrain layer ids must be non-empty and unique".into());
        }
        if !layer.color.iter().all(|c| c.is_finite()) {
            return Err("terrain layer color must be finite".into());
        }
        if !layer.tiling.is_finite() || layer.tiling <= 0.0 || layer.tiling > 64.0 {
            return Err("terrain layer tiling must be between 0 and 64".into());
        }
        if !layer.normal_detail.is_finite() || !(0.0..=1.0).contains(&layer.normal_detail) {
            return Err("terrain layer normal detail must be between 0 and 1".into());
        }
        if !layer.roughness.is_finite() || !(0.0..=1.0).contains(&layer.roughness) {
            return Err("terrain layer roughness must be between 0 and 1".into());
        }
    }
    let old_layers = terrain.layers.clone();
    let old_count = old_layers.len();
    if old_count == 0 {
        return Err("terrain has no existing layers".into());
    }
    let raw = terrain.splat(old_count)?;
    let res = terrain.resolution as usize;
    let new_count = layers.len();
    let mut out = vec![0u8; res * res * new_count];
    for cell in 0..res * res {
        let old_base = cell * old_count;
        let new_base = cell * new_count;
        let mut sum = 0u32;
        for (ni, layer) in layers.iter().enumerate() {
            if let Some(oi) = old_layers.iter().position(|l| l.id == layer.id) {
                let v = raw[old_base + oi] as u32;
                out[new_base + ni] = raw[old_base + oi];
                sum += v;
            }
        }
        if sum == 0 {
            out[new_base] = 255;
        } else if sum != 255 {
            let max_i = (0..new_count)
                .max_by_key(|&i| out[new_base + i])
                .unwrap_or(0);
            let adjust = 255i32 - sum as i32;
            let v = (out[new_base + max_i] as i32 + adjust).clamp(0, 255) as u8;
            out[new_base + max_i] = v;
        }
    }
    terrain.splat = encode_u8_grid(
        terrain.resolution,
        terrain.resolution,
        new_count as u32,
        &out,
    );
    terrain.layers = layers;
    Ok(())
}

/// Resample heightmap, splat and holes to a new resolution deterministically.
pub fn resample_terrain(terrain: &mut Terrain, new_res: u32) -> Result<(), String> {
    if !(TERRAIN_MIN_RES..=TERRAIN_MAX_RES).contains(&new_res) {
        return Err(format!(
            "terrain resolution must be between {TERRAIN_MIN_RES} and {TERRAIN_MAX_RES}"
        ));
    }
    let old = terrain.resolution;
    if old == new_res {
        return Ok(());
    }
    let heights = terrain.heights()?;
    let layers = terrain.layers.len();
    let splat = terrain.splat(layers)?;
    let holes = terrain.holes()?;
    let fi = (old - 1) as f64 / (new_res - 1) as f64;
    let sample = |src: &[f32], nx: usize, nz: usize| -> f64 {
        let u = nx as f64 * fi;
        let v = nz as f64 * fi;
        let x0 = u.floor() as usize;
        let z0 = v.floor() as usize;
        let x1 = (x0 + 1).min(old as usize - 1);
        let z1 = (z0 + 1).min(old as usize - 1);
        let tx = u - x0 as f64;
        let tz = v - z0 as f64;
        let g = |ix: usize, iz: usize| src[iz * old as usize + ix] as f64;
        let a = g(x0, z0) * (1.0 - tx) + g(x1, z0) * tx;
        let b = g(x0, z1) * (1.0 - tx) + g(x1, z1) * tx;
        a * (1.0 - tz) + b * tz
    };
    let n = (new_res * new_res) as usize;
    let mut new_heights = vec![0.0f32; n];
    let mut new_splat_f = vec![0.0f32; n * layers];
    let mut new_holes = vec![0u8; n];
    for nz in 0..new_res as usize {
        for nx in 0..new_res as usize {
            let idx = nz * new_res as usize + nx;
            new_heights[idx] = sample(&heights, nx, nz).clamp(-1.0, 1.0) as f32;
            for l in 0..layers {
                let channel: Vec<f32> = (0..old as usize * old as usize)
                    .map(|c| splat[c * layers + l] as f32 / 255.0)
                    .collect();
                new_splat_f[idx * layers + l] = sample(&channel, nx, nz).clamp(0.0, 1.0) as f32;
            }
            let hu = nx as f64 * fi;
            let hv = nz as f64 * fi;
            let hx = hu.round() as usize;
            let hz = hv.round() as usize;
            new_holes[idx] = if holes[hz * old as usize + hx] != 0 {
                1
            } else {
                0
            };
        }
    }
    quantize_splat(&mut new_splat_f, layers);
    let new_splat: Vec<u8> = new_splat_f
        .iter()
        .map(|w| (w.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect();
    terrain.resolution = new_res;
    terrain.heightmap = encode_f32_grid(new_res, new_res, &new_heights);
    terrain.splat = encode_u8_grid(new_res, new_res, layers as u32, &new_splat);
    terrain.holes = encode_u8_grid(new_res, new_res, 1, &new_holes);
    Ok(())
}

/// Deterministic splitmix64 hash used by seeded generators and scatter.
pub fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

fn hash_unit(ix: i64, iz: i64, seed: u64) -> f64 {
    let h = splitmix64(
        (ix as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (iz as u64).wrapping_mul(0xc2b2ae3d27d4eb4f)
            ^ seed,
    );
    (h >> 11) as f64 / ((1u64 << 53) as f64)
}

fn value_noise(x: f64, z: f64, seed: u64) -> f64 {
    let x0 = x.floor();
    let z0 = z.floor();
    let tx = x - x0;
    let tz = z - z0;
    let sx = tx * tx * tx * (tx * (tx * 6.0 - 15.0) + 10.0);
    let sz = tz * tz * tz * (tz * (tz * 6.0 - 15.0) + 10.0);
    let a = hash_unit(x0 as i64, z0 as i64, seed);
    let b = hash_unit(x0 as i64 + 1, z0 as i64, seed);
    let c = hash_unit(x0 as i64, z0 as i64 + 1, seed);
    let d = hash_unit(x0 as i64 + 1, z0 as i64 + 1, seed);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sz
}

fn fbm(x: f64, z: f64, seed: u64, octaves: u32) -> f64 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut freq = 1.0;
    for o in 0..octaves {
        sum += value_noise(x * freq, z * freq, seed.wrapping_add(o as u64 * 1013)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.5
    }
}

/// Sculpt a flat pad for placing structures, with a smooth blend ring.
pub fn flatten_pad(
    terrain: &mut Terrain,
    center: [f64; 2],
    radius: f64,
    blend_radius: f64,
    target_height_normalized: f64,
) -> Result<(), String> {
    if !center[0].is_finite() || !center[1].is_finite() {
        return Err("pad center must be finite".into());
    }
    if !radius.is_finite() || !(0.0..=TERRAIN_MAX_BRUSH_RADIUS).contains(&radius) || radius <= 0.0 {
        return Err("pad radius must be between 0 and 64 m".into());
    }
    if !blend_radius.is_finite() || !(0.0..=TERRAIN_MAX_BRUSH_RADIUS).contains(&blend_radius) {
        return Err("pad blend radius must be between 0 and 64 m".into());
    }
    if !target_height_normalized.is_finite() {
        return Err("pad height must be finite".into());
    }
    let target = target_height_normalized.clamp(-1.0, 1.0);
    let mut heights = terrain.heights()?;
    let res = terrain.resolution as usize;
    let (ox, oz, dx, dz, _) = world_grid(terrain);
    let outer = radius + blend_radius;
    let r_cells = (outer / dx.min(dz)).ceil() as isize + 1;
    let cx_i = ((center[0] - ox) / dx).round() as isize;
    let cz_i = ((center[1] - oz) / dz).round() as isize;
    for iz in (cz_i - r_cells).max(0)..=(cz_i + r_cells).min(res as isize - 1) {
        for ix in (cx_i - r_cells).max(0)..=(cx_i + r_cells).min(res as isize - 1) {
            let wx = ox + ix as f64 * dx;
            let wz = oz + iz as f64 * dz;
            let d = ((wx - center[0]).powi(2) + (wz - center[1]).powi(2)).sqrt();
            if d > outer {
                continue;
            }
            let factor = if d <= radius {
                1.0
            } else if blend_radius <= 1e-9 {
                0.0
            } else {
                let t = (d - radius) / blend_radius;
                let s = 1.0 - t.clamp(0.0, 1.0);
                s * s * (3.0 - 2.0 * s)
            };
            if factor <= 0.0 {
                continue;
            }
            let idx = iz as usize * res + ix as usize;
            let h = heights[idx] as f64;
            let next = h + (target - h) * factor;
            heights[idx] = next.clamp(-1.0, 1.0) as f32;
        }
    }
    terrain.heightmap = encode_f32_grid(terrain.resolution, terrain.resolution, &heights);
    Ok(())
}

/// Seeded procedural generators with optional deterministic erosion passes.
pub fn generate_terrain(
    terrain: &mut Terrain,
    preset: &str,
    seed: u64,
    amplitude: f64,
    erosion_passes: u32,
) -> Result<(), String> {
    if !matches!(preset, "hills" | "canyon" | "island") {
        return Err(format!("unknown terrain generator \"{preset}\""));
    }
    if !amplitude.is_finite() || !(0.05..=1.0).contains(&amplitude) {
        return Err("generator amplitude must be between 0.05 and 1".into());
    }
    if erosion_passes > 64 {
        return Err("erosion passes are capped at 64".into());
    }
    let res = terrain.resolution as usize;
    let mut heights = vec![0.0f32; res * res];
    for iz in 0..res {
        for ix in 0..res {
            let u = ix as f64 / (res - 1).max(1) as f64;
            let v = iz as f64 / (res - 1).max(1) as f64;
            let h = match preset {
                "hills" => {
                    let n = fbm(u * 4.0, v * 4.0, seed, 4);
                    ((n * 2.0 - 1.0) * 0.75 * amplitude).clamp(-1.0, 1.0)
                }
                "canyon" => {
                    let n = fbm(u * 5.0, v * 5.0, seed, 4);
                    let wiggle = (v * std::f64::consts::TAU * 1.5).sin() * 0.12;
                    let line = 0.5 + (v * std::f64::consts::TAU).sin() * 0.07 + wiggle * 0.4;
                    let d = (u - line).abs();
                    let wall = (d / 0.16).clamp(0.0, 1.0);
                    let wall_s = wall * wall * (3.0 - 2.0 * wall);
                    let floor = -0.55 + (n - 0.5) * 0.15;
                    let rim = 0.15 + n * 0.75;
                    ((floor + (rim - floor) * wall_s) * amplitude * 1.35).clamp(-1.0, 1.0)
                }
                _ => {
                    let n = fbm(u * 4.5, v * 4.5, seed, 4);
                    let rx = u * 2.0 - 1.0;
                    let rz = v * 2.0 - 1.0;
                    let r = (rx * rx + rz * rz).sqrt().clamp(0.0, 1.4);
                    let fall = (1.0 - (r / 1.05).clamp(0.0, 1.0)).powf(1.5);
                    let h = (n * 1.15 - 0.32) * fall;
                    (h * amplitude * 1.7).clamp(-1.0, 1.0)
                }
            };
            heights[iz * res + ix] = h as f32;
        }
    }
    if erosion_passes > 0 {
        let talus = 0.055;
        let rate = 0.22;
        for _ in 0..erosion_passes {
            let src = heights.clone();
            let mut delta = vec![0.0f64; res * res];
            for iz in 1..res - 1 {
                for ix in 1..res - 1 {
                    let h = src[iz * res + ix] as f64;
                    for (nx, nz) in [
                        (ix.wrapping_sub(1), iz),
                        (ix + 1, iz),
                        (ix, iz.wrapping_sub(1)),
                        (ix, iz + 1),
                    ] {
                        let nh = src[nz * res + nx] as f64;
                        let diff = h - nh;
                        if diff > talus {
                            let move_amt = (diff - talus) * rate * 0.25;
                            delta[iz * res + ix] -= move_amt;
                            delta[nz * res + nx] += move_amt;
                        }
                    }
                }
            }
            for (i, d) in delta.iter().enumerate() {
                heights[i] = ((heights[i] as f64 + d).clamp(-1.0, 1.0)) as f32;
            }
        }
    }
    terrain.heightmap = encode_f32_grid(terrain.resolution, terrain.resolution, &heights);
    let n = (terrain.resolution * terrain.resolution) as usize;
    terrain.holes = encode_u8_grid(terrain.resolution, terrain.resolution, 1, &vec![0u8; n]);
    terrain.seed = seed;
    terrain.scatter.seed = seed;
    Ok(())
}

fn layer_index_for_kind(layers: &[TerrainLayer], kind: &str, fallback: usize) -> Option<usize> {
    layers
        .iter()
        .position(|l| l.scatter_kind.eq_ignore_ascii_case(kind))
        .or(if fallback < layers.len() {
            Some(fallback)
        } else {
            None
        })
}

/// One-click height/slope auto-paint: rock on steep slopes, sand near water.
pub fn auto_paint_terrain(
    terrain: &mut Terrain,
    slope_threshold_deg: f64,
    water_level: f64,
) -> Result<(), String> {
    if !slope_threshold_deg.is_finite() || !(1.0..=89.0).contains(&slope_threshold_deg) {
        return Err("slope threshold must be between 1 and 89 degrees".into());
    }
    if !water_level.is_finite() || !(-100.0..=100.0).contains(&water_level) {
        return Err("water level must be a finite metre value".into());
    }
    let layers = terrain.layers.len();
    if layers == 0 {
        return Err("terrain has no layers".into());
    }
    let heights = terrain.heights()?;
    let res = terrain.resolution as usize;
    let (_, _, dx, dz, _) = world_grid(terrain);
    let grass = layer_index_for_kind(&terrain.layers, "grass", 0).unwrap_or(0);
    let rock = layer_index_for_kind(&terrain.layers, "rock", 1).unwrap_or(grass);
    let sand = layer_index_for_kind(&terrain.layers, "sand", 2).unwrap_or(grass);
    let mut weights = vec![0.0f32; res * res * layers];
    for iz in 0..res {
        for ix in 0..res {
            let idx = iz * res + ix;
            let h = |x: usize, z: usize| heights[z * res + x] as f64 * terrain.height_scale;
            let xl = ix.saturating_sub(1);
            let xr = (ix + 1).min(res - 1);
            let zl = iz.saturating_sub(1);
            let zr = (iz + 1).min(res - 1);
            let gx = (h(xr, iz) - h(xl, iz)) / ((xr - xl).max(1) as f64 * dx);
            let gz = (h(ix, zr) - h(ix, zl)) / ((zr - zl).max(1) as f64 * dz);
            let slope = gx.hypot(gz).atan().to_degrees();
            let height_m = heights[idx] as f64 * terrain.height_scale;
            let chosen = if slope >= slope_threshold_deg {
                rock
            } else if height_m <= water_level {
                sand
            } else {
                grass
            };
            weights[idx * layers + chosen] = 255.0;
        }
    }
    quantize_splat(&mut weights, layers);
    let bytes: Vec<u8> = weights
        .iter()
        .map(|w| (w.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect();
    terrain.splat = encode_u8_grid(
        terrain.resolution,
        terrain.resolution,
        layers as u32,
        &bytes,
    );
    Ok(())
}

/// Effective height in metres sampled onto a target grid for preview/export.
pub fn resampled_heights(terrain: &Terrain, effective_res: u32) -> Result<Vec<f32>, String> {
    let heights = terrain.heights()?;
    let res = terrain.resolution as usize;
    let out_res = effective_res as usize;
    if out_res == res {
        return Ok(heights);
    }
    let mut out = vec![0.0f32; out_res * out_res];
    let fi = (res - 1) as f64 / (out_res - 1).max(1) as f64;
    for nz in 0..out_res {
        for nx in 0..out_res {
            let u = nx as f64 * fi;
            let v = nz as f64 * fi;
            let x0 = u.floor() as usize;
            let z0 = v.floor() as usize;
            let x1 = (x0 + 1).min(res - 1);
            let z1 = (z0 + 1).min(res - 1);
            let tx = u - x0 as f64;
            let tz = v - z0 as f64;
            let g = |ix: usize, iz: usize| heights[iz * res + ix] as f64;
            let a = g(x0, z0) * (1.0 - tx) + g(x1, z0) * tx;
            let b = g(x0, z1) * (1.0 - tx) + g(x1, z1) * tx;
            out[nz * out_res + nx] = (a * (1.0 - tz) + b * tz) as f32;
        }
    }
    Ok(out)
}

/// Paint-driven scatter hook: deterministic sample points for grass/rock.
pub fn scatter_points(terrain: &Terrain, kind: &str, max_points: usize) -> Vec<[f64; 3]> {
    if !terrain.scatter.enabled || max_points == 0 {
        return Vec::new();
    }
    let layers = terrain.layers.len();
    let Ok(heights) = terrain.heights() else {
        return Vec::new();
    };
    let Ok(splat) = terrain.splat(layers) else {
        return Vec::new();
    };
    let Ok(holes) = terrain.holes() else {
        return Vec::new();
    };
    let density_scale = match kind {
        "grass" => terrain.scatter.grass_density,
        "rock" => terrain.scatter.rock_density,
        _ => return Vec::new(),
    };
    let res = terrain.resolution as usize;
    let (ox, oz, dx, dz, _) = world_grid(terrain);
    let mut out = Vec::new();
    'outer: for iz in 0..res {
        for ix in 0..res {
            if holes[iz * res + ix] != 0 {
                continue;
            }
            let mut weight = 0.0f64;
            for (li, layer) in terrain.layers.iter().enumerate() {
                if layer.scatter_kind.eq_ignore_ascii_case(kind) {
                    weight += splat[(iz * res + ix) * layers + li] as f64 / 255.0;
                }
            }
            let prob = (weight * density_scale * 0.5).clamp(0.0, 1.0);
            if prob <= 0.0 {
                continue;
            }
            let r = hash_unit(ix as i64, iz as i64, terrain.scatter.seed ^ 0x51ed270b);
            if r >= prob {
                continue;
            }
            let jx = hash_unit(ix as i64, iz as i64, terrain.scatter.seed ^ 0xa1b2c3);
            let jz = hash_unit(ix as i64, iz as i64, terrain.scatter.seed ^ 0xd4e5f6);
            let x = ox + (ix as f64 + jx) * dx;
            let z = oz + (iz as f64 + jz) * dz;
            let y = terrain.sample_height(&heights, x, z);
            out.push([x, y, z]);
            if out.len() >= max_points {
                break 'outer;
            }
        }
    }
    out
}

/// Flatten-pad target convenience for the bus: convert node position to terrain.
pub fn flatten_pad_target(terrain: &Terrain, target_height_m: f64) -> f64 {
    (target_height_m / terrain.height_scale).clamp(-1.0, 1.0)
}
