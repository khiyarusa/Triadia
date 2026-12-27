//! Stage 17 game state UI: variables, HUD widgets, menus and save config in IR.

use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const VARIABLE_KINDS: [&str; 3] = ["number", "bool", "text"];
pub const HUD_WIDGET_KINDS: [&str; 4] = ["text", "bar", "counter", "minimap_stub"];
pub const HUD_ANCHORS: [&str; 6] = [
    "top_left",
    "top_center",
    "top_right",
    "bottom_left",
    "bottom_center",
    "bottom_right",
];
pub const MENU_SCREEN_KINDS: [&str; 5] = ["main", "pause", "settings", "game_over", "win"];
pub const MENU_ACTIONS: [&str; 12] = [
    "start_game",
    "resume",
    "restart",
    "open_settings",
    "close_settings",
    "save_slot_1",
    "save_slot_2",
    "save_slot_3",
    "load_slot_1",
    "load_slot_2",
    "load_slot_3",
    "quit",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VariableDef {
    pub id: String,
    pub name: String,
    /// number | bool | text
    pub kind: String,
    #[serde(default)]
    pub default: Value,
    /// global | entity
    #[serde(default = "default_scope")]
    pub scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    #[serde(default = "default_true")]
    pub saveable: bool,
    #[serde(default)]
    pub watched: bool,
}

fn default_scope() -> String {
    "global".into()
}
fn default_true() -> bool {
    true
}
fn default_widget_width() -> f64 {
    220.0
}
fn default_widget_height() -> f64 {
    48.0
}
fn default_anchor() -> String {
    "top_left".into()
}
fn default_widget_kind() -> String {
    "text".into()
}
fn default_color() -> String {
    "#ffffff".into()
}
fn default_bar_max() -> f64 {
    100.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HudWidget {
    pub id: String,
    #[serde(default = "default_widget_kind")]
    pub kind: String,
    #[serde(default)]
    pub variable: String,
    #[serde(default)]
    pub label_fa: String,
    #[serde(default)]
    pub label_en: String,
    #[serde(default = "default_anchor")]
    pub anchor: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default = "default_widget_width")]
    pub width: f64,
    #[serde(default = "default_widget_height")]
    pub height: f64,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_bar_max")]
    pub max: f64,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_true")]
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct HudConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<HudWidget>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuButtonDef {
    pub id: String,
    pub label_fa: String,
    pub label_en: String,
    pub action: String,
    #[serde(default)]
    pub args: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenuScreenDef {
    pub id: String,
    pub kind: String,
    pub title_fa: String,
    pub title_en: String,
    #[serde(default)]
    pub buttons: Vec<MenuButtonDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MenusConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<MenuScreenDef>,
    #[serde(default)]
    pub show_main_on_start: bool,
    #[serde(default)]
    pub resume_countdown_secs: f64,
    #[serde(default = "default_menu_accent")]
    pub accent_color: String,
    #[serde(default = "default_menu_bg")]
    pub background_color: String,
}

fn default_menu_accent() -> String {
    "#4fb8ea".into()
}
fn default_menu_bg() -> String {
    "#101622".into()
}

impl Default for MenusConfig {
    fn default() -> Self {
        Self {
            screens: Vec::new(),
            show_main_on_start: false,
            resume_countdown_secs: 0.0,
            accent_color: default_menu_accent(),
            background_color: default_menu_bg(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub autosave: bool,
    #[serde(default = "default_autosave_secs")]
    pub autosave_interval_secs: f64,
    #[serde(default = "default_save_slots")]
    pub slots: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saveable_entities: Vec<String>,
    #[serde(default = "default_save_version")]
    pub format_version: u32,
}

fn default_autosave_secs() -> f64 {
    60.0
}
fn default_save_slots() -> u32 {
    3
}
fn default_save_version() -> u32 {
    1
}

impl Default for SaveConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            autosave: true,
            autosave_interval_secs: default_autosave_secs(),
            slots: default_save_slots(),
            saveable_entities: Vec::new(),
            format_version: default_save_version(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StateUiConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<VariableDef>,
    #[serde(default, skip_serializing_if = "HudConfig::is_empty")]
    pub hud: HudConfig,
    #[serde(default, skip_serializing_if = "MenusConfig::is_empty")]
    pub menus: MenusConfig,
    #[serde(default, skip_serializing_if = "SaveConfig::is_default")]
    pub save: SaveConfig,
}

impl HudConfig {
    pub fn is_empty(&self) -> bool {
        self.widgets.is_empty()
    }
}
impl MenusConfig {
    pub fn is_empty(&self) -> bool {
        self.screens.is_empty()
    }
}
impl SaveConfig {
    pub fn is_default(&self) -> bool {
        *self == SaveConfig::default()
    }
}
impl StateUiConfig {
    pub fn is_default(&self) -> bool {
        self.variables.is_empty()
            && self.hud.is_empty()
            && self.menus.is_empty()
            && self.save.is_default()
    }
}

fn button(id: &str, fa: &str, en: &str, action: &str) -> MenuButtonDef {
    MenuButtonDef {
        id: id.into(),
        label_fa: fa.into(),
        label_en: en.into(),
        action: action.into(),
        args: BTreeMap::new(),
    }
}

pub fn default_menus() -> MenusConfig {
    MenusConfig {
        screens: vec![
            MenuScreenDef {
                id: "screen-main".into(),
                kind: "main".into(),
                title_fa: "بازی من".into(),
                title_en: "My game".into(),
                buttons: vec![
                    button("btn-start", "شروع بازی", "Start game", "start_game"),
                    button("btn-load", "ادامهٔ ذخیره", "Continue save", "load_slot_1"),
                    button("btn-settings", "تنظیمات", "Settings", "open_settings"),
                    button("btn-quit", "خروج", "Quit", "quit"),
                ],
            },
            MenuScreenDef {
                id: "screen-pause".into(),
                kind: "pause".into(),
                title_fa: "مکث".into(),
                title_en: "Paused".into(),
                buttons: vec![
                    button("btn-resume", "ادامه", "Resume", "resume"),
                    button("btn-save1", "ذخیره", "Save", "save_slot_1"),
                    button("btn-load1", "بارگذاری", "Load", "load_slot_1"),
                    button("btn-pause-restart", "شروع دوباره", "Restart", "restart"),
                    button("btn-open-settings", "تنظیمات", "Settings", "open_settings"),
                    button("btn-pause-quit", "خروج", "Quit", "quit"),
                ],
            },
            MenuScreenDef {
                id: "screen-settings".into(),
                kind: "settings".into(),
                title_fa: "تنظیمات".into(),
                title_en: "Settings".into(),
                buttons: vec![button(
                    "btn-close-settings",
                    "بازگشت",
                    "Back",
                    "close_settings",
                )],
            },
            MenuScreenDef {
                id: "screen-win".into(),
                kind: "win".into(),
                title_fa: "آفرین! بردی".into(),
                title_en: "You win!".into(),
                buttons: vec![
                    button("btn-win-restart", "شروع دوباره", "Play again", "restart"),
                    button("btn-win-main", "منوی اصلی", "Main menu", "go_main"),
                    button("btn-win-quit", "خروج", "Quit", "quit"),
                ],
            },
            MenuScreenDef {
                id: "screen-gameover".into(),
                kind: "game_over".into(),
                title_fa: "باختی!".into(),
                title_en: "Game over".into(),
                buttons: vec![
                    button("btn-lose-restart", "تلاش دوباره", "Try again", "restart"),
                    button("btn-lose-main", "منوی اصلی", "Main menu", "go_main"),
                    button("btn-lose-quit", "خروج", "Quit", "quit"),
                ],
            },
        ],
        show_main_on_start: true,
        resume_countdown_secs: 0.0,
        accent_color: default_menu_accent(),
        background_color: default_menu_bg(),
    }
}

pub fn saveable_ids(project: &Project) -> Vec<String> {
    if !project.state_ui.save.saveable_entities.is_empty() {
        let mut ids = project.state_ui.save.saveable_entities.clone();
        ids.sort();
        ids.dedup();
        return ids;
    }
    // Default: characters and dynamic props are saved when no explicit list exists.
    let mut ids: Vec<String> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter())
        .filter(|n| {
            matches!(
                n.kind,
                NodeKind::Character | NodeKind::Prop | NodeKind::Collectible
            )
        })
        .map(|n| n.id.clone())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

fn valid_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn issue(
    code: &str,
    path: String,
    node_id: Option<String>,
    fa: String,
    en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity: IssueSeverity::Error,
        code: code.into(),
        node_id,
        path,
        message_fa: fa,
        message_en: en,
    }
}

pub fn validate_state_ui(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let cfg = &project.state_ui;
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .chain(
            project
                .prefabs
                .iter()
                .flat_map(|p| p.nodes.iter().map(|n| n.id.as_str())),
        )
        .collect();
    let mut var_names = BTreeSet::new();
    let mut var_ids = BTreeSet::new();
    for (i, v) in cfg.variables.iter().enumerate() {
        let path = format!("stateUi.variables[{i}]");
        if v.id.trim().is_empty() || !var_ids.insert(v.id.as_str()) {
            issues.push(issue(
                "VARIABLE_ID",
                format!("{path}.id"),
                None,
                format!("شناسهٔ متغیر «{}» خالیه یا تکراریه.", v.id),
                format!("Variable id \"{}\" is empty or duplicated.", v.id),
            ));
        }
        if !valid_var_name(&v.name) || !var_names.insert(v.name.as_str()) {
            issues.push(issue(
                "VARIABLE_NAME",
                format!("{path}.name"),
                None,
                format!(
                    "نام متغیر «{}» باید فقط حروف انگلیسی، عدد و _ باشه، با حرف شروع بشه و تکراری نباشه.",
                    v.name
                ),
                format!(
                    "Variable name \"{}\" must be a unique ASCII identifier starting with a letter or underscore.",
                    v.name
                ),
            ));
        }
        if !VARIABLE_KINDS.contains(&v.kind.as_str()) {
            issues.push(issue(
                "VARIABLE_KIND",
                format!("{path}.kind"),
                None,
                format!("نوع متغیر «{}» باید عدد، بله/خیر یا متن باشه.", v.name),
                format!("Variable \"{}\" kind must be number, bool or text.", v.name),
            ));
        } else {
            let ok = match v.kind.as_str() {
                "number" => v.default.as_f64().map(|n| n.is_finite()).unwrap_or(false),
                "bool" => v.default.is_boolean(),
                "text" => v.default.is_string(),
                _ => false,
            };
            if !ok {
                issues.push(issue(
                    "VARIABLE_DEFAULT",
                    format!("{path}.default"),
                    None,
                    format!("مقدار پیش‌فرض متغیر «{}» با نوعش جور نیست.", v.name),
                    format!(
                        "Default value of variable \"{}\" does not match its kind.",
                        v.name
                    ),
                ));
            }
        }
        if v.scope != "global" && v.scope != "entity" {
            issues.push(issue(
                "VARIABLE_SCOPE",
                format!("{path}.scope"),
                None,
                format!("دامنهٔ متغیر «{}» باید global یا entity باشه.", v.name),
                format!("Variable \"{}\" scope must be global or entity.", v.name),
            ));
        }
        if v.scope == "entity" {
            match v.entity_id.as_deref() {
                Some(eid) if node_ids.contains(eid) => {}
                _ => issues.push(issue(
                    "VARIABLE_ENTITY",
                    format!("{path}.entityId"),
                    None,
                    format!("متغیر «{}» به جسم معتبری وصل نیست.", v.name),
                    format!(
                        "Entity variable \"{}\" is not attached to a valid entity.",
                        v.name
                    ),
                )),
            }
        }
    }
    if project.ai.has_ai() {
        for (name, _, _, _) in crate::ai::difficulty_variables(project) {
            var_names.insert(name);
        }
    }
    if project.combat.is_active() {
        for name in crate::combat::COMBAT_VARIABLE_NAMES {
            var_names.insert(name);
        }
    }
    let mut widget_ids = BTreeSet::new();
    for (i, w) in cfg.hud.widgets.iter().enumerate() {
        let path = format!("stateUi.hud.widgets[{i}]");
        if w.id.trim().is_empty() || !widget_ids.insert(w.id.as_str()) {
            issues.push(issue(
                "HUD_WIDGET_ID",
                format!("{path}.id"),
                None,
                "شناسهٔ ویجت HUD خالیه یا تکراریه.".into(),
                "HUD widget id is empty or duplicated.".into(),
            ));
        }
        if !HUD_WIDGET_KINDS.contains(&w.kind.as_str()) {
            issues.push(issue(
                "HUD_WIDGET_KIND",
                format!("{path}.kind"),
                None,
                format!("نوع ویجت HUD «{}» شناخته نشد.", w.kind),
                format!("HUD widget kind \"{}\" is not supported.", w.kind),
            ));
        }
        if w.kind != "minimap_stub"
            && (w.variable.trim().is_empty() || !var_names.contains(w.variable.as_str()))
        {
            issues.push(issue(
                "HUD_WIDGET_VARIABLE",
                format!("{path}.variable"),
                None,
                format!(
                    "ویجت «{}» به متغیر موجودی وصل نیست؛ اول متغیر رو بساز یا انتخاب کن.",
                    if w.label_fa.trim().is_empty() {
                        &w.id
                    } else {
                        &w.label_fa
                    }
                ),
                format!(
                    "Widget \"{}\" is not bound to an existing variable; create or pick one.",
                    if w.label_en.trim().is_empty() {
                        &w.id
                    } else {
                        &w.label_en
                    }
                ),
            ));
        }
        if !HUD_ANCHORS.contains(&w.anchor.as_str()) {
            issues.push(issue(
                "HUD_WIDGET_ANCHOR",
                format!("{path}.anchor"),
                None,
                format!("لنگر ویجت «{}» معتبر نیست.", w.id),
                format!("Widget \"{}\" anchor is not valid.", w.id),
            ));
        }
        if !w.x.is_finite()
            || !w.y.is_finite()
            || !w.width.is_finite()
            || !w.height.is_finite()
            || w.width <= 0.0
            || w.height <= 0.0
            || w.width > 1280.0
            || w.height > 720.0
        {
            issues.push(issue(
                "HUD_WIDGET_SIZE",
                format!("{path}.size"),
                None,
                format!("اندازه یا مکان ویجت «{}» معتبر نیست.", w.id),
                format!("Widget \"{}\" position/size is invalid.", w.id),
            ));
        }
        if w.kind == "bar" && (!w.max.is_finite() || w.max <= 0.0) {
            issues.push(issue(
                "HUD_WIDGET_BAR_MAX",
                format!("{path}.max"),
                None,
                format!("سقف نوار «{}» باید عدد مثبت باشه.", w.id),
                format!("Bar widget \"{}\" max must be a positive number.", w.id),
            ));
        }
        if w.label_fa.trim().is_empty() && w.label_en.trim().is_empty() && w.kind != "minimap_stub"
        {
            issues.push(issue(
                "HUD_WIDGET_LABEL",
                format!("{path}.label"),
                None,
                format!("ویجت «{}» عنوان فارسی یا انگلیسی نداره.", w.id),
                format!("Widget \"{}\" needs a Persian or English label.", w.id),
            ));
        }
    }
    if !cfg.menus.screens.is_empty() {
        if !cfg.menus.resume_countdown_secs.is_finite()
            || cfg.menus.resume_countdown_secs < 0.0
            || cfg.menus.resume_countdown_secs > 10.0
        {
            issues.push(issue(
                "MENU_COUNTDOWN_RANGE",
                "stateUi.menus.resumeCountdownSecs".into(),
                None,
                "شمارش معکوس ادامهٔ بازی باید بین ۰ تا ۱۰ ثانیه باشه.".into(),
                "Resume countdown must be between 0 and 10 seconds.".into(),
            ));
        }
        let mut screen_ids = BTreeSet::new();
        let mut kinds = BTreeSet::new();
        for (i, s) in cfg.menus.screens.iter().enumerate() {
            let path = format!("stateUi.menus.screens[{i}]");
            if s.id.trim().is_empty() || !screen_ids.insert(s.id.as_str()) {
                issues.push(issue(
                    "MENU_SCREEN_ID",
                    format!("{path}.id"),
                    None,
                    "شناسهٔ صفحهٔ منو خالیه یا تکراریه.".into(),
                    "Menu screen id is empty or duplicated.".into(),
                ));
            }
            if !MENU_SCREEN_KINDS.contains(&s.kind.as_str()) {
                issues.push(issue(
                    "MENU_SCREEN_KIND",
                    format!("{path}.kind"),
                    None,
                    format!("نوع صفحهٔ منو «{}» شناخته نشد.", s.kind),
                    format!("Menu screen kind \"{}\" is not supported.", s.kind),
                ));
            } else if !kinds.insert(s.kind.as_str()) {
                issues.push(issue(
                    "MENU_SCREEN_DUPLICATE_KIND",
                    format!("{path}.kind"),
                    None,
                    format!("بیشتر از یک صفحه از نوع «{}» نمی‌تونه باشه.", s.kind),
                    format!("Only one menu screen of kind \"{}\" is allowed.", s.kind),
                ));
            }
            if s.title_fa.trim().is_empty() || s.title_en.trim().is_empty() {
                issues.push(issue(
                    "MENU_SCREEN_TITLE",
                    format!("{path}.title"),
                    None,
                    "عنوان فارسی و انگلیسی صفحهٔ منو لازمه.".into(),
                    "A menu screen needs both Persian and English titles.".into(),
                ));
            }
            let mut btn_ids = BTreeSet::new();
            for (j, b) in s.buttons.iter().enumerate() {
                let bpath = format!("{path}.buttons[{j}]");
                if b.id.trim().is_empty() || !btn_ids.insert(b.id.as_str()) {
                    issues.push(issue(
                        "MENU_BUTTON_ID",
                        format!("{bpath}.id"),
                        None,
                        "شناسهٔ دکمهٔ منو خالیه یا تکراریه.".into(),
                        "Menu button id is empty or duplicated.".into(),
                    ));
                }
                if !MENU_ACTIONS.contains(&b.action.as_str()) && b.action != "go_main" {
                    issues.push(issue(
                        "MENU_BUTTON_ACTION",
                        format!("{bpath}.action"),
                        None,
                        format!("کار دکمهٔ «{}» شناخته نشد.", b.label_en),
                        format!(
                            "Action \"{}\" of button \"{}\" is not supported.",
                            b.action, b.label_en
                        ),
                    ));
                }
                if b.label_fa.trim().is_empty() || b.label_en.trim().is_empty() {
                    issues.push(issue(
                        "MENU_BUTTON_LABEL",
                        format!("{bpath}.label"),
                        None,
                        "هر دکمهٔ منو باید عنوان فارسی و انگلیسی داشته باشه.".into(),
                        "Every menu button needs Persian and English labels.".into(),
                    ));
                }
            }
        }
    }
    let save = &cfg.save;
    if !save.autosave_interval_secs.is_finite()
        || save.autosave_interval_secs < 1.0
        || save.autosave_interval_secs > 3600.0
    {
        issues.push(issue(
            "SAVE_INTERVAL_RANGE",
            "stateUi.save.autosaveIntervalSecs".into(),
            None,
            "فاصلهٔ ذخیرهٔ خودکار باید بین ۱ تا ۳۶۰۰ ثانیه باشه.".into(),
            "Autosave interval must be between 1 and 3600 seconds.".into(),
        ));
    }
    if !(1..=8).contains(&save.slots) {
        issues.push(issue(
            "SAVE_SLOTS_RANGE",
            "stateUi.save.slots".into(),
            None,
            "تعداد جایگاه‌های ذخیره باید بین ۱ تا ۸ باشه.".into(),
            "Save slot count must be between 1 and 8.".into(),
        ));
    }
    if save.format_version == 0 || save.format_version > 99 {
        issues.push(issue(
            "SAVE_FORMAT_VERSION",
            "stateUi.save.formatVersion".into(),
            None,
            "نسخهٔ قالب ذخیره باید بین ۱ تا ۹۹ باشه.".into(),
            "Save format version must be between 1 and 99.".into(),
        ));
    }
    for eid in &save.saveable_entities {
        if !node_ids.contains(eid.as_str()) {
            issues.push(issue(
                "SAVE_ENTITY_MISSING",
                "stateUi.save.saveableEntities".into(),
                None,
                format!("جسم «{eid}» برای ذخیره وجود نداره."),
                format!("Saveable entity \"{eid}\" does not exist."),
            ));
        }
    }
    issues
}

pub fn variable_map(project: &Project) -> BTreeMap<String, &VariableDef> {
    project
        .state_ui
        .variables
        .iter()
        .map(|v| (v.name.clone(), v))
        .collect()
}
