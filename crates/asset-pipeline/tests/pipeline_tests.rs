use asset_pipeline::audio::{inspect_audio, optimize_audio};
use asset_pipeline::budget::{budget_issues, export_gate, preset_limits};
use asset_pipeline::gltf::inspect_gltf;
use asset_pipeline::registry::{
    bundled_snapshot, download_bytes, pick_primary_zip_map, sources, validate_download_url,
    validate_registry_asset, RegistryClient, RegistrySnapshot,
};
use asset_pipeline::report::{build_licence_report, licence_report_json, licence_report_text};
use asset_pipeline::store::{
    load_manifest, read_asset_file, save_record, sha256_hex, sync_manifest, write_content_addressed,
};
use asset_pipeline::texture::{colour_space_for_name, inspect_texture, optimize_texture};
use asset_pipeline::thumbnail::generate_thumbnail;
use asset_pipeline::zip::extract_zip_files;
use asset_pipeline::{
    cleanup_created, inspect_and_prepare, store_prepared, ImportOptions, InstallContext,
};
use ir::licence::{classify_licence, is_blocked_licence, LicenceVerdict};
use ir::types::AssetKind;
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn fixture(rel: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(rel);
    std::fs::read(path).expect("fixture exists")
}

fn temp_project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "triadia-asset-test-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::create_dir_all(dir.join("thumbnails")).unwrap();
    dir
}

fn cc0_ctx(name: &str) -> InstallContext {
    InstallContext {
        source: "Test fixture".into(),
        source_url: "https://example.invalid/fixtures".into(),
        author: "Triadia test corpus".into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        licence_evidence: "CC0 dedication in fixtures/README.md".into(),
        retrieved_at: "2026-12-26".into(),
        original_name: name.into(),
        kind_hint: None,
    }
}

#[test]
fn gltf_inspects_meshes_materials_rig_animation_and_morphs() {
    let bytes = fixture("rigged_anim.gltf");
    let info = inspect_gltf(&bytes, "rigged_anim.gltf").unwrap();
    assert_eq!(info.format, "gltf");
    assert_eq!(info.version, "2.0");
    assert_eq!(info.mesh_count, 1);
    assert_eq!(info.primitive_count, 1);
    assert_eq!(info.triangles, 1);
    assert_eq!(info.vertices, 3);
    assert_eq!(info.morph_targets, 1);
    assert_eq!(info.skin_count, 1);
    assert_eq!(info.bones, 2);
    assert!(info.weights_normalized);
    assert_eq!(info.weighted_vertices, 3);
    assert_eq!(info.animations.len(), 1);
    assert_eq!(info.animations[0].name, "Walk");
    assert!((info.animations[0].duration_secs - 1.0).abs() < 1e-6);
    assert_eq!(info.materials.len(), 1);
    assert!((info.materials[0].roughness - 0.7).abs() < 1e-9);
    assert!((info.materials[0].metallic - 0.3).abs() < 1e-9);
    assert!((info.materials[0].base_color[1] - 0.5).abs() < 1e-9);
    assert_eq!(info.unit_guess, "metres");
    assert!(info.has_rig());
    assert!(info.has_animation());
    assert!(info.warnings.iter().any(|w| w.code == "NORMALS_MISSING"));
}

#[test]
fn gltf_missing_texture_is_flagged_and_broken_files_fail_cleanly() {
    let missing = inspect_gltf(&fixture("missing_texture.gltf"), "missing_texture.gltf").unwrap();
    assert!(missing
        .warnings
        .iter()
        .any(|w| w.code == "MISSING_EXTERNAL_FILE"));
    assert!(missing
        .warnings
        .iter()
        .any(|w| !w.message_fa.is_empty() && !w.message_en.is_empty()));

    let bad = inspect_gltf(&fixture("broken_accessor.gltf"), "broken_accessor.gltf").unwrap_err();
    assert_eq!(bad.code, "GLTF_BAD_ACCESSOR");
    assert!(!bad.message_fa.is_empty() && !bad.message_en.is_empty());
    let truncated =
        inspect_gltf(&fixture("broken_truncated.glb"), "broken_truncated.glb").unwrap_err();
    assert!(truncated.code == "GLB_TRUNCATED" || truncated.code == "GLB_LENGTH_MISMATCH");
    let text = inspect_gltf(&fixture("not_gltf.txt"), "not_gltf.txt").unwrap_err();
    assert!(text.code == "BAD_GLTF_JSON" || text.code == "GLTF_NO_ASSET");
}

#[test]
fn glb_binary_round_trip_inspection() {
    let json = fixture("rigged_anim.gltf");
    let mut padded = json.clone();
    while !padded.len().is_multiple_of(4) {
        padded.push(b' ');
    }
    let mut glb = Vec::new();
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    let total = 12 + 8 + padded.len() as u32;
    glb.extend_from_slice(&total.to_le_bytes());
    glb.extend_from_slice(&(padded.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(&padded);
    let info = inspect_gltf(&glb, "tiny.glb").unwrap();
    assert_eq!(info.format, "glb");
    assert_eq!(info.triangles, 1);
}

#[test]
fn texture_inspection_colour_space_and_resize() {
    let albedo = fixture("material_set/albedo.png");
    let info = inspect_texture(&albedo, "albedo.png").unwrap();
    assert_eq!(info.format, "png");
    assert_eq!(info.width, 256);
    assert_eq!(info.height, 256);
    assert_eq!(info.colour_space, "srgb");
    assert!(info.mipmaps);
    let normal = fixture("material_set/normal.png");
    assert_eq!(
        inspect_texture(&normal, "normal.png").unwrap().colour_space,
        "linear"
    );
    assert_eq!(colour_space_for_name("roughness.png"), "linear");
    assert_eq!(colour_space_for_name("base_color.png"), "srgb");

    let opt = optimize_texture(&albedo, "albedo.png", 64).unwrap();
    assert!(opt.resized);
    assert_eq!(opt.width, 64);
    assert_eq!(opt.height, 64);
    assert!(opt.bytes.len() < albedo.len());
    let resized_info = inspect_texture(&opt.bytes, "albedo.png").unwrap();
    assert_eq!(resized_info.width, 64);
    let same = optimize_texture(&albedo, "albedo.png", 1024).unwrap();
    assert!(!same.resized);
    assert_eq!(same.bytes, albedo);

    let bad = inspect_texture(b"not an image at all", "x.png").unwrap_err();
    assert_eq!(bad.code, "UNSUPPORTED_IMAGE");
    let broken = inspect_texture(&albedo[..20], "albedo.png").unwrap_err();
    assert_eq!(broken.code, "CORRUPT_IMAGE");
}

#[test]
fn audio_inspection_and_normalisation() {
    let wav = fixture("audio/tone.wav");
    let info = inspect_audio(&wav, "tone.wav").unwrap();
    assert_eq!(info.format, "wav");
    assert_eq!(info.sample_rate, 22050);
    assert_eq!(info.channels, 1);
    assert_eq!(info.bits_per_sample, 16);
    assert!((info.duration_secs - 0.25).abs() < 0.01);
    assert!(info.peak > 0.3 && info.peak < 0.4);

    let norm = optimize_audio(&wav, "tone.wav", true).unwrap();
    assert!(norm.normalized);
    let after = inspect_audio(&norm.bytes, "tone.wav").unwrap();
    assert!(after.peak > 0.85 && after.peak <= 0.91);
    let unchanged = optimize_audio(&wav, "tone.wav", false).unwrap();
    assert_eq!(unchanged.bytes, wav);

    let broken = inspect_audio(&fixture("audio/broken.wav"), "broken.wav").unwrap_err();
    assert_eq!(broken.code, "WAV_INCOMPLETE");
}

#[test]
fn zip_extraction_safe_primary_map_and_traversal_rejected() {
    let zip = fixture("material_bundle.zip");
    let files = extract_zip_files(&zip, 20 * 1024 * 1024).unwrap();
    assert_eq!(files.len(), 3);
    let (name, data, names) = pick_primary_zip_map(&files).unwrap();
    assert!(name.to_lowercase().contains("color"));
    assert!(data.starts_with(b"\x89PNG"));
    assert_eq!(names.len(), 3);
    let bad = extract_zip_files(&fixture("traversal.zip"), 1024).unwrap_err();
    assert_eq!(bad.code, "ZIP_PATH_TRAVERSAL");
    let cap = extract_zip_files(&zip, 100).unwrap_err();
    assert_eq!(cap.code, "ZIP_TOO_LARGE");
}

#[test]
fn content_addressed_store_dedupes_and_thumbnails_are_deterministic() {
    let dir = temp_project("store");
    let bytes = fixture("material_set/normal.png");
    let (hash, rel, created) = write_content_addressed(&dir, &bytes, "png").unwrap();
    assert!(created);
    assert_eq!(hash.len(), 64);
    assert_eq!(hash, sha256_hex(&bytes));
    assert_eq!(rel, format!("assets/{hash}.png"));
    assert_eq!(read_asset_file(&dir, &rel).unwrap(), bytes);
    let (hash2, rel2, created2) = write_content_addressed(&dir, &bytes, "png").unwrap();
    assert_eq!(hash, hash2);
    assert_eq!(rel, rel2);
    assert!(!created2);
    let bad_ext = write_content_addressed(&dir, &bytes, "exe").unwrap_err();
    assert_eq!(bad_ext.code, "UNSUPPORTED_EXTENSION");
    assert!(read_asset_file(&dir, "../escape").is_none());

    let thumb1 = generate_thumbnail("texture", "png", &bytes, &hash, [0.0, 0.0, 0.0]);
    let thumb2 = generate_thumbnail("texture", "png", &bytes, &hash, [0.0, 0.0, 0.0]);
    assert_eq!(thumb1, thumb2);
    assert!(thumb1.starts_with(b"\x89PNG"));
    let audio_thumb =
        generate_thumbnail("audio", "wav", &fixture("audio/tone.wav"), &hash, [0.0; 3]);
    assert!(audio_thumb.starts_with(b"\x89PNG"));
    let model_thumb = generate_thumbnail(
        "model",
        "gltf",
        &fixture("rigged_anim.gltf"),
        &hash,
        [1.0, 1.0, 0.0],
    );
    assert!(model_thumb.starts_with(b"\x89PNG"));
}

#[test]
fn prepare_and_store_writes_provenance_manifest_and_cleanup() {
    let dir = temp_project("install");
    let bytes = fixture("material_set/albedo.png");
    let prepared = inspect_and_prepare(
        "albedo.png",
        &bytes,
        None,
        &ImportOptions {
            max_texture_size: Some(64),
            normalize_audio: false,
        },
    )
    .unwrap();
    assert_eq!(prepared.kind, AssetKind::Texture);
    assert_eq!(prepared.variants, vec!["64x64".to_string()]);
    let ctx = cc0_ctx("albedo.png");
    let stored = store_prepared(&dir, &prepared, &ctx).unwrap();
    assert_eq!(stored.asset.kind, AssetKind::Texture);
    assert_eq!(stored.asset.licence, "CC0 1.0 Universal");
    assert!(stored.asset.path.starts_with("assets/"));
    assert_eq!(stored.record.texture_width, 64);
    assert_eq!(stored.record.size_bytes, bytes.len() as u64);
    assert!(stored.record.optimized_bytes < stored.record.size_bytes);
    assert_eq!(stored.record.component_files.len(), 1);
    assert!(!stored.record.thumbnail.is_empty());
    assert!(dir.join(&stored.record.thumbnail).exists());

    save_record(&dir, &stored.record).unwrap();
    sync_manifest(&dir, std::slice::from_ref(&stored.asset)).unwrap();
    let manifest = load_manifest(&dir);
    assert_eq!(manifest.assets.len(), 1);
    assert!(manifest.records.contains_key(&stored.asset.id));
    sync_manifest(&dir, &[]).unwrap();
    assert!(load_manifest(&dir).records.is_empty());

    let created = stored.created_files.clone();
    cleanup_created(&dir, &created);
    for rel in &created {
        assert!(!dir.join(rel).exists(), "{rel} should be removed");
    }

    let before = std::fs::read_dir(dir.join("assets")).unwrap().count();
    let mut bad_ctx = cc0_ctx("albedo.png");
    bad_ctx.licence = "CC BY-NC 4.0".into();
    let err = store_prepared(&dir, &prepared, &bad_ctx).unwrap_err();
    assert_eq!(err.code, "LICENCE_BLOCKED");
    let after = std::fs::read_dir(dir.join("assets")).unwrap().count();
    assert_eq!(before, after);
}

#[test]
fn licence_policy_blocks_unknown_and_restrictive_licences() {
    assert_eq!(classify_licence("CC0 1.0 Universal"), LicenceVerdict::Cc0);
    assert_eq!(classify_licence("cc0"), LicenceVerdict::Cc0);
    assert_eq!(classify_licence("CC BY 4.0"), LicenceVerdict::Attribution);
    assert_eq!(classify_licence("MIT"), LicenceVerdict::Attribution);
    assert_eq!(
        classify_licence("user-supplied, rights asserted by user"),
        LicenceVerdict::UserSupplied
    );
    for bad in [
        "",
        "unknown",
        "All Rights Reserved",
        "CC BY-NC 4.0",
        "CC BY-ND 4.0",
        "CC BY-SA 4.0",
        "GPL-3.0",
    ] {
        assert!(is_blocked_licence(bad), "{bad} should be blocked");
    }
}

#[test]
fn registry_searches_multiple_cc0_sources_and_validates_urls() {
    let snapshot = bundled_snapshot().unwrap();
    assert_eq!(snapshot.items.len(), 24);
    assert!(snapshot.items.iter().any(|a| a.source == "polyhaven"));
    assert!(snapshot.items.iter().any(|a| a.source == "ambientcg"));
    assert_eq!(sources().len(), 6);

    let cache = temp_project("registry");
    let client = RegistryClient::new(&cache);
    let all = client.search("", None, None);
    assert_eq!(all.len(), 24);
    let asphalt = client.search("asphalt", Some("polyhaven"), None);
    assert_eq!(asphalt.len(), 1);
    assert_eq!(
        asphalt[0].source_url,
        "https://polyhaven.com/a/aerial_asphalt_01"
    );
    assert!(asphalt[0].licence.contains("CC0"));
    let mats = client.search("", Some("ambientcg"), Some("material"));
    assert_eq!(mats.len(), 8);
    assert!(client.find("polyhaven:metal_plate").is_some());
    assert!(client.find("missing").is_none());

    let mut extra = snapshot.items.clone();
    extra.push(asset_pipeline::registry::RegistryAsset {
        id: "polyhaven:cache_test".into(),
        source: "polyhaven".into(),
        source_name: "Poly Haven".into(),
        name: "Cache Test".into(),
        kind: "texture".into(),
        source_url: "https://polyhaven.com/a/cache_test".into(),
        author: "Tester".into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: String::new(),
        licence_evidence: "test".into(),
        thumbnail_url: String::new(),
        download_url: "https://dl.polyhaven.org/x.png".into(),
        download_format: "png".into(),
        download_size: 10,
        description: String::new(),
        tags: vec![],
        resolution: "1k".into(),
        polycount: None,
        downloadable: true,
        map_type: None,
        style: String::new(),
        sha256: String::new(),
        include_files: vec![],
    });
    client
        .cache_snapshot(&RegistrySnapshot {
            items: extra,
            ..snapshot.clone()
        })
        .unwrap();
    assert!(client
        .search("cache test", None, None)
        .iter()
        .any(|a| a.id == "polyhaven:cache_test"));

    assert!(validate_download_url("https://dl.polyhaven.org/file/test.png").is_ok());
    assert!(validate_download_url("http://dl.polyhaven.org/file/test.png").is_err());
    assert!(
        validate_download_url("https://evil.example/test.png")
            .unwrap_err()
            .code
            == "REGISTRY_HOST_BLOCKED"
    );
    assert!(download_bytes("https://evil.example/test.png", 10).is_err());

    let mut bad = snapshot.items[0].clone();
    bad.licence = "All Rights Reserved".into();
    assert_eq!(
        validate_registry_asset(&bad).unwrap_err().code,
        "REGISTRY_LICENCE_BLOCKED"
    );
    let mut big = snapshot.items[0].clone();
    big.download_size = 500 * 1024 * 1024;
    assert_eq!(
        validate_registry_asset(&big).unwrap_err().code,
        "REGISTRY_SIZE_CAP"
    );
    let mut browse = snapshot.items[0].clone();
    browse.downloadable = false;
    assert_eq!(
        validate_registry_asset(&browse).unwrap_err().code,
        "REGISTRY_BROWSE_ONLY"
    );
}

#[test]
fn stage33_registry_filters_synonyms_obligations_checksum_and_bundle_embed() {
    use asset_pipeline::registry::{
        audio_preview_path, embed_gltf_bundle, obligations_for, verify_file_sha256_and_cleanup,
        RegistryQuery,
    };
    use ir::licence::LicenceVerdict;
    let snapshot = bundled_snapshot().unwrap();
    assert!(snapshot.items.iter().any(|a| a.kind == "model"));
    assert!(snapshot.items.iter().any(|a| a.kind == "audio"));
    let cache = temp_project("registry33");
    let client = RegistryClient::new(&cache);
    // Persian synonyms find wood/chair/coin assets.
    let wood = client.search("چوب", None, None);
    assert!(!wood.is_empty(), "Persian synonym for wood must match");
    let chair = client.search("صندلی", None, None);
    assert!(chair.iter().any(|a| a.id.contains("ArmChair")));
    let coin = client.search("سکه", Some("opengameart"), Some("audio"));
    assert_eq!(coin.len(), 1);
    // Filters: kind, style, licence, size.
    let q = RegistryQuery {
        query: String::new(),
        kind: Some("model".into()),
        style: Some("realistic".into()),
        licence: Some("cc0".into()),
        size: Some("small".into()),
        ..Default::default()
    };
    let models = client.search_filtered(&q);
    assert!(!models.is_empty());
    assert!(models
        .iter()
        .all(|a| a.kind == "model" && a.download_size <= 2 * 1024 * 1024));
    let ccby = client.search_filtered(&RegistryQuery {
        query: String::new(),
        licence: Some("attribution".into()),
        ..Default::default()
    });
    assert_eq!(ccby.len(), 1);
    assert_eq!(ccby[0].id, "opengameart:distant_tolling_bell");
    // Non-CC0 obligations mention credit; CC0 says no credit needed.
    let (fa, en) = obligations_for(&ccby[0]);
    assert!(fa.contains("اعتبار") && en.to_lowercase().contains("credit"));
    let cc0_item = snapshot
        .items
        .iter()
        .find(|a| a.id == "opengameart:coin_drop")
        .unwrap();
    assert_eq!(
        ir::licence::classify_licence(&cc0_item.licence),
        LicenceVerdict::Cc0
    );
    let (_, en_cc0) = obligations_for(cc0_item);
    assert!(en_cc0.to_lowercase().contains("no credit"));
    // Checksum mismatch rejects and removes the corrupted file.
    let tmp = temp_project("badhash").join("bad.bin");
    std::fs::write(&tmp, b"corrupted bytes").unwrap();
    let err = verify_file_sha256_and_cleanup(&tmp, &"0".repeat(64), "bad").unwrap_err();
    assert_eq!(err.code, "DOWNLOAD_HASH_MISMATCH");
    assert!(!tmp.exists(), "corrupted download must be cleaned");
    // Embedding glTF bundle turns relative URIs into data URIs.
    let gltf = br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"data.bin","byteLength":4}],"images":[{"uri":"tex.png"}]}"#;
    let mut files = BTreeMap::new();
    files.insert("data.bin".to_string(), vec![1u8, 2, 3, 4]);
    files.insert("tex.png".to_string(), vec![0x89, b'P', b'N', b'G']);
    let embedded = embed_gltf_bundle(gltf, &files).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&embedded).unwrap();
    assert!(json["buffers"][0]["uri"]
        .as_str()
        .unwrap()
        .starts_with("data:application/octet-stream;base64,"));
    assert!(json["images"][0]["uri"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    // Offline cached audio preview works with no network.
    let audio_path = audio_preview_path(&cache, "opengameart:coin_drop", "wav");
    std::fs::create_dir_all(audio_path.parent().unwrap()).unwrap();
    std::fs::write(&audio_path, include_bytes!("../fixtures/audio/tone.wav")).unwrap();
    let (bytes, mime) =
        asset_pipeline::registry::cached_audio_preview(&client, "opengameart:coin_drop").unwrap();
    assert_eq!(mime, "audio/wav");
    assert!(!bytes.is_empty());
}

#[test]
fn budgets_report_and_export_gate_flag_missing_or_oversized_assets() {
    let dir = temp_project("report");
    let bytes = fixture("material_set/albedo.png");
    let prepared =
        inspect_and_prepare("albedo.png", &bytes, None, &ImportOptions::default()).unwrap();
    let stored = store_prepared(&dir, &prepared, &cc0_ctx("albedo.png")).unwrap();
    save_record(&dir, &stored.record).unwrap();
    let mut project = ir::blank_project("proj-report", "گزارش", "Report");
    project.assets.push(stored.asset.clone());

    let mut records: BTreeMap<String, _> = load_manifest(&dir).records;
    let rec = records.get_mut(&stored.asset.id).unwrap();
    rec.texture_width = 4096;
    rec.texture_height = 4096;
    rec.triangles = 200_000;
    let issues = budget_issues(&project, &records, "weak");
    assert!(issues.iter().any(|i| i.code == "ASSET_TEXTURE_OVER"));
    assert!(issues.iter().any(|i| i.code == "ASSET_TRIANGLES_OVER"));
    assert!(preset_limits("weak").max_texture_size < preset_limits("ultra").max_texture_size);

    let report = build_licence_report(&project, &records);
    assert!(!report.blocked);
    assert_eq!(report.assets.len(), 1);
    assert!(report.engine.contains("Godot Engine 4.8-stable"));
    assert!(report.fonts.contains("Vazirmatn"));
    let text = licence_report_text(&report);
    assert!(text.contains("CC0 1.0 Universal"));
    assert!(text.contains(&stored.asset.hash));
    assert!(text.contains("SHA-256"));
    assert!(licence_report_json(&report).contains("\"blocked\": false"));
    assert!(export_gate(&project, &records).is_ok());

    project.assets.push(ir::types::AssetRef {
        id: "asset-missing".into(),
        hash: "0".repeat(64),
        kind: AssetKind::Texture,
        path: "assets/missing.png".into(),
        source_url: "https://example.invalid/missing.png".into(),
        licence: "CC0".into(),
        licence_url: String::new(),
        author: String::new(),
        retrieved_at: String::new(),
        original_name: "missing.png".into(),
        optimized_variants: vec![],
    });
    assert_eq!(
        export_gate(&project, &records).unwrap_err().code,
        "EXPORT_RECORD_MISSING"
    );
    assert!(build_licence_report(&project, &records).blocked);
}

#[test]
fn manifest_round_trip_is_byte_identical() {
    let dir = temp_project("manifest");
    let bytes = fixture("material_set/normal.png");
    let prepared =
        inspect_and_prepare("normal.png", &bytes, None, &ImportOptions::default()).unwrap();
    let stored = store_prepared(&dir, &prepared, &cc0_ctx("normal.png")).unwrap();
    save_record(&dir, &stored.record).unwrap();
    sync_manifest(&dir, std::slice::from_ref(&stored.asset)).unwrap();
    let first = std::fs::read(dir.join("assets.manifest.json")).unwrap();
    let manifest = load_manifest(&dir);
    asset_pipeline::store::write_manifest(&dir, &manifest).unwrap();
    let second = std::fs::read(dir.join("assets.manifest.json")).unwrap();
    assert_eq!(first, second);
}

#[test]
fn audio_and_model_prepare_paths_record_real_metadata() {
    let dir = temp_project("audio");
    let wav = fixture("audio/tone.wav");
    let prepared = inspect_and_prepare(
        "tone.wav",
        &wav,
        None,
        &ImportOptions {
            max_texture_size: None,
            normalize_audio: true,
        },
    )
    .unwrap();
    assert_eq!(prepared.kind, AssetKind::Audio);
    assert_eq!(prepared.variants, vec!["normalized".to_string()]);
    let stored = store_prepared(&dir, &prepared, &cc0_ctx("tone.wav")).unwrap();
    assert!((stored.record.audio_duration_secs - 0.25).abs() < 0.01);

    let gltf = fixture("rigged_anim.gltf");
    let model =
        inspect_and_prepare("rigged_anim.gltf", &gltf, None, &ImportOptions::default()).unwrap();
    assert_eq!(model.kind, AssetKind::Model);
    assert_eq!(model.rig_bones, 2);
    assert_eq!(model.animations.len(), 1);
    let stored_model = store_prepared(&dir, &model, &cc0_ctx("rigged_anim.gltf")).unwrap();
    assert_eq!(stored_model.record.rig_bones, 2);
    assert_eq!(stored_model.record.animations[0].name, "Walk");
    assert_eq!(stored_model.record.triangles, 1);
}

proptest! {
    #[test]
    fn fuzzed_bytes_error_cleanly_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let g = inspect_gltf(&bytes, "fuzz.gltf");
        if let Err(e) = g { prop_assert!(!e.code.is_empty() && !e.message_en.is_empty()); }
        let t = inspect_texture(&bytes, "fuzz.png");
        if let Err(e) = t { prop_assert!(!e.code.is_empty() && !e.message_fa.is_empty()); }
        let a = inspect_audio(&bytes, "fuzz.wav");
        if let Err(e) = a { prop_assert!(!e.code.is_empty() && !e.message_en.is_empty()); }
        let _ = extract_zip_files(&bytes, 4096);
    }

    #[test]
    fn random_licence_strings_classify_without_panicking(licence in ".*") {
        let v = classify_licence(&licence);
        let blocked = is_blocked_licence(&licence);
        prop_assert_eq!(blocked, v == LicenceVerdict::Blocked);
    }
}
