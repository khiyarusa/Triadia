//! Stage 29 local co-op: player slots and device assignment, shared/split
//! camera rules with leash framing, per-player HUD/respawn/audio policy,
//! revive/shared-inventory/friendly-fire/score rules, co-op save slots,
//! drop-in/drop-out state rules, colourblind-safe markers, weak budgets and
//! the third-person/platformer co-op templates.

use crate::state_ui::StateUiConfig;
use crate::types::*;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const COOP_TEMPLATE_ID: &str = "coop-showcase-v1";
pub const COOP_TEMPLATE_VERSION: u32 = 1;
pub const COOP_MODES: [&str; 2] = ["shared", "split"];
pub const SPLIT_ORIENTATIONS: [&str; 3] = ["horizontal", "vertical", "dynamic"];
pub const COOP_CAMERA_MODES: [&str; 3] = ["shared_leash", "split_follow", "fixed"];
pub const DEVICE_KINDS: [&str; 4] = ["keyboard", "gamepad", "touch_left", "touch_right"];
pub const SCORE_MODES: [&str; 3] = ["shared", "individual", "competitive"];
pub const REVIVE_MODES: [&str; 3] = ["instant", "teammate", "timer"];
pub const DISCONNECT_RULES: [&str; 3] = ["drop_to_single", "pause", "keep_slot"];
pub const PAUSE_OWNERS: [&str; 2] = ["host", "any"];
pub const LISTENER_POLICIES: [&str; 3] = ["shared_mix", "focus_p1", "focus_active"];
pub const COOP_HUD_ANCHORS: [&str; 4] = ["top_left", "top_right", "bottom_left", "bottom_right"];
pub const ACTIONS: [&str; 6] = [
    "move_forward",
    "move_back",
    "move_left",
    "move_right",
    "jump",
    "run",
];
pub const MARKER_SHAPES: [&str; 2] = ["circle", "triangle"];
pub const DEFAULT_P1_KEYS: [(&str, &str); 6] = [
    ("move_forward", "W"),
    ("move_back", "S"),
    ("move_left", "A"),
    ("move_right", "D"),
    ("jump", "Space"),
    ("run", "Shift"),
];
pub const DEFAULT_P2_KEYS: [(&str, &str); 6] = [
    ("move_forward", "Up"),
    ("move_back", "Down"),
    ("move_left", "Left"),
    ("move_right", "Right"),
    ("jump", "Enter"),
    ("run", "RShift"),
];

fn default_version() -> u32 {
    COOP_TEMPLATE_VERSION
}
fn default_true() -> bool {
    true
}
fn default_players() -> u32 {
    2
}
fn default_camera_mode() -> String {
    "shared_leash".into()
}
fn default_split() -> String {
    "horizontal".into()
}
fn default_leash() -> f64 {
    9.0
}
fn default_min_distance() -> f64 {
    2.0
}
fn default_smoothing() -> f64 {
    8.0
}
fn default_revive_secs() -> f64 {
    3.0
}
fn default_revive_health() -> f64 {
    50.0
}
fn default_respawn_delay() -> f64 {
    1.5
}
fn default_lives() -> u32 {
    3
}
fn default_camera_weight() -> f64 {
    1.0
}
fn default_deadzone() -> f64 {
    0.2
}
fn default_p1_color() -> String {
    "#4dd4c6".into()
}
fn default_p2_color() -> String {
    "#ffb703".into()
}
fn default_revive_mode() -> String {
    "teammate".into()
}
fn default_listener() -> String {
    "shared_mix".into()
}
fn default_disconnect() -> String {
    "drop_to_single".into()
}
fn default_pause_owner() -> String {
    "host".into()
}
fn default_score_mode() -> String {
    "shared".into()
}
fn default_gamepad() -> i32 {
    0
}
fn default_touch_side() -> String {
    "none".into()
}
fn default_slot_name_fa() -> String {
    "بازیکن".into()
}
fn default_slot_name_en() -> String {
    "Player".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInputBinding {
    /// keyboard | gamepad | touch_left | touch_right
    #[serde(default = "default_device")]
    pub device: String,
    #[serde(default = "default_gamepad")]
    pub gamepad_id: i32,
    #[serde(default = "default_true")]
    pub gamepad_enabled: bool,
    #[serde(default = "default_touch_side")]
    pub touch_side: String,
    #[serde(default = "default_deadzone")]
    pub deadzone: f64,
    #[serde(default)]
    pub keyboard_bindings: BTreeMap<String, String>,
}
fn default_device() -> String {
    "keyboard".into()
}
impl Default for PlayerInputBinding {
    fn default() -> Self {
        Self {
            device: "keyboard".into(),
            gamepad_id: 0,
            gamepad_enabled: true,
            touch_side: "none".into(),
            deadzone: 0.2,
            keyboard_bindings: BTreeMap::new(),
        }
    }
}

pub fn default_bindings(player: u32) -> BTreeMap<String, String> {
    let src = if player >= 2 {
        &DEFAULT_P2_KEYS
    } else {
        &DEFAULT_P1_KEYS
    };
    src.iter()
        .map(|(a, k)| ((*a).to_string(), (*k).to_string()))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSlot {
    pub id: String,
    pub player_index: u32,
    #[serde(default = "default_slot_name_fa")]
    pub name_fa: String,
    #[serde(default = "default_slot_name_en")]
    pub name_en: String,
    pub node_id: String,
    #[serde(default)]
    pub spawn_node_id: String,
    #[serde(default)]
    pub input: PlayerInputBinding,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub joined_default: bool,
    #[serde(default)]
    pub color: String,
    #[serde(default = "default_marker_shape")]
    pub marker_shape: String,
    #[serde(default = "default_true")]
    pub shake_enabled: bool,
    #[serde(default = "default_respawn_delay")]
    pub respawn_delay_secs: f64,
    #[serde(default = "default_lives")]
    pub lives: u32,
    #[serde(default = "default_camera_weight")]
    pub camera_weight: f64,
    #[serde(default = "default_true")]
    pub hud_visible: bool,
}
fn default_marker_shape() -> String {
    "circle".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopCamera {
    #[serde(default = "default_camera_mode")]
    pub mode: String,
    #[serde(default = "default_split")]
    pub split_orientation: String,
    #[serde(default = "default_leash")]
    pub shared_leash_radius: f64,
    #[serde(default = "default_min_distance")]
    pub shared_min_distance: f64,
    #[serde(default = "default_smoothing")]
    pub smoothing: f64,
    #[serde(default)]
    pub split_gap: f64,
    #[serde(default = "default_true")]
    pub zoom_with_separation: bool,
}
impl Default for CoopCamera {
    fn default() -> Self {
        Self {
            mode: default_camera_mode(),
            split_orientation: default_split(),
            shared_leash_radius: default_leash(),
            shared_min_distance: default_min_distance(),
            smoothing: default_smoothing(),
            split_gap: 0.02,
            zoom_with_separation: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopHud {
    #[serde(default = "default_true")]
    pub per_player: bool,
    #[serde(default = "default_p1_anchor")]
    pub p1_anchor: String,
    #[serde(default = "default_p2_anchor")]
    pub p2_anchor: String,
    #[serde(default = "default_score_mode")]
    pub score_mode: String,
    #[serde(default = "default_true")]
    pub colorblind_markers: bool,
    #[serde(default = "default_true")]
    pub independent_shake: bool,
    #[serde(default = "default_true")]
    pub show_player_number_text: bool,
}
fn default_p1_anchor() -> String {
    "top_left".into()
}
fn default_p2_anchor() -> String {
    "top_right".into()
}
impl Default for CoopHud {
    fn default() -> Self {
        Self {
            per_player: true,
            p1_anchor: default_p1_anchor(),
            p2_anchor: default_p2_anchor(),
            score_mode: default_score_mode(),
            colorblind_markers: true,
            independent_shake: true,
            show_player_number_text: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopRules {
    #[serde(default = "default_true")]
    pub revive: bool,
    #[serde(default = "default_revive_mode")]
    pub revive_mode: String,
    #[serde(default = "default_revive_secs")]
    pub revive_seconds: f64,
    #[serde(default = "default_revive_health")]
    pub revive_health: f64,
    #[serde(default = "default_true")]
    pub shared_inventory: bool,
    #[serde(default)]
    pub friendly_fire: bool,
    #[serde(default = "default_score_mode")]
    pub score_mode: String,
    #[serde(default = "default_revive_secs")]
    pub downed_timeout_secs: f64,
}
impl Default for CoopRules {
    fn default() -> Self {
        Self {
            revive: true,
            revive_mode: default_revive_mode(),
            revive_seconds: default_revive_secs(),
            revive_health: default_revive_health(),
            shared_inventory: true,
            friendly_fire: false,
            score_mode: default_score_mode(),
            downed_timeout_secs: default_revive_secs(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopInputConfig {
    #[serde(default = "default_true")]
    pub press_to_join: bool,
    #[serde(default = "default_join_action")]
    pub join_action: String,
    #[serde(default = "default_device")]
    pub p1_device: String,
    #[serde(default = "default_device")]
    pub p2_device: String,
    #[serde(default = "default_disconnect")]
    pub disconnect_behavior: String,
    #[serde(default = "default_pause_owner")]
    pub pause_owner: String,
}
fn default_join_action() -> String {
    "start".into()
}
impl Default for CoopInputConfig {
    fn default() -> Self {
        Self {
            press_to_join: true,
            join_action: default_join_action(),
            p1_device: "keyboard".into(),
            p2_device: "gamepad".into(),
            disconnect_behavior: default_disconnect(),
            pause_owner: default_pause_owner(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopAudioConfig {
    #[serde(default = "default_listener")]
    pub listener_policy: String,
    #[serde(default = "default_true")]
    pub per_player_indicators: bool,
}
impl Default for CoopAudioConfig {
    fn default() -> Self {
        Self {
            listener_policy: default_listener(),
            per_player_indicators: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopConfig {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template_id: String,
    #[serde(default = "default_version")]
    pub template_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub variant: String,
    #[serde(default = "default_players")]
    pub max_players: u32,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub slots: Vec<PlayerSlot>,
    #[serde(default)]
    pub camera: CoopCamera,
    #[serde(default)]
    pub hud: CoopHud,
    #[serde(default)]
    pub rules: CoopRules,
    #[serde(default)]
    pub input: CoopInputConfig,
    #[serde(default)]
    pub audio: CoopAudioConfig,
    #[serde(default)]
    pub coop_save_channel: String,
    #[serde(default)]
    pub online_multiplayer: bool,
}
impl Default for CoopConfig {
    fn default() -> Self {
        Self {
            template_id: String::new(),
            template_version: COOP_TEMPLATE_VERSION,
            variant: String::new(),
            max_players: 2,
            mode: String::new(),
            slots: Vec::new(),
            camera: CoopCamera::default(),
            hud: CoopHud::default(),
            rules: CoopRules::default(),
            input: CoopInputConfig::default(),
            audio: CoopAudioConfig::default(),
            coop_save_channel: String::new(),
            online_multiplayer: false,
        }
    }
}
impl CoopConfig {
    pub fn is_default(&self) -> bool {
        self.template_id.is_empty()
            && self.variant.is_empty()
            && self.slots.is_empty()
            && self.max_players == default_players()
            && self.mode.is_empty()
            && self.camera == CoopCamera::default()
            && self.hud == CoopHud::default()
            && self.rules == CoopRules::default()
            && self.input == CoopInputConfig::default()
            && self.audio == CoopAudioConfig::default()
            && self.coop_save_channel.is_empty()
            && !self.online_multiplayer
    }
    pub fn is_active(&self) -> bool {
        !self.template_id.is_empty() || !self.slots.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopBudget {
    pub max_players: u32,
    pub max_slots: u32,
    pub max_split_viewports: u32,
    pub max_hud_markers: u32,
    pub max_audio_listeners: u32,
    pub max_lights_per_player: u32,
    pub split_frame_cost_multiplier: f64,
    pub prefer_shared_camera: bool,
}

pub fn coop_budget(preset: Preset) -> CoopBudget {
    match preset {
        Preset::Weak => CoopBudget {
            max_players: 2,
            max_slots: 2,
            max_split_viewports: 2,
            max_hud_markers: 2,
            max_audio_listeners: 1,
            max_lights_per_player: 0,
            split_frame_cost_multiplier: 2.0,
            prefer_shared_camera: true,
        },
        Preset::Balanced => CoopBudget {
            max_players: 2,
            max_slots: 2,
            max_split_viewports: 2,
            max_hud_markers: 2,
            max_audio_listeners: 1,
            max_lights_per_player: 1,
            split_frame_cost_multiplier: 1.8,
            prefer_shared_camera: false,
        },
        Preset::Ultra => CoopBudget {
            max_players: 2,
            max_slots: 2,
            max_split_viewports: 2,
            max_hud_markers: 2,
            max_audio_listeners: 1,
            max_lights_per_player: 2,
            split_frame_cost_multiplier: 1.6,
            prefer_shared_camera: false,
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopStats {
    pub preset: String,
    pub mode: String,
    pub players: usize,
    pub slots: usize,
    pub split_viewports: usize,
    pub hud_markers: usize,
    pub frame_cost_multiplier: f64,
    pub budget: CoopBudget,
    pub within_budget: bool,
    pub over: Vec<String>,
    pub weak_guidance_fa: String,
    pub weak_guidance_en: String,
}

pub fn coop_stats(project: &Project) -> CoopStats {
    let preset = crate::validate::preset_name_en(project.settings.preset).to_string();
    let budget = coop_budget(project.settings.preset);
    let c = &project.coop;
    let joined = c.slots.iter().filter(|s| s.enabled).count();
    let split = c.mode == "split" || c.camera.mode == "split_follow";
    let split_viewports = if split { joined.max(1) } else { 1 };
    let hud_markers = if c.hud.per_player { joined } else { 1 };
    let frame_cost = if split {
        budget.split_frame_cost_multiplier
    } else {
        1.0
    };
    let mut over = Vec::new();
    if c.slots.len() > budget.max_slots as usize {
        over.push(format!("slots {} > {}", c.slots.len(), budget.max_slots));
    }
    if c.max_players > budget.max_players {
        over.push(format!(
            "players {} > {}",
            c.max_players, budget.max_players
        ));
    }
    if split_viewports > budget.max_split_viewports as usize {
        over.push(format!(
            "split viewports {} > {}",
            split_viewports, budget.max_split_viewports
        ));
    }
    if hud_markers > budget.max_hud_markers as usize {
        over.push(format!(
            "HUD markers {} > {}",
            hud_markers, budget.max_hud_markers
        ));
    }
    let weak_guidance_fa = if budget.prefer_shared_camera && split {
        "حالت سبک با دونمای تقسیم‌شده حدود دو برابر کار رندر داره؛ برای سیستم ضعیف دوربین مشترک با بند توصیه می‌شه.".into()
    } else if budget.prefer_shared_camera {
        "حالت سبک با دوربین مشترک و بند فاصله سازگاره.".into()
    } else {
        "پریست فعلی از دونمای تقسیم‌شده هم پشتیبانی می‌کنه.".into()
    };
    let weak_guidance_en = if budget.prefer_shared_camera && split {
        "Weak preset with split-screen costs roughly double render work; shared camera with a leash is recommended on weak systems.".into()
    } else if budget.prefer_shared_camera {
        "Weak preset is happy with the shared camera and distance leash.".into()
    } else {
        "The current preset can afford split-screen too.".into()
    };
    CoopStats {
        preset,
        mode: if split {
            "split".into()
        } else {
            "shared".into()
        },
        players: joined,
        slots: c.slots.len(),
        split_viewports,
        hud_markers,
        frame_cost_multiplier: frame_cost,
        budget,
        within_budget: over.is_empty(),
        over,
        weak_guidance_fa,
        weak_guidance_en,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopPlayerState {
    pub id: String,
    pub joined: bool,
    pub node_id: String,
    pub score: f64,
    pub health: f64,
    pub max_health: f64,
    pub lives: u32,
    pub alive: bool,
    pub downed: bool,
    pub revive_progress_secs: f64,
    pub inventory: BTreeMap<String, u32>,
    pub position: [f64; 3],
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopSession {
    pub mode: String,
    pub score_mode: String,
    #[serde(default)]
    pub team_score: f64,
    pub shared_inventory: bool,
    pub shared_items: BTreeMap<String, u32>,
    pub friendly_fire: bool,
    pub revive: bool,
    pub revive_mode: String,
    pub revive_seconds: f64,
    pub revive_health: f64,
    pub players: BTreeMap<String, CoopPlayerState>,
}

fn node_position(scene: &Scene, id: &str) -> [f64; 3] {
    if id.is_empty() {
        return [0.0, 0.5, 0.0];
    }
    let mut pos = [0.0, 0.0, 0.0];
    let mut current = scene.nodes.iter().find(|n| n.id == id);
    let mut depth = 0;
    while let Some(n) = current {
        depth += 1;
        if depth > 32 {
            break;
        }
        for (i, p) in pos.iter_mut().enumerate() {
            *p += n.transform.position[i] * n.transform.scale[i];
        }
        current = n
            .parent_id
            .as_deref()
            .and_then(|pid| scene.nodes.iter().find(|p| p.id == pid));
    }
    pos
}

impl CoopSession {
    pub fn new(project: &Project) -> Self {
        let c = &project.coop;
        let scene = project.scenes.first();
        let mut players = BTreeMap::new();
        for s in &c.slots {
            if !s.enabled || !s.joined_default {
                continue;
            }
            let pos = scene
                .map(|sc| node_position(sc, &s.spawn_node_id))
                .unwrap_or([0.0, 0.5, 0.0]);
            players.insert(
                s.id.clone(),
                CoopPlayerState {
                    id: s.id.clone(),
                    joined: true,
                    node_id: s.node_id.clone(),
                    score: 0.0,
                    health: 100.0,
                    max_health: 100.0,
                    lives: s.lives,
                    alive: true,
                    downed: false,
                    revive_progress_secs: 0.0,
                    inventory: BTreeMap::new(),
                    position: pos,
                },
            );
        }
        Self {
            mode: if c.mode.is_empty() {
                "shared".into()
            } else {
                c.mode.clone()
            },
            score_mode: c.rules.score_mode.clone(),
            team_score: 0.0,
            shared_inventory: c.rules.shared_inventory,
            shared_items: BTreeMap::new(),
            friendly_fire: c.rules.friendly_fire,
            revive: c.rules.revive,
            revive_mode: c.rules.revive_mode.clone(),
            revive_seconds: c.rules.revive_seconds,
            revive_health: c.rules.revive_health,
            players,
        }
    }

    pub fn join_player(
        &mut self,
        project: &Project,
        slot_id: &str,
    ) -> Result<(), (String, String)> {
        let Some(slot) = project.coop.slots.iter().find(|s| s.id == slot_id) else {
            return Err((
                format!("جای بازیکن «{slot_id}» در تنظیمات دونفره نیست."),
                format!("Player slot \"{slot_id}\" is not configured for co-op."),
            ));
        };
        let pos = project
            .scenes
            .first()
            .map(|sc| node_position(sc, &slot.spawn_node_id))
            .unwrap_or([0.0, 0.5, 0.0]);
        let entry = self
            .players
            .entry(slot.id.clone())
            .or_insert_with(|| CoopPlayerState {
                id: slot.id.clone(),
                joined: true,
                node_id: slot.node_id.clone(),
                score: 0.0,
                health: 100.0,
                max_health: 100.0,
                lives: slot.lives,
                alive: true,
                downed: false,
                revive_progress_secs: 0.0,
                inventory: BTreeMap::new(),
                position: pos,
            });
        entry.joined = true;
        entry.alive = true;
        entry.downed = false;
        entry.health = entry.max_health;
        entry.position = pos;
        Ok(())
    }

    pub fn leave_player(&mut self, slot_id: &str) -> bool {
        let existed = self.players.remove(slot_id).is_some();
        if existed && self.mode == "split" {
            self.mode = "shared".into();
        }
        existed
    }

    pub fn players_subset_hash(&self, exclude: Option<&str>) -> String {
        let subset: BTreeMap<&String, &CoopPlayerState> = self
            .players
            .iter()
            .filter(|(id, _)| Some(id.as_str()) != exclude)
            .collect();
        let text = serde_json::to_string(&subset).unwrap_or_default();
        crate::hash_bytes(text.as_bytes())
    }

    pub fn add_score(&mut self, player_id: &str, amount: f64) {
        if self.score_mode == "shared" {
            self.team_score += amount;
            let total = self.team_score;
            for p in self.players.values_mut() {
                if p.joined {
                    p.score = total;
                }
            }
        } else if let Some(p) = self.players.get_mut(player_id) {
            p.score += amount;
        }
    }

    pub fn give_item(&mut self, player_id: &str, item_id: &str, count: u32) {
        if self.shared_inventory {
            *self.shared_items.entry(item_id.to_string()).or_insert(0) += count;
        } else if let Some(p) = self.players.get_mut(player_id) {
            *p.inventory.entry(item_id.to_string()).or_insert(0) += count;
        }
    }

    pub fn damage_player(&mut self, target_id: &str, amount: f64, source_id: Option<&str>) -> f64 {
        if let Some(src) = source_id {
            if src != target_id && !self.friendly_fire {
                return 0.0;
            }
        }
        let Some(p) = self.players.get_mut(target_id) else {
            return 0.0;
        };
        if !p.joined || !p.alive {
            return 0.0;
        }
        let before = p.health;
        p.health = (p.health - amount.max(0.0)).max(0.0);
        if p.health <= 0.0 {
            p.alive = false;
            if self.revive {
                if self.revive_mode == "instant" {
                    p.health = self.revive_health;
                    p.alive = true;
                    p.downed = false;
                } else {
                    p.downed = true;
                    p.revive_progress_secs = 0.0;
                }
            } else if p.lives > 0 {
                p.lives -= 1;
            }
        }
        before - p.health
    }

    pub fn revive_by(&mut self, target_id: &str, helper_id: &str) -> bool {
        if !self.revive || helper_id == target_id {
            return false;
        }
        let Some(helper) = self.players.get(helper_id) else {
            return false;
        };
        if !helper.joined || !helper.alive {
            return false;
        }
        let helper_pos = helper.position;
        let Some(p) = self.players.get_mut(target_id) else {
            return false;
        };
        if !p.downed {
            return false;
        }
        let dx = p.position[0] - helper_pos[0];
        let dz = p.position[2] - helper_pos[2];
        let dist = (dx * dx + dz * dz).sqrt();
        if dist <= 2.5 {
            p.health = self.revive_health;
            p.alive = true;
            p.downed = false;
            p.revive_progress_secs = 0.0;
            true
        } else {
            false
        }
    }

    pub fn tick(&mut self, dt: f64) {
        if !self.revive || dt <= 0.0 {
            return;
        }
        for p in self.players.values_mut() {
            if p.downed && self.revive_mode != "teammate" {
                p.revive_progress_secs += dt;
                if p.revive_progress_secs >= self.revive_seconds {
                    p.health = self.revive_health;
                    p.alive = true;
                    p.downed = false;
                    p.revive_progress_secs = 0.0;
                }
            }
        }
    }

    pub fn state_hash(&self) -> String {
        let text = serde_json::to_string(self).unwrap_or_default();
        crate::hash_bytes(text.as_bytes())
    }
}

pub const COOP_SAVE_FORMAT: &str = "triadia-coop-save-v1";

pub fn coop_save_snapshot(project: &Project, session: &CoopSession) -> Value {
    let channel = if project.coop.coop_save_channel.is_empty() {
        "coop"
    } else {
        project.coop.coop_save_channel.as_str()
    };
    let players: Vec<Value> = session
        .players
        .values()
        .map(|p| {
            json!({
                "id": p.id,
                "joined": p.joined,
                "nodeId": p.node_id,
                "score": p.score,
                "health": p.health,
                "maxHealth": p.max_health,
                "lives": p.lives,
                "alive": p.alive,
                "downed": p.downed,
                "reviveProgressSecs": p.revive_progress_secs,
                "inventory": p.inventory,
                "position": p.position,
            })
        })
        .collect();
    let slots: Vec<Value> = project
        .coop
        .slots
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "device": s.input.device,
                "gamepadId": s.input.gamepad_id,
                "pauseOwner": project.coop.input.pause_owner,
            })
        })
        .collect();
    json!({
        "format": COOP_SAVE_FORMAT,
        "version": 1,
        "channel": channel,
        "mode": session.mode,
        "scoreMode": session.score_mode,
        "teamScore": session.team_score,
        "sharedInventory": session.shared_inventory,
        "sharedItems": session.shared_items,
        "players": players,
        "slots": slots,
    })
}

pub fn load_coop_save(value: &Value) -> Result<CoopSession, (String, String)> {
    let bad = |why: &str| {
        (
            format!("فایل ذخیرهٔ دونفره سالم نیست: {why}"),
            format!("The co-op save file is invalid: {why}"),
        )
    };
    if value.get("format").and_then(Value::as_str) != Some(COOP_SAVE_FORMAT) {
        return Err(bad("format marker missing"));
    }
    let version = value.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version != 1 {
        return Err(bad("unsupported version"));
    }
    let mut players = BTreeMap::new();
    let arr = value
        .get("players")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("players list missing"))?;
    for item in arr {
        let p: CoopPlayerState =
            serde_json::from_value(item.clone()).map_err(|e| bad(&format!("player entry: {e}")))?;
        if p.id.trim().is_empty() {
            return Err(bad("player id empty"));
        }
        players.insert(p.id.clone(), p);
    }
    let mut shared_items = BTreeMap::new();
    if let Some(obj) = value.get("sharedItems").and_then(Value::as_object) {
        for (k, v) in obj {
            shared_items.insert(k.clone(), v.as_u64().unwrap_or(0) as u32);
        }
    }
    Ok(CoopSession {
        mode: value
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("shared")
            .to_string(),
        score_mode: value
            .get("scoreMode")
            .and_then(Value::as_str)
            .unwrap_or("shared")
            .to_string(),
        team_score: value
            .get("teamScore")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        shared_inventory: value
            .get("sharedInventory")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        shared_items,
        friendly_fire: false,
        revive: true,
        revive_mode: "teammate".into(),
        revive_seconds: 3.0,
        revive_health: 50.0,
        players,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopTemplateRecipe {
    pub scene: Scene,
    pub state_ui: StateUiConfig,
    pub coop: CoopConfig,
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
fn c_character() -> Component {
    Component::Character {
        speed: 4.5,
        run_speed: 7.0,
        accel: 18.0,
        jump_height: 1.6,
        gravity: 20.0,
        coyote_time: 0.12,
        jump_buffer: 0.12,
        step_offset: 0.35,
        slope_limit_deg: 45.0,
        camera_follow: false,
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

pub fn build_coop_template(
    scene_id: &str,
    project_id: &str,
    variant: &str,
    seed: u64,
) -> CoopTemplateRecipe {
    let variant = if variant == "third_person" {
        "third_person"
    } else {
        "platformer"
    };
    let sid =
        |name: &str| crate::templates::stable_id(&format!("{project_id}:coop-{variant}"), name);
    let n_ground = sid("ground");
    let n_platform_a = sid("platform-a");
    let n_platform_b = sid("platform-b");
    let n_platform_c = sid("platform-c");
    let n_spawn_1 = sid("spawn-p1");
    let n_spawn_2 = sid("spawn-p2");
    let n_p1 = sid("player-1");
    let n_p2 = sid("player-2");
    let n_star = sid("coop-star");
    let n_sun = sid("sun");
    let n_lamp = sid("lamp");
    let mut nodes = Vec::new();
    nodes.push(Node {
        id: n_ground.clone(),
        parent_id: None,
        name: "Co-op ground".into(),
        transform: Transform::at(0.0, -0.25, 0.0),
        kind: NodeKind::Platform,
        components: vec![
            c_mesh_box(30.0, 0.5, 16.0),
            c_mat("#4d8b55", 0.85, 0.05),
            c_collider([30.0, 0.5, 16.0], false, "World"),
            c_rigid("static", 1.0),
        ],
        visible: true,
        locked: false,
        tags: vec!["ground".into(), "coop_ground".into()],
    });
    for (id, name, pos, size) in [
        (
            &n_platform_a,
            "Left platform",
            [-6.5, 1.1, -1.0],
            [5.0, 0.4, 3.0],
        ),
        (
            &n_platform_b,
            "Middle platform",
            [0.0, 2.0, -3.0],
            [5.0, 0.4, 3.0],
        ),
        (
            &n_platform_c,
            "Right platform",
            [6.5, 1.1, -1.0],
            [5.0, 0.4, 3.0],
        ),
    ] {
        nodes.push(Node {
            id: id.clone(),
            parent_id: None,
            name: name.into(),
            transform: Transform::at(pos[0], pos[1], pos[2]),
            kind: NodeKind::Platform,
            components: vec![
                c_mesh_box(size[0], size[1], size[2]),
                c_mat("#8b6f4d", 0.8, 0.0),
                c_collider(size, false, "World"),
                c_rigid("static", 1.0),
            ],
            visible: true,
            locked: false,
            tags: vec!["platform".into(), "coop_platform".into()],
        });
    }
    for (id, name, pos) in [
        (&n_spawn_1, "P1 spawn", [-1.5, 0.5, 4.5]),
        (&n_spawn_2, "P2 spawn", [1.5, 0.5, 4.5]),
    ] {
        nodes.push(Node {
            id: id.clone(),
            parent_id: None,
            name: name.into(),
            transform: Transform::at(pos[0], pos[1], pos[2]),
            kind: NodeKind::Spawn,
            components: Vec::new(),
            visible: true,
            locked: false,
            tags: vec!["spawn".into()],
        });
    }
    for (id, name, pos, color, tags) in [
        (
            &n_p1,
            "Player 1",
            [-1.5, 1.0, 4.5],
            "#4dd4c6",
            vec!["player", "player1", "p1"],
        ),
        (
            &n_p2,
            "Player 2",
            [1.5, 1.0, 4.5],
            "#ffb703",
            vec!["player", "player2", "p2"],
        ),
    ] {
        nodes.push(Node {
            id: id.clone(),
            parent_id: None,
            name: name.into(),
            transform: Transform::at(pos[0], pos[1], pos[2]),
            kind: NodeKind::Character,
            components: vec![
                Component::Mesh {
                    shape: MeshShape::Capsule {
                        radius: 0.35,
                        height: 1.8,
                    },
                },
                c_mat(color, 0.6, 0.1),
                c_collider([0.7, 1.8, 0.7], false, "Player"),
                c_character(),
            ],
            visible: true,
            locked: false,
            tags: tags.into_iter().map(String::from).collect(),
        });
    }
    nodes.push(Node {
        id: n_star.clone(),
        parent_id: None,
        name: "Co-op star".into(),
        transform: Transform::at(0.0, 2.8, -3.0),
        kind: NodeKind::Collectible,
        components: vec![
            Component::Mesh {
                shape: MeshShape::Sphere { radius: 0.35 },
            },
            Component::Material {
                color: "#ffd166".into(),
                roughness: 0.25,
                metalness: 0.4,
                emissive: "#ffb703".into(),
                emissive_strength: 0.8,
                texture_asset_id: None,
                transparency: 0.0,
                uv_scale: 1.0,
            },
            c_collider([0.7, 0.7, 0.7], true, "Pickup"),
        ],
        visible: true,
        locked: false,
        tags: vec!["collectible".into(), "coop_goal".into()],
    });
    nodes.push(Node {
        id: n_sun.clone(),
        parent_id: None,
        name: "Sun".into(),
        transform: Transform::at(0.0, 8.0, 0.0),
        kind: NodeKind::Light,
        components: vec![c_light("directional", [1.0, 0.94, 0.82], 1.15, 100.0)],
        visible: true,
        locked: false,
        tags: vec!["sun".into()],
    });
    nodes.push(Node {
        id: n_lamp.clone(),
        parent_id: None,
        name: "Warm omni".into(),
        transform: Transform::at(0.0, 4.0, 2.0),
        kind: NodeKind::Light,
        components: vec![c_light("omni", [1.0, 0.8, 0.5], 1.1, 12.0)],
        visible: true,
        locked: false,
        tags: vec!["light".into()],
    });
    let scene = Scene {
        id: scene_id.to_string(),
        name_fa: "میدان دونفره".into(),
        name_en: "Co-op arena".into(),
        root_node_ids: nodes.iter().map(|n| n.id.clone()).collect(),
        nodes,
        environment: Environment::default(),
        spawn_points: vec![
            SpawnPoint {
                id: sid("spawn-point-p1"),
                name: "P1 start".into(),
                node_id: n_spawn_1.clone(),
            },
            SpawnPoint {
                id: sid("spawn-point-p2"),
                name: "P2 start".into(),
                node_id: n_spawn_2.clone(),
            },
        ],
        terrain: None,
    };
    let split = variant == "third_person";
    let slots = vec![
        PlayerSlot {
            id: "p1".into(),
            player_index: 1,
            name_fa: "بازیکن ۱".into(),
            name_en: "Player 1".into(),
            node_id: n_p1.clone(),
            spawn_node_id: n_spawn_1.clone(),
            input: PlayerInputBinding {
                device: "keyboard".into(),
                gamepad_id: 0,
                gamepad_enabled: true,
                touch_side: "none".into(),
                deadzone: 0.2,
                keyboard_bindings: default_bindings(1),
            },
            enabled: true,
            joined_default: true,
            color: default_p1_color(),
            marker_shape: "circle".into(),
            shake_enabled: true,
            respawn_delay_secs: 1.5,
            lives: 3,
            camera_weight: 1.0,
            hud_visible: true,
        },
        PlayerSlot {
            id: "p2".into(),
            player_index: 2,
            name_fa: "بازیکن ۲".into(),
            name_en: "Player 2".into(),
            node_id: n_p2.clone(),
            spawn_node_id: n_spawn_2.clone(),
            input: PlayerInputBinding {
                device: "gamepad".into(),
                gamepad_id: 1,
                gamepad_enabled: true,
                touch_side: "none".into(),
                deadzone: 0.2,
                keyboard_bindings: default_bindings(2),
            },
            enabled: true,
            joined_default: true,
            color: default_p2_color(),
            marker_shape: "triangle".into(),
            shake_enabled: true,
            respawn_delay_secs: 1.5,
            lives: 3,
            camera_weight: 1.0,
            hud_visible: true,
        },
    ];
    let coop = CoopConfig {
        template_id: COOP_TEMPLATE_ID.into(),
        template_version: COOP_TEMPLATE_VERSION,
        variant: variant.into(),
        max_players: 2,
        mode: if split {
            "split".into()
        } else {
            "shared".into()
        },
        slots,
        camera: CoopCamera {
            mode: if split {
                "split_follow".into()
            } else {
                "shared_leash".into()
            },
            split_orientation: "horizontal".into(),
            shared_leash_radius: if split { 12.0 } else { 9.0 },
            shared_min_distance: 2.0,
            smoothing: 8.0,
            split_gap: 0.02,
            zoom_with_separation: true,
        },
        hud: CoopHud::default(),
        rules: CoopRules::default(),
        input: CoopInputConfig::default(),
        audio: CoopAudioConfig::default(),
        coop_save_channel: format!("coop-{seed}"),
        online_multiplayer: false,
    };
    CoopTemplateRecipe {
        scene,
        state_ui: StateUiConfig::default(),
        coop,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoopConversion {
    pub scene: Scene,
    pub config: CoopConfig,
    pub message_fa: String,
    pub message_en: String,
}

/// Converts an existing single-player scene into local co-op by duplicating
/// its player Character node into a second player slot with its own spawn.
pub fn convert_scene_to_coop(
    project: &Project,
    mode: &str,
) -> Result<CoopConversion, (String, String)> {
    let mode = match mode {
        "shared" => "shared",
        "split" => "split",
        "" => {
            if project.coop.mode.is_empty() {
                "shared"
            } else {
                project.coop.mode.as_str()
            }
        }
        other => {
            return Err((
                format!("حالت دونفرهٔ «{other}» شناخته نشد؛ shared یا split رو انتخاب کن."),
                format!("Co-op mode \"{other}\" is not recognised; pick shared or split."),
            ))
        }
    };
    let mut scene = project.scenes.first().cloned().ok_or_else(|| {
        (
            "برای تبدیل به دونفره اول یک صحنه لازمه.".into(),
            "A scene is needed before converting to co-op.".into(),
        )
    })?;
    let source = scene
        .nodes
        .iter()
        .find(|n| {
            n.tags
                .iter()
                .any(|t| t == "player" || t == "player1" || t == "p1")
        })
        .or_else(|| scene.nodes.iter().find(|n| n.kind == NodeKind::Character))
        .cloned()
        .ok_or_else(|| {
            (
                "هیچ کاراکتر بازیکنی در صحنه نیست؛ اول یک بازیکن بذار بعد تبدیل کن.".into(),
                "No player Character node exists in the scene; add a player before converting."
                    .into(),
            )
        })?;
    let ns = format!("{}:coop-convert", project.id);
    let p2_id = crate::templates::stable_id(&ns, &format!("{}:p2", source.id));
    let spawn2_id = crate::templates::stable_id(&ns, "spawn-p2");
    let mut p2 = source.clone();
    p2.id = p2_id.clone();
    p2.name = "Player 2".into();
    p2.transform.position[0] += 1.6;
    p2.components
        .retain(|c| !matches!(c, Component::Behavior { .. }));
    for tag in ["player", "player2", "p2"] {
        if !p2.tags.iter().any(|t| t == tag) {
            p2.tags.push(tag.into());
        }
    }
    if source.tags.iter().any(|t| t == "player1" || t == "p1")
        && !source.tags.iter().any(|t| t == "player1")
    {
        if let Some(n) = scene.nodes.iter_mut().find(|n| n.id == source.id) {
            n.tags.push("player1".into());
        }
    }
    if !scene.nodes.iter().any(|n| n.id == p2_id) {
        if scene.root_node_ids.contains(&source.id) {
            scene.root_node_ids.push(p2_id.clone());
        }
        scene.nodes.push(p2);
    }
    if !scene.nodes.iter().any(|n| n.id == spawn2_id) {
        scene.nodes.push(Node {
            id: spawn2_id.clone(),
            parent_id: None,
            name: "P2 spawn".into(),
            transform: Transform::at(
                source.transform.position[0] + 1.6,
                0.5,
                source.transform.position[2],
            ),
            kind: NodeKind::Spawn,
            components: Vec::new(),
            visible: true,
            locked: false,
            tags: vec!["spawn".into(), "spawn-p2".into()],
        });
        if !scene.root_node_ids.contains(&spawn2_id) {
            scene.root_node_ids.push(spawn2_id.clone());
        }
    }
    if !scene.spawn_points.iter().any(|sp| sp.node_id == spawn2_id) {
        scene.spawn_points.push(SpawnPoint {
            id: crate::templates::stable_id(&ns, "spawn-point-p2"),
            name: "P2 start".into(),
            node_id: spawn2_id.clone(),
        });
    }
    let p1_spawn = scene
        .spawn_points
        .iter()
        .find(|sp| sp.node_id != spawn2_id)
        .map(|sp| sp.node_id.clone())
        .unwrap_or_else(|| source.id.clone());
    let mut cfg = project.coop.clone();
    if cfg.slots.is_empty() {
        cfg.slots = vec![
            PlayerSlot {
                id: "p1".into(),
                player_index: 1,
                name_fa: "بازیکن ۱".into(),
                name_en: "Player 1".into(),
                node_id: source.id.clone(),
                spawn_node_id: p1_spawn,
                input: PlayerInputBinding {
                    device: "keyboard".into(),
                    gamepad_id: 0,
                    gamepad_enabled: true,
                    touch_side: "none".into(),
                    deadzone: 0.2,
                    keyboard_bindings: default_bindings(1),
                },
                enabled: true,
                joined_default: true,
                color: default_p1_color(),
                marker_shape: "circle".into(),
                shake_enabled: true,
                respawn_delay_secs: 1.5,
                lives: 3,
                camera_weight: 1.0,
                hud_visible: true,
            },
            PlayerSlot {
                id: "p2".into(),
                player_index: 2,
                name_fa: "بازیکن ۲".into(),
                name_en: "Player 2".into(),
                node_id: p2_id.clone(),
                spawn_node_id: spawn2_id.clone(),
                input: PlayerInputBinding {
                    device: "gamepad".into(),
                    gamepad_id: 1,
                    gamepad_enabled: true,
                    touch_side: "none".into(),
                    deadzone: 0.2,
                    keyboard_bindings: default_bindings(2),
                },
                enabled: true,
                joined_default: true,
                color: default_p2_color(),
                marker_shape: "triangle".into(),
                shake_enabled: true,
                respawn_delay_secs: 1.5,
                lives: 3,
                camera_weight: 1.0,
                hud_visible: true,
            },
        ];
    } else {
        if let Some(p2slot) = cfg.slots.iter_mut().find(|s| s.id == "p2") {
            p2slot.node_id = p2_id.clone();
            p2slot.spawn_node_id = spawn2_id.clone();
        }
        if let Some(p1slot) = cfg.slots.iter_mut().find(|s| s.id == "p1") {
            if p1slot.node_id.is_empty() {
                p1slot.node_id = source.id.clone();
            }
            if p1slot.spawn_node_id.is_empty() {
                p1slot.spawn_node_id = p1_spawn;
            }
        }
    }
    cfg.max_players = 2;
    cfg.mode = mode.into();
    cfg.variant = "converted".into();
    if cfg.template_id.is_empty() {
        cfg.template_id = COOP_TEMPLATE_ID.into();
    }
    cfg.template_version = cfg.template_version.max(COOP_TEMPLATE_VERSION);
    cfg.camera.mode = if mode == "split" {
        "split_follow".into()
    } else {
        "shared_leash".into()
    };
    cfg.online_multiplayer = false;
    Ok(CoopConversion {
        scene,
        config: cfg,
        message_fa: "صحنه به حالت دونفرهٔ محلی تبدیل شد؛ بازیکن دوم و نقطهٔ شروعش اضافه شدند.".into(),
        message_en: "Scene converted to local co-op; player 2 and a second spawn were added."
            .into(),
    })
}

pub fn validate_coop(project: &Project) -> Vec<ValidationIssue> {
    let mut out = Vec::new();
    let cfg = &project.coop;
    if cfg.is_default() {
        return out;
    }
    let issue =
        |code: &str, sev: IssueSeverity, path: String, fa: String, en: String| ValidationIssue {
            severity: sev,
            code: code.into(),
            node_id: None,
            path,
            message_fa: fa,
            message_en: en,
        };
    let nodes: BTreeMap<&str, &Node> = project
        .scenes
        .first()
        .map(|s| s.nodes.iter().map(|n| (n.id.as_str(), n)).collect())
        .unwrap_or_default();
    if cfg.template_version > 99 {
        out.push(issue(
            "COOP_TEMPLATE_VERSION",
            IssueSeverity::Error,
            "coop.templateVersion".into(),
            "نسخهٔ قالب دونفره نمی‌تونه بیشتر از ۹۹ باشه.".into(),
            "Co-op template version cannot exceed 99.".into(),
        ));
    }
    if cfg.online_multiplayer {
        out.push(issue(
            "COOP_ONLINE_OUT_OF_SCOPE",
            IssueSeverity::Error,
            "coop.onlineMultiplayer".into(),
            "شبکهٔ آنلاین در این مرحله نیست؛ فقط دونفرهٔ محلی روی یک دستگاه پشتیبانی می‌شه.".into(),
            "Online networking is out of scope for this stage; only local same-device co-op is supported.".into(),
        ));
    }
    if !COOP_MODES.contains(&cfg.mode.as_str()) {
        out.push(issue(
            "COOP_CONFIG",
            IssueSeverity::Error,
            "coop.mode".into(),
            format!("حالت دونفره «{}» باید shared یا split باشه.", cfg.mode),
            format!("Co-op mode \"{}\" must be shared or split.", cfg.mode),
        ));
    }
    if cfg.max_players < 1 || cfg.max_players > 4 {
        out.push(issue(
            "COOP_CONFIG",
            IssueSeverity::Error,
            "coop.maxPlayers".into(),
            "حداکثر بازیکن باید بین ۱ تا ۴ باشه.".into(),
            "Max players must be between 1 and 4.".into(),
        ));
    }
    let mut ids = BTreeSet::new();
    let mut keyboards = 0usize;
    let mut gamepads: BTreeMap<i32, usize> = BTreeMap::new();
    let mut touch = BTreeMap::new();
    let mut colors: Vec<(String, String, String)> = Vec::new();
    for (i, s) in cfg.slots.iter().enumerate() {
        let p = format!("coop.slots[{i}]");
        if s.id.trim().is_empty() || !ids.insert(s.id.as_str()) {
            out.push(issue(
                "COOP_SLOT",
                IssueSeverity::Error,
                format!("{p}.id"),
                "شناسهٔ جای بازیکن خالی یا تکراریه.".into(),
                "Player slot id is empty or duplicated.".into(),
            ));
        }
        if s.name_fa.trim().is_empty() || s.name_en.trim().is_empty() {
            out.push(issue(
                "COOP_SLOT",
                IssueSeverity::Error,
                format!("{p}.name"),
                "هر جای بازیکن باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Every player slot needs Persian and English names.".into(),
            ));
        }
        if s.player_index < 1 || s.player_index > cfg.max_players {
            out.push(issue(
                "COOP_SLOT",
                IssueSeverity::Error,
                format!("{p}.playerIndex"),
                format!(
                    "شمارهٔ بازیکن «{}» بیرون محدودهٔ ۱ تا {} است.",
                    s.player_index, cfg.max_players
                ),
                format!(
                    "Player index {} is outside 1..={}.",
                    s.player_index, cfg.max_players
                ),
            ));
        }
        match nodes.get(s.node_id.as_str()) {
            Some(n) if matches!(n.kind, NodeKind::Character) => {}
            _ => out.push(issue(
                "COOP_ACTOR",
                IssueSeverity::Error,
                format!("{p}.nodeId"),
                format!(
                    "بازیکن «{}» به کاراکتر ناموجود «{}» اشاره می‌کنه.",
                    s.id, s.node_id
                ),
                format!(
                    "Slot \"{}\" points to missing Character node \"{}\".",
                    s.id, s.node_id
                ),
            )),
        }
        if s.spawn_node_id.is_empty() || !nodes.contains_key(s.spawn_node_id.as_str()) {
            out.push(issue(
                "COOP_SPAWN",
                IssueSeverity::Error,
                format!("{p}.spawnNodeId"),
                format!("نقطهٔ شروع بازیکن «{}» در صحنه نیست.", s.id),
                format!("Spawn node for slot \"{}\" is missing in the scene.", s.id),
            ));
        }
        let inp = &s.input;
        if !DEVICE_KINDS.contains(&inp.device.as_str()) {
            out.push(issue(
                "COOP_INPUT",
                IssueSeverity::Error,
                format!("{p}.input.device"),
                format!("دستگاه «{}» برای بازیکن «{}» شناخته نشد.", inp.device, s.id),
                format!(
                    "Device \"{}\" for slot \"{}\" is not recognised.",
                    inp.device, s.id
                ),
            ));
        }
        if !(0..=3).contains(&inp.gamepad_id) {
            out.push(issue(
                "COOP_INPUT",
                IssueSeverity::Error,
                format!("{p}.input.gamepadId"),
                "شمارهٔ دسته باید بین ۰ تا ۳ باشه.".into(),
                "Gamepad id must be between 0 and 3.".into(),
            ));
        }
        if !(0.0..=0.9).contains(&inp.deadzone) {
            out.push(issue(
                "COOP_INPUT",
                IssueSeverity::Error,
                format!("{p}.input.deadzone"),
                "ناحیهٔ مردهٔ دسته باید بین ۰ تا ۰٫۹ باشه.".into(),
                "Gamepad deadzone must be between 0 and 0.9.".into(),
            ));
        }
        if !["none", "left", "right"].contains(&inp.touch_side.as_str()) {
            out.push(issue(
                "COOP_INPUT",
                IssueSeverity::Error,
                format!("{p}.input.touchSide"),
                "سمت لمسی باید none، left یا right باشه.".into(),
                "Touch side must be none, left or right.".into(),
            ));
        }
        for (action, key) in &inp.keyboard_bindings {
            if !ACTIONS.contains(&action.as_str()) || key.trim().is_empty() {
                out.push(issue(
                    "COOP_INPUT",
                    IssueSeverity::Error,
                    format!("{p}.input.keyboardBindings.{action}"),
                    format!("کلیدبندی «{action}» برای بازیکن «{}» نامعتبره.", s.id),
                    format!("Key binding \"{action}\" for slot \"{}\" is invalid.", s.id),
                ));
            }
        }
        if s.enabled {
            if inp.device == "keyboard" {
                keyboards += 1;
            }
            if inp.device == "gamepad" && inp.gamepad_enabled {
                *gamepads.entry(inp.gamepad_id).or_insert(0) += 1;
            }
            if inp.device == "touch_left" || inp.device == "touch_right" {
                *touch.entry(inp.device.clone()).or_insert(0usize) += 1;
            }
        }
        if s.color.len() != 7 || !s.color.starts_with('#') {
            out.push(issue(
                "COOP_ACCESSIBILITY",
                IssueSeverity::Error,
                format!("{p}.color"),
                format!(
                    "رنگ نشانگر بازیکن «{}» باید کد شش‌رقمی مثل #4dd4c6 باشه.",
                    s.id
                ),
                format!(
                    "Marker colour for slot \"{}\" must be a 6-digit hex colour like #4dd4c6.",
                    s.id
                ),
            ));
        }
        if !MARKER_SHAPES.contains(&s.marker_shape.as_str()) {
            out.push(issue(
                "COOP_ACCESSIBILITY",
                IssueSeverity::Error,
                format!("{p}.markerShape"),
                format!(
                    "شکل نشانگر «{}» باید circle یا triangle باشه.",
                    s.marker_shape
                ),
                format!(
                    "Marker shape \"{}\" must be circle or triangle.",
                    s.marker_shape
                ),
            ));
        }
        if !(1..=9).contains(&s.lives)
            || !(0.0..=10.0).contains(&s.respawn_delay_secs)
            || !(0.1..=5.0).contains(&s.camera_weight)
        {
            out.push(issue(
                "COOP_SLOT",
                IssueSeverity::Error,
                format!("{p}.lives"),
                format!(
                    "جان، تأخیر شروع دوباره یا وزن دوربین بازیکن «{}» نامعتبره.",
                    s.id
                ),
                format!(
                    "Lives, respawn delay or camera weight for slot \"{}\" is invalid.",
                    s.id
                ),
            ));
        }
        if s.enabled {
            colors.push((s.id.clone(), s.color.clone(), s.marker_shape.clone()));
        }
    }
    if keyboards > 1 {
        out.push(issue(
            "COOP_DEVICE_CONFLICT",
            IssueSeverity::Error,
            "coop.slots".into(),
            "دو بازیکن نمی‌تونن هم‌زمان فقط با یک کیبورد کنترل بشن؛ برای دومی دسته یا نیمهٔ لمسی انتخاب کن.".into(),
            "Two players cannot share the keyboard device; give the second player a gamepad or touch half.".into(),
        ));
    }
    for (gid, count) in gamepads {
        if count > 1 {
            out.push(issue(
                "COOP_DEVICE_CONFLICT",
                IssueSeverity::Error,
                "coop.slots".into(),
                format!("دستهٔ شمارهٔ {gid} به دو بازیکن داده شده."),
                format!("Gamepad id {gid} is assigned to both players."),
            ));
        }
    }
    for (side, count) in touch {
        if count > 1 {
            out.push(issue(
                "COOP_DEVICE_CONFLICT",
                IssueSeverity::Error,
                "coop.slots".into(),
                format!("نیمهٔ لمسی «{side}» به دو بازیکن داده شده."),
                format!("Touch half \"{side}\" is assigned to both players."),
            ));
        }
    }
    if colors.len() >= 2 {
        for a in 0..colors.len() {
            for b in (a + 1)..colors.len() {
                if colors[a].1.eq_ignore_ascii_case(&colors[b].1) || colors[a].2 == colors[b].2 {
                    out.push(issue(
                        "COOP_ACCESSIBILITY",
                        IssueSeverity::Error,
                        "coop.slots".into(),
                        format!(
                            "نشانگر بازیکن‌های «{}» و «{}» رنگ یا شکل یکسان دارند؛ برای کنتراست و کوررنگی باید رنگ و شکل جدا باشه.",
                            colors[a].0, colors[b].0
                        ),
                        format!(
                            "Slots \"{}\" and \"{}\" share a marker colour or shape; colourblind-safe markers need distinct colour and shape.",
                            colors[a].0, colors[b].0
                        ),
                    ));
                }
            }
        }
    }
    let cam = &cfg.camera;
    if !COOP_CAMERA_MODES.contains(&cam.mode.as_str())
        || !SPLIT_ORIENTATIONS.contains(&cam.split_orientation.as_str())
        || !cam.shared_leash_radius.is_finite()
        || !(2.0..=40.0).contains(&cam.shared_leash_radius)
        || !cam.shared_min_distance.is_finite()
        || cam.shared_min_distance < 0.0
        || cam.shared_min_distance > cam.shared_leash_radius
        || !cam.smoothing.is_finite()
        || !(0.5..=30.0).contains(&cam.smoothing)
        || !(0.0..=0.2).contains(&cam.split_gap)
    {
        out.push(issue(
            "COOP_CAMERA",
            IssueSeverity::Error,
            "coop.camera".into(),
            "حالت دوربین، جهت تقسیم صفحه یا شعاع بند دونفره نامعتبره.".into(),
            "Co-op camera mode, split orientation or leash radius is invalid.".into(),
        ));
    }
    if matches!(cam.mode.as_str(), "shared_leash") {
        let positions: Vec<[f64; 3]> = cfg
            .slots
            .iter()
            .filter(|s| s.enabled)
            .map(|s| node_position(&project.scenes[0], &s.spawn_node_id))
            .collect();
        if positions.len() >= 2 {
            let d = ((positions[0][0] - positions[1][0]).powi(2)
                + (positions[0][1] - positions[1][1]).powi(2)
                + (positions[0][2] - positions[1][2]).powi(2))
            .sqrt();
            if d > cam.shared_leash_radius {
                out.push(issue(
                    "COOP_LEASH",
                    IssueSeverity::Error,
                    "coop.camera.sharedLeashRadius".into(),
                    format!(
                        "فاصلهٔ شروع دو بازیکن {d:.1} متر از بند دوربین {:.1} متر بیشتره؛ دوربین مشترک نمی‌تواند هر دو را کادر کند.",
                        cam.shared_leash_radius
                    ),
                    format!(
                        "Player spawns are {d:.1} m apart, beyond the {:.1} m leash; the shared camera cannot frame both.",
                        cam.shared_leash_radius
                    ),
                ));
            }
        }
    }
    if !COOP_HUD_ANCHORS.contains(&cfg.hud.p1_anchor.as_str())
        || !COOP_HUD_ANCHORS.contains(&cfg.hud.p2_anchor.as_str())
        || cfg.hud.p1_anchor == cfg.hud.p2_anchor
        || !SCORE_MODES.contains(&cfg.hud.score_mode.as_str())
    {
        out.push(issue(
            "COOP_HUD",
            IssueSeverity::Error,
            "coop.hud".into(),
            "جای HUD دو بازیکن باید جدا و معتبر باشه و حالت امتیاز معتبر باشه.".into(),
            "Per-player HUD anchors must be distinct and valid, and the score mode must be recognised.".into(),
        ));
    }
    let r = &cfg.rules;
    if !REVIVE_MODES.contains(&r.revive_mode.as_str())
        || !(0.5..=30.0).contains(&r.revive_seconds)
        || !(1.0..=100.0).contains(&r.revive_health)
        || !(0.5..=60.0).contains(&r.downed_timeout_secs)
        || !SCORE_MODES.contains(&r.score_mode.as_str())
        || r.score_mode != cfg.hud.score_mode
    {
        out.push(issue(
            "COOP_RULES",
            IssueSeverity::Error,
            "coop.rules".into(),
            "قوانین زنده‌کردن یا حالت امتیاز دونفره نامعتبر یا ناهماهنگه.".into(),
            "Co-op revive rules or score mode are invalid or disagree with the HUD.".into(),
        ));
    }
    let inp = &cfg.input;
    if !DISCONNECT_RULES.contains(&inp.disconnect_behavior.as_str())
        || !PAUSE_OWNERS.contains(&inp.pause_owner.as_str())
        || inp.join_action.trim().is_empty()
        || !DEVICE_KINDS.contains(&inp.p1_device.as_str())
        || !DEVICE_KINDS.contains(&inp.p2_device.as_str())
    {
        out.push(issue(
            "COOP_INPUT",
            IssueSeverity::Error,
            "coop.input".into(),
            "قانون قطع دستگاه، مالک مکث یا دستگاه‌های پیش‌فرض دونفره نامعتبره.".into(),
            "Disconnect rule, pause owner or default co-op devices are invalid.".into(),
        ));
    }
    if !LISTENER_POLICIES.contains(&cfg.audio.listener_policy.as_str()) {
        out.push(issue(
            "COOP_AUDIO",
            IssueSeverity::Error,
            "coop.audio.listenerPolicy".into(),
            "سیاست شنوندهٔ صدا در دونفره نامعتبره.".into(),
            "Co-op audio listener policy is invalid.".into(),
        ));
    }
    if (cfg.mode == "split" || cfg.camera.mode == "split_follow")
        && project.settings.preset == Preset::Weak
    {
        out.push(issue(
            "COOP_SPLIT_WEAK_WARNING",
            IssueSeverity::Warning,
            "coop.mode".into(),
            "دونمای تقسیم‌شده در حالت سبک حدود دو برابر رندر می‌خواد؛ حالت سبک دوربین مشترک با بند را توصیه می‌کند.".into(),
            "Split-screen under the weak preset costs about double render work; shared camera with a leash is recommended.".into(),
        ));
    }
    let stats = coop_stats(project);
    for over in &stats.over {
        out.push(issue(
            "COOP_BUDGET",
            IssueSeverity::Warning,
            "coop".into(),
            format!("بودجهٔ دونفرهٔ حالت سبک رد شد: {over}"),
            format!("Co-op exceeds the weak-preset budget: {over}"),
        ));
    }
    out
}

pub fn coop_validation_report(project: &Project) -> Value {
    let issues = validate_coop(project);
    let valid = !issues.iter().any(|i| i.severity == IssueSeverity::Error);
    let stats = coop_stats(project);
    let mut session = CoopSession::new(project);
    let p1_before = session.players_subset_hash(Some("p2"));
    let left = session.leave_player("p2");
    let p1_after = session.players_subset_hash(Some("p2"));
    let drop_ok = !left || p1_before == p1_after;
    json!({
        "valid": valid,
        "issues": issues,
        "stats": stats,
        "dropoutPreservesRemaining": drop_ok,
        "messageFa": if valid {
            "تنظیمات دونفره سالم‌اند؛ جای بازیکن‌ها، دستگاه‌ها، دوربین، HUD و قوانین بررسی شدند."
        } else {
            "تنظیمات دونفره ایراد داره؛ پیام‌های کنار هر مورد رو ببین و درستش کن."
        },
        "messageEn": if valid {
            "Co-op setup is valid; slots, devices, camera, HUD and rules were checked."
        } else {
            "Co-op setup has problems; check the fa/en messages next to each issue."
        },
    })
}

pub fn coop_library() -> Value {
    json!({
        "templateId": COOP_TEMPLATE_ID,
        "templateVersion": COOP_TEMPLATE_VERSION,
        "variants": [{
            "id": "platformer",
            "nameFa": "پلتفرمر دونفره",
            "nameEn": "Platformer co-op",
            "summaryFa": "میدان با سه سکو، دو بازیکن، دوربین مشترک با بند ۹ متری، HUD جدا، زنده‌کردن هم‌تیمی و کیف مشترک.",
            "summaryEn": "Arena with three platforms, two players, shared camera leash 9 m, separate HUD, teammate revive and shared inventory."
        }, {
            "id": "third_person",
            "nameFa": "سه‌بعدی دونفره",
            "nameEn": "Third-person co-op",
            "summaryFa": "میدان باز با دونمای افقی، دوربین دنبال‌کنندهٔ هر بازیکن و امتیاز جداگانه.",
            "summaryEn": "Open arena with horizontal split-screen, per-player follow camera and individual score."
        }],
        "modes": COOP_MODES,
        "splitOrientations": SPLIT_ORIENTATIONS,
        "cameraModes": COOP_CAMERA_MODES,
        "devices": DEVICE_KINDS,
        "scoreModes": SCORE_MODES,
        "reviveModes": REVIVE_MODES,
        "disconnectRules": DISCONNECT_RULES,
        "pauseOwners": PAUSE_OWNERS,
        "listenerPolicies": LISTENER_POLICIES,
        "hudAnchors": COOP_HUD_ANCHORS,
        "actions": ACTIONS,
        "markerShapes": MARKER_SHAPES,
        "saveFormat": COOP_SAVE_FORMAT,
        "onlineMultiplayer": false,
        "budgets": {
            "weak": coop_budget(Preset::Weak),
            "balanced": coop_budget(Preset::Balanced),
            "ultra": coop_budget(Preset::Ultra),
        },
        "accessibility": {
            "colorblindMarkers": true,
            "independentShake": true,
            "markerShapes": MARKER_SHAPES
        },
        "edgeCases": {
            "p2LeavesMidLevel": "Remaining player state hash stays equal; camera falls back to shared/single and HUD hides P2.",
            "deviceUnplugged": "Disconnect behavior drop_to_single/pause/keep_slot; P2 falls back to keyboard arrows if configured.",
            "pauseOwnership": "pause_owner host means only P1 can pause; any allows either player."
        },
        "godotMapping": {
            "players": "Two CharacterBody3D nodes driven by CoopRuntime with separate InputMap actions p1_* and p2_*",
            "split": "SubViewportContainer + SubViewport(shared world_3d) + Camera3D per player",
            "shared": "Single Camera3D framing weighted midpoint with separation zoom clamp and leash radius",
            "hud": "Per-player CanvasLayer labels with colourblind-safe shape marker and player number text",
            "audio": "Single AudioListener3D policy shared_mix/focus_p1/focus_active",
            "save": "triadia-coop-save-v1 JSON channel with per-player score/health/inventory/position"
        },
    })
}
