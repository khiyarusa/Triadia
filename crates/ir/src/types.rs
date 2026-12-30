use crate::adventure::AdventureConfig;
use crate::ai::AiConfig;
use crate::anim::AnimConfig;
use crate::audio::AudioConfig;
use crate::characters::CharacterConfig;
use crate::combat::CombatConfig;
use crate::fps::FpsConfig;
use crate::platformer::PlatformerConfig;
use crate::procedural::ProcGenConfig;
use crate::racing::RacingConfig;
use crate::state_ui::StateUiConfig;
use crate::terrain::Terrain;
use crate::touch::TouchConfig;
use crate::vfx::VfxConfig;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const DEFAULT_POSITION: [f64; 3] = [0.0, 0.0, 0.0];
pub const DEFAULT_SCALE: [f64; 3] = [1.0, 1.0, 1.0];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub ir_version: u32,
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default)]
    pub template_origin: String,
    #[serde(default = "default_created_with")]
    pub created_with: String,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub scenes: Vec<Scene>,
    #[serde(default)]
    pub assets: Vec<AssetRef>,
    #[serde(default)]
    pub behaviors: Vec<BehaviorDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prefabs: Vec<PrefabDef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<MaterialDef>,
    #[serde(default)]
    pub strings: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    pub meta: Meta,
    /// Stage 17 variables, HUD, menus and save configuration. Skipped from
    /// canonical JSON when default so earlier fixtures stay byte-identical.
    #[serde(default, skip_serializing_if = "StateUiConfig::is_default")]
    pub state_ui: StateUiConfig,
    /// Stage 18 enemy AI and navigation configuration. Skipped from canonical
    /// JSON when default so earlier fixtures stay byte-identical.
    #[serde(default, skip_serializing_if = "AiConfig::is_default")]
    pub ai: AiConfig,
    /// Stage 19 combat: health, damage types, weapons, feedback and pickups.
    #[serde(default, skip_serializing_if = "CombatConfig::is_default")]
    pub combat: CombatConfig,
    /// Stage 20 animation graphs, clips and retarget profiles.
    #[serde(default, skip_serializing_if = "AnimConfig::is_default")]
    pub anim: AnimConfig,
    /// Stage 21 character definitions, rigs and creator-lite outfits.
    #[serde(default, skip_serializing_if = "CharacterConfig::is_default")]
    pub characters: CharacterConfig,
    /// Stage 22 first-person template controller, viewmodel and waves config.
    #[serde(default, skip_serializing_if = "FpsConfig::is_default")]
    pub fps: FpsConfig,
    /// Stage 23 racing template vehicle, track, AI racers and camera config.
    #[serde(default, skip_serializing_if = "RacingConfig::is_default")]
    pub racing: RacingConfig,
    /// Stage 24 adventure dialogue, quest, inventory and NPC config.
    #[serde(default, skip_serializing_if = "AdventureConfig::is_default")]
    pub adventure: AdventureConfig,
    /// Stage 25 platformer movement, platforms, hazards, levels and flow.
    #[serde(default, skip_serializing_if = "PlatformerConfig::is_default")]
    pub platformer: PlatformerConfig,
    /// Stage 26 particles, trails, decals, weather and VFX budgets.
    #[serde(default, skip_serializing_if = "VfxConfig::is_default")]
    pub vfx: VfxConfig,
    /// Stage 27 audio mixer buses, clips, spatial emitters and music director.
    #[serde(default, skip_serializing_if = "AudioConfig::is_default")]
    pub audio: AudioConfig,
    /// Stage 28 cutscenes: camera timeline, shots, tracks and accessibility.
    #[serde(
        default,
        skip_serializing_if = "crate::cutscene::CutsceneConfig::is_default"
    )]
    pub cutscene: crate::cutscene::CutsceneConfig,
    /// Stage 29 local co-op slots, camera, HUD, rules and budgets.
    #[serde(default, skip_serializing_if = "crate::coop::CoopConfig::is_default")]
    pub coop: crate::coop::CoopConfig,
    /// Stage 30 in-tool agent plans and checklist state machine.
    #[serde(default, skip_serializing_if = "crate::agent::AgentConfig::is_default")]
    pub agent: crate::agent::AgentConfig,
    /// Stage 34 seeded procedural generation batches (city/forest/room).
    #[serde(default, skip_serializing_if = "ProcGenConfig::is_default")]
    pub procedural: ProcGenConfig,
    /// Stage 36 mobile touch controls preset, layout, safe area and haptics.
    #[serde(default, skip_serializing_if = "TouchConfig::is_default")]
    pub touch: TouchConfig,
    /// Stage 41 installed plugin registry (manifests, hashes, granted permissions).
    #[serde(
        default,
        skip_serializing_if = "crate::plugin::PluginRegistry::is_default"
    )]
    pub plugins: crate::plugin::PluginRegistry,
    /// Stage 42 visual scripting behaviour graph IR (events, conditions, actions,
    /// variables, timers) shared by preview/Play/export.
    #[serde(default, skip_serializing_if = "crate::graph::GraphConfig::is_default")]
    pub graph: crate::graph::GraphConfig,
    /// Stage 43 optional safe code modules stored in the project with history.
    #[serde(default, skip_serializing_if = "crate::code::CodeConfig::is_default")]
    pub code: crate::code::CodeConfig,
    /// Stage 44 material/shader graph config and node assignments.
    #[serde(
        default,
        skip_serializing_if = "crate::shader_graph::MaterialGraphConfig::is_default"
    )]
    pub material_graph: crate::shader_graph::MaterialGraphConfig,
    /// Stage 45 water surface, weather schedules, lightning and day-night extras.
    #[serde(
        default,
        skip_serializing_if = "crate::environment::EnvironmentDynamics::is_default"
    )]
    pub environment_dynamics: crate::environment::EnvironmentDynamics,
    /// Stage 46 destructibles, joints and ragdolls.
    #[serde(
        default,
        skip_serializing_if = "crate::physics_fun::PhysicsFunConfig::is_default"
    )]
    pub physics_fun: crate::physics_fun::PhysicsFunConfig,
    /// Stage 47 offline profiles, save schema and achievement definitions.
    #[serde(
        default,
        skip_serializing_if = "crate::profiles_saves::ProfileSaveConfig::is_default"
    )]
    pub profile_save: crate::profiles_saves::ProfileSaveConfig,
    /// Stage 48 accessibility settings, subtitles, remaps and flash guard.
    #[serde(
        default,
        skip_serializing_if = "crate::accessibility::AccessibilityConfig::is_default"
    )]
    pub accessibility: crate::accessibility::AccessibilityConfig,
    /// Stage 49 seeded playtest bot suite configuration.
    #[serde(
        default,
        skip_serializing_if = "crate::playtest_bots::BotConfig::is_default"
    )]
    pub bot: crate::playtest_bots::BotConfig,
}

fn default_created_with() -> String {
    format!("{} {}", crate::PRODUCT_NAME, env!("CARGO_PKG_VERSION"))
}

impl Default for Project {
    fn default() -> Self {
        Self {
            ir_version: crate::IR_SCHEMA_VERSION,
            id: String::new(),
            name_fa: String::new(),
            name_en: String::new(),
            template_origin: String::new(),
            created_with: default_created_with(),
            settings: Settings::default(),
            scenes: Vec::new(),
            assets: Vec::new(),
            behaviors: Vec::new(),
            prefabs: Vec::new(),
            materials: Vec::new(),
            strings: BTreeMap::new(),
            meta: Meta::default(),
            state_ui: StateUiConfig::default(),
            ai: AiConfig::default(),
            combat: CombatConfig::default(),
            anim: AnimConfig::default(),
            characters: CharacterConfig::default(),
            fps: FpsConfig::default(),
            racing: RacingConfig::default(),
            adventure: AdventureConfig::default(),
            platformer: PlatformerConfig::default(),
            vfx: VfxConfig::default(),
            audio: AudioConfig::default(),
            cutscene: crate::cutscene::CutsceneConfig::default(),
            coop: crate::coop::CoopConfig::default(),
            agent: crate::agent::AgentConfig::default(),
            procedural: ProcGenConfig::default(),
            touch: TouchConfig::default(),
            plugins: crate::plugin::PluginRegistry::default(),
            graph: crate::graph::GraphConfig::default(),
            code: crate::code::CodeConfig::default(),
            material_graph: crate::shader_graph::MaterialGraphConfig::default(),
            environment_dynamics: crate::environment::EnvironmentDynamics::default(),
            physics_fun: crate::physics_fun::PhysicsFunConfig::default(),
            profile_save: crate::profiles_saves::ProfileSaveConfig::default(),
            accessibility: crate::accessibility::AccessibilityConfig::default(),
            bot: crate::playtest_bots::BotConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default)]
    pub root_node_ids: Vec<String>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub environment: Environment,
    #[serde(default)]
    pub spawn_points: Vec<SpawnPoint>,
    /// Stage 10 terrain heightmap + splat data. Omitted when absent so older
    /// canonical project hashes stay byte-identical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<Terrain>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub transform: Transform,
    pub kind: NodeKind,
    #[serde(default)]
    pub components: Vec<Component>,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    Group,
    Mesh,
    Character,
    Camera,
    Light,
    Audio,
    Trigger,
    Platform,
    Collectible,
    Enemy,
    Prop,
    UiAnchor,
    Spawn,
    Checkpoint,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Transform {
    pub position: [f64; 3],
    pub rotation_euler_deg: [f64; 3],
    pub scale: [f64; 3],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: DEFAULT_POSITION,
            rotation_euler_deg: DEFAULT_POSITION,
            scale: DEFAULT_SCALE,
        }
    }
}

impl Transform {
    pub fn at(x: f64, y: f64, z: f64) -> Self {
        Self {
            position: [x, y, z],
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Component {
    Mesh {
        shape: MeshShape,
    },
    Material {
        #[serde(default = "default_color")]
        color: String,
        #[serde(default = "default_roughness")]
        roughness: f64,
        #[serde(default)]
        metalness: f64,
        #[serde(default = "default_color")]
        emissive: String,
        #[serde(default)]
        emissive_strength: f64,
        #[serde(default)]
        texture_asset_id: Option<String>,
        #[serde(default)]
        transparency: f64,
        #[serde(default = "default_uv_scale")]
        uv_scale: f64,
    },
    Light {
        #[serde(default = "default_light_type")]
        light_type: String,
        #[serde(default = "default_white")]
        color: [f64; 3],
        #[serde(default = "default_light_energy")]
        intensity: f64,
        #[serde(default = "default_light_range")]
        range: f64,
        #[serde(default = "default_true")]
        shadows: bool,
        #[serde(default = "default_sun_dir")]
        direction: [f64; 3],
    },
    Camera {
        #[serde(default = "default_fov")]
        fov: f64,
        #[serde(default = "default_true")]
        active: bool,
        #[serde(default = "default_cam_distance")]
        distance: f64,
        #[serde(default = "default_cam_height")]
        height: f64,
        #[serde(default = "default_true")]
        collision: bool,
        #[serde(default = "default_smoothing")]
        smoothing: f64,
    },
    Collider {
        #[serde(default = "default_box")]
        shape: String,
        #[serde(default = "default_box_size")]
        size: [f64; 3],
        #[serde(default = "default_radius")]
        radius: f64,
        #[serde(default = "default_height")]
        height: f64,
        #[serde(default)]
        trigger: bool,
        #[serde(default = "default_layer")]
        layer: String,
    },
    RigidBody {
        #[serde(default = "default_static")]
        body_type: String,
        #[serde(default = "default_mass")]
        mass: f64,
        #[serde(default = "default_friction")]
        friction: f64,
        #[serde(default = "default_gravity_scale")]
        gravity_scale: f64,
        #[serde(default)]
        moving: Option<Mover>,
    },
    Character {
        #[serde(default = "default_walk_speed")]
        speed: f64,
        #[serde(default = "default_run_speed")]
        run_speed: f64,
        #[serde(default = "default_accel")]
        accel: f64,
        #[serde(default = "default_jump_height")]
        jump_height: f64,
        #[serde(default = "default_gravity")]
        gravity: f64,
        #[serde(default = "default_coyote")]
        coyote_time: f64,
        #[serde(default = "default_jump_buffer")]
        jump_buffer: f64,
        #[serde(default = "default_step_offset")]
        step_offset: f64,
        #[serde(default = "default_slope_limit")]
        slope_limit_deg: f64,
        #[serde(default = "default_true")]
        camera_follow: bool,
    },
    Behavior {
        behavior_id: String,
    },
    Audio {
        #[serde(default)]
        asset_id: Option<String>,
        #[serde(default)]
        autoplay: bool,
        #[serde(default)]
        looped: bool,
        #[serde(default = "default_volume_db")]
        volume_db: f64,
    },
    Particle {
        #[serde(default = "default_particles")]
        amount: u32,
        #[serde(default = "default_lifetime")]
        lifetime: f64,
        #[serde(default = "default_white")]
        color: [f64; 3],
        #[serde(default = "default_true")]
        emitting: bool,
    },
    /// Stage 12 PBR material detail: normal/roughness/metallic/AO/height
    /// texture slots, UV offset/triplanar, parallax stub, toon/outline and
    /// material library link/overrides. Kept separate so stage-01 material
    /// canonical fixtures stay byte-identical.
    MaterialExt {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        normal_texture_asset_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roughness_texture_asset_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        metallic_texture_asset_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ao_texture_asset_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height_texture_asset_id: Option<String>,
        #[serde(default)]
        parallax_depth: f64,
        #[serde(default)]
        uv_offset: [f64; 2],
        #[serde(default)]
        triplanar: bool,
        #[serde(default)]
        toon: bool,
        #[serde(default)]
        outline: bool,
        #[serde(default = "default_outline_color")]
        outline_color: String,
        #[serde(default)]
        material_preset: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        material_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        material_variant: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        material_overrides: BTreeMap<String, Value>,
    },
    /// Stage 13 light detail: cookie/gobo slot stub, light layer, shadow
    /// quality override and bake mode. Kept separate so earlier fixtures keep
    /// byte-identical hashes.
    LightExt {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cookie_asset_id: Option<String>,
        #[serde(
            default = "default_light_layer",
            skip_serializing_if = "is_default_light_layer"
        )]
        light_layer: u32,
        #[serde(
            default = "default_light_shadow_quality",
            skip_serializing_if = "is_default_light_shadow_quality"
        )]
        shadow_quality: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        bake_mode: String,
    },
    /// Stage 11 prefab instance: expands to the referenced prefab's nodes with
    /// per-property overrides applied. Instance transform places the group.
    PrefabInstance {
        prefab_id: String,
        #[serde(default)]
        overrides: Vec<PrefabOverride>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrefabOverride {
    /// Node id inside the referenced prefab definition.
    pub node_id: String,
    /// Supported paths: name, visible, locked, tags, transform.position,
    /// transform.rotationEulerDeg, transform.scale, material.*, mesh.size,
    /// mesh.radius, mesh.height, collider.size, collider.radius, collider.height,
    /// light.intensity, light.color, light.energy.
    pub field: String,
    pub value: Value,
}

fn default_light_layer() -> u32 {
    1
}
fn is_default_light_layer(v: &u32) -> bool {
    *v == 1
}
fn default_light_shadow_quality() -> String {
    "auto".into()
}
fn is_default_light_shadow_quality(v: &String) -> bool {
    v == "auto"
}

fn default_outline_color() -> String {
    "#1b1b1b".into()
}

impl Default for MaterialParams {
    fn default() -> Self {
        Self {
            color: "#b8bec7".into(),
            roughness: 0.6,
            metalness: 0.1,
            emissive: "#000000".into(),
            emissive_strength: 0.0,
            texture_asset_id: None,
            transparency: 0.0,
            uv_scale: 1.0,
            normal_texture_asset_id: None,
            roughness_texture_asset_id: None,
            metallic_texture_asset_id: None,
            ao_texture_asset_id: None,
            height_texture_asset_id: None,
            parallax_depth: 0.0,
            uv_offset: [0.0, 0.0],
            triplanar: false,
            toon: false,
            outline: false,
            outline_color: default_outline_color(),
            material_preset: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MaterialParams {
    pub color: String,
    pub roughness: f64,
    pub metalness: f64,
    pub emissive: String,
    pub emissive_strength: f64,
    pub texture_asset_id: Option<String>,
    pub transparency: f64,
    pub uv_scale: f64,
    pub normal_texture_asset_id: Option<String>,
    pub roughness_texture_asset_id: Option<String>,
    pub metallic_texture_asset_id: Option<String>,
    pub ao_texture_asset_id: Option<String>,
    pub height_texture_asset_id: Option<String>,
    pub parallax_depth: f64,
    pub uv_offset: [f64; 2],
    pub triplanar: bool,
    pub toon: bool,
    pub outline: bool,
    pub outline_color: String,
    pub material_preset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialVariant {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default)]
    pub overrides: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MaterialDef {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default)]
    pub params: MaterialParams,
    #[serde(default)]
    pub variants: Vec<MaterialVariant>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrefabDef {
    pub id: String,
    pub name_fa: String,
    pub name_en: String,
    #[serde(default)]
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MeshShape {
    Box {
        #[serde(default = "default_unit_box")]
        size: [f64; 3],
    },
    Sphere {
        #[serde(default = "default_radius")]
        radius: f64,
    },
    Cylinder {
        #[serde(default = "default_radius")]
        radius: f64,
        #[serde(default = "default_height")]
        height: f64,
    },
    Capsule {
        #[serde(default = "default_capsule_radius")]
        radius: f64,
        #[serde(default = "default_capsule_height")]
        height: f64,
    },
    Plane {
        #[serde(default = "default_plane_size")]
        size: [f64; 3],
    },
    Ramp {
        #[serde(default = "default_ramp_size")]
        size: [f64; 3],
    },
    Cone {
        #[serde(default = "default_radius")]
        radius: f64,
        #[serde(default = "default_height")]
        height: f64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Mover {
    #[serde(default)]
    pub to: [f64; 3],
    #[serde(default = "default_mover_speed")]
    pub speed: f64,
    #[serde(default = "default_mover_pause")]
    pub pause: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    #[serde(default = "default_sky_preset")]
    pub sky_preset: String,
    #[serde(default = "default_ambient_color")]
    pub ambient_color: [f64; 3],
    #[serde(default = "default_ambient_energy")]
    pub ambient_energy: f64,
    #[serde(default = "default_sky_top")]
    pub sky_top_color: [f64; 3],
    #[serde(default = "default_sky_bottom")]
    pub sky_bottom_color: [f64; 3],
    #[serde(default = "default_ground_color")]
    pub ground_color: [f64; 3],
    #[serde(default)]
    pub fog_enabled: bool,
    #[serde(default = "default_fog_color")]
    pub fog_color: [f64; 3],
    #[serde(default = "default_fog_density")]
    pub fog_density: f64,
    #[serde(default = "default_sun_color")]
    pub sun_color: [f64; 3],
    #[serde(default = "default_sun_energy")]
    pub sun_energy: f64,
    #[serde(default = "default_sun_dir")]
    pub sun_direction_deg: [f64; 3],
    #[serde(
        default = "default_time_of_day",
        skip_serializing_if = "is_default_time"
    )]
    pub time_of_day: f64,
    #[serde(
        default = "default_exposure",
        skip_serializing_if = "is_default_exposure"
    )]
    pub exposure: f64,
    #[serde(
        default = "default_tonemap",
        skip_serializing_if = "is_default_tonemap"
    )]
    pub tonemap: String,
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub glow_enabled: bool,
    #[serde(
        default = "default_glow_strength",
        skip_serializing_if = "is_default_glow"
    )]
    pub glow_strength: f64,
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub clouds: bool,
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub stars: bool,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub fog_height: f64,
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub fog_volumetric: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lightmap_mode: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub probes: Vec<LightProbe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_night: Option<DayNightCycle>,
}

fn default_time_of_day() -> f64 {
    12.0
}
fn is_default_time(v: &f64) -> bool {
    (*v - 12.0).abs() < 1e-9
}
fn default_exposure() -> f64 {
    1.0
}
fn is_default_exposure(v: &f64) -> bool {
    (*v - 1.0).abs() < 1e-9
}
fn default_tonemap() -> String {
    "filmic".into()
}
fn is_default_tonemap(v: &String) -> bool {
    v == "filmic"
}
fn is_false_bool(v: &bool) -> bool {
    !*v
}
fn default_glow_strength() -> f64 {
    0.6
}
fn is_default_glow(v: &f64) -> bool {
    (*v - 0.6).abs() < 1e-9
}
fn is_zero_f64(v: &f64) -> bool {
    v.abs() < 1e-9
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LightProbe {
    pub id: String,
    #[serde(default = "default_probe_kind")]
    pub kind: String,
    pub position: [f64; 3],
    #[serde(default = "default_probe_range")]
    pub range: f64,
}

fn default_probe_kind() -> String {
    "omni".into()
}
fn default_probe_range() -> f64 {
    8.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DayNightCycle {
    pub enabled: bool,
    pub duration_secs: f64,
    pub start_hour: f64,
    pub dawn_hour: f64,
    pub dusk_hour: f64,
    pub loops: bool,
    #[serde(default = "default_true_dn")]
    pub moon_enabled: bool,
    #[serde(default = "default_true_dn")]
    pub auto_lamps: bool,
    #[serde(default = "default_sky_top_day")]
    pub sky_top_day: String,
    #[serde(default = "default_sky_top_night")]
    pub sky_top_night: String,
    #[serde(default = "default_sky_horizon_dusk")]
    pub sky_horizon_dusk: String,
}
fn default_true_dn() -> bool {
    true
}
fn default_sky_top_day() -> String {
    "#4f9be8".into()
}
fn default_sky_top_night() -> String {
    "#071226".into()
}
fn default_sky_horizon_dusk() -> String {
    "#ff8a4c".into()
}

impl Default for DayNightCycle {
    fn default() -> Self {
        Self {
            enabled: true,
            duration_secs: 120.0,
            start_hour: 12.0,
            dawn_hour: 6.0,
            dusk_hour: 18.0,
            loops: true,
            moon_enabled: true,
            auto_lamps: true,
            sky_top_day: default_sky_top_day(),
            sky_top_night: default_sky_top_night(),
            sky_horizon_dusk: default_sky_horizon_dusk(),
        }
    }
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            sky_preset: default_sky_preset(),
            ambient_color: default_ambient_color(),
            ambient_energy: default_ambient_energy(),
            sky_top_color: default_sky_top(),
            sky_bottom_color: default_sky_bottom(),
            ground_color: default_ground_color(),
            fog_enabled: false,
            fog_color: default_fog_color(),
            fog_density: default_fog_density(),
            sun_color: default_sun_color(),
            sun_energy: default_sun_energy(),
            sun_direction_deg: default_sun_dir(),
            time_of_day: default_time_of_day(),
            exposure: default_exposure(),
            tonemap: default_tonemap(),
            glow_enabled: false,
            glow_strength: default_glow_strength(),
            clouds: false,
            stars: false,
            fog_height: 0.0,
            fog_volumetric: false,
            lightmap_mode: String::new(),
            probes: Vec::new(),
            day_night: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpawnPoint {
    pub id: String,
    pub node_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardDef {
    pub id: String,
    pub card_type: String,
    #[serde(default)]
    pub params: BTreeMap<String, serde_json::Value>,
    #[serde(default = "default_true", skip_serializing_if = "is_true_value")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "is_false_value")]
    pub breakpoint: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BehaviorDef {
    pub id: String,
    pub target_node_id: String,
    pub card_kind: String,
    #[serde(default)]
    pub params: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub sentence_fa: String,
    #[serde(default)]
    pub sentence_en: String,
    /// Stage 15 behavior card stack (trigger, conditions, actions). Empty for
    /// legacy single-kind behavior cards so earlier canonical hashes stay
    /// byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<CardDef>,
    #[serde(default = "default_true", skip_serializing_if = "is_true_value")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "is_false_value")]
    pub once: bool,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub cooldown_secs: f64,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub priority: i32,
}

fn is_true_value(v: &bool) -> bool {
    *v
}
fn is_false_value(v: &bool) -> bool {
    !*v
}
fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetRef {
    pub id: String,
    pub hash: String,
    pub kind: AssetKind,
    pub path: String,
    pub source_url: String,
    pub licence: String,
    #[serde(default)]
    pub licence_url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub retrieved_at: String,
    #[serde(default)]
    pub original_name: String,
    #[serde(default)]
    pub optimized_variants: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum AssetKind {
    Model,
    Texture,
    Material,
    Rig,
    Animation,
    Audio,
    Font,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "default_preset")]
    pub preset: Preset,
    #[serde(default)]
    pub advanced: AdvancedGraphics,
    #[serde(default)]
    pub input: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub audio: AudioSettings,
    #[serde(default)]
    pub export: ExportSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preset: Preset::Balanced,
            advanced: AdvancedGraphics::default(),
            input: default_input_map(),
            audio: AudioSettings::default(),
            export: ExportSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Weak,
    Balanced,
    Ultra,
}

fn default_preset() -> Preset {
    Preset::Balanced
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedGraphics {
    #[serde(default = "default_render_scale")]
    pub render_scale: f64,
    #[serde(default = "default_shadow_quality")]
    pub shadow_quality: String,
    #[serde(default = "default_max_lights")]
    pub max_lights: u32,
    #[serde(default = "default_texture_max")]
    pub texture_max: u32,
    #[serde(default = "default_particle_multiplier")]
    pub particle_multiplier: f64,
    #[serde(default = "default_aa_mode")]
    pub aa_mode: String,
    /// Stage 14 advanced knobs are skip-default so legacy canonical hashes
    /// stay byte-identical for projects on the balanced defaults.
    #[serde(
        default = "default_shadow_distance",
        skip_serializing_if = "is_default_shadow_distance"
    )]
    pub shadow_distance: f64,
    #[serde(
        default = "default_lod_far",
        skip_serializing_if = "is_default_lod_far"
    )]
    pub lod_far: f64,
    #[serde(
        default = "default_physics_tick_hz",
        skip_serializing_if = "is_default_physics_tick_hz"
    )]
    pub physics_tick_hz: u32,
    #[serde(
        default = "default_effects_mode",
        skip_serializing_if = "is_default_effects_mode"
    )]
    pub effects: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub dynamic_resolution: bool,
    #[serde(
        default = "default_fps_target",
        skip_serializing_if = "is_default_fps_target"
    )]
    pub fps_target: u32,
}

impl AdvancedGraphics {
    pub fn from_preset(preset: Preset) -> Self {
        crate::graphics::advanced_for_preset(preset)
    }

    pub fn is_preset_default(&self, preset: Preset) -> bool {
        *self == crate::graphics::advanced_for_preset(preset)
    }
}

impl Default for AdvancedGraphics {
    fn default() -> Self {
        Self {
            render_scale: default_render_scale(),
            shadow_quality: default_shadow_quality(),
            max_lights: default_max_lights(),
            texture_max: default_texture_max(),
            particle_multiplier: default_particle_multiplier(),
            aa_mode: default_aa_mode(),
            shadow_distance: default_shadow_distance(),
            lod_far: default_lod_far(),
            physics_tick_hz: default_physics_tick_hz(),
            effects: default_effects_mode(),
            dynamic_resolution: false,
            fps_target: default_fps_target(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AudioSettings {
    #[serde(default = "default_master_volume")]
    pub master_volume: f64,
    #[serde(default = "default_music_volume")]
    pub music_volume: f64,
    #[serde(default = "default_sfx_volume")]
    pub sfx_volume: f64,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master_volume: default_master_volume(),
            music_volume: default_music_volume(),
            sfx_volume: default_sfx_volume(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportSettings {
    #[serde(default)]
    pub windows: ExportPreset,
    #[serde(default)]
    pub android: ExportPreset,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            windows: ExportPreset {
                name: "Build".to_string(),
                package_id: "com.example.mygame".to_string(),
                version: "0.1.0".to_string(),
                graphics_default: Preset::Balanced,
                orientation: "landscape".to_string(),
                embed_pck: true,
                icon_asset_id: None,
                licence_report: true,
            },
            android: ExportPreset {
                name: "Build".to_string(),
                package_id: "com.example.mygame".to_string(),
                version: "0.1.0".to_string(),
                graphics_default: Preset::Weak,
                orientation: "landscape".to_string(),
                embed_pck: true,
                icon_asset_id: None,
                licence_report: true,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExportPreset {
    #[serde(default = "default_build_name")]
    pub name: String,
    #[serde(default = "default_package")]
    pub package_id: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_preset")]
    pub graphics_default: Preset,
    #[serde(default = "default_orientation")]
    pub orientation: String,
    #[serde(default = "default_true")]
    pub embed_pck: bool,
    #[serde(default)]
    pub icon_asset_id: Option<String>,
    #[serde(default = "default_true")]
    pub licence_report: bool,
}

impl Default for ExportPreset {
    fn default() -> Self {
        Self {
            name: default_build_name(),
            package_id: default_package(),
            version: default_version(),
            graphics_default: default_preset(),
            orientation: default_orientation(),
            embed_pck: true,
            icon_asset_id: None,
            licence_report: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    #[serde(default = "default_creator")]
    pub creator_corner: BTreeMap<String, String>,
    #[serde(default)]
    pub licence_summary: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

impl Default for Meta {
    fn default() -> Self {
        let mut creator_corner = BTreeMap::new();
        creator_corner.insert("name".into(), "Amin".into());
        Self {
            creator_corner,
            licence_summary: Vec::new(),
            notes: String::new(),
        }
    }
}

pub fn default_input_map() -> BTreeMap<String, Vec<String>> {
    let mut map = BTreeMap::new();
    map.insert("move_forward".into(), vec!["W".into(), "Up".into()]);
    map.insert("move_back".into(), vec!["S".into(), "Down".into()]);
    map.insert("move_left".into(), vec!["A".into(), "Left".into()]);
    map.insert("move_right".into(), vec!["D".into(), "Right".into()]);
    map.insert("jump".into(), vec!["Space".into()]);
    map.insert("run".into(), vec!["Shift".into()]);
    map.insert("restart".into(), vec!["R".into()]);
    map
}

// ---- default helpers ----
fn default_color() -> String {
    "#7ec8e3".into()
}
fn default_roughness() -> f64 {
    0.65
}
fn default_uv_scale() -> f64 {
    1.0
}
fn default_light_type() -> String {
    "directional".into()
}
fn default_white() -> [f64; 3] {
    [1.0, 1.0, 1.0]
}
fn default_light_energy() -> f64 {
    1.0
}
fn default_light_range() -> f64 {
    12.0
}
fn default_sun_dir() -> [f64; 3] {
    [-50.0, -35.0, 0.0]
}
fn default_fov() -> f64 {
    60.0
}
fn default_cam_distance() -> f64 {
    5.5
}
fn default_cam_height() -> f64 {
    2.2
}
fn default_smoothing() -> f64 {
    8.0
}
fn default_box() -> String {
    "box".into()
}
fn default_box_size() -> [f64; 3] {
    [1.0, 1.0, 1.0]
}
fn default_radius() -> f64 {
    0.5
}
fn default_height() -> f64 {
    2.0
}
fn default_capsule_radius() -> f64 {
    0.35
}
fn default_capsule_height() -> f64 {
    1.6
}
fn default_layer() -> String {
    "World".into()
}
fn default_static() -> String {
    "static".into()
}
fn default_mass() -> f64 {
    1.0
}
fn default_friction() -> f64 {
    0.6
}
fn default_gravity_scale() -> f64 {
    1.0
}
fn default_walk_speed() -> f64 {
    4.5
}
fn default_run_speed() -> f64 {
    7.0
}
fn default_accel() -> f64 {
    18.0
}
fn default_jump_height() -> f64 {
    1.6
}
fn default_gravity() -> f64 {
    20.0
}
fn default_coyote() -> f64 {
    0.12
}
fn default_jump_buffer() -> f64 {
    0.12
}
fn default_step_offset() -> f64 {
    0.35
}
fn default_slope_limit() -> f64 {
    45.0
}
fn default_volume_db() -> f64 {
    -6.0
}
fn default_particles() -> u32 {
    24
}
fn default_lifetime() -> f64 {
    0.8
}
fn default_unit_box() -> [f64; 3] {
    [1.0, 1.0, 1.0]
}
fn default_plane_size() -> [f64; 3] {
    [40.0, 0.2, 40.0]
}
fn default_ramp_size() -> [f64; 3] {
    [3.0, 0.5, 4.0]
}
fn default_mover_speed() -> f64 {
    2.0
}
fn default_mover_pause() -> f64 {
    1.0
}
fn default_sky_preset() -> String {
    "day".into()
}
fn default_ambient_color() -> [f64; 3] {
    [0.62, 0.72, 0.9]
}
fn default_ambient_energy() -> f64 {
    0.45
}
fn default_sky_top() -> [f64; 3] {
    [0.28, 0.55, 0.85]
}
fn default_sky_bottom() -> [f64; 3] {
    [0.85, 0.92, 1.0]
}
fn default_ground_color() -> [f64; 3] {
    [0.32, 0.44, 0.36]
}
fn default_fog_color() -> [f64; 3] {
    [0.76, 0.84, 0.92]
}
fn default_fog_density() -> f64 {
    0.008
}
fn default_sun_color() -> [f64; 3] {
    [1.0, 0.94, 0.82]
}
fn default_sun_energy() -> f64 {
    1.15
}
fn default_render_scale() -> f64 {
    1.0
}
fn default_shadow_quality() -> String {
    "medium".into()
}
fn default_max_lights() -> u32 {
    8
}
fn default_texture_max() -> u32 {
    1024
}
fn default_particle_multiplier() -> f64 {
    1.0
}
fn default_aa_mode() -> String {
    "fxaa".into()
}
fn default_shadow_distance() -> f64 {
    45.0
}
fn is_default_shadow_distance(v: &f64) -> bool {
    (*v - 45.0).abs() < 1e-9
}
fn default_lod_far() -> f64 {
    100.0
}
fn is_default_lod_far(v: &f64) -> bool {
    (*v - 100.0).abs() < 1e-9
}
fn default_physics_tick_hz() -> u32 {
    60
}
fn is_default_physics_tick_hz(v: &u32) -> bool {
    *v == 60
}
fn default_effects_mode() -> String {
    "standard".into()
}
fn is_default_effects_mode(v: &String) -> bool {
    v == "standard"
}
fn is_false(v: &bool) -> bool {
    !*v
}
fn default_fps_target() -> u32 {
    60
}
fn is_default_fps_target(v: &u32) -> bool {
    *v == 60
}
fn default_master_volume() -> f64 {
    1.0
}
fn default_music_volume() -> f64 {
    0.7
}
fn default_sfx_volume() -> f64 {
    0.85
}
fn default_build_name() -> String {
    "Build".into()
}
fn default_package() -> String {
    "com.example.mygame".into()
}
fn default_version() -> String {
    "0.1.0".into()
}
fn default_orientation() -> String {
    "landscape".into()
}
fn default_creator() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("name".into(), "Amin".into());
    map
}

/// Preset budgets from docs/05-graphics-pipeline.md. Used by validation,
/// preview budget meter and codegen settings.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PresetBudget {
    pub max_lights: u32,
    pub max_texture: u32,
    pub max_triangles: u32,
    pub max_draw_calls: u32,
    pub max_particles: u32,
    pub max_texture_maps: u32,
    pub max_cards: u32,
    pub max_enemies: u32,
    pub max_animated_characters: u32,
    pub shadows: bool,
    pub shadow_quality: &'static str,
    pub render_scale: f64,
    pub aa_mode: &'static str,
}

pub fn budget_for(preset: Preset) -> PresetBudget {
    match preset {
        Preset::Weak => PresetBudget {
            max_lights: 4,
            max_texture: 512,
            max_triangles: 250_000,
            max_draw_calls: 120,
            max_particles: 500,
            max_texture_maps: 24,
            max_cards: 48,
            max_enemies: 12,
            max_animated_characters: 6,
            shadows: false,
            shadow_quality: "low",
            render_scale: 0.85,
            aa_mode: "none",
        },
        Preset::Balanced => PresetBudget {
            max_lights: 8,
            max_texture: 1024,
            max_triangles: 750_000,
            max_draw_calls: 300,
            max_particles: 2_000,
            max_texture_maps: 48,
            max_cards: 96,
            max_enemies: 32,
            max_animated_characters: 16,
            shadows: true,
            shadow_quality: "medium",
            render_scale: 1.0,
            aa_mode: "fxaa",
        },
        Preset::Ultra => PresetBudget {
            max_lights: 16,
            max_texture: 2048,
            max_triangles: 2_500_000,
            max_draw_calls: 800,
            max_particles: 8_000,
            max_texture_maps: 96,
            max_cards: 192,
            max_enemies: 64,
            max_animated_characters: 32,
            shadows: true,
            shadow_quality: "high",
            render_scale: 1.0,
            aa_mode: "msaa4x",
        },
    }
}

pub fn estimate_triangles(shape: &MeshShape) -> u32 {
    match shape {
        MeshShape::Box { .. } | MeshShape::Plane { .. } | MeshShape::Ramp { .. } => 12,
        MeshShape::Sphere { .. } => 960,
        MeshShape::Cylinder { .. } => 128,
        MeshShape::Capsule { .. } => 320,
        MeshShape::Cone { .. } => 96,
    }
}
