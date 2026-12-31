//! Stage 47 offline profiles, saves and achievements: versioned save schema
//! with migration + backup recovery, profile file export/import and
//! achievement tracker (unlock exactly once per profile).

use crate::types::Project;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const PROFILE_FORMAT: &str = "triadia-profile-v1";
pub const SAVE_FORMAT: &str = "triadia-save-v2";
pub const SAVE_VERSION_SUPPORTED: u32 = 2;
pub const MAX_PROFILES: usize = 8;
pub const MAX_ACHIEVEMENTS: usize = 64;
pub const AVATARS: [&str; 5] = ["fox", "robot", "star", "rocket", "cat"];
pub const TRIGGER_KINDS: [&str; 4] = ["score", "variable", "graph_event", "manual"];
pub const COLOR_FILTERS: [&str; 4] = ["off", "deuteranopia", "protanopia", "tritanopia"];

fn default_true() -> bool {
    true
}
fn default_slots() -> u32 {
    3
}
fn default_rotation() -> u32 {
    2
}
fn default_autosave() -> f64 {
    120.0
}
fn default_volume() -> f64 {
    0.8
}
fn default_avatar() -> String {
    "fox".into()
}
fn default_color() -> String {
    "#4f9be8".into()
}
fn default_locale() -> String {
    "fa".into()
}
fn default_preset() -> String {
    "balanced".into()
}
fn default_filter() -> String {
    "off".into()
}
fn default_icon() -> String {
    "star".into()
}
fn default_threshold() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSettings {
    #[serde(default = "default_preset")]
    pub graphics_preset: String,
    #[serde(default = "default_volume")]
    pub master_volume: f64,
    #[serde(default = "default_volume")]
    pub music_volume: f64,
    #[serde(default = "default_volume")]
    pub sfx_volume: f64,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_true")]
    pub subtitles: bool,
    #[serde(default = "default_filter")]
    pub color_filter: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keybinds: BTreeMap<String, String>,
}

impl Default for ProfileSettings {
    fn default() -> Self {
        Self {
            graphics_preset: default_preset(),
            master_volume: default_volume(),
            music_volume: default_volume(),
            sfx_volume: default_volume(),
            reduced_motion: false,
            subtitles: true,
            color_filter: default_filter(),
            keybinds: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_avatar")]
    pub avatar: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default)]
    pub settings: ProfileSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AchievementDef {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_fa: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    /// score | variable | graph_event | manual
    #[serde(default = "default_trigger_kind")]
    pub trigger_kind: String,
    #[serde(default)]
    pub trigger_key: String,
    #[serde(default = "default_threshold")]
    pub threshold: f64,
    #[serde(default)]
    pub hidden: bool,
}

fn default_trigger_kind() -> String {
    "manual".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveSchemaConfig {
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    #[serde(default = "default_slots")]
    pub slots: u32,
    #[serde(default = "default_rotation")]
    pub backup_rotation: u32,
    #[serde(default = "default_true")]
    pub atomic_writes: bool,
    #[serde(default = "default_true")]
    pub corruption_recovery: bool,
    #[serde(default = "default_true")]
    pub thumbnails: bool,
    #[serde(default = "default_thumb_size")]
    pub thumbnail_size: u32,
    #[serde(default = "default_autosave")]
    pub autosave_secs: f64,
}

fn default_format_version() -> u32 {
    SAVE_VERSION_SUPPORTED
}
fn default_thumb_size() -> u32 {
    160
}

impl Default for SaveSchemaConfig {
    fn default() -> Self {
        Self {
            format_version: SAVE_VERSION_SUPPORTED,
            slots: default_slots(),
            backup_rotation: default_rotation(),
            atomic_writes: true,
            corruption_recovery: true,
            thumbnails: true,
            thumbnail_size: default_thumb_size(),
            autosave_secs: default_autosave(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileSaveConfig {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<ProfileDef>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub active_profile_id: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub achievements: Vec<AchievementDef>,
    pub save: SaveSchemaConfig,
}

impl ProfileSaveConfig {
    pub fn is_default(&self) -> bool {
        self.profiles.is_empty() && self.achievements.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }
    pub fn profile(&self, id: &str) -> Option<&ProfileDef> {
        self.profiles.iter().find(|p| p.id == id)
    }
    pub fn achievement(&self, id: &str) -> Option<&AchievementDef> {
        self.achievements.iter().find(|a| a.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileIssue {
    pub code: String,
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
    pub entity_id: Option<String>,
}

fn issue(code: &str, severity: &str, fa: &str, en: &str, e: Option<&str>) -> ProfileIssue {
    ProfileIssue {
        code: code.into(),
        severity: severity.into(),
        message_fa: fa.into(),
        message_en: en.into(),
        entity_id: e.map(String::from),
    }
}

fn valid_hex(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

pub fn validate_profiles_saves(cfg: &ProfileSaveConfig) -> Vec<ProfileIssue> {
    let mut out = Vec::new();
    if cfg.profiles.len() > MAX_PROFILES {
        out.push(issue(
            "PROFILE_TOO_MANY",
            "error",
            "حداکثر ۸ پروفایل محلی مجازه.",
            "At most 8 local profiles are allowed.",
            None,
        ));
    }
    let mut ids = BTreeSet::new();
    for p in &cfg.profiles {
        if p.id.trim().is_empty() || !ids.insert(p.id.clone()) {
            out.push(issue(
                "PROFILE_BAD_ID",
                "error",
                "شناسهٔ پروفایل باید یکتا و غیرخالی باشه.",
                "Each profile needs a unique non-empty id.",
                Some(&p.id),
            ));
        }
        if p.name.trim().is_empty() || p.name.chars().count() > 32 {
            out.push(issue(
                "PROFILE_BAD_NAME",
                "error",
                "نام پروفایل باید بین ۱ تا ۳۲ نویسه باشه.",
                "Profile name must be 1 to 32 characters.",
                Some(&p.id),
            ));
        }
        if !AVATARS.contains(&p.avatar.as_str()) {
            out.push(issue(
                "PROFILE_BAD_AVATAR",
                "error",
                "شکلک پروفایل باید روباه، ربات، ستاره، موشک یا گربه باشه.",
                "Profile avatar must be fox, robot, star, rocket or cat.",
                Some(&p.id),
            ));
        }
        if !valid_hex(&p.color) {
            out.push(issue(
                "PROFILE_BAD_COLOR",
                "error",
                "رنگ پروفایل باید به شکل #rrggbb باشه.",
                "Profile colour must use #rrggbb.",
                Some(&p.id),
            ));
        }
        if p.locale != "fa" && p.locale != "en" {
            out.push(issue(
                "PROFILE_BAD_LOCALE",
                "error",
                "زبان پروفایل باید فارسی یا انگلیسی باشه.",
                "Profile language must be fa or en.",
                Some(&p.id),
            ));
        }
        let s = &p.settings;
        for (name, v) in [
            ("master", s.master_volume),
            ("music", s.music_volume),
            ("sfx", s.sfx_volume),
        ] {
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                out.push(issue(
                    "PROFILE_VOLUME_RANGE",
                    "error",
                    "صدای پروفایل باید بین ۰ و ۱ باشه.",
                    "Profile volume must be between 0 and 1.",
                    Some(&p.id),
                ));
                let _ = name;
                break;
            }
        }
        if !["weak", "balanced", "ultra"].contains(&s.graphics_preset.as_str()) {
            out.push(issue(
                "PROFILE_BAD_PRESET",
                "error",
                "کیفیت گرافیک پروفایل باید ضعیف، متعادل یا بالا باشه.",
                "Profile graphics preset must be weak, balanced or ultra.",
                Some(&p.id),
            ));
        }
        if !COLOR_FILTERS.contains(&s.color_filter.as_str()) {
            out.push(issue(
                "PROFILE_BAD_FILTER",
                "error",
                "فیلتر رنگ باید خاموش یا یکی از حالت‌های کوررنگی باشه.",
                "Colour filter must be off or a colour-blind mode.",
                Some(&p.id),
            ));
        }
    }
    if !cfg.profiles.is_empty()
        && (cfg.active_profile_id.trim().is_empty() || !ids.contains(&cfg.active_profile_id))
    {
        out.push(issue(
            "PROFILE_ACTIVE_MISSING",
            "error",
            "پروفایل فعال باید یکی از پروفایل‌های موجود باشه.",
            "The active profile must be one of the profiles.",
            None,
        ));
    }
    if cfg.achievements.len() > MAX_ACHIEVEMENTS {
        out.push(issue(
            "ACHIEVEMENT_TOO_MANY",
            "error",
            "حداکثر ۶۴ دستاورد مجازه.",
            "At most 64 achievements are allowed.",
            None,
        ));
    }
    let mut aids = BTreeSet::new();
    for a in &cfg.achievements {
        if a.id.trim().is_empty() || !aids.insert(a.id.clone()) {
            out.push(issue(
                "ACHIEVEMENT_BAD_ID",
                "error",
                "شناسهٔ دستاورد باید یکتا و غیرخالی باشه.",
                "Each achievement needs a unique non-empty id.",
                Some(&a.id),
            ));
        }
        if a.name_fa.trim().is_empty() || a.name_en.trim().is_empty() {
            out.push(issue(
                "ACHIEVEMENT_BAD_NAME",
                "error",
                "نام دستاورد به هر دو زبان فارسی و انگلیسی لازمه.",
                "Achievement names are required in both fa and en.",
                Some(&a.id),
            ));
        }
        if a.description_fa.trim().is_empty() || a.description_en.trim().is_empty() {
            out.push(issue(
                "ACHIEVEMENT_BAD_DESCRIPTION",
                "error",
                "توضیح دستاورد به هر دو زبان لازمه.",
                "Achievement descriptions are required in both languages.",
                Some(&a.id),
            ));
        }
        if !TRIGGER_KINDS.contains(&a.trigger_kind.as_str()) {
            out.push(issue(
                "ACHIEVEMENT_BAD_TRIGGER",
                "error",
                "نوع فعال‌ساز دستاورد باید امتیاز، متغیر، رویداد گراف یا دستی باشه.",
                "Achievement trigger must be score, variable, graph_event or manual.",
                Some(&a.id),
            ));
        }
        if a.trigger_kind != "manual"
            && a.trigger_kind != "score"
            && a.trigger_key.trim().is_empty()
        {
            out.push(issue(
                "ACHIEVEMENT_MISSING_KEY",
                "error",
                "دستاورد غیردستی به نام رویداد یا متغیر نیاز داره.",
                "Non-manual achievements need an event or variable key.",
                Some(&a.id),
            ));
        }
        if !a.threshold.is_finite() || a.threshold < 0.0 {
            out.push(issue(
                "ACHIEVEMENT_BAD_THRESHOLD",
                "error",
                "آستانهٔ دستاورد باید عدد نامنفی باشه.",
                "Achievement threshold must be a non-negative number.",
                Some(&a.id),
            ));
        }
    }
    let sv = &cfg.save;
    if !(1..=8).contains(&sv.slots) {
        out.push(issue(
            "SAVE_BAD_SLOTS",
            "error",
            "تعداد جایگاه‌های ذخیره باید بین ۱ تا ۸ باشه.",
            "Save slot count must be between 1 and 8.",
            None,
        ));
    }
    if !(1..=5).contains(&sv.backup_rotation) {
        out.push(issue(
            "SAVE_BAD_ROTATION",
            "error",
            "چرخش نسخهٔ پشتیبان باید بین ۱ تا ۵ باشه.",
            "Backup rotation must be between 1 and 5.",
            None,
        ));
    }
    if sv.format_version == 0 || sv.format_version > SAVE_VERSION_SUPPORTED + 1 {
        out.push(issue(
            "SAVE_BAD_VERSION",
            "error",
            "نسخهٔ فرمت ذخیره پشتیبانی نمی‌شه.",
            "That save format version is not supported.",
            None,
        ));
    }
    if !(64..=640).contains(&sv.thumbnail_size) {
        out.push(issue(
            "SAVE_BAD_THUMBNAIL",
            "error",
            "اندازهٔ بندانگشتی ذخیره باید بین ۶۴ تا ۶۴۰ پیکسل باشه.",
            "Save thumbnail size must be between 64 and 640 pixels.",
            None,
        ));
    }
    if !sv.autosave_secs.is_finite() || !(10.0..=3600.0).contains(&sv.autosave_secs) {
        out.push(issue(
            "SAVE_BAD_AUTOSAVE",
            "error",
            "فاصلهٔ ذخیرهٔ خودکار باید بین ۱۰ تا ۳۶۰۰ ثانیه باشه.",
            "Autosave interval must be between 10 and 3600 seconds.",
            None,
        ));
    }
    out
}

pub fn profiles_save_errors(cfg: &ProfileSaveConfig) -> Vec<ProfileIssue> {
    validate_profiles_saves(cfg)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

pub struct ProfileSavePresetDef {
    pub id: &'static str,
    pub name_fa: &'static str,
    pub name_en: &'static str,
    pub description_fa: &'static str,
    pub description_en: &'static str,
    pub config: ProfileSaveConfig,
}

pub fn profile_save_presets() -> Vec<ProfileSavePresetDef> {
    let default_profile = ProfileDef {
        id: "player".into(),
        name: "بازیکن".into(),
        avatar: "fox".into(),
        color: "#4f9be8".into(),
        locale: "fa".into(),
        settings: ProfileSettings::default(),
    };
    let achievements = vec![
        AchievementDef {
            id: "first_score".into(),
            name_fa: "اولین امتیاز".into(),
            name_en: "First points".into(),
            description_fa: "۱۰ امتیاز بگیر.".into(),
            description_en: "Score 10 points.".into(),
            icon: "star".into(),
            trigger_kind: "score".into(),
            trigger_key: String::new(),
            threshold: 10.0,
            hidden: false,
        },
        AchievementDef {
            id: "coin_collector".into(),
            name_fa: "جمع‌کنندهٔ سکه".into(),
            name_en: "Coin collector".into(),
            description_fa: "۳ سکه جمع کن.".into(),
            description_en: "Collect 3 coins.".into(),
            icon: "coin".into(),
            trigger_kind: "variable".into(),
            trigger_key: "coins".into(),
            threshold: 3.0,
            hidden: false,
        },
        AchievementDef {
            id: "win_game".into(),
            name_fa: "برنده".into(),
            name_en: "Winner".into(),
            description_fa: "مرحله رو ببر.".into(),
            description_en: "Win the level.".into(),
            icon: "trophy".into(),
            trigger_kind: "graph_event".into(),
            trigger_key: "win".into(),
            threshold: 1.0,
            hidden: false,
        },
    ];
    vec![
        ProfileSavePresetDef {
            id: "starter_offline",
            name_fa: "شروع آفلاین",
            name_en: "Offline starter",
            description_fa: "یک پروفایل محلی با سه جایگاه ذخیره، پشتیبان‌گیری و سه دستاورد نمونه؛ بدون حساب و بدون اینترنت.",
            description_en: "One local profile with three save slots, backups and three sample achievements; no account and no internet.",
            config: ProfileSaveConfig {
                profiles: vec![default_profile.clone()],
                active_profile_id: "player".into(),
                achievements: achievements.clone(),
                save: SaveSchemaConfig::default(),
            },
        },
        ProfileSavePresetDef {
            id: "family_two_profiles",
            name_fa: "دو پروفایل خانواده",
            name_en: "Family two profiles",
            description_fa: "دو پروفایل جدا با تنظیمات صدا و گرافیک مستقل روی همین دستگاه.",
            description_en: "Two separate profiles with independent audio and graphics settings on the same device.",
            config: ProfileSaveConfig {
                profiles: vec![
                    default_profile,
                    ProfileDef {
                        id: "guest".into(),
                        name: "مهمان".into(),
                        avatar: "robot".into(),
                        color: "#f0b36a".into(),
                        locale: "en".into(),
                        settings: ProfileSettings {
                            reduced_motion: true,
                            sfx_volume: 0.6,
                            ..ProfileSettings::default()
                        },
                    },
                ],
                active_profile_id: "player".into(),
                achievements,
                save: SaveSchemaConfig {
                    slots: 5,
                    ..SaveSchemaConfig::default()
                },
            },
        },
    ]
}

pub fn profile_save_preset(id: &str) -> Option<ProfileSaveConfig> {
    profile_save_presets()
        .into_iter()
        .find(|p| p.id == id)
        .map(|p| p.config)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub profile_id: String,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub saved_at_unix: u64,
    #[serde(default)]
    pub playtime_secs: f64,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub score: f64,
    #[serde(default)]
    pub variables: BTreeMap<String, Value>,
    #[serde(default)]
    pub entities: Vec<Value>,
    #[serde(default)]
    pub unlocked_achievements: Vec<String>,
    #[serde(default)]
    pub checksum: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveMigrationError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

fn save_err(code: &str, fa: &str, en: &str) -> SaveMigrationError {
    SaveMigrationError {
        code: code.into(),
        message_fa: fa.into(),
        message_en: en.into(),
    }
}

pub fn save_payload_checksum_parts(file: &SaveFile) -> String {
    let mut clone = file.clone();
    clone.checksum.clear();
    serde_json::to_string(&clone)
        .unwrap_or_default()
        .chars()
        .fold(0u64, |acc, c| acc.wrapping_mul(131).wrapping_add(c as u64))
        .to_string()
}

/// Parse any supported save version (v1 legacy or v2) into current schema,
/// never panicking on garbage input.
pub fn migrate_save_value(value: &Value) -> Result<SaveFile, SaveMigrationError> {
    let obj = value.as_object().ok_or_else(|| {
        save_err(
            "SAVE_CORRUPT",
            "فایل ذخیره خراب یا ناقصه؛ از نسخهٔ پشتیبان استفاده می‌کنم.",
            "The save file is corrupt or incomplete; trying a backup.",
        )
    })?;
    let format = obj.get("format").and_then(|v| v.as_str()).unwrap_or("");
    if format != "triadia-save-v1" && format != "triadia-save-v2" && format != "triadia-save" {
        return Err(save_err(
            "SAVE_BAD_FORMAT",
            "فایل انتخاب‌شده ذخیرهٔ بازی نیست.",
            "The chosen file is not a game save.",
        ));
    }
    let version = obj.get("version").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
    if version == 0 || version > SAVE_VERSION_SUPPORTED {
        return Err(save_err(
            "SAVE_TOO_NEW",
            "این ذخیره با نسخهٔ جدیدتری ساخته شده و این بازی نمی‌تواند بازش کند.",
            "This save was made by a newer version and this game cannot open it.",
        ));
    }
    if !obj.get("variables").map(|v| v.is_object()).unwrap_or(false) && version >= 2 {
        return Err(save_err(
            "SAVE_CORRUPT",
            "متغیرهای ذخیره ناقصن.",
            "Save variables are missing or incomplete.",
        ));
    }
    if let Some(checksum) = obj.get("checksum").and_then(|v| v.as_str()) {
        if !checksum.is_empty() {
            let mut probe: SaveFile = serde_json::from_value(value.clone()).map_err(|_| {
                save_err(
                    "SAVE_CORRUPT",
                    "ساختار فایل ذخیره خرابه.",
                    "The save file structure is corrupt.",
                )
            })?;
            let stored = probe.checksum.clone();
            probe.checksum.clear();
            let expected = save_payload_checksum_parts(&probe);
            if stored != expected {
                return Err(save_err(
                    "SAVE_CHECKSUM_MISMATCH",
                    "خلاصهٔ فایل ذخیره نخوند؛ فایل ممکنه خراب شده باشه.",
                    "The save checksum does not match; the file may be corrupt.",
                ));
            }
            probe.checksum = stored;
            return Ok(probe);
        }
    }
    let mut file: SaveFile = serde_json::from_value(value.clone()).map_err(|_| {
        save_err(
            "SAVE_CORRUPT",
            "ساختار فایل ذخیره خراب یا ناقصه.",
            "The save file structure is corrupt or incomplete.",
        )
    })?;
    // v1 -> v2 migration: add profile/slot defaults, achievements and checksum.
    if file.version < 2 {
        file.format = SAVE_FORMAT.into();
        file.version = 2;
        if file.profile_id.is_empty() {
            file.profile_id = "player".into();
        }
    }
    if file.slot.is_empty() {
        return Err(save_err(
            "SAVE_CORRUPT",
            "شمارهٔ جایگاه ذخیره در فایل نیست.",
            "The save slot id is missing from the file.",
        ));
    }
    file.checksum = save_payload_checksum_parts(&file);
    Ok(file)
}

pub fn migrate_save_text(text: &str) -> Result<SaveFile, SaveMigrationError> {
    let value: Value = serde_json::from_str(text).map_err(|_| {
        save_err(
            "SAVE_CORRUPT",
            "فایل ذخیره خراب یا ناقصه.",
            "The save file is corrupt or incomplete.",
        )
    })?;
    migrate_save_value(&value)
}

pub fn seal_save(mut file: SaveFile) -> SaveFile {
    file.format = SAVE_FORMAT.into();
    file.version = SAVE_VERSION_SUPPORTED;
    file.checksum = save_payload_checksum_parts(&file);
    file
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveRecovery {
    pub ok: bool,
    pub recovered_from_backup: bool,
    pub backup_index: u32,
    pub save: Option<SaveFile>,
    pub message_fa: String,
    pub message_en: String,
    pub error_code: String,
}

/// Try primary save text then backups in order; corrupted input never panics
/// and returns a clear fa/en recovery message.
pub fn recover_save(primary: &str, backups: &[String]) -> SaveRecovery {
    match migrate_save_text(primary) {
        Ok(save) => SaveRecovery {
            ok: true,
            recovered_from_backup: false,
            backup_index: 0,
            save: Some(save),
            message_fa: "ذخیره سالم خونده شد.".into(),
            message_en: "Save loaded cleanly.".into(),
            error_code: "SAVE_OK".into(),
        },
        Err(primary_err) => {
            for (i, text) in backups.iter().enumerate() {
                if let Ok(save) = migrate_save_text(text) {
                    return SaveRecovery {
                        ok: true,
                        recovered_from_backup: true,
                        backup_index: (i + 1) as u32,
                        save: Some(save),
                        message_fa: format!(
                            "فایل اصلی خراب بود؛ از نسخهٔ پشتیبان {} بازی برگشت.",
                            i + 1
                        ),
                        message_en: format!(
                            "The main save was corrupt; recovered from backup {}.",
                            i + 1
                        ),
                        error_code: "SAVE_RECOVERED_FROM_BACKUP".into(),
                    };
                }
            }
            SaveRecovery {
                ok: false,
                recovered_from_backup: false,
                backup_index: 0,
                save: None,
                message_fa: primary_err.message_fa,
                message_en: primary_err.message_en,
                error_code: primary_err.code,
            }
        }
    }
}

/// Rotate backup texts newest-first (index 0 = .bak1) keeping `rotation`.
pub fn rotate_backups(backups: &mut Vec<String>, previous_primary: &str, rotation: u32) {
    let keep = rotation.max(1) as usize;
    backups.insert(0, previous_primary.to_string());
    backups.truncate(keep);
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileState {
    pub profile_id: String,
    #[serde(default)]
    pub unlocked: BTreeSet<String>,
    #[serde(default)]
    pub unlocked_with_demo: BTreeSet<String>,
    #[serde(default)]
    pub unlocked_at_unix: BTreeMap<String, u64>,
    #[serde(default)]
    pub events: BTreeMap<String, f64>,
}

impl ProfileState {
    pub fn new(profile_id: &str) -> Self {
        Self {
            profile_id: profile_id.into(),
            unlocked: BTreeSet::new(),
            unlocked_with_demo: BTreeSet::new(),
            unlocked_at_unix: BTreeMap::new(),
            events: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileExportFile {
    pub format: String,
    pub version: u32,
    pub profile: ProfileDef,
    pub state: ProfileState,
    pub achievements: BTreeMap<String, bool>,
    pub schema: SaveSchemaConfig,
    pub telemetry: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileImportError {
    pub code: String,
    pub message_fa: String,
    pub message_en: String,
}

pub fn export_profile_file(
    profile: &ProfileDef,
    state: &ProfileState,
    cfg: &ProfileSaveConfig,
    demo: bool,
) -> String {
    let ach: BTreeMap<String, bool> = cfg
        .achievements
        .iter()
        .map(|a| {
            let unlocked = state.unlocked.contains(&a.id)
                || (demo && state.unlocked_with_demo.contains(&a.id));
            (a.id.clone(), unlocked)
        })
        .collect();
    let file = ProfileExportFile {
        format: PROFILE_FORMAT.into(),
        version: 1,
        profile: profile.clone(),
        state: state.clone(),
        achievements: ach,
        schema: cfg.save.clone(),
        telemetry: false,
    };
    let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
    text.push('\n');
    text
}

pub fn import_profile_file(text: &str) -> Result<ProfileExportFile, ProfileImportError> {
    let value: Value = serde_json::from_str(text).map_err(|_| ProfileImportError {
        code: "PROFILE_IMPORT_BAD_JSON".into(),
        message_fa: "فایل پروفایل قابل خواندن نیست؛ شاید خراب شده.".into(),
        message_en: "The profile file could not be read; it may be corrupt.".into(),
    })?;
    let obj = value.as_object().ok_or_else(|| ProfileImportError {
        code: "PROFILE_IMPORT_BAD_FORMAT".into(),
        message_fa: "این فایل فایل پروفایل تریادیا نیست.".into(),
        message_en: "This is not a Triadia profile file.".into(),
    })?;
    if obj.get("format").and_then(|v| v.as_str()) != Some(PROFILE_FORMAT) {
        return Err(ProfileImportError {
            code: "PROFILE_IMPORT_BAD_FORMAT".into(),
            message_fa: "فرمت فایل پروفایل شناخته نشد.".into(),
            message_en: "The profile file format is not recognised.".into(),
        });
    }
    if obj.get("version").and_then(|v| v.as_u64()) != Some(1) {
        return Err(ProfileImportError {
            code: "PROFILE_IMPORT_VERSION".into(),
            message_fa: "نسخهٔ فایل پروفایل پشتیبانی نمی‌شه.".into(),
            message_en: "This profile file version is not supported.".into(),
        });
    }
    if obj
        .get("telemetry")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        return Err(ProfileImportError {
            code: "PROFILE_IMPORT_TELEMETRY".into(),
            message_fa: "فایل پروفایل نباید اطلاعات تله‌متری داشته باشه.".into(),
            message_en: "A profile file must not contain telemetry data.".into(),
        });
    }
    let file: ProfileExportFile =
        serde_json::from_value(value).map_err(|_| ProfileImportError {
            code: "PROFILE_IMPORT_CORRUPT".into(),
            message_fa: "محتوای فایل پروفایل ناقصه.".into(),
            message_en: "The profile file contents are incomplete.".into(),
        })?;
    if file.telemetry {
        return Err(ProfileImportError {
            code: "PROFILE_IMPORT_TELEMETRY".into(),
            message_fa: "فایل پروفایل نباید اطلاعات تله‌متری داشته باشه.".into(),
            message_en: "A profile file must not contain telemetry data.".into(),
        });
    }
    if file.profile.id.trim().is_empty() || file.profile.name.trim().is_empty() {
        return Err(ProfileImportError {
            code: "PROFILE_IMPORT_CORRUPT".into(),
            message_fa: "نام یا شناسهٔ پروفایل در فایل نیست.".into(),
            message_en: "The profile name or id is missing from the file.".into(),
        });
    }
    Ok(file)
}

/// Unlock exactly once per profile. Returns true only on the first unlock.
pub fn unlock_once(
    state: &mut ProfileState,
    achievement_id: &str,
    now_unix: u64,
    demo: bool,
) -> bool {
    if state.unlocked.contains(achievement_id)
        || (demo && state.unlocked_with_demo.contains(achievement_id))
    {
        return false;
    }
    state.unlocked.insert(achievement_id.to_string());
    if demo {
        state.unlocked_with_demo.insert(achievement_id.to_string());
    }
    state
        .unlocked_at_unix
        .insert(achievement_id.to_string(), now_unix);
    true
}

pub fn reset_profile_state(state: &mut ProfileState) {
    state.unlocked.clear();
    state.unlocked_with_demo.clear();
    state.unlocked_at_unix.clear();
    state.events.clear();
}

/// Evaluate related triggers for an event/value and unlock matching
/// achievements once. Returns newly unlocked definitions in def order.
pub fn evaluate_achievements(
    state: &mut ProfileState,
    defs: &[AchievementDef],
    kind: &str,
    key: &str,
    value: f64,
    now_unix: u64,
    demo: bool,
) -> Vec<AchievementDef> {
    if kind == "variable" || kind == "graph_event" {
        let entry = state.events.entry(format!("{kind}:{key}")).or_insert(0.0);
        *entry = if kind == "graph_event" {
            entry.max(value)
        } else {
            value
        };
    }
    let mut out = Vec::new();
    for a in defs {
        let matched = match a.trigger_kind.as_str() {
            "score" => kind == "score" && value >= a.threshold,
            "variable" => kind == "variable" && a.trigger_key == key && value >= a.threshold,
            "graph_event" => kind == "graph_event" && a.trigger_key == key && value >= a.threshold,
            "manual" => kind == "manual" && a.trigger_key == key,
            _ => false,
        };
        if matched && unlock_once(state, &a.id, now_unix, demo) {
            out.push(a.clone());
        }
    }
    out
}

pub fn achievement_toast(def: &AchievementDef, fa: bool) -> String {
    if fa {
        format!("دستاورد باز شد: {}", def.name_fa)
    } else {
        format!("Achievement unlocked: {}", def.name_en)
    }
}

pub fn profile_save_report(project: &Project) -> Value {
    let cfg = &project.profile_save;
    let issues = validate_profiles_saves(cfg);
    let active = cfg.profile(&cfg.active_profile_id).cloned();
    let presets: Vec<Value> = profile_save_presets()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id, "nameFa": p.name_fa, "nameEn": p.name_en,
                "descriptionFa": p.description_fa, "descriptionEn": p.description_en,
                "config": p.config,
            })
        })
        .collect();
    let active_id = cfg.active_profile_id.clone();
    let color = active
        .as_ref()
        .map(|p| p.color.clone())
        .unwrap_or_else(|| "#4f9be8".into());
    let slot_previews: Vec<Value> = (1..=cfg.save.slots)
        .map(|slot| {
            let seed = active_id
                .bytes()
                .chain(slot.to_le_bytes())
                .fold(17u64, |acc, b| acc.wrapping_mul(131).wrapping_add(b as u64));
            json!({
                "slot": slot,
                "profileId": cfg.active_profile_id,
                "thumbnailSeed": seed,
                "thumbnailColor": color,
                "status": "empty",
            })
        })
        .collect();
    let toast_fa = cfg.achievements.first().map(|a| achievement_toast(a, true));
    let toast_en = cfg
        .achievements
        .first()
        .map(|a| achievement_toast(a, false));
    json!({
        "config": cfg,
        "activeProfile": active,
        "presets": presets,
        "avatars": AVATARS,
        "triggerKinds": TRIGGER_KINDS,
        "colorFilters": COLOR_FILTERS,
        "saveFormat": SAVE_FORMAT,
        "saveVersion": SAVE_VERSION_SUPPORTED,
        "slotPreviews": slot_previews,
        "toastFa": toast_fa,
        "toastEn": toast_en,
        "issues": issues,
        "privacy": {
            "telemetry": false,
            "noteFa": "همه‌چیز آفلاین روی همین دستگاه می‌مونه؛ هیچ داده‌ای بدون اجازهٔ تو فرستاده نمی‌شه.",
            "noteEn": "Everything stays offline on this device; nothing is sent anywhere without your permission.",
        },
        "limits": { "maxProfiles": MAX_PROFILES, "maxAchievements": MAX_ACHIEVEMENTS },
        "migration": {
            "supported": [1, 2],
            "current": SAVE_VERSION_SUPPORTED,
            "backupRotation": cfg.save.backup_rotation,
            "atomic": true,
        },
    })
}
