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
  redo: (id: string) =>
    post<{
      project: Project;
      issues: ValidationIssue[];
      history: HistorySummary;
      hash: string;
      audit: AuditEntry[];
    }>(`/api/projects/${id}/redo`)
};
