use crate::datadir::{atomic_write, AppPaths};
use ir::types::Project;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub locale: String,
    pub template_origin: String,
    pub updated_at: u64,
    pub node_count: usize,
    pub preset: String,
}

pub struct ProjectStore {
    pub paths: AppPaths,
}

impl ProjectStore {
    pub fn new(paths: AppPaths) -> Self {
        Self { paths }
    }

    pub fn project_dir(&self, id: &str) -> PathBuf {
        self.paths.projects.join(format!("{id}.triadia"))
    }

    pub fn project_file(&self, id: &str) -> PathBuf {
        self.project_dir(id).join("project.ir.json")
    }

    pub fn create_project(&self, project: &Project) -> Result<(), String> {
        validate_id(&project.id)?;
        let dir = self.project_dir(&project.id);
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
        self.save(project)
    }

    pub fn create_blank(&self, name_fa: &str, name_en: &str) -> Result<Project, String> {
        self.create_from_template("blank", name_fa, name_en)
    }

    pub fn create_from_template(
        &self,
        template: &str,
        name_fa: &str,
        name_en: &str,
    ) -> Result<Project, String> {
        let id = format!("proj-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let project = match template {
            "" | "blank" => ir::blank_project(&id, name_fa, name_en),
            "slice" | "slice-v1" => ir::slice_project(&id, name_fa, name_en),
            other => return Err(format!("unknown template: {other}")),
        };
        self.create_project(&project)?;
        Ok(project)
    }

    /// Save the canonical IR plus derived strings mirrors. The canonical file
    /// is the single source of truth; strings/ mirrors are for convenience.
    pub fn save(&self, project: &Project) -> Result<(), String> {
        validate_id(&project.id)?;
        let dir = self.project_dir(&project.id);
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
        let json = ir::save_canonical(project).map_err(|e| e.to_string())?;
        atomic_write(
            &self.project_file(&project.id),
            format!("{json}\n").as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        asset_pipeline::sync_manifest(&dir, &project.assets)?;
        for (lang, map) in &project.strings {
            if !lang
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err(format!("invalid string locale key: {lang}"));
            }
            let body = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
            atomic_write(
                &dir.join("strings").join(format!("{lang}.json")),
                format!("{body}\n").as_bytes(),
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn load(&self, id: &str) -> Result<Project, String> {
        validate_id(id)?;
        let raw = fs::read_to_string(self.project_file(id))
            .map_err(|_| format!("project not found: {id}"))?;
        // Automatic backup before migrating a project written by an older maker.
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
            let ver = value
                .get("irVersion")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32)
                .or_else(|| {
                    value
                        .get("version")
                        .and_then(|v| v.as_u64())
                        .map(|v| v as u32)
                })
                .unwrap_or(0);
            if ver < ir::IR_SCHEMA_VERSION {
                let _ = self.write_backup_bytes(id, "pre-migration", raw.as_bytes());
            }
        }
        let project = ir::parse_project_bytes(raw.as_bytes()).map_err(|e| e.to_string())?;
        Ok(project)
    }

    pub fn load_with_issues(
        &self,
        id: &str,
    ) -> Result<(Project, Vec<ir::ValidationIssue>), String> {
        let project = self.load(id)?;
        let issues = ir::validate_project(&project);
        Ok((project, issues))
    }

    fn backups_dir(&self, id: &str) -> PathBuf {
        self.project_dir(id).join("backups")
    }

    fn write_backup_bytes(&self, id: &str, reason: &str, bytes: &[u8]) -> Result<String, String> {
        let dir = self.backups_dir(id);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let safe_reason: String = reason
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let name = format!("{safe_reason}-{stamp}.json");
        atomic_write(&dir.join(&name), bytes).map_err(|e| e.to_string())?;
        // Keep the newest 20 backups only.
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut files: Vec<(u64, PathBuf)> = entries
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    let t = e
                        .metadata()
                        .ok()?
                        .modified()
                        .ok()?
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()?
                        .as_millis() as u64;
                    Some((t, p))
                })
                .collect();
            files.sort_by(|a, b| b.0.cmp(&a.0));
            for (_, p) in files.into_iter().skip(20) {
                let _ = fs::remove_file(p);
            }
        }
        Ok(name)
    }

    /// Create a manual backup of the current project IR file.
    pub fn create_backup(&self, id: &str, reason: &str) -> Result<String, String> {
        validate_id(id)?;
        let raw = fs::read(self.project_file(id)).map_err(|e| e.to_string())?;
        self.write_backup_bytes(id, reason, &raw)
    }

    pub fn list_backups(&self, id: &str) -> Vec<(String, u64)> {
        let dir = self.backups_dir(id);
        let mut out: Vec<(String, u64)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("json") {
                    continue;
                }
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    let size = e.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push((name.to_string(), size));
                }
            }
        }
        out.sort_by(|a, b| b.0.cmp(&a.0));
        out
    }

    /// Restore a backup file; backs up the current state first and returns the
    /// restored (possibly migrated) project.
    pub fn restore_backup(&self, id: &str, name: &str) -> Result<Project, String> {
        validate_id(id)?;
        if name.contains('/')
            || name.contains('\\')
            || name.contains("..")
            || !name.ends_with(".json")
        {
            return Err("invalid backup name".into());
        }
        let path = self.backups_dir(id).join(name);
        let raw = fs::read(&path).map_err(|_| format!("backup not found: {name}"))?;
        let project = ir::parse_project_bytes(&raw).map_err(|e| e.to_string())?;
        if let Ok(current) = fs::read(self.project_file(id)) {
            let _ = self.write_backup_bytes(id, "pre-restore", &current);
        }
        self.save(&project)?;
        Ok(project)
    }

    /// Integrity report: IR parse/validation, asset files vs recorded hashes,
    /// manifest coverage, backup availability and licence completeness.
    pub fn integrity_report(&self, id: &str) -> serde_json::Value {
        let dir = self.project_dir(id);
        let project_path = self.project_file(id);
        let mut issues: Vec<serde_json::Value> = Vec::new();
        let raw = match fs::read(&project_path) {
            Ok(b) => Some(b),
            Err(e) => {
                issues.push(serde_json::json!({
                    "code": "PROJECT_FILE_UNREADABLE",
                    "severity": "error",
                    "messageFa": format!("فایل پروژه خونده نشد: {e}"),
                    "messageEn": format!("Could not read the project file: {e}"),
                }));
                None
            }
        };
        let mut project: Option<Project> = None;
        let mut ir_version = None;
        if let Some(bytes) = &raw {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) {
                ir_version = value.get("irVersion").and_then(|v| v.as_u64());
            }
            match ir::parse_project_bytes(bytes) {
                Ok(p) => {
                    for issue in ir::validate_project(&p) {
                        if matches!(issue.severity, ir::IssueSeverity::Error) {
                            issues.push(serde_json::json!({
                                "code": issue.code,
                                "severity": "error",
                                "nodeId": issue.node_id,
                                "messageFa": issue.message_fa,
                                "messageEn": issue.message_en,
                            }));
                        }
                    }
                    project = Some(p);
                }
                Err(e) => {
                    issues.push(serde_json::json!({
                        "code": "PROJECT_CORRUPT",
                        "severity": "error",
                        "messageFa": format!("فایل پروژه خراب یا ناخواناست: {}", e.message_fa()),
                        "messageEn": format!("Project file is corrupt or unreadable: {}", e.message_en()),
                    }));
                }
            }
        }
        let manifest = asset_pipeline::load_manifest(&dir);
        let mut checked_assets = 0usize;
        let mut ok_assets = 0usize;
        if let Some(p) = &project {
            for asset in &p.assets {
                checked_assets += 1;
                let rec = manifest.records.get(&asset.id);
                let rel = asset.path.trim_start_matches('/');
                let file_ok = !rel.contains("..")
                    && dir.join(rel).is_file()
                    && fs::read(dir.join(rel))
                        .map(|b| asset_pipeline::sha256_hex(&b) == asset.hash)
                        .unwrap_or(false);
                if !file_ok {
                    issues.push(serde_json::json!({
                        "code": "ASSET_FILE_MISMATCH",
                        "severity": "error",
                        "assetId": asset.id,
                        "messageFa": format!("فایل دارایی «{}» پیدا نشد یا هشش با رکورد نمی‌خونه.", asset.original_name),
                        "messageEn": format!("Asset file for \"{}\" is missing or its hash does not match.", asset.original_name),
                    }));
                }
                if rec.is_none() {
                    issues.push(serde_json::json!({
                        "code": "ASSET_RECORD_MISSING",
                        "severity": "warning",
                        "assetId": asset.id,
                        "messageFa": format!("رکورد منبع/مجوز دارایی «{}» در manifest نیست.", asset.original_name),
                        "messageEn": format!("Provenance record for asset \"{}\" is missing from the manifest.", asset.original_name),
                    }));
                }
                if file_ok && rec.is_some() {
                    ok_assets += 1;
                }
            }
        }
        let backups = self.list_backups(id);
        serde_json::json!({
            "projectId": id,
            "ok": issues.iter().all(|i| i["severity"] != "error"),
            "irVersion": ir_version,
            "supportedIrVersion": ir::IR_SCHEMA_VERSION,
            "downgradeRejected": ir_version.map(|v| v as u32 > ir::IR_SCHEMA_VERSION).unwrap_or(false),
            "checkedAssets": checked_assets,
            "okAssets": ok_assets,
            "issues": issues,
            "backups": backups.iter().map(|(n, b)| serde_json::json!({"name": n, "bytes": b})).collect::<Vec<_>>(),
            "parsed": project.is_some(),
        })
    }

    /// Repair safe issues: restore latest valid backup if IR is corrupt,
    /// rebuild missing manifest records from IR AssetRefs, clean temp files.
    pub fn repair_project(&self, id: &str) -> serde_json::Value {
        let mut actions: Vec<serde_json::Value> = Vec::new();
        let dir = self.project_dir(id);
        let mut parsed = fs::read(self.project_file(id))
            .ok()
            .and_then(|b| ir::parse_project_bytes(&b).ok());
        if parsed.is_none() {
            for (name, _) in self.list_backups(id) {
                if let Ok(project) = self.restore_backup(id, &name) {
                    actions.push(serde_json::json!({
                        "action": "restore_backup",
                        "backup": name,
                        "messageFa": format!("پروژهٔ خراب از پشتیبان «{name}» بازیابی شد."),
                        "messageEn": format!("Corrupt project restored from backup \"{name}\"."),
                    }));
                    parsed = Some(project);
                    break;
                }
            }
        }
        if let Some(project) = parsed {
            let mut manifest = asset_pipeline::load_manifest(&dir);
            let mut repaired_records = 0usize;
            for asset in &project.assets {
                if !manifest.records.contains_key(&asset.id) {
                    let rec = asset_pipeline::store::ProvenanceRecord {
                        asset_id: asset.id.clone(),
                        display_name: if asset.original_name.is_empty() {
                            asset.id.clone()
                        } else {
                            asset.original_name.clone()
                        },
                        kind: format!("{:?}", asset.kind).to_lowercase(),
                        source: "rebuilt from project IR".into(),
                        source_url: asset.source_url.clone(),
                        author: asset.author.clone(),
                        licence: asset.licence.clone(),
                        licence_url: asset.licence_url.clone(),
                        licence_evidence: "rebuilt from AssetRef during integrity repair".into(),
                        retrieved_at: asset.retrieved_at.clone(),
                        sha256: asset.hash.clone(),
                        original_name: asset.original_name.clone(),
                        format: asset.path.rsplit('.').next().unwrap_or("").to_string(),
                        verification: "repaired".into(),
                        attribution: if asset.licence.to_lowercase().contains("cc0") {
                            "none required (CC0 1.0 Universal)".into()
                        } else {
                            format!(
                                "{} — {} ({})",
                                asset.original_name, asset.author, asset.licence
                            )
                        },
                        ..Default::default()
                    };
                    manifest.records.insert(asset.id.clone(), rec);
                    repaired_records += 1;
                }
            }
            if repaired_records > 0 {
                let _ = asset_pipeline::store::write_manifest(&dir, &manifest);
                actions.push(serde_json::json!({
                    "action": "rebuild_manifest_records",
                    "count": repaired_records,
                    "messageFa": format!("{repaired_records} رکورد منبع/مجوز از روی IR بازسازی شد."),
                    "messageEn": format!("{repaired_records} provenance record(s) were rebuilt from IR."),
                }));
            }
        }
        // Clean only rebuildable temp files inside the project data dir.
        let mut cleaned = 0u64;
        let mut stack = vec![dir.clone()];
        while let Some(d) = stack.pop() {
            if let Ok(rd) = fs::read_dir(&d) {
                for e in rd.flatten() {
                    let p = e.path();
                    let is_dir = p.is_dir();
                    let name = p.file_name().and_then(|n| n.to_str());
                    if is_dir && name != Some("assets") {
                        stack.push(p);
                    } else if !is_dir
                        && name.is_some_and(|n| n.ends_with(".tmp"))
                        && fs::remove_file(&p).is_ok()
                    {
                        cleaned += 1;
                    }
                }
            }
        }
        if cleaned > 0 {
            actions.push(serde_json::json!({
                "action": "clean_temp_files",
                "count": cleaned,
                "messageFa": format!("{cleaned} فایل موقت پاک شد."),
                "messageEn": format!("{cleaned} temporary file(s) cleaned."),
            }));
        }
        serde_json::json!({
            "repaired": actions,
            "report": self.integrity_report(id),
        })
    }

    pub fn list(&self) -> Vec<ProjectSummary> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(&self.paths.projects) else {
            return out;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let file = path.join("project.ir.json");
            if let Ok(raw) = fs::read_to_string(&file) {
                if let Ok(project) = ir::parse_project_bytes(raw.as_bytes()) {
                    let updated_at = fs::metadata(&file)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let node_count = project.scenes.iter().map(|s| s.nodes.len()).sum();
                    out.push(ProjectSummary {
                        id: project.id,
                        name_fa: project.name_fa,
                        name_en: project.name_en,
                        locale: project
                            .strings
                            .get("fa")
                            .and_then(|m| m.get("game.title"))
                            .map(|_| "fa".to_string())
                            .unwrap_or_else(|| "fa".to_string()),
                        template_origin: project.template_origin,
                        updated_at,
                        node_count,
                        preset: format!("{:?}", project.settings.preset).to_lowercase(),
                    });
                }
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 64
        || id.contains('/')
        || id.contains('\\')
        || id.contains("..")
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid project id".into());
    }
    Ok(())
}

/// Stage 00/01 acceptance smoke: boot the core, create a blank project, save it,
/// reopen it and verify the canonical IR is identical.
pub fn headless_smoke(data_dir: &Path) -> Result<String, String> {
    let paths = AppPaths::new(data_dir);
    paths.ensure_layout().map_err(|e| e.to_string())?;
    let store = ProjectStore::new(paths);
    let created = store.create_blank("بازی تازه", "New game")?;
    let reopened = store.load(&created.id)?;
    if reopened != created {
        return Err("reopened project differs from created project".into());
    }
    let first = ir::canonical_json(&created).map_err(|e| e.to_string())?;
    store.save(&reopened)?;
    let second = fs::read_to_string(store.project_file(&created.id))
        .map_err(|e| e.to_string())?
        .trim_end()
        .to_string();
    if first != second {
        return Err("save -> load -> save canonical bytes drifted".into());
    }
    Ok(format!(
        "smoke ok: created, saved and reopened {}",
        created.id
    ))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutState {
    pub version: u32,
    #[serde(default)]
    pub dock: String,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default)]
    pub left_collapsed: bool,
    #[serde(default)]
    pub theme: String,
}

impl LayoutState {
    pub fn default_layout() -> Self {
        Self {
            version: 1,
            dock: "scene".into(),
            sidebar_collapsed: false,
            left_collapsed: false,
            theme: "dark".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_project_save_reopen_is_identical() {
        let dir = std::env::temp_dir().join(format!("triadia-smoke-{}", uuid::Uuid::new_v4()));
        let out = headless_smoke(&dir).expect("smoke passes");
        assert!(out.starts_with("smoke ok"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn layout_version_written_once() {
        let dir = std::env::temp_dir().join(format!("triadia-layout-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::new(&dir);
        let first = paths.ensure_layout().unwrap();
        assert!(first.is_some());
        let second = paths.ensure_layout().unwrap();
        assert!(second.is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_project_ids_are_rejected() {
        assert!(validate_id("../evil").is_err());
        assert!(validate_id("a/b").is_err());
        assert!(validate_id("ok-id_1").is_ok());
    }

    #[test]
    fn stage40_backup_before_migration_bundle_hash_repair_and_storage() {
        use crate::bundle;
        use crate::storage;
        let dir = std::env::temp_dir().join(format!("triadia-s40-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::new(&dir);
        paths.ensure_layout().unwrap();
        let store = ProjectStore::new(paths.clone());
        // Legacy v0 project in store: load migrates and writes a pre-migration backup.
        let pdir = store.project_dir("proj-legacy-1");
        fs::create_dir_all(&pdir).unwrap();
        let v0 = include_str!("../../ir/fixtures/v0_legacy.json");
        fs::write(store.project_file("proj-legacy-1"), v0.as_bytes()).unwrap();
        let migrated = store.load("proj-legacy-1").unwrap();
        assert_eq!(migrated.ir_version, ir::IR_SCHEMA_VERSION);
        let backups = store.list_backups("proj-legacy-1");
        assert!(backups.iter().any(|(n, _)| n.starts_with("pre-migration-")));
        assert_eq!(
            ir::content_hash(&migrated).unwrap().trim(),
            include_str!("../../ir/fixtures/v0_legacy.hash").trim()
        );
        // Manual backup + restore.
        let bname = store.create_backup("proj-legacy-1", "manual").unwrap();
        assert!(store
            .list_backups("proj-legacy-1")
            .iter()
            .any(|(n, _)| n == &bname));
        // Integrity report healthy for migrated project.
        let rep = store.integrity_report("proj-legacy-1");
        assert_eq!(rep["ok"], true, "{rep}");
        // Corrupt project file, repair restores latest backup.
        fs::write(store.project_file("proj-legacy-1"), b"{not json").unwrap();
        let bad = store.integrity_report("proj-legacy-1");
        assert_eq!(bad["ok"], false);
        assert!(bad["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["code"] == "PROJECT_CORRUPT"));
        let fixed = store.repair_project("proj-legacy-1");
        assert!(fixed["report"]["ok"].as_bool().unwrap(), "{fixed}");
        // Current slice project with a real CC0 asset: bundle roundtrip identity.
        let project = ir::slice_project("bundle-proj", "بسته", "Bundle");
        store.create_project(&project).unwrap();
        let png = fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../asset-pipeline/fixtures/material_set/albedo.png"),
        )
        .unwrap();
        let opts = asset_pipeline::ImportOptions::default();
        let prepared =
            asset_pipeline::inspect_and_prepare("albedo.png", &png, Some("texture"), &opts)
                .unwrap();
        let ctx = asset_pipeline::InstallContext {
            source: "Poly Haven".into(),
            source_url: "https://polyhaven.com/a/test".into(),
            author: "Tester".into(),
            licence: "CC0 1.0 Universal".into(),
            licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            licence_evidence: "fixture".into(),
            retrieved_at: "2026-12-29".into(),
            original_name: "albedo.png".into(),
            kind_hint: Some("texture".into()),
        };
        let stored =
            asset_pipeline::store_prepared(&store.project_dir("bundle-proj"), &prepared, &ctx)
                .unwrap();
        let mut with_asset = project.clone();
        with_asset.assets.push(stored.asset.clone());
        asset_pipeline::save_record(&store.project_dir("bundle-proj"), &stored.record).unwrap();
        store.save(&with_asset).unwrap();
        let hash = ir::content_hash(&with_asset).unwrap();
        // A secret-looking file in the project folder is never bundled.
        fs::write(
            store.project_dir("bundle-proj").join("private.key"),
            b"SECRET",
        )
        .unwrap();
        let bytes = bundle::export_bundle(&store, "bundle-proj").unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("SECRET"));
        let files = asset_pipeline::zip::extract_zip_files(&bytes, 10_000_000).unwrap();
        let names: Vec<String> = files.iter().map(|(n, _)| n.clone()).collect();
        assert!(names.contains(&"project.ir.json".to_string()));
        assert!(names.contains(&"assets.manifest.json".to_string()));
        assert!(names.iter().any(|n| n.starts_with("assets/")));
        assert!(!names.iter().any(|n| n.contains(".key")
            || n.starts_with(".triadia/")
            || n.starts_with("generated/")));
        // Import into a fresh data dir reproduces exact content hash.
        let dir2 =
            std::env::temp_dir().join(format!("triadia-s40-import-{}", uuid::Uuid::new_v4()));
        let paths2 = AppPaths::new(&dir2);
        paths2.ensure_layout().unwrap();
        let store2 = ProjectStore::new(paths2.clone());
        let (imported, actions, ihash) = bundle::import_bundle(&store2, &bytes).unwrap();
        assert_eq!(ihash, hash);
        assert_eq!(ir::content_hash(&imported).unwrap(), hash);
        assert!(actions.len() >= 2);
        assert_eq!(store2.integrity_report("bundle-proj")["ok"], true);
        // Corrupted bundle (hash mismatch) is rejected and creates nothing.
        let mut bad_bundle = asset_pipeline::zip::extract_zip_files(&bytes, 10_000_000).unwrap();
        for (n, b) in &mut bad_bundle {
            if n == "project.ir.json" {
                b.extend_from_slice(b" ");
            }
        }
        let dir3 = std::env::temp_dir().join(format!("triadia-s40-bad-{}", uuid::Uuid::new_v4()));
        let paths3 = AppPaths::new(&dir3);
        paths3.ensure_layout().unwrap();
        let store3 = ProjectStore::new(paths3);
        let mut out = Vec::new();
        crate::export::write_zip_store_to_vec(&mut out, &bad_bundle);
        assert!(bundle::import_bundle(&store3, &out).is_err());
        assert!(!store3.project_file("bundle-proj").exists());
        // Missing manifest record repaired from IR.
        let manifest_path = asset_pipeline::store::manifest_path(&store.project_dir("bundle-proj"));
        let mut manifest = asset_pipeline::load_manifest(&store.project_dir("bundle-proj"));
        manifest.records.clear();
        asset_pipeline::store::write_manifest(&store.project_dir("bundle-proj"), &manifest)
            .unwrap();
        assert_eq!(store.integrity_report("bundle-proj")["ok"], true); // missing record is a warning
        let repair = store.repair_project("bundle-proj");
        assert!(repair["repaired"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["action"] == "rebuild_manifest_records"));
        assert!(
            !manifest_path.exists()
                || asset_pipeline::load_manifest(&store.project_dir("bundle-proj"))
                    .records
                    .len()
                    == 1
        );
        // Crash-injection: a failed atomic save must leave the last good project intact.
        let tmp_path = store.project_file("bundle-proj").with_extension("json.tmp");
        fs::create_dir_all(&tmp_path).unwrap();
        let mut unsaved = with_asset.clone();
        unsaved.name_en = "Should not persist".into();
        assert!(store.save(&unsaved).is_err());
        let still = store.load("bundle-proj").unwrap();
        assert_eq!(ir::content_hash(&still).unwrap(), hash);
        fs::remove_dir_all(&tmp_path).unwrap();
        // Repair removes orphaned .tmp files but never project data.
        fs::write(&tmp_path, b"{partial").unwrap();
        let repair_tmp = store.repair_project("bundle-proj");
        assert!(repair_tmp["repaired"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["action"] == "clean_temp_files"));
        assert!(!tmp_path.exists());
        assert!(store.project_file("bundle-proj").exists());
        // Storage audit + cleanup touches only rebuildable cache.
        fs::create_dir_all(paths.cache.join("registry_thumbs")).unwrap();
        fs::write(paths.cache.join("registry_thumbs/x.img"), vec![0u8; 4096]).unwrap();
        fs::write(store.project_dir("bundle-proj").join("keep.txt"), b"keep").unwrap();
        let before = storage::storage_report(&paths);
        assert!(before["cleanableCacheBytes"].as_u64().unwrap() >= 4096);
        let (freed, removed) = storage::cleanup_cache(&paths).unwrap();
        assert!(freed >= 4096 && removed.contains(&"registry_thumbs".to_string()));
        assert!(store.project_file("bundle-proj").exists());
        assert!(store.project_dir("bundle-proj").join("keep.txt").exists());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
        let _ = fs::remove_dir_all(&dir3);
    }
}
