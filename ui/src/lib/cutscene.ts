import type {
  CutsceneAccessibility,
  CutsceneConfig,
  CutsceneDef,
  CutsceneKeyframe,
  CutsceneShot,
  CutsceneTrack,
  Project,
  Scene
} from './types';

export type Vec3 = [number, number, number];

export interface SampledCamera {
  position: Vec3;
  target: Vec3;
  fov: number;
  shotId: string;
  time: number;
}

export interface SampledCutscene {
  time: number;
  duration: number;
  camera: SampledCamera;
  shotSequence: string[];
  dialogue: {
    lineId: string;
    speakerFa: string;
    speakerEn: string;
    textFa: string;
    textEn: string;
    progress: number;
  } | null;
  transforms: { trackId: string; targetId: string; channel: string; value: Vec3 }[];
  events: string[];
  letterbox: boolean;
  subtitleVisible: boolean;
}

function round6(v: number): number {
  const r = Math.round(v * 1e6) / 1e6;
  return r === 0 ? 0 : r;
}
function clean3(v: Vec3): Vec3 {
  return [round6(v[0]), round6(v[1]), round6(v[2])];
}
function lerp3(a: Vec3, b: Vec3, t: number): Vec3 {
  return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
}

export function applyEasing(easing: string, t: number): number {
  const x = Math.max(0, Math.min(1, t));
  switch (easing) {
    case 'easeIn':
      return x * x;
    case 'easeOut':
      return 1 - (1 - x) * (1 - x);
    case 'easeInOut':
      return x * x * (3 - 2 * x);
    case 'step':
      return x >= 1 ? 1 : 0;
    default:
      return x;
  }
}

export function cutsceneDuration(c: CutsceneDef): number {
  let maxEnd = 0;
  for (const s of c.shots ?? []) maxEnd = Math.max(maxEnd, s.endSecs || 0);
  for (const tr of c.tracks ?? []) {
    for (const k of tr.keyframes ?? []) {
      maxEnd = Math.max(maxEnd, (k.timeSecs || 0) + Math.max(0, k.durationSecs || 0));
    }
  }
  return maxEnd <= 0 ? 1 : maxEnd;
}

export function shotSequence(c: CutsceneDef): string[] {
  return [...(c.shots ?? [])]
    .sort((a, b) => a.startSecs - b.startSecs || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
    .map((s) => s.id);
}

export function nodeWorldPosition(scene: Scene | undefined, nodeId: string): Vec3 | null {
  if (!scene) return null;
  let current: Scene['nodes'][number] | undefined = scene.nodes.find((n) => n.id === nodeId);
  if (!current) return null;
  const pos: Vec3 = [0, 0, 0];
  let depth = 0;
  while (current && depth < 32) {
    depth += 1;
    for (let i = 0; i < 3; i++) pos[i] += current.transform.position[i] * current.transform.scale[i];
    const pid: string | null = current.parentId;
    const parent: Scene['nodes'][number] | undefined = pid ? scene.nodes.find((n) => n.id === pid) : undefined;
    current = parent;
  }
  return pos;
}

function resolveLookAt(scene: Scene | undefined, shot: CutsceneShot): Vec3 | null {
  if (shot.lookAt?.kind === 'node') {
    if (!shot.lookAt.nodeId) return null;
    return nodeWorldPosition(scene, shot.lookAt.nodeId);
  }
  return shot.lookAt?.point ?? [0, 1, 0];
}

function shotPose(
  scene: Scene | undefined,
  shot: CutsceneShot,
  p: number,
  motion: CutsceneAccessibility['motionSickness']
): SampledCamera | null {
  let easing = shot.easing || 'linear';
  let fov = shot.fov;
  if (motion.enabled) {
    if (motion.steadyEasing) easing = 'linear';
    if (motion.reduceFovSwings) fov = Math.max(55, Math.min(65, fov));
  }
  const te = applyEasing(easing, p);
  const target = resolveLookAt(scene, shot);
  if (!target) return null;
  let position: Vec3;
  if (shot.preset === 'orbit') {
    const v0: Vec3 = [shot.from[0] - target[0], shot.from[1] - target[1], shot.from[2] - target[2]];
    const v1: Vec3 = [shot.to[0] - target[0], shot.to[1] - target[1], shot.to[2] - target[2]];
    const r0 = Math.hypot(v0[0], v0[2]);
    const r1 = Math.hypot(v1[0], v1[2]);
    const a0 = Math.atan2(v0[2], v0[0]);
    const a1 = Math.atan2(v1[2], v1[0]);
    let delta = a1 - a0;
    while (delta > Math.PI) delta -= 2 * Math.PI;
    while (delta < -Math.PI) delta += 2 * Math.PI;
    if (motion.enabled && motion.fixedHorizon) delta *= 0.35;
    const r = r0 + (r1 - r0) * te;
    const ang = a0 + delta * te;
    const y = v0[1] + (v1[1] - v0[1]) * te;
    position = [target[0] + Math.cos(ang) * r, target[1] + y, target[2] + Math.sin(ang) * r];
  } else if (shot.preset === 'crane') {
    const hx = shot.from[0] + (shot.to[0] - shot.from[0]) * te;
    const hz = shot.from[2] + (shot.to[2] - shot.from[2]) * te;
    const vy = applyEasing('easeInOut', te);
    position = [hx, shot.from[1] + (shot.to[1] - shot.from[1]) * vy, hz];
  } else if (shot.preset === 'static') {
    position = [...shot.from] as Vec3;
  } else {
    position = lerp3(shot.from, shot.to, te);
  }
  return { position: clean3(position), target: clean3(target), fov: round6(fov), shotId: shot.id, time: 0 };
}

export function sampleCutsceneCamera(
  project: Project | null | undefined,
  cutsceneId: string,
  time: number,
  motionOverride?: boolean
): SampledCamera | null {
  const cfg = project?.cutscene;
  if (!cfg) return null;
  const c = cfg.cutscenes.find((x) => x.id === cutsceneId);
  if (!c) return null;
  const scene = project?.scenes?.[0];
  const motion = { ...cfg.accessibility.motionSickness };
  if (motionOverride !== undefined) motion.enabled = motionOverride;
  const dur = cutsceneDuration(c);
  const t = c.looped ? ((time % dur) + dur) % dur : Math.max(0, Math.min(dur, time));
  const shots = [...(c.shots ?? [])].sort(
    (a, b) => a.startSecs - b.startSecs || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
  );
  if (!shots.length) {
    return { position: [0, 3, 10], target: [0, 1, 0], fov: 55, shotId: '', time: round6(t) };
  }
  let idx = 0;
  for (let i = 0; i < shots.length; i++) if (t >= shots[i].startSecs) idx = i;
  const shot = shots[idx];
  const span = Math.max(shot.endSecs - shot.startSecs, 1e-6);
  const p = Math.max(0, Math.min(1, (t - shot.startSecs) / span));
  const pose = shotPose(scene, shot, p, motion);
  if (!pose) return null;
  pose.time = round6(t);
  let blend = shot.blendSecs;
  if (motion.enabled) blend *= 1.5;
  if (idx > 0 && blend > 1e-6 && t - shot.startSecs < blend) {
    const prevPose = shotPose(scene, shots[idx - 1], 1, motion);
    if (prevPose) {
      let w = Math.max(0, Math.min(1, (t - shot.startSecs) / blend));
      w = w * w * (3 - 2 * w);
      const position = lerp3(prevPose.position, pose.position, w);
      const target = lerp3(prevPose.target, pose.target, w);
      let fov = prevPose.fov + (pose.fov - prevPose.fov) * w;
      if (motion.enabled && motion.reduceFovSwings) fov = Math.max(55, Math.min(65, fov));
      pose.position = clean3(position);
      pose.target = clean3(target);
      pose.fov = round6(fov);
    }
  }
  return pose;
}

function sortedKeyframes(track: CutsceneTrack): CutsceneKeyframe[] {
  return [...(track.keyframes ?? [])].sort(
    (a, b) => a.timeSecs - b.timeSecs || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
  );
}

function activeKeyframes(track: CutsceneTrack, t: number): CutsceneKeyframe[] {
  return sortedKeyframes(track).filter((k) => {
    const dur = Math.max(0, k.durationSecs || 0);
    if (dur <= 0) return Math.abs(t - k.timeSecs) <= 1e-6;
    return t >= k.timeSecs && t < k.timeSecs + dur + 1e-9;
  });
}

function sampleVec3(track: CutsceneTrack, t: number): Vec3 | null {
  const valued = sortedKeyframes(track)
    .filter((k) => Array.isArray(k.value) && (k.value as unknown[]).length === 3)
    .map((k) => ({ k, v: (k.value as number[]).map(Number) as Vec3 }));
  if (!valued.length) return null;
  if (t <= valued[0].k.timeSecs) return clean3(valued[0].v);
  const last = valued[valued.length - 1];
  if (t >= last.k.timeSecs) return clean3(last.v);
  for (let i = 0; i < valued.length - 1; i++) {
    const a = valued[i];
    const b = valued[i + 1];
    if (t >= a.k.timeSecs && t <= b.k.timeSecs) {
      const span = Math.max(b.k.timeSecs - a.k.timeSecs, 1e-6);
      const p = applyEasing(b.k.easing || 'easeInOut', (t - a.k.timeSecs) / span);
      return clean3(lerp3(a.v, b.v, p));
    }
  }
  return clean3(last.v);
}

function keyframeString(value: unknown): string | null {
  if (typeof value === 'string') return value;
  if (value && typeof value === 'object') {
    const o = value as Record<string, unknown>;
    for (const key of ['clipId', 'clip', 'event', 'value', 'id']) {
      if (typeof o[key] === 'string') return o[key] as string;
    }
  }
  return null;
}

export function sampleCutscene(
  project: Project | null | undefined,
  cutsceneId: string,
  time: number
): SampledCutscene | null {
  const cfg: CutsceneConfig | undefined = project?.cutscene;
  const c = cfg?.cutscenes.find((x) => x.id === cutsceneId);
  const camera = sampleCutsceneCamera(project, cutsceneId, time);
  if (!cfg || !c || !camera) return null;
  const dur = cutsceneDuration(c);
  const t = c.looped ? ((time % dur) + dur) % dur : Math.max(0, Math.min(dur, time));
  let dialogue: SampledCutscene['dialogue'] = null;
  const transforms: SampledCutscene['transforms'] = [];
  const events: string[] = [];
  for (const track of c.tracks ?? []) {
    if (track.muted) continue;
    if (track.kind === 'transform') {
      const v = sampleVec3(track, t);
      if (v) transforms.push({ trackId: track.id, targetId: track.targetId, channel: track.channel || 'position', value: v });
    } else if (track.kind === 'dialogue' && !dialogue) {
      for (const k of activeKeyframes(track, t)) {
        const val = k.value as Record<string, unknown> | string;
        let did = '';
        let lid = '';
        if (typeof val === 'string') [did = '', lid = ''] = val.split(':');
        else if (val && typeof val === 'object') {
          did = String(val.dialogueId ?? '');
          lid = String(val.lineId ?? '');
        }
        const tree = project?.adventure?.dialogues?.find((d) => d.id === did);
        const line = tree?.lines?.find((l) => l.id === lid);
        if (line) {
          const d = Math.max(k.durationSecs || 0, 0.001);
          dialogue = {
            lineId: lid,
            speakerFa: line.speakerFa ?? '',
            speakerEn: line.speakerEn ?? '',
            textFa: line.textFa ?? '',
            textEn: line.textEn ?? '',
            progress: Math.max(0, Math.min(1, (t - k.timeSecs) / d))
          };
          break;
        }
      }
    } else if (track.kind === 'event') {
      for (const k of activeKeyframes(track, t)) {
        const s = keyframeString(k.value);
        if (s) events.push(s);
      }
    }
  }
  events.sort();
  const letterbox =
    c.letterboxOverride === undefined || c.letterboxOverride === null
      ? cfg.accessibility.letterbox
      : c.letterboxOverride;
  return {
    time: round6(t),
    duration: round6(dur),
    camera,
    shotSequence: shotSequence(c),
    dialogue,
    transforms,
    events,
    letterbox,
    subtitleVisible: cfg.accessibility.subtitleSize > 0
  };
}
