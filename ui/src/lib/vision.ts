import type { Project, VisionViewpoint } from './types';

export function visionViewpoint(project: Project | null | undefined, id: string): VisionViewpoint | null {
  const scene = project?.scenes?.[0];
  if (!scene) return null;
  let min: [number, number, number] = [Infinity, Infinity, Infinity];
  let max: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  let found = false;
  for (const n of scene.nodes) {
    if (n.kind === 'camera' || n.kind === 'light' || n.tags?.includes('camera')) continue;
    found = true;
    for (let i = 0; i < 3; i++) {
      min[i] = Math.min(min[i], n.transform.position[i]);
      max[i] = Math.max(max[i], n.transform.position[i]);
    }
  }
  if (!found) {
    min = [-8, 0, -8];
    max = [8, 4, 8];
  }
  const center: [number, number, number] = [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2];
  const diag = Math.hypot(max[0] - min[0], max[2] - min[2]) * 0.5;
  const radius = Math.max(4, Math.min(24, diag));
  const r3 = (v: number) => { const x = Math.round(v * 1000) / 1000; return x === 0 ? 0 : x; };
  let nameFa = '', nameEn = '', position: [number, number, number], target: [number, number, number], fov = 55;
  if (id === 'top') {
    nameFa = 'نمای بالا'; nameEn = 'Top view';
    position = [center[0], max[1] + radius * 2 + 6, center[2] + 0.01]; target = center;
  } else if (id === 'front') {
    nameFa = 'نمای روبه‌رو'; nameEn = 'Front view';
    position = [center[0], center[1] + radius * 0.5, max[2] + radius * 2 + 6]; target = center;
  } else if (id === 'player_eye') {
    const pnode = scene.nodes.find((n) => n.tags?.some((t) => t === 'player' || t === 'player1' || t === 'p1')) ?? scene.nodes.find((n) => n.kind === 'character');
    const p = pnode ? pnode.transform.position : center;
    nameFa = 'چشم بازیکن'; nameEn = 'Player eye';
    position = [p[0], p[1] + 1.4, p[2]]; target = [p[0], p[1] + 1.2, p[2] - 6]; fov = 70;
  } else if (id === 'orbit') {
    nameFa = 'چرخش دور صحنه'; nameEn = 'Orbit view';
    position = [center[0] + radius * 1.6, center[1] + radius * 1.1, center[2] + radius * 1.6]; target = center;
  } else {
    return null;
  }
  return {
    id, nameFa, nameEn, fov,
    position: position.map(r3) as [number, number, number],
    target: target.map(r3) as [number, number, number]
  };
}
