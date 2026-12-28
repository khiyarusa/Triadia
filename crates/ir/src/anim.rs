#![allow(clippy::field_reassign_with_default)]
//! Stage 20 animation state machines, clip definitions, retarget profiles and
//! validation. Compiles deterministically to generated Godot AnimationTree
//! state machines and procedural clip fallbacks (no asset invention).

use crate::types::{budget_for, Component, Preset, Project};
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const CONDITION_KINDS: [&str; 6] = [
    "speed_gt",
    "speed_lt",
    "grounded",
    "trigger",
    "variable_equals",
    "always",
];
pub const CLIP_EVENT_KINDS: [&str; 4] = ["footstep", "hit", "death", "custom"];
pub const BUILTIN_CLIP_NAMES: [&str; 7] = ["idle", "walk", "run", "jump", "attack", "hit", "death"];
pub const RETARGET_BUILTIN_IDS: [&str; 2] = ["mixamo_to_godot", "godot_humanoid"];

fn default_true() -> bool {
    true
}
fn default_speed() -> f64 {
    1.0
}
fn default_scale() -> f64 {
    1.0
}
fn default_root_speed() -> f64 {
    4.0
}
fn default_blend_weight() -> f64 {
    0.5
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClipEvent {
    pub time: f64,
    pub event_kind: String,
    #[serde(default)]
    pub trigger: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClipDef {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub animation_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    #[serde(default = "default_true")]
    pub looped: bool,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub trim_start: f64,
    #[serde(default)]
    pub trim_end: f64,
    #[serde(default)]
    pub root_motion: bool,
    #[serde(default = "default_root_speed")]
    pub root_motion_speed: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<ClipEvent>,
    /// auto | low | high
    #[serde(default)]
    pub compression: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlendClip {
    pub clip_id: String,
    #[serde(default)]
    pub threshold: f64,
    #[serde(default)]
    pub threshold2: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlendTree {
    /// 1d | 2d
    #[serde(default = "default_blend_kind")]
    pub kind: String,
    pub parameter: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parameter2: String,
    #[serde(default)]
    pub clips: Vec<BlendClip>,
}

fn default_blend_kind() -> String {
    "1d".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnimState {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    pub clip_id: String,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default = "default_true")]
    pub looped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend_tree: Option<BlendTree>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnimCondition {
    pub kind: String,
    #[serde(default)]
    pub variable: String,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub bool_value: bool,
    #[serde(default)]
    pub trigger: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnimTransition {
    pub id: String,
    pub from_state: String,
    pub to_state: String,
    pub condition: AnimCondition,
    #[serde(default = "default_transition_duration")]
    pub duration: f64,
    #[serde(default)]
    pub priority: i32,
}

fn default_transition_duration() -> f64 {
    0.2
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdditiveLayer {
    pub clip_id: String,
    #[serde(default = "default_blend_weight")]
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AnimGraph {
    pub id: String,
    pub node_id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub retarget_profile_id: String,
    pub initial_state: String,
    #[serde(default)]
    pub states: Vec<AnimState>,
    #[serde(default)]
    pub transitions: Vec<AnimTransition>,
    #[serde(default)]
    pub root_motion: bool,
    #[serde(default)]
    pub foot_ik: bool,
    #[serde(default)]
    pub look_at_ik: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_at_target: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additive_layers: Vec<AdditiveLayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RetargetProfile {
    pub id: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub source_rig: String,
    #[serde(default)]
    pub bone_map: BTreeMap<String, String>,
    #[serde(default = "default_scale")]
    pub scale_ratio: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnimConfig {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<ClipDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retarget_profiles: Vec<RetargetProfile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphs: Vec<AnimGraph>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default_retarget_profile: String,
}

impl AnimConfig {
    pub fn is_default(&self) -> bool {
        self.clips.is_empty()
            && self.retarget_profiles.is_empty()
            && self.graphs.is_empty()
            && self.default_retarget_profile.is_empty()
    }
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }
    pub fn clip(&self, id: &str) -> Option<&ClipDef> {
        self.clips.iter().find(|c| c.id == id)
    }
    pub fn profile(&self, id: &str) -> Option<&RetargetProfile> {
        self.retarget_profiles.iter().find(|p| p.id == id)
    }
}

pub fn animation_fps_for_preset(preset: Preset) -> u32 {
    match preset {
        Preset::Weak => 15,
        Preset::Balanced => 30,
        Preset::Ultra => 60,
    }
}

pub fn animated_character_budget(preset: Preset) -> usize {
    budget_for(preset).max_animated_characters as usize
}

pub fn builtin_clip(name: &str) -> Option<ClipDef> {
    let (fa, en, dur, looped, events) = match name {
        "idle" => (
            "ایستاده",
            "Idle",
            1.6,
            true,
            vec![ClipEvent {
                time: 0.0,
                event_kind: "custom".into(),
                trigger: "idle_start".into(),
            }],
        ),
        "walk" => (
            "راه رفتن",
            "Walk",
            0.9,
            true,
            vec![
                ClipEvent {
                    time: 0.02,
                    event_kind: "footstep".into(),
                    trigger: "footstep_l".into(),
                },
                ClipEvent {
                    time: 0.47,
                    event_kind: "footstep".into(),
                    trigger: "footstep_r".into(),
                },
            ],
        ),
        "run" => (
            "دویدن",
            "Run",
            0.6,
            true,
            vec![ClipEvent {
                time: 0.3,
                event_kind: "footstep".into(),
                trigger: "footstep".into(),
            }],
        ),
        "jump" => (
            "پرش",
            "Jump",
            0.55,
            false,
            vec![ClipEvent {
                time: 0.05,
                event_kind: "custom".into(),
                trigger: "jump_takeoff".into(),
            }],
        ),
        "attack" => (
            "حمله",
            "Attack",
            0.45,
            false,
            vec![ClipEvent {
                time: 0.2,
                event_kind: "hit".into(),
                trigger: "hit_frame".into(),
            }],
        ),
        "hit" => (
            "ضربه خوردن",
            "Hit",
            0.35,
            false,
            vec![ClipEvent {
                time: 0.02,
                event_kind: "hit".into(),
                trigger: "hurt".into(),
            }],
        ),
        "death" => (
            "باخت",
            "Death",
            0.9,
            false,
            vec![ClipEvent {
                time: 0.6,
                event_kind: "death".into(),
                trigger: "died".into(),
            }],
        ),
        _ => return None,
    };
    Some(ClipDef {
        id: name.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        builtin: true,
        animation_name: name.into(),
        asset_id: None,
        looped,
        speed: 1.0,
        duration: dur,
        trim_start: 0.0,
        trim_end: dur,
        root_motion: false,
        root_motion_speed: default_root_speed(),
        events,
        compression: "auto".into(),
    })
}

/// Procedural fallback clip set (honest built-in clips, not downloaded CC0).
pub fn builtin_clips() -> Vec<ClipDef> {
    BUILTIN_CLIP_NAMES
        .iter()
        .filter_map(|n| builtin_clip(n))
        .collect()
}

pub fn builtin_profiles() -> Vec<RetargetProfile> {
    let base = |id: &str, fa: &str, en: &str, rig: &str, pairs: &[(&str, &str)]| RetargetProfile {
        id: id.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        source_rig: rig.into(),
        bone_map: pairs
            .iter()
            .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
            .collect(),
        scale_ratio: 1.0,
    };
    vec![
        base(
            "mixamo_to_godot",
            "میکسامو به گودو",
            "Mixamo to Godot",
            "mixamo",
            &[
                ("mixamorig:Hips", "Hips"),
                ("mixamorig:Spine", "Spine"),
                ("mixamorig:Spine1", "Chest"),
                ("mixamorig:Spine2", "UpperChest"),
                ("mixamorig:Neck", "Neck"),
                ("mixamorig:Head", "Head"),
                ("mixamorig:LeftArm", "LeftUpperArm"),
                ("mixamorig:RightArm", "RightUpperArm"),
                ("mixamorig:LeftForeArm", "LeftLowerArm"),
                ("mixamorig:RightForeArm", "RightLowerArm"),
                ("mixamorig:LeftHand", "LeftHand"),
                ("mixamorig:RightHand", "RightHand"),
                ("mixamorig:LeftUpLeg", "LeftUpperLeg"),
                ("mixamorig:RightUpLeg", "RightUpperLeg"),
                ("mixamorig:LeftLeg", "LeftLowerLeg"),
                ("mixamorig:RightLeg", "RightLowerLeg"),
                ("mixamorig:LeftFoot", "LeftFoot"),
                ("mixamorig:RightFoot", "RightFoot"),
            ],
        ),
        base(
            "godot_humanoid",
            "اسکلت انسان‌نمای گودو",
            "Godot humanoid skeleton",
            "godot",
            &[
                ("Hips", "Hips"),
                ("Spine", "Spine"),
                ("Chest", "Chest"),
                ("UpperChest", "UpperChest"),
                ("Neck", "Neck"),
                ("Head", "Head"),
                ("LeftUpperArm", "LeftUpperArm"),
                ("RightUpperArm", "RightUpperArm"),
                ("LeftLowerArm", "LeftLowerArm"),
                ("RightLowerArm", "RightLowerArm"),
                ("LeftHand", "LeftHand"),
                ("RightHand", "RightHand"),
                ("LeftUpperLeg", "LeftUpperLeg"),
                ("RightUpperLeg", "RightUpperLeg"),
                ("LeftLowerLeg", "LeftLowerLeg"),
                ("RightLowerLeg", "RightLowerLeg"),
                ("LeftFoot", "LeftFoot"),
                ("RightFoot", "RightFoot"),
            ],
        ),
    ]
}

fn state(id: &str, fa: &str, en: &str, clip: &str) -> AnimState {
    AnimState {
        id: id.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        clip_id: clip.into(),
        speed: 1.0,
        looped: true,
        blend_tree: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn transition(
    id: &str,
    from: &str,
    to: &str,
    kind: &str,
    variable: &str,
    value: f64,
    bool_value: bool,
    trigger: &str,
) -> AnimTransition {
    AnimTransition {
        id: id.into(),
        from_state: from.into(),
        to_state: to.into(),
        condition: AnimCondition {
            kind: kind.into(),
            variable: variable.into(),
            value,
            bool_value,
            trigger: trigger.into(),
        },
        duration: 0.18,
        priority: 0,
    }
}

/// Starter graph for a humanoid/character: idle/walk/run/jump/attack/hit/death
/// with speed, grounded and trigger transitions.
pub fn starter_graph(node_id: &str) -> AnimGraph {
    AnimGraph {
        id: "graph-player".into(),
        node_id: node_id.into(),
        name_fa: "ماشین حالت بازیکن".into(),
        name_en: "Player state machine".into(),
        retarget_profile_id: "mixamo_to_godot".into(),
        initial_state: "idle".into(),
        states: vec![
            state("idle", "ایستاده", "Idle", "idle"),
            state("walk", "راه رفتن", "Walk", "walk"),
            state("run", "دویدن", "Run", "run"),
            state("jump", "پرش", "Jump", "jump"),
            state("attack", "حمله", "Attack", "attack"),
            state("hit", "ضربه", "Hit", "hit"),
            state("death", "باخت", "Death", "death"),
        ],
        transitions: vec![
            transition(
                "t-idle-walk",
                "idle",
                "walk",
                "speed_gt",
                "speed",
                0.2,
                false,
                "",
            ),
            transition(
                "t-walk-idle",
                "walk",
                "idle",
                "speed_lt",
                "speed",
                0.15,
                false,
                "",
            ),
            transition(
                "t-walk-run",
                "walk",
                "run",
                "speed_gt",
                "speed",
                4.8,
                false,
                "",
            ),
            transition(
                "t-run-walk",
                "run",
                "walk",
                "speed_lt",
                "speed",
                4.5,
                false,
                "",
            ),
            transition(
                "t-any-jump",
                "walk",
                "jump",
                "grounded",
                "grounded",
                0.0,
                false,
                "",
            ),
            transition(
                "t-jump-idle",
                "jump",
                "idle",
                "grounded",
                "grounded",
                0.0,
                true,
                "",
            ),
            transition(
                "t-idle-attack",
                "idle",
                "attack",
                "trigger",
                "",
                0.0,
                false,
                "attack",
            ),
            transition(
                "t-walk-attack",
                "walk",
                "attack",
                "trigger",
                "",
                0.0,
                false,
                "attack",
            ),
            transition(
                "t-run-attack",
                "run",
                "attack",
                "trigger",
                "",
                0.0,
                false,
                "attack",
            ),
            transition(
                "t-attack-idle",
                "attack",
                "idle",
                "trigger",
                "",
                0.0,
                false,
                "attack_done",
            ),
            transition(
                "t-idle-hit",
                "idle",
                "hit",
                "trigger",
                "",
                0.0,
                false,
                "hit",
            ),
            transition(
                "t-walk-hit",
                "walk",
                "hit",
                "trigger",
                "",
                0.0,
                false,
                "hit",
            ),
            transition("t-run-hit", "run", "hit", "trigger", "", 0.0, false, "hit"),
            transition(
                "t-hit-idle",
                "hit",
                "idle",
                "trigger",
                "",
                0.0,
                false,
                "hit_done",
            ),
            transition(
                "t-idle-death",
                "idle",
                "death",
                "trigger",
                "",
                0.0,
                false,
                "death",
            ),
            transition(
                "t-walk-death",
                "walk",
                "death",
                "trigger",
                "",
                0.0,
                false,
                "death",
            ),
            transition(
                "t-run-death",
                "run",
                "death",
                "trigger",
                "",
                0.0,
                false,
                "death",
            ),
            transition(
                "t-jump-death",
                "jump",
                "death",
                "trigger",
                "",
                0.0,
                false,
                "death",
            ),
            transition(
                "t-attack-death",
                "attack",
                "death",
                "trigger",
                "",
                0.0,
                false,
                "death",
            ),
            transition(
                "t-hit-death",
                "hit",
                "death",
                "trigger",
                "",
                0.0,
                false,
                "death",
            ),
        ],
        root_motion: false,
        foot_ik: true,
        look_at_ik: false,
        look_at_target: None,
        additive_layers: Vec::new(),
    }
}

pub fn starter_anim(project: &Project) -> AnimConfig {
    let mut clips = builtin_clips();
    // Imported glTF animation assets also appear as clip entries.
    for asset in &project.assets {
        if !clips.iter().any(|c| c.id == asset.id)
            && asset.kind == crate::types::AssetKind::Animation
        {
            clips.push(ClipDef {
                id: asset.id.clone(),
                name_fa: asset.original_name.clone(),
                name_en: asset.original_name.clone(),
                builtin: false,
                animation_name: asset.original_name.clone(),
                asset_id: Some(asset.id.clone()),
                looped: true,
                speed: 1.0,
                duration: 1.0,
                trim_start: 0.0,
                trim_end: 1.0,
                root_motion: false,
                root_motion_speed: default_root_speed(),
                events: Vec::new(),
                compression: "auto".into(),
            });
        }
    }
    let player = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter())
        .find(|n| {
            matches!(n.kind, crate::types::NodeKind::Character)
                || n.components
                    .iter()
                    .any(|c| matches!(c, Component::Character { .. }))
        })
        .map(|n| n.id.clone());
    AnimConfig {
        clips,
        retarget_profiles: builtin_profiles(),
        graphs: player
            .map(|id| vec![starter_graph(&id)])
            .unwrap_or_default(),
        default_retarget_profile: "mixamo_to_godot".into(),
    }
}

pub fn retarget_pose(
    profile: &RetargetProfile,
    source_pose: &BTreeMap<String, f64>,
    target_bones: &[String],
) -> Result<BTreeMap<String, f64>, Vec<String>> {
    let mut out = BTreeMap::new();
    let mut missing = Vec::new();
    let targets: BTreeSet<&str> = target_bones.iter().map(|s| s.as_str()).collect();
    for (src, dst) in &profile.bone_map {
        if let Some(v) = source_pose.get(src) {
            if !targets.is_empty() && !targets.contains(dst.as_str()) {
                missing.push(format!("{src}->{dst}"));
                continue;
            }
            out.insert(dst.clone(), *v * profile.scale_ratio);
        }
    }
    let mapped_sources: BTreeSet<&str> = profile
        .bone_map
        .iter()
        .filter(|(_, d)| targets.is_empty() || targets.contains(d.as_str()))
        .map(|(s, _)| s.as_str())
        .collect();
    for bone in source_pose.keys() {
        if !mapped_sources.contains(bone.as_str()) {
            missing.push(bone.clone());
        }
    }
    if missing.is_empty() {
        Ok(out)
    } else {
        Err(missing)
    }
}

pub fn validate_anim(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let cfg = &project.anim;
    if cfg.is_default() {
        return issues;
    }
    let issue = |code: &str, path: String, fa: String, en: String| ValidationIssue {
        severity: IssueSeverity::Error,
        code: code.into(),
        node_id: None,
        path,
        message_fa: fa,
        message_en: en,
    };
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
    let mut clip_ids = BTreeSet::new();
    for (i, c) in cfg.clips.iter().enumerate() {
        let path = format!("anim.clips[{i}]");
        if c.id.trim().is_empty() || !clip_ids.insert(c.id.as_str()) {
            issues.push(issue(
                "ANIM_CLIP_ID",
                format!("{path}.id"),
                format!("شناسهٔ کلیپ «{}» خالی یا تکراریه.", c.id),
                format!("Clip id \"{}\" is empty or duplicated.", c.id),
            ));
        }
        if c.name_fa.trim().is_empty() || c.name_en.trim().is_empty() {
            issues.push(issue(
                "ANIM_CLIP_NAME",
                format!("{path}.name"),
                "هر کلیپ انیمیشن باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Every animation clip needs Persian and English names.".into(),
            ));
        }
        if c.animation_name.trim().is_empty() {
            issues.push(issue(
                "ANIM_CLIP_NAME",
                format!("{path}.animationName"),
                format!("اسم انیمیشن داخل فایل برای کلیپ «{}» خالیه.", c.id),
                format!(
                    "Animation name inside the file is empty for clip \"{}\".",
                    c.id
                ),
            ));
        }
        if !c.builtin {
            match c.asset_id.as_deref() {
                Some(a) if asset_ids.contains(a) => {}
                _ => issues.push(issue(
                    "ANIM_CLIP_ASSET",
                    format!("{path}.assetId"),
                    format!(
                        "کلیپ «{}» به دارایی واردشده‌ای وصل نیست؛ انیمیشن T-pose بی‌صدا رد نمی‌شه.",
                        c.id
                    ),
                    format!(
                        "Clip \"{}\" is not linked to an imported asset; a silent T-pose fallback is not allowed.",
                        c.id
                    ),
                )),
            }
        }
        if !c.duration.is_finite()
            || !(0.05..=3600.0).contains(&c.duration)
            || !c.speed.is_finite()
            || !(0.05..=10.0).contains(&c.speed)
            || !c.trim_start.is_finite()
            || !c.trim_end.is_finite()
            || c.trim_start < 0.0
            || c.trim_end <= c.trim_start
            || c.trim_end > c.duration + 1e-6
            || !c.root_motion_speed.is_finite()
            || c.root_motion_speed < 0.0
            || !["", "auto", "low", "high"].contains(&c.compression.as_str())
        {
            issues.push(issue(
                "ANIM_CLIP_RANGE",
                path.clone(),
                format!(
                    "زمان‌بندی، سرعت، برش یا فشرده‌سازی کلیپ «{}» معتبر نیست.",
                    c.id
                ),
                format!(
                    "Timing, speed, trim or compression of clip \"{}\" is invalid.",
                    c.id
                ),
            ));
        }
        for (ei, ev) in c.events.iter().enumerate() {
            if !ev.time.is_finite()
                || ev.time < 0.0
                || ev.time > c.duration + 1e-6
                || !CLIP_EVENT_KINDS.contains(&ev.event_kind.as_str())
            {
                issues.push(issue(
                    "ANIM_CLIP_EVENT",
                    format!("{path}.events[{ei}]"),
                    format!("رخداد کلیپ «{}» معتبر نیست.", c.id),
                    format!("Event {ei} on clip \"{}\" is invalid.", c.id),
                ));
            }
        }
    }
    let mut profile_ids = BTreeSet::new();
    for (i, p) in cfg.retarget_profiles.iter().enumerate() {
        let path = format!("anim.retargetProfiles[{i}]");
        if p.id.trim().is_empty() || !profile_ids.insert(p.id.as_str()) {
            issues.push(issue(
                "ANIM_RETARGET_ID",
                format!("{path}.id"),
                format!("شناسهٔ پروفایل ری‌تارگت «{}» خالی یا تکراریه.", p.id),
                format!("Retarget profile id \"{}\" is empty or duplicated.", p.id),
            ));
        }
        if p.name_fa.trim().is_empty() || p.name_en.trim().is_empty() {
            issues.push(issue(
                "ANIM_RETARGET_NAME",
                format!("{path}.name"),
                "پروفایل ری‌تارگت باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Retarget profile needs Persian and English names.".into(),
            ));
        }
        if p.bone_map.is_empty() {
            issues.push(issue(
                "ANIM_RETARGET_EMPTY",
                format!("{path}.boneMap"),
                format!("پروفایل «{}» هیچ نقشهٔ استخونی نداره.", p.id),
                format!("Retarget profile \"{}\" has no bone mapping.", p.id),
            ));
        }
        let mut targets = BTreeSet::new();
        for (src, dst) in &p.bone_map {
            if src.trim().is_empty()
                || dst.trim().is_empty()
                || !targets.insert(dst.as_str())
                || src == dst && p.source_rig != "godot" && p.source_rig != "mixamo"
            {
                issues.push(issue(
                    "ANIM_RETARGET_BONE",
                    format!("{path}.boneMap.{src}"),
                    format!("نقشهٔ استخوان «{src}» در پروفایل «{}» ناقص یا تکراریه.", p.id),
                    format!("Bone mapping \"{src}\" in profile \"{}\" is empty, duplicated or unsupported.", p.id),
                ));
            }
            if p.source_rig == "mixamo" && !src.starts_with("mixamorig:") {
                issues.push(issue(
                    "ANIM_RETARGET_BONE",
                    format!("{path}.boneMap.{src}"),
                    format!(
                        "اسم استخوان «{src}» در پروفایل میکسامو باید با mixamorig: شروع بشه؛ نقشه رو اصلاح کن."
                    ),
                    format!(
                        "Bone \"{src}\" in the Mixamo profile must start with mixamorig:; fix the mapping."
                    ),
                ));
            }
        }
        if !p.scale_ratio.is_finite() || !(0.01..=100.0).contains(&p.scale_ratio) {
            issues.push(issue(
                "ANIM_RETARGET_SCALE",
                format!("{path}.scaleRatio"),
                "نسبت اندازهٔ پروفایل ری‌تارگت باید بین ۰٫۰۱ تا ۱۰۰ باشه.".into(),
                "Retarget profile scale ratio must be between 0.01 and 100.".into(),
            ));
        }
    }
    if !cfg.default_retarget_profile.is_empty()
        && !profile_ids.contains(cfg.default_retarget_profile.as_str())
    {
        issues.push(issue(
            "ANIM_RETARGET_DEFAULT",
            "anim.defaultRetargetProfile".into(),
            "پروفایل ری‌تارگت پیش‌فرض پیدا نشد.".into(),
            "The default retarget profile does not exist.".into(),
        ));
    }
    let mut graph_ids = BTreeSet::new();
    let mut animated_nodes = BTreeSet::new();
    for (gi, g) in cfg.graphs.iter().enumerate() {
        let path = format!("anim.graphs[{gi}]");
        if g.id.trim().is_empty() || !graph_ids.insert(g.id.as_str()) {
            issues.push(issue(
                "ANIM_GRAPH_ID",
                format!("{path}.id"),
                format!("شناسهٔ گراف «{}» خالی یا تکراریه.", g.id),
                format!("Animation graph id \"{}\" is empty or duplicated.", g.id),
            ));
        }
        if !node_ids.contains(g.node_id.as_str()) {
            issues.push(issue(
                "ANIM_GRAPH_NODE",
                format!("{path}.nodeId"),
                format!("گراف انیمیشن «{}» به جسمی وصل نیست که در صحنه باشه.", g.id),
                format!(
                    "Animation graph \"{}\" is not attached to a scene entity.",
                    g.id
                ),
            ));
        } else if !animated_nodes.insert(g.node_id.as_str()) {
            issues.push(issue(
                "ANIM_GRAPH_DUPLICATE_NODE",
                format!("{path}.nodeId"),
                "برای یک جسم فقط یک گراف انیمیشن می‌شه گذاشت.".into(),
                "An entity can only have one animation graph.".into(),
            ));
        }
        if g.name_fa.trim().is_empty() || g.name_en.trim().is_empty() {
            issues.push(issue(
                "ANIM_GRAPH_NAME",
                format!("{path}.name"),
                "گراف انیمیشن باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Animation graph needs Persian and English names.".into(),
            ));
        }
        if !g.retarget_profile_id.is_empty()
            && !profile_ids.contains(g.retarget_profile_id.as_str())
        {
            issues.push(issue(
                "ANIM_RETARGET_MISSING",
                format!("{path}.retargetProfileId"),
                format!(
                    "پروفایل ری‌تارگت «{}» برای گراف پیدا نشد.",
                    g.retarget_profile_id
                ),
                format!(
                    "Retarget profile \"{}\" for the graph was not found.",
                    g.retarget_profile_id
                ),
            ));
        }
        if let Some(target) = &g.look_at_target {
            if !target.is_empty() && !node_ids.contains(target.as_str()) {
                issues.push(issue(
                    "ANIM_IK_TARGET",
                    format!("{path}.lookAtTarget"),
                    format!("هدف نگاه «{target}» برای IK پیدا نشد."),
                    format!("Look-at IK target \"{target}\" was not found."),
                ));
            }
        }
        let mut state_ids = BTreeSet::new();
        for (si, st) in g.states.iter().enumerate() {
            let sp = format!("{path}.states[{si}]");
            if st.id.trim().is_empty() || !state_ids.insert(st.id.as_str()) {
                issues.push(issue(
                    "ANIM_STATE_ID",
                    format!("{sp}.id"),
                    format!("شناسهٔ حالت «{}» خالی یا تکراریه.", st.id),
                    format!("State id \"{}\" is empty or duplicated.", st.id),
                ));
            }
            if !clip_ids.contains(st.clip_id.as_str()) {
                issues.push(issue(
                    "ANIM_MISSING_CLIP",
                    format!("{sp}.clipId"),
                    format!(
                        "حالت «{}» به کلیپ «{}» اشاره می‌کنه که تعریف نشده؛ وضعیت T-pose بی‌صدا مجاز نیست.",
                        st.id, st.clip_id
                    ),
                    format!(
                        "State \"{}\" uses clip \"{}\" which is not defined; a silent T-pose fallback is not allowed.",
                        st.id, st.clip_id
                    ),
                ));
            }
            if !st.speed.is_finite() || !(0.05..=10.0).contains(&st.speed) {
                issues.push(issue(
                    "ANIM_STATE_SPEED",
                    format!("{sp}.speed"),
                    format!("سرعت حالت «{}» باید بین ۰٫۰۵ تا ۱۰ باشه.", st.id),
                    format!("Speed of state \"{}\" must be between 0.05 and 10.", st.id),
                ));
            }
            if let Some(tree) = &st.blend_tree {
                if !["1d", "2d"].contains(&tree.kind.as_str()) || tree.clips.len() < 2 {
                    issues.push(issue(
                        "ANIM_BLEND_TREE",
                        format!("{sp}.blendTree"),
                        format!(
                            "درخت ترکیب حالت «{}» باید 1d یا 2d و حداقل دو کلیپ داشته باشه.",
                            st.id
                        ),
                        format!(
                            "Blend tree of state \"{}\" must be 1d or 2d with at least two clips.",
                            st.id
                        ),
                    ));
                }
                if tree.kind == "2d" && tree.parameter2.trim().is_empty() {
                    issues.push(issue(
                        "ANIM_BLEND_TREE",
                        format!("{sp}.blendTree.parameter2"),
                        format!("درخت ترکیب دوبعدی «{}» پارامتر دوم لازم داره.", st.id),
                        format!("2D blend tree on \"{}\" needs a second parameter.", st.id),
                    ));
                }
                for bc in &tree.clips {
                    if !clip_ids.contains(bc.clip_id.as_str()) {
                        issues.push(issue(
                            "ANIM_MISSING_CLIP",
                            format!("{sp}.blendTree"),
                            format!("کلیپ ترکیب «{}» وجود نداره.", bc.clip_id),
                            format!("Blend clip \"{}\" does not exist.", bc.clip_id),
                        ));
                    }
                }
            }
        }
        if !state_ids.contains(g.initial_state.as_str()) {
            issues.push(issue(
                "ANIM_INITIAL_STATE",
                format!("{path}.initialState"),
                format!("حالت شروع «{}» در گراف نیست.", g.initial_state),
                format!("Initial state \"{}\" is not in the graph.", g.initial_state),
            ));
        }
        if !g.states.iter().any(|s| s.clip_id == "idle") {
            issues.push(issue(
                "ANIM_NO_IDLE",
                format!("{path}.states"),
                format!(
                    "گراف «{}» حالت idle نداره؛ قبل از خروجی یه حالت ایستاده اضافه کن.",
                    g.id
                ),
                format!(
                    "Graph \"{}\" has no idle state; add one before export.",
                    g.id
                ),
            ));
        }
        let mut tr_ids = BTreeSet::new();
        for (ti, tr) in g.transitions.iter().enumerate() {
            let tp = format!("{path}.transitions[{ti}]");
            if tr.id.trim().is_empty() || !tr_ids.insert(tr.id.as_str()) {
                issues.push(issue(
                    "ANIM_TRANSITION_ID",
                    format!("{tp}.id"),
                    format!("شناسهٔ گذار «{}» خالی یا تکراریه.", tr.id),
                    format!("Transition id \"{}\" is empty or duplicated.", tr.id),
                ));
            }
            if !state_ids.contains(tr.from_state.as_str())
                || !state_ids.contains(tr.to_state.as_str())
            {
                issues.push(issue(
                    "ANIM_TRANSITION_STATE",
                    tp.clone(),
                    format!(
                        "گذار «{}» به حالت‌های ناموجود «{}» یا «{}» وصل شده.",
                        tr.id, tr.from_state, tr.to_state
                    ),
                    format!(
                        "Transition \"{}\" connects missing states \"{}\" or \"{}\".",
                        tr.id, tr.from_state, tr.to_state
                    ),
                ));
            }
            if !CONDITION_KINDS.contains(&tr.condition.kind.as_str()) {
                issues.push(issue(
                    "ANIM_TRANSITION_CONDITION",
                    format!("{tp}.condition"),
                    format!("شرط گذار «{}» شناخته نشد.", tr.id),
                    format!("Condition of transition \"{}\" is not recognised.", tr.id),
                ));
            }
            if tr.condition.kind == "variable_equals" && tr.condition.variable.trim().is_empty() {
                issues.push(issue(
                    "ANIM_TRANSITION_BINDING",
                    format!("{tp}.condition.variable"),
                    format!("شرط گذار «{}» باید به یه متغیر وصل باشه.", tr.id),
                    format!(
                        "Transition \"{}\" condition must bind to a variable.",
                        tr.id
                    ),
                ));
            }
            if tr.condition.kind == "trigger" && tr.condition.trigger.trim().is_empty() {
                issues.push(issue(
                    "ANIM_TRANSITION_TRIGGER",
                    format!("{tp}.condition.trigger"),
                    format!("گذار «{}» تریگر خالی داره.", tr.id),
                    format!("Transition \"{}\" has an empty trigger name.", tr.id),
                ));
            }
            if !tr.duration.is_finite() || !(0.0..=5.0).contains(&tr.duration) {
                issues.push(issue(
                    "ANIM_TRANSITION_RANGE",
                    format!("{tp}.duration"),
                    format!("مدت گذار «{}» باید بین ۰ تا ۵ ثانیه باشه.", tr.id),
                    format!(
                        "Duration of transition \"{}\" must be between 0 and 5 seconds.",
                        tr.id
                    ),
                ));
            }
        }
        for layer in &g.additive_layers {
            if !clip_ids.contains(layer.clip_id.as_str())
                || !layer.weight.is_finite()
                || !(0.0..=1.0).contains(&layer.weight)
            {
                issues.push(issue(
                    "ANIM_ADDITIVE_LAYER",
                    format!("{path}.additiveLayers"),
                    format!("لایهٔ افزودنی «{}» یا کلیپش معتبر نیست.", layer.clip_id),
                    format!(
                        "Additive layer \"{}\" or its clip is invalid.",
                        layer.clip_id
                    ),
                ));
            }
        }
    }
    let budget = animated_character_budget(project.settings.preset);
    if animated_nodes.len() > budget {
        let fa = format!(
            "{} شخصیت انیمیشن‌دار داریم ولی سقف حالت {} {} تاست؛ تعدادشون رو کم کن.",
            animated_nodes.len(),
            crate::validate::preset_name_fa(project.settings.preset),
            budget
        );
        let en = format!(
            "There are {} animated characters but the {} budget is {}; reduce the animated count.",
            animated_nodes.len(),
            crate::validate::preset_name_en(project.settings.preset),
            budget
        );
        issues.push(ValidationIssue {
            severity: IssueSeverity::Warning,
            code: "OVER_BUDGET_ANIMATED".into(),
            node_id: None,
            path: "anim.graphs".into(),
            message_fa: fa,
            message_en: en,
        });
    }
    issues
}

pub fn animation_library() -> Value {
    let presets: Vec<Value> = [Preset::Weak, Preset::Balanced, Preset::Ultra]
        .iter()
        .map(|p| {
            serde_json::json!({
                "preset": crate::validate::preset_name_en(*p),
                "fps": animation_fps_for_preset(*p),
                "maxAnimatedCharacters": animated_character_budget(*p),
                "compression": match p {
                    Preset::Weak => "low",
                    Preset::Balanced => "auto",
                    Preset::Ultra => "high",
                },
            })
        })
        .collect();
    serde_json::json!({
        "builtinClips": builtin_clips(),
        "builtinProfiles": builtin_profiles(),
        "conditionKinds": CONDITION_KINDS,
        "eventKinds": CLIP_EVENT_KINDS,
        "presetSettings": presets,
        "starterGraph": starter_graph(""),
    })
}
