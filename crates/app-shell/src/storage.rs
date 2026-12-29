//! Stage 40: storage audit and cache-only cleanup. Project data, backups,
//! logs and config are never touched by cleanup.

use crate::datadir::AppPaths;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(rd) = fs::read_dir(path) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                total += dir_size(&p);
            } else if let Ok(m) = e.metadata() {
                total += m.len();
            }
        }
    }
    total
}

pub fn storage_report(paths: &AppPaths) -> Value {
    let projects = dir_size(&paths.projects);
    let cache = dir_size(&paths.cache);
    let logs = dir_size(&paths.logs);
    let config = dir_size(&paths.config);
    let mut project_list: Vec<Value> = Vec::new();
    let mut backup_bytes = 0u64;
    if let Ok(rd) = fs::read_dir(&paths.projects) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let bytes = dir_size(&p);
            let backups = dir_size(&p.join("backups"));
            backup_bytes += backups;
            project_list.push(json!({"id": name, "bytes": bytes, "backupBytes": backups}));
        }
    }
    let cleanable = ["registry_thumbs", "previews", "downloads", "registry_audio"]
        .iter()
        .map(|sub| dir_size(&paths.cache.join(sub)))
        .sum::<u64>();
    json!({
        "projectsBytes": projects,
        "backupBytes": backup_bytes,
        "cacheBytes": cache,
        "cleanableCacheBytes": cleanable,
        "logsBytes": logs,
        "configBytes": config,
        "totalBytes": projects + cache + logs + config,
        "projects": project_list,
        "separationNoteFa": "پروژه‌ها و پشتیبان‌ها جدا از کش و لاگ نگه داشته می‌شن؛ پاک‌سازی فقط زیرپوشه‌های کش قابل‌ساخت را حذف می‌کنه.",
        "separationNoteEn": "Projects and backups live separately from cache/logs; cleanup only removes rebuildable cache subfolders.",
    })
}

pub fn cleanup_cache(paths: &AppPaths) -> Result<(u64, Vec<String>), String> {
    let mut freed = 0u64;
    let mut removed = Vec::new();
    for sub in ["registry_thumbs", "previews", "downloads", "registry_audio"] {
        let dir = paths.cache.join(sub);
        if dir.exists() {
            let size = dir_size(&dir);
            fs::remove_dir_all(&dir).map_err(|e| format!("could not clean cache/{sub}: {e}"))?;
            freed += size;
            removed.push(sub.to_string());
        }
    }
    Ok((freed, removed))
}
