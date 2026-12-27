use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParityReport {
    pub editor_size: [u32; 2],
    pub godot_size: [u32; 2],
    pub sample_size: [u32; 2],
    pub mean_difference: f64,
    pub max_difference: f64,
    pub percent_over_threshold: f64,
    pub threshold: f64,
    pub mean_limit: f64,
    pub verdict: String,
    pub summary_fa: String,
    pub summary_en: String,
    pub diff_png_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParityError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

impl ParityError {
    fn new(code: &str, fa: &str, en: &str) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
        }
    }
}

/// Decode PNG bytes into an RGB-normalised 160×90 sample buffer.
fn sample_png(
    bytes: &[u8],
    width: u32,
    height: u32,
) -> Result<(Vec<u8>, u32, u32, u32, u32), ParityError> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).map_err(|e| {
        ParityError::new(
            "PARITY_BAD_PNG",
            &format!("تصویر PNG برای مقایسه خونده نشد: {e}"),
            &format!("The PNG for comparison could not be decoded: {e}"),
        )
    })?;
    let (ow, oh) = (img.width().max(1), img.height().max(1));
    let sw = width.min(ow).max(16);
    let sh = height.min(oh).max(16);
    let small = img
        .resize_exact(sw, sh, image::imageops::FilterType::Triangle)
        .to_rgb8();
    Ok((small.into_raw(), sw, sh, ow, oh))
}

fn rgb_img_from_rgb(bytes: &[u8], w: u32, h: u32) -> image::RgbImage {
    let mut img = image::RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            if i + 2 < bytes.len() {
                img.put_pixel(x, y, image::Rgb([bytes[i], bytes[i + 1], bytes[i + 2]]));
            }
        }
    }
    img
}

fn encode_png(img: &image::RgbImage) -> Vec<u8> {
    let mut out = Vec::new();
    let dynimg = image::DynamicImage::ImageRgb8(img.clone());
    let _ = dynimg.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png);
    out
}

/// Perceptual comparison of the Three.js editor capture and the Godot
/// capture of the same camera bookmark. Computes mean normalized RGB
/// difference, max difference, percent of sampled pixels over the threshold,
/// and returns a diff heatmap PNG. Deterministic and independent of PNG size
/// (both resized to a common 160×90 sample grid).
pub fn compare_pngs(
    editor_png: &[u8],
    godot_png: &[u8],
    threshold: f64,
    mean_limit: f64,
) -> Result<ParityReport, ParityError> {
    let (er, ew, eh, eow, eoh) = sample_png(editor_png, 160, 90)?;
    let (gr, gw, gh, gow, goh) = sample_png(godot_png, 160, 90)?;
    let sw = ew.min(gw).max(16);
    let sh = eh.min(gh).max(16);
    // Re-sample both to the exact same output grid if their sizes differ.
    let er = if (ew, eh) == (sw, sh) {
        er
    } else {
        let img = rgb_img_from_rgb(&er, ew, eh);
        image::imageops::resize(&img, sw, sh, image::imageops::FilterType::Triangle).into_raw()
    };
    let gr = if (gw, gh) == (sw, sh) {
        gr
    } else {
        let img = rgb_img_from_rgb(&gr, gw, gh);
        image::imageops::resize(&img, sw, sh, image::imageops::FilterType::Triangle).into_raw()
    };
    let n = (sw * sh) as f64;
    let mut sum = 0.0f64;
    let mut max_diff = 0.0f64;
    let mut over = 0u64;
    let mut heat = image::RgbImage::new(sw, sh);
    for y in 0..sh {
        for x in 0..sw {
            let i = ((y * sw + x) * 3) as usize;
            let d0 = (er[i] as f64 - gr[i] as f64).abs() / 255.0;
            let d1 = (er[i + 1] as f64 - gr[i + 1] as f64).abs() / 255.0;
            let d2 = (er[i + 2] as f64 - gr[i + 2] as f64).abs() / 255.0;
            let diff = (d0 + d1 + d2) / 3.0;
            sum += diff;
            if diff > max_diff {
                max_diff = diff;
            }
            if diff > threshold {
                over += 1;
            }
            // Heatmap: dark blue low diff -> yellow -> red high diff, with
            // the Godot capture's luminance as a faint underlay.
            let t: f64 = diff.clamp(0.0, 1.0);
            let base = (gr[i] as f64 * 0.25) as u8;
            let r = (base as f64 + t * 255.0).clamp(0.0, 255.0) as u8;
            let g = (base as f64 + (1.0 - (t - 0.5).abs() * 2.0).max(0.0) * 180.0 * t)
                .clamp(0.0, 255.0) as u8;
            let b = (base as f64 + (1.0 - t) * 90.0).clamp(0.0, 255.0) as u8;
            heat.put_pixel(x, y, image::Rgb([r, g, b]));
        }
    }
    let mean = sum / n;
    let pct = (over as f64 / n) * 100.0;
    let within = mean <= mean_limit;
    let verdict = if within {
        "within_documented_parity"
    } else {
        "needs_review"
    }
    .to_string();
    let summary_en = if within {
        format!(
            "Parity within documented gaps: mean difference {:.1}% (limit {:.1}%), {:.1}% of pixels over {:.0}% threshold.",
            mean * 100.0,
            mean_limit * 100.0,
            pct,
            threshold * 100.0
        )
    } else {
        format!(
            "Parity needs review: mean difference {:.1}% exceeds the {:.1}% documented limit ({:.1}% of pixels over {:.0}%). File as a parity gap or fix the preview.",
            mean * 100.0,
            mean_limit * 100.0,
            pct,
            threshold * 100.0
        )
    };
    let summary_fa = if within {
        format!(
            "اختلاف پیش‌نمایش و گودو داخل محدودهٔ ثبت‌شده‌ست: میانگین تفاوت {:.1}% (سقف {:.1}%) و {:.1}% پیکسل‌ها بالای آستانهٔ {:.0}%.",
            mean * 100.0,
            mean_limit * 100.0,
            pct,
            threshold * 100.0
        )
    } else {
        format!(
            "اختلاف پیش‌نمایش و گودو نیاز به بررسی داره: میانگین تفاوت {:.1}% از سقف {:.1}% بیشتره ({:.1}% پیکسل بالای آستانهٔ {:.0}%). باید در PREVIEW-PARITY ثبت یا اصلاح بشه.",
            mean * 100.0,
            mean_limit * 100.0,
            pct,
            threshold * 100.0
        )
    };
    let diff_img = encode_png(&heat);
    use base64::Engine;
    let diff_png_base64 = base64::engine::general_purpose::STANDARD.encode(&diff_img);
    Ok(ParityReport {
        editor_size: [eow, eoh],
        godot_size: [gow, goh],
        sample_size: [sw, sh],
        mean_difference: (mean * 10000.0).round() / 10000.0,
        max_difference: (max_diff * 10000.0).round() / 10000.0,
        percent_over_threshold: (pct * 100.0).round() / 100.0,
        threshold,
        mean_limit,
        verdict,
        summary_fa,
        summary_en,
        diff_png_base64,
    })
}

/// Save the diff PNG from a report to a path (used by tests/evidence).
pub fn write_diff_png(report: &ParityReport, path: &Path) -> std::io::Result<()> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&report.diff_png_base64)
        .map_err(std::io::Error::other)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(color: [u8; 3], w: u32, h: u32) -> Vec<u8> {
        let mut img = image::RgbImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let c = [
                    color[0].saturating_add((x % 8) as u8),
                    color[1].saturating_add((y % 8) as u8),
                    color[2],
                ];
                img.put_pixel(x, y, image::Rgb(c));
            }
        }
        encode_png(&img)
    }

    #[test]
    fn identical_images_have_zero_difference() {
        let a = png([100, 120, 140], 320, 180);
        let r = compare_pngs(&a, &a, 0.2, 0.1).unwrap();
        assert_eq!(r.mean_difference, 0.0);
        assert_eq!(r.percent_over_threshold, 0.0);
        assert_eq!(r.verdict, "within_documented_parity");
        assert!(!r.diff_png_base64.is_empty());
        assert!(r.summary_en.contains("within documented gaps"));
        assert!(!r.summary_fa.is_empty());
    }

    #[test]
    fn very_different_images_need_review() {
        let a = png([0, 0, 0], 200, 120);
        let b = png([240, 240, 240], 200, 120);
        let r = compare_pngs(&a, &b, 0.15, 0.1).unwrap();
        assert!(r.mean_difference > 0.8);
        assert_eq!(r.verdict, "needs_review");
        assert!(r.percent_over_threshold > 90.0);
        assert!(r.summary_fa.contains("بررسی"));
    }

    #[test]
    fn bad_or_corrupt_png_is_clean_error() {
        let err = compare_pngs(b"not png", b"not png", 0.2, 0.1).unwrap_err();
        assert_eq!(err.code, "PARITY_BAD_PNG");
        assert!(!err.message_fa.is_empty() && !err.message_en.is_empty());
    }

    #[test]
    fn resized_inputs_are_compared_on_common_grid() {
        let a = png([120, 120, 120], 320, 180);
        let b = png([120, 120, 120], 640, 360);
        let r = compare_pngs(&a, &b, 0.2, 0.1).unwrap();
        assert_eq!(r.sample_size, [160, 90]);
        assert!(r.mean_difference < 0.05, "mean {}", r.mean_difference);
    }
}
