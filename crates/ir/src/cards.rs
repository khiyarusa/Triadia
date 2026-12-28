//! Stage 15 behavior cards: typed card library, starter recipes, validation
//! with human fa/en errors and deterministic stack construction.

use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const CARD_RECIPE_SCHEMA: &str = "triadia-card-recipe-v1";
pub const MAX_CARDS_PER_STACK: usize = 32;
pub const MAX_CARDS_PER_PROJECT: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardParamDef {
    pub name: String,
    pub kind: String,
    pub required: bool,
    pub default: Value,
    pub description_fa: String,
    pub description_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardTypeDef {
    pub card_type: String,
    /// trigger | condition | action
    pub role: String,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
    pub icon: String,
    pub params: Vec<CardParamDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StarterRecipe {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
    pub card_kind: String,
    pub cards: Vec<CardDef>,
}

fn p(name: &str, kind: &str, required: bool, default: Value, fa: &str, en: &str) -> CardParamDef {
    CardParamDef {
        name: name.into(),
        kind: kind.into(),
        required,
        default,
        description_fa: fa.into(),
        description_en: en.into(),
        min: None,
        max: None,
        options: Vec::new(),
    }
}

fn ranged(mut d: CardParamDef, min: f64, max: f64) -> CardParamDef {
    d.min = Some(min);
    d.max = Some(max);
    d
}

fn enumed(mut d: CardParamDef, opts: &[&str]) -> CardParamDef {
    d.options = opts.iter().map(|s| s.to_string()).collect();
    d
}

#[allow(clippy::too_many_arguments)]
fn card(
    card_type: &str,
    role: &str,
    name_fa: &str,
    name_en: &str,
    description_fa: &str,
    description_en: &str,
    icon: &str,
    params: Vec<CardParamDef>,
) -> CardTypeDef {
    CardTypeDef {
        card_type: card_type.into(),
        role: role.into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        description_fa: description_fa.into(),
        description_en: description_en.into(),
        icon: icon.into(),
        params,
    }
}

pub fn card_library() -> Vec<CardTypeDef> {
    vec![
        // ---- Triggers ----
        card("on_start", "trigger", "وقتی بازی شروع شد", "When the game starts",
            "همین اول کار، وقتی صحنه آماده شد اجرا می‌شه.", "Runs once the scene is ready at start.", "▶", vec![]),
        card("on_tick", "trigger", "هر فریم / هر چند ثانیه", "Every frame / interval",
            "با فاصلهٔ صفر هر فریم اجرا می‌شه؛ فاصلهٔ بیشتر سبک‌تره.", "Zero runs every frame; a positive interval is lighter.", "↻", vec![
            ranged(p("interval", "number", false, json!(0.0), "فاصلهٔ ثانیه (صفر یعنی هر فریم)", "Interval seconds (0 = every frame)"), 0.0, 60.0),
        ]),
        card("on_timer", "trigger", "وقتی زمان تموم شد", "When the timer ends",
            "بعد از چند ثانیه (و اگه «یک‌بار» خاموش باشه هر چند ثانیه) اجرا می‌شه.", "Fires after a delay and repeats unless Run once is on.", "⏱", vec![
            ranged(p("seconds", "number", true, json!(1.0), "زمان انتظار (ثانیه)", "Delay in seconds"), 0.05, 3600.0),
        ]),
        card("on_area_enter", "trigger", "وقتی کسی وارد محدوده شد", "When something enters the area",
            "با برخورد بازیکن یا جسم فیلترشده اجرا می‌شه؛ اگه جسم ناحیه نداشته باشه خودکار ناحیهٔ کروی می‌سازه.", "Fires when the filtered body enters the area; adds a sphere area automatically if the node has none.", "◎", vec![
            p("filter", "text", false, json!("player"), "گروه یا نام جسم (خالی یعنی همه)", "Body group or name (empty = any)"),
            ranged(p("radius", "number", false, json!(1.0), "شعاع ناحیهٔ خودکار (متر)", "Auto-area radius (m)"), 0.1, 50.0),
        ]),
        card("on_input", "trigger", "وقتی کلید خاصی زده شد", "When an input is pressed",
            "با فشردن یک عمل ورودی (مثل jump یا interact) اجرا می‌شه.", "Fires when an input action (such as jump or interact) is pressed.", "⌨", vec![
            p("action", "text", true, json!("interact"), "نام عمل ورودی", "Input action name"),
        ]),
        card("on_interact", "trigger", "وقتی بازیکن تعامل کرد", "When the player interacts",
            "اگه بازیکن کنار جسم باشه و کلید تعامل زده بشه اجرا می‌شه.", "Fires when the player is close enough and presses interact.", "✋", vec![
            p("action", "text", false, json!("interact"), "نام عمل ورودی", "Input action name"),
            ranged(p("max_distance", "number", false, json!(3.0), "حداکثر فاصله (متر)", "Maximum distance (m)"), 0.5, 30.0),
        ]),
        card("on_signal", "trigger", "وقتی سیگنال آمد", "On a custom signal",
            "وقتی کارت دیگری سیگنالی با همین اسم بفرسته اجرا می‌شه.", "Fires when another card emits a signal with this name.", "⚡", vec![
            p("signal_name", "text", true, json!("custom"), "اسم سیگنال", "Signal name"),
        ]),
        card("on_damaged", "trigger", "وقتی آسیب دید", "When damaged",
            "وقتی این جسم آسیب می‌بیند اجرا می‌شود؛ کارت‌های «کاهش آسیب» می‌توانند جلوی بخشی از آسیب را بگیرند.", "Runs when this entity takes damage; mitigation cards can intercept part of the damage.", "🛡", vec![
            p("damage_type", "text", false, json!(""), "نوع آسیب (خالی یعنی همه)", "Damage type (empty = any)"),
            ranged(p("min_amount", "number", false, json!(0.0), "حداقل آسیب", "Minimum amount"), 0.0, 100000.0),
        ]),
        card("on_variable_changed", "trigger", "وقتی متغیر عوض شد", "When a variable changes",
            "وقتی مقدار یک متغیر عوض شد (با شرط اختیاری عددی) اجرا می‌شه.", "Fires when a variable changes (with an optional numeric check).", "Δ", vec![
            p("variable", "variable", true, json!("state"), "نام متغیر", "Variable name"),
            enumed(p("op", "enum", true, json!("gte"), "عملگر مقایسه", "Comparison"), &["eq", "ne", "gt", "gte", "lt", "lte"]),
            p("value", "number", true, json!(1.0), "مقدار مقایسه", "Compare value"),
        ]),
        // ---- Conditions ----
        card("always", "condition", "همیشه", "Always",
            "همیشه درست است؛ برای وقتی شرط خاصی لازم نیست.", "Always true; use when no extra check is needed.", "✓", vec![]),
        card("var_cmp", "condition", "مقایسهٔ متغیر", "Compare a variable",
            "مقدار یک متغیر عددی را با عدد مقایسه می‌کند.", "Compares a numeric variable against a value.", "≡", vec![
            p("variable", "variable", true, json!("score"), "نام متغیر", "Variable name"),
            enumed(p("op", "enum", true, json!("gte"), "عملگر", "Operator"), &["eq", "ne", "gt", "gte", "lt", "lte"]),
            p("value", "number", true, json!(1.0), "مقدار مقایسه", "Value to compare"),
        ]),
        card("score_gte", "condition", "امتیاز حداقل", "Score at least",
            "وقتی امتیاز بازیکن به این عدد رسیده باشد.", "True when the player's score is at least this value.", "★", vec![
            ranged(p("value", "number", true, json!(1.0), "حداقل امتیاز", "Minimum score"), 0.0, 1_000_000.0),
        ]),
        card("entity_tag", "condition", "جسم این برچسب را دارد", "Entity has tag",
            "بررسی می‌کند جسم هدف یکی از برچسب‌های IR را دارد.", "Checks whether the target entity carries an IR tag.", "🏷", vec![
            p("entity", "entity_ref", true, json!(""), "جسم", "Entity"),
            p("tag", "text", true, json!("quest"), "برچسب", "Tag"),
        ]),
        card("distance_less", "condition", "فاصله کمتر از", "Distance under",
            "فاصلهٔ این جسم تا جسم دیگر از حد مشخص کمتر است.", "Checks the distance between this entity and another.", "↔", vec![
            p("entity", "entity_ref", true, json!(""), "جسم دیگر", "Other entity"),
            ranged(p("meters", "number", true, json!(3.0), "فاصله (متر)", "Distance (m)"), 0.1, 200.0),
        ]),
        card("health_below", "condition", "جان کمتر از", "Health below",
            "وقتی جان بازیکن از این عدد کمتر باشد.", "True when the player's health is below this value.", "♥", vec![
            ranged(p("value", "number", true, json!(30.0), "حد جان", "Health threshold"), 0.0, 1000.0),
        ]),
        card("is_grounded", "condition", "روی زمین است", "Is grounded",
            "وقتی بازیکن پایش روی زمین باشد.", "True when the player is standing on the floor.", "▁", vec![]),
        card("switch_on", "condition", "کلید روشن است", "Switch is on",
            "وقتی وضعیت کلید جسم هدف روشن باشد.", "True when the target entity's switch state is on.", "🔘", vec![
            p("entity", "entity_ref", false, json!(""), "جسم کلید (خالی یعنی خودش)", "Switch entity (empty = self)"),
        ]),
        // ---- Actions ----
        card("add_score", "action", "امتیاز اضافه کن", "Add score",
            "به امتیاز بازیکن اضافه یا کم می‌کند.", "Adds to (or subtracts from) the player's score.", "＋", vec![
            ranged(p("value", "number", true, json!(1.0), "مقدار", "Amount"), -100000.0, 100000.0),
        ]),
        card("collect_self", "action", "جمع‌کردنی: امتیاز و حذف", "Collect self",
            "امتیاز می‌دهد و جسم را از صحنه برمی‌دارد.", "Awards score and removes this entity from the scene.", "★", vec![
            ranged(p("value", "number", false, json!(1.0), "امتیاز", "Score"), -100000.0, 100000.0),
        ]),
        card("damage_player", "action", "به بازیکن آسیب بزن", "Damage player",
            "از جان بازیکن کم می‌کند و رویداد آسیب می‌فرستد.", "Reduces player health and emits a damage event.", "✖", vec![
            ranged(p("amount", "number", true, json!(10.0), "میزان آسیب", "Damage amount"), 1.0, 1000.0),
        ]),
        card("heal_player", "action", "جان بازیکن را زیاد کن", "Heal player",
            "به جان بازیکن اضافه می‌کند (حداکثر ۱۰۰).", "Restores player health up to 100.", "✚", vec![
            ranged(p("amount", "number", true, json!(10.0), "میزان درمان", "Heal amount"), 1.0, 1000.0),
        ]),
        card("launch_player", "action", "پرش/پرتاب بازیکن", "Launch player",
            "به سرعت بازیکن ضربه می‌زند؛ برای چشمهٔ پرش یا پد خوبه.", "Adds an impulse to the player's velocity for jump pads.", "⇧", vec![
            p("impulse_x", "number", false, json!(0.0), "ضربه X", "Impulse X"),
            p("impulse_y", "number", false, json!(7.0), "ضربه Y", "Impulse Y"),
            p("impulse_z", "number", false, json!(0.0), "ضربه Z", "Impulse Z"),
        ]),
        card("teleport_player", "action", "انتقال بازیکن", "Teleport player",
            "بازیکن را به مکان مشخص می‌برد.", "Moves the player to a position.", "➜", vec![
            p("x", "number", false, json!(0.0), "X", "X"),
            p("y", "number", false, json!(1.0), "Y", "Y"),
            p("z", "number", false, json!(0.0), "Z", "Z"),
        ]),
        card("respawn_player", "action", "شروع دوبارهٔ بازیکن", "Respawn player",
            "بازیکن را به آخرین نقطهٔ شروع برمی‌گرداند.", "Sends the player back to the last checkpoint/spawn.", "↺", vec![]),
        card("spawn_entity", "action", "ساختن نمونه از جسم", "Spawn entity",
            "از یک جسم قالب توی صحنه کپی می‌سازد. جسم قالب نباید خود همین جسم باشد.", "Copies a template entity into the scene; the template must not be this entity.", "⧉", vec![
            p("entity", "entity_ref", true, json!(""), "جسم قالب", "Template entity"),
            p("offset_x", "number", false, json!(0.0), "جابه‌جایی X", "Offset X"),
            p("offset_y", "number", false, json!(0.0), "جابه‌جایی Y", "Offset Y"),
            p("offset_z", "number", false, json!(0.0), "جابه‌جایی Z", "Offset Z"),
        ]),
        card("start_timer", "action", "شروع تایمر", "Start timer",
            "بعد از این زمان سیگنال تایمر می‌فرستد.", "Emits a timer signal after a delay.", "⏱", vec![
            p("timer_id", "text", true, json!("timer"), "شناسهٔ تایمر", "Timer id"),
            ranged(p("seconds", "number", true, json!(2.0), "زمان (ثانیه)", "Seconds"), 0.05, 3600.0),
        ]),
        card("open_door", "action", "باز کردن در", "Open door",
            "جسم در را پنهان و غیرفعال می‌کند؛ خالی بذاری خود همین جسم.", "Hides and disables the door entity; empty targets self.", "🚪", vec![
            p("entity", "entity_ref", false, json!(""), "جسم در", "Door entity"),
        ]),
        card("close_door", "action", "بستن در", "Close door",
            "جسم در را دوباره نشان می‌دهد.", "Shows the door entity again.", "🚪", vec![
            p("entity", "entity_ref", false, json!(""), "جسم در", "Door entity"),
        ]),
        card("toggle_switch", "action", "کلید را عوض کن", "Toggle switch",
            "وضعیت روشن/خاموش کلید را برعکس می‌کند.", "Flips the target entity's switch state.", "🔘", vec![
            p("entity", "entity_ref", false, json!(""), "جسم کلید (خالی یعنی خودش)", "Switch entity (empty = self)"),
        ]),
        card("set_switch", "action", "کلید را تنظیم کن", "Set switch",
            "کلید را روشن یا خاموش می‌کند.", "Sets the target entity's switch state.", "🔘", vec![
            p("entity", "entity_ref", false, json!(""), "جسم کلید (خالی یعنی خودش)", "Switch entity (empty = self)"),
            p("on", "bool", false, json!(true), "روشن باشد", "On"),
        ]),
        card("show_dialogue", "action", "نمایش دیالوگ", "Show dialogue",
            "پیام کوتاه دوزبانه نشان می‌دهد (نمایشی پایه).", "Shows a short bilingual message (dialogue stub).", "💬", vec![
            p("text_fa", "text", true, json!("سلام!"), "متن فارسی", "Persian text"),
            p("text_en", "text", true, json!("Hello!"), "English text", "English text"),
            ranged(p("seconds", "number", false, json!(2.0), "مدت (ثانیه)", "Seconds"), 0.5, 20.0),
        ]),
        card("win_game", "action", "برد بازی", "Win game",
            "پیام برد را نشان می‌دهد.", "Shows the win message.", "🏁", vec![]),
        card("lose_game", "action", "باخت بازی", "Lose game",
            "پیام باخت را نشان می‌دهد.", "Shows the lose message.", "☠", vec![]),
        card("move_entity", "action", "جابه‌جایی جسم", "Move entity",
            "جسم را در مدت مشخص به مکان تازه می‌برد.", "Smoothly moves an entity to a new position.", "➜", vec![
            p("entity", "entity_ref", true, json!(""), "جسم", "Entity"),
            p("x", "number", false, json!(0.0), "X", "X"),
            p("y", "number", false, json!(0.0), "Y", "Y"),
            p("z", "number", false, json!(0.0), "Z", "Z"),
            ranged(p("seconds", "number", false, json!(1.0), "مدت (ثانیه)", "Seconds"), 0.05, 60.0),
        ]),
        card("patrol_entity", "action", "گشت‌زنی جسم", "Patrol entity",
            "جسم بین دو نقطه جلو و عقب می‌رود (خالی یعنی خودش).", "Moves the entity back and forth between two points (empty = self).", "↔", vec![
            p("entity", "entity_ref", false, json!(""), "جسم (خالی یعنی خودش)", "Entity (empty = self)"),
            p("x", "number", false, json!(3.0), "مسافت X", "Travel X"),
            p("y", "number", false, json!(0.0), "مسافت Y", "Travel Y"),
            p("z", "number", false, json!(0.0), "مسافت Z", "Travel Z"),
            ranged(p("speed", "number", false, json!(1.5), "سرعت", "Speed"), 0.05, 50.0),
            ranged(p("pause", "number", false, json!(1.0), "توقف (ثانیه)", "Pause (s)"), 0.0, 60.0),
        ]),
        card("enemy_ai_brain", "action", "تنظیم مغز دشمن", "Tune enemy AI",
            "نوع دشمن، سرعت، حس‌ها و سختی هوش مصنوعی جسم دشمن را تنظیم می‌کند.", "Configures the enemy archetype, speeds, senses and difficulty on an enemy entity.", "🧠", vec![
            enumed(p("archetype", "enum", false, json!("patroller"), "نوع دشمن", "Enemy archetype"), &["patroller", "chaser", "guard", "ranged"]),
            ranged(p("speed", "number", false, json!(2.0), "سرعت گشت", "Patrol speed"), 0.1, 20.0),
            ranged(p("chase_speed", "number", false, json!(3.6), "سرعت تعقیب", "Chase speed"), 0.1, 20.0),
            ranged(p("patrol_wait_secs", "number", false, json!(1.0), "توقف بین نقطه‌ها", "Patrol wait"), 0.0, 60.0),
            ranged(p("sight_radius", "number", false, json!(12.0), "شعاع دید", "Sight radius"), 1.0, 100.0),
            ranged(p("sight_cone_deg", "number", false, json!(70.0), "زاویهٔ دید", "Sight cone"), 10.0, 180.0),
            ranged(p("hearing_radius", "number", false, json!(6.0), "شعاع شنوایی", "Hearing radius"), 0.0, 50.0),
            ranged(p("memory_secs", "number", false, json!(4.0), "مدت حافظه", "Memory"), 0.0, 60.0),
            ranged(p("reaction_secs", "number", false, json!(0.45), "زمان واکنش", "Reaction time"), 0.0, 10.0),
            ranged(p("accuracy", "number", false, json!(0.8), "دقت", "Accuracy"), 0.0, 1.0),
            ranged(p("damage", "number", false, json!(10.0), "آسیب", "Damage"), 0.0, 1000.0),
            ranged(p("attack_range", "number", false, json!(1.7), "برد حمله", "Attack range"), 0.2, 50.0),
            ranged(p("attack_cooldown", "number", false, json!(1.4), "فاصلهٔ حمله", "Attack cooldown"), 0.1, 60.0),
        ]),
        card("mitigate_damage", "action", "کاهش آسیب", "Mitigate damage",
            "مقدار ثابت یا درصدی از آسیب دریافتی را در همان لحظه کم می‌کند (داخل کارت «وقتی آسیب دید»).", "Reduces incoming damage by a flat amount and/or percentage inside a When damaged stack.", "🛡", vec![
            ranged(p("amount", "number", false, json!(0.0), "کاهش ثابت", "Flat reduction"), 0.0, 100000.0),
            ranged(p("percent", "number", false, json!(25.0), "کاهش درصدی", "Percent reduction"), 0.0, 100.0),
        ]),
        card("set_var", "action", "تنظیم متغیر", "Set variable",
            "یک متغیر عددی را مقدار می‌دهد.", "Sets a numeric variable.", "=", vec![
            p("variable", "variable", true, json!("state"), "نام متغیر", "Variable name"),
            p("value", "number", true, json!(1.0), "مقدار", "Value"),
        ]),
        card("add_var", "action", "اضافه به متغیر", "Add to variable",
            "به یک متغیر عددی اضافه یا کم می‌کند.", "Adds to a numeric variable.", "±", vec![
            p("variable", "variable", true, json!("state"), "نام متغیر", "Variable name"),
            p("delta", "number", true, json!(1.0), "تغییر", "Delta"),
        ]),
        card("play_sound", "action", "پخش صدا", "Play sound",
            "یک دارایی صوتی پروژه را پخش می‌کند.", "Plays a project audio asset.", "♪", vec![
            p("asset_id", "asset_ref", true, json!(""), "دارایی صدا", "Audio asset"),
        ]),
        card("play_animation", "action", "پخش انیمیشن", "Play animation",
            "انیمیشن جسم را (اگه AnimationPlayer داشته باشد) پخش می‌کند.", "Plays an animation on the entity if it has an AnimationPlayer.", "▶", vec![
            p("entity", "entity_ref", true, json!(""), "جسم", "Entity"),
            p("name", "text", true, json!("default"), "نام انیمیشن", "Animation name"),
        ]),
        card("emit_signal", "action", "فرستادن سیگنال", "Emit signal",
            "سیگنال سفارشی می‌فرستد تا کارت‌های دیگر اجرا بشن.", "Emits a custom signal for other stacks.", "⚡", vec![
            p("signal_name", "text", true, json!("custom"), "اسم سیگنال", "Signal name"),
        ]),
        card("start_cutscene", "action", "شروع صحنهٔ سینمایی", "Start cutscene",
            "صحنهٔ سینمایی انتخاب‌شده را از تایم‌لاین پخش می‌کند و در پایان اثرهایش را یک‌بار اعمال می‌کند.", "Starts the selected cutscene on its timeline and applies its end effects exactly once.", "🎬", vec![
            p("cutscene_id", "text", true, json!("intro-cutscene"), "شناسهٔ صحنهٔ سینمایی", "Cutscene id"),
        ]),
    ]
}

pub fn card_def(card_type: &str) -> Option<CardTypeDef> {
    card_library()
        .into_iter()
        .find(|c| c.card_type == card_type)
}

pub fn card_default_params(card_type: &str) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    if let Some(def) = card_def(card_type) {
        for p in def.params {
            out.insert(p.name, p.default);
        }
    }
    out
}

fn template_card(card_type: &str, params: &[(&str, Value)]) -> CardDef {
    let mut merged = card_default_params(card_type);
    for (k, v) in params {
        merged.insert((*k).to_string(), v.clone());
    }
    CardDef {
        id: String::new(),
        card_type: card_type.into(),
        params: merged,
        enabled: true,
        breakpoint: false,
    }
}

pub fn starter_recipes() -> Vec<StarterRecipe> {
    let recipe = |id: &str,
                  name_fa: &str,
                  name_en: &str,
                  desc_fa: &str,
                  desc_en: &str,
                  card_kind: &str,
                  cards: Vec<CardDef>| StarterRecipe {
        id: id.into(),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        description_fa: desc_fa.into(),
        description_en: desc_en.into(),
        card_kind: card_kind.into(),
        cards,
    };
    vec![
        recipe(
            "collect_coin",
            "جمع کردن سکه",
            "Collect a coin",
            "با برخورد بازیکن، امتیاز اضافه می‌شه و سکه برداشته می‌شه.",
            "Adds score and removes the coin when the player touches it.",
            "collectible",
            vec![
                template_card("on_area_enter", &[("filter", json!("player"))]),
                template_card("collect_self", &[("value", json!(1))]),
            ],
        ),
        recipe(
            "goal_win",
            "برد با رسیدن به پرچم",
            "Win at the goal",
            "وقتی بازیکن به پرچم رسید، مرحله تموم می‌شه.",
            "Ends the level with a win when the player reaches the flag.",
            "goal_win",
            vec![
                template_card("on_area_enter", &[("filter", json!("player"))]),
                template_card("win_game", &[]),
            ],
        ),
        recipe(
            "jump_pad",
            "پد پرش",
            "Jump pad",
            "وقتی بازیکن وارد محدوده شد، به بالا پرت می‌شه.",
            "Launches the player upward when they enter the area.",
            "card_stack",
            vec![
                template_card(
                    "on_area_enter",
                    &[("filter", json!("player")), ("radius", json!(1.2))],
                ),
                template_card("launch_player", &[("impulse_y", json!(8.0))]),
            ],
        ),
        recipe(
            "damage_hazard",
            "خطر آسیب و برگشت",
            "Hazard damage and respawn",
            "برخورد با این جسم به بازیکن آسیب می‌زنه و برش می‌گردونه.",
            "Damages the player and respawns them on touch.",
            "card_stack",
            vec![
                template_card(
                    "on_area_enter",
                    &[("filter", json!("player")), ("radius", json!(1.0))],
                ),
                template_card("damage_player", &[("amount", json!(20.0))]),
                template_card("respawn_player", &[]),
            ],
        ),
        recipe(
            "heal_zone",
            "ناحیهٔ درمان",
            "Healing zone",
            "هر ۳ ثانیه اگه جان بازیکن کم باشه کمی درمانش می‌کنه.",
            "Heals the player every 3 seconds when health is below full.",
            "card_stack",
            vec![
                template_card("on_timer", &[("seconds", json!(3.0))]),
                template_card("health_below", &[("value", json!(100.0))]),
                template_card("heal_player", &[("amount", json!(10.0))]),
            ],
        ),
        recipe(
            "patrol_enemy",
            "گشت دشمن (ساده)",
            "Enemy patrol (simple)",
            "دشمن از اول بازی بین دو نقطه جلو و عقب می‌ره.",
            "Moves the enemy back and forth between two points from the start.",
            "card_stack",
            vec![
                template_card("on_start", &[]),
                template_card(
                    "patrol_entity",
                    &[
                        ("x", json!(3.0)),
                        ("speed", json!(1.5)),
                        ("pause", json!(1.0)),
                    ],
                ),
            ],
        ),
        recipe(
            "timer_door",
            "در با تایمر",
            "Timed door",
            "بعد از ۱٫۵ ثانیه در باز (پنهان) می‌شه.",
            "Opens (hides) the door after 1.5 seconds.",
            "card_stack",
            vec![
                template_card("on_timer", &[("seconds", json!(1.5))]),
                template_card("open_door", &[("entity", json!(""))]),
            ],
        ),
        recipe(
            "switch_toggle",
            "کلید روشن/خاموش",
            "Toggle switch",
            "هر بار بازیکن وارد محدوده شد، کلید عوض می‌شه.",
            "Flips the switch each time the player enters the area.",
            "card_stack",
            vec![
                template_card(
                    "on_area_enter",
                    &[("filter", json!("player")), ("radius", json!(1.0))],
                ),
                template_card("toggle_switch", &[("entity", json!(""))]),
                template_card(
                    "show_dialogue",
                    &[
                        ("text_fa", json!("کلید عوض شد")),
                        ("text_en", json!("Switch toggled")),
                        ("seconds", json!(1.0)),
                    ],
                ),
            ],
        ),
        recipe(
            "dialogue_intro",
            "دیالوگ شروع بازی",
            "Intro dialogue",
            "همین اول بازی یک پیام کوتاه دوزبانه نشون می‌ده.",
            "Shows a short bilingual message when the game starts.",
            "card_stack",
            vec![
                template_card("on_start", &[]),
                template_card(
                    "show_dialogue",
                    &[
                        ("text_fa", json!("به بازی خوش آمدی!")),
                        ("text_en", json!("Welcome to the game!")),
                        ("seconds", json!(2.0)),
                    ],
                ),
            ],
        ),
        recipe(
            "lose_trap",
            "تلهٔ باخت",
            "Lose trap",
            "وقتی بازیکن وارد تله شد، پیام باخت نشون داده می‌شه.",
            "Shows the lose message when the player enters the trap.",
            "card_stack",
            vec![
                template_card(
                    "on_area_enter",
                    &[("filter", json!("player")), ("radius", json!(1.0))],
                ),
                template_card("lose_game", &[]),
            ],
        ),
    ]
}

pub fn recipe(id: &str) -> Option<StarterRecipe> {
    starter_recipes().into_iter().find(|r| r.id == id)
}

pub fn build_recipe_behavior(
    recipe_id: &str,
    target_node_id: &str,
    seed: &str,
) -> Option<BehaviorDef> {
    let r = recipe(recipe_id)?;
    let behavior_id = crate::templates::stable_id(
        "card-recipe",
        &format!("{recipe_id}:{target_node_id}:{seed}"),
    );
    let cards: Vec<CardDef> = r
        .cards
        .into_iter()
        .enumerate()
        .map(|(i, mut c)| {
            c.id = format!("{behavior_id}:c{}", i + 1);
            c
        })
        .collect();
    let once = cards
        .first()
        .map(|c| c.card_type == "on_start")
        .unwrap_or(false);
    Some(BehaviorDef {
        id: behavior_id,
        target_node_id: target_node_id.to_string(),
        card_kind: r.card_kind,
        params: BTreeMap::new(),
        sentence_fa: r.description_fa,
        sentence_en: r.description_en,
        cards,
        enabled: true,
        once,
        cooldown_secs: 0.0,
        priority: 0,
    })
}

pub fn has_card_stacks(project: &Project) -> bool {
    project.behaviors.iter().any(|b| !b.cards.is_empty())
}

fn label<'a>(s: &'a str, fallback: &'a str) -> &'a str {
    if s.trim().is_empty() {
        fallback
    } else {
        s
    }
}

fn issue(
    severity: IssueSeverity,
    code: &str,
    behavior: &BehaviorDef,
    card_id: Option<&str>,
    path: String,
    fa: String,
    en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity,
        code: code.into(),
        node_id: Some(behavior.target_node_id.clone()),
        path,
        message_fa: fa,
        message_en: en,
    }
    .with_card(behavior, card_id)
}

trait CardIssueExt {
    fn with_card(self, behavior: &BehaviorDef, card_id: Option<&str>) -> ValidationIssue;
}
impl CardIssueExt for ValidationIssue {
    fn with_card(self, _behavior: &BehaviorDef, _card_id: Option<&str>) -> ValidationIssue {
        // Card id is embedded in path/code messages for UI highlight.
        self
    }
}

fn valid_variable(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn value_for_param(card: &CardDef, name: &str) -> Option<Value> {
    match card.params.get(name) {
        Some(Value::Null) => None,
        Some(v) => Some(v.clone()),
        None => None,
    }
}

pub fn validate_behavior_cards(project: &Project) -> Vec<ValidationIssue> {
    validate_cards(project)
}

pub fn validate_cards(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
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
    let asset_ids: BTreeSet<&str> = project.assets.iter().map(|a| a.id.as_str()).collect();
    let mut total_cards = 0usize;
    for behavior in &project.behaviors {
        if behavior.cards.is_empty() {
            continue;
        }
        total_cards += behavior.cards.len();
        if !behavior.enabled {
            continue;
        }
        if behavior.cards.len() > MAX_CARDS_PER_STACK {
            issues.push(issue(
                IssueSeverity::Error,
                "CARD_STACK_TOO_LONG",
                behavior,
                None,
                format!("behaviors[{}].cards", behavior.id),
                format!(
                    "دفتر کارت «{}» {} کارت داره؛ حداکثر {} کارت در هر دفتر مجازه.",
                    label(&behavior.sentence_fa, &behavior.id),
                    behavior.cards.len(),
                    MAX_CARDS_PER_STACK
                ),
                format!(
                    "Card stack \"{}\" has {} cards; at most {} cards are allowed per stack.",
                    label(&behavior.sentence_en, &behavior.id),
                    behavior.cards.len(),
                    MAX_CARDS_PER_STACK
                ),
            ));
        }
        if !behavior.cooldown_secs.is_finite()
            || behavior.cooldown_secs < 0.0
            || behavior.cooldown_secs > 3600.0
        {
            issues.push(issue(
                IssueSeverity::Error,
                "CARD_COOLDOWN_RANGE",
                behavior,
                None,
                format!("behaviors[{}].cooldownSecs", behavior.id),
                "زمان انتظار دفتر کارت باید بین ۰ تا ۳۶۰۰ ثانیه باشه.".into(),
                "Card stack cooldown must be between 0 and 3600 seconds.".into(),
            ));
        }
        let mut ids = BTreeSet::new();
        let mut first_enabled: Option<&CardDef> = None;
        let mut seen_action = false;
        let mut enabled_actions = 0usize;
        let mut has_trigger = false;
        for (idx, c) in behavior.cards.iter().enumerate() {
            if c.id.trim().is_empty() || !ids.insert(c.id.as_str()) {
                issues.push(issue(
                    IssueSeverity::Error,
                    "CARD_ID",
                    behavior,
                    Some(&c.id),
                    format!("behaviors[{}].cards[{idx}].id", behavior.id),
                    format!("شناسهٔ کارت «{}» خالیه یا تکراریه.", c.id),
                    format!("Card id \"{}\" is empty or duplicated.", c.id),
                ));
            }
            let Some(def) = card_def(&c.card_type) else {
                if c.enabled {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "CARD_UNKNOWN_TYPE",
                        behavior,
                        Some(&c.id),
                        format!("behaviors[{}].cards[{idx}].cardType", behavior.id),
                        format!("نوع کارت «{}» شناخته‌شده نیست.", c.card_type),
                        format!("Card type \"{}\" is unknown.", c.card_type),
                    ));
                }
                continue;
            };
            if !c.enabled {
                continue;
            }
            if first_enabled.is_none() {
                first_enabled = Some(c);
            }
            match def.role.as_str() {
                "trigger" => {
                    if idx != 0 || has_trigger {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "CARD_ORDER",
                            behavior,
                            Some(&c.id),
                            format!("behaviors[{}].cards[{idx}]", behavior.id),
                            "کارت شروع باید اولین و تنها کارت شروع در دفتر باشه.".into(),
                            "A trigger card must be the first and only trigger card in a stack."
                                .into(),
                        ));
                    }
                    has_trigger = true;
                }
                "condition" => {
                    if !has_trigger {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "CARD_MISSING_TRIGGER",
                            behavior,
                            Some(&c.id),
                            format!("behaviors[{}].cards[{idx}]", behavior.id),
                            "قبل از شرط باید یک کارت شروع (وقتی/هر وقت) باشه.".into(),
                            "A trigger card must come before any condition.".into(),
                        ));
                    }
                    if seen_action {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "CARD_ORDER",
                            behavior,
                            Some(&c.id),
                            format!("behaviors[{}].cards[{idx}]", behavior.id),
                            "شرط باید قبل از کارت‌های عمل بیاد.".into(),
                            "Conditions must come before action cards.".into(),
                        ));
                    }
                }
                "action" => {
                    if !has_trigger {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "CARD_MISSING_TRIGGER",
                            behavior,
                            Some(&c.id),
                            format!("behaviors[{}].cards[{idx}]", behavior.id),
                            "قبل از عمل باید یک کارت شروع (وقتی/هر وقت) باشه.".into(),
                            "A trigger card must come before any action.".into(),
                        ));
                    }
                    seen_action = true;
                    enabled_actions += 1;
                }
                _ => {}
            }
            // Parameter validation.
            for pd in &def.params {
                let value = value_for_param(c, &pd.name);
                let is_required = pd.required;
                let missing = match &value {
                    None => is_required,
                    Some(Value::String(s)) if is_required && s.trim().is_empty() => true,
                    _ => false,
                };
                if missing {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "CARD_PARAM_MISSING",
                        behavior,
                        Some(&c.id),
                        format!("behaviors[{}].cards[{idx}].params.{}", behavior.id, pd.name),
                        format!(
                            "کارت «{}» فیلد «{}» رو لازم داره: {}",
                            c.card_type, pd.name, pd.description_fa
                        ),
                        format!(
                            "Card \"{}\" needs the \"{}\" field: {}",
                            c.card_type, pd.name, pd.description_en
                        ),
                    ));
                    continue;
                }
                let Some(v) = value else { continue };
                if v.is_null() {
                    continue;
                }
                let type_ok = match pd.kind.as_str() {
                    "number" => v.as_f64().map(|n| n.is_finite()).unwrap_or(false),
                    "bool" => v.is_boolean(),
                    "text" => v.is_string(),
                    "variable" => v.as_str().map(valid_variable).unwrap_or(false),
                    "enum" => v
                        .as_str()
                        .map(|s| pd.options.iter().any(|o| o == s))
                        .unwrap_or(false),
                    "entity_ref" => v
                        .as_str()
                        .map(|s| s.is_empty() || node_ids.contains(s) || (s == "self"))
                        .unwrap_or(false),
                    "asset_ref" => v
                        .as_str()
                        .map(|s| !s.is_empty() && asset_ids.contains(s))
                        .unwrap_or(false),
                    _ => true,
                };
                if !type_ok {
                    let code = if pd.kind == "entity_ref" {
                        "CARD_ENTITY_MISSING"
                    } else if pd.kind == "asset_ref" {
                        "CARD_ASSET_MISSING"
                    } else {
                        "CARD_PARAM_TYPE"
                    };
                    issues.push(issue(
                        IssueSeverity::Error,
                        code,
                        behavior,
                        Some(&c.id),
                        format!("behaviors[{}].cards[{idx}].params.{}", behavior.id, pd.name),
                        format!(
                            "مقدار فیلد «{}» در کارت «{}» درست نیست: {}",
                            pd.name, c.card_type, pd.description_fa
                        ),
                        format!(
                            "The \"{}\" value on card \"{}\" is not valid: {}",
                            pd.name, c.card_type, pd.description_en
                        ),
                    ));
                }
                if pd.kind == "number" {
                    if let Some(n) = v.as_f64() {
                        if let Some(min) = pd.min {
                            if n < min {
                                issues.push(issue(
                                    IssueSeverity::Error,
                                    "CARD_PARAM_RANGE",
                                    behavior,
                                    Some(&c.id),
                                    format!(
                                        "behaviors[{}].cards[{idx}].params.{}",
                                        behavior.id, pd.name
                                    ),
                                    format!("مقدار «{}» نباید کمتر از {} باشه.", pd.name, min),
                                    format!("Value \"{}\" must not be below {}.", pd.name, min),
                                ));
                            }
                        }
                        if let Some(max) = pd.max {
                            if n > max {
                                issues.push(issue(
                                    IssueSeverity::Error,
                                    "CARD_PARAM_RANGE",
                                    behavior,
                                    Some(&c.id),
                                    format!(
                                        "behaviors[{}].cards[{idx}].params.{}",
                                        behavior.id, pd.name
                                    ),
                                    format!("مقدار «{}» نباید بیشتر از {} باشه.", pd.name, max),
                                    format!("Value \"{}\" must not be above {}.", pd.name, max),
                                ));
                            }
                        }
                    }
                }
            }
            // Loop guards.
            if c.card_type == "spawn_entity" {
                if let Some(Value::String(target)) = c.params.get("entity") {
                    if target == "self" || target == &behavior.target_node_id {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "CARD_LOOP_RISK",
                            behavior,
                            Some(&c.id),
                            format!("behaviors[{}].cards[{idx}].params.entity", behavior.id),
                            "ساختن نمونه از خود همین جسم می‌تونه حلقهٔ بی‌نهایت بسازه؛ یک جسم قالب دیگه انتخاب کن.".into(),
                            "Spawning a copy of this same entity can loop forever; pick a different template entity.".into(),
                        ));
                    }
                }
            }
            if c.card_type == "on_tick" {
                let interval = c
                    .params
                    .get("interval")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                if interval <= 0.0 {
                    issues.push(issue(
                        IssueSeverity::Warning,
                        "CARD_PER_FRAME_WARNING",
                        behavior,
                        Some(&c.id),
                        format!("behaviors[{}].cards[{idx}]", behavior.id),
                        format!(
                            "کارت «{}» هر فریم اجرا می‌شه؛ اگه عمل‌هاش سنگین باشه بازی کند می‌شه. یک فاصلهٔ زمانی (مثلاً ۰٫۲ ثانیه) بذار.",
                            label(&behavior.sentence_fa, &behavior.id)
                        ),
                        format!(
                            "Card stack \"{}\" runs every frame; heavy actions can slow the game. Set an interval such as 0.2 seconds.",
                            label(&behavior.sentence_en, &behavior.id)
                        ),
                    ));
                    let has_spawn = behavior
                        .cards
                        .iter()
                        .any(|ac| ac.enabled && ac.card_type == "spawn_entity");
                    if has_spawn && !behavior.once {
                        issues.push(issue(
                            IssueSeverity::Error,
                            "CARD_LOOP_RISK",
                            behavior,
                            Some(&c.id),
                            format!("behaviors[{}]", behavior.id),
                            "اجرای هر فریم همراه با ساختن جسم جدید می‌تونه بی‌نهایت جسم بسازه؛ فاصلهٔ زمانی بذار یا «یک‌بار» رو روشن کن.".into(),
                            "Running every frame while spawning a new entity can create infinite objects; set an interval or enable Run once.".into(),
                        ));
                    }
                }
            }
            if c.card_type == "on_timer" {
                let secs = c
                    .params
                    .get("seconds")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0);
                let has_spawn = behavior
                    .cards
                    .iter()
                    .any(|ac| ac.enabled && ac.card_type == "spawn_entity");
                if secs < 0.1 && has_spawn && !behavior.once {
                    issues.push(issue(
                        IssueSeverity::Error,
                        "CARD_LOOP_RISK",
                        behavior,
                        Some(&c.id),
                        format!("behaviors[{}]", behavior.id),
                        "تایمر زیر ۰٫۱ ثانیه همراه با ساختن جسم می‌تونه حلقهٔ پرشدنی بسازه؛ زمان بیشتر بذار یا «یک‌بار» رو روشن کن.".into(),
                        "A timer below 0.1 seconds that spawns entities can flood the scene; increase the delay or enable Run once.".into(),
                    ));
                }
            }
        }
        if first_enabled.is_none() || !has_trigger {
            issues.push(issue(
                IssueSeverity::Error,
                "CARD_MISSING_TRIGGER",
                behavior,
                None,
                format!("behaviors[{}].cards", behavior.id),
                format!(
                    "دفتر کارت «{}» کارت شروع نداره؛ اول باید کارت «وقتی/هر وقت» اضافه کنی.",
                    label(&behavior.sentence_fa, &behavior.id)
                ),
                format!(
                    "Card stack \"{}\" has no trigger; start with a When/Every card.",
                    label(&behavior.sentence_en, &behavior.id)
                ),
            ));
        } else if enabled_actions == 0 {
            issues.push(issue(
                IssueSeverity::Error,
                "CARD_NO_ACTION",
                behavior,
                None,
                format!("behaviors[{}].cards", behavior.id),
                "دفتر کارت هیچ عمل روشنی نداره؛ دست‌کم یک کارت عمل اضافه کن.".into(),
                "The card stack has no enabled action; add at least one action card.".into(),
            ));
        }
    }
    if total_cards > MAX_CARDS_PER_PROJECT {
        issues.push(ValidationIssue {
            severity: IssueSeverity::Warning,
            code: "CARD_COUNT_BUDGET".into(),
            node_id: None,
            path: "project.behaviors.cards".into(),
            message_fa: format!(
                "تعداد کارت‌های پروژه {} تاست و از سود بودجهٔ {} کارت بیشتره؛ کارت‌های اضافه یا غیرفعال رو کم کن.",
                total_cards, MAX_CARDS_PER_PROJECT
            ),
            message_en: format!(
                "The project has {} behavior cards, over the budget of {}; remove or disable extra cards.",
                total_cards, MAX_CARDS_PER_PROJECT
            ),
        });
    }
    issues
}
