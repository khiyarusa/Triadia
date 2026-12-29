//! Stage 30 in-tool agent plan, checklist and chat state: versioned plan
//! schema in the single IR, state machine persisted with the project, chat
//! transcript schema, deterministic local planner (fa/en) and validation.

use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const AGENT_SCHEMA_VERSION: u32 = 1;
pub const AGENT_CHAT_SCHEMA_VERSION: u32 = 1;
pub const PLAN_STATUSES: [&str; 8] = [
    "draft",
    "approved",
    "running",
    "paused",
    "done",
    "failed",
    "cancelled",
    "rejected",
];
pub const STEP_STATUSES: [&str; 5] = ["pending", "running", "done", "failed", "skipped"];
pub const RISK_FLAGS: [&str; 4] = ["none", "broad", "delete", "download"];
pub const MAX_PLAN_STEPS: usize = 12;
pub const MAX_PLAN_COST_TOKENS: u64 = 2000;
pub const VISION_STATUSES: [&str; 5] =
    ["done", "stopped", "max_iterations", "budget_cap", "failed"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisionCritiqueCheck {
    pub id: String,
    pub passed: bool,
    pub label_fa: String,
    pub label_en: String,
    pub detail_fa: String,
    pub detail_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisionCritique {
    pub passed: bool,
    pub checks: Vec<VisionCritiqueCheck>,
    pub critique_fa: String,
    pub critique_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisionIteration {
    pub index: u32,
    pub source: String,
    pub viewpoint: String,
    pub screenshot_hash: String,
    pub screenshot_bytes: u64,
    pub passed: bool,
    pub checks: Vec<VisionCritiqueCheck>,
    pub critique_fa: String,
    pub critique_en: String,
    /// Executed corrective tool calls with their own command-transaction hashes.
    #[serde(default)]
    pub corrections: Vec<Value>,
    #[serde(default)]
    pub tokens_spent: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisionRun {
    pub id: String,
    pub brief: String,
    pub goal_fa: String,
    pub goal_en: String,
    pub source: String,
    pub viewpoint: String,
    pub status: String,
    pub max_iterations: u32,
    pub max_steps: u32,
    pub budget_tokens: u64,
    #[serde(default)]
    pub iterations: Vec<VisionIteration>,
    #[serde(default)]
    pub total_tokens: u64,
    #[serde(default)]
    pub stopped_reason_fa: String,
    #[serde(default)]
    pub stopped_reason_en: String,
    #[serde(default)]
    pub message_fa: String,
    #[serde(default)]
    pub message_en: String,
    #[serde(default)]
    pub created_seq: u32,
}

pub const FORBIDDEN_COMMANDS: [&str; 8] = [
    "restoreNodes",
    "removeComponentAt",
    "restoreComponents",
    "setComponentAtIndex",
    "removeLocale",
    "restoreTerrain",
    "terrainRestoreGrid",
    "restoreMaterialDef",
];

fn default_true() -> bool {
    true
}
fn default_schema() -> u32 {
    AGENT_SCHEMA_VERSION
}
fn default_plan_status() -> String {
    "draft".into()
}
fn default_step_status() -> String {
    "pending".into()
}
fn default_risk() -> String {
    "none".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentStep {
    pub id: String,
    pub index: u32,
    #[serde(default)]
    pub title_fa: String,
    #[serde(default)]
    pub title_en: String,
    #[serde(default)]
    pub tool_id: String,
    #[serde(default)]
    pub command_kinds: Vec<String>,
    /// Serialized Command JSON batches; executed through the Command Bus only
    /// after plan approval. Empty for informational steps.
    #[serde(default)]
    pub commands: Vec<Value>,
    #[serde(default = "default_step_status")]
    pub status: String,
    #[serde(default = "default_risk")]
    pub risk: String,
    #[serde(default)]
    pub requires_confirmation: bool,
    #[serde(default)]
    pub estimated_cost_tokens: u64,
    #[serde(default)]
    pub estimated_time_secs: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note_fa: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note_en: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error_fa: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error_en: String,
    /// Last transaction hash after this step ran (empty before running).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub result_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPlan {
    pub id: String,
    #[serde(default)]
    pub title_fa: String,
    #[serde(default)]
    pub title_en: String,
    #[serde(default)]
    pub goal_fa: String,
    #[serde(default)]
    pub goal_en: String,
    #[serde(default = "default_plan_status")]
    pub status: String,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub steps: Vec<AgentStep>,
    #[serde(default)]
    pub risk_flags: Vec<String>,
    #[serde(default)]
    pub estimated_cost_tokens: u64,
    #[serde(default)]
    pub estimated_time_secs: f64,
    #[serde(default)]
    pub created_seq: u32,
}

impl AgentPlan {
    pub fn step(&self, step_id: &str) -> Option<&AgentStep> {
        self.steps.iter().find(|s| s.id == step_id)
    }
    pub fn step_mut(&mut self, step_id: &str) -> Option<&mut AgentStep> {
        self.steps.iter_mut().find(|s| s.id == step_id)
    }
    pub fn next_pending_step(&self) -> Option<&AgentStep> {
        self.steps.iter().find(|s| s.status == "pending")
    }
    pub fn done_steps(&self) -> usize {
        self.steps.iter().filter(|s| s.status == "done").count()
    }
}

pub const AGENT_TIERS: [&str; 5] = ["read", "edit", "download_install", "destructive", "spend"];
pub const AGENT_WARNING_THRESHOLDS: [u32; 3] = [50, 80, 100];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentPermissions {
    #[serde(default = "default_true")]
    pub read: bool,
    #[serde(default = "default_true")]
    pub edit: bool,
    #[serde(default)]
    pub download_install: bool,
    #[serde(default = "default_true")]
    pub destructive: bool,
    #[serde(default = "default_true")]
    pub spend: bool,
}
impl Default for AgentPermissions {
    fn default() -> Self {
        Self {
            read: true,
            edit: true,
            download_install: false,
            destructive: true,
            spend: true,
        }
    }
}
impl AgentPermissions {
    pub fn allows(&self, tier: &str) -> bool {
        match tier {
            "read" => self.read,
            "edit" => self.edit,
            "download_install" => self.download_install,
            "destructive" => self.destructive,
            "spend" => self.spend,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentBudgets {
    #[serde(default = "default_project_tokens")]
    pub project_tokens: u64,
    #[serde(default = "default_session_tokens")]
    pub session_tokens: u64,
    #[serde(default = "default_session_secs")]
    pub session_secs: f64,
}
fn default_project_tokens() -> u64 {
    2000
}
fn default_session_tokens() -> u64 {
    500
}
fn default_session_secs() -> f64 {
    300.0
}
impl Default for AgentBudgets {
    fn default() -> Self {
        Self {
            project_tokens: default_project_tokens(),
            session_tokens: default_session_tokens(),
            session_secs: default_session_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentSafetyConfig {
    #[serde(default)]
    pub permissions: AgentPermissions,
    #[serde(default)]
    pub budgets: AgentBudgets,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentConfig {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub plans: Vec<AgentPlan>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub active_plan_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vision_runs: Vec<VisionRun>,
    #[serde(default, skip_serializing_if = "AgentSafetyConfig::is_default")]
    pub safety: AgentSafetyConfig,
}
impl AgentSafetyConfig {
    pub fn is_default(&self) -> bool {
        self.permissions == AgentPermissions::default() && self.budgets == AgentBudgets::default()
    }
}
impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            schema_version: AGENT_SCHEMA_VERSION,
            plans: Vec::new(),
            active_plan_id: String::new(),
            vision_runs: Vec::new(),
            safety: AgentSafetyConfig::default(),
        }
    }
}
impl AgentConfig {
    pub fn is_default(&self) -> bool {
        self.schema_version == AGENT_SCHEMA_VERSION
            && self.plans.is_empty()
            && self.active_plan_id.is_empty()
            && self.vision_runs.is_empty()
            && self.safety.is_default()
    }
    pub fn plan(&self, id: &str) -> Option<&AgentPlan> {
        self.plans.iter().find(|p| p.id == id)
    }
    pub fn active(&self) -> Option<&AgentPlan> {
        if !self.active_plan_id.is_empty() {
            if let Some(p) = self.plan(&self.active_plan_id) {
                return Some(p);
            }
        }
        self.plans.last()
    }
    pub fn active_mut(&mut self) -> Option<&mut AgentPlan> {
        if !self.active_plan_id.is_empty() {
            let id = self.active_plan_id.clone();
            if let Some(idx) = self.plans.iter().position(|p| p.id == id) {
                return Some(&mut self.plans[idx]);
            }
        }
        self.plans.last_mut()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    /// user | assistant | system
    pub role: String,
    pub locale: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_fa_chunks: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_en_chunks: Vec<String>,
    #[serde(default)]
    pub text_fa: String,
    #[serde(default)]
    pub text_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(default)]
    pub seq: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentChat {
    #[serde(default = "default_chat_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub messages: Vec<ChatMessage>,
}
fn default_chat_version() -> u32 {
    AGENT_CHAT_SCHEMA_VERSION
}
impl Default for AgentChat {
    fn default() -> Self {
        Self {
            schema_version: AGENT_CHAT_SCHEMA_VERSION,
            messages: Vec::new(),
        }
    }
}
impl AgentChat {
    pub fn next_seq(&self) -> u32 {
        self.messages.iter().map(|m| m.seq + 1).max().unwrap_or(0)
    }
    pub fn next_message_id(&self, seq: u32) -> String {
        format!("msg-{}", seq + 1)
    }
}

pub fn agent_provider_status(online: bool, has_key: bool, rate_limited: bool) -> Value {
    let state = if !online {
        "offline"
    } else if !has_key {
        "no_key"
    } else if rate_limited {
        "rate_limited"
    } else {
        "ready"
    };
    let (fa, en) = match state {
        "offline" => (
            "اتصال به سرویس دستیار قطع است. چت خاموشه ولی همهٔ ابزارهای دستی و Undo کار می‌کنند؛ بعداً دوباره امتحان کن.",
            "The assistant service is offline. Chat is paused but manual tools and Undo still work; try again later.",
        ),
        "no_key" => (
            "کلید API خودت را در تنظیمات وارد کن تا دستیار بتونه برنامه بسازه؛ بدون کلید هم می‌تونی دستی صحنه را بسازی.",
            "Add your own API key in settings so the assistant can build plans; you can still build the scene manually without a key.",
        ),
        "rate_limited" => (
            "سرویس دستیار موقتاً شلوغه (محدودیت نرخ). چند لحظه صبر کن و دوباره بفرست؛ در این فاصله از Undo و ابزارهای دستی استفاده کن.",
            "The assistant service is rate-limited right now. Wait a moment and send again; manual tools and Undo still work meanwhile.",
        ),
        _ => (
            "دستیار آماده است؛ برنامه را قبل از هر تغییر نشون می‌ده و بدون تأیید تو صحنه را عوض نمی‌کنه.",
            "The assistant is ready; it shows a plan before any change and never edits the scene without your approval.",
        ),
    };
    json!({
        "state": state,
        "online": online,
        "hasKey": has_key,
        "rateLimited": rate_limited,
        "provider": "local-planner",
        "networkCall": false,
        "messageFa": fa,
        "messageEn": en,
    })
}

pub fn text_chunks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for part in text.split_inclusive(' ') {
        if current.chars().count() + part.chars().count() > 26 && !current.is_empty() {
            out.push(current);
            current = String::new();
        }
        current.push_str(part);
    }
    if !current.is_empty() {
        out.push(current);
    }
    if out.is_empty() {
        out.push(text.to_string());
    }
    out
}

fn node_json(
    id: &str,
    name: &str,
    pos: [f64; 3],
    kind: &str,
    components: Vec<Value>,
    tags: Vec<&str>,
) -> Value {
    json!({
        "id": id,
        "parentId": null,
        "name": name,
        "transform": { "position": pos, "rotationEulerDeg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0] },
        "kind": kind,
        "components": components,
        "visible": true,
        "locked": false,
        "tags": tags,
    })
}
fn mesh_box(size: [f64; 3]) -> Value {
    json!({"type": "mesh", "shape": {"kind": "box", "size": size}})
}
fn material(color: &str, roughness: f64, metalness: f64, emissive: &str, strength: f64) -> Value {
    json!({
        "type": "material", "color": color, "roughness": roughness, "metalness": metalness,
        "emissive": emissive, "emissiveStrength": strength,
        "textureAssetId": null, "transparency": 0.0, "uvScale": 1.0
    })
}
fn collider_box(size: [f64; 3]) -> Value {
    json!({"type": "collider", "shape": "box", "size": size, "radius": 0.5, "height": 2.0, "trigger": false, "layer": "World"})
}
fn rigid_static() -> Value {
    json!({"type": "rigidBody", "bodyType": "static", "mass": 1.0, "friction": 0.6, "gravityScale": 1.0, "moving": null})
}

#[derive(Debug, Clone)]
pub struct AgentPlanDraft {
    pub plan: AgentPlan,
    pub reply_fa: String,
    pub reply_en: String,
    pub matched_skills: Vec<String>,
}

/// Deterministic local planner: maps a fa/en request to a draft plan of
/// Command Bus batches. It never touches the scene; every step waits for
/// explicit plan approval and executes through the Command Bus.
pub fn plan_from_request(
    project: &Project,
    request: &str,
    locale: &str,
) -> Result<AgentPlanDraft, (String, String)> {
    let text = request.trim();
    if text.is_empty() {
        return Err((
            "پیام خالی است؛ بنویس چه چیزی را در صحنه عوض کنم.".into(),
            "The message is empty; write what you want changed in the scene.".into(),
        ));
    }
    let lower = text.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
    let mut skills: Vec<&str> = Vec::new();
    if has(&["platform", "سکو", "سکوی"]) {
        skills.push("platform");
    }
    if has(&["light", "نور", "چراغ"]) {
        skills.push("light");
    }
    if has(&["star", "coin", "collectible", "ستاره", "سکه"]) {
        skills.push("star");
    }
    if has(&["weak", "سبک", "ضعیف", "graphics", "گرافیک"]) {
        skills.push("weak");
    }
    if has(&["co-op", "coop", "co op", "دونفره", "دو نفره"]) {
        skills.push("coop");
    }
    if has(&["cutscene", "cinematic", "سینمایی", "کات‌سین"]) {
        skills.push("cutscene");
    }
    if has(&["audio", "sound", "صدا", "موسیقی"]) {
        skills.push("audio");
    }
    if skills.is_empty() {
        return Err((
            "از این جمله ابزاری پیدا نشد. مثلاً بگو «یه سکو و یه نور اضافه کن»، «پریست رو سبک کن» یا «دونفره‌اش کن».".into(),
            "No tool matched that sentence. For example say \"add a platform and a light\", \"switch to weak preset\" or \"make it co-op\".".into(),
        ));
    }
    let seq = project.agent.plans.len() as u32 + 1;
    let hash = crate::hash_bytes(format!("{}:{}:{}", project.id, seq, lower).as_bytes());
    let plan_id = format!("plan-{}", &hash[..12]);
    let ns = format!("{}:agent:{}", project.id, plan_id);
    let mut steps = Vec::new();
    for (i, skill) in skills.iter().enumerate() {
        let index = i as u32 + 1;
        let step_id = format!("{plan_id}-step-{index}");
        let (title_fa, title_en, tool_id, risk, cost, time, commands, note_fa, note_en) = match *skill {
            "platform" => {
                let id = crate::templates::stable_id(&ns, "platform");
                let node = node_json(
                    &id,
                    "Agent platform",
                    [0.0, 4.0, 0.0],
                    "platform",
                    vec![
                        mesh_box([5.0, 0.4, 3.0]),
                        material("#c77dff", 0.65, 0.15, "#000000", 0.0),
                        collider_box([5.0, 0.4, 3.0]),
                        rigid_static(),
                    ],
                    vec!["agent", "platform"],
                );
                (
                    "افزودن سکو",
                    "Add platform",
                    "add_primitive",
                    "none",
                    10u64,
                    1.5,
                    vec![json!({"type": "createNode", "node": node})],
                    "یک سکوی ۵×۳ متری بالای صحنه ساخته می‌شود.",
                    "A 5×3 m platform is created above the scene.",
                )
            }
            "light" => {
                let id = crate::templates::stable_id(&ns, "light");
                let node = node_json(
                    &id,
                    "Agent omni light",
                    [2.0, 3.0, 2.0],
                    "light",
                    vec![json!({
                        "type": "light", "lightType": "omni", "color": [1.0, 0.85, 0.6],
                        "intensity": 1.2, "range": 12.0, "shadows": true,
                        "direction": [-50.0, -35.0, 0.0]
                    })],
                    vec!["agent", "light"],
                );
                (
                    "افزودن نور گرم",
                    "Add warm light",
                    "lighting_place_light",
                    "none",
                    10u64,
                    1.5,
                    vec![json!({"type": "createNode", "node": node})],
                    "یک نور نقطه‌ای گرم با شعاع ۱۲ متر اضافه می‌شود.",
                    "A warm omni light with 12 m range is added.",
                )
            }
            "star" => {
                let id = crate::templates::stable_id(&ns, "star");
                let node = node_json(
                    &id,
                    "Agent star",
                    [-3.0, 1.5, 2.0],
                    "collectible",
                    vec![
                        json!({"type": "mesh", "shape": {"kind": "sphere", "radius": 0.35}}),
                        material("#ffd166", 0.25, 0.4, "#ffb703", 0.8),
                        json!({"type": "collider", "shape": "sphere", "size": [0.7, 0.7, 0.7], "radius": 0.35, "height": 0.7, "trigger": true, "layer": "Pickup"}),
                    ],
                    vec!["agent", "collectible"],
                );
                (
                    "افزودن ستارهٔ درخشان",
                    "Add collectible star",
                    "add_primitive",
                    "none",
                    10u64,
                    1.5,
                    vec![json!({"type": "createNode", "node": node})],
                    "یک ستارهٔ جمع‌کردنی با درخشش ملایم اضافه می‌شود.",
                    "A collectible glowing star is added.",
                )
            }
            "weak" => (
                "تنظیم پریست گرافیکی سبک",
                "Switch to weak graphics preset",
                "graphics_set_preset",
                "none",
                8u64,
                0.5,
                vec![json!({"type": "setPreset", "preset": "weak"})],
                "پریست روی حالت سبک تنظیم می‌شود تا روی سیستم ضعیف روان بمونه.",
                "The preset switches to weak so weak systems stay smooth.",
            ),
            "coop" => (
                "تبدیل صحنه به دونفرهٔ محلی",
                "Convert scene to local co-op",
                "coop_convert_scene",
                "broad",
                12u64,
                2.0,
                vec![json!({"type": "convertSceneToCoop", "mode": "shared"})],
                "بازیکن دوم و نقطهٔ شروعش اضافه می‌شود؛ HUD و دوربین مشترک تنظیم می‌شوند.",
                "Player 2 and a second spawn are added with shared HUD and camera.",
            ),
            "cutscene" => (
                "ساختن صحنهٔ سینمایی معرفی",
                "Build cutscene intro template",
                "cutscene_apply_template",
                "broad",
                16u64,
                3.0,
                vec![json!({"type": "applyCutsceneTemplate", "variant": "intro", "seed": 28})],
                "صحنه به حیاط سینمایی با سه نما و گفت‌وگوی دوزبانه تبدیل می‌شود (قابل Undo).",
                "The scene is replaced with the cinematic courtyard, three shots and bilingual dialogue (undoable).",
            ),
            _ => (
                "ساختن میدان صدای نمایشی",
                "Build audio showcase",
                "audio_apply_showcase",
                "broad",
                16u64,
                3.0,
                vec![json!({"type": "applyAudioTemplate", "variant": "showcase", "seed": 27})],
                "میدان صدا با پنج گذرگاه میکسر، کلیپ‌های CC0 و موسیقی واکنشی ساخته می‌شود (قابل Undo).",
                "The audio plaza with five mixer buses, CC0 clips and adaptive music is built (undoable).",
            ),
        };
        let requires_confirmation = risk != "none";
        steps.push(AgentStep {
            id: step_id,
            index,
            title_fa: title_fa.into(),
            title_en: title_en.into(),
            tool_id: tool_id.into(),
            command_kinds: commands
                .iter()
                .filter_map(|c| c.get("type").and_then(Value::as_str).map(String::from))
                .collect(),
            commands,
            status: "pending".into(),
            risk: risk.into(),
            requires_confirmation,
            estimated_cost_tokens: cost,
            estimated_time_secs: time,
            note_fa: note_fa.into(),
            note_en: note_en.into(),
            error_fa: String::new(),
            error_en: String::new(),
            result_hash: String::new(),
        });
    }
    let mut risk_flags: Vec<String> = Vec::new();
    for s in &steps {
        if s.risk != "none" && !risk_flags.contains(&s.risk) {
            risk_flags.push(s.risk.clone());
        }
    }
    risk_flags.sort();
    let cost: u64 = steps.iter().map(|s| s.estimated_cost_tokens).sum();
    let time: f64 = steps.iter().map(|s| s.estimated_time_secs).sum();
    let preview_fa: Vec<String> = steps.iter().map(|s| s.title_fa.clone()).collect();
    let preview_en: Vec<String> = steps.iter().map(|s| s.title_en.clone()).collect();
    let title_fa = "برنامهٔ دستیار".to_string();
    let title_en = "Assistant plan".to_string();
    let plan = AgentPlan {
        id: plan_id.clone(),
        title_fa: title_fa.clone(),
        title_en: title_en.clone(),
        goal_fa: text.chars().take(200).collect(),
        goal_en: text.chars().take(200).collect(),
        status: "draft".into(),
        approved: false,
        steps,
        risk_flags,
        estimated_cost_tokens: cost,
        estimated_time_secs: time,
        created_seq: seq,
    };
    let reply_fa = format!(
        "برنامهٔ {} مرحله‌ای آماده شد و هنوز هیچ تغییری اعمال نشده: {}. اول تأییدش کن تا مرحله‌به‌مرحله با Command Bus اجرا بشه.",
        plan.steps.len(),
        preview_fa.join("، ")
    );
    let reply_en = format!(
        "A {}-step plan is ready and nothing has changed yet: {}. Approve it first, then it runs step by step through the Command Bus.",
        plan.steps.len(),
        preview_en.join(", ")
    );
    let _ = locale;
    Ok(AgentPlanDraft {
        plan,
        reply_fa,
        reply_en,
        matched_skills: skills.into_iter().map(String::from).collect(),
    })
}

pub fn approve_plan(config: &mut AgentConfig, plan_id: &str) -> Result<(), (String, String)> {
    let Some(plan) = config.plans.iter_mut().find(|p| p.id == plan_id) else {
        return Err((
            format!("برنامهٔ «{plan_id}» پیدا نشد."),
            format!("Plan \"{plan_id}\" was not found."),
        ));
    };
    if plan.status != "draft" || plan.approved {
        return Err((
            "فقط برنامهٔ پیش‌نویس و تأییدنشده قابل تأیید است.".into(),
            "Only an unapproved draft plan can be approved.".into(),
        ));
    }
    plan.approved = true;
    plan.status = "approved".into();
    config.active_plan_id = plan_id.to_string();
    Ok(())
}

pub fn reject_plan(config: &mut AgentConfig, plan_id: &str) -> Result<(), (String, String)> {
    let Some(plan) = config.plans.iter_mut().find(|p| p.id == plan_id) else {
        return Err((
            format!("برنامهٔ «{plan_id}» پیدا نشد."),
            format!("Plan \"{plan_id}\" was not found."),
        ));
    };
    if plan.status != "draft" && plan.status != "approved" {
        return Err((
            "این برنامه دیگه قابل رد کردن نیست؛ اگر شروع شده از توقف یا لغو استفاده کن.".into(),
            "This plan can no longer be rejected; use pause or cancel if it already started."
                .into(),
        ));
    }
    if plan.done_steps() > 0 {
        return Err((
            "برنامهٔ نیمه‌اجراشده را نمی‌شه کامل رد کرد؛ از لغو یا Undo استفاده کن.".into(),
            "A partly executed plan cannot be rejected; use cancel or Undo.".into(),
        ));
    }
    plan.approved = false;
    plan.status = "rejected".into();
    Ok(())
}

pub fn retry_failed_step(
    config: &mut AgentConfig,
    plan_id: &str,
    step_id: &str,
) -> Result<(), (String, String)> {
    let Some(plan) = config.plans.iter_mut().find(|p| p.id == plan_id) else {
        return Err((
            format!("برنامهٔ «{plan_id}» پیدا نشد."),
            format!("Plan \"{plan_id}\" was not found."),
        ));
    };
    let Some(step) = plan.step_mut(step_id) else {
        return Err((
            format!("مرحلهٔ «{step_id}» پیدا نشد."),
            format!("Step \"{step_id}\" was not found."),
        ));
    };
    if step.status != "failed" {
        return Err((
            "فقط مرحلهٔ ناموفق را می‌شه دوباره امتحان کرد.".into(),
            "Only a failed step can be retried.".into(),
        ));
    }
    step.status = "pending".into();
    step.error_fa.clear();
    step.error_en.clear();
    plan.status = "approved".into();
    Ok(())
}

/// Validates the checklist state machine and plan schema.
pub fn validate_agent(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let cfg = &project.agent;
    if cfg.is_default() {
        return out;
    }
    let issue =
        |code: &str, sev: IssueSeverity, path: String, fa: String, en: String| ValidationIssue {
            severity: sev,
            code: code.into(),
            node_id: None,
            path,
            message_fa: fa,
            message_en: en,
        };
    if cfg.schema_version > 99 {
        out.push(issue(
            "AGENT_SCHEMA_VERSION",
            IssueSeverity::Error,
            "agent.schemaVersion".into(),
            "نسخهٔ طرح دستیار نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Agent plan schema version cannot exceed 99.".into(),
        ));
    }
    if !cfg.active_plan_id.is_empty() && cfg.plan(&cfg.active_plan_id).is_none() {
        out.push(issue(
            "AGENT_PLAN",
            IssueSeverity::Error,
            "agent.activePlanId".into(),
            "برنامهٔ فعال به برنامهٔ ناموجود اشاره می‌کنه.".into(),
            "The active plan id points to a missing plan.".into(),
        ));
    }
    let mut plan_ids = BTreeSet::new();
    for (pi, plan) in cfg.plans.iter().enumerate() {
        let base = format!("agent.plans[{pi}]");
        if plan.id.trim().is_empty() || !plan_ids.insert(plan.id.as_str()) {
            out.push(issue(
                "AGENT_PLAN",
                IssueSeverity::Error,
                format!("{base}.id"),
                "شناسهٔ برنامه خالی یا تکراریه.".into(),
                "Plan id is empty or duplicated.".into(),
            ));
        }
        if plan.title_fa.trim().is_empty() || plan.title_en.trim().is_empty() {
            out.push(issue(
                "AGENT_PLAN",
                IssueSeverity::Error,
                format!("{base}.title"),
                "هر برنامه باید عنوان فارسی و انگلیسی داشته باشه.".into(),
                "Every plan needs Persian and English titles.".into(),
            ));
        }
        if !PLAN_STATUSES.contains(&plan.status.as_str()) {
            out.push(issue(
                "AGENT_PLAN",
                IssueSeverity::Error,
                format!("{base}.status"),
                format!("وضعیت برنامه «{}» شناخته نشد.", plan.status),
                format!("Plan status \"{}\" is not recognised.", plan.status),
            ));
        }
        let needs_approval = !matches!(plan.status.as_str(), "draft" | "rejected");
        if needs_approval && !plan.approved {
            out.push(issue(
                "AGENT_APPROVAL",
                IssueSeverity::Error,
                format!("{base}.approved"),
                "برنامه بدون تأیید بازیکن نمی‌تونه شروع یا تمام‌شده حساب بشه.".into(),
                "A plan cannot be approved/running/done without explicit user approval.".into(),
            ));
        }
        if matches!(plan.status.as_str(), "draft" | "rejected") && plan.approved {
            out.push(issue(
                "AGENT_APPROVAL",
                IssueSeverity::Error,
                format!("{base}.approved"),
                "برنامهٔ پیش‌نویس یا ردشده نباید تأییدشده علامت بخوره.".into(),
                "A draft or rejected plan must not be marked approved.".into(),
            ));
        }
        if plan.steps.len() > MAX_PLAN_STEPS {
            out.push(issue(
                "AGENT_BUDGET",
                IssueSeverity::Warning,
                format!("{base}.steps"),
                format!(
                    "برنامه {} مرحله داره؛ سقف {} مرحله‌ست و باید کوتاه‌ترش کنی.",
                    plan.steps.len(),
                    MAX_PLAN_STEPS
                ),
                format!(
                    "The plan has {} steps; the cap is {} and it should be shortened.",
                    plan.steps.len(),
                    MAX_PLAN_STEPS
                ),
            ));
        }
        if plan.estimated_cost_tokens > MAX_PLAN_COST_TOKENS {
            out.push(issue(
                "AGENT_BUDGET",
                IssueSeverity::Warning,
                format!("{base}.estimatedCostTokens"),
                format!(
                    "هزینهٔ تخمینی برنامه {} توکن از سقف {} بیشتره.",
                    plan.estimated_cost_tokens, MAX_PLAN_COST_TOKENS
                ),
                format!(
                    "The plan estimate {} tokens exceeds the cap {}.",
                    plan.estimated_cost_tokens, MAX_PLAN_COST_TOKENS
                ),
            ));
        }
        let mut step_ids = BTreeSet::new();
        let mut indexes = BTreeSet::new();
        for (si, step) in plan.steps.iter().enumerate() {
            let sp = format!("{base}.steps[{si}]");
            if step.id.trim().is_empty() || !step_ids.insert(step.id.as_str()) {
                out.push(issue(
                    "AGENT_STEP",
                    IssueSeverity::Error,
                    format!("{sp}.id"),
                    "شناسهٔ مرحله خالی یا تکراریه.".into(),
                    "Step id is empty or duplicated.".into(),
                ));
            }
            if !indexes.insert(step.index) || step.index == 0 {
                out.push(issue(
                    "AGENT_STEP",
                    IssueSeverity::Error,
                    format!("{sp}.index"),
                    "شمارهٔ مرحله باید یکتا و از ۱ شروع بشه.".into(),
                    "Step index must be unique and start at 1.".into(),
                ));
            }
            if !STEP_STATUSES.contains(&step.status.as_str()) {
                out.push(issue(
                    "AGENT_STEP",
                    IssueSeverity::Error,
                    format!("{sp}.status"),
                    format!("وضعیت مرحله «{}» شناخته نشد.", step.status),
                    format!("Step status \"{}\" is not recognised.", step.status),
                ));
            }
            if !RISK_FLAGS.contains(&step.risk.as_str()) {
                out.push(issue(
                    "AGENT_RISK",
                    IssueSeverity::Error,
                    format!("{sp}.risk"),
                    format!("سطح ریسک «{}» شناخته نشد.", step.risk),
                    format!("Risk flag \"{}\" is not recognised.", step.risk),
                ));
            }
            if (step.risk != "none") != step.requires_confirmation {
                out.push(issue(
                    "AGENT_RISK",
                    IssueSeverity::Error,
                    format!("{sp}.requiresConfirmation"),
                    "علامت تأیید مرحله با سطح ریسکش هماهنگ نیست.".into(),
                    "The step confirmation flag does not match its risk level.".into(),
                ));
            }
            let mut kinds = Vec::new();
            for (ci, cmd) in step.commands.iter().enumerate() {
                let kind = cmd.get("type").and_then(Value::as_str).unwrap_or("");
                if kind.is_empty() || FORBIDDEN_COMMANDS.contains(&kind) {
                    out.push(issue(
                        "AGENT_COMMAND",
                        IssueSeverity::Error,
                        format!("{sp}.commands[{ci}]"),
                        "فرمان مرحله خالی یا داخلی و غیرمجازه.".into(),
                        "The step command is empty or an internal/disallowed command.".into(),
                    ));
                }
                kinds.push(kind.to_string());
            }
            if step.command_kinds != kinds {
                out.push(issue(
                    "AGENT_COMMAND",
                    IssueSeverity::Error,
                    format!("{sp}.commandKinds"),
                    "فهرست نوع فرمان‌های مرحله با فرمان‌های واقعی هم‌خوان نیست.".into(),
                    "The step commandKinds list does not match its actual commands.".into(),
                ));
            }
        }
        let mut risks: Vec<String> = Vec::new();
        for s in &plan.steps {
            if s.risk != "none" && !risks.contains(&s.risk) {
                risks.push(s.risk.clone());
            }
        }
        risks.sort();
        if plan.risk_flags != risks {
            out.push(issue(
                "AGENT_RISK",
                IssueSeverity::Error,
                format!("{base}.riskFlags"),
                "فهرست ریسک برنامه با ریسک مرحله‌ها هم‌خوان نیست.".into(),
                "The plan risk flag list does not match the step risks.".into(),
            ));
        }
    }
    let mut vids = BTreeSet::new();
    for (ri, run) in cfg.vision_runs.iter().enumerate() {
        let base = format!("agent.visionRuns[{ri}]");
        if run.id.trim().is_empty() || !vids.insert(run.id.as_str()) {
            out.push(issue(
                "AGENT_VISION",
                IssueSeverity::Error,
                format!("{base}.id"),
                "شناسهٔ اجرای دید خالی یا تکراریه.".into(),
                "Vision run id is empty or duplicated.".into(),
            ));
        }
        if !VISION_STATUSES.contains(&run.status.as_str()) {
            out.push(issue(
                "AGENT_VISION",
                IssueSeverity::Error,
                format!("{base}.status"),
                format!("وضعیت اجرای دید «{}» شناخته نشد.", run.status),
                format!("Vision run status \"{}\" is not recognised.", run.status),
            ));
        }
        if run.max_iterations == 0
            || run.max_iterations > crate::agent_tools::VISION_MAX_ITERATIONS
            || run.max_steps == 0
            || run.max_steps > crate::agent_tools::VISION_MAX_STEPS
            || run.budget_tokens == 0
            || run.budget_tokens > crate::agent_tools::VISION_MAX_BUDGET_TOKENS
        {
            out.push(issue(
                "AGENT_VISION",
                IssueSeverity::Error,
                base.clone(),
                "سقف تکرار، مرحله یا بودجهٔ دید بیرون محدوده‌ست.".into(),
                "Vision iteration, step or budget cap is out of range.".into(),
            ));
        }
        if run.iterations.len() as u32 > run.max_iterations + 1 {
            out.push(issue(
                "AGENT_VISION",
                IssueSeverity::Error,
                format!("{base}.iterations"),
                "تعداد عکس‌برداری‌ها از سقف تکرار بیشتره.".into(),
                "Vision run captured more iterations than its cap allows.".into(),
            ));
        }
        if run.total_tokens > run.budget_tokens {
            out.push(issue(
                "AGENT_VISION",
                IssueSeverity::Error,
                format!("{base}.totalTokens"),
                "هزینهٔ اجرای دید از سقف بودجه رد شده.".into(),
                "Vision run cost exceeds its budget cap.".into(),
            ));
        }
    }
    let b = &cfg.safety.budgets;
    if b.project_tokens == 0
        || b.project_tokens > 1_000_000
        || b.session_tokens == 0
        || b.session_tokens > 1_000_000
        || !b.session_secs.is_finite()
        || !(5.0..=3600.0).contains(&b.session_secs)
    {
        out.push(issue(
            "AGENT_SAFETY",
            IssueSeverity::Error,
            "agent.safety.budgets".into(),
            "بودجهٔ توکن یا زمان نشست دستیار بیرون محدوده‌ست.".into(),
            "Assistant token or session time budget is out of range.".into(),
        ));
    }
    if b.session_tokens > b.project_tokens {
        out.push(issue(
            "AGENT_SAFETY",
            IssueSeverity::Warning,
            "agent.safety.budgets.sessionTokens".into(),
            "بودجهٔ نشست از بودجهٔ پروژه بیشتره؛ سقف پروژه زودتر جلوش رو می‌گیره.".into(),
            "The session budget is larger than the project budget; the project cap stops it sooner.".into(),
        ));
    }
    out
}
