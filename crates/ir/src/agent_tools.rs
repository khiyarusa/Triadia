//! Stage 31 typed agent scene-tool registry, strict argument validation in
//! Rust (out-of-range rejected, never clamped), fixed vision viewpoints,
//! room-brief recipe, critique checklist and vision-loop data model.

use crate::agent::VisionCritiqueCheck;
use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const VISION_VIEWPOINTS: [&str; 4] = ["top", "front", "player_eye", "orbit"];
pub const VISION_MAX_ITERATIONS: u32 = 5;
pub const VISION_MAX_STEPS: u32 = 20;
pub const VISION_MAX_BUDGET_TOKENS: u64 = 500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SceneToolDef {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
    pub input_schema: Value,
    pub outputs: Vec<String>,
    pub error_codes: Vec<String>,
    pub examples_fa: Vec<String>,
    pub examples_en: Vec<String>,
    pub confirmation: String,
    pub command_kinds: Vec<String>,
    pub cost_tokens: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SceneToolError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
    pub suggestion_fa: String,
    pub suggestion_en: String,
}

impl SceneToolError {
    fn new(code: &str, fa: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
            suggestion_fa: "آرگومان‌ها را با واحد متر/درجه و داخل محدوده بفرست.".into(),
            suggestion_en: "Send arguments in metres/degrees within the documented ranges.".into(),
        }
    }
}

fn hex_schema() -> Value {
    json!({"type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "examples": ["#4dd4c6"]})
}
fn vec3_schema(min: f64, max: f64, unit: &str) -> Value {
    json!({
        "type": "array", "minItems": 3, "maxItems": 3, "unit": unit,
        "items": {"type": "number", "minimum": min, "maximum": max, "unit": unit}
    })
}

pub fn scene_tool_registry() -> Vec<SceneToolDef> {
    vec![
        SceneToolDef {
            id: "place_box".into(),
            name_fa: "قرار دادن جعبه/سکو".into(),
            name_en: "Place box or platform".into(),
            description_fa: "یک جعبه یا سکو با اندازه و رنگ مشخص در موقعیت داده‌شده می‌سازد (متر).".into(),
            description_en: "Creates a box or platform with the given size and colour at a position (metres).".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["name", "position", "size"],
                "properties": {
                    "name": {"type": "string", "minLength": 1, "maxLength": 60},
                    "position": vec3_schema(-500.0, 500.0, "m"),
                    "size": vec3_schema(0.1, 100.0, "m"),
                    "color": hex_schema(),
                    "kind": {"type": "string", "enum": ["platform", "prop"], "default": "platform"}
                }
            }),
            outputs: vec!["nodeId".into(), "diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into(), "AGENT_TOOL_EMPTY_BATCH".into()],
            examples_fa: vec!["یه سکوی ۴×۰٫۴×۳ در ارتفاع ۱ متر با رنگ #4dd4c6 بذار".into()],
            examples_en: vec!["Place a 4×0.4×3 platform at y=1 in #4dd4c6".into()],
            confirmation: "none".into(),
            command_kinds: vec!["createNode".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "move_entity".into(),
            name_fa: "جابه‌جایی جسم".into(),
            name_en: "Move entity".into(),
            description_fa: "موقعیت جهانی جسم موجود را با حفظ چرخش و مقیاس عوض می‌کند (متر).".into(),
            description_en: "Moves an existing entity to a world position while keeping rotation and scale (metres).".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["nodeId", "position"],
                "properties": {
                    "nodeId": {"type": "string", "minLength": 1},
                    "position": vec3_schema(-500.0, 500.0, "m")
                }
            }),
            outputs: vec!["diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_NODE_MISSING".into(), "AGENT_TOOL_RANGE".into(), "AGENT_TOOL_ARGS".into()],
            examples_fa: vec!["بازیکن را به ۰ و ۱٫۲ و ۸ ببر".into()],
            examples_en: vec!["Move the player to 0, 1.2, 8".into()],
            confirmation: "none".into(),
            command_kinds: vec!["setTransform".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "rotate_entity".into(),
            name_fa: "چرخاندن جسم".into(),
            name_en: "Rotate entity".into(),
            description_fa: "چرخش اویلر جسم را درجه تنظیم می‌کند (درجه، هر مؤلفه ۳۶۰۰- تا ۳۶۰۰).".into(),
            description_en: "Sets an entity's Euler rotation in degrees (each component -3600..3600).".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["nodeId", "rotationDeg"],
                "properties": {
                    "nodeId": {"type": "string", "minLength": 1},
                    "rotationDeg": vec3_schema(-3600.0, 3600.0, "deg")
                }
            }),
            outputs: vec!["diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_NODE_MISSING".into(), "AGENT_TOOL_RANGE".into(), "AGENT_TOOL_ARGS".into()],
            examples_fa: vec!["سکو را ۱۵ درجه دور X بچرخان".into()],
            examples_en: vec!["Rotate the platform 15 degrees around X".into()],
            confirmation: "none".into(),
            command_kinds: vec!["setTransform".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "scale_entity".into(),
            name_fa: "تغییر اندازهٔ جسم".into(),
            name_en: "Scale entity".into(),
            description_fa: "مقیاس جسم را بین ۰٫۰۵ تا ۱۰۰ تنظیم می‌کند.".into(),
            description_en: "Sets an entity's scale between 0.05 and 100.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["nodeId", "scale"],
                "properties": {
                    "nodeId": {"type": "string", "minLength": 1},
                    "scale": vec3_schema(0.05, 100.0, "ratio")
                }
            }),
            outputs: vec!["diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_NODE_MISSING".into(), "AGENT_TOOL_RANGE".into(), "AGENT_TOOL_ARGS".into()],
            examples_fa: vec!["مقیاس ستاره را ۱٫۵ برابر کن".into()],
            examples_en: vec!["Scale the star to 1.5".into()],
            confirmation: "none".into(),
            command_kinds: vec!["setTransform".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "set_material".into(),
            name_fa: "تنظیم متریال جسم".into(),
            name_en: "Set entity material".into(),
            description_fa: "رنگ، زبری و فلزی‌بودن متریال موجود روی جسم را تنظیم می‌کند.".into(),
            description_en: "Sets colour, roughness and metalness of the entity's existing material.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["nodeId", "color"],
                "properties": {
                    "nodeId": {"type": "string", "minLength": 1},
                    "color": hex_schema(),
                    "roughness": {"type": "number", "minimum": 0.0, "maximum": 1.0},
                    "metalness": {"type": "number", "minimum": 0.0, "maximum": 1.0}
                }
            }),
            outputs: vec!["diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_NODE_MISSING".into(), "AGENT_TOOL_COMPONENT_MISSING".into(), "AGENT_TOOL_RANGE".into(), "AGENT_TOOL_ARGS".into()],
            examples_fa: vec!["رنگ سکو را #ffb703 و زبری‌اش را ۰٫۴ کن".into()],
            examples_en: vec!["Set the platform colour #ffb703 and roughness 0.4".into()],
            confirmation: "none".into(),
            command_kinds: vec!["setComponentField".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "place_light".into(),
            name_fa: "قرار دادن نور".into(),
            name_en: "Place light".into(),
            description_fa: "نور نقطه‌ای یا جهت‌دار با رنگ، شدت و برد مشخص می‌گذارد.".into(),
            description_en: "Places an omni or directional light with colour, intensity and range.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["name", "position"],
                "properties": {
                    "name": {"type": "string", "minLength": 1, "maxLength": 60},
                    "position": vec3_schema(-500.0, 500.0, "m"),
                    "lightType": {"type": "string", "enum": ["omni", "point", "directional"], "default": "omni"},
                    "color": {"type": "array", "minItems": 3, "maxItems": 3, "items": {"type": "number", "minimum": 0.0, "maximum": 1.0}},
                    "intensity": {"type": "number", "minimum": 0.0, "maximum": 50.0},
                    "range": {"type": "number", "minimum": 0.5, "maximum": 200.0, "unit": "m"}
                }
            }),
            outputs: vec!["nodeId".into(), "diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into()],
            examples_fa: vec!["یه نور گرم با شدت ۱٫۲ در ۰ و ۴ و ۰ بذار".into()],
            examples_en: vec!["Place a warm light intensity 1.2 at 0, 4, 0".into()],
            confirmation: "none".into(),
            command_kinds: vec!["createNode".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "place_camera".into(),
            name_fa: "قرار دادن دوربین".into(),
            name_en: "Place camera".into(),
            description_fa: "یک دوربین با موقعیت و زاویهٔ دید ۲۰ تا ۱۱۰ درجه می‌گذارد.".into(),
            description_en: "Places a camera with a position and FOV between 20 and 110 degrees.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["name", "position"],
                "properties": {
                    "name": {"type": "string", "minLength": 1, "maxLength": 60},
                    "position": vec3_schema(-500.0, 500.0, "m"),
                    "fov": {"type": "number", "minimum": 20.0, "maximum": 110.0, "unit": "deg", "default": 60.0}
                }
            }),
            outputs: vec!["nodeId".into(), "diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into()],
            examples_fa: vec!["یه دوربین با FOV ۵۰ در ۰ و ۳ و ۱۰ بذار".into()],
            examples_en: vec!["Place a camera FOV 50 at 0, 3, 10".into()],
            confirmation: "none".into(),
            command_kinds: vec!["createNode".into()],
            cost_tokens: 4,
        },
        SceneToolDef {
            id: "generate_terrain".into(),
            name_fa: "ساختن زمین رویه‌ای".into(),
            name_en: "Generate procedural terrain".into(),
            description_fa: "زمین را با حالت تپه/دره/جزیره، دانه، دامنه و تعداد پاس فرسایش می‌سازد (تغییر بزرگ، نیاز به تأیید).".into(),
            description_en: "Builds procedural terrain (hills/canyon/island) with seed, amplitude and erosion passes (broad change, needs confirmation).".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["preset", "seed", "amplitude"],
                "properties": {
                    "preset": {"type": "string", "enum": ["hills", "canyon", "island"]},
                    "seed": {"type": "integer", "minimum": 0, "maximum": 999999999},
                    "amplitude": {"type": "number", "minimum": 0.5, "maximum": 100.0, "unit": "m"},
                    "erosion": {"type": "integer", "minimum": 0, "maximum": 8, "default": 0}
                }
            }),
            outputs: vec!["diff".into(), "undo".into(), "budget".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into(), "CONFIRMATION_REQUIRED".into()],
            examples_fa: vec!["یه زمین تپه‌ای با دانهٔ ۷ و دامنهٔ ۸ بساز".into()],
            examples_en: vec!["Generate hills terrain seed 7 amplitude 8".into()],
            confirmation: "broad".into(),
            command_kinds: vec!["terrainGenerate".into()],
            cost_tokens: 8,
        },
        SceneToolDef {
            id: "generate_city".into(),
            name_fa: "ساختن شهر رویه‌ای".into(),
            name_en: "Generate procedural city".into(),
            description_fa: "یک محلهٔ شهر با جاده، ساختمان، چراغ و برخورد از روی دانه و پارامترها می‌سازد؛ همهٔ اجزا قابل ویرایشن و دسته‌های قفل‌شده حفظ می‌شن.".into(),
            description_en: "Builds a city block layout with roads, buildings, lamps and colliders from a seed and parameters; every item stays editable and locked batches are kept.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["seed"],
                "properties": {
                    "seed": {"type": "integer", "minimum": 0, "maximum": 999999999},
                    "size": {"type": "number", "minimum": 12.0, "maximum": 200.0, "default": 60.0, "unit": "m"},
                    "density": {"type": "number", "minimum": 0.1, "maximum": 1.0, "default": 0.6, "unit": "ratio"},
                    "floors": {"type": "integer", "minimum": 1, "maximum": 8, "default": 2},
                    "replaceUnlocked": {"type": "boolean", "default": true}
                }
            }),
            outputs: vec!["batchId".into(), "diff".into(), "undo".into(), "budget".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into(), "PROCGEN_BUDGET".into()],
            examples_fa: vec!["یه شهر با دانهٔ ۱۲ و اندازهٔ ۶۰ متر بساز".into()],
            examples_en: vec!["Generate a city seed 12 size 60 m".into()],
            confirmation: "broad".into(),
            command_kinds: vec!["generateProc".into()],
            cost_tokens: 12,
        },
        SceneToolDef {
            id: "generate_forest".into(),
            name_fa: "ساختن جنگل رویه‌ای".into(),
            name_en: "Generate procedural forest".into(),
            description_fa: "جنگل با درخت‌ها، سنگ‌ها، مسیر و برخورد از روی دانه می‌سازد؛ تکرارشونده‌ها برای Multimesh علامت‌گذاری می‌شن و همه قابل ویرایشن.".into(),
            description_en: "Builds a forest with trees, rocks, a path and colliders from a seed; repeated props are tagged for multimesh instancing and every item stays editable.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["seed"],
                "properties": {
                    "seed": {"type": "integer", "minimum": 0, "maximum": 999999999},
                    "size": {"type": "number", "minimum": 12.0, "maximum": 200.0, "default": 60.0, "unit": "m"},
                    "density": {"type": "number", "minimum": 0.1, "maximum": 1.0, "default": 0.6, "unit": "ratio"},
                    "replaceUnlocked": {"type": "boolean", "default": true}
                }
            }),
            outputs: vec!["batchId".into(), "diff".into(), "undo".into(), "budget".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into(), "PROCGEN_BUDGET".into()],
            examples_fa: vec!["یه جنگل با دانهٔ ۷ و چگالی ۰٫۵ بساز".into()],
            examples_en: vec!["Generate a forest seed 7 density 0.5".into()],
            confirmation: "broad".into(),
            command_kinds: vec!["generateProc".into()],
            cost_tokens: 12,
        },
        SceneToolDef {
            id: "generate_rooms".into(),
            name_fa: "ساختن اتاق رویه‌ای".into(),
            name_en: "Generate procedural room".into(),
            description_fa: "یک اتاق داخلی با دیوار، در، سقف، نور و مبلمان از روی دانه و ابعاد می‌سازد؛ همهٔ اجزا قابل ویرایشن.".into(),
            description_en: "Builds an interior room with walls, a doorway, ceiling, lights and furniture from a seed and dimensions; every item stays editable.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["seed"],
                "properties": {
                    "seed": {"type": "integer", "minimum": 0, "maximum": 999999999},
                    "width": {"type": "number", "minimum": 4.0, "maximum": 40.0, "default": 10.0, "unit": "m"},
                    "depth": {"type": "number", "minimum": 4.0, "maximum": 40.0, "default": 8.0, "unit": "m"},
                    "height": {"type": "number", "minimum": 2.2, "maximum": 6.0, "default": 3.0, "unit": "m"},
                    "density": {"type": "number", "minimum": 0.1, "maximum": 1.0, "default": 0.6, "unit": "ratio"},
                    "replaceUnlocked": {"type": "boolean", "default": true}
                }
            }),
            outputs: vec!["batchId".into(), "diff".into(), "undo".into(), "budget".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into(), "PROCGEN_BUDGET".into()],
            examples_fa: vec!["یه اتاق ۱۰ در ۸ متر با دانهٔ ۳ بساز".into()],
            examples_en: vec!["Generate a 10 by 8 m room seed 3".into()],
            confirmation: "broad".into(),
            command_kinds: vec!["generateProc".into()],
            cost_tokens: 12,
        },
        SceneToolDef {
            id: "place_spawn".into(),
            name_fa: "قرار دادن نقطهٔ شروع".into(),
            name_en: "Place spawn point".into(),
            description_fa: "نقطهٔ شروع برای بازیکن یا بازیکنان دونفره می‌گذارد.".into(),
            description_en: "Places a spawn point for the player or co-op players.".into(),
            input_schema: json!({
                "type": "object", "additionalProperties": false,
                "required": ["name", "position"],
                "properties": {
                    "name": {"type": "string", "minLength": 1, "maxLength": 60},
                    "position": vec3_schema(-500.0, 500.0, "m")
                }
            }),
            outputs: vec!["nodeId".into(), "diff".into(), "undo".into()],
            error_codes: vec!["AGENT_TOOL_ARGS".into(), "AGENT_TOOL_RANGE".into()],
            examples_fa: vec!["نقطهٔ شروع را در ۰ و ۰٫۵ و ۵ بذار".into()],
            examples_en: vec!["Place spawn at 0, 0.5, 5".into()],
            confirmation: "none".into(),
            command_kinds: vec!["createNode".into()],
            cost_tokens: 4,
        },
    ]
}

pub fn scene_tool_def(id: &str) -> Option<SceneToolDef> {
    scene_tool_registry().into_iter().find(|t| t.id == id)
}

fn keys_check(args: &Value, allowed: &[&str], required: &[&str]) -> Result<(), SceneToolError> {
    let Some(obj) = args.as_object() else {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            "آرگومان‌های ابزار باید یک شیء JSON باشه.",
            "Tool arguments must be a JSON object.",
        ));
    };
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(SceneToolError::new(
                "AGENT_TOOL_ARGS",
                format!("آرگومان ناشناخته «{k}» برای این ابزار مجاز نیست."),
                format!("Unknown argument \"{k}\" is not allowed for this tool."),
            ));
        }
    }
    for k in required {
        if !obj.contains_key(*k) {
            return Err(SceneToolError::new(
                "AGENT_TOOL_ARGS",
                format!("آرگومان لازم «{k}» فرستاده نشده."),
                format!("Required argument \"{k}\" is missing."),
            ));
        }
    }
    Ok(())
}

fn num_range(args: &Value, key: &str, min: f64, max: f64) -> Result<f64, SceneToolError> {
    let Some(v) = args.get(key) else {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("آرگومان «{key}» لازمه."),
            format!("Argument \"{key}\" is required."),
        ));
    };
    let Some(n) = v.as_f64() else {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("آرگومان «{key}» باید عدد باشه."),
            format!("Argument \"{key}\" must be a number."),
        ));
    };
    if !n.is_finite() || n < min || n > max {
        return Err(SceneToolError::new(
            "AGENT_TOOL_RANGE",
            format!("«{key}» باید بین {min} و {max} باشه (مقدار {n} رد شد؛ به‌صورت خودکار تغییر داده نشد)."),
            format!("\"{key}\" must be between {min} and {max} (got {n}; rejected, never clamped)."),
        ));
    }
    Ok(n)
}

fn vec3_range(args: &Value, key: &str, min: f64, max: f64) -> Result<[f64; 3], SceneToolError> {
    let Some(arr) = args.get(key).and_then(Value::as_array) else {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("«{key}» باید آرایهٔ سه‌عددی باشه."),
            format!("\"{key}\" must be a three-number array."),
        ));
    };
    if arr.len() != 3 {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("«{key}» باید دقیقاً سه عدد داشته باشه."),
            format!("\"{key}\" must have exactly three numbers."),
        ));
    }
    let mut out = [0.0; 3];
    for (i, v) in arr.iter().enumerate() {
        let Some(n) = v.as_f64() else {
            return Err(SceneToolError::new(
                "AGENT_TOOL_ARGS",
                format!("مؤلفهٔ {i} از «{key}» باید عدد باشه."),
                format!("Component {i} of \"{key}\" must be a number."),
            ));
        };
        if !n.is_finite() || n < min || n > max {
            return Err(SceneToolError::new(
                "AGENT_TOOL_RANGE",
                format!("مؤلفهٔ {i} از «{key}» باید بین {min} و {max} باشه (مقدار {n} رد شد)."),
                format!("Component {i} of \"{key}\" must be between {min} and {max} (got {n}; rejected)."),
            ));
        }
        out[i] = n;
    }
    Ok(out)
}

fn text_arg(args: &Value, key: &str, max_len: usize) -> Result<String, SceneToolError> {
    let Some(s) = args.get(key).and_then(Value::as_str) else {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("«{key}» باید متن باشه."),
            format!("\"{key}\" must be text."),
        ));
    };
    let t = s.trim();
    if t.is_empty() || t.chars().count() > max_len {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("«{key}» باید بین ۱ تا {max_len} نویسه باشه."),
            format!("\"{key}\" must be 1..{max_len} characters."),
        ));
    }
    Ok(t.to_string())
}

fn hex_arg(args: &Value, key: &str, default: &str) -> Result<String, SceneToolError> {
    let Some(v) = args.get(key) else {
        return Ok(default.to_string());
    };
    let Some(s) = v.as_str() else {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("«{key}» باید کد رنگ #RRGGBB باشه."),
            format!("\"{key}\" must be a #RRGGBB hex colour."),
        ));
    };
    if s.len() != 7 || !s.starts_with('#') || !s[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(SceneToolError::new(
            "AGENT_TOOL_ARGS",
            format!("رنگ «{s}» معتبر نیست؛ شکل #RRGGBB لازمه."),
            format!("Colour \"{s}\" is invalid; use #RRGGBB."),
        ));
    }
    Ok(s.to_string())
}

fn node_lookup<'a>(project: &'a Project, node_id: &str) -> Result<&'a Node, SceneToolError> {
    project
        .scenes
        .first()
        .and_then(|s| s.nodes.iter().find(|n| n.id == node_id))
        .ok_or_else(|| {
            SceneToolError::new(
                "AGENT_TOOL_NODE_MISSING",
                format!("جسم «{node_id}» در صحنه نیست."),
                format!("Node \"{node_id}\" was not found in the scene."),
            )
        })
}

fn transform_json(t: &Transform) -> Value {
    json!({
        "position": t.position,
        "rotationEulerDeg": t.rotation_euler_deg,
        "scale": t.scale,
    })
}

fn mesh_box(size: [f64; 3]) -> Value {
    json!({"type": "mesh", "shape": {"kind": "box", "size": size}})
}
fn material_json(color: &str, roughness: f64, metalness: f64) -> Value {
    json!({
        "type": "material", "color": color, "roughness": roughness, "metalness": metalness,
        "emissive": "#000000", "emissiveStrength": 0.0, "textureAssetId": null,
        "transparency": 0.0, "uvScale": 1.0
    })
}
fn collider_box(size: [f64; 3]) -> Value {
    json!({"type": "collider", "shape": "box", "size": size, "radius": 0.5, "height": 2.0, "trigger": false, "layer": "World"})
}
fn rigid_static() -> Value {
    json!({"type": "rigidBody", "bodyType": "static", "mass": 1.0, "friction": 0.6, "gravityScale": 1.0, "moving": null})
}

fn node_id_for(project: &Project, tool: &str, name: &str) -> String {
    let count = project.scenes.first().map(|s| s.nodes.len()).unwrap_or(0);
    crate::templates::stable_id(
        &format!("{}:agent-tools", project.id),
        &format!("{tool}:{name}:{count}"),
    )
}

/// Validates typed arguments strictly in Rust and builds the Command Bus
/// batch JSON (never writes IR directly, never clamps silently).
pub fn build_scene_tool_commands(
    project: &Project,
    tool: &str,
    args: &Value,
) -> Result<Vec<Value>, SceneToolError> {
    match tool {
        "place_box" => {
            keys_check(
                args,
                &["name", "position", "size", "color", "kind"],
                &["name", "position", "size"],
            )?;
            let name = text_arg(args, "name", 60)?;
            let pos = vec3_range(args, "position", -500.0, 500.0)?;
            let size = vec3_range(args, "size", 0.1, 100.0)?;
            let color = hex_arg(args, "color", "#c77dff")?;
            let kind = match args
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("platform")
            {
                "platform" => "platform",
                "prop" => "prop",
                other => {
                    return Err(SceneToolError::new(
                        "AGENT_TOOL_ARGS",
                        format!("نوع جسم «{other}» باید platform یا prop باشه."),
                        format!("Box kind \"{other}\" must be platform or prop."),
                    ))
                }
            };
            let id = node_id_for(project, tool, &name);
            let node = json!({
                "id": id, "parentId": null, "name": name,
                "transform": {"position": pos, "rotationEulerDeg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "kind": kind,
                "components": [
                    mesh_box(size), material_json(&color, 0.7, 0.05), collider_box(size), rigid_static()
                ],
                "visible": true, "locked": false,
                "tags": ["agent_tool", "vision", "agent_room"]
            });
            Ok(vec![json!({"type": "createNode", "node": node})])
        }
        "move_entity" | "rotate_entity" | "scale_entity" => {
            let (key, lo, hi) = match tool {
                "move_entity" => ("position", -500.0, 500.0),
                "rotate_entity" => ("rotationDeg", -3600.0, 3600.0),
                _ => ("scale", 0.05, 100.0),
            };
            keys_check(args, &["nodeId", key], &["nodeId", key])?;
            let node_id = text_arg(args, "nodeId", 120)?;
            let v = vec3_range(args, key, lo, hi)?;
            let node = node_lookup(project, &node_id)?;
            let mut t = node.transform;
            match tool {
                "move_entity" => t.position = v,
                "rotate_entity" => t.rotation_euler_deg = v,
                _ => t.scale = v,
            }
            Ok(vec![json!({
                "type": "setTransform", "nodeId": node_id, "transform": transform_json(&t)
            })])
        }
        "set_material" => {
            keys_check(
                args,
                &["nodeId", "color", "roughness", "metalness"],
                &["nodeId", "color"],
            )?;
            let node_id = text_arg(args, "nodeId", 120)?;
            let color = hex_arg(args, "color", "#ffffff")?;
            let roughness = if args.get("roughness").is_some() {
                num_range(args, "roughness", 0.0, 1.0)?
            } else {
                0.7
            };
            let metalness = if args.get("metalness").is_some() {
                num_range(args, "metalness", 0.0, 1.0)?
            } else {
                0.05
            };
            let node = node_lookup(project, &node_id)?;
            if !node
                .components
                .iter()
                .any(|c| matches!(c, Component::Material { .. }))
            {
                return Err(SceneToolError::new(
                    "AGENT_TOOL_COMPONENT_MISSING",
                    format!("جسم «{node_id}» متریال نداره؛ اول متریال بهش بده."),
                    format!("Node \"{node_id}\" has no material component to edit."),
                ));
            }
            Ok(vec![
                json!({"type": "setComponentField", "nodeId": node_id, "componentType": "material", "field": "color", "value": color}),
                json!({"type": "setComponentField", "nodeId": node_id, "componentType": "material", "field": "roughness", "value": roughness}),
                json!({"type": "setComponentField", "nodeId": node_id, "componentType": "material", "field": "metalness", "value": metalness}),
            ])
        }
        "place_light" => {
            keys_check(
                args,
                &[
                    "name",
                    "position",
                    "lightType",
                    "color",
                    "intensity",
                    "range",
                ],
                &["name", "position"],
            )?;
            let name = text_arg(args, "name", 60)?;
            let pos = vec3_range(args, "position", -500.0, 500.0)?;
            let light_type = match args
                .get("lightType")
                .and_then(Value::as_str)
                .unwrap_or("omni")
            {
                "omni" | "point" => "omni",
                "directional" => "directional",
                other => {
                    return Err(SceneToolError::new(
                        "AGENT_TOOL_ARGS",
                        format!("نوع نور «{other}» باید omni/point/directional باشه."),
                        format!("Light type \"{other}\" must be omni/point/directional."),
                    ))
                }
            };
            let color = if args.get("color").is_some() {
                vec3_range(args, "color", 0.0, 1.0)?
            } else {
                [1.0, 0.88, 0.68]
            };
            let intensity = if args.get("intensity").is_some() {
                num_range(args, "intensity", 0.0, 50.0)?
            } else {
                1.2
            };
            let range = if args.get("range").is_some() {
                num_range(args, "range", 0.5, 200.0)?
            } else {
                12.0
            };
            let id = node_id_for(project, tool, &name);
            let node = json!({
                "id": id, "parentId": null, "name": name,
                "transform": {"position": pos, "rotationEulerDeg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "kind": "light",
                "components": [json!({
                    "type": "light", "lightType": light_type, "color": color,
                    "intensity": intensity, "range": range, "shadows": true,
                    "direction": [-50.0, -35.0, 0.0]
                })],
                "visible": true, "locked": false,
                "tags": ["agent_tool", "vision_light"]
            });
            Ok(vec![json!({"type": "createNode", "node": node})])
        }
        "place_camera" => {
            keys_check(args, &["name", "position", "fov"], &["name", "position"])?;
            let name = text_arg(args, "name", 60)?;
            let pos = vec3_range(args, "position", -500.0, 500.0)?;
            let fov = if args.get("fov").is_some() {
                num_range(args, "fov", 20.0, 110.0)?
            } else {
                60.0
            };
            let id = node_id_for(project, tool, &name);
            let node = json!({
                "id": id, "parentId": null, "name": name,
                "transform": {"position": pos, "rotationEulerDeg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "kind": "camera",
                "components": [json!({
                    "type": "camera", "fov": fov, "active": true,
                    "distance": 5.5, "height": 2.2, "collision": true, "smoothing": 8.0
                })],
                "visible": true, "locked": false,
                "tags": ["agent_tool", "camera"]
            });
            Ok(vec![json!({"type": "createNode", "node": node})])
        }
        "generate_terrain" => {
            keys_check(
                args,
                &["preset", "seed", "amplitude", "erosion"],
                &["preset", "seed", "amplitude"],
            )?;
            let preset = match args.get("preset").and_then(Value::as_str).unwrap_or("") {
                "hills" => "hills",
                "canyon" => "canyon",
                "island" => "island",
                other => {
                    return Err(SceneToolError::new(
                        "AGENT_TOOL_ARGS",
                        format!("پریست زمین «{other}» باید hills/canyon/island باشه."),
                        format!("Terrain preset \"{other}\" must be hills/canyon/island."),
                    ))
                }
            };
            let seed = num_range(args, "seed", 0.0, 999_999_999.0)? as u64;
            if seed as f64 != args.get("seed").and_then(Value::as_f64).unwrap_or(-1.0) {
                return Err(SceneToolError::new(
                    "AGENT_TOOL_ARGS",
                    "دانهٔ زمین باید عدد صحیح باشه.",
                    "Terrain seed must be an integer.",
                ));
            }
            let amplitude = num_range(args, "amplitude", 0.5, 100.0)?;
            let erosion = if args.get("erosion").is_some() {
                num_range(args, "erosion", 0.0, 8.0)? as u32
            } else {
                0
            };
            let mut cmds = Vec::new();
            let has_terrain = project
                .scenes
                .first()
                .map(|s| s.terrain.is_some())
                .unwrap_or(false);
            if !has_terrain {
                cmds.push(json!({
                    "type": "createTerrain", "resolution": 32, "size": [64.0, 64.0],
                    "heightScale": amplitude * 2.0, "seed": seed
                }));
            }
            cmds.push(json!({
                "type": "terrainGenerate", "preset": preset, "seed": seed,
                "amplitude": 0.5, "erosionPasses": erosion
            }));
            Ok(cmds)
        }
        "generate_city" | "generate_forest" | "generate_rooms" => {
            keys_check(
                args,
                &[
                    "seed",
                    "size",
                    "density",
                    "floors",
                    "width",
                    "depth",
                    "height",
                    "replaceUnlocked",
                ],
                &["seed"],
            )?;
            let seed_f = num_range(args, "seed", 0.0, 999_999_999.0)?;
            if seed_f.fract() != 0.0 {
                return Err(SceneToolError::new(
                    "AGENT_TOOL_ARGS",
                    "دانهٔ ساخت باید عدد صحیح باشه.",
                    "Generation seed must be an integer.",
                ));
            }
            let gen = match tool {
                "generate_city" => "city",
                "generate_forest" => "forest",
                _ => "room",
            };
            let d = crate::procedural::ProcParams::default();
            let params = crate::procedural::ProcParams {
                size: if args.get("size").is_some() {
                    num_range(args, "size", 12.0, 200.0)?
                } else {
                    d.size
                },
                density: if args.get("density").is_some() {
                    num_range(args, "density", 0.1, 1.0)?
                } else {
                    d.density
                },
                floors: if args.get("floors").is_some() {
                    num_range(args, "floors", 1.0, 8.0)? as u32
                } else {
                    d.floors
                },
                width: if args.get("width").is_some() {
                    num_range(args, "width", 4.0, 40.0)?
                } else {
                    d.width
                },
                depth: if args.get("depth").is_some() {
                    num_range(args, "depth", 4.0, 40.0)?
                } else {
                    d.depth
                },
                height: if args.get("height").is_some() {
                    num_range(args, "height", 2.2, 6.0)?
                } else {
                    d.height
                },
            };
            crate::procedural::validate_proc_params(&params)
                .map_err(|e| SceneToolError::new(&e.code, &e.message_fa, &e.message_en))?;
            let replace = args
                .get("replaceUnlocked")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            Ok(vec![json!({
                "type": "generateProc",
                "generator": gen,
                "seed": seed_f as u64,
                "params": params,
                "replaceUnlocked": replace
            })])
        }
        "place_spawn" => {
            keys_check(args, &["name", "position"], &["name", "position"])?;
            let name = text_arg(args, "name", 60)?;
            let pos = vec3_range(args, "position", -500.0, 500.0)?;
            let id = node_id_for(project, tool, &name);
            let node = json!({
                "id": id, "parentId": null, "name": name,
                "transform": {"position": pos, "rotationEulerDeg": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "kind": "spawn", "components": [],
                "visible": true, "locked": false,
                "tags": ["agent_tool", "vision_spawn", "spawn"]
            });
            Ok(vec![json!({"type": "createNode", "node": node})])
        }
        other => Err(SceneToolError::new(
            "AGENT_TOOL_UNKNOWN",
            format!("ابزار صحنهٔ «{other}» در فهرست نیست."),
            format!("Scene tool \"{other}\" is not in the registry."),
        )),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisionViewpoint {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub position: [f64; 3],
    pub target: [f64; 3],
    pub fov: f64,
}

fn scene_bounds(project: &Project) -> ([f64; 3], [f64; 3], [f64; 3], f64) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    if let Some(scene) = project.scenes.first() {
        for n in &scene.nodes {
            if matches!(n.kind, NodeKind::Camera | NodeKind::Light)
                || n.tags.iter().any(|t| t == "camera")
            {
                continue;
            }
            for i in 0..3 {
                min[i] = min[i].min(n.transform.position[i]);
                max[i] = max[i].max(n.transform.position[i]);
            }
        }
    }
    if !min[0].is_finite() {
        min = [-8.0, 0.0, -8.0];
        max = [8.0, 4.0, 8.0];
    }
    let center = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    let diag = ((max[0] - min[0]).powi(2) + (max[2] - min[2]).powi(2)).sqrt() * 0.5;
    let radius = diag.clamp(4.0, 24.0);
    (center, min, max, radius)
}

/// Fixed deterministic viewpoints (same math in TS preview capture).
pub fn vision_viewpoint(project: &Project, id: &str) -> Result<VisionViewpoint, SceneToolError> {
    if !VISION_VIEWPOINTS.contains(&id) {
        return Err(SceneToolError::new(
            "AGENT_VISION_VIEWPOINT",
            format!("نمای «{id}» شناخته نشد؛ top/front/player_eye/orbit مجازند."),
            format!("Viewpoint \"{id}\" is not recognised; use top/front/player_eye/orbit."),
        ));
    }
    let (center, _min, max, radius) = scene_bounds(project);
    let (name_fa, name_en, position, target, fov) = match id {
        "top" => (
            "نمای بالا",
            "Top view",
            [center[0], max[1] + radius * 2.0 + 6.0, center[2] + 0.01],
            center,
            55.0,
        ),
        "front" => (
            "نمای روبه‌رو",
            "Front view",
            [
                center[0],
                center[1] + radius * 0.5,
                max[2] + radius * 2.0 + 6.0,
            ],
            center,
            55.0,
        ),
        "player_eye" => {
            let player = project.scenes.first().and_then(|s| {
                s.nodes
                    .iter()
                    .find(|n| {
                        n.tags
                            .iter()
                            .any(|t| t == "player" || t == "player1" || t == "p1")
                    })
                    .or_else(|| s.nodes.iter().find(|n| n.kind == NodeKind::Character))
            });
            let p = player.map(|n| n.transform.position).unwrap_or(center);
            (
                "چشم بازیکن",
                "Player eye",
                [p[0], p[1] + 1.4, p[2]],
                [p[0], p[1] + 1.2, p[2] - 6.0],
                70.0,
            )
        }
        _ => (
            "چرخش دور صحنه",
            "Orbit view",
            [
                center[0] + radius * 1.6,
                center[1] + radius * 1.1,
                center[2] + radius * 1.6,
            ],
            center,
            55.0,
        ),
    };
    Ok(VisionViewpoint {
        id: id.to_string(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        position: [
            round3(position[0]),
            round3(position[1]),
            round3(position[2]),
        ],
        target: [round3(target[0]), round3(target[1]), round3(target[2])],
        fov,
    })
}

fn round3(v: f64) -> f64 {
    let r = (v * 1000.0).round() / 1000.0;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisionToolCall {
    pub tool: String,
    pub args: Value,
}

fn normalize_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32('0' as u32 + (c as u32 - '۰' as u32)).unwrap_or(c),
            '٠'..='٩' => char::from_u32('0' as u32 + (c as u32 - '٠' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

fn room_dims(brief: &str) -> (f64, f64, f64) {
    let normalized = normalize_digits(brief);
    let lower = normalized.to_lowercase();
    let nums: Vec<f64> = lower
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|t| !t.is_empty())
        .filter_map(|t| t.parse::<f64>().ok())
        .collect();
    if nums.len() >= 2 {
        let w = nums[0].clamp(2.0, 30.0);
        let d = nums[1].clamp(2.0, 30.0);
        let h = nums.get(2).copied().unwrap_or(3.0).clamp(2.0, 12.0);
        return (w, d, h);
    }
    if lower.contains("large") || brief.contains("بزرگ") {
        (10.0, 10.0, 4.0)
    } else if lower.contains("small") || brief.contains("کوچک") {
        (4.0, 4.0, 2.8)
    } else {
        (6.0, 6.0, 3.0)
    }
}

/// Deterministic recipe turning a fa/en text brief into typed scene tool
/// calls (golden room: floor, four walls, optional ceiling, light, spawn).
pub fn vision_brief_calls(brief: &str, project: &Project) -> Vec<VisionToolCall> {
    let lower = brief.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
    let mut calls = Vec::new();
    if has(&["room", "اتاق", "خانه"]) {
        let (w, d, h) = room_dims(brief);
        let t = 0.25;
        calls.push(VisionToolCall {
            tool: "place_box".into(),
            args: json!({"name": "Room floor", "position": [0.0, -t / 2.0, 0.0], "size": [w, t, d], "color": "#58636e", "kind": "platform"}),
        });
        calls.push(VisionToolCall {
            tool: "place_box".into(),
            args: json!({"name": "Room wall N", "position": [0.0, h / 2.0, -d / 2.0], "size": [w, h, t], "color": "#c9b79c", "kind": "prop"}),
        });
        calls.push(VisionToolCall {
            tool: "place_box".into(),
            args: json!({"name": "Room wall S", "position": [0.0, h / 2.0, d / 2.0], "size": [w, h, t], "color": "#c9b79c", "kind": "prop"}),
        });
        calls.push(VisionToolCall {
            tool: "place_box".into(),
            args: json!({"name": "Room wall W", "position": [-w / 2.0, h / 2.0, 0.0], "size": [t, h, d], "color": "#b9a888", "kind": "prop"}),
        });
        calls.push(VisionToolCall {
            tool: "place_box".into(),
            args: json!({"name": "Room wall E", "position": [w / 2.0, h / 2.0, 0.0], "size": [t, h, d], "color": "#b9a888", "kind": "prop"}),
        });
        if has(&["ceiling", "roof", "سقف"]) {
            calls.push(VisionToolCall {
                tool: "place_box".into(),
                args: json!({"name": "Room ceiling", "position": [0.0, h + t / 2.0, 0.0], "size": [w + t, t, d + t], "color": "#8d99a6", "kind": "prop"}),
            });
        }
        if !has(&["no light", "بدون نور"]) {
            calls.push(VisionToolCall {
                tool: "place_light".into(),
                args: json!({"name": "Room warm light", "position": [0.0, h - 0.5, 0.0], "lightType": "omni", "color": [1.0, 0.86, 0.64], "intensity": 1.4, "range": (w.max(d) * 2.0).max(8.0)}),
            });
        }
        if has(&["spawn", "start", "player", "بازیکن", "شروع", "نقطه"]) {
            calls.push(VisionToolCall {
                tool: "place_spawn".into(),
                args: json!({"name": "Room spawn", "position": [0.0, 0.5, d / 2.0 - 1.0]}),
            });
        }
    } else {
        if has(&["platform", "سکو"]) {
            calls.push(VisionToolCall {
                tool: "place_box".into(),
                args: json!({"name": "Brief platform", "position": [0.0, 1.0, 0.0], "size": [4.0, 0.4, 3.0], "color": "#c77dff", "kind": "platform"}),
            });
        }
        if has(&["light", "نور", "چراغ"]) {
            calls.push(VisionToolCall {
                tool: "place_light".into(),
                args: json!({"name": "Brief light", "position": [0.0, 3.0, 0.0]}),
            });
        }
        if has(&["spawn", "start", "player", "بازیکن", "شروع", "نقطه"]) {
            calls.push(VisionToolCall {
                tool: "place_spawn".into(),
                args: json!({"name": "Brief spawn", "position": [0.0, 0.5, 2.0]}),
            });
        }
        if has(&["terrain", "زمین"]) {
            calls.push(VisionToolCall {
                tool: "generate_terrain".into(),
                args: json!({"preset": "hills", "seed": 7, "amplitude": 6.0}),
            });
        }
    }
    let _ = project;
    calls
}

pub fn vision_critique(
    project: &Project,
    brief: &str,
    screenshot_hash: &str,
    screenshot_bytes: usize,
) -> crate::agent::VisionCritique {
    let lower = brief.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
    let nodes: Vec<&Node> = project
        .scenes
        .first()
        .map(|s| s.nodes.iter().collect())
        .unwrap_or_default();
    let vision_boxes = nodes
        .iter()
        .filter(|n| {
            n.tags.iter().any(|t| t == "vision" || t == "agent_room")
                && matches!(n.kind, NodeKind::Platform | NodeKind::Prop)
        })
        .count();
    let vision_lights = nodes
        .iter()
        .filter(|n| n.tags.iter().any(|t| t == "vision_light"))
        .count();
    let vision_spawns = nodes
        .iter()
        .filter(|n| n.tags.iter().any(|t| t == "vision_spawn"))
        .count();
    let mut checks = Vec::new();
    if has(&["room", "اتاق", "خانه"]) {
        checks.push(VisionCritiqueCheck {
            id: "room_shell".into(),
            passed: vision_boxes >= 5,
            label_fa: "دیوارها و کف اتاق".into(),
            label_en: "Room floor and walls".into(),
            detail_fa: format!("{vision_boxes} جعبهٔ اتاق ساخته شده (حداقل ۵ لازم است)."),
            detail_en: format!("{vision_boxes} room box(es) exist (at least 5 needed)."),
        });
        if !has(&["no light", "بدون نور"]) {
            checks.push(VisionCritiqueCheck {
                id: "room_light".into(),
                passed: vision_lights >= 1,
                label_fa: "نور اتاق".into(),
                label_en: "Room light".into(),
                detail_fa: format!("{vision_lights} نور نشانه‌دار ساخته شده."),
                detail_en: format!("{vision_lights} tagged light(s) exist."),
            });
        }
        if has(&["spawn", "start", "player", "بازیکن", "شروع", "نقطه"]) {
            checks.push(VisionCritiqueCheck {
                id: "room_spawn".into(),
                passed: vision_spawns >= 1,
                label_fa: "نقطهٔ شروع".into(),
                label_en: "Spawn point".into(),
                detail_fa: format!("{vision_spawns} نقطهٔ شروع ساخته شده."),
                detail_en: format!("{vision_spawns} signed spawn point(s) exist."),
            });
        }
    } else {
        if has(&["platform", "سکو"]) {
            checks.push(VisionCritiqueCheck {
                id: "platform".into(),
                passed: vision_boxes >= 1,
                label_fa: "سکوی خواسته‌شده".into(),
                label_en: "Requested platform".into(),
                detail_fa: format!("{vision_boxes} جسم نشانه‌دار ساخته شده."),
                detail_en: format!("{vision_boxes} tagged object(s) exist."),
            });
        }
        if has(&["light", "نور", "چراغ"]) {
            checks.push(VisionCritiqueCheck {
                id: "light".into(),
                passed: vision_lights >= 1,
                label_fa: "نور خواسته‌شده".into(),
                label_en: "Requested light".into(),
                detail_fa: format!("{vision_lights} نور نشانه‌دار ساخته شده."),
                detail_en: format!("{vision_lights} tagged light(s) exist."),
            });
        }
        if has(&["spawn", "start", "player", "بازیکن", "شروع", "نقطه"]) {
            checks.push(VisionCritiqueCheck {
                id: "spawn".into(),
                passed: vision_spawns >= 1,
                label_fa: "نقطهٔ شروع".into(),
                label_en: "Spawn point".into(),
                detail_fa: format!("{vision_spawns} نقطهٔ شروع ساخته شده."),
                detail_en: format!("{vision_spawns} tagged spawn(s) exist."),
            });
        }
        if has(&["terrain", "زمین"]) {
            let has_terrain = project
                .scenes
                .first()
                .map(|s| s.terrain.is_some())
                .unwrap_or(false);
            checks.push(VisionCritiqueCheck {
                id: "terrain".into(),
                passed: has_terrain,
                label_fa: "زمین ساخته‌شده".into(),
                label_en: "Terrain created".into(),
                detail_fa: if has_terrain {
                    "زمین در IR هست.".into()
                } else {
                    "هنوز زمینی ساخته نشده.".into()
                },
                detail_en: if has_terrain {
                    "Terrain exists in IR.".into()
                } else {
                    "No terrain has been created yet.".into()
                },
            });
        }
        if checks.is_empty() {
            checks.push(VisionCritiqueCheck {
                id: "any_change".into(),
                passed: vision_boxes + vision_lights + vision_spawns >= 1,
                label_fa: "تغییر نشانه‌دار در صحنه".into(),
                label_en: "Tagged scene change".into(),
                detail_fa: "حداقل یک جسم با ابزار صحنه ساخته شده.".into(),
                detail_en: "At least one object was created by the scene tools.".into(),
            });
        }
    }
    let shot_ok = screenshot_bytes > 5000 && !screenshot_hash.is_empty();
    checks.push(VisionCritiqueCheck {
        id: "screenshot".into(),
        passed: shot_ok,
        label_fa: "عکس واقعی و غیرخالی".into(),
        label_en: "Real non-empty screenshot".into(),
        detail_fa: format!("حجم عکس {screenshot_bytes} بایت و هش آن ثبت شد."),
        detail_en: format!("Screenshot is {screenshot_bytes} bytes with recorded hash."),
    });
    checks.push(VisionCritiqueCheck {
        id: "budget".into(),
        passed: crate::validate::validate_project(project)
            .iter()
            .all(|i| i.code != "OVER_BUDGET_TRIANGLES"),
        label_fa: "داخل بودجهٔ پریست".into(),
        label_en: "Within preset budget".into(),
        detail_fa: "تعداد مثلث‌ها از سقف پریست فعلی رد نشده.".into(),
        detail_en: "Triangle count stays under the active preset budget.".into(),
    });
    let passed = checks.iter().all(|c| c.passed);
    let failed_fa: Vec<String> = checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| c.label_fa.clone())
        .collect();
    let failed_en: Vec<String> = checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| c.label_en.clone())
        .collect();
    crate::agent::VisionCritique {
        passed,
        checks,
        critique_fa: if passed {
            "همهٔ موارد چک‌لیست دید درست‌اند؛ حلقه می‌تونه همین‌جا تموم بشه.".into()
        } else {
            format!("این موارد هنوز درست نیستند: {}.", failed_fa.join("، "))
        },
        critique_en: if passed {
            "All vision checklist items pass; the loop can stop here.".into()
        } else {
            format!("These checks still need work: {}.", failed_en.join(", "))
        },
    }
}

/// Stage 32 permission tier for any catalogue or scene tool id.
pub fn tool_tier(tool_id: &str) -> &'static str {
    match tool_id {
        // read-only / inspection tools
        "agent_validate_plan"
        | "agent_validate_loudness"
        | "audio_validate_loudness"
        | "vfx_budget_check"
        | "platformer_validate_reachability"
        | "adventure_validate_story"
        | "coop_validate"
        | "cutscene_validate_targets"
        | "vision_capture"
        | "agent_chat_transcript_export"
        | "terrain_reachability"
        | "preview_asset"
        | "graph_read"
        | "code_read"
        | "material_graph_read"
        | "accessibility_check"
        | "run_bots"
        | "security_check"
        | "search_assets" => return "read",
        // paid / model-spend actions
        "agent_plan_request" | "vision_loop" | "agent_vision" | "agent_plan" | "play_test" => {
            return "spend"
        }
        // inner workflow control stays edit
        "agent_control_plan" => return "edit",
        _ => {}
    }
    if tool_id.starts_with("search_")
        || tool_id.starts_with("inspect")
        || tool_id.contains("validate")
        || tool_id.contains("budget_check")
        || tool_id.contains("budget-report")
        || tool_id == "vision_viewpoints"
    {
        return "read";
    }
    if tool_id.starts_with("download")
        || tool_id.starts_with("install")
        || tool_id.starts_with("import_")
        || tool_id.contains("download_install")
        || tool_id == "agent_chat_transcript"
    {
        return "download_install";
    }
    if tool_id.starts_with("delete")
        || tool_id.starts_with("remove")
        || tool_id.starts_with("clear")
        || tool_id.contains("_delete")
        || tool_id.contains("_remove")
        || tool_id.contains("_clear")
        || tool_id == "generate_terrain"
        || tool_id == "generate_city"
        || tool_id == "generate_forest"
        || tool_id == "generate_rooms"
    {
        return "destructive";
    }
    // Scene tool registry entries and workflow edit tools.
    match tool_id {
        "place_box" | "move_entity" | "rotate_entity" | "scale_entity" | "set_material"
        | "place_light" | "place_camera" | "place_spawn" => "edit",
        _ => "edit",
    }
}

pub fn tier_permission_allows(permissions: &crate::agent::AgentPermissions, tier: &str) -> bool {
    permissions.allows(tier)
}

pub fn tier_label_fa(tier: &str) -> &'static str {
    match tier {
        "read" => "فقط خواندن",
        "edit" => "ویرایش صحنه",
        "download_install" => "دانلود و نصب دارایی",
        "destructive" => "تغییر مخرب یا پاک‌کردن",
        "spend" => "مصرف توکن/هزینه",
        _ => "نامشخص",
    }
}

pub fn tier_label_en(tier: &str) -> &'static str {
    match tier {
        "read" => "Read only",
        "edit" => "Scene editing",
        "download_install" => "Asset download/install",
        "destructive" => "Destructive or delete change",
        "spend" => "Token/cost spend",
        _ => "Unknown",
    }
}

/// Classifies a list of command kinds into the strictest permission tier.
pub fn commands_tier(command_kinds: &[String]) -> &'static str {
    let mut tier = "edit";
    for kind in command_kinds {
        let t = tool_tier(kind);
        let rank = |x: &str| match x {
            "read" => 0,
            "edit" => 1,
            "spend" => 2,
            "download_install" => 3,
            "destructive" => 4,
            _ => 1,
        };
        if rank(t) > rank(tier) {
            tier = t;
        }
        if kind.contains("delete")
            || kind.contains("remove")
            || kind.contains("clear")
            || kind == "terrainGenerate"
        {
            tier = "destructive";
        }
        if kind == "installAsset" || kind == "setPlugins" {
            tier = "download_install";
        }
    }
    tier
}
