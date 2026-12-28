use crate::error::AssetError;
use crate::store::ProvenanceRecord;
use ir::licence::{classify_licence, LicenceVerdict};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;

pub const BUNDLED_SNAPSHOT: &str = include_str!("../fixtures/registry_snapshot.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegistryAsset {
    pub id: String,
    pub source: String,
    #[serde(default)]
    pub source_name: String,
    pub name: String,
    pub kind: String,
    pub source_url: String,
    pub author: String,
    pub licence: String,
    #[serde(default)]
    pub licence_url: String,
    #[serde(default)]
    pub licence_evidence: String,
    #[serde(default)]
    pub thumbnail_url: String,
    #[serde(default)]
    pub download_url: String,
    #[serde(default)]
    pub download_format: String,
    #[serde(default)]
    pub download_size: u64,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub resolution: String,
    #[serde(default)]
    pub polycount: Option<u64>,
    #[serde(default = "default_true")]
    pub downloadable: bool,
    #[serde(default)]
    pub map_type: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegistrySnapshot {
    pub verified_at: String,
    #[serde(default)]
    pub note: String,
    pub items: Vec<RegistryAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegistrySource {
    pub id: String,
    pub name: String,
    pub homepage: String,
    pub licence: String,
    pub licence_url: String,
    pub posture: String,
}

pub fn sources() -> Vec<RegistrySource> {
    vec![
        RegistrySource {
            id: "polyhaven".into(),
            name: "Poly Haven".into(),
            homepage: "https://polyhaven.com".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            posture: "CC0 textures collected from the public Poly Haven API; per-asset CC0 evidence recorded.".into(),
        },
        RegistrySource {
            id: "ambientcg".into(),
            name: "ambientCG".into(),
            homepage: "https://ambientcg.com".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            posture: "CC0 PBR material sets; 1K PNG bundles with per-asset CC0 evidence recorded.".into(),
        },
        RegistrySource {
            id: "kenney".into(),
            name: "Kenney".into(),
            homepage: "https://kenney.nl/assets".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            posture: "Approved CC0 source; the site blocks automated fetches (403 on 2026-12-26), so slice downloads are browse-and-link only.".into(),
        },
    ]
}

pub fn bundled_snapshot() -> Result<RegistrySnapshot, AssetError> {
    serde_json::from_str(BUNDLED_SNAPSHOT).map_err(|e| {
        AssetError::new(
            "REGISTRY_FIXTURE_CORRUPT",
            format!("دادهٔ فهرست CC0 داخلی خرابه: {e}"),
            format!("The bundled CC0 registry snapshot is corrupt: {e}"),
            "برنامه رو دوباره نصب کن.",
            "Reinstall the application.",
        )
    })
}

#[derive(Debug, Clone)]
pub struct RegistryClient {
    cache_dir: PathBuf,
}

impl RegistryClient {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
        }
    }

    pub fn registry_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("registry")
    }

    fn all_assets(&self) -> Vec<RegistryAsset> {
        let mut merged: BTreeMap<String, RegistryAsset> = BTreeMap::new();
        if let Ok(snap) = bundled_snapshot() {
            for item in snap.items {
                merged.insert(item.id.clone(), item);
            }
        }
        if let Ok(entries) = fs::read_dir(self.registry_cache_dir()) {
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
                .collect();
            files.sort();
            for file in files {
                if let Ok(raw) = fs::read_to_string(&file) {
                    if let Ok(snap) = serde_json::from_str::<RegistrySnapshot>(&raw) {
                        for item in snap.items {
                            merged.insert(item.id.clone(), item);
                        }
                    } else if let Ok(items) = serde_json::from_str::<Vec<RegistryAsset>>(&raw) {
                        for item in items {
                            merged.insert(item.id.clone(), item);
                        }
                    }
                }
            }
        }
        merged.into_values().collect()
    }

    pub fn search(
        &self,
        query: &str,
        source: Option<&str>,
        kind: Option<&str>,
    ) -> Vec<RegistryAsset> {
        let tokens: Vec<String> = query
            .to_ascii_lowercase()
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| t.to_string())
            .collect();
        let mut out: Vec<RegistryAsset> = self
            .all_assets()
            .into_iter()
            .filter(|a| {
                source
                    .map(|s| s.is_empty() || s == "all" || a.source == s)
                    .unwrap_or(true)
            })
            .filter(|a| {
                kind.map(|k| k.is_empty() || k == "all" || a.kind == k)
                    .unwrap_or(true)
            })
            .filter(|a| {
                if tokens.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {} {}",
                    a.name,
                    a.source_name,
                    a.kind,
                    a.description,
                    a.tags.join(" ")
                )
                .to_ascii_lowercase();
                tokens.iter().all(|t| hay.contains(t))
            })
            .collect();
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then(a.id.cmp(&b.id))
        });
        out
    }

    pub fn find(&self, id: &str) -> Option<RegistryAsset> {
        self.all_assets().into_iter().find(|a| a.id == id)
    }

    /// Cache a refreshed snapshot file in the registry cache directory.
    pub fn cache_snapshot(&self, snapshot: &RegistrySnapshot) -> Result<PathBuf, AssetError> {
        let dir = self.registry_cache_dir();
        fs::create_dir_all(&dir).map_err(|e| {
            AssetError::new(
                "REGISTRY_CACHE_FAILED",
                format!("ساخت پوشهٔ کش فهرست ممکن نشد: {e}"),
                format!("Could not create the registry cache folder: {e}"),
                "دسترسی پوشهٔ دادهٔ برنامه رو چک کن.",
                "Check the app data folder permissions.",
            )
        })?;
        let path = dir.join("snapshot.json");
        let body = serde_json::to_string_pretty(snapshot).unwrap_or_else(|_| "{}".into());
        fs::write(&path, format!("{body}\n")).map_err(|e| {
            AssetError::new(
                "REGISTRY_CACHE_FAILED",
                format!("نوشتن کش فهرست ممکن نشد: {e}"),
                format!("Could not write the registry cache: {e}"),
                "فضای دیسک رو چک کن.",
                "Check disk space.",
            )
        })?;
        Ok(path)
    }
}

pub fn allowed_download_host(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "dl.polyhaven.org"
            | "cdn.polyhaven.com"
            | "ambientcg.com"
            | "acg-media.struffelproductions.com"
    )
}

pub fn url_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split('/').next()?;
    if host.is_empty() || host.contains('@') || host.contains(':') {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

pub fn validate_download_url(url: &str) -> Result<(), AssetError> {
    if !url.starts_with("https://") {
        return Err(AssetError::new(
            "REGISTRY_URL_NOT_HTTPS",
            "دانلود فقط از نشانی HTTPS مجاز انجام می‌شه.",
            "Downloads are only allowed from HTTPS URLs.",
            "از منبع رسمی CC0 داخل فهرست استفاده کن.",
            "Use an approved CC0 source from the registry.",
        ));
    }
    let Some(host) = url_host(url) else {
        return Err(AssetError::new(
            "REGISTRY_URL_INVALID",
            "نشانی دانلود معتبر نیست.",
            "The download URL is invalid.",
            "از منبع رسمی CC0 داخل فهرست استفاده کن.",
            "Use an approved CC0 source from the registry.",
        ));
    };
    if !allowed_download_host(&host) {
        return Err(AssetError::new(
            "REGISTRY_HOST_BLOCKED",
            format!("دامنهٔ «{host}» در فهرست منابع مجاز CC0 نیست."),
            format!("Host \"{host}\" is not on the approved CC0 allow-list."),
            "فقط Poly Haven و ambientCG از این فهرست مجازن.",
            "Only Poly Haven and ambientCG are allowed from this registry.",
        ));
    }
    Ok(())
}

pub fn validate_registry_asset(asset: &RegistryAsset) -> Result<(), AssetError> {
    if matches!(classify_licence(&asset.licence), LicenceVerdict::Blocked) {
        return Err(AssetError::new(
            "REGISTRY_LICENCE_BLOCKED",
            format!("مجوز «{}» تأییدشده نیست؛ نصب مسدود شد.", asset.name),
            format!(
                "The licence of \"{}\" is not verified; install blocked.",
                asset.name
            ),
            "از یک دارایی CC0 تأییدشده استفاده کن.",
            "Pick a CC0 asset with verified provenance.",
        ));
    }
    if asset.source_url.trim().is_empty() || asset.author.trim().is_empty() {
        return Err(AssetError::new(
            "REGISTRY_PROVENANCE_INCOMPLETE",
            "منبع یا سازندهٔ این دارایی ثبت نشده؛ نصب مسدود شد.",
            "This asset has no recorded source or author; install blocked.",
            "از یک دارایی CC0 تأییدشده استفاده کن.",
            "Pick a CC0 asset with verified provenance.",
        ));
    }
    if !asset.downloadable {
        return Err(AssetError::new(
            "REGISTRY_BROWSE_ONLY",
            "این دارایی فقط قابل مشاهده‌ست و دانلود مستقیم نداره.",
            "This asset is browse-only and has no direct download.",
            "از دارایی‌های قابل نصب فهرست استفاده کن یا فایلش رو خودت import کن.",
            "Pick an installable registry item or import the file yourself.",
        ));
    }
    if asset.download_size > MAX_DOWNLOAD_BYTES {
        return Err(AssetError::new(
            "REGISTRY_SIZE_CAP",
            format!(
                "حجم «{}» ({} مگابایت) از سقف ۲۰۰ مگابایتی بیشتره.",
                asset.name,
                asset.download_size / (1024 * 1024)
            ),
            format!(
                "\"{}\" is {} MB, over the 200 MB download cap.",
                asset.name,
                asset.download_size / (1024 * 1024)
            ),
            "نسخهٔ کم‌حجم‌تر (۱K) رو انتخاب کن.",
            "Choose a smaller 1K variant.",
        ));
    }
    validate_download_url(&asset.download_url)?;
    Ok(())
}

fn run_curl(url: &str, max_bytes: u64) -> Result<Vec<u8>, AssetError> {
    let output = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "90",
            "--max-redirs",
            "3",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            &max_bytes.to_string(),
            "-A",
            "Triadia/0.1 (CC0 asset fetch)",
            url,
        ])
        .output()
        .map_err(|e| {
            AssetError::new(
                "DOWNLOAD_TOOL_MISSING",
                format!("ابزار دانلود (curl) در دسترس نیست: {e}"),
                format!("The download helper (curl) is not available: {e}"),
                "curl رو نصب کن یا فایل دارایی رو دستی import کن.",
                "Install curl or import the asset file manually.",
            )
        })?;
    if !output.status.success() {
        return Err(AssetError::new(
            "DOWNLOAD_FAILED",
            "دانلود از منبع CC0 انجام نشد؛ منبع در دسترس نیست یا تغییر کرده.",
            "The CC0 download did not complete; the source is unreachable or changed.",
            "اتصال اینترنت رو چک کن یا بعداً دوباره امتحان کن.",
            "Check the connection or try again later.",
        ));
    }
    if output.stdout.len() as u64 > max_bytes {
        return Err(AssetError::new(
            "DOWNLOAD_TOO_LARGE",
            "فایل دانلودشده از سقف حجم بیشتره و رد شد.",
            "The downloaded file exceeded the size cap and was rejected.",
            "نسخهٔ کم‌حجم‌تر رو انتخاب کن.",
            "Choose a smaller variant.",
        ));
    }
    Ok(output.stdout)
}

/// Download an allowlisted registry file into memory with size cap and HTTPS
/// host validation. Used for installation and cached thumbnails.
pub fn download_bytes(url: &str, max_bytes: u64) -> Result<Vec<u8>, AssetError> {
    validate_download_url(url)?;
    run_curl(url, max_bytes.min(MAX_DOWNLOAD_BYTES))
}

pub fn thumbnail_cache_path(cache_dir: &Path, asset_id: &str) -> PathBuf {
    let safe: String = asset_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    cache_dir
        .join("registry_thumbs")
        .join(format!("{safe}.img"))
}

/// Return cached thumbnail bytes for a registry item, downloading it once if
/// online. Offline with no cached thumbnail returns None (never fails install).
pub fn cached_thumbnail(client: &RegistryClient, asset_id: &str) -> Option<(Vec<u8>, String)> {
    let item = client.find(asset_id)?;
    let path = thumbnail_cache_path(&client.cache_dir, asset_id);
    if let Ok(bytes) = fs::read(&path) {
        let mime = guess_image_mime(&bytes).unwrap_or("image/png");
        return Some((bytes, mime.to_string()));
    }
    if item.thumbnail_url.is_empty() {
        return None;
    }
    let bytes = download_bytes(&item.thumbnail_url, 4 * 1024 * 1024).ok()?;
    let mime = guess_image_mime(&bytes)?;
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(&path, &bytes);
    Some((bytes, mime.to_string()))
}

pub fn guess_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"RIFF") && bytes.len() >= 12 && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub fn pick_primary_zip_map(files: &[(String, Vec<u8>)]) -> Option<(&str, &[u8], Vec<String>)> {
    let mut pngs: Vec<&(String, Vec<u8>)> = files
        .iter()
        .filter(|(name, data)| name.to_ascii_lowercase().ends_with(".png") && !data.is_empty())
        .collect();
    if pngs.is_empty() {
        return None;
    }
    let score = |name: &str| -> u8 {
        let n = name.to_ascii_lowercase();
        if n.contains("color") || n.contains("diffuse") || n.contains("albedo") {
            0
        } else if n.contains("normal") {
            1
        } else if n.contains("rough") {
            2
        } else {
            3
        }
    };
    pngs.sort_by(|a, b| score(&a.0).cmp(&score(&b.0)).then(a.0.cmp(&b.0)));
    let names = files.iter().map(|(n, _)| n.clone()).collect();
    let primary = pngs[0];
    Some((primary.0.as_str(), primary.1.as_slice(), names))
}

pub fn build_attribution(asset: &RegistryAsset) -> String {
    match classify_licence(&asset.licence) {
        LicenceVerdict::Cc0 => "none required (CC0 1.0 Universal)".into(),
        _ => format!("{} — {} ({})", asset.name, asset.author, asset.licence),
    }
}

pub fn record_from_registry(asset: &RegistryAsset, thumbnail: String) -> ProvenanceRecord {
    ProvenanceRecord {
        asset_id: String::new(),
        display_name: asset.name.clone(),
        kind: asset.kind.clone(),
        source: asset.source_name.clone(),
        source_url: asset.source_url.clone(),
        author: asset.author.clone(),
        licence: asset.licence.clone(),
        licence_url: asset.licence_url.clone(),
        licence_evidence: asset.licence_evidence.clone(),
        retrieved_at: String::new(),
        sha256: String::new(),
        format: asset.download_format.clone(),
        original_name: asset.name.clone(),
        size_bytes: asset.download_size,
        optimized_bytes: asset.download_size,
        triangles: asset.polycount.unwrap_or(0),
        texture_width: 0,
        texture_height: 0,
        texture_colour_space: String::new(),
        texture_format: String::new(),
        texture_maps: Vec::new(),
        audio_duration_secs: 0.0,
        audio_sample_rate: 0,
        rig_bones: 0,
        weights_normalized: true,
        weighted_vertices: 0,
        model_dimensions: [0.0, 0.0, 0.0],
        model_unit_guess: String::new(),
        animations: Vec::new(),
        morph_targets: 0,
        thumbnail,
        optimized_variants: Vec::new(),
        component_files: Vec::new(),
        warnings_fa: Vec::new(),
        warnings_en: Vec::new(),
        attribution: build_attribution(asset),
        verification: "verified".into(),
    }
}
