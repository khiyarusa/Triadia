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
        ] {
            fs::create_dir_all(dir.join(sub)).map_err(|e| e.to_string())?;
        }
        let json = ir::save_canonical(project).map_err(|e| e.to_string())?;
        atomic_write(
            &self.project_file(&project.id),
            format!("{json}\n").as_bytes(),
        )
        .map_err(|e| e.to_string())?;
        let manifest = serde_json::to_string_pretty(&serde_json::json!({
            "assets": project.assets,
        }))
        .map_err(|e| e.to_string())?;
        atomic_write(
            &dir.join("assets.manifest.json"),
            format!("{manifest}\n").as_bytes(),
        )
        .map_err(|e| e.to_string())?;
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
}
