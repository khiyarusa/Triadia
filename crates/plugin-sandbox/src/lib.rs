//! Stage 41 plugin sandbox: declarative plugin programs interpreted in Rust
//! with explicit permissions, step/time/memory limits, kill-switch and no
//! ambient file/network access. Scene mutations are returned as Command Bus
//! commands and applied only by the caller after a successful run.

use command_bus::{apply_command, Command};
use ir::plugin::{
    validate_definition, PluginError, PluginManifest, PluginOp, PluginProgram, PluginRecord,
};
use ir::types::Project;
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct SandboxLimits {
    pub max_steps: u64,
    pub max_wall_ms: u64,
    pub max_memory_bytes: usize,
    pub max_outputs: usize,
}

impl Default for SandboxLimits {
    fn default() -> Self {
        Self {
            max_steps: 2_000,
            max_wall_ms: 120,
            max_memory_bytes: 64 * 1024,
            max_outputs: 64,
        }
    }
}

#[derive(Clone, Default)]
pub struct SandboxControl {
    cancel: Arc<AtomicBool>,
}

impl SandboxControl {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn kill(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    pub fn is_killed(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelRow {
    pub key: String,
    pub value_fa: String,
    pub value_en: String,
}

#[derive(Debug, Clone)]
pub struct RunResult {
    pub status: String,
    pub message_fa: String,
    pub message_en: String,
    pub commands: Vec<Command>,
    pub panel_rows: Vec<PanelRow>,
    pub export_tweaks: BTreeMap<String, String>,
    pub steps: u64,
    pub elapsed_ms: u64,
    pub memory_bytes: usize,
    pub outputs: usize,
}

#[derive(Serialize)]
struct HashInput<'a> {
    manifest: &'a PluginManifest,
    programs: &'a [PluginProgram],
}

pub fn definition_sha256(manifest: &PluginManifest, programs: &[PluginProgram]) -> String {
    let bytes = serde_json::to_vec(&HashInput { manifest, programs }).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn install_record(
    manifest: &PluginManifest,
    programs: &[PluginProgram],
    granted_permissions: Vec<String>,
    installed_by: &str,
) -> Result<PluginRecord, PluginError> {
    validate_definition(manifest, programs)?;
    for perm in &granted_permissions {
        if !manifest.permissions.contains(perm) {
            return Err(PluginError::new(
                "PLUGIN_PERMISSION_UNDECLARED",
                "اجازهٔ درخواستی در مانیفست افزونه اعلام نشده.",
                "A requested permission is not declared in the plugin manifest.",
            ));
        }
    }
    let sha256 = definition_sha256(manifest, programs);
    Ok(PluginRecord {
        manifest: manifest.clone(),
        programs: programs.to_vec(),
        sha256,
        signature: "unsigned".into(),
        enabled: true,
        granted_permissions,
        installed_by: installed_by.into(),
    })
}

pub fn verify_record(record: &PluginRecord) -> Result<(), PluginError> {
    validate_definition(&record.manifest, &record.programs)?;
    let expected = definition_sha256(&record.manifest, &record.programs);
    if expected != record.sha256 {
        return Err(PluginError::new(
            "PLUGIN_HASH_MISMATCH",
            "هش محتوای افزونه با رکورد نصب نمی‌خونه؛ اجرا متوقف شد.",
            "The plugin content hash does not match the install record; execution stopped.",
        ));
    }
    Ok(())
}

pub fn builtin_definitions() -> Vec<(PluginManifest, Vec<PluginProgram>)> {
    let base = |id: &str,
                name_fa: &str,
                name_en: &str,
                desc_fa: &str,
                desc_en: &str,
                permissions: Vec<&str>,
                entry: ir::plugin::PluginEntryPoint|
     -> (PluginManifest, Vec<PluginProgram>) {
        (
            PluginManifest {
                schema_version: ir::plugin::PLUGIN_SCHEMA_VERSION,
                id: id.into(),
                version: "1.0.0".into(),
                name_fa: name_fa.into(),
                name_en: name_en.into(),
                description_fa: desc_fa.into(),
                description_en: desc_en.into(),
                author: "Triadia examples".into(),
                source: "Triadia built-in example plugin".into(),
                source_url: "https://github.com/khiyarusa/Triadia".into(),
                licence: "MIT".into(),
                licence_url: "https://opensource.org/licenses/MIT".into(),
                permissions: permissions.into_iter().map(String::from).collect(),
                entry_points: vec![entry],
                min_maker_version: env!("CARGO_PKG_VERSION").into(),
            },
            Vec::new(),
        )
    };
    let mut out = Vec::new();
    // 1. Generator example: places a small ring of glowing lantern boxes.
    let ops: Vec<PluginOp> = (0..4)
        .map(|i| {
            let angle = i as f64 * std::f64::consts::FRAC_PI_2;
            let x = (angle.cos() * 3.0 * 100.0).round() / 100.0;
            let z = (angle.sin() * 3.0 * 100.0).round() / 100.0;
            PluginOp::CallTool {
                tool: "place_box".into(),
                args: json!({
                    "name": format!("Plugin Lantern {}", i + 1),
                    "position": [x, 0.7, z],
                    "size": [0.45, 0.9, 0.45],
                    "color": if i % 2 == 0 { "#ffd166" } else { "#4dd4c6" },
                    "kind": "prop"
                }),
            }
        })
        .collect();
    let (m, _) = base(
        "starlight-generator",
        "چراغ‌ساز ستاره‌ای",
        "Starlight lantern generator",
        "چهار چراغ کوچک دور نقطهٔ مرکزی صحنه می‌سازه؛ فقط از راه Command Bus با Diff و Undo.",
        "Places four small lanterns around the centre of the scene, only through the Command Bus with Diff and Undo.",
        vec!["edit_scene"],
        ir::plugin::PluginEntryPoint {
            id: "lanterns".into(),
            kind: "generator".into(),
            name_fa: "ساخت چراغ‌های ستاره‌ای".into(),
            name_en: "Create starlight lanterns".into(),
            description_fa: "چهار چراغ تزئینی دور مرکز صحنه می‌گذارد.".into(),
            description_en: "Adds four decorative lanterns around the scene centre.".into(),
        },
    );
    out.push((
        m,
        vec![PluginProgram {
            entry_id: "lanterns".into(),
            ops,
        }],
    ));
    // 2. Exporter tweak example: adds a credit line to export build-info.
    let (m, _) = base(
        "export-credit-note",
        "یادداشت اعتبار خروجی",
        "Export credit note",
        "یک یادداشت اعتبار و راهنمای فارسی/انگلیسی به گزارش خروجی اضافه می‌کند.",
        "Adds a credit line and fa/en note to the export build-info report.",
        vec!["edit_export"],
        ir::plugin::PluginEntryPoint {
            id: "credit_note".into(),
            kind: "exporter_tweak".into(),
            name_fa: "اعتبار افزونه در خروجی".into(),
            name_en: "Plugin credit in export".into(),
            description_fa: "اعتبار افزونه را در build-info.json خروجی ثبت می‌کند.".into(),
            description_en: "Records the plugin credit in exported build-info.json.".into(),
        },
    );
    out.push((
        m,
        vec![PluginProgram {
            entry_id: "credit_note".into(),
            ops: vec![
                PluginOp::ExportTweak {
                    key: "creditsLine".into(),
                    value: "Example plugin: Export credit note (MIT)".into(),
                },
                PluginOp::ExportTweak {
                    key: "shareNoteFa".into(),
                    value: "این بیلد با افزونهٔ نمونهٔ یادداشت اعتبار ساخته شده.".into(),
                },
                PluginOp::ExportTweak {
                    key: "shareNoteEn".into(),
                    value: "This build includes the example Export credit note plugin.".into(),
                },
            ],
        }],
    ));
    // 3. Panel example: shows a bilingual summary panel using read_scene.
    let (m, _) = base(
        "scene-summary-panel",
        "پنل خلاصهٔ صحنه",
        "Scene summary panel",
        "یک پنل کوچک با تعداد جسم‌های صحنه و یادآوری محدودیت‌ها نشان می‌دهد.",
        "Shows a small panel with the scene entity count and a reminder of sandbox limits.",
        vec!["read_scene", "panel_ui"],
        ir::plugin::PluginEntryPoint {
            id: "summary".into(),
            kind: "panel".into(),
            name_fa: "خلاصهٔ صحنه".into(),
            name_en: "Scene summary".into(),
            description_fa: "تعداد جسم‌ها و یادآوری دسترسی‌ها را نشان می‌دهد.".into(),
            description_en: "Shows the entity count and a permissions reminder.".into(),
        },
    );
    out.push((
        m,
        vec![PluginProgram {
            entry_id: "summary".into(),
            ops: vec![
                PluginOp::PanelRow {
                    key: "welcome".into(),
                    value_fa: "این پنل توسط افزونهٔ نمونه ساخته شده.".into(),
                    value_en: "This panel is rendered by an example plugin.".into(),
                },
                PluginOp::PanelNodeCount {
                    key: "entities".into(),
                    label_fa: "تعداد جسم‌های صحنه".into(),
                    label_en: "Entities in the scene".into(),
                },
                PluginOp::PanelRow {
                    key: "sandbox".into(),
                    value_fa: "افزونه به فایل، شبکه یا کد بومی دسترسی نداره.".into(),
                    value_en: "The plugin has no file, network or native-code access.".into(),
                },
            ],
        }],
    ));
    out
}

pub fn builtin_record(id: &str) -> Option<PluginRecord> {
    let (manifest, programs) = builtin_definitions()
        .into_iter()
        .find(|(m, _)| m.id == id)?;
    let granted = manifest.permissions.clone();
    install_record(&manifest, &programs, granted, "builtin").ok()
}

pub fn installed_metadata(record: &PluginRecord) -> Value {
    json!({
        "id": record.manifest.id,
        "nameFa": record.manifest.name_fa,
        "nameEn": record.manifest.name_en,
        "version": record.manifest.version,
        "licence": record.manifest.licence,
        "source": record.manifest.source,
        "sourceUrl": record.manifest.source_url,
        "sha256": record.sha256,
        "signature": record.signature,
        "enabled": record.enabled,
        "declaredPermissions": record.manifest.permissions,
        "grantedPermissions": record.granted_permissions,
        "installedBy": record.installed_by,
        "entryPoints": record.manifest.entry_points,
    })
}

pub fn fa_digits(n: usize) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '0' => '۰',
            '1' => '۱',
            '2' => '۲',
            '3' => '۳',
            '4' => '۴',
            '5' => '۵',
            '6' => '۶',
            '7' => '۷',
            '8' => '۸',
            '9' => '۹',
            c => c,
        })
        .collect()
}

struct Abort {
    status: &'static str,
    fa: String,
    en: String,
}

struct ExecState<'a> {
    record: &'a PluginRecord,
    entry_id: &'a str,
    working: Project,
    commands: Vec<Command>,
    panel_rows: Vec<PanelRow>,
    export_tweaks: BTreeMap<String, String>,
    steps: u64,
    memory_bytes: usize,
    outputs: usize,
    limits: SandboxLimits,
    control: &'a SandboxControl,
    started: Instant,
}

impl<'a> ExecState<'a> {
    fn tick(&mut self) -> Result<(), Abort> {
        if self.control.is_killed() {
            return Err(Abort {
                status: "killed",
                fa: "افزونه با کلید توقف متوقف شد؛ هیچ تغییری روی صحنه اعمال نشد.".into(),
                en: "The plugin was stopped by the kill switch; no scene change was applied."
                    .into(),
            });
        }
        if self.started.elapsed() > Duration::from_millis(self.limits.max_wall_ms) {
            return Err(Abort {
                status: "limit_exceeded",
                fa: "زمان اجرای افزونه از سقف مجاز گذشت و متوقف شد؛ صحنه دست‌نخورده موند.".into(),
                en: "The plugin exceeded its time limit and was stopped; the scene is unchanged."
                    .into(),
            });
        }
        self.steps += 1;
        if self.steps > self.limits.max_steps {
            return Err(Abort {
                status: "limit_exceeded",
                fa: "تعداد گام‌های افزونه از سقف مجاز گذشت و متوقف شد؛ صحنه دست‌نخورده موند.".into(),
                en: "The plugin exceeded its step limit and was stopped; the scene is unchanged."
                    .into(),
            });
        }
        if self.memory_bytes > self.limits.max_memory_bytes {
            return Err(Abort {
                status: "limit_exceeded",
                fa: "مصرف حافظهٔ افزونه از سقف مجاز گذشت و متوقف شد؛ صحنه دست‌نخورده موند.".into(),
                en: "The plugin exceeded its memory limit and was stopped; the scene is unchanged."
                    .into(),
            });
        }
        Ok(())
    }

    fn require(&self, perm: &str) -> Result<(), Abort> {
        if self.record.has_permission(perm) {
            return Ok(());
        }
        let (fa, en) = match perm {
            "edit_scene" => (
                "این افزونه اجازهٔ ویرایش صحنه رو نداره؛ اول در پنل افزونه‌ها اجازه بده.",
                "This plugin does not have scene-edit permission; grant it in the Plugins panel first.",
            ),
            "edit_export" => (
                "این افزونه اجازهٔ تنظیم خروجی رو نداره؛ اول اجازه بده.",
                "This plugin does not have export-tweak permission; grant it first.",
            ),
            "panel_ui" => (
                "این افزونه اجازهٔ نمایش پنل رو نداره؛ اول اجازه بده.",
                "This plugin does not have panel permission; grant it first.",
            ),
            "read_scene" => (
                "این افزونه اجازهٔ خواندن اطلاعات صحنه رو نداره؛ اول اجازه بده.",
                "This plugin does not have scene-read permission; grant it first.",
            ),
            _ => (
                "افزونه اجازهٔ لازم برای این کار رو نداره.",
                "The plugin does not have the required permission.",
            ),
        };
        Err(Abort {
            status: "denied",
            fa: fa.into(),
            en: en.into(),
        })
    }

    fn alloc(&mut self, bytes: usize) -> Result<(), Abort> {
        self.memory_bytes = self.memory_bytes.saturating_add(bytes);
        self.outputs += 1;
        if self.outputs > self.limits.max_outputs {
            return Err(Abort {
                status: "limit_exceeded",
                fa: "تعداد خروجی‌های افزونه از سقف مجاز گذشت و متوقف شد.".into(),
                en: "The plugin exceeded its output limit and was stopped.".into(),
            });
        }
        self.tick()
    }

    fn exec_ops(&mut self, ops: &[PluginOp], depth: usize) -> Result<(), Abort> {
        if depth > ir::plugin::PLUGIN_MAX_NESTING {
            return Err(Abort {
                status: "error",
                fa: "عمق تکرار برنامهٔ افزونه زیاده.".into(),
                en: "The plugin program is nested too deeply.".into(),
            });
        }
        for op in ops {
            self.tick()?;
            match op {
                PluginOp::CallTool { tool, args } => {
                    self.require("edit_scene")?;
                    let allowed = [
                        "place_box",
                        "move_entity",
                        "rotate_entity",
                        "scale_entity",
                        "set_material",
                        "place_light",
                    ];
                    if !allowed.contains(&tool.as_str()) {
                        return Err(Abort {
                            status: "denied",
                            fa: format!("ابزار «{tool}» برای افزونه‌ها مجاز نیست."),
                            en: format!("Tool \"{tool}\" is not allowed for plugins."),
                        });
                    }
                    let raw_cmds =
                        ir::agent_tools::build_scene_tool_commands(&self.working, tool, args)
                            .map_err(|e| Abort {
                                status: "error",
                                fa: e.message_fa,
                                en: e.message_en,
                            })?;
                    for raw in raw_cmds {
                        let mut cmd: Command = serde_json::from_value(raw).map_err(|e| Abort {
                            status: "error",
                            fa: format!("ساخت فرمان افزونه ممکن نشد: {e}"),
                            en: format!("Could not build plugin command: {e}"),
                        })?;
                        if let Command::CreateNode { node, .. } = &mut cmd {
                            let tag =
                                format!("plugin:{}:{}", self.record.manifest.id, self.entry_id);
                            if !node.tags.contains(&tag) {
                                node.tags.push(tag);
                            }
                        }
                        let size = serde_json::to_string(&cmd).map(|s| s.len()).unwrap_or(64);
                        self.alloc(size.min(4096))?;
                        apply_command(&mut self.working, &cmd).map_err(|e| Abort {
                            status: "error",
                            fa: e.message_fa,
                            en: e.message_en,
                        })?;
                        self.commands.push(cmd);
                    }
                }
                PluginOp::PanelRow {
                    key,
                    value_fa,
                    value_en,
                } => {
                    self.require("panel_ui")?;
                    self.alloc(32 + key.len() + value_fa.len() + value_en.len())?;
                    self.panel_rows.push(PanelRow {
                        key: key.clone(),
                        value_fa: value_fa.clone(),
                        value_en: value_en.clone(),
                    });
                }
                PluginOp::PanelNodeCount {
                    key,
                    label_fa,
                    label_en,
                } => {
                    self.require("panel_ui")?;
                    self.require("read_scene")?;
                    let count: usize = self.working.scenes.iter().map(|s| s.nodes.len()).sum();
                    self.alloc(32 + key.len() + label_fa.len() + label_en.len())?;
                    self.panel_rows.push(PanelRow {
                        key: key.clone(),
                        value_fa: format!("{}: {}", label_fa, fa_digits(count)),
                        value_en: format!("{}: {}", label_en, count),
                    });
                }
                PluginOp::ExportTweak { key, value } => {
                    self.require("edit_export")?;
                    if self.export_tweaks.len() >= 32 {
                        return Err(Abort {
                            status: "limit_exceeded",
                            fa: "تعداد تنظیم‌های خروجی افزونه زیاده.".into(),
                            en: "The plugin set too many export tweaks.".into(),
                        });
                    }
                    self.alloc(16 + key.len() + value.len())?;
                    self.export_tweaks.insert(key.clone(), value.clone());
                }
                PluginOp::Repeat { times, body } => {
                    if *times > 100_000 {
                        return Err(Abort {
                            status: "limit_exceeded",
                            fa: "تعداد تکرار افزونه از سقف مجاز گذشت.".into(),
                            en: "The plugin repetition count exceeds the allowed limit.".into(),
                        });
                    }
                    for _ in 0..*times {
                        self.tick()?;
                        self.exec_ops(body, depth + 1)?;
                    }
                }
            }
        }
        Ok(())
    }
}

pub fn run_plugin(
    record: &PluginRecord,
    entry_id: &str,
    project: &Project,
    limits: SandboxLimits,
    control: &SandboxControl,
) -> RunResult {
    let started = Instant::now();
    let wrap_fail = |status: &str, fa: String, en: String, steps: u64| RunResult {
        status: status.into(),
        message_fa: fa,
        message_en: en,
        commands: Vec::new(),
        panel_rows: Vec::new(),
        export_tweaks: BTreeMap::new(),
        steps,
        elapsed_ms: started.elapsed().as_millis() as u64,
        memory_bytes: 0,
        outputs: 0,
    };
    if let Err(err) = verify_record(record) {
        return wrap_fail(&err.code, err.message_fa, err.message_en, 0);
    }
    if !record.enabled {
        return wrap_fail(
            "disabled",
            "این افزونه غیرفعاله یا اجازه‌هاش لغو شده؛ اول دوباره نصب/فعالش کن.".into(),
            "This plugin is disabled or its permissions were revoked; install/enable it again first."
                .into(),
            0,
        );
    }
    let Some(entry) = record.entry(entry_id) else {
        return wrap_fail(
            "missing_entry",
            format!("نقطهٔ ورود «{entry_id}» در این افزونه نیست."),
            format!("Entry point \"{entry_id}\" is not part of this plugin."),
            0,
        );
    };
    let Some(program) = record.program(entry_id) else {
        return wrap_fail(
            "missing_program",
            "برنامهٔ این نقطهٔ ورود پیدا نشد.".into(),
            "The program for this entry point is missing.".into(),
            0,
        );
    };
    let _ = entry;
    let mut state = ExecState {
        record,
        entry_id,
        working: project.clone(),
        commands: Vec::new(),
        panel_rows: Vec::new(),
        export_tweaks: BTreeMap::new(),
        steps: 0,
        memory_bytes: 0,
        outputs: 0,
        limits,
        control,
        started,
    };
    let outcome = catch_unwind(AssertUnwindSafe(|| state.exec_ops(&program.ops, 0)));
    match outcome {
        Ok(Ok(())) => RunResult {
            status: "ok".into(),
            message_fa: "افزونه با موفقیت اجرا شد.".into(),
            message_en: "The plugin ran successfully.".into(),
            commands: state.commands,
            panel_rows: state.panel_rows,
            export_tweaks: state.export_tweaks,
            steps: state.steps,
            elapsed_ms: started.elapsed().as_millis() as u64,
            memory_bytes: state.memory_bytes,
            outputs: state.outputs,
        },
        Ok(Err(abort)) => RunResult {
            status: abort.status.into(),
            message_fa: abort.fa,
            message_en: abort.en,
            commands: Vec::new(),
            panel_rows: Vec::new(),
            export_tweaks: BTreeMap::new(),
            steps: state.steps,
            elapsed_ms: started.elapsed().as_millis() as u64,
            memory_bytes: state.memory_bytes,
            outputs: 0,
        },
        Err(_) => wrap_fail(
            "crashed",
            "اجرای افزونه خطای داخلی داد و متوقف شد؛ صحنه و برنامه سالم موندن.".into(),
            "The plugin crashed inside the sandbox and was stopped; the scene and editor stay safe."
                .into(),
            state.steps,
        ),
    }
}

/// Run all enabled exporter-tweak entry points within safe limits and return
/// their key/value tweaks for export build-info reports.
pub fn collect_export_tweaks(project: &Project) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let limits = SandboxLimits::default();
    let control = SandboxControl::new();
    for record in &project.plugins.installed {
        if !record.enabled || !record.has_permission("edit_export") {
            continue;
        }
        for entry in &record.manifest.entry_points {
            if entry.kind != "exporter_tweak" {
                continue;
            }
            let res = run_plugin(record, &entry.id, project, limits, &control);
            if res.status == "ok" {
                for (k, v) in res.export_tweaks {
                    out.insert(k, v);
                }
            }
        }
    }
    out
}
