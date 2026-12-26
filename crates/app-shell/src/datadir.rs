use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const LAYOUT_VERSION: u32 = 1;
pub const LAYOUT_FILE: &str = "layout.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LayoutMarker {
    pub version: u32,
}

/// Crash-safe app data directories with a versioned layout and a first-run
/// migration hook. Nothing here is shared with project folders.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub projects: PathBuf,
    pub cache: PathBuf,
    pub logs: PathBuf,
    pub config: PathBuf,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            projects: root.join("projects"),
            cache: root.join("cache"),
            logs: root.join("logs"),
            config: root.join("config"),
            root,
        }
    }

    pub fn default_location() -> Self {
        if let Ok(dir) = std::env::var("TRIADIA_DATA_DIR") {
            return Self::new(dir);
        }
        let base = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .ok()
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join(".local/share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(base.join("triadia"))
    }

    /// Create directories, write the first-run layout marker, or migrate an
    /// older layout. Returns a human-readable migration note when it moved.
    pub fn ensure_layout(&self) -> std::io::Result<Option<String>> {
        for dir in [
            &self.root,
            &self.projects,
            &self.cache,
            &self.logs,
            &self.config,
        ] {
            fs::create_dir_all(dir)?;
        }
        let marker_path = self.root.join(LAYOUT_FILE);
        let mut note = None;
        let marker = if marker_path.exists() {
            let raw = fs::read_to_string(&marker_path)?;
            serde_json::from_str::<LayoutMarker>(&raw).unwrap_or(LayoutMarker { version: 0 })
        } else {
            note = Some(format!("created data layout v{LAYOUT_VERSION}"));
            LayoutMarker {
                version: LAYOUT_VERSION,
            }
        };
        let mut marker = marker;
        if marker.version < LAYOUT_VERSION {
            // First-run / legacy migration stub: v0 folders had no config dir.
            fs::create_dir_all(&self.config)?;
            if marker.version == 0 && self.root.join("config").exists() {
                note = Some(format!(
                    "migrated data layout v{} -> v{LAYOUT_VERSION}",
                    marker.version
                ));
            }
            marker.version = LAYOUT_VERSION;
        }
        if marker.version > LAYOUT_VERSION {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "data layout v{} is newer than this app (v{LAYOUT_VERSION})",
                    marker.version
                ),
            ));
        }
        let serialized = serde_json::to_string_pretty(&marker).unwrap_or_default();
        if !marker_path.exists()
            || fs::read_to_string(&marker_path).unwrap_or_default() != serialized
        {
            atomic_write(&marker_path, serialized.as_bytes())?;
        }
        Ok(note)
    }

    pub fn log_file(&self) -> PathBuf {
        self.logs.join("app.log")
    }
}

/// Write to a sibling temp file and rename so a crash never leaves a half file.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("file")
    ));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)?;
    Ok(())
}
