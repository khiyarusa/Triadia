//! Stage 45 living environment: water surfaces, weather schedules, lightning,
//! day-night extras and their preset budgets, shared by preview, Play and export.

use crate::types::{DayNightCycle, Preset, Project};
use crate::vfx::{vfx_budget, WeatherConfig};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const WATER_PRESETS: [&str; 3] = ["plane", "lake", "ocean"];
pub const REFLECTION_MODES: [&str; 3] = ["none", "probe", "screen"];
pub const WEATHER_KINDS: [&str; 4] = ["clear", "rain", "snow", "fog"];
pub const MAX_SCHEDULE_PHASES: usize = 12;

fn default_preset() -> String {
    "lake".into()
}
fn default_size() -> [f64; 2] {
    [24.0, 18.0]
}
fn default_pos() -> [f64; 3] {
    [0.0, -0.2, 0.0]
}
fn default_wave_height() -> f64 {
    0.25
}
fn default_wave_speed() -> f64 {
    1.0
}
fn default_reflection() -> String {
    "probe".into()
}
fn default_true() -> bool {
    true
}
fn default_shallow() -> String {
    "#2f8fb8".into()
}
fn default_deep() -> String {
    "#0b3d5c".into()
}
fn default_foam() -> String {
    "#e8f6ff".into()
}
fn default_phase_kind() -> String {
    "clear".into()
}
fn default_phase_density() -> f64 {
    0.5
}
fn default_phase_fog() -> f64 {
    0.01
}
fn default_phase_wind() -> [f64; 3] {
    [0.6, 0.0, 0.2]
}
fn default_phase_duration() -> f64 {
    20.0
}
fn default_lightning() -> f64 {
    9.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WaterConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_preset")]
    pub preset: String,
    #[serde(default)]
    pub level: f64,
    #[serde(default = "default_size")]
    pub size: [f64; 2],
    #[serde(default = "default_pos")]
    pub position: [f64; 3],
    #[serde(default = "default_wave_height")]
    pub wave_height: f64,
    #[serde(default = "default_wave_speed")]
    pub wave_speed: f64,
    #[serde(default = "default_reflection")]
    pub reflection: String,
    #[serde(default = "default_true")]
    pub refraction: bool,
    #[serde(default = "default_true")]
    pub foam: bool,
    #[serde(default = "default_true")]
    pub buoyancy: bool,
    #[serde(default = "default_shallow")]
    pub shallow_color: String,
    #[serde(default = "default_deep")]
    pub deep_color: String,
    #[serde(default = "default_foam")]
    pub foam_color: String,
}

impl Default for WaterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: default_preset(),
            level: 0.0,
            size: default_size(),
            position: default_pos(),
            wave_height: default_wave_height(),
            wave_speed: default_wave_speed(),
            reflection: default_reflection(),
            refraction: true,
            foam: true,
            buoyancy: true,
            shallow_color: default_shallow(),
            deep_color: default_deep(),
            foam_color: default_foam(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherPhase {
    pub id: String,
    #[serde(default)]
    pub at_secs: f64,
    #[serde(default = "default_phase_kind")]
    pub kind: String,
    #[serde(default = "default_phase_density")]
    pub density: f64,
    #[serde(default = "default_phase_fog")]
    pub fog_density: f64,
    #[serde(default = "default_phase_wind")]
    pub wind: [f64; 3],
    #[serde(default = "default_phase_duration")]
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherSchedule {
    #[serde(default)]
    pub phases: Vec<WeatherPhase>,
    #[serde(default)]
    pub looped: bool,
    #[serde(default)]
    pub lightning: bool,
    #[serde(default = "default_lightning")]
    pub lightning_interval_secs: f64,
}

impl Default for WeatherSchedule {
    fn default() -> Self {
        Self {
            phases: Vec::new(),
            looped: false,
            lightning: false,
            lightning_interval_secs: default_lightning(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EnvironmentDynamics {
    pub water: WaterConfig,
    pub schedule: WeatherSchedule,
}

impl EnvironmentDynamics {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn is_active(&self) -> bool {
        self.water.enabled || !self.schedule.phases.is_empty() || self.schedule.lightning
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentIssue {
    pub code: String,
    pub severity: String,
    pub message_fa: String,
    pub message_en: String,
}

fn issue(code: &str, severity: &str, fa: &str, en: &str) -> EnvironmentIssue {
    EnvironmentIssue {
        code: code.into(),
        severity: severity.into(),
        message_fa: fa.into(),
        message_en: en.into(),
    }
}

fn valid_hex(hex: &str) -> bool {
    let b = hex.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

fn finite3(v: [f64; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn finite2(v: [f64; 2]) -> bool {
    v.iter().all(|x| x.is_finite())
}

pub fn validate_environment(dynamics: &EnvironmentDynamics) -> Vec<EnvironmentIssue> {
    let mut out = Vec::new();
    let w = &dynamics.water;
    if w.enabled {
        if !WATER_PRESETS.contains(&w.preset.as_str()) {
            out.push(issue(
                "ENV_WATER_BAD_PRESET",
                "error",
                "نوع آب باید دریاچه، اقیانوس یا صفحهٔ ساده باشه.",
                "Water preset must be plane, lake or ocean.",
            ));
        }
        if !finite2(w.size)
            || w.size[0] < 1.0
            || w.size[1] < 1.0
            || w.size[0] > 400.0
            || w.size[1] > 400.0
        {
            out.push(issue(
                "ENV_WATER_BAD_SIZE",
                "error",
                "اندازهٔ آب باید بین ۱ و ۴۰۰ متر باشه.",
                "Water size must be between 1 and 400 metres.",
            ));
        }
        if !finite3(w.position) || !w.level.is_finite() || w.level.abs() > 1000.0 {
            out.push(issue(
                "ENV_WATER_BAD_POSITION",
                "error",
                "جای آب یا سطح آن نامعتبره.",
                "Water position or level is not valid.",
            ));
        }
        if !w.wave_height.is_finite() || !(0.0..=2.0).contains(&w.wave_height) {
            out.push(issue(
                "ENV_WATER_WAVE_RANGE",
                "error",
                "ارتفاع موج باید بین ۰ و ۲ باشه.",
                "Wave height must be between 0 and 2.",
            ));
        }
        if !w.wave_speed.is_finite() || !(0.0..=8.0).contains(&w.wave_speed) {
            out.push(issue(
                "ENV_WATER_SPEED_RANGE",
                "error",
                "سرعت موج باید بین ۰ و ۸ باشه.",
                "Wave speed must be between 0 and 8.",
            ));
        }
        if !REFLECTION_MODES.contains(&w.reflection.as_str()) {
            out.push(issue(
                "ENV_WATER_BAD_REFLECTION",
                "error",
                "حالت بازتاب باید خاموش، پروب یا صفحه‌ای باشه.",
                "Reflection mode must be none, probe or screen.",
            ));
        }
        for (hex, code) in [
            (&w.shallow_color, "ENV_WATER_BAD_COLOR"),
            (&w.deep_color, "ENV_WATER_BAD_COLOR"),
            (&w.foam_color, "ENV_WATER_BAD_COLOR"),
        ] {
            if !valid_hex(hex) {
                out.push(issue(
                    code,
                    "error",
                    "رنگ آب باید به شکل #rrggbb باشه.",
                    "Water colours must use #rrggbb hex values.",
                ));
                break;
            }
        }
    }
    let s = &dynamics.schedule;
    if s.phases.len() > MAX_SCHEDULE_PHASES {
        out.push(issue(
            "ENV_SCHEDULE_TOO_MANY",
            "error",
            "برنامهٔ آب‌وهوا حداکثر ۱۲ مرحله داره.",
            "A weather schedule can have at most 12 phases.",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for (i, p) in s.phases.iter().enumerate() {
        if p.id.trim().is_empty() || !seen.insert(p.id.clone()) {
            out.push(issue(
                "ENV_SCHEDULE_BAD_ID",
                "error",
                "شناسهٔ هر مرحله باید یکتا و غیرخالی باشه.",
                "Each weather phase needs a unique non-empty id.",
            ));
        }
        if !WEATHER_KINDS.contains(&p.kind.as_str()) {
            out.push(issue(
                "ENV_SCHEDULE_BAD_KIND",
                "error",
                "نوع آب‌وهوا باید صاف، باران، برف یا مه باشه.",
                "Weather kind must be clear, rain, snow or fog.",
            ));
        }
        if !p.at_secs.is_finite() || p.at_secs < 0.0 || p.at_secs > 86400.0 {
            out.push(issue(
                "ENV_SCHEDULE_BAD_TIME",
                "error",
                "زمان شروع مرحله باید بین ۰ تا ۸۶۴۰۰ ثانیه باشه.",
                "Phase start time must be between 0 and 86400 seconds.",
            ));
        }
        if i > 0 && p.at_secs < s.phases[i - 1].at_secs {
            out.push(issue(
                "ENV_SCHEDULE_ORDER",
                "error",
                "مرحله‌های آب‌وهوا باید به ترتیب زمان چیده بشن.",
                "Weather phases must be ordered by start time.",
            ));
        }
        if !p.density.is_finite() || !(0.0..=1.0).contains(&p.density) {
            out.push(issue(
                "ENV_SCHEDULE_DENSITY_RANGE",
                "error",
                "چگالی بارش باید بین ۰ و ۱ باشه.",
                "Weather density must be between 0 and 1.",
            ));
        }
        if !p.fog_density.is_finite() || !(0.0..=0.2).contains(&p.fog_density) {
            out.push(issue(
                "ENV_SCHEDULE_FOG_RANGE",
                "error",
                "چگالی مه باید بین ۰ و ۰٫۲ باشه.",
                "Fog density must be between 0 and 0.2.",
            ));
        }
        if !finite3(p.wind) {
            out.push(issue(
                "ENV_SCHEDULE_WIND",
                "error",
                "مقدار باد نامعتبره.",
                "Wind values are not valid.",
            ));
        }
        if !p.duration_secs.is_finite() || p.duration_secs <= 0.0 || p.duration_secs > 86400.0 {
            out.push(issue(
                "ENV_SCHEDULE_DURATION",
                "error",
                "مدت هر مرحله باید بین ۰٫۱ تا ۸۶۴۰۰ ثانیه باشه.",
                "Phase duration must be between 0.1 and 86400 seconds.",
            ));
        }
    }
    if !s.lightning_interval_secs.is_finite() || !(1.0..=60.0).contains(&s.lightning_interval_secs)
    {
        out.push(issue(
            "ENV_LIGHTNING_INTERVAL",
            "error",
            "فاصلهٔ آذرخش باید بین ۱ تا ۶۰ ثانیه باشه.",
            "Lightning interval must be between 1 and 60 seconds.",
        ));
    }
    if s.lightning && s.phases.iter().all(|p| p.kind != "rain") && s.phases.is_empty() {
        out.push(issue(
            "ENV_LIGHTNING_WITHOUT_RAIN",
            "warning",
            "آذرخش بدون مرحلهٔ باران بیشتر شبیه نور تصادفیه؛ باران اضافه کن.",
            "Lightning without a rain phase looks accidental; add rain or turn lightning off.",
        ));
    }
    out
}

pub fn environment_errors(project: &Project) -> Vec<EnvironmentIssue> {
    validate_environment(&project.environment_dynamics)
        .into_iter()
        .filter(|i| i.severity == "error")
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentCost {
    pub score: u32,
    pub preset: String,
    pub budget: u32,
    pub level: String,
    pub within_budget: bool,
    pub weather_particles: u32,
    pub water_active: bool,
    pub reflection_effective: String,
    pub compatibility_fallback: bool,
    pub lightning: bool,
    pub warning_fa: String,
    pub warning_en: String,
}

fn preset_key(preset: Preset) -> &'static str {
    match preset {
        Preset::Weak => "weak",
        Preset::Balanced => "balanced",
        Preset::Ultra => "ultra",
    }
}

/// Effective water reflection for a preset: weak systems fall back from
/// screen reflections to probe/none, documented in preview and export.
pub fn effective_reflection(water: &WaterConfig, preset: Preset) -> String {
    if !water.enabled {
        return "none".into();
    }
    match (water.reflection.as_str(), preset) {
        ("screen", Preset::Weak) => "none".into(),
        ("probe", Preset::Weak) => "none".into(),
        (m, _) => m.into(),
    }
}

/// Worst-case requested weather particles across all schedule phases (or the
/// current static weather when no schedule is authored), clamped to budget.
pub fn schedule_weather_particles(
    dynamics: &EnvironmentDynamics,
    weather: &WeatherConfig,
    preset: Preset,
) -> u32 {
    let cap = vfx_budget(preset).max_weather_particles;
    if dynamics.schedule.phases.is_empty() {
        return crate::vfx::weather_particles(weather, preset);
    }
    let mut worst = 0u32;
    for p in &dynamics.schedule.phases {
        if p.kind == "clear" || p.kind == "fog" {
            continue;
        }
        let requested = (p.density.clamp(0.0, 1.0) * 300.0).round() as u32;
        worst = worst.max(requested.min(cap));
    }
    worst
}

pub fn environment_cost(
    project: &Project,
    water: &WaterConfig,
    schedule: &WeatherSchedule,
) -> EnvironmentCost {
    let preset = project.settings.preset;
    let pkey = preset_key(preset);
    let dynm = EnvironmentDynamics {
        water: water.clone(),
        schedule: schedule.clone(),
    };
    let weather_particles = schedule_weather_particles(&dynm, &project.vfx.weather, preset);
    let mut score = 0u32;
    if water.enabled {
        score += 1;
        score += if water.wave_height > 0.05 { 1 } else { 0 };
        score += match effective_reflection(water, preset).as_str() {
            "screen" => 2,
            "probe" => 1,
            _ => 0,
        };
        if water.refraction {
            score += 1;
        }
        if water.foam {
            score += 1;
        }
    }
    if !schedule.phases.is_empty() {
        score += 1;
    }
    if weather_particles > 0 {
        score += 1 + weather_particles / 180;
    }
    if schedule.lightning {
        score += 1;
    }
    let budget = match preset {
        Preset::Weak => 5,
        Preset::Balanced => 9,
        Preset::Ultra => 14,
    };
    let within_budget = score <= budget;
    let level = if score <= budget * 6 / 10 {
        "low"
    } else if within_budget {
        "medium"
    } else {
        "high"
    };
    let compatibility_fallback = water.enabled
        && (water.refraction || water.reflection == "screen")
        && preset == Preset::Weak;
    let warnings = validate_environment(&dynm);
    let extra = warnings
        .iter()
        .find(|i| i.code == "ENV_LIGHTNING_WITHOUT_RAIN")
        .map(|i| (i.message_fa.clone(), i.message_en.clone()))
        .unwrap_or_default();
    let (mut warning_fa, mut warning_en) = extra;
    if !within_budget {
        warning_fa = format!(
            "هزینهٔ آب‌وهوا {score} از بودجهٔ پریست ({budget}) بیشتره؛ چگالی بارش یا بازتاب رو کم کن."
        );
        warning_en = format!(
            "Environment cost {score} is above the {pkey} preset budget ({budget}); reduce weather density or reflections."
        );
    } else if compatibility_fallback {
        warning_fa = "بازتاب و شکست آب در حالت ضعیف ساده می‌شه تا بازی روان بمونه.".into();
        warning_en =
            "Water reflection/refraction is simplified on the weak preset to keep play smooth."
                .into();
    }
    EnvironmentCost {
        score,
        preset: pkey.into(),
        budget,
        level: level.into(),
        within_budget,
        weather_particles,
        water_active: water.enabled,
        reflection_effective: effective_reflection(water, preset),
        compatibility_fallback,
        lightning: schedule.lightning,
        warning_fa,
        warning_en,
    }
}

pub struct EnvironmentPresetDef {
    pub id: &'static str,
    pub name_fa: &'static str,
    pub name_en: &'static str,
    pub description_fa: &'static str,
    pub description_en: &'static str,
    pub hour: f64,
    pub weather: WeatherConfig,
    pub dynamics: EnvironmentDynamics,
}

fn water_with(preset: &str) -> WaterConfig {
    match preset {
        "plane" => WaterConfig {
            enabled: true,
            preset: "plane".into(),
            wave_height: 0.05,
            reflection: "none".into(),
            refraction: false,
            foam: false,
            buoyancy: true,
            ..WaterConfig::default()
        },
        "ocean" => WaterConfig {
            enabled: true,
            preset: "ocean".into(),
            size: [90.0, 70.0],
            level: -0.1,
            wave_height: 0.55,
            wave_speed: 1.3,
            reflection: "screen".into(),
            refraction: true,
            foam: true,
            ..WaterConfig::default()
        },
        _ => WaterConfig {
            enabled: true,
            preset: "lake".into(),
            size: [28.0, 22.0],
            wave_height: 0.18,
            wave_speed: 0.7,
            reflection: "probe".into(),
            ..WaterConfig::default()
        },
    }
}

fn weather_of(kind: &str, density: f64) -> WeatherConfig {
    WeatherConfig {
        enabled: kind != "clear",
        kind: kind.into(),
        density,
        ..WeatherConfig::default()
    }
}

pub fn environment_presets() -> Vec<EnvironmentPresetDef> {
    let phase = |id: &str, at: f64, kind: &str, density: f64, dur: f64| WeatherPhase {
        id: id.into(),
        at_secs: at,
        kind: kind.into(),
        density,
        fog_density: if kind == "fog" { 0.04 } else { 0.01 },
        wind: [0.6, 0.0, 0.2],
        duration_secs: dur,
    };
    vec![
        EnvironmentPresetDef {
            id: "lake_noon",
            name_fa: "دریاچهٔ نیم‌روز",
            name_en: "Lake at noon",
            description_fa: "دریاچهٔ آروم با موج ملایم و کف ساحلی، آسمان صاف.",
            description_en: "Calm lake with gentle waves and shore foam under a clear noon sky.",
            hour: 12.0,
            weather: weather_of("clear", 0.3),
            dynamics: EnvironmentDynamics {
                water: water_with("lake"),
                schedule: WeatherSchedule::default(),
            },
        },
        EnvironmentPresetDef {
            id: "ocean_sunset",
            name_fa: "اقیانوس هنگام غروب",
            name_en: "Ocean at sunset",
            description_fa: "اقیانوس باز با موج بلندتر و بازتاب صفحه‌ای زیر نور غروب.",
            description_en: "Open ocean with taller waves and screen reflections under sunset light.",
            hour: 18.2,
            weather: weather_of("clear", 0.2),
            dynamics: EnvironmentDynamics {
                water: water_with("ocean"),
                schedule: WeatherSchedule::default(),
            },
        },
        EnvironmentPresetDef {
            id: "rain_storm",
            name_fa: "طوفان بارانی",
            name_en: "Rain storm",
            description_fa: "باران تند با باد، آذرخش و سطح خیس؛ صداها خودکار پخش می‌شن.",
            description_en: "Heavy rain with wind, lightning and wet surfaces; rain and wind loops play automatically.",
            hour: 16.0,
            weather: WeatherConfig {
                enabled: true,
                kind: "rain".into(),
                density: 0.8,
                wind: [1.4, 0.0, 0.5],
                splash_collision: true,
                gameplay_hooks: vec![
                    "wet_ground".into(),
                    "reduced_traction".into(),
                    "rain_splash".into(),
                    "audio_rain".into(),
                ],
                ..WeatherConfig::default()
            },
            dynamics: EnvironmentDynamics {
                water: WaterConfig::default(),
                schedule: WeatherSchedule {
                    phases: vec![
                        phase("clear-start", 0.0, "clear", 0.2, 15.0),
                        phase("storm", 15.0, "rain", 0.85, 35.0),
                        phase("fog-after", 50.0, "fog", 0.4, 25.0),
                    ],
                    looped: true,
                    lightning: true,
                    lightning_interval_secs: 6.0,
                },
            },
        },
        EnvironmentPresetDef {
            id: "snow_day",
            name_fa: "روز برفی",
            name_en: "Snow day",
            description_fa: "برف آرام روی دریاچهٔ یخ‌زده با دید مه‌آلود.",
            description_en: "Soft snow over a cold lake with hazy visibility.",
            hour: 10.0,
            weather: weather_of("snow", 0.55),
            dynamics: EnvironmentDynamics {
                water: WaterConfig {
                    wave_height: 0.06,
                    reflection: "none".into(),
                    refraction: false,
                    ..water_with("lake")
                },
                schedule: WeatherSchedule {
                    phases: vec![
                        phase("snow", 0.0, "snow", 0.6, 30.0),
                        phase("fog", 30.0, "fog", 0.3, 20.0),
                    ],
                    looped: true,
                    lightning: false,
                    lightning_interval_secs: default_lightning(),
                },
            },
        },
        EnvironmentPresetDef {
            id: "fog_morning",
            name_fa: "صبح مه‌آلود",
            name_en: "Foggy morning",
            description_fa: "مهٔ غلیظ صبحگاهی با نمای کم برای بازی‌های تعقیب و معمایی.",
            description_en: "Thick morning fog with low visibility for chases and mysteries.",
            hour: 7.0,
            weather: WeatherConfig {
                enabled: true,
                kind: "fog".into(),
                density: 0.5,
                fog_density: 0.05,
                gameplay_hooks: vec!["visibility_fog".into(), "wet_ground".into()],
                ..WeatherConfig::default()
            },
            dynamics: EnvironmentDynamics {
                water: WaterConfig::default(),
                schedule: WeatherSchedule::default(),
            },
        },
    ]
}

pub fn environment_preset(id: &str) -> Option<EnvironmentPresetDef> {
    environment_presets().into_iter().find(|p| p.id == id)
}

pub fn environment_sentences(dynamics: &EnvironmentDynamics, fa: bool) -> Vec<String> {
    let mut out = Vec::new();
    let w = &dynamics.water;
    if w.enabled {
        out.push(if fa {
            let kind = match w.preset.as_str() {
                "ocean" => "اقیانوس",
                "plane" => "صفحهٔ آب",
                _ => "دریاچه",
            };
            format!(
                "آب: {} با ارتفاع موج {} و سرعت {}، بازتاب {} و کف {}.",
                kind,
                w.wave_height,
                w.wave_speed,
                match w.reflection.as_str() {
                    "screen" => "صفحه‌ای",
                    "probe" => "پروبی",
                    _ => "خاموش",
                },
                if w.foam { "فعال" } else { "خاموش" }
            )
        } else {
            format!(
                "Water: {} with wave height {} and speed {}, {} reflections and foam {}.",
                w.preset,
                w.wave_height,
                w.wave_speed,
                w.reflection,
                if w.foam { "on" } else { "off" }
            )
        });
    }
    if !dynamics.schedule.phases.is_empty() {
        let names: Vec<String> = dynamics
            .schedule
            .phases
            .iter()
            .map(|p| {
                if fa {
                    match p.kind.as_str() {
                        "rain" => "باران",
                        "snow" => "برف",
                        "fog" => "مه",
                        _ => "صاف",
                    }
                    .to_string()
                } else {
                    p.kind.clone()
                }
            })
            .collect();
        out.push(if fa {
            format!(
                "برنامهٔ آب‌وهوا: {} مرحله ({}){}.",
                dynamics.schedule.phases.len(),
                names.join("، "),
                if dynamics.schedule.looped {
                    " و تکرارشونده"
                } else {
                    ""
                }
            )
        } else {
            format!(
                "Weather schedule: {} phase(s) ({}){}.",
                dynamics.schedule.phases.len(),
                names.join(", "),
                if dynamics.schedule.looped {
                    ", looped"
                } else {
                    ""
                }
            )
        });
    }
    if dynamics.schedule.lightning {
        out.push(if fa {
            format!(
                "آذرخش هر {} ثانیه یک‌بار با نور کم‌شدت برای افراد حساس.",
                dynamics.schedule.lightning_interval_secs
            )
        } else {
            format!(
                "Lightning every {} seconds with reduced flash intensity for light sensitivity.",
                dynamics.schedule.lightning_interval_secs
            )
        });
    }
    out
}

/// Compile a deterministic Godot spatial shader from the water config. Weak
/// preset drops screen reflections/refraction to simple transparency.
pub fn compile_water_shader(water: &WaterConfig, preset: Preset) -> String {
    let weak = preset == Preset::Weak;
    let refl = effective_reflection(water, preset);
    let mut s = String::new();
    s.push_str("shader_type spatial;\n");
    s.push_str(&format!(
        "uniform vec4 shallow_color : source_color = vec4({});\n",
        hex_vec(&water.shallow_color)
    ));
    s.push_str(&format!(
        "uniform vec4 deep_color : source_color = vec4({});\n",
        hex_vec(&water.deep_color)
    ));
    s.push_str(&format!(
        "uniform vec4 foam_color : source_color = vec4({});\n",
        hex_vec(&water.foam_color)
    ));
    s.push_str(&format!(
        "uniform float wave_height = {:.4};\nuniform float wave_speed = {:.4};\nuniform float foam_enabled = {};\n",
        water.wave_height,
        water.wave_speed,
        if water.foam { 1.0 } else { 0.0 }
    ));
    if water.refraction && !weak {
        s.push_str("uniform sampler2D screen_tex : hint_screen_texture, filter_linear_mipmap;\n");
    }
    s.push_str("varying vec2 world_xz;\n");
    s.push_str("void vertex() {\n\tworld_xz = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xz;\n");
    s.push_str("\tfloat w = sin(world_xz.x * 0.35 + TIME * wave_speed) * 0.5 + cos(world_xz.y * 0.27 + TIME * wave_speed * 0.7) * 0.5;\n");
    s.push_str("\tVERTEX.y += w * wave_height;\n}\n");
    s.push_str("void fragment() {\n");
    s.push_str("\tfloat dist = clamp(length(world_xz) / 28.0, 0.0, 1.0);\n");
    s.push_str("\tALBEDO = mix(shallow_color.rgb, deep_color.rgb, dist);\n");
    s.push_str("\tROUGHNESS = 0.12;\n\tMETALLIC = 0.15;\n");
    if refl == "screen" && !weak && !water.refraction {
        s.push_str("\tfloat fres = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 3.0);\n");
        s.push_str("\tALBEDO = mix(ALBEDO, vec3(0.75, 0.88, 1.0), fres * 0.45);\n");
    }
    if water.refraction && !weak {
        s.push_str("\tvec2 uv = SCREEN_UV + NORMAL.xz * 0.015;\n");
        s.push_str("\tALBEDO = mix(ALBEDO, texture(screen_tex, uv).rgb, 0.35);\n");
    } else if water.refraction && weak {
        s.push_str("\tALBEDO = mix(ALBEDO, vec3(0.35, 0.55, 0.7), 0.25);\n");
    }
    if water.foam {
        s.push_str("\tfloat edge = smoothstep(0.82, 1.0, dist);\n");
        s.push_str("\tALBEDO = mix(ALBEDO, foam_color.rgb, edge * foam_enabled);\n");
    }
    s.push_str("\tALPHA = 0.82;\n}\n");
    s
}

fn hex_vec(hex: &str) -> String {
    if !valid_hex(hex) {
        return "1.0, 1.0, 1.0, 1.0".into();
    }
    let p = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(255) as f64 / 255.0;
    format!("{:.4}, {:.4}, {:.4}, 1.0", p(1), p(3), p(5))
}

pub fn day_night_summary(cycle: &DayNightCycle, fa: bool) -> String {
    if fa {
        format!(
            "چرخهٔ شبانه‌روز: شروع ساعت {}، مدت {} ثانیه، {} و {}{}.",
            cycle.start_hour,
            cycle.duration_secs,
            if cycle.loops {
                "تکرارشونده"
            } else {
                "یک‌بار"
            },
            if cycle.auto_lamps {
                "روشن‌شدن خودکار چراغ‌ها"
            } else {
                "چراغ‌ها دستی"
            },
            if cycle.moon_enabled {
                "، ماه فعال"
            } else {
                ""
            }
        )
    } else {
        format!(
            "Day-night cycle: starts {:.1}h, {}s long, {}{}{}.",
            cycle.start_hour,
            cycle.duration_secs,
            if cycle.loops { "looping" } else { "one-shot" },
            if cycle.auto_lamps {
                ", lamps auto-on"
            } else {
                ", lamps manual"
            },
            if cycle.moon_enabled { ", moon on" } else { "" }
        )
    }
}

pub fn environment_report(project: &Project) -> Value {
    let d = &project.environment_dynamics;
    let cost = environment_cost(project, &d.water, &d.schedule);
    let cycle = project
        .scenes
        .first()
        .and_then(|s| s.environment.day_night.clone());
    let presets: Vec<Value> = environment_presets()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "nameFa": p.name_fa,
                "nameEn": p.name_en,
                "descriptionFa": p.description_fa,
                "descriptionEn": p.description_en,
                "hour": p.hour,
                "weather": p.weather,
                "dynamics": p.dynamics,
            })
        })
        .collect();
    json!({
        "config": d,
        "weather": project.vfx.weather,
        "dayNight": cycle,
        "dayNightLabelFa": cycle.as_ref().map(|c| day_night_summary(c, true)),
        "dayNightLabelEn": cycle.as_ref().map(|c| day_night_summary(c, false)),
        "presets": presets,
        "waterPresets": WATER_PRESETS,
        "reflectionModes": REFLECTION_MODES,
        "weatherKinds": WEATHER_KINDS,
        "limits": { "maxSchedulePhases": MAX_SCHEDULE_PHASES },
        "renderer": crate::shader_graph::renderer_for_project(project),
        "cost": cost,
        "sentencesFa": environment_sentences(d, true),
        "sentencesEn": environment_sentences(d, false),
        "issues": validate_environment(d),
        "audio": {
            "rain": "procedural rain noise loop generated at runtime",
            "wind": "procedural filtered noise loop generated at runtime",
            "licence": "procedural (no downloaded asset)",
        },
    })
}
