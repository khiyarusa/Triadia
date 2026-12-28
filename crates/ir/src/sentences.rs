//! Stage 16 Persian/English sentence builder: sentence templates with typed
//! slots projected 1:1 onto behavior card stacks in the single IR.

use crate::cards::{card_def, card_default_params};
use crate::types::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SentenceError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

impl SentenceError {
    fn new(code: &str, fa: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message_fa: fa.into(),
            message_en: en.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SentenceSlotDef {
    pub id: String,
    /// entity_ref | number | text | bool | enum | sound | animation | variable
    pub kind: String,
    pub required: bool,
    pub default: Value,
    pub label_fa: String,
    pub label_en: String,
    pub placeholder_fa: String,
    pub placeholder_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit_fa: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit_en: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SentenceTemplateDef {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe_id: Option<String>,
    pub name_fa: String,
    pub name_en: String,
    pub description_fa: String,
    pub description_en: String,
    pub pattern_fa: String,
    pub pattern_en: String,
    pub keywords_fa: Vec<String>,
    pub keywords_en: Vec<String>,
    pub target_slot: String,
    pub card_kind: String,
    pub slots: Vec<SentenceSlotDef>,
    /// Card templates with `{slot}` placeholders in parameters. Compiled to
    /// real CardDefs by build_sentence_behavior; never sentence-only logic.
    pub cards: Vec<CardDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SentenceProjection {
    pub template_id: String,
    pub slots: BTreeMap<String, Value>,
    pub sentence_fa: String,
    pub sentence_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SentenceAnalysis {
    pub behavior_id: String,
    pub target_node_id: String,
    pub template_id: Option<String>,
    pub matched: bool,
    pub slots: BTreeMap<String, Value>,
    pub sentence_fa: String,
    pub sentence_en: String,
    pub cards: Vec<CardDef>,
}

fn entity_slot(id: &str, who: bool) -> SentenceSlotDef {
    SentenceSlotDef {
        id: id.into(),
        kind: "entity_ref".into(),
        required: true,
        default: json!(""),
        label_fa: if who { "کیه / کجا" } else { "جسم" }.into(),
        label_en: if who { "Who / where" } else { "Entity" }.into(),
        placeholder_fa: "یک جسم از صحنه انتخاب کن".into(),
        placeholder_en: "Pick an entity from the scene".into(),
        min: None,
        max: None,
        unit_fa: String::new(),
        unit_en: String::new(),
        options: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn num_slot(
    id: &str,
    default: f64,
    min: f64,
    max: f64,
    label_fa: &str,
    label_en: &str,
    unit_fa: &str,
    unit_en: &str,
) -> SentenceSlotDef {
    SentenceSlotDef {
        id: id.into(),
        kind: "number".into(),
        required: true,
        default: json!(default),
        label_fa: label_fa.into(),
        label_en: label_en.into(),
        placeholder_fa: format!("عددی بین {min} تا {max}"),
        placeholder_en: format!("A number between {min} and {max}"),
        min: Some(min),
        max: Some(max),
        unit_fa: unit_fa.into(),
        unit_en: unit_en.into(),
        options: Vec::new(),
    }
}

fn text_slot(id: &str, default: &str, label_fa: &str, label_en: &str) -> SentenceSlotDef {
    SentenceSlotDef {
        id: id.into(),
        kind: "text".into(),
        required: true,
        default: json!(default),
        label_fa: label_fa.into(),
        label_en: label_en.into(),
        placeholder_fa: "یک متن کوتاه بنویس".into(),
        placeholder_en: "Write a short text".into(),
        min: None,
        max: None,
        unit_fa: String::new(),
        unit_en: String::new(),
        options: Vec::new(),
    }
}

fn special_slot(
    id: &str,
    kind: &str,
    default: &str,
    label_fa: &str,
    label_en: &str,
) -> SentenceSlotDef {
    SentenceSlotDef {
        id: id.into(),
        kind: kind.into(),
        required: true,
        default: json!(default),
        label_fa: label_fa.into(),
        label_en: label_en.into(),
        placeholder_fa: format!("{label_fa} را انتخاب کن"),
        placeholder_en: format!("Pick the {label_en}"),
        min: None,
        max: None,
        unit_fa: String::new(),
        unit_en: String::new(),
        options: Vec::new(),
    }
}

fn card_tmpl(card_type: &str, params: &[(&str, Value)]) -> CardDef {
    let mut merged = card_default_params(card_type);
    // Only keep declared params for the template (defaults already include all).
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

#[allow(clippy::too_many_arguments)]
fn tpl(
    id: &str,
    recipe_id: Option<&str>,
    name_fa: &str,
    name_en: &str,
    desc_fa: &str,
    desc_en: &str,
    pattern_fa: &str,
    pattern_en: &str,
    keywords_fa: &[&str],
    keywords_en: &[&str],
    card_kind: &str,
    slots: Vec<SentenceSlotDef>,
    cards: Vec<CardDef>,
) -> SentenceTemplateDef {
    SentenceTemplateDef {
        id: id.into(),
        recipe_id: recipe_id.map(|s| s.to_string()),
        name_fa: name_fa.into(),
        name_en: name_en.into(),
        description_fa: desc_fa.into(),
        description_en: desc_en.into(),
        pattern_fa: pattern_fa.into(),
        pattern_en: pattern_en.into(),
        keywords_fa: keywords_fa.iter().map(|s| s.to_string()).collect(),
        keywords_en: keywords_en.iter().map(|s| s.to_string()).collect(),
        target_slot: "who".into(),
        card_kind: card_kind.into(),
        slots,
        cards,
    }
}

pub fn sentence_templates() -> Vec<SentenceTemplateDef> {
    vec![
        tpl(
            "collect_coin", Some("collect_coin"),
            "جمع کردن سکه", "Collect a coin",
            "وقتی بازیکن به جسم رسید، امتیاز اضافه می‌شود و جسم برداشته می‌شود.",
            "When the player reaches the object, add score and pick it up.",
            "وقتی بازیکن به {who} رسید، امتیازش {amount} تا زیاد شود و {who} برداشته شود.",
            "When the player reaches {who}, add {amount} to the score and remove it.",
            &["سکه", "جمعکردن", "امتیاز", "برداشتن", "ستاره"],
            &["coin", "collect", "score", "pickup", "star"],
            "collectible",
            vec![
                entity_slot("who", true),
                num_slot("amount", 1.0, -1000.0, 1000.0, "امتیاز", "Score", "امتیاز", "points"),
            ],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.0))]),
                card_tmpl("collect_self", &[("value", json!("{amount}"))]),
            ],
        ),
        tpl(
            "goal_win", Some("goal_win"),
            "برد با رسیدن به پرچم", "Win at the goal",
            "وقتی بازیکن به پرچم رسید، مرحله تمام می‌شود.",
            "When the player reaches the flag, the level is won.",
            "وقتی بازیکن به {who} رسید، مرحله تمام شود و بازی را ببرد.",
            "When the player reaches {who}, win the level.",
            &["پرچم", "برد", "بردن", "مرحله", "تمام"],
            &["goal", "flag", "win", "level"],
            "goal_win",
            vec![entity_slot("who", true)],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.0))]),
                card_tmpl("win_game", &[]),
            ],
        ),
        tpl(
            "jump_pad", Some("jump_pad"),
            "پد پرش", "Jump pad",
            "وقتی بازیکن وارد محدوده شد، به بالا پرت می‌شود.",
            "When the player enters the area, they are launched upward.",
            "وقتی بازیکن به {who} رسید، با قدرت {power} به بالا پرتاب شود.",
            "When the player reaches {who}, launch them upward with power {power}.",
            &["پرش", "پد", "پرتاب", "بالا", "جهش"],
            &["jump", "pad", "launch", "boost"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("power", 8.0, 1.0, 30.0, "قدرت پرتاب", "Launch power", "متر بر ثانیه", "m/s"),
            ],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.2))]),
                card_tmpl("launch_player", &[("impulse_x", json!(0.0)), ("impulse_y", json!("{power}")), ("impulse_z", json!(0.0))]),
            ],
        ),
        tpl(
            "damage_hazard", Some("damage_hazard"),
            "خطر آسیب و برگشت", "Hazard damage and respawn",
            "برخورد با این جسم به بازیکن آسیب می‌زند و او را برمی‌گرداند.",
            "Touching this object hurts the player and respawns them.",
            "وقتی بازیکن به {who} رسید، {amount} تا از جانش کم شود و از نو شروع کند.",
            "When the player reaches {who}, deal {amount} damage and respawn them.",
            &["خطر", "آسیب", "جان", "تله", "برگشت", "ضرر"],
            &["hazard", "damage", "hurt", "respawn", "trap"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("amount", 20.0, 1.0, 1000.0, "میزان آسیب", "Damage", "جان", "health"),
            ],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.0))]),
                card_tmpl("damage_player", &[("amount", json!("{amount}"))]),
                card_tmpl("respawn_player", &[]),
            ],
        ),
        tpl(
            "heal_zone", Some("heal_zone"),
            "ناحیهٔ درمان", "Healing zone",
            "هر چند ثانیه اگر جان بازیکن کم باشد، کمی درمان می‌شود.",
            "Every few seconds, heals the player a little when health is low.",
            "در {who}، هر {seconds} ثانیه اگر جان بازیکن کمتر از {below} بود، {amount} تا به جانش اضافه شود.",
            "At {who}, every {seconds} seconds, if player health is below {below}, heal {amount}.",
            &["درمان", "جان", "سلامت", "ناحیه", "بهبود"],
            &["heal", "health", "zone", "recover"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("seconds", 3.0, 0.05, 3600.0, "فاصلهٔ زمانی", "Interval", "ثانیه", "seconds"),
                num_slot("below", 100.0, 0.0, 1000.0, "حد جان", "Health below", "جان", "health"),
                num_slot("amount", 10.0, 1.0, 1000.0, "مقدار درمان", "Heal amount", "جان", "health"),
            ],
            vec![
                card_tmpl("on_timer", &[("seconds", json!("{seconds}"))]),
                card_tmpl("health_below", &[("value", json!("{below}"))]),
                card_tmpl("heal_player", &[("amount", json!("{amount}"))]),
            ],
        ),
        tpl(
            "patrol_enemy", Some("patrol_enemy"),
            "گشت دشمن", "Enemy patrol",
            "دشمن از اول بازی بین دو نقطه جلو و عقب می‌رود.",
            "The enemy moves back and forth from the start.",
            "{who} از همان اول بازی، {travel_x} متر با سرعت {speed} جلو و عقب می‌رود.",
            "{who} patrols back and forth {travel_x} m from the start at speed {speed}.",
            &["دشمن", "گشت", "گشتن", "حرکت", "جلو", "عقب", "گشتی"],
            &["enemy", "patrol", "guard", "move", "walk"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("travel_x", 3.0, 0.0, 100.0, "مسافت گشت", "Patrol distance", "متر", "metres"),
                num_slot("speed", 1.5, 0.05, 50.0, "سرعت", "Speed", "متر بر ثانیه", "m/s"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("patrol_entity", &[
                    ("entity", json!("")),
                    ("x", json!("{travel_x}")),
                    ("y", json!(0.0)),
                    ("z", json!(0.0)),
                    ("speed", json!("{speed}")),
                    ("pause", json!(1.0)),
                ]),
            ],
        ),
        tpl(
            "timer_door", Some("timer_door"),
            "در با تایمر", "Timed door",
            "بعد از چند ثانیه در باز می‌شود.",
            "The door opens after a few seconds.",
            "بعد از {seconds} ثانیه، {who} باز شود.",
            "After {seconds} seconds, open {who}.",
            &["در", "بازکردن", "تایمر", "زمان", "بازشدن"],
            &["door", "open", "timer", "delay"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("seconds", 1.5, 0.05, 3600.0, "زمان انتظار", "Delay", "ثانیه", "seconds"),
            ],
            vec![
                card_tmpl("on_timer", &[("seconds", json!("{seconds}"))]),
                card_tmpl("open_door", &[("entity", json!(""))]),
            ],
        ),
        tpl(
            "switch_toggle", Some("switch_toggle"),
            "کلید روشن و خاموش", "Toggle switch",
            "هر بار بازیکن به کلید رسید، وضعیتش عوض می‌شود و پیام کوتاهی نشان داده می‌شود.",
            "Each time the player reaches the switch it flips and shows a short message.",
            "وقتی بازیکن به {who} رسید، {who} روشن یا خاموش شود و پیام «{message_fa}» به مدت {seconds} ثانیه نشان داده شود.",
            "When the player reaches {who}, toggle it and show the message \"{message_en}\" for {seconds} seconds.",
            &["کلید", "روشن", "خاموش", "سوئیچ", "پیام", "تعویض"],
            &["switch", "toggle", "on", "off", "message"],
            "card_stack",
            vec![
                entity_slot("who", true),
                text_slot("message_fa", "کلید عوض شد", "پیام فارسی", "Persian message"),
                text_slot("message_en", "Switch toggled", "English message", "English message"),
                num_slot("seconds", 1.0, 0.5, 20.0, "مدت پیام", "Message time", "ثانیه", "seconds"),
            ],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.0))]),
                card_tmpl("toggle_switch", &[("entity", json!(""))]),
                card_tmpl("show_dialogue", &[
                    ("text_fa", json!("{message_fa}")),
                    ("text_en", json!("{message_en}")),
                    ("seconds", json!("{seconds}")),
                ]),
            ],
        ),
        tpl(
            "dialogue_intro", Some("dialogue_intro"),
            "دیالوگ شروع بازی", "Intro dialogue",
            "در شروع بازی یک پیام کوتاه دوزبانه نشان داده می‌شود.",
            "A short bilingual message is shown when the game starts.",
            "در شروع بازی، {who} پیام «{message_fa}» را به مدت {seconds} ثانیه نشان دهد.",
            "At game start, {who} shows the message \"{message_en}\" for {seconds} seconds.",
            &["دیالوگ", "پیام", "شروع", "گفتگو", "خوشامد"],
            &["dialogue", "message", "start", "intro", "welcome"],
            "card_stack",
            vec![
                entity_slot("who", true),
                text_slot("message_fa", "به بازی خوش آمدی!", "پیام فارسی", "Persian message"),
                text_slot("message_en", "Welcome to the game!", "English message", "English message"),
                num_slot("seconds", 2.0, 0.5, 20.0, "مدت پیام", "Message time", "ثانیه", "seconds"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("show_dialogue", &[
                    ("text_fa", json!("{message_fa}")),
                    ("text_en", json!("{message_en}")),
                    ("seconds", json!("{seconds}")),
                ]),
            ],
        ),
        tpl(
            "lose_trap", Some("lose_trap"),
            "تلهٔ باخت", "Lose trap",
            "وقتی بازیکن وارد تله شد، پیام باخت نشان داده می‌شود.",
            "When the player enters the trap, the game shows a loss.",
            "وقتی بازیکن به {who} رسید، بازی را ببازد.",
            "When the player reaches {who}, lose the game.",
            &["باخت", "باختن", "تله", "ضرر", "شکست"],
            &["lose", "loss", "trap", "defeat"],
            "card_stack",
            vec![entity_slot("who", true)],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.0))]),
                card_tmpl("lose_game", &[]),
            ],
        ),
        tpl(
            "collect_with_sound", None,
            "جمع کردن با صدا", "Collect with a sound",
            "با برخورد بازیکن، صدا پخش می‌شود، امتیاز اضافه می‌شود و جسم برداشته می‌شود.",
            "On touch, plays a sound, adds score and removes the object.",
            "وقتی بازیکن به {who} رسید، صدای {sound} پخش شود، امتیازش {amount} تا زیاد شود و {who} برداشته شود.",
            "When the player reaches {who}, play the sound {sound}, add {amount} to the score and remove it.",
            &["صدا", "موسیقی", "سکه", "جمع", "افکت"],
            &["sound", "audio", "coin", "collect", "effect"],
            "card_stack",
            vec![
                entity_slot("who", true),
                special_slot("sound", "sound", "", "دارایی صدا", "sound"),
                num_slot("amount", 1.0, -1000.0, 1000.0, "امتیاز", "Score", "امتیاز", "points"),
            ],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.0))]),
                card_tmpl("play_sound", &[("asset_id", json!("{sound}"))]),
                card_tmpl("collect_self", &[("value", json!("{amount}"))]),
            ],
        ),
        tpl(
            "play_animation_on_start", None,
            "پخش انیمیشن در شروع", "Play animation at start",
            "در شروع بازی، انیمیشن انتخاب‌شده روی جسم پخش می‌شود.",
            "At game start, plays the chosen animation on the entity.",
            "در شروع بازی، انیمیشن {animation} روی {who} پخش شود.",
            "At game start, play the {animation} animation on {who}.",
            &["انیمیشن", "حرکت", "پخش", "شروع", "نمایش"],
            &["animation", "play", "start", "motion"],
            "card_stack",
            vec![
                entity_slot("who", true),
                special_slot("animation", "animation", "idle", "نام انیمیشن", "animation"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("play_animation", &[("entity", json!("{who}")), ("name", json!("{animation}"))]),
            ],
        ),
        tpl(
            "variable_timer", None,
            "تغییر متغیر با زمان", "Timed variable change",
            "هر چند ثانیه اگر متغیر به حد مشخص رسیده باشد، مقداری به آن اضافه می‌شود.",
            "Every few seconds, if a variable is at least a threshold, adds a delta to it.",
            "در {who}، هر {seconds} ثانیه اگر متغیر {variable} حداقل {threshold} بود، {delta} تا به آن اضافه شود.",
            "At {who}, every {seconds} seconds, if variable {variable} is at least {threshold}, add {delta} to it.",
            &["متغیر", "امتیاز", "زمان", "تایمر", "افزایش"],
            &["variable", "var", "timer", "value", "score"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("seconds", 1.0, 0.05, 3600.0, "فاصلهٔ زمانی", "Interval", "ثانیه", "seconds"),
                special_slot("variable", "variable", "state", "نام متغیر", "variable"),
                num_slot("threshold", 0.0, -100000.0, 100000.0, "حداقل مقدار", "Minimum value", "", ""),
                num_slot("delta", 1.0, -100000.0, 100000.0, "مقدار تغییر", "Delta", "", ""),
            ],
            vec![
                card_tmpl("on_timer", &[("seconds", json!("{seconds}"))]),
                card_tmpl("var_cmp", &[("variable", json!("{variable}")), ("op", json!("gte")), ("value", json!("{threshold}"))]),
                card_tmpl("add_var", &[("variable", json!("{variable}")), ("delta", json!("{delta}"))]),
            ],
        ),
        tpl(
            "damage_shield", None,
            "سپر کاهش آسیب", "Damage shield",
            "وقتی جسم آسیب می‌بیند بخشی از آسیب همان ضربه کم می‌شود.",
            "When the entity takes damage, part of that hit is mitigated before health is reduced.",
            "وقتی {who} آسیب دید، {amount} تا و {percent} درصد از آسیب همون ضربه کم شود.",
            "When {who} takes damage, reduce that hit by {amount} flat and {percent} percent.",
            &["آسیب", "سپر", "زره", "کاهش", "دفاع", "جان"],
            &["damage", "shield", "armor", "mitigate", "defense", "health"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("amount", 4.0, 0.0, 100000.0, "کاهش ثابت", "Flat reduction", "آسیب", "damage"),
                num_slot("percent", 25.0, 0.0, 100.0, "کاهش درصدی", "Percent reduction", "درصد", "percent"),
            ],
            vec![
                card_tmpl("on_damaged", &[("damage_type", json!("")), ("min_amount", json!(0.0))]),
                card_tmpl("mitigate_damage", &[("amount", json!("{amount}")), ("percent", json!("{percent}"))]),
            ],
        ),
        tpl(
            "enemy_patrol", None,
            "دشمن گشتی", "Patrol enemy AI",
            "دشمن را گشتی می‌کند تا بین نقطه‌های گشتش با سرعت و توقف مشخص راه برود.",
            "Turns an enemy into a patroller walking between its patrol points with a set speed and pause.",
            "{who} دشمن گشتیه؛ با سرعت {speed} متر بر ثانیه بین نقطه‌های گشتش راه بره و هر بار {wait} ثانیه صبر کنه.",
            "{who} is a patroller enemy; walk between its patrol points at {speed} m/s and pause {wait} s at each.",
            &["دشمن", "گشتی", "گشت", "پاسبان", "سرعت"],
            &["enemy", "patrol", "patroller", "guard", "speed"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("speed", 2.0, 0.1, 20.0, "سرعت گشت", "Patrol speed", "متر بر ثانیه", "m/s"),
                num_slot("wait", 1.0, 0.0, 60.0, "توقف بین نقطه‌ها", "Pause at points", "ثانیه", "seconds"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("enemy_ai_brain", &[
                    ("archetype", json!("patroller")),
                    ("speed", json!("{speed}")),
                    ("patrol_wait_secs", json!("{wait}")),
                ]),
            ],
        ),
        tpl(
            "enemy_chaser", None,
            "دشمن تعقیب‌کننده", "Chasing enemy AI",
            "دشمن با دیدن بازیکن تعقیبش می‌کند و با سرعت مشخص نزدیک می‌شود.",
            "Makes an enemy chase the player on sight at a set chase speed.",
            "{who} دشمن تعقیب‌کننده‌ست؛ از {sight} متری می‌بیند، با سرعت {speed} گشت می‌زند و با سرعت {chase_speed} تعقیب می‌کند.",
            "{who} is a chaser enemy; it sees from {sight} m, patrols at {speed} m/s and chases at {chase_speed} m/s.",
            &["دشمن", "تعقیب", "دنبال", "حمله", "سرعت"],
            &["enemy", "chaser", "chase", "pursue", "attack"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("sight", 15.0, 1.0, 100.0, "شعاع دید", "Sight radius", "متر", "metres"),
                num_slot("speed", 2.4, 0.1, 20.0, "سرعت گشت", "Patrol speed", "متر بر ثانیه", "m/s"),
                num_slot("chase_speed", 4.2, 0.1, 20.0, "سرعت تعقیب", "Chase speed", "متر بر ثانیه", "m/s"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("enemy_ai_brain", &[
                    ("archetype", json!("chaser")),
                    ("sight_radius", json!("{sight}")),
                    ("speed", json!("{speed}")),
                    ("chase_speed", json!("{chase_speed}")),
                ]),
            ],
        ),
        tpl(
            "enemy_guard", None,
            "دشمن نگهبان", "Guard enemy AI",
            "دشمن نگهبان دور پستش می‌ماند و با زاویهٔ دید مشخص از پست دفاع می‌کند.",
            "Makes an enemy guard its post with a specific sight cone.",
            "{who} دشمن نگهبانه؛ از {sight} متری با زاویهٔ {cone} درجه می‌بیند و از پستش دفاع می‌کند.",
            "{who} is a guard enemy; it watches {sight} m with a {cone} degree cone and defends its post.",
            &["دشمن", "نگهبان", "پست", "دید", "دفاع"],
            &["enemy", "guard", "post", "sight", "defend"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("sight", 13.0, 1.0, 100.0, "شعاع دید", "Sight radius", "متر", "metres"),
                num_slot("cone", 110.0, 10.0, 180.0, "زاویهٔ دید", "Sight cone", "درجه", "degrees"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("enemy_ai_brain", &[
                    ("archetype", json!("guard")),
                    ("sight_radius", json!("{sight}")),
                    ("sight_cone_deg", json!("{cone}")),
                ]),
            ],
        ),
        tpl(
            "enemy_ranged", None,
            "دشمن تیرانداز (نمایشی)", "Ranged enemy AI (stub)",
            "دشمن از دور با گلولهٔ نمایشی حمله می‌کند و برد و فاصلهٔ حمله‌اش قابل تنظیم است.",
            "Makes an enemy attack from range with a stub projectile and configurable range and cooldown.",
            "{who} دشمن تیراندازه؛ از {range} متری با فاصلهٔ {cooldown} ثانیه گلولهٔ نمایشی پرت می‌کنه.",
            "{who} is a ranged enemy; it fires a stub projectile from {range} m every {cooldown} s.",
            &["دشمن", "تیرانداز", "گلوله", "برد", "فاصله"],
            &["enemy", "ranged", "shooter", "projectile", "range"],
            "card_stack",
            vec![
                entity_slot("who", true),
                num_slot("range", 10.0, 0.2, 50.0, "برد حمله", "Attack range", "متر", "metres"),
                num_slot("cooldown", 2.0, 0.1, 60.0, "فاصلهٔ حمله", "Attack cooldown", "ثانیه", "seconds"),
            ],
            vec![
                card_tmpl("on_start", &[]),
                card_tmpl("enemy_ai_brain", &[
                    ("archetype", json!("ranged")),
                    ("attack_range", json!("{range}")),
                    ("attack_cooldown", json!("{cooldown}")),
                ]),
            ],
        ),
        tpl(
            "cutscene_intro", None,
            "شروع صحنهٔ سینمایی", "Start a cutscene",
            "وقتی بازیکن به جسم رسید، صحنهٔ سینمایی انتخاب‌شده پخش می‌شود.",
            "When the player reaches the object, the chosen cutscene plays.",
            "وقتی بازیکن به {who} رسید، صحنهٔ سینمایی {cutscene} شروع شود.",
            "When the player reaches {who}, start the cutscene {cutscene}.",
            &["صحنه", "سینمایی", "کات‌سین", "معرفی", "شروع"],
            &["cutscene", "intro", "cinematic", "start", "timeline"],
            "card_stack",
            vec![
                entity_slot("who", true),
                text_slot("cutscene", "intro-cutscene", "شناسهٔ صحنهٔ سینمایی", "Cutscene id"),
            ],
            vec![
                card_tmpl("on_area_enter", &[("filter", json!("player")), ("radius", json!(1.2))]),
                card_tmpl("start_cutscene", &[("cutscene_id", json!("{cutscene}"))]),
            ],
        ),
    ]
}

pub fn sentence_template(id: &str) -> Option<SentenceTemplateDef> {
    sentence_templates().into_iter().find(|t| t.id == id)
}

fn valid_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn find_node_name(project: &Project, id: &str) -> Option<(String, Vec<String>)> {
    for scene in &project.scenes {
        for n in &scene.nodes {
            if n.id == id {
                return Some((n.name.clone(), n.tags.clone()));
            }
        }
    }
    for p in &project.prefabs {
        for n in &p.nodes {
            if n.id == id {
                return Some((n.name.clone(), n.tags.clone()));
            }
        }
    }
    None
}

fn node_exists(project: &Project, id: &str) -> bool {
    find_node_name(project, id).is_some()
}

fn validate_slot(
    project: &Project,
    template: &SentenceTemplateDef,
    def: &SentenceSlotDef,
    value: &Value,
) -> Result<(), SentenceError> {
    let label_fa = &def.label_fa;
    let label_en = &def.label_en;
    match def.kind.as_str() {
        "entity_ref" => {
            let Some(id) = value.as_str().filter(|s| !s.trim().is_empty()) else {
                return Err(SentenceError::new(
                    "SLOT_MISSING",
                    format!("جای خالی «{label_fa}» در جمله پر نشده؛ یک جسم انتخاب کن."),
                    format!("The \"{label_en}\" slot is empty; pick an entity."),
                ));
            };
            if !node_exists(project, id) {
                return Err(SentenceError::new(
                    "SLOT_ENTITY_NOT_FOUND",
                    format!("جسم انتخاب‌شده برای «{label_fa}» در صحنه نیست."),
                    format!("The entity chosen for \"{label_en}\" is not in the scene."),
                ));
            }
        }
        "number" => {
            let Some(n) = value.as_f64().filter(|n| n.is_finite()) else {
                return Err(SentenceError::new(
                    "SLOT_TYPE",
                    format!("«{label_fa}» باید عدد باشد."),
                    format!("\"{label_en}\" must be a number."),
                ));
            };
            if let Some(min) = def.min {
                if n < min {
                    return Err(SentenceError::new(
                        "SLOT_RANGE",
                        format!("«{label_fa}» نباید کمتر از {min} باشد."),
                        format!("\"{label_en}\" must not be below {min}."),
                    ));
                }
            }
            if let Some(max) = def.max {
                if n > max {
                    return Err(SentenceError::new(
                        "SLOT_RANGE",
                        format!("«{label_fa}» نباید بیشتر از {max} باشد."),
                        format!("\"{label_en}\" must not be above {max}."),
                    ));
                }
            }
        }
        "text" => {
            if !value.is_string() {
                return Err(SentenceError::new(
                    "SLOT_TYPE",
                    format!("«{label_fa}» باید متن باشد."),
                    format!("\"{label_en}\" must be text."),
                ));
            }
            if def.required && value.as_str().unwrap_or("").trim().is_empty() {
                return Err(SentenceError::new(
                    "SLOT_MISSING",
                    format!("جای خالی «{label_fa}» خالی است."),
                    format!("The \"{label_en}\" slot is empty."),
                ));
            }
        }
        "bool" => {
            if !value.is_boolean() {
                return Err(SentenceError::new(
                    "SLOT_TYPE",
                    format!("«{label_fa}» باید بله یا خیر باشد."),
                    format!("\"{label_en}\" must be true or false."),
                ));
            }
        }
        "enum" => {
            let Some(s) = value.as_str() else {
                return Err(SentenceError::new(
                    "SLOT_TYPE",
                    format!("«{label_fa}» باید یکی از گزینه‌ها باشد."),
                    format!("\"{label_en}\" must be one of the options."),
                ));
            };
            if !def.options.iter().any(|o| o == s) {
                return Err(SentenceError::new(
                    "SLOT_TYPE",
                    format!("گزینهٔ «{label_fa}» شناخته نشد."),
                    format!("The option for \"{label_en}\" is not valid."),
                ));
            }
        }
        "sound" => {
            let Some(id) = value.as_str().filter(|s| !s.trim().is_empty()) else {
                return Err(SentenceError::new(
                    "SLOT_SOUND_REQUIRED",
                    format!("برای «{label_fa}» یک صدای پروژه انتخاب کن."),
                    format!("Pick a project sound for \"{label_en}\"."),
                ));
            };
            let ok = project
                .assets
                .iter()
                .any(|a| a.id == id && a.kind == AssetKind::Audio);
            if !ok {
                return Err(SentenceError::new(
                    "SLOT_SOUND_NOT_FOUND",
                    "صدای انتخاب‌شده در دارایی‌های صوت پروژه نیست؛ اول یک فایل صوتی وارد کن.",
                    "The chosen sound is not an audio asset in the project; import an audio file first.",
                ));
            }
        }
        "animation" => {
            if value.as_str().map(|s| s.trim().is_empty()).unwrap_or(true) {
                return Err(SentenceError::new(
                    "SLOT_MISSING",
                    format!("نام انیمیشن برای «{label_fa}» را بنویس."),
                    format!("Write an animation name for \"{label_en}\"."),
                ));
            }
        }
        "variable" => {
            let Some(name) = value.as_str() else {
                return Err(SentenceError::new(
                    "SLOT_TYPE",
                    format!("«{label_fa}» باید نام متغیر باشد."),
                    format!("\"{label_en}\" must be a variable name."),
                ));
            };
            if !valid_var_name(name) {
                return Err(SentenceError::new(
                    "SLOT_VARIABLE",
                    "نام متغیر فقط حروف انگلیسی، عدد و _ می‌خواد و نباید با عدد شروع بشه.",
                    "A variable name needs ASCII letters, digits and _ and cannot start with a digit.",
                ));
            }
        }
        _ => {}
    }
    let _ = template;
    Ok(())
}

fn format_number(n: f64, fa_digits: bool) -> String {
    let raw = if (n.fract()).abs() < 1e-9 {
        format!("{}", n.round() as i64)
    } else {
        let s = format!("{n:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if fa_digits {
        raw.chars()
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
                _ => c,
            })
            .collect()
    } else {
        raw
    }
}

pub fn render_sentence(
    template: &SentenceTemplateDef,
    slots: &BTreeMap<String, Value>,
    locale: &str,
    project: Option<&Project>,
    fa_digits: bool,
) -> String {
    let pattern = if locale == "fa" {
        &template.pattern_fa
    } else {
        &template.pattern_en
    };
    let mut out = pattern.clone();
    for def in &template.slots {
        let token = format!("{{{}}}", def.id);
        if !out.contains(&token) {
            continue;
        }
        let value = slots.get(&def.id).unwrap_or(&def.default);
        let display = match def.kind.as_str() {
            "entity_ref" => {
                let id = value.as_str().unwrap_or("");
                project
                    .and_then(|p| find_node_name(p, id).map(|(n, _)| n))
                    .unwrap_or_else(|| {
                        if id.is_empty() {
                            "؟".into()
                        } else {
                            id.chars().take(8).collect()
                        }
                    })
            }
            "number" => {
                let n = value.as_f64().unwrap_or(0.0);
                format_number(n, locale == "fa" && fa_digits)
            }
            "bool" => {
                let b = value.as_bool().unwrap_or(false);
                if locale == "fa" {
                    if b {
                        "بله".into()
                    } else {
                        "خیر".into()
                    }
                } else if b {
                    "yes".into()
                } else {
                    "no".into()
                }
            }
            "sound" => {
                let id = value.as_str().unwrap_or("");
                project
                    .and_then(|p| p.assets.iter().find(|a| a.id == id))
                    .map(|a| {
                        if a.original_name.trim().is_empty() {
                            a.id.clone()
                        } else {
                            a.original_name.clone()
                        }
                    })
                    .unwrap_or_else(|| "؟".into())
            }
            _ => value
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| value.to_string()),
        };
        out = out.replace(&token, &display);
    }
    out
}

fn substitute_param(value: &Value, slots: &BTreeMap<String, Value>) -> Value {
    if let Some(s) = value.as_str() {
        if s.starts_with('{') && s.ends_with('}') {
            let key = &s[1..s.len() - 1];
            if !key.contains('{') && !key.contains('}') {
                if let Some(v) = slots.get(key) {
                    return v.clone();
                }
            }
        }
    }
    value.clone()
}

/// Compile a sentence template + slot values into a real card stack behavior.
pub fn build_sentence_behavior(
    project: &Project,
    template_id: &str,
    slots_in: &BTreeMap<String, Value>,
    seed: &str,
) -> Result<BehaviorDef, SentenceError> {
    let template = sentence_template(template_id).ok_or_else(|| {
        SentenceError::new(
            "SENTENCE_TEMPLATE_UNKNOWN",
            format!("قالب جملهٔ «{template_id}» شناخته نشد."),
            format!("Sentence template \"{template_id}\" was not found."),
        )
    })?;
    let mut slots = BTreeMap::new();
    for def in &template.slots {
        let value = slots_in
            .get(&def.id)
            .cloned()
            .unwrap_or_else(|| def.default.clone());
        validate_slot(project, &template, def, &value)?;
        slots.insert(def.id.clone(), value);
    }
    let target = slots
        .get(&template.target_slot)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let behavior_id = crate::templates::stable_id(
        "sentence-template",
        &format!("{template_id}:{target}:{seed}"),
    );
    let cards: Vec<CardDef> = template
        .cards
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut params = BTreeMap::new();
            for (k, v) in &c.params {
                params.insert(k.clone(), substitute_param(v, &slots));
            }
            CardDef {
                id: format!("c{}", i + 1),
                card_type: c.card_type.clone(),
                params,
                enabled: c.enabled,
                breakpoint: c.breakpoint,
            }
        })
        .collect();
    let once = cards
        .first()
        .map(|c| c.card_type == "on_start")
        .unwrap_or(false);
    Ok(BehaviorDef {
        id: behavior_id,
        target_node_id: target,
        card_kind: template.card_kind.clone(),
        params: BTreeMap::new(),
        sentence_fa: render_sentence(&template, &slots, "fa", Some(project), true),
        sentence_en: render_sentence(&template, &slots, "en", Some(project), false),
        cards,
        enabled: true,
        once,
        cooldown_secs: 0.0,
        priority: 0,
    })
}

fn param_matches(template_value: &Value, actual: &Value) -> bool {
    if let (Some(a), Some(b)) = (template_value.as_f64(), actual.as_f64()) {
        return (a - b).abs() < 1e-9;
    }
    template_value == actual
}

/// Extract a sentence template projection from an existing card stack. Returns
/// None when the stack is not one of the sentence templates (custom cards).
pub fn extract_sentence(project: &Project, behavior: &BehaviorDef) -> Option<SentenceProjection> {
    if behavior.cards.is_empty() {
        return None;
    }
    for template in sentence_templates() {
        if behavior.cards.len() != template.cards.len() {
            continue;
        }
        let mut slots: BTreeMap<String, Value> = BTreeMap::new();
        let mut fits = true;
        for (tc, bc) in template.cards.iter().zip(behavior.cards.iter()) {
            if tc.card_type != bc.card_type || tc.enabled != bc.enabled {
                fits = false;
                break;
            }
            let tk: BTreeSet<&str> = tc.params.keys().map(|s| s.as_str()).collect();
            let bk: BTreeSet<&str> = bc.params.keys().map(|s| s.as_str()).collect();
            if tk != bk {
                fits = false;
                break;
            }
            for (k, tv) in &tc.params {
                let Some(bv) = bc.params.get(k) else {
                    fits = false;
                    break;
                };
                if let Some(s) = tv.as_str() {
                    if s.starts_with('{') && s.ends_with('}') && !s[1..s.len() - 1].contains('{') {
                        let slot_id = &s[1..s.len() - 1];
                        if slot_id == template.target_slot
                            && bv.as_str() != Some(behavior.target_node_id.as_str())
                        {
                            fits = false;
                            break;
                        }
                        slots.insert(slot_id.to_string(), bv.clone());
                        continue;
                    }
                }
                if !param_matches(tv, bv) {
                    fits = false;
                    break;
                }
            }
            if !fits {
                break;
            }
        }
        if !fits {
            continue;
        }
        slots.insert(
            template.target_slot.clone(),
            Value::String(behavior.target_node_id.clone()),
        );
        for def in &template.slots {
            let value = slots
                .get(&def.id)
                .cloned()
                .unwrap_or_else(|| def.default.clone());
            if validate_slot(project, &template, def, &value).is_err() {
                fits = false;
                break;
            }
            slots.insert(def.id.clone(), value);
        }
        if !fits {
            continue;
        }
        let sentence_fa = render_sentence(&template, &slots, "fa", Some(project), true);
        let sentence_en = render_sentence(&template, &slots, "en", Some(project), false);
        return Some(SentenceProjection {
            template_id: template.id,
            slots,
            sentence_fa,
            sentence_en,
        });
    }
    None
}

/// Recompute sentenceFa/sentenceEn from cards for every behavior that matches
/// a sentence template (card edits update the sentence side automatically).
pub fn sync_behavior_sentences(project: &mut Project) {
    let snapshots: Vec<Option<(String, String)>> = project
        .behaviors
        .iter()
        .map(|b| extract_sentence(project, b).map(|p| (p.sentence_fa, p.sentence_en)))
        .collect();
    for (b, snap) in project.behaviors.iter_mut().zip(snapshots) {
        if let Some((fa, en)) = snap {
            b.sentence_fa = fa;
            b.sentence_en = en;
        }
    }
}

pub fn analyze_behavior(project: &Project, behavior: &BehaviorDef) -> SentenceAnalysis {
    match extract_sentence(project, behavior) {
        Some(p) => SentenceAnalysis {
            behavior_id: behavior.id.clone(),
            target_node_id: behavior.target_node_id.clone(),
            template_id: Some(p.template_id),
            matched: true,
            slots: p.slots,
            sentence_fa: p.sentence_fa,
            sentence_en: p.sentence_en,
            cards: behavior.cards.clone(),
        },
        None => SentenceAnalysis {
            behavior_id: behavior.id.clone(),
            target_node_id: behavior.target_node_id.clone(),
            template_id: None,
            matched: false,
            slots: BTreeMap::new(),
            sentence_fa: behavior.sentence_fa.clone(),
            sentence_en: behavior.sentence_en.clone(),
            cards: behavior.cards.clone(),
        },
    }
}

pub fn analyze_project_sentences(project: &Project) -> Vec<SentenceAnalysis> {
    project
        .behaviors
        .iter()
        .filter(|b| !b.cards.is_empty())
        .map(|b| analyze_behavior(project, b))
        .collect()
}

fn normalize_text(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        let mapped = match ch {
            'ي' | 'ى' => 'ی',
            'ك' => 'ک',
            'ة' => 'ه',
            'أ' | 'إ' | 'آ' => 'ا',
            '\u{200c}' | '\u{200d}' | '\u{200e}' | '\u{200f}' | '\u{0640}' => continue,
            c if ('\u{064B}'..='\u{0652}').contains(&c) => continue,
            c => c.to_ascii_lowercase(),
        };
        if mapped.is_whitespace() {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
        } else {
            out.push(mapped);
        }
    }
    out.trim().to_string()
}

fn fuzzy_token_match(token: &str, hay: &str) -> bool {
    if hay.contains(token) {
        return true;
    }
    if token.chars().count() < 2 {
        return false;
    }
    let mut it = hay.chars();
    token.chars().all(|c| it.any(|h| h == c))
}

/// Persian/English fuzzy, ZWNJ-insensitive template search. Returns matching
/// templates sorted by relevance (then id) with the best score first.
pub fn search_sentence_templates(query: &str) -> Vec<SentenceTemplateDef> {
    let q = normalize_text(query);
    let all = sentence_templates();
    if q.is_empty() {
        return all;
    }
    let tokens: Vec<&str> = q.split_whitespace().filter(|t| !t.is_empty()).collect();
    let mut scored: Vec<(i32, SentenceTemplateDef)> = Vec::new();
    for t in all {
        let hay = normalize_text(&format!(
            "{} {} {} {} {} {} {} {} {}",
            t.id,
            t.name_fa,
            t.name_en,
            t.description_fa,
            t.description_en,
            t.pattern_fa,
            t.pattern_en,
            t.keywords_fa.join(" "),
            t.keywords_en.join(" "),
        ));
        let mut total = 0i32;
        let mut ok = true;
        for token in &tokens {
            if hay.contains(token) {
                total += 20 + token.chars().count() as i32;
            } else if fuzzy_token_match(token, &hay) {
                total += 5;
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            // Prefer name/keyword hits over pattern-only hits.
            let name_hay = normalize_text(&format!("{} {}", t.name_fa, t.name_en));
            if tokens
                .iter()
                .all(|tok| name_hay.contains(tok) || fuzzy_token_match(tok, &name_hay))
            {
                total += 30;
            }
            scored.push((total, t));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
    scored.into_iter().map(|(_, t)| t).collect()
}

/// Check card type coverage of sentence templates (used by tests/API).
pub fn template_card_types() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for t in sentence_templates() {
        for c in &t.cards {
            if card_def(&c.card_type).is_some() {
                set.insert(c.card_type.clone());
            }
        }
    }
    set
}
