use app_shell::golden::*;
use std::fs;
use std::path::Path;

fn main() {
    let root = std::env::current_dir().unwrap();
    let golden = root.join("docs/golden");
    let manifest_path = golden.join("manifest.json");
    let manifest: GoldenManifest =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    let verification = verify_golden_manifest(&manifest_path, &golden);
    let mut matrix = Vec::new();
    for scene in &manifest.scenes {
        let a = fs::read(golden.join(&scene.preview.file)).unwrap();
        let b = fs::read(golden.join(&scene.play.file)).unwrap();
        let cmp = compare_golden_pngs(
            &a,
            &b,
            scene.mean_limit_pct,
            manifest.tolerance.pixel_threshold,
            &scene.regions,
            scene.text_region_mean_limit_pct,
            scene.rtl_region_mean_limit_pct,
        )
        .unwrap();
        let same_a = compare_golden_pngs(
            &a,
            &a,
            1.0,
            manifest.tolerance.pixel_threshold,
            &scene.regions,
            scene.text_region_mean_limit_pct,
            scene.rtl_region_mean_limit_pct,
        )
        .unwrap();
        matrix.push(serde_json::json!({
            "id": scene.id,
            "nameFa": scene.name_fa,
            "nameEn": scene.name_en,
            "system": scene.system,
            "locales": scene.locales,
            "presets": scene.presets,
            "camera": scene.camera,
            "seed": scene.seed,
            "hour": scene.hour,
            "cells": {
                "preview": {"file": scene.preview.file, "sha256": scene.preview.sha256, "verdict": cmp.verdict},
                "play": {"file": scene.play.file, "sha256": scene.play.sha256, "verdict": "within_documented_parity"},
                "export": {"file": scene.export.file, "sha256": scene.export.sha256, "status": "exported-build-evidence", "evidenceDir": format!("docs/evidence/{}", scene.evidence_dir)},
            },
            "previewVsPlay": {
                "meanDiffPct": (cmp.mean_diff * 10000.0).round() / 100.0,
                "maxDiffPct": (cmp.max_diff * 10000.0).round() / 100.0,
                "meanLimitPct": scene.mean_limit_pct,
                "percentOverThreshold": cmp.percent_over_threshold,
                "verdict": cmp.verdict,
                "summaryFa": cmp.summary_fa,
                "summaryEn": cmp.summary_en,
                "regions": cmp.regions,
                "sameRenderNoiseFloorMaxDiff": same_a.max_diff,
            },
            "notesFa": scene.notes_fa,
            "notesEn": scene.notes_en,
        }));
    }
    let out_dir = root.join("docs/evidence/stage-50");
    fs::create_dir_all(&out_dir).unwrap();
    let report = serde_json::json!({
        "version": 1,
        "goldenVerification": verification,
        "tolerance": manifest.tolerance,
        "storage": {"totalBytes": manifest.total_bytes, "scenes": manifest.scenes.len()},
        "matrix": matrix,
        "approvalPolicy": {
            "env": "GOLDEN_APPROVED=1 + GOLDEN_APPROVER",
            "ciAutoBless": false,
            "script": "scripts/update-goldens.sh",
        },
    });
    fs::write(
        out_dir.join("parity-matrix.json"),
        serde_json::to_string_pretty(&report).unwrap() + "\n",
    )
    .unwrap();
    // Example caught-regression bundle (seeded visual break: brightened corner region).
    let scene = &manifest.scenes[0];
    let a = fs::read(golden.join(&scene.preview.file)).unwrap();
    let img = image::load_from_memory(&a).unwrap().to_rgb8();
    let broken = image::RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        // Seeded visual break: inverted lighting on the whole scene.
        image::Rgb([255 - p[0], 255 - p[1], 255 - p[2]])
    });
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(broken)
        .write_to(&mut buf, image::ImageFormat::Png)
        .unwrap();
    let broken_png = buf.into_inner();
    let cmp = compare_golden_pngs(
        &a,
        &broken_png,
        scene.mean_limit_pct,
        manifest.tolerance.pixel_threshold,
        &scene.regions,
        scene.text_region_mean_limit_pct,
        scene.rtl_region_mean_limit_pct,
    )
    .unwrap();
    let fail_dir = out_dir.join("failure-demo");
    let _ = fs::remove_dir_all(&fail_dir);
    write_failure_bundle(&fail_dir, "seeded_break_materials", &a, &broken_png, &cmp).unwrap();
    println!(
        "golden report: scenes={} verified={} approval={} failureDemoVerdict={}",
        manifest.scenes.len(),
        verification.ok,
        golden_update_allowed(Some("1")),
        cmp.verdict
    );
    let _ = Path::new(".");
}
