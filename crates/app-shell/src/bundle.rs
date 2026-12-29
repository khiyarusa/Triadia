//! Stage 40: portable project bundles (project IR + content-addressed assets +
//! provenance/licence records). Whitelisted contents only: no exports,
//! generated code, logs, audit, config or key/keystore files are ever bundled.

use crate::datadir::atomic_write;
use crate::projects::ProjectStore;
use ir::types::Project;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;

pub const BUNDLE_FORMAT: &str = "triadia-bundle-v1";

pub fn export_bundle(store: &ProjectStore, id: &str) -> Result<Vec<u8>, String> {
    let project = store.load(id)?;
    let dir = store.project_dir(id);
    let project_json = ir::save_canonical(&project).map_err(|e| e.to_string())?;
    let project_hash = ir::content_hash(&project).map_err(|e| e.to_string())?;
    let manifest = asset_pipeline::load_manifest(&dir);
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    let report = asset_pipeline::report::build_licence_report(&project, &manifest.records);
    let licence_json = asset_pipeline::report::licence_report_json(&report);
    let licence_txt = asset_pipeline::report::licence_report_text(&report);
    let mut entries: Vec<(String, Vec<u8>)> = vec![
        ("project.ir.json".into(), project_json.into_bytes()),
        ("assets.manifest.json".into(), manifest_json.into_bytes()),
        ("licence-report.json".into(), licence_json.into_bytes()),
        ("LICENCE-REPORT.txt".into(), licence_txt.into_bytes()),
    ];
    for asset in &project.assets {
        let rel = asset.path.trim_start_matches('/');
        if rel.contains("..") || rel.contains('\\') || !rel.starts_with("assets/") {
            return Err(format!("unsafe asset path in project: {rel}"));
        }
        let bytes = fs::read(dir.join(rel))
            .map_err(|_| format!("asset file missing for bundle: {}", asset.original_name))?;
        let sha = asset_pipeline::sha256_hex(&bytes);
        if sha != asset.hash {
            return Err(format!(
                "asset hash mismatch before bundling: {}",
                asset.original_name
            ));
        }
        entries.push((rel.to_string(), bytes));
    }
    let bundle_manifest = json!({
        "format": BUNDLE_FORMAT,
        "product": ir::PRODUCT_NAME,
        "projectId": project.id,
        "irVersion": project.ir_version,
        "createdWith": project.created_with,
        "projectHash": project_hash,
        "assets": project.assets.len(),
        "entries": entries.iter().map(|(p, b)| json!({"path": p, "bytes": b.len(), "sha256": asset_pipeline::sha256_hex(b)})).collect::<Vec<_>>(),
        "excluded": [".triadia/", "config/", "exports/", "generated/", "backups/", "*.log", "*.key", "*.pem", "*keystore*"],
    });
    entries.insert(
        0,
        (
            "bundle.json".into(),
            format!(
                "{}\n",
                serde_json::to_string_pretty(&bundle_manifest).unwrap_or_default()
            )
            .into_bytes(),
        ),
    );
    let mut out = Vec::new();
    crate::export::write_zip_store_to_vec(&mut out, &entries);
    Ok(out)
}

/// Import a bundle atomically: validate manifest + all hashes before touching
/// project data; backup any existing project; reproduce IR content hash.
pub fn import_bundle(
    store: &ProjectStore,
    bytes: &[u8],
) -> Result<(Project, Vec<String>, String), String> {
    let files = asset_pipeline::zip::extract_zip_files(bytes, 500 * 1024 * 1024)
        .map_err(|e| format!("{}{}", e.message_fa, e.message_en))?;
    let map: BTreeMap<String, Vec<u8>> = files.into_iter().collect();
    let manifest_raw = map
        .get("bundle.json")
        .ok_or_else(|| "bundle.json is missing; not a Triadia bundle".to_string())?;
    let manifest: Value =
        serde_json::from_slice(manifest_raw).map_err(|e| format!("bundle.json is invalid: {e}"))?;
    if manifest.get("format").and_then(|v| v.as_str()) != Some(BUNDLE_FORMAT) {
        return Err(format!(
            "unsupported bundle format; expected {BUNDLE_FORMAT}"
        ));
    }
    let project_raw = map
        .get("project.ir.json")
        .ok_or_else(|| "bundle is missing project.ir.json".to_string())?;
    let project = ir::parse_project_bytes(project_raw)
        .map_err(|e| format!("bundle project IR is invalid: {}", e.message_en()))?;
    let expected_hash = manifest
        .get("projectHash")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let got_hash = ir::content_hash(&project).map_err(|e| e.to_string())?;
    if !expected_hash.is_empty() && expected_hash != got_hash {
        return Err("bundle project hash does not match bundle.json".into());
    }
    // Verify every listed entry hash matches.
    if let Some(entries) = manifest.get("entries").and_then(|v| v.as_array()) {
        for e in entries {
            let path = e.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() || path.contains("..") || path.starts_with('/') {
                return Err(format!("unsafe bundle entry path: {path}"));
            }
            if path.starts_with(".triadia/")
                || path.starts_with("config/")
                || path.starts_with("exports/")
                || path.starts_with("generated/")
                || path.ends_with(".key")
                || path.ends_with(".pem")
            {
                return Err(format!("bundle contains forbidden path: {path}"));
            }
            let data = map
                .get(path)
                .ok_or_else(|| format!("bundle is missing listed entry: {path}"))?;
            let expected = e.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
            if !expected.is_empty() && asset_pipeline::sha256_hex(data) != expected {
                return Err(format!("bundle entry hash mismatch: {path}"));
            }
        }
    }
    // Validate assets exist and match AssetRef hashes before writing anything.
    for asset in &project.assets {
        let rel = asset.path.trim_start_matches('/');
        if rel.contains("..") || rel.contains('\\') || !rel.starts_with("assets/") {
            return Err(format!("unsafe asset path in bundle project: {rel}"));
        }
        let data = map
            .get(rel)
            .ok_or_else(|| format!("bundle is missing asset file: {}", asset.original_name))?;
        if asset_pipeline::sha256_hex(data) != asset.hash {
            return Err(format!(
                "bundle asset hash mismatch: {}",
                asset.original_name
            ));
        }
    }
    let id = project.id.clone();
    let dir = store.project_dir(&id);
    if store.project_file(&id).exists() {
        let _ = store.create_backup(&id, "pre-bundle-import");
    }
    let mut created: Vec<std::path::PathBuf> = Vec::new();
    let mut actions: Vec<String> = Vec::new();
    for sub in [
        "assets",
        "strings",
        "thumbnails",
        "generated",
        "exports",
        ".triadia",
        "backups",
    ] {
        fs::create_dir_all(dir.join(sub)).map_err(|e| e.to_string())?;
    }
    for asset in &project.assets {
        let rel = asset.path.trim_start_matches('/');
        let target = dir.join(rel);
        if !target.exists() {
            if let Err(e) = atomic_write(&target, map.get(rel).unwrap()) {
                for p in &created {
                    let _ = fs::remove_file(p);
                }
                return Err(format!("failed writing asset: {e}"));
            }
            created.push(target);
        }
        actions.push(format!("asset {}", asset.original_name));
    }
    // Merge provenance records from bundle manifest.
    if let Some(raw) = map.get("assets.manifest.json") {
        if let Ok(parsed) = serde_json::from_slice::<asset_pipeline::AssetManifest>(raw) {
            let mut current = asset_pipeline::load_manifest(&dir);
            for (aid, rec) in parsed.records {
                if project.assets.iter().any(|a| a.id == aid) {
                    current.records.insert(aid, rec);
                }
            }
            let _ = asset_pipeline::store::write_manifest(&dir, &current);
        }
    }
    store.save(&project)?;
    let loaded = store.load(&id)?;
    let loaded_hash = ir::content_hash(&loaded).map_err(|e| e.to_string())?;
    if loaded_hash != got_hash {
        return Err("imported project hash differs from bundle".into());
    }
    actions.push(format!("project {} restored", id));
    Ok((loaded, actions, loaded_hash))
}
