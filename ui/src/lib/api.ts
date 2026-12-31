import type {
  BusError,
  CommitOutcome,
  HistorySummary,
  AuditEntry,
  LapValidation,
  PreviewResponse,
  Project,
  ProjectLoad,
  ProjectSummary,
  RigCheckReport,
  ValidationIssue
} from './types';

export class ApiError extends Error {
  status: number;
  busError: BusError | null;

  constructor(status: number, err: BusError | null, message: string) {
    super(message);
    this.status = status;
    this.busError = err;
  }
}

async function request<T>(url: string, options?: RequestInit): Promise<T> {
  const res = await fetch(url, { cache: 'no-store', ...(options ?? {}) });
  const data = await res.json().catch(() => null);
  if (!res.ok) {
    const err = (data?.error ?? null) as BusError | null;
    const msg = err?.messageEn || `request failed: ${res.status}`;
    throw new ApiError(res.status, err, msg);
  }
  return data as T;
}

function post<T>(url: string, body?: unknown): Promise<T> {
  return request<T>(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body)
  });
}

export interface Health {
  productName: string;
  version: string;
  irVersion: number;
  godotPin: string;
  layoutVersion: number;
}


export interface RegistryInclude {
  path: string;
  url: string;
  size: number;
  sha256: string;
}

export interface RegistryAsset {
  id: string;
  source: string;
  sourceName: string;
  name: string;
  kind: string;
  sourceUrl: string;
  author: string;
  licence: string;
  licenceUrl: string;
  licenceEvidence: string;
  thumbnailUrl: string;
  downloadUrl: string;
  downloadFormat: string;
  downloadSize: number;
  description: string;
  tags: string[];
  resolution: string;
  polycount: number | null;
  downloadable: boolean;
  style?: string;
  sha256?: string;
  includeFiles?: RegistryInclude[];
}

export interface RegistrySource {
  id: string;
  name: string;
  homepage: string;
  licence: string;
  licenceUrl: string;
  posture: string;
  obligationsFa?: string;
  obligationsEn?: string;
  nonCc0?: boolean;
  browseOnly?: boolean;
}

export interface RegistryPreview {
  asset: RegistryAsset;
  licenceClass: string;
  obligationsFa: string;
  obligationsEn: string;
  attribution: string;
  style: string;
  source: RegistrySource | null;
  thumbnailCached: boolean;
  offlineAvailable: boolean;
}

export interface ProvenanceRecord {
  assetId: string;
  displayName: string;
  kind: string;
  source: string;
  sourceUrl: string;
  author: string;
  licence: string;
  licenceUrl: string;
  licenceEvidence: string;
  retrievedAt: string;
  sha256: string;
  format: string;
  originalName: string;
  sizeBytes: number;
  optimizedBytes: number;
  triangles: number;
  textureWidth: number;
  textureHeight: number;
  textureColourSpace: string;
  textureFormat: string;
  textureMaps: string[];
  audioDurationSecs: number;
  audioSampleRate: number;
  rigBones: number;
  animations: { name: string; durationSecs: number; channels: number }[];
  morphTargets: number;
  thumbnail: string;
  optimizedVariants: string[];
  componentFiles: string[];
  warningsFa: string[];
  warningsEn: string[];
  attribution: string;
  verification: string;
}

export interface AssetBudgetIssue {
  code: string;
  assetId: string;
  messageFa: string;
  messageEn: string;
}

export interface AssetDetails {
  assets: Project['assets'];
  records: ProvenanceRecord[];
  issues: AssetBudgetIssue[];
  limits: {
    preset: string;
    maxSceneTriangles: number;
    maxAssetTriangles: number;
    maxTextureSize: number;
    maxAssetBytes: number;
  };
  preset: string;
}

export interface AssetInstallResponse {
  outcome: CommitOutcome;
  issues: ValidationIssue[];
  history: HistorySummary;
  hash: string;
  asset: Project['assets'][number];
  record: ProvenanceRecord;
  warnings: { code: string; messageFa: string; messageEn: string }[];
  project: Project;
}

export interface RegistrySearchResponse {
  items: RegistryAsset[];
  verifiedAt: string;
  offlineFallback: boolean;
  sources: RegistrySource[];
}


export interface PlayMappedLine {
  raw: string;
  severity: string;
  entityId: string | null;
  nodePath: string | null;
  messageFa: string;
  messageEn: string;
  behaviorId?: string | null;
  cardId?: string | null;
  cardType?: string | null;
}

export interface PlayStatus {
  running: boolean;
  pid?: number;
  startedMs?: number;
  finishedMs?: number;
  exitCode?: number | null;
  resolution?: string;
  weakSimulation?: boolean;
  perfOverlay?: boolean;
  replayPath?: string | null;
  replayLines?: number;
  crashed: boolean;
  messageFa: string;
  messageEn: string;
  lines: PlayMappedLine[];
}

export interface PlayStartResponse {
  session: {
    running: boolean;
    pid: number;
    startedMs: number;
    resolution: string;
    weakSimulation: boolean;
    logPath: string;
  };
}

export interface PlayCaptureResponse {
  pngBase64: string;
  path: string;
  width: number;
  height: number;
  bytes: number;
  log: string;
}

export interface ParityReport {
  editorSize: [number, number];
  godotSize: [number, number];
  sampleSize: [number, number];
  meanDifference: number;
  maxDifference: number;
  percentOverThreshold: number;
  threshold: number;
  meanLimit: number;
  verdict: string;
  summaryFa: string;
  summaryEn: string;
  diffPngBase64: string;
}

export interface PlayParityResponse {
  report: ParityReport;
  godotPngBase64: string;
  godotPath: string;
  diffPath: string;
}


export interface ExportLogLine {
  level: string;
  messageFa: string;
  messageEn: string;
  raw?: string | null;
}

export interface BuildSizeEntry {
  category: string;
  bytes: number;
  percent: number;
  hintFa: string;
  hintEn: string;
}

export interface BuildSizeReport {
  totalBytes: number;
  entries: BuildSizeEntry[];
  notesFa: string;
  notesEn: string;
}

export interface ExportArtifactFile {
  name: string;
  path: string;
  bytes: number;
  sha256?: string;
}

export interface ExportResult {
  target: string;
  outputDir: string;
  artifactPath: string;
  version: string;
  packageId: string;
  buildName: string;
  files: ExportArtifactFile[];
  sizeReport: BuildSizeReport;
  licenceReportPath: string;
  licenceJsonPath: string;
  reportJsonPath?: string;
  artifactSha256?: string;
  verificationFa?: string;
  verificationEn?: string;
  unsignedNoteFa: string | null;
  unsignedNoteEn: string | null;
  testSignedNoteFa: string | null;
  testSignedNoteEn: string | null;
  logPath: string;
  packageFormat?: string;
  shareFa?: string;
  shareEn?: string;
  testedNoteFa: string;
  testedNoteEn: string;
}

export interface ExportJobError {
  code: string;
  messageFa: string;
  messageEn: string;
  suggestionFa: string;
  suggestionEn: string;
}

export interface ExportSnapshot {
  jobId: string;
  projectId: string;
  target: string;
  status: 'running' | 'done' | 'error' | 'cancelled';
  startedMs: number;
  finishedMs: number | null;
  lines: ExportLogLine[];
  result: ExportResult | null;
  error: ExportJobError | null;
}

export const api = {
  health: () => request<Health>('/api/health'),
  logs: () => request<{ lines: string[] }>('/api/logs'),
  listProjects: () => request<{ projects: ProjectSummary[] }>('/api/projects'),
  createProject: (payload: { nameFa: string; nameEn: string; template?: string }) =>
    post<{ project: Project }>('/api/projects', payload),
  getProject: (id: string) => request<ProjectLoad>(`/api/projects/${id}`),
  extractMaterial: (id: string, nodeId: string, assetId: string) =>
    post<{
      outcome: CommitOutcome;
      issues: ValidationIssue[];
      history: HistorySummary;
      hash: string;
      extracted: {
        color: string;
        metallic: number;
        roughness: number;
        emissive: string;
        emissiveStrength: number;
        transparency: number;
        sourceAssetId: string;
        sourceMaterialName: string;
      };
    }>(`/api/projects/${id}/materials/extract`, { nodeId, assetId }),
  downscaleMaterial: (id: string, nodeId: string) =>
    post<{
      outcome: CommitOutcome;
      issues: ValidationIssue[];
      history: HistorySummary;
      hash: string;
      updatedSlots: string[];
      resizedAssets: { from: string; to: string }[];
    }>(`/api/projects/${id}/materials/downscale`, { nodeId }),
  snap: (body: unknown) =>
    post<{ result: { point: [number, number, number]; angleDeg: number; snappedTo: string; guides: string[] } }>(
      '/api/snap',
      body
    ),
  previewCommands: (id: string, commands: unknown[]) =>
    post<{ preview: PreviewResponse }>(`/api/projects/${id}/commands/preview`, { commands }),
  getTerrain: (id: string, sceneId?: string) =>
    request<import('./terrain').TerrainResponse>(
      `/api/projects/${id}/terrain${sceneId ? `?sceneId=${encodeURIComponent(sceneId)}` : ''}`
    ),
  applyCommands: (
    id: string,
    commands: unknown[],
    opts?: { confirmed?: boolean; actor?: unknown; coalesceKey?: string | null }
  ) =>
    post<{
      outcome: CommitOutcome;
      issues: ValidationIssue[];
      history: HistorySummary;
      hash: string;
    }>(`/api/projects/${id}/commands`, {
      commands,
      confirmed: opts?.confirmed ?? false,
      actor: opts?.actor ?? { kind: 'user' },
      coalesceKey: opts?.coalesceKey ?? null
    }),
  undo: (id: string) =>
    post<{
      project: Project;
      issues: ValidationIssue[];
      history: HistorySummary;
      hash: string;
      audit: AuditEntry[];
    }>(`/api/projects/${id}/undo`),
  exportStart: (
    id: string,
    target: 'windows' | 'android',
    actor?: unknown,
    confirmed = false,
    format?: 'apk' | 'aab'
  ) =>
    post<{ job: ExportSnapshot }>(`/api/projects/${id}/export/start`, {
      target,
      actor,
      confirmed,
      format
    }),
  androidWizard: (id: string) =>
    request<{ wizard: Record<string, any>; hash: string }>(`/api/projects/${id}/android/wizard`),
  androidClassifyLog: (id: string, log: string) =>
    post<Record<string, any>>(`/api/projects/${id}/android/classify-log`, { log }),
  exportStatus: (id: string) =>
    request<{ job: ExportSnapshot | null; last: Record<string, unknown> | null }>(
      `/api/projects/${id}/export/status`
    ),
  exportCancel: (id: string) =>
    post<{ cancelled: boolean; job: ExportSnapshot | null }>(`/api/projects/${id}/export/cancel`),
  playStart: (
    id: string,
    payload: {
      resolution?: string;
      weakSimulation?: boolean;
      perfOverlay?: boolean;
      recordReplay?: boolean;
      aiDebug?: boolean;
      actor?: unknown;
    }
  ) => post<PlayStartResponse>(`/api/projects/${id}/play/start`, payload),
  playStop: (id: string) => post<{ stopped: boolean; clean: boolean; orphan: boolean }>(`/api/projects/${id}/play/stop`),
  playStatus: (id: string) => request<PlayStatus>(`/api/projects/${id}/play/status`),
  playFocus: (id: string) =>
    post<{ focused: boolean; note: string; pid?: number }>(`/api/projects/${id}/play/focus`),
  playTweak: (
    id: string,
    payload: { entityId: string; property: string; value: number | boolean }
  ) => post<{ tweak: { applied: boolean; persistent: boolean; noteFa: string; noteEn: string } }>(`/api/projects/${id}/play/tweak`, payload),
  playCapture: (id: string, payload?: { language?: string; moveFrames?: number }) =>
    post<PlayCaptureResponse>(`/api/projects/${id}/play/capture`, payload ?? {}),
  playParity: (
    id: string,
    payload: {
      editorPngBase64: string;
      bookmark?: {
        mode: string;
        target: [number, number, number];
        yawDeg: number;
        pitchDeg: number;
        distance: number;
        fov: number;
      };
      threshold?: number;
      meanLimit?: number;
    }
  ) => post<PlayParityResponse>(`/api/projects/${id}/play/parity`, payload),
  registrySearch: (
    q: string,
    filters?: {
      source?: string;
      kind?: string;
      style?: string;
      licence?: string;
      size?: string;
    }
  ) =>
    request<RegistrySearchResponse>(
      `/api/registry/search?q=${encodeURIComponent(q)}&source=${encodeURIComponent(filters?.source ?? 'all')}&kind=${encodeURIComponent(filters?.kind ?? 'all')}&style=${encodeURIComponent(filters?.style ?? 'all')}&licence=${encodeURIComponent(filters?.licence ?? 'all')}&size=${encodeURIComponent(filters?.size ?? 'all')}&limit=30`
    ),
  registryPreview: (id: string) =>
    request<RegistryPreview>(`/api/registry/preview?id=${encodeURIComponent(id)}`),
  registryAudioPreviewUrl: (id: string) =>
    `/api/registry/audio-preview?id=${encodeURIComponent(id)}`,
  registrySources: () => request<{ sources: RegistrySource[] }>('/api/registry/sources'),
  registryThumbUrl: (id: string) => `/api/registry/thumb?id=${encodeURIComponent(id)}`,
  migrations: () => request<Record<string, any>>('/api/migrations'),
  projectIntegrity: (id: string) => request<Record<string, any>>(`/api/projects/${id}/integrity`),
  repairProject: (id: string) => post<Record<string, any>>(`/api/projects/${id}/repair`, {}),
  projectBackups: (id: string) =>
    request<{ backups: { name: string; bytes: number }[] }>(`/api/projects/${id}/backups`),
  createBackup: (id: string, reason = 'manual') =>
    post<Record<string, any>>(`/api/projects/${id}/backups`, { reason }),
  restoreBackup: (id: string, name: string) =>
    post<Record<string, any>>(`/api/projects/${id}/backups/restore`, { name }),
  bundleUrl: (id: string) => `/api/projects/${id}/bundle`,
  importBundle: (contentBase64: string) =>
    post<Record<string, any>>('/api/bundles/import', { contentBase64 }),
  storageReport: () => request<Record<string, any>>('/api/storage/report'),
  cleanupStorage: () => post<Record<string, any>>('/api/storage/cleanup', {}),
  plugins: (id: string) => request<Record<string, any>>(`/api/projects/${id}/plugins`),
  pluginPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/plugins/preview`, payload),
  pluginApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/plugins/apply`, payload),
  pluginRun: (id: string, payload: { pluginId: string; entryId: string; preview?: boolean }) =>
    post<Record<string, any>>(`/api/projects/${id}/plugins/run`, payload),
  graph: (id: string) => request<Record<string, any>>(`/api/projects/${id}/graph`),
  graphPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/graph/preview`, payload),
  graphApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/graph/apply`, payload),
  graphSimulate: (id: string, payload: Record<string, unknown> = {}) =>
    post<Record<string, any>>(`/api/projects/${id}/graph/simulate`, payload),
  code: (id: string) => request<Record<string, any>>(`/api/projects/${id}/code`),
  codePreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/code/preview`, payload),
  codeApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/code/apply`, payload),
  materialGraph: (id: string) => request<Record<string, any>>(`/api/projects/${id}/material-graph`),
  materialGraphPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/material-graph/preview`, payload),
  materialGraphApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/material-graph/apply`, payload),
  environment: (id: string) => request<Record<string, any>>(`/api/projects/${id}/environment`),
  environmentPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/environment/preview`, payload),
  environmentApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/environment/apply`, payload),
  physicsFun: (id: string) => request<Record<string, any>>(`/api/projects/${id}/physics-fun`),
  physicsFunPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/physics-fun/preview`, payload),
  physicsFunApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/physics-fun/apply`, payload),
  profilesSaves: (id: string) => request<Record<string, any>>(`/api/projects/${id}/profiles-saves`),
  profilesSavesPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/profiles-saves/preview`, payload),
  profilesSavesApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/profiles-saves/apply`, payload),
  profileTestUnlock: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/profiles-saves/test-unlock`, payload),
  profileExport: (id: string) => request<Record<string, any>>(`/api/projects/${id}/profiles-saves/export`),
  profileImport: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/profiles-saves/import`, payload),
  accessibility: (id: string) => request<Record<string, any>>(`/api/projects/${id}/accessibility`),
  accessibilityPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/accessibility/preview`, payload),
  accessibilityApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/accessibility/apply`, payload),
  bots: (id: string) => request<Record<string, any>>(`/api/projects/${id}/bots`),
  botsPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/bots/preview`, payload),
  botsApply: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/bots/apply`, payload),
  botsRun: (id: string, payload: Record<string, unknown> = {}) =>
    post<Record<string, any>>(`/api/projects/${id}/bots/run`, payload),
  botsReplay: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/bots/replay`, payload),
  security: () => request<Record<string, any>>('/api/security'),
  credits: (id: string) => request<Record<string, any>>(`/api/projects/${id}/credits`),
  updater: () => request<Record<string, any>>('/api/updater'),
  matrix: () => request<Record<string, any>>('/api/matrix'),
  updaterSettings: (payload: Record<string, unknown>) => post<Record<string, any>>('/api/updater/settings', payload),
  updaterDemoPackage: () => request<Record<string, any>>('/api/updater/demo-package'),
  updaterInstall: (payload: Record<string, unknown>) => post<Record<string, any>>('/api/updater/install', payload),
  updaterRollback: () => post<Record<string, any>>('/api/updater/rollback', {}),
  updaterCrashPreview: (payload: Record<string, unknown>) => post<Record<string, any>>('/api/updater/crash-preview', payload),
  profiler: (id: string, query: Record<string, string | number> = {}) => {
    const qs = new URLSearchParams();
    for (const [k, v] of Object.entries(query)) qs.set(k, String(v));
    const suffix = qs.toString() ? `?${qs.toString()}` : '';
    return request<Record<string, any>>(`/api/projects/${id}/profiler${suffix}`);
  },
  profilerApplyFix: (
    id: string,
    payload: { sceneId?: string; targetPreset?: string; fixId: string; actor?: unknown }
  ) => post<Record<string, any>>(`/api/projects/${id}/profiler/fix/apply`, payload),
  touch: (id: string) => request<Record<string, any>>(`/api/projects/${id}/touch`),
  touchPreview: (id: string, payload: Record<string, unknown>) =>
    post<Record<string, any>>(`/api/projects/${id}/touch/preview`, payload),
  localisation: (id: string) => request<Record<string, any>>(`/api/projects/${id}/localisation`),
  localisationCheck: (
    id: string,
    payload: { text: string; locale: string; widthChars?: number; maxLines?: number; maxChars?: number }
  ) =>
    post<{ shaping: Record<string, any>; overflow: Record<string, any> }>(
      `/api/projects/${id}/localisation/check`,
      payload
    ),
  translationsExportUrl: (id: string, format: 'csv' | 'json' = 'csv') =>
    `/api/projects/${id}/translations/export?format=${format}`,
  importTranslations: (
    id: string,
    payload: { format?: 'csv' | 'json'; content?: string; entries?: unknown[]; actor?: unknown }
  ) => post<Record<string, any>>(`/api/projects/${id}/translations/import`, payload),
  assetDetails: (id: string) => request<AssetDetails>(`/api/projects/${id}/assets`),
  assetThumbUrl: (id: string, assetId: string) =>
    `/api/projects/${id}/assets/${encodeURIComponent(assetId)}/thumb`,
  licenceReportUrl: (id: string, format: 'txt' | 'json' = 'txt') =>
    `/api/projects/${id}/licence-report?format=${format}`,
  importAsset: (
    id: string,
    payload: {
      fileName: string;
      contentBase64: string;
      rightsAcknowledged: boolean;
      licence?: string;
      options?: { maxTextureSize?: number; normalizeAudio?: boolean };
      actor?: unknown;
    }
  ) => post<AssetInstallResponse>(`/api/projects/${id}/assets/import`, payload),
  installAsset: (
    id: string,
    payload: {
      assetId: string;
      confirmed?: boolean;
      options?: { maxTextureSize?: number; normalizeAudio?: boolean };
      actor?: unknown;
    }
  ) => post<AssetInstallResponse>(`/api/projects/${id}/assets/install`, payload),
  redo: (id: string) =>
    post<{
      project: Project;
      issues: ValidationIssue[];
      history: HistorySummary;
      hash: string;
      audit: AuditEntry[];
    }>(`/api/projects/${id}/redo`),
  charactersLibrary: () => request<Record<string, unknown>>('/api/characters/library'),
  characters: (id: string) => request<Record<string, unknown>>(`/api/projects/${id}/characters`),
  characterRigCheck: (
    id: string,
    payload: { assetId?: string; scaleFactor?: number; facingDeg?: number; profileId?: string; heightMeters?: number }
  ) => post<{ input: unknown; report: RigCheckReport; preset: string }>(`/api/projects/${id}/characters/rig-check`, payload),
  charactersBudgetReport: (id: string) =>
    request<{ report: Record<string, unknown>; issues: ValidationIssue[]; hash: string }>(`/api/projects/${id}/characters/budget-report`),
  fpsLibrary: () => request<Record<string, unknown>>('/api/fps/library'),
  fps: (id: string) => request<Record<string, unknown>>(`/api/projects/${id}/fps`),
  racingLibrary: () => request<Record<string, unknown>>('/api/racing/library'),
  racing: (id: string) => request<Record<string, unknown>>(`/api/projects/${id}/racing`),
  agentTools: (id: string) => request<{ tools: import('./types').SceneToolDef[]; viewpoints: string[]; maxIterations: number; maxSteps: number; maxBudgetTokens: number }>(`/api/projects/${id}/agent/tools`),
  agentToolRun: (id: string, payload: { tool: string; args: Record<string, unknown>; preview?: boolean; confirmed?: boolean }) =>
    post<{ ok?: boolean; preview?: unknown; hash?: string; diff?: unknown; audit?: unknown; error?: { code: string; messageFa: string; messageEn: string } }>(`/api/projects/${id}/agent/tools/run`, payload),
  agentVisionViewpoints: (id: string) => request<{ viewpoints: import('./types').VisionViewpoint[] }>(`/api/projects/${id}/agent/vision/viewpoints`),
  agentVisionCapturePreview: (id: string, payload: { viewpoint: string; pngBase64: string }) =>
    post<{ ok: boolean; source: string; viewpoint: string; hash: string; bytes: number; path: string }>(`/api/projects/${id}/agent/vision/capture`, { source: 'preview', ...payload }),
  agentVisionCapturePlay: (id: string, viewpoint: string) =>
    post<{ ok: boolean; source: string; viewpoint: string; hash: string; bytes: number; path: string; pngBase64: string; log?: string }>(`/api/projects/${id}/agent/vision/capture`, { source: 'play', viewpoint }),
  agentVisionLoop: (id: string, payload: { brief: string; viewpoint: string; maxIterations: number; maxSteps: number; budgetTokens: number; locale: string }) =>
    post<{ ok: boolean; run: import('./types').VisionRun; pixels: { iteration: number; pngBase64: string; hash: string; path: string }[]; totalTokens: number; hash: string; audit?: unknown; issues?: import('./types').ValidationIssue[]; messageFa: string; messageEn: string; error?: { code: string; messageFa: string; messageEn: string } }>(`/api/projects/${id}/agent/vision/loop`, payload),
  agentSafety: (id: string) => request<import('./types').AgentSafetySummary>(`/api/projects/${id}/agent/safety`),
  agentKill: (id: string) => post<{ ok: boolean; killed: boolean; sessionId: string; messageFa: string; messageEn: string }>(`/api/projects/${id}/agent/kill`, {}),
  agentSessionReset: (id: string) => post<{ ok: boolean; killed: boolean; sessionId: string; messageFa: string; messageEn: string }>(`/api/projects/${id}/agent/session/reset`, {}),
  agentAudit: (id: string) => request<{ format: string; hashChain: string; verified: boolean; chainHead: string; count: number; entries: import('./types').AuditEntryView[] }>(`/api/projects/${id}/agent/audit`),
  agentAuditExport: (id: string) => request<{ format: string; hashChain: string; projectId: string; verified: boolean; count: number; entries: import('./types').AuditEntryView[]; messageFa: string; messageEn: string }>(`/api/projects/${id}/agent/audit/export`),
  agentAuditVerify: (id: string) => post<{ ok: boolean; verified: boolean; entries: number; brokenIndex: number | null; messageFa: string; messageEn: string }>(`/api/projects/${id}/agent/audit/verify`, {}),
  agentAuditRollback: (id: string, entryId: string) => post<{ ok: boolean; undone: number; hash: string; messageFa: string; messageEn: string; error?: { code: string; messageFa: string; messageEn: string } }>(`/api/projects/${id}/agent/audit/rollback`, { entryId, confirmed: true }),
  agentStatus: () => request<import('./types').AgentStatus>('/api/agent/status'),
  agentChat: (id: string, payload: { message: string; locale: string }) =>
    post<{ state: string; status?: import('./types').AgentStatus; replyFa: string; replyEn: string; chunksFa: string[]; chunksEn: string[]; plan: import('./types').AgentPlan | null; planId?: string; messages: import('./types').AgentChatMessage[]; hash: string; diff?: unknown; audit?: unknown }>(`/api/projects/${id}/agent/chat`, payload),
  agentChatGet: (id: string) => request<{ status: import('./types').AgentStatus; schemaVersion: number; messages: import('./types').AgentChatMessage[] }>(`/api/projects/${id}/agent/chat`),
  agentChatExport: (id: string) => request<{ format: string; schemaVersion: number; projectId: string; messageCount: number; messages: import('./types').AgentChatMessage[] }>(`/api/projects/${id}/agent/chat/export`),
  agentChatDelete: (id: string) => post<{ ok: boolean; deleted: boolean; messages: import('./types').AgentChatMessage[] }>(`/api/projects/${id}/agent/chat/delete`, {}),
  agentApprove: (id: string, planId: string) => post<{ ok: boolean; plan: import('./types').AgentPlan; hash: string; diff: unknown; audit?: unknown }>(`/api/projects/${id}/agent/approve`, { planId }),
  agentReject: (id: string, planId: string) => post<{ ok: boolean; plan: import('./types').AgentPlan; hash: string }>(`/api/projects/${id}/agent/reject`, { planId }),
  agentEditPlan: (id: string, plan: unknown) => post<{ ok: boolean; plan: import('./types').AgentPlan; hash: string }>(`/api/projects/${id}/agent/edit-plan`, { plan }),
  agentRunStep: (id: string, planId?: string) =>
    post<{ ok: boolean; done?: boolean; plan: import('./types').AgentPlan | null; step?: import('./types').AgentStep; hash: string; diff?: unknown; audit?: unknown; messageFa?: string; messageEn?: string; error?: { code: string; messageFa: string; messageEn: string } }>(`/api/projects/${id}/agent/run-step`, { planId: planId ?? '' }),
  agentAction: (id: string, payload: { planId?: string; action: string; stepId?: string }) =>
    post<{ ok: boolean; action?: string; undone?: number; plan: import('./types').AgentPlan | null; hash: string; messageFa?: string; messageEn?: string }>(`/api/projects/${id}/agent/action`, payload),
  coopLibrary: () => request<Record<string, unknown>>('/api/coop/library'),
  coop: (id: string) => request<{ config: import('./types').CoopConfig; library: Record<string, unknown>; issues: import('./types').ValidationIssue[]; report: Record<string, unknown>; stats: import('./types').CoopStats; saveSample: Record<string, unknown>; preset: string; templateActive: boolean; hash: string }>(`/api/projects/${id}/coop`),
  coopValidate: (id: string, payload?: { coop?: unknown }) =>
    post<{ valid: boolean; report: Record<string, unknown>; issues: import('./types').ValidationIssue[]; messageFa: string; messageEn: string; hash: string }>(`/api/projects/${id}/coop/validate`, payload ?? {}),
  coopSaveRoundtrip: (id: string) =>
    post<{ ok: boolean; equal: boolean; corruptRejected: boolean; format: string; channel: string; players: number; messageFa: string; messageEn: string; hash: string }>(`/api/projects/${id}/coop/save-roundtrip`, {}),
  cutsceneLibrary: () => request<Record<string, unknown>>('/api/cutscene/library'),
  cutscene: (id: string) => request<{ config: import('./types').CutsceneConfig; library: Record<string, unknown>; issues: import('./types').ValidationIssue[]; stats: import('./types').CutsceneStats; report: Record<string, unknown>; preset: string; templateActive: boolean; hash: string }>(`/api/projects/${id}/cutscene`),
  cutsceneValidate: (id: string, payload?: { cutscene?: unknown }) =>
    post<{ valid: boolean; report: Record<string, unknown>; issues: import('./types').ValidationIssue[]; messageFa: string; messageEn: string; hash: string }>(`/api/projects/${id}/cutscene/validate`, payload ?? {}),
  cutsceneSample: (id: string, payload: { time: number; cutsceneId?: string; motionSickness?: boolean }) =>
    post<{ sample: Record<string, unknown>; hash: string }>(`/api/projects/${id}/cutscene/sample`, payload),
  audioLibrary: () => request<Record<string, unknown>>('/api/audio/library'),
  audio: (id: string) => request<{ config: import('./types').AudioConfig; library: Record<string, unknown>; issues: import('./types').ValidationIssue[]; stats: import('./types').AudioStats; loudness: import('./types').LoudnessReport; preset: string; templateActive: boolean; hash: string }>(`/api/projects/${id}/audio`),
  audioLoudness: (id: string, payload?: { audio?: unknown }) =>
    post<{ loudness: import('./types').LoudnessReport; issues: import('./types').ValidationIssue[]; messageFa: string; messageEn: string }>(`/api/projects/${id}/audio/loudness`, payload ?? {}),
  audioProcess: (payload: { fileName: string; contentBase64: string; normalize?: boolean; trim?: boolean; detectLoop?: boolean; convertWav16?: boolean; sourceUrl?: string; licence?: string }) =>
    post<{ fileName: string; info: Record<string, unknown>; bytesLen: number; hash: string; sourceUrl: string; licence: string }>('/api/audio/process', payload),
  vfxLibrary: () => request<Record<string, unknown>>('/api/vfx/library'),
  vfx: (id: string) => request<{ config: import('./types').VfxConfig; library: Record<string, unknown>; issues: import('./types').ValidationIssue[]; stats: import('./types').VfxStats; budgets: Record<string, import('./types').VfxBudget>; preset: string; templateActive: boolean; hash: string }>(`/api/projects/${id}/vfx`),
  vfxBudgetCheck: (id: string, payload?: { vfx?: unknown }) =>
    post<{ stats: import('./types').VfxStats; issues: import('./types').ValidationIssue[]; messageFa: string; messageEn: string }>(`/api/projects/${id}/vfx/budget-check`, payload ?? {}),
  platformerLibrary: () => request<Record<string, unknown>>('/api/platformer/library'),
  platformer: (id: string) => request<{ config: import('./types').PlatformerConfig; library: Record<string, unknown>; issues: import('./types').ValidationIssue[]; reachability: import('./types').ReachabilityReport; templateActive: boolean; levels: number; jumpArc: import('./types').JumpArc; hash: string }>(`/api/projects/${id}/platformer`),
  platformerValidateReachability: (id: string, payload?: { platformer?: unknown }) =>
    post<{ report: import('./types').ReachabilityReport; issues: import('./types').ValidationIssue[]; messageFa: string; messageEn: string }>(`/api/projects/${id}/platformer/validate-reachability`, payload ?? {}),
  adventureLibrary: () => request<Record<string, unknown>>('/api/adventure/library'),
  adventure: (id: string) => request<{ config: import('./types').AdventureConfig; library: Record<string, unknown>; issues: import('./types').ValidationIssue[]; story: import('./types').AdventureStoryValidation; templateActive: boolean; dialogues: number; quests: number; items: number; npcs: number; missingTranslations: string[]; hash: string }>(`/api/projects/${id}/adventure`),
  adventureValidateStory: (id: string, payload?: { adventure?: unknown }) =>
    post<{ story: import('./types').AdventureStoryValidation; missingTranslations: string[]; messageFa: string; messageEn: string }>(`/api/projects/${id}/adventure/validate-story`, payload ?? {}),
  racingValidateLaps: (
    id: string,
    payload?: { passed?: number[]; laps?: number; stepSecs?: number }
  ) =>
    post<{ validation: LapValidation; trackIssues: ValidationIssue[]; trackHash: string; messageFa: string; messageEn: string }>(
      `/api/projects/${id}/racing/validate-laps`,
      payload ?? {}
    ),
  onboarding: () => request<Record<string, any>>('/api/onboarding'),
  galleryRemix: (payload: { sampleId: string; nameFa: string; nameEn: string }) =>
    post<Record<string, any>>('/api/gallery/remix', payload)
};
