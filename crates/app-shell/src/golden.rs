//! Stage 50 golden screenshot suite gate: manifest hash verification,
//! perceptual diff with documented global/text/RTL tolerances, failure bundle
//! (side-by-side + diff heatmap + fa/en summary) and no-auto-bless policy.

use crate::parity::compare_pngs;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenFile {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenRegion {
    pub id: String,
    /// text | rtl | ui
    pub kind: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenScene {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub system: String,
    pub locales: Vec<String>,
    pub presets: Vec<String>,
    pub camera: Value,
    pub seed: u64,
    pub hour: f64,
    pub mean_limit_pct: f64,
    pub text_region_mean_limit_pct: f64,
    pub rtl_region_mean_limit_pct: f64,
    pub preview: GoldenFile,
    pub play: GoldenFile,
    pub export: GoldenFile,
    pub regions: Vec<GoldenRegion>,
    pub evidence_dir: String,
    pub notes_fa: String,
    pub notes_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenTolerance {
    pub pixel_threshold: f64,
    pub text_region_mean_limit_pct: f64,
    pub rtl_region_mean_limit_pct: f64,
    pub noise_floor_max_difference: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenManifest {
    pub version: u32,
    pub approved_by: String,
    pub note_fa: String,
    pub note_en: String,
    pub tolerance: GoldenTolerance,
    pub scenes: Vec<GoldenScene>,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenVerification {
    pub ok: bool,
    pub scenes: usize,
    pub total_bytes: u64,
    pub checked_files: usize,
    pub problems_fa: Vec<String>,
    pub problems_en: Vec<String>,
    pub coverage: Value,
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Verify manifest hashes, sizes, required scene coverage (materials,
/// water/weather, dialogue RTL, touch UI, agent scene, core slice; fa+en;
/// weak+ultra; three renderer columns) and total storage cap.
pub fn verify_golden_manifest(manifest_path: &Path, golden_dir: &Path) -> GoldenVerification {
    let mut problems_fa = Vec::new();
    let mut problems_en = Vec::new();
    let manifest: GoldenManifest = match std::fs::read_to_string(manifest_path)
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(m) => m,
        Err(e) => {
            return GoldenVerification {
                ok: false,
                scenes: 0,
                total_bytes: 0,
                checked_files: 0,
                problems_fa: vec![format!("مانیفست طلایی خونده نشد: {e}")],
                problems_en: vec![format!("Golden manifest could not be read: {e}")],
                coverage: Value::Null,
            };
        }
    };
    if manifest.version != 1 {
        problems_fa.push("نسخهٔ مانیفست طلایی پشتیبانی نمی‌شه.".into());
        problems_en.push("Golden manifest version is not supported.".into());
    }
    if manifest.approved_by.trim().is_empty() {
        problems_fa.push("مانیفست طلایی تأییدکننده نداره؛ به‌روزرسانی خودکار مجاز نیست.".into());
        problems_en.push("Golden manifest has no approver; auto-blessing is not allowed.".into());
    }
    let mut checked = 0usize;
    let mut total = 0u64;
    let mut has_fa = false;
    let mut has_en = false;
    let mut has_weak = false;
    let mut has_ultra = false;
    for scene in &manifest.scenes {
        for loc in &scene.locales {
            if loc == "fa" {
                has_fa = true;
            }
            if loc == "en" {
                has_en = true;
            }
        }
        for p in &scene.presets {
            if p == "weak" {
                has_weak = true;
            }
            if p == "ultra" {
                has_ultra = true;
            }
        }
        for (role, file) in [
            ("preview", &scene.preview),
            ("play", &scene.play),
            ("export", &scene.export),
        ] {
            let path = golden_dir.join(&file.file);
            match std::fs::read(&path) {
                Ok(bytes) => {
                    checked += 1;
                    total += bytes.len() as u64;
                    if bytes.len() as u64 != file.bytes {
                        problems_fa.push(format!(
                            "اندازهٔ {} ({}) با مانیفست فرق داره.",
                            file.file, role
                        ));
                        problems_en.push(format!(
                            "Size of {} ({}) differs from the manifest.",
                            file.file, role
                        ));
                    }
                    if sha256_hex(&bytes) != file.sha256 {
                        problems_fa.push(format!(
                            "هش {} ({}) با مانیفست نخوند؛ تغییر طلایی بدون تأیید!",
                            file.file, role
                        ));
                        problems_en.push(format!("Hash of {} ({}) does not match the manifest; unapproved golden change!", file.file, role));
                    }
                }
                Err(_) => {
                    problems_fa.push(format!("فایل طلایی {} ({}) پیدا نشد.", file.file, role));
                    problems_en.push(format!("Golden file {} ({}) is missing.", file.file, role));
                }
            }
        }
    }
    for required in [
        "materials",
        "water_weather",
        "dialogue_rtl",
        "touch_ui",
        "agent_scene",
        "slice_core",
    ] {
        if !manifest.scenes.iter().any(|s| s.id == required) {
            problems_fa.push(format!("صحنهٔ طلایی لازم «{required}» در مانیفست نیست."));
            problems_en.push(format!(
                "Required golden scene \"{required}\" is missing from the manifest."
            ));
        }
    }
    if !(has_fa && has_en) {
        problems_fa.push("طلایی‌های فارسی یا انگلیسی جا افتادن.".into());
        problems_en.push("Farsi or English goldens are missing.".into());
    }
    if !(has_weak && has_ultra) {
        problems_fa.push("طلایی‌های حالت ضعیف یا قوی جا افتادن.".into());
        problems_en.push("Weak or strong preset goldens are missing.".into());
    }
    if manifest.total_bytes != total {
        problems_fa.push(format!(
            "جمع حجم طلایی‌ها {} با ثبت {} فرق داره.",
            total, manifest.total_bytes
        ));
        problems_en.push(format!(
            "Golden total bytes {total} differs from recorded {}.",
            manifest.total_bytes
        ));
    }
    if total > 12 * 1024 * 1024 {
        problems_fa.push(format!(
            "حجم طلایی‌ها {} بایته و از سقف ۱۲ مگابایت بیشتره.",
            total
        ));
        problems_en.push(format!(
            "Golden storage is {total} bytes, above the 12 MB cap."
        ));
    }
    let coverage = serde_json::json!({
        "scenes": manifest.scenes.len(),
        "localesFaEn": has_fa && has_en,
        "presetsWeakUltra": has_weak && has_ultra,
        "renderers": ["preview", "play", "export"],
        "totalBytes": total,
        "storageCapBytes": 12 * 1024 * 1024,
    });
    GoldenVerification {
        ok: problems_en.is_empty(),
        scenes: manifest.scenes.len(),
        total_bytes: total,
        checked_files: checked,
        problems_fa,
        problems_en,
        coverage,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionDiff {
    pub id: String,
    pub kind: String,
    pub mean_diff: f64,
    pub limit: f64,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenCompare {
    pub ok: bool,
    pub verdict: String,
    pub mean_diff: f64,
    pub max_diff: f64,
    pub mean_limit: f64,
    pub percent_over_threshold: f64,
    pub regions: Vec<RegionDiff>,
    pub summary_fa: String,
    pub summary_en: String,
}

/// Compare two PNGs with documented tolerance; optional text/RTL regions use
/// stricter limits (text 12%, RTL 10% by default unless manifest overrides).
pub fn compare_golden_pngs(
    first_png: &[u8],
    second_png: &[u8],
    mean_limit_pct: f64,
    pixel_threshold: f64,
    regions: &[GoldenRegion],
    text_limit_pct: f64,
    rtl_limit_pct: f64,
) -> Result<GoldenCompare, String> {
    let report = compare_pngs(
        first_png,
        second_png,
        pixel_threshold,
        mean_limit_pct / 100.0,
    )
    .map_err(|e| format!("{} / {}", e.message_en, e.message_fa))?;
    let img_a = image::load_from_memory(first_png)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let img_b = image::load_from_memory(second_png)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let w = img_a.width().min(img_b.width());
    let h = img_a.height().min(img_b.height());
    let mut region_diffs = Vec::new();
    let mut regions_ok = true;
    for r in regions {
        let limit = match r.kind.as_str() {
            "rtl" => rtl_limit_pct,
            "text" => text_limit_pct,
            _ => mean_limit_pct,
        };
        let x0 = r.x.min(w);
        let y0 = r.y.min(h);
        let x1 = (r.x + r.w).min(w);
        let y1 = (r.y + r.h).min(h);
        let mut sum = 0.0f64;
        let mut count = 0u64;
        for y in y0..y1 {
            for x in x0..x1 {
                let pa = img_a.get_pixel(x, y);
                let pb = img_b.get_pixel(x, y);
                let d = (0..3)
                    .map(|i| (pa[i] as f64 - pb[i] as f64).abs() / 255.0)
                    .sum::<f64>()
                    / 3.0;
                sum += d;
                count += 1;
            }
        }
        let mean = if count > 0 {
            sum / count as f64 * 100.0
        } else {
            0.0
        };
        let ok = mean <= limit;
        if !ok {
            regions_ok = false;
        }
        region_diffs.push(RegionDiff {
            id: r.id.clone(),
            kind: r.kind.clone(),
            mean_diff: (mean * 100.0).round() / 100.0,
            limit,
            ok,
        });
    }
    let ok = report.verdict == "within_documented_parity" && regions_ok;
    let verdict = if ok {
        "within_documented_parity".to_string()
    } else if !regions_ok {
        "region_needs_review".to_string()
    } else {
        report.verdict.clone()
    };
    let summary_en = format!(
        "Golden diff: mean {:.1}% (limit {:.1}%), {:.1}% over threshold; text/RTL regions {}.",
        report.mean_difference * 100.0,
        mean_limit_pct,
        report.percent_over_threshold,
        if regions_ok { "pass" } else { "need review" }
    );
    let summary_fa =
        format!(
        "تفاوت طلایی: میانگین {:.1}% (سقف {:.1}%)، {:.1}% پیکسل‌ها بالای آستانه؛ ناحیه‌های متن/RTL {}.",
        report.mean_difference * 100.0,
        mean_limit_pct,
        report.percent_over_threshold,
        if regions_ok { "قبول" } else { "نیاز به بازبینی" }
    );
    Ok(GoldenCompare {
        ok,
        verdict,
        mean_diff: report.mean_difference,
        max_diff: report.max_difference,
        mean_limit: mean_limit_pct / 100.0,
        percent_over_threshold: report.percent_over_threshold,
        regions: region_diffs,
        summary_fa,
        summary_en,
    })
}

/// Write a failure bundle (side-by-side PNG + diff heatmap + fa/en JSON
/// summary) for human review; used on golden gate failures in CI.
pub fn write_failure_bundle(
    out_dir: &Path,
    scene_id: &str,
    first_png: &[u8],
    second_png: &[u8],
    cmp: &GoldenCompare,
) -> Result<(), String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let a = image::load_from_memory(first_png)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let b = image::load_from_memory(second_png)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let w = a.width().min(b.width());
    let h = a.height().min(b.height());
    let mut side = image::RgbImage::new(w * 2, h);
    let mut diff = image::RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let pa = *a.get_pixel(x, y);
            let pb = *b.get_pixel(x, y);
            side.put_pixel(x, y, pa);
            side.put_pixel(x + w, y, pb);
            let d = (0..3)
                .map(|i| (pa[i] as f64 - pb[i] as f64).abs())
                .sum::<f64>()
                / 3.0;
            let heat = (d / 255.0 * 255.0).clamp(0.0, 255.0) as u8;
            diff.put_pixel(x, y, image::Rgb([heat, heat / 3, 255 - heat]));
        }
    }
    side.save(out_dir.join(format!("{scene_id}_side_by_side.png")))
        .map_err(|e| e.to_string())?;
    diff.save(out_dir.join(format!("{scene_id}_diff_heatmap.png")))
        .map_err(|e| e.to_string())?;
    let summary = serde_json::json!({
        "scene": scene_id,
        "verdict": cmp.verdict,
        "meanDiff": cmp.mean_diff,
        "maxDiff": cmp.max_diff,
        "meanLimit": cmp.mean_limit,
        "percentOverThreshold": cmp.percent_over_threshold,
        "regions": cmp.regions,
        "summaryFa": cmp.summary_fa,
        "summaryEn": cmp.summary_en,
        "sideBySide": format!("{scene_id}_side_by_side.png"),
        "diffHeatmap": format!("{scene_id}_diff_heatmap.png"),
    });
    std::fs::write(
        out_dir.join(format!("{scene_id}_report.json")),
        serde_json::to_string_pretty(&summary).unwrap_or_default() + "\n",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Golden updates are gated by explicit env approval; CI must never bless.
pub fn golden_update_allowed(approved_env: Option<&str>) -> bool {
    matches!(approved_env, Some(v) if v == "1")
}
