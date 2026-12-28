use crate::error::AssetError;
use crate::gltf::AnimationInfo;
use ir::types::{AssetKind, AssetRef};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MANIFEST_VERSION: u32 = 1;

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn default_true() -> bool {
    true
}

/// Extended provenance record stored in the project's assets.manifest.json.
/// The IR AssetRef carries the canonical set; this adds inspection/optimisation
/// details that the UI and export report display.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProvenanceRecord {
    pub asset_id: String,
    pub display_name: String,
    pub kind: String,
    pub source: String,
    pub source_url: String,
    pub author: String,
    pub licence: String,
    pub licence_url: String,
    pub licence_evidence: String,
    pub retrieved_at: String,
    pub sha256: String,
    pub format: String,
    pub original_name: String,
    pub size_bytes: u64,
    pub optimized_bytes: u64,
    pub triangles: u64,
    pub texture_width: u32,
    pub texture_height: u32,
    pub texture_colour_space: String,
    pub texture_format: String,
    pub texture_maps: Vec<String>,
    pub audio_duration_secs: f64,
    pub audio_sample_rate: u32,
    pub rig_bones: u32,
    #[serde(default = "default_true")]
    pub weights_normalized: bool,
    #[serde(default)]
    pub weighted_vertices: u64,
    #[serde(default)]
    pub model_dimensions: [f64; 3],
    #[serde(default)]
    pub model_unit_guess: String,
    pub animations: Vec<AnimationInfo>,
    pub morph_targets: u32,
    pub thumbnail: String,
    pub optimized_variants: Vec<String>,
    pub component_files: Vec<String>,
    pub warnings_fa: Vec<String>,
    pub warnings_en: Vec<String>,
    pub attribution: String,
    pub verification: String,
}

impl ProvenanceRecord {
    pub fn attribution_text(&self) -> String {
        if self.attribution.trim().is_empty() {
            "none required".into()
        } else {
            self.attribution.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetManifest {
    pub manifest_version: u32,
    pub assets: Vec<AssetRef>,
    #[serde(default)]
    pub records: BTreeMap<String, ProvenanceRecord>,
}

impl Default for AssetManifest {
    fn default() -> Self {
        Self {
            manifest_version: MANIFEST_VERSION,
            assets: Vec::new(),
            records: BTreeMap::new(),
        }
    }
}

pub fn manifest_path(project_dir: &Path) -> PathBuf {
    project_dir.join("assets.manifest.json")
}

pub fn load_manifest(project_dir: &Path) -> AssetManifest {
    let raw = match fs::read_to_string(manifest_path(project_dir)) {
        Ok(r) => r,
        Err(_) => return AssetManifest::default(),
    };
    let value: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return AssetManifest::default(),
    };
    let assets = value
        .get("assets")
        .cloned()
        .and_then(|v| serde_json::from_value::<Vec<AssetRef>>(v).ok())
        .unwrap_or_default();
    let records = value
        .get("records")
        .cloned()
        .and_then(|v| serde_json::from_value::<BTreeMap<String, ProvenanceRecord>>(v).ok())
        .unwrap_or_default();
    let manifest_version = value
        .get("manifestVersion")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .or_else(|| {
            value
                .get("manifest_version")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32)
        })
        .unwrap_or(MANIFEST_VERSION);
    AssetManifest {
        manifest_version,
        assets,
        records,
    }
}

/// Keep records only for assets still present in the IR (Undo/remove drops
/// the record from the manifest), preserving order by asset id.
pub fn sync_manifest(project_dir: &Path, assets: &[AssetRef]) -> Result<(), String> {
    let mut existing = load_manifest(project_dir).records;
    let live: Vec<String> = assets.iter().map(|a| a.id.clone()).collect();
    existing.retain(|id, _| live.contains(id));
    let manifest = AssetManifest {
        manifest_version: MANIFEST_VERSION,
        assets: assets.to_vec(),
        records: existing,
    };
    write_manifest(project_dir, &manifest).map_err(|e| e.to_string())
}

pub fn write_manifest(project_dir: &Path, manifest: &AssetManifest) -> Result<(), std::io::Error> {
    fs::create_dir_all(project_dir)?;
    let body = serde_json::to_string_pretty(manifest).unwrap_or_else(|_| "{}".into());
    let path = manifest_path(project_dir);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{body}\n").as_bytes())?;
    fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn save_record(project_dir: &Path, record: &ProvenanceRecord) -> Result<(), AssetError> {
    let mut manifest = load_manifest(project_dir);
    manifest
        .records
        .insert(record.asset_id.clone(), record.clone());
    write_manifest(project_dir, &manifest).map_err(|e| {
        AssetError::new(
            "MANIFEST_WRITE_FAILED",
            format!("ذخیرهٔ اطلاعات منبع دارایی ممکن نشد: {e}"),
            format!("Could not write the asset manifest: {e}"),
            "دوباره امتحان کن؛ پروژه دست‌نخورده مونده.",
            "Try again; the project was left unchanged.",
        )
    })
}

fn clean_extension(ext: &str) -> Result<String, AssetError> {
    let lower = ext.trim_start_matches('.').to_ascii_lowercase();
    let allowed = [
        "gltf", "glb", "png", "jpg", "jpeg", "webp", "wav", "ogg", "mp3", "ktx2", "basis",
    ];
    if allowed.contains(&lower.as_str()) {
        Ok(lower)
    } else {
        Err(AssetError::new(
            "UNSUPPORTED_EXTENSION",
            format!("پسوند فایل «{ext}» پشتیبانی نمی‌شه."),
            format!("File extension \"{ext}\" is not supported."),
            "فایل glTF/GLB، تصویر PNG/JPG/WebP یا صدای WAV/OGG/MP3 وارد کن.",
            "Import a glTF/GLB model, PNG/JPG/WebP image or WAV/OGG/MP3 audio file.",
        ))
    }
}

pub fn extension_for_filename(filename: &str) -> String {
    filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn asset_kind_for_filename(filename: &str) -> Option<AssetKind> {
    match extension_for_filename(filename).as_str() {
        "gltf" | "glb" => Some(AssetKind::Model),
        "png" | "jpg" | "jpeg" | "webp" | "ktx2" | "basis" => Some(AssetKind::Texture),
        "wav" | "ogg" | "mp3" => Some(AssetKind::Audio),
        _ => None,
    }
}

pub fn content_rel_path(hash: &str, ext: &str) -> String {
    format!("assets/{hash}.{ext}")
}

pub fn thumbnail_rel_path(hash: &str) -> String {
    format!("thumbnails/{hash}.png")
}

/// Write bytes to the project's content-addressed asset store. Deduplicates
/// on SHA-256; atomic temp+rename so a crash never leaves a partial file.
/// Returns (hash, relative path, created_new).
pub fn write_content_addressed(
    project_dir: &Path,
    bytes: &[u8],
    ext: &str,
) -> Result<(String, String, bool), AssetError> {
    let ext = clean_extension(ext)?;
    let hash = sha256_hex(bytes);
    let rel = content_rel_path(&hash, &ext);
    let full = project_dir.join(&rel);
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            AssetError::new(
                "ASSET_DIR_FAILED",
                format!("ساخت پوشهٔ دارایی ممکن نشد: {e}"),
                format!("Could not create the asset folder: {e}"),
                "فضای دیسک و دسترسی پوشهٔ پروژه رو چک کن.",
                "Check disk space and project folder permissions.",
            )
        })?;
    }
    if full.exists() {
        return Ok((hash, rel, false));
    }
    let tmp = full.with_extension(format!("{ext}.tmp"));
    fs::write(&tmp, bytes).map_err(|e| {
        AssetError::new(
            "ASSET_WRITE_FAILED",
            format!("نوشتن فایل دارایی ممکن نشد: {e}"),
            format!("Could not write the asset file: {e}"),
            "فضای دیسک رو خالی کن و دوباره امتحان کن.",
            "Free some disk space and try again.",
        )
    })?;
    fs::rename(&tmp, &full).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        AssetError::new(
            "ASSET_WRITE_FAILED",
            format!("نوشتن فایل دارایی ممکن نشد: {e}"),
            format!("Could not write the asset file: {e}"),
            "فضای دیسک رو خالی کن و دوباره امتحان کن.",
            "Free some disk space and try again.",
        )
    })?;
    Ok((hash, rel, true))
}

pub fn read_asset_file(project_dir: &Path, rel_path: &str) -> Option<Vec<u8>> {
    if rel_path.contains("..") || rel_path.starts_with('/') || rel_path.starts_with('\\') {
        return None;
    }
    fs::read(project_dir.join(rel_path)).ok()
}

pub fn write_thumbnail(
    project_dir: &Path,
    hash: &str,
    png_bytes: &[u8],
    created: &mut bool,
) -> Option<String> {
    let rel = thumbnail_rel_path(hash);
    let full = project_dir.join(&rel);
    if full.exists() {
        return Some(rel);
    }
    if let Some(parent) = full.parent() {
        fs::create_dir_all(parent).ok()?;
    }
    let tmp = full.with_extension("png.tmp");
    if fs::write(&tmp, png_bytes).is_ok() && fs::rename(&tmp, &full).is_ok() {
        *created = true;
        Some(rel)
    } else {
        let _ = fs::remove_file(&tmp);
        None
    }
}
