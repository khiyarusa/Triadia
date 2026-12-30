//! Stage 42 shared behaviour IR for the visual scripting graph.
//! One IR is the source of truth for the graph editor, sentence view, agent
//! tools, Three.js/Play debug and Godot export. Graph execution lives in
//! `crate::graph_sim`; dialogue (stage 35) and the code escape hatch (stage 43)
//! reuse the same typed pins, variables and action semantics.

use crate::types::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const GRAPH_SCHEMA_VERSION: u32 = 1;
pub const GRAPH_MAX_GRAPHS: usize = 16;
pub const GRAPH_MAX_NODES: usize = 64;
pub const GRAPH_MAX_EDGES: usize = 128;
pub const GRAPH_MAX_VARIABLES: usize = 32;
pub const GRAPH_MAX_TIMERS: usize = 16;
pub const GRAPH_PIN_KINDS: [&str; 4] = ["exec", "number", "bool", "string"];
pub const GRAPH_COMPARE_OPS: [&str; 6] = ["eq", "ne", "lt", "lte", "gt", "gte"];
pub const GRAPH_SET_OPS: [&str; 4] = ["set", "add", "sub", "mul"];
pub const GRAPH_VAR_KINDS: [&str; 3] = ["number", "bool", "string"];
pub const GRAPH_KEY_NAMES: [&str; 9] = [
    "space", "up", "down", "left", "right", "shift", "enter", "escape", "r",
];

fn default_schema() -> u32 {
    GRAPH_SCHEMA_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub id: String,
    /// Catalog kind id (event_*, condition_*, action_*, value_*).
    pub kind: String,
    #[serde(default)]
    pub var: String,
    #[serde(default)]
    pub op: String,
    #[serde(default = "default_one")]
    pub amount: f64,
    #[serde(default)]
    pub flag: bool,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub value: Value,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
}

fn default_one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub id: String,
    pub from: String,
    pub from_pin: String,
    pub to: String,
    pub to_pin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphVariable {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    /// number | bool | string
    pub kind: String,
    #[serde(default)]
    pub initial: Value,
    /// game | scene
    #[serde(default = "default_scope")]
    pub scope: String,
}

fn default_scope() -> String {
    "game".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphTimer {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub seconds: f64,
    #[serde(default)]
    pub repeating: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorGraph {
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
    pub template_id: String,
    #[serde(default)]
    pub nodes: Vec<GraphNode>,
    #[serde(default)]
    pub edges: Vec<GraphEdge>,
    #[serde(default)]
    pub variables: Vec<GraphVariable>,
    #[serde(default)]
    pub timers: Vec<GraphTimer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GraphConfig {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub graphs: Vec<BehaviorGraph>,
    #[serde(default)]
    pub active_graph_id: String,
    /// Optional right-to-left graph layout preference for fa.
    #[serde(default)]
    pub layout_rtl: bool,
}

impl Default for GraphConfig {
    fn default() -> Self {
        Self {
            schema_version: GRAPH_SCHEMA_VERSION,
            graphs: Vec::new(),
            active_graph_id: String::new(),
            layout_rtl: false,
        }
    }
}

impl GraphConfig {
    pub fn is_default(&self) -> bool {
        self.schema_version == GRAPH_SCHEMA_VERSION
            && self.graphs.is_empty()
            && self.active_graph_id.is_empty()
            && !self.layout_rtl
    }
    pub fn is_active(&self) -> bool {
        !self.graphs.is_empty()
    }
    pub fn active(&self) -> Option<&BehaviorGraph> {
        self.graphs
            .iter()
            .find(|g| g.id == self.active_graph_id)
            .or_else(|| self.graphs.first())
    }
    pub fn graph(&self, id: &str) -> Option<&BehaviorGraph> {
        self.graphs.iter().find(|g| g.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PinSpec {
    pub id: String,
    pub kind: String,
    /// in | out
    pub direction: String,
}

impl PinSpec {
    fn new(id: &str, kind: &str, direction: &str) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            direction: direction.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphNodeSpec {
    pub kind: String,
    /// event | condition | action | value
    pub category: String,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
    pub pins: Vec<PinSpec>,
}

fn node_spec(
    kind: &str,
    category: &str,
    fa: &str,
    en: &str,
    desc_fa: &str,
    desc_en: &str,
    pins: Vec<PinSpec>,
) -> GraphNodeSpec {
    GraphNodeSpec {
        kind: kind.into(),
        category: category.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        description_fa: desc_fa.into(),
        description_en: desc_en.into(),
        pins,
    }
}

/// Typed pin catalogue for every node kind. The UI and validator both use this
/// table so incompatible connections are impossible, not merely warned.
pub fn node_catalog() -> Vec<GraphNodeSpec> {
    vec![
        node_spec(
            "event_start",
            "event",
            "شروع بازی",
            "Game starts",
            "وقتی بازی شروع می‌شه.",
            "When the game starts.",
            vec![PinSpec::new("exec", "exec", "out")],
        ),
        node_spec(
            "event_tick",
            "event",
            "هر فریم",
            "Every frame",
            "هر فریم یک بار اجرا می‌شه.",
            "Runs once every frame.",
            vec![PinSpec::new("exec", "exec", "out")],
        ),
        node_spec(
            "event_touch",
            "event",
            "دست زدن به جسم",
            "Touch entity",
            "وقتی بازیکن به جسمی با این برچسب دست بزنه.",
            "When the player touches an entity with this tag.",
            vec![PinSpec::new("exec", "exec", "out")],
        ),
        node_spec(
            "event_key",
            "event",
            "فشردن کلید",
            "Key pressed",
            "وقتی کلید انتخاب‌شده زده بشه.",
            "When the chosen key is pressed.",
            vec![PinSpec::new("exec", "exec", "out")],
        ),
        node_spec(
            "event_timer",
            "event",
            "زنگ تایمر",
            "Timer rings",
            "وقتی تایمر انتخاب‌شده تمام بشه.",
            "When the chosen timer finishes.",
            vec![PinSpec::new("exec", "exec", "out")],
        ),
        node_spec(
            "event_code",
            "event",
            "رویداد از کد",
            "Event from code",
            "وقتی کد رویدادی با این نام صدا بزنه.",
            "When code triggers an event with this name.",
            vec![PinSpec::new("exec", "exec", "out")],
        ),
        node_spec(
            "condition_compare",
            "condition",
            "شرط مقدار",
            "Compare variable",
            "مقدار متغیر رو با یک عدد یا متن مقایسه می‌کنه.",
            "Compares a variable with a value.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("true", "exec", "out"),
                PinSpec::new("false", "exec", "out"),
                PinSpec::new("result", "bool", "out"),
            ],
        ),
        node_spec(
            "condition_chance",
            "condition",
            "شرط شانس",
            "Chance",
            "با احتمال درصدی یک مسیر رو ادامه می‌ده.",
            "Takes a branch with a percentage chance.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("true", "exec", "out"),
                PinSpec::new("false", "exec", "out"),
            ],
        ),
        node_spec(
            "action_score",
            "action",
            "اضافه کردن امتیاز",
            "Add score",
            "به امتیاز بازیکن اضافه می‌کنه.",
            "Adds to the player's score.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("amount", "number", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_set_var",
            "action",
            "تغییر متغیر",
            "Set variable",
            "مقدار متغیر رو تنظیم یا حساب می‌کنه.",
            "Sets or updates a variable.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("value", "string", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_sound",
            "action",
            "پخش صدا",
            "Play sound",
            "یک صدای مجاز بازی رو پخش می‌کنه.",
            "Plays one of the allowed game sound hooks.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_spawn",
            "action",
            "ساختن جعبه",
            "Spawn box",
            "یک جعبهٔ کوچک با برچسب مشخص می‌سازه.",
            "Spawns a small box with a tag.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_text",
            "action",
            "نمایش پیام",
            "Show message",
            "یک پیام کوتاه دو زبانه نشون می‌ده.",
            "Shows a short bilingual message.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("text", "string", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_timer",
            "action",
            "راه انداختن تایمر",
            "Start timer",
            "تایمر تعریف‌شده رو روشن می‌کنه.",
            "Starts a declared timer.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_win",
            "action",
            "بردن بازی",
            "Win game",
            "بازی رو با برد تموم می‌کنه.",
            "Finishes the game with a win.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_restart",
            "action",
            "شروع دوباره",
            "Restart level",
            "مرحله رو از نو شروع می‌کنه.",
            "Restarts the level.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "action_call_code",
            "action",
            "صدا زدن تابع کد",
            "Call code function",
            "یک تابع از بخش کد امن رو صدا می‌زنه.",
            "Calls a function from the safe code module.",
            vec![
                PinSpec::new("exec", "exec", "in"),
                PinSpec::new("exec", "exec", "out"),
            ],
        ),
        node_spec(
            "value_number",
            "value",
            "عدد ثابت",
            "Number value",
            "یک عدد ثابت برای وصل شدن به ورودی عددی.",
            "A constant number for typed number inputs.",
            vec![PinSpec::new("value", "number", "out")],
        ),
        node_spec(
            "value_bool",
            "value",
            "بله/خیر ثابت",
            "True/false value",
            "یک مقدار بله/خیر ثابت.",
            "A constant boolean value.",
            vec![PinSpec::new("value", "bool", "out")],
        ),
        node_spec(
            "value_text",
            "value",
            "متن ثابت",
            "Text value",
            "یک متن ثابت برای ورودی متنی.",
            "A constant string for text inputs.",
            vec![PinSpec::new("value", "string", "out")],
        ),
    ]
}

pub fn spec_for(kind: &str) -> Option<GraphNodeSpec> {
    node_catalog().into_iter().find(|s| s.kind == kind)
}

pub fn pins_for(kind: &str) -> Vec<PinSpec> {
    spec_for(kind).map(|s| s.pins).unwrap_or_default()
}

pub fn node_name(kind: &str, fa: bool) -> String {
    match spec_for(kind) {
        Some(s) => {
            if fa {
                s.name_fa
            } else {
                s.name_en
            }
        }
        None => kind.to_string(),
    }
}

pub fn variable_name(graph: &BehaviorGraph, id: &str, fa: bool) -> String {
    graph
        .variables
        .iter()
        .find(|v| v.id == id)
        .map(|v| {
            if fa {
                v.name_fa.clone()
            } else {
                v.name_en.clone()
            }
        })
        .unwrap_or_else(|| id.to_string())
}

pub fn timer_name(graph: &BehaviorGraph, id: &str, fa: bool) -> String {
    graph
        .timers
        .iter()
        .find(|t| t.id == id)
        .map(|t| {
            if fa {
                t.name_fa.clone()
            } else {
                t.name_en.clone()
            }
        })
        .unwrap_or_else(|| id.to_string())
}

fn valid_slug(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn finite(v: f64) -> bool {
    v.is_finite()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphIssue {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    /// error blocks saving as runnable; warning is advisory.
    pub severity: String,
    #[serde(default)]
    pub graph_id: String,
    #[serde(default)]
    pub node_id: String,
}

impl GraphIssue {
    fn err(
        code: &str,
        graph_id: &str,
        node_id: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            severity: "error".into(),
            graph_id: graph_id.into(),
            node_id: node_id.into(),
        }
    }
    fn warn(
        code: &str,
        graph_id: &str,
        node_id: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            severity: "warning".into(),
            graph_id: graph_id.into(),
            node_id: node_id.into(),
        }
    }
}

fn default_value_for_kind(kind: &str) -> Value {
    match kind {
        "number" => json!(0),
        "bool" => json!(false),
        _ => json!(""),
    }
}

fn value_matches_kind(kind: &str, value: &Value) -> bool {
    match kind {
        "number" => value.as_f64().map(finite).unwrap_or(false),
        "bool" => value.is_boolean(),
        "string" => value.is_string(),
        _ => false,
    }
}

/// Checks a proposed connection using the typed pin catalogue. Returns a
/// human error reason (fa/en) if invalid; used by both API and UI logic.
pub fn edge_compatible(
    graph: &BehaviorGraph,
    from: &str,
    from_pin: &str,
    to: &str,
    to_pin: &str,
) -> Result<(), (String, String)> {
    let (Some(fnode), Some(tnode)) = (
        graph.nodes.iter().find(|n| n.id == from),
        graph.nodes.iter().find(|n| n.id == to),
    ) else {
        return Err((
            "جسم مبدأ یا مقصد اتصال در گراف نیست.".into(),
            "The edge source or target node is not in the graph.".into(),
        ));
    };
    if from == to {
        return Err((
            "یک گره نمی‌تونه به خودش وصل بشه.".into(),
            "A node cannot connect to itself.".into(),
        ));
    }
    let fp = pins_for(&fnode.kind)
        .into_iter()
        .find(|p| p.id == from_pin && p.direction == "out");
    let tp = pins_for(&tnode.kind)
        .into_iter()
        .find(|p| p.id == to_pin && p.direction == "in");
    let (Some(fp), Some(tp)) = (fp, tp) else {
        return Err((
            "پین خروجی یا ورودی روی این گره وجود نداره یا جهت اتصال درست نیست.".into(),
            "The output or input pin does not exist on this node or has the wrong direction."
                .into(),
        ));
    };
    if fp.direction != "out" || tp.direction != "in" {
        return Err((
            "جهت اتصال باید از خروجی به ورودی باشه.".into(),
            "Connections must go from an output pin to an input pin.".into(),
        ));
    }
    if fp.kind != tp.kind {
        return Err((
            format!("نوع پین‌ها یکی نیست: {} به {} وصل نمی‌شه.", fp.kind, tp.kind),
            format!(
                "Pin types do not match: {} cannot connect to {}.",
                fp.kind, tp.kind
            ),
        ));
    }
    Ok(())
}

fn check_acyclic(graph: &BehaviorGraph, issues: &mut Vec<GraphIssue>) {
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for e in &graph.edges {
        adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
    }
    let mut state: BTreeMap<&str, u8> = BTreeMap::new();
    fn dfs<'a>(
        n: &'a str,
        adj: &BTreeMap<&'a str, Vec<&'a str>>,
        state: &mut BTreeMap<&'a str, u8>,
    ) -> bool {
        match state.get(n).copied().unwrap_or(0) {
            1 => return false,
            2 => return true,
            _ => {}
        }
        state.insert(n, 1);
        if let Some(nexts) = adj.get(n) {
            for nx in nexts {
                if !dfs(nx, adj, state) {
                    return false;
                }
            }
        }
        state.insert(n, 2);
        true
    }
    let mut cyclic = false;
    for e in &graph.edges {
        if !dfs(e.from.as_str(), &adj, &mut state) {
            cyclic = true;
            break;
        }
    }
    if cyclic {
        issues.push(GraphIssue::err(
            "GRAPH_CYCLE",
            &graph.id,
            "",
            "گراف حلقه داره؛ مسیر اجرای رفتار باید رو به جلو باشه.",
            "The graph contains a cycle; behaviour flow must move forward.",
        ));
    }
}

fn validate_node(graph: &BehaviorGraph, n: &GraphNode, issues: &mut Vec<GraphIssue>) {
    let gid = graph.id.as_str();
    let Some(spec) = spec_for(&n.kind) else {
        issues.push(GraphIssue::err(
            "GRAPH_BAD_NODE_KIND",
            gid,
            &n.id,
            format!("نوع گرهٔ «{}» شناخته نشده.", n.kind),
            format!("Unknown graph node kind \"{}\".", n.kind),
        ));
        return;
    };
    if n.id.trim().is_empty() || n.id.len() > 64 {
        issues.push(GraphIssue::err(
            "GRAPH_BAD_NODE_ID",
            gid,
            &n.id,
            "شناسهٔ گره باید ۱ تا ۶۴ کاراکتر باشه.",
            "A graph node id must be 1–64 characters.",
        ));
    }
    if !finite(n.x) || !finite(n.y) || n.x.abs() > 100_000.0 || n.y.abs() > 100_000.0 {
        issues.push(GraphIssue::err(
            "GRAPH_BAD_POSITION",
            gid,
            &n.id,
            "موقعیت گره در گراف معتبر نیست.",
            "A graph node position is not valid.",
        ));
    }
    let var_kind = |vid: &str| graph.variables.iter().find(|v| v.id == vid);
    match n.kind.as_str() {
        "event_touch" | "action_spawn" => {
            if n.text.trim().is_empty() || n.text.len() > 64 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_TAG",
                    gid,
                    &n.id,
                    "برچسب جسم باید ۱ تا ۶۴ کاراکتر باشه.",
                    "An entity tag must be 1–64 characters.",
                ));
            }
        }
        "event_key" => {
            if !GRAPH_KEY_NAMES.contains(&n.text.as_str()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_KEY",
                    gid,
                    &n.id,
                    format!("کلید «{}» جزو کلیدهای مجاز گراف نیست.", n.text),
                    format!("Key \"{}\" is not in the graph key allowlist.", n.text),
                ));
            }
        }
        "event_timer" | "action_timer" => {
            if !graph.timers.iter().any(|t| t.id == n.text) {
                issues.push(GraphIssue::err(
                    "GRAPH_MISSING_TIMER",
                    gid,
                    &n.id,
                    format!("تایمر «{}» در این گراف تعریف نشده.", n.text),
                    format!("Timer \"{}\" is not defined in this graph.", n.text),
                ));
            }
            if n.kind == "action_timer"
                && (!finite(n.seconds) || n.seconds < 0.0 || n.seconds > 3600.0)
            {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_SECONDS",
                    gid,
                    &n.id,
                    "مدت تایمر باید بین ۰ تا ۳۶۰۰ ثانیه باشه.",
                    "Timer duration must be between 0 and 3600 seconds.",
                ));
            }
        }
        "condition_compare" => {
            let Some(v) = var_kind(&n.var) else {
                issues.push(GraphIssue::err(
                    "GRAPH_MISSING_VARIABLE",
                    gid,
                    &n.id,
                    format!("متغیر «{}» در این گراف تعریف نشده.", n.var),
                    format!("Variable \"{}\" is not defined in this graph.", n.var),
                ));
                return;
            };
            if !GRAPH_COMPARE_OPS.contains(&n.op.as_str()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_OP",
                    gid,
                    &n.id,
                    format!("عملگر مقایسهٔ «{}» مجاز نیست.", n.op),
                    format!("Compare operator \"{}\" is not allowed.", n.op),
                ));
            }
            if v.kind == "number" {
                if !n.value.as_f64().map(finite).unwrap_or(false) {
                    issues.push(GraphIssue::err(
                        "GRAPH_BAD_VALUE",
                        gid,
                        &n.id,
                        "مقدار مقایسه برای متغیر عددی باید عدد باشه.",
                        "A number variable must be compared with a number.",
                    ));
                }
            } else if v.kind == "string" && !n.value.is_string() {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_VALUE",
                    gid,
                    &n.id,
                    "مقدار مقایسه برای متغیر متنی باید متن باشه.",
                    "A string variable must be compared with a string.",
                ));
            } else if v.kind == "bool" && !n.value.is_boolean() {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_VALUE",
                    gid,
                    &n.id,
                    "مقدار مقایسه برای متغیر بله/خیر باید بله یا خیر باشه.",
                    "A boolean variable must be compared with true or false.",
                ));
            }
        }
        "condition_chance" => {
            if !finite(n.amount) || n.amount < 0.0 || n.amount > 100.0 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_CHANCE",
                    gid,
                    &n.id,
                    "درصد شانس باید بین ۰ تا ۱۰۰ باشه.",
                    "Chance percentage must be between 0 and 100.",
                ));
            }
        }
        "action_score" => {
            if !finite(n.amount) || n.amount.abs() > 1_000_000.0 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_AMOUNT",
                    gid,
                    &n.id,
                    "مقدار امتیاز معتبر نیست.",
                    "The score amount is not valid.",
                ));
            }
        }
        "action_set_var" => {
            let Some(v) = var_kind(&n.var) else {
                issues.push(GraphIssue::err(
                    "GRAPH_MISSING_VARIABLE",
                    gid,
                    &n.id,
                    format!("متغیر «{}» در این گراف تعریف نشده.", n.var),
                    format!("Variable \"{}\" is not defined in this graph.", n.var),
                ));
                return;
            };
            if !GRAPH_SET_OPS.contains(&n.op.as_str()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_OP",
                    gid,
                    &n.id,
                    format!("عملگر تغییر «{}» مجاز نیست.", n.op),
                    format!("Set operator \"{}\" is not allowed.", n.op),
                ));
            }
            if v.kind == "number" {
                if !n.value.as_f64().map(finite).unwrap_or(false) {
                    issues.push(GraphIssue::err(
                        "GRAPH_BAD_VALUE",
                        gid,
                        &n.id,
                        "مقدار متغیر عددی باید عدد باشه.",
                        "A number variable needs a number value.",
                    ));
                }
            } else {
                if n.op != "set" {
                    issues.push(GraphIssue::err(
                        "GRAPH_BAD_OP",
                        gid,
                        &n.id,
                        "برای متغیر غیرعددی فقط «تنظیم» مجازه.",
                        "Only \"set\" is allowed for non-number variables.",
                    ));
                }
                if !value_matches_kind(&v.kind, &n.value) {
                    issues.push(GraphIssue::err(
                        "GRAPH_BAD_VALUE",
                        gid,
                        &n.id,
                        "نوع مقدار با نوع متغیر جور نیست.",
                        "The value type does not match the variable type.",
                    ));
                }
            }
        }
        "action_sound" => {
            if !crate::audio::SFX_HOOKS.contains(&n.text.as_str()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_SOUND",
                    gid,
                    &n.id,
                    format!("صدای «{}» جزو قلاب‌های صدای مجاز بازی نیست.", n.text),
                    format!("Sound \"{}\" is not an allowed game SFX hook.", n.text),
                ));
            }
        }
        "event_code" => {
            if n.text.trim().is_empty() || n.text.len() > 64 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_TAG",
                    gid,
                    &n.id,
                    "نام رویداد کد باید ۱ تا ۶۴ کاراکتر باشه.",
                    "A code event name must be 1–64 characters.",
                ));
            }
        }
        "action_call_code" => {
            let ok = !n.text.is_empty()
                && n.text.len() <= 48
                && n.text
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                && n.text
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_alphabetic() || c == '_')
                    .unwrap_or(false);
            if !ok {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_FUNCTION",
                    gid,
                    &n.id,
                    format!("نام تابع کد «{}» معتبر نیست.", n.text),
                    format!("Code function name \"{}\" is not valid.", n.text),
                ));
            }
        }
        "action_text" => {
            if n.text.trim().is_empty() || n.text.len() > 120 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_TEXT",
                    gid,
                    &n.id,
                    "متن پیام باید ۱ تا ۱۲۰ کاراکتر باشه.",
                    "Message text must be 1–120 characters.",
                ));
            }
        }
        "value_number" => {
            if !finite(n.amount) || n.amount.abs() > 1_000_000.0 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_VALUE",
                    gid,
                    &n.id,
                    "عدد ثابت معتبر نیست.",
                    "The constant number is not valid.",
                ));
            }
        }
        _ => {
            let _ = spec;
        }
    }
}

/// Validates the whole graph config. Errors make the config non-runnable and
/// block the `setGraphConfig` command; warnings (unreachable nodes, weak
/// per-frame budget) stay visible in the editor.
pub fn validate_graph_config(config: &GraphConfig) -> Vec<GraphIssue> {
    let mut issues = Vec::new();
    if config.schema_version != GRAPH_SCHEMA_VERSION {
        issues.push(GraphIssue::err(
            "GRAPH_SCHEMA",
            "",
            "",
            "نسخهٔ گراف با این برنامه هم‌خوانی نداره.",
            "This graph schema is not supported by this app version.",
        ));
    }
    if config.graphs.len() > GRAPH_MAX_GRAPHS {
        issues.push(GraphIssue::err(
            "GRAPH_TOO_MANY_GRAPHS",
            "",
            "",
            format!("حداکثر {} گراف مجازه.", GRAPH_MAX_GRAPHS),
            format!("At most {} graphs are allowed.", GRAPH_MAX_GRAPHS),
        ));
    }
    if config.is_active() && !config.graphs.iter().any(|g| g.id == config.active_graph_id) {
        issues.push(GraphIssue::err(
            "GRAPH_ACTIVE_MISSING",
            "",
            "",
            "گراف فعال در فهرست گراف‌ها نیست.",
            "The active graph id is not in the graph list.",
        ));
    }
    let mut gids = BTreeSet::new();
    for g in &config.graphs {
        if !valid_slug(&g.id) || !gids.insert(g.id.clone()) {
            issues.push(GraphIssue::err(
                "GRAPH_BAD_ID",
                &g.id,
                "",
                "شناسهٔ گراف باید یکتا و از حروف کوچک انگلیسی، عدد، خط تیره یا زیرخط باشه.",
                "A graph id must be unique and use lowercase letters, digits, dashes or underscores.",
            ));
        }
        if g.name_fa.trim().is_empty() || g.name_en.trim().is_empty() {
            issues.push(GraphIssue::err(
                "GRAPH_NAME",
                &g.id,
                "",
                "نام فارسی و انگلیسی گراف لازمه.",
                "Both Persian and English graph names are required.",
            ));
        }
        if g.nodes.len() > GRAPH_MAX_NODES {
            issues.push(GraphIssue::err(
                "GRAPH_TOO_MANY_NODES",
                &g.id,
                "",
                format!("حداکثر {} گره در هر گراف مجازه.", GRAPH_MAX_NODES),
                format!("At most {} nodes per graph are allowed.", GRAPH_MAX_NODES),
            ));
        }
        if g.edges.len() > GRAPH_MAX_EDGES {
            issues.push(GraphIssue::err(
                "GRAPH_TOO_MANY_EDGES",
                &g.id,
                "",
                format!("حداکثر {} اتصال در هر گراف مجازه.", GRAPH_MAX_EDGES),
                format!("At most {} edges per graph are allowed.", GRAPH_MAX_EDGES),
            ));
        }
        let mut nodes: BTreeMap<&str, &GraphNode> = BTreeMap::new();
        for n in &g.nodes {
            if nodes.insert(n.id.as_str(), n).is_some() {
                issues.push(GraphIssue::err(
                    "GRAPH_DUPLICATE_NODE",
                    &g.id,
                    &n.id,
                    "شناسهٔ گره در گراف تکراریه.",
                    "A node id is duplicated in the graph.",
                ));
            }
            validate_node(g, n, &mut issues);
        }
        // Variables.
        if g.variables.len() > GRAPH_MAX_VARIABLES {
            issues.push(GraphIssue::err(
                "GRAPH_TOO_MANY_VARIABLES",
                &g.id,
                "",
                format!("حداکثر {} متغیر مجازه.", GRAPH_MAX_VARIABLES),
                format!("At most {} variables are allowed.", GRAPH_MAX_VARIABLES),
            ));
        }
        let mut vids = BTreeSet::new();
        for v in &g.variables {
            if !valid_slug(&v.id) || !vids.insert(v.id.clone()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_VARIABLE",
                    &g.id,
                    "",
                    "شناسهٔ متغیر باید یکتا و معتبر باشه.",
                    "A variable id must be unique and valid.",
                ));
            }
            if v.name_fa.trim().is_empty() || v.name_en.trim().is_empty() {
                issues.push(GraphIssue::err(
                    "GRAPH_VARIABLE_NAME",
                    &g.id,
                    "",
                    "نام فارسی و انگلیسی متغیر لازمه.",
                    "Both Persian and English variable names are required.",
                ));
            }
            if !GRAPH_VAR_KINDS.contains(&v.kind.as_str()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_VARIABLE_KIND",
                    &g.id,
                    "",
                    format!("نوع متغیر «{}» مجاز نیست.", v.kind),
                    format!("Variable kind \"{}\" is not allowed.", v.kind),
                ));
            } else if !value_matches_kind(&v.kind, &v.initial) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_INITIAL",
                    &g.id,
                    "",
                    format!("مقدار اولیهٔ متغیر «{}» با نوعش جور نیست.", v.id),
                    format!(
                        "The initial value of variable \"{}\" does not match its kind.",
                        v.id
                    ),
                ));
            }
            if v.scope != "game" && v.scope != "scene" {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_SCOPE",
                    &g.id,
                    "",
                    "دامنهٔ متغیر باید game یا scene باشه.",
                    "Variable scope must be game or scene.",
                ));
            }
        }
        // Timers.
        if g.timers.len() > GRAPH_MAX_TIMERS {
            issues.push(GraphIssue::err(
                "GRAPH_TOO_MANY_TIMERS",
                &g.id,
                "",
                format!("حداکثر {} تایمر مجازه.", GRAPH_MAX_TIMERS),
                format!("At most {} timers are allowed.", GRAPH_MAX_TIMERS),
            ));
        }
        let mut tids = BTreeSet::new();
        for t in &g.timers {
            if !valid_slug(&t.id) || !tids.insert(t.id.clone()) {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_TIMER",
                    &g.id,
                    "",
                    "شناسهٔ تایمر باید یکتا و معتبر باشه.",
                    "A timer id must be unique and valid.",
                ));
            }
            if t.name_fa.trim().is_empty() || t.name_en.trim().is_empty() {
                issues.push(GraphIssue::err(
                    "GRAPH_TIMER_NAME",
                    &g.id,
                    "",
                    "نام فارسی و انگلیسی تایمر لازمه.",
                    "Both Persian and English timer names are required.",
                ));
            }
            if !finite(t.seconds) || t.seconds < 0.05 || t.seconds > 3600.0 {
                issues.push(GraphIssue::err(
                    "GRAPH_BAD_SECONDS",
                    &g.id,
                    "",
                    "مدت تایمر باید بین ۰٫۰۵ تا ۳۶۰۰ ثانیه باشه.",
                    "Timer duration must be between 0.05 and 3600 seconds.",
                ));
            }
        }
        // Edges.
        let mut edge_ids = BTreeSet::new();
        let mut incoming: BTreeSet<(String, String)> = BTreeSet::new();
        let mut pairs: BTreeSet<(String, String, String, String)> = BTreeSet::new();
        for e in &g.edges {
            if !edge_ids.insert(e.id.clone()) {
                issues.push(GraphIssue::err(
                    "GRAPH_DUPLICATE_EDGE",
                    &g.id,
                    "",
                    "شناسهٔ اتصال تکراریه.",
                    "An edge id is duplicated.",
                ));
            }
            if !pairs.insert((
                e.from.clone(),
                e.from_pin.clone(),
                e.to.clone(),
                e.to_pin.clone(),
            )) {
                issues.push(GraphIssue::err(
                    "GRAPH_DUPLICATE_EDGE",
                    &g.id,
                    "",
                    "این اتصال دو بار ثبت شده.",
                    "This connection is listed twice.",
                ));
            }
            match edge_compatible(g, &e.from, &e.from_pin, &e.to, &e.to_pin) {
                Err((fa, en)) => {
                    issues.push(GraphIssue::err("GRAPH_BAD_EDGE", &g.id, &e.to, fa, en))
                }
                Ok(()) => {
                    let Some(tp) = nodes.get(e.to.as_str()).and_then(|n| {
                        pins_for(&n.kind)
                            .into_iter()
                            .find(|p| p.id == e.to_pin && p.direction == "in")
                    }) else {
                        continue;
                    };
                    if !incoming.insert((e.to.clone(), e.to_pin.clone())) {
                        issues.push(GraphIssue::err(
                            "GRAPH_MULTI_INPUT",
                            &g.id,
                            &e.to,
                            "ورودی یک پین فقط می‌تونه یک اتصال داشته باشه.",
                            "An input pin can only have one connection.",
                        ));
                    }
                    if tp.kind != "exec" {
                        continue;
                    }
                }
            }
        }
        check_acyclic(g, &mut issues);
        if !g.nodes.is_empty() && !g.nodes.iter().any(|n| n.kind.starts_with("event_")) {
            issues.push(GraphIssue::err(
                "GRAPH_NO_EVENT",
                &g.id,
                "",
                "هر گراف به یک گره رویداد (مثل شروع بازی) نیاز داره.",
                "Every graph needs at least one event node such as Game starts.",
            ));
        }
        // Reachability warning: nodes not reachable from any event via exec edges.
        let mut reached: BTreeSet<&str> = BTreeSet::new();
        let mut queue: Vec<&str> = g
            .nodes
            .iter()
            .filter(|n| n.kind.starts_with("event_"))
            .map(|n| n.id.as_str())
            .collect();
        while let Some(cur) = queue.pop() {
            if !reached.insert(cur) {
                continue;
            }
            for e in &g.edges {
                if e.from == cur {
                    if let Some(n) = nodes.get(e.to.as_str()) {
                        // Data constant nodes count as reachable if wired into reachable nodes.
                        queue.push(n.id.as_str());
                    }
                }
            }
        }
        for n in &g.nodes {
            if !reached.contains(n.id.as_str()) && !n.kind.starts_with("value_") {
                issues.push(GraphIssue::warn(
                    "GRAPH_UNREACHABLE",
                    &g.id,
                    &n.id,
                    format!(
                        "گرهٔ «{}» از هیچ رویدادی قابل دسترسی نیست.",
                        node_name(&n.kind, true)
                    ),
                    format!(
                        "Node \"{}\" is not reachable from any event.",
                        node_name(&n.kind, false)
                    ),
                ));
            }
        }
    }
    issues
}

pub fn graph_has_errors(issues: &[GraphIssue]) -> bool {
    issues.iter().any(|i| i.severity == "error")
}

pub fn graph_errors(config: &GraphConfig) -> Vec<GraphIssue> {
    validate_graph_config(config)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

/// Reusable behaviour templates. Data only; no invented assets, only SFX hooks
/// from the audio allowlist.
pub fn graph_templates() -> Vec<BehaviorGraph> {
    let mut out = Vec::new();
    // 1. coin-collect: touch a tagged coin, score + pickup sound.
    out.push(BehaviorGraph {
        id: "coin-collect".into(),
        name_fa: "جمع کردن سکه".into(),
        name_en: "Coin collect".into(),
        description_fa: "وقتی بازیکن به سکه دست می‌زنه، ۱۰ امتیاز می‌گیره و صدای برداشتن پخش می‌شه."
            .into(),
        description_en: "When the player touches a coin, add 10 points and play the pickup sound."
            .into(),
        template_id: "coin-collect".into(),
        nodes: vec![
            GraphNode {
                id: "n_touch".into(),
                kind: "event_touch".into(),
                text: "coin".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 40.0,
                y: 80.0,
            },
            GraphNode {
                id: "n_score".into(),
                kind: "action_score".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 10.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 300.0,
                y: 80.0,
            },
            GraphNode {
                id: "n_sound".into(),
                kind: "action_sound".into(),
                text: "pickup".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 560.0,
                y: 80.0,
            },
        ],
        edges: vec![
            GraphEdge {
                id: "e1".into(),
                from: "n_touch".into(),
                from_pin: "exec".into(),
                to: "n_score".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e2".into(),
                from: "n_score".into(),
                from_pin: "exec".into(),
                to: "n_sound".into(),
                to_pin: "exec".into(),
            },
        ],
        variables: vec![],
        timers: vec![],
    });
    // 2. timer-spawn: every timer ring spawn a tagged box.
    out.push(BehaviorGraph {
        id: "timer-spawn".into(),
        name_fa: "ساختن جعبه با تایمر".into(),
        name_en: "Timer spawn".into(),
        description_fa: "هر نیم ثانیه یک جعبهٔ کوچک با برچسب spark می‌سازه.".into(),
        description_en: "Every half second spawn a small box tagged spark.".into(),
        template_id: "timer-spawn".into(),
        nodes: vec![
            GraphNode {
                id: "n_timer".into(),
                kind: "event_timer".into(),
                text: "spark_timer".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 40.0,
                y: 80.0,
            },
            GraphNode {
                id: "n_spawn".into(),
                kind: "action_spawn".into(),
                text: "spark".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 300.0,
                y: 80.0,
            },
            GraphNode {
                id: "n_retrigger".into(),
                kind: "action_timer".into(),
                text: "spark_timer".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.5,
                value: Value::Null,
                x: 560.0,
                y: 80.0,
            },
        ],
        edges: vec![
            GraphEdge {
                id: "e1".into(),
                from: "n_timer".into(),
                from_pin: "exec".into(),
                to: "n_spawn".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e2".into(),
                from: "n_spawn".into(),
                from_pin: "exec".into(),
                to: "n_retrigger".into(),
                to_pin: "exec".into(),
            },
        ],
        variables: vec![],
        timers: vec![GraphTimer {
            id: "spark_timer".into(),
            name_fa: "تایمر جرقه".into(),
            name_en: "Spark timer".into(),
            seconds: 0.5,
            repeating: false,
        }],
    });
    // 3. score-win: every frame if score >= 30, win.
    out.push(BehaviorGraph {
        id: "score-win".into(),
        name_fa: "برد با امتیاز".into(),
        name_en: "Win at score".into(),
        description_fa: "وقتی امتیاز به ۳۰ برسه، بازی برده می‌شه.".into(),
        description_en: "When the score reaches 30, the game is won.".into(),
        template_id: "score-win".into(),
        nodes: vec![
            GraphNode {
                id: "n_tick".into(),
                kind: "event_tick".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 40.0,
                y: 80.0,
            },
            GraphNode {
                id: "n_check".into(),
                kind: "condition_compare".into(),
                text: String::new(),
                var: "score".into(),
                op: "gte".into(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: json!(30),
                x: 300.0,
                y: 80.0,
            },
            GraphNode {
                id: "n_win".into(),
                kind: "action_win".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 560.0,
                y: 60.0,
            },
        ],
        edges: vec![
            GraphEdge {
                id: "e1".into(),
                from: "n_tick".into(),
                from_pin: "exec".into(),
                to: "n_check".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e2".into(),
                from: "n_check".into(),
                from_pin: "true".into(),
                to: "n_win".into(),
                to_pin: "exec".into(),
            },
        ],
        variables: vec![GraphVariable {
            id: "score".into(),
            name_fa: "امتیاز".into(),
            name_en: "Score".into(),
            kind: "number".into(),
            initial: json!(0),
            scope: "game".into(),
        }],
        timers: vec![],
    });
    // 4. behaviour-demo: showcase used by Play/export demo evidence.
    let mut demo = BehaviorGraph {
        id: "behaviour-demo".into(),
        name_fa: "رفتار نمایشی".into(),
        name_en: "Behaviour demo".into(),
        description_fa:
            "با دست زدن به سکه امتیاز زیاد می‌شه، با سه سکه بازی برده می‌شه و یک تایمر جعبه می‌سازه."
                .into(),
        description_en:
            "Touching coins adds score, three coins win the game, and a timer spawns a box.".into(),
        template_id: "behaviour-demo".into(),
        nodes: vec![
            GraphNode {
                id: "n_start".into(),
                kind: "event_start".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 40.0,
                y: 40.0,
            },
            GraphNode {
                id: "n_hello".into(),
                kind: "action_text".into(),
                text: "mission".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 300.0,
                y: 40.0,
            },
            GraphNode {
                id: "n_touch".into(),
                kind: "event_touch".into(),
                text: "coin".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 40.0,
                y: 210.0,
            },
            GraphNode {
                id: "n_check".into(),
                kind: "condition_compare".into(),
                text: String::new(),
                var: "coins".into(),
                op: "gte".into(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: json!(2),
                x: 300.0,
                y: 210.0,
            },
            GraphNode {
                id: "n_win".into(),
                kind: "action_win".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 560.0,
                y: 160.0,
            },
            GraphNode {
                id: "n_score".into(),
                kind: "action_score".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 10.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 560.0,
                y: 250.0,
            },
            GraphNode {
                id: "n_amount".into(),
                kind: "value_number".into(),
                text: String::new(),
                var: String::new(),
                op: String::new(),
                amount: 12.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 300.0,
                y: 430.0,
            },
            GraphNode {
                id: "n_coins".into(),
                kind: "action_set_var".into(),
                text: String::new(),
                var: "coins".into(),
                op: "add".into(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: json!(1),
                x: 820.0,
                y: 250.0,
            },
            GraphNode {
                id: "n_sound".into(),
                kind: "action_sound".into(),
                text: "pickup".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 1080.0,
                y: 250.0,
            },
            GraphNode {
                id: "n_start_timer".into(),
                kind: "action_timer".into(),
                text: "wave".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.5,
                value: Value::Null,
                x: 1340.0,
                y: 250.0,
            },
            GraphNode {
                id: "n_timer".into(),
                kind: "event_timer".into(),
                text: "wave".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 40.0,
                y: 390.0,
            },
            GraphNode {
                id: "n_spawn".into(),
                kind: "action_spawn".into(),
                text: "spark".into(),
                var: String::new(),
                op: String::new(),
                amount: 1.0,
                flag: false,
                seconds: 0.0,
                value: Value::Null,
                x: 300.0,
                y: 390.0,
            },
        ],
        edges: vec![
            GraphEdge {
                id: "e_start".into(),
                from: "n_start".into(),
                from_pin: "exec".into(),
                to: "n_hello".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_touch".into(),
                from: "n_touch".into(),
                from_pin: "exec".into(),
                to: "n_check".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_true".into(),
                from: "n_check".into(),
                from_pin: "true".into(),
                to: "n_win".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_false".into(),
                from: "n_check".into(),
                from_pin: "false".into(),
                to: "n_score".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_amount".into(),
                from: "n_amount".into(),
                from_pin: "value".into(),
                to: "n_score".into(),
                to_pin: "amount".into(),
            },
            GraphEdge {
                id: "e_score_next".into(),
                from: "n_score".into(),
                from_pin: "exec".into(),
                to: "n_coins".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_sound".into(),
                from: "n_coins".into(),
                from_pin: "exec".into(),
                to: "n_sound".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_timer_action".into(),
                from: "n_sound".into(),
                from_pin: "exec".into(),
                to: "n_start_timer".into(),
                to_pin: "exec".into(),
            },
            GraphEdge {
                id: "e_timer_event".into(),
                from: "n_timer".into(),
                from_pin: "exec".into(),
                to: "n_spawn".into(),
                to_pin: "exec".into(),
            },
        ],
        variables: vec![
            GraphVariable {
                id: "score".into(),
                name_fa: "امتیاز".into(),
                name_en: "Score".into(),
                kind: "number".into(),
                initial: json!(0),
                scope: "game".into(),
            },
            GraphVariable {
                id: "coins".into(),
                name_fa: "سکه‌ها".into(),
                name_en: "Coins".into(),
                kind: "number".into(),
                initial: json!(0),
                scope: "scene".into(),
            },
        ],
        timers: vec![GraphTimer {
            id: "wave".into(),
            name_fa: "تایمر موج".into(),
            name_en: "Wave timer".into(),
            seconds: 0.5,
            repeating: false,
        }],
    };
    // Touch handler increments score through the connected Number value.
    if let Some(n) = demo.nodes.iter_mut().find(|n| n.id == "n_score") {
        n.op.clear();
    }
    out.push(demo);
    out.push(crate::code::hybrid_demo_graph());
    out
}

pub fn graph_template(id: &str) -> Option<BehaviorGraph> {
    graph_templates().into_iter().find(|g| g.id == id)
}

fn num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v}")
    }
}

fn value_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(b) => {
            if *b {
                "true".into()
            } else {
                "false".into()
            }
        }
        Value::Number(n) => num(n.as_f64().unwrap_or(0.0)),
        _ => "null".into(),
    }
}

pub fn describe_node(graph: &BehaviorGraph, n: &GraphNode, fa: bool) -> String {
    match n.kind.as_str() {
        "event_start" => {
            if fa {
                "وقتی بازی شروع شد".into()
            } else {
                "When the game starts".into()
            }
        }
        "event_tick" => {
            if fa {
                "هر فریم".into()
            } else {
                "Every frame".into()
            }
        }
        "event_touch" => {
            if fa {
                format!("وقتی بازیکن به «{}» دست زد", n.text)
            } else {
                format!("When the player touches \"{}\"", n.text)
            }
        }
        "event_key" => {
            if fa {
                format!("وقتی کلید {} زده شد", n.text)
            } else {
                format!("When key {} is pressed", n.text)
            }
        }
        "event_timer" => {
            if fa {
                format!("وقتی تایمر «{}» زنگ زد", timer_name(graph, &n.text, true))
            } else {
                format!("When timer \"{}\" rings", timer_name(graph, &n.text, false))
            }
        }
        "event_code" => {
            if fa {
                format!("وقتی کد رویداد «{}» را صدا زد", n.text)
            } else {
                format!("When code triggers event \"{}\"", n.text)
            }
        }
        "action_call_code" => {
            if fa {
                format!("تابع کد {} را صدا بزن", n.text)
            } else {
                format!("call code function {}", n.text)
            }
        }
        "condition_compare" => {
            let vname = variable_name(graph, &n.var, fa);
            let op_fa = match n.op.as_str() {
                "eq" => "برابر",
                "ne" => "نامساوی",
                "lt" => "کوچکتر از",
                "lte" => "کوچکتر یا مساوی",
                "gt" => "بزرگتر از",
                _ => "بزرگتر یا مساوی",
            };
            let op_en = match n.op.as_str() {
                "eq" => "equals",
                "ne" => "is not",
                "lt" => "is less than",
                "lte" => "is at most",
                "gt" => "is greater than",
                _ => "is at least",
            };
            if fa {
                format!("اگر {vname} {op_fa} {} باشه", value_text(&n.value))
            } else {
                format!("if {vname} {op_en} {}", value_text(&n.value))
            }
        }
        "condition_chance" => {
            if fa {
                format!("با شانس {}٪", num(n.amount))
            } else {
                format!("with {}% chance", num(n.amount))
            }
        }
        "action_score" => {
            if fa {
                format!("امتیاز را {} تا زیاد کن", num(n.amount))
            } else {
                format!("add {} points", num(n.amount))
            }
        }
        "action_set_var" => {
            let vname = variable_name(graph, &n.var, fa);
            if fa {
                match n.op.as_str() {
                    "add" => format!("{vname} را {} تا زیاد کن", value_text(&n.value)),
                    "sub" => format!("{vname} را {} تا کم کن", value_text(&n.value)),
                    "mul" => format!("{vname} را در {} ضرب کن", value_text(&n.value)),
                    _ => format!("{vname} را برابر {} کن", value_text(&n.value)),
                }
            } else {
                match n.op.as_str() {
                    "add" => format!("increase {vname} by {}", value_text(&n.value)),
                    "sub" => format!("decrease {vname} by {}", value_text(&n.value)),
                    "mul" => format!("multiply {vname} by {}", value_text(&n.value)),
                    _ => format!("set {vname} to {}", value_text(&n.value)),
                }
            }
        }
        "action_sound" => {
            if fa {
                format!("صدای {} را پخش کن", n.text)
            } else {
                format!("play sound {}", n.text)
            }
        }
        "action_spawn" => {
            if fa {
                format!("یک جعبه با برچسب {} بساز", n.text)
            } else {
                format!("spawn a box tagged {}", n.text)
            }
        }
        "action_text" => {
            if fa {
                format!("پیام {} را نشان بده", n.text)
            } else {
                format!("show message {}", n.text)
            }
        }
        "action_timer" => {
            let tname = timer_name(graph, &n.text, fa);
            if fa {
                format!("تایمر {tname} را برای {} ثانیه راه بینداز", num(n.seconds))
            } else {
                format!("start timer {tname} for {} seconds", num(n.seconds))
            }
        }
        "action_win" => {
            if fa {
                "بازی را ببر".into()
            } else {
                "win the game".into()
            }
        }
        "action_restart" => {
            if fa {
                "مرحله را از نو شروع کن".into()
            } else {
                "restart the level".into()
            }
        }
        "value_number" => {
            if fa {
                format!("عدد {}", num(n.amount))
            } else {
                format!("number {}", num(n.amount))
            }
        }
        "value_bool" => {
            if fa {
                format!("مقدار {}", if n.flag { "بله" } else { "خیر" })
            } else {
                format!("value {}", if n.flag { "true" } else { "false" })
            }
        }
        "value_text" => {
            if fa {
                format!("متن {}", n.text)
            } else {
                format!("text {}", n.text)
            }
        }
        other => node_name(other, fa),
    }
}

fn chain_from(
    graph: &BehaviorGraph,
    node_id: &str,
    from_pin: &str,
    fa: bool,
    visited: &mut BTreeSet<String>,
) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = node_id.to_string();
    let mut pin = from_pin.to_string();
    loop {
        let Some(node) = graph.nodes.iter().find(|n| n.id == cur) else {
            break;
        };
        let guard = format!("{cur}:{pin}");
        if !visited.insert(guard) {
            break;
        }
        match node.kind.as_str() {
            "condition_compare" | "condition_chance" => {
                let cond = describe_node(graph, node, fa);
                let true_next = graph
                    .edges
                    .iter()
                    .find(|e| e.from == cur && e.from_pin == "true")
                    .map(|e| e.to.clone());
                let false_next = graph
                    .edges
                    .iter()
                    .find(|e| e.from == cur && e.from_pin == "false")
                    .map(|e| e.to.clone());
                let true_chain = true_next
                    .map(|nid| chain_from(graph, &nid, "exec", fa, visited))
                    .unwrap_or_default();
                if !true_chain.is_empty() {
                    if fa {
                        parts.push(format!("{cond} آنگاه {}", join_fa(&true_chain)));
                    } else {
                        parts.push(format!("{cond} then {}", join_en(&true_chain)));
                    }
                } else {
                    parts.push(cond);
                }
                if let Some(fid) = false_next {
                    let false_chain = chain_from(graph, &fid, "exec", fa, visited);
                    if !false_chain.is_empty() {
                        if fa {
                            parts.push(format!("در غیر این صورت {}", join_fa(&false_chain)));
                        } else {
                            parts.push(format!("otherwise {}", join_en(&false_chain)));
                        }
                    }
                }
                break;
            }
            "value_number" | "value_bool" | "value_text" => break,
            _ => {
                if node.kind.starts_with("event_") {
                    if fa {
                        parts.push(describe_node(graph, node, true));
                    } else {
                        parts.push(describe_node(graph, node, false));
                    }
                } else {
                    parts.push(describe_node(graph, node, fa));
                }
            }
        }
        let Some(e) = graph.edges.iter().find(|e| {
            e.from == cur && e.from_pin == pin && {
                let target_pin = pins_for(
                    graph
                        .nodes
                        .iter()
                        .find(|n| n.id == e.to)
                        .map(|n| n.kind.as_str())
                        .unwrap_or(""),
                )
                .into_iter()
                .find(|p| p.id == e.to_pin);
                target_pin.map(|p| p.kind == "exec").unwrap_or(false)
            }
        }) else {
            break;
        };
        cur = e.to.clone();
        pin = "exec".into();
    }
    parts
}

fn join_fa(parts: &[String]) -> String {
    if parts.len() <= 1 {
        return parts.join("");
    }
    let (last, rest) = parts.split_last().unwrap();
    format!("{} و {}", rest.join("، "), last)
}

fn join_en(parts: &[String]) -> String {
    if parts.len() <= 1 {
        return parts.join("");
    }
    let (last, rest) = parts.split_last().unwrap();
    format!("{} and {}", rest.join(", "), last)
}

/// Plain-language sentence view in the requested locale. Deterministic order
/// (nodes sorted by y then x then id) so fa/en and Godot/UI agree.
pub fn graph_sentences(graph: &BehaviorGraph, fa: bool) -> Vec<String> {
    let mut events: Vec<&GraphNode> = graph
        .nodes
        .iter()
        .filter(|n| n.kind.starts_with("event_"))
        .collect();
    events.sort_by(|a, b| {
        a.y.partial_cmp(&b.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
            .then(a.id.cmp(&b.id))
    });
    let mut out = Vec::new();
    for ev in events {
        let mut visited = BTreeSet::new();
        let parts = chain_from(graph, &ev.id, "exec", fa, &mut visited);
        if parts.is_empty() {
            continue;
        }
        let sentence = if fa {
            format!("{}.", join_fa(&parts))
        } else {
            format!("{}.", join_en(&parts))
        };
        out.push(sentence);
    }
    out
}

/// Effective per-frame node budget by graphics preset (weak/balanced/ultra),
/// linked to the stage 37 profiler budget philosophy.
pub fn graph_frame_budget(preset: &str) -> usize {
    match preset {
        "weak" => 24,
        "ultra" => 128,
        _ => 64,
    }
}

/// Rough per-frame node estimate for a graph (tick event descendants plus
/// timer handlers).
pub fn estimate_per_frame_nodes(graph: &BehaviorGraph) -> usize {
    let mut count = 0usize;
    for ev in graph
        .nodes
        .iter()
        .filter(|n| n.kind == "event_tick" || n.kind == "event_timer")
    {
        let mut seen = BTreeSet::new();
        let mut stack = vec![ev.id.as_str()];
        while let Some(cur) = stack.pop() {
            if !seen.insert(cur) {
                continue;
            }
            count += 1;
            for e in &graph.edges {
                if e.from == cur {
                    if let Some(n) = graph.nodes.iter().find(|n| n.id == e.to) {
                        if !n.kind.starts_with("value_") {
                            stack.push(n.id.as_str());
                        }
                    }
                }
            }
        }
    }
    count
}

pub fn graph_report(project: &Project) -> Value {
    let config = &project.graph;
    let issues = validate_graph_config(config);
    let budget = graph_frame_budget(crate::graphics::preset_key(project.settings.preset));
    let active = config.active();
    let mut sentences_fa = Vec::new();
    let mut sentences_en = Vec::new();
    let mut estimate = 0usize;
    if let Some(g) = active {
        sentences_fa = graph_sentences(g, true);
        sentences_en = graph_sentences(g, false);
        estimate = estimate_per_frame_nodes(g);
    }
    json!({
        "schemaVersion": GRAPH_SCHEMA_VERSION,
        "active": config.is_active(),
        "activeGraphId": active.map(|g| g.id.clone()).unwrap_or_default(),
        "layoutRtl": config.layout_rtl,
        "graphs": config.graphs,
        "issues": issues,
        "sentencesFa": sentences_fa,
        "sentencesEn": sentences_en,
        "budget": {
            "preset": project.settings.preset,
            "maxNodesPerFrame": budget,
            "estimatedNodesPerFrame": estimate,
            "withinBudget": estimate <= budget,
            "profilerLink": "Stage 37 profiler reports live frame time and entity/draw budgets; graph firing is capped at this per-frame node budget.",
            "warningFa": if estimate > budget { format!("گراف در هر فریم حدود {estimate} گره اجرا می‌کنه که از سقف پریست ({budget}) بیشتره؛ گراف‌های هر فریمی رو سبک‌تر کن.") } else { String::new() },
            "warningEn": if estimate > budget { format!("The graph runs about {estimate} nodes per frame, above the {budget}-node preset budget; simplify per-frame graphs.") } else { String::new() },
        },
        "catalogue": node_catalog(),
        "templates": graph_templates(),
        "templatesMeta": graph_templates().iter().map(|g| json!({
            "id": g.id, "nameFa": g.name_fa, "nameEn": g.name_en,
            "descriptionFa": g.description_fa, "descriptionEn": g.description_en,
            "nodes": g.nodes.len(), "edges": g.edges.len(),
        })).collect::<Vec<_>>(),
        "pinKinds": GRAPH_PIN_KINDS,
        "compareOps": GRAPH_COMPARE_OPS,
        "setOps": GRAPH_SET_OPS,
        "variableKinds": GRAPH_VAR_KINDS,
        "keyNames": GRAPH_KEY_NAMES,
        "soundHooks": crate::audio::SFX_HOOKS,
        "limits": {
            "maxGraphs": GRAPH_MAX_GRAPHS,
            "maxNodes": GRAPH_MAX_NODES,
            "maxEdges": GRAPH_MAX_EDGES,
            "maxVariables": GRAPH_MAX_VARIABLES,
            "maxTimers": GRAPH_MAX_TIMERS,
        },
    })
}

/// Builds a replacement config with `graph` inserted/updated and active.
pub fn upsert_graph(mut config: GraphConfig, graph: BehaviorGraph) -> GraphConfig {
    config.graphs.retain(|g| g.id != graph.id);
    config.active_graph_id = graph.id.clone();
    config.graphs.push(graph);
    config
}

pub fn default_initial_value(kind: &str) -> Value {
    default_value_for_kind(kind)
}
