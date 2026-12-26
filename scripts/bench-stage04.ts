import { performance } from 'node:perf_hooks';
import { buildPreviewDescriptor, planInstanceBuckets } from '../ui/src/lib/preview-scene';
import { applyWorldDelta, computeWorldMatrices } from '../ui/src/lib/viewport-math';
import type { Node, Scene } from '../ui/src/lib/types';

const COUNT = 5000;
const nodes: Node[] = Array.from({ length: COUNT }, (_, i) => ({
  id: `stress-${i}`,
  parentId: null,
  name: `Box ${i}`,
  kind: 'prop',
  transform: {
    position: [(i % 100) * 1.2, 0, Math.floor(i / 100) * 1.2],
    rotationEulerDeg: [0, 0, 0],
    scale: [1, 1, 1]
  },
  components: [
    { type: 'mesh', shape: { kind: 'box', size: [1, 1, 1] } },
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
    }
  ],
  visible: true,
  locked: false,
  tags: ['stress']
}));
const scene: Scene = {
  id: 'stress-scene',
  nameFa: 'صحنهٔ آزمایش',
  nameEn: 'Stress scene',
  rootNodeIds: nodes.map((n) => n.id),
  nodes,
  environment: {
    skyPreset: 'day',
    ambientColor: [0.62, 0.72, 0.9],
    ambientEnergy: 0.45,
    skyTopColor: [0.28, 0.55, 0.85],
    skyBottomColor: [0.85, 0.92, 1],
    groundColor: [0.32, 0.44, 0.36],
    fogEnabled: false,
    fogColor: [0.76, 0.84, 0.92],
    fogDensity: 0.008,
    sunColor: [1, 0.94, 0.82],
    sunEnergy: 1.15,
    sunDirectionDeg: [-50, -35, 0]
  },
  spawnPoints: []
};

function time(label: string, fn: () => void, runs = 5): number {
  fn();
  const times: number[] = [];
  for (let i = 0; i < runs; i++) {
    const t0 = performance.now();
    fn();
    times.push(performance.now() - t0);
  }
  const avg = times.reduce((a, b) => a + b, 0) / times.length;
  console.log(`${label}: avg ${avg.toFixed(2)} ms over ${runs} runs (min ${Math.min(...times).toFixed(2)}, max ${Math.max(...times).toFixed(2)})`);
  return avg;
}

console.log(`stage 04 stress bench: ${COUNT} entities on moz1 (2 vCPU / 2 GB)`);
let descriptor = buildPreviewDescriptor(scene);
time('IR -> preview descriptor', () => {
  descriptor = buildPreviewDescriptor(scene);
});
const bucketAvg = time('instance bucket plan', () => {
  const buckets = planInstanceBuckets(descriptor);
  if (buckets.size !== 1) throw new Error(`expected 1 bucket, got ${buckets.size}`);
});
const buckets = planInstanceBuckets(descriptor);
const [bucket] = [...buckets.values()];
console.log(`draw-call collapse: ${COUNT} identical meshes -> ${buckets.size} InstancedMesh batch (${bucket.ids.length} instances)`);
let worlds = computeWorldMatrices(nodes);
time('world matrix pass (5000 nodes)', () => {
  worlds = computeWorldMatrices(nodes);
});
time('single-node incremental gizmo delta', () => {
  applyWorldDelta(nodes, ['stress-42'], worlds.get('stress-42')!.clone().setPosition(1, 2, 3));
});
console.log(`descriptor JSON bytes: ${JSON.stringify(descriptor).length}`);
console.log(`bucket plan avg ${bucketAvg.toFixed(2)} ms`);
