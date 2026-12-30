import type { Component, Environment, MeshShapeLike, Node, PrefabOverride, Project, Scene, Transform, Vec3 } from './types';
import { cleanVec3 } from './viewport-math';

export interface PreviewShaderGraph {
  id: string;
  preset: string;
  baseColor: string;
  roughness: number;
  metallic: number;
  emission: string;
  emissionStrength: number;
  fresnel: number;
  noiseStrength: number;
  noiseScale: number;
  timeSpeed: number;
  refraction: number;
  alpha: number;
  toon: boolean;
  transparent: boolean;
}

export interface PreviewMaterial {
  color: string;
  roughness: number;
  metalness: number;
  emissive: string;
  emissiveStrength: number;
  textureAssetId: string | null;
  transparency: number;
  uvScale: number;
  shader?: PreviewShaderGraph | null;
}

export interface PreviewGeometry {
  /** Deterministic key for instancing buckets: same key = same geometry buffer. */
  key: string;
  kind: string;
  size?: Vec3;
  radius?: number;
  height?: number;
  triangles: number;
}

export interface PreviewLight {
  lightType: string;
  color: Vec3;
  intensity: number;
  range: number;
  shadows: boolean;
  direction: Vec3;
}

export type MarkerKind =
  | 'camera'
  | 'light'
  | 'spawn'
  | 'checkpoint'
  | 'collectible'
  | 'enemy'
  | 'trigger'
  | 'prop'
  | 'group';

export interface PreviewNode {
  id: string;
  name: string;
  kind: string;
  parentId: string | null;
  visible: boolean;
  locked: boolean;
  transform: Transform;
  geometry: PreviewGeometry | null;
  material: PreviewMaterial | null;
  marker: MarkerKind | null;
  light: PreviewLight | null;
  triangles: number;
}

export interface PreviewEnvironment {
  skyPreset: string;
  skyTop: string;
  skyBottom: string;
  ground: string;
  ambientColor: Vec3;
  ambientEnergy: number;
  fogEnabled: boolean;
  fogColor: string;
  fogDensity: number;
  sunColor: Vec3;
  sunEnergy: number;
  sunDirectionDeg: Vec3;
  exposure: number;
  clouds: boolean;
  stars: boolean;
}

export interface PreviewWater {
  enabled: boolean;
  preset: string;
  level: number;
  size: [number, number];
  position: [number, number, number];
  waveHeight: number;
  shallowColor: string;
  deepColor: string;
  foam: boolean;
  reflection: string;
}
export interface PreviewWeatherFx {
  kind: string;
  enabled: boolean;
  density: number;
  fogDensity: number;
  lightning: boolean;
  phases: number;
}
export interface PreviewDescriptor {
  nodes: PreviewNode[];
  environment: PreviewEnvironment;
  water?: PreviewWater | null;
  weatherFx?: PreviewWeatherFx | null;
  triangles: number;
  meshCount: number;
  lightCount: number;
}

const UNIT = (n: number | undefined, fallback: number): number => {
  const v = Number(n);
  return Number.isFinite(v) && v > 0 ? v : fallback;
};

const vec3 = (input: unknown, fallback: Vec3): Vec3 => {
  if (Array.isArray(input) && input.length >= 3) {
    const out: Vec3 = [Number(input[0]), Number(input[1]), Number(input[2])];
    if (out.every((v) => Number.isFinite(v))) return out;
  }
  return fallback;
};

function rgbToHex(rgb: Vec3): string {
  const byte = (v: number) =>
    Math.max(0, Math.min(255, Math.round(Math.max(0, Math.min(1, Number.isFinite(v) ? v : 0)) * 255)))
      .toString(16)
      .padStart(2, '0');
  return `#${byte(rgb[0])}${byte(rgb[1])}${byte(rgb[2])}`;
}

export const defaultMaterial = (): PreviewMaterial => ({
  color: '#7ec8e3',
  roughness: 0.65,
  metalness: 0.05,
  emissive: '#000000',
  emissiveStrength: 0,
  textureAssetId: null,
  transparency: 0,
  uvScale: 1,
  shader: null
});

export function geometryForShape(raw: Record<string, unknown> | null | undefined): PreviewGeometry {
  const shape = (raw ?? {}) as MeshShapeLike & Record<string, unknown>;
  const kind = String(shape.kind ?? 'box');
  if (kind === 'sphere') {
    const radius = UNIT(shape.radius, 0.5);
    return { key: `sphere:${radius.toFixed(3)}`, kind, radius, triangles: 960 };
  }
  if (kind === 'cylinder') {
    const radius = UNIT(shape.radius, 0.5);
    const height = UNIT(shape.height, 2);
    return {
      key: `cylinder:${radius.toFixed(3)}:${height.toFixed(3)}`,
      kind,
      radius,
      height,
      triangles: 128
    };
  }
  if (kind === 'capsule') {
    const radius = UNIT(shape.radius, 0.35);
    const height = UNIT(shape.height, 1.6);
    return {
      key: `capsule:${radius.toFixed(3)}:${height.toFixed(3)}`,
      kind,
      radius,
      height,
      triangles: 320
    };
  }
  if (kind === 'cone') {
    const radius = UNIT(shape.radius, 0.5);
    const height = UNIT(shape.height, 2);
    return {
      key: `cone:${radius.toFixed(3)}:${height.toFixed(3)}`,
      kind,
      radius,
      height,
      triangles: 96
    };
  }
  const size = vec3(shape.size, [1, 1, 1]);
  const safeSize: Vec3 = [
    UNIT(size[0], 1),
    UNIT(size[1], 1),
    UNIT(size[2], 1)
  ];
  const keyKind = kind === 'plane' || kind === 'ramp' ? kind : 'box';
  return {
    key: `${keyKind}:${safeSize.map((v) => v.toFixed(3)).join(':')}`,
    kind: keyKind,
    size: safeSize,
    triangles: 12
  };
}

export function materialKey(m: PreviewMaterial): string {
  const base = [
    m.color.toLowerCase(),
    m.roughness.toFixed(3),
    m.metalness.toFixed(3),
    m.emissive.toLowerCase(),
    m.emissiveStrength.toFixed(3),
    m.transparency.toFixed(3),
    m.uvScale.toFixed(3),
    m.textureAssetId ?? ''
  ].join('|');
  if (!m.shader) return base;
  const s = m.shader;
  return [
    base,
    'shader',
    s.id,
    s.preset,
    s.baseColor,
    s.roughness.toFixed(3),
    s.metallic.toFixed(3),
    s.emission,
    s.emissionStrength.toFixed(3),
    s.fresnel.toFixed(3),
    s.noiseStrength.toFixed(3),
    s.noiseScale.toFixed(3),
    s.timeSpeed.toFixed(3),
    s.refraction.toFixed(3),
    s.alpha.toFixed(3),
    s.toon ? 'toon' : 'std'
  ].join(':');
}

/** Lightweight mirror of the Rust material graph compiler for live Three.js preview. */
export function compileMaterialGraphPreview(graph: any): PreviewShaderGraph | null {
  if (!graph || !Array.isArray(graph.nodes)) return null;
  const outNode = graph.nodes.find((n: any) => n.kind === 'output');
  if (!outNode) return null;
  const edgeTo = (pin: string) => {
    const e = (graph.edges ?? []).find((x: any) => x.to === outNode.id && x.toPin === pin);
    return e ? graph.nodes.find((n: any) => n.id === e.from) : null;
  };
  const colorSrc = edgeTo('baseColor');
  const roughSrc = edgeTo('roughness');
  const metalSrc = edgeTo('metallic');
  const emSrc = edgeTo('emission');
  const emStrSrc = edgeTo('emissionStrength');
  const fresSrc = edgeTo('fresnel');
  const noiseSrc = edgeTo('noise');
  const timeSrc = edgeTo('time');
  const refSrc = edgeTo('refraction');
  const baseColor = colorSrc && colorSrc.kind === 'color' && typeof colorSrc.color === 'string' ? colorSrc.color : '#cccccc';
  const emission = emSrc && typeof emSrc.color === 'string' ? emSrc.color : '#000000';
  const emissionStrength = emStrSrc ? Number(emStrSrc.strength ?? 0) : emSrc ? Number(emSrc.strength ?? 0) : 0;
  const roughness = roughSrc ? Number(roughSrc.value ?? 0.5) : 0.5;
  const metallic = metalSrc ? Number(metalSrc.value ?? 0) : 0;
  const fresnel = fresSrc ? Number(fresSrc.strength ?? 0) : 0;
  const noiseStrength = noiseSrc ? Number(noiseSrc.strength ?? 0) : 0;
  const noiseScale = noiseSrc && Number(noiseSrc.scale) > 0 ? Number(noiseSrc.scale) : 2;
  const timeSpeed = timeSrc ? Number(timeSrc.speed ?? 0) : 0;
  const refraction = refSrc ? Math.max(0, Math.min(1, Number(refSrc.strength ?? 0))) : 0;
  const transparent = refraction > 0 || graph.presetId === 'glass';
  const alpha = transparent ? 1 - Math.min(0.75, refraction * 0.65) : 1;
  return {
    id: String(graph.id ?? ''),
    preset: String(graph.presetId ?? ''),
    baseColor,
    roughness: Math.max(0, Math.min(1, roughness)),
    metallic: Math.max(0, Math.min(1, metallic)),
    emission,
    emissionStrength,
    fresnel,
    noiseStrength,
    noiseScale,
    timeSpeed,
    refraction,
    alpha,
    toon: graph.presetId === 'toon',
    transparent
  };
}

function materialFromComponent(c: Component | undefined, graph: any = null): PreviewMaterial {
  if (!c) return defaultMaterial();
  const base = defaultMaterial();
  const shader = graph ? compileMaterialGraphPreview(graph) : null;
  return {
    shader,
    color: typeof c.color === 'string' ? c.color : base.color,
    roughness: Number.isFinite(Number(c.roughness)) ? Number(c.roughness) : base.roughness,
    metalness: Number.isFinite(Number(c.metalness)) ? Number(c.metalness) : base.metalness,
    emissive: typeof c.emissive === 'string' ? c.emissive : base.emissive,
    emissiveStrength: Number.isFinite(Number(c.emissiveStrength)) ? Number(c.emissiveStrength) : 0,
    textureAssetId:
      typeof c.textureAssetId === 'string' && c.textureAssetId ? c.textureAssetId : null,
    transparency: Number.isFinite(Number(c.transparency)) ? Number(c.transparency) : 0,
    uvScale: UNIT(Number(c.uvScale), 1)
  };
}

function lightFromComponent(c: Component | undefined): PreviewLight | null {
  if (!c) return null;
  return {
    lightType: String(c.lightType ?? 'omni'),
    color: vec3(c.color, [1, 1, 1]),
    intensity: Number.isFinite(Number(c.intensity)) ? Number(c.intensity) : 1,
    range: UNIT(Number(c.range), 16),
    shadows: Boolean(c.shadows),
    direction: vec3(c.direction, [-50, -35, 0])
  };
}

function markerForKind(kind: string): MarkerKind | null {
  switch (kind) {
    case 'camera':
      return 'camera';
    case 'light':
      return 'light';
    case 'spawn':
      return 'spawn';
    case 'checkpoint':
      return 'checkpoint';
    case 'collectible':
      return 'collectible';
    case 'enemy':
      return 'enemy';
    case 'trigger':
      return 'trigger';
    case 'prop':
      return 'prop';
    default:
      return null;
  }
}

export function descriptorForNode(node: Node, materialGraphs?: any): PreviewNode {
  const mesh = node.components.find((c) => c.type === 'mesh');
  const material = node.components.find((c) => c.type === 'material');
  const assignment = materialGraphs?.assignments?.find((a: any) => a.nodeId === node.id);
  const graph = assignment ? materialGraphs?.graphs?.find((g: any) => g.id === assignment.graphId) : null;
  const lightComp = node.components.find((c) => c.type === 'light');
  const geometry = mesh ? geometryForShape(mesh.shape as Record<string, unknown>) : null;
  const light = lightFromComponent(lightComp);
  const marker = geometry ? null : light ? 'light' : markerForKind(node.kind);
  return {
    id: node.id,
    name: node.name,
    kind: node.kind,
    parentId: node.parentId,
    visible: node.visible,
    locked: node.locked,
    transform: {
      position: cleanVec3(node.transform.position),
      rotationEulerDeg: cleanVec3(node.transform.rotationEulerDeg),
      scale: cleanVec3(node.transform.scale)
    },
    geometry,
    material: geometry ? materialFromComponent(material, graph) : material ? materialFromComponent(material, graph) : null,
    marker,
    light,
    triangles: geometry ? geometry.triangles : 0
  };
}

export function environmentToPreview(env: Environment | undefined): PreviewEnvironment {
  const e = env ?? ({} as Environment);
  return {
    skyPreset: String(e.skyPreset ?? 'day'),
    skyTop: rgbToHex(vec3(e.skyTopColor, [0.28, 0.55, 0.85])),
    skyBottom: rgbToHex(vec3(e.skyBottomColor, [0.85, 0.92, 1])),
    ground: rgbToHex(vec3(e.groundColor, [0.32, 0.44, 0.36])),
    ambientColor: vec3(e.ambientColor, [0.62, 0.72, 0.9]),
    ambientEnergy: Number.isFinite(Number(e.ambientEnergy)) ? Number(e.ambientEnergy) : 0.45,
    fogEnabled: Boolean(e.fogEnabled),
    fogColor: rgbToHex(vec3(e.fogColor, [0.76, 0.84, 0.92])),
    fogDensity: Number.isFinite(Number(e.fogDensity)) ? Number(e.fogDensity) : 0.008,
    sunColor: vec3(e.sunColor, [1, 0.94, 0.82]),
    sunEnergy: Number.isFinite(Number(e.sunEnergy)) ? Number(e.sunEnergy) : 1.15,
    sunDirectionDeg: vec3(e.sunDirectionDeg, [-50, -35, 0]),
    exposure: Number.isFinite(Number(e.exposure)) ? Number(e.exposure) : 1,
    clouds: Boolean(e.clouds),
    stars: Boolean(e.stars)
  };
}

/**
 * Pure IR -> preview descriptor. Rendering is a function of this descriptor
 * plus camera/selection/editor state, so the same IR always produces the same
 * scene graph (asserted by the golden test).
 */
function cloneNodeShallow(n: Node): Node {
  return {
    ...n,
    transform: {
      position: [...n.transform.position] as Vec3,
      rotationEulerDeg: [...n.transform.rotationEulerDeg] as Vec3,
      scale: [...n.transform.scale] as Vec3
    },
    components: n.components.map((c) => ({ ...c })),
    tags: [...n.tags]
  };
}

function applyPreviewOverride(node: Node, field: string, value: unknown): void {
  if (field === 'name' && typeof value === 'string') node.name = value;
  else if (field === 'visible' && typeof value === 'boolean') node.visible = value;
  else if (field === 'locked' && typeof value === 'boolean') node.locked = value;
  else if (field === 'tags' && Array.isArray(value)) node.tags = value.map(String);
  else if (field === 'transform.position' && Array.isArray(value) && value.length === 3) {
    node.transform.position = value.map(Number) as Vec3;
  } else if (field === 'transform.rotationEulerDeg' && Array.isArray(value) && value.length === 3) {
    node.transform.rotationEulerDeg = value.map(Number) as Vec3;
  } else if (field === 'transform.scale' && Array.isArray(value) && value.length === 3) {
    node.transform.scale = value.map(Number) as Vec3;
  } else {
    const [compType, key] = field.split('.');
    const comp = node.components.find((c) => c.type === compType);
    if (!comp || !key) return;
    if (compType === 'mesh') {
      const shape = (comp.shape ?? {}) as Record<string, unknown>;
      if (key === 'size' && Array.isArray(value) && value.length === 3) {
        comp.shape = { ...shape, size: value.map(Number) };
      } else if ((key === 'radius' || key === 'height') && typeof value === 'number') {
        comp.shape = { ...shape, [key]: value };
      }
    } else {
      comp[key] = value;
    }
  }
}

/**
 * Expand prefab instances into virtual child nodes with overrides applied.
 * Instance group nodes stay in the list; children get ids `instance:local`
 * and parentId pointing at their instance (nested: `outer:inner:local`).
 */
export function expandSceneNodes(scene: Scene, project?: Project | null): Node[] {
  const prefabs = project?.prefabs ?? [];
  if (!prefabs.length) return scene.nodes;
  const byId = new Map(prefabs.map((p) => [p.id, p]));
  const out: Node[] = [];
  const expand = (nodes: Node[], parentPrefix: string | null, prefix: string, depth: number) => {
    if (depth > 8) return;
    const full = (id: string) => (prefix ? `${prefix}${id}` : id);
    for (const node of nodes) {
      const clone = cloneNodeShallow(node);
      clone.id = full(node.id);
      clone.parentId = node.parentId ? full(node.parentId) : parentPrefix;
      out.push(clone);
      const inst = node.components.find((c) => c.type === 'prefabInstance');
      if (!inst) continue;
      const prefab = byId.get(String(inst.prefabId ?? ''));
      if (!prefab) continue;
      const children = prefab.nodes.map(cloneNodeShallow);
      const overrides = (inst.overrides ?? []) as PrefabOverride[];
      for (const ov of overrides) {
        const target = children.find((n) => n.id === ov.nodeId);
        if (target) applyPreviewOverride(target, ov.field, ov.value);
      }
      expand(children, clone.id, `${clone.id}:`, depth + 1);
    }
  };
  expand(scene.nodes, null, '', 0);
  return out;
}

export function waterToPreview(dyn: any): PreviewWater | null {
  const w = dyn?.water;
  if (!w?.enabled) return null;
  const sz = Array.isArray(w.size) && w.size.length >= 2 ? [Number(w.size[0]) || 24, Number(w.size[1]) || 18] as [number, number] : [24, 18] as [number, number];
  const pos = Array.isArray(w.position) && w.position.length >= 3 ? [Number(w.position[0]) || 0, Number(w.position[1]) || 0, Number(w.position[2]) || 0] as [number, number, number] : [0, 0, 0] as [number, number, number];
  return {
    enabled: true,
    preset: String(w.preset ?? 'lake'),
    level: Number(w.level) || 0,
    size: sz,
    position: pos,
    waveHeight: Number(w.waveHeight) || 0.2,
    shallowColor: String(w.shallowColor ?? '#2f8fb8'),
    deepColor: String(w.deepColor ?? '#0b3d5c'),
    foam: Boolean(w.foam),
    reflection: String(w.reflection ?? 'probe')
  };
}
export function weatherToPreview(dyn: any, weather: any): PreviewWeatherFx | null {
  const kind = String(weather?.kind ?? 'clear');
  const enabled = Boolean(weather?.enabled);
  const phases = Array.isArray(dyn?.schedule?.phases) ? dyn.schedule.phases.length : 0;
  if (!enabled && phases === 0 && !dyn?.schedule?.lightning) return null;
  return {
    kind: enabled ? kind : 'clear',
    enabled,
    density: Number(weather?.density) || 0.5,
    fogDensity: Number(weather?.fogDensity) || 0.01,
    lightning: Boolean(dyn?.schedule?.lightning),
    phases
  };
}
export function buildPreviewDescriptor(scene: Scene | null | undefined, materialGraphs?: any, environmentDynamics?: any, weather?: any): PreviewDescriptor {
  if (!scene) {
    return {
      nodes: [],
      environment: environmentToPreview(undefined),
      water: null,
      weatherFx: null,
      triangles: 0,
      meshCount: 0,
      lightCount: 0
    };
  }
  const nodes = scene.nodes.map((n) => descriptorForNode(n, materialGraphs));
  let triangles = 0;
  let meshCount = 0;
  let lightCount = 0;
  for (const n of nodes) {
    if (n.geometry) {
      meshCount++;
      triangles += n.triangles;
    }
    if (n.light) lightCount++;
  }
  return {
    nodes,
    environment: environmentToPreview(scene.environment),
    water: waterToPreview(environmentDynamics),
    weatherFx: weatherToPreview(environmentDynamics, weather),
    triangles,
    meshCount,
    lightCount
  };
}

export interface InstanceBucketPlan {
  key: string;
  geometryKey: string;
  materialKey: string;
  ids: string[];
}

export const INSTANCE_THRESHOLD = 16;

/**
 * Decide which repeated mesh geometry+material groups become InstancedMesh
 * buckets. Pure data so the golden/bench tests can check 5k-entity scenes
 * without WebGL: identical meshes collapse to a handful of draw calls.
 */
export function planInstanceBuckets(
  descriptor: PreviewDescriptor,
  threshold = INSTANCE_THRESHOLD
): Map<string, InstanceBucketPlan> {
  const all = new Map<string, InstanceBucketPlan>();
  for (const node of descriptor.nodes) {
    if (!node.geometry || !node.material) continue;
    const mKey = materialKey(node.material);
    const key = `${node.geometry.key}|${mKey}`;
    let bucket = all.get(key);
    if (!bucket) {
      bucket = { key, geometryKey: node.geometry.key, materialKey: mKey, ids: [] };
      all.set(key, bucket);
    }
    bucket.ids.push(node.id);
  }
  const out = new Map<string, InstanceBucketPlan>();
  for (const [key, bucket] of all) {
    if (bucket.ids.length >= threshold) out.set(key, bucket);
  }
  return out;
}

export interface LocalBounds {
  min: Vec3;
  max: Vec3;
}

/** Local-space AABB for picking, selection outlines and framing. */
export function localBoundsForPreviewNode(node: PreviewNode): LocalBounds {
  const g = node.geometry;
  if (g) {
    if (g.kind === 'sphere') {
      const r = g.radius ?? 0.5;
      return { min: [-r, -r, -r], max: [r, r, r] };
    }
    if (g.kind === 'cylinder' || g.kind === 'cone') {
      const r = g.radius ?? 0.5;
      const h = g.height ?? 2;
      return { min: [-r, -h / 2, -r], max: [r, h / 2, r] };
    }
    if (g.kind === 'capsule') {
      const r = g.radius ?? 0.35;
      const h = g.height ?? 1.6;
      return { min: [-r, -h / 2, -r], max: [r, h / 2, r] };
    }
    const s = g.size ?? [1, 1, 1];
    const hx = Math.max(0.05, s[0] / 2);
    const hy = Math.max(0.05, s[1] / 2);
    const hz = Math.max(0.05, s[2] / 2);
    if (g.kind === 'plane') return { min: [-hx, -0.03, -hz], max: [hx, 0.03, hz] };
    return { min: [-hx, -hy, -hz], max: [hx, hy, hz] };
  }
  const size = node.marker ? 0.4 : 0.3;
  return { min: [-size, -size, -size], max: [size, size, size] };
}
