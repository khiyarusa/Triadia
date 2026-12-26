import type {
  BusError,
  CommitOutcome,
  HistorySummary,
  AuditEntry,
  PreviewResponse,
  Project,
  ProjectLoad,
  ProjectSummary,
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
}

export interface RegistrySource {
  id: string;
  name: string;
  homepage: string;
  licence: string;
  licenceUrl: string;
  posture: string;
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

export const api = {
  health: () => request<Health>('/api/health'),
  logs: () => request<{ lines: string[] }>('/api/logs'),
  listProjects: () => request<{ projects: ProjectSummary[] }>('/api/projects'),
  createProject: (payload: { nameFa: string; nameEn: string; template?: string }) =>
    post<{ project: Project }>('/api/projects', payload),
  getProject: (id: string) => request<ProjectLoad>(`/api/projects/${id}`),
  previewCommands: (id: string, commands: unknown[]) =>
    post<{ preview: PreviewResponse }>(`/api/projects/${id}/commands/preview`, { commands }),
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
  registrySearch: (q: string, source = 'all', kind = 'all') =>
    request<RegistrySearchResponse>(
      `/api/registry/search?q=${encodeURIComponent(q)}&source=${encodeURIComponent(source)}&kind=${encodeURIComponent(kind)}&limit=20`
    ),
  registrySources: () => request<{ sources: RegistrySource[] }>('/api/registry/sources'),
  registryThumbUrl: (id: string) => `/api/registry/thumb?id=${encodeURIComponent(id)}`,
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
    }>(`/api/projects/${id}/redo`)
};
