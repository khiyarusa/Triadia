import { Euler, Matrix4, Quaternion, Vector3 } from 'three';
import type { Node, Transform, Vec3 } from './types';

export type ViewMode = 'persp' | 'top' | 'front' | 'side';
export type ViewportTool = 'select' | 'move' | 'rotate' | 'scale';
export type AxisLock = 'all' | 'x' | 'y' | 'z';

export type PresetName = 'weak' | 'balanced' | 'ultra';

export type TransformableNode = Pick<Node, 'id' | 'parentId' | 'transform'>;

export interface CameraState {
  mode: ViewMode;
  target: Vec3;
  yawDeg: number;
  pitchDeg: number;
  distance: number;
}

export interface Viewpoint {
  id: string;
  name: string;
  mode: ViewMode;
  target: Vec3;
  yawDeg: number;
  pitchDeg: number;
  distance: number;
}

export interface ViewportQuality {
  preset: PresetName;
  shadows: boolean;
  shadowMapSize: number;
  renderScale: number;
  maxDpr: number;
  maxLights: number;
  targetFps: number;
  antialias: boolean;
}

export const FOV_DEG = 50;
/** Godot's default rotation order for rotation_euler_deg is YXZ. */
export const EULER_ORDER = 'YXZ' as const;

export const GRAPHICS_BUDGETS: Record<
  PresetName,
  { maxLights: number; maxTexture: number; maxTriangles: number; maxDrawCalls: number; maxParticles: number }
> = {
  weak: { maxLights: 4, maxTexture: 512, maxTriangles: 250000, maxDrawCalls: 120, maxParticles: 500 },
  balanced: { maxLights: 8, maxTexture: 1024, maxTriangles: 750000, maxDrawCalls: 300, maxParticles: 2000 },
  ultra: { maxLights: 16, maxTexture: 2048, maxTriangles: 2500000, maxDrawCalls: 800, maxParticles: 8000 }
};

export function degToRad(deg: number): number {
  return (deg * Math.PI) / 180;
}

export function radToDeg(rad: number): number {
  return (rad * 180) / Math.PI;
}

export function cleanZero(value: number, digits = 5): number {
  const factor = 10 ** digits;
  const rounded = Math.round(value * factor) / factor;
  return Object.is(rounded, -0) || Math.abs(rounded) < 1e-9 ? 0 : rounded;
}

export function cleanVec3(v: Vec3, digits = 5): Vec3 {
  return [cleanZero(v[0], digits), cleanZero(v[1], digits), cleanZero(v[2], digits)];
}

export function snapScalar(value: number, step: number, enabled = true): number {
  if (!enabled || !(step > 0) || !Number.isFinite(value)) return value;
  return cleanZero(Math.round(value / step) * step);
}

export function snapAngleDeg(deg: number, step = 15, enabled = true): number {
  if (!enabled || !(step > 0) || !Number.isFinite(deg)) return deg;
  return cleanZero(Math.round(deg / step) * step);
}

export function snapPosition(pos: Vec3, grid: number, enabled = true): Vec3 {
  if (!enabled || !(grid > 0)) return [...pos] as Vec3;
  return [
    snapScalar(pos[0], grid, true),
    snapScalar(pos[1], grid, true),
    snapScalar(pos[2], grid, true)
  ];
}

export function applyAxisConstraint(delta: Vec3, lock: AxisLock): Vec3 {
  if (lock === 'all') return [delta[0], delta[1], delta[2]];
  if (lock === 'x') return [delta[0], 0, 0];
  if (lock === 'y') return [0, delta[1], 0];
  return [0, 0, delta[2]];
}

export function transformMatrix(t: Transform): Matrix4 {
  const pos = new Vector3(t.position[0], t.position[1], t.position[2]);
  const quat = new Quaternion().setFromEuler(
    new Euler(
      degToRad(t.rotationEulerDeg[0]),
      degToRad(t.rotationEulerDeg[1]),
      degToRad(t.rotationEulerDeg[2]),
      EULER_ORDER
    )
  );
  const scale = new Vector3(t.scale[0], t.scale[1], t.scale[2]);
  return new Matrix4().compose(pos, quat, scale);
}

export function matrixToTransform(m: Matrix4): Transform {
  const pos = new Vector3();
  const quat = new Quaternion();
  const scale = new Vector3();
  m.decompose(pos, quat, scale);
  const euler = new Euler().setFromQuaternion(quat, EULER_ORDER);
  return {
    position: cleanVec3([pos.x, pos.y, pos.z]),
    rotationEulerDeg: cleanVec3([radToDeg(euler.x), radToDeg(euler.y), radToDeg(euler.z)]),
    scale: cleanVec3([scale.x, scale.y, scale.z])
  };
}

export function roundTransform(t: Transform, digits = 4): Transform {
  return {
    position: cleanVec3(t.position, digits),
    rotationEulerDeg: cleanVec3(t.rotationEulerDeg, digits),
    scale: cleanVec3(t.scale, digits)
  };
}

/**
 * Compose local transforms into world matrices, following `parentId`.
 * Unknown parents and cycles are treated as roots so malformed input never
 * hangs the viewport; the IR validator reports those separately.
 */
export function computeWorldMatrices(
  nodes: TransformableNode[],
  overrides?: Map<string, Transform>
): Map<string, Matrix4> {
  const byId = new Map<string, TransformableNode>();
  for (const n of nodes) byId.set(n.id, n);
  const out = new Map<string, Matrix4>();
  const visiting = new Set<string>();

  const visit = (id: string): Matrix4 => {
    const cached = out.get(id);
    if (cached) return cached;
    const node = byId.get(id);
    if (!node || visiting.has(id)) return new Matrix4();
    visiting.add(id);
    const local = overrides?.get(id) ?? node.transform;
    const localM = transformMatrix(local);
    const parent = node.parentId && byId.has(node.parentId) ? visit(node.parentId) : new Matrix4();
    const world = parent.clone().multiply(localM);
    visiting.delete(id);
    out.set(id, world);
    return world;
  };

  for (const n of nodes) visit(n.id);
  return out;
}

/**
 * Apply a world-space delta matrix (as produced by dragging the multi-select
 * pivot) to the local transforms of the selected nodes. Preserves per-object
 * offsets because every node's world matrix is pre-multiplied by the same
 * delta around the pivot.
 */
export function applyWorldDelta(
  nodes: TransformableNode[],
  selectedIds: string[],
  deltaWorld: Matrix4,
  baseTransforms?: Map<string, Transform>
): Map<string, Transform> {
  const selected = new Set(selectedIds);
  const byId = new Map<string, TransformableNode>();
  for (const n of nodes) byId.set(n.id, n);
  const worlds = computeWorldMatrices(nodes, baseTransforms);
  const out = new Map<string, Transform>();

  // If an ancestor is also selected, the parent's delta already carries the
  // child; transforming both would double-apply the gesture.
  const hasSelectedAncestor = (node: TransformableNode): boolean => {
    const seen = new Set<string>();
    let parentId = node.parentId;
    while (parentId && byId.has(parentId) && !seen.has(parentId)) {
      if (selected.has(parentId)) return true;
      seen.add(parentId);
      parentId = byId.get(parentId)?.parentId ?? null;
    }
    return false;
  };

  for (const node of nodes) {
    if (!selected.has(node.id) || hasSelectedAncestor(node)) continue;
    const worldM = worlds.get(node.id)?.clone() ?? transformMatrix(node.transform);
    const parentM =
      node.parentId && byId.has(node.parentId)
        ? worlds.get(node.parentId)?.clone() ?? new Matrix4()
        : new Matrix4();
    const nextWorld = deltaWorld.clone().multiply(worldM);
    const nextLocal = parentM.clone().invert().multiply(nextWorld);
    out.set(node.id, matrixToTransform(nextLocal));
  }
  return out;
}

export interface Aabb {
  min: Vec3;
  max: Vec3;
}

export interface PickItem {
  id: string;
  min: Vec3;
  max: Vec3;
}

interface PickBvhNode {
  min: Vec3;
  max: Vec3;
  left: PickBvhNode | null;
  right: PickBvhNode | null;
  items: number[];
}

function unionAabb(items: PickItem[], indices: number[]): Aabb {
  const min: Vec3 = [Infinity, Infinity, Infinity];
  const max: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (const i of indices) {
    const it = items[i];
    for (let a = 0; a < 3; a++) {
      if (it.min[a] < min[a]) min[a] = it.min[a];
      if (it.max[a] > max[a]) max[a] = it.max[a];
    }
  }
  return { min, max };
}

function buildPickBvhNode(items: PickItem[], indices: number[], depth = 0): PickBvhNode | null {
  if (indices.length === 0) return null;
  const bound = unionAabb(items, indices);
  if (indices.length <= 8 || depth > 24) {
    return { ...bound, left: null, right: null, items: indices };
  }
  let axis = 0;
  let span = -1;
  for (let a = 0; a < 3; a++) {
    const s = bound.max[a] - bound.min[a];
    if (s > span) {
      span = s;
      axis = a;
    }
  }
  const centerOf = (i: number) => (items[i].min[axis] + items[i].max[axis]) * 0.5;
  const sorted = [...indices].sort((a, b) => centerOf(a) - centerOf(b) || a - b);
  const mid = Math.floor(sorted.length / 2);
  return {
    ...bound,
    left: buildPickBvhNode(items, sorted.slice(0, mid), depth + 1),
    right: buildPickBvhNode(items, sorted.slice(mid), depth + 1),
    items: []
  };
}

export interface PickBvh {
  items: PickItem[];
  root: PickBvhNode | null;
}

/** Bounding-volume hierarchy over entity AABBs for fast viewport picking. */
export function buildPickBvh(items: PickItem[]): PickBvh {
  const clean = items.filter((it) => it.min.every(Number.isFinite) && it.max.every(Number.isFinite));
  return { items: clean, root: buildPickBvhNode(clean, clean.map((_, i) => i)) };
}

export interface Ray {
  origin: Vec3;
  dir: Vec3;
}

function rayIntersectsAabb(ray: Ray, min: Vec3, max: Vec3): number | null {
  let tmin = -Infinity;
  let tmax = Infinity;
  for (let a = 0; a < 3; a++) {
    const o = ray.origin[a];
    const d = ray.dir[a];
    if (Math.abs(d) < 1e-12) {
      if (o < min[a] || o > max[a]) return null;
      continue;
    }
    let t1 = (min[a] - o) / d;
    let t2 = (max[a] - o) / d;
    if (t1 > t2) [t1, t2] = [t2, t1];
    if (t1 > tmin) tmin = t1;
    if (t2 < tmax) tmax = t2;
    if (tmin > tmax) return null;
  }
  if (tmax < 0) return null;
  return tmin >= 0 ? tmin : tmax;
}

export function raycastPickBvh(bvh: PickBvh, ray: Ray): string | null {
  if (!bvh.root) return null;
  let bestT = Infinity;
  let bestId: string | null = null;
  const stack: PickBvhNode[] = [bvh.root];
  while (stack.length) {
    const node = stack.pop()!;
    const boxT = rayIntersectsAabb(ray, node.min, node.max);
    if (boxT === null || boxT > bestT) continue;
    if (node.items.length) {
      for (const idx of node.items) {
        const item = bvh.items[idx];
        const t = rayIntersectsAabb(ray, item.min, item.max);
        if (t !== null && t < bestT) {
          bestT = t;
          bestId = item.id;
        }
      }
    } else {
      if (node.left) stack.push(node.left);
      if (node.right) stack.push(node.right);
    }
  }
  return bestId;
}

/** Transform a local AABB by a world matrix; returns axis-aligned world bounds. */
export function transformBounds(min: Vec3, max: Vec3, world: Matrix4): Aabb {
  const corners: Vec3[] = [];
  for (const x of [min[0], max[0]]) {
    for (const y of [min[1], max[1]]) {
      for (const z of [min[2], max[2]]) corners.push([x, y, z]);
    }
  }
  const outMin: Vec3 = [Infinity, Infinity, Infinity];
  const outMax: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (const c of corners) {
    const v = new Vector3(c[0], c[1], c[2]).applyMatrix4(world);
    if (v.x < outMin[0]) outMin[0] = v.x;
    if (v.y < outMin[1]) outMin[1] = v.y;
    if (v.z < outMin[2]) outMin[2] = v.z;
    if (v.x > outMax[0]) outMax[0] = v.x;
    if (v.y > outMax[1]) outMax[1] = v.y;
    if (v.z > outMax[2]) outMax[2] = v.z;
  }
  return { min: outMin, max: outMax };
}

export function centroidOf(points: Vec3[]): Vec3 {
  if (points.length === 0) return [0, 0, 0];
  let x = 0;
  let y = 0;
  let z = 0;
  for (const p of points) {
    x += p[0];
    y += p[1];
    z += p[2];
  }
  const n = points.length;
  return [cleanZero(x / n), cleanZero(y / n), cleanZero(z / n)];
}

export function orbitPosition(state: CameraState): Vec3 {
  const pitch = Math.max(-89.5, Math.min(89.9, state.pitchDeg));
  const yaw = degToRad(state.yawDeg);
  const pitchRad = degToRad(pitch);
  const horizontal = Math.cos(pitchRad) * state.distance;
  return [
    cleanZero(state.target[0] + Math.sin(yaw) * horizontal),
    cleanZero(state.target[1] + Math.sin(pitchRad) * state.distance),
    cleanZero(state.target[2] + Math.cos(yaw) * horizontal)
  ];
}

export function defaultCameraState(mode: ViewMode = 'persp'): CameraState {
  const target: Vec3 = [0, 1.2, 0];
  switch (mode) {
    case 'top':
      return { mode, target, yawDeg: 0, pitchDeg: 90, distance: 26 };
    case 'front':
      return { mode, target, yawDeg: 0, pitchDeg: 0, distance: 24 };
    case 'side':
      return { mode, target, yawDeg: 90, pitchDeg: 0, distance: 24 };
    default:
      return { mode: 'persp', target, yawDeg: 38, pitchDeg: 28, distance: 24 };
  }
}

export function distanceForRadius(radius: number, fovDeg = FOV_DEG): number {
  const safe = Math.max(1.5, radius);
  return cleanZero((safe / Math.sin(degToRad(fovDeg) / 2)) * 1.15);
}

export function qualityForPreset(preset: PresetName, weakUi = false): ViewportQuality {
  if (weakUi || preset === 'weak') {
    return {
      preset,
      shadows: false,
      shadowMapSize: 512,
      renderScale: 0.75,
      maxDpr: 1,
      maxLights: 4,
      targetFps: 30,
      antialias: false
    };
  }
  if (preset === 'ultra') {
    return {
      preset,
      shadows: true,
      shadowMapSize: 2048,
      renderScale: 1,
      maxDpr: 2,
      maxLights: 16,
      targetFps: 60,
      antialias: true
    };
  }
  return {
    preset,
    shadows: true,
    shadowMapSize: 1024,
    renderScale: 1,
    maxDpr: 1.5,
    maxLights: 8,
    targetFps: 60,
    antialias: true
  };
}

export function pointInRect(px: number, py: number, rect: { x: number; y: number; w: number; h: number }): boolean {
  const x0 = Math.min(rect.x, rect.x + rect.w);
  const x1 = Math.max(rect.x, rect.x + rect.w);
  const y0 = Math.min(rect.y, rect.y + rect.h);
  const y1 = Math.max(rect.y, rect.y + rect.h);
  return px >= x0 && px <= x1 && py >= y0 && py <= y1;
}

export interface SnapCandidate {
  id: string;
  point: Vec3;
  kind: 'vertex' | 'edge';
}

/** Collect corners (vertices) and edge midpoints of world-space boxes for vertex/edge snapping. */
export function collectSnapCandidates(
  boxes: { id: string; min: Vec3; max: Vec3 }[]
): SnapCandidate[] {
  const out: SnapCandidate[] = [];
  for (const b of boxes) {
    const xs = [b.min[0], b.max[0]];
    const ys = [b.min[1], b.max[1]];
    const zs = [b.min[2], b.max[2]];
    for (const x of xs) for (const y of ys) for (const z of zs) {
      out.push({ id: b.id, point: [x, y, z], kind: 'vertex' });
    }
    // Edge midpoints along each axis.
    for (const y of ys) for (const z of zs) out.push({ id: b.id, point: [(b.min[0] + b.max[0]) / 2, y, z], kind: 'edge' });
    for (const x of xs) for (const z of zs) out.push({ id: b.id, point: [x, (b.min[1] + b.max[1]) / 2, z], kind: 'edge' });
    for (const x of xs) for (const y of ys) out.push({ id: b.id, point: [x, y, (b.min[2] + b.max[2]) / 2], kind: 'edge' });
  }
  return out;
}

export function nearestSnapCandidate(
  point: Vec3,
  candidates: SnapCandidate[],
  maxDistance: number,
  axis: AxisLock = 'all'
): { point: Vec3; candidate: SnapCandidate } | null {
  let best: { point: Vec3; candidate: SnapCandidate } | null = null;
  let bestDist = maxDistance;
  for (const c of candidates) {
    const dx = axis === 'all' || axis === 'x' ? c.point[0] - point[0] : 0;
    const dy = axis === 'all' || axis === 'y' ? c.point[1] - point[1] : 0;
    const dz = axis === 'all' || axis === 'z' ? c.point[2] - point[2] : 0;
    const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
    if (dist <= bestDist) {
      bestDist = dist;
      best = {
        candidate: c,
        point: [
          axis === 'all' || axis === 'x' ? c.point[0] : point[0],
          axis === 'all' || axis === 'y' ? c.point[1] : point[1],
          axis === 'all' || axis === 'z' ? c.point[2] : point[2]
        ]
      };
    }
  }
  return best;
}

export function boundsCenter(min: Vec3, max: Vec3): Vec3 {
  return [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2];
}

export function boundsRadius(min: Vec3, max: Vec3): number {
  const dx = (max[0] - min[0]) / 2;
  const dy = (max[1] - min[1]) / 2;
  const dz = (max[2] - min[2]) / 2;
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}

export function unionBounds(list: Aabb[]): Aabb | null {
  if (!list.length) return null;
  const min: Vec3 = [Infinity, Infinity, Infinity];
  const max: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (const b of list) {
    for (let i = 0; i < 3; i++) {
      if (b.min[i] < min[i]) min[i] = b.min[i];
      if (b.max[i] > max[i]) max[i] = b.max[i];
    }
  }
  return { min, max };
}
