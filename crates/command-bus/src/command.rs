use ir::accessibility::AccessibilityConfig;
use ir::adventure::AdventureConfig;
use ir::agent::{AgentConfig, AgentPlan, VisionRun};
use ir::ai::{AiDifficulty, EnemyAgent, NavMeshConfig};
use ir::anim::AnimConfig;
use ir::audio::AudioConfig;
use ir::characters::{CharacterConfig, CharacterDef};
use ir::combat::CombatConfig;
use ir::coop::CoopConfig;
use ir::cutscene::CutsceneConfig;
use ir::environment::EnvironmentDynamics;
use ir::fps::FpsConfig;
use ir::localisation::TranslationEntry;
use ir::physics_fun::PhysicsFunConfig;
use ir::platformer::PlatformerConfig;
use ir::playtest_bots::BotConfig;
use ir::procedural::{ProcGenConfig, ProcParams};
use ir::profiles_saves::ProfileSaveConfig;
use ir::racing::RacingConfig;
use ir::state_ui::{HudConfig, MenusConfig, SaveConfig, VariableDef};
use ir::terrain::*;
use ir::touch::TouchConfig;
use ir::types::*;
use ir::vfx::VfxConfig;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Closed command set. Every IR mutation goes through one of these commands
/// on the Command Bus; no direct IR write API is exposed outside the bus.
fn default_replace_unlocked() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[allow(clippy::large_enum_variant)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Command {
    CreateNode {
        #[serde(default)]
        scene_id: Option<String>,
        node: Node,
    },
    DeleteNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
    },
    /// Internal restore command used as the inverse of DeleteNodes.
    RestoreNodes {
        #[serde(default)]
        scene_id: Option<String>,
        nodes: Vec<Node>,
        #[serde(default)]
        behaviors: Vec<BehaviorDef>,
        #[serde(default)]
        spawn_points: Vec<SpawnPoint>,
        /// Restore behavior components removed from surviving nodes: (node_id, index, component).
        #[serde(default)]
        restore_components: Vec<(String, usize, Component)>,
    },
    DuplicateNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        /// Deterministic namespace used to derive new ids for copies.
        id_namespace: String,
    },
    ReparentNode {
        node_id: String,
        #[serde(default)]
        new_parent_id: Option<String>,
    },
    RenameNode {
        node_id: String,
        name: String,
    },
    SetTransform {
        node_id: String,
        transform: Transform,
    },
    SetVisible {
        node_id: String,
        visible: bool,
    },
    SetLocked {
        node_id: String,
        locked: bool,
    },
    SetTags {
        node_id: String,
        tags: Vec<String>,
    },
    AddComponent {
        node_id: String,
        component: Component,
        /// Insertion index; omitted appends. Set on inverse of RemoveComponent.
        #[serde(default)]
        index: Option<usize>,
    },
    RemoveComponent {
        node_id: String,
        component_type: String,
    },
    /// Internal inverse of AddComponent: removes the component at exact index.
    RemoveComponentAt {
        node_id: String,
        index: usize,
    },
    SetComponentField {
        node_id: String,
        component_type: String,
        field: String,
        value: Value,
    },
    AddBehaviorCard {
        behavior: BehaviorDef,
    },
    RemoveBehaviorCard {
        behavior_id: String,
    },
    SetBehaviorCard {
        behavior: BehaviorDef,
    },
    // ---- Stage 15 behavior card commands ----
    InsertCardRecipe {
        recipe_id: String,
        target_node_id: String,
        #[serde(default)]
        seed: String,
    },
    AddCard {
        behavior_id: String,
        card: CardDef,
        #[serde(default)]
        index: Option<usize>,
    },
    RemoveCard {
        behavior_id: String,
        card_id: String,
    },
    UpdateCard {
        behavior_id: String,
        card: CardDef,
    },
    ReorderCards {
        behavior_id: String,
        card_ids: Vec<String>,
    },
    SetCardEnabled {
        behavior_id: String,
        card_id: String,
        enabled: bool,
    },
    SetCardBreakpoint {
        behavior_id: String,
        card_id: String,
        breakpoint: bool,
    },
    SetBehaviorRuntime {
        behavior_id: String,
        #[serde(default)]
        enabled: Option<bool>,
        #[serde(default)]
        once: Option<bool>,
        #[serde(default)]
        cooldown_secs: Option<f64>,
        #[serde(default)]
        priority: Option<i32>,
    },
    /// Delete one card from a card stack (always confirmed, undoable).
    RemoveCardFromStack {
        behavior_id: String,
        card_id: String,
    },
    // ---- Stage 16 sentence builder commands ----
    InsertSentence {
        template_id: String,
        #[serde(default)]
        slots: BTreeMap<String, Value>,
        #[serde(default)]
        seed: String,
    },
    SetSentence {
        behavior_id: String,
        template_id: String,
        #[serde(default)]
        slots: BTreeMap<String, Value>,
    },
    /// Internal exact restore used by granular forum/card inverses so sentence
    /// fields restored on Undo match the pre-state byte-for-byte.
    RestoreBehaviorExact {
        behavior: BehaviorDef,
    },
    // ---- Stage 17 variables, HUD, menus and save config ----
    AddVariable {
        variable: VariableDef,
    },
    UpdateVariable {
        variable: VariableDef,
    },
    RemoveVariable {
        variable_id: String,
    },
    SetHudConfig {
        hud: HudConfig,
    },
    SetMenus {
        menus: MenusConfig,
    },
    SetSaveConfig {
        save: SaveConfig,
    },
    // ---- Stage 18 enemy AI and navigation ----
    AddEnemyAgent {
        enemy: EnemyAgent,
    },
    UpdateEnemyAgent {
        enemy: EnemyAgent,
    },
    RemoveEnemyAgent {
        enemy_id: String,
    },
    SetNavConfig {
        nav: NavMeshConfig,
    },
    RebakeNav {
        #[serde(default)]
        scene_id: Option<String>,
    },
    SetAiDifficulty {
        difficulty: AiDifficulty,
    },
    // ---- Stage 19 combat, health, weapons ----
    SetCombatConfig {
        combat: CombatConfig,
    },
    // ---- Stage 20 animation graphs, clips, retargeting ----
    SetAnimConfig {
        anim: AnimConfig,
    },
    // ---- Stage 21 characters, rigs and creator-lite outfits ----
    SetCharacterConfig {
        characters: CharacterConfig,
    },
    CreateCharacter {
        #[serde(default)]
        scene_id: Option<String>,
        character: CharacterDef,
        position: [f64; 3],
    },
    UpdateCharacter {
        character: CharacterDef,
    },
    DeleteCharacter {
        character_id: String,
    },
    // ---- Stage 22 first-person template ----
    SetFpsConfig {
        fps: FpsConfig,
    },
    ApplyFpsTemplate {
        variant: String,
    },
    UpdateFpsTemplate {},
    /// Internal exact snapshot inverse for ApplyFpsTemplate.
    RestoreFpsTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        fps: FpsConfig,
        template_origin: String,
    },
    // ---- Stage 23 racing template ----
    SetRacingConfig {
        racing: RacingConfig,
    },
    ApplyRacingTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    UpdateRacingTemplate {},
    RestoreRacingTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        template_origin: String,
    },
    // ---- Stage 24 adventure: dialogue, quests, inventory ----
    SetAdventureConfig {
        adventure: AdventureConfig,
    },
    ApplyAdventureTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    UpdateAdventureTemplate {},
    RestoreAdventureTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        adventure: AdventureConfig,
        template_origin: String,
    },
    // ---- Stage 25 platformer deep ----
    SetPlatformerConfig {
        platformer: PlatformerConfig,
    },
    ApplyPlatformerTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    UpdatePlatformerTemplate {},
    RestorePlatformerTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        adventure: ir::adventure::AdventureConfig,
        platformer: PlatformerConfig,
        template_origin: String,
    },
    // ---- Stage 26 particles and VFX ----
    SetVfxConfig {
        vfx: VfxConfig,
    },
    ApplyVfxTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    UpdateVfxTemplate {},
    RestoreVfxTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        adventure: ir::adventure::AdventureConfig,
        platformer: PlatformerConfig,
        vfx: VfxConfig,
        template_origin: String,
    },
    // ---- Stage 27 audio: mixer, spatial, music ----
    SetAudioConfig {
        audio: AudioConfig,
    },
    ApplyAudioTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    UpdateAudioTemplate {},
    RestoreAudioTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        adventure: ir::adventure::AdventureConfig,
        platformer: PlatformerConfig,
        vfx: VfxConfig,
        audio: AudioConfig,
        template_origin: String,
    },
    // ---- Stage 28 cutscenes: camera timeline, shots, tracks ----
    SetCutsceneConfig {
        cutscene: CutsceneConfig,
    },
    ApplyCutsceneTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    BuildCutsceneFromDescription {
        description: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    UpdateCutsceneTemplate {},
    RestoreCutsceneTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        adventure: ir::adventure::AdventureConfig,
        platformer: PlatformerConfig,
        vfx: VfxConfig,
        audio: AudioConfig,
        cutscene: CutsceneConfig,
        template_origin: String,
    },
    // ---- Stage 29 local co-op: slots, camera, HUD, rules ----
    SetCoopConfig {
        coop: CoopConfig,
    },
    ApplyCoopTemplate {
        variant: String,
        #[serde(default)]
        seed: Option<u64>,
    },
    ConvertSceneToCoop {
        mode: String,
    },
    UpdateCoopTemplate {},
    RestoreCoopTemplateSnapshot {
        scene_index: usize,
        scene: Scene,
        behaviors: Vec<BehaviorDef>,
        combat: CombatConfig,
        ai: ir::ai::AiConfig,
        state_ui: ir::state_ui::StateUiConfig,
        anim: AnimConfig,
        characters: ir::characters::CharacterConfig,
        fps: FpsConfig,
        racing: RacingConfig,
        adventure: ir::adventure::AdventureConfig,
        platformer: PlatformerConfig,
        vfx: VfxConfig,
        audio: AudioConfig,
        cutscene: CutsceneConfig,
        coop: CoopConfig,
        template_origin: String,
    },
    RestoreCoopConvertSnapshot {
        scene_index: usize,
        scene: Scene,
        coop: CoopConfig,
    },
    // ---- Stage 34 seeded procedural generation (city, forest, rooms) ----
    GenerateProc {
        generator: String,
        seed: u64,
        params: ProcParams,
        #[serde(default = "default_replace_unlocked")]
        replace_unlocked: bool,
    },
    SetProcBatchLocked {
        batch_id: String,
        locked: bool,
    },
    DeleteProcBatch {
        batch_id: String,
    },
    RestoreProcGenSnapshot {
        scene_index: usize,
        scene: Scene,
        procedural: ProcGenConfig,
    },
    // ---- Stage 35 dialogue localisation, string table and translations ----
    ImportTranslations {
        entries: Vec<TranslationEntry>,
    },
    RestoreTranslationsSnapshot {
        strings: BTreeMap<String, BTreeMap<String, String>>,
        adventure: ir::adventure::AdventureConfig,
    },
    // ---- Stage 36 mobile touch controls ----
    SetTouchConfig {
        touch: TouchConfig,
    },
    // ---- Stage 30 agent chat, plan and checklist ----
    SetAgentConfig {
        agent: AgentConfig,
    },
    SaveAgentPlan {
        plan: AgentPlan,
    },
    UpdateAgentPlan {
        plan: AgentPlan,
    },
    ApproveAgentPlan {
        plan_id: String,
    },
    RejectAgentPlan {
        plan_id: String,
    },
    UpdateAgentProgress {
        plan_id: String,
        plan_status: String,
        #[serde(default)]
        step_id: String,
        #[serde(default)]
        step_status: String,
        #[serde(default)]
        error_fa: String,
        #[serde(default)]
        error_en: String,
        #[serde(default)]
        result_hash: String,
    },
    RetryAgentStep {
        plan_id: String,
        step_id: String,
    },
    SaveVisionRun {
        run: VisionRun,
    },
    // ---- Stage 41 plugin registry ----
    /// Install, revoke or update the plugin registry in one undoable transaction.
    SetPlugins {
        plugins: ir::plugin::PluginRegistry,
    },
    /// Stage 42 replace the visual scripting graph config in one undoable transaction.
    SetGraphConfig {
        graph: ir::graph::GraphConfig,
    },
    /// Stage 43 replace safe code modules in one undoable transaction (history captured).
    SetCodeConfig {
        code: ir::code::CodeConfig,
    },
    /// Stage 44 replace material/shader graphs and assignments in one transaction.
    SetMaterialGraphConfig {
        config: ir::shader_graph::MaterialGraphConfig,
    },
    /// Stage 45 replace water, weather schedule/lightning and day-night extras.
    SetEnvironmentConfig {
        config: EnvironmentDynamics,
    },
    /// Stage 46 replace destructibles, joints and ragdolls in one transaction.
    SetPhysicsFunConfig {
        config: PhysicsFunConfig,
    },
    /// Stage 47 replace profiles, save schema and achievements in one transaction.
    SetProfileSaveConfig {
        config: ProfileSaveConfig,
    },
    /// Stage 48 replace accessibility options, subtitles, remaps and flash guard.
    SetAccessibilityConfig {
        config: AccessibilityConfig,
    },
    /// Stage 49 replace playtest bot suite configuration in one transaction.
    SetBotConfig {
        config: BotConfig,
    },
    InstallAsset {
        asset: AssetRef,
    },
    RemoveAsset {
        asset_id: String,
    },
    SetTexture {
        node_id: String,
        #[serde(default)]
        texture_asset_id: Option<String>,
    },
    SetEnvironment {
        #[serde(default)]
        scene_id: Option<String>,
        environment: Environment,
    },
    SetPreset {
        preset: Preset,
    },
    /// Switch preset while keeping the user's custom advanced knobs.
    SetPresetKeepAdvanced {
        preset: Preset,
    },
    SetAdvancedGraphics {
        advanced: AdvancedGraphics,
    },
    /// Internal-safe reset of advanced knobs to the active preset defaults.
    ResetAdvancedGraphics {},
    SetProjectName {
        name_fa: String,
        name_en: String,
    },
    SetStrings {
        locale: String,
        entries: BTreeMap<String, String>,
    },
    SetExportSettings {
        export: ExportSettings,
    },
    // ---- Stage 02 additions: full IR coverage ----
    SetSceneName {
        scene_id: String,
        name_fa: String,
        name_en: String,
    },
    SetSpawnPoints {
        #[serde(default)]
        scene_id: Option<String>,
        spawn_points: Vec<SpawnPoint>,
    },
    SetInputMap {
        input: BTreeMap<String, Vec<String>>,
    },
    SetAudioSettings {
        audio: AudioSettings,
    },
    /// Broad/destructive: replaces a whole scene. Requires confirmation.
    ReplaceScene {
        scene_id: String,
        scene: Scene,
    },
    /// Broad: bulk re-material of several nodes in one transaction. Requires confirmation.
    BulkRematerial {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        roughness: Option<f64>,
        #[serde(default)]
        metalness: Option<f64>,
    },
    // ---- Internal inverse helpers (never accepted from UI/agent) ----
    RestoreComponents {
        entries: Vec<(String, usize, Component)>,
    },
    SetComponentAtIndex {
        node_id: String,
        index: usize,
        component: Component,
    },
    RemoveLocale {
        locale: String,
    },
    // ---- Stage 10 terrain commands ----
    CreateTerrain {
        #[serde(default)]
        scene_id: Option<String>,
        resolution: u32,
        size: [f64; 2],
        height_scale: f64,
        #[serde(default)]
        seed: u64,
    },
    /// Broad: removes the whole terrain from a scene. Requires confirmation.
    DeleteTerrain {
        #[serde(default)]
        scene_id: Option<String>,
    },
    TerrainSculpt {
        #[serde(default)]
        scene_id: Option<String>,
        stroke: TerrainSculptStroke,
    },
    TerrainPaint {
        #[serde(default)]
        scene_id: Option<String>,
        stroke: TerrainPaintStroke,
    },
    TerrainHoleBrush {
        #[serde(default)]
        scene_id: Option<String>,
        dabs: Vec<TerrainDab>,
        hole: bool,
    },
    TerrainFlattenPad {
        #[serde(default)]
        scene_id: Option<String>,
        #[serde(default)]
        center: Option<[f64; 2]>,
        radius: f64,
        blend_radius: f64,
        /// Target height in metres relative to terrain origin.
        #[serde(default)]
        target_height: Option<f64>,
        #[serde(default)]
        node_id: Option<String>,
    },
    /// Broad: overwrites the heightmap with a seeded generator. Requires confirmation.
    TerrainGenerate {
        #[serde(default)]
        scene_id: Option<String>,
        preset: String,
        seed: u64,
        amplitude: f64,
        #[serde(default)]
        erosion_passes: u32,
    },
    TerrainSetLayers {
        #[serde(default)]
        scene_id: Option<String>,
        layers: Vec<TerrainLayer>,
    },
    /// Broad: repaints the splat map from slope/height rules. Requires confirmation.
    TerrainAutoPaint {
        #[serde(default)]
        scene_id: Option<String>,
        slope_threshold_deg: f64,
        water_level: f64,
    },
    /// Broad: resamples heightmap/splat/holes to a new resolution. Requires confirmation.
    TerrainSetResolution {
        #[serde(default)]
        scene_id: Option<String>,
        resolution: u32,
    },
    TerrainSetScatter {
        #[serde(default)]
        scene_id: Option<String>,
        scatter: TerrainScatter,
    },
    /// Internal inverse helper restoring a full terrain snapshot.
    RestoreTerrain {
        #[serde(default)]
        scene_id: Option<String>,
        #[serde(default)]
        terrain: Option<Terrain>,
    },
    /// Internal inverse helper restoring only dirty tiles of a terrain grid.
    TerrainRestoreGrid {
        #[serde(default)]
        scene_id: Option<String>,
        /// "heightmap" | "splat" | "holes"
        grid: String,
        tile_size: u32,
        channels: u32,
        tiles: Vec<TerrainGridTile>,
    },
    // ---- Stage 11 level building commands ----
    CreatePrefabFromNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        name_fa: String,
        name_en: String,
        #[serde(default)]
        prefab_id: Option<String>,
    },
    InsertPrefabInstance {
        #[serde(default)]
        scene_id: Option<String>,
        prefab_id: String,
        position: [f64; 3],
        #[serde(default)]
        rotation_deg: Option<[f64; 3]>,
        #[serde(default)]
        scale: Option<[f64; 3]>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        node_id: Option<String>,
    },
    /// Broad: removes a prefab definition (must have no live instances).
    DeletePrefab {
        prefab_id: String,
    },
    /// Broad: edits a prefab definition; all instances update (overrides kept).
    UpdatePrefab {
        prefab: PrefabDef,
    },
    SetPrefabOverride {
        node_id: String,
        prefab_node_id: String,
        field: String,
        value: Value,
    },
    ClearPrefabOverride {
        node_id: String,
        prefab_node_id: String,
        field: String,
    },
    /// Seeded prefab scatter as one transaction; same group_tag replaces.
    ScatterPlace {
        #[serde(default)]
        scene_id: Option<String>,
        prefab_id: String,
        count: u32,
        center: [f64; 3],
        radius: f64,
        seed: u64,
        #[serde(default)]
        min_spacing: f64,
        #[serde(default = "default_scale_one")]
        scale_min: f64,
        #[serde(default = "default_scale_one")]
        scale_max: f64,
        #[serde(default)]
        random_rotation: bool,
        #[serde(default)]
        group_tag: Option<String>,
    },
    ArrayDuplicate {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        copies: u32,
        offset: [f64; 3],
        id_namespace: String,
    },
    DuplicateAlongPath {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        points: Vec<[f64; 3]>,
        id_namespace: String,
    },
    MirrorDuplicate {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        /// "x" | "y" | "z"
        axis: String,
        plane: f64,
        id_namespace: String,
    },
    AlignNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        /// minX|centerX|maxX|minY|centerY|maxY|minZ|centerZ|maxZ
        mode: String,
    },
    DistributeNodes {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        /// "x" | "y" | "z"
        axis: String,
        /// "even" | "spacing"
        mode: String,
        #[serde(default)]
        spacing: Option<f64>,
    },
    // Internal prefab inverse helpers.
    RemovePrefabDef {
        prefab_id: String,
    },
    RestorePrefabDef {
        prefab: PrefabDef,
    },
    // ---- Stage 12 PBR material commands ----
    ApplyMaterialPreset {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        /// metal|wood|stone|plastic|glass|emissive|toon
        preset: String,
    },
    CopyMaterial {
        from_node_id: String,
        to_node_ids: Vec<String>,
    },
    SetMaterialOverride {
        node_id: String,
        field: String,
        value: Value,
    },
    ResetMaterialOverrides {
        node_id: String,
    },
    CreateMaterialDef {
        material: MaterialDef,
    },
    /// Broad: edits a shared material base and updates linked instances.
    UpdateMaterialDef {
        material: MaterialDef,
    },
    /// Broad: deletes a material library entry.
    DeleteMaterialDef {
        material_id: String,
    },
    ApplyMaterialDef {
        #[serde(default)]
        scene_id: Option<String>,
        node_ids: Vec<String>,
        material_id: String,
        #[serde(default)]
        variant: Option<String>,
    },
    // Internal material inverse helpers.
    RestoreNodeComponents {
        node_id: String,
        components: Vec<Component>,
    },
    RemoveMaterialDef {
        material_id: String,
    },
    RestoreMaterialDef {
        material: MaterialDef,
    },
    // ---- Stage 13 lighting commands ----
    ApplyMoodPreset {
        #[serde(default)]
        scene_id: Option<String>,
        /// clear_day|sunset|night|horror|underwater
        preset: String,
    },
    SetTimeOfDay {
        #[serde(default)]
        scene_id: Option<String>,
        hour: f64,
    },
    SetDayNight {
        #[serde(default)]
        scene_id: Option<String>,
        #[serde(default)]
        day_night: Option<DayNightCycle>,
    },
    AddLightProbe {
        #[serde(default)]
        scene_id: Option<String>,
        probe: LightProbe,
    },
    RemoveLightProbe {
        #[serde(default)]
        scene_id: Option<String>,
        probe_id: String,
    },
}

fn default_scale_one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TerrainGridTile {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// f32 little-endian bytes for heightmap, u8 bytes for splat/holes.
    pub data: String,
}

impl Command {
    pub fn kind(&self) -> &'static str {
        match self {
            Command::CreateNode { .. } => "createNode",
            Command::DeleteNodes { .. } => "deleteNodes",
            Command::RestoreNodes { .. } => "restoreNodes",
            Command::DuplicateNodes { .. } => "duplicateNodes",
            Command::ReparentNode { .. } => "reparentNode",
            Command::RenameNode { .. } => "renameNode",
            Command::SetTransform { .. } => "setTransform",
            Command::SetVisible { .. } => "setVisible",
            Command::SetLocked { .. } => "setLocked",
            Command::SetTags { .. } => "setTags",
            Command::AddComponent { .. } => "addComponent",
            Command::RemoveComponent { .. } => "removeComponent",
            Command::RemoveComponentAt { .. } => "removeComponentAt",
            Command::SetComponentField { .. } => "setComponentField",
            Command::AddBehaviorCard { .. } => "addBehaviorCard",
            Command::RemoveBehaviorCard { .. } => "removeBehaviorCard",
            Command::SetBehaviorCard { .. } => "setBehaviorCard",
            Command::InsertCardRecipe { .. } => "insertCardRecipe",
            Command::AddCard { .. } => "addCard",
            Command::RemoveCard { .. } => "removeCard",
            Command::UpdateCard { .. } => "updateCard",
            Command::ReorderCards { .. } => "reorderCards",
            Command::SetCardEnabled { .. } => "setCardEnabled",
            Command::SetCardBreakpoint { .. } => "setCardBreakpoint",
            Command::SetBehaviorRuntime { .. } => "setBehaviorRuntime",
            Command::RemoveCardFromStack { .. } => "removeCardFromStack",
            Command::InsertSentence { .. } => "insertSentence",
            Command::SetSentence { .. } => "setSentence",
            Command::RestoreBehaviorExact { .. } => "restoreBehaviorExact",
            Command::AddVariable { .. } => "addVariable",
            Command::UpdateVariable { .. } => "updateVariable",
            Command::RemoveVariable { .. } => "removeVariable",
            Command::SetHudConfig { .. } => "setHudConfig",
            Command::SetMenus { .. } => "setMenus",
            Command::SetSaveConfig { .. } => "setSaveConfig",
            Command::AddEnemyAgent { .. } => "addEnemyAgent",
            Command::UpdateEnemyAgent { .. } => "updateEnemyAgent",
            Command::RemoveEnemyAgent { .. } => "removeEnemyAgent",
            Command::SetNavConfig { .. } => "setNavConfig",
            Command::RebakeNav { .. } => "rebakeNav",
            Command::SetAiDifficulty { .. } => "setAiDifficulty",
            Command::SetCombatConfig { .. } => "setCombatConfig",
            Command::SetAnimConfig { .. } => "setAnimConfig",
            Command::SetCharacterConfig { .. } => "setCharacterConfig",
            Command::CreateCharacter { .. } => "createCharacter",
            Command::UpdateCharacter { .. } => "updateCharacter",
            Command::DeleteCharacter { .. } => "deleteCharacter",
            Command::SetFpsConfig { .. } => "setFpsConfig",
            Command::ApplyFpsTemplate { .. } => "applyFpsTemplate",
            Command::UpdateFpsTemplate {} => "updateFpsTemplate",
            Command::RestoreFpsTemplateSnapshot { .. } => "restoreFpsTemplateSnapshot",
            Command::SetRacingConfig { .. } => "setRacingConfig",
            Command::ApplyRacingTemplate { .. } => "applyRacingTemplate",
            Command::UpdateRacingTemplate {} => "updateRacingTemplate",
            Command::RestoreRacingTemplateSnapshot { .. } => "restoreRacingTemplateSnapshot",
            Command::SetAdventureConfig { .. } => "setAdventureConfig",
            Command::ApplyAdventureTemplate { .. } => "applyAdventureTemplate",
            Command::UpdateAdventureTemplate {} => "updateAdventureTemplate",
            Command::RestoreAdventureTemplateSnapshot { .. } => "restoreAdventureTemplateSnapshot",
            Command::SetPlatformerConfig { .. } => "setPlatformerConfig",
            Command::ApplyPlatformerTemplate { .. } => "applyPlatformerTemplate",
            Command::UpdatePlatformerTemplate {} => "updatePlatformerTemplate",
            Command::RestorePlatformerTemplateSnapshot { .. } => {
                "restorePlatformerTemplateSnapshot"
            }
            Command::SetVfxConfig { .. } => "setVfxConfig",
            Command::ApplyVfxTemplate { .. } => "applyVfxTemplate",
            Command::UpdateVfxTemplate {} => "updateVfxTemplate",
            Command::RestoreVfxTemplateSnapshot { .. } => "restoreVfxTemplateSnapshot",
            Command::SetAudioConfig { .. } => "setAudioConfig",
            Command::ApplyAudioTemplate { .. } => "applyAudioTemplate",
            Command::UpdateAudioTemplate {} => "updateAudioTemplate",
            Command::RestoreAudioTemplateSnapshot { .. } => "restoreAudioTemplateSnapshot",
            Command::SetCutsceneConfig { .. } => "setCutsceneConfig",
            Command::ApplyCutsceneTemplate { .. } => "applyCutsceneTemplate",
            Command::BuildCutsceneFromDescription { .. } => "buildCutsceneFromDescription",
            Command::UpdateCutsceneTemplate {} => "updateCutsceneTemplate",
            Command::RestoreCutsceneTemplateSnapshot { .. } => "restoreCutsceneTemplateSnapshot",
            Command::SetCoopConfig { .. } => "setCoopConfig",
            Command::ApplyCoopTemplate { .. } => "applyCoopTemplate",
            Command::ConvertSceneToCoop { .. } => "convertSceneToCoop",
            Command::UpdateCoopTemplate {} => "updateCoopTemplate",
            Command::RestoreCoopTemplateSnapshot { .. } => "restoreCoopTemplateSnapshot",
            Command::RestoreCoopConvertSnapshot { .. } => "restoreCoopConvertSnapshot",
            Command::GenerateProc { .. } => "generateProc",
            Command::SetProcBatchLocked { .. } => "setProcBatchLocked",
            Command::DeleteProcBatch { .. } => "deleteProcBatch",
            Command::RestoreProcGenSnapshot { .. } => "restoreProcGenSnapshot",
            Command::ImportTranslations { .. } => "importTranslations",
            Command::RestoreTranslationsSnapshot { .. } => "restoreTranslationsSnapshot",
            Command::SetTouchConfig { .. } => "setTouchConfig",
            Command::SetAgentConfig { .. } => "setAgentConfig",
            Command::SaveAgentPlan { .. } => "saveAgentPlan",
            Command::UpdateAgentPlan { .. } => "updateAgentPlan",
            Command::ApproveAgentPlan { .. } => "approveAgentPlan",
            Command::RejectAgentPlan { .. } => "rejectAgentPlan",
            Command::UpdateAgentProgress { .. } => "updateAgentProgress",
            Command::RetryAgentStep { .. } => "retryAgentStep",
            Command::SaveVisionRun { .. } => "saveVisionRun",
            Command::SetPlugins { .. } => "setPlugins",
            Command::SetGraphConfig { .. } => "setGraphConfig",
            Command::SetCodeConfig { .. } => "setCodeConfig",
            Command::SetMaterialGraphConfig { .. } => "setMaterialGraphConfig",
            Command::SetEnvironmentConfig { .. } => "setEnvironmentConfig",
            Command::SetPhysicsFunConfig { .. } => "setPhysicsFunConfig",
            Command::SetProfileSaveConfig { .. } => "setProfileSaveConfig",
            Command::SetAccessibilityConfig { .. } => "setAccessibilityConfig",
            Command::SetBotConfig { .. } => "setBotConfig",
            Command::InstallAsset { .. } => "installAsset",
            Command::RemoveAsset { .. } => "removeAsset",
            Command::SetTexture { .. } => "setTexture",
            Command::SetEnvironment { .. } => "setEnvironment",
            Command::SetPreset { .. } => "setPreset",
            Command::SetPresetKeepAdvanced { .. } => "setPresetKeepAdvanced",
            Command::SetAdvancedGraphics { .. } => "setAdvancedGraphics",
            Command::ResetAdvancedGraphics { .. } => "resetAdvancedGraphics",
            Command::SetProjectName { .. } => "setProjectName",
            Command::SetStrings { .. } => "setStrings",
            Command::SetExportSettings { .. } => "setExportSettings",
            Command::SetSceneName { .. } => "setSceneName",
            Command::SetSpawnPoints { .. } => "setSpawnPoints",
            Command::SetInputMap { .. } => "setInputMap",
            Command::SetAudioSettings { .. } => "setAudioSettings",
            Command::ReplaceScene { .. } => "replaceScene",
            Command::BulkRematerial { .. } => "bulkRematerial",
            Command::RestoreComponents { .. } => "restoreComponents",
            Command::SetComponentAtIndex { .. } => "setComponentAtIndex",
            Command::RemoveLocale { .. } => "removeLocale",
            Command::CreateTerrain { .. } => "createTerrain",
            Command::DeleteTerrain { .. } => "deleteTerrain",
            Command::TerrainSculpt { .. } => "terrainSculpt",
            Command::TerrainPaint { .. } => "terrainPaint",
            Command::TerrainHoleBrush { .. } => "terrainHoleBrush",
            Command::TerrainFlattenPad { .. } => "terrainFlattenPad",
            Command::TerrainGenerate { .. } => "terrainGenerate",
            Command::TerrainSetLayers { .. } => "terrainSetLayers",
            Command::TerrainAutoPaint { .. } => "terrainAutoPaint",
            Command::TerrainSetResolution { .. } => "terrainSetResolution",
            Command::TerrainSetScatter { .. } => "terrainSetScatter",
            Command::RestoreTerrain { .. } => "restoreTerrain",
            Command::TerrainRestoreGrid { .. } => "terrainRestoreGrid",
            Command::CreatePrefabFromNodes { .. } => "createPrefabFromNodes",
            Command::InsertPrefabInstance { .. } => "insertPrefabInstance",
            Command::DeletePrefab { .. } => "deletePrefab",
            Command::UpdatePrefab { .. } => "updatePrefab",
            Command::SetPrefabOverride { .. } => "setPrefabOverride",
            Command::ClearPrefabOverride { .. } => "clearPrefabOverride",
            Command::ScatterPlace { .. } => "scatterPlace",
            Command::ArrayDuplicate { .. } => "arrayDuplicate",
            Command::DuplicateAlongPath { .. } => "duplicateAlongPath",
            Command::MirrorDuplicate { .. } => "mirrorDuplicate",
            Command::AlignNodes { .. } => "alignNodes",
            Command::DistributeNodes { .. } => "distributeNodes",
            Command::RemovePrefabDef { .. } => "removePrefabDef",
            Command::RestorePrefabDef { .. } => "restorePrefabDef",
            Command::ApplyMaterialPreset { .. } => "applyMaterialPreset",
            Command::CopyMaterial { .. } => "copyMaterial",
            Command::SetMaterialOverride { .. } => "setMaterialOverride",
            Command::ResetMaterialOverrides { .. } => "resetMaterialOverrides",
            Command::CreateMaterialDef { .. } => "createMaterialDef",
            Command::UpdateMaterialDef { .. } => "updateMaterialDef",
            Command::DeleteMaterialDef { .. } => "deleteMaterialDef",
            Command::ApplyMaterialDef { .. } => "applyMaterialDef",
            Command::RestoreNodeComponents { .. } => "restoreNodeComponents",
            Command::RemoveMaterialDef { .. } => "removeMaterialDef",
            Command::RestoreMaterialDef { .. } => "restoreMaterialDef",
            Command::ApplyMoodPreset { .. } => "applyMoodPreset",
            Command::SetTimeOfDay { .. } => "setTimeOfDay",
            Command::SetDayNight { .. } => "setDayNight",
            Command::AddLightProbe { .. } => "addLightProbe",
            Command::RemoveLightProbe { .. } => "removeLightProbe",
        }
    }

    /// Commands that are internal inverse helpers are not accepted from users
    /// or agents directly.
    pub fn is_internal(&self) -> bool {
        matches!(
            self,
            Command::RestoreNodes { .. }
                | Command::RemoveComponentAt { .. }
                | Command::RestoreComponents { .. }
                | Command::SetComponentAtIndex { .. }
                | Command::RemoveLocale { .. }
                | Command::RestoreTerrain { .. }
                | Command::TerrainRestoreGrid { .. }
                | Command::RemovePrefabDef { .. }
                | Command::RestorePrefabDef { .. }
                | Command::RestoreNodeComponents { .. }
                | Command::RemoveMaterialDef { .. }
                | Command::RestoreMaterialDef { .. }
                | Command::RestoreBehaviorExact { .. }
                | Command::RestoreFpsTemplateSnapshot { .. }
                | Command::RestoreRacingTemplateSnapshot { .. }
                | Command::RestoreAdventureTemplateSnapshot { .. }
                | Command::RestorePlatformerTemplateSnapshot { .. }
                | Command::RestoreVfxTemplateSnapshot { .. }
                | Command::RestoreAudioTemplateSnapshot { .. }
                | Command::RestoreCutsceneTemplateSnapshot { .. }
                | Command::RestoreCoopTemplateSnapshot { .. }
                | Command::RestoreCoopConvertSnapshot { .. }
                | Command::RestoreProcGenSnapshot { .. }
                | Command::RestoreTranslationsSnapshot { .. }
        )
    }

    pub fn is_confirmation_worthy(&self, project: &Project) -> bool {
        match self {
            Command::DeleteNodes { scene_id, node_ids } => {
                if node_ids.len() >= 3 {
                    return true;
                }
                let scenes: Vec<&Scene> = match scene_id {
                    Some(id) => project.scenes.iter().filter(|s| &s.id == id).collect(),
                    None => project.scenes.iter().collect(),
                };
                let mut subtree = 0usize;
                for scene in scenes {
                    for node in &scene.nodes {
                        if node_ids.contains(&node.id) {
                            if matches!(
                                node.kind,
                                NodeKind::Character
                                    | NodeKind::Spawn
                                    | NodeKind::Checkpoint
                                    | NodeKind::Camera
                            ) {
                                return true;
                            }
                            subtree += count_subtree(scene, &node.id);
                        }
                    }
                }
                subtree >= 3
            }
            Command::GenerateProc { .. } | Command::DeleteProcBatch { .. } => true,
            Command::SetPlugins { .. } => true,
            Command::SetGraphConfig { .. } => true,
            Command::SetCodeConfig { .. } => true,
            Command::SetMaterialGraphConfig { .. } => true,
            Command::SetEnvironmentConfig { .. } => true,
            Command::SetPhysicsFunConfig { .. } => true,
            Command::SetProfileSaveConfig { .. } => true,
            Command::SetAccessibilityConfig { .. } => true,
            Command::SetBotConfig { .. } => true,
            Command::ReplaceScene { .. }
            | Command::BulkRematerial { .. }
            | Command::DeleteTerrain { .. }
            | Command::TerrainGenerate { .. }
            | Command::TerrainAutoPaint { .. }
            | Command::TerrainSetResolution { .. } => true,
            Command::DeletePrefab { .. } | Command::UpdatePrefab { .. } => true,
            Command::ScatterPlace { count, .. } => *count >= 12,
            Command::ArrayDuplicate {
                node_ids, copies, ..
            } => (*copies as usize) * node_ids.len() > 20,
            Command::DuplicateAlongPath {
                node_ids, points, ..
            } => points.len() * node_ids.len() > 20,
            Command::MirrorDuplicate { node_ids, .. } => node_ids.len() > 20,
            Command::UpdateMaterialDef { .. } | Command::DeleteMaterialDef { .. } => true,
            Command::ApplyMaterialPreset { node_ids, .. } => node_ids.len() > 20,
            Command::CopyMaterial { to_node_ids, .. } => to_node_ids.len() > 20,
            Command::RemoveCard { .. } | Command::RemoveCardFromStack { .. } => true,
            Command::RemoveVariable { .. } => true,
            Command::RemoveEnemyAgent { .. } => true,
            Command::DeleteCharacter { .. } => true,
            Command::RemoveBehaviorCard { behavior_id } => project
                .behaviors
                .iter()
                .any(|b| &b.id == behavior_id && !b.cards.is_empty()),
            _ => false,
        }
    }

    pub fn confirmation_text(&self) -> Option<(String, String)> {
        match self {
            Command::DeleteNodes { node_ids, .. } => Some((
                format!(
                    "قراره {} تا جسم (با زیرمجموعه‌هاشون) حذف بشن. مطمئنی؟",
                    fa_number(node_ids.len())
                ),
                format!(
                    "This will delete {} entities (with their children). Are you sure?",
                    node_ids.len()
                ),
            )),
            Command::ReplaceScene { .. } => Some((
                "قراره کل صحنه با نسخهٔ تازه جایگزین بشه. مطمئنی؟".into(),
                "This will replace the whole scene with a new version. Are you sure?".into(),
            )),
            Command::BulkRematerial { node_ids, .. } => Some((
                format!(
                    "قراره متریال {} تا جسم با هم عوض بشه. مطمئنی؟",
                    fa_number(node_ids.len())
                ),
                format!(
                    "This will change the material of {} entities at once. Are you sure?",
                    node_ids.len()
                ),
            )),
            Command::DeleteTerrain { .. } => Some((
                "قراره کل زمین صحنه (ارتفاع‌ها، رنگ‌ها و سوراخ‌ها) حذف بشه. مطمئنی؟".into(),
                "This will remove the whole scene terrain (heights, paint and holes). Are you sure?"
                    .into(),
            )),
            Command::TerrainGenerate { preset, seed, .. } => Some((
                format!(
                    "قراره ارتفاع‌های زمین با حالت «{}» و دانهٔ {} از نو ساخته بشه و کار قبلی روی ارتفاع‌ها پاک بشه. مطمئنی؟",
                    terrain_preset_fa(preset),
                    seed
                ),
                format!(
                    "This will rebuild the terrain heights with the \"{}\" generator and seed {} and replace earlier height edits. Are you sure?",
                    preset, seed
                ),
            )),
            Command::TerrainAutoPaint { .. } => Some((
                "قراره رنگ‌آمیزی زمین از روی شیب و ارتفاع از نو انجام بشه و رنگ‌های دستی قبلی پاک بشن. مطمئنی؟".into(),
                "This will repaint the terrain from slope and height rules and replace earlier manual paint. Are you sure?".into(),
            )),
            Command::RemoveCardFromStack {
                behavior_id,
                card_id,
            } => Some((
                format!(
                    "قراره کارت «{card_id}» از پشتهٔ «{behavior_id}» حذف بشه. مطمئنی؟"
                ),
                format!(
                    "This removes card \"{card_id}\" from stack \"{behavior_id}\". Are you sure?"
                ),
            )),
            Command::RemoveBehaviorCard { behavior_id } => Some((
                format!("قراره پشتهٔ کارت «{behavior_id}» (و همهٔ کارت‌هاش) حذف بشه. مطمئنی؟"),
                format!("This deletes card stack \"{behavior_id}\" and all its cards. Are you sure?"),
            )),
            Command::DeletePrefab { prefab_id } => Some((
                format!("قراره پیش‌ساز «{prefab_id}» حذف بشه. مطمئنی؟"),
                format!("This will delete the prefab \"{prefab_id}\". Are you sure?"),
            )),
            Command::UpdatePrefab { prefab } => Some((
                format!(
                    "قراره پیش‌ساز «{}» عوض بشه و همهٔ نمونه‌هاش به‌روز بشن (بازنویسی‌ها می‌مونن). مطمئنی؟",
                    prefab.name_fa
                ),
                format!(
                    "This will edit the prefab \"{}\" and update every instance (overrides stay). Are you sure?",
                    prefab.name_en
                ),
            )),
            Command::UpdateMaterialDef { material } => Some((
                format!(
                    "قراره متریال مشترک «{}» عوض بشه و نمونه‌های وابسته به‌روز بشن (بازنویسی‌ها می‌مونن). مطمئنی؟",
                    material.name_fa
                ),
                format!(
                    "This will edit the shared material \"{}\" and update linked instances (overrides stay). Are you sure?",
                    material.name_en
                ),
            )),
            Command::DeleteMaterialDef { material_id } => Some((
                format!("قراره متریال کتابخانه «{material_id}» حذف بشه. مطمئنی؟"),
                format!("This will delete library material \"{material_id}\". Are you sure?"),
            )),
            Command::ScatterPlace { count, .. } => Some((
                format!("قراره {} نمونه با پراکندگی روی صحنه چیده بشه. مطمئنی؟", count),
                format!("This will scatter {} prefab instances across the scene. Are you sure?", count),
            )),
            Command::TerrainSetResolution { resolution, .. } => Some((
                format!(
                    "قراره رزولوشن زمین به {} تغییر کنه و ارتفاع‌ها و رنگ‌ها دوباره نمونه‌برداری بشن. مطمئنی؟",
                    resolution
                ),
                format!(
                    "This will change terrain resolution to {} and resample heights and paint. Are you sure?",
                    resolution
                ),
            )),
                        Command::SetPreset { preset } => Some((
                format!(
                    "قراره کیفیت گرافیک کل بازی به حالت «{}» عوض بشه و تنظیمات پیشرفته هم با همون حالت هماهنگ بشن. مطمئنی؟",
                    crate::diff::preset_name_fa(*preset)
                ),
                format!(
                    "This changes the graphics preset for the whole game to \"{}\" and aligns the advanced knobs with it. Are you sure?",
                    crate::diff::preset_name_en(*preset)
                ),
            )),
            Command::SetPresetKeepAdvanced { preset } => Some((
                format!(
                    "قراره کیفیت گرافیک کل بازی به حالت «{}» عوض بشه و تنظیمات پیشرفتهٔ خودت دست‌نخورده بمونه. مطمئنی؟",
                    crate::diff::preset_name_fa(*preset)
                ),
                format!(
                    "This changes the graphics preset to \"{}\" for the whole game while keeping your custom advanced knobs. Are you sure?",
                    crate::diff::preset_name_en(*preset)
                ),
            )),
            Command::SetAdvancedGraphics { .. } | Command::ResetAdvancedGraphics {} => Some((
                "قراره تنظیمات پیشرفتهٔ گرافیک کل پروژه عوض بشه. مطمئنی؟".into(),
                "This changes the advanced graphics settings for the whole project. Are you sure?".into(),
            )),
                        Command::AddBehaviorCard { behavior } | Command::SetBehaviorCard { behavior } if !behavior.cards.is_empty() => Some((
                format!("قراره دفتر کارت‌های «{}» از کارت‌های رفتاری عوض بشه. مطمئنی؟", behavior.sentence_fa),
                format!("This changes the behavior card stack \"{}\". Are you sure?", behavior.sentence_en),
            )),
                        Command::InsertCardRecipe { recipe_id, target_node_id, .. } => Some((
                format!("قراره دستور کارت «{recipe_id}» روی جسم {target_node_id} اضافه بشه. مطمئنی؟"),
                format!("This adds the card recipe \"{recipe_id}\" to entity {target_node_id}. Are you sure?"),
            )),
            Command::AddCard { behavior_id, card, .. } => Some((
                format!("قراره کارت «{}» به دفتر {behavior_id} اضافه بشه. مطمئنی؟", card.card_type),
                format!("This adds card \"{}\" to stack {behavior_id}. Are you sure?", card.card_type),
            )),
            Command::RemoveCard { behavior_id, card_id } => Some((
                format!("قراره کارت {card_id} از دفتر {behavior_id} حذف بشه. مطمئنی؟"),
                format!("This removes card {card_id} from stack {behavior_id}. Are you sure?"),
            )),
            Command::UpdateCard { behavior_id, card } => Some((
                format!("قراره کارت {behavior_id} عوض بشه. مطمئنی؟"),
                format!("This changes card {} in stack {behavior_id}. Are you sure?", card.id),
            )),
            Command::ReorderCards { behavior_id, .. } => Some((
                format!("قراره ترتیب کارت‌های دفتر {behavior_id} عوض بشه. مطمئنی؟"),
                format!("This reorders cards in stack {behavior_id}. Are you sure?"),
            )),
            Command::SetCardEnabled { behavior_id, card_id, .. } => Some((
                format!("قراره فعال/غیرفعال بودن کارت {card_id} در دفتر {behavior_id} عوض بشه. مطمئنی؟"),
                format!("This toggles card {card_id} in stack {behavior_id}. Are you sure?"),
            )),
            Command::SetCardBreakpoint { behavior_id, card_id, .. } => Some((
                format!("قراره نقطهٔ توقف کارت {card_id} در دفتر {behavior_id} عوض بشه. مطمئنی؟"),
                format!("This toggles the breakpoint on card {card_id} in stack {behavior_id}. Are you sure?"),
            )),
            Command::SetBehaviorRuntime { behavior_id, .. } => Some((
                format!("قراره تنظیمات اجرای دفتر {behavior_id} عوض بشه. مطمئنی؟"),
                format!("This changes runtime settings of stack {behavior_id}. Are you sure?"),
            )),
            Command::InsertSentence { template_id, seed, .. } => Some((
                format!("قراره یک جملهٔ تازه از قالب «{template_id}» (دانهٔ {seed}) به بازی اضافه بشه. مطمئنی؟"),
                format!("This adds a new sentence from template \"{template_id}\" (seed {seed}) to the game. Are you sure?"),
            )),
            Command::SetSentence { behavior_id, template_id, .. } => Some((
                format!("قراره جمله و کارت‌های رفتار {behavior_id} با قالب «{template_id}» عوض بشن. مطمئنی؟"),
                format!("This rewrites behavior {behavior_id} from sentence template \"{template_id}\". Are you sure?"),
            )),
            Command::AddVariable { variable } => Some((
                format!("قراره متغیر «{}» به بازی اضافه بشه. مطمئنی؟", variable.name),
                format!("This adds variable \"{}\" to the game. Are you sure?", variable.name),
            )),
            Command::UpdateVariable { variable } => Some((
                format!("قراره متغیر «{}» عوض بشه. مطمئنی؟", variable.name),
                format!("This changes variable \"{}\". Are you sure?", variable.name),
            )),
            Command::RemoveVariable { variable_id } => Some((
                format!("قراره متغیر «{variable_id}» حذف بشه. مطمئنی؟"),
                format!("This deletes variable \"{variable_id}\". Are you sure?"),
            )),
            Command::SetHudConfig { .. } => Some((
                "قراره چیدمان HUD بازی عوض بشه. مطمئنی؟".into(),
                "This changes the game HUD layout. Are you sure?".into(),
            )),
            Command::SetMenus { .. } => Some((
                "قراره منوهای بازی (اصلی، مکث، برد و باخت) عوض بشن. مطمئنی؟".into(),
                "This changes the game menus (main, pause, win/lose). Are you sure?".into(),
            )),
            Command::SetSaveConfig { .. } => Some((
                "قراره تنظیمات ذخیره و بارگذاری بازی عوض بشه. مطمئنی؟".into(),
                "This changes the save/load configuration. Are you sure?".into(),
            )),
            Command::AddEnemyAgent { enemy } => Some((
                format!("قراره دشمن «{}» ({}) به صحنه اضافه بشه. مطمئنی؟", enemy.id, enemy.archetype),
                format!("This adds enemy \"{}\" ({}) to the scene. Are you sure?", enemy.id, enemy.archetype),
            )),
            Command::UpdateEnemyAgent { enemy } => Some((
                format!("قراره تنظیمات دشمن «{}» عوض بشه. مطمئنی؟", enemy.id),
                format!("This changes enemy \"{}\" settings. Are you sure?", enemy.id),
            )),
            Command::RemoveEnemyAgent { enemy_id } => Some((
                format!("قراره دشمن «{enemy_id}» از صحنه حذف بشه. مطمئنی؟"),
                format!("This removes enemy \"{enemy_id}\" from the scene. Are you sure?"),
            )),
            Command::SetNavConfig { .. } => Some((
                "قراره تنظیمات نقشهٔ مسیر و ناوبری عوض بشه. مطمئنی؟".into(),
                "This changes the navigation mesh settings. Are you sure?".into(),
            )),
            Command::RebakeNav { .. } => Some((
                "قراره نقشهٔ مسیر از روی هندسهٔ صحنه دوباره پخته بشه. مطمئنی؟".into(),
                "This rebakes the navigation mesh from the level geometry. Are you sure?".into(),
            )),
            Command::SetAiDifficulty { .. } => Some((
                "قراره سختی کلی هوش مصنوعی (زمان واکنش، دقت و آسیب) عوض بشه. مطمئنی؟".into(),
                "This changes global enemy difficulty (reaction time, accuracy and damage). Are you sure?".into(),
            )),
            Command::SetCombatConfig { .. } => Some((
                "قراره تنظیمات رزم (جان، زره، سلاح‌ها، بازخورد ضربه و برداشتنی‌ها) عوض بشه. مطمئنی؟".into(),
                "This changes combat settings (health, armor, weapons, hit feedback and pickups). Are you sure?".into(),
            )),
            Command::SetAnimConfig { .. } => Some((
                "قراره گراف‌های انیمیشن، کلیپ‌ها و پروفایل‌های ری‌تارگت عوض بشن. مطمئنی؟".into(),
                "This changes animation graphs, clips and retarget profiles. Are you sure?".into(),
            )),
            Command::SetCharacterConfig { .. } => Some((
                "قراره تنظیمات شخصیت‌ها، پروفایل‌های اسکلت و لباس‌ها عوض بشه. مطمئنی؟".into(),
                "This changes character definitions, rig profiles and outfits. Are you sure?".into(),
            )),
            Command::CreateCharacter { character, .. } => Some((
                format!("قراره شخصیت «{}» به صحنه اضافه بشه. مطمئنی؟", character.name_fa),
                format!("This adds character \"{}\" to the scene. Are you sure?", character.name_en),
            )),
            Command::UpdateCharacter { character } => Some((
                format!("قراره شخصیت «{}» (تناسب، رنگ، لباس یا چهره) عوض بشه. مطمئنی؟", character.name_fa),
                format!("This changes character \"{}\" (proportions, colours, outfit or expression). Are you sure?", character.name_en),
            )),
            Command::DeleteCharacter { character_id } => Some((
                format!("قراره شخصیت «{character_id}» و لباس‌های صحنه‌اش حذف بشن. مطمئنی؟"),
                format!("This deletes character \"{character_id}\" and its scene outfit. Are you sure?"),
            )),
            Command::SetFpsConfig { .. } => Some((
                "قراره تنظیمات کنترل، ویومدل، نشانه‌گذاری و موج‌های قالب FPS عوض بشن. مطمئنی؟".into(),
                "This changes the FPS template controller, viewmodel, crosshair and wave settings. Are you sure?".into(),
            )),
            Command::ApplyFpsTemplate { variant } => Some((
                format!("قراره صحنه با قالب اول‌شخص «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the FPS template \"{variant}\" (one transaction, undoable). Are you sure?"),
            )),
            Command::UpdateFpsTemplate {} => Some((
                "قراره نسخهٔ قالب FPS به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the FPS template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetRacingConfig { .. } => Some((
                "قراره تنظیمات خودرو، پیست، رقبا، دوربین و کنترل لمسی مسابقه عوض بشن. مطمئنی؟".into(),
                "This changes race vehicle handling, track, AI racers, camera and touch settings. Are you sure?".into(),
            )),
            Command::ApplyRacingTemplate { variant, .. } => Some((
                format!("قراره صحنه با قالب مسابقه «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the racing template \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::UpdateRacingTemplate {} => Some((
                "قراره نسخهٔ قالب مسابقه به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the racing template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetAdventureConfig { .. } => Some((
                "قراره گفت‌وگوها، مأموریت‌ها، آیتم‌ها، کیف یا تنظیمات ماجراجویی عوض بشن. مطمئنی؟".into(),
                "This changes adventure dialogues, quests, items, inventory or accessibility settings. Are you sure?".into(),
            )),
            Command::ApplyAdventureTemplate { variant, .. } => Some((
                format!("قراره صحنه با قالب ماجراجویی «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the adventure template \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::UpdateAdventureTemplate {} => Some((
                "قراره نسخهٔ قالب ماجراجویی به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the adventure template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetPlatformerConfig { .. } => Some((
                "قراره حرکت، دوربین، سکوها، خطرها، مرحله‌ها یا جریان بازی پلتفرمر عوض بشن. مطمئنی؟".into(),
                "This changes platformer movement, camera, platforms, hazards, levels or flow. Are you sure?".into(),
            )),
            Command::ApplyPlatformerTemplate { variant, .. } => Some((
                format!("قراره صحنه با قالب پلتفرمر «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the platformer template \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::UpdatePlatformerTemplate {} => Some((
                "قراره نسخهٔ قالب پلتفرمر به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the platformer template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetVfxConfig { .. } => Some((
                "قراره امیترها، کمان‌ها، دنباله‌ها، دکال‌ها، آب‌وهوا یا دسترس‌پذیری VFX عوض بشن. مطمئنی؟".into(),
                "This changes VFX emitters, curves, trails, decals, weather or accessibility. Are you sure?".into(),
            )),
            Command::ApplyVfxTemplate { variant, .. } => Some((
                format!("قراره صحنه با تختهٔ VFX «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the VFX board \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::UpdateVfxTemplate {} => Some((
                "قراره نسخهٔ قالب VFX به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the VFX template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetAudioConfig { .. } => Some((
                "قراره میکسر، کلیپ‌ها، امیترهای فضایی، موسیقی واکنشی، قدم‌صداها یا دسترس‌پذیری صدا عوض بشن. مطمئنی؟".into(),
                "This changes the mixer, clips, spatial emitters, adaptive music, footsteps or audio accessibility. Are you sure?".into(),
            )),
            Command::ApplyAudioTemplate { variant, .. } => Some((
                format!("قراره صحنه با میدان صدای «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the audio showcase \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::UpdateAudioTemplate {} => Some((
                "قراره نسخهٔ قالب صدا به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the audio template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetCutsceneConfig { .. } => Some((
                "قراره تایم‌لاین، نماهای دوربین، ترک‌ها، زیرنویس‌ها یا دسترس‌پذیری صحنهٔ سینمایی عوض بشن. مطمئنی؟".into(),
                "This changes the cutscene timeline, camera shots, tracks, subtitles or accessibility. Are you sure?".into(),
            )),
            Command::ApplyCutsceneTemplate { variant, .. } => Some((
                format!("قراره صحنه با صحنهٔ سینمایی «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the cutscene \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::BuildCutsceneFromDescription { .. } => Some((
                "قراره از روی توضیح تو یک صحنهٔ سینمایی با فهرست نماها ساخته بشه. مطمئنی؟".into(),
                "This builds a cutscene shot list from your description. Are you sure?".into(),
            )),
            Command::UpdateCutsceneTemplate {} => Some((
                "قراره نسخهٔ قالب صحنهٔ سینمایی به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the cutscene template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::GenerateProc { generator, seed, params, .. } => Some((
                format!("قراره یک دستهٔ «{generator}» با دانهٔ {seed} و اندازهٔ {:.0} متر ساخته بشه؛ ممکنه دسته‌های قفل‌نشدهٔ قبلی همین نوع جایگزین بشن. مطمئنی؟", params.size),
                format!("This generates a \"{generator}\" batch with seed {seed} and size {:.0} m; earlier unlocked batches of this type may be replaced. Are you sure?", params.size),
            )),
            Command::DeleteProcBatch { batch_id } => Some((
                format!("قراره دستهٔ ساخت «{batch_id}» و جسم‌هاش حذف بشن. مطمئنی؟"),
                format!("This deletes procedural batch \"{batch_id}\" and its entities. Are you sure?"),
            )),
            Command::SetCoopConfig { .. } => Some((
                "قراره جای بازیکن‌ها، دستگاه‌ها، دوربین دونفره، HUD یا قوانین بازی عوض بشن. مطمئنی؟".into(),
                "This changes co-op player slots, devices, camera, HUD or game rules. Are you sure?".into(),
            )),
            Command::ApplyCoopTemplate { variant, .. } => Some((
                format!("قراره صحنه با قالب دونفرهٔ «{variant}» جایگزین بشه (یک تراکنش با Undo). مطمئنی؟"),
                format!("This replaces the scene with the co-op template \"{variant}\" (one undoable transaction). Are you sure?"),
            )),
            Command::ConvertSceneToCoop { .. } => Some((
                "قراره صحنهٔ فعلی به دونفرهٔ محلی تبدیل بشه و بازیکن دوم اضافه بشه. مطمئنی؟".into(),
                "This converts the current scene to local co-op and adds a second player. Are you sure?".into(),
            )),
            Command::UpdateCoopTemplate {} => Some((
                "قراره نسخهٔ قالب دونفره به‌روز بشه بدون اینکه ویرایش‌های تو عوض بشن. مطمئنی؟".into(),
                "This updates the co-op template version without overwriting your edits. Are you sure?".into(),
            )),
            Command::SetAgentConfig { .. } => Some((
                "قراره همهٔ برنامه‌ها و چک‌لیست‌های دستیار یک‌جا عوض بشن. مطمئنی؟".into(),
                "This replaces all assistant plans and checklist state at once. Are you sure?".into(),
            )),
            Command::SetPlugins { .. } => Some((
                "قراره فهرست افزونه‌ها و اجازه‌هاشون عوض بشه؛ افزونه‌ها فقط از راه Command Bus به صحنه دست می‌زنن. مطمئنی؟".into(),
                "This changes installed plugins and their permissions; plugins act on the scene only through the Command Bus. Are you sure?".into(),
            )),
            Command::SetGraphConfig { .. } => Some((
                "قراره گراف رفتارهای بصری عوض بشه؛ گراف نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes the visual behaviour graph; invalid graphs cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::SetCodeConfig { .. } => Some((
                "قراره کد امن پروژه عوض بشه؛ کد فقط با API اعلام‌شده کار می‌کنه و نسخهٔ قبلی برای برگشت نگه داشته می‌شه. مطمئنی؟".into(),
                "This changes the project's safe code; code can only use the declared API and the previous version is kept for undo. Are you sure?".into(),
            )),
            Command::SetMaterialGraphConfig { .. } => Some((
                "قراره گراف متریال و شیدرها عوض بشن؛ متریال نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes material/shader graphs; invalid materials cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::SetEnvironmentConfig { .. } => Some((
                "قراره آب، برنامهٔ آب‌وهوا یا شبانه‌روز عوض بشه؛ مقدار نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes water, the weather schedule or day-night; invalid values cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::SetPhysicsFunConfig { .. } => Some((
                "قراره اجسام شکستنی، مفصل‌ها یا راگدال‌ها عوض بشن؛ مقدار نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes destructibles, joints or ragdolls; invalid values cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::SetProfileSaveConfig { .. } => Some((
                "قراره پروفایل‌ها، جایگاه‌های ذخیره یا دستاوردها عوض بشن؛ مقدار نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes profiles, save slots or achievements; invalid values cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::SetAccessibilityConfig { .. } => Some((
                "قراره تنظیمات دسترس‌پذیری (زیرنویس، کلیدها، فیلتر رنگ یا سقف نور) عوض بشن؛ مقدار نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes accessibility options (subtitles, remaps, colour filter or flash guard); invalid values cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::SetBotConfig { .. } => Some((
                "قراره تنظیمات ربات‌های تست بازی عوض بشن؛ مقدار نامعتبر ذخیره نمی‌شه و هر تغییر Diff و Undo داره. مطمئنی؟".into(),
                "This changes the playtest bot suite settings; invalid values cannot be saved and every change has Diff and Undo. Are you sure?".into(),
            )),
            Command::UpdateAgentPlan { .. } => Some((
                "قراره مراحل برنامهٔ دستیار ویرایش بشن و قبل از اجرا دوباره تأیید لازم دارن. مطمئنی؟".into(),
                "This edits the assistant plan steps and requires approval again before running. Are you sure?".into(),
            )),
_ => None,
        }
    }
}

pub fn count_subtree(scene: &Scene, root_id: &str) -> usize {
    let mut count = 0usize;
    let mut stack = vec![root_id.to_string()];
    while let Some(id) = stack.pop() {
        count += 1;
        for node in &scene.nodes {
            if node.parent_id.as_deref() == Some(id.as_str()) {
                stack.push(node.id.clone());
            }
        }
    }
    count
}

pub fn terrain_preset_fa(preset: &str) -> &'static str {
    match preset {
        "hills" => "تپه‌ها",
        "canyon" => "دره",
        "island" => "جزیره",
        _ => "زمین",
    }
}

pub fn fa_number(n: impl ToString) -> String {
    n.to_string()
        .chars()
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
            c => c,
        })
        .collect()
}

pub fn component_type_name(component: &Component) -> &'static str {
    match component {
        Component::Mesh { .. } => "mesh",
        Component::Material { .. } => "material",
        Component::Light { .. } => "light",
        Component::Camera { .. } => "camera",
        Component::Collider { .. } => "collider",
        Component::RigidBody { .. } => "rigidBody",
        Component::Character { .. } => "character",
        Component::Behavior { .. } => "behavior",
        Component::Audio { .. } => "audio",
        Component::Particle { .. } => "particle",
        Component::PrefabInstance { .. } => "prefabInstance",
        Component::MaterialExt { .. } => "materialExt",
        Component::LightExt { .. } => "lightExt",
    }
}

pub fn component_label_fa(component_type: &str) -> &'static str {
    match component_type {
        "mesh" => "شکل سه‌بعدی",
        "material" => "متریال",
        "light" => "نور",
        "camera" => "دوربین",
        "collider" => "برخورد",
        "rigidBody" => "جسم فیزیکی",
        "character" => "کنترل بازیکن",
        "behavior" => "رفتار",
        "audio" => "صدا",
        "particle" => "ذره‌ها",
        "prefabInstance" => "نمونهٔ پیش‌ساز",
        "materialExt" => "جزئیات متریال",
        "lightExt" => "جزئیات نور",
        _ => "قطعه",
    }
}

pub fn component_label_en(component_type: &str) -> &'static str {
    match component_type {
        "mesh" => "Mesh shape",
        "material" => "Material",
        "light" => "Light",
        "camera" => "Camera",
        "collider" => "Collider",
        "rigidBody" => "Rigid body",
        "character" => "Player controller",
        "behavior" => "Behavior",
        "audio" => "Audio",
        "particle" => "Particles",
        "prefabInstance" => "Prefab instance",
        "materialExt" => "Material details",
        "lightExt" => "Light details",
        _ => "Component",
    }
}
