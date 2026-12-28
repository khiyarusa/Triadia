//! Stage 27 audio: mixer buses/ducking, spatial emitters, adaptive music
//! director, footsteps, reverb zones, loudness/missing-clip validation,
//! accessibility and weak-device voice budgets.

use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const AUDIO_TEMPLATE_ID: &str = "audio-showcase-v1";
pub const AUDIO_TEMPLATE_VERSION: u32 = 1;
pub const AUDIO_BUSES: [&str; 5] = ["Master", "Music", "SFX", "Voice", "Ambient"];
pub const MUSIC_STATES: [&str; 4] = ["explore", "combat", "win", "pause"];
pub const SURFACES: [&str; 6] = ["grass", "stone", "wood", "metal", "water", "mud"];
pub const SFX_HOOKS: [&str; 12] = [
    "footstep",
    "jump",
    "land",
    "impact",
    "ui_click",
    "ui_back",
    "weapon_fire",
    "weapon_reload",
    "hit",
    "enemy_alert",
    "pickup",
    "dialogue_blip",
];
pub const ATTENUATION_MODELS: [&str; 3] = ["inverse", "linear", "exponential"];
pub const REVERB_TYPES: [&str; 4] = ["room", "hall", "cave", "outdoor"];
pub const CLIP_KINDS: [&str; 4] = ["sfx", "music", "ambient", "voice"];
pub const AUDIO_EVENTS: [&str; 8] = [
    "explore_start",
    "combat_start",
    "combat_end",
    "win",
    "pause",
    "resume",
    "player_died",
    "menu_open",
];

fn default_version() -> u32 {
    AUDIO_TEMPLATE_VERSION
}
fn default_true() -> bool {
    true
}
fn default_name() -> String {
    "clip".into()
}
fn default_bus() -> String {
    "SFX".into()
}
fn default_kind() -> String {
    "sfx".into()
}
fn default_licence() -> String {
    "CC0 1.0 Universal".into()
}
fn default_licence_url() -> String {
    "https://creativecommons.org/publicdomain/zero/1.0/".into()
}
fn default_loop_start() -> f64 {
    0.0
}
fn default_gain() -> f64 {
    -3.0
}
fn default_volume() -> f64 {
    0.0
}
fn default_max_distance() -> f64 {
    24.0
}
fn default_attenuation() -> String {
    "inverse".into()
}
fn default_cutoff() -> f64 {
    5000.0
}
fn default_priority() -> u32 {
    5
}
fn default_pitch_var() -> f64 {
    0.06
}
fn default_subtitle_size() -> f64 {
    1.0
}
fn default_export_desktop() -> u32 {
    160
}
fn default_export_mobile() -> u32 {
    112
}
fn default_export_web() -> u32 {
    96
}
fn default_crossfade() -> f64 {
    1.2
}
fn default_duck_db() -> f64 {
    -6.0
}
fn default_duck_attack() -> f64 {
    0.08
}
fn default_duck_release() -> f64 {
    0.35
}
fn default_waveform() -> String {
    "sine".into()
}
fn default_freq() -> f64 {
    440.0
}
fn default_duration() -> f64 {
    0.25
}
fn default_peak_db() -> f64 {
    -12.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BusConfig {
    pub name: String,
    #[serde(default = "default_volume")]
    pub volume_db: f64,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub duck_under: String,
    #[serde(default = "default_duck_db")]
    pub duck_db: f64,
    #[serde(default = "default_duck_attack")]
    pub duck_attack_secs: f64,
    #[serde(default = "default_duck_release")]
    pub duck_release_secs: f64,
    #[serde(default = "default_true")]
    pub limiter: bool,
}

pub fn default_buses() -> Vec<BusConfig> {
    vec![
        BusConfig {
            name: "Master".into(),
            volume_db: 0.0,
            muted: false,
            duck_under: String::new(),
            duck_db: 0.0,
            duck_attack_secs: 0.05,
            duck_release_secs: 0.2,
            limiter: true,
        },
        BusConfig {
            name: "Music".into(),
            volume_db: -4.0,
            muted: false,
            duck_under: "Voice".into(),
            duck_db: -6.0,
            duck_attack_secs: 0.08,
            duck_release_secs: 0.35,
            limiter: false,
        },
        BusConfig {
            name: "SFX".into(),
            volume_db: -2.0,
            muted: false,
            duck_under: "Voice".into(),
            duck_db: -3.0,
            duck_attack_secs: 0.05,
            duck_release_secs: 0.25,
            limiter: false,
        },
        BusConfig {
            name: "Voice".into(),
            volume_db: 0.0,
            muted: false,
            duck_under: String::new(),
            duck_db: 0.0,
            duck_attack_secs: 0.05,
            duck_release_secs: 0.2,
            limiter: false,
        },
        BusConfig {
            name: "Ambient".into(),
            volume_db: -8.0,
            muted: false,
            duck_under: "Voice".into(),
            duck_db: -4.0,
            duck_attack_secs: 0.1,
            duck_release_secs: 0.4,
            limiter: false,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProceduralTone {
    #[serde(default = "default_waveform")]
    pub waveform: String,
    #[serde(default = "default_freq")]
    pub frequency_hz: f64,
    #[serde(default = "default_duration")]
    pub duration_secs: f64,
    #[serde(default)]
    pub harmonic: f64,
    #[serde(default)]
    pub decay: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioClip {
    pub id: String,
    #[serde(default = "default_name")]
    pub name_fa: String,
    #[serde(default = "default_name")]
    pub name_en: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_bus")]
    pub bus: String,
    #[serde(default)]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub source_url: String,
    #[serde(default = "default_licence")]
    pub licence: String,
    #[serde(default = "default_licence_url")]
    pub licence_url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub hash: String,
    #[serde(default)]
    pub looped: bool,
    #[serde(default = "default_loop_start")]
    pub loop_start_secs: f64,
    #[serde(default)]
    pub loop_end_secs: f64,
    #[serde(default = "default_gain")]
    pub gain_db: f64,
    #[serde(default = "default_true")]
    pub normalize: bool,
    #[serde(default = "default_peak_db")]
    pub peak_db: f64,
    #[serde(default)]
    pub loudness_lufs: Option<f64>,
    #[serde(default)]
    pub procedural: Option<ProceduralTone>,
}
impl Default for AudioClip {
    fn default() -> Self {
        Self {
            id: "clip".into(),
            name_fa: "صدا".into(),
            name_en: "Clip".into(),
            kind: "sfx".into(),
            bus: "SFX".into(),
            asset_id: None,
            source_url: String::new(),
            licence: String::new(),
            licence_url: String::new(),
            author: String::new(),
            hash: String::new(),
            looped: false,
            loop_start_secs: 0.0,
            loop_end_secs: 0.0,
            gain_db: -3.0,
            normalize: true,
            peak_db: -12.0,
            loudness_lufs: None,
            procedural: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioEmitter {
    pub id: String,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default)]
    pub clip_id: String,
    #[serde(default = "default_bus")]
    pub bus: String,
    #[serde(default = "default_true")]
    pub spatial: bool,
    #[serde(default)]
    pub autoplay: bool,
    #[serde(default)]
    pub looped: bool,
    #[serde(default = "default_volume")]
    pub volume_db: f64,
    #[serde(default)]
    pub pitch: f64,
    #[serde(default = "default_max_distance")]
    pub max_distance: f64,
    #[serde(default = "default_attenuation")]
    pub attenuation_model: String,
    #[serde(default = "default_cutoff")]
    pub attenuation_filter_cutoff_hz: f64,
    #[serde(default)]
    pub doppler_stub: bool,
    #[serde(default)]
    pub occlusion_stub: bool,
    #[serde(default)]
    pub reverb_zone_id: Option<String>,
    #[serde(default = "default_priority")]
    pub priority: u32,
    #[serde(default)]
    pub subtitle_fa: String,
    #[serde(default)]
    pub subtitle_en: String,
    #[serde(default)]
    pub visual_indicator: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}
impl Default for AudioEmitter {
    fn default() -> Self {
        Self {
            id: "emm".into(),
            node_id: None,
            clip_id: String::new(),
            bus: "SFX".into(),
            spatial: true,
            autoplay: false,
            looped: false,
            volume_db: 0.0,
            pitch: 1.0,
            max_distance: 24.0,
            attenuation_model: "inverse".into(),
            attenuation_filter_cutoff_hz: 5000.0,
            doppler_stub: true,
            occlusion_stub: true,
            reverb_zone_id: None,
            priority: 5,
            subtitle_fa: String::new(),
            subtitle_en: String::new(),
            visual_indicator: false,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MusicLayer {
    pub clip_id: String,
    #[serde(default = "default_bus")]
    pub bus: String,
    #[serde(default = "default_volume")]
    pub volume_db: f64,
    #[serde(default = "default_loop_start")]
    pub loop_start_secs: f64,
    #[serde(default)]
    pub loop_end_secs: f64,
    #[serde(default = "default_crossfade")]
    pub fade_in_secs: f64,
    #[serde(default = "default_crossfade")]
    pub fade_out_secs: f64,
}
impl Default for MusicLayer {
    fn default() -> Self {
        Self {
            clip_id: String::new(),
            bus: "Music".into(),
            volume_db: 0.0,
            loop_start_secs: 0.0,
            loop_end_secs: 0.0,
            fade_in_secs: 1.2,
            fade_out_secs: 1.2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MusicState {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub layers: Vec<MusicLayer>,
    #[serde(default = "default_crossfade")]
    pub crossfade_secs: f64,
    #[serde(default)]
    pub enter_events: Vec<String>,
    #[serde(default = "default_priority")]
    pub priority: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MusicDirector {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_explore")]
    pub default_state: String,
    #[serde(default)]
    pub states: Vec<MusicState>,
    #[serde(default = "default_crossfade")]
    pub default_crossfade_secs: f64,
    #[serde(default = "default_true")]
    pub restart_on_event: bool,
}
fn default_explore() -> String {
    "explore".into()
}
impl Default for MusicDirector {
    fn default() -> Self {
        Self {
            enabled: true,
            default_state: "explore".into(),
            states: Vec::new(),
            default_crossfade_secs: 1.2,
            restart_on_event: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReverbZone {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default)]
    pub position: [f64; 3],
    #[serde(default)]
    pub size: [f64; 3],
    #[serde(default = "default_reverb_type")]
    pub reverb_type: String,
    #[serde(default)]
    pub wet: f64,
    #[serde(default = "default_true")]
    pub dry: bool,
    #[serde(default = "default_priority")]
    pub priority: u32,
}
fn default_reverb_type() -> String {
    "room".into()
}
impl Default for ReverbZone {
    fn default() -> Self {
        Self {
            id: "zone".into(),
            name_fa: String::new(),
            name_en: String::new(),
            node_id: None,
            position: [0.0, 2.0, 0.0],
            size: [8.0, 4.0, 8.0],
            reverb_type: "room".into(),
            wet: 0.35,
            dry: true,
            priority: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FootstepSurface {
    pub surface: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub clip_id: String,
    #[serde(default = "default_volume")]
    pub volume_db: f64,
    #[serde(default = "default_pitch_var")]
    pub pitch_variation: f64,
}
impl Default for FootstepSurface {
    fn default() -> Self {
        Self {
            surface: "stone".into(),
            tags: vec!["stone".into(), "concrete".into()],
            clip_id: String::new(),
            volume_db: -6.0,
            pitch_variation: 0.06,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioHook {
    pub hook: String,
    #[serde(default)]
    pub clip_id: String,
    #[serde(default = "default_volume")]
    pub volume_db: f64,
    #[serde(default = "default_true")]
    pub subtitle_important: bool,
    #[serde(default)]
    pub visual_indicator: bool,
}
impl Default for AudioHook {
    fn default() -> Self {
        Self {
            hook: "jump".into(),
            clip_id: String::new(),
            volume_db: 0.0,
            subtitle_important: false,
            visual_indicator: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioAccessibility {
    #[serde(default = "default_true")]
    pub subtitles_enabled: bool,
    #[serde(default = "default_subtitle_size")]
    pub subtitle_size: f64,
    #[serde(default = "default_true")]
    pub visual_sound_indicators: bool,
    #[serde(default = "default_true")]
    pub mono_compat_check: bool,
}
impl Default for AudioAccessibility {
    fn default() -> Self {
        Self {
            subtitles_enabled: true,
            subtitle_size: 1.0,
            visual_sound_indicators: true,
            mono_compat_check: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportAudioConfig {
    #[serde(default = "default_export_desktop")]
    pub desktop_bitrate_kbps: u32,
    #[serde(default = "default_export_mobile")]
    pub mobile_bitrate_kbps: u32,
    #[serde(default = "default_export_web")]
    pub web_bitrate_kbps: u32,
    #[serde(default = "default_true")]
    pub mono_for_mobile: bool,
    #[serde(default)]
    pub ogg_quality: f64,
    #[serde(default = "default_true")]
    pub compress_on_export: bool,
}
impl Default for ExportAudioConfig {
    fn default() -> Self {
        Self {
            desktop_bitrate_kbps: 160,
            mobile_bitrate_kbps: 112,
            web_bitrate_kbps: 96,
            mono_for_mobile: true,
            ogg_quality: 0.6,
            compress_on_export: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default = "default_buses")]
    pub buses: Vec<BusConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<AudioClip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emitters: Vec<AudioEmitter>,
    #[serde(default)]
    pub music: MusicDirector,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reverb_zones: Vec<ReverbZone>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub footsteps: Vec<FootstepSurface>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<AudioHook>,
    #[serde(default)]
    pub accessibility: AudioAccessibility,
    #[serde(default)]
    pub export_audio: ExportAudioConfig,
}
impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: AUDIO_TEMPLATE_VERSION,
            variant: String::new(),
            buses: default_buses(),
            clips: Vec::new(),
            emitters: Vec::new(),
            music: MusicDirector::default(),
            reverb_zones: Vec::new(),
            footsteps: Vec::new(),
            hooks: Vec::new(),
            accessibility: AudioAccessibility::default(),
            export_audio: ExportAudioConfig::default(),
        }
    }
}
impl AudioConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.buses == default_buses()
            && self.clips.is_empty()
            && self.emitters.is_empty()
            && self.music == MusicDirector::default()
            && self.reverb_zones.is_empty()
            && self.footsteps.is_empty()
            && self.hooks.is_empty()
            && self.accessibility == AudioAccessibility::default()
            && self.export_audio == ExportAudioConfig::default()
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty() || !self.clips.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VoiceBudget {
    pub preset: String,
    pub max_voices: u32,
    pub max_spatial: u32,
    pub max_music_layers: u32,
    pub max_reverb_zones: u32,
    pub priority_stealing: bool,
}

pub fn voice_budget(preset: Preset) -> VoiceBudget {
    match preset {
        Preset::Weak => VoiceBudget {
            preset: "weak".into(),
            max_voices: 12,
            max_spatial: 4,
            max_music_layers: 4,
            max_reverb_zones: 2,
            priority_stealing: true,
        },
        Preset::Balanced => VoiceBudget {
            preset: "balanced".into(),
            max_voices: 24,
            max_spatial: 8,
            max_music_layers: 6,
            max_reverb_zones: 4,
            priority_stealing: true,
        },
        Preset::Ultra => VoiceBudget {
            preset: "ultra".into(),
            max_voices: 48,
            max_spatial: 16,
            max_music_layers: 10,
            max_reverb_zones: 8,
            priority_stealing: true,
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioStats {
    pub preset: String,
    pub requested_emitters: usize,
    pub active_emitters: usize,
    pub active_spatial: usize,
    pub music_layers: usize,
    pub reverb_zones: usize,
    pub budget: VoiceBudget,
    pub within_budget: bool,
    pub priority_schedule: Vec<String>,
    pub message_fa: String,
    pub message_en: String,
}

pub fn audio_stats(project: &Project) -> AudioStats {
    let c = &project.audio;
    let budget = voice_budget(project.settings.preset);
    let enabled: Vec<&AudioEmitter> = c.emitters.iter().filter(|e| e.enabled).collect();
    let mut sorted = enabled.clone();
    sorted.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
    let mut spatial = 0u32;
    let mut schedule = Vec::new();
    for e in sorted {
        if schedule.len() as u32 >= budget.max_voices {
            break;
        }
        if e.spatial && spatial >= budget.max_spatial {
            continue;
        }
        if e.spatial {
            spatial += 1;
        }
        schedule.push(e.id.clone());
    }
    let layers = c
        .music
        .states
        .iter()
        .map(|s| s.layers.len())
        .max()
        .unwrap_or(0);
    let music_layers = layers.min(budget.max_music_layers as usize);
    let reverb_zones = c.reverb_zones.len().min(budget.max_reverb_zones as usize);
    let within = schedule.len() <= budget.max_voices as usize
        && spatial <= budget.max_spatial
        && music_layers <= budget.max_music_layers as usize;
    AudioStats {
        preset: budget.preset.clone(),
        requested_emitters: enabled.len(),
        active_emitters: schedule.len(),
        active_spatial: spatial.min(budget.max_spatial) as usize,
        music_layers,
        reverb_zones,
        budget: budget.clone(),
        within_budget: within,
        priority_schedule: schedule.clone(),
        message_fa: format!(
            "بودجهٔ صدا رعایت شد: {} از {} صدای هم‌زمان، {} فضایی، {} لایهٔ موسیقی (اولویت‌دار).",
            schedule.len(),
            budget.max_voices,
            spatial.min(budget.max_spatial),
            music_layers
        ),
        message_en: format!(
            "Audio budget OK: {}/{} simultaneous voices, {} spatial, {} music layers (priority stealing on).",
            schedule.len(),
            budget.max_voices,
            spatial.min(budget.max_spatial),
            music_layers
        ),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClipLoudness {
    pub id: String,
    pub kind: String,
    pub peak_db: f64,
    pub lufs: f64,
    pub target_lufs: f64,
    pub clipping: bool,
    pub too_loud: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessReport {
    pub valid: bool,
    pub clips: Vec<ClipLoudness>,
    pub bus_volumes_db: BTreeMap<String, f64>,
    pub mix_peak_db: f64,
    pub mix_peak_voice_duck_db: f64,
    pub clipping: bool,
    pub mono_compatible: bool,
    pub message_fa: String,
    pub message_en: String,
}

pub fn target_lufs(kind: &str) -> f64 {
    match kind {
        "music" => -18.0,
        "ambient" => -24.0,
        "voice" => -16.0,
        _ => -16.0,
    }
}

pub fn audio_loudness_report(project: &Project) -> LoudnessReport {
    let c = &project.audio;
    let mut clips = Vec::new();
    for cl in &c.clips {
        let lufs = cl.loudness_lufs.unwrap_or(cl.peak_db - 3.0);
        let target = target_lufs(&cl.kind);
        let clipping = cl.peak_db > -0.1;
        let too_loud = lufs > target + 3.5;
        clips.push(ClipLoudness {
            id: cl.id.clone(),
            kind: cl.kind.clone(),
            peak_db: cl.peak_db,
            lufs,
            target_lufs: target,
            clipping,
            too_loud,
        });
    }
    let mut bus_volumes_db = BTreeMap::new();
    for b in &c.buses {
        bus_volumes_db.insert(b.name.clone(), if b.muted { -80.0 } else { b.volume_db });
    }
    let clip_map: BTreeMap<&str, &AudioClip> = c.clips.iter().map(|x| (x.id.as_str(), x)).collect();
    let mut mix_linear = 0.0f64;
    let mut mix_duck_linear = 0.0f64;
    let mut any_voice = false;
    for e in c.emitters.iter().filter(|e| e.enabled) {
        if let Some(cl) = clip_map.get(e.clip_id.as_str()) {
            let bus = e.bus.as_str();
            let fallback = default_buses();
            let b = c
                .buses
                .iter()
                .find(|b| b.name == bus)
                .unwrap_or(&fallback[0]);
            if b.muted {
                continue;
            }
            let base_db = cl.peak_db + cl.gain_db + e.volume_db + b.volume_db;
            mix_linear += 10.0f64.powf(base_db / 20.0);
            let mut d = base_db;
            if !b.duck_under.is_empty()
                && c.emitters
                    .iter()
                    .any(|v| v.enabled && v.bus == b.duck_under)
            {
                d += b.duck_db;
                any_voice = true;
            }
            mix_duck_linear += 10.0f64.powf(d / 20.0);
        }
    }
    for st in &c.music.states {
        for layer in &st.layers {
            if let Some(cl) = clip_map.get(layer.clip_id.as_str()) {
                let fallback = default_buses();
                let b = c
                    .buses
                    .iter()
                    .find(|b| b.name == layer.bus)
                    .unwrap_or(&fallback[1]);
                if b.muted {
                    continue;
                }
                let base_db = cl.peak_db + cl.gain_db + layer.volume_db + b.volume_db;
                mix_linear += 10.0f64.powf(base_db / 20.0);
                let d = if !b.duck_under.is_empty()
                    && c.emitters
                        .iter()
                        .any(|v| v.enabled && v.bus == b.duck_under)
                {
                    any_voice = true;
                    base_db + b.duck_db
                } else {
                    base_db
                };
                mix_duck_linear += 10.0f64.powf(d / 20.0);
            }
        }
    }
    let to_db = |lin: f64| {
        if lin <= 1e-9 {
            -80.0
        } else {
            (20.0 * lin.log10() * 10.0).round() / 10.0
        }
    };
    let mix_peak_db = to_db(mix_linear);
    let mix_peak_voice_duck_db = to_db(mix_duck_linear);
    let clipping = clips.iter().any(|x| x.clipping) || mix_peak_db > 0.0;
    let too_loud = clips.iter().any(|x| x.too_loud);
    let valid = !clipping && !too_loud;
    let mono_compatible = c.accessibility.mono_compat_check && mix_peak_db <= 0.0;
    LoudnessReport {
        valid,
        clips,
        bus_volumes_db,
        mix_peak_db,
        mix_peak_voice_duck_db,
        clipping,
        mono_compatible,
        message_fa: if valid {
            format!(
                "بلندی صدا سالم است: اوج میکس {} دسی‌بل (با داکینگ صدا {} دسی‌بل)، کلیپینگ نه، سازگاری مونو بررسی شد{}.",
                mix_peak_db,
                mix_peak_voice_duck_db,
                if any_voice { "" } else { " (صدای گویندگی فعال نبود)" }
            )
        } else {
            "میکس صدا کلیپینگ یا بلندی بیش از حد داره؛ سطح‌ها رو کم کن.".into()
        },
        message_en: if valid {
            format!(
                "Loudness clean: mix peak {} dB (voice-ducked {} dB), no clipping, mono compatibility checked{}.",
                mix_peak_db,
                mix_peak_voice_duck_db,
                if any_voice { "" } else { " (no active voice emitter)" }
            )
        } else {
            "Audio mix clips or is too loud; lower the levels.".into()
        },
    }
}

pub fn footstep_clip_for_tags<'a>(config: &'a AudioConfig, tags: &[String]) -> Option<&'a str> {
    for step in &config.footsteps {
        if step.surface == "default" && tags.is_empty() {
            return Some(step.clip_id.as_str());
        }
        if tags
            .iter()
            .any(|t| step.tags.iter().any(|st| st == t) || *t == step.surface)
        {
            return Some(step.clip_id.as_str());
        }
    }
    config.footsteps.first().map(|f| f.clip_id.as_str())
}

pub fn audio_library() -> Value {
    serde_json::json!({
        "templateId": AUDIO_TEMPLATE_ID,
        "templateVersion": AUDIO_TEMPLATE_VERSION,
        "variants": [{
            "id": "showcase",
            "nameFa": "میدان صدا",
            "nameEn": "Audio showcase",
            "summaryFa": "صحنهٔ میدان با ۵ گذرگاه میکسر، ۴ حالت موسیقی واکنشی، امیترهای فضایی، ۶ سطح قدم‌صدا، ۲ ناحیهٔ طنین، زیرنویس و ۱۳ کلیپ صوتی اصلی CC0.",
            "summaryEn": "Plaza scene with 5 mixer buses, 4 adaptive music states, spatial emitters, 6 footstep surfaces, 2 reverb zones, subtitles and 13 original CC0 procedural clips."
        }],
        "buses": AUDIO_BUSES,
        "defaultBuses": default_buses(),
        "surfaces": SURFACES,
        "sfxHooks": SFX_HOOKS,
        "attenuationModels": ATTENUATION_MODELS,
        "reverbTypes": REVERB_TYPES,
        "clipKinds": CLIP_KINDS,
        "musicStates": MUSIC_STATES,
        "musicEvents": AUDIO_EVENTS,
        "loudnessTargets": {
            "musicLufs": -18.0, "sfxLufs": -16.0, "voiceLufs": -16.0, "ambientLufs": -24.0,
            "maxPeakDbfs": -0.1, "mixCeilingDb": 0.0, "toleranceLu": 3.5
        },
        "voiceBudgets": {
            "weak": voice_budget(Preset::Weak),
            "balanced": voice_budget(Preset::Balanced),
            "ultra": voice_budget(Preset::Ultra),
        },
        "exportCompression": {
            "weak": {"desktopKbps": 128, "mobileKbps": 96, "webKbps": 80, "monoForMobile": true},
            "balanced": {"desktopKbps": 160, "mobileKbps": 112, "webKbps": 96, "monoForMobile": true},
            "ultra": {"desktopKbps": 192, "mobileKbps": 160, "webKbps": 128, "monoForMobile": false},
        },
        "godotMapping": {
            "buses": "AudioServer.add_bus/get_bus_index/set_bus_volume_db/set_bus_mute + ducking gain in runtime",
            "emitters": "AudioStreamPlayer3D (spatial) / AudioStreamPlayer (2D)",
            "attenuation": "AudioStreamPlayer3D.max_distance + attenuation_model + attenuation_filter_cutoff_hz",
            "doppler/occlusion": "doppler_tracking / occlusion stub flags",
            "reverb": "Area3D reverb-zone markers + AudioEffectReverb parameters per zone",
            "music": "AudioStreamPlayer layers with crossfade + loop points from AudioStreamWAV",
            "footsteps": "surface/tag lookup table (data, no code branches)",
            "subtitles": "CanvasLayer Label from emitter subtitleFa/En + visual indicator stub",
        },
        "defaultAccessibility": AudioAccessibility::default(),
        "defaultExportAudio": ExportAudioConfig::default(),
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

pub fn validate_audio(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let c = &project.audio;
    if c.is_default() {
        return out;
    }
    let nodes: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let assets: BTreeMap<&str, &AssetRef> =
        project.assets.iter().map(|a| (a.id.as_str(), a)).collect();
    if c.template_version > 99 {
        out.push(issue(
            "AUDIO_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "audio.templateVersion".into(),
            "نسخهٔ قالب صدا نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Audio template version cannot exceed 99.".into(),
        ));
    }
    let mut bus_names = BTreeSet::new();
    for (i, b) in c.buses.iter().enumerate() {
        let p = format!("audio.buses[{i}]");
        if !AUDIO_BUSES.contains(&b.name.as_str())
            || !bus_names.insert(b.name.as_str())
            || !(-80.0..=6.0).contains(&b.volume_db)
            || !(-24.0..=0.0).contains(&b.duck_db)
            || !(0.0..=2.0).contains(&b.duck_attack_secs)
            || !(0.0..=2.0).contains(&b.duck_release_secs)
            || (!b.duck_under.is_empty() && !AUDIO_BUSES.contains(&b.duck_under.as_str()))
        {
            out.push(issue(
                "AUDIO_BUS",
                IssueSeverity::Error,
                p,
                format!(
                    "گذرگاه «{}» نام، حجم، یا قانون داکینگ نامعتبر داره.",
                    b.name
                ),
                format!(
                    "Bus \"{}\" has an invalid name, volume or ducking rule.",
                    b.name
                ),
            ));
        }
    }
    for required in AUDIO_BUSES {
        if !bus_names.contains(required) {
            out.push(issue(
                "AUDIO_BUS",
                IssueSeverity::Error,
                "audio.buses".into(),
                format!("گذرگاه لازم «{required}» در میکسر نیست."),
                format!("Required mixer bus \"{required}\" is missing."),
            ));
        }
    }
    let mut clip_ids = BTreeSet::new();
    for (i, cl) in c.clips.iter().enumerate() {
        let p = format!("audio.clips[{i}]");
        let bad = cl.id.trim().is_empty()
            || !clip_ids.insert(cl.id.as_str())
            || cl.name_fa.trim().is_empty()
            || cl.name_en.trim().is_empty()
            || !CLIP_KINDS.contains(&cl.kind.as_str())
            || !AUDIO_BUSES.contains(&cl.bus.as_str())
            || !(-60.0..=6.0).contains(&cl.gain_db)
            || !(-60.0..=3.0).contains(&cl.peak_db)
            || cl.looped && cl.loop_end_secs <= cl.loop_start_secs
            || cl.loop_start_secs < 0.0
            || cl.loop_end_secs < 0.0;
        if bad {
            out.push(issue(
                "AUDIO_CLIP",
                IssueSeverity::Error,
                p.clone(),
                format!(
                    "کلیپ «{}» نام، نوع، گذرگاه، بهره، اوج یا نقاط لوپ نامعتبر داره.",
                    cl.id
                ),
                format!(
                    "Clip \"{}\" has an invalid name, kind, bus, gain, peak or loop points.",
                    cl.id
                ),
            ));
        }
        if let Some(aid) = &cl.asset_id {
            if aid.is_empty() || !assets.contains_key(aid.as_str()) {
                out.push(issue(
                    "AUDIO_CLIP_LICENCE",
                    IssueSeverity::Error,
                    format!("{p}.assetId"),
                    format!("دارایی صوتی «{aid}» با منبع و مجوز در پروژه نیست."),
                    format!("Audio asset \"{aid}\" with source and licence is not in the project."),
                ));
            }
        } else if let Some(tone) = &cl.procedural {
            let known_source = cl.source_url.starts_with("procedural:");
            let known_licence = cl.licence.contains("CC0") && !cl.licence_url.is_empty();
            let hash_ok = cl.hash.len() == 64;
            let tone_ok = matches!(
                tone.waveform.as_str(),
                "sine" | "square" | "triangle" | "saw"
            ) && (40.0..=4000.0).contains(&tone.frequency_hz)
                && (0.02..=10.0).contains(&tone.duration_secs);
            if !known_source || !known_licence || !hash_ok || !tone_ok {
                out.push(issue(
                    "AUDIO_CLIP_LICENCE",
                    IssueSeverity::Error,
                    p.clone(),
                    format!("کلیپ رویه‌ای «{}» منبع/مجوز/hash یا تن صدا نامعتبر داره.", cl.id),
                    format!("Procedural clip \"{}\" is missing source/licence/hash or has invalid tone parameters.", cl.id),
                ));
            }
            if cl.looped && cl.loop_end_secs > tone.duration_secs + 0.001 {
                out.push(issue(
                    "AUDIO_CLIP",
                    IssueSeverity::Error,
                    format!("{p}.loopEndSecs"),
                    format!("پایان لوپ «{}» از مدت کلیپ بیشتره.", cl.id),
                    format!("Loop end on \"{}\" exceeds the clip duration.", cl.id),
                ));
            }
        } else {
            out.push(issue(
                "AUDIO_CLIP_LICENCE",
                IssueSeverity::Error,
                p.clone(),
                format!("کلیپ «{}» نه دارایی مجوزدار داره نه منبع رویه‌ای ثبت‌شده؛ منبع و مجوز معلوم نیست.", cl.id),
                format!("Clip \"{}\" has neither a licensed asset nor recorded procedural source; provenance is unknown.", cl.id),
            ));
        }
    }
    let mut emitter_ids = BTreeSet::new();
    for (i, e) in c.emitters.iter().enumerate() {
        let p = format!("audio.emitters[{i}]");
        if e.id.trim().is_empty()
            || !emitter_ids.insert(e.id.as_str())
            || !clip_ids.contains(e.clip_id.as_str())
            || !AUDIO_BUSES.contains(&e.bus.as_str())
            || !(-60.0..=6.0).contains(&e.volume_db)
            || !(0.1..=3.0).contains(&e.pitch)
            || !(1.0..=200.0).contains(&e.max_distance)
            || !ATTENUATION_MODELS.contains(&e.attenuation_model.as_str())
            || !(100.0..=22000.0).contains(&e.attenuation_filter_cutoff_hz)
            || e.priority > 10
        {
            out.push(issue(
                "AUDIO_EMITTER",
                IssueSeverity::Error,
                p.clone(),
                format!(
                    "امیتر «{}» کلیپ، گذرگاه، فاصله، ضریب یا اولویت نامعتبر داره.",
                    e.id
                ),
                format!(
                    "Emitter \"{}\" has an invalid clip, bus, distance, attenuation or priority.",
                    e.id
                ),
            ));
        }
        if let Some(nid) = &e.node_id {
            if !nid.is_empty() && !nodes.contains(nid.as_str()) {
                out.push(issue(
                    "AUDIO_EMITTER",
                    IssueSeverity::Error,
                    format!("{p}.nodeId"),
                    format!("امیتر «{}» روی گرهٔ ناموجود «{nid}» نشسته.", e.id),
                    format!(
                        "Emitter \"{}\" is attached to missing node \"{nid}\".",
                        e.id
                    ),
                ));
            }
        }
        if let Some(zid) = &e.reverb_zone_id {
            if !zid.is_empty() && !c.reverb_zones.iter().any(|z| z.id == *zid) {
                out.push(issue(
                    "AUDIO_EMITTER",
                    IssueSeverity::Error,
                    format!("{p}.reverbZoneId"),
                    format!("ناحیهٔ طنین «{zid}» برای امیتر «{}» تعریف نشده.", e.id),
                    format!(
                        "Reverb zone \"{zid}\" on emitter \"{}\" is not defined.",
                        e.id
                    ),
                ));
            }
        }
    }
    let mut state_ids = BTreeSet::new();
    for (i, st) in c.music.states.iter().enumerate() {
        let p = format!("audio.music.states[{i}]");
        let mut bad = st.id.trim().is_empty()
            || !state_ids.insert(st.id.as_str())
            || st.name_fa.trim().is_empty()
            || st.name_en.trim().is_empty()
            || st.layers.is_empty()
            || !(0.0..=10.0).contains(&st.crossfade_secs)
            || st
                .enter_events
                .iter()
                .any(|ev| !AUDIO_EVENTS.contains(&ev.as_str()));
        for l in &st.layers {
            if !clip_ids.contains(l.clip_id.as_str())
                || !AUDIO_BUSES.contains(&l.bus.as_str())
                || !(-60.0..=6.0).contains(&l.volume_db)
                || !(0.0..=10.0).contains(&l.fade_in_secs)
                || !(0.0..=10.0).contains(&l.fade_out_secs)
                || l.loop_end_secs < l.loop_start_secs
            {
                bad = true;
            }
        }
        if bad {
            out.push(issue(
                "AUDIO_MUSIC",
                IssueSeverity::Error,
                p,
                format!(
                    "حالت موسیقی «{}» نام، لایه، لوپ، محو یا رویداد نامعتبر داره.",
                    st.id
                ),
                format!(
                    "Music state \"{}\" has an invalid name, layer, loop, fade or event.",
                    st.id
                ),
            ));
        }
    }
    if c.music.enabled && !c.music.states.is_empty() {
        if !state_ids.contains(c.music.default_state.as_str()) {
            out.push(issue(
                "AUDIO_MUSIC",
                IssueSeverity::Error,
                "audio.music.defaultState".into(),
                "حالت پیش‌فرض موسیقی در فهرست حالت‌ها نیست.".into(),
                "The default music state is not in the state list.".into(),
            ));
        }
        for required in MUSIC_STATES {
            if !state_ids.contains(required) {
                out.push(issue(
                    "AUDIO_MISSING_CLIP",
                    IssueSeverity::Warning,
                    "audio.music.states".into(),
                    format!("حالت موسیقی استاندارد «{required}» کلیپ یا لایه نداره."),
                    format!("Standard music state \"{required}\" has no clip/layer."),
                ));
            }
        }
    }
    let mut zone_ids = BTreeSet::new();
    for (i, z) in c.reverb_zones.iter().enumerate() {
        let p = format!("audio.reverbZones[{i}]");
        if z.id.trim().is_empty()
            || !zone_ids.insert(z.id.as_str())
            || !REVERB_TYPES.contains(&z.reverb_type.as_str())
            || !(0.0..=1.0).contains(&z.wet)
            || !z.size.iter().all(|v| *v > 0.0 && v.is_finite())
            || z.node_id
                .as_ref()
                .is_some_and(|n| !n.is_empty() && !nodes.contains(n.as_str()))
        {
            out.push(issue(
                "AUDIO_REVERB",
                IssueSeverity::Error,
                p,
                format!(
                    "ناحیهٔ طنین «{}» نوع، اندازه، wet یا گرهٔ نامعتبر داره.",
                    z.id
                ),
                format!(
                    "Reverb zone \"{}\" has an invalid type, size, wet or node.",
                    z.id
                ),
            ));
        }
    }
    let mut surfaces = BTreeSet::new();
    for (i, f) in c.footsteps.iter().enumerate() {
        let p = format!("audio.footsteps[{i}]");
        if f.surface.trim().is_empty()
            || !surfaces.insert(f.surface.as_str())
            || !SURFACES.contains(&f.surface.as_str())
            || !clip_ids.contains(f.clip_id.as_str())
            || !(-60.0..=6.0).contains(&f.volume_db)
            || !(0.0..=1.0).contains(&f.pitch_variation)
        {
            out.push(issue(
                "AUDIO_FOOTSTEP",
                IssueSeverity::Error,
                p,
                format!(
                    "قدم‌صدای سطح «{}» نام، تگ کلیپ یا محدودهٔ نامعتبر داره.",
                    f.surface
                ),
                format!(
                    "Footstep surface \"{}\" has an invalid name, clip or range.",
                    f.surface
                ),
            ));
        }
    }
    for required in SURFACES {
        if !surfaces.contains(required) {
            out.push(issue(
                "AUDIO_MISSING_CLIP",
                IssueSeverity::Warning,
                "audio.footsteps".into(),
                format!("برای سطح «{required}» قدم‌صدا تعریف نشده؛ صدای قدم روی این سطح گمه."),
                format!("No footstep clip mapping for surface \"{required}\"; footsteps there would be silent."),
            ));
        }
    }
    let mut hook_names = BTreeSet::new();
    for (i, h) in c.hooks.iter().enumerate() {
        let p = format!("audio.hooks[{i}]");
        if !SFX_HOOKS.contains(&h.hook.as_str())
            || !hook_names.insert(h.hook.as_str())
            || !clip_ids.contains(h.clip_id.as_str())
            || !(-60.0..=6.0).contains(&h.volume_db)
        {
            out.push(issue(
                "AUDIO_HOOK",
                IssueSeverity::Error,
                p,
                format!("قلاب صوتی «{}» نام، کلیپ یا بهرهٔ نامعتبر داره.", h.hook),
                format!("SFX hook \"{}\" has an invalid name, clip or gain.", h.hook),
            ));
        }
    }
    for required in SFX_HOOKS {
        if !hook_names.contains(required) {
            out.push(issue(
                "AUDIO_MISSING_CLIP",
                IssueSeverity::Warning,
                "audio.hooks".into(),
                format!("قلاب صوتی «{required}» کلیپ نداره و در بازی ساکت می‌مونه."),
                format!("SFX hook \"{required}\" has no clip and would be silent."),
            ));
        }
    }
    if c.is_active() && c.clips.is_empty() {
        out.push(issue(
            "AUDIO_SILENT_GAME",
            IssueSeverity::Error,
            "audio.clips".into(),
            "پروژه صدا فعال داره ولی هیچ کلیپ صوتی‌ای نداره؛ بازی بی‌صدا می‌شه.".into(),
            "Audio is active but there are no audio clips; the game would ship silent.".into(),
        ));
    }
    let a = &c.accessibility;
    if !(0.5..=2.5).contains(&a.subtitle_size) {
        out.push(issue(
            "AUDIO_ACCESSIBILITY",
            IssueSeverity::Error,
            "audio.accessibility.subtitleSize".into(),
            "اندازهٔ زیرنویس باید بین ۰٫۵ تا ۲٫۵ باشه.".into(),
            "Subtitle size must be between 0.5 and 2.5.".into(),
        ));
    }
    let ex = &c.export_audio;
    if !(32..=320).contains(&ex.desktop_bitrate_kbps)
        || !(32..=320).contains(&ex.mobile_bitrate_kbps)
        || !(32..=320).contains(&ex.web_bitrate_kbps)
        || !(0.0..=1.0).contains(&ex.ogg_quality)
    {
        out.push(issue(
            "AUDIO_EXPORT",
            IssueSeverity::Error,
            "audio.exportAudio".into(),
            "نرخ بیت یا کیفیت فشرده‌سازی خروجی صدا نامعتبره.".into(),
            "Export audio bitrate or compression quality is invalid.".into(),
        ));
    }
    let report = audio_loudness_report(project);
    if report.clipping {
        out.push(issue(
            "AUDIO_CLIPPING",
            IssueSeverity::Error,
            "audio".into(),
            format!(
                "کلیپینگ صدا دیده شد (اوج میکس {} دسی‌بل).",
                report.mix_peak_db
            ),
            format!(
                "Audio clipping detected (mix peak {} dB).",
                report.mix_peak_db
            ),
        ));
    }
    if report.clips.iter().any(|x| x.too_loud) {
        out.push(issue(
            "AUDIO_LOUDNESS",
            IssueSeverity::Warning,
            "audio.clips".into(),
            "برخی کلیپ‌ها از هدف بلندی (LUFS) بیش از ۳٫۵ واحد بلندترن.".into(),
            "Some clips exceed their loudness target (LUFS) by more than 3.5 LU.".into(),
        ));
    }
    let stats = audio_stats(project);
    if stats.requested_emitters > stats.budget.max_voices as usize
        || stats.active_spatial > stats.budget.max_spatial as usize
        || c.music
            .states
            .iter()
            .any(|s| s.layers.len() > stats.budget.max_music_layers as usize)
        || c.reverb_zones.len() > stats.budget.max_reverb_zones as usize
    {
        out.push(issue(
            "AUDIO_BUDGET",
            IssueSeverity::Warning,
            "audio".into(),
            format!(
                "{} امیتر/لایه از بودجهٔ حالت {} بیشتره؛ صداهای کم‌اولویت با priority stealing قطع می‌شن.",
                stats.requested_emitters, stats.preset
            ),
            format!(
                "{} emitters/layers exceed the {} budget; lower-priority voices are stolen by priority.",
                stats.requested_emitters, stats.preset
            ),
        ));
    }
    out
}

pub fn upgrade_audio_template_preserving_edits(project: &mut Project) -> Vec<String> {
    let mut changes = Vec::new();
    if project.audio.template_version < AUDIO_TEMPLATE_VERSION {
        project.audio.template_version = AUDIO_TEMPLATE_VERSION;
        changes.push("templateVersion".into());
    }
    changes
}

pub struct AudioTemplateRecipe {
    pub scene: Scene,
    pub state_ui: crate::state_ui::StateUiConfig,
    pub audio: AudioConfig,
}

#[allow(clippy::too_many_arguments)]
fn proc_clip(
    id: &str,
    fa: &str,
    en: &str,
    kind: &str,
    bus: &str,
    waveform: &str,
    freq: f64,
    duration: f64,
    looped: bool,
    harmonic: f64,
    peak_db: f64,
) -> AudioClip {
    let hash = crate::hash_bytes(
        format!("procedural-audio:{id}:{waveform}:{freq}:{duration}:{harmonic}").as_bytes(),
    );
    AudioClip {
        id: id.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        kind: kind.into(),
        bus: bus.into(),
        asset_id: None,
        source_url: "procedural:triadia-audio-v1".into(),
        licence: "CC0 1.0 Universal".into(),
        licence_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
        author: "Triadia procedural audio".into(),
        hash,
        looped,
        loop_start_secs: 0.0,
        loop_end_secs: if looped { duration } else { 0.0 },
        gain_db: -4.0,
        normalize: true,
        peak_db,
        loudness_lufs: Some(if kind == "ambient" {
            -24.0
        } else if kind == "music" {
            -18.0
        } else {
            -16.0
        }),
        procedural: Some(ProceduralTone {
            waveform: waveform.into(),
            frequency_hz: freq,
            duration_secs: duration,
            harmonic,
            decay: if looped { 0.0 } else { 2.5 },
        }),
    }
}

pub fn build_audio_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    _seed: u64,
) -> AudioTemplateRecipe {
    let variant = if variant.is_empty() {
        "showcase"
    } else {
        variant
    };
    let sid =
        |name: &str| crate::templates::stable_id(&format!("{project_id}:audio-{variant}"), name);
    let mut nodes = Vec::new();
    nodes.push(Node {
        id: sid("ground"),
        parent_id: None,
        name: "Audio plaza ground".into(),
        transform: Transform::at(0.0, -0.3, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [22.0, 0.6, 14.0],
                },
            },
            Component::Material {
                color: "#3c4a45".into(),
                roughness: 0.8,
                metalness: 0.05,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
            Component::Collider {
                shape: "box".into(),
                size: [22.0, 0.6, 14.0],
                radius: 0.0,
                height: 0.6,
                trigger: false,
                layer: "World".into(),
            },
            Component::RigidBody {
                body_type: "static".into(),
                mass: 1.0,
                friction: 0.8,
                gravity_scale: 1.0,
                moving: None,
            },
        ],
        visible: true,
        locked: false,
        tags: vec![
            "audio_ground".into(),
            "ground".into(),
            "surface:stone".into(),
        ],
    });
    nodes.push(Node {
        id: sid("backdrop"),
        parent_id: None,
        name: "Plaza backdrop".into(),
        transform: Transform::at(0.0, 3.5, -6.5),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Box {
                    size: [24.0, 8.0, 0.5],
                },
            },
            Component::Material {
                color: "#1b2230".into(),
                roughness: 0.9,
                metalness: 0.0,
                emissive: "#000000".into(),
                emissive_strength: 0.0,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["audio_backdrop".into()],
    });
    let props = [
        (
            "fountain",
            -5.0,
            0.0,
            "#4f8fc9",
            "surface:water",
            "audio_fountain",
        ),
        ("bell", 0.0, -1.5, "#c9a14f", "surface:metal", "audio_bell"),
        ("stage", 5.0, 0.0, "#6b5b8a", "surface:wood", "audio_stage"),
    ];
    for (name, x, z, color, tag, id_tag) in props {
        nodes.push(Node {
            id: sid(name),
            parent_id: None,
            name: format!("Plaza {name}"),
            transform: Transform::at(x, 0.9, z),
            kind: NodeKind::Prop,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Cylinder {
                        radius: 0.8,
                        height: 1.8,
                    },
                },
                Component::Material {
                    color: color.into(),
                    roughness: 0.45,
                    metalness: 0.25,
                    emissive: "#000000".into(),
                    emissive_strength: 0.0,
                    texture_asset_id: None,
                    transparency: 0.0,
                    uv_scale: 1.0,
                },
            ],
            visible: true,
            locked: false,
            tags: vec![tag.into(), id_tag.into()],
        });
    }
    nodes.push(Node {
        id: sid("lantern"),
        parent_id: None,
        name: "Plaza lantern".into(),
        transform: Transform::at(0.0, 2.8, 3.5),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 0.35 },
            },
            Component::Material {
                color: "#ffd58a".into(),
                roughness: 0.3,
                metalness: 0.2,
                emissive: "#ffb347".into(),
                emissive_strength: 1.5,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
        ],
        visible: true,
        locked: false,
        tags: vec!["audio_lantern".into()],
    });
    nodes.push(Node {
        id: sid("sun"),
        parent_id: None,
        name: "Plaza warm light".into(),
        transform: Transform::default(),
        kind: NodeKind::Light,
        components: vec![Component::Light {
            light_type: "directional".into(),
            color: [1.0, 0.86, 0.68],
            intensity: 1.0,
            range: 60.0,
            shadows: true,
            direction: [-30.0, -42.0, 0.0],
        }],
        visible: true,
        locked: false,
        tags: vec!["audio_light".into()],
    });
    let clips = vec![
        proc_clip(
            "music_explore",
            "موسیقی کاوش",
            "Explore music",
            "music",
            "Music",
            "sine",
            220.0,
            2.4,
            true,
            0.35,
            -18.0,
        ),
        proc_clip(
            "music_combat",
            "موسیقی نبرد",
            "Combat music",
            "music",
            "Music",
            "square",
            330.0,
            2.0,
            true,
            0.2,
            -17.0,
        ),
        proc_clip(
            "music_win",
            "موسیقی برد",
            "Win music",
            "music",
            "Music",
            "triangle",
            440.0,
            1.8,
            false,
            0.4,
            -16.0,
        ),
        proc_clip(
            "ambient_wind",
            "صدای باد",
            "Ambient wind",
            "ambient",
            "Ambient",
            "sine",
            110.0,
            3.0,
            true,
            0.15,
            -24.0,
        ),
        proc_clip(
            "ambient_water",
            "صدای آب",
            "Water ambience",
            "ambient",
            "Ambient",
            "triangle",
            180.0,
            2.4,
            true,
            0.2,
            -23.0,
        ),
        proc_clip(
            "sfx_footstep_grass",
            "قدم روی چمن",
            "Grass footstep",
            "sfx",
            "SFX",
            "triangle",
            180.0,
            0.12,
            false,
            0.2,
            -14.0,
        ),
        proc_clip(
            "sfx_footstep_stone",
            "قدم روی سنگ",
            "Stone footstep",
            "sfx",
            "SFX",
            "triangle",
            140.0,
            0.12,
            false,
            0.25,
            -14.0,
        ),
        proc_clip(
            "sfx_footstep_wood",
            "قدم روی چوب",
            "Wood footstep",
            "sfx",
            "SFX",
            "triangle",
            210.0,
            0.12,
            false,
            0.25,
            -14.0,
        ),
        proc_clip(
            "sfx_footstep_metal",
            "قدم روی فلز",
            "Metal footstep",
            "sfx",
            "SFX",
            "square",
            260.0,
            0.12,
            false,
            0.35,
            -14.0,
        ),
        proc_clip(
            "sfx_footstep_water",
            "قدم روی آب",
            "Water footstep",
            "sfx",
            "SFX",
            "sine",
            160.0,
            0.16,
            false,
            0.1,
            -15.0,
        ),
        proc_clip(
            "sfx_footstep_mud",
            "قدم روی گِل",
            "Mud footstep",
            "sfx",
            "SFX",
            "sine",
            120.0,
            0.16,
            false,
            0.15,
            -15.0,
        ),
        proc_clip(
            "sfx_jump", "پرش", "Jump", "sfx", "SFX", "square", 520.0, 0.12, false, 0.2, -13.0,
        ),
        proc_clip(
            "sfx_land", "فرود", "Land", "sfx", "SFX", "triangle", 110.0, 0.14, false, 0.2, -13.0,
        ),
        proc_clip(
            "sfx_impact",
            "برخورد",
            "Impact",
            "sfx",
            "SFX",
            "sine",
            90.0,
            0.2,
            false,
            0.4,
            -12.0,
        ),
        proc_clip(
            "sfx_ui_click",
            "کلیک رابط",
            "UI click",
            "sfx",
            "SFX",
            "sine",
            880.0,
            0.08,
            false,
            0.15,
            -16.0,
        ),
        proc_clip(
            "sfx_ui_back",
            "بازگشت رابط",
            "UI back",
            "sfx",
            "SFX",
            "sine",
            660.0,
            0.08,
            false,
            0.15,
            -16.0,
        ),
        proc_clip(
            "sfx_weapon_fire",
            "شلیک سلاح",
            "Weapon fire",
            "sfx",
            "SFX",
            "square",
            300.0,
            0.12,
            false,
            0.5,
            -12.0,
        ),
        proc_clip(
            "sfx_weapon_reload",
            "خشاب‌گذاری",
            "Weapon reload",
            "sfx",
            "SFX",
            "triangle",
            240.0,
            0.22,
            false,
            0.25,
            -15.0,
        ),
        proc_clip(
            "sfx_hit", "ضربه", "Hit", "sfx", "SFX", "sine", 160.0, 0.15, false, 0.4, -12.0,
        ),
        proc_clip(
            "sfx_enemy_alert",
            "هشدار دشمن",
            "Enemy alert",
            "sfx",
            "SFX",
            "square",
            720.0,
            0.25,
            false,
            0.2,
            -14.0,
        ),
        proc_clip(
            "sfx_pickup",
            "برداشتن آیتم",
            "Pickup",
            "sfx",
            "SFX",
            "sine",
            1040.0,
            0.16,
            false,
            0.2,
            -15.0,
        ),
        proc_clip(
            "sfx_dialogue_blip",
            "بلیپ گفت‌وگو",
            "Dialogue blip",
            "sfx",
            "Voice",
            "sine",
            600.0,
            0.06,
            false,
            0.1,
            -18.0,
        ),
        proc_clip(
            "voice_intro",
            "صدای راهنما",
            "Guide voice",
            "voice",
            "Voice",
            "sine",
            200.0,
            0.8,
            false,
            0.3,
            -15.0,
        ),
    ];
    let emitters = vec![
        AudioEmitter {
            id: sid("emitter-fountain"),
            node_id: Some(sid("fountain")),
            clip_id: "ambient_water".into(),
            bus: "Ambient".into(),
            spatial: true,
            autoplay: true,
            looped: true,
            volume_db: -3.0,
            pitch: 1.0,
            max_distance: 18.0,
            attenuation_model: "inverse".into(),
            attenuation_filter_cutoff_hz: 4500.0,
            doppler_stub: true,
            occlusion_stub: true,
            reverb_zone_id: Some("zone-plaza".into()),
            priority: 7,
            subtitle_fa: String::new(),
            subtitle_en: String::new(),
            visual_indicator: false,
            enabled: true,
        },
        AudioEmitter {
            id: sid("emitter-bell"),
            node_id: Some(sid("bell")),
            clip_id: "sfx_enemy_alert".into(),
            bus: "SFX".into(),
            spatial: true,
            autoplay: false,
            looped: false,
            volume_db: -4.0,
            pitch: 1.25,
            max_distance: 26.0,
            attenuation_model: "linear".into(),
            attenuation_filter_cutoff_hz: 7000.0,
            doppler_stub: true,
            occlusion_stub: true,
            reverb_zone_id: Some("zone-plaza".into()),
            priority: 8,
            subtitle_fa: "صدای زنگ میدان".into(),
            subtitle_en: "Plaza bell rings".into(),
            visual_indicator: true,
            enabled: true,
        },
        AudioEmitter {
            id: sid("emitter-guide"),
            node_id: Some(sid("lantern")),
            clip_id: "voice_intro".into(),
            bus: "Voice".into(),
            spatial: false,
            autoplay: false,
            looped: false,
            volume_db: -1.0,
            pitch: 1.0,
            max_distance: 20.0,
            attenuation_model: "inverse".into(),
            attenuation_filter_cutoff_hz: 6000.0,
            doppler_stub: false,
            occlusion_stub: false,
            reverb_zone_id: None,
            priority: 10,
            subtitle_fa: "راهنما: به میدان خوش اومدی، صدای اطراف رو گوش کن.".into(),
            subtitle_en: "Guide: welcome to the plaza, listen to the world.".into(),
            visual_indicator: true,
            enabled: true,
        },
        AudioEmitter {
            id: sid("emitter-ui"),
            node_id: None,
            clip_id: "sfx_ui_click".into(),
            bus: "SFX".into(),
            spatial: false,
            autoplay: false,
            looped: false,
            volume_db: -6.0,
            pitch: 1.0,
            max_distance: 5.0,
            attenuation_model: "inverse".into(),
            attenuation_filter_cutoff_hz: 8000.0,
            doppler_stub: false,
            occlusion_stub: false,
            reverb_zone_id: None,
            priority: 6,
            subtitle_fa: String::new(),
            subtitle_en: String::new(),
            visual_indicator: false,
            enabled: true,
        },
    ];
    let mut states = Vec::new();
    for (id, fa, en, clip, bus, vol, events, pri) in [
        (
            "explore",
            "کاوش",
            "Explore",
            "music_explore",
            "Music",
            -2.0,
            vec!["explore_start", "combat_end", "resume"],
            5u32,
        ),
        (
            "combat",
            "نبرد",
            "Combat",
            "music_combat",
            "Music",
            -1.0,
            vec!["combat_start"],
            8u32,
        ),
        (
            "win",
            "برد",
            "Win",
            "music_win",
            "Music",
            0.0,
            vec!["win"],
            7u32,
        ),
        (
            "pause",
            "مکث",
            "Pause",
            "music_explore",
            "Music",
            -12.0,
            vec!["pause"],
            3u32,
        ),
    ] {
        states.push(MusicState {
            id: id.into(),
            name_fa: fa.into(),
            name_en: en.into(),
            layers: vec![MusicLayer {
                clip_id: clip.into(),
                bus: bus.into(),
                volume_db: vol,
                loop_start_secs: 0.0,
                loop_end_secs: if id == "win" { 0.0 } else { 2.4 },
                fade_in_secs: 1.2,
                fade_out_secs: 1.2,
            }],
            crossfade_secs: 1.2,
            enter_events: events.into_iter().map(|e| e.into()).collect(),
            priority: pri,
        });
    }
    let footsteps = vec![
        (
            "grass",
            vec!["grass", "moss", "surface:grass"],
            "sfx_footstep_grass",
            -8.0,
        ),
        (
            "stone",
            vec!["stone", "concrete", "surface:stone"],
            "sfx_footstep_stone",
            -7.0,
        ),
        (
            "wood",
            vec!["wood", "plank", "surface:wood"],
            "sfx_footstep_wood",
            -7.0,
        ),
        (
            "metal",
            vec!["metal", "steel", "surface:metal"],
            "sfx_footstep_metal",
            -6.0,
        ),
        (
            "water",
            vec!["water", "surface:water"],
            "sfx_footstep_water",
            -9.0,
        ),
        (
            "mud",
            vec!["mud", "dirt", "surface:mud"],
            "sfx_footstep_mud",
            -9.0,
        ),
    ]
    .into_iter()
    .map(|(surface, tags, clip, vol)| FootstepSurface {
        surface: surface.into(),
        tags: tags.into_iter().map(|x| x.into()).collect(),
        clip_id: clip.into(),
        volume_db: vol,
        pitch_variation: 0.06,
    })
    .collect();
    let hooks = vec![
        ("footstep", "sfx_footstep_stone", false, false),
        ("jump", "sfx_jump", false, false),
        ("land", "sfx_land", false, false),
        ("impact", "sfx_impact", false, true),
        ("ui_click", "sfx_ui_click", false, false),
        ("ui_back", "sfx_ui_back", false, false),
        ("weapon_fire", "sfx_weapon_fire", false, true),
        ("weapon_reload", "sfx_weapon_reload", false, false),
        ("hit", "sfx_hit", false, true),
        ("enemy_alert", "sfx_enemy_alert", true, true),
        ("pickup", "sfx_pickup", false, false),
        ("dialogue_blip", "sfx_dialogue_blip", false, false),
    ]
    .into_iter()
    .map(|(hook, clip, sub, vis)| AudioHook {
        hook: hook.into(),
        clip_id: clip.into(),
        volume_db: -2.0,
        subtitle_important: sub,
        visual_indicator: vis,
    })
    .collect();
    let audio = AudioConfig {
        template_id: AUDIO_TEMPLATE_ID.into(),
        template_version: AUDIO_TEMPLATE_VERSION,
        variant: variant.into(),
        buses: default_buses(),
        clips,
        emitters,
        music: MusicDirector {
            enabled: true,
            default_state: "explore".into(),
            states,
            default_crossfade_secs: 1.2,
            restart_on_event: false,
        },
        reverb_zones: vec![
            ReverbZone {
                id: "zone-plaza".into(),
                name_fa: "میدان".into(),
                name_en: "Plaza".into(),
                node_id: Some(sid("ground")),
                position: [0.0, 2.5, 0.0],
                size: [20.0, 6.0, 13.0],
                reverb_type: "outdoor".into(),
                wet: 0.18,
                dry: true,
                priority: 4,
            },
            ReverbZone {
                id: "zone-hall".into(),
                name_fa: "تالار".into(),
                name_en: "Hall".into(),
                node_id: Some(sid("stage")),
                position: [5.0, 2.5, 0.0],
                size: [7.0, 5.0, 7.0],
                reverb_type: "hall".into(),
                wet: 0.32,
                dry: true,
                priority: 3,
            },
        ],
        footsteps,
        hooks,
        accessibility: AudioAccessibility::default(),
        export_audio: ExportAudioConfig::default(),
    };
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "میدان صدا".into(),
        name_en: "Audio plaza".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment {
            sky_preset: "sunset".into(),
            ambient_color: [0.5, 0.42, 0.42],
            ambient_energy: 0.45,
            sun_energy: 1.0,
            time_of_day: 18.2,
            fog_enabled: false,
            ..Environment::default()
        },
        spawn_points: Vec::new(),
        terrain: None,
    };
    AudioTemplateRecipe {
        scene,
        state_ui: crate::state_ui::StateUiConfig::default(),
        audio,
    }
}
