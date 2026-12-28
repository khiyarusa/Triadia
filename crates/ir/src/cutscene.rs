//! Stage 28 cutscenes: deterministic camera timeline, shot presets
//! (dolly/orbit/crane/static), keyframe tracks (camera, transform,
//! animation, dialogue, audio, event), skip-safe end effects, accessibility
//! (subtitle size, letterbox, motion-sickness relief), camera collision
//! validation, preload list, weak budgets and the intro flythrough template.

use crate::adventure::{DialogueLine, DialogueTree, StoryEffect, EFFECT_KINDS};
use crate::state_ui::{StateUiConfig, VariableDef};
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const CUTSCENE_TEMPLATE_ID: &str = "cutscene-intro-v1";
pub const CUTSCENE_TEMPLATE_VERSION: u32 = 1;
pub const TRACK_KINDS: [&str; 6] = [
    "camera",
    "transform",
    "animation",
    "dialogue",
    "audio",
    "event",
];
pub const CUTSCENE_EASINGS: [&str; 5] = ["linear", "easeIn", "easeOut", "easeInOut", "step"];
pub const SHOT_PRESETS: [&str; 4] = ["dolly", "orbit", "crane", "static"];
pub const CUTSCENE_EVENTS: [&str; 8] = [
    "handoff_in",
    "handoff_out",
    "letterbox_on",
    "letterbox_off",
    "shake",
    "subtitle_clear",
    "music_cue",
    "sfx_cue",
];
pub const TRIGGER_KINDS: [&str; 2] = ["card", "sentence"];
pub const PARITY_TOLERANCE_METERS: f64 = 0.05;
pub const PARITY_TOLERANCE_FOV_DEG: f64 = 0.2;
pub const CUTSCENE_COLLISION_RADIUS: f64 = 0.3;

fn default_version() -> u32 {
    CUTSCENE_TEMPLATE_VERSION
}
fn default_true() -> bool {
    true
}
fn default_easing() -> String {
    "easeInOut".into()
}
fn default_linear() -> String {
    "linear".into()
}
fn default_fov() -> f64 {
    55.0
}
fn default_blend() -> f64 {
    0.4
}
fn default_collision_radius() -> f64 {
    CUTSCENE_COLLISION_RADIUS
}
fn default_look_kind() -> String {
    "point".into()
}
fn default_subtitle_size() -> f64 {
    1.0
}
fn default_letterbox_ratio() -> f64 {
    0.12
}
fn default_max_turn() -> f64 {
    120.0
}
fn default_fade_in() -> f64 {
    0.5
}
fn default_fade_out() -> f64 {
    0.8
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MotionSicknessConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub fixed_horizon: bool,
    #[serde(default = "default_true")]
    pub reduce_fov_swings: bool,
    #[serde(default = "default_true")]
    pub steady_easing: bool,
    #[serde(default = "default_max_turn")]
    pub max_turn_deg_per_sec: f64,
}
impl Default for MotionSicknessConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            fixed_horizon: true,
            reduce_fov_swings: true,
            steady_easing: true,
            max_turn_deg_per_sec: default_max_turn(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneAccessibility {
    #[serde(default = "default_subtitle_size")]
    pub subtitle_size: f64,
    #[serde(default = "default_true")]
    pub letterbox: bool,
    #[serde(default = "default_letterbox_ratio")]
    pub letterbox_ratio: f64,
    #[serde(default)]
    pub motion_sickness: MotionSicknessConfig,
}
impl Default for CutsceneAccessibility {
    fn default() -> Self {
        Self {
            subtitle_size: default_subtitle_size(),
            letterbox: true,
            letterbox_ratio: default_letterbox_ratio(),
            motion_sickness: MotionSicknessConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HandoffConfig {
    #[serde(default = "default_fade_in")]
    pub fade_secs: f64,
    #[serde(default = "default_true")]
    pub lock_player: bool,
    #[serde(default = "default_true")]
    pub hide_hud: bool,
}
impl Default for HandoffConfig {
    fn default() -> Self {
        Self {
            fade_secs: default_fade_in(),
            lock_player: true,
            hide_hud: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LookAtTarget {
    /// node | point
    #[serde(default = "default_look_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(default)]
    pub point: [f64; 3],
}
impl Default for LookAtTarget {
    fn default() -> Self {
        Self {
            kind: default_look_kind(),
            node_id: None,
            point: [0.0, 1.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CameraShot {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    /// dolly | orbit | crane | static
    pub preset: String,
    pub start_secs: f64,
    pub end_secs: f64,
    pub from: [f64; 3],
    pub to: [f64; 3],
    #[serde(default)]
    pub look_at: LookAtTarget,
    #[serde(default = "default_fov")]
    pub fov: f64,
    #[serde(default = "default_easing")]
    pub easing: String,
    #[serde(default = "default_blend")]
    pub blend_secs: f64,
    #[serde(default = "default_collision_radius")]
    pub collision_radius: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Keyframe {
    pub id: String,
    pub time_secs: f64,
    #[serde(default)]
    pub duration_secs: f64,
    #[serde(default)]
    pub value: Value,
    #[serde(default = "default_easing")]
    pub easing: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineTrack {
    pub id: String,
    /// camera | transform | animation | dialogue | audio | event
    pub kind: String,
    #[serde(default)]
    pub target_id: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneTrigger {
    pub id: String,
    pub cutscene_id: String,
    /// card | sentence
    pub kind: String,
    pub ref_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cutscene {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default = "default_true")]
    pub skippable: bool,
    #[serde(default)]
    pub looped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letterbox_override: Option<bool>,
    #[serde(default)]
    pub handoff_in: HandoffConfig,
    #[serde(default = "default_handoff_out")]
    pub handoff_out: HandoffConfig,
    #[serde(default)]
    pub shots: Vec<CameraShot>,
    #[serde(default)]
    pub tracks: Vec<TimelineTrack>,
    #[serde(default)]
    pub effects: Vec<StoryEffect>,
    #[serde(default)]
    pub triggers: Vec<CutsceneTrigger>,
}
fn default_handoff_out() -> HandoffConfig {
    HandoffConfig {
        fade_secs: default_fade_out(),
        lock_player: false,
        hide_hud: false,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default)]
    pub cutscenes: Vec<Cutscene>,
    #[serde(default)]
    pub accessibility: CutsceneAccessibility,
    #[serde(default = "default_linear")]
    pub timeline_semantics: String,
}
impl Default for CutsceneConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: CUTSCENE_TEMPLATE_VERSION,
            variant: String::new(),
            cutscenes: Vec::new(),
            accessibility: CutsceneAccessibility::default(),
            timeline_semantics: default_linear(),
        }
    }
}
impl CutsceneConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.cutscenes.is_empty()
            && self.accessibility == CutsceneAccessibility::default()
            && self.timeline_semantics == default_linear()
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty() || !self.cutscenes.is_empty()
    }
    pub fn cutscene(&self, id: &str) -> Option<&Cutscene> {
        self.cutscenes.iter().find(|c| c.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneBudget {
    pub max_cutscenes: u32,
    pub max_tracks_per_cutscene: u32,
    pub max_keyframes_per_cutscene: u32,
    pub max_shots_per_cutscene: u32,
    pub max_duration_secs: f64,
    pub max_preload_items: u32,
    pub max_active_dialogues: u32,
}

pub fn cutscene_budget(preset: Preset) -> CutsceneBudget {
    match preset {
        Preset::Weak => CutsceneBudget {
            max_cutscenes: 4,
            max_tracks_per_cutscene: 8,
            max_keyframes_per_cutscene: 64,
            max_shots_per_cutscene: 4,
            max_duration_secs: 60.0,
            max_preload_items: 8,
            max_active_dialogues: 1,
        },
        Preset::Balanced => CutsceneBudget {
            max_cutscenes: 8,
            max_tracks_per_cutscene: 16,
            max_keyframes_per_cutscene: 160,
            max_shots_per_cutscene: 8,
            max_duration_secs: 120.0,
            max_preload_items: 16,
            max_active_dialogues: 1,
        },
        Preset::Ultra => CutsceneBudget {
            max_cutscenes: 16,
            max_tracks_per_cutscene: 32,
            max_keyframes_per_cutscene: 400,
            max_shots_per_cutscene: 16,
            max_duration_secs: 300.0,
            max_preload_items: 32,
            max_active_dialogues: 2,
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PreloadItem {
    /// asset | clip | animation | dialogue | scene
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneStats {
    pub preset: String,
    pub cutscene_count: usize,
    pub track_count: usize,
    pub keyframe_count: usize,
    pub shot_count: usize,
    pub preload_count: usize,
    pub max_duration_secs: f64,
    pub budget: CutsceneBudget,
    pub within_budget: bool,
    pub over: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CameraPose {
    pub position: [f64; 3],
    pub target: [f64; 3],
    pub fov: f64,
    pub shot_id: String,
    pub time: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveDialogue {
    pub track_id: String,
    pub keyframe_id: String,
    pub dialogue_id: String,
    pub line_id: String,
    pub speaker_fa: String,
    pub speaker_en: String,
    pub text_fa: String,
    pub text_en: String,
    pub progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TransformSample {
    pub track_id: String,
    pub target_id: String,
    pub channel: String,
    pub value: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CueSample {
    pub track_id: String,
    pub keyframe_id: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SampledCutscene {
    pub time: f64,
    pub duration: f64,
    pub camera: CameraPose,
    pub shot_sequence: Vec<String>,
    pub dialogue: Option<ActiveDialogue>,
    pub events: Vec<CueSample>,
    pub transforms: Vec<TransformSample>,
    pub animations: Vec<CueSample>,
    pub audio_cues: Vec<CueSample>,
    pub subtitle_visible: bool,
    pub letterbox: bool,
    pub completed: bool,
}

pub fn apply_easing(easing: &str, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        "easeIn" => t * t,
        "easeOut" => 1.0 - (1.0 - t) * (1.0 - t),
        "easeInOut" => t * t * (3.0 - 2.0 * t),
        "step" => {
            if t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        _ => t,
    }
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn round6(v: f64) -> f64 {
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 {
        0.0
    } else {
        r
    }
}

fn clean3(v: [f64; 3]) -> [f64; 3] {
    [round6(v[0]), round6(v[1]), round6(v[2])]
}

pub fn node_world_position(scene: &Scene, node_id: &str) -> Option<[f64; 3]> {
    let mut pos = [0.0, 0.0, 0.0];
    let mut current = scene.nodes.iter().find(|n| n.id == node_id)?;
    let mut depth = 0;
    loop {
        depth += 1;
        if depth > 32 {
            break;
        }
        for (i, p) in pos.iter_mut().enumerate() {
            *p += current.transform.position[i] * current.transform.scale[i];
        }
        match current
            .parent_id
            .as_deref()
            .and_then(|pid| scene.nodes.iter().find(|n| n.id == pid))
        {
            Some(parent) => current = parent,
            None => break,
        }
    }
    Some(pos)
}

pub fn resolve_look_at(scene: &Scene, look: &LookAtTarget) -> Option<[f64; 3]> {
    if look.kind == "node" {
        look.node_id
            .as_deref()
            .and_then(|id| node_world_position(scene, id))
    } else {
        Some(look.point)
    }
}

pub fn cutscene_duration(c: &Cutscene) -> f64 {
    let mut max_end = 0.0_f64;
    for s in &c.shots {
        if s.end_secs.is_finite() {
            max_end = max_end.max(s.end_secs);
        }
    }
    for t in &c.tracks {
        for k in &t.keyframes {
            if k.time_secs.is_finite() {
                max_end = max_end.max(k.time_secs + k.duration_secs.max(0.0));
            }
        }
    }
    if max_end <= 0.0 {
        1.0
    } else {
        max_end
    }
}

fn sorted_shots(c: &Cutscene) -> Vec<&CameraShot> {
    let mut shots: Vec<&CameraShot> = c.shots.iter().collect();
    shots.sort_by(|a, b| {
        a.start_secs
            .partial_cmp(&b.start_secs)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    shots
}

pub fn shot_sequence(c: &Cutscene) -> Vec<String> {
    sorted_shots(c).iter().map(|s| s.id.clone()).collect()
}

fn shot_pose(
    scene: &Scene,
    shot: &CameraShot,
    p: f64,
    motion: &MotionSicknessConfig,
) -> Result<CameraPose, (String, String)> {
    let mut easing = shot.easing.as_str();
    let from = shot.from;
    let to = shot.to;
    let mut fov = shot.fov;
    if motion.enabled {
        if motion.steady_easing {
            easing = "linear";
        }
        if motion.reduce_fov_swings {
            fov = fov.clamp(55.0, 65.0);
        }
    }
    let te = apply_easing(easing, p);
    let target = resolve_look_at(scene, &shot.look_at).ok_or_else(|| {
        (
            format!(
                "هدف نگاه دوربین در نما «{}» روی گرهٔ ناموجود نشسته.",
                shot.id
            ),
            format!(
                "The look-at target of shot \"{}\" points to a missing node.",
                shot.id
            ),
        )
    })?;
    let position = match shot.preset.as_str() {
        "orbit" => {
            let v0 = [
                from[0] - target[0],
                from[1] - target[1],
                from[2] - target[2],
            ];
            let v1 = [to[0] - target[0], to[1] - target[1], to[2] - target[2]];
            let r0 = (v0[0] * v0[0] + v0[2] * v0[2]).sqrt();
            let r1 = (v1[0] * v1[0] + v1[2] * v1[2]).sqrt();
            let a0 = v0[2].atan2(v0[0]);
            let a1 = v1[2].atan2(v1[0]);
            let mut delta = a1 - a0;
            while delta > std::f64::consts::PI {
                delta -= 2.0 * std::f64::consts::PI;
            }
            while delta < -std::f64::consts::PI {
                delta += 2.0 * std::f64::consts::PI;
            }
            if motion.enabled && motion.fixed_horizon {
                delta *= 0.35;
            }
            let r = r0 + (r1 - r0) * te;
            let ang = a0 + delta * te;
            let y = v0[1] + (v1[1] - v0[1]) * te;
            [
                target[0] + ang.cos() * r,
                target[1] + y,
                target[2] + ang.sin() * r,
            ]
        }
        "crane" => {
            let horiz = [
                from[0] + (to[0] - from[0]) * te,
                from[1],
                from[2] + (to[2] - from[2]) * te,
            ];
            let vy = apply_easing("easeInOut", te);
            [horiz[0], from[1] + (to[1] - from[1]) * vy, horiz[2]]
        }
        "static" => from,
        _ => lerp3(from, to, te),
    };
    Ok(CameraPose {
        position: clean3(position),
        target: clean3(target),
        fov: round6(fov),
        shot_id: shot.id.clone(),
        time: 0.0,
    })
}

fn sample_camera(
    scene: &Scene,
    c: &Cutscene,
    time: f64,
    accessibility: &CutsceneAccessibility,
) -> Result<CameraPose, (String, String)> {
    let shots = sorted_shots(c);
    if shots.is_empty() {
        return Ok(CameraPose {
            position: [0.0, 3.0, 10.0],
            target: [0.0, 1.0, 0.0],
            fov: 55.0,
            shot_id: String::new(),
            time: round6(time),
        });
    }
    let mut idx = 0usize;
    for (i, s) in shots.iter().enumerate() {
        if time >= s.start_secs {
            idx = i;
        }
    }
    let shot = shots[idx];
    let span = (shot.end_secs - shot.start_secs).max(1e-6);
    let p = ((time - shot.start_secs) / span).clamp(0.0, 1.0);
    let motion = &accessibility.motion_sickness;
    let mut pose = shot_pose(scene, shot, p, motion)?;
    pose.time = round6(time);
    let blend = if motion.enabled {
        shot.blend_secs * 1.5
    } else {
        shot.blend_secs
    };
    if idx > 0 && blend > 1e-6 && time - shot.start_secs < blend {
        let prev = shots[idx - 1];
        let prev_pose = shot_pose(scene, prev, 1.0, motion)?;
        let w = ((time - shot.start_secs) / blend).clamp(0.0, 1.0);
        let w = w * w * (3.0 - 2.0 * w);
        let position = lerp3(prev_pose.position, pose.position, w);
        let target = lerp3(prev_pose.target, pose.target, w);
        let mut fov = prev_pose.fov + (pose.fov - prev_pose.fov) * w;
        if motion.enabled && motion.reduce_fov_swings {
            fov = fov.clamp(55.0, 65.0);
        }
        pose.position = clean3(position);
        pose.target = clean3(target);
        pose.fov = round6(fov);
        pose.shot_id = shot.id.clone();
    }
    Ok(pose)
}

fn value_vec3(v: &Value) -> Option<[f64; 3]> {
    let arr = v.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    Some([arr[0].as_f64()?, arr[1].as_f64()?, arr[2].as_f64()?])
}

fn value_string(v: &Value) -> Option<String> {
    if let Some(s) = v.as_str() {
        return Some(s.to_string());
    }
    if let Some(o) = v.as_object() {
        for key in ["clipId", "clip", "event", "value", "id"] {
            if let Some(s) = o.get(key).and_then(|x| x.as_str()) {
                return Some(s.to_string());
            }
        }
    }
    None
}

pub fn keyframe_dialogue_ref(k: &Keyframe) -> Option<(String, String)> {
    if let Some(o) = k.value.as_object() {
        let d = o.get("dialogueId").and_then(|v| v.as_str())?;
        let l = o.get("lineId").and_then(|v| v.as_str())?;
        return Some((d.to_string(), l.to_string()));
    }
    if let Some(s) = k.value.as_str() {
        let (d, l) = s.split_once(':')?;
        if !d.is_empty() && !l.is_empty() {
            return Some((d.to_string(), l.to_string()));
        }
    }
    None
}

fn sorted_keyframes(track: &TimelineTrack) -> Vec<&Keyframe> {
    let mut kfs: Vec<&Keyframe> = track.keyframes.iter().collect();
    kfs.sort_by(|a, b| {
        a.time_secs
            .partial_cmp(&b.time_secs)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    kfs
}

fn sample_vec3(track: &TimelineTrack, time: f64) -> Option<[f64; 3]> {
    let kfs = sorted_keyframes(track);
    let valued: Vec<(&Keyframe, [f64; 3])> = kfs
        .into_iter()
        .filter_map(|k| value_vec3(&k.value).map(|v| (k, v)))
        .collect();
    if valued.is_empty() {
        return None;
    }
    if time <= valued[0].0.time_secs {
        return Some(clean3(valued[0].1));
    }
    let last = valued.last().unwrap();
    if time >= last.0.time_secs {
        return Some(clean3(last.1));
    }
    for w in valued.windows(2) {
        let (a, va) = w[0];
        let (b, vb) = w[1];
        if time >= a.time_secs && time <= b.time_secs {
            let span = (b.time_secs - a.time_secs).max(1e-6);
            let p = apply_easing(&b.easing, (time - a.time_secs) / span);
            return Some(clean3(lerp3(va, vb, p)));
        }
    }
    Some(clean3(last.1))
}

fn active_keyframes(track: &TimelineTrack, time: f64) -> Vec<&Keyframe> {
    sorted_keyframes(track)
        .into_iter()
        .filter(|k| {
            let dur = k.duration_secs.max(0.0);
            if dur <= 0.0 {
                (time - k.time_secs).abs() <= 1e-6
            } else {
                time >= k.time_secs && time < k.time_secs + dur + 1e-9
            }
        })
        .collect()
}

pub fn sample_cutscene(
    project: &Project,
    cutscene_id: &str,
    time: f64,
) -> Result<SampledCutscene, (String, String)> {
    let Some(c) = project.cutscene.cutscene(cutscene_id) else {
        return Err((
            format!("صحنهٔ سینمایی «{cutscene_id}» پیدا نشد."),
            format!("Cutscene \"{cutscene_id}\" was not found."),
        ));
    };
    let scene = project.scenes.first();
    let duration = cutscene_duration(c);
    let t = if c.looped && duration > 0.0 {
        time.rem_euclid(duration)
    } else {
        time.clamp(0.0, duration)
    };
    let camera = match scene {
        Some(sc) => sample_camera(sc, c, t, &project.cutscene.accessibility)?,
        None => CameraPose {
            position: [0.0, 3.0, 10.0],
            target: [0.0, 1.0, 0.0],
            fov: 55.0,
            shot_id: String::new(),
            time: round6(t),
        },
    };
    let mut dialogue = None;
    let mut events = Vec::new();
    let mut transforms = Vec::new();
    let mut animations = Vec::new();
    let mut audio_cues = Vec::new();
    for track in &c.tracks {
        if track.muted {
            continue;
        }
        match track.kind.as_str() {
            "transform" => {
                if let Some(v) = sample_vec3(track, t) {
                    transforms.push(TransformSample {
                        track_id: track.id.clone(),
                        target_id: track.target_id.clone(),
                        channel: if track.channel.is_empty() {
                            "position".into()
                        } else {
                            track.channel.clone()
                        },
                        value: v,
                    });
                }
            }
            "dialogue" => {
                if dialogue.is_none() {
                    for k in active_keyframes(track, t) {
                        let Some((did, lid)) = keyframe_dialogue_ref(k) else {
                            continue;
                        };
                        if let Some(tree) = project.adventure.dialogues.iter().find(|d| d.id == did)
                        {
                            if let Some(line) = tree.lines.iter().find(|l| l.id == lid) {
                                let dur = k.duration_secs.max(0.001);
                                dialogue = Some(ActiveDialogue {
                                    track_id: track.id.clone(),
                                    keyframe_id: k.id.clone(),
                                    dialogue_id: did,
                                    line_id: lid,
                                    speaker_fa: line.speaker_fa.clone(),
                                    speaker_en: line.speaker_en.clone(),
                                    text_fa: line.text_fa.clone(),
                                    text_en: line.text_en.clone(),
                                    progress: round6(((t - k.time_secs) / dur).clamp(0.0, 1.0)),
                                });
                                break;
                            }
                        }
                    }
                }
            }
            "event" => {
                for k in active_keyframes(track, t) {
                    if let Some(v) = value_string(&k.value) {
                        events.push(CueSample {
                            track_id: track.id.clone(),
                            keyframe_id: k.id.clone(),
                            value: v,
                        });
                    }
                }
            }
            "audio" => {
                for k in active_keyframes(track, t) {
                    if let Some(v) = value_string(&k.value) {
                        audio_cues.push(CueSample {
                            track_id: track.id.clone(),
                            keyframe_id: k.id.clone(),
                            value: v,
                        });
                    }
                }
            }
            "animation" => {
                for k in active_keyframes(track, t) {
                    if let Some(v) = value_string(&k.value) {
                        let dur = if k.duration_secs > 0.0 {
                            k.duration_secs
                        } else {
                            1.0
                        };
                        animations.push(CueSample {
                            track_id: track.id.clone(),
                            keyframe_id: k.id.clone(),
                            value: format!(
                                "{}@{:.3}",
                                v,
                                ((t - k.time_secs) / dur).clamp(0.0, 1.0)
                            ),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    events.sort_by(|a, b| {
        a.track_id
            .cmp(&b.track_id)
            .then_with(|| a.keyframe_id.cmp(&b.keyframe_id))
    });
    transforms.sort_by(|a, b| a.track_id.cmp(&b.track_id));
    animations.sort_by(|a, b| a.track_id.cmp(&b.track_id));
    audio_cues.sort_by(|a, b| a.track_id.cmp(&b.track_id));
    let letterbox = c
        .letterbox_override
        .unwrap_or(project.cutscene.accessibility.letterbox);
    Ok(SampledCutscene {
        time: round6(t),
        duration: round6(duration),
        camera,
        shot_sequence: shot_sequence(c),
        dialogue,
        events,
        transforms,
        animations,
        audio_cues,
        subtitle_visible: project.cutscene.accessibility.subtitle_size > 0.0,
        letterbox,
        completed: time >= duration - 1e-9,
    })
}

pub fn cutscene_preload_list(project: &Project, c: &Cutscene) -> Vec<PreloadItem> {
    let mut items: BTreeMap<(String, String), PreloadItem> = BTreeMap::new();
    let mut add = |kind: &str, id: &str, detail: &str| {
        if id.is_empty() {
            return;
        }
        items
            .entry((kind.to_string(), id.to_string()))
            .or_insert_with(|| PreloadItem {
                kind: kind.into(),
                id: id.into(),
                detail: detail.into(),
            });
    };
    for track in &c.tracks {
        if track.muted {
            continue;
        }
        match track.kind.as_str() {
            "dialogue" => {
                for k in &track.keyframes {
                    if let Some((did, lid)) = keyframe_dialogue_ref(k) {
                        add("dialogue", &format!("{did}:{lid}"), "dialogue line");
                    }
                }
            }
            "audio" => {
                for k in &track.keyframes {
                    if let Some(clip_id) = value_string(&k.value) {
                        add("clip", &clip_id, "audio clip");
                        if let Some(clip) = project.audio.clips.iter().find(|c| c.id == clip_id) {
                            if let Some(aid) = &clip.asset_id {
                                add("asset", aid, "audio asset");
                            }
                        }
                    }
                }
            }
            "animation" => {
                for k in &track.keyframes {
                    if let Some(clip_id) = value_string(&k.value) {
                        add("animation", &clip_id, "animation clip");
                        if let Some(clip) = project.anim.clip(&clip_id) {
                            if let Some(aid) = &clip.asset_id {
                                add("asset", aid, "animation asset");
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    for l in &project.adventure.dialogues {
        for line in &l.lines {
            if c.tracks.iter().any(|t| {
                t.kind == "dialogue"
                    && t.keyframes
                        .iter()
                        .filter_map(keyframe_dialogue_ref)
                        .any(|(d, ln)| d == l.id && ln == line.id)
            }) {
                if let Some(aid) = &line.voice_asset_id {
                    add("asset", aid, "voice asset");
                }
            }
        }
    }
    items.into_values().collect()
}

pub fn cutscene_stats(project: &Project) -> CutsceneStats {
    let preset = crate::validate::preset_name_en(project.settings.preset).to_string();
    let budget = cutscene_budget(project.settings.preset);
    let cfg = &project.cutscene;
    let track_count: usize = cfg.cutscenes.iter().map(|c| c.tracks.len()).sum();
    let keyframe_count: usize = cfg
        .cutscenes
        .iter()
        .flat_map(|c| c.tracks.iter())
        .map(|t| t.keyframes.len())
        .sum();
    let shot_count: usize = cfg.cutscenes.iter().map(|c| c.shots.len()).sum();
    let preload_count = cfg
        .cutscenes
        .iter()
        .map(|c| cutscene_preload_list(project, c).len())
        .sum();
    let max_duration_secs = cfg
        .cutscenes
        .iter()
        .map(cutscene_duration)
        .fold(0.0_f64, f64::max);
    let mut over = Vec::new();
    if cfg.cutscenes.len() > budget.max_cutscenes as usize {
        over.push(format!(
            "cutscenes {} > {}",
            cfg.cutscenes.len(),
            budget.max_cutscenes
        ));
    }
    for c in &cfg.cutscenes {
        if c.tracks.len() > budget.max_tracks_per_cutscene as usize {
            over.push(format!(
                "{}: tracks {} > {}",
                c.id,
                c.tracks.len(),
                budget.max_tracks_per_cutscene
            ));
        }
        let kf: usize = c.tracks.iter().map(|t| t.keyframes.len()).sum();
        if kf > budget.max_keyframes_per_cutscene as usize {
            over.push(format!(
                "{}: keyframes {} > {}",
                c.id, kf, budget.max_keyframes_per_cutscene
            ));
        }
        if c.shots.len() > budget.max_shots_per_cutscene as usize {
            over.push(format!(
                "{}: shots {} > {}",
                c.id,
                c.shots.len(),
                budget.max_shots_per_cutscene
            ));
        }
        let dur = cutscene_duration(c);
        if dur > budget.max_duration_secs {
            over.push(format!(
                "{}: duration {dur} > {}",
                c.id, budget.max_duration_secs
            ));
        }
        let preloads = cutscene_preload_list(project, c).len();
        if preloads > budget.max_preload_items as usize {
            over.push(format!(
                "{}: preload {} > {}",
                c.id, preloads, budget.max_preload_items
            ));
        }
    }
    CutsceneStats {
        preset,
        cutscene_count: cfg.cutscenes.len(),
        track_count,
        keyframe_count,
        shot_count,
        preload_count,
        max_duration_secs,
        budget,
        within_budget: over.is_empty(),
        over,
    }
}

pub fn apply_effect_to_state(state: &mut BTreeMap<String, Value>, effect: &StoryEffect) {
    let num = |v: &Value| v.as_f64().unwrap_or(0.0);
    match effect.kind.as_str() {
        "setVar" => {
            state.insert(format!("var:{}", effect.target), effect.value.clone());
        }
        "addVar" => {
            let cur = num(state
                .get(&format!("var:{}", effect.target))
                .unwrap_or(&json!(0.0)));
            state.insert(
                format!("var:{}", effect.target),
                json!(cur + num(&effect.value)),
            );
        }
        "addReputation" => {
            let key = format!("rep:{}", effect.target);
            let cur = num(state.get(&key).unwrap_or(&json!(0.0)));
            state.insert(key, json!(cur + num(&effect.value)));
        }
        "giveItem" => {
            let key = format!("item:{}", effect.target);
            let add = if effect.value.is_null() {
                1.0
            } else {
                num(&effect.value)
            };
            let cur = num(state.get(&key).unwrap_or(&json!(0.0)));
            state.insert(key, json!(cur + add));
        }
        "takeItem" => {
            let key = format!("item:{}", effect.target);
            let sub = if effect.value.is_null() {
                1.0
            } else {
                num(&effect.value)
            };
            let cur = num(state.get(&key).unwrap_or(&json!(0.0)));
            state.insert(key.clone(), json!((cur - sub).max(0.0)));
            if state.get(&key).and_then(Value::as_f64) == Some(0.0) {
                state.remove(&key);
            }
        }
        "startQuest" => {
            state.insert(
                format!("quest:{}", effect.target),
                json!(if effect.value.is_null() {
                    "active".to_string()
                } else {
                    effect.value.as_str().unwrap_or("active").to_string()
                }),
            );
        }
        "setQuestStage" => {
            state.insert(
                format!("questStage:{}", effect.target),
                if effect.value.is_null() {
                    json!("")
                } else {
                    effect.value.clone()
                },
            );
        }
        "advanceQuest" => {
            let key = format!("questAdvance:{}", effect.target);
            let cur = num(state.get(&key).unwrap_or(&json!(0.0)));
            state.insert(key, json!(cur + 1.0));
        }
        "cameraMove" => {
            let target = if !effect.target.is_empty() {
                effect.target.clone()
            } else {
                effect.value.as_str().unwrap_or("").to_string()
            };
            state.insert("camera".into(), json!(target));
        }
        _ => {}
    }
}

pub fn apply_cutscene_effects(state: &mut BTreeMap<String, Value>, c: &Cutscene) {
    for e in &c.effects {
        apply_effect_to_state(state, e);
    }
}

pub fn state_hash(state: &BTreeMap<String, Value>) -> String {
    let text = serde_json::to_string(state).unwrap_or_default();
    crate::hash_bytes(text.as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutscenePlayback {
    pub cutscene_id: String,
    pub time: f64,
    pub duration: f64,
    pub skipped: bool,
    pub finished: bool,
    pub effects_applied: bool,
    pub state: BTreeMap<String, Value>,
}

impl CutscenePlayback {
    pub fn new(
        project: &Project,
        cutscene_id: &str,
        start_state: BTreeMap<String, Value>,
    ) -> Result<Self, (String, String)> {
        let Some(c) = project.cutscene.cutscene(cutscene_id) else {
            return Err((
                format!("صحنهٔ سینمایی «{cutscene_id}» پیدا نشد."),
                format!("Cutscene \"{cutscene_id}\" was not found."),
            ));
        };
        Ok(Self {
            cutscene_id: cutscene_id.to_string(),
            time: 0.0,
            duration: cutscene_duration(c),
            skipped: false,
            finished: false,
            effects_applied: false,
            state: start_state,
        })
    }

    fn finish_once(&mut self, project: &Project) {
        if self.effects_applied {
            return;
        }
        if let Some(c) = project.cutscene.cutscene(&self.cutscene_id) {
            apply_cutscene_effects(&mut self.state, c);
        }
        self.effects_applied = true;
        self.finished = true;
        self.time = if self.time > self.duration {
            self.time
        } else {
            self.duration
        };
    }

    pub fn advance(&mut self, project: &Project, dt: f64) {
        if self.finished {
            return;
        }
        self.time += dt.max(0.0);
        if self.time >= self.duration - 1e-9 {
            self.finish_once(project);
        }
    }

    pub fn skip(&mut self, project: &Project) -> Result<(), (String, String)> {
        let Some(c) = project.cutscene.cutscene(&self.cutscene_id) else {
            return Err((
                format!("صحنهٔ سینمایی «{}» پیدا نشد.", self.cutscene_id),
                format!("Cutscene \"{}\" was not found.", self.cutscene_id),
            ));
        };
        if !c.skippable {
            return Err((
                "این صحنهٔ سینمایی قابل رد کردن نیست.".into(),
                "This cutscene cannot be skipped.".into(),
            ));
        }
        self.time = self.duration;
        self.skipped = true;
        self.finish_once(project);
        self.finished = true;
        Ok(())
    }

    pub fn state_hash(&self) -> String {
        state_hash(&self.state)
    }
}

/// Deterministic end-state hash for a cutscene: watching it fully and skipping
/// it must produce the same state (effects applied exactly once).
pub fn cutscene_end_state_hash(
    project: &Project,
    cutscene_id: &str,
    start_state: &BTreeMap<String, Value>,
    watched: bool,
) -> Result<String, (String, String)> {
    let mut session = CutscenePlayback::new(project, cutscene_id, start_state.clone())?;
    if watched {
        let mut safety = 0;
        while !session.finished && safety < 10_000 {
            session.advance(project, 0.1);
            safety += 1;
        }
    } else {
        session.skip(project)?;
    }
    Ok(session.state_hash())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CameraCollision {
    pub shot_id: String,
    pub time_secs: f64,
    pub node_id: String,
    pub clearance: f64,
}

fn mesh_aabb(shape: &MeshShape, scale: [f64; 3], pos: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let sx = scale[0].abs().max(1e-4);
    let sy = scale[1].abs().max(1e-4);
    let sz = scale[2].abs().max(1e-4);
    let half = match shape {
        MeshShape::Box { size } => [size[0] * sx * 0.5, size[1] * sy * 0.5, size[2] * sz * 0.5],
        MeshShape::Sphere { radius } => {
            let r = radius * sx.max(sy).max(sz);
            [r, r, r]
        }
        MeshShape::Cylinder { radius, height } => [radius * sx, height * sy * 0.5, radius * sz],
        MeshShape::Capsule { radius, height } => [radius * sx, height * sy * 0.5, radius * sz],
        MeshShape::Plane { size } => [size[0] * sx * 0.5, 0.05, size[2] * sz * 0.5],
        MeshShape::Ramp { size } => [size[0] * sx * 0.5, size[1] * sy * 0.5, size[2] * sz * 0.5],
        MeshShape::Cone { radius, height } => [radius * sx, height * sy * 0.5, radius * sz],
    };
    (
        [pos[0] - half[0], pos[1] - half[1], pos[2] - half[2]],
        [pos[0] + half[0], pos[1] + half[1], pos[2] + half[2]],
    )
}

fn distance_to_aabb(point: [f64; 3], min: [f64; 3], max: [f64; 3]) -> f64 {
    let mut sq = 0.0;
    for i in 0..3 {
        let d = if point[i] < min[i] {
            min[i] - point[i]
        } else if point[i] > max[i] {
            point[i] - max[i]
        } else {
            0.0
        };
        sq += d * d;
    }
    sq.sqrt()
}

/// Camera collision check against a level-geometry stub (mesh AABBs in the
/// scene, sampled along each shot including shot blending).
pub fn camera_path_collisions(project: &Project, c: &Cutscene) -> Vec<CameraCollision> {
    let Some(scene) = project.scenes.first() else {
        return Vec::new();
    };
    let mut out: Vec<CameraCollision> = Vec::new();
    let shots = sorted_shots(c);
    for shot in &shots {
        let radius = shot.collision_radius.max(0.0);
        let span = (shot.end_secs - shot.start_secs).max(0.0);
        let steps = ((span / 0.1).ceil() as usize).clamp(1, 600);
        let mut hit_nodes: BTreeSet<String> = BTreeSet::new();
        for step in 0..=steps {
            let t = shot.start_secs + span * (step as f64 / steps as f64);
            let Ok(pose) = sample_camera(scene, c, t, &project.cutscene.accessibility) else {
                continue;
            };
            for node in &scene.nodes {
                if node
                    .tags
                    .iter()
                    .any(|t| t == "cutscene_ignore" || t == "camera")
                {
                    continue;
                }
                let Some(Component::Mesh { shape }) = node
                    .components
                    .iter()
                    .find(|comp| matches!(comp, Component::Mesh { .. }))
                else {
                    continue;
                };
                let Some(pos) = node_world_position(scene, &node.id) else {
                    continue;
                };
                let (min, max) = mesh_aabb(shape, node.transform.scale, pos);
                let clear = distance_to_aabb(pose.position, min, max);
                if clear < radius && hit_nodes.insert(node.id.clone()) {
                    out.push(CameraCollision {
                        shot_id: shot.id.clone(),
                        time_secs: round6(t),
                        node_id: node.id.clone(),
                        clearance: round6(clear),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| {
        a.shot_id
            .cmp(&b.shot_id)
            .then_with(|| {
                a.time_secs
                    .partial_cmp(&b.time_secs)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.node_id.cmp(&b.node_id))
    });
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneTemplateRecipe {
    pub scene: Scene,
    pub state_ui: StateUiConfig,
    pub cutscene: CutsceneConfig,
    pub dialogue_tree: DialogueTree,
    pub audio: crate::audio::AudioConfig,
}

fn c_mesh_box(w: f64, h: f64, d: f64) -> Component {
    Component::Mesh {
        shape: MeshShape::Box { size: [w, h, d] },
    }
}
fn c_mat(color: &str, roughness: f64, metalness: f64) -> Component {
    Component::Material {
        color: color.into(),
        roughness,
        metalness,
        emissive: "#000000".into(),
        emissive_strength: 0.0,
        texture_asset_id: None,
        transparency: 0.0,
        uv_scale: 1.0,
    }
}
fn c_glow(color: &str, emissive: &str, strength: f64) -> Component {
    Component::Material {
        color: color.into(),
        roughness: 0.35,
        metalness: 0.1,
        emissive: emissive.into(),
        emissive_strength: strength,
        texture_asset_id: None,
        transparency: 0.0,
        uv_scale: 1.0,
    }
}
fn c_collider(size: [f64; 3], trigger: bool, layer: &str) -> Component {
    Component::Collider {
        shape: "box".into(),
        size,
        radius: 0.5,
        height: 2.0,
        trigger,
        layer: layer.into(),
    }
}
fn c_rigid(body_type: &str, mass: f64) -> Component {
    Component::RigidBody {
        body_type: body_type.into(),
        mass,
        friction: 0.6,
        gravity_scale: 1.0,
        moving: None,
    }
}
fn c_camera(fov: f64) -> Component {
    Component::Camera {
        fov,
        active: true,
        distance: 5.5,
        height: 2.2,
        collision: true,
        smoothing: 8.0,
    }
}
fn c_light(light_type: &str, color: [f64; 3], intensity: f64, range: f64) -> Component {
    Component::Light {
        light_type: light_type.into(),
        color,
        intensity,
        range,
        shadows: true,
        direction: [-50.0, -35.0, 0.0],
    }
}

pub fn build_cutscene_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    seed: u64,
) -> CutsceneTemplateRecipe {
    let variant = if variant.is_empty() { "intro" } else { variant };
    let sid =
        |name: &str| crate::templates::stable_id(&format!("{project_id}:cutscene-{variant}"), name);
    let n_ground = sid("ground");
    let n_pillar_l = sid("pillar-left");
    let n_pillar_r = sid("pillar-right");
    let n_lintel = sid("lintel");
    let n_beacon = sid("beacon");
    let n_hero = sid("hero");
    let n_guide = sid("guide");
    let n_camera = sid("camera");
    let n_sun = sid("sun");
    let n_lamp = sid("lamp");
    let n_wall_l = sid("wall-left");
    let n_wall_r = sid("wall-right");
    let mut nodes = Vec::new();
    nodes.push(Node {
        id: n_ground.clone(),
        parent_id: None,
        name: "Courtyard ground".into(),
        transform: Transform::at(0.0, -0.25, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            c_mesh_box(28.0, 0.5, 20.0),
            c_mat("#3d4a55", 0.9, 0.0),
            c_collider([28.0, 0.5, 20.0], false, "World"),
            c_rigid("static", 1.0),
        ],
        visible: true,
        locked: false,
        tags: vec!["ground".into(), "cutscene_ground".into()],
    });
    for (id, x, name) in [
        (&n_pillar_l, -2.8, "Left pillar"),
        (&n_pillar_r, 2.8, "Right pillar"),
    ] {
        nodes.push(Node {
            id: id.clone(),
            parent_id: None,
            name: name.into(),
            transform: Transform::at(x, 2.5, -6.0),
            kind: NodeKind::Prop,
            components: vec![
                c_mesh_box(1.2, 5.0, 1.2),
                c_mat("#c9b79c", 0.75, 0.0),
                c_collider([1.2, 5.0, 1.2], false, "World"),
                c_rigid("static", 1.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["gate".into(), "cutscene_geometry".into()],
        });
    }
    nodes.push(Node {
        id: n_lintel.clone(),
        parent_id: None,
        name: "Gate lintel".into(),
        transform: Transform::at(0.0, 5.3, -6.0),
        kind: NodeKind::Prop,
        components: vec![
            c_mesh_box(6.8, 0.8, 1.4),
            c_mat("#b9a888", 0.75, 0.0),
            c_collider([6.8, 0.8, 1.4], false, "World"),
            c_rigid("static", 1.0),
        ],
        visible: true,
        locked: false,
        tags: vec!["gate".into(), "cutscene_geometry".into()],
    });
    nodes.push(Node {
        id: n_wall_l.clone(),
        parent_id: None,
        name: "Left wall".into(),
        transform: Transform::at(-11.0, 1.5, 0.0),
        kind: NodeKind::Prop,
        components: vec![
            c_mesh_box(0.8, 3.0, 16.0),
            c_mat("#55606b", 0.85, 0.0),
            c_collider([0.8, 3.0, 16.0], false, "World"),
            c_rigid("static", 1.0),
        ],
        visible: true,
        locked: false,
        tags: vec!["wall".into(), "cutscene_geometry".into()],
    });
    nodes.push(Node {
        id: n_wall_r.clone(),
        parent_id: None,
        name: "Right wall".into(),
        transform: Transform::at(11.0, 1.5, 0.0),
        kind: NodeKind::Prop,
        components: vec![
            c_mesh_box(0.8, 3.0, 16.0),
            c_mat("#55606b", 0.85, 0.0),
            c_collider([0.8, 3.0, 16.0], false, "World"),
            c_rigid("static", 1.0),
        ],
        visible: true,
        locked: false,
        tags: vec!["wall".into(), "cutscene_geometry".into()],
    });
    nodes.push(Node {
        id: n_beacon.clone(),
        parent_id: None,
        name: "Beacon lamp".into(),
        transform: Transform::at(0.0, 2.0, -3.0),
        kind: NodeKind::Prop,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 0.55 },
            },
            c_glow("#ffd166", "#ffb703", 1.2),
        ],
        visible: true,
        locked: false,
        tags: vec!["cutscene_focus".into(), "landmark".into()],
    });
    nodes.push(Node {
        id: n_hero.clone(),
        parent_id: None,
        name: "Hero".into(),
        transform: Transform::at(0.0, 1.0, 2.0),
        kind: NodeKind::Character,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.35,
                    height: 1.8,
                },
            },
            c_mat("#4dd4c6", 0.6, 0.1),
        ],
        visible: true,
        locked: false,
        tags: vec!["hero".into(), "actor".into()],
    });
    nodes.push(Node {
        id: n_guide.clone(),
        parent_id: None,
        name: "Guide".into(),
        transform: Transform::at(3.2, 1.0, -1.5),
        kind: NodeKind::Character,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Capsule {
                    radius: 0.35,
                    height: 1.8,
                },
            },
            c_mat("#e07a5f", 0.65, 0.05),
        ],
        visible: true,
        locked: false,
        tags: vec!["guide".into(), "actor".into()],
    });
    nodes.push(Node {
        id: n_camera.clone(),
        parent_id: None,
        name: "Cutscene camera".into(),
        transform: Transform::at(0.0, 2.6, 10.0),
        kind: NodeKind::Camera,
        components: vec![c_camera(55.0)],
        visible: true,
        locked: false,
        tags: vec!["camera".into(), "cutscene_camera".into()],
    });
    nodes.push(Node {
        id: n_sun.clone(),
        parent_id: None,
        name: "Sun".into(),
        transform: Transform::at(0.0, 8.0, 0.0),
        kind: NodeKind::Light,
        components: vec![c_light("directional", [1.0, 0.92, 0.78], 1.15, 100.0)],
        visible: true,
        locked: false,
        tags: vec!["sun".into()],
    });
    nodes.push(Node {
        id: n_lamp.clone(),
        parent_id: None,
        name: "Warm omni".into(),
        transform: Transform::at(0.0, 4.0, -2.0),
        kind: NodeKind::Light,
        components: vec![c_light("omni", [1.0, 0.78, 0.45], 1.3, 14.0)],
        visible: true,
        locked: false,
        tags: vec!["light".into()],
    });
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "حیاط سینمایی".into(),
        name_en: "Cinematic courtyard".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment::default(),
        spawn_points: Vec::new(),
        terrain: None,
    };

    let tree_id = sid("dialogue-tree");
    let line1_id = sid("line-intro-1");
    let line2_id = sid("line-intro-2");
    let dialogue_tree = DialogueTree {
        id: tree_id.clone(),
        name_fa: "گفت‌وگوی آغاز".into(),
        name_en: "Opening dialogue".into(),
        npc_node_id: n_guide.clone(),
        start_line_id: line1_id.clone(),
        lines: vec![
            DialogueLine {
                id: line1_id.clone(),
                speaker_fa: "راوی".into(),
                speaker_en: "Narrator".into(),
                text_fa: "دروازهٔ نور جلوت باز شد؛ این اولین قدم توئه.".into(),
                text_en: "The gate of light opens ahead; this is your first step.".into(),
                portrait_asset_id: None,
                voice_asset_id: None,
                voice_stub: true,
                text_speed: None,
                camera_move: None,
                timeline_cue: Some("cutscene:dialogue_start".into()),
                conditions: Vec::new(),
                effects: Vec::new(),
                next_line_id: Some(line2_id.clone()),
                choices: Vec::new(),
                ending: false,
            },
            DialogueLine {
                id: line2_id.clone(),
                speaker_fa: "راهنما".into(),
                speaker_en: "Guide".into(),
                text_fa: "هر چی دیدی یادت باشه؛ وقتی رسیدی، جایزه‌ت منتظره.".into(),
                text_en: "Remember what you saw; your reward waits when you arrive.".into(),
                portrait_asset_id: None,
                voice_asset_id: None,
                voice_stub: true,
                text_speed: None,
                camera_move: None,
                timeline_cue: Some("cutscene:dialogue_end".into()),
                conditions: Vec::new(),
                effects: Vec::new(),
                next_line_id: None,
                choices: Vec::new(),
                ending: true,
            },
        ],
        repeatable: false,
    };

    let shot1 = sid("shot-dolly");
    let shot2 = sid("shot-orbit");
    let shot3 = sid("shot-crane");
    let cutscene_id = sid("intro-cutscene");
    let shots = vec![
        CameraShot {
            id: shot1.clone(),
            name_fa: "ورود آروم".into(),
            name_en: "Slow dolly in".into(),
            preset: "dolly".into(),
            start_secs: 0.0,
            end_secs: 4.0,
            from: [0.0, 1.6, 10.0],
            to: [0.0, 1.8, 4.5],
            look_at: LookAtTarget {
                kind: "point".into(),
                node_id: None,
                point: [0.0, 2.2, -4.0],
            },
            fov: 55.0,
            easing: "easeInOut".into(),
            blend_secs: 0.0,
            collision_radius: CUTSCENE_COLLISION_RADIUS,
        },
        CameraShot {
            id: shot2.clone(),
            name_fa: "چرخش دور فانوس".into(),
            name_en: "Orbit around beacon".into(),
            preset: "orbit".into(),
            start_secs: 4.0,
            end_secs: 8.0,
            from: [4.5, 2.6, -1.0],
            to: [-4.5, 2.6, -1.0],
            look_at: LookAtTarget {
                kind: "point".into(),
                node_id: None,
                point: [0.0, 2.0, -3.0],
            },
            fov: 50.0,
            easing: "easeInOut".into(),
            blend_secs: 0.6,
            collision_radius: CUTSCENE_COLLISION_RADIUS,
        },
        CameraShot {
            id: shot3.clone(),
            name_fa: "جرثقیل رو به بالا".into(),
            name_en: "Crane up reveal".into(),
            preset: "crane".into(),
            start_secs: 8.0,
            end_secs: 12.0,
            from: [-3.0, 1.5, -2.0],
            to: [-6.0, 7.0, 2.0],
            look_at: LookAtTarget {
                kind: "node".into(),
                node_id: Some(n_beacon.clone()),
                point: [0.0, 2.0, -3.0],
            },
            fov: 60.0,
            easing: "easeInOut".into(),
            blend_secs: 0.5,
            collision_radius: CUTSCENE_COLLISION_RADIUS,
        },
    ];
    let kf = |id: &str, t: f64, dur: f64, value: Value, easing: &str| Keyframe {
        id: sid(id),
        time_secs: t,
        duration_secs: dur,
        value,
        easing: easing.into(),
    };
    let tracks = vec![
        TimelineTrack {
            id: sid("track-camera"),
            kind: "camera".into(),
            target_id: n_camera.clone(),
            channel: "shot".into(),
            muted: false,
            keyframes: vec![
                kf("kf-cam-1", 0.0, 0.0, json!(shot1), "step"),
                kf("kf-cam-2", 4.0, 0.0, json!(shot2), "step"),
                kf("kf-cam-3", 8.0, 0.0, json!(shot3), "step"),
            ],
        },
        TimelineTrack {
            id: sid("track-hero-move"),
            kind: "transform".into(),
            target_id: n_hero.clone(),
            channel: "position".into(),
            muted: false,
            keyframes: vec![
                kf("kf-hero-1", 0.0, 0.0, json!([0.0, 1.0, 2.0]), "easeInOut"),
                kf("kf-hero-2", 6.0, 0.0, json!([0.0, 1.0, 0.4]), "easeInOut"),
                kf("kf-hero-3", 12.0, 0.0, json!([0.0, 1.0, -1.2]), "easeInOut"),
            ],
        },
        TimelineTrack {
            id: sid("track-guide-move"),
            kind: "transform".into(),
            target_id: n_guide.clone(),
            channel: "position".into(),
            muted: false,
            keyframes: vec![
                kf("kf-guide-1", 0.0, 0.0, json!([3.2, 1.0, -1.5]), "easeInOut"),
                kf("kf-guide-2", 8.0, 0.0, json!([1.8, 1.0, -2.2]), "easeInOut"),
                kf(
                    "kf-guide-3",
                    12.0,
                    0.0,
                    json!([1.8, 1.0, -2.2]),
                    "easeInOut",
                ),
            ],
        },
        TimelineTrack {
            id: sid("track-hero-anim"),
            kind: "animation".into(),
            target_id: n_hero.clone(),
            channel: "clip".into(),
            muted: false,
            keyframes: vec![
                kf("kf-anim-1", 0.0, 4.0, json!("idle"), "step"),
                kf("kf-anim-2", 4.0, 4.0, json!("walk"), "step"),
                kf("kf-anim-3", 8.0, 4.0, json!("run"), "step"),
            ],
        },
        TimelineTrack {
            id: sid("track-dialogue"),
            kind: "dialogue".into(),
            target_id: n_guide.clone(),
            channel: "line".into(),
            muted: false,
            keyframes: vec![
                kf(
                    "kf-dlg-1",
                    1.0,
                    3.2,
                    json!({"dialogueId": tree_id, "lineId": line1_id}),
                    "step",
                ),
                kf(
                    "kf-dlg-2",
                    4.6,
                    3.2,
                    json!({"dialogueId": tree_id, "lineId": line2_id}),
                    "step",
                ),
            ],
        },
        TimelineTrack {
            id: sid("track-audio"),
            kind: "audio".into(),
            target_id: String::new(),
            channel: "clip".into(),
            muted: false,
            keyframes: vec![
                kf("kf-aud-1", 0.0, 3.5, json!("ambient_wind"), "step"),
                kf("kf-aud-2", 4.0, 4.0, json!("music_explore"), "step"),
                kf("kf-aud-3", 8.0, 3.5, json!("music_win"), "step"),
            ],
        },
        TimelineTrack {
            id: sid("track-events"),
            kind: "event".into(),
            target_id: String::new(),
            channel: "event".into(),
            muted: false,
            keyframes: vec![
                kf("kf-evt-1", 0.0, 0.0, json!("handoff_in"), "step"),
                kf("kf-evt-2", 0.0, 0.0, json!("letterbox_on"), "step"),
                kf("kf-evt-3", 4.0, 0.0, json!("music_cue"), "step"),
                kf("kf-evt-4", 11.5, 0.5, json!("handoff_out"), "step"),
                kf("kf-evt-5", 11.5, 0.5, json!("letterbox_off"), "step"),
            ],
        },
    ];
    let cutscene = Cutscene {
        id: cutscene_id.clone(),
        name_fa: "معرفی حیاط".into(),
        name_en: "Courtyard intro".into(),
        skippable: true,
        looped: false,
        letterbox_override: None,
        handoff_in: HandoffConfig::default(),
        handoff_out: default_handoff_out(),
        shots,
        tracks,
        effects: vec![StoryEffect {
            kind: "setVar".into(),
            target: "intro_seen".into(),
            value: json!(true),
        }],
        triggers: vec![
            CutsceneTrigger {
                id: sid("trigger-card"),
                cutscene_id: cutscene_id.clone(),
                kind: "card".into(),
                ref_id: "start_cutscene".into(),
            },
            CutsceneTrigger {
                id: sid("trigger-sentence"),
                cutscene_id: cutscene_id.clone(),
                kind: "sentence".into(),
                ref_id: "cutscene_intro".into(),
            },
        ],
    };
    let cutscene_cfg = CutsceneConfig {
        template_id: CUTSCENE_TEMPLATE_ID.into(),
        template_version: CUTSCENE_TEMPLATE_VERSION,
        variant: variant.into(),
        cutscenes: vec![cutscene],
        accessibility: CutsceneAccessibility::default(),
        timeline_semantics: default_linear(),
    };
    let mut state_ui = StateUiConfig::default();
    state_ui.variables.push(VariableDef {
        id: sid("var-intro-seen"),
        name: "intro_seen".into(),
        kind: "bool".into(),
        default: json!(false),
        scope: "global".into(),
        entity_id: None,
        saveable: true,
        watched: false,
    });
    let mut audio =
        crate::audio::build_audio_template(scene_id, project_id, "showcase", seed).audio;
    for e in &mut audio.emitters {
        e.node_id = None;
    }
    for z in &mut audio.reverb_zones {
        z.node_id = None;
    }
    CutsceneTemplateRecipe {
        scene,
        state_ui,
        cutscene: cutscene_cfg,
        dialogue_tree,
        audio,
    }
}

pub fn validate_cutscene(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let cfg = &project.cutscene;
    if cfg.is_default() {
        return out;
    }
    let issue = |code: &str, severity: IssueSeverity, path: String, fa: String, en: String| {
        ValidationIssue {
            severity,
            code: code.into(),
            node_id: None,
            path,
            message_fa: fa,
            message_en: en,
        }
    };
    let nodes: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let var_names: BTreeSet<&str> = project
        .state_ui
        .variables
        .iter()
        .map(|v| v.name.as_str())
        .collect();
    let item_ids: BTreeSet<&str> = project
        .adventure
        .items
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    let quest_ids: BTreeSet<&str> = project
        .adventure
        .quests
        .iter()
        .map(|q| q.id.as_str())
        .collect();
    let clip_ids: BTreeSet<&str> = project.audio.clips.iter().map(|c| c.id.as_str()).collect();
    if cfg.template_version > 99 {
        out.push(issue(
            "CUTSCENE_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "cutscene.templateVersion".into(),
            "نسخهٔ قالب صحنهٔ سینمایی نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Cutscene template version cannot exceed 99.".into(),
        ));
    }
    let a = &cfg.accessibility;
    if !(0.5..=2.5).contains(&a.subtitle_size)
        || !(0.0..=0.3).contains(&a.letterbox_ratio)
        || !(10.0..=360.0).contains(&a.motion_sickness.max_turn_deg_per_sec)
    {
        out.push(issue(
            "CUTSCENE_ACCESSIBILITY",
            IssueSeverity::Error,
            "cutscene.accessibility".into(),
            "اندازهٔ زیرنویس، نسبت نوار سیاه یا سرعت چرخش دوربین در حالت کاهش سرگیجه نامعتبره."
                .into(),
            "Subtitle size, letterbox ratio or motion-sickness turn speed is out of range.".into(),
        ));
    }
    let mut cs_ids = BTreeSet::new();
    for (ci, c) in cfg.cutscenes.iter().enumerate() {
        let base = format!("cutscene.cutscenes[{ci}]");
        if c.id.trim().is_empty() || !cs_ids.insert(c.id.as_str()) {
            out.push(issue(
                "CUTSCENE_ID",
                IssueSeverity::Error,
                format!("{base}.id"),
                "شناسهٔ صحنهٔ سینمایی خالی یا تکراریه.".into(),
                "Cutscene id is empty or duplicated.".into(),
            ));
        }
        if c.name_fa.trim().is_empty() || c.name_en.trim().is_empty() {
            out.push(issue(
                "CUTSCENE_NAME",
                IssueSeverity::Error,
                format!("{base}.name"),
                "هر صحنهٔ سینمایی باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Every cutscene needs Persian and English names.".into(),
            ));
        }
        if !c.handoff_in.fade_secs.is_finite()
            || !(0.0..=5.0).contains(&c.handoff_in.fade_secs)
            || !c.handoff_out.fade_secs.is_finite()
            || !(0.0..=5.0).contains(&c.handoff_out.fade_secs)
        {
            out.push(issue(
                "CUTSCENE_HANDOFF",
                IssueSeverity::Error,
                format!("{base}.handoff"),
                "زمان محو ورود/خروج صحنهٔ سینمایی باید بین ۰ تا ۵ ثانیه باشه.".into(),
                "Cutscene handoff fade time must be between 0 and 5 seconds.".into(),
            ));
        }
        let mut shot_ids = BTreeSet::new();
        let mut sorted_shots: Vec<&CameraShot> = c.shots.iter().collect();
        sorted_shots.sort_by(|x, y| {
            x.start_secs
                .partial_cmp(&y.start_secs)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut prev_end = -1.0_f64;
        for (si, s) in c.shots.iter().enumerate() {
            let sp = format!("{base}.shots[{si}]");
            let bad = s.id.trim().is_empty()
                || !shot_ids.insert(s.id.as_str())
                || !SHOT_PRESETS.contains(&s.preset.as_str())
                || !s.start_secs.is_finite()
                || !s.end_secs.is_finite()
                || s.start_secs < 0.0
                || s.end_secs <= s.start_secs
                || !s.fov.is_finite()
                || !(20.0..=110.0).contains(&s.fov)
                || !s.blend_secs.is_finite()
                || !(0.0..=5.0).contains(&s.blend_secs)
                || !s.collision_radius.is_finite()
                || !(0.0..=2.0).contains(&s.collision_radius)
                || !CUTSCENE_EASINGS.contains(&s.easing.as_str())
                || !s.from.iter().all(|v: &f64| v.is_finite())
                || !s.to.iter().all(|v: &f64| v.is_finite());
            if bad {
                out.push(issue(
                    "CUTSCENE_SHOT",
                    IssueSeverity::Error,
                    sp.clone(),
                    format!(
                        "نمای «{}» پریست، زمان، FOV، محو یا مسیر نامعتبر داره.",
                        s.id
                    ),
                    format!(
                        "Shot \"{}\" has an invalid preset, timing, FOV, blend or path.",
                        s.id
                    ),
                ));
            }
            if s.look_at.kind == "node" {
                let ok = s
                    .look_at
                    .node_id
                    .as_deref()
                    .map(|id| nodes.contains(id))
                    .unwrap_or(false);
                if !ok {
                    out.push(issue(
                        "CUTSCENE_ACTOR",
                        IssueSeverity::Error,
                        format!("{sp}.lookAt"),
                        format!("هدف نگاه نمای «{}» به گرهٔ ناموجود اشاره می‌کنه.", s.id),
                        format!(
                            "Look-at target of shot \"{}\" points to a missing node.",
                            s.id
                        ),
                    ));
                }
            } else if s.look_at.kind != "point" {
                out.push(issue(
                    "CUTSCENE_SHOT",
                    IssueSeverity::Error,
                    format!("{sp}.lookAt.kind"),
                    "نوع هدف نگاه باید node یا point باشه.".into(),
                    "Look-at kind must be node or point.".into(),
                ));
            }
            if s.start_secs < prev_end - 1e-6 {
                out.push(issue(
                    "CUTSCENE_SHOT_OVERLAP",
                    IssueSeverity::Error,
                    sp.clone(),
                    format!("نمای «{}» با نمای قبلی هم‌پوشانی داره.", s.id),
                    format!("Shot \"{}\" overlaps the previous shot.", s.id),
                ));
            }
            prev_end = prev_end.max(s.end_secs);
        }
        let _ = sorted_shots;
        if c.shots.is_empty() {
            out.push(issue(
                "CUTSCENE_SHOT",
                IssueSeverity::Warning,
                format!("{base}.shots"),
                "این صحنهٔ سینمایی هیچ نمایی نداره و دوربین ثابت می‌مونه.".into(),
                "This cutscene has no shots and the camera stays fixed.".into(),
            ));
        }
        let mut track_ids = BTreeSet::new();
        let mut keyframe_ids = BTreeSet::new();
        for (ti, t) in c.tracks.iter().enumerate() {
            let tp = format!("{base}.tracks[{ti}]");
            if t.id.trim().is_empty() || !track_ids.insert(t.id.as_str()) {
                out.push(issue(
                    "CUTSCENE_TRACK",
                    IssueSeverity::Error,
                    format!("{tp}.id"),
                    "شناسهٔ ترک تایم‌لاین خالی یا تکراریه.".into(),
                    "Timeline track id is empty or duplicated.".into(),
                ));
            }
            if !TRACK_KINDS.contains(&t.kind.as_str()) {
                out.push(issue(
                    "CUTSCENE_TRACK",
                    IssueSeverity::Error,
                    format!("{tp}.kind"),
                    format!("نوع ترک «{}» شناخته نشد.", t.kind),
                    format!("Track kind \"{}\" is not recognised.", t.kind),
                ));
                continue;
            }
            if matches!(t.kind.as_str(), "transform" | "animation")
                && !nodes.contains(t.target_id.as_str())
            {
                out.push(issue(
                    "CUTSCENE_ACTOR",
                    IssueSeverity::Error,
                    format!("{tp}.targetId"),
                    format!(
                        "ترک «{}» به بازیگر یا جسم ناموجود «{}» اشاره می‌کنه.",
                        t.id, t.target_id
                    ),
                    format!(
                        "Track \"{}\" targets missing actor/node \"{}\".",
                        t.id, t.target_id
                    ),
                ));
            }
            if t.kind == "transform"
                && !t.channel.is_empty()
                && !["position", "rotation", "scale"].contains(&t.channel.as_str())
            {
                out.push(issue(
                    "CUTSCENE_TRACK",
                    IssueSeverity::Error,
                    format!("{tp}.channel"),
                    format!(
                        "کانال ترک تبدیل «{}» باید position، rotation یا scale باشه.",
                        t.channel
                    ),
                    format!(
                        "Transform track channel \"{}\" must be position, rotation or scale.",
                        t.channel
                    ),
                ));
            }
            for (ki, k) in t.keyframes.iter().enumerate() {
                let kp = format!("{tp}.keyframes[{ki}]");
                if k.id.trim().is_empty() || !keyframe_ids.insert(k.id.as_str()) {
                    out.push(issue(
                        "CUTSCENE_KEYFRAME",
                        IssueSeverity::Error,
                        format!("{kp}.id"),
                        "شناسهٔ کی‌فریم خالی یا تکراریه.".into(),
                        "Keyframe id is empty or duplicated.".into(),
                    ));
                }
                if !k.time_secs.is_finite()
                    || k.time_secs < 0.0
                    || !k.duration_secs.is_finite()
                    || k.duration_secs < 0.0
                {
                    out.push(issue(
                        "CUTSCENE_KEYFRAME",
                        IssueSeverity::Error,
                        format!("{kp}.timeSecs"),
                        format!("زمان یا مدت کی‌فریم «{}» نامعتبره.", k.id),
                        format!("Keyframe \"{}\" has an invalid time or duration.", k.id),
                    ));
                }
                if !CUTSCENE_EASINGS.contains(&k.easing.as_str()) {
                    out.push(issue(
                        "CUTSCENE_EASING",
                        IssueSeverity::Error,
                        format!("{kp}.easing"),
                        format!(
                            "منحنی حرکت «{}» برای کی‌فریم «{}» شناخته نشد.",
                            k.easing, k.id
                        ),
                        format!(
                            "Easing \"{}\" on keyframe \"{}\" is not recognised.",
                            k.easing, k.id
                        ),
                    ));
                }
                match t.kind.as_str() {
                    "transform" => {
                        if value_vec3(&k.value).is_none() {
                            out.push(issue(
                                "CUTSCENE_KEYFRAME",
                                IssueSeverity::Error,
                                format!("{kp}.value"),
                                format!("مقدار کی‌فریم تبدیل «{}» باید سه عدد باشه.", k.id),
                                format!(
                                    "Transform keyframe \"{}\" value must be three numbers.",
                                    k.id
                                ),
                            ));
                        }
                    }
                    "animation" => {
                        let ok = value_string(&k.value)
                            .map(|id| {
                                project.anim.clip(&id).is_some()
                                    || crate::anim::builtin_clip(&id).is_some()
                            })
                            .unwrap_or(false);
                        if !ok {
                            out.push(issue(
                                "CUTSCENE_CLIP",
                                IssueSeverity::Error,
                                format!("{kp}.value"),
                                format!("کلیپ انیمیشن «{}» برای ترک «{}» پیدا نشد.", k.value, t.id),
                                format!("Animation clip for track \"{}\" was not found.", t.id),
                            ));
                        }
                    }
                    "audio" => {
                        let ok = value_string(&k.value)
                            .map(|id| clip_ids.contains(id.as_str()))
                            .unwrap_or(false);
                        if !ok {
                            out.push(issue(
                                "CUTSCENE_CLIP",
                                IssueSeverity::Error,
                                format!("{kp}.value"),
                                format!("کلیپ صوتی «{}» برای ترک «{}» پیدا نشد.", k.value, t.id),
                                format!("Audio clip for track \"{}\" was not found.", t.id),
                            ));
                        }
                    }
                    "dialogue" => {
                        let resolved = keyframe_dialogue_ref(k).and_then(|(did, lid)| {
                            project
                                .adventure
                                .dialogues
                                .iter()
                                .find(|d| d.id == did)
                                .and_then(|d| d.lines.iter().find(|l| l.id == lid))
                        });
                        match resolved {
                            None => out.push(issue(
                                "CUTSCENE_DIALOGUE",
                                IssueSeverity::Error,
                                format!("{kp}.value"),
                                format!("گفت‌وگوی ارجاع‌شده در کی‌فریم «{}» پیدا نشد.", k.id),
                                format!(
                                    "Dialogue line referenced by keyframe \"{}\" was not found.",
                                    k.id
                                ),
                            )),
                            Some(line) => {
                                if line.text_fa.trim().is_empty() || line.text_en.trim().is_empty()
                                {
                                    out.push(issue(
                                        "CUTSCENE_DIALOGUE",
                                        IssueSeverity::Warning,
                                        format!("{kp}.value"),
                                        format!(
                                            "خط گفت‌وگوی «{}» زیرنویس فارسی یا انگلیسی کامل نداره.",
                                            line.id
                                        ),
                                        format!(
                                            "Dialogue line \"{}\" is missing a fa or en subtitle.",
                                            line.id
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                    "event" => {
                        let ok = value_string(&k.value)
                            .map(|v| CUTSCENE_EVENTS.contains(&v.as_str()))
                            .unwrap_or(false);
                        if !ok {
                            out.push(issue(
                                "CUTSCENE_TRACK",
                                IssueSeverity::Error,
                                format!("{kp}.value"),
                                format!("رخداد «{}» در ترک رویداد شناخته نشد.", k.value),
                                format!(
                                    "Event \"{}\" on the event track is not recognised.",
                                    k.value
                                ),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        for (ei, e) in c.effects.iter().enumerate() {
            let ep = format!("{base}.effects[{ei}]");
            let target_ok = match e.kind.as_str() {
                "setVar" | "addVar" | "addReputation" => var_names.contains(e.target.as_str()),
                "giveItem" | "takeItem" => item_ids.contains(e.target.as_str()),
                "startQuest" | "setQuestStage" | "advanceQuest" => {
                    quest_ids.contains(e.target.as_str())
                }
                "cameraMove" => {
                    !e.target.trim().is_empty() || !e.value.as_str().unwrap_or("").trim().is_empty()
                }
                _ => false,
            };
            if !EFFECT_KINDS.contains(&e.kind.as_str()) || !target_ok {
                out.push(issue(
                    "CUTSCENE_EFFECT",
                    IssueSeverity::Error,
                    ep,
                    format!(
                        "اثر پایان صحنهٔ سینمایی «{}» به هدف «{}» نامعتبر اشاره می‌کنه.",
                        e.kind, e.target
                    ),
                    format!(
                        "Cutscene end effect \"{}\" targets \"{}\" which is not a known variable, item or quest.",
                        e.kind, e.target
                    ),
                ));
            }
        }
        for (tri, tr) in c.triggers.iter().enumerate() {
            let tp = format!("{base}.triggers[{tri}]");
            let ref_ok = match tr.kind.as_str() {
                "card" => crate::cards::card_def(&tr.ref_id).is_some(),
                "sentence" => crate::sentences::sentence_template(&tr.ref_id).is_some(),
                _ => false,
            };
            if !TRIGGER_KINDS.contains(&tr.kind.as_str())
                || !ref_ok
                || tr.cutscene_id.trim().is_empty()
            {
                out.push(issue(
                    "CUTSCENE_TRIGGER",
                    IssueSeverity::Error,
                    tp,
                    format!(
                        "محرک صحنهٔ سینمایی «{}» نوع یا ارجاع «{}» نامعتبر داره.",
                        tr.id, tr.ref_id
                    ),
                    format!(
                        "Cutscene trigger \"{}\" has an invalid kind or reference \"{}\".",
                        tr.id, tr.ref_id
                    ),
                ));
            }
        }
        for col in camera_path_collisions(project, c) {
            out.push(issue(
                "CUTSCENE_CAMERA_COLLISION",
                IssueSeverity::Error,
                format!("{base}.shots[{}]", col.shot_id),
                format!(
                    "مسیر دوربین نمای «{}» در ثانیهٔ {} با جسم «{}» برخورد می‌کنه (فاصله {} متر).",
                    col.shot_id, col.time_secs, col.node_id, col.clearance
                ),
                format!(
                    "Camera path of shot \"{}\" clips geometry \"{}\" at {:.2}s (clearance {:.2} m).",
                    col.shot_id, col.node_id, col.time_secs, col.clearance
                ),
            ));
        }
    }
    for (tri, tr) in cfg.cutscenes.iter().enumerate() {
        for (i, trigger) in tr.triggers.iter().enumerate() {
            if !cs_ids.contains(trigger.cutscene_id.as_str()) {
                out.push(issue(
                    "CUTSCENE_TRIGGER",
                    IssueSeverity::Error,
                    format!("cutscene.cutscenes[{tri}].triggers[{i}].cutsceneId"),
                    format!(
                        "محرک به صحنهٔ سینمایی ناموجود «{}» وصل شده.",
                        trigger.cutscene_id
                    ),
                    format!(
                        "Trigger points to missing cutscene \"{}\".",
                        trigger.cutscene_id
                    ),
                ));
            }
        }
    }
    let stats = cutscene_stats(project);
    for over in &stats.over {
        out.push(issue(
            "CUTSCENE_BUDGET",
            IssueSeverity::Warning,
            "cutscene".into(),
            format!("بودجهٔ صحنهٔ سینمایی در حالت سبک رد شد: {over}"),
            format!("Cutscene exceeds the weak-preset budget: {over}"),
        ));
    }
    out
}

pub fn validate_effect_targets_for_test(project: &Project, c: &Cutscene) -> bool {
    !validate_cutscene(project)
        .into_iter()
        .any(|i| i.code == "CUTSCENE_EFFECT" && i.path.contains(&c.id))
}

pub fn cutscene_validation_report(project: &Project) -> Value {
    let cfg = &project.cutscene;
    let issues: Vec<ValidationIssue> = validate_cutscene(project);
    let cutscenes: Vec<Value> = cfg
        .cutscenes
        .iter()
        .map(|c| {
            let dur = cutscene_duration(c);
            let watch = cutscene_end_state_hash(project, &c.id, &BTreeMap::new(), true);
            let skip = cutscene_end_state_hash(project, &c.id, &BTreeMap::new(), false);
            json!({
                "id": c.id,
                "durationSecs": dur,
                "shots": shot_sequence(c),
                "effects": c.effects,
                "preload": cutscene_preload_list(project, c),
                "skipHashEqual": watch == skip,
                "watchHash": watch.as_ref().ok(),
                "skipHash": skip.as_ref().ok(),
                "collisions": camera_path_collisions(project, c),
            })
        })
        .collect();
    let valid = !issues.iter().any(|i| i.severity == IssueSeverity::Error);
    json!({
        "valid": valid,
        "issues": issues,
        "cutscenes": cutscenes,
        "stats": cutscene_stats(project),
        "messageFa": if valid {
            "صحنه‌های سینمایی سالم‌اند؛ بازیگرها، کلیپ‌ها، گفت‌وگوها و مسیر دوربین بررسی شدند."
        } else {
            "صحنهٔ سینمایی ایراد داره؛ پیام‌های کنار هر مورد رو ببین و درستش کن."
        },
        "messageEn": if valid {
            "Cutscenes are valid; actors, clips, dialogues and camera paths were checked."
        } else {
            "A cutscene has problems; check the fa/en messages next to each issue."
        },
    })
}

pub fn cutscene_library() -> Value {
    json!({
        "templateId": CUTSCENE_TEMPLATE_ID,
        "templateVersion": CUTSCENE_TEMPLATE_VERSION,
        "variants": [{
            "id": "intro",
            "nameFa": "معرفی حیاط",
            "nameEn": "Courtyard intro",
            "summaryFa": "حیاط سینمایی با سه نما (ورود آروم، چرخش دور فانوس، جرثقیل بالا)، گفت‌وگوی دوزبانه، سه کلیپ صدا، رخدادهای تحویل و نوار سیاه.",
            "summaryEn": "Cinematic courtyard with three shots (slow dolly, orbit around the beacon, crane up), bilingual dialogue, three audio cues, handoff events and letterbox."
        }],
        "trackKinds": TRACK_KINDS,
        "easings": CUTSCENE_EASINGS,
        "shotPresets": SHOT_PRESETS,
        "events": CUTSCENE_EVENTS,
        "triggerKinds": TRIGGER_KINDS,
        "triggerCard": "start_cutscene",
        "triggerSentence": "cutscene_intro",
        "accessibility": CutsceneAccessibility::default(),
        "parity": {
            "positionToleranceMeters": PARITY_TOLERANCE_METERS,
            "fovToleranceDeg": PARITY_TOLERANCE_FOV_DEG
        },
        "skipRules": {
            "effectsAppliedExactlyOnce": true,
            "skippableByDefault": true,
            "watchAndSkipStateHashEqual": true
        },
        "budgets": {
            "weak": cutscene_budget(Preset::Weak),
            "balanced": cutscene_budget(Preset::Balanced),
            "ultra": cutscene_budget(Preset::Ultra),
        },
        "godotMapping": {
            "camera": "Camera3D position/look_at/FOV sampled from generated timeline JSON",
            "shots": "dolly linear, orbit spherical arc around look-at, crane vertical easing, static hold",
            "subtitles": "CanvasLayer Label with Vazirmatn, fa RTL / en LTR from the same DialogueLine strings",
            "letterbox": "Two ColorRect bars from accessibility.letterbox + letterboxRatio",
            "skip": "ui_cancel / skip button finishes once and applies end effects exactly once",
            "handoff": "Handoff in/out fade, player lock and HUD hide flags; signals cutscene_started/cutscene_finished"
        },
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DescriptionBuild {
    pub config: CutsceneConfig,
    pub cutscene_id: String,
    pub shot_count: usize,
    pub shot_sequence: Vec<String>,
    pub presets: Vec<String>,
    pub target_node_id: Option<String>,
    pub message_fa: String,
    pub message_en: String,
}

/// Builds a deterministic camera shot list and timeline from a plain fa/en
/// description (keywords: dolly/نزدیک, orbit/چرخش, crane/بالا, static/ثابت,
/// plus `@<nodeId>` to aim the look-at at an existing actor/node).
pub fn build_cutscene_from_description(
    project: &Project,
    description: &str,
    seed: u64,
) -> Result<DescriptionBuild, (String, String)> {
    let text = description.trim();
    if text.is_empty() {
        return Err((
            "توضیح صحنهٔ سینمایی خالیه؛ بنویس چه نمایی می‌خوای.".into(),
            "The cutscene description is empty; describe the shots you want.".into(),
        ));
    }
    let scene = project.scenes.first().ok_or_else(|| {
        (
            "برای ساختن صحنهٔ سینمایی اول یک صحنهٔ بازی لازمه.".into(),
            "A game scene is needed before building a cutscene.".into(),
        )
    })?;
    let mut target_node_id: Option<String> = None;
    for raw in text.split_whitespace() {
        let token = raw.trim_matches(|c: char| ",.;:!؟?()[]{}«»\"'".contains(c));
        if let Some(id) = token.strip_prefix('@') {
            let id = id.trim_matches(|c: char| ",.;:!؟?()[]{}«»\"'".contains(c));
            if !scene.nodes.iter().any(|n| n.id == id) {
                return Err((
                    format!("گرهٔ هدف «{id}» در صحنه نیست؛ اسم بازیگر درست رو با @ بنویس."),
                    format!("Target node \"{id}\" does not exist in the scene; name an existing actor with @."),
                ));
            }
            target_node_id = Some(id.to_string());
        }
    }
    let lower = text.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| lower.contains(k));
    let mut presets: Vec<&str> = Vec::new();
    if has(&["dolly", "نزدیک", "ورود", "push in"]) {
        presets.push("dolly");
    }
    if has(&["orbit", "چرخ", "دور ", "گرد"]) {
        presets.push("orbit");
    }
    if has(&["crane", "جرثقیل", "بالا", "اوج"]) {
        presets.push("crane");
    }
    if presets.is_empty() && has(&["static", "ثابت"]) {
        presets.push("static");
    }
    if presets.is_empty() {
        presets = vec!["dolly", "orbit"];
    }
    presets.truncate(3);
    let (mut min, mut max) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut any_geo = false;
    for n in &scene.nodes {
        if n.tags
            .iter()
            .any(|t| t == "camera" || t == "cutscene_ignore")
            || matches!(n.kind, NodeKind::Camera | NodeKind::Light)
        {
            continue;
        }
        if let Some(pos) = node_world_position(scene, &n.id) {
            any_geo = true;
            for i in 0..3 {
                min[i] = min[i].min(pos[i]);
                max[i] = max[i].max(pos[i]);
            }
        }
    }
    if !any_geo {
        min = [-8.0, 0.0, -8.0];
        max = [8.0, 4.0, 8.0];
    }
    let center = [
        (min[0] + max[0]) * 0.5,
        (min[1] + max[1]) * 0.5,
        (min[2] + max[2]) * 0.5,
    ];
    let half_x = ((max[0] - min[0]) * 0.5).abs();
    let half_z = ((max[2] - min[2]) * 0.5).abs();
    let r = (half_x.min(half_z) * 0.65).clamp(3.0, 14.0) * (1.0 + (seed % 5) as f64 * 0.02);
    let look_at = match &target_node_id {
        Some(id) => LookAtTarget {
            kind: "node".into(),
            node_id: Some(id.clone()),
            point: center,
        },
        None => LookAtTarget {
            kind: "point".into(),
            node_id: None,
            point: [center[0], center[1].max(1.2), center[2]],
        },
    };
    let base_id = crate::templates::stable_id(
        &format!("{}:cutscene-desc:{seed}", project.id),
        &lower.chars().take(64).collect::<String>(),
    );
    let mut shots = Vec::new();
    let mut t = 0.0_f64;
    let hi = (center[1] + 2.0).max(2.2);
    for (i, preset) in presets.iter().enumerate() {
        let span = if *preset == "static" { 2.5 } else { 3.0 };
        let (from, to, easing, blend) = match *preset {
            "orbit" => (
                [center[0] + r * 0.9, hi, center[2] + r * 0.25],
                [center[0] - r * 0.9, hi, center[2] + r * 0.25],
                "easeInOut",
                0.4,
            ),
            "crane" => (
                [center[0] - r * 0.6, 1.6, center[2] - r * 0.4],
                [center[0] - r * 0.9, 1.6 + 5.5, center[2] + r * 0.4],
                "easeInOut",
                0.35,
            ),
            "static" => (
                [center[0] + r * 0.7, hi + 0.6, center[2] + r * 0.9],
                [center[0] + r * 0.7, hi + 0.6, center[2] + r * 0.9],
                "linear",
                0.3,
            ),
            _ => (
                [center[0], 1.7, max[2] + (r * 1.2).max(3.2)],
                [center[0], 1.9, max[2] + (r * 0.55).max(1.9)],
                "linear",
                0.3,
            ),
        };
        let shot = CameraShot {
            id: format!("{base_id}-shot-{}", i + 1),
            name_fa: match *preset {
                "orbit" => "چرخش دور هدف".into(),
                "crane" => "بالا رفتن دوربین".into(),
                "static" => "نمای ثابت".into(),
                _ => "نزدیک شدن آروم".into(),
            },
            name_en: match *preset {
                "orbit" => "Orbit around target".into(),
                "crane" => "Crane up".into(),
                "static" => "Static frame".into(),
                _ => "Slow dolly in".into(),
            },
            preset: (*preset).into(),
            start_secs: t,
            end_secs: t + span,
            from,
            to,
            look_at: look_at.clone(),
            fov: if *preset == "orbit" { 50.0 } else { 55.0 },
            easing: easing.into(),
            blend_secs: if i == 0 { 0.0 } else { blend },
            collision_radius: CUTSCENE_COLLISION_RADIUS,
        };
        shots.push(shot);
        t += span;
    }
    let mut kfs = Vec::new();
    for (i, s) in shots.iter().enumerate() {
        kfs.push(Keyframe {
            id: format!("{base_id}-kf-cam-{}", i + 1),
            time_secs: s.start_secs,
            duration_secs: 0.0,
            value: json!(s.id),
            easing: "step".into(),
        });
    }
    let mut tracks = vec![TimelineTrack {
        id: format!("{base_id}-track-camera"),
        kind: "camera".into(),
        target_id: String::new(),
        channel: "shot".into(),
        muted: false,
        keyframes: kfs,
    }];
    tracks.push(TimelineTrack {
        id: format!("{base_id}-track-events"),
        kind: "event".into(),
        target_id: String::new(),
        channel: "event".into(),
        muted: false,
        keyframes: vec![
            Keyframe {
                id: format!("{base_id}-kf-in"),
                time_secs: 0.0,
                duration_secs: 0.0,
                value: json!("handoff_in"),
                easing: "step".into(),
            },
            Keyframe {
                id: format!("{base_id}-kf-out"),
                time_secs: (t - 0.3).max(0.0),
                duration_secs: 0.3,
                value: json!("handoff_out"),
                easing: "step".into(),
            },
        ],
    });
    let cutscene = Cutscene {
        id: format!("{base_id}-cutscene"),
        name_fa: "صحنهٔ ساخته‌شده از توضیح".into(),
        name_en: "Cutscene from description".into(),
        skippable: true,
        looped: false,
        letterbox_override: None,
        handoff_in: HandoffConfig::default(),
        handoff_out: default_handoff_out(),
        shots,
        tracks,
        effects: Vec::new(),
        triggers: Vec::new(),
    };
    let mut config = project.cutscene.clone();
    if config.variant.is_empty() {
        config.variant = "custom".into();
    }
    let id = cutscene.id.clone();
    if let Some(slot) = config.cutscenes.iter_mut().find(|c| c.id == id) {
        *slot = cutscene;
    } else {
        config.cutscenes.push(cutscene);
    }
    let names: Vec<String> = config
        .cutscenes
        .iter()
        .find(|c| c.id == id)
        .map(shot_sequence)
        .unwrap_or_default();
    let owned_presets: Vec<String> = presets.iter().map(|p| p.to_string()).collect();
    Ok(DescriptionBuild {
        config,
        cutscene_id: id,
        shot_count: owned_presets.len(),
        shot_sequence: names,
        presets: owned_presets,
        target_node_id,
        message_fa: "فهرست نماها از روی توضیح ساخته شد و هدف‌ها بررسی شدند.".into(),
        message_en: "Shot list built from the description and targets were validated.".into(),
    })
}
