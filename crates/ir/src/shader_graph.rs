#![allow(
    clippy::needless_borrow,
    clippy::too_many_arguments,
    clippy::manual_contains
)]
//! Stage 44 material/shader graph: typed node graph compiled from one IR to a
//! Godot spatial shader and Three.js preview parameters, with preset library,
//! sentence summary, cost meter and Compatibility fallbacks.

use crate::types::{Preset, Project};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const SHADER_SCHEMA_VERSION: u32 = 1;
pub const SHADER_MAX_NODES: usize = 32;
pub const SHADER_MAX_EDGES: usize = 64;
pub const SHADER_NODE_KINDS: [&str; 12] = [
    "output",
    "color",
    "value",
    "texture",
    "normal",
    "roughness",
    "metalness",
    "emission",
    "fresnel",
    "noise",
    "time",
    "refraction",
];
pub const SHADER_PRESET_IDS: [&str; 6] = ["metal", "glass", "lava", "hologram", "toon", "waterish"];
pub const SHADER_PIN_TYPES: [&str; 3] = ["color", "float", "texture"];

fn default_shader_schema() -> u32 {
    SHADER_SCHEMA_VERSION
}
fn default_color() -> String {
    "#ffffff".into()
}
fn default_one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShaderNode {
    pub id: String,
    pub kind: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default = "default_one")]
    pub strength: f64,
    #[serde(default)]
    pub scale: f64,
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub asset_id: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShaderEdge {
    pub id: String,
    pub from: String,
    pub from_pin: String,
    pub to: String,
    pub to_pin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialGraph {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_fa: String,
    #[serde(default)]
    pub description_en: String,
    /// Optional preset id (metal, glass, lava, hologram, toon, waterish).
    #[serde(default)]
    pub preset_id: String,
    #[serde(default)]
    pub nodes: Vec<ShaderNode>,
    #[serde(default)]
    pub edges: Vec<ShaderEdge>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialAssignment {
    pub node_id: String,
    pub graph_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialGraphConfig {
    #[serde(default = "default_shader_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub graphs: Vec<MaterialGraph>,
    #[serde(default)]
    pub active_graph_id: String,
    #[serde(default)]
    pub assignments: Vec<MaterialAssignment>,
}

impl Default for MaterialGraphConfig {
    fn default() -> Self {
        Self {
            schema_version: SHADER_SCHEMA_VERSION,
            graphs: Vec::new(),
            active_graph_id: String::new(),
            assignments: Vec::new(),
        }
    }
}

impl MaterialGraphConfig {
    pub fn is_default(&self) -> bool {
        self.schema_version == SHADER_SCHEMA_VERSION
            && self.graphs.is_empty()
            && self.active_graph_id.is_empty()
            && self.assignments.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.graphs.is_empty()
    }
    pub fn graph(&self, id: &str) -> Option<&MaterialGraph> {
        self.graphs.iter().find(|g| g.id == id)
    }
    pub fn active(&self) -> Option<&MaterialGraph> {
        self.graph(&self.active_graph_id)
            .or_else(|| self.graphs.first())
    }
    pub fn graph_for_node(&self, node_id: &str) -> Option<&MaterialGraph> {
        let a = self.assignments.iter().find(|a| a.node_id == node_id)?;
        self.graph(&a.graph_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShaderPinSpec {
    pub id: String,
    pub kind: String,
    /// in | out
    pub direction: String,
}

fn pin(id: &str, kind: &str, dir: &str) -> ShaderPinSpec {
    ShaderPinSpec {
        id: id.into(),
        kind: kind.into(),
        direction: dir.into(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShaderNodeSpec {
    pub kind: String,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
    pub pins: Vec<ShaderPinSpec>,
}

fn spec(
    kind: &str,
    fa: &str,
    en: &str,
    dfa: &str,
    den: &str,
    pins: Vec<ShaderPinSpec>,
) -> ShaderNodeSpec {
    ShaderNodeSpec {
        kind: kind.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        description_fa: dfa.into(),
        description_en: den.into(),
        pins,
    }
}

pub fn shader_node_catalog() -> Vec<ShaderNodeSpec> {
    vec![
        spec(
            "output",
            "سطح نهایی",
            "Surface output",
            "خروجی نهایی متریال؛ همهٔ ویژگی‌ها اینجا وصل می‌شن.",
            "Final material surface; all properties connect here.",
            vec![
                pin("baseColor", "color", "in"),
                pin("roughness", "float", "in"),
                pin("metallic", "float", "in"),
                pin("emission", "color", "in"),
                pin("emissionStrength", "float", "in"),
                pin("fresnel", "float", "in"),
                pin("noise", "float", "in"),
                pin("time", "float", "in"),
                pin("normal", "texture", "in"),
                pin("refraction", "float", "in"),
            ],
        ),
        spec(
            "color",
            "رنگ",
            "Color",
            "رنگ پایه را تعیین می‌کند.",
            "Sets the base colour.",
            vec![pin("color", "color", "out")],
        ),
        spec(
            "value",
            "عدد",
            "Number",
            "یک عدد ثابت برای زبری، فلزیت یا شدت.",
            "A constant number for roughness, metalness or strength.",
            vec![pin("value", "float", "out")],
        ),
        spec(
            "texture",
            "بافت",
            "Texture",
            "بافت دارایی‌ها را روی رنگ می‌گذارد (sRGB).",
            "Samples a project texture asset as colour (sRGB).",
            vec![pin("color", "color", "out")],
        ),
        spec(
            "normal",
            "نقشهٔ نرمال",
            "Normal map",
            "بافت نرمال خطی را وصل می‌کند.",
            "Connects a linear normal texture asset.",
            vec![pin("normal", "texture", "out")],
        ),
        spec(
            "roughness",
            "زبری",
            "Roughness",
            "میزان زبری سطح.",
            "Surface roughness.",
            vec![pin("roughness", "float", "out")],
        ),
        spec(
            "metalness",
            "فلزیت",
            "Metalness",
            "میزان فلزی بودن سطح.",
            "Surface metalness.",
            vec![pin("metallic", "float", "out")],
        ),
        spec(
            "emission",
            "تابش",
            "Emission",
            "رنگ و شدت نور تابشی.",
            "Emission colour and strength.",
            vec![
                pin("emission", "color", "out"),
                pin("strength", "float", "out"),
            ],
        ),
        spec(
            "fresnel",
            "فرنل",
            "Fresnel",
            "درخشش لبه‌ها وقتی از روبه‌رو نگاه کنی.",
            "Rim glow at grazing angles.",
            vec![pin("fresnel", "float", "out")],
        ),
        spec(
            "noise",
            "نویز",
            "Noise",
            "نویز رویایی روی سطح با مقیاس و سرعت.",
            "Procedural noise over the surface with scale and speed.",
            vec![pin("noise", "float", "out")],
        ),
        spec(
            "time",
            "زمان",
            "Time",
            "حرکت زمانی برای نویز و بافت.",
            "Time animation for noise and textures.",
            vec![pin("time", "float", "out")],
        ),
        spec(
            "refraction",
            "شکست",
            "Refraction",
            "اثر شیشه‌ای؛ در Compatibility با شفافیت جایگزین می‌شه.",
            "Glass refraction; falls back to alpha on Compatibility.",
            vec![pin("refraction", "float", "out")],
        ),
    ]
}

pub fn shader_pins(kind: &str) -> Vec<ShaderPinSpec> {
    shader_node_catalog()
        .into_iter()
        .find(|s| s.kind == kind)
        .map(|s| s.pins)
        .unwrap_or_default()
}

pub fn shader_node_name(kind: &str, fa: bool) -> String {
    shader_node_catalog()
        .into_iter()
        .find(|s| s.kind == kind)
        .map(|s| if fa { s.name_fa } else { s.name_en })
        .unwrap_or_else(|| kind.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShaderIssue {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub hint_fa: String,
    pub hint_en: String,
    #[serde(default)]
    pub severity: String,
    #[serde(default)]
    pub graph_id: String,
    #[serde(default)]
    pub node_id: String,
}

impl ShaderIssue {
    fn err(
        code: &str,
        graph: &str,
        node: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
        hfa: impl Into<String>,
        hen: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            hint_fa: hfa.into(),
            hint_en: hen.into(),
            severity: "error".into(),
            graph_id: graph.into(),
            node_id: node.into(),
        }
    }
    fn warn(
        code: &str,
        graph: &str,
        node: &str,
        fa: impl Into<String>,
        en: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            hint_fa: "متریال رو ساده‌تر کن یا بودجهٔ پریست قوی‌تر انتخاب کن.".into(),
            hint_en: "Simplify the material or pick a stronger preset budget.".into(),
            severity: "warning".into(),
            graph_id: graph.into(),
            node_id: node.into(),
        }
    }
}

fn valid_hex(hex: &str) -> bool {
    hex.len() == 7 && hex.starts_with('#') && hex.chars().skip(1).all(|c| c.is_ascii_hexdigit())
}

pub fn shader_edge_compatible(
    graph: &MaterialGraph,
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
            "گرهٔ مبدأ یا مقصد اتصال در گراف متریال نیست.".into(),
            "The source or target node of the connection is not in the material graph.".into(),
        ));
    };
    if from == to {
        return Err((
            "یک گره نمی‌تونه به خودش وصل بشه.".into(),
            "A node cannot connect to itself.".into(),
        ));
    }
    let fp = shader_pins(&fnode.kind)
        .into_iter()
        .find(|p| p.id == from_pin && p.direction == "out");
    let tp = shader_pins(&tnode.kind)
        .into_iter()
        .find(|p| p.id == to_pin && p.direction == "in");
    let (Some(fp), Some(tp)) = (fp, tp) else {
        return Err((
            "پین خروجی یا ورودی روی این گره نیست.".into(),
            "The output or input pin does not exist on this node.".into(),
        ));
    };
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

fn check_acyclic(graph: &MaterialGraph, issues: &mut Vec<ShaderIssue>) {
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
        if let Some(nx) = adj.get(n) {
            for x in nx {
                if !dfs(x, adj, state) {
                    return false;
                }
            }
        }
        state.insert(n, 2);
        true
    }
    for e in &graph.edges {
        if !dfs(e.from.as_str(), &adj, &mut state) {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_CYCLE",
                &graph.id,
                "",
                "گراف متریال حلقه داره؛ مسیر باید به سطح نهایی برسه.",
                "The material graph has a cycle; flow must move toward the output.",
                "اتصال‌ها رو به سمت «سطح نهایی» مرتب کن.",
                "Order connections toward Surface output.",
            ));
            break;
        }
    }
}

pub fn validate_graph(graph: &MaterialGraph, project: Option<&Project>) -> Vec<ShaderIssue> {
    let mut issues = Vec::new();
    if graph.id.trim().is_empty()
        || !graph
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_ID",
            &graph.id,
            "",
            "شناسهٔ متریال باید حروف کوچک انگلیسی، عدد، خط تیره یا زیرخط باشه.",
            "A material id must use lowercase letters, digits, dashes or underscores.",
            "مثل `lava-glow` یک شناسه انتخاب کن.",
            "Pick an id like `lava-glow`.",
        ));
    }
    if graph.name_fa.trim().is_empty() || graph.name_en.trim().is_empty() {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_NAME",
            &graph.id,
            "",
            "نام فارسی و انگلیسی متریال لازمه.",
            "Both Persian and English material names are required.",
            "نام هر دو زبان رو پر کن.",
            "Fill both language names.",
        ));
    }
    if !graph.preset_id.is_empty() && !SHADER_PRESET_IDS.contains(&graph.preset_id.as_str()) {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_PRESET",
            &graph.id,
            "",
            format!("پریست متریال «{}» شناخته نشده.", graph.preset_id),
            format!("Material preset \"{}\" is not recognised.", graph.preset_id),
            "از پریست‌های metal، glass، lava، hologram، toon یا waterish استفاده کن.",
            "Use metal, glass, lava, hologram, toon or waterish.",
        ));
    }
    if graph.nodes.len() > SHADER_MAX_NODES {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_TOO_MANY_NODES",
            &graph.id,
            "",
            format!("حداکثر {SHADER_MAX_NODES} گره در گراف متریال مجازه."),
            format!("At most {SHADER_MAX_NODES} material nodes are allowed."),
            "گره‌های اضافی رو حذف کن.",
            "Remove extra nodes.",
        ));
    }
    if graph.edges.len() > SHADER_MAX_EDGES {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_TOO_MANY_EDGES",
            &graph.id,
            "",
            format!("حداکثر {SHADER_MAX_EDGES} اتصال مجازه."),
            format!("At most {SHADER_MAX_EDGES} connections are allowed."),
            "اتصال‌های اضافی رو حذف کن.",
            "Remove extra connections.",
        ));
    }
    if graph.nodes.is_empty() {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_EMPTY",
            &graph.id,
            "",
            "گراف متریال گره‌ای نداره.",
            "The material graph has no nodes.",
            "از یک پریست شروع کن یا گره «سطح نهایی» اضافه کن.",
            "Start from a preset or add a Surface output node.",
        ));
    }
    let output_count = graph.nodes.iter().filter(|n| n.kind == "output").count();
    if output_count != 1 {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_OUTPUT",
            &graph.id,
            "",
            "گراف متریال باید دقیقاً یک گره «سطح نهایی» داشته باشه.",
            "The material graph must have exactly one Surface output node.",
            "فقط یک «سطح نهایی» نگه دار.",
            "Keep exactly one Surface output node.",
        ));
    }
    let mut ids = BTreeSet::new();
    for n in &graph.nodes {
        if n.id.trim().is_empty() || !ids.insert(n.id.clone()) {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_DUPLICATE_NODE",
                &graph.id,
                &n.id,
                "شناسهٔ گره در گراف متریال یکتا نیست.",
                "A node id in the material graph is not unique.",
                "یک شناسهٔ تازه برای گره انتخاب کن.",
                "Pick a fresh node id.",
            ));
        }
        if !SHADER_NODE_KINDS.contains(&n.kind.as_str()) {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_NODE_KIND",
                &graph.id,
                &n.id,
                format!("نوع گرهٔ متریال «{}» شناخته نشده.", n.kind),
                format!("Unknown material node kind \"{}\".", n.kind),
                "از فهرست گره‌های متریال یک نوع انتخاب کن.",
                "Pick a node kind from the material palette.",
            ));
            continue;
        }
        if !valid_hex(&n.color) && !n.color.is_empty() {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_COLOR",
                &graph.id,
                &n.id,
                format!("رنگ «{}» در گره «{}» معتبر نیست.", n.color, n.id),
                format!(
                    "Colour \"{}\" on node \"{}\" is not a valid #rrggbb hex.",
                    n.color, n.id
                ),
                "رنگ رو به شکل #ff7a18 بنویس.",
                "Write the colour as #ff7a18.",
            ));
        }
        if !n.value.is_finite()
            || n.value.abs() > 1000.0
            || !n.strength.is_finite()
            || n.strength.abs() > 1000.0
        {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_VALUE",
                &graph.id,
                &n.id,
                "عدد گره متریال معتبر نیست.",
                "A material node number is not valid.",
                "عددها رو بین ۱۰۰۰- تا ۱۰۰۰ بذار.",
                "Keep numbers between -1000 and 1000.",
            ));
        }
        if (n.kind == "texture" || n.kind == "normal") && n.asset_id.trim().is_empty() {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_TEXTURE",
                &graph.id,
                &n.id,
                "گره بافت به یک دارایی بافت از کتابخانه نیاز داره.",
                "A texture node needs a texture asset from the project library.",
                "در پنل دارایی‌ها یک بافت CC0 نصب کن و شناسه‌اش رو اینجا بذار.",
                "Install a CC0 texture in the Assets panel and paste its id here.",
            ));
        }
        if (n.kind == "texture" || n.kind == "normal") && !n.asset_id.trim().is_empty() {
            if let Some(p) = project {
                let found = p.assets.iter().find(|a| a.id == n.asset_id);
                if found.is_none() {
                    issues.push(ShaderIssue::err(
                        "MATERIAL_GRAPH_TEXTURE_MISSING",
                        &graph.id,
                        &n.id,
                        format!("دارایی «{}» در کتابخانهٔ پروژه نیست.", n.asset_id),
                        format!("Asset \"{}\" is not in the project library.", n.asset_id),
                        "شناسهٔ بافت نصب‌شده رو از پنل دارایی‌ها بردار.",
                        "Copy the id of an installed texture from the Assets panel.",
                    ));
                }
            }
        }
    }
    let mut pairs = BTreeSet::new();
    let mut incoming = BTreeSet::new();
    for e in &graph.edges {
        if !pairs.insert((
            e.from.clone(),
            e.from_pin.clone(),
            e.to.clone(),
            e.to_pin.clone(),
        )) {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_DUPLICATE_EDGE",
                &graph.id,
                "",
                "این اتصال متریال دو بار ثبت شده.",
                "This material connection is listed twice.",
                "اتصال تکراری رو حذف کن.",
                "Remove the duplicate connection.",
            ));
        }
        match shader_edge_compatible(graph, &e.from, &e.from_pin, &e.to, &e.to_pin) {
            Err((fa, en)) => issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_BAD_EDGE",
                &graph.id,
                &e.to,
                &fa,
                &en,
                "پین خروجی هم‌نوع رو به پین ورودی هم‌نوع وصل کن.",
                "Connect an output pin to an input pin of the same type.",
            )),
            Ok(()) => {
                if !incoming.insert((e.to.clone(), e.to_pin.clone())) {
                    issues.push(ShaderIssue::err(
                        "MATERIAL_GRAPH_MULTI_INPUT",
                        &graph.id,
                        &e.to,
                        "ورودی یک پین فقط یک اتصال می‌گیره.",
                        "An input pin accepts only one connection.",
                        "یکی از اتصال‌های ورودی این پین رو حذف کن.",
                        "Remove one of the connections into this input pin.",
                    ));
                }
            }
        }
    }
    check_acyclic(graph, &mut issues);
    // Unused node warnings (not wired into output).
    if let Some(out) = graph.nodes.iter().find(|n| n.kind == "output") {
        let mut connected: BTreeSet<&str> = BTreeSet::new();
        let mut stack = vec![out.id.as_str()];
        while let Some(cur) = stack.pop() {
            if !connected.insert(cur) {
                continue;
            }
            for e in &graph.edges {
                if e.to == cur {
                    stack.push(e.from.as_str());
                }
            }
        }
        for n in &graph.nodes {
            if n.kind != "output" && !connected.contains(n.id.as_str()) {
                issues.push(ShaderIssue::warn(
                    "MATERIAL_GRAPH_UNUSED_NODE",
                    &graph.id,
                    &n.id,
                    format!(
                        "گرهٔ «{}» به «سطح نهایی» وصل نیست.",
                        shader_node_name(&n.kind, true)
                    ),
                    format!(
                        "Node \"{}\" is not connected to Surface output.",
                        shader_node_name(&n.kind, false)
                    ),
                ));
            }
        }
    }
    issues
}

pub fn validate_config(project: &Project) -> Vec<ShaderIssue> {
    let cfg = &project.material_graph;
    let mut issues = Vec::new();
    if cfg.schema_version != SHADER_SCHEMA_VERSION {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_SCHEMA",
            "",
            "",
            "نسخهٔ گراف متریال با این برنامه هم‌خوانی نداره.",
            "This material graph schema is not supported by this app version.",
            "برنامه رو به‌روز کن.",
            "Update the app.",
        ));
    }
    let mut ids = BTreeSet::new();
    for g in &cfg.graphs {
        if !ids.insert(g.id.clone()) {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_DUPLICATE_ID",
                &g.id,
                "",
                "شناسهٔ گراف متریال تکراریه.",
                "A material graph id is duplicated.",
                "شناسهٔ گراف رو یکتا کن.",
                "Make the graph id unique.",
            ));
        }
        issues.extend(validate_graph(g, Some(project)));
    }
    if cfg.is_active() && !cfg.graphs.iter().any(|g| g.id == cfg.active_graph_id) {
        issues.push(ShaderIssue::err(
            "MATERIAL_GRAPH_ACTIVE",
            "",
            "",
            "گراف متریال فعال در فهرست گراف‌ها نیست.",
            "The active material graph is not in the graph list.",
            "یک گراف فعال انتخاب کن.",
            "Pick an active graph.",
        ));
    }
    let mut assigned_nodes = BTreeSet::new();
    for a in &cfg.assignments {
        if cfg.graph(&a.graph_id).is_none() {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_ASSIGNMENT",
                &a.graph_id,
                "",
                format!("گراف متریال «{}» برای اختصاص پیدا نشد.", a.graph_id),
                format!("Assigned material graph \"{}\" does not exist.", a.graph_id),
                "گراف متریال رو دوباره انتخاب کن.",
                "Pick an existing material graph.",
            ));
        }
        if !assigned_nodes.insert(a.node_id.clone()) {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_ASSIGNMENT_DUP",
                &a.graph_id,
                "",
                "یک جسم دو متریال گرافی هم‌زمان نداره.",
                "A node cannot have two material graphs at once.",
                "برای جسم یک گراف انتخاب کن.",
                "Pick one graph for the node.",
            ));
        }
        let node_exists = project
            .scenes
            .iter()
            .any(|s| s.nodes.iter().any(|n| n.id == a.node_id));
        if !node_exists {
            issues.push(ShaderIssue::err(
                "MATERIAL_GRAPH_ASSIGNMENT_NODE",
                &a.graph_id,
                "",
                format!("جسم «{}» برای اختصاص متریال پیدا نشد.", a.node_id),
                format!(
                    "Node \"{}\" for the material assignment was not found.",
                    a.node_id
                ),
                "یک جسم موجود از صحنه انتخاب کن.",
                "Pick an existing scene node.",
            ));
        }
    }
    issues
}

pub fn shader_errors(project: &Project) -> Vec<ShaderIssue> {
    validate_config(project)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

fn preset_graph(
    id: &str,
    fa: &str,
    en: &str,
    dfa: &str,
    den: &str,
    nodes: Vec<ShaderNode>,
    edges: Vec<ShaderEdge>,
) -> MaterialGraph {
    MaterialGraph {
        id: id.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        description_fa: dfa.into(),
        description_en: den.into(),
        preset_id: id.into(),
        nodes,
        edges,
    }
}
fn n(
    id: &str,
    kind: &str,
    color: &str,
    value: f64,
    strength: f64,
    scale: f64,
    speed: f64,
    x: f64,
    y: f64,
) -> ShaderNode {
    ShaderNode {
        id: id.into(),
        kind: kind.into(),
        color: color.into(),
        value,
        strength,
        scale,
        speed,
        asset_id: String::new(),
        x,
        y,
    }
}
fn e(id: &str, from: &str, fp: &str, to: &str, tp: &str) -> ShaderEdge {
    ShaderEdge {
        id: id.into(),
        from: from.into(),
        from_pin: fp.into(),
        to: to.into(),
        to_pin: tp.into(),
    }
}

pub fn material_graph_templates() -> Vec<MaterialGraph> {
    vec![
        preset_graph(
            "metal",
            "فلز",
            "Metal",
            "فلز صیقلی با بازتاب بالا.",
            "Polished metal with high reflection.",
            vec![
                n("out", "output", "#ffffff", 0.0, 0.0, 0.0, 0.0, 420.0, 60.0),
                n("c", "color", "#c9d1d9", 0.0, 0.0, 0.0, 0.0, 40.0, 20.0),
                n(
                    "r",
                    "roughness",
                    "#ffffff",
                    0.22,
                    0.0,
                    0.0,
                    0.0,
                    40.0,
                    100.0,
                ),
                n("m", "metalness", "#ffffff", 1.0, 0.0, 0.0, 0.0, 40.0, 180.0),
            ],
            vec![
                e("e1", "c", "color", "out", "baseColor"),
                e("e2", "r", "roughness", "out", "roughness"),
                e("e3", "m", "metallic", "out", "metallic"),
            ],
        ),
        preset_graph(
            "glass",
            "شیشه",
            "Glass",
            "شیشهٔ شفاف با فرنل و شکست؛ در Compatibility شفاف ساده می‌شه.",
            "Clear glass with fresnel and refraction; falls back to alpha on Compatibility.",
            vec![
                n("out", "output", "#ffffff", 0.0, 0.0, 0.0, 0.0, 420.0, 60.0),
                n("c", "color", "#cfe8ff", 0.0, 0.0, 0.0, 0.0, 40.0, 20.0),
                n("r", "roughness", "#ffffff", 0.05, 0.0, 0.0, 0.0, 40.0, 95.0),
                n("f", "fresnel", "#ffffff", 0.0, 0.35, 0.0, 0.0, 40.0, 170.0),
                n(
                    "ref",
                    "refraction",
                    "#ffffff",
                    0.0,
                    0.6,
                    0.0,
                    0.0,
                    40.0,
                    245.0,
                ),
            ],
            vec![
                e("e1", "c", "color", "out", "baseColor"),
                e("e2", "r", "roughness", "out", "roughness"),
                e("e3", "f", "fresnel", "out", "fresnel"),
                e("e4", "ref", "refraction", "out", "refraction"),
            ],
        ),
        preset_graph(
            "lava",
            "گدازه",
            "Lava",
            "سطح گدازه‌ای با تابش نارنجی و نویز متحرک.",
            "Glowing lava with orange emission and moving noise.",
            vec![
                n("out", "output", "#ffffff", 0.0, 0.0, 0.0, 0.0, 420.0, 60.0),
                n("c", "color", "#ff5a1f", 0.0, 0.0, 0.0, 0.0, 40.0, 20.0),
                n("r", "roughness", "#ffffff", 0.65, 0.0, 0.0, 0.0, 40.0, 95.0),
                n("em", "emission", "#ff7a18", 0.0, 3.0, 0.0, 0.0, 40.0, 165.0),
                n("nz", "noise", "#ffffff", 0.0, 0.45, 4.0, 0.0, 40.0, 255.0),
                n("tm", "time", "#ffffff", 0.0, 0.0, 0.0, 0.8, 40.0, 325.0),
            ],
            vec![
                e("e1", "c", "color", "out", "baseColor"),
                e("e2", "r", "roughness", "out", "roughness"),
                e("e3", "em", "emission", "out", "emission"),
                e("e4", "em", "strength", "out", "emissionStrength"),
                e("e5", "nz", "noise", "out", "noise"),
                e("e6", "tm", "time", "out", "time"),
            ],
        ),
        preset_graph(
            "hologram",
            "هولوگرام",
            "Hologram",
            "سطح نورانی فیروزه‌ای با فرنل و نویز تند.",
            "Cyan glowing hologram with fresnel and fast noise.",
            vec![
                n("out", "output", "#ffffff", 0.0, 0.0, 0.0, 0.0, 420.0, 60.0),
                n("c", "color", "#33ffe0", 0.0, 0.0, 0.0, 0.0, 40.0, 20.0),
                n("r", "roughness", "#ffffff", 0.4, 0.0, 0.0, 0.0, 40.0, 95.0),
                n("em", "emission", "#4dfff0", 0.0, 1.8, 0.0, 0.0, 40.0, 165.0),
                n("f", "fresnel", "#ffffff", 0.0, 0.6, 0.0, 0.0, 40.0, 245.0),
                n("nz", "noise", "#ffffff", 0.0, 0.35, 8.0, 0.0, 40.0, 320.0),
                n("tm", "time", "#ffffff", 0.0, 0.0, 0.0, 1.5, 40.0, 390.0),
            ],
            vec![
                e("e1", "c", "color", "out", "baseColor"),
                e("e2", "r", "roughness", "out", "roughness"),
                e("e3", "em", "emission", "out", "emission"),
                e("e4", "em", "strength", "out", "emissionStrength"),
                e("e5", "f", "fresnel", "out", "fresnel"),
                e("e6", "nz", "noise", "out", "noise"),
                e("e7", "tm", "time", "out", "time"),
            ],
        ),
        preset_graph(
            "toon",
            "کارتونی",
            "Toon",
            "رنگ تخت با باندهای سایهٔ نرم.",
            "Flat cartoon colour with soft shade bands.",
            vec![
                n("out", "output", "#ffffff", 0.0, 0.0, 0.0, 0.0, 420.0, 60.0),
                n("c", "color", "#ff7a59", 0.0, 0.0, 0.0, 0.0, 40.0, 20.0),
                n("r", "roughness", "#ffffff", 0.9, 0.0, 0.0, 0.0, 40.0, 95.0),
            ],
            vec![
                e("e1", "c", "color", "out", "baseColor"),
                e("e2", "r", "roughness", "out", "roughness"),
            ],
        ),
        preset_graph(
            "waterish",
            "آب‌نما",
            "Water-ish",
            "سطح آبی براق با نویز آرام و لبه‌های روشن.",
            "Glossy blue surface with calm noise and bright rim.",
            vec![
                n("out", "output", "#ffffff", 0.0, 0.0, 0.0, 0.0, 420.0, 60.0),
                n("c", "color", "#2aa8d8", 0.0, 0.0, 0.0, 0.0, 40.0, 20.0),
                n("r", "roughness", "#ffffff", 0.12, 0.0, 0.0, 0.0, 40.0, 95.0),
                n("m", "metalness", "#ffffff", 0.1, 0.0, 0.0, 0.0, 40.0, 165.0),
                n("f", "fresnel", "#ffffff", 0.0, 0.3, 0.0, 0.0, 40.0, 240.0),
                n("nz", "noise", "#ffffff", 0.0, 0.25, 5.0, 0.0, 40.0, 315.0),
                n("tm", "time", "#ffffff", 0.0, 0.0, 0.0, 0.6, 40.0, 390.0),
            ],
            vec![
                e("e1", "c", "color", "out", "baseColor"),
                e("e2", "r", "roughness", "out", "roughness"),
                e("e3", "m", "metallic", "out", "metallic"),
                e("e4", "f", "fresnel", "out", "fresnel"),
                e("e5", "nz", "noise", "out", "noise"),
                e("e6", "tm", "time", "out", "time"),
            ],
        ),
    ]
}

pub fn material_graph_template(id: &str) -> Option<MaterialGraph> {
    material_graph_templates().into_iter().find(|g| g.id == id)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialCost {
    pub score: u32,
    pub level: String,
    pub preset: String,
    pub budget: u32,
    pub within_budget: bool,
    pub time_animated: bool,
    pub noise_layers: u32,
    pub texture_samples: u32,
    pub needs_forward_plus: bool,
    pub compatibility_fallback: bool,
    pub warning_fa: String,
    pub warning_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CompiledMaterialGraph {
    pub graph_id: String,
    pub renderer: String,
    pub godot_shader: String,
    pub three_uniforms: Value,
    pub cost: MaterialCost,
    pub issues: Vec<ShaderIssue>,
    pub sentences_fa: Vec<String>,
    pub sentences_en: Vec<String>,
}

pub fn renderer_for_project(project: &Project) -> &'static str {
    match project.settings.preset {
        Preset::Weak => "gl_compatibility",
        Preset::Balanced => "mobile",
        Preset::Ultra => "forward_plus",
    }
}

pub fn material_cost(graph: &MaterialGraph, preset: &str, renderer: &str) -> MaterialCost {
    let kinds: Vec<&str> = graph.nodes.iter().map(|n| n.kind.as_str()).collect();
    let time_animated = kinds.iter().any(|k| *k == "time" || *k == "noise");
    let noise_layers = kinds.iter().filter(|k| **k == "noise").count() as u32;
    let texture_samples = kinds
        .iter()
        .filter(|k| **k == "texture" || **k == "normal")
        .count() as u32;
    let needs_forward_plus = kinds.iter().any(|k| *k == "refraction");
    let mut score = 1u32;
    if time_animated {
        score += 2;
    }
    for n in &graph.nodes {
        score += match n.kind.as_str() {
            "time" | "noise" => 2,
            "texture" | "normal" => 2,
            "fresnel" | "mix" => 1,
            "refraction" => 3,
            "emission" => 1,
            _ => 0,
        };
    }
    let budget = match preset {
        "weak" => 5,
        "ultra" => 14,
        _ => 9,
    };
    let compatibility_fallback = needs_forward_plus && renderer == "gl_compatibility";
    let within_budget = score <= budget;
    let level = if score <= budget * 6 / 10 {
        "low"
    } else if within_budget {
        "medium"
    } else {
        "high"
    };
    let mut warning_fa = String::new();
    let mut warning_en = String::new();
    if !within_budget {
        warning_fa = format!(
            "هزینهٔ متریال {score} از بودجهٔ پریست ({budget}) بیشتره؛ برای سیستم ضعیف نویز یا شکست رو کمتر کن."
        );
        warning_en = format!(
            "Material cost {score} is above the {preset} preset budget ({budget}); reduce noise or refraction for weak systems."
        );
    } else if compatibility_fallback {
        warning_fa =
            "این متریال شکست شیشه‌ای داره؛ در رندرر Compatibility به شفافیت ساده جایگزین می‌شه."
                .into();
        warning_en =
            "This material uses glass refraction; on the Compatibility renderer it falls back to simple transparency."
                .into();
    }
    MaterialCost {
        score,
        level: level.into(),
        preset: preset.into(),
        budget,
        within_budget,
        time_animated,
        noise_layers,
        texture_samples,
        needs_forward_plus,
        compatibility_fallback,
        warning_fa,
        warning_en,
    }
}

fn input_source<'a>(graph: &'a MaterialGraph, to: &str, to_pin: &str) -> Option<&'a ShaderNode> {
    let e = graph
        .edges
        .iter()
        .find(|e| e.to == to && e.to_pin == to_pin)?;
    graph.nodes.iter().find(|n| n.id == e.from)
}

fn hex_rgb(hex: &str) -> (f64, f64, f64) {
    if !valid_hex(hex) {
        return (1.0, 1.0, 1.0);
    }
    let parse = |s: &str| u8::from_str_radix(s, 16).unwrap_or(255) as f64 / 255.0;
    (parse(&hex[1..3]), parse(&hex[3..5]), parse(&hex[5..7]))
}

fn fmt(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{:.1}", v.round())
    } else {
        format!("{v:.4}")
    }
}

/// Plain-language fa/en summary of a material graph (like stage 42 sentences).
pub fn material_graph_sentences(graph: &MaterialGraph, fa: bool) -> Vec<String> {
    let out_id = graph
        .nodes
        .iter()
        .find(|n| n.kind == "output")
        .map(|n| n.id.clone())
        .unwrap_or_default();
    let mut color = "#ffffff".to_string();
    let mut emission = "#000000".to_string();
    let mut emission_strength = 0.0;
    let mut roughness = 0.5;
    let mut metallic = 0.0;
    let mut fresnel = 0.0;
    let mut noise = 0.0;
    let mut noise_scale = 2.0;
    let mut time_speed = 0.0;
    let mut refraction = 0.0;
    let mut texture_asset = String::new();
    let mut normal_asset = String::new();
    let mut color_from_texture = false;
    if let Some(src) = input_source(graph, &out_id, "baseColor") {
        match src.kind.as_str() {
            "texture" => {
                texture_asset = src.asset_id.clone();
                color_from_texture = true;
            }
            "color" => color = src.color.clone(),
            _ => color = src.color.clone(),
        }
    }
    if let Some(src) = input_source(graph, &out_id, "roughness") {
        roughness = match src.kind.as_str() {
            "roughness" | "value" => src.value,
            _ => src.value,
        };
    }
    if let Some(src) = input_source(graph, &out_id, "metallic") {
        metallic = src.value;
    }
    if let Some(src) = input_source(graph, &out_id, "emission") {
        emission = src.color.clone();
        if let Some(st) = input_source(graph, &out_id, "emissionStrength") {
            emission_strength = st.strength;
        } else if src.kind == "emission" {
            emission_strength = src.strength;
        }
    } else if let Some(st) = input_source(graph, &out_id, "emissionStrength") {
        emission_strength = st.strength;
    }
    if let Some(src) = input_source(graph, &out_id, "fresnel") {
        fresnel = src.strength;
    }
    if let Some(src) = input_source(graph, &out_id, "noise") {
        noise = src.strength;
        noise_scale = if src.scale > 0.0 { src.scale } else { 2.0 };
    }
    if let Some(src) = input_source(graph, &out_id, "time") {
        time_speed = src.speed;
    }
    if let Some(src) = input_source(graph, &out_id, "refraction") {
        refraction = src.strength;
    }
    if let Some(src) = input_source(graph, &out_id, "normal") {
        normal_asset = src.asset_id.clone();
    }
    if fa {
        let mut parts: Vec<String> = Vec::new();
        if color_from_texture {
            parts.push(format!("بافت رنگ {} (sRGB)", texture_asset));
        } else {
            parts.push(format!("رنگ پایه {color}"));
        }
        parts.push(format!("زبری {}", fmt(roughness)));
        parts.push(format!("فلزیت {}", fmt(metallic)));
        if emission_strength > 0.0 {
            parts.push(format!("تابش {emission} با شدت {}", fmt(emission_strength)));
        }
        if fresnel > 0.0 {
            parts.push(format!("فرنل {} روی لبه‌ها", fmt(fresnel)));
        }
        if noise > 0.5 / 1000.0 {
            parts.push(format!(
                "نویز رویایی با مقیاس {} و اثر {}",
                fmt(noise_scale),
                fmt(noise)
            ));
        }
        if time_speed.abs() > 1e-9 {
            parts.push(format!("حرکت زمانی با سرعت {}", fmt(time_speed)));
        }
        if refraction > 0.0 {
            parts.push(format!("شکست شیشه‌ای {}", fmt(refraction)));
        }
        if !normal_asset.is_empty() {
            parts.push(format!("نقشهٔ نرمال {} (خطی)", normal_asset));
        }
        if graph.preset_id == "toon" {
            parts.push("سایه‌بندی کارتونی باندی".into());
        }
        vec![format!("سطح متریال: {}.", parts.join("، "))]
    } else {
        let mut parts: Vec<String> = Vec::new();
        if color_from_texture {
            parts.push(format!("colour texture {} (sRGB)", texture_asset));
        } else {
            parts.push(format!("base colour {color}"));
        }
        parts.push(format!("roughness {}", fmt(roughness)));
        parts.push(format!("metalness {}", fmt(metallic)));
        if emission_strength > 0.0 {
            parts.push(format!(
                "emission {emission} strength {}",
                fmt(emission_strength)
            ));
        }
        if fresnel > 0.0 {
            parts.push(format!("fresnel {} on the rim", fmt(fresnel)));
        }
        if noise > 0.5 / 1000.0 {
            parts.push(format!(
                "procedural noise scale {} strength {}",
                fmt(noise_scale),
                fmt(noise)
            ));
        }
        if time_speed.abs() > 1e-9 {
            parts.push(format!("time motion speed {}", fmt(time_speed)));
        }
        if refraction > 0.0 {
            parts.push(format!("glass refraction {}", fmt(refraction)));
        }
        if !normal_asset.is_empty() {
            parts.push(format!("normal map {} (linear)", normal_asset));
        }
        if graph.preset_id == "toon" {
            parts.push("banded toon shading".into());
        }
        vec![format!("Material surface: {}.", parts.join(", "))]
    }
}

/// Compiles one material graph for a renderer preset.
pub fn compile_graph(
    graph: &MaterialGraph,
    preset: &str,
    renderer: &str,
    project: Option<&Project>,
) -> CompiledMaterialGraph {
    let issues = validate_graph(graph, project);
    let cost = material_cost(graph, preset, renderer);
    let out_id = graph
        .nodes
        .iter()
        .find(|n| n.kind == "output")
        .map(|n| n.id.clone())
        .unwrap_or_default();
    let (mut base_rgb, mut roughness, mut metallic, mut emission_rgb, mut emission_strength) =
        ((0.8, 0.8, 0.8), 0.5, 0.0, (0.0, 0.0, 0.0), 0.0);
    let mut fresnel = 0.0;
    let mut noise_strength = 0.0;
    let mut noise_scale = 2.0;
    let mut time_speed = 0.0;
    let mut refraction = 0.0;
    let mut alpha = 1.0;
    let mut texture_asset: Option<String> = None;
    let mut normal_asset: Option<String> = None;
    let mut emission_from_node = false;
    if let Some(src) = input_source(graph, &out_id, "baseColor") {
        if src.kind == "texture" {
            texture_asset = Some(src.asset_id.clone());
        } else {
            base_rgb = hex_rgb(&src.color);
        }
    }
    if let Some(src) = input_source(graph, &out_id, "roughness") {
        roughness = src.value.clamp(0.0, 1.0);
    }
    if let Some(src) = input_source(graph, &out_id, "metallic") {
        metallic = src.value.clamp(0.0, 1.0);
    }
    if let Some(src) = input_source(graph, &out_id, "emission") {
        emission_rgb = hex_rgb(&src.color);
        emission_from_node = true;
        emission_strength = src.strength;
    }
    if let Some(src) = input_source(graph, &out_id, "emissionStrength") {
        emission_strength = src.strength;
    }
    if !emission_from_node {
        // If only strength is wired without an emission colour, use base colour.
        emission_rgb = base_rgb;
    }
    if let Some(src) = input_source(graph, &out_id, "fresnel") {
        fresnel = src.strength.clamp(0.0, 4.0);
    }
    if let Some(src) = input_source(graph, &out_id, "noise") {
        noise_strength = src.strength.clamp(0.0, 2.0);
        noise_scale = if src.scale > 0.0 { src.scale } else { 2.0 };
    }
    if let Some(src) = input_source(graph, &out_id, "time") {
        time_speed = src.speed.clamp(-10.0, 10.0);
    }
    if let Some(src) = input_source(graph, &out_id, "refraction") {
        refraction = src.strength.clamp(0.0, 1.0);
    }
    if let Some(src) = input_source(graph, &out_id, "normal") {
        normal_asset = Some(src.asset_id.clone());
    }
    let toon = graph.preset_id == "toon";
    let transparent = refraction > 0.0 || graph.preset_id == "glass";
    if transparent {
        alpha = 1.0 - (refraction * 0.65).clamp(0.0, 0.75);
    }
    let use_refraction = refraction > 0.0 && renderer != "gl_compatibility";
    let mut shader = String::new();
    shader.push_str("// Generated by Triadia from IR — material graph shader. Do not edit.\n");
    shader.push_str("shader_type spatial;\n");
    if toon {
        shader.push_str("render_mode unshaded;\n");
    } else if transparent {
        shader.push_str("render_mode blend_mix, depth_draw_optional, cull_disabled;\n");
    } else {
        shader.push_str("render_mode blend_mix, depth_draw_opaque;\n");
    }
    if use_refraction {
        shader.push_str(
            "uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap;\n",
        );
    }
    if texture_asset.is_some() {
        shader.push_str("uniform sampler2D base_tex : source_color, filter_linear_mipmap, hint_default_white;\n");
    }
    if normal_asset.is_some() {
        shader.push_str("uniform sampler2D normal_tex : hint_normal, filter_linear_mipmap, hint_default_normal;\n");
    }
    shader.push_str(&format!(
        "uniform vec4 base_color : source_color = vec4({}, {}, {}, 1.0);\n",
        fmt(base_rgb.0),
        fmt(base_rgb.1),
        fmt(base_rgb.2)
    ));
    shader.push_str(&format!(
        "uniform float roughness_value : hint_range(0.0, 1.0) = {};\n",
        fmt(roughness)
    ));
    shader.push_str(&format!(
        "uniform float metallic_value : hint_range(0.0, 1.0) = {};\n",
        fmt(metallic)
    ));
    shader.push_str(&format!(
        "uniform vec3 emission_color : source_color = vec3({}, {}, {});\n",
        fmt(emission_rgb.0),
        fmt(emission_rgb.1),
        fmt(emission_rgb.2)
    ));
    shader.push_str(&format!(
        "uniform float emission_strength = {};\n",
        fmt(emission_strength)
    ));
    shader.push_str(&format!(
        "uniform float fresnel_strength = {};\n",
        fmt(fresnel)
    ));
    shader.push_str(&format!(
        "uniform float noise_strength = {};\n",
        fmt(noise_strength)
    ));
    shader.push_str(&format!(
        "uniform float noise_scale = {};\n",
        fmt(noise_scale)
    ));
    shader.push_str(&format!(
        "uniform float time_speed = {};\n",
        fmt(time_speed)
    ));
    shader.push_str(&format!(
        "uniform float refraction_strength = {};\n",
        fmt(if renderer == "gl_compatibility" {
            0.0
        } else {
            refraction
        })
    ));
    shader.push_str(&format!("uniform float surface_alpha = {};\n", fmt(alpha)));
    shader.push_str(
        "float tri_noise(vec2 p) {\n\tvec2 i = floor(p);\n\tvec2 f = fract(p);\n\tf = f * f * (3.0 - 2.0 * f);\n\tfloat a = fract(sin(dot(i, vec2(127.1, 311.7))) * 43758.5453);\n\tfloat b = fract(sin(dot(i + vec2(1.0, 0.0), vec2(127.1, 311.7))) * 43758.5453);\n\tfloat c = fract(sin(dot(i + vec2(0.0, 1.0), vec2(127.1, 311.7))) * 43758.5453);\n\tfloat d = fract(sin(dot(i + vec2(1.0, 1.0), vec2(127.1, 311.7))) * 43758.5453);\n\treturn mix(mix(a, b, f.x), mix(c, d, f.x), f.y);\n}\n\n",
    );
    shader.push_str("void fragment() {\n");
    shader.push_str("\tvec2 uv = UV;\n");
    if time_speed.abs() > 1e-9 {
        shader.push_str("\tfloat t = TIME * time_speed;\n");
        shader.push_str("\tuv.y += t * 0.08;\n");
    } else {
        shader.push_str("\tfloat t = 0.0;\n");
    }
    shader.push_str("\tvec3 col = base_color.rgb;\n");
    if texture_asset.is_some() {
        shader.push_str("\tcol = texture(base_tex, uv).rgb;\n");
    }
    if noise_strength > 0.0 {
        shader.push_str("\tfloat n = tri_noise(uv * noise_scale + vec2(t * 0.35, t * -0.2));\n");
        shader.push_str(&format!(
            "\tcol *= mix(1.0, (0.65 + 0.7 * n), {});\n",
            fmt(noise_strength)
        ));
        shader.push_str(&format!(
            "\tcol += emission_color.rgb * emission_strength * n * {} * 0.15;\n",
            fmt(noise_strength)
        ));
    }
    if toon {
        shader
            .push_str("\tfloat light_band = step(0.55, fract((uv.x + uv.y) * 2.0 - t * 0.15));\n");
        shader.push_str("\tALBEDO = col * (0.55 + 0.45 * light_band);\n");
        shader.push_str("\tEMISSION = col * 0.12;\n");
    } else {
        shader.push_str("\tALBEDO = col;\n");
        shader.push_str("\tROUGHNESS = roughness_value;\n");
        shader.push_str("\tMETALLIC = metallic_value;\n");
        shader.push_str("\tvec3 view_dir = normalize(VIEW);\n");
        shader.push_str(
            "\tfloat rim = pow(1.0 - clamp(dot(normalize(NORMAL), view_dir), 0.0, 1.0), 3.0);\n",
        );
        shader.push_str("\tvec3 em = emission_color.rgb * emission_strength;\n");
        shader.push_str("\tem += vec3(0.55, 0.78, 1.0) * rim * fresnel_strength;\n");
        if noise_strength > 0.0 {
            shader.push_str(
                "\tem += emission_color.rgb * n * noise_strength * emission_strength * 0.25;\n",
            );
        }
        shader.push_str("\tEMISSION = em;\n");
        shader.push_str("\tALPHA = surface_alpha;\n");
    }
    if normal_asset.is_some() {
        shader.push_str("\tNORMAL_MAP = texture(normal_tex, uv).rgb;\n");
        shader.push_str("\tNORMAL_MAP_DEPTH = 1.0;\n");
    }
    if use_refraction {
        shader.push_str("\tvec2 offset = vec2(sin(uv.y * 12.0 + t), cos(uv.x * 12.0 - t)) * 0.012 * refraction_strength;\n");
        shader.push_str("\tALBEDO = mix(ALBEDO, texture(screen_tex, SCREEN_UV + offset).rgb, refraction_strength);\n");
        shader.push_str("\tALPHA = max(surface_alpha, 0.55);\n");
    }
    shader.push_str("}\n");
    let three_uniforms = json!({
        "preset": graph.preset_id,
        "renderer": renderer,
        "baseColor": format!("#{:02x}{:02x}{:02x}", (base_rgb.0 * 255.0).round() as u8, (base_rgb.1 * 255.0).round() as u8, (base_rgb.2 * 255.0).round() as u8),
        "roughness": roughness,
        "metallic": metallic,
        "emission": format!("#{:02x}{:02x}{:02x}", (emission_rgb.0 * 255.0).round() as u8, (emission_rgb.1 * 255.0).round() as u8, (emission_rgb.2 * 255.0).round() as u8),
        "emissionStrength": emission_strength,
        "fresnel": fresnel,
        "noiseStrength": noise_strength,
        "noiseScale": noise_scale,
        "timeSpeed": time_speed,
        "refraction": if renderer == "gl_compatibility" { 0.0 } else { refraction },
        "alpha": if renderer == "gl_compatibility" { if transparent { 0.55 } else { 1.0 } } else { alpha },
        "toon": toon,
        "transparent": transparent,
        "textureAssetId": texture_asset,
        "normalAssetId": normal_asset,
    });
    CompiledMaterialGraph {
        graph_id: graph.id.clone(),
        renderer: renderer.into(),
        godot_shader: shader,
        three_uniforms,
        cost,
        issues,
        sentences_fa: material_graph_sentences(graph, true),
        sentences_en: material_graph_sentences(graph, false),
    }
}

pub fn material_graph_report(project: &Project, renderer: Option<&str>) -> Value {
    let cfg = &project.material_graph;
    let preset = crate::graphics::preset_key(project.settings.preset);
    let renderer = renderer.unwrap_or_else(|| renderer_for_project(project));
    let issues = validate_config(project);
    let active = cfg.active();
    let compiled = active.map(|g| compile_graph(g, preset, renderer, Some(project)));
    let mesh_nodes: Vec<Value> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter())
        .filter(|n| {
            n.components.iter().any(|c| {
                matches!(c, crate::types::Component::Mesh { .. })
                    || matches!(c, crate::types::Component::Material { .. })
            })
        })
        .map(|n| json!({"id": n.id, "name": n.name}))
        .collect();
    json!({
        "schemaVersion": SHADER_SCHEMA_VERSION,
        "active": cfg.is_active(),
        "activeGraphId": active.map(|g| g.id.clone()).unwrap_or_default(),
        "graphs": cfg.graphs,
        "assignments": cfg.assignments,
        "meshNodes": mesh_nodes,
        "issues": issues,
        "nodeCatalog": shader_node_catalog(),
        "pinTypes": SHADER_PIN_TYPES,
        "templates": material_graph_templates(),
        "templatesMeta": material_graph_templates().iter().map(|g| json!({
            "id": g.id, "presetId": g.preset_id,
            "nameFa": g.name_fa, "nameEn": g.name_en,
            "descriptionFa": g.description_fa, "descriptionEn": g.description_en,
            "nodes": g.nodes.len(), "edges": g.edges.len(),
        })).collect::<Vec<_>>(),
        "compiled": compiled,
        "renderer": renderer,
        "cost": active.map(|g| material_cost(g, preset, renderer)),
        "limits": {"maxNodes": SHADER_MAX_NODES, "maxEdges": SHADER_MAX_EDGES},
        "unsupportedNoteFa": "شکست شیشه‌ای در رندرر Compatibility به شفافیت ساده جایگزین می‌شه؛ بقیهٔ متریال‌ها روی هر سه رندرر کار می‌کنن.",
        "unsupportedNoteEn": "Glass refraction falls back to simple transparency on the Compatibility renderer; all other materials work on all renderers.",
        "srgbNoteFa": "بافت رنگ با source_color (sRGB) خونده و خطی محاسبه می‌شه؛ نقشهٔ نرمال خطی می‌مونه.",
        "srgbNoteEn": "Colour textures are read as source_color (sRGB) and linearised for shader math; normal maps stay linear.",
    })
}
