import { describe, expect, it } from 'vitest';
import { applyEasing, cutsceneDuration, sampleCutscene, sampleCutsceneCamera } from './cutscene';
import type { Project } from './types';

function fixture(): Project {
  return {
    id: 'p', nameFa: 'x', nameEn: 'x', irVersion: 1, templateOrigin: '', createdWith: '',
    settings: {}, scenes: [], assets: [], behaviors: [], prefabs: [], materials: [], strings: {},
    meta: {}, stateUi: {}, ai: {}, combat: {}, anim: {}, characters: {}, fps: {}, racing: {},
    adventure: { dialogues: [{ id: 'tree', lines: [
      { id: 'l1', speakerFa: 'راوی', speakerEn: 'Narrator', textFa: 'سلام', textEn: 'Hello' }
    ] }] },
    cutscene: {
      templateId: 'cutscene-intro-v1', templateVersion: 1, variant: 'intro', timelineSemantics: 'linear',
      accessibility: {
        subtitleSize: 1, letterbox: true, letterboxRatio: 0.12,
        motionSickness: { enabled: false, fixedHorizon: true, reduceFovSwings: true, steadyEasing: true, maxTurnDegPerSec: 120 }
      },
      cutscenes: [{
        id: 'c1', nameFa: 'معرفی', nameEn: 'Intro', skippable: true, looped: false,
        handoffIn: { fadeSecs: 0.5, lockPlayer: true, hideHud: true },
        handoffOut: { fadeSecs: 0.8, lockPlayer: false, hideHud: false },
        effects: [], triggers: [],
        shots: [
          { id: 's1', nameFa: 'دالی', nameEn: 'Dolly', preset: 'dolly', startSecs: 0, endSecs: 4, from: [0, 2, 10], to: [0, 2, 4], lookAt: { kind: 'point', point: [0, 2, 0] }, fov: 55, easing: 'linear', blendSecs: 0, collisionRadius: 0.3 },
          { id: 's2', nameFa: 'اوربیت', nameEn: 'Orbit', preset: 'orbit', startSecs: 4, endSecs: 8, from: [4, 2.5, 0], to: [-4, 2.5, 0], lookAt: { kind: 'point', point: [0, 2, 0] }, fov: 50, easing: 'linear', blendSecs: 0, collisionRadius: 0.3 }
        ],
        tracks: [
          { id: 't1', kind: 'transform', targetId: 'n1', channel: 'position', muted: false, keyframes: [
            { id: 'k1', timeSecs: 0, durationSecs: 0, value: [0, 1, 2], easing: 'linear' },
            { id: 'k2', timeSecs: 8, durationSecs: 0, value: [2, 1, 2], easing: 'linear' }
          ] },
          { id: 't2', kind: 'dialogue', targetId: '', channel: 'line', muted: false, keyframes: [
            { id: 'k3', timeSecs: 1, durationSecs: 3, value: { dialogueId: 'tree', lineId: 'l1' }, easing: 'step' }
          ] }
        ]
      }]
    }
  } as unknown as Project;
}

describe('cutscene sampler', () => {
  it('eases deterministically', () => {
    expect(applyEasing('linear', 0.5)).toBe(0.5);
    expect(applyEasing('easeIn', 0.5)).toBe(0.25);
    expect(applyEasing('easeOut', 0.5)).toBe(0.75);
    expect(applyEasing('easeInOut', 0.5)).toBe(0.5);
    expect(applyEasing('step', 0.99)).toBe(0);
    expect(applyEasing('step', 1)).toBe(1);
  });

  it('samples dolly and orbit with parity math', () => {
    const p = fixture();
    const a = sampleCutsceneCamera(p, 'c1', 2)!;
    expect(a.shotId).toBe('s1');
    expect(a.position).toEqual([0, 2, 7]);
    expect(a.target).toEqual([0, 2, 0]);
    const b = sampleCutsceneCamera(p, 'c1', 6)!;
    expect(b.shotId).toBe('s2');
    expect(Math.hypot(b.position[0], b.position[2])).toBeCloseTo(4, 5);
    expect(sampleCutsceneCamera(p, 'c1', 6)).toEqual(b);
    expect(cutsceneDuration(p.cutscene!.cutscenes[0])).toBe(8);
  });

  it('motion-sickness option changes orbit sampling and clamps fov', () => {
    const p = fixture();
    p.cutscene!.accessibility.motionSickness.enabled = true;
    const ms = sampleCutsceneCamera(p, 'c1', 6)!;
    expect(ms.fov).toBeGreaterThanOrEqual(55);
    expect(ms.fov).toBeLessThanOrEqual(65);
    const pos = ms.position;
    expect(Math.abs(pos[0])).toBeLessThan(4);
  });

  it('samples dialogue fa/en from stage 24 strings and transform tracks', () => {
    const p = fixture();
    const s = sampleCutscene(p, 'c1', 2)!;
    expect(s.dialogue?.speakerFa).toBe('راوی');
    expect(s.dialogue?.textEn).toBe('Hello');
    expect(s.transforms[0].value[0]).toBeCloseTo(0.5, 5);
    expect(s.letterbox).toBe(true);
    expect(sampleCutscene(p, 'missing', 1)).toBeNull();
  });
});
