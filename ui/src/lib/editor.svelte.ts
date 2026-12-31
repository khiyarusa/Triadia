import { api, ApiError } from './api';
import { i18n } from './i18n.svelte';
import { defaultComponent } from './schemas';
import { decodeTerrain, type DecodedTerrain } from './terrain';
import type {
  AuditEntry,
  BehaviorDef,
  Component,
  Confirmation,
  Diff,
  HistorySummary,
  Node,
  PreviewResponse,
  Project,
  Scene,
  TerrainLayer,
  Transform,
  ValidationIssue
} from './types';

export type RightTab = 'inspector' | 'assets' | 'characters' | 'behaviors' | 'terrain' | 'level' | 'materials' | 'lighting' | 'graphics' | 'play' | 'export' | 'sentences' | 'state' | 'ai' | 'combat' | 'anim' | 'fps' | 'racing' | 'adventure' | 'platformer' | 'vfx' | 'audio' | 'cutscene' | 'coop' | 'procgen' | 'localisation' | 'touch' | 'profiler' | 'project' | 'plugin' | 'graph' | 'code' | 'mat' | 'env' | 'phys' | 'profile' | 'a11y' | 'bot' | 'security' | 'credits' | 'update' | 'matrix' | 'agent';

export interface TerrainBrushState {
  tool: 'select' | 'sculpt' | 'paint' | 'hole' | 'flatten';
  sculptMode: 'raise' | 'lower' | 'smooth' | 'flatten' | 'ramp';
  radius: number;
  strength: number;
  falloff: number;
  mirrorX: boolean;
  flattenHeight: number;
  paintLayer: number;
  paintErase: boolean;
  paintOpacity: number;
  holeMode: boolean;
  padRadius: number;
  padBlend: number;
  padHeight: number;
  generator: 'hills' | 'canyon' | 'island';
  generatorSeed: number;
  generatorAmplitude: number;
  erosionPasses: number;
  autoSlopeDeg: number;
  autoWaterLevel: number;
}

export interface ConfirmState {
  commands: unknown[];
  preview: PreviewResponse | null;
  messageFa: string;
  messageEn: string;
}

export interface Toast {
  id: number;
  text: string;
  kind: 'info' | 'error' | 'ok';
}

export interface LayoutState {
  leftOpen: boolean;
  rightOpen: boolean;
  rightTab: RightTab;
}

const defaultLayout = (): LayoutState => ({ leftOpen: true, rightOpen: true, rightTab: 'inspector' });

export const editor = $state({
  project: null as Project | null,
  projectId: '',
  activeSceneId: '',
  selectedIds: [] as string[],
  issues: [] as ValidationIssue[],
  history: {
    canUndo: false,
    canRedo: false,
    undoDepth: 0,
    redoDepth: 0,
    undoLabelFa: null,
    undoLabelEn: null,
    redoLabelFa: null,
    redoLabelEn: null
  } as HistorySummary,
  audit: [] as AuditEntry[],
  highlightedCard: '',
  aiDebug: false,
  playAnimState: '',
  hash: '',
  busy: false,
  loading: false,
  error: '',
  layout: defaultLayout(),
  theme: 'dark' as 'dark' | 'light',
  weakUi: false,
  shortcutsOpen: false,
  creatorOpen: false,
  auditOpen: false,
  confirmState: null as ConfirmState | null,
  toasts: [] as Toast[],
  viewMode: 'persp' as 'persp' | 'top' | 'front' | 'side',
  viewportTool: 'select' as 'select' | 'move' | 'rotate' | 'scale',
  snapEnabled: true,
  snapGrid: 0.5,
  snapAngle: 15,
  snapVertexEdge: false,
  gizmoSpace: 'world' as 'world' | 'local',
  isolateSelected: false,
  axisLock: 'all' as 'all' | 'x' | 'y' | 'z',
  playRunning: false,
  playBusy: false,
  playPid: 0,
  playCrashed: false,
  playResolution: '1280x720',
  playWeakSimulation: false,
  playPerfOverlay: true,
  playRecordReplay: false,
  playMessageFa: '',
  playMessageEn: '',
  terrainDecoded: null as DecodedTerrain | null,
  terrainLoadedKey: '',
  terrainBrush: {
    tool: 'select',
    sculptMode: 'raise',
    radius: 6,
    strength: 0.5,
    falloff: 0.5,
    mirrorX: false,
    flattenHeight: 0,
    paintLayer: 0,
    paintErase: false,
    paintOpacity: 0.85,
    holeMode: false,
    padRadius: 4,
    padBlend: 2,
    padHeight: 0,
    generator: 'hills',
    generatorSeed: 7,
    generatorAmplitude: 0.7,
    erosionPasses: 2,
    autoSlopeDeg: 35,
    autoWaterLevel: -0.5
  } as TerrainBrushState
});

let toastSeq = 1;

export function applyChrome(): void {
  if (typeof document === 'undefined') return;
  document.documentElement.lang = i18n.locale;
  document.documentElement.dir = i18n.dir();
  document.documentElement.dataset.theme = editor.theme;
  if (editor.weakUi) document.documentElement.dataset.weak = '1';
  else delete document.documentElement.dataset.weak;
}

export function initTheme(): void {
  if (typeof localStorage !== 'undefined') {
    const stored = localStorage.getItem('triadia.theme');
    if (stored === 'light' || stored === 'dark') editor.theme = stored;
  }
  const params = new URLSearchParams(location.search);
  const qTheme = params.get('theme');
  if (qTheme === 'light' || qTheme === 'dark') editor.theme = qTheme;
  const qLang = params.get('lang');
  if (qLang === 'fa' || qLang === 'en') i18n.locale = qLang;
  const qWeak = params.get('weak');
  if (qWeak === '1') {
    editor.weakUi = true;
  } else if (qWeak === '0') {
    editor.weakUi = false;
  } else if (typeof navigator !== 'undefined') {
    const cores = navigator.hardwareConcurrency ?? 8;
    const mem = (navigator as unknown as { deviceMemory?: number }).deviceMemory ?? 8;
    editor.weakUi = cores <= 4 || mem <= 4;
  }
  applyChrome();
}

export function setLocale(locale: 'fa' | 'en'): void {
  i18n.locale = locale;
  applyChrome();
}

export function toggleTheme(): void {
  editor.theme = editor.theme === 'dark' ? 'light' : 'dark';
  if (typeof localStorage !== 'undefined') localStorage.setItem('triadia.theme', editor.theme);
  applyChrome();
}

export function toggleWeakUi(): void {
  editor.weakUi = !editor.weakUi;
  applyChrome();
}

export function toast(text: string, kind: Toast['kind'] = 'info'): void {
  const id = toastSeq++;
  editor.toasts = [...editor.toasts, { id, text, kind }];
  setTimeout(() => {
    editor.toasts = editor.toasts.filter((t) => t.id !== id);
  }, 4200);
}

function layoutKey(id: string): string {
  return `triadia.layout.${id}`;
}

export function loadLayout(): void {
  if (!editor.projectId || typeof localStorage === 'undefined') {
    editor.layout = defaultLayout();
    return;
  }
  try {
    const raw = localStorage.getItem(layoutKey(editor.projectId));
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<LayoutState>;
      editor.layout = {
        leftOpen: parsed.leftOpen ?? true,
        rightOpen: parsed.rightOpen ?? true,
        rightTab:
          parsed.rightTab === 'assets' ||
          parsed.rightTab === 'behaviors' ||
          parsed.rightTab === 'terrain' ||
          parsed.rightTab === 'level' ||
          parsed.rightTab === 'materials' ||
          parsed.rightTab === 'lighting' ||
          parsed.rightTab === 'play' ||
          parsed.rightTab === 'export' ||
          parsed.rightTab === 'sentences' ||
          parsed.rightTab === 'state' ||
          parsed.rightTab === 'ai' ||
          parsed.rightTab === 'anim' ||
          parsed.rightTab === 'characters' ||
          parsed.rightTab === 'fps' ||
          parsed.rightTab === 'racing' ||
          parsed.rightTab === 'adventure' ||
          parsed.rightTab === 'platformer' ||
          parsed.rightTab === 'vfx' ||
          parsed.rightTab === 'audio' ||
          parsed.rightTab === 'cutscene' ||
          parsed.rightTab === 'coop' ||
          parsed.rightTab === 'procgen' ||
          parsed.rightTab === 'localisation' ||
          parsed.rightTab === 'touch' ||
          parsed.rightTab === 'profiler' ||
          parsed.rightTab === 'project' ||
          parsed.rightTab === 'plugin' ||
          parsed.rightTab === 'graph' ||
          parsed.rightTab === 'code' ||
          parsed.rightTab === 'mat' ||
          parsed.rightTab === 'env' ||
          parsed.rightTab === 'phys' ||
          parsed.rightTab === 'profile' ||
          parsed.rightTab === 'a11y' ||
          parsed.rightTab === 'bot' ||
          parsed.rightTab === 'security' ||
          parsed.rightTab === 'credits' ||
          parsed.rightTab === 'update' ||
          parsed.rightTab === 'matrix' ||
          parsed.rightTab === 'agent'
            ? parsed.rightTab
            : 'inspector'
      };
      return;
    }
  } catch {
    // ignore corrupt layout and fall back
  }
  editor.layout = defaultLayout();
}

export function saveLayout(): void {
  if (!editor.projectId || typeof localStorage === 'undefined') return;
  localStorage.setItem(layoutKey(editor.projectId), JSON.stringify(editor.layout));
}

export function resetLayout(): void {
  editor.layout = defaultLayout();
  saveLayout();
}

export function setRightTab(tab: RightTab): void {
  editor.layout = { ...editor.layout, rightTab: tab, rightOpen: true };
  saveLayout();
}

export function toggleLeft(): void {
  editor.layout = { ...editor.layout, leftOpen: !editor.layout.leftOpen };
  saveLayout();
}

export function toggleRight(): void {
  editor.layout = { ...editor.layout, rightOpen: !editor.layout.rightOpen };
  saveLayout();
}

export function terrainLoadKey(scene: Scene | null, preset: string): string {
  if (!scene?.terrain) return '';
  const t = scene.terrain;
  return [
    editor.projectId,
    scene.id,
    preset,
    t.resolution,
    t.heightScale,
    t.size.join(','),
    t.heightmap.hash,
    t.splat.hash,
    t.holes.hash,
    JSON.stringify(t.layers),
    JSON.stringify(t.scatter),
    String(t.seed)
  ].join('|');
}

export async function loadTerrainData(scene: Scene | null, preset: string): Promise<void> {
  const key = terrainLoadKey(scene, preset);
  if (!editor.projectId) return;
  if (!key) {
    editor.terrainDecoded = null;
    editor.terrainLoadedKey = '';
    return;
  }
  if (key === editor.terrainLoadedKey && editor.terrainDecoded) return;
  try {
    const raw = await api.getTerrain(editor.projectId, scene?.id);
    if (terrainLoadKey(scene, preset) !== key) return;
    editor.terrainDecoded = decodeTerrain(raw);
    editor.terrainLoadedKey = key;
  } catch {
    editor.terrainDecoded = null;
    editor.terrainLoadedKey = '';
  }
}

export function activeScene(): Scene | null {
  if (!editor.project) return null;
  return (
    editor.project.scenes.find((s) => s.id === editor.activeSceneId) ??
    editor.project.scenes[0] ??
    null
  );
}

export function selectedNode(): Node | null {
  if (!editor.project || editor.selectedIds.length !== 1) return null;
  const scene = activeScene();
  return scene?.nodes.find((n) => n.id === editor.selectedIds[0]) ?? null;
}

export function selectedNodes(): Node[] {
  const scene = activeScene();
  if (!scene) return [];
  return scene.nodes.filter((n) => editor.selectedIds.includes(n.id));
}

export function select(id: string | null, additive = false): void {
  if (!id) {
    editor.selectedIds = [];
    return;
  }
  if (!additive) {
    editor.selectedIds = [id];
    return;
  }
  if (editor.selectedIds.includes(id)) editor.selectedIds = editor.selectedIds.filter((x) => x !== id);
  else editor.selectedIds = [...editor.selectedIds, id];
}

export async function refreshProject(id = editor.projectId): Promise<void> {
  if (!id) return;
  editor.loading = true;
  editor.error = '';
  try {
    const data = await api.getProject(id);
    editor.project = data.project;
    editor.projectId = id;
    editor.issues = data.issues;
    editor.history = data.history;
    editor.audit = data.audit;
    editor.hash = data.hash;
    if (!editor.activeSceneId || !data.project.scenes.some((s) => s.id === editor.activeSceneId)) {
      editor.activeSceneId = data.project.scenes[0]?.id ?? '';
    }
    editor.selectedIds = editor.selectedIds.filter((sid) =>
      activeScene()?.nodes.some((n) => n.id === sid)
    );
    loadLayout();
  } catch (e) {
    editor.error = e instanceof Error ? e.message : 'load failed';
  } finally {
    editor.loading = false;
  }
}

export async function openProject(id: string): Promise<void> {
  editor.activeSceneId = '';
  editor.selectedIds = [];
  window.location.hash = `#/project/${id}`;
}

export function closeProject(): void {
  editor.project = null;
  editor.projectId = '';
  editor.activeSceneId = '';
  editor.selectedIds = [];
  window.location.hash = '#/';
}

function applyOutcome(result: {
  outcome: { project: Project; hash: string; canUndo: boolean; canRedo: boolean; undoDepth: number; redoDepth: number; diff: Diff; audit: AuditEntry };
  issues: ValidationIssue[];
  history: HistorySummary;
  hash: string;
}): void {
  editor.project = result.outcome.project;
  editor.issues = result.issues;
  editor.history = result.history;
  editor.hash = result.hash;
  editor.audit = [result.outcome.audit, ...editor.audit.filter((a) => a.id !== result.outcome.audit.id)].slice(0, 100);
  const scene = activeScene();
  editor.selectedIds = editor.selectedIds.filter((id) => scene?.nodes.some((n) => n.id === id));
}

export async function runCommands(
  commands: unknown[],
  opts?: { coalesceKey?: string | null; confirmed?: boolean }
): Promise<boolean> {
  if (!editor.projectId) return false;
  editor.busy = true;
  try {
    const data = await api.applyCommands(editor.projectId, commands, {
      confirmed: opts?.confirmed ?? false,
      coalesceKey: opts?.coalesceKey ?? null
    });
    applyOutcome(data);
    return true;
  } catch (e) {
    if (e instanceof ApiError && e.busError?.code === 'STALE_TRANSACTION') {
      await refreshProject();
      toast(i18n.locale === 'fa' ? 'پروژه عوض شده بود؛ دوباره امتحان کن.' : 'The project changed; try again.', 'error');
      return false;
    }
    if (e instanceof ApiError && e.busError?.code === 'CONFIRMATION_REQUIRED') {
      const err = e.busError;
      let preview: PreviewResponse | null = null;
      try {
        const p = await api.previewCommands(editor.projectId, commands);
        preview = p.preview;
      } catch {
        preview = null;
      }
      editor.confirmState = {
        commands,
        preview,
        messageFa: err.messageFa,
        messageEn: err.messageEn
      };
      return false;
    }
    if (e instanceof ApiError && e.busError) {
      toast(i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn, 'error');
      return false;
    }
    toast(i18n.t('editor.errorGeneric'), 'error');
    return false;
  } finally {
    editor.busy = false;
  }
}

export async function confirmPending(): Promise<void> {
  const pending = editor.confirmState;
  if (!pending) return;
  editor.confirmState = null;
  await runCommands(pending.commands, { confirmed: true });
}

export function cancelPending(): void {
  editor.confirmState = null;
}

export async function undo(): Promise<void> {
  if (!editor.projectId || !editor.history.canUndo) return;
  editor.busy = true;
  try {
    const data = await api.undo(editor.projectId);
    editor.project = data.project;
    editor.issues = data.issues;
    editor.history = data.history;
    editor.hash = data.hash;
    editor.audit = data.audit;
    const scene = activeScene();
    editor.selectedIds = editor.selectedIds.filter((id) => scene?.nodes.some((n) => n.id === id));
    toast(i18n.t('editor.toastUndone'), 'ok');
  } catch (e) {
    if (e instanceof ApiError && e.busError) toast(i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn, 'error');
  } finally {
    editor.busy = false;
  }
}

export async function redo(): Promise<void> {
  if (!editor.projectId || !editor.history.canRedo) return;
  editor.busy = true;
  try {
    const data = await api.redo(editor.projectId);
    editor.project = data.project;
    editor.issues = data.issues;
    editor.history = data.history;
    editor.hash = data.hash;
    editor.audit = data.audit;
    toast(i18n.t('editor.toastRedone'), 'ok');
  } catch (e) {
    if (e instanceof ApiError && e.busError) toast(i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn, 'error');
  } finally {
    editor.busy = false;
  }
}

function newId(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return crypto.randomUUID();
  return `n-${Math.random().toString(36).slice(2, 10)}`;
}

export function makeNode(kind: string, index = 0): Node {
  const base: Transform = {
    position: [((index % 5) - 2) * 1.5, 0.5, (Math.floor(index / 5) % 5) * 1.5],
    rotationEulerDeg: [0, 0, 0],
    scale: [1, 1, 1]
  };
  const id = newId();
  switch (kind) {
    case 'box':
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'سکوی تازه' : 'New platform',
        transform: { ...base, position: [base.position[0], 0.25, base.position[2]] },
        kind: 'platform',
        components: [
          { type: 'mesh', shape: { kind: 'box', size: [3, 0.5, 3] } },
          {
            type: 'material',
            color: '#7ec8e3',
            roughness: 0.65,
            metalness: 0.05,
            emissive: '#000000',
            emissiveStrength: 0,
            textureAssetId: null,
            transparency: 0,
            uvScale: 1
          },
          {
            type: 'collider',
            shape: 'box',
            size: [3, 0.5, 3],
            radius: 0.5,
            height: 2,
            trigger: false,
            layer: 'World'
          },
          {
            type: 'rigidBody',
            bodyType: 'static',
            mass: 1,
            friction: 0.6,
            gravityScale: 1,
            moving: null
          }
        ],
        visible: true,
        locked: false,
        tags: []
      };
    case 'sphere':
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'توپ تزئینی' : 'Sphere prop',
        transform: { ...base, position: [base.position[0], 0.5, base.position[2]] },
        kind: 'prop',
        components: [
          { type: 'mesh', shape: { kind: 'sphere', radius: 0.5 } },
          {
            type: 'material',
            color: '#ff8a3d',
            roughness: 0.4,
            metalness: 0.1,
            emissive: '#000000',
            emissiveStrength: 0,
            textureAssetId: null,
            transparency: 0,
            uvScale: 1
          },
          {
            type: 'collider',
            shape: 'sphere',
            size: [1, 1, 1],
            radius: 0.5,
            height: 1,
            trigger: false,
            layer: 'World'
          }
        ],
        visible: true,
        locked: false,
        tags: []
      };
    case 'light':
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'نور تازه' : 'New light',
        transform: { ...base, position: [0, 5, 0] },
        kind: 'light',
        components: [
          {
            type: 'light',
            lightType: 'omni',
            color: [1, 0.96, 0.88],
            intensity: 1.2,
            range: 16,
            shadows: false,
            direction: [-50, -35, 0]
          }
        ],
        visible: true,
        locked: false,
        tags: []
      };
    case 'camera':
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'دوربین تازه' : 'New camera',
        transform: { ...base, position: [0, 3.2, 10] },
        kind: 'camera',
        components: [
          {
            type: 'camera',
            fov: 60,
            active: true,
            distance: 5.5,
            height: 2.2,
            collision: true,
            smoothing: 8
          }
        ],
        visible: true,
        locked: false,
        tags: []
      };
    case 'character':
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'بازیکن' : 'Player',
        transform: { ...base, position: [0, 1.2, 4] },
        kind: 'character',
        components: [
          { type: 'mesh', shape: { kind: 'capsule', radius: 0.35, height: 1.6 } },
          {
            type: 'material',
            color: '#ff8a3d',
            roughness: 0.45,
            metalness: 0.1,
            emissive: '#000000',
            emissiveStrength: 0,
            textureAssetId: null,
            transparency: 0,
            uvScale: 1
          },
          {
            type: 'collider',
            shape: 'capsule',
            size: [0.7, 1.6, 0.7],
            radius: 0.35,
            height: 1.6,
            trigger: false,
            layer: 'Player'
          },
          {
            type: 'character',
            speed: 4.5,
            runSpeed: 7,
            accel: 18,
            jumpHeight: 1.6,
            gravity: 20,
            coyoteTime: 0.12,
            jumpBuffer: 0.12,
            stepOffset: 0.35,
            slopeLimitDeg: 45,
            cameraFollow: true
          }
        ],
        visible: true,
        locked: false,
        tags: []
      };
    case 'trigger':
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'نقطهٔ پایان' : 'Goal trigger',
        transform: { ...base, position: [0, 1.2, -8] },
        kind: 'trigger',
        components: [
          { type: 'mesh', shape: { kind: 'box', size: [2, 2, 0.25] } },
          {
            type: 'material',
            color: '#4dd4c6',
            roughness: 0.5,
            metalness: 0.1,
            emissive: '#000000',
            emissiveStrength: 0,
            textureAssetId: null,
            transparency: 0,
            uvScale: 1
          },
          {
            type: 'collider',
            shape: 'box',
            size: [2, 2, 0.6],
            radius: 0.5,
            height: 2,
            trigger: true,
            layer: 'Trigger'
          }
        ],
        visible: true,
        locked: false,
        tags: []
      };
    default:
      return {
        id,
        parentId: null,
        name: i18n.locale === 'fa' ? 'گروه تازه' : 'New group',
        transform: base,
        kind: 'group',
        components: [],
        visible: true,
        locked: false,
        tags: []
      };
  }
}

export async function addEntity(kind: string): Promise<void> {
  const scene = activeScene();
  if (!scene) return;
  const node = makeNode(kind, scene.nodes.length);
  const ok = await runCommands([
    { type: 'createNode', sceneId: scene.id, node }
  ]);
  if (ok) {
    editor.selectedIds = [node.id];
  }
}

export async function deleteSelected(): Promise<void> {
  const scene = activeScene();
  if (!scene || editor.selectedIds.length === 0) return;
  const ids = [...editor.selectedIds];
  const ok = await runCommands([
    { type: 'deleteNodes', sceneId: scene.id, nodeIds: ids }
  ]);
  if (ok) editor.selectedIds = [];
}

export async function duplicateSelected(): Promise<void> {
  const scene = activeScene();
  if (!scene || editor.selectedIds.length === 0) return;
  const namespace = `dup-${Date.now()}`;
  editor.busy = true;
  try {
    const data = await api.applyCommands(editor.projectId, [
      {
        type: 'duplicateNodes',
        sceneId: scene.id,
        nodeIds: [...editor.selectedIds],
        idNamespace: namespace
      }
    ]);
    applyOutcome(data);
    const added = data.outcome.diff.addedNodes.map((n) => n.id);
    if (added.length) editor.selectedIds = added;
  } catch (e) {
    if (e instanceof ApiError && e.busError) {
      toast(i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn, 'error');
    }
  } finally {
    editor.busy = false;
  }
}

export async function renameNode(id: string, name: string): Promise<void> {
  if (!name.trim()) return;
  await runCommands([{ type: 'renameNode', nodeId: id, name: name.trim() }]);
}

export async function setVisible(id: string, visible: boolean): Promise<void> {
  await runCommands([{ type: 'setVisible', nodeId: id, visible }]);
}

export async function setLocked(id: string, locked: boolean): Promise<void> {
  await runCommands([{ type: 'setLocked', nodeId: id, locked }]);
}

export async function reparentNode(id: string, parentId: string | null): Promise<void> {
  if (id === parentId) return;
  await runCommands([{ type: 'reparentNode', nodeId: id, newParentId: parentId }]);
}

export async function setTransform(nodeId: string, transform: Transform, coalesceKey?: string): Promise<void> {
  await runCommands([{ type: 'setTransform', nodeId, transform }], { coalesceKey: coalesceKey ?? null });
}

/**
 * Commit a gizmo gesture as one Command Bus transaction. Every selected node's
 * final transform is a `setTransform` command in the same batch, so one drag
 * is one Diff and one Undo step.
 */
export async function applyTransformBatch(
  updates: { nodeId: string; transform: Transform }[],
  coalesceKey?: string
): Promise<boolean> {
  if (!updates.length) return true;
  return runCommands(
    updates.map((u) => ({ type: 'setTransform', nodeId: u.nodeId, transform: u.transform })),
    { coalesceKey: coalesceKey ?? null }
  );
}

export async function setTags(nodeId: string, tags: string[]): Promise<void> {
  await runCommands([{ type: 'setTags', nodeId, tags }]);
}

export async function setComponentField(
  nodeId: string,
  componentType: string,
  field: string,
  value: unknown,
  coalesceKey?: string
): Promise<void> {
  await runCommands(
    [{ type: 'setComponentField', nodeId, componentType, field, value }],
    { coalesceKey: coalesceKey ?? null }
  );
}

export async function addComponent(nodeId: string, type: string): Promise<void> {
  const behaviorId = editor.project?.behaviors[0]?.id ?? '';
  await runCommands([
    { type: 'addComponent', nodeId, component: defaultComponent(type, behaviorId) }
  ]);
}

export async function removeComponent(nodeId: string, componentType: string): Promise<void> {
  await runCommands([{ type: 'removeComponent', nodeId, componentType }]);
}

export async function setPreset(preset: 'weak' | 'balanced' | 'ultra'): Promise<void> {
  await runCommands([{ type: 'setPreset', preset }]);
}

export async function setProjectName(nameFa: string, nameEn: string): Promise<void> {
  await runCommands([{ type: 'setProjectName', nameFa, nameEn }]);
}

export function behaviorSentence(kind: string): { fa: string; en: string } {
  switch (kind) {
    case 'player_move':
      return {
        fa: 'بازیکن با WASD حرکت کنه و با Space بپره',
        en: 'The player moves with WASD and jumps with Space'
      };
    case 'collectible':
      return {
        fa: 'وقتی بازیکن این جسم رو گرفت، یکی به امتیاز اضافه بشه',
        en: 'When the player touches it, add one to the score'
      };
    case 'patrol_enemy':
      return {
        fa: 'دشمن بین دو نقطه گشت بزنه',
        en: 'The enemy patrols between two points'
      };
    case 'moving_platform':
      return {
        fa: 'سکو بین دو نقطه جلو و عقب بره',
        en: 'The platform moves back and forth between two points'
      };
    case 'goal_win':
      return {
        fa: 'وقتی بازیکن به هدف رسید، مرحله تموم بشه',
        en: 'When the player reaches it, win the level'
      };
    case 'respawn_fall':
      return {
        fa: 'اگه بازیکن افتاد، از آخرین نقطهٔ شروع دوباره بلند شه',
        en: 'If the player falls, respawn at the last checkpoint or start'
      };
    case 'checkpoint':
      return {
        fa: 'وقتی بازیکن به اینجا رسید، نقطهٔ شروع عوض بشه',
        en: 'When the player reaches it, move the respawn point here'
      };
    default:
      return { fa: 'رفتار تازه', en: 'New behavior' };
  }
}

export async function addBehaviorCard(kind: string, targetNodeId: string): Promise<void> {
  const sentence = behaviorSentence(kind);
  const behavior: BehaviorDef = {
    id: newId(),
    targetNodeId,
    cardKind: kind,
    params: {},
    sentenceFa: sentence.fa,
    sentenceEn: sentence.en
  };
  await runCommands([{ type: 'addBehaviorCard', behavior }]);
}

export async function removeBehaviorCard(id: string): Promise<void> {
  await runCommands([{ type: 'removeBehaviorCard', behaviorId: id }]);
}
