use crate::error::AssetError;
use crate::store::ProvenanceRecord;
use ir::licence::{classify_licence, LicenceVerdict};
use ir::types::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PresetLimits {
    pub preset: String,
    pub max_scene_triangles: u64,
    pub max_asset_triangles: u64,
    pub max_texture_size: u32,
    pub max_asset_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetIssue {
    pub code: String,
    pub asset_id: String,
    pub message_fa: String,
    pub message_en: String,
}

pub fn preset_limits(preset: &str) -> PresetLimits {
    match preset.to_ascii_lowercase().as_str() {
        "weak" => PresetLimits {
            preset: "weak".into(),
            max_scene_triangles: 250_000,
            max_asset_triangles: 40_000,
            max_texture_size: 512,
            max_asset_bytes: 16 * 1024 * 1024,
        },
        "ultra" => PresetLimits {
            preset: "ultra".into(),
            max_scene_triangles: 2_500_000,
            max_asset_triangles: 500_000,
            max_texture_size: 2048,
            max_asset_bytes: 256 * 1024 * 1024,
        },
        _ => PresetLimits {
            preset: "balanced".into(),
            max_scene_triangles: 750_000,
            max_asset_triangles: 150_000,
            max_texture_size: 1024,
            max_asset_bytes: 64 * 1024 * 1024,
        },
    }
}

pub fn max_texture_for_preset(preset: &str) -> u32 {
    preset_limits(preset).max_texture_size
}

/// Check installed assets against the active preset: per-asset triangles,
/// texture size, file size and total scene triangles. Returns explicit
/// fa/en warnings with the asset named.
pub fn budget_issues(
    project: &Project,
    records: &BTreeMap<String, ProvenanceRecord>,
    preset: &str,
) -> Vec<BudgetIssue> {
    let limits = preset_limits(preset);
    let mut issues = Vec::new();
    let mut total_triangles = 0u64;
    for asset in &project.assets {
        let display_name = if asset.original_name.is_empty() {
            asset.id.as_str()
        } else {
            asset.original_name.as_str()
        };
        let Some(rec) = records.get(&asset.id) else {
            issues.push(BudgetIssue {
                code: "ASSET_RECORD_MISSING".into(),
                asset_id: asset.id.clone(),
                message_fa: format!("برای دارایی «{}» اطلاعات کامل منبع ثبت نشده.", display_name),
                message_en: format!(
                    "Asset \"{}\" has no complete provenance record.",
                    display_name
                ),
            });
            continue;
        };
        total_triangles += rec.triangles;
        if rec.triangles > limits.max_asset_triangles {
            issues.push(BudgetIssue {
                code: "ASSET_TRIANGLES_OVER".into(),
                asset_id: asset.id.clone(),
                message_fa: format!(
                    "مدل «{}» {} مثلث داره؛ سقف پیش‌نمایهٔ {} برای هر دارایی {} مثلثه.",
                    rec.display_name, rec.triangles, limits.preset, limits.max_asset_triangles
                ),
                message_en: format!(
                    "Model \"{}\" has {} triangles; the {} preset budget is {} per asset.",
                    rec.display_name, rec.triangles, limits.preset, limits.max_asset_triangles
                ),
            });
        }
        if rec.texture_width.max(rec.texture_height) > limits.max_texture_size {
            issues.push(BudgetIssue {
                code: "ASSET_TEXTURE_OVER".into(),
                asset_id: asset.id.clone(),
                message_fa: format!(
                    "بافت «{}» {}×{} هست؛ سقف پیش‌نمایهٔ {} حداکثر {} پیکسله. نسخهٔ کوچک‌شده بساز.",
                    rec.display_name,
                    rec.texture_width,
                    rec.texture_height,
                    limits.preset,
                    limits.max_texture_size
                ),
                message_en: format!(
                    "Texture \"{}\" is {}×{}; the {} preset caps textures at {} px. Create a smaller variant.",
                    rec.display_name,
                    rec.texture_width,
                    rec.texture_height,
                    limits.preset,
                    limits.max_texture_size
                ),
            });
        }
        if rec.size_bytes > limits.max_asset_bytes {
            issues.push(BudgetIssue {
                code: "ASSET_SIZE_OVER".into(),
                asset_id: asset.id.clone(),
                message_fa: format!(
                    "حجم «{}» {} بایته و از سقف {} پیش‌نمایهٔ {} بیشتره.",
                    rec.display_name, rec.size_bytes, limits.preset, limits.max_asset_bytes
                ),
                message_en: format!(
                    "\"{}\" is {} bytes, over the {} preset per-asset cap of {} bytes.",
                    rec.display_name, rec.size_bytes, limits.preset, limits.max_asset_bytes
                ),
            });
        }
    }
    if total_triangles > limits.max_scene_triangles {
        issues.push(BudgetIssue {
            code: "SCENE_TRIANGLES_OVER".into(),
            asset_id: String::new(),
            message_fa: format!(
                "مجموع مثلث‌های دارایی‌ها {} هست؛ سقف صحنه برای {} {} مثلثه.",
                total_triangles, limits.preset, limits.max_scene_triangles
            ),
            message_en: format!(
                "Assets total {} triangles; the {} scene budget is {} triangles.",
                total_triangles, limits.preset, limits.max_scene_triangles
            ),
        });
    }
    issues
}

/// Export gate: every asset must have a complete provenance record and an
/// allowed licence. Returns the first blocking error with fa/en guidance.
pub fn export_gate(
    project: &Project,
    records: &BTreeMap<String, ProvenanceRecord>,
) -> Result<(), AssetError> {
    for asset in &project.assets {
        let name = if asset.original_name.is_empty() {
            asset.id.clone()
        } else {
            asset.original_name.clone()
        };
        if matches!(classify_licence(&asset.licence), LicenceVerdict::Blocked) {
            return Err(AssetError::new(
                "EXPORT_LICENCE_BLOCKED",
                format!("دارایی «{name}» مجوز تأییدشده نداره و به خروجی نمی‌ره."),
                format!("Asset \"{name}\" has no verified licence and is blocked from export."),
                "مجوزش رو درست کن یا دارایی رو حذف کن.",
                "Fix its licence record or remove the asset.",
            ));
        }
        if asset.source_url.trim().is_empty() || asset.hash.trim().is_empty() {
            return Err(AssetError::new(
                "EXPORT_PROVENANCE_MISSING",
                format!("منبع یا هش دارایی «{name}» ناقصه؛ خروجی متوقف شد."),
                format!("Asset \"{name}\" is missing source or hash; export was stopped."),
                "دارایی رو دوباره وارد کن تا منبع و هش ثبت بشه.",
                "Re-import the asset so its source and hash are recorded.",
            ));
        }
        if !records.contains_key(&asset.id) {
            return Err(AssetError::new(
                "EXPORT_RECORD_MISSING",
                format!("اطلاعات کامل دارایی «{name}» در manifest نیست؛ خروجی متوقف شد."),
                format!(
                    "Asset \"{name}\" has no complete record in the manifest; export was stopped."
                ),
                "دارایی رو دوباره وارد کن تا گزارش کامل بشه.",
                "Re-import the asset so the record is complete.",
            ));
        }
    }
    Ok(())
}
