//! Asset import, content-addressed store, provenance and CC0 registry.

pub mod audio;
pub mod budget;
pub mod error;
pub mod gltf;
pub mod registry;
pub mod report;
pub mod store;
pub mod texture;
pub mod thumbnail;
pub mod zip;

pub use error::AssetError;
pub use gltf::{inspect_gltf, AssetWarning, GltfInspection};
pub use store::{
    load_manifest, read_asset_file, save_record, sha256_hex, sync_manifest,
    write_content_addressed, write_thumbnail, AssetManifest, ProvenanceRecord,
};

use audio::{inspect_audio, optimize_audio, AudioInfo};
use gltf::AnimationInfo;
use ir::licence::{classify_licence, LicenceVerdict};
use ir::types::{AssetKind, AssetRef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use texture::{inspect_texture, optimize_texture, TextureInfo};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImportOptions {
    /// Downscale textures whose largest side exceeds this value (PNG).
    #[serde(default)]
    pub max_texture_size: Option<u32>,
    /// Peak-normalise 16-bit PCM WAV to 0.9 full scale.
    #[serde(default)]
    pub normalize_audio: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstallContext {
    pub source: String,
    pub source_url: String,
    pub author: String,
    pub licence: String,
    #[serde(default)]
    pub licence_url: String,
    #[serde(default)]
    pub licence_evidence: String,
    #[serde(default)]
    pub retrieved_at: String,
    #[serde(default)]
    pub original_name: String,
    #[serde(default)]
    pub kind_hint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PreparedAsset {
    pub kind: AssetKind,
    pub format: String,
    pub final_bytes: Vec<u8>,
    pub original_bytes: Vec<u8>,
    pub original_size: u64,
    pub optimized_size: u64,
    pub variants: Vec<String>,
    pub warnings: Vec<AssetWarning>,
    pub triangles: u64,
    pub texture: Option<TextureInfo>,
    pub audio: Option<AudioInfo>,
    pub gltf: Option<GltfInspection>,
    pub rig_bones: u32,
    pub animations: Vec<AnimationInfo>,
    pub morph_targets: u32,
    pub model_dims: [f64; 3],
}

fn fail(code: &str, fa: &str, en: &str) -> AssetError {
    AssetError::new(
        code,
        fa,
        en,
        "فایل معتبر وارد کن یا از دارایی‌های CC0 فهرست استفاده کن.",
        "Import a valid file or pick a CC0 asset from the registry.",
    )
}

pub fn kind_from_name(filename: &str, hint: Option<&str>) -> Result<AssetKind, AssetError> {
    if let Some(h) = hint {
        match h.to_ascii_lowercase().as_str() {
            "model" => return Ok(AssetKind::Model),
            "texture" => return Ok(AssetKind::Texture),
            "material" => return Ok(AssetKind::Material),
            "audio" => return Ok(AssetKind::Audio),
            _ => {}
        }
    }
    store::asset_kind_for_filename(filename).ok_or_else(|| {
        fail(
            "UNSUPPORTED_ASSET_FORMAT",
            "فرمت این فایل پشتیبانی نمی‌شه؛ glTF/GLB، PNG/JPG/WebP یا WAV/OGG/MP3 وارد کن.",
            "Unsupported file format; import glTF/GLB, PNG/JPG/WebP or WAV/OGG/MP3.",
        )
    })
}

/// Inspect and (optionally) optimise asset bytes before storing them. Never
/// touches disk; a bad file fails cleanly with fa/en guidance.
pub fn inspect_and_prepare(
    filename: &str,
    bytes: &[u8],
    kind_hint: Option<&str>,
    opts: &ImportOptions,
) -> Result<PreparedAsset, AssetError> {
    let kind = kind_from_name(filename, kind_hint)?;
    match kind {
        AssetKind::Model => {
            let inspection = inspect_gltf(bytes, filename)?;
            Ok(PreparedAsset {
                kind,
                format: inspection.format.clone(),
                final_bytes: bytes.to_vec(),
                original_bytes: bytes.to_vec(),
                original_size: bytes.len() as u64,
                optimized_size: bytes.len() as u64,
                variants: Vec::new(),
                warnings: inspection.warnings.clone(),
                triangles: inspection.triangles,
                texture: None,
                audio: None,
                model_dims: inspection.dimensions,
                rig_bones: inspection.bones,
                animations: inspection.animations.clone(),
                morph_targets: inspection.morph_targets,
                gltf: Some(inspection),
            })
        }
        AssetKind::Texture | AssetKind::Material => {
            let info = inspect_texture(bytes, filename)?;
            let opt = optimize_texture(bytes, filename, opts.max_texture_size.unwrap_or(0))?;
            let opt_len = opt.bytes.len() as u64;
            let mut warnings = Vec::new();
            if let Some(en) = opt.warning_en.clone() {
                warnings.push(AssetWarning::new(
                    "OPTIMIZE_PARTIAL",
                    opt.warning_fa.clone().unwrap_or_default(),
                    en,
                ));
            }
            let mut variants = Vec::new();
            if opt.resized {
                variants.push(format!("{}x{}", opt.width, opt.height));
            }
            Ok(PreparedAsset {
                kind,
                format: info.format.clone(),
                final_bytes: opt.bytes,
                original_bytes: bytes.to_vec(),
                original_size: bytes.len() as u64,
                optimized_size: opt_len,
                variants,
                warnings,
                triangles: 0,
                texture: Some(TextureInfo {
                    width: opt.width,
                    height: opt.height,
                    ..info
                }),
                audio: None,
                gltf: None,
                rig_bones: 0,
                animations: Vec::new(),
                morph_targets: 0,
                model_dims: [0.0, 0.0, 0.0],
            })
        }
        AssetKind::Audio => {
            let info = inspect_audio(bytes, filename)?;
            let opt = optimize_audio(bytes, filename, opts.normalize_audio)?;
            let mut warnings = Vec::new();
            if info.format != "wav" {
                warnings.push(AssetWarning::new(
                    "AUDIO_DURATION_UNKNOWN",
                    "مدت زمان دقیق OGG/MP3 در این نسخه از هدر خونده نمی‌شه.",
                    "Exact OGG/MP3 duration is not read from headers in this version.",
                ));
            }
            if let Some(en) = opt.warning_en.clone() {
                warnings.push(AssetWarning::new(
                    "OPTIMIZE_PARTIAL",
                    opt.warning_fa.clone().unwrap_or_default(),
                    en,
                ));
            }
            let mut variants = Vec::new();
            if opt.normalized {
                variants.push("normalized".into());
            }
            let out_len = opt.bytes.len() as u64;
            Ok(PreparedAsset {
                kind,
                format: info.format.clone(),
                final_bytes: opt.bytes,
                original_bytes: bytes.to_vec(),
                original_size: bytes.len() as u64,
                optimized_size: out_len,
                variants,
                warnings,
                triangles: 0,
                texture: None,
                audio: Some(info),
                gltf: None,
                rig_bones: 0,
                animations: Vec::new(),
                morph_targets: 0,
                model_dims: [0.0, 0.0, 0.0],
            })
        }
        _ => Err(fail(
            "UNSUPPORTED_ASSET_FORMAT",
            "این نوع دارایی در این مرحله پشتیبانی نمی‌شه.",
            "This asset kind is not supported in this stage.",
        )),
    }
}

pub fn today_utc() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86400) as i64;
    // Civil-from-days algorithm (Howard Hinnant), UTC.
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{year:04}-{m:02}-{d:02}")
}

pub fn build_provenance_record(
    asset: &AssetRef,
    prepared: &PreparedAsset,
    ctx: &InstallContext,
    hash: String,
    thumbnail: String,
    component_files: Vec<String>,
) -> ProvenanceRecord {
    let attribution = match classify_licence(&ctx.licence) {
        LicenceVerdict::Cc0 => "none required (CC0 1.0 Universal)".to_string(),
        LicenceVerdict::Attribution | LicenceVerdict::UserSupplied => {
            format!("{} — {} ({})", ctx.original_name, ctx.author, ctx.licence)
        }
        LicenceVerdict::Blocked => "blocked".to_string(),
    };
    ProvenanceRecord {
        asset_id: asset.id.clone(),
        display_name: ctx.original_name.clone(),
        kind: match prepared.kind {
            AssetKind::Model => "model",
            AssetKind::Texture => "texture",
            AssetKind::Material => "material",
            AssetKind::Audio => "audio",
            AssetKind::Rig => "rig",
            AssetKind::Animation => "animation",
            AssetKind::Font => "font",
        }
        .into(),
        source: ctx.source.clone(),
        source_url: ctx.source_url.clone(),
        author: ctx.author.clone(),
        licence: ctx.licence.clone(),
        licence_url: ctx.licence_url.clone(),
        licence_evidence: ctx.licence_evidence.clone(),
        retrieved_at: if ctx.retrieved_at.is_empty() {
            today_utc()
        } else {
            ctx.retrieved_at.clone()
        },
        sha256: hash,
        format: prepared.format.clone(),
        original_name: ctx.original_name.clone(),
        size_bytes: prepared.original_size,
        optimized_bytes: prepared.optimized_size,
        triangles: prepared.triangles,
        texture_width: prepared.texture.as_ref().map(|t| t.width).unwrap_or(0),
        texture_height: prepared.texture.as_ref().map(|t| t.height).unwrap_or(0),
        texture_colour_space: prepared
            .texture
            .as_ref()
            .map(|t| t.colour_space.clone())
            .unwrap_or_default(),
        texture_format: prepared
            .texture
            .as_ref()
            .map(|t| t.format.clone())
            .unwrap_or_default(),
        texture_maps: Vec::new(),
        audio_duration_secs: prepared
            .audio
            .as_ref()
            .map(|a| a.duration_secs)
            .unwrap_or(0.0),
        audio_sample_rate: prepared.audio.as_ref().map(|a| a.sample_rate).unwrap_or(0),
        rig_bones: prepared.rig_bones,
        weights_normalized: prepared
            .gltf
            .as_ref()
            .map(|g| g.weights_normalized)
            .unwrap_or(true),
        weighted_vertices: prepared
            .gltf
            .as_ref()
            .map(|g| g.weighted_vertices)
            .unwrap_or(0),
        model_dimensions: prepared.model_dims,
        model_unit_guess: prepared
            .gltf
            .as_ref()
            .map(|g| g.unit_guess.clone())
            .unwrap_or_default(),
        animations: prepared.animations.clone(),
        morph_targets: prepared.morph_targets,
        thumbnail,
        optimized_variants: prepared.variants.clone(),
        component_files,
        warnings_fa: prepared
            .warnings
            .iter()
            .map(|w| w.message_fa.clone())
            .collect(),
        warnings_en: prepared
            .warnings
            .iter()
            .map(|w| w.message_en.clone())
            .collect(),
        attribution,
        verification: "verified".into(),
    }
}

#[derive(Debug, Clone)]
pub struct StoredAsset {
    pub asset: AssetRef,
    pub record: ProvenanceRecord,
    /// Files written by this call (safe to clean up if the Command Bus rejects).
    pub created_files: Vec<String>,
}

fn remove_if_created(path: &Path) {
    let _ = std::fs::remove_file(path);
}

pub fn cleanup_created(project_dir: &Path, created: &[String]) {
    for rel in created {
        if rel.contains("..") || rel.starts_with('/') {
            continue;
        }
        remove_if_created(&project_dir.join(rel));
    }
}

/// Store a prepared asset in the content-addressed project store, generate
/// its thumbnail, and return the AssetRef + full provenance record ready for
/// a Command Bus `installAsset` transaction.
pub fn store_prepared(
    project_dir: &Path,
    prepared: &PreparedAsset,
    ctx: &InstallContext,
) -> Result<StoredAsset, AssetError> {
    let licence_verdict = classify_licence(&ctx.licence);
    if licence_verdict == LicenceVerdict::Blocked {
        return Err(AssetError::new(
            "LICENCE_BLOCKED",
            format!(
                "مجوز «{}» تأییدشده یا مجاز نیست؛ نصب مسدود شد.",
                ctx.original_name
            ),
            format!(
                "The licence of \"{}\" is not verified or allowed; install blocked.",
                ctx.original_name
            ),
            "از دارایی CC0 با منبع و مجوز مشخص استفاده کن.",
            "Use a CC0 asset with a recorded source and licence.",
        ));
    }
    if ctx.source_url.trim().is_empty()
        || ctx.author.trim().is_empty()
        || ctx.licence.trim().is_empty()
    {
        return Err(AssetError::new(
            "PROVENANCE_INCOMPLETE",
            "منبع، سازنده یا مجوز ثبت نشده؛ بدون این‌ها دارایی نصب نمی‌شه.",
            "Source, author or licence is missing; an asset cannot be installed without them.",
            "فایل خودت رو import کن یا از فهرست CC0 انتخاب کن.",
            "Import your own file or pick from the CC0 registry.",
        ));
    }
    let ext = store::extension_for_filename(&ctx.original_name);
    let (hash, rel_path, created_final) =
        write_content_addressed(project_dir, &prepared.final_bytes, &ext)?;
    let mut created_files = Vec::new();
    if created_final {
        created_files.push(rel_path.clone());
    }
    let mut component_files = Vec::new();
    if prepared.final_bytes != prepared.original_bytes && !prepared.variants.is_empty() {
        let (orig_hash, orig_rel, created_orig) =
            write_content_addressed(project_dir, &prepared.original_bytes, &ext)?;
        if orig_rel != rel_path {
            if created_orig {
                created_files.push(orig_rel.clone());
            }
            component_files.push(orig_rel);
        }
        let _ = orig_hash;
    }
    let thumb_png = thumbnail::generate_thumbnail(
        match prepared.kind {
            AssetKind::Model => "model",
            AssetKind::Texture => "texture",
            AssetKind::Material => "material",
            AssetKind::Audio => "audio",
            _ => "model",
        },
        &prepared.format,
        &prepared.final_bytes,
        &hash,
        prepared.model_dims,
    );
    let mut thumb_created = false;
    let thumbnail =
        write_thumbnail(project_dir, &hash, &thumb_png, &mut thumb_created).unwrap_or_default();
    if thumb_created {
        created_files.push(thumbnail.clone());
    }
    let asset_id = format!("asset-{}", &hash[..12]);
    let asset = AssetRef {
        id: asset_id.clone(),
        hash: hash.clone(),
        kind: prepared.kind,
        path: rel_path,
        source_url: ctx.source_url.clone(),
        licence: ctx.licence.clone(),
        licence_url: ctx.licence_url.clone(),
        author: ctx.author.clone(),
        retrieved_at: if ctx.retrieved_at.is_empty() {
            today_utc()
        } else {
            ctx.retrieved_at.clone()
        },
        original_name: ctx.original_name.clone(),
        optimized_variants: prepared.variants.clone(),
    };
    let mut record =
        build_provenance_record(&asset, prepared, ctx, hash, thumbnail, component_files);
    // For a multi-map material bundle, the caller may attach map names after.
    if let Some(kind_hint) = &ctx.kind_hint {
        if kind_hint == "material" && record.kind == "material" {
            // texture format already recorded; maps are filled by registry install.
        }
    }
    if prepared
        .warnings
        .iter()
        .any(|w| w.code == "SCALE_CM_SUSPECTED")
    {
        record
            .warnings_en
            .push("scale check: model appears to be in centimetres".into());
    }
    Ok(StoredAsset {
        asset,
        record,
        created_files,
    })
}

/// Build a deterministic bundle of file names for a registry material set.
pub fn material_map_tags(files: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in files {
        let lower = f.to_ascii_lowercase();
        let tag =
            if lower.contains("color") || lower.contains("diffuse") || lower.contains("albedo") {
                "albedo (sRGB)"
            } else if lower.contains("normal") {
                "normal (linear)"
            } else if lower.contains("rough") {
                "roughness (linear)"
            } else if lower.contains("metal") {
                "metalness (linear)"
            } else if lower.contains("ambient") || lower.contains("occlusion") {
                "occlusion (linear)"
            } else if lower.contains("height") || lower.contains("displace") {
                "height (linear)"
            } else {
                "map"
            };
        out.push(format!("{}: {tag}", f));
    }
    out.sort();
    out
}

/// Helper used by tests/evidence: total number of assets by kind.
pub fn count_by_kind(project: &ir::types::Project) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for a in &project.assets {
        let key = match a.kind {
            AssetKind::Model => "model",
            AssetKind::Texture => "texture",
            AssetKind::Material => "material",
            AssetKind::Rig => "rig",
            AssetKind::Animation => "animation",
            AssetKind::Audio => "audio",
            AssetKind::Font => "font",
        }
        .to_string();
        *out.entry(key).or_insert(0) += 1;
    }
    out
}
