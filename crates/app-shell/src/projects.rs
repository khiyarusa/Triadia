use crate::datadir::{atomic_write, AppPaths};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Minimal persisted project shape for stage 00. Stage 01 replaces the body
/// with the full versioned IR document while keeping the folder layout.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapProject {
    pub schema_version: u32,
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub locale: String,
    pub scenes: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub locale: String,
    pub updated_at: u64,
    pub node_count: usize,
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

    pub fn create_blank(&self, name_fa: &str, name_en: &str) -> Result<BootstrapProject, String> {
        let id = format!("proj-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let project = BootstrapProject {
            schema_version: 1,
            id: id.clone(),
            name_fa: name_fa.to_string(),
            name_en: name_en.to_string(),
            locale: "fa".to_string(),
            scenes: Vec::new(),
        };
        self.save(&project)?;
        Ok(project)
    }

    pub fn save(&self, project: &BootstrapProject) -> Result<(), String> {
        if project.id.is_empty()
            || project.id.len() > 64
            || project.id.contains('/')
            || project.id.contains('\\')
        {
            return Err("invalid project id".into());
        }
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
        let json = serde_json::to_string_pretty(project).map_err(|e| e.to_string())?;
        atomic_write(&self.project_file(&project.id), json.as_bytes())
            .map_err(|e| e.to_string())?;
        atomic_write(
            &dir.join("assets.manifest.json"),
            b"{\n  \"assets\": []\n}\n",
        )
        .map_err(|e| e.to_string())?;
        for lang in ["fa", "en"] {
            let p = dir.join("strings").join(format!("{lang}.json"));
            if !p.exists() {
                atomic_write(&p, b"{}\n").map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn load(&self, id: &str) -> Result<BootstrapProject, String> {
        let raw = fs::read_to_string(self.project_file(id))
            .map_err(|_| format!("project not found: {id}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("corrupt project file: {e}"))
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
                if let Ok(project) = serde_json::from_str::<BootstrapProject>(&raw) {
                    let updated_at = fs::metadata(&file)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let node_count = project
                        .scenes
                        .iter()
                        .map(|s| {
                            s.get("nodes")
                                .and_then(|n| n.as_array())
                                .map(|a| a.len())
                                .unwrap_or(0)
                        })
                        .sum();
                    out.push(ProjectSummary {
                        id: project.id,
                        name_fa: project.name_fa,
                        name_en: project.name_en,
                        locale: project.locale,
                        updated_at,
                        node_count,
                    });
                }
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        out
    }
}

/// Stage 00 acceptance smoke: boot the core, create a blank project, save it,
/// reopen it and verify it is identical.
pub fn headless_smoke(data_dir: &Path) -> Result<String, String> {
    let paths = AppPaths::new(data_dir);
    paths.ensure_layout().map_err(|e| e.to_string())?;
    let store = ProjectStore::new(paths);
    let created = store.create_blank("بازی تازه", "New game")?;
    let saved_again = store.load(&created.id)?;
    if saved_again != created {
        return Err("reopened project differs from created project".into());
    }
    store.save(&saved_again)?;
    let reopened = store.load(&created.id)?;
    if reopened != created {
        return Err("save-after-reopen not identical".into());
    }
    Ok(format!(
        "smoke ok: created, saved and reopened {}",
        created.id
    ))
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
}
