use app_shell::golden::*;
use image::ImageFormat;
use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn png(color: [u8; 3], w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbImage::from_fn(w, h, |_, _| image::Rgb(color));
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut buf, ImageFormat::Png)
        .unwrap();
    buf.into_inner()
}
fn painted(w: u32, h: u32, bg: [u8; 3], region: (u32, u32, u32, u32), fg: [u8; 3]) -> Vec<u8> {
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        if x >= region.0 && x < region.0 + region.2 && y >= region.1 && y < region.1 + region.3 {
            image::Rgb(fg)
        } else {
            image::Rgb(bg)
        }
    });
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut buf, ImageFormat::Png)
        .unwrap();
    buf.into_inner()
}

#[test]
fn stage50_manifest_hashes_sizes_coverage_and_storage() {
    let r = root();
    let golden = r.join("docs/golden");
    let v = verify_golden_manifest(&golden.join("manifest.json"), &golden);
    assert!(v.ok, "problems: {:?}", v.problems_en);
    assert_eq!(v.scenes, 6);
    assert_eq!(v.checked_files, 18);
    assert!(v.total_bytes <= 12 * 1024 * 1024);
    assert_eq!(v.coverage["localesFaEn"], true);
    assert_eq!(v.coverage["presetsWeakUltra"], true);
    // Tampered manifest hash (simulated visual change without approval) is caught.
    let tmp =
        std::env::temp_dir().join(format!("triadia-s50-manifest-{}.json", std::process::id()));
    let text = fs::read_to_string(golden.join("manifest.json")).unwrap();
    let tampered = text.replacen("\"sha256\": \"", "\"sha256\": \"0", 1);
    fs::write(&tmp, tampered).unwrap();
    let bad = verify_golden_manifest(&tmp, &golden);
    assert!(!bad.ok);
    assert!(bad.problems_en.iter().any(|p| p.contains("does not match")));
    let _ = fs::remove_file(tmp);
    // Missing file caught.
    let missing = verify_golden_manifest(
        &golden.join("manifest.json"),
        &r.join("docs/does-not-exist"),
    );
    assert!(!missing.ok);
    // Evidence parity matrix exists and matches manifest scene ids.
    let matrix: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(r.join("docs/evidence/stage-50/parity-matrix.json")).unwrap(),
    )
    .unwrap();
    let ids: Vec<&str> = matrix["matrix"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    for id in [
        "materials",
        "water_weather",
        "dialogue_rtl",
        "touch_ui",
        "agent_scene",
        "slice_core",
    ] {
        assert!(ids.contains(&id), "missing matrix scene {id}");
    }
    assert_eq!(matrix["goldenVerification"]["ok"], true);
    assert_eq!(matrix["approvalPolicy"]["ciAutoBless"], false);
}

#[test]
fn stage50_noise_floor_and_seeded_visual_break_caught() {
    let a = png([40, 90, 140], 160, 90);
    let b = png([40, 90, 140], 160, 90);
    let same = compare_golden_pngs(&a, &b, 30.0, 0.25, &[], 12.0, 10.0).unwrap();
    assert!(same.ok);
    assert!(
        same.max_diff <= 0.01,
        "noise floor exceeded: {}",
        same.max_diff
    );
    // Same scene rendered twice diffs below noise floor.
    let again = compare_golden_pngs(&a, &a, 30.0, 0.25, &[], 12.0, 10.0).unwrap();
    assert_eq!(again.max_diff, 0.0);
    // Seeded visual break (moved light / brightened half) is caught with fa/en report and bundle.
    let broken = painted(160, 90, [40, 90, 140], (0, 0, 160, 45), [230, 220, 180]);
    let cmp = compare_golden_pngs(&a, &broken, 20.0, 0.25, &[], 12.0, 10.0).unwrap();
    assert!(!cmp.ok);
    assert_eq!(cmp.verdict, "needs_review");
    assert!(cmp.mean_diff > 0.20);
    assert!(!cmp.summary_fa.is_empty() && !cmp.summary_en.is_empty());
    let out = std::env::temp_dir().join(format!("triadia-s50-fail-{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    write_failure_bundle(&out, "moved_light", &a, &broken, &cmp).unwrap();
    assert!(out.join("moved_light_side_by_side.png").exists());
    assert!(out.join("moved_light_diff_heatmap.png").exists());
    assert!(out.join("moved_light_report.json").exists());
    let rep: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(out.join("moved_light_report.json")).unwrap())
            .unwrap();
    assert_eq!(rep["verdict"], "needs_review");
    assert!(!rep["summaryFa"].as_str().unwrap().is_empty());
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn stage50_text_and_rtl_regions_are_stricter() {
    // 20% brightening inside a 40x20 region: global 160x90 mean is ~1.1%,
    // passing global limit, but RTL region limit 10% and text limit 12% catch it.
    let bg = [20, 20, 20];
    let a = painted(160, 90, bg, (0, 0, 0, 0), bg);
    let b = painted(160, 90, bg, (20, 20, 40, 20), [71, 71, 71]);
    let regions = vec![
        GoldenRegion {
            id: "dialogue".into(),
            kind: "text".into(),
            x: 20,
            y: 20,
            w: 40,
            h: 20,
        },
        GoldenRegion {
            id: "rtl-line".into(),
            kind: "rtl".into(),
            x: 20,
            y: 20,
            w: 40,
            h: 20,
        },
    ];
    let cmp = compare_golden_pngs(&a, &b, 20.0, 0.25, &regions, 12.0, 10.0).unwrap();
    assert!(!cmp.ok);
    assert_eq!(cmp.verdict, "region_needs_review");
    assert_eq!(cmp.regions.len(), 2);
    let rtl = cmp.regions.iter().find(|r| r.id == "rtl-line").unwrap();
    assert!(!rtl.ok);
    assert!(
        (rtl.mean_diff - 20.0).abs() < 0.1,
        "rtl mean {}",
        rtl.mean_diff
    );
    assert_eq!(rtl.limit, 10.0);
    let text = cmp.regions.iter().find(|r| r.id == "dialogue").unwrap();
    assert!(!text.ok);
    assert_eq!(text.limit, 12.0);
    // A milder 8% change passes both global and strict regions.
    let mild = painted(160, 90, bg, (20, 20, 40, 20), [39, 39, 39]);
    let ok = compare_golden_pngs(&a, &mild, 20.0, 0.25, &regions, 12.0, 10.0).unwrap();
    assert!(ok.ok, "{:?}", ok.regions);
}

#[test]
fn stage50_update_requires_explicit_approval() {
    assert!(!golden_update_allowed(None));
    assert!(!golden_update_allowed(Some("0")));
    assert!(golden_update_allowed(Some("1")));
    let script = root().join("scripts/update-goldens.sh");
    let denied = std::process::Command::new("bash")
        .arg(&script)
        .env_remove("GOLDEN_APPROVED")
        .env_remove("GOLDEN_APPROVER")
        .output()
        .unwrap();
    assert!(
        !denied.status.success(),
        "update script must refuse without approval"
    );
    assert!(String::from_utf8_lossy(&denied.stderr).contains("GOLDEN_APPROVED=1"));
    let allowed = std::process::Command::new("bash")
        .arg(&script)
        .env("GOLDEN_APPROVED", "1")
        .env("GOLDEN_APPROVER", "Amin")
        .output()
        .unwrap();
    assert!(allowed.status.success());
}
