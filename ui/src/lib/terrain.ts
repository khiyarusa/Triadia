import type { TerrainLayer, TerrainScatter } from './types';

export interface TerrainBudget {
  preset: string;
  authoredResolution: number;
  effectiveResolution: number;
  triangles: number;
  maxTriangles: number;
  textureBytes: number;
  maxTextureBytes: number;
  trianglesOver: boolean;
  textureOver: boolean;
}

export interface TerrainBudgetWarning {
  messageFa: string;
  messageEn: string;
}

export interface TerrainResponse {
  sceneId: string;
  terrain: {
    resolution: number;
    effectiveResolution: number;
    size: [number, number];
    heightScale: number;
    seed: number;
    layers: TerrainLayer[];
    scatter: TerrainScatter;
    heightsBase64: string;
    splatBase64: string;
    holesBase64: string;
    layersCount: number;
    heightHash: string;
    splatHash: string;
    holesHash: string;
    budget: TerrainBudget;
    budgetWarnings: TerrainBudgetWarning[];
    scatterPreview: { grass: number; rock: number };
    navWalkableHint: number;
  } | null;
}

export interface DecodedTerrain {
  sceneId: string;
  resolution: number;
  effectiveResolution: number;
  size: [number, number];
  heightScale: number;
  seed: number;
  layers: TerrainLayer[];
  layerCount: number;
  scatter: TerrainScatter;
  heights: Float32Array;
  splat: Uint8Array;
  holes: Uint8Array;
  heightHash: string;
  splatHash: string;
  holesHash: string;
  budget: TerrainBudget;
  budgetWarnings: TerrainBudgetWarning[];
  scatterPreview: { grass: number; rock: number };
}

export function base64ToBytes(b64: string): Uint8Array {
  if (typeof atob === 'function') {
    const bin = atob(b64 || '');
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  }
  return new Uint8Array(0);
}

export function decodeTerrain(raw: TerrainResponse): DecodedTerrain | null {
  const t = raw?.terrain;
  if (!t) return null;
  const hb = base64ToBytes(t.heightsBase64);
  const count = Math.floor(hb.length / 4);
  const heights = new Float32Array(count);
  const view = new DataView(hb.buffer, hb.byteOffset, hb.byteLength);
  for (let i = 0; i < count; i++) heights[i] = view.getFloat32(i * 4, true);
  return {
    sceneId: raw.sceneId,
    resolution: t.resolution,
    effectiveResolution: t.effectiveResolution,
    size: t.size,
    heightScale: t.heightScale,
    seed: t.seed,
    layers: t.layers,
    layerCount: t.layersCount,
    scatter: t.scatter,
    heights,
    splat: base64ToBytes(t.splatBase64),
    holes: base64ToBytes(t.holesBase64),
    heightHash: t.heightHash,
    splatHash: t.splatHash,
    holesHash: t.holesHash,
    budget: t.budget,
    budgetWarnings: t.budgetWarnings ?? [],
    scatterPreview: t.scatterPreview ?? { grass: 0, rock: 0 }
  };
}

/** Deterministic local sampling used by the brush cursor / panel readouts. */
export function sampleHeight(terrain: DecodedTerrain, x: number, z: number): number {
  const res = terrain.resolution;
  if (res < 2 || terrain.heights.length < res * res) return 0;
  const u = Math.max(0, Math.min(1, x / terrain.size[0] + 0.5)) * (res - 1);
  const v = Math.max(0, Math.min(1, z / terrain.size[1] + 0.5)) * (res - 1);
  const x0 = Math.floor(u);
  const z0 = Math.floor(v);
  const x1 = Math.min(x0 + 1, res - 1);
  const z1 = Math.min(z0 + 1, res - 1);
  const tx = u - x0;
  const tz = v - z0;
  const g = (ix: number, iz: number) => terrain.heights[iz * res + ix] * terrain.heightScale;
  const a = g(x0, z0) * (1 - tx) + g(x1, z0) * tx;
  const b = g(x0, z1) * (1 - tx) + g(x1, z1) * tx;
  return a * (1 - tz) + b * tz;
}
