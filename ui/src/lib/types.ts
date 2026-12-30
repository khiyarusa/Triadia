export type Vec3 = [number, number, number];

export interface Transform {
  position: Vec3;
  rotationEulerDeg: Vec3;
  scale: Vec3;
}

export interface Node {
  id: string;
  parentId: string | null;
  name: string;
  transform: Transform;
  kind: string;
  components: Component[];
  visible: boolean;
  locked: boolean;
  tags: string[];
}

export interface Component {
  type: string;
  [key: string]: unknown;
}

export interface PrefabOverride {
  nodeId: string;
  field: string;
  value: unknown;
}

export interface MaterialVariant {
  id: string;
  nameFa: string;
  nameEn: string;
  overrides: Record<string, unknown>;
}

export interface MaterialDef {
  id: string;
  nameFa: string;
  nameEn: string;
  params: Record<string, unknown>;
  variants: MaterialVariant[];
}

export interface PrefabDef {
  id: string;
  nameFa: string;
  nameEn: string;
  nodes: Node[];
}

export interface MeshShapeLike {
  kind: string;
  size?: [number, number, number];
  radius?: number;
  height?: number;
  [key: string]: unknown;
}

export interface Environment {
  skyPreset: string;
  ambientColor: Vec3;
  ambientEnergy: number;
  skyTopColor: Vec3;
  skyBottomColor: Vec3;
  groundColor: Vec3;
  fogEnabled: boolean;
  fogColor: Vec3;
  fogDensity: number;
  sunColor: Vec3;
  sunEnergy: number;
  sunDirectionDeg: Vec3;
  [key: string]: unknown;
}

export interface SpawnPoint {
  id: string;
  nodeId: string;
  name: string;
}

export interface TerrainLayer {
  id: string;
  nameFa: string;
  nameEn: string;
  textureAssetId: string | null;
  color: Vec3;
  tiling: number;
  normalDetail: number;
  roughness: number;
  scatterKind: string;
}

export interface TerrainScatter {
  enabled: boolean;
  grassDensity: number;
  rockDensity: number;
  seed: number;
}

export interface TerrainGridRef {
  encoding: string;
  width: number;
  height: number;
  channels: number;
  data: string;
  hash: string;
}

export interface TerrainIR {
  resolution: number;
  size: [number, number];
  heightScale: number;
  heightmap: TerrainGridRef;
  splat: TerrainGridRef;
  holes: TerrainGridRef;
  layers: TerrainLayer[];
  seed: number;
  scatter: TerrainScatter;
}

export interface Scene {
  id: string;
  nameFa: string;
  nameEn: string;
  rootNodeIds: string[];
  nodes: Node[];
  environment: Environment;
  spawnPoints: SpawnPoint[];
  terrain?: TerrainIR | null;
}

export interface CardDef {
  id: string;
  cardType: string;
  params: Record<string, unknown>;
  enabled: boolean;
  breakpoint: boolean;
}

export interface BehaviorDef {
  id: string;
  targetNodeId: string;
  cardKind: string;
  params: Record<string, unknown>;
  sentenceFa: string;
  sentenceEn: string;
  cards?: CardDef[];
  enabled?: boolean;
  once?: boolean;
  cooldownSecs?: number;
  priority?: number;
}

export interface AssetRef {
  id: string;
  hash: string;
  kind: string;
  path: string;
  sourceUrl: string;
  licence: string;
  licenceUrl?: string;
  author?: string;
  retrievedAt?: string;
  originalName?: string;
  optimizedVariants?: string[];
}

export interface Settings {
  preset: 'weak' | 'balanced' | 'ultra';
  advanced: Record<string, unknown>;
  input: Record<string, string[]>;
  audio: Record<string, number>;
  export: Record<string, unknown>;
}

export interface VariableDef {
  id: string;
  name: string;
  kind: 'number' | 'bool' | 'text';
  default: unknown;
  scope: 'global' | 'entity';
  entityId?: string | null;
  saveable?: boolean;
  watched?: boolean;
}

export interface HudWidget {
  id: string;
  kind: string;
  variable: string;
  labelFa: string;
  labelEn: string;
  anchor: string;
  x: number;
  y: number;
  width: number;
  height: number;
  color: string;
  max: number;
  icon: string;
  visible?: boolean;
}

export interface MenuButtonDef {
  id: string;
  labelFa: string;
  labelEn: string;
  action: string;
  args?: Record<string, unknown>;
}

export interface MenuScreenDef {
  id: string;
  kind: string;
  titleFa: string;
  titleEn: string;
  buttons: MenuButtonDef[];
}

export interface MenusConfig {
  screens: MenuScreenDef[];
  showMainOnStart: boolean;
  resumeCountdownSecs: number;
  accentColor: string;
  backgroundColor: string;
}

export interface SaveConfig {
  enabled: boolean;
  autosave: boolean;
  autosaveIntervalSecs: number;
  slots: number;
  saveableEntities: string[];
  formatVersion: number;
}

export interface StateUiConfig {
  variables?: VariableDef[];
  hud?: { widgets?: HudWidget[] };
  menus?: MenusConfig;
  save?: SaveConfig;
}

export interface AdventureCondition { variable: string; op: string; value: unknown; }
export interface StoryEffect { kind: string; target: string; value: unknown; }
export interface DialogueChoice { id: string; textFa: string; textEn: string; nextLineId?: string | null; conditions: AdventureCondition[]; effects: StoryEffect[]; once?: boolean; }
export interface DialogueLine { id: string; speakerFa: string; speakerEn: string; textFa: string; textEn: string; portraitAssetId?: string | null; voiceAssetId?: string | null; voiceStub?: boolean; textSpeed?: number | null; cameraMove?: string | null; timelineCue?: string | null; conditions: AdventureCondition[]; effects: StoryEffect[]; nextLineId?: string | null; choices: DialogueChoice[]; ending: boolean; }
export interface DialogueTree { id: string; nameFa: string; nameEn: string; npcNodeId: string; startLineId: string; lines: DialogueLine[]; repeatable?: boolean; }
export interface ItemDef { id: string; nameFa: string; nameEn: string; descriptionFa: string; descriptionEn: string; icon: string; iconAssetId?: string | null; iconSourceUrl?: string; iconLicence?: string; iconLicenceUrl?: string; iconAuthor?: string; iconHash?: string; stackable: boolean; maxStack: number; weight: number; usable: boolean; equipSlot?: string | null; useEffects: StoryEffect[]; tags: string[]; }
export interface QuestObjective { id: string; kind: string; target: string; count: number; textFa: string; textEn: string; markerNodeId?: string | null; markerRadius?: number; optional?: boolean; }
export interface QuestStage { id: string; nameFa: string; nameEn: string; objectives: QuestObjective[]; nextStageId?: string | null; rewards: StoryEffect[]; }
export interface QuestDef { id: string; nameFa: string; nameEn: string; descriptionFa: string; descriptionEn: string; giverNodeId: string; startStageId: string; stages: QuestStage[]; repeatable?: boolean; journalVisible?: boolean; }
export interface NpcInteraction { id: string; npcNodeId: string; promptFa: string; promptEn: string; dialogueTreeId?: string | null; questId?: string | null; facingRange: number; facePlayer: boolean; scheduleStub: string; scheduleTimes: string[]; reputationVariable: string; }
export interface AccessibilityConfig { textSpeedCharsPerSec: number; textSpeedPreset: string; skippable: boolean; fastForward: boolean; backlogSize: number; autoAdvance: boolean; subtitleScale: number; }
export interface CutsceneHook { id: string; dialogueTreeId: string; lineId: string; cameraMove: string; holdSecs: number; }
export interface AdventureConfig {
  templateId?: string; templateVersion: number; variant?: string; playerNodeId?: string;
  dialogues: DialogueTree[]; quests: QuestDef[]; items: ItemDef[];
  inventory: { enabled: boolean; layout: string; columns: number; capacity: number; showWeight: boolean; weightLimit: number; equipSlots: string[]; rtlMirror: boolean; controllerNav: boolean; touchNav: boolean };
  npcs: NpcInteraction[]; accessibility: AccessibilityConfig; cutsceneHooks: CutsceneHook[];
}
export interface AdventureIconRecord { id: string; name: string; sourceUrl: string; author: string; licence: string; licenceUrl: string; licenceEvidence: string; hash: string; }
export interface AdventureStoryValidation { valid: boolean; dialogCount: number; questCount: number; itemCount: number; missingTranslations: string[]; issues: ValidationIssue[]; messageFa: string; messageEn: string; }

export interface MovementTuning { preset: string; walkSpeed: number; runSpeed: number; accel: number; decel: number; jumpHeight: number; gravity: number; coyoteTime: number; jumpBuffer: number; variableJump: boolean; jumpCutMultiplier: number; wallSlideSpeed: number; wallJumpHeight: number; wallJumpPush: number; dashStub: boolean; dashSpeed: number; dashDistance: number; airControl: number; maxFallSpeed: number; }
export interface PlatformerCamera { sideFollow: boolean; distance: number; height: number; lookahead: number; deadZoneX: number; deadZoneY: number; verticalCatchupSpeed: number; smoothing: number; fov: number; }
export interface PlatformDef { id: string; nodeId: string; kind: string; axis: [number, number, number]; moveDistance: number; speed: number; pauseSecs: number; path: [number, number, number][]; loopPath: boolean; fallDelay: number; respawnSecs: number; rotateSpeedDeg: number; bouncePower: number; conveyorSpeed: number; carryPlayer: boolean; }
export interface HazardDef { id: string; nodeId: string; kind: string; damage: number; respawn: boolean; knockback: number; width: number; height: number; activeSecs: number; periodSecs: number; }
export interface CollectibleDef { id: string; nodeId: string; kind: string; value: number; secret: boolean; }
export interface LevelGap { id: string; fromNodeId: string; toNodeId: string; gapX: number; riseY: number; width: number; }
export interface PlatformLevel { id: string; nameFa: string; nameEn: string; order: number; difficulty: number; seed: number; parTimeSecs: number; timeLimitSecs?: number | null; unlockAfter?: string | null; startNodeId: string; goalNodeId: string; checkpointNodeIds: string[]; gaps: LevelGap[]; platforms: PlatformDef[]; hazards: HazardDef[]; collectibles: CollectibleDef[]; segmentCount: number; dense: boolean; }
export interface PlatformerConfig { templateId?: string; templateVersion: number; variant?: string; playerNodeId?: string; movement: MovementTuning; camera: PlatformerCamera; levels: PlatformLevel[]; economy: { coinValue: number; starValue: number; secretValue: number; gradeS: number; gradeA: number; gradeB: number; gradeC: number; showCounter: boolean; currencyFa: string; currencyEn: string }; flow: { worldMapStub: boolean; levelSelect: boolean; speedrunMode: boolean; timerVisible: boolean; ghostStub: boolean; ghostReuseRacingModel: boolean; maxLives: number; respawnDelay: number; speedrunTargetSecs: number }; touchControls: boolean; }
export interface JumpArc { jumpVelocity: number; airTimeSecs: number; maxHeight: number; distanceFlat: number; walkDistance: number; }
export interface ReachabilityReport { valid: boolean; jump: JumpArc; margin: number; levels: { levelId: string; valid: boolean; checkedGaps: number; unreachableGaps: string[] }[]; messageFa: string; messageEn: string; }

export interface VfxCurve { start: number; end: number; easing: string; }
export interface VfxEmitter { id: string; nameFa: string; nameEn: string; preset: string; nodeId?: string | null; position: [number, number, number]; shape: string; shapeSize: [number, number, number]; radius: number; amount: number; lifetime: number; rate: number; velocity: [number, number, number]; spreadDeg: number; gravity: [number, number, number]; colorStart: string; colorEnd: string; sizeCurve: VfxCurve; alphaStart: number; alphaEnd: number; sizeStart: number; emissive: boolean; additive: boolean; subEmitterStub: boolean; collision: boolean; collisionCost: number; mode: string; seed: number; trailId?: string | null; decalStub: boolean; flashIntensity: number; enabled: boolean; oneShot: boolean; }
export interface VfxTrail { id: string; nameFa: string; nameEn: string; nodeId?: string | null; widthStart: number; widthEnd: number; lifetime: number; colorStart: string; colorEnd: string; ribbon: boolean; }
export interface VfxDecal { id: string; textureAssetId?: string | null; size: [number, number, number]; lifetime: number; maxCount: number; stub: boolean; }
export interface WeatherConfig { enabled: boolean; kind: string; density: number; wind: [number, number, number]; fogDensity: number; splashCollision: boolean; gameplayHooks: string[]; audioAssetId?: string | null; }
export interface VfxAccessibility { flashingEnabled: boolean; flashIntensityCap: number; reduceMotion: boolean; keepGameplayVisible: boolean; }
export interface VfxConfig { templateId?: string; templateVersion: number; variant?: string; emitters: VfxEmitter[]; trails: VfxTrail[]; decals: VfxDecal[]; weather: WeatherConfig; accessibility: VfxAccessibility; }
export interface VfxBudget { preset: string; maxParticles: number; maxEmitters: number; maxTrails: number; maxWeatherParticles: number; maxCollisionEmitters: number; maxOverdrawLayers: number; }
export interface VfxStats { preset: string; emitterCount: number; requestedParticles: number; cappedParticles: number; weatherParticles: number; trailCount: number; collisionEmitters: number; overdrawLayers: number; budget: VfxBudget; withinBudget: boolean; capsApplied: string[]; messageFa: string; messageEn: string; }

export interface BusConfig { name: string; volumeDb: number; muted: boolean; duckUnder: string; duckDb: number; duckAttackSecs: number; duckReleaseSecs: number; limiter: boolean; }
export interface AudioClip { id: string; nameFa: string; nameEn: string; kind: string; bus: string; assetId?: string | null; sourceUrl: string; licence: string; licenceUrl?: string; author?: string; hash: string; looped: boolean; loopStartSecs: number; loopEndSecs: number; gainDb: number; normalize: boolean; peakDb: number; loudnessLufs?: number | null; procedural?: { waveform: string; frequencyHz: number; durationSecs: number; harmonic: number; decay: number } | null; }
export interface AudioEmitter { id: string; nodeId?: string | null; clipId: string; bus: string; spatial: boolean; autoplay: boolean; looped: boolean; volumeDb: number; pitch: number; maxDistance: number; attenuationModel: string; attenuationFilterCutoffHz: number; dopplerStub: boolean; occlusionStub: boolean; reverbZoneId?: string | null; priority: number; subtitleFa: string; subtitleEn: string; visualIndicator: boolean; enabled: boolean; }
export interface MusicLayer { clipId: string; bus: string; volumeDb: number; loopStartSecs: number; loopEndSecs: number; fadeInSecs: number; fadeOutSecs: number; }
export interface MusicState { id: string; nameFa: string; nameEn: string; layers: MusicLayer[]; crossfadeSecs: number; enterEvents: string[]; priority: number; }
export interface MusicDirector { enabled: boolean; defaultState: string; states: MusicState[]; defaultCrossfadeSecs: number; restartOnEvent: boolean; }
export interface ReverbZone { id: string; nameFa: string; nameEn: string; nodeId?: string | null; position: [number, number, number]; size: [number, number, number]; reverbType: string; wet: number; dry: boolean; priority: number; }
export interface FootstepSurface { surface: string; tags: string[]; clipId: string; volumeDb: number; pitchVariation: number; }
export interface AudioHook { hook: string; clipId: string; volumeDb: number; subtitleImportant: boolean; visualIndicator: boolean; }
export interface AudioAccessibility { subtitlesEnabled: boolean; subtitleSize: number; visualSoundIndicators: boolean; monoCompatCheck: boolean; }
export interface ExportAudioConfig { desktopBitrateKbps: number; mobileBitrateKbps: number; webBitrateKbps: number; monoForMobile: boolean; oggQuality: number; compressOnExport: boolean; }
export interface AudioConfig { templateId?: string; templateVersion: number; variant?: string; buses: BusConfig[]; clips: AudioClip[]; emitters: AudioEmitter[]; music: MusicDirector; reverbZones: ReverbZone[]; footsteps: FootstepSurface[]; hooks: AudioHook[]; accessibility: AudioAccessibility; exportAudio: ExportAudioConfig; }
export interface AudioStats { preset: string; requestedEmitters: number; activeEmitters: number; activeSpatial: number; musicLayers: number; reverbZones: number; budget: { preset: string; maxVoices: number; maxSpatial: number; maxMusicLayers: number; maxReverbZones: number; priorityStealing: boolean }; withinBudget: boolean; prioritySchedule: string[]; messageFa: string; messageEn: string; }
export interface LoudnessReport { valid: boolean; clips: { id: string; kind: string; peakDb: number; lufs: number; targetLufs: number; clipping: boolean; tooLoud: boolean }[]; busVolumesDb: Record<string, number>; mixPeakDb: number; mixPeakVoiceDuckDb: number; clipping: boolean; monoCompatible: boolean; messageFa: string; messageEn: string; }

export interface CutsceneLookAt { kind: string; nodeId?: string | null; point: [number, number, number]; }
export interface CutsceneShot { id: string; nameFa: string; nameEn: string; preset: string; startSecs: number; endSecs: number; from: [number, number, number]; to: [number, number, number]; lookAt: CutsceneLookAt; fov: number; easing: string; blendSecs: number; collisionRadius: number; }
export interface CutsceneKeyframe { id: string; timeSecs: number; durationSecs: number; value: unknown; easing: string; }
export interface CutsceneTrack { id: string; kind: string; targetId: string; channel: string; muted: boolean; keyframes: CutsceneKeyframe[]; }
export interface CutsceneTrigger { id: string; cutsceneId: string; kind: string; refId: string; }
export interface CutsceneHandoff { fadeSecs: number; lockPlayer: boolean; hideHud: boolean; }
export interface CutsceneDef { id: string; nameFa: string; nameEn: string; skippable: boolean; looped: boolean; letterboxOverride?: boolean | null; handoffIn: CutsceneHandoff; handoffOut: CutsceneHandoff; shots: CutsceneShot[]; tracks: CutsceneTrack[]; effects: { kind: string; target: string; value: unknown }[]; triggers: CutsceneTrigger[]; }
export interface MotionSicknessConfig { enabled: boolean; fixedHorizon: boolean; reduceFovSwings: boolean; steadyEasing: boolean; maxTurnDegPerSec: number; }
export interface CutsceneAccessibility { subtitleSize: number; letterbox: boolean; letterboxRatio: number; motionSickness: MotionSicknessConfig; }
export interface CutsceneConfig { templateId?: string; templateVersion: number; variant?: string; cutscenes: CutsceneDef[]; accessibility: CutsceneAccessibility; timelineSemantics: string; }
export interface CutsceneBudget { maxCutscenes: number; maxTracksPerCutscene: number; maxKeyframesPerCutscene: number; maxShotsPerCutscene: number; maxDurationSecs: number; maxPreloadItems: number; maxActiveDialogues: number; }
export interface CutsceneStats { preset: string; cutsceneCount: number; trackCount: number; keyframeCount: number; shotCount: number; preloadCount: number; maxDurationSecs: number; budget: CutsceneBudget; withinBudget: boolean; over: string[]; }

export interface CoopInputBinding { device: string; gamepadId: number; gamepadEnabled: boolean; touchSide: string; deadzone: number; keyboardBindings: Record<string, string>; }
export interface CoopSlot { id: string; playerIndex: number; nameFa: string; nameEn: string; nodeId: string; spawnNodeId: string; input: CoopInputBinding; enabled: boolean; joinedDefault: boolean; color: string; markerShape: string; shakeEnabled: boolean; respawnDelaySecs: number; lives: number; cameraWeight: number; hudVisible: boolean; }
export interface CoopCamera { mode: string; splitOrientation: string; sharedLeashRadius: number; sharedMinDistance: number; smoothing: number; splitGap: number; zoomWithSeparation: boolean; }
export interface CoopHud { perPlayer: boolean; p1Anchor: string; p2Anchor: string; scoreMode: string; colorblindMarkers: boolean; independentShake: boolean; showPlayerNumberText: boolean; }
export interface CoopRules { revive: boolean; reviveMode: string; reviveSeconds: number; reviveHealth: number; sharedInventory: boolean; friendlyFire: boolean; scoreMode: string; downedTimeoutSecs: number; }
export interface CoopInputConfig { pressToJoin: boolean; joinAction: string; p1Device: string; p2Device: string; disconnectBehavior: string; pauseOwner: string; }
export interface CoopAudioConfig { listenerPolicy: string; perPlayerIndicators: boolean; }
export interface CoopConfig { templateId?: string; templateVersion: number; variant?: string; maxPlayers: number; mode: string; slots: CoopSlot[]; camera: CoopCamera; hud: CoopHud; rules: CoopRules; input: CoopInputConfig; audio: CoopAudioConfig; coopSaveChannel: string; onlineMultiplayer: boolean; }
export interface CoopStats { preset: string; mode: string; players: number; slots: number; splitViewports: number; hudMarkers: number; frameCostMultiplier: number; budget: { maxPlayers: number; maxSlots: number; maxSplitViewports: number; maxHudMarkers: number; maxAudioListeners: number; maxLightsPerPlayer: number; splitFrameCostMultiplier: number; preferSharedCamera: boolean }; withinBudget: boolean; over: string[]; weakGuidanceFa: string; weakGuidanceEn: string; }

export interface AgentStep { id: string; index: number; titleFa: string; titleEn: string; toolId: string; commandKinds: string[]; commands: unknown[]; status: string; risk: string; requiresConfirmation: boolean; estimatedCostTokens: number; estimatedTimeSecs: number; noteFa?: string; noteEn?: string; errorFa?: string; errorEn?: string; resultHash?: string; }
export interface AgentPlan { id: string; titleFa: string; titleEn: string; goalFa: string; goalEn: string; status: string; approved: boolean; steps: AgentStep[]; riskFlags: string[]; estimatedCostTokens: number; estimatedTimeSecs: number; createdSeq: number; }
export interface VisionCritiqueCheck { id: string; passed: boolean; labelFa: string; labelEn: string; detailFa: string; detailEn: string; }
export interface VisionIteration { index: number; source: string; viewpoint: string; screenshotHash: string; screenshotBytes: number; passed: boolean; checks: VisionCritiqueCheck[]; critiqueFa: string; critiqueEn: string; corrections: unknown[]; tokensSpent: number; }
export interface VisionRun { id: string; brief: string; goalFa: string; goalEn: string; source: string; viewpoint: string; status: string; maxIterations: number; maxSteps: number; budgetTokens: number; iterations: VisionIteration[]; totalTokens: number; stoppedReasonFa?: string; stoppedReasonEn?: string; messageFa?: string; messageEn?: string; createdSeq: number; }
export interface SceneToolDef { id: string; nameFa: string; nameEn: string; descriptionFa: string; descriptionEn: string; inputSchema: Record<string, unknown>; outputs: string[]; errorCodes: string[]; examplesFa: string[]; examplesEn: string[]; confirmation: string; commandKinds: string[]; costTokens: number; }
export interface VisionViewpoint { id: string; nameFa: string; nameEn: string; position: [number, number, number]; target: [number, number, number]; fov: number; }
export interface AgentSafetyConfig { permissions: AgentSafetyPermissions; budgets: AgentBudgets; }
export interface AgentConfig { schemaVersion: number; plans: AgentPlan[]; activePlanId: string; visionRuns?: VisionRun[]; safety?: AgentSafetyConfig; }
export interface AgentChatMessage { id: string; role: string; locale: string; text: string; textFaChunks?: string[]; textEnChunks?: string[]; textFa: string; textEn: string; planId?: string | null; kind: string; seq: number; }
export interface AgentStatus { state: string; online: boolean; hasKey: boolean; rateLimited: boolean; provider: string; networkCall: boolean; messageFa: string; messageEn: string; }

export interface Project {
  irVersion: number;
  id: string;
  nameFa: string;
  nameEn: string;
  templateOrigin: string;
  createdWith: string;
  settings: Settings;
  scenes: Scene[];
  assets: AssetRef[];
  behaviors: BehaviorDef[];
  prefabs?: PrefabDef[];
  materials?: MaterialDef[];
  strings: Record<string, Record<string, string>>;
  meta: Record<string, unknown>;
  stateUi?: StateUiConfig;
  ai?: AiConfig;
  combat?: CombatConfig;
  anim?: AnimConfig;
  characters?: CharacterConfig;
  fps?: FpsConfig;
  racing?: RacingConfig;
  adventure?: AdventureConfig;
  platformer?: PlatformerConfig;
  vfx?: VfxConfig;
  audio?: AudioConfig;
  cutscene?: CutsceneConfig;
  coop?: CoopConfig;
  agent?: AgentConfig;
  procedural?: ProcGenConfig;
  materialGraph?: { schemaVersion?: number; activeGraphId?: string; graphs?: unknown[]; assignments?: { nodeId: string; graphId: string }[] };
  environmentDynamics?: { water?: Record<string, any>; schedule?: Record<string, any> };
  physicsFun?: { destructibles?: any[]; joints?: any[]; ragdolls?: any[] };
  profileSave?: { profiles?: any[]; activeProfileId?: string; achievements?: any[]; save?: Record<string, any> };
  accessibility?: Record<string, any>;
  bot?: { runs?: any[]; ciEnabled?: boolean; timeBoxSecs?: number };
}


export interface EnemySenses {
  sightRadius: number;
  sightConeDeg: number;
  hearingRadius: number;
  memorySecs: number;
  reactionSecs: number;
}
export interface EnemyDifficulty {
  accuracy: number;
  damage: number;
  attackRange: number;
  attackCooldown: number;
  damageType?: string;
  telegraphSecs?: number;
}
export interface EnemyAgent {
  id: string;
  nodeId: string;
  archetype: string;
  enabled: boolean;
  speed: number;
  chaseSpeed: number;
  patrolPoints: [number, number, number][];
  patrolLoop: boolean;
  patrolWaitSecs: number;
  senses: EnemySenses;
  difficulty: EnemyDifficulty;
  brain?: string[];
  goalPoint?: [number, number, number] | null;
  lodDistance: number;
  separationRadius: number;
  maxHealth?: number;
  armor?: number;
}
export interface OffMeshLink {
  id: string;
  from: [number, number, number];
  to: [number, number, number];
  bidirectional: boolean;
}
export interface NavMeshConfig {
  enabled: boolean;
  agentRadius: number;
  agentHeight: number;
  cellSize: number;
  cellHeight: number;
  maxClimb: number;
  bakeOnStart: boolean;
  timeSliceSecs: number;
  offMeshLinks: OffMeshLink[];
  bakedSignature: string;
}
export interface AiDifficulty {
  reactionSecs: number;
  accuracy: number;
  damageMultiplier: number;
}
export interface AiConfig {
  nav: NavMeshConfig;
  enemies: EnemyAgent[];
  difficulty?: AiDifficulty;
}

export interface CombatHealth {
  maxHp: number;
  armor: number;
  regenPerSec: number;
  regenDelaySecs: number;
  respawnSecs: number;
  respawnFullHealth: boolean;
  invulnerabilitySecs: number;
}
export interface DamageTypeDef {
  id: string;
  nameFa: string;
  nameEn: string;
  color: string;
}
export interface ResistanceDef {
  id: string;
  targetTag: string;
  damageType: string;
  multiplier: number;
}
export interface WeaponDef {
  id: string;
  preset: string;
  nameFa: string;
  nameEn: string;
  kind: string;
  damageType: string;
  damage: number;
  critChance: number;
  critMultiplier: number;
  fireRate: number;
  range: number;
  spreadDeg: number;
  recoilPitchDeg: number;
  recoilRecoveryDeg: number;
  ammoCapacity: number;
  reserveAmmo: number;
  reloadSecs: number;
  projectileSpeed: number;
  projectileGravity: number;
  swingArcDeg: number;
  modelAssetId?: string | null;
  soundAssetId?: string | null;
}
export interface CombatFeedback {
  hitstopSecs: number;
  shakeStrength: number;
  shakeSecs: number;
  flashSecs: number;
  damageNumbers: boolean;
  shakeEnabled: boolean;
  flashEnabled: boolean;
  intensity: string;
}
export interface LootDropDef {
  id: string;
  targetTag: string;
  pickupKind: string;
  amount: number;
  weaponId: string;
  chance: number;
}
export interface DeathConfig {
  ragdollStub: boolean;
  deathAnimSecs: number;
  respawnEnabled: boolean;
  lootDrops: LootDropDef[];
}
export interface PickupDef {
  id: string;
  nodeId: string;
  kind: string;
  amount: number;
  weaponId: string;
  respawnSecs: number;
}
export interface CombatConfig {
  health: CombatHealth;
  damageTypes: DamageTypeDef[];
  resistances: ResistanceDef[];
  weapons: WeaponDef[];
  defaultWeaponId: string;
  feedback: CombatFeedback;
  death: DeathConfig;
  pickups: PickupDef[];
  friendlyFire: boolean;
}


export interface ClipEvent {
  time: number;
  eventKind: string;
  trigger: string;
}
export interface ClipDef {
  id: string;
  nameFa: string;
  nameEn: string;
  builtin: boolean;
  animationName: string;
  assetId?: string | null;
  looped: boolean;
  speed: number;
  duration: number;
  trimStart: number;
  trimEnd: number;
  rootMotion: boolean;
  rootMotionSpeed: number;
  events: ClipEvent[];
  compression: string;
}
export interface BlendClip {
  clipId: string;
  threshold: number;
  threshold2: number;
}
export interface BlendTree {
  kind: '1d' | '2d';
  parameter: string;
  parameter2: string;
  clips: BlendClip[];
}
export interface AnimState {
  id: string;
  nameFa: string;
  nameEn: string;
  clipId: string;
  speed: number;
  looped: boolean;
  blendTree?: BlendTree | null;
}
export interface AnimCondition {
  kind: string;
  variable: string;
  value: number;
  boolValue: boolean;
  trigger: string;
}
export interface AnimTransition {
  id: string;
  fromState: string;
  toState: string;
  condition: AnimCondition;
  duration: number;
  priority: number;
}
export interface AdditiveLayer {
  clipId: string;
  weight: number;
}
export interface AnimGraph {
  id: string;
  nodeId: string;
  nameFa: string;
  nameEn: string;
  retargetProfileId: string;
  initialState: string;
  states: AnimState[];
  transitions: AnimTransition[];
  rootMotion: boolean;
  footIk: boolean;
  lookAtIk: boolean;
  lookAtTarget?: string | null;
  additiveLayers: AdditiveLayer[];
}
export interface RetargetProfile {
  id: string;
  nameFa: string;
  nameEn: string;
  sourceRig: string;
  boneMap: Record<string, string>;
  scaleRatio: number;
}
export interface AnimConfig {
  clips: ClipDef[];
  retargetProfiles: RetargetProfile[];
  graphs: AnimGraph[];
  defaultRetargetProfile: string;
}

export interface CharacterColors {
  skin: string;
  primary: string;
  secondary: string;
  accent: string;
  hair: string;
  eye: string;
}
export interface CharacterProportions {
  heightM: number;
  shoulderWidthM: number;
  torsoScale: number;
  headScale: number;
  armLength: number;
  legLength: number;
  belly: number;
}
export interface CharacterCapsule {
  radius: number;
  height: number;
  cameraHeight: number;
  footOffset: number;
}
export interface CharacterMeasurements {
  heightM: number;
  triangles: number;
  bones: number;
  weightsNormalized: boolean;
  facingDeg: number;
  scaleFactor: number;
  testAnimation: boolean;
  weightedVertices: number;
}
export interface CharacterDef {
  id: string;
  nameFa: string;
  nameEn: string;
  nodeId: string;
  kind: 'procedural' | 'imported' | string;
  preset: string;
  colorway: string;
  outfitStyle: string;
  outfitPrefabId: string;
  sourceAssetId?: string | null;
  rigProfileId: string;
  proportions: CharacterProportions;
  colors: CharacterColors;
  capsule: CharacterCapsule;
  expression: string;
  measurements: CharacterMeasurements;
}
export interface CharacterRigProfile {
  id: string;
  nameFa: string;
  nameEn: string;
  sourceAssetId?: string | null;
  boneMap: Record<string, string>;
  heightM: number;
  boneCount: number;
  triangles: number;
  weightsNormalized: boolean;
  facingDeg: number;
  scaleFactor: number;
}
export interface CharacterConfig {
  characters: CharacterDef[];
  rigProfiles: CharacterRigProfile[];
}
export interface RigCheckItem {
  id: string;
  ok: boolean;
  severity: string;
  messageFa: string;
  messageEn: string;
}
export interface RigCheckReport {
  ok: boolean;
  checks: RigCheckItem[];
  fixesFa: string[];
  fixesEn: string[];
  capsule: CharacterCapsule;
  suggestedScale: number;
  suggestedFacingDeg: number;
  maxBones: number;
  maxTriangles: number;
}

export interface FpsController {
  mouseSensitivity: number;
  fov: number;
  invertY: boolean;
  headBob: boolean;
  headBobAmount: number;
  sprintMultiplier: number;
  crouchHeight: number;
  standHeight: number;
  leanStub: boolean;
  footstepHooks: boolean;
  controllerSupport: boolean;
  touchControls: boolean;
}
export interface FpsViewmodel {
  sway: number;
  adsStub: boolean;
  adsFov: number;
  muzzleFlash: boolean;
  reloadHooks: boolean;
  offset: [number, number, number];
}
export interface FpsCrosshair {
  style: string;
  size: number;
  gap: number;
  color: string;
  opacity: number;
  hitMarker: boolean;
}
export interface FpsWaves {
  mode: string;
  enabled: boolean;
  waveSize: number;
  totalWaves: number;
  spawnIntervalSecs: number;
  targetCount: number;
  targetDistance: number;
  scoreGoal: number;
}
export interface FpsTutorialCard {
  id: string;
  titleFa: string;
  titleEn: string;
  bodyFa: string;
  bodyEn: string;
  targetNodeId?: string | null;
  tag: string;
}
export interface FpsConfig {
  templateId: string;
  templateVersion: number;
  variant: string;
  playerNodeId: string;
  controller: FpsController;
  viewmodel: FpsViewmodel;
  crosshair: FpsCrosshair;
  waves: FpsWaves;
  tutorialCards: FpsTutorialCard[];
}

export interface VehicleTuning {
  preset: string;
  kind: string;
  maxSpeed: number;
  acceleration: number;
  braking: number;
  steering: number;
  grip: number;
  driftGrip: number;
  boostForce: number;
  boostEnergy: number;
  airborneControl: number;
  resetBelowY: number;
  bodyColor: string;
  accentColor: string;
  wheelColor: string;
  modelAssetId?: string | null;
  engineAudioAssetId?: string | null;
}
export interface RaceCheckpoint {
  id: string;
  sampleIndex: number;
  radius: number;
}
export interface TrackConfig {
  seed: number;
  roadWidth: number;
  bankingDeg: number;
  sampleCount: number;
  closedLoop: boolean;
  flattenTerrain: boolean;
  controlPoints: number[][];
  checkpoints: RaceCheckpoint[];
  startFinishSample: number;
  laps: number;
  countdownSecs: number;
  wrongWayDot: number;
  shortcutGuardRatio: number;
}
export interface AiRacer {
  id: string;
  nameFa: string;
  nameEn: string;
  nodeId: string;
  kind: string;
  skill: number;
  lineOffset: number;
  rubberBand: number;
  color: string;
}
export interface RaceFlow {
  laps: number;
  countdownSecs: number;
  resultsScreen: boolean;
  ghostStub: boolean;
  difficultyVariable: string;
}
export interface RaceCamera {
  mode: string;
  distance: number;
  height: number;
  fov: number;
  speedFovKick: boolean;
  kickAmount: number;
  replayStub: boolean;
}
export interface RaceTouch {
  buttons: boolean;
  tiltStub: boolean;
}
export interface RacingConfig {
  templateId: string;
  templateVersion: number;
  variant: string;
  playerNodeId: string;
  vehicle: VehicleTuning;
  track: TrackConfig;
  aiRacers: AiRacer[];
  race: RaceFlow;
  camera: RaceCamera;
  touch: RaceTouch;
}
export interface LapValidation {
  valid: boolean;
  lapsCompleted: number;
  expectedCheckpoints: number[];
  passed: number[];
  wrongWayEvents: number;
  shortcutRejected: number;
  lapTimeSecs: number;
  totalTimeSecs: number;
  messageFa: string;
  messageEn: string;
}

export interface ValidationIssue {
  severity: 'error' | 'warning';
  code: string;
  nodeId?: string | null;
  path: string;
  messageFa: string;
  messageEn: string;
}

export interface DiffEntity {
  id: string;
  name: string;
  kind: string;
}

export interface FieldChange {
  targetId: string;
  targetName: string;
  field: string;
  old: unknown;
  new: unknown;
  labelFa: string;
  labelEn: string;
}

export interface BudgetCounts {
  nodes: number;
  lights: number;
  triangles: number;
  particles: number;
}

export interface Diff {
  beforeHash: string;
  afterHash: string;
  changed: boolean;
  addedNodes: DiffEntity[];
  removedNodes: DiffEntity[];
  changedFields: FieldChange[];
  addedBehaviors: string[];
  removedBehaviors: string[];
  addedAssets: string[];
  removedAssets: string[];
  budgetDelta: Record<string, unknown>;
  warnings: ValidationIssue[];
  humanFa: string[];
  humanEn: string[];
  summaryFa: string;
  summaryEn: string;
}

export interface Confirmation {
  required: boolean;
  messageFa: string | null;
  messageEn: string | null;
}

export interface HistorySummary {
  canUndo: boolean;
  canRedo: boolean;
  undoDepth: number;
  redoDepth: number;
  undoLabelFa: string | null;
  undoLabelEn: string | null;
  redoLabelFa: string | null;
  redoLabelEn: string | null;
}

export interface AuditEntry {
  id: string;
  transactionId: string;
  timestampMs: number;
  actorKind: string;
  tool: string | null;
  labelFa: string;
  labelEn: string;
  commandKinds: string[];
  tokenCost: number | null;
  reversible: boolean;
  beforeHash: string;
  afterHash: string;
  parentTransactionId: string | null;
}

export interface ProjectLoad {
  project: Project;
  issues: ValidationIssue[];
  history: HistorySummary;
  audit: AuditEntry[];
  hash: string;
}

export interface CommitOutcome {
  diff: Diff;
  audit: AuditEntry;
  hash: string;
  canUndo: boolean;
  canRedo: boolean;
  undoDepth: number;
  redoDepth: number;
  project: Project;
}

export interface BusError {
  code: string;
  messageFa: string;
  messageEn: string;
  suggestionFa?: string;
  suggestionEn?: string;
  issues?: ValidationIssue[];
}

export interface PreviewResponse {
  diff: Diff;
  confirmation: Confirmation;
  warnings: ValidationIssue[];
  beforeHash: string;
  afterHash: string;
  costEstimateTokens?: number;
  licenceImpact?: { id: string; source: string; licence: string; hash: string }[];
}

export interface AgentSafetyPermissions { read: boolean; edit: boolean; downloadInstall: boolean; destructive: boolean; spend: boolean; }
export interface AgentBudgets { projectTokens: number; sessionTokens: number; sessionSecs: number; }
export interface AgentSafetySummary {
  permissions: AgentSafetyPermissions;
  budgets: AgentBudgets;
  tiers: string[];
  warningThresholds: number[];
  session: { sessionId: string; startedMs: number; elapsedSecs: number; killed: boolean; revokedAtMs: number };
  projectUsedTokens: number;
  sessionUsedTokens: number;
  projectPercent: number;
  sessionPercent: number;
  timePercent: number;
  warnings: { scope: string; threshold: number; percent: number; messageFa: string; messageEn: string }[];
  audit: { format: string; hashChain: string; count: number; verified: boolean; chainHead: string };
  messageFa: string;
  messageEn: string;
}
export interface AuditEntryView { id: string; transactionId: string; timestampMs: number; actorKind: string; tool?: string | null; labelFa: string; labelEn: string; commandKinds: string[]; tokenCost?: number | null; beforeHash: string; afterHash: string; entryHash?: string; prevHash?: string; licenceSummary?: string[]; source?: string; licence?: string; assetHash?: string; tier?: string; }

export interface ProjectSummary {
  id: string;
  nameFa: string;
  nameEn: string;
  locale: string;
  templateOrigin: string;
  updatedAt: number;
  nodeCount: number;
  preset: string;
}

export interface ProcParams {
  size: number;
  density: number;
  floors: number;
  width: number;
  depth: number;
  height: number;
}
export interface ProcStats {
  nodes: number;
  instanced: number;
  buildings: number;
  trees: number;
  rocks: number;
  furniture: number;
  estimatedTriangles: number;
}
export interface ProcBatch {
  id: string;
  generator: string;
  seed: number;
  params: ProcParams;
  preset: string;
  rootNodeId: string;
  nodeIds: string[];
  locked: boolean;
  warningsFa: string[];
  warningsEn: string[];
  stats: ProcStats;
  instanceGroups: { id: string; shape: string; size: number[]; color: string; transforms: unknown[] }[];
}
export interface ProcGenConfig {
  batches: ProcBatch[];
}
