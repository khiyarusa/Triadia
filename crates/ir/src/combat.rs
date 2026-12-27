//! Stage 19 combat: health/armor, damage types & resistances, weapons,
//! feedback/accessibility, death/loot hooks, pickups and the Rust balance
//! sheet that mirrors the generated Godot combat runtime math.

use crate::types::Project;
use crate::validate::{IssueSeverity, ValidationIssue};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const WEAPON_KINDS: [&str; 4] = ["melee", "hitscan", "projectile", "bow"];
pub const PICKUP_KINDS: [&str; 3] = ["health", "ammo", "weapon"];
pub const FEEDBACK_INTENSITIES: [&str; 3] = ["family", "reduced", "off"];
pub const WEAPON_PRESETS: [&str; 4] = ["pistol", "rifle", "sword", "bow"];
pub const BUILTIN_DAMAGE_TYPES: [(&str, &str, &str, &str); 4] = [
    ("physical", "فیزیکی", "Physical", "#d9dde2"),
    ("fire", "آتش", "Fire", "#ff7a3d"),
    ("ice", "یخ", "Ice", "#5ec8ff"),
    ("energy", "انرژی", "Energy", "#c77dff"),
];

fn default_true() -> bool {
    true
}
fn default_max_hp() -> f64 {
    100.0
}
fn default_respawn_secs() -> f64 {
    2.0
}
fn default_regen_delay() -> f64 {
    5.0
}
fn default_invuln() -> f64 {
    0.5
}
fn default_damage_type() -> String {
    "physical".into()
}
fn default_color() -> String {
    "#d9dde2".into()
}
fn default_multiplier() -> f64 {
    1.0
}
fn default_weapon_kind() -> String {
    "hitscan".into()
}
fn default_weapon_damage() -> f64 {
    12.0
}
fn default_crit_chance() -> f64 {
    0.1
}
fn default_crit_mult() -> f64 {
    1.5
}
fn default_fire_rate() -> f64 {
    3.0
}
fn default_range() -> f64 {
    35.0
}
fn default_recoil_recovery() -> f64 {
    16.0
}
fn default_ammo_cap() -> u32 {
    12
}
fn default_reserve_ammo() -> u32 {
    48
}
fn default_reload() -> f64 {
    1.2
}
fn default_projectile_speed() -> f64 {
    30.0
}
fn default_swing_arc() -> f64 {
    90.0
}
fn default_hitstop() -> f64 {
    0.04
}
fn default_shake_strength() -> f64 {
    0.35
}
fn default_shake_secs() -> f64 {
    0.18
}
fn default_flash_secs() -> f64 {
    0.12
}
fn default_intensity() -> String {
    "family".into()
}
fn default_death_anim_secs() -> f64 {
    1.2
}
fn default_target_tag() -> String {
    "enemy".into()
}
fn default_pickup_kind() -> String {
    "health".into()
}
fn default_chance() -> f64 {
    1.0
}
fn default_amount() -> f64 {
    25.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HealthConfig {
    #[serde(default = "default_max_hp")]
    pub max_hp: f64,
    #[serde(default)]
    pub armor: f64,
    #[serde(default)]
    pub regen_per_sec: f64,
    #[serde(default = "default_regen_delay")]
    pub regen_delay_secs: f64,
    #[serde(default = "default_respawn_secs")]
    pub respawn_secs: f64,
    #[serde(default = "default_true")]
    pub respawn_full_health: bool,
    #[serde(default = "default_invuln")]
    pub invulnerability_secs: f64,
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            max_hp: default_max_hp(),
            armor: 0.0,
            regen_per_sec: 0.0,
            regen_delay_secs: default_regen_delay(),
            respawn_secs: default_respawn_secs(),
            respawn_full_health: true,
            invulnerability_secs: default_invuln(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DamageTypeDef {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default = "default_color")]
    pub color: String,
}

pub fn default_damage_types() -> Vec<DamageTypeDef> {
    BUILTIN_DAMAGE_TYPES
        .iter()
        .map(|(id, fa, en, color)| DamageTypeDef {
            id: (*id).into(),
            name_fa: (*fa).into(),
            name_en: (*en).into(),
            color: (*color).into(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResistanceDef {
    pub id: String,
    #[serde(default = "default_target_tag")]
    pub target_tag: String,
    #[serde(default = "default_damage_type")]
    pub damage_type: String,
    #[serde(default = "default_multiplier")]
    pub multiplier: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeaponDef {
    pub id: String,
    #[serde(default)]
    pub preset: String,
    #[serde(default)]
    pub name_fa: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default = "default_weapon_kind")]
    pub kind: String,
    #[serde(default = "default_damage_type")]
    pub damage_type: String,
    #[serde(default = "default_weapon_damage")]
    pub damage: f64,
    #[serde(default = "default_crit_chance")]
    pub crit_chance: f64,
    #[serde(default = "default_crit_mult")]
    pub crit_multiplier: f64,
    #[serde(default = "default_fire_rate")]
    pub fire_rate: f64,
    #[serde(default = "default_range")]
    pub range: f64,
    #[serde(default)]
    pub spread_deg: f64,
    #[serde(default)]
    pub recoil_pitch_deg: f64,
    #[serde(default = "default_recoil_recovery")]
    pub recoil_recovery_deg: f64,
    #[serde(default = "default_ammo_cap")]
    pub ammo_capacity: u32,
    #[serde(default = "default_reserve_ammo")]
    pub reserve_ammo: u32,
    #[serde(default = "default_reload")]
    pub reload_secs: f64,
    #[serde(default = "default_projectile_speed")]
    pub projectile_speed: f64,
    #[serde(default)]
    pub projectile_gravity: f64,
    #[serde(default = "default_swing_arc")]
    pub swing_arc_deg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound_asset_id: Option<String>,
}

pub fn weapon_preset(preset: &str) -> Option<WeaponDef> {
    let base = |id: &str, preset: &str, fa: &str, en: &str| WeaponDef {
        id: id.into(),
        preset: preset.into(),
        name_fa: fa.into(),
        name_en: en.into(),
        kind: default_weapon_kind(),
        damage_type: "physical".into(),
        damage: default_weapon_damage(),
        crit_chance: default_crit_chance(),
        crit_multiplier: default_crit_mult(),
        fire_rate: default_fire_rate(),
        range: default_range(),
        spread_deg: 1.2,
        recoil_pitch_deg: 2.0,
        recoil_recovery_deg: default_recoil_recovery(),
        ammo_capacity: default_ammo_cap(),
        reserve_ammo: default_reserve_ammo(),
        reload_secs: default_reload(),
        projectile_speed: default_projectile_speed(),
        projectile_gravity: 0.0,
        swing_arc_deg: default_swing_arc(),
        model_asset_id: None,
        sound_asset_id: None,
    };
    match preset {
        "pistol" => Some(WeaponDef {
            damage: 16.0,
            crit_chance: 0.15,
            crit_multiplier: 1.75,
            fire_rate: 3.0,
            range: 40.0,
            spread_deg: 1.2,
            recoil_pitch_deg: 2.2,
            ammo_capacity: 12,
            reserve_ammo: 48,
            reload_secs: 1.1,
            ..base("pistol", "pistol", "کلت", "Pistol")
        }),
        "rifle" => Some(WeaponDef {
            damage: 9.0,
            crit_chance: 0.1,
            crit_multiplier: 1.6,
            fire_rate: 8.0,
            range: 55.0,
            spread_deg: 2.4,
            recoil_pitch_deg: 1.4,
            recoil_recovery_deg: 20.0,
            ammo_capacity: 30,
            reserve_ammo: 120,
            reload_secs: 1.8,
            ..base("rifle", "rifle", "تفنگ خودکار", "Rifle")
        }),
        "sword" => Some(WeaponDef {
            kind: "melee".into(),
            damage: 28.0,
            crit_chance: 0.2,
            crit_multiplier: 2.0,
            fire_rate: 1.4,
            range: 2.4,
            spread_deg: 0.0,
            recoil_pitch_deg: 0.0,
            recoil_recovery_deg: 0.0,
            ammo_capacity: 0,
            reserve_ammo: 0,
            reload_secs: 0.0,
            projectile_speed: 0.0,
            projectile_gravity: 0.0,
            swing_arc_deg: 100.0,
            ..base("sword", "sword", "شمشیر", "Sword")
        }),
        "bow" => Some(WeaponDef {
            kind: "bow".into(),
            damage: 42.0,
            crit_chance: 0.25,
            crit_multiplier: 2.0,
            fire_rate: 0.85,
            range: 60.0,
            spread_deg: 0.4,
            recoil_pitch_deg: 0.8,
            recoil_recovery_deg: 12.0,
            ammo_capacity: 1,
            reserve_ammo: 16,
            reload_secs: 0.75,
            projectile_speed: 34.0,
            projectile_gravity: 9.8,
            swing_arc_deg: 0.0,
            ..base("bow", "bow", "کمان", "Bow")
        }),
        _ => None,
    }
}

pub fn preset_weapons() -> Vec<WeaponDef> {
    WEAPON_PRESETS
        .iter()
        .filter_map(|p| weapon_preset(p))
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackConfig {
    #[serde(default = "default_hitstop")]
    pub hitstop_secs: f64,
    #[serde(default = "default_shake_strength")]
    pub shake_strength: f64,
    #[serde(default = "default_shake_secs")]
    pub shake_secs: f64,
    #[serde(default = "default_flash_secs")]
    pub flash_secs: f64,
    #[serde(default = "default_true")]
    pub damage_numbers: bool,
    #[serde(default = "default_true")]
    pub shake_enabled: bool,
    #[serde(default = "default_true")]
    pub flash_enabled: bool,
    #[serde(default = "default_intensity")]
    pub intensity: String,
}

impl Default for FeedbackConfig {
    fn default() -> Self {
        Self {
            hitstop_secs: default_hitstop(),
            shake_strength: default_shake_strength(),
            shake_secs: default_shake_secs(),
            flash_secs: default_flash_secs(),
            damage_numbers: true,
            shake_enabled: true,
            flash_enabled: true,
            intensity: default_intensity(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LootDropDef {
    pub id: String,
    #[serde(default = "default_target_tag")]
    pub target_tag: String,
    #[serde(default = "default_pickup_kind")]
    pub pickup_kind: String,
    #[serde(default = "default_amount")]
    pub amount: f64,
    #[serde(default)]
    pub weapon_id: String,
    #[serde(default = "default_chance")]
    pub chance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeathConfig {
    #[serde(default = "default_true")]
    pub ragdoll_stub: bool,
    #[serde(default = "default_death_anim_secs")]
    pub death_anim_secs: f64,
    #[serde(default = "default_true")]
    pub respawn_enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loot_drops: Vec<LootDropDef>,
}

impl Default for DeathConfig {
    fn default() -> Self {
        Self {
            ragdoll_stub: true,
            death_anim_secs: default_death_anim_secs(),
            respawn_enabled: true,
            loot_drops: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PickupDef {
    pub id: String,
    pub node_id: String,
    #[serde(default = "default_pickup_kind")]
    pub kind: String,
    #[serde(default = "default_amount")]
    pub amount: f64,
    #[serde(default)]
    pub weapon_id: String,
    #[serde(default)]
    pub respawn_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CombatConfig {
    #[serde(default)]
    pub health: HealthConfig,
    #[serde(default = "default_damage_types")]
    pub damage_types: Vec<DamageTypeDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resistances: Vec<ResistanceDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<WeaponDef>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default_weapon_id: String,
    #[serde(default)]
    pub feedback: FeedbackConfig,
    #[serde(default)]
    pub death: DeathConfig,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pickups: Vec<PickupDef>,
    #[serde(default)]
    pub friendly_fire: bool,
}

impl Default for CombatConfig {
    fn default() -> Self {
        Self {
            health: HealthConfig::default(),
            damage_types: default_damage_types(),
            resistances: Vec::new(),
            weapons: Vec::new(),
            default_weapon_id: String::new(),
            feedback: FeedbackConfig::default(),
            death: DeathConfig::default(),
            pickups: Vec::new(),
            friendly_fire: false,
        }
    }
}

impl CombatConfig {
    pub fn is_default(&self) -> bool {
        *self == CombatConfig::default()
    }
    pub fn is_active(&self) -> bool {
        !self.is_default()
    }
    pub fn weapon(&self, id: &str) -> Option<&WeaponDef> {
        self.weapons.iter().find(|w| w.id == id)
    }
    pub fn default_weapon(&self) -> Option<&WeaponDef> {
        self.weapon(&self.default_weapon_id)
            .or_else(|| self.weapons.first())
    }
}

/// Starter combat configuration offered one-click in the UI/agent: default
/// health/feedback plus the four tuned presets (pistol, rifle, sword, bow).
pub fn starter_combat() -> CombatConfig {
    CombatConfig {
        weapons: preset_weapons(),
        default_weapon_id: "pistol".into(),
        ..CombatConfig::default()
    }
}

/// GameState variables generated when combat is active. User variables with
/// the same names override these defaults.
pub fn combat_variables(
    project: &Project,
) -> Vec<(&'static str, serde_json::Value, &'static str, &'static str)> {
    let h = &project.combat.health;
    let weapon = project
        .combat
        .default_weapon()
        .map(|w| w.id.clone())
        .unwrap_or_default();
    let ammo = project
        .combat
        .default_weapon()
        .map(|w| w.ammo_capacity as f64)
        .unwrap_or(0.0);
    let reserve = project
        .combat
        .default_weapon()
        .map(|w| w.reserve_ammo as f64)
        .unwrap_or(0.0);
    vec![
        (
            "player_health",
            serde_json::json!(h.max_hp),
            "جان بازیکن",
            "Player health",
        ),
        (
            "player_armor",
            serde_json::json!(h.armor),
            "زره بازیکن",
            "Player armor",
        ),
        (
            "player_ammo",
            serde_json::json!(ammo),
            "خشاب فعلی",
            "Current magazine",
        ),
        (
            "player_reserve",
            serde_json::json!(reserve),
            "فشنگ ذخیره",
            "Reserve ammo",
        ),
        (
            "player_weapon",
            serde_json::json!(weapon),
            "سلاح فعلی",
            "Current weapon",
        ),
        (
            "player_dead",
            serde_json::json!(false),
            "بازیکن مرده",
            "Player dead",
        ),
    ]
}

pub const COMBAT_VARIABLE_NAMES: [&str; 6] = [
    "player_health",
    "player_armor",
    "player_ammo",
    "player_reserve",
    "player_weapon",
    "player_dead",
];

// ---------------------------------------------------------------------------
// Damage pipeline math (mirrored 1:1 in generated combat_runtime.gd)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DamageMathInput {
    pub base: f64,
    pub crit: bool,
    pub crit_multiplier: f64,
    pub resistance_multiplier: f64,
    pub armor: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DamageMathResult {
    pub base: f64,
    pub crit: bool,
    pub crit_multiplier: f64,
    pub after_crit: f64,
    pub resistance_multiplier: f64,
    pub after_resistance: f64,
    pub armor_absorbed: f64,
    pub health_damage: f64,
}

/// Deterministic data-driven damage step shared by balance sheet and tests:
/// crit multiplier -> resistance multiplier -> armor pool absorbs 1:1.
pub fn compute_damage(input: DamageMathInput) -> DamageMathResult {
    let base = input.base.max(0.0);
    let crit_mult = if input.crit {
        input.crit_multiplier.max(1.0)
    } else {
        1.0
    };
    let after_crit = base * crit_mult;
    let mult = input.resistance_multiplier.max(0.0);
    let after_resistance = after_crit * mult;
    let armor = input.armor.max(0.0);
    let armor_absorbed = after_resistance.min(armor);
    let health_damage = (after_resistance - armor_absorbed).max(0.0);
    DamageMathResult {
        base,
        crit: input.crit,
        crit_multiplier: crit_mult,
        after_crit,
        resistance_multiplier: mult,
        after_resistance,
        armor_absorbed,
        health_damage,
    }
}

pub fn resistance_multiplier(project: &Project, tags: &[String], damage_type: &str) -> f64 {
    let mut mult = 1.0;
    for r in &project.combat.resistances {
        if r.damage_type != damage_type {
            continue;
        }
        if r.target_tag == "*" || tags.iter().any(|t| t == &r.target_tag) {
            mult *= r.multiplier.max(0.0);
        }
    }
    mult
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BalanceTarget {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    pub hp: f64,
    pub armor: f64,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BalanceRow {
    pub weapon_id: String,
    pub weapon_name_fa: String,
    pub weapon_name_en: String,
    pub kind: String,
    pub damage_type: String,
    pub target_id: String,
    pub target_name_fa: String,
    pub target_name_en: String,
    pub base_damage: f64,
    pub expected_crit_multiplier: f64,
    pub resistance_multiplier: f64,
    pub expected_hit_damage: f64,
    pub burst_dps: f64,
    pub sustained_dps: f64,
    pub hits_to_kill: u32,
    pub ttk_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BalanceSheet {
    pub rows: Vec<BalanceRow>,
    pub targets: Vec<BalanceTarget>,
    pub formula_fa: String,
    pub formula_en: String,
}

fn archetype_label(archetype: &str) -> (&'static str, &'static str) {
    match archetype {
        "patroller" => ("گشتی", "Patroller"),
        "chaser" => ("تعقیب‌کننده", "Chaser"),
        "guard" => ("نگهبان", "Guard"),
        "ranged" => ("تیرانداز", "Ranged"),
        _ => ("دشمن", "Enemy"),
    }
}

pub fn balance_targets(project: &Project) -> Vec<BalanceTarget> {
    let mut targets = vec![
        BalanceTarget {
            id: "player".into(),
            name_fa: "بازیکن".into(),
            name_en: "Player".into(),
            hp: project.combat.health.max_hp,
            armor: project.combat.health.armor,
            tags: vec!["player".into()],
        },
        BalanceTarget {
            id: "standard".into(),
            name_fa: "هدف استاندارد".into(),
            name_en: "Standard target".into(),
            hp: 100.0,
            armor: 0.0,
            tags: vec!["enemy".into()],
        },
    ];
    let node_tags: BTreeMap<&str, Vec<String>> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter())
        .map(|n| (n.id.as_str(), n.tags.clone()))
        .collect();
    for e in &project.ai.enemies {
        let (fa, en) = archetype_label(&e.archetype);
        let mut tags = node_tags
            .get(e.node_id.as_str())
            .cloned()
            .unwrap_or_default();
        if !tags.iter().any(|t| t == "enemy") {
            tags.push("enemy".into());
        }
        targets.push(BalanceTarget {
            id: e.id.clone(),
            name_fa: format!("{fa} ({})", e.id),
            name_en: format!("{en} ({})", e.id),
            hp: e.max_health.max(1.0),
            armor: e.armor.max(0.0),
            tags,
        });
    }
    targets
}

/// DPS / time-to-kill balance table generated from weapon + enemy data.
/// Expected hit damage includes crit expectation and resistance multipliers;
/// armor pools absorb 1:1 before health (matches combat_runtime.gd).
pub fn balance_sheet(project: &Project) -> BalanceSheet {
    let targets = balance_targets(project);
    let mut rows = Vec::new();
    for w in &project.combat.weapons {
        let crit_mult = 1.0 + w.crit_chance.clamp(0.0, 1.0) * (w.crit_multiplier.max(1.0) - 1.0);
        let fire_rate = w.fire_rate.max(0.05);
        for t in &targets {
            let res = resistance_multiplier(project, &t.tags, &w.damage_type);
            let hit = w.damage.max(0.0) * crit_mult * res;
            let pool = (t.hp + t.armor).max(0.0);
            let hits = if hit > 0.0 {
                ((pool / hit).ceil() as u32).max(1)
            } else {
                u32::MAX
            };
            let burst_dps = hit * fire_rate;
            let sustained_dps = if w.ammo_capacity == 0 {
                burst_dps
            } else {
                let cycle = (w.ammo_capacity as f64) / fire_rate + w.reload_secs.max(0.0);
                hit * (w.ammo_capacity as f64) / cycle.max(0.001)
            };
            let ttk_secs = if hits == u32::MAX {
                f64::INFINITY
            } else {
                (hits.saturating_sub(1) as f64) / fire_rate
            };
            rows.push(BalanceRow {
                weapon_id: w.id.clone(),
                weapon_name_fa: w.name_fa.clone(),
                weapon_name_en: w.name_en.clone(),
                kind: w.kind.clone(),
                damage_type: w.damage_type.clone(),
                target_id: t.id.clone(),
                target_name_fa: t.name_fa.clone(),
                target_name_en: t.name_en.clone(),
                base_damage: w.damage,
                expected_crit_multiplier: crit_mult,
                resistance_multiplier: res,
                expected_hit_damage: hit,
                burst_dps,
                sustained_dps,
                hits_to_kill: hits,
                ttk_secs,
            });
        }
    }
    BalanceSheet {
        rows,
        targets,
        formula_fa: "آسیب هر ضربه = آسیب پایه × انتظار ضربهٔ بحرانی × ضریب مقاومت؛ زره اول جذب می‌کنه و بعد جان کم می‌شه. DPS پیوسته شامل زمان خشاب و بارگذاریه و TTK فاصلهٔ اولین تا آخرین ضربهٔ کشنده‌ست.".into(),
        formula_en: "Hit damage = base damage × expected crit multiplier × resistance multiplier; armor absorbs 1:1 before health. Sustained DPS includes magazine + reload time; TTK is the time between the first and killing shot.".into(),
    }
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn issue(
    code: &str,
    path: String,
    node_id: Option<String>,
    fa: String,
    en: String,
) -> ValidationIssue {
    ValidationIssue {
        severity: IssueSeverity::Error,
        code: code.into(),
        node_id,
        path,
        message_fa: fa,
        message_en: en,
    }
}

fn valid_hex_color(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

pub fn validate_combat(project: &Project) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let cfg = &project.combat;
    if cfg.is_default() {
        return issues;
    }
    let h = &cfg.health;
    if !h.max_hp.is_finite()
        || !(1.0..=100000.0).contains(&h.max_hp)
        || !h.armor.is_finite()
        || !(0.0..=100000.0).contains(&h.armor)
        || !h.regen_per_sec.is_finite()
        || !(0.0..=1000.0).contains(&h.regen_per_sec)
        || !h.regen_delay_secs.is_finite()
        || !(0.0..=3600.0).contains(&h.regen_delay_secs)
        || !h.respawn_secs.is_finite()
        || !(0.0..=60.0).contains(&h.respawn_secs)
        || !h.invulnerability_secs.is_finite()
        || !(0.0..=10.0).contains(&h.invulnerability_secs)
    {
        issues.push(issue(
            "COMBAT_HEALTH_RANGE",
            "combat.health".into(),
            None,
            "تنظیم جان، زره، درمان خودکار یا دوباره‌زنده‌شدن بیرون از محدوده‌ست.".into(),
            "Health, armor, regeneration or respawn settings are outside the allowed range.".into(),
        ));
    }
    let mut type_ids = BTreeSet::new();
    for (i, t) in cfg.damage_types.iter().enumerate() {
        let path = format!("combat.damageTypes[{i}]");
        if t.id.trim().is_empty() || !type_ids.insert(t.id.as_str()) {
            issues.push(issue(
                "COMBAT_DAMAGE_TYPE_ID",
                format!("{path}.id"),
                None,
                "شناسهٔ نوع آسیب خالی یا تکراریه.".into(),
                "Damage type id is empty or duplicated.".into(),
            ));
        }
        if t.name_fa.trim().is_empty() || t.name_en.trim().is_empty() {
            issues.push(issue(
                "COMBAT_DAMAGE_TYPE_NAME",
                format!("{path}.name"),
                None,
                "هر نوع آسیب باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Every damage type needs Persian and English names.".into(),
            ));
        }
        if !valid_hex_color(&t.color) {
            issues.push(issue(
                "COMBAT_DAMAGE_TYPE_COLOR",
                format!("{path}.color"),
                None,
                "رنگ نوع آسیب باید کد رنگ شش‌رقمی مثل #ff7a3d باشه.".into(),
                "Damage type colour must be a 6-digit hex colour such as #ff7a3d.".into(),
            ));
        }
    }
    if cfg.damage_types.is_empty() {
        issues.push(issue(
            "COMBAT_DAMAGE_TYPES_EMPTY",
            "combat.damageTypes".into(),
            None,
            "دست‌کم یک نوع آسیب لازمه.".into(),
            "At least one damage type is required.".into(),
        ));
    }
    let mut res_ids = BTreeSet::new();
    for (i, r) in cfg.resistances.iter().enumerate() {
        let path = format!("combat.resistances[{i}]");
        if r.id.trim().is_empty() || !res_ids.insert(r.id.as_str()) {
            issues.push(issue(
                "COMBAT_RESISTANCE_ID",
                format!("{path}.id"),
                None,
                "شناسهٔ مقاومت خالی یا تکراریه.".into(),
                "Resistance id is empty or duplicated.".into(),
            ));
        }
        if r.target_tag.trim().is_empty() {
            issues.push(issue(
                "COMBAT_RESISTANCE_TAG",
                format!("{path}.targetTag"),
                None,
                "برچسب هدف مقاومت نمی‌تونه خالی باشه (برای همه * بذار).".into(),
                "Resistance target tag cannot be empty (use * for all).".into(),
            ));
        }
        if !type_ids.contains(r.damage_type.as_str()) {
            issues.push(issue(
                "COMBAT_RESISTANCE_TYPE",
                format!("{path}.damageType"),
                None,
                format!("نوع آسیب «{}» برای مقاومت شناخته نشد.", r.damage_type),
                format!(
                    "Damage type \"{}\" of the resistance is not defined.",
                    r.damage_type
                ),
            ));
        }
        if !r.multiplier.is_finite() || !(0.0..=10.0).contains(&r.multiplier) {
            issues.push(issue(
                "COMBAT_RESISTANCE_RANGE",
                format!("{path}.multiplier"),
                None,
                "ضریب مقاومت باید بین ۰ تا ۱۰ باشه (۰ یعنی مصون).".into(),
                "Resistance multiplier must be between 0 and 10 (0 = immune).".into(),
            ));
        }
    }
    let asset_ids: BTreeSet<&str> = project.assets.iter().map(|a| a.id.as_str()).collect();
    let mut weapon_ids = BTreeSet::new();
    for (i, w) in cfg.weapons.iter().enumerate() {
        let path = format!("combat.weapons[{i}]");
        if w.id.trim().is_empty() || !weapon_ids.insert(w.id.as_str()) {
            issues.push(issue(
                "COMBAT_WEAPON_ID",
                format!("{path}.id"),
                None,
                "شناسهٔ سلاح خالی یا تکراریه.".into(),
                "Weapon id is empty or duplicated.".into(),
            ));
        }
        if w.name_fa.trim().is_empty() || w.name_en.trim().is_empty() {
            issues.push(issue(
                "COMBAT_WEAPON_NAME",
                format!("{path}.name"),
                None,
                "هر سلاح باید نام فارسی و انگلیسی داشته باشه.".into(),
                "Every weapon needs Persian and English names.".into(),
            ));
        }
        if !WEAPON_KINDS.contains(&w.kind.as_str()) {
            issues.push(issue(
                "COMBAT_WEAPON_KIND",
                format!("{path}.kind"),
                None,
                format!(
                    "نوع سلاح «{}» شناخته نشد؛ باید melee، hitscan، projectile یا bow باشه.",
                    w.kind
                ),
                format!(
                    "Weapon kind \"{}\" is not supported; use melee, hitscan, projectile or bow.",
                    w.kind
                ),
            ));
        }
        if !type_ids.contains(w.damage_type.as_str()) {
            issues.push(issue(
                "COMBAT_WEAPON_DAMAGE_TYPE",
                format!("{path}.damageType"),
                None,
                format!("نوع آسیب «{}» برای سلاح شناخته نشد.", w.damage_type),
                format!(
                    "Damage type \"{}\" of the weapon is not defined.",
                    w.damage_type
                ),
            ));
        }
        if !w.damage.is_finite()
            || !(0.01..=100000.0).contains(&w.damage)
            || !w.crit_chance.is_finite()
            || !(0.0..=1.0).contains(&w.crit_chance)
            || !w.crit_multiplier.is_finite()
            || !(1.0..=20.0).contains(&w.crit_multiplier)
            || !w.fire_rate.is_finite()
            || !(0.05..=100.0).contains(&w.fire_rate)
            || !w.range.is_finite()
            || !(0.2..=500.0).contains(&w.range)
        {
            issues.push(issue(
                "COMBAT_WEAPON_NUMBERS",
                path.clone(),
                None,
                format!("اعداد آسیب/دقت/سرعت/برد سلاح «{}» بیرون از محدوده‌ست.", w.id),
                format!("Damage/crit/fire-rate/range numbers of weapon \"{}\" are outside the allowed range.", w.id),
            ));
        }
        if !w.spread_deg.is_finite()
            || !(0.0..=90.0).contains(&w.spread_deg)
            || !w.recoil_pitch_deg.is_finite()
            || !(0.0..=90.0).contains(&w.recoil_pitch_deg)
            || !w.recoil_recovery_deg.is_finite()
            || !(0.0..=180.0).contains(&w.recoil_recovery_deg)
            || !w.reload_secs.is_finite()
            || !(0.0..=30.0).contains(&w.reload_secs)
        {
            issues.push(issue(
                "COMBAT_WEAPON_FEEL",
                path.clone(),
                None,
                format!("پراکندگی، ضربه یا زمان بارگذاری سلاح «{}» بیرون از محدوده‌ست.", w.id),
                format!("Spread, recoil or reload settings of weapon \"{}\" are outside the allowed range.", w.id),
            ));
        }
        if w.ammo_capacity > 500 || w.reserve_ammo > 9999 {
            issues.push(issue(
                "COMBAT_WEAPON_AMMO",
                path.clone(),
                None,
                format!("ظرفیت خشاب یا فشنگ ذخیرهٔ سلاح «{}» زیاده.", w.id),
                format!(
                    "Magazine or reserve ammo of weapon \"{}\" exceeds the cap.",
                    w.id
                ),
            ));
        }
        if w.kind != "melee" && w.ammo_capacity == 0 {
            issues.push(issue(
                "COMBAT_WEAPON_AMMO",
                format!("{path}.ammoCapacity"),
                None,
                format!(
                    "سلاح غیرنبرد نزدیک «{}» باید خشاب داشته باشه (حداقل ۱).",
                    w.id
                ),
                format!(
                    "Non-melee weapon \"{}\" needs a magazine (at least 1).",
                    w.id
                ),
            ));
        }
        if !w.projectile_speed.is_finite()
            || !(0.0..=500.0).contains(&w.projectile_speed)
            || !w.projectile_gravity.is_finite()
            || !(0.0..=100.0).contains(&w.projectile_gravity)
            || !w.swing_arc_deg.is_finite()
            || !(0.0..=180.0).contains(&w.swing_arc_deg)
        {
            issues.push(issue(
                "COMBAT_WEAPON_PROJECTILE",
                path.clone(),
                None,
                format!(
                    "تنظیمات پرتابه یا زاویهٔ ضربهٔ سلاح «{}» بیرون از محدوده‌ست.",
                    w.id
                ),
                format!(
                    "Projectile or swing settings of weapon \"{}\" are outside the allowed range.",
                    w.id
                ),
            ));
        }
        if matches!(w.kind.as_str(), "projectile" | "bow") && w.projectile_speed < 1.0 {
            issues.push(issue(
                "COMBAT_WEAPON_PROJECTILE",
                format!("{path}.projectileSpeed"),
                None,
                format!("سرعت پرتابهٔ سلاح «{}» باید حداقل ۱ متر بر ثانیه باشه.", w.id),
                format!(
                    "Projectile speed of weapon \"{}\" must be at least 1 m/s.",
                    w.id
                ),
            ));
        }
        for (field, id) in [
            ("modelAssetId", &w.model_asset_id),
            ("soundAssetId", &w.sound_asset_id),
        ] {
            if let Some(aid) = id {
                if !aid.trim().is_empty() && !asset_ids.contains(aid.as_str()) {
                    issues.push(issue(
                        "COMBAT_WEAPON_ASSET",
                        format!("{path}.{field}"),
                        None,
                        format!("دارایی «{aid}» برای سلاح «{}» در پروژه نیست.", w.id),
                        format!(
                            "Asset \"{aid}\" referenced by weapon \"{}\" is not in the project.",
                            w.id
                        ),
                    ));
                }
            }
        }
    }
    if !cfg.weapons.is_empty()
        && !cfg.default_weapon_id.is_empty()
        && !weapon_ids.contains(cfg.default_weapon_id.as_str())
    {
        issues.push(issue(
            "COMBAT_DEFAULT_WEAPON",
            "combat.defaultWeaponId".into(),
            None,
            format!(
                "سلاح پیش‌فرض «{}» در فهرست سلاح‌ها نیست.",
                cfg.default_weapon_id
            ),
            format!(
                "Default weapon \"{}\" is not in the weapon list.",
                cfg.default_weapon_id
            ),
        ));
    }
    let f = &cfg.feedback;
    if !f.hitstop_secs.is_finite()
        || !(0.0..=0.5).contains(&f.hitstop_secs)
        || !f.shake_strength.is_finite()
        || !(0.0..=5.0).contains(&f.shake_strength)
        || !f.shake_secs.is_finite()
        || !(0.0..=2.0).contains(&f.shake_secs)
        || !f.flash_secs.is_finite()
        || !(0.0..=1.0).contains(&f.flash_secs)
    {
        issues.push(issue(
            "COMBAT_FEEDBACK_RANGE",
            "combat.feedback".into(),
            None,
            "شدت لرزش دوربین، فلش یا توقف ضربه بیرون از محدوده‌ست.".into(),
            "Camera shake, hit flash or hitstop strength is outside the allowed range.".into(),
        ));
    }
    if !FEEDBACK_INTENSITIES.contains(&f.intensity.as_str()) {
        issues.push(issue(
            "COMBAT_FEEDBACK_INTENSITY",
            "combat.feedback.intensity".into(),
            None,
            format!(
                "شدت بازخورد «{}» شناخته نشد؛ باید family، reduced یا off باشه.",
                f.intensity
            ),
            format!(
                "Feedback intensity \"{}\" is not supported; use family, reduced or off.",
                f.intensity
            ),
        ));
    }
    let d = &cfg.death;
    if !d.death_anim_secs.is_finite() || !(0.0..=10.0).contains(&d.death_anim_secs) {
        issues.push(issue(
            "COMBAT_DEATH_RANGE",
            "combat.death.deathAnimSecs".into(),
            None,
            "مدت انیمیشن مرگ باید بین ۰ تا ۱۰ ثانیه باشه.".into(),
            "Death animation duration must be between 0 and 10 seconds.".into(),
        ));
    }
    let mut loot_ids = BTreeSet::new();
    for (i, l) in d.loot_drops.iter().enumerate() {
        let path = format!("combat.death.lootDrops[{i}]");
        if l.id.trim().is_empty() || !loot_ids.insert(l.id.as_str()) {
            issues.push(issue(
                "COMBAT_LOOT_ID",
                format!("{path}.id"),
                None,
                "شناسهٔ آیتم غنیمت خالی یا تکراریه.".into(),
                "Loot drop id is empty or duplicated.".into(),
            ));
        }
        if !PICKUP_KINDS.contains(&l.pickup_kind.as_str()) {
            issues.push(issue(
                "COMBAT_LOOT_KIND",
                format!("{path}.pickupKind"),
                None,
                format!(
                    "نوع غنیمت «{}» باید health، ammo یا weapon باشه.",
                    l.pickup_kind
                ),
                format!(
                    "Loot kind \"{}\" must be health, ammo or weapon.",
                    l.pickup_kind
                ),
            ));
        }
        if l.pickup_kind == "weapon" && !weapon_ids.contains(l.weapon_id.as_str()) {
            issues.push(issue(
                "COMBAT_LOOT_WEAPON",
                format!("{path}.weaponId"),
                None,
                format!("سلاح غنیمت «{}» در فهرست سلاح‌ها نیست.", l.weapon_id),
                format!("Loot weapon \"{}\" is not in the weapon list.", l.weapon_id),
            ));
        }
        if !l.amount.is_finite()
            || !(0.0..=100000.0).contains(&l.amount)
            || !l.chance.is_finite()
            || !(0.0..=1.0).contains(&l.chance)
        {
            issues.push(issue(
                "COMBAT_LOOT_RANGE",
                path.clone(),
                None,
                "مقدار یا شانس غنیمت بیرون از محدوده‌ست.".into(),
                "Loot amount or chance is outside the allowed range.".into(),
            ));
        }
    }
    let node_ids: BTreeSet<&str> = project
        .scenes
        .iter()
        .flat_map(|s| s.nodes.iter().map(|n| n.id.as_str()))
        .collect();
    let mut pickup_ids = BTreeSet::new();
    for (i, p) in cfg.pickups.iter().enumerate() {
        let path = format!("combat.pickups[{i}]");
        if p.id.trim().is_empty() || !pickup_ids.insert(p.id.as_str()) {
            issues.push(issue(
                "COMBAT_PICKUP_ID",
                format!("{path}.id"),
                None,
                "شناسهٔ آیتم برداشتنی خالی یا تکراریه.".into(),
                "Pickup id is empty or duplicated.".into(),
            ));
        }
        if !node_ids.contains(p.node_id.as_str()) {
            issues.push(issue(
                "COMBAT_PICKUP_NODE",
                format!("{path}.nodeId"),
                Some(p.node_id.clone()),
                format!("آیتم «{}» به جسم معتبری در صحنه وصل نیست.", p.id),
                format!(
                    "Pickup \"{}\" is not attached to an entity in the scene.",
                    p.id
                ),
            ));
        }
        if !PICKUP_KINDS.contains(&p.kind.as_str()) {
            issues.push(issue(
                "COMBAT_PICKUP_KIND",
                format!("{path}.kind"),
                None,
                format!(
                    "نوع برداشتنی «{}» باید health، ammo یا weapon باشه.",
                    p.kind
                ),
                format!("Pickup kind \"{}\" must be health, ammo or weapon.", p.kind),
            ));
        }
        if p.kind == "weapon" && !weapon_ids.contains(p.weapon_id.as_str()) {
            issues.push(issue(
                "COMBAT_PICKUP_WEAPON",
                format!("{path}.weaponId"),
                None,
                format!("سلاح برداشتنی «{}» در فهرست سلاح‌ها نیست.", p.weapon_id),
                format!(
                    "Pickup weapon \"{}\" is not in the weapon list.",
                    p.weapon_id
                ),
            ));
        }
        if !p.amount.is_finite()
            || !(0.0..=100000.0).contains(&p.amount)
            || !p.respawn_secs.is_finite()
            || !(0.0..=600.0).contains(&p.respawn_secs)
        {
            issues.push(issue(
                "COMBAT_PICKUP_RANGE",
                path.clone(),
                None,
                "مقدار یا زمان دوباره‌ظاهر شدن آیتم بیرون از محدوده‌ست.".into(),
                "Pickup amount or respawn delay is outside the allowed range.".into(),
            ));
        }
    }
    // Enemy combat integration damage types must exist when combat is active.
    for (i, e) in project.ai.enemies.iter().enumerate() {
        if !type_ids.contains(e.difficulty.damage_type.as_str()) {
            issues.push(issue(
                "COMBAT_ENEMY_DAMAGE_TYPE",
                format!("ai.enemies[{i}].difficulty.damageType"),
                Some(e.node_id.clone()),
                format!("نوع آسیب حملهٔ دشمن «{}» در فهرست انواع آسیب نیست.", e.id),
                format!("Attack damage type \"{}\" of enemy \"{}\" is not in the combat damage type list.", e.difficulty.damage_type, e.id),
            ));
        }
    }
    issues
}

/// Library payload for `/api/combat/library`.
pub fn combat_library() -> Value {
    serde_json::json!({
        "weaponKinds": WEAPON_KINDS,
        "pickupKinds": PICKUP_KINDS,
        "feedbackIntensities": FEEDBACK_INTENSITIES,
        "weaponPresets": preset_weapons(),
        "damageTypes": default_damage_types(),
        "healthDefaults": HealthConfig::default(),
        "feedbackDefaults": FeedbackConfig::default(),
        "deathDefaults": DeathConfig::default(),
        "starter": starter_combat(),
        "ranges": {
            "maxHp": [1, 100000],
            "armor": [0, 100000],
            "damage": [0.01, 100000],
            "critChance": [0, 1],
            "fireRate": [0.05, 100],
            "range": [0.2, 500],
            "ammoCapacity": [0, 500],
            "reloadSecs": [0, 30],
            "multiplier": [0, 10]
        },
        "formulaFa": "آسیب هر ضربه = آسیب پایه × انتظار ضربهٔ بحرانی × ضریب مقاومت؛ زره اول جذب می‌کنه و بعد جان کم می‌شه. DPS پیوسته شامل زمان خشاب و بارگذاریه و TTK فاصلهٔ اولین تا آخرین ضربهٔ کشنده‌ست.",
        "formulaEn": "Hit damage = base damage × expected crit multiplier × resistance multiplier; armor absorbs 1:1 before health. Sustained DPS includes magazine + reload time; TTK is the time between the first and killing shot.",
    })
}
