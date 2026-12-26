use crate::error::{BusError, BusResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// One persisted audit record: who (user/agent), what (commands + labels),
/// when, agent token cost, and whether the change is reversible.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub id: String,
    pub transaction_id: String,
    pub timestamp_ms: u64,
    pub actor_kind: String,
    pub tool: Option<String>,
    pub label_fa: String,
    pub label_en: String,
    pub command_kinds: Vec<String>,
    pub token_cost: Option<u64>,
    pub reversible: bool,
    pub before_hash: String,
    pub after_hash: String,
    pub parent_transaction_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuditLog {
    path: Option<PathBuf>,
    entries: Vec<AuditEntry>,
}

impl AuditLog {
    pub fn new(path: Option<PathBuf>) -> BusResult<Self> {
        let entries = match &path {
            Some(p) => load_entries(p)?,
            None => Vec::new(),
        };
        Ok(Self { path, entries })
    }

    pub fn entries(&self) -> &[AuditEntry] {
        &self.entries
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn set_path(&mut self, path: Option<PathBuf>) -> BusResult<()> {
        self.entries = match &path {
            Some(p) => load_entries(p)?,
            None => Vec::new(),
        };
        self.path = path;
        Ok(())
    }

    /// Persist first, then keep the entry in memory. Atomic rename so a crash
    /// never leaves a half-written audit line.
    pub fn append(&mut self, entry: AuditEntry) -> BusResult<()> {
        let mut next = self.entries.clone();
        next.push(entry);
        if let Some(path) = &self.path {
            write_entries(path, &next)?;
        }
        self.entries = next;
        Ok(())
    }
}

fn load_entries(path: &Path) -> BusResult<Vec<AuditEntry>> {
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_e) => {
            return Err(BusError::new(
                "AUDIT_READ_FAILED",
                format!("خواندن گزارش رویدادها از {} نشد.", path.display()),
                format!("Could not read the audit log at {}.", path.display()),
                "اجازهٔ خواندن پوشهٔ پروژه رو بررسی کن.",
                "Check that the project folder is readable.",
            ));
        }
    };
    let mut entries = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // A corrupted audit line must never corrupt the project; skip it.
        if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
            entries.push(entry);
        }
    }
    Ok(entries)
}

fn write_entries(path: &Path, entries: &[AuditEntry]) -> BusResult<()> {
    let mut body = String::new();
    for entry in entries {
        let line = serde_json::to_string(entry).map_err(|e| {
            BusError::new(
                "AUDIT_SERIALIZE_FAILED",
                format!("نوشتن گزارش رویدادها نشد: {e}"),
                format!("Could not serialize the audit log: {e}"),
                "دوباره تلاش کن.",
                "Try again.",
            )
        })?;
        body.push_str(&line);
        body.push('\n');
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            BusError::new(
                "AUDIT_WRITE_FAILED",
                format!("پوشهٔ گزارش رویدادها ساخته نشد: {e}"),
                format!("Could not create the audit log folder: {e}"),
                "دسترسی نوشتن پوشهٔ پروژه رو بررسی کن.",
                "Check write access to the project folder.",
            )
        })?;
    }
    let tmp = path.with_extension("jsonl.tmp");
    fs::write(&tmp, body.as_bytes()).map_err(|e| {
        BusError::new(
            "AUDIT_WRITE_FAILED",
            format!("نوشتن گزارش رویدادها نشد: {e}"),
            format!("Could not write the audit log: {e}"),
            "دسترسی نوشتن پوشهٔ پروژه رو بررسی کن.",
            "Check write access to the project folder.",
        )
    })?;
    fs::rename(&tmp, path).map_err(|e| {
        BusError::new(
            "AUDIT_WRITE_FAILED",
            format!("جایگزینی گزارش رویدادها نشد: {e}"),
            format!("Could not replace the audit log atomically: {e}"),
            "دوباره تلاش کن.",
            "Try again.",
        )
    })?;
    Ok(())
}
