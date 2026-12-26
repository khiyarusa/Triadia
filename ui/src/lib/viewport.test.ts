import { describe, expect, it } from 'vitest';
import { Matrix4, Quaternion, Vector3 } from 'three';
import {
  GRAPHICS_BUDGETS,
  applyAxisConstraint,
  applyWorldDelta,
  buildPickBvh,
  centroidOf,
  collectSnapCandidates,
  computeWorldMatrices,
  defaultCameraState,
  distanceForRadius,
  matrixToTransform,
  nearestSnapCandidate,
  orbitPosition,
  qualityForPreset,
  raycastPickBvh,
  snapAngleDeg,
  snapPosition,
  snapScalar,
  transformBounds,
  transformMatrix,
  type TransformableNode
} from './viewport-math';
import {
  buildPreviewDescriptor,
  descriptorForNode,
  environmentToPreview,
  materialKey,
  planInstanceBuckets
} from './preview-scene';
import type { Environment, Node, Scene, Transform } from './types';

const node = (id: string, pos: [number, number, number], parentId: string | null = null): TransformableNode => ({
  id,
  parentId,
  transform: { position: pos, rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }
});

const translationDelta = (x: number, y: number, z: number) => new Matrix4().makeTranslation(x, y, z);

describe('viewport snapping and axis constraints', () => {
  it('snaps positions and angles to the configured increments', () => {
    expect(snapScalar(1.26, 0.5)).toBe(1.5);
    expect(Object.is(snapScalar(-0.24, 0.5), 0)).toBe(true);
    expect(snapScalar(1.26, 0.5, false)).toBe(1.26);
    expect(snapAngleDeg(22, 15)).toBe(15);
    expect(snapAngleDeg(23, 15)).toBe(30);
    expect(snapAngleDeg(-0, 15)).toBe(0);
    expect(snapPosition([1.24, 0.26, -0.74], 0.5)).toEqual([1, 0.5, -0.5]);
  });

  it('constrains deltas to one axis', () => {
    expect(applyAxisConstraint([1, 2, 3], 'all')).toEqual([1, 2, 3]);
    expect(applyAxisConstraint([1, 2, 3], 'x')).toEqual([1, 0, 0]);
    expect(applyAxisConstraint([1, 2, 3], 'y')).toEqual([0, 2, 0]);
    expect(applyAxisConstraint([1, 2, 3], 'z')).toEqual([0, 0, 3]);
  });
});

describe('transform math (Godot YXZ euler order)', () => {
  it('round-trips position, rotation and scale through matrices', () => {
    const t: Transform = {
      position: [1.5, -2, 3.25],
      rotationEulerDeg: [15, 30, -45],
      scale: [2, 0.5, 1.5]
    };
    const m = transformMatrix(t);
    const back = matrixToTransform(m);
    expect(back.position).toEqual([1.5, -2, 3.25]);
    expect(back.rotationEulerDeg[0]).toBeCloseTo(15, 3);
    expect(back.rotationEulerDeg[1]).toBeCloseTo(30, 3);
    expect(back.rotationEulerDeg[2]).toBeCloseTo(-45, 3);
    expect(back.scale[0]).toBeCloseTo(2, 4);
    expect(back.scale[1]).toBeCloseTo(0.5, 4);
    expect(back.scale[2]).toBeCloseTo(1.5, 4);
  });

  it('composes parent and child world matrices without hanging on cycles', () => {
    const parent: TransformableNode = {
      id: 'p',
      parentId: null,
      transform: { position: [10, 0, 0], rotationEulerDeg: [0, 90, 0], scale: [1, 1, 1] }
    };
    const child = node('c', [0, 0, 2], 'p');
    const worlds = computeWorldMatrices([parent, child]);
    const pos = new Vector3().setFromMatrixPosition(worlds.get('c')!);
    expect(pos.x).toBeCloseTo(12, 4);
    expect(pos.y).toBeCloseTo(0, 4);
    const cyclic = computeWorldMatrices([
      { id: 'a', parentId: 'b', transform: node('a', [0, 0, 0]).transform },
      { id: 'b', parentId: 'a', transform: node('b', [0, 0, 0]).transform }
    ]);
    expect(cyclic.size).toBe(2);
  });
});

describe('multi-select gizmo delta', () => {
  it('moves every selected node by the same world delta and preserves offsets', () => {
    const nodes = [node('a', [0, 0, 0]), node('b', [4, 0, 0]), node('c', [0, 0, 5])];
    const updates = applyWorldDelta(nodes, ['a', 'b'], translationDelta(1, 2, 3));
    expect(updates.get('a')?.position).toEqual([1, 2, 3]);
    expect(updates.get('b')?.position).toEqual([5, 2, 3]);
    expect(updates.has('c')).toBe(false);
  });

  it('rotates around the centroid while keeping relative distances', () => {
    const nodes = [node('a', [-2, 0, 0]), node('b', [2, 0, 0])];
    const center = centroidOf([
      [-2, 0, 0],
      [2, 0, 0]
    ]);
    const pivot = new Vector3(center[0], center[1], center[2]);
    const rot = new Matrix4().makeRotationY(Math.PI / 2);
    const delta = new Matrix4()
      .makeTranslation(pivot.x, pivot.y, pivot.z)
      .multiply(rot)
      .multiply(new Matrix4().makeTranslation(-pivot.x, -pivot.y, -pivot.z));
    const updates = applyWorldDelta(nodes, ['a', 'b'], delta);
    const pa = updates.get('a')!.position;
    const pb = updates.get('b')!.position;
    const dist = Math.hypot(pb[0] - pa[0], pb[2] - pa[2]);
    expect(dist).toBeCloseTo(4, 4);
    expect(pa[2]).toBeCloseTo(2, 4);
    expect(pb[2]).toBeCloseTo(-2, 4);
  });

  it('does not double-apply when both parent and child are selected', () => {
    const nodes: TransformableNode[] = [
      node('p', [2, 0, 0]),
      node('c', [0, 0, 1], 'p')
    ];
    const updates = applyWorldDelta(nodes, ['p', 'c'], translationDelta(5, 0, 0));
    expect(updates.has('p')).toBe(true);
    expect(updates.has('c')).toBe(false);
    expect(updates.get('p')!.position).toEqual([7, 0, 0]);
    const worlds = computeWorldMatrices(nodes, updates);
    const childPos = new Vector3().setFromMatrixPosition(worlds.get('c')!);
    expect(childPos.x).toBeCloseTo(7, 4);
    expect(childPos.z).toBeCloseTo(1, 4);
  });

  it('converts a parented node world delta back to local space', () => {
    const nodes: TransformableNode[] = [
      {
        id: 'p',
        parentId: null,
        transform: { position: [10, 0, 0], rotationEulerDeg: [0, 90, 0], scale: [1, 1, 1] }
      },
      node('c', [0, 0, 2], 'p')
    ];
    const updates = applyWorldDelta(nodes, ['c'], translationDelta(0, 0, 1));
    expect(updates.get('c')!.position[0]).toBeCloseTo(-1, 4);
    expect(updates.get('c')!.position[2]).toBeCloseTo(2, 4);
  });
});

describe('BVH picking and snap candidates', () => {
  it('picks the nearest AABB along the ray', () => {
    const bvh = buildPickBvh([
      { id: 'far', min: [0, -1, 0], max: [1, 1, 1] },
      { id: 'near', min: [0, -1, 5], max: [1, 1, 6] }
    ]);
    expect(raycastPickBvh(bvh, { origin: [0.5, 0, 12], dir: [0, 0, -1] })).toBe('near');
    expect(raycastPickBvh(bvh, { origin: [5, 0, 12], dir: [0, 0, -1] })).toBeNull();
    const many = buildPickBvh(
      Array.from({ length: 256 }, (_, i) => ({
        id: `n${i}`,
        min: [i % 16, 0, Math.floor(i / 16)],
        max: [(i % 16) + 0.8, 1, Math.floor(i / 16) + 0.8]
      }))
    );
    expect(raycastPickBvh(many, { origin: [5.4, 0.5, -5], dir: [0, 0, 1] })).toBe('n5');
  });

  it('collects vertex and edge candidates and snaps within range', () => {
    const boxes = [
      { id: 'a', min: [0, 0, 0] as [number, number, number], max: [2, 2, 2] as [number, number, number] }
    ];
    const candidates = collectSnapCandidates(boxes);
    expect(candidates.filter((c) => c.kind === 'vertex').length).toBe(8);
    expect(candidates.filter((c) => c.kind === 'edge').length).toBe(12);
    const near = nearestSnapCandidate([2.1, 1.05, 1.9], candidates, 0.5);
    expect(near?.candidate.id).toBe('a');
    expect(near?.point).toEqual([2, 1, 2]);
    expect(nearestSnapCandidate([10, 10, 10], candidates, 0.5)).toBeNull();
    const axis = nearestSnapCandidate([2.1, 5, 5], candidates, 0.5, 'x');
    expect(axis?.point).toEqual([2, 5, 5]);
  });

  it('transforms local bounds into world AABBs', () => {
    const m = new Matrix4().makeTranslation(10, 0, 0).multiply(new Matrix4().makeRotationY(Math.PI / 2));
    const bounds = transformBounds([-1, -1, -1], [1, 1, 1], m);
    expect(bounds.min[0]).toBeCloseTo(9, 4);
    expect(bounds.max[0]).toBeCloseTo(11, 4);
    expect(bounds.min[2]).toBeCloseTo(-1, 4);
    expect(bounds.max[2]).toBeCloseTo(1, 4);
  });
});

describe('preview descriptor and instancing plan', () => {
  const environment: Environment = {
    skyPreset: 'day',
    ambientColor: [0.5, 0.6, 0.7],
    ambientEnergy: 0.4,
    skyTopColor: [0.28, 0.5, 0.8],
    skyBottomColor: [0.85, 0.92, 1],
    groundColor: [0.3, 0.4, 0.32],
    fogEnabled: true,
    fogColor: [0.7, 0.8, 0.9],
    fogDensity: 0.01,
    sunColor: [1, 0.95, 0.85],
    sunEnergy: 1.1,
    sunDirectionDeg: [-50, -35, 0]
  };

  const meshNode = (id: string, pos: [number, number, number], color = '#7ec8e3'): Node => ({
    id,
    parentId: null,
    name: id,
    kind: 'prop',
    transform: { position: pos, rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
    components: [
      { type: 'mesh', shape: { kind: 'box', size: [1, 1, 1] } },
      {
        type: 'material',
        color,
        roughness: 0.6,
        metalness: 0.1,
        emissive: '#000000',
        emissiveStrength: 0,
        textureAssetId: null,
        transparency: 0,
        uvScale: 1
      }
    ],
    visible: true,
    locked: false,
    tags: []
  });

  const sceneWith = (nodes: Node[]): Scene => ({
    id: 's1',
    nameFa: 'صحنه',
    nameEn: 'Scene',
    rootNodeIds: nodes.map((n) => n.id),
    nodes,
    environment,
    spawnPoints: []
  });

  it('is a deterministic pure function of IR', () => {
    const scene = sceneWith([meshNode('a', [1, 2, 3]), meshNode('b', [-1, 0, 2], '#ff8a3d')]);
    const a = buildPreviewDescriptor(scene);
    const b = buildPreviewDescriptor(scene);
    expect(JSON.stringify(a)).toBe(JSON.stringify(b));
    expect(a.meshCount).toBe(2);
    expect(a.triangles).toBe(24);
    expect(a.nodes[0].material?.color).toBe('#7ec8e3');
    expect(a.nodes[0].material?.roughness).toBe(0.6);
  });

  it('maps environment colours to preview hex strings', () => {
    const env = environmentToPreview(environment);
    expect(env.skyTop.startsWith('#')).toBe(true);
    expect(env.fogEnabled).toBe(true);
    expect(env.sunEnergy).toBe(1.1);
    const fallback = environmentToPreview(undefined);
    expect(fallback.skyPreset).toBe('day');
  });

  it('plans instance buckets for 5k repeated meshes into one draw batch', () => {
    const nodes = Array.from({ length: 5000 }, (_, i) =>
      meshNode(`n${i}`, [i % 100, 0, Math.floor(i / 100)])
    );
    const desc = buildPreviewDescriptor(sceneWith(nodes));
    const buckets = planInstanceBuckets(desc);
    expect(buckets.size).toBe(1);
    const [bucket] = [...buckets.values()];
    expect(bucket.ids.length).toBe(5000);
    // Unique materials/geometry still become separate buckets.
    const mixed = buildPreviewDescriptor(
      sceneWith([meshNode('a', [0, 0, 0]), meshNode('b', [1, 0, 0], '#ff8a3d')])
    );
    expect(planInstanceBuckets(mixed, 1).size).toBe(2);
  });

  it('keeps material parameters aligned between descriptor and renderer key', () => {
    const desc = descriptorForNode(meshNode('a', [0, 0, 0]));
    expect(desc.material).not.toBeNull();
    expect(materialKey(desc.material!)).toContain('#7ec8e3');
    expect(materialKey(desc.material!)).toContain('0.600');
  });

  it('exposes sane preset budgets and camera defaults for all view modes', () => {
    expect(GRAPHICS_BUDGETS.weak.maxTriangles).toBeLessThan(GRAPHICS_BUDGETS.balanced.maxTriangles);
    expect(GRAPHICS_BUDGETS.balanced.maxTriangles).toBeLessThan(GRAPHICS_BUDGETS.ultra.maxTriangles);
    expect(qualityForPreset('weak', false).shadows).toBe(false);
    expect(qualityForPreset('balanced', false).shadows).toBe(true);
    expect(qualityForPreset('weak', true).targetFps).toBe(30);
    for (const mode of ['persp', 'top', 'front', 'side'] as const) {
      const state = defaultCameraState(mode);
      const pos = orbitPosition(state);
      expect(pos.every(Number.isFinite)).toBe(true);
    }
    const q = new Quaternion().setFromAxisAngle(new Vector3(1, 0, 0), 0);
    expect(q.x).toBe(0);
    expect(distanceForRadius(5)).toBeGreaterThan(5);
  });
});
