//! Stage 52 onboarding and sample gallery: skippable/resumable local onboarding
//! state, complete procedural sample mini-games with recorded licences and
//! remix-as-my-project builders.

use crate::types::{Preset, Project};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const ONBOARDING_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingState {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub skipped: bool,
    #[serde(default)]
    pub step_index: usize,
    #[serde(default)]
    pub completed: Vec<String>,
}

fn default_version() -> u32 {
    ONBOARDING_VERSION
}

impl Default for OnboardingState {
    fn default() -> Self {
        Self {
            version: ONBOARDING_VERSION,
            skipped: false,
            step_index: 0,
            completed: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingStep {
    pub id: String,
    pub title_fa: String,
    pub title_en: String,
    pub tip_fa: String,
    pub tip_en: String,
    pub action: String,
}

pub fn onboarding_steps() -> Vec<OnboardingStep> {
    let s = |id: &str, tfa: &str, ten: &str, tfa_tip: &str, ten_tip: &str, action: &str| {
        OnboardingStep {
            id: id.into(),
            title_fa: tfa.into(),
            title_en: ten.into(),
            tip_fa: tfa_tip.into(),
            tip_en: ten_tip.into(),
            action: action.into(),
        }
    };
    vec![
        s("open_project", "یک بازی تازه باز کن", "Open a fresh game", "از «بازی تازه» یکی بساز یا از گالری یک نمونه رو باز کن.", "Create one under New game or remix a gallery sample.", "new"),
        s("place_object", "یک جسم بذار", "Place an object", "روی صحنه کلیک کن تا سکو یا جعبه اضافه بشه؛ با ابزار جابه‌جا ببرش.", "Click the scene to add a platform or box; move it with the Move tool.", "scene"),
        s("add_behavior", "بهش رفتار بده", "Give it a behaviour", "از کارت‌های رفتار یا گراف بصری استفاده کن: وقتی سکه جمع شد امتیاز بگیر.", "Use behavior cards or the visual graph: when a coin is collected, add score.", "graph"),
        s("preview", "پیش‌نمایش رو ببین", "Check the preview", "دوربین رو بچرخون و مطمئن شو جسم و رنگش درست دیده می‌شن.", "Orbit the camera and check the object and its colour look right.", "preview"),
        s("play", "Play رو بزن", "Press Play", "بازی رو در گودو اجرا کن؛ اگه جایی گیر کرد ربات‌های تست در تب فیزیک/ربات‌ها کمک می‌کنن.", "Run the game in Godot; test bots in the Playtest bots tab help find stuck spots.", "play"),
        s("export", "خروجی بگیر", "Export a build", "از تب Export یک بیلد ویندوز، لینوکس یا اندروید بساز؛ بسته‌ها صادقانه unsigned علامت می‌خورن.", "From Export build Windows, Linux or Android; packages are honestly labelled unsigned.", "export"),
    ]
}

pub fn onboarding_progress(state: &OnboardingState) -> f64 {
    let steps = onboarding_steps();
    let done = steps
        .iter()
        .filter(|s| state.completed.iter().any(|c| c == &s.id))
        .count();
    let ratio = if steps.is_empty() {
        1.0
    } else {
        done as f64 / steps.len() as f64
    };
    (ratio * 100.0).round() / 100.0
}

/// Parse local onboarding state; corrupt/older versions safely reset and
/// resume identity is preserved for valid JSON round-trips.
pub fn parse_onboarding_state(text: &str) -> OnboardingState {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return OnboardingState::default();
    };
    let Ok(mut state) = serde_json::from_value::<OnboardingState>(value) else {
        return OnboardingState::default();
    };
    if state.version != ONBOARDING_VERSION {
        return OnboardingState::default();
    }
    let valid: Vec<String> = onboarding_steps().into_iter().map(|s| s.id).collect();
    state.completed.retain(|c| valid.contains(c));
    state.step_index = state.step_index.min(valid.len().saturating_sub(1));
    state
}

pub fn complete_onboarding_step(state: &mut OnboardingState, step_id: &str) -> bool {
    if !onboarding_steps().iter().any(|s| s.id == step_id) {
        return false;
    }
    if !state.completed.iter().any(|c| c == step_id) {
        state.completed.push(step_id.to_string());
    }
    state.step_index = onboarding_steps()
        .iter()
        .position(|s| !state.completed.iter().any(|c| c == &s.id))
        .unwrap_or_else(|| onboarding_steps().len().saturating_sub(1));
    true
}

pub struct GallerySample {
    pub id: &'static str,
    pub title_fa: &'static str,
    pub title_en: &'static str,
    pub description_fa: &'static str,
    pub description_en: &'static str,
    pub teaches_fa: &'static str,
    pub teaches_en: &'static str,
    pub template_id: &'static str,
    pub licence: &'static str,
    pub source: &'static str,
    pub weak_preset_note_fa: &'static str,
    pub weak_preset_note_en: &'static str,
}

pub fn gallery_samples() -> Vec<GallerySample> {
    let lic = "procedural (Triadia built-in, no third-party assets)";
    let src = "Triadia built-in template builder";
    vec![
        GallerySample {
            id: "puzzle_coins",
            title_fa: "معمای سکه‌ها",
            title_en: "Coin puzzle",
            description_fa: "یک صحنهٔ کوتاه با سکو، ستاره و پرچم هدف که با گراف رفتاری امتیاز و برد رو نشون می‌ده.",
            description_en: "A short slice with platforms, stars and a goal flag, with a graph that tracks score and winning.",
            teaches_fa: "گراف بصری و هدف",
            teaches_en: "Visual graph and goals",
            template_id: "puzzle",
            licence: lic,
            source: src,
            weak_preset_note_fa: "سبک و کم‌حجم؛ روی حالت ضعیف هم روانه.",
            weak_preset_note_en: "Small and light; smooth on the weak preset too.",
        },
        GallerySample {
            id: "platformer_hop",
            title_fa: "پلتفرمر پرشی",
            title_en: "Platformer hop",
            description_fa: "سه مرحلهٔ سکو با شکاف‌ها، جمع‌آوری ستاره، چک‌پوینت و پرچم پایان.",
            description_en: "Three platform levels with gaps, collectibles, checkpoints and a finish flag.",
            teaches_fa: "فیزیک پلتفرمر و دوربین",
            teaches_en: "Platformer physics and camera",
            template_id: "platformer",
            licence: lic,
            source: src,
            weak_preset_note_fa: "بودجهٔ ذرات و نور کمه؛ روی ضعیف بیلد می‌شه.",
            weak_preset_note_en: "Light particles/lights; builds on weak preset.",
        },
        GallerySample {
            id: "racer_circuit",
            title_fa: "پیست مسابقه",
            title_en: "Racer circuit",
            description_fa: "یک پیست حلقه‌ای با ماشین بازیکن، دورشمار و رقبای ساده.",
            description_en: "A loop circuit with a player car, lap counter and simple rivals.",
            teaches_fa: "ماشین، دور و سرعت",
            teaches_en: "Vehicles, laps and speed",
            template_id: "racing",
            licence: lic,
            source: src,
            weak_preset_note_fa: "یک ماشین و رقبای کم؛ مناسب ضعیف.",
            weak_preset_note_en: "One car and few rivals; weak-friendly.",
        },
        GallerySample {
            id: "story_village",
            title_fa: "داستان دهکده",
            title_en: "Village story",
            description_fa: "دهکده‌ای با گفت‌وگوی فارسی/انگلیسی، مأموریت فانوس گم‌شده و موجودی.",
            description_en: "A village with fa/en dialogue, the Lost Lantern quest and inventory.",
            teaches_fa: "گفت‌وگو، مأموریت و RTL",
            teaches_en: "Dialogue, quests and RTL",
            template_id: "adventure",
            licence: lic,
            source: src,
            weak_preset_note_fa: "متن و گفت‌وگو روی ضعیف روانه.",
            weak_preset_note_en: "Text and dialogue run smoothly on weak.",
        },
        GallerySample {
            id: "weather_lake",
            title_fa: "دریاچهٔ طوفانی",
            title_en: "Stormy lake",
            description_fa: "دریاچه با موج، باران، آذرخش و برنامهٔ آب‌وهوا؛ نمونهٔ زندهٔ محیط.",
            description_en: "A lake with waves, rain, lightning and a weather schedule; a living environment sample.",
            teaches_fa: "آب، آب‌وهوا و شبانه‌روز",
            teaches_en: "Water, weather and day-night",
            template_id: "weather",
            licence: lic,
            source: src,
            weak_preset_note_fa: "بازتاب و شکست روی ضعیف ساده می‌شه و باران سقف داره.",
            weak_preset_note_en: "Reflection/refraction simplify on weak and rain is capped.",
        },
    ]
}

/// Build a complete remixable project for a gallery sample using the maker's
/// own template builders; licences/sources are procedural and preserved in
/// project metadata.
pub fn build_sample_project(
    project_id: &str,
    sample_id: &str,
    name_fa: &str,
    name_en: &str,
) -> Result<Project, String> {
    let Some(sample) = gallery_samples().into_iter().find(|s| s.id == sample_id) else {
        return Err(format!("unknown sample: {sample_id}"));
    };
    let mut p = crate::slice_project(project_id, name_fa, name_en);
    p.template_origin = format!("gallery-{}", sample.id);
    p.meta
        .creator_corner
        .insert("sampleLicence".into(), sample.licence.into());
    p.meta
        .creator_corner
        .insert("sampleSource".into(), sample.source.into());
    match sample_id {
        "platformer_hop" => {
            let build = crate::platformer::build_platformer_template(
                &p.scenes[0].id,
                &p.id,
                "level-pack",
                25,
            );
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.platformer = build.platformer;
            p.behaviors.clear();
            p.combat = Default::default();
            p.ai = Default::default();
            p.anim = Default::default();
            p.characters = Default::default();
            p.fps = Default::default();
            p.template_origin = "gallery-platformer-hop".into();
        }
        "racer_circuit" => {
            let build = crate::racing::build_racing_template(&p.scenes[0].id, &p.id, "circuit", 23);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.racing = build.racing;
            p.behaviors.clear();
            p.combat = Default::default();
            p.ai = Default::default();
            p.anim = Default::default();
            p.characters = Default::default();
            p.fps = Default::default();
            p.template_origin = "gallery-racer-circuit".into();
        }
        "story_village" => {
            let build =
                crate::adventure::build_adventure_template(&p.scenes[0].id, &p.id, "village", 24);
            p.scenes[0] = build.scene;
            p.state_ui = build.state_ui;
            p.adventure = build.adventure;
            p.behaviors.clear();
            p.template_origin = "gallery-story-village".into();
        }
        "weather_lake" => {
            if let Some(env) = crate::environment::environment_preset("rain_storm") {
                p.environment_dynamics = env.dynamics;
                p.vfx.weather = env.weather;
            }
            p.accessibility = crate::accessibility::accessibility_presets()[0].5.clone();
            p.profile_save = crate::profiles_saves::profile_save_preset("starter_offline").unwrap();
        }
        _ => {
            p.template_origin = "gallery-puzzle-coins".into();
        }
    }
    // Ensure sample opens on weak-friendly default preset.
    if p.settings.preset == Preset::Ultra {
        p.settings.preset = Preset::Balanced;
    }
    Ok(p)
}

pub fn onboarding_gallery_report() -> Value {
    let samples: Vec<Value> = gallery_samples()
        .into_iter()
        .map(|s| {
            json!({
                "id": s.id,
                "titleFa": s.title_fa,
                "titleEn": s.title_en,
                "descriptionFa": s.description_fa,
                "descriptionEn": s.description_en,
                "teachesFa": s.teaches_fa,
                "teachesEn": s.teaches_en,
                "templateId": s.template_id,
                "licence": s.licence,
                "source": s.source,
                "weakPresetNoteFa": s.weak_preset_note_fa,
                "weakPresetNoteEn": s.weak_preset_note_en,
            })
        })
        .collect();
    json!({
        "onboarding": {
            "version": ONBOARDING_VERSION,
            "steps": onboarding_steps(),
            "storage": "localStorage only; no telemetry, no account",
            "skippable": true,
            "resumable": true,
        },
        "gallery": samples,
        "licenceNoteFa": "همهٔ نمونه‌ها با ابزار خود تریادیا ساخته می‌شن و دارایی خارجی ندارن؛ مجوز و منبع در متادیتای پروژه ثبت می‌شه.",
        "licenceNoteEn": "Every sample is built by Triadia's own template builders with no external assets; licence and source are recorded in project metadata.",
    })
}
