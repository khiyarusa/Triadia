use crate::error::AssetError;
use crate::store::ProvenanceRecord;
use ir::licence::{classify_licence, LicenceVerdict};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegistryQuery {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub licence: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
}

/// Persian search synonyms for common asset words so beginners can search in
/// their own language against an English catalogue.
pub fn persian_synonyms(token: &str) -> &'static [&'static str] {
    match token {
        "سنگ" | "سنگی" => &["stone", "rock", "concrete", "marble"],
        "چوب" | "چوبی" => &["wood", "wooden", "plank", "planks", "timber"],
        "آجر" | "آجری" => &["brick"],
        "فلز" | "فلزی" => &["metal", "steel", "iron"],
        "کاشی" | "سرامیک" => &["tile", "tiles", "ceramic"],
        "پارچه" | "پارچه‌ای" => &["fabric", "cloth"],
        "چمن" | "علف" => &["grass"],
        "شن" | "ماسه" => &["sand"],
        "خاک" => &["ground", "soil", "dirt"],
        "دیوار" => &["wall", "brick"],
        "سقف" | "بام" => &["roof"],
        "صندلی" | "مبل" => &["chair", "armchair", "sofa", "couch", "seating"],
        "میز" => &["table"],
        "بشکه" => &["barrel"],
        "بوته" | "گیاه" => &["shrub", "plant", "bush", "grass"],
        "جعبه" | "صندوق" => &["box", "crate", "cheese"],
        "سکه" => &["coin"],
        "زنگ" | "ناقوس" => &["bell"],
        "صدا" | "افکت" => &["sound", "audio", "fx"],
        "مدل" => &["model", "gltf"],
        "بافت" => &["texture"],
        "متریال" | "ماده" => &["material"],
        "واقع‌گرا" => &["realistic"],
        "کارتونی" | "سبک" => &["stylized", "low", "poly"],
        _ => &[],
    }
}

pub fn style_of(asset: &RegistryAsset) -> &str {
    if !asset.style.trim().is_empty() {
        return asset.style.as_str();
    }
    let hay = asset.tags.join(" ").to_ascii_lowercase();
    if hay.contains("stylized") || hay.contains("low poly") || hay.contains("low-poly") {
        "stylized"
    } else {
        "realistic"
    }
}

/// Obligations shown before install; unknown licences are blocked upstream.
pub fn obligations_for(asset: &RegistryAsset) -> (String, String) {
    match classify_licence(&asset.licence) {
        LicenceVerdict::Cc0 => (
            "مجوز CC0 هست؛ اعتباردهی لازم نیست ولی منبع و سازنده ثبت می‌شه.".into(),
            "CC0 licence: no credit is required, but source and author are recorded.".into(),
        ),
        LicenceVerdict::Attribution => (
            format!(
                "این دارایی مجوز «{}» داره: باید در بازی و گزارش مجوزها به «{}» اعتبار بدهی.",
                asset.licence, asset.author
            ),
            format!(
                "This asset is under \"{}\": you must credit \"{}\" in the game and licence report.",
                asset.licence, asset.author
            ),
        ),
        LicenceVerdict::UserSupplied => (
            "فایل کاربر وارد کرده و حق استفاده‌اش را تأیید کرده؛ مسئولیت با کاربره.".into(),
            "User supplied the file and asserted rights; responsibility stays with the user.".into(),
        ),
        LicenceVerdict::Blocked => (
            "مجوز نامشخص یا محدودکننده‌ست؛ نصب مسدود می‌شه.".into(),
            "The licence is unknown or restrictive; install is blocked.".into(),
        ),
    }
}

pub const BUNDLED_SNAPSHOT: &str = include_str!("../fixtures/registry_snapshot.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RegistryInclude {
    pub path: String,
    pub url: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
}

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
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub include_files: Vec<RegistryInclude>,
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
    #[serde(default)]
    pub obligations_fa: String,
    #[serde(default)]
    pub obligations_en: String,
    #[serde(default)]
    pub non_cc0: bool,
    #[serde(default)]
    pub browse_only: bool,
}

pub fn sources() -> Vec<RegistrySource> {
    vec![
        RegistrySource {
            id: "polyhaven".into(),
            name: "Poly Haven".into(),
            homepage: "https://polyhaven.com".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            posture: "CC0 textures and glTF models collected from the public Poly Haven API; per-asset CC0 evidence and SHA-256 recorded.".into(),
            obligations_fa: "نیازی به اعتباردهی نیست؛ منبع و سازنده ثبت می‌شه.".into(),
            obligations_en: "No credit required; source and author are recorded.".into(),
            non_cc0: false,
            browse_only: false,
        },
        RegistrySource {
            id: "ambientcg".into(),
            name: "ambientCG".into(),
            homepage: "https://ambientcg.com".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            posture: "CC0 PBR material sets; 1K PNG bundles with per-asset CC0 evidence recorded.".into(),
            obligations_fa: "نیازی به اعتباردهی نیست؛ منبع و سازنده ثبت می‌شه.".into(),
            obligations_en: "No credit required; source and author are recorded.".into(),
            non_cc0: false,
            browse_only: false,
        },
        RegistrySource {
            id: "opengameart".into(),
            name: "OpenGameArt".into(),
            homepage: "https://opengameart.org".into(),
            licence: "Per asset: CC0 preferred, CC BY allowed with credit".into(),
            licence_url: "https://opengameart.org".into(),
            posture: "Only items whose own page states CC0 or CC BY are listed; each item carries its licence and evidence link.".into(),
            obligations_fa: "آیتم‌های CC BY نیاز به درج نام سازنده دارن؛ آیتم‌های CC0 بدون اعتباردهی‌ان.".into(),
            obligations_en: "CC BY items require crediting the author; CC0 items need no credit.".into(),
            non_cc0: true,
            browse_only: false,
        },
        RegistrySource {
            id: "kenney".into(),
            name: "Kenney".into(),
            homepage: "https://kenney.nl/assets".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            posture: "Approved CC0 source, browse-and-link only: automated site fetches returned 403, so no Kenney files are downloaded by the app.".into(),
            obligations_fa: "بدون نیاز به اعتباردهی؛ دانلود مستقیم داخل برنامه فعال نیست.".into(),
            obligations_en: "No credit required; in-app direct download is not enabled.".into(),
            non_cc0: false,
            browse_only: true,
        },
        RegistrySource {
            id: "quaternius".into(),
            name: "Quaternius".into(),
            homepage: "https://quaternius.com".into(),
            licence: "Per-pack licence (read each pack)".into(),
            licence_url: "https://quaternius.com".into(),
            posture: "Per-pack licence must be read for the exact pack; not enabled for automatic download.".into(),
            obligations_fa: "مجوز هر بسته جداست و باید قبل از استفاده خونده بشه؛ دانلود خودکار غیرفعاله.".into(),
            obligations_en: "Each pack has its own licence which must be read before use; automatic download is disabled.".into(),
            non_cc0: true,
            browse_only: true,
        },
        RegistrySource {
            id: "sketchfab".into(),
            name: "Sketchfab".into(),
            homepage: "https://sketchfab.com".into(),
            licence: "CC0 filter + per-model check".into(),
            licence_url: "https://sketchfab.com/features/download".into(),
            posture: "Browse-and-link only; account and download terms apply, no automatic download.".into(),
            obligations_fa: "فقط برای دیدن و باز کردن لینک؛ دانلود خودکار غیرفعاله و شرایط حساب کاربری لازمه.".into(),
            obligations_en: "Browse and link only; automatic download is disabled and account terms apply.".into(),
            non_cc0: true,
            browse_only: true,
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
        self.search_filtered(&RegistryQuery {
            query: query.to_string(),
            source: source.map(|s| s.to_string()),
            kind: kind.map(|k| k.to_string()),
            ..Default::default()
        })
    }

    pub fn search_filtered(&self, query: &RegistryQuery) -> Vec<RegistryAsset> {
        let raw_tokens: Vec<String> = query
            .query
            .to_lowercase()
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| t.trim_matches(['.', ',', '،', '?', '!']).to_string())
            .filter(|t| !t.is_empty())
            .collect();
        let token_groups: Vec<Vec<String>> = raw_tokens
            .iter()
            .map(|t| {
                let mut g = vec![t.clone()];
                for s in persian_synonyms(t) {
                    g.push(s.to_string());
                }
                g
            })
            .collect();
        let source = query
            .source
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "all");
        let kind = query
            .kind
            .as_deref()
            .filter(|k| !k.is_empty() && *k != "all");
        let style = query
            .style
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "all");
        let licence = query
            .licence
            .as_deref()
            .filter(|l| !l.is_empty() && *l != "all");
        let size = query
            .size
            .as_deref()
            .filter(|s| !s.is_empty() && *s != "all");
        let mut out: Vec<RegistryAsset> = self
            .all_assets()
            .into_iter()
            .filter(|a| source.map(|s| a.source == s).unwrap_or(true))
            .filter(|a| kind.map(|k| a.kind == k).unwrap_or(true))
            .filter(|a| style.map(|s| style_of(a) == s).unwrap_or(true))
            .filter(|a| {
                licence
                    .map(|l| match l {
                        "cc0" => classify_licence(&a.licence) == LicenceVerdict::Cc0,
                        "attribution" => {
                            classify_licence(&a.licence) == LicenceVerdict::Attribution
                        }
                        _ => true,
                    })
                    .unwrap_or(true)
            })
            .filter(|a| {
                size.map(|s| match s {
                    "small" => a.download_size <= 2 * 1024 * 1024,
                    "medium" => {
                        a.download_size > 2 * 1024 * 1024 && a.download_size <= 10 * 1024 * 1024
                    }
                    "large" => a.download_size > 10 * 1024 * 1024,
                    _ => true,
                })
                .unwrap_or(true)
            })
            .filter(|a| {
                if token_groups.is_empty() {
                    return true;
                }
                let hay = format!(
                    "{} {} {} {} {} {} {} {}",
                    a.name,
                    a.source_name,
                    a.kind,
                    a.style,
                    a.description,
                    a.author,
                    a.resolution,
                    a.tags.join(" ")
                )
                .to_lowercase();
                token_groups
                    .iter()
                    .all(|group| group.iter().any(|t| hay.contains(t.as_str())))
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
            | "opengameart.org"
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
    let total_size: u64 = asset
        .download_size
        .saturating_add(asset.include_files.iter().map(|f| f.size).sum::<u64>());
    if total_size > MAX_DOWNLOAD_BYTES {
        return Err(AssetError::new(
            "REGISTRY_SIZE_CAP",
            format!(
                "حجم «{}» ({} مگابایت) از سقف ۲۰۰ مگابایتی بیشتره.",
                asset.name,
                total_size / (1024 * 1024)
            ),
            format!(
                "\"{}\" is {} MB, over the 200 MB download cap.",
                asset.name,
                total_size / (1024 * 1024)
            ),
            "نسخهٔ کم‌حجم‌تر (۱K) رو انتخاب کن.",
            "Choose a smaller 1K variant.",
        ));
    }
    validate_download_url(&asset.download_url)?;
    if !asset.sha256.trim().is_empty() && !is_sha256_hex(&asset.sha256) {
        return Err(AssetError::new(
            "REGISTRY_HASH_INVALID",
            "هش ثبت‌شدهٔ این دارایی معتبر نیست.",
            "The recorded checksum for this asset is not valid.",
            "از دارایی دیگری در فهرست استفاده کن.",
            "Pick another asset from the registry.",
        ));
    }
    for inc in &asset.include_files {
        if inc.path.contains("..") || inc.path.starts_with('/') || inc.path.contains('\\') {
            return Err(AssetError::new(
                "REGISTRY_INCLUDE_PATH",
                "مسیر فایل همراه دارایی ناامنه است و رد شد.",
                "An included file path is unsafe and was rejected.",
                "از دارایی دیگری در فهرست استفاده کن.",
                "Pick another asset from the registry.",
            ));
        }
        validate_download_url(&inc.url)?;
        if !inc.sha256.trim().is_empty() && !is_sha256_hex(&inc.sha256) {
            return Err(AssetError::new(
                "REGISTRY_HASH_INVALID",
                "هش فایل همراه دارایی معتبر نیست.",
                "An included file checksum is not valid.",
                "از دارایی دیگری در فهرست استفاده کن.",
                "Pick another asset from the registry.",
            ));
        }
    }
    Ok(())
}

pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn verify_sha256(bytes: &[u8], expected: &str, name: &str) -> Result<(), AssetError> {
    let got = crate::store::sha256_hex(bytes);
    if got.eq_ignore_ascii_case(expected) {
        return Ok(());
    }
    Err(AssetError::new(
        "DOWNLOAD_HASH_MISMATCH",
        format!("فایل دانلودشدهٔ «{name}» با هش ثبت‌شده نمی‌خونه؛ فایل خراب رد و پاک شد."),
        format!("The downloaded file \"{name}\" does not match the recorded checksum; corrupted file rejected and cleaned."),
        "دوباره امتحان کن؛ اگر بازم خطا داد منبع تغییر کرده.",
        "Try again; if it fails again the source changed.",
    ))
}

/// Verify a downloaded file on disk; on mismatch the file is removed.
pub fn verify_file_sha256_and_cleanup(
    path: &Path,
    expected: &str,
    name: &str,
) -> Result<Vec<u8>, AssetError> {
    let bytes = fs::read(path).map_err(|e| {
        AssetError::new(
            "DOWNLOAD_READ_FAILED",
            format!("خواندن فایل دانلودشده ممکن نشد: {e}"),
            format!("Could not read the downloaded file: {e}"),
            "دوباره امتحان کن.",
            "Try again.",
        )
    })?;
    if !expected.trim().is_empty() {
        if let Err(err) = verify_sha256(&bytes, expected, name) {
            let _ = fs::remove_file(path);
            return Err(err);
        }
    }
    let _ = fs::remove_file(path);
    Ok(bytes)
}

/// Resumable HTTP download into a `.part` file using curl. Size capped; a
/// valid partial file is kept on network failure so a retry resumes.
pub fn download_resumable(
    url: &str,
    part_path: &Path,
    max_bytes: u64,
    expected_size: u64,
) -> Result<Vec<u8>, AssetError> {
    validate_download_url(url)?;
    let max_bytes = max_bytes.min(MAX_DOWNLOAD_BYTES);
    if let Some(parent) = part_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if expected_size > 0 {
        if let Ok(meta) = fs::metadata(part_path) {
            if meta.len() >= expected_size {
                return fs::read(part_path).map_err(|e| {
                    AssetError::new(
                        "DOWNLOAD_READ_FAILED",
                        format!("خواندن فایل ناقص ممکن نشد: {e}"),
                        format!("Could not read the partial download: {e}"),
                        "دوباره امتحان کن.",
                        "Try again.",
                    )
                });
            }
        }
    }
    let resume = part_path.metadata().map(|m| m.len() > 0).unwrap_or(false);
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-fsSL",
        "--max-time",
        "180",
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
    ]);
    if resume {
        cmd.arg("-C").arg("-");
    }
    cmd.arg("-o").arg(part_path).arg(url);
    let output = cmd.output().map_err(|e| {
        AssetError::new(
            "DOWNLOAD_TOOL_MISSING",
            format!("ابزار دانلود (curl) در دسترس نیست: {e}"),
            format!("The download helper (curl) is not available: {e}"),
            "curl رو نصب کن یا فایل دارایی رو دستی import کن.",
            "Install curl or import the asset file manually.",
        )
    })?;
    if !output.status.success() {
        if let Ok(meta) = fs::metadata(part_path) {
            if meta.len() > max_bytes {
                let _ = fs::remove_file(part_path);
                return Err(AssetError::new(
                    "DOWNLOAD_TOO_LARGE",
                    "فایل دانلودشده از سقف حجم بیشتره و رد شد.",
                    "The downloaded file exceeded the size cap and was rejected.",
                    "نسخهٔ کم‌حجم‌تر رو انتخاب کن.",
                    "Choose a smaller variant.",
                ));
            }
        }
        return Err(AssetError::new(
            "DOWNLOAD_FAILED",
            "دانلود از منبع CC0 انجام نشد؛ منبع در دسترس نیست یا تغییر کرده.",
            "The CC0 download did not complete; the source is unreachable or changed.",
            "اتصال اینترنت رو چک کن یا بعداً دوباره امتحان کن.",
            "Check the connection or try again later.",
        ));
    }
    let bytes = fs::read(part_path).map_err(|e| {
        AssetError::new(
            "DOWNLOAD_READ_FAILED",
            format!("خواندن فایل دانلودشده ممکن نشد: {e}"),
            format!("Could not read the downloaded file: {e}"),
            "دوباره امتحان کن.",
            "Try again.",
        )
    })?;
    if bytes.len() as u64 > max_bytes {
        let _ = fs::remove_file(part_path);
        return Err(AssetError::new(
            "DOWNLOAD_TOO_LARGE",
            "فایل دانلودشده از سقف حجم بیشتره و رد شد.",
            "The downloaded file exceeded the size cap and was rejected.",
            "نسخهٔ کم‌حجم‌تر رو انتخاب کن.",
            "Choose a smaller variant.",
        ));
    }
    Ok(bytes)
}

pub struct RegistryPayload {
    pub file_name: String,
    pub bytes: Vec<u8>,
    pub checksum_verified: bool,
    pub checked_files: usize,
    pub downloaded_bytes: u64,
}

fn safe_cache_segment(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn mime_for_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gltf") {
        "model/gltf+json"
    } else {
        "application/octet-stream"
    }
}

/// Embed relative buffer/image files into a single glTF JSON using data URIs,
/// so the standard import pipeline sees a self-contained file.
pub fn embed_gltf_bundle(
    gltf_bytes: &[u8],
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<u8>, AssetError> {
    use base64::Engine;
    let mut json: serde_json::Value = serde_json::from_slice(gltf_bytes).map_err(|e| {
        AssetError::new(
            "REGISTRY_GLTF_BROKEN",
            format!("فایل glTF دانلودشده معتبر نیست: {e}"),
            format!("The downloaded glTF is not valid JSON: {e}"),
            "از دارایی دیگری استفاده کن.",
            "Pick another asset.",
        )
    })?;
    let b64 = base64::engine::general_purpose::STANDARD;
    for key in ["buffers", "images"] {
        if let Some(arr) = json.get_mut(key).and_then(|v| v.as_array_mut()) {
            for item in arr.iter_mut() {
                let Some(uri) = item
                    .get("uri")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                else {
                    continue;
                };
                if uri.starts_with("data:") || uri.starts_with("https://") {
                    continue;
                }
                let Some(data) = files.get(&uri) else {
                    return Err(AssetError::new(
                        "REGISTRY_GLTF_MISSING_FILE",
                        format!("فایل همراه «{uri}» در بستهٔ دانلود پیدا نشد."),
                        format!("The bundled file \"{uri}\" is missing from the download."),
                        "منبع را دوباره بررسی کن یا دارایی دیگری انتخاب کن.",
                        "Recheck the source or pick another asset.",
                    ));
                };
                let encoded = format!("data:{};base64,{}", mime_for_path(&uri), b64.encode(data));
                item["uri"] = serde_json::Value::String(encoded);
            }
        }
    }
    serde_json::to_vec(&json).map_err(|e| {
        AssetError::new(
            "REGISTRY_GLTF_BROKEN",
            format!("ساخت glTF یکپارچه ممکن نشد: {e}"),
            format!("Could not build the self-contained glTF: {e}"),
            "از دارایی دیگری استفاده کن.",
            "Pick another asset.",
        )
    })
}

/// Download a registry asset with resumable `.part` files, checksum
/// verification, size caps and cleanup on corruption. glTF bundles are
/// assembled into one self-contained glTF document.
pub fn download_registry_payload(
    asset: &RegistryAsset,
    cache_dir: &Path,
    max_bytes: u64,
) -> Result<RegistryPayload, AssetError> {
    validate_registry_asset(asset)?;
    let dir = cache_dir
        .join("downloads")
        .join(safe_cache_segment(&asset.id));
    let mut downloaded_bytes = 0u64;
    let total_expected = asset
        .download_size
        .saturating_add(asset.include_files.iter().map(|f| f.size).sum::<u64>());
    if total_expected > max_bytes {
        return Err(AssetError::new(
            "DOWNLOAD_SIZE_CAP",
            "حجم این دارایی از سقف دانلود بیشتره.",
            "This asset is larger than the download cap.",
            "نسخهٔ کم‌حجم‌تر یا بافت کوچک‌تر انتخاب کن.",
            "Choose a smaller variant.",
        ));
    }
    let mut checksum_verified = false;
    let mut checked_files = 0usize;
    if asset.download_format == "gltf_bundle" {
        let main_part = dir.join("main.gltf.part");
        let main = download_resumable(
            &asset.download_url,
            &main_part,
            max_bytes,
            asset.download_size,
        )?;
        downloaded_bytes += main.len() as u64;
        if !asset.sha256.trim().is_empty() {
            if let Err(err) = verify_sha256(&main, &asset.sha256, &asset.name) {
                let _ = fs::remove_file(&main_part);
                let _ = fs::remove_dir_all(&dir);
                return Err(err);
            }
            checksum_verified = true;
        }
        let _ = fs::remove_file(&main_part);
        checked_files += 1;
        let mut files = BTreeMap::new();
        for inc in &asset.include_files {
            let part = dir.join(format!(
                "{}.part",
                safe_cache_segment(&inc.path.replace('/', "_"))
            ));
            let bytes = download_resumable(&inc.url, &part, max_bytes, inc.size)?;
            downloaded_bytes += bytes.len() as u64;
            if !inc.sha256.trim().is_empty() {
                if let Err(err) = verify_sha256(&bytes, &inc.sha256, &inc.path) {
                    let _ = fs::remove_file(&part);
                    let _ = fs::remove_dir_all(&dir);
                    return Err(err);
                }
                checksum_verified = true;
            }
            let _ = fs::remove_file(&part);
            checked_files += 1;
            files.insert(inc.path.clone(), bytes);
        }
        let embedded = embed_gltf_bundle(&main, &files)?;
        let _ = fs::remove_dir_all(&dir);
        let stem = asset.id.split(':').next_back().unwrap_or("model");
        return Ok(RegistryPayload {
            file_name: format!("{stem}.gltf"),
            bytes: embedded,
            checksum_verified,
            checked_files,
            downloaded_bytes,
        });
    }
    let filename = asset
        .download_url
        .rsplit('/')
        .next()
        .unwrap_or("asset")
        .split('?')
        .next()
        .unwrap_or("asset");
    let part = dir.join(format!("{}.part", safe_cache_segment(filename)));
    let bytes = download_resumable(&asset.download_url, &part, max_bytes, asset.download_size)?;
    downloaded_bytes += bytes.len() as u64;
    if !asset.sha256.trim().is_empty() {
        if let Err(err) = verify_file_sha256_and_cleanup(&part, &asset.sha256, &asset.name) {
            let _ = fs::remove_dir_all(&dir);
            return Err(err);
        }
        checksum_verified = true;
    } else {
        let _ = fs::remove_file(&part);
    }
    checked_files += 1;
    let _ = fs::remove_dir_all(&dir);
    Ok(RegistryPayload {
        file_name: filename.to_string(),
        bytes,
        checksum_verified,
        checked_files,
        downloaded_bytes,
    })
}

pub fn preview_cache_path(cache_dir: &Path, asset_id: &str) -> PathBuf {
    cache_dir
        .join("previews")
        .join(format!("{}.json", safe_cache_segment(asset_id)))
}

pub fn cache_preview_json(cache_dir: &Path, asset_id: &str, body: &str) {
    let path = preview_cache_path(cache_dir, asset_id);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, body);
}

pub fn read_cached_preview(cache_dir: &Path, asset_id: &str) -> Option<String> {
    fs::read_to_string(preview_cache_path(cache_dir, asset_id)).ok()
}

pub fn audio_preview_path(cache_dir: &Path, asset_id: &str, ext: &str) -> PathBuf {
    cache_dir
        .join("registry_audio")
        .join(format!("{}.{ext}", safe_cache_segment(asset_id)))
}

/// Cache an audio preview once (checksum verified when recorded) and serve
/// it from disk offline afterwards.
pub fn cached_audio_preview(
    client: &RegistryClient,
    asset_id: &str,
) -> Result<(Vec<u8>, String), AssetError> {
    let Some(asset) = client.find(asset_id) else {
        return Err(AssetError::new(
            "REGISTRY_ASSET_NOT_FOUND",
            "این دارایی در فهرست پیدا نشد.",
            "That asset was not found in the registry.",
            "از فهرست دوباره انتخاب کن.",
            "Pick the asset from the registry again.",
        ));
    };
    if asset.kind != "audio" {
        return Err(AssetError::new(
            "REGISTRY_NOT_AUDIO",
            "پیش‌نمایش صوتی فقط برای دارایی صوتیه.",
            "Audio preview is only available for audio assets.",
            "یک دارایی صوتی انتخاب کن.",
            "Pick an audio asset.",
        ));
    }
    let ext = asset
        .download_format
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let ext = if ext.is_empty() { "mp3".into() } else { ext };
    let path = audio_preview_path(&client.cache_dir, asset_id, &ext);
    if let Ok(bytes) = fs::read(&path) {
        let mime = if ext == "wav" {
            "audio/wav"
        } else {
            "audio/mpeg"
        };
        return Ok((bytes, mime.to_string()));
    }
    validate_registry_asset(&asset)?;
    let part = path.with_extension("part");
    let bytes = download_resumable(
        &asset.download_url,
        &part,
        10 * 1024 * 1024,
        asset.download_size,
    )?;
    if !asset.sha256.trim().is_empty() {
        if let Err(err) = verify_sha256(&bytes, &asset.sha256, &asset.name) {
            let _ = fs::remove_file(&part);
            return Err(err);
        }
    }
    let _ = fs::remove_file(&part);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&path, &bytes).map_err(|e| {
        AssetError::new(
            "PREVIEW_CACHE_FAILED",
            format!("ذخیرهٔ پیش‌نمایش صوتی ممکن نشد: {e}"),
            format!("Could not cache the audio preview: {e}"),
            "فضای دیسک را چک کن.",
            "Check disk space.",
        )
    })?;
    let mime = if ext == "wav" {
        "audio/wav"
    } else {
        "audio/mpeg"
    };
    Ok((bytes, mime.to_string()))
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
