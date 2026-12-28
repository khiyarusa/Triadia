//! Stage 24 adventure: fa-first dialogue trees, quests, inventory items,
//! NPC interaction, accessibility and a deterministic village template.

use crate::state_ui::{default_menus, HudWidget, SaveConfig, StateUiConfig, VariableDef};
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const ADVENTURE_TEMPLATE_ID: &str = "adventure-template-v1";
pub const ADVENTURE_TEMPLATE_VERSION: u32 = 1;
pub const DIALOGUE_SPEEDS: [&str; 4] = ["slow", "normal", "fast", "instant"];
pub const OBJECTIVE_KINDS: [&str; 5] = ["talk", "fetch", "return", "reach", "custom"];
pub const INVENTORY_LAYOUTS: [&str; 2] = ["grid", "list"];
pub const EQUIP_SLOTS: [&str; 3] = ["weapon", "armor", "trinket"];
pub const EFFECT_KINDS: [&str; 9] = [
    "setVar",
    "addVar",
    "giveItem",
    "takeItem",
    "startQuest",
    "setQuestStage",
    "advanceQuest",
    "addReputation",
    "cameraMove",
];
pub const CONDITION_OPS: [&str; 7] = ["==", "!=", ">", ">=", "<", "<=", "has"];
pub const CC0_ICON_IDS: [&str; 4] = [
    "polyhaven:metal_plate",
    "polyhaven:brown_planks_05",
    "polyhaven:brick_wall_001",
    "polyhaven:aerial_beach_01",
];

fn default_version() -> u32 {
    ADVENTURE_TEMPLATE_VERSION
}
fn default_true() -> bool {
    true
}
fn default_speed_preset() -> String {
    "normal".into()
}
fn default_text_speed() -> f64 {
    42.0
}
fn default_backlog() -> u32 {
    60
}
fn default_subtitle_scale() -> f64 {
    1.0
}
fn default_layout() -> String {
    "grid".into()
}
fn default_columns() -> u32 {
    4
}
fn default_capacity() -> u32 {
    16
}
fn default_weight_limit() -> f64 {
    20.0
}
fn default_prompt_fa() -> String {
    "برای گفت‌وگو E رو بزن".into()
}
fn default_prompt_en() -> String {
    "Press E to talk".into()
}
fn default_facing_range() -> f64 {
    2.6
}
fn default_max_stack() -> u32 {
    9
}
fn default_weight() -> f64 {
    0.5
}
fn default_op() -> String {
    "==".into()
}
fn default_marker_radius() -> f64 {
    1.5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueCondition {
    #[serde(default)]
    pub variable: String,
    #[serde(default = "default_op")]
    pub op: String,
    #[serde(default)]
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoryEffect {
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub value: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueChoice {
    pub id: String,
    #[serde(default)]
    pub text_fa: String,
    #[serde(default)]
    pub text_en: String,
    #[serde(default)]
    pub next_line_id: Option<String>,
    #[serde(default)]
    pub conditions: Vec<DialogueCondition>,
    #[serde(default)]
    pub effects: Vec<StoryEffect>,
    #[serde(default)]
    pub once: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueLine {
    pub id: String,
    #[serde(default)]
    pub speaker_fa: String,
    #[serde(default)]
    pub speaker_en: String,
    #[serde(default)]
    pub text_fa: String,
    #[serde(default)]
    pub text_en: String,
    #[serde(default)]
    pub portrait_asset_id: Option<String>,
    #[serde(default)]
    pub voice_asset_id: Option<String>,
    #[serde(default = "default_true")]
    pub voice_stub: bool,
    #[serde(default)]
    pub text_speed: Option<f64>,
    #[serde(default)]
    pub camera_move: Option<String>,
    #[serde(default)]
    pub timeline_cue: Option<String>,
    #[serde(default)]
    pub conditions: Vec<DialogueCondition>,
    #[serde(default)]
    pub effects: Vec<StoryEffect>,
    #[serde(default)]
    pub next_line_id: Option<String>,
    #[serde(default)]
    pub choices: Vec<DialogueChoice>,
    #[serde(default)]
    pub ending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueTree {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub npc_node_id: String,
    #[serde(default)]
    pub start_line_id: String,
    #[serde(default)]
    pub lines: Vec<DialogueLine>,
    #[serde(default)]
    pub repeatable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemStack {
    pub item_id: String,
    #[serde(default = "default_max_stack")]
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemDef {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_fa: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub icon_asset_id: Option<String>,
    #[serde(default)]
    pub icon_source_url: String,
    #[serde(default)]
    pub icon_licence: String,
    #[serde(default)]
    pub icon_licence_url: String,
    #[serde(default)]
    pub icon_author: String,
    #[serde(default)]
    pub icon_hash: String,
    #[serde(default = "default_true")]
    pub stackable: bool,
    #[serde(default = "default_max_stack")]
    pub max_stack: u32,
    #[serde(default = "default_weight")]
    pub weight: f64,
    #[serde(default)]
    pub usable: bool,
    #[serde(default)]
    pub equip_slot: Option<String>,
    #[serde(default)]
    pub use_effects: Vec<StoryEffect>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestObjective {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default = "default_max_stack")]
    pub count: u32,
    #[serde(default)]
    pub text_fa: String,
    #[serde(default)]
    pub text_en: String,
    #[serde(default)]
    pub marker_node_id: Option<String>,
    #[serde(default = "default_marker_radius")]
    pub marker_radius: f64,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestStage {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub objectives: Vec<QuestObjective>,
    #[serde(default)]
    pub next_stage_id: Option<String>,
    #[serde(default)]
    pub rewards: Vec<StoryEffect>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestDef {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_fa: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub giver_node_id: String,
    #[serde(default)]
    pub start_stage_id: String,
    #[serde(default)]
    pub stages: Vec<QuestStage>,
    #[serde(default)]
    pub repeatable: bool,
    #[serde(default = "default_true")]
    pub journal_visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InventoryConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_layout")]
    pub layout: String,
    #[serde(default = "default_columns")]
    pub columns: u32,
    #[serde(default = "default_capacity")]
    pub capacity: u32,
    #[serde(default = "default_true")]
    pub show_weight: bool,
    #[serde(default = "default_weight_limit")]
    pub weight_limit: f64,
    #[serde(default)]
    pub equip_slots: Vec<String>,
    #[serde(default = "default_true")]
    pub rtl_mirror: bool,
    #[serde(default = "default_true")]
    pub controller_nav: bool,
    #[serde(default = "default_true")]
    pub touch_nav: bool,
}
impl Default for InventoryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            layout: default_layout(),
            columns: default_columns(),
            capacity: default_capacity(),
            show_weight: true,
            weight_limit: default_weight_limit(),
            equip_slots: vec!["weapon".into(), "trinket".into()],
            rtl_mirror: true,
            controller_nav: true,
            touch_nav: true,
        }
    }
}
impl InventoryConfig {
    pub fn is_default(&self) -> bool {
        *self == InventoryConfig::default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NpcInteraction {
    pub id: String,
    #[serde(default)]
    pub npc_node_id: String,
    #[serde(default = "default_prompt_fa")]
    pub prompt_fa: String,
    #[serde(default = "default_prompt_en")]
    pub prompt_en: String,
    #[serde(default)]
    pub dialogue_tree_id: Option<String>,
    #[serde(default)]
    pub quest_id: Option<String>,
    #[serde(default = "default_facing_range")]
    pub facing_range: f64,
    #[serde(default = "default_true")]
    pub face_player: bool,
    #[serde(default)]
    pub schedule_stub: String,
    #[serde(default)]
    pub schedule_times: Vec<String>,
    #[serde(default)]
    pub reputation_variable: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccessibilityConfig {
    #[serde(default = "default_text_speed")]
    pub text_speed_chars_per_sec: f64,
    #[serde(default = "default_speed_preset")]
    pub text_speed_preset: String,
    #[serde(default = "default_true")]
    pub skippable: bool,
    #[serde(default = "default_true")]
    pub fast_forward: bool,
    #[serde(default = "default_backlog")]
    pub backlog_size: u32,
    #[serde(default)]
    pub auto_advance: bool,
    #[serde(default = "default_subtitle_scale")]
    pub subtitle_scale: f64,
}
impl Default for AccessibilityConfig {
    fn default() -> Self {
        Self {
            text_speed_chars_per_sec: default_text_speed(),
            text_speed_preset: default_speed_preset(),
            skippable: true,
            fast_forward: true,
            backlog_size: default_backlog(),
            auto_advance: false,
            subtitle_scale: default_subtitle_scale(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneHook {
    pub id: String,
    #[serde(default)]
    pub dialogue_tree_id: String,
    #[serde(default)]
    pub line_id: String,
    #[serde(default)]
    pub camera_move: String,
    #[serde(default)]
    pub hold_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdventureConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player_node_id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dialogues: Vec<DialogueTree>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quests: Vec<QuestDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ItemDef>,
    #[serde(default)]
    pub inventory: InventoryConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npcs: Vec<NpcInteraction>,
    #[serde(default)]
    pub accessibility: AccessibilityConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cutscene_hooks: Vec<CutsceneHook>,
}
impl AccessibilityConfig {
    pub fn is_default(&self) -> bool {
        *self == AccessibilityConfig::default()
    }
}
impl Default for AdventureConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: ADVENTURE_TEMPLATE_VERSION,
            variant: String::new(),
            player_node_id: String::new(),
            dialogues: Vec::new(),
            quests: Vec::new(),
            items: Vec::new(),
            inventory: InventoryConfig::default(),
            npcs: Vec::new(),
            accessibility: AccessibilityConfig::default(),
            cutscene_hooks: Vec::new(),
        }
    }
}
impl AdventureConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.player_node_id.is_empty()
            && self.dialogues.is_empty()
            && self.quests.is_empty()
            && self.items.is_empty()
            && self.inventory.is_default()
            && self.npcs.is_empty()
            && self.accessibility.is_default()
            && self.cutscene_hooks.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IconRecord {
    pub id: String,
    pub name: String,
    pub source_url: String,
    pub author: String,
    pub licence: String,
    pub licence_url: String,
    pub licence_evidence: String,
    pub hash: String,
}

/// Deterministic icon record from the project's approved CC0 registry subset.
pub fn cc0_icon_record(id: &str) -> Option<IconRecord> {
    let (name, source_url, author) = match id {
        "polyhaven:metal_plate" => (
            "Metal Plate",
            "https://polyhaven.com/a/metal_plate",
            "Rob Tuytel",
        ),
        "polyhaven:brown_planks_05" => (
            "Brown Planks 05",
            "https://polyhaven.com/a/brown_planks_05",
            "Rob Tuytel",
        ),
        "polyhaven:brick_wall_001" => (
            "Brick Wall 001",
            "https://polyhaven.com/a/brick_wall_001",
            "Rob Tuytel, Dimitrios Savva",
        ),
        "polyhaven:aerial_beach_01" => (
            "Aerial Beach 01",
            "https://polyhaven.com/a/aerial_beach_01",
            "Rob Tuytel",
        ),
        _ => return None,
    };
    let hash = crate::hash_bytes(format!("cc0-icon:{id}").as_bytes());
    Some(IconRecord {
        id: id.into(),
        name: name.into(),
        source_url: source_url.into(),
        author: author.into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        licence_evidence: "CC0 confirmed on the Poly Haven asset API listing and polyhaven.com/license (verified 2026-12-26)".into(),
        hash,
    })
}

pub fn cc0_icon_catalogue() -> Vec<IconRecord> {
    CC0_ICON_IDS
        .iter()
        .filter_map(|id| cc0_icon_record(id))
        .collect()
}

pub fn adventure_library() -> Value {
    serde_json::json!({
        "templateId": ADVENTURE_TEMPLATE_ID,
        "templateVersion": ADVENTURE_TEMPLATE_VERSION,
        "variants": [{
            "id": "village",
            "nameFa": "دهکدهٔ ماجراجویی",
            "nameEn": "Adventure village",
            "summaryFa": "دهکدهٔ کوچک با سالمند، بازرگان و بچه؛ گفت‌وگوی دوزبانه، مأموریت «فانوس گم‌شده» (گفت‌وگو، برداشتن، برگشتن)، کیف و ذخیره.",
            "summaryEn": "Small village with an elder, merchant and child; bilingual dialogue, the Lost Lantern quest (talk, fetch, return), inventory and saving."
        }],
        "dialogueSpeeds": DIALOGUE_SPEEDS,
        "objectiveKinds": OBJECTIVE_KINDS,
        "inventoryLayouts": INVENTORY_LAYOUTS,
        "equipSlots": EQUIP_SLOTS,
        "effectKinds": EFFECT_KINDS,
        "conditionOps": CONDITION_OPS,
        "icons": cc0_icon_catalogue(),
        "itemPresets": [
            {"id": "lantern", "nameFa": "فانوس قدیمی", "nameEn": "Old lantern", "icon": "🏮", "iconAssetId": "polyhaven:metal_plate", "stackable": false, "weight": 1.2, "usable": true},
            {"id": "bread", "nameFa": "قرص نان", "nameEn": "Bread loaf", "icon": "🍞", "iconAssetId": "polyhaven:brown_planks_05", "stackable": true, "maxStack": 9, "weight": 0.4, "usable": true},
            {"id": "herb", "nameFa": "سبزی کوهی", "nameEn": "Mountain herb", "icon": "🌿", "iconAssetId": "polyhaven:aerial_beach_01", "stackable": true, "maxStack": 9, "weight": 0.2, "usable": true},
            {"id": "coin", "nameFa": "سکهٔ مسی", "nameEn": "Copper coin", "icon": "🪙", "iconAssetId": "polyhaven:metal_plate", "stackable": true, "maxStack": 99, "weight": 0.05, "usable": false}
        ],
        "defaultAccessibility": AccessibilityConfig::default(),
        "defaultInventory": InventoryConfig::default(),
        "weakBudget": {"items": 20, "quests": 6, "dialogues": 8, "activeAudio": 2},
        "weakTargetFps": 30,
    })
}

fn issue(code: &str, sev: IssueSeverity, path: String, fa: String, en: String) -> ValidationIssue {
    ValidationIssue {
        severity: sev,
        code: code.into(),
        node_id: None,
        path,
        message_fa: fa,
        message_en: en,
    }
}

/// Returns path strings for every fa/en field missing one side. Empty means
/// the fa-first authoring and English parallel text are complete.
pub fn missing_translations(c: &AdventureConfig) -> Vec<String> {
    let mut gaps = Vec::new();
    let mut pair = |path: String, fa: &str, en: &str| {
        if fa.trim().is_empty() || en.trim().is_empty() {
            gaps.push(path);
        }
    };
    for (ti, t) in c.dialogues.iter().enumerate() {
        pair(format!("dialogues[{ti}].name"), &t.name_fa, &t.name_en);
        for (li, l) in t.lines.iter().enumerate() {
            let p = format!("dialogues[{ti}].lines[{li}]");
            pair(format!("{p}.speaker"), &l.speaker_fa, &l.speaker_en);
            pair(format!("{p}.text"), &l.text_fa, &l.text_en);
            for (ci, ch) in l.choices.iter().enumerate() {
                pair(format!("{p}.choices[{ci}].text"), &ch.text_fa, &ch.text_en);
            }
        }
    }
    for (qi, q) in c.quests.iter().enumerate() {
        let p = format!("quests[{qi}]");
        pair(format!("{p}.name"), &q.name_fa, &q.name_en);
        pair(
            format!("{p}.description"),
            &q.description_fa,
            &q.description_en,
        );
        for (si, s) in q.stages.iter().enumerate() {
            pair(format!("{p}.stages[{si}].name"), &s.name_fa, &s.name_en);
            for (oi, o) in s.objectives.iter().enumerate() {
                pair(
                    format!("{p}.stages[{si}].objectives[{oi}].text"),
                    &o.text_fa,
                    &o.text_en,
                );
            }
        }
    }
    for (ii, it) in c.items.iter().enumerate() {
        let p = format!("items[{ii}]");
        pair(format!("{p}.name"), &it.name_fa, &it.name_en);
        pair(
            format!("{p}.description"),
            &it.description_fa,
            &it.description_en,
        );
    }
    for (ni, n) in c.npcs.iter().enumerate() {
        pair(format!("npcs[{ni}].prompt"), &n.prompt_fa, &n.prompt_en);
    }
    gaps
}

fn reachable_from(start: &str, edges: &BTreeMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![start.to_string()];
    while let Some(cur) = stack.pop() {
        if !seen.insert(cur.clone()) {
            continue;
        }
        if let Some(nexts) = edges.get(&cur) {
            for n in nexts {
                if !seen.contains(n) {
                    stack.push(n.clone());
                }
            }
        }
    }
    seen
}

pub fn validate_dialogue_tree(
    t: &DialogueTree,
    project: &Project,
    c: &AdventureConfig,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let base = format!("adventure.dialogues[{}]", t.id);
    let vars: BTreeSet<&str> = project
        .state_ui
        .variables
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    let items: BTreeSet<&str> = c.items.iter().map(|i| i.id.as_str()).collect();
    let quests: BTreeSet<&str> = c.quests.iter().map(|q| q.id.as_str()).collect();
    let mut line_ids = BTreeSet::new();
    for l in &t.lines {
        if l.id.trim().is_empty() || !line_ids.insert(l.id.as_str()) {
            out.push(issue(
                "ADVENTURE_DIALOGUE",
                IssueSeverity::Error,
                format!("{base}.lines"),
                format!("شناسهٔ گرهٔ گفت‌وگوی «{}» خالی یا تکراریه.", l.id),
                format!("Dialogue node id \"{}\" is empty or duplicated.", l.id),
            ));
        }
    }
    if !line_ids.contains(t.start_line_id.as_str()) {
        out.push(issue(
            "ADVENTURE_DIALOGUE_START",
            IssueSeverity::Error,
            format!("{base}.startLineId"),
            "گرهٔ شروع گفت‌وگو در فهرست گره‌ها نیست.".into(),
            "The dialogue start line is not in the line list.".into(),
        ));
    }
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let check_effects = |effects: &[StoryEffect], path: &str, out: &mut Vec<ValidationIssue>| {
        for e in effects {
            let target_ok = match e.kind.as_str() {
                "setVar" | "addVar" | "addReputation" => vars.contains(e.target.as_str()),
                "giveItem" | "takeItem" => items.contains(e.target.as_str()),
                "startQuest" | "setQuestStage" | "advanceQuest" => {
                    quests.contains(e.target.as_str())
                }
                "cameraMove" => {
                    !e.target.trim().is_empty() || !e.value.as_str().unwrap_or("").trim().is_empty()
                }
                _ => false,
            };
            if !EFFECT_KINDS.contains(&e.kind.as_str()) || !target_ok {
                out.push(issue(
                    "ADVENTURE_EFFECT_TARGET",
                    IssueSeverity::Error,
                    path.into(),
                    format!("اثر «{}» به «{}» اشاره می‌کنه که در متغیرها/آیتم‌ها/مأموریت‌ها نیست.", e.kind, e.target),
                    format!("Effect \"{}\" targets \"{}\" which is not a known variable, item or quest.", e.kind, e.target),
                ));
            }
        }
    };
    let check_conditions = |conds: &[DialogueCondition],
                            path: &str,
                            out: &mut Vec<ValidationIssue>| {
        for cd in conds {
            if !vars.contains(cd.variable.as_str()) || !CONDITION_OPS.contains(&cd.op.as_str()) {
                out.push(issue(
                    "ADVENTURE_CONDITION",
                    IssueSeverity::Error,
                    path.into(),
                    format!("شرط متغیر «{}» با عملگر «{}» نامعتبره.", cd.variable, cd.op),
                    format!(
                        "Condition on variable \"{}\" with operator \"{}\" is invalid.",
                        cd.variable, cd.op
                    ),
                ));
            }
        }
    };
    for l in &t.lines {
        let p = format!("{base}.lines[{}]", l.id);
        let mut nexts = Vec::new();
        if let Some(n) = &l.next_line_id {
            if !line_ids.contains(n.as_str()) {
                out.push(issue(
                    "ADVENTURE_CHOICE_TARGET",
                    IssueSeverity::Error,
                    format!("{p}.nextLineId"),
                    format!("ادامهٔ گرهٔ «{}» به گرهٔ ناموجود «{n}» می‌ره.", l.id),
                    format!("Line \"{}\" continues to missing line \"{n}\".", l.id),
                ));
            } else {
                nexts.push(n.clone());
            }
        }
        if l.choices.is_empty() && l.next_line_id.is_none() && !l.ending {
            out.push(issue(
                "ADVENTURE_SOFTLOCK",
                IssueSeverity::Error,
                format!("{p}.ending"),
                format!("گرهٔ «{}» نه انتخابی داره نه ادامه نه پایان؛ بازیکن گیر می‌کنه.", l.id),
                format!("Line \"{}\" has no choices, no next line and no ending; the player would soft-lock.", l.id),
            ));
        }
        if l.ending && (!l.choices.is_empty() || l.next_line_id.is_some()) {
            out.push(issue(
                "ADVENTURE_SOFTLOCK",
                IssueSeverity::Error,
                format!("{p}.ending"),
                format!("گرهٔ «{}» هم پایانه‌ست هم ادامه داره.", l.id),
                format!("Line \"{}\" is marked ending but also continues.", l.id),
            ));
        }
        if let Some(speed) = l.text_speed {
            if !(5.0..=200.0).contains(&speed) {
                out.push(issue(
                    "ADVENTURE_TEXT_SPEED",
                    IssueSeverity::Error,
                    format!("{p}.textSpeed"),
                    "سرعت نمایش متن باید بین ۵ تا ۲۰۰ نویسه در ثانیه باشه.".into(),
                    "Text speed must be between 5 and 200 characters per second.".into(),
                ));
            }
        }
        check_conditions(&l.conditions, &format!("{p}.conditions"), &mut out);
        check_effects(&l.effects, &format!("{p}.effects"), &mut out);
        let mut choice_ids = BTreeSet::new();
        for ch in &l.choices {
            let cp = format!("{p}.choices[{}]", ch.id);
            if ch.id.trim().is_empty() || !choice_ids.insert(ch.id.as_str()) {
                out.push(issue(
                    "ADVENTURE_DIALOGUE",
                    IssueSeverity::Error,
                    cp.clone(),
                    format!("شناسهٔ انتخاب «{}» خالی یا تکراریه.", ch.id),
                    format!("Choice id \"{}\" is empty or duplicated.", ch.id),
                ));
            }
            match &ch.next_line_id {
                Some(n) if line_ids.contains(n.as_str()) => nexts.push(n.clone()),
                Some(n) => out.push(issue(
                    "ADVENTURE_CHOICE_TARGET",
                    IssueSeverity::Error,
                    format!("{cp}.nextLineId"),
                    format!("انتخاب «{}» به گرهٔ ناموجود «{n}» می‌ره.", ch.id),
                    format!("Choice \"{}\" points to missing line \"{n}\".", ch.id),
                )),
                None if !l.ending => out.push(issue(
                    "ADVENTURE_SOFTLOCK",
                    IssueSeverity::Error,
                    format!("{cp}.nextLineId"),
                    format!("انتخاب «{}» ادامه نداره و بازیکن گیر می‌کنه.", ch.id),
                    format!(
                        "Choice \"{}\" has no continuation and would soft-lock.",
                        ch.id
                    ),
                )),
                None => {}
            }
            check_conditions(&ch.conditions, &format!("{cp}.conditions"), &mut out);
            check_effects(&ch.effects, &format!("{cp}.effects"), &mut out);
        }
        edges.insert(l.id.clone(), nexts);
    }
    if line_ids.contains(t.start_line_id.as_str()) {
        let seen = reachable_from(&t.start_line_id, &edges);
        for l in &t.lines {
            if !seen.contains(&l.id) {
                out.push(issue(
                    "ADVENTURE_DIALOGUE_UNREACHABLE",
                    IssueSeverity::Warning,
                    format!("{base}.lines[{}]", l.id),
                    format!("گرهٔ «{}» از شروع گفت‌وگو قابل دسترسی نیست.", l.id),
                    format!("Line \"{}\" is unreachable from the dialogue start.", l.id),
                ));
            }
        }
        let has_ending = t.lines.iter().any(|l| l.ending && seen.contains(&l.id));
        if !has_ending {
            out.push(issue(
                "ADVENTURE_SOFTLOCK",
                IssueSeverity::Error,
                format!("{base}.lines"),
                "گفت‌وگو هیچ پایان قابل دسترسی نداره.".into(),
                "The dialogue has no reachable ending.".into(),
            ));
        }
    }
    out
}

pub fn validate_quest(
    q: &QuestDef,
    project: &Project,
    c: &AdventureConfig,
) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let base = format!("adventure.quests[{}]", q.id);
    let nodes: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let items: BTreeSet<&str> = c.items.iter().map(|i| i.id.as_str()).collect();
    let npcs: BTreeSet<&str> = c.npcs.iter().map(|n| n.npc_node_id.as_str()).collect();
    if !q.giver_node_id.is_empty() && !nodes.contains(q.giver_node_id.as_str()) {
        out.push(issue(
            "ADVENTURE_QUEST_MISSING_NPC",
            IssueSeverity::Error,
            format!("{base}.giverNodeId"),
            format!(
                "مأموریت «{}» به NPC ناموجود «{}» وصل شده.",
                q.name_fa, q.giver_node_id
            ),
            format!(
                "Quest \"{}\" points to missing NPC node \"{}\".",
                q.name_en, q.giver_node_id
            ),
        ));
    }
    let mut stage_ids = BTreeSet::new();
    for s in &q.stages {
        if s.id.trim().is_empty() || !stage_ids.insert(s.id.as_str()) {
            out.push(issue(
                "ADVENTURE_QUEST_STAGE",
                IssueSeverity::Error,
                format!("{base}.stages"),
                format!("شناسهٔ مرحلهٔ «{}» خالی یا تکراریه.", s.id),
                format!("Quest stage id \"{}\" is empty or duplicated.", s.id),
            ));
        }
    }
    if !stage_ids.contains(q.start_stage_id.as_str()) {
        out.push(issue(
            "ADVENTURE_QUEST_STAGE",
            IssueSeverity::Error,
            format!("{base}.startStageId"),
            "مرحلهٔ شروع مأموریت در فهرست مرحله‌ها نیست.".into(),
            "The quest start stage is not in the stage list.".into(),
        ));
    }
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in &q.stages {
        let p = format!("{base}.stages[{}]", s.id);
        let mut nexts = Vec::new();
        if let Some(n) = &s.next_stage_id {
            if !stage_ids.contains(n.as_str()) {
                out.push(issue(
                    "ADVENTURE_QUEST_STAGE",
                    IssueSeverity::Error,
                    format!("{p}.nextStageId"),
                    format!("مرحلهٔ «{}» به مرحلهٔ ناموجود «{n}» می‌ره.", s.id),
                    format!("Stage \"{}\" points to missing stage \"{n}\".", s.id),
                ));
            } else {
                nexts.push(n.clone());
            }
        }
        edges.insert(s.id.clone(), nexts);
        if s.objectives.is_empty() {
            out.push(issue(
                "ADVENTURE_QUEST_STAGE",
                IssueSeverity::Error,
                format!("{p}.objectives"),
                format!("مرحلهٔ «{}» هیچ هدفی نداره.", s.id),
                format!("Stage \"{}\" has no objectives.", s.id),
            ));
        }
        let mut obj_ids = BTreeSet::new();
        for (oi, o) in s.objectives.iter().enumerate() {
            let op = format!("{p}.objectives[{oi}]");
            if o.id.trim().is_empty() || !obj_ids.insert(o.id.as_str()) {
                out.push(issue(
                    "ADVENTURE_QUEST_STAGE",
                    IssueSeverity::Error,
                    op.clone(),
                    "شناسهٔ هدف مأموریت خالی یا تکراریه.".into(),
                    "Quest objective id is empty or duplicated.".into(),
                ));
            }
            if !OBJECTIVE_KINDS.contains(&o.kind.as_str()) || o.count == 0 || o.count > 99 {
                out.push(issue(
                    "ADVENTURE_QUEST_STAGE",
                    IssueSeverity::Error,
                    op.clone(),
                    format!("نوع یا تعداد هدف «{}» نامعتبره.", o.id),
                    format!("Objective \"{}\" has an invalid kind or count.", o.id),
                ));
            }
            match o.kind.as_str() {
                "fetch" => {
                    if !items.contains(o.target.as_str()) {
                        out.push(issue(
                            "ADVENTURE_QUEST_MISSING_ITEM",
                            IssueSeverity::Error,
                            format!("{op}.target"),
                            format!(
                                "هدف «{}» آیتم «{}» رو می‌خواد که در فهرست آیتم‌ها نیست.",
                                o.text_fa, o.target
                            ),
                            format!(
                                "Objective \"{}\" needs item \"{}\" which is not defined.",
                                o.text_en, o.target
                            ),
                        ));
                    }
                }
                "talk" | "return" => {
                    if !nodes.contains(o.target.as_str()) && !npcs.contains(o.target.as_str()) {
                        out.push(issue(
                            "ADVENTURE_QUEST_MISSING_NPC",
                            IssueSeverity::Error,
                            format!("{op}.target"),
                            format!(
                                "هدف «{}» به NPC «{}» اشاره می‌کنه که در صحنه نیست.",
                                o.text_fa, o.target
                            ),
                            format!(
                                "Objective \"{}\" points to NPC \"{}\" which is not in the scene.",
                                o.text_en, o.target
                            ),
                        ));
                    }
                }
                _ => {}
            }
            if let Some(m) = &o.marker_node_id {
                if !m.is_empty() && !nodes.contains(m.as_str()) {
                    out.push(issue(
                        "ADVENTURE_QUEST_MISSING_NPC",
                        IssueSeverity::Error,
                        format!("{op}.markerNodeId"),
                        format!("نشانگر هدف «{}» روی گرهٔ ناموجود «{m}» تنظیم شده.", o.id),
                        format!(
                            "Objective \"{}\" marker points to missing node \"{m}\".",
                            o.id
                        ),
                    ));
                }
            }
        }
        for e in &s.rewards {
            let ok = match e.kind.as_str() {
                "giveItem" | "takeItem" => items.contains(e.target.as_str()),
                "setVar" | "addVar" | "addReputation" => project
                    .state_ui
                    .variables
                    .iter()
                    .any(|v| v.name == e.target),
                _ => false,
            };
            if !ok {
                out.push(issue(
                    "ADVENTURE_EFFECT_TARGET",
                    IssueSeverity::Error,
                    format!("{p}.rewards"),
                    format!("پاداش نامعتبر «{}» برای مرحلهٔ «{}».", e.kind, s.id),
                    format!("Invalid reward \"{}\" on stage \"{}\".", e.kind, s.id),
                ));
            }
        }
    }
    if stage_ids.contains(q.start_stage_id.as_str()) {
        let seen = reachable_from(&q.start_stage_id, &edges);
        for s in &q.stages {
            if !seen.contains(&s.id) {
                out.push(issue(
                    "ADVENTURE_QUEST_UNREACHABLE",
                    IssueSeverity::Warning,
                    format!("{base}.stages[{}]", s.id),
                    format!("مرحلهٔ «{}» از شروع مأموریت قابل دسترسی نیست.", s.id),
                    format!("Stage \"{}\" is unreachable from the quest start.", s.id),
                ));
            }
        }
        let has_terminal = q
            .stages
            .iter()
            .any(|s| s.next_stage_id.is_none() && seen.contains(&s.id));
        if !q.repeatable && !has_terminal {
            out.push(issue(
                "ADVENTURE_QUEST_STAGE",
                IssueSeverity::Error,
                format!("{base}.stages"),
                "مأموریت تکرارشدنی نیست ولی هیچ مرحلهٔ پایانی نداره.".into(),
                "Quest is not repeatable but has no terminal stage.".into(),
            ));
        }
    }
    out
}

pub fn validate_item(it: &ItemDef, project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let base = format!("adventure.items[{}]", it.id);
    if it.id.trim().is_empty()
        || it.name_fa.trim().is_empty()
        || it.name_en.trim().is_empty()
        || !(0.0..=100.0).contains(&it.weight)
        || it.max_stack == 0
        || it.max_stack > 999
        || (!it.stackable && it.max_stack != 1)
    {
        out.push(issue(
            "ADVENTURE_ITEM",
            IssueSeverity::Error,
            base.clone(),
            format!("آیتم «{}» نام، وزن یا سقف پشتهٔ نامعتبر داره.", it.name_fa),
            format!(
                "Item \"{}\" has an invalid name, weight or stack limit.",
                it.name_en
            ),
        ));
    }
    if let Some(slot) = &it.equip_slot {
        if !slot.is_empty() && !EQUIP_SLOTS.contains(&slot.as_str()) {
            out.push(issue(
                "ADVENTURE_ITEM",
                IssueSeverity::Error,
                format!("{base}.equipSlot"),
                format!("جای تجهیز «{slot}» برای آیتم «{}» شناخته نشد.", it.id),
                format!(
                    "Equip slot \"{slot}\" on item \"{}\" is not recognised.",
                    it.id
                ),
            ));
        }
    }
    if let Some(icon_id) = &it.icon_asset_id {
        if !icon_id.is_empty() {
            let known = cc0_icon_record(icon_id).is_some()
                || project.assets.iter().any(|a| a.id == *icon_id);
            if !known {
                out.push(issue(
                    "ADVENTURE_ICON_LICENCE",
                    IssueSeverity::Error,
                    format!("{base}.iconAssetId"),
                    format!("آیکن «{icon_id}» نه در دارایی‌های پروژه‌ست نه در فهرست CC0 تأییدشده؛ منبع و مجوزش معلوم نیست."),
                    format!("Icon \"{icon_id}\" is neither a project asset nor in the approved CC0 registry; its source and licence are unknown."),
                ));
            } else if it.icon_licence.trim().is_empty()
                || it.icon_source_url.trim().is_empty()
                || it.icon_hash.trim().is_empty()
            {
                out.push(issue(
                    "ADVENTURE_ICON_LICENCE",
                    IssueSeverity::Warning,
                    format!("{base}.iconLicence"),
                    format!("برای آیکن آیتم «{}» منبع/مجوز/hash کامل ثبت نشده.", it.id),
                    format!(
                        "Item \"{}\" icon is missing source, licence or hash metadata.",
                        it.id
                    ),
                ));
            }
        }
    }
    for e in &it.use_effects {
        if !EFFECT_KINDS.contains(&e.kind.as_str()) {
            out.push(issue(
                "ADVENTURE_EFFECT_TARGET",
                IssueSeverity::Error,
                format!("{base}.useEffects"),
                format!("اثر مصرف آیتم «{}» ناشناخته‌ست.", it.id),
                format!("Use effect on item \"{}\" is not recognised.", it.id),
            ));
        }
    }
    out
}

pub fn validate_adventure(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let c = &project.adventure;
    if c.is_default() {
        return out;
    }
    let nodes: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let tree_ids: BTreeSet<&str> = c.dialogues.iter().map(|d| d.id.as_str()).collect();
    let quest_ids: BTreeSet<&str> = c.quests.iter().map(|q| q.id.as_str()).collect();
    if c.template_version > 99 {
        out.push(issue(
            "ADVENTURE_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "adventure.templateVersion".into(),
            "نسخهٔ قالب ماجراجویی نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Adventure template version cannot exceed 99.".into(),
        ));
    }
    if c.is_active() && !nodes.contains(c.player_node_id.as_str()) {
        out.push(issue(
            "ADVENTURE_PLAYER",
            IssueSeverity::Error,
            "adventure.playerNodeId".into(),
            "بازیکن ماجراجویی در صحنه پیدا نشد.".into(),
            "The adventure player was not found in the scene.".into(),
        ));
    }
    let mut ids = BTreeSet::new();
    for (i, t) in c.dialogues.iter().enumerate() {
        if t.id.trim().is_empty() || !ids.insert(t.id.as_str()) {
            out.push(issue(
                "ADVENTURE_DIALOGUE",
                IssueSeverity::Error,
                format!("adventure.dialogues[{i}]"),
                "شناسهٔ درخت گفت‌وگو خالی یا تکراریه.".into(),
                "Dialogue tree id is empty or duplicated.".into(),
            ));
        }
        if !t.npc_node_id.is_empty() && !nodes.contains(t.npc_node_id.as_str()) {
            out.push(issue(
                "ADVENTURE_DIALOGUE_NPC",
                IssueSeverity::Error,
                format!("adventure.dialogues[{i}].npcNodeId"),
                format!("درخت گفت‌وگوی «{}» به NPC ناموجود وصل شده.", t.name_fa),
                format!(
                    "Dialogue tree \"{}\" points to a missing NPC node.",
                    t.name_en
                ),
            ));
        }
        out.extend(validate_dialogue_tree(t, project, c));
    }
    let mut qids = BTreeSet::new();
    for (i, q) in c.quests.iter().enumerate() {
        if q.id.trim().is_empty() || !qids.insert(q.id.as_str()) {
            out.push(issue(
                "ADVENTURE_QUEST",
                IssueSeverity::Error,
                format!("adventure.quests[{i}]"),
                "شناسهٔ مأموریت خالی یا تکراریه.".into(),
                "Quest id is empty or duplicated.".into(),
            ));
        }
        out.extend(validate_quest(q, project, c));
    }
    let mut iids = BTreeSet::new();
    for (i, it) in c.items.iter().enumerate() {
        if it.id.trim().is_empty() || !iids.insert(it.id.as_str()) {
            out.push(issue(
                "ADVENTURE_ITEM",
                IssueSeverity::Error,
                format!("adventure.items[{i}]"),
                "شناسهٔ آیتم خالی یا تکراریه.".into(),
                "Item id is empty or duplicated.".into(),
            ));
        }
        out.extend(validate_item(it, project));
    }
    let inv = &c.inventory;
    if !INVENTORY_LAYOUTS.contains(&inv.layout.as_str())
        || !(1..=8).contains(&inv.columns)
        || !(1..=64).contains(&inv.capacity)
        || !(0.1..=500.0).contains(&inv.weight_limit)
        || inv
            .equip_slots
            .iter()
            .any(|s| !EQUIP_SLOTS.contains(&s.as_str()))
    {
        out.push(issue(
            "ADVENTURE_INVENTORY",
            IssueSeverity::Error,
            "adventure.inventory".into(),
            "چیدمان، ستون‌ها، ظرفیت یا وزن کیف نامعتبره.".into(),
            "Inventory layout, columns, capacity or weight limit is invalid.".into(),
        ));
    }
    let mut npc_ids = BTreeSet::new();
    for (i, n) in c.npcs.iter().enumerate() {
        let p = format!("adventure.npcs[{i}]");
        if n.id.trim().is_empty()
            || !npc_ids.insert(n.id.as_str())
            || !nodes.contains(n.npc_node_id.as_str())
            || !(0.5..=8.0).contains(&n.facing_range)
            || n.prompt_fa.trim().is_empty()
            || n.prompt_en.trim().is_empty()
        {
            out.push(issue(
                "ADVENTURE_NPC",
                IssueSeverity::Error,
                p.clone(),
                format!("NPC «{}» تنظیمات یا گرهٔ صحنهٔ نامعتبر داره.", n.id),
                format!(
                    "NPC \"{}\" has invalid interaction settings or scene node.",
                    n.id
                ),
            ));
        }
        if let Some(tid) = &n.dialogue_tree_id {
            if !tid.is_empty() && !tree_ids.contains(tid.as_str()) {
                out.push(issue(
                    "ADVENTURE_NPC",
                    IssueSeverity::Error,
                    format!("{p}.dialogueTreeId"),
                    format!("NPC «{}» به گفت‌وگوی ناموجود «{tid}» وصل شده.", n.id),
                    format!("NPC \"{}\" points to missing dialogue \"{tid}\".", n.id),
                ));
            }
        }
        if let Some(qid) = &n.quest_id {
            if !qid.is_empty() && !quest_ids.contains(qid.as_str()) {
                out.push(issue(
                    "ADVENTURE_NPC",
                    IssueSeverity::Error,
                    format!("{p}.questId"),
                    format!("NPC «{}» به مأموریت ناموجود «{qid}» وصل شده.", n.id),
                    format!("NPC \"{}\" points to missing quest \"{qid}\".", n.id),
                ));
            }
        }
        if n.schedule_times.iter().any(|t| !t.contains(':')) {
            out.push(issue(
                "ADVENTURE_NPC_SCHEDULE",
                IssueSeverity::Warning,
                format!("{p}.scheduleTimes"),
                "زمان‌بندی NPC باید ساعت‌های HH:MM باشه (فعلاً پیش‌نویس).".into(),
                "NPC schedule times should be HH:MM (stub for now).".into(),
            ));
        }
    }
    let a = &c.accessibility;
    if !DIALOGUE_SPEEDS.contains(&a.text_speed_preset.as_str())
        || !(5.0..=200.0).contains(&a.text_speed_chars_per_sec)
        || !(10..=200).contains(&a.backlog_size)
        || !(0.75..=2.0).contains(&a.subtitle_scale)
    {
        out.push(issue(
            "ADVENTURE_ACCESSIBILITY",
            IssueSeverity::Error,
            "adventure.accessibility".into(),
            "سرعت متن، اندازهٔ زیرنویس یا ظرفیت تاریخچهٔ گفت‌وگو نامعتبره.".into(),
            "Text speed, subtitle scale or dialogue backlog size is invalid.".into(),
        ));
    }
    for (i, h) in c.cutscene_hooks.iter().enumerate() {
        let p = format!("adventure.cutsceneHooks[{i}]");
        let tree = c.dialogues.iter().find(|t| t.id == h.dialogue_tree_id);
        let line_ok = tree
            .map(|t| t.lines.iter().any(|l| l.id == h.line_id))
            .unwrap_or(false);
        if !line_ok || h.camera_move.trim().is_empty() || !(0.0..=10.0).contains(&h.hold_secs) {
            out.push(issue(
                "ADVENTURE_CUTSCENE_HOOK",
                IssueSeverity::Error,
                p,
                "قلاب میان‌پرده به گفت‌وگو/خط ناموجود یا حرکت دوربین خالی اشاره می‌کنه.".into(),
                "Cutscene-lite hook points to a missing dialogue line or empty camera move.".into(),
            ));
        }
    }
    let gaps = missing_translations(c);
    if !gaps.is_empty() {
        out.push(issue(
            "ADVENTURE_TRANSLATION",
            IssueSeverity::Warning,
            "adventure".into(),
            format!(
                "{} متن فارسی/انگلیسی جفت نیست: {}",
                gaps.len(),
                gaps.iter().take(3).cloned().collect::<Vec<_>>().join("، ")
            ),
            format!(
                "{} fa/en text pair(s) missing: {}",
                gaps.len(),
                gaps.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
            ),
        ));
    }
    if project.settings.preset == Preset::Weak
        && (c.items.len() > 20 || c.quests.len() > 6 || c.dialogues.len() > 8)
    {
        out.push(issue(
            "ADVENTURE_BUDGET",
            IssueSeverity::Warning,
            "adventure".into(),
            format!(
                "{} آیتم، {} مأموریت و {} گفت‌وگو از بودجهٔ سبک (۲۰/۶/۸) بیشتره.",
                c.items.len(),
                c.quests.len(),
                c.dialogues.len()
            ),
            format!(
                "{} items, {} quests and {} dialogues exceed the weak budget (20/6/8).",
                c.items.len(),
                c.quests.len(),
                c.dialogues.len()
            ),
        ));
    }
    if c.is_active() && project.state_ui.variables.is_empty() && !c.quests.is_empty() {
        out.push(issue(
            "ADVENTURE_STATE",
            IssueSeverity::Warning,
            "adventure".into(),
            "برای ماجراجویی هنوز متغیری در وضعیت بازی ثبت نشده.".into(),
            "No game state variables are registered for the adventure yet.".into(),
        ));
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DialogueSimulation {
    pub path: Vec<String>,
    pub effects: Vec<StoryEffect>,
    pub reached_ending: bool,
    pub softlocked: bool,
    pub message_fa: String,
    pub message_en: String,
}

/// Deterministic dialogue walk: picks each named choice in order, otherwise
/// follows automatic next lines, applying effects. Cycles and dead ends are
/// reported as soft-locks rather than hanging.
pub fn simulate_dialogue(tree: &DialogueTree, choices: &[String]) -> DialogueSimulation {
    let mut path = Vec::new();
    let mut effects = Vec::new();
    let mut visited = BTreeSet::new();
    let mut current = tree.start_line_id.clone();
    let mut choice_idx = 0usize;
    let mut reached_ending = false;
    let mut softlocked = false;
    for _ in 0..256 {
        if current.is_empty() || !visited.insert(current.clone()) {
            softlocked = true;
            break;
        }
        let Some(line) = tree.lines.iter().find(|l| l.id == current) else {
            softlocked = true;
            break;
        };
        path.push(line.id.clone());
        effects.extend(line.effects.clone());
        if line.ending {
            reached_ending = true;
            break;
        }
        if !line.choices.is_empty() {
            let wanted = choices.get(choice_idx).map(|s| s.as_str());
            let picked = match wanted {
                Some(id) => line.choices.iter().find(|c| c.id == id),
                None => line.choices.first(),
            };
            let Some(choice) = picked else {
                softlocked = true;
                break;
            };
            choice_idx += 1;
            effects.extend(choice.effects.clone());
            match &choice.next_line_id {
                Some(n) => current = n.clone(),
                None => {
                    softlocked = true;
                    break;
                }
            }
        } else if let Some(n) = &line.next_line_id {
            current = n.clone();
        } else {
            softlocked = true;
            break;
        }
    }
    let ok = reached_ending && !softlocked;
    DialogueSimulation {
        path,
        effects,
        reached_ending,
        softlocked,
        message_fa: if ok {
            "گفت‌وگو تا پایان طی شد و بازیکن گیر نکرد.".into()
        } else {
            "گفت‌وگو به بن‌بست یا حلقه خورد؛ پایان قابل دسترسی نبود.".into()
        },
        message_en: if ok {
            "Dialogue reached an ending and did not soft-lock.".into()
        } else {
            "Dialogue hit a dead end or loop; no ending was reachable.".into()
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestSimulation {
    pub valid: bool,
    pub steps: Vec<String>,
    pub stages_completed: u32,
    pub completed: bool,
    pub message_fa: String,
    pub message_en: String,
}

/// Walks a quest chain from its start stage, checking objectives in order and
/// requiring item/NPC targets to exist before Play.
pub fn simulate_quest(
    q: &QuestDef,
    c: &AdventureConfig,
    nodes: &BTreeSet<String>,
) -> QuestSimulation {
    let items: BTreeSet<&str> = c.items.iter().map(|i| i.id.as_str()).collect();
    let mut steps = Vec::new();
    let mut visited = BTreeSet::new();
    let mut stage_id = q.start_stage_id.clone();
    let mut completed = false;
    let mut valid = !q.stages.is_empty();
    for _ in 0..128 {
        if !visited.insert(stage_id.clone()) {
            valid = false;
            break;
        }
        let Some(stage) = q.stages.iter().find(|s| s.id == stage_id) else {
            valid = false;
            break;
        };
        if stage.objectives.is_empty() {
            valid = false;
        }
        for o in &stage.objectives {
            match o.kind.as_str() {
                "fetch" if !items.contains(o.target.as_str()) => valid = false,
                "talk" | "return"
                    if !nodes.contains(&o.target)
                        && !c.npcs.iter().any(|n| n.npc_node_id == o.target) =>
                {
                    valid = false;
                }
                _ => {}
            }
            steps.push(format!("{}:{}", o.kind, o.target));
        }
        for r in &stage.rewards {
            steps.push(format!("reward:{}:{}", r.kind, r.target));
        }
        if let Some(next) = &stage.next_stage_id {
            stage_id = next.clone();
        } else {
            completed = true;
            break;
        }
    }
    let ok = valid && completed;
    QuestSimulation {
        valid: ok,
        steps,
        stages_completed: visited.len() as u32,
        completed,
        message_fa: if ok {
            "زنجیرهٔ مأموریت کامل طی شد و همهٔ هدف‌ها در دسترس بودن.".into()
        } else {
            "مأموریت به مرحلهٔ ناموجود، آیتم گم‌شده یا NPC ناموجود می‌رسه.".into()
        },
        message_en: if ok {
            "Quest chain completed with every objective reachable and valid.".into()
        } else {
            "Quest hits a missing stage, item or NPC.".into()
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoryValidation {
    pub valid: bool,
    pub dialog_count: usize,
    pub quest_count: usize,
    pub item_count: usize,
    pub missing_translations: Vec<String>,
    pub issues: Vec<ValidationIssue>,
    pub dialogue_simulations: Vec<DialogueSimulation>,
    pub quest_simulations: Vec<QuestSimulation>,
    pub message_fa: String,
    pub message_en: String,
}

pub fn validate_story(project: &Project) -> StoryValidation {
    let c = &project.adventure;
    let issues: Vec<ValidationIssue> = crate::validate::validate_project(project)
        .into_iter()
        .filter(|i| i.code.starts_with("ADVENTURE_"))
        .collect();
    let gaps = missing_translations(c);
    let dialogue_simulations: Vec<DialogueSimulation> = c
        .dialogues
        .iter()
        .map(|t| simulate_dialogue(t, &[]))
        .collect();
    let nodes: BTreeSet<String> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.clone()))
        .collect();
    let quest_simulations: Vec<QuestSimulation> = c
        .quests
        .iter()
        .map(|q| simulate_quest(q, c, &nodes))
        .collect();
    let has_error = issues.iter().any(|i| i.severity == IssueSeverity::Error);
    let valid = !has_error
        && gaps.is_empty()
        && dialogue_simulations
            .iter()
            .all(|s| s.reached_ending && !s.softlocked)
        && quest_simulations.iter().all(|s| s.valid);
    StoryValidation {
        valid,
        dialog_count: c.dialogues.len(),
        quest_count: c.quests.len(),
        item_count: c.items.len(),
        missing_translations: gaps,
        issues,
        dialogue_simulations,
        quest_simulations,
        message_fa: if valid {
            "داستان سالمه: گفت‌وگوها بی‌بن‌بستن، هدف‌ها و آیتم‌ها پیدا می‌شن و متن فارسی/انگلیسی کامل است.".into()
        } else {
            "داستان هنوز مشکل داره؛ موارد بالا رو درست کن.".into()
        },
        message_en: if valid {
            "Story is valid: no dialogue soft-locks, quest targets exist and fa/en text is complete.".into()
        } else {
            "Story still has issues; fix the items above.".into()
        },
    }
}

pub fn upgrade_adventure_template_preserving_edits(project: &mut Project) -> Vec<String> {
    let mut changes = Vec::new();
    if project.adventure.template_version < ADVENTURE_TEMPLATE_VERSION {
        project.adventure.template_version = ADVENTURE_TEMPLATE_VERSION;
        changes.push("templateVersion".into());
    }
    changes
}

fn box_mesh(w: f64, h: f64, d: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Box { size: [w, h, d] },
    }
}
fn capsule_mesh(radius: f64, height: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Capsule { radius, height },
    }
}
fn mat(color: &str, roughness: f64, metalness: f64) -> Component {
    Component::Material {
        color: color.into(),
        roughness,
        metalness,
        emissive: "#000000".into(),
        emissive_strength: 0.0,
        texture_asset_id: None,
        transparency: 0.0,
        uv_scale: 1.0,
    }
}
fn collider_box(size: [f64; 3], trigger: bool, layer: &str) -> Component {
    Component::Collider {
        shape: "box".into(),
        size,
        radius: size[0].min(size[2]) * 0.5,
        height: size[1],
        trigger,
        layer: layer.into(),
    }
}
fn static_body() -> Component {
    Component::RigidBody {
        body_type: "static".into(),
        mass: 1.0,
        friction: 0.8,
        gravity_scale: 1.0,
        moving: None,
    }
}

pub struct AdventureTemplateRecipe {
    pub scene: Scene,
    pub state_ui: StateUiConfig,
    pub adventure: AdventureConfig,
}

#[allow(clippy::too_many_arguments)]
fn template_item(
    id: &str,
    name_fa: &str,
    name_en: &str,
    desc_fa: &str,
    desc_en: &str,
    icon: &str,
    icon_id: &str,
    stackable: bool,
    max_stack: u32,
    weight: f64,
    usable: bool,
    equip_slot: Option<&str>,
    use_effects: Vec<StoryEffect>,
) -> ItemDef {
    let rec = cc0_icon_record(icon_id).expect("approved CC0 icon id");
    ItemDef {
        id: id.into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        description_fa: desc_fa.into(),
        description_en: desc_en.into(),
        icon: icon.into(),
        icon_asset_id: Some(icon_id.into()),
        icon_source_url: rec.source_url,
        icon_licence: rec.licence,
        icon_licence_url: rec.licence_url,
        icon_author: rec.author,
        icon_hash: rec.hash,
        stackable,
        max_stack,
        weight,
        usable,
        equip_slot: equip_slot.map(|s| s.into()),
        use_effects,
        tags: vec!["adventure_item".into()],
    }
}

pub fn build_adventure_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    _seed: u64,
) -> AdventureTemplateRecipe {
    let variant = if variant.is_empty() {
        "village"
    } else {
        variant
    };
    let sid = |name: &str| {
        crate::templates::stable_id(&format!("{project_id}:adventure-{variant}"), name)
    };
    let mut nodes = Vec::new();
    nodes.push(Node {
        id: sid("ground"),
        parent_id: None,
        name: "Village ground".into(),
        transform: Transform::at(0.0, -0.5, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            box_mesh(64.0, 1.0, 64.0),
            mat("#5c8a4a", 0.9, 0.0),
            collider_box([64.0, 1.0, 64.0], false, "World"),
            static_body(),
        ],
        visible: true,
        locked: false,
        tags: vec!["ground".into(), "adventure_ground".into()],
    });
    for i in 0..6 {
        let z = 12.0 - i as f64 * 3.0;
        let x = if i % 2 == 0 { 0.3 } else { -0.3 };
        nodes.push(Node {
            id: sid(&format!("path-{i}")),
            parent_id: None,
            name: format!("Stone path {i}"),
            transform: Transform::at(x, 0.06, z),
            kind: NodeKind::Platform,
            components: vec![
                box_mesh(3.0, 0.12, 2.7),
                mat("#b8ad98", 0.85, 0.02),
                collider_box([3.0, 0.12, 2.7], false, "World"),
                static_body(),
            ],
            visible: true,
            locked: false,
            tags: vec!["adventure_path".into()],
        });
    }
    let houses = [
        ("house-elder", -10.0, 1.0, "#d9c6a5", "#8b4a3b"),
        ("house-merchant", 10.0, -1.0, "#c9d7e0", "#a34f3f"),
        ("house-child", 0.0, -11.0, "#e3d1b0", "#7a4636"),
    ];
    for (idx, (name, x, z, wall, roof)) in houses.iter().enumerate() {
        nodes.push(Node {
            id: sid(name),
            parent_id: None,
            name: format!("House {idx}"),
            transform: Transform::at(*x, 2.0, *z),
            kind: NodeKind::Prop,
            components: vec![
                box_mesh(7.0, 4.0, 6.0),
                mat(wall, 0.8, 0.0),
                collider_box([7.0, 4.0, 6.0], false, "World"),
                static_body(),
            ],
            visible: true,
            locked: false,
            tags: vec!["adventure_house".into()],
        });
        nodes.push(Node {
            id: sid(&format!("{name}-roof")),
            parent_id: None,
            name: format!("House {idx} roof"),
            transform: Transform {
                position: [*x, 5.0, *z],
                rotation_euler_deg: [0.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
            },
            kind: NodeKind::Prop,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Cone {
                        radius: 5.2,
                        height: 2.4,
                    },
                },
                mat(roof, 0.7, 0.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["adventure_roof".into()],
        });
    }
    // Village well and the lost lantern beside it.
    nodes.push(Node {
        id: sid("well"),
        parent_id: None,
        name: "Village well".into(),
        transform: Transform::at(6.0, 0.8, 0.0),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Cylinder {
                    radius: 1.3,
                    height: 1.6,
                },
            },
            mat("#8d8a82", 0.9, 0.0),
            collider_box([2.6, 1.6, 2.6], false, "World"),
            static_body(),
        ],
        visible: true,
        locked: false,
        tags: vec!["adventure_well".into()],
    });
    let lantern_node_id = sid("lantern-pickup");
    nodes.push(Node {
        id: lantern_node_id.clone(),
        parent_id: None,
        name: "Old lantern pickup".into(),
        transform: Transform::at(5.2, 0.55, 1.4),
        kind: NodeKind::Collectible,
        components: vec![
            box_mesh(0.42, 0.62, 0.42),
            Component::Material {
                color: "#ffb347".into(),
                roughness: 0.35,
                metalness: 0.4,
                emissive: "#ff9d2e".into(),
                emissive_strength: 1.2,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
            collider_box([0.8, 0.8, 0.8], true, "Trigger"),
        ],
        visible: true,
        locked: false,
        tags: vec![
            "adventure_item".into(),
            "item:lantern".into(),
            "adventure_quest_marker".into(),
        ],
    });
    for i in 0..6usize {
        let angle = i as f64 * std::f64::consts::TAU / 6.0 + 0.4;
        let x = angle.cos() * 18.0;
        let z = angle.sin() * 18.0;
        nodes.push(Node {
            id: sid(&format!("tree-trunk-{i}")),
            parent_id: None,
            name: format!("Tree trunk {i}"),
            transform: Transform::at(x, 1.6, z),
            kind: NodeKind::Prop,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Cylinder {
                        radius: 0.35,
                        height: 3.2,
                    },
                },
                mat("#6b4a2f", 0.9, 0.0),
                collider_box([0.8, 3.2, 0.8], false, "World"),
                static_body(),
            ],
            visible: true,
            locked: false,
            tags: vec!["adventure_tree".into()],
        });
        nodes.push(Node {
            id: sid(&format!("tree-crown-{i}")),
            parent_id: None,
            name: format!("Tree crown {i}"),
            transform: Transform::at(x, 4.1, z),
            kind: NodeKind::Prop,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Sphere { radius: 1.7 },
                },
                mat("#3e7a3a", 0.85, 0.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["adventure_tree_crown".into()],
        });
    }
    // Three villagers (props; AdventureRuntime handles talk prompts/facing).
    let villager = |name: &str, id: &str, x: f64, z: f64, color: &str, tag: &str| Node {
        id: sid(id),
        parent_id: None,
        name: name.into(),
        transform: Transform {
            position: [x, 0.95, z],
            rotation_euler_deg: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Prop,
        components: vec![
            capsule_mesh(0.35, 1.7),
            mat(color, 0.75, 0.0),
            collider_box([0.8, 1.9, 0.8], true, "Trigger"),
        ],
        visible: true,
        locked: false,
        tags: vec!["adventure_npc".into(), tag.into()],
    };
    let elder_node_id = sid("elder");
    let merchant_node_id = sid("merchant");
    let child_node_id = sid("child");
    nodes.push(villager("Elder", "elder", 0.0, 3.5, "#7f6aad", "npc:elder"));
    nodes.push(villager(
        "Merchant",
        "merchant",
        -6.5,
        7.5,
        "#c46b3c",
        "npc:merchant",
    ));
    nodes.push(villager("Child", "child", 7.0, 7.0, "#4b8fc9", "npc:child"));
    // Player character.
    let player_id = sid("player");
    nodes.push(Node {
        id: player_id.clone(),
        parent_id: None,
        name: "Village player".into(),
        transform: Transform {
            position: [0.0, 1.0, 11.0],
            rotation_euler_deg: [0.0, 180.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        },
        kind: NodeKind::Character,
        components: vec![
            capsule_mesh(0.35, 1.7),
            mat("#3d7ed6", 0.5, 0.1),
            collider_box([0.8, 1.8, 0.8], false, "Player"),
            Component::Character {
                speed: 4.5,
                run_speed: 7.2,
                accel: 18.0,
                jump_height: 1.4,
                gravity: 20.0,
                coyote_time: 0.12,
                jump_buffer: 0.12,
                step_offset: 0.25,
                slope_limit_deg: 45.0,
                camera_follow: false,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["adventure_player".into(), "player".into()],
    });
    nodes.push(Node {
        id: sid("sun"),
        parent_id: None,
        name: "Village sun".into(),
        transform: Transform::default(),
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "directional".into(),
            color: [1.0, 0.94, 0.82],
            intensity: 1.15,
            range: 80.0,
            shadows: true,
            direction: [-42.0, -38.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec!["adventure_light".into()],
    });
    let mut state_ui = StateUiConfig::default();
    let mkvar = |name: &str, default: Value| VariableDef {
        id: sid(&format!("var-{name}")),
        name: name.into(),
        kind: "number".into(),
        default,
        scope: "global".into(),
        entity_id: None,
        saveable: true,
        watched: true,
    };
    state_ui.variables = vec![
        mkvar("quest_stage", serde_json::json!(0.0)),
        mkvar("quest_active", serde_json::json!(0.0)),
        mkvar("has_lantern", serde_json::json!(0.0)),
        mkvar("reputation_elder", serde_json::json!(0.0)),
        mkvar("player_health", serde_json::json!(100.0)),
    ];
    let mkw = |id: &str,
               kind: &str,
               var: &str,
               fa: &str,
               en: &str,
               anchor: &str,
               x: f64,
               y: f64,
               color: &str,
               max: f64| HudWidget {
        id: sid(id),
        kind: kind.into(),
        variable: var.into(),
        label_fa: fa.into(),
        label_en: en.into(),
        anchor: anchor.into(),
        x,
        y,
        width: 210.0,
        height: 44.0,
        color: color.into(),
        max,
        icon: String::new(),
        visible: true,
    };
    state_ui.hud.widgets = vec![
        mkw(
            "hud-quest",
            "text",
            "quest_stage",
            "مأموریت",
            "Quest",
            "top_left",
            24.0,
            24.0,
            "#ffe6a3",
            4.0,
        ),
        mkw(
            "hud-lantern",
            "counter",
            "has_lantern",
            "فانوس",
            "Lantern",
            "top_left",
            24.0,
            76.0,
            "#ffb347",
            1.0,
        ),
        mkw(
            "hud-health",
            "bar",
            "player_health",
            "جان",
            "Health",
            "top_right",
            24.0,
            24.0,
            "#e05a5a",
            100.0,
        ),
        mkw(
            "hud-reputation",
            "counter",
            "reputation_elder",
            "اعتبار",
            "Reputation",
            "bottom_left",
            24.0,
            24.0,
            "#8fd19e",
            100.0,
        ),
    ];
    let mut menus = default_menus();
    if let Some(main) = menus.screens.iter_mut().find(|s| s.kind == "main") {
        main.title_fa = "دهکدهٔ داستان".into();
        main.title_en = "Story village".into();
    }
    state_ui.menus = menus;
    state_ui.save = SaveConfig {
        enabled: true,
        autosave: true,
        autosave_interval_secs: 60.0,
        slots: 3,
        saveable_entities: vec![player_id.clone()],
        format_version: 1,
    };
    let items = vec![
        template_item(
            "lantern",
            "فانوس قدیمی",
            "Old lantern",
            "فانوس مسی سالمند که کنار چاه جا مونده.",
            "The elder's copper lantern left beside the well.",
            "🏮",
            "polyhaven:metal_plate",
            false,
            1,
            1.2,
            false,
            Some("trinket"),
            vec![],
        ),
        template_item(
            "bread",
            "قرص نان",
            "Bread loaf",
            "نان تازهٔ تنور دهکده؛ یه لقمه جون می‌ده.",
            "Fresh village bread; a bite restores health.",
            "🍞",
            "polyhaven:brown_planks_05",
            true,
            9,
            0.4,
            true,
            None,
            vec![StoryEffect {
                kind: "addVar".into(),
                target: "player_health".into(),
                value: serde_json::json!(20.0),
            }],
        ),
        template_item(
            "herb",
            "سبزی کوهی",
            "Mountain herb",
            "برگ خوش‌بو که درمانگر دهکده جمع می‌کنه.",
            "A fragrant leaf the village healer gathers.",
            "🌿",
            "polyhaven:aerial_beach_01",
            true,
            9,
            0.2,
            true,
            None,
            vec![StoryEffect {
                kind: "addVar".into(),
                target: "player_health".into(),
                value: serde_json::json!(5.0),
            }],
        ),
        template_item(
            "coin",
            "سکهٔ مسی",
            "Copper coin",
            "پول رایج دهکده؛ برای خریدن نان و وسیله.",
            "Village currency for bread and supplies.",
            "🪙",
            "polyhaven:metal_plate",
            true,
            99,
            0.05,
            false,
            None,
            vec![],
        ),
    ];
    let line = |id: &str, fa: &str, en: &str, text_fa: &str, text_en: &str| DialogueLine {
        id: id.into(),
        speaker_fa: fa.into(),
        speaker_en: en.into(),
        text_fa: text_fa.into(),
        text_en: text_en.into(),
        portrait_asset_id: None,
        voice_asset_id: None,
        voice_stub: true,
        text_speed: None,
        camera_move: None,
        timeline_cue: None,
        conditions: vec![],
        effects: vec![],
        next_line_id: None,
        choices: vec![],
        ending: false,
    };
    let choice = |id: &str, fa: &str, en: &str, next: &str| DialogueChoice {
        id: id.into(),
        text_fa: fa.into(),
        text_en: en.into(),
        next_line_id: Some(next.into()),
        conditions: vec![],
        effects: vec![],
        once: false,
    };
    let mut elder_lines = Vec::new();
    let mut l = line(
        "start",
        "سالمند دهکده",
        "Village elder",
        "خوش اومدی، مسافر. چاه دهکده دیشب فانوس قدیمی‌م رو قورت داده.",
        "Welcome, traveller. The village well swallowed my old lantern last night.",
    );
    l.camera_move = Some("push_in".into());
    l.timeline_cue = Some("cutscene_lite:dialogue_start".into());
    l.choices = vec![
        choice(
            "help",
            "چه کمکی از دستم برمیاد؟",
            "How can I help?",
            "quest_offer",
        ),
        choice("bye", "فعلاً خداحافظ", "Goodbye for now", "ending"),
    ];
    elder_lines.push(l);
    let mut l = line(
        "quest_offer",
        "سالمند دهکده",
        "Village elder",
        "فانوس رو کنار چاه دیدم. اگه برام بیاریش، سکه‌های مسیت رو می‌دم.",
        "I last saw the lantern beside the well. Bring it back and the copper coins are yours.",
    );
    let mut accept = choice(
        "accept",
        "قبول می‌کنم، دنبال فانوس می‌گردم",
        "I'll find the lantern",
        "accepted",
    );
    accept.effects = vec![
        StoryEffect {
            kind: "startQuest".into(),
            target: "lost_lantern".into(),
            value: serde_json::json!(null),
        },
        StoryEffect {
            kind: "setQuestStage".into(),
            target: "lost_lantern".into(),
            value: serde_json::json!("fetch"),
        },
        StoryEffect {
            kind: "setVar".into(),
            target: "quest_active".into(),
            value: serde_json::json!(1.0),
        },
        StoryEffect {
            kind: "setVar".into(),
            target: "quest_stage".into(),
            value: serde_json::json!(1.0),
        },
    ];
    l.choices = vec![
        accept,
        choice("later", "بعداً برمی‌گردم", "Maybe later", "ending"),
    ];
    elder_lines.push(l);
    let mut l = line(
        "accepted",
        "سالمند دهکده",
        "Village elder",
        "فانوس کنار چاهه، اون درخشش نارنجی رو ببین. وقتی پیداش کردی برگرد پیشم.",
        "It is beside the well — look for the orange glow. Come back when you have it.",
    );
    let mut ret = choice(
        "return_lantern",
        "فانوس رو آوردم!",
        "I brought the lantern!",
        "turn_in",
    );
    ret.conditions = vec![DialogueCondition {
        variable: "has_lantern".into(),
        op: "==".into(),
        value: serde_json::json!(1.0),
    }];
    ret.effects = vec![
        StoryEffect {
            kind: "takeItem".into(),
            target: "lantern".into(),
            value: serde_json::json!(1),
        },
        StoryEffect {
            kind: "setVar".into(),
            target: "has_lantern".into(),
            value: serde_json::json!(0.0),
        },
        StoryEffect {
            kind: "setVar".into(),
            target: "quest_stage".into(),
            value: serde_json::json!(3.0),
        },
        StoryEffect {
            kind: "setVar".into(),
            target: "quest_active".into(),
            value: serde_json::json!(0.0),
        },
        StoryEffect {
            kind: "advanceQuest".into(),
            target: "lost_lantern".into(),
            value: serde_json::json!("done"),
        },
        StoryEffect {
            kind: "addVar".into(),
            target: "reputation_elder".into(),
            value: serde_json::json!(10.0),
        },
        StoryEffect {
            kind: "giveItem".into(),
            target: "coin".into(),
            value: serde_json::json!(3),
        },
    ];
    l.choices = vec![
        ret,
        choice(
            "still_looking",
            "هنوز دارم می‌گردم",
            "Still searching",
            "ending",
        ),
    ];
    elder_lines.push(l);
    let mut l = line(
        "turn_in",
        "سالمند دهکده",
        "Village elder",
        "فانوسم! دستت درد نکنه. این سکه‌ها مال تو، دهکده همیشه بهت مدیونه.",
        "My lantern! Thank you kindly. These coins are yours — the village owes you one.",
    );
    l.ending = true;
    elder_lines.push(l);
    let mut ending = line(
        "ending",
        "سالمند دهکده",
        "Village elder",
        "هر وقت خواستی برگرد؛ در دهکده همیشه بازه.",
        "Come back whenever you like; the village gate is always open.",
    );
    ending.ending = true;
    elder_lines.push(ending);
    let mut merchant_lines = Vec::new();
    let mut l = line(
        "start",
        "بازرگان",
        "Merchant",
        "سلام! نان تازه دارم و خبرهای تازه‌تر. کدومش رو می‌خوای؟",
        "Hello! I have fresh bread and fresher gossip. Which do you want?",
    );
    let mut buy = choice("buy_bread", "یه نان بگیرم", "I'll take a loaf", "bought");
    buy.effects = vec![StoryEffect {
        kind: "giveItem".into(),
        target: "bread".into(),
        value: serde_json::json!(1),
    }];
    l.choices = vec![
        buy,
        choice(
            "ask_rumor",
            "خبری از فانوس داری؟",
            "Any news of the lantern?",
            "rumor",
        ),
        choice("leave", "فعلاً خداحافظ", "Goodbye for now", "ending"),
    ];
    merchant_lines.push(l);
    let mut l = line(
        "bought",
        "بازرگان",
        "Merchant",
        "نوش جونت! اگه جونت کم اومد، همین نان حالت رو بهتر می‌کنه.",
        "Enjoy! If your health dips, that bread will pick you up.",
    );
    l.ending = true;
    merchant_lines.push(l);
    let mut l = line(
        "rumor",
        "بازرگان",
        "Merchant",
        "شنیدم سالمند دهکده فانوسش رو کنار چاه جا گذاشته. برو پیشش.",
        "I heard the village elder left a lantern beside the well. Go talk to them.",
    );
    l.next_line_id = Some("ending".into());
    merchant_lines.push(l);
    let mut ending = line(
        "ending",
        "بازرگان",
        "Merchant",
        "بازار همیشه بازه، رفیق.",
        "The stall is always open, friend.",
    );
    ending.ending = true;
    merchant_lines.push(ending);
    let mut child_lines = Vec::new();
    let mut l = line(
        "start",
        "بچهٔ دهکده",
        "Village child",
        "تو هم دنبال فانوس درخشان می‌گردی؟ من دیشب کنار چاه دیدمش!",
        "Are you looking for the glowing lantern too? I saw it by the well last night!",
    );
    l.choices = vec![
        choice("ask_where", "دقیقاً کجای چاه؟", "Where by the well?", "hint"),
        choice("bye", "ممنون، می‌رم ببینم", "Thanks, I'll check", "ending"),
    ];
    child_lines.push(l);
    let mut l = line(
        "hint",
        "بچهٔ دهکده",
        "Village child",
        "سمت راست چاه، کنار سنگ‌ها. نورش نارنجیه، گمش نمی‌کنی.",
        "Right side of the well, next to the stones. It glows orange — you can't miss it.",
    );
    l.next_line_id = Some("ending".into());
    child_lines.push(l);
    let mut ending = line(
        "ending",
        "بچهٔ دهکده",
        "Village child",
        "موفق باشی! سالمند خیلی خوشحال می‌شه.",
        "Good luck! The elder will be so happy.",
    );
    ending.ending = true;
    child_lines.push(ending);
    let dialogues = vec![
        DialogueTree {
            id: "elder_dialogue".into(),
            name_fa: "گفت‌وگوی سالمند".into(),
            name_en: "Elder dialogue".into(),
            npc_node_id: elder_node_id.clone(),
            start_line_id: "start".into(),
            lines: elder_lines,
            repeatable: true,
        },
        DialogueTree {
            id: "merchant_dialogue".into(),
            name_fa: "گفت‌وگوی بازرگان".into(),
            name_en: "Merchant dialogue".into(),
            npc_node_id: merchant_node_id.clone(),
            start_line_id: "start".into(),
            lines: merchant_lines,
            repeatable: true,
        },
        DialogueTree {
            id: "child_dialogue".into(),
            name_fa: "گفت‌وگوی بچه".into(),
            name_en: "Child dialogue".into(),
            npc_node_id: child_node_id.clone(),
            start_line_id: "start".into(),
            lines: child_lines,
            repeatable: true,
        },
    ];
    let ob = |id: &str, kind: &str, target: &str, fa: &str, en: &str, marker: Option<&str>| {
        QuestObjective {
            id: id.into(),
            kind: kind.into(),
            target: target.into(),
            count: 1,
            text_fa: fa.into(),
            text_en: en.into(),
            marker_node_id: marker.map(|m| m.into()),
            marker_radius: default_marker_radius(),
            optional: false,
        }
    };
    let quests = vec![QuestDef {
        id: "lost_lantern".into(),
        name_fa: "فانوس گم‌شده".into(),
        name_en: "The lost lantern".into(),
        description_fa: "سالمند دهکده فانوسش رو کنار چاه گم کرده؛ پیداش کن و برگردونش.".into(),
        description_en:
            "The village elder lost a lantern beside the well; find it and bring it back.".into(),
        giver_node_id: elder_node_id.clone(),
        start_stage_id: "talk".into(),
        stages: vec![
            QuestStage {
                id: "talk".into(),
                name_fa: "گفت‌وگو با سالمند".into(),
                name_en: "Talk to the elder".into(),
                objectives: vec![ob(
                    "talk-elder",
                    "talk",
                    &elder_node_id,
                    "با سالمند دهکده حرف بزن",
                    "Talk to the village elder",
                    None,
                )],
                next_stage_id: Some("fetch".into()),
                rewards: vec![],
            },
            QuestStage {
                id: "fetch".into(),
                name_fa: "برداشتن فانوس".into(),
                name_en: "Fetch the lantern".into(),
                objectives: vec![ob(
                    "fetch-lantern",
                    "fetch",
                    "lantern",
                    "فانوس قدیمی رو کنار چاه پیدا کن",
                    "Find the old lantern beside the well",
                    Some(&lantern_node_id),
                )],
                next_stage_id: Some("return".into()),
                rewards: vec![],
            },
            QuestStage {
                id: "return".into(),
                name_fa: "برگرداندن فانوس".into(),
                name_en: "Return the lantern".into(),
                objectives: vec![ob(
                    "return-elder",
                    "return",
                    &elder_node_id,
                    "فانوس رو به سالمند برگردون",
                    "Return the lantern to the elder",
                    None,
                )],
                next_stage_id: None,
                rewards: vec![
                    StoryEffect {
                        kind: "giveItem".into(),
                        target: "coin".into(),
                        value: serde_json::json!(2),
                    },
                    StoryEffect {
                        kind: "addVar".into(),
                        target: "reputation_elder".into(),
                        value: serde_json::json!(5.0),
                    },
                ],
            },
        ],
        repeatable: false,
        journal_visible: true,
    }];
    let npcs = vec![
        NpcInteraction {
            id: "elder-npc".into(),
            npc_node_id: elder_node_id.clone(),
            prompt_fa: "برای صحبت با سالمند E رو بزن".into(),
            prompt_en: "Press E to talk to the elder".into(),
            dialogue_tree_id: Some("elder_dialogue".into()),
            quest_id: Some("lost_lantern".into()),
            facing_range: default_facing_range(),
            face_player: true,
            schedule_stub: "day".into(),
            schedule_times: vec!["08:00".into(), "20:00".into()],
            reputation_variable: "reputation_elder".into(),
        },
        NpcInteraction {
            id: "merchant-npc".into(),
            npc_node_id: merchant_node_id.clone(),
            prompt_fa: "برای خرید از بازرگان E رو بزن".into(),
            prompt_en: "Press E to talk to the merchant".into(),
            dialogue_tree_id: Some("merchant_dialogue".into()),
            quest_id: None,
            facing_range: default_facing_range(),
            face_player: true,
            schedule_stub: "day".into(),
            schedule_times: vec!["08:00".into(), "19:00".into()],
            reputation_variable: "reputation_elder".into(),
        },
        NpcInteraction {
            id: "child-npc".into(),
            npc_node_id: child_node_id.clone(),
            prompt_fa: "برای صحبت با بچه E رو بزن".into(),
            prompt_en: "Press E to talk to the child".into(),
            dialogue_tree_id: Some("child_dialogue".into()),
            quest_id: Some("lost_lantern".into()),
            facing_range: default_facing_range(),
            face_player: true,
            schedule_stub: "day".into(),
            schedule_times: vec!["09:00".into(), "18:00".into()],
            reputation_variable: "reputation_elder".into(),
        },
    ];
    let adventure = AdventureConfig {
        template_id: ADVENTURE_TEMPLATE_ID.into(),
        template_version: ADVENTURE_TEMPLATE_VERSION,
        variant: variant.into(),
        player_node_id: player_id,
        dialogues,
        quests,
        items,
        inventory: InventoryConfig::default(),
        npcs,
        accessibility: AccessibilityConfig::default(),
        cutscene_hooks: vec![CutsceneHook {
            id: "elder-intro-camera".into(),
            dialogue_tree_id: "elder_dialogue".into(),
            line_id: "start".into(),
            camera_move: "push_in".into(),
            hold_secs: 1.2,
        }],
    };
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "دهکدهٔ ماجراجویی".into(),
        name_en: "Adventure village".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "day".into(),
            ambient_color: [0.64, 0.74, 0.9],
            ambient_energy: 0.55,
            sun_energy: 1.15,
            fog_enabled: false,
            ..Environment::default()
        },
        spawn_points: Vec::new(),
        terrain: None,
    };
    AdventureTemplateRecipe {
        scene,
        state_ui,
        adventure,
    }
}
