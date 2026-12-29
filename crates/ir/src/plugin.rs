//! Stage 41 plugin manifest, registry and declarative program schema.
//! Plugins are data-only definitions executed by the Rust sandbox; they never
//! run native code and have no ambient file or network access.

use crate::types::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const PLUGIN_SCHEMA_VERSION: u32 = 1;
pub const PLUGIN_PERMISSIONS: [&str; 4] = ["read_scene", "edit_scene", "edit_export", "panel_ui"];
pub const PLUGIN_ENTRY_KINDS: [&str; 3] = ["generator", "exporter_tweak", "panel"];
pub const PLUGIN_KNOWN_LICENCES: [&str; 6] = [
    "CC0 1.0 Universal",
    "CC0-1.0",
    "MIT",
    "Apache-2.0",
    "BSD-3-Clause",
    "OFL-1.1",
];
pub const PLUGIN_MAX_ENTRY_POINTS: usize = 8;
pub const PLUGIN_MAX_OPS: usize = 256;
pub const PLUGIN_MAX_NESTING: usize = 4;

fn default_true() -> bool {
    true
}
fn default_plugin_schema() -> u32 {
    PLUGIN_SCHEMA_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

impl PluginError {
    pub fn new(code: &str, fa: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
        }
    }
}

pub fn permission_info(perm: &str) -> Option<(&'static str, &'static str)> {
    match perm {
        "read_scene" => Some((
            "دیدن نام و تعداد جسم‌های صحنه برای ساخت پنل یا خلاصه",
            "Read entity names and counts in the scene for panels and summaries",
        )),
        "edit_scene" => Some((
            "افزودن یا جابه‌جایی جسم‌ها فقط از راه Command Bus با Diff و Undo",
            "Add or move entities only through the Command Bus with Diff and Undo",
        )),
        "edit_export" => Some((
            "گذاشتن تنظیمات دلخواه در گزارش خروجی (بدون دسترسی به فایل یا شبکه)",
            "Add custom fields to export reports (no file or network access)",
        )),
        "panel_ui" => Some((
            "نشان دادن ردیف‌های اطلاعاتی در پنل افزونه",
            "Show informational rows inside the plugin panel",
        )),
        _ => None,
    }
}

pub fn entry_kind_allowed(kind: &str) -> bool {
    PLUGIN_ENTRY_KINDS.contains(&kind)
}

pub fn permission_allowed(perm: &str) -> bool {
    PLUGIN_PERMISSIONS.contains(&perm)
}

pub fn licence_known(licence: &str) -> bool {
    PLUGIN_KNOWN_LICENCES
        .iter()
        .any(|known| known.eq_ignore_ascii_case(licence.trim()))
}

pub fn valid_plugin_id(id: &str) -> bool {
    let len = id.len();
    if !(2..=48).contains(&len) {
        return false;
    }
    let mut chars = id.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

pub fn valid_version(version: &str) -> bool {
    let v = version.trim();
    !v.is_empty()
        && v.len() <= 24
        && v.chars().any(|c| c.is_ascii_digit())
        && v.chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-' || c.is_ascii_alphabetic())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginEntryPoint {
    pub id: String,
    /// generator | exporter_tweak | panel
    pub kind: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_fa: String,
    #[serde(default)]
    pub description_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    #[serde(default = "default_plugin_schema")]
    pub schema_version: u32,
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_fa: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub source_url: String,
    pub licence: String,
    #[serde(default)]
    pub licence_url: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub entry_points: Vec<PluginEntryPoint>,
    #[serde(default)]
    pub min_maker_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum PluginOp {
    /// Invoke one of the allowlisted scene tools with typed arguments.
    CallTool { tool: String, args: serde_json::Value },
    /// Emit one localised row for a plugin panel entry point.
    PanelRow {
        key: String,
        value_fa: String,
        value_en: String,
    },
    /// Emit an entity-count row from the scene snapshot (read_scene + panel_ui).
    PanelNodeCount {
        key: String,
        label_fa: String,
        label_en: String,
    },
    /// Add a key/value tweak to exported build-info reports.
    ExportTweak { key: String, value: String },
    /// Bounded repetition (sandbox enforces step/time/memory limits).
    Repeat { times: u32, body: Vec<PluginOp> },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginProgram {
    pub entry_id: String,
    #[serde(default)]
    pub ops: Vec<PluginOp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginRecord {
    pub manifest: PluginManifest,
    #[serde(default)]
    pub programs: Vec<PluginProgram>,
    /// SHA-256 of canonical `{manifest, programs}`; verified before every run.
    pub sha256: String,
    /// Reserved signature field; empty/`unsigned` is recorded honestly.
    #[serde(default)]
    pub signature: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub granted_permissions: Vec<String>,
    #[serde(default)]
    pub installed_by: String,
}

impl PluginRecord {
    pub fn entry(&self, entry_id: &str) -> Option<&PluginEntryPoint> {
        self.manifest
            .entry_points
            .iter()
            .find(|e| e.id == entry_id)
    }
    pub fn program(&self, entry_id: &str) -> Option<&PluginProgram> {
        self.programs.iter().find(|p| p.entry_id == entry_id)
    }
    pub fn has_permission(&self, perm: &str) -> bool {
        self.enabled
            && self.manifest.permissions.iter().any(|p| p == perm)
            && self.granted_permissions.iter().any(|p| p == perm)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PluginRegistry {
    #[serde(default = "default_plugin_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub installed: Vec<PluginRecord>,
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self {
            schema_version: PLUGIN_SCHEMA_VERSION,
            installed: Vec::new(),
        }
    }
}

impl PluginRegistry {
    pub fn is_default(&self) -> bool {
        self.schema_version == PLUGIN_SCHEMA_VERSION && self.installed.is_empty()
    }
    pub fn record(&self, id: &str) -> Option<&PluginRecord> {
        self.installed.iter().find(|p| p.manifest.id == id)
    }
    pub fn record_mut(&mut self, id: &str) -> Option<&mut PluginRecord> {
        self.installed.iter_mut().find(|p| p.manifest.id == id)
    }
    pub fn referenced_plugin_ids(project: &Project) -> Vec<String> {
        let mut ids = BTreeSet::new();
        for scene in &project.scenes {
            for node in &scene.nodes {
                for tag in &node.tags {
                    if let Some(rest) = tag.strip_prefix("plugin:") {
                        let id = rest.split(':').next().unwrap_or("").trim();
                        if !id.is_empty() {
                            ids.insert(id.to_string());
                        }
                    }
                }
            }
        }
        ids.into_iter().collect()
    }
    pub fn missing_notices(&self, project: &Project) -> Vec<serde_json::Value> {
        let mut out = Vec::new();
        for id in Self::referenced_plugin_ids(project) {
            let usable = self
                .record(&id)
                .map(|r| r.enabled && r.has_permission("edit_scene"))
                .unwrap_or(false);
            if !usable {
                out.push(serde_json::json!({
                    "pluginId": id,
                    "messageFa": format!("این پروژه جسم‌هایی از افزونهٔ «{id}» داره که الان نصب یا فعال نیست؛ پروژه سالم باز می‌شه و می‌تونی افزونه رو نصب/فعال کنی یا جسم‌ها رو دستی حذف کنی."),
                    "messageEn": format!("This project has entities from plugin \"{id}\" that is not installed or enabled right now. The project still opens safely; install/re-enable the plugin or remove those entities manually."),
                }));
            }
        }
        out
    }
    pub fn validate(&self) -> Vec<PluginError> {
        let mut errors = Vec::new();
        if self.schema_version != PLUGIN_SCHEMA_VERSION {
            errors.push(PluginError::new(
                "PLUGIN_SCHEMA",
                "نسخهٔ فهرست افزونه‌ها با این برنامه هم‌خوانی نداره.",
                "This plugin registry schema is not supported by this app version.",
            ));
        }
        let mut seen = BTreeSet::new();
        for rec in &self.installed {
            if !seen.insert(rec.manifest.id.clone()) {
                errors.push(PluginError::new(
                    "PLUGIN_DUPLICATE_ID",
                    "شناسهٔ افزونه در فهرست تکراریه.",
                    "A plugin id appears more than once in the registry.",
                ));
            }
            if !valid_plugin_id(&rec.manifest.id) {
                errors.push(PluginError::new(
                    "PLUGIN_BAD_ID",
                    "شناسهٔ افزونه باید حروف کوچک انگلیسی، عدد و خط تیره باشه.",
                    "A plugin id must use lowercase letters, digits and dashes.",
                ));
            }
            for p in &rec.granted_permissions {
                if !rec.manifest.permissions.contains(p) {
                    errors.push(PluginError::new(
                        "PLUGIN_PERMISSION_UNDECLARED",
                        "یک اجازهٔ داده‌شده در مانیفست افزونه اعلام نشده.",
                        "A granted permission was not declared in the plugin manifest.",
                    ));
                }
            }
            if let Err(e) = validate_definition(&rec.manifest, &rec.programs) {
                errors.push(e);
            }
        }
        errors
    }
}

fn validate_ops(
    ops: &[PluginOp],
    depth: usize,
    count: &mut usize,
    errors: &mut Vec<PluginError>,
) {
    if depth > PLUGIN_MAX_NESTING {
        errors.push(PluginError::new(
            "PLUGIN_NESTING",
            "عمق تکرار برنامهٔ افزونه زیاده.",
            "The plugin program repetition is nested too deeply.",
        ));
        return;
    }
    for op in ops {
        *count += 1;
        if *count > PLUGIN_MAX_OPS {
            errors.push(PluginError::new(
                "PLUGIN_TOO_LONG",
                "برنامهٔ افزونه از حد مجاز طولانی‌تره.",
                "The plugin program exceeds the allowed length.",
            ));
            return;
        }
        match op {
            PluginOp::CallTool { tool, args } => {
                if tool.is_empty() || tool.len() > 48 || !args.is_object() {
                    errors.push(PluginError::new(
                        "PLUGIN_OP_INVALID",
                        "فراخوانی ابزار در برنامهٔ افزونه معتبر نیست.",
                        "A tool call in the plugin program is invalid.",
                    ));
                }
            }
            PluginOp::PanelRow {
                key,
                value_fa,
                value_en,
            } => {
                if key.is_empty()
                    || key.len() > 64
                    || value_fa.len() > 240
                    || value_en.len() > 240
                {
                    errors.push(PluginError::new(
                        "PLUGIN_OP_INVALID",
                        "ردیف پنل در برنامهٔ افزونه معتبر نیست.",
                        "A panel row in the plugin program is invalid.",
                    ));
                }
            }
            PluginOp::PanelNodeCount {
                key,
                label_fa,
                label_en,
            } => {
                if key.is_empty() || key.len() > 64 || label_fa.len() > 120 || label_en.len() > 120 {
                    errors.push(PluginError::new(
                        "PLUGIN_OP_INVALID",
                        "ردیف شمارش پنل در برنامهٔ افزونه معتبر نیست.",
                        "A panel count row in the plugin program is invalid.",
                    ));
                }
            }
            PluginOp::ExportTweak { key, value } => {
                if key.is_empty() || key.len() > 64 || value.len() > 240 {
                    errors.push(PluginError::new(
                        "PLUGIN_OP_INVALID",
                        "تنظیم خروجی در برنامهٔ افزونه معتبر نیست.",
                        "An export tweak in the plugin program is invalid.",
                    ));
                }
            }
            PluginOp::Repeat { times, body } => {
                if *times > 100_000 || body.is_empty() {
                    errors.push(PluginError::new(
                        "PLUGIN_OP_INVALID",
                        "تعداد تکرار در برنامهٔ افزونه خارج از محدوده‌ست.",
                        "A repetition count in the plugin program is out of range.",
                    ));
                }
                validate_ops(body, depth + 1, count, errors);
            }
        }
    }
}

pub fn validate_definition(
    manifest: &PluginManifest,
    programs: &[PluginProgram],
) -> Result<(), PluginError> {
    if !valid_plugin_id(&manifest.id) {
        return Err(PluginError::new(
            "PLUGIN_BAD_ID",
            "شناسهٔ افزونه باید ۲ تا ۴۸ کاراکتر از حروف کوچک انگلیسی، عدد، خط تیره یا زیرخط باشه.",
            "Plugin id must be 2–48 chars of lowercase letters, digits, dashes or underscores.",
        ));
    }
    if !valid_version(&manifest.version) {
        return Err(PluginError::new(
            "PLUGIN_BAD_VERSION",
            "نسخهٔ افزونه باید عدد داشته باشه و فقط از عدد، نقطه و خط تیره ساخته بشه.",
            "Plugin version must contain a digit and use only digits, dots, letters and dashes.",
        ));
    }
    if !licence_known(&manifest.licence) {
        return Err(PluginError::new(
            "PLUGIN_LICENCE_UNKNOWN",
            "مجوز افزونه شناخته‌شده نیست؛ محتوای با مجوز نامعلوم نصب نمی‌شه.",
            "The plugin licence is not recognised; unknown-licence content is blocked.",
        ));
    }
    if manifest.name_fa.trim().is_empty() || manifest.name_en.trim().is_empty() {
        return Err(PluginError::new(
            "PLUGIN_NAME",
            "نام فارسی و انگلیسی افزونه لازمه.",
            "Both Persian and English plugin names are required.",
        ));
    }
    if manifest.source.trim().is_empty() || manifest.source_url.trim().is_empty() {
        return Err(PluginError::new(
            "PLUGIN_SOURCE",
            "منبع و نشانی منبع افزونه باید ثبت بشه.",
            "The plugin source and source URL must be recorded.",
        ));
    }
    if manifest.entry_points.is_empty() || manifest.entry_points.len() > PLUGIN_MAX_ENTRY_POINTS {
        return Err(PluginError::new(
            "PLUGIN_ENTRY_POINTS",
            "افزونه باید بین ۱ تا ۸ نقطهٔ ورود داشته باشه.",
            "A plugin must declare 1 to 8 entry points.",
        ));
    }
    let mut perms = BTreeSet::new();
    for p in &manifest.permissions {
        if !permission_allowed(p) {
            return Err(PluginError::new(
                "PLUGIN_PERMISSION_UNKNOWN",
                format!("اجازهٔ «{p}» جزو اجازه‌های مجاز افزونه نیست."),
                format!("Permission \"{p}\" is not in the plugin permission allowlist."),
            ));
        }
        if !perms.insert(p.clone()) {
            return Err(PluginError::new(
                "PLUGIN_PERMISSION_DUPLICATE",
                "یک اجازه در مانیفست تکرار شده.",
                "A permission is declared more than once.",
            ));
        }
    }
    let mut entry_ids = BTreeSet::new();
    for e in &manifest.entry_points {
        if e.id.trim().is_empty()
            || e.id.len() > 64
            || !entry_ids.insert(e.id.clone())
            || !entry_kind_allowed(&e.kind)
        {
            return Err(PluginError::new(
                "PLUGIN_ENTRY_INVALID",
                "نقطهٔ ورود افزونه معتبر یا یکتانیست.",
                "A plugin entry point is invalid or duplicated.",
            ));
        }
        if e.name_fa.trim().is_empty() || e.name_en.trim().is_empty() {
            return Err(PluginError::new(
                "PLUGIN_ENTRY_NAME",
                "هر نقطهٔ ورود باید نام فارسی و انگلیسی داشته باشه.",
                "Every entry point needs a Persian and English name.",
            ));
        }
    }
    let mut program_ids = BTreeSet::new();
    for p in programs {
        if !entry_ids.contains(&p.entry_id) || !program_ids.insert(p.entry_id.clone()) {
            return Err(PluginError::new(
                "PLUGIN_PROGRAM_ENTRY",
                "برنامهٔ افزونه با نقطه‌های ورود مانیفست جور نیست.",
                "A plugin program does not match the manifest entry points.",
            ));
        }
        let mut count = 0usize;
        let mut errors = Vec::new();
        validate_ops(&p.ops, 0, &mut count, &mut errors);
        if let Some(err) = errors.into_iter().next() {
            return Err(err);
        }
    }
    if program_ids != entry_ids {
        return Err(PluginError::new(
            "PLUGIN_PROGRAM_MISSING",
            "برای همهٔ نقطه‌های ورود برنامه لازمه.",
            "Every declared entry point needs a program.",
        ));
    }
    Ok(())
}
