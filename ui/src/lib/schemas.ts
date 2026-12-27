import type { Component, MeshShapeLike } from './types';
import type { TextKey } from './i18n.svelte';

export type FieldKind =
  | 'number'
  | 'vec3'
  | 'color'
  | 'bool'
  | 'select'
  | 'string'
  | 'meshShape'
  | 'mover'
  | 'behaviorRef'
  | 'assetRef';

export interface FieldDef {
  key: string;
  kind: FieldKind;
  label: TextKey;
  min?: number;
  max?: number;
  step?: number;
  options?: { value: string; label: TextKey }[];
}

export interface ComponentSchema {
  type: string;
  label: TextKey;
  fields: FieldDef[];
}

export const componentSchemas: Record<string, ComponentSchema> = {
  mesh: {
    type: 'mesh',
    label: 'component.mesh',
    fields: [{ key: 'shape', kind: 'meshShape', label: 'field.shape' }]
  },
  material: {
    type: 'material',
    label: 'component.material',
    fields: [
      { key: 'color', kind: 'color', label: 'field.color' },
      { key: 'roughness', kind: 'number', label: 'field.roughness', min: 0, max: 1, step: 0.05 },
      { key: 'metalness', kind: 'number', label: 'field.metalness', min: 0, max: 1, step: 0.05 },
      { key: 'emissive', kind: 'color', label: 'field.emissive' },
      { key: 'emissiveStrength', kind: 'number', label: 'field.emissiveStrength', min: 0, max: 8, step: 0.1 },
      { key: 'textureAssetId', kind: 'assetRef', label: 'field.texture' },
      { key: 'transparency', kind: 'number', label: 'field.transparency', min: 0, max: 1, step: 0.05 },
      { key: 'uvScale', kind: 'number', label: 'field.uvScale', min: 0.1, max: 16, step: 0.25 }
    ]
  },
  light: {
    type: 'light',
    label: 'component.light',
    fields: [
      {
        key: 'lightType',
        kind: 'select',
        label: 'field.lightType',
        options: [
          { value: 'directional', label: 'option.directional' },
          { value: 'omni', label: 'option.omni' },
          { value: 'spot', label: 'option.spot' }
        ]
      },
      { key: 'color', kind: 'vec3', label: 'field.color' },
      { key: 'intensity', kind: 'number', label: 'field.intensity', min: 0, max: 20, step: 0.1 },
      { key: 'range', kind: 'number', label: 'field.range', min: 0.1, max: 200, step: 0.5 },
      { key: 'shadows', kind: 'bool', label: 'field.shadows' },
      { key: 'direction', kind: 'vec3', label: 'field.direction' }
    ]
  },
  camera: {
    type: 'camera',
    label: 'component.camera',
    fields: [
      { key: 'fov', kind: 'number', label: 'field.fov', min: 20, max: 110, step: 1 },
      { key: 'active', kind: 'bool', label: 'field.active' },
      { key: 'distance', kind: 'number', label: 'field.distance', min: 1, max: 30, step: 0.1 },
      { key: 'height', kind: 'number', label: 'field.height', min: 0.2, max: 20, step: 0.1 },
      { key: 'collision', kind: 'bool', label: 'field.collision' },
      { key: 'smoothing', kind: 'number', label: 'field.smoothing', min: 1, max: 30, step: 1 }
    ]
  },
  collider: {
    type: 'collider',
    label: 'component.collider',
    fields: [
      {
        key: 'shape',
        kind: 'select',
        label: 'field.shape',
        options: [
          { value: 'box', label: 'option.box' },
          { value: 'sphere', label: 'option.sphere' },
          { value: 'capsule', label: 'option.capsule' }
        ]
      },
      { key: 'size', kind: 'vec3', label: 'field.size' },
      { key: 'radius', kind: 'number', label: 'field.radius', min: 0.05, max: 10, step: 0.05 },
      { key: 'height', kind: 'number', label: 'field.height', min: 0.1, max: 20, step: 0.05 },
      { key: 'trigger', kind: 'bool', label: 'field.trigger' },
      {
        key: 'layer',
        kind: 'select',
        label: 'field.layer',
        options: [
          { value: 'World', label: 'option.World' },
          { value: 'Player', label: 'option.Player' },
          { value: 'Enemy', label: 'option.Enemy' },
          { value: 'Trigger', label: 'option.Trigger' },
          { value: 'Pickup', label: 'option.Pickup' }
        ]
      }
    ]
  },
  rigidBody: {
    type: 'rigidBody',
    label: 'component.rigidBody',
    fields: [
      {
        key: 'bodyType',
        kind: 'select',
        label: 'field.bodyType',
        options: [
          { value: 'static', label: 'option.static' },
          { value: 'dynamic', label: 'option.dynamic' },
          { value: 'kinematic', label: 'option.kinematic' }
        ]
      },
      { key: 'mass', kind: 'number', label: 'field.mass', min: 0.1, max: 1000, step: 0.5 },
      { key: 'friction', kind: 'number', label: 'field.friction', min: 0, max: 1, step: 0.05 },
      { key: 'gravityScale', kind: 'number', label: 'field.gravityScale', min: -2, max: 4, step: 0.1 },
      { key: 'moving', kind: 'mover', label: 'field.moving' }
    ]
  },
  character: {
    type: 'character',
    label: 'component.character',
    fields: [
      { key: 'speed', kind: 'number', label: 'field.speed', min: 0.5, max: 20, step: 0.1 },
      { key: 'runSpeed', kind: 'number', label: 'field.runSpeed', min: 1, max: 30, step: 0.1 },
      { key: 'accel', kind: 'number', label: 'field.accel', min: 1, max: 100, step: 1 },
      { key: 'jumpHeight', kind: 'number', label: 'field.jumpHeight', min: 0.2, max: 10, step: 0.1 },
      { key: 'gravity', kind: 'number', label: 'field.gravity', min: 1, max: 80, step: 0.5 },
      { key: 'coyoteTime', kind: 'number', label: 'field.coyoteTime', min: 0, max: 1, step: 0.01 },
      { key: 'jumpBuffer', kind: 'number', label: 'field.jumpBuffer', min: 0, max: 1, step: 0.01 },
      { key: 'stepOffset', kind: 'number', label: 'field.stepOffset', min: 0, max: 1.5, step: 0.05 },
      { key: 'slopeLimitDeg', kind: 'number', label: 'field.slopeLimitDeg', min: 5, max: 85, step: 1 },
      { key: 'cameraFollow', kind: 'bool', label: 'field.cameraFollow' }
    ]
  },
  behavior: {
    type: 'behavior',
    label: 'component.behavior',
    fields: [{ key: 'behaviorId', kind: 'behaviorRef', label: 'field.behaviorId' }]
  },
  audio: {
    type: 'audio',
    label: 'component.audio',
    fields: [
      { key: 'assetId', kind: 'assetRef', label: 'field.assetId' },
      { key: 'autoplay', kind: 'bool', label: 'field.autoplay' },
      { key: 'looped', kind: 'bool', label: 'field.looped' },
      { key: 'volumeDb', kind: 'number', label: 'field.volumeDb', min: -60, max: 12, step: 1 }
    ]
  },
  particle: {
    type: 'particle',
    label: 'component.particle',
    fields: [
      { key: 'amount', kind: 'number', label: 'field.amount', min: 1, max: 2000, step: 1 },
      { key: 'lifetime', kind: 'number', label: 'field.lifetime', min: 0.05, max: 10, step: 0.05 },
      { key: 'color', kind: 'vec3', label: 'field.color' },
      { key: 'emitting', kind: 'bool', label: 'field.emitting' }
    ]
  },
  prefabInstance: {
    type: 'prefabInstance',
    label: 'component.prefabInstance',
    fields: [{ key: 'prefabId', kind: 'string', label: 'field.prefabId' }]
  },
  lightExt: {
    type: 'lightExt',
    label: 'component.lightExt',
    fields: [
      { key: 'cookieAssetId', kind: 'assetRef', label: 'field.cookieAssetId' },
      { key: 'lightLayer', kind: 'number', label: 'field.lightLayer', min: 1, max: 5, step: 1 },
      { key: 'shadowQuality', kind: 'string', label: 'field.shadowQuality' },
      { key: 'bakeMode', kind: 'string', label: 'field.bakeMode' }
    ]
  },
  materialExt: {
    type: 'materialExt',
    label: 'component.materialExt',
    fields: [
      { key: 'parallaxDepth', kind: 'number', label: 'field.parallaxDepth', min: 0, max: 0.1, step: 0.005 },
      { key: 'triplanar', kind: 'bool', label: 'field.triplanar' },
      { key: 'toon', kind: 'bool', label: 'field.toon' },
      { key: 'outline', kind: 'bool', label: 'field.outline' },
      { key: 'outlineColor', kind: 'color', label: 'field.outlineColor' }
    ]
  }
};

export const componentOrder = [
  'mesh',
  'material',
  'light',
  'camera',
  'collider',
  'rigidBody',
  'character',
  'behavior',
  'audio',
  'particle',
  'prefabInstance',
  'materialExt',
  'lightExt'
];

export function defaultComponent(type: string, behaviorId = ''): Component {
  switch (type) {
    case 'mesh':
      return { type: 'mesh', shape: { kind: 'box', size: [1, 1, 1] } };
    case 'material':
      return {
        type: 'material',
        color: '#7ec8e3',
        roughness: 0.65,
        metalness: 0,
        emissive: '#000000',
        emissiveStrength: 0,
        textureAssetId: null,
        transparency: 0,
        uvScale: 1
      };
    case 'light':
      return {
        type: 'light',
        lightType: 'omni',
        color: [1, 1, 1],
        intensity: 1,
        range: 12,
        shadows: false,
        direction: [-50, -35, 0]
      };
    case 'camera':
      return {
        type: 'camera',
        fov: 60,
        active: true,
        distance: 5.5,
        height: 2.2,
        collision: true,
        smoothing: 8
      };
    case 'collider':
      return {
        type: 'collider',
        shape: 'box',
        size: [1, 1, 1],
        radius: 0.5,
        height: 2,
        trigger: false,
        layer: 'World'
      };
    case 'rigidBody':
      return {
        type: 'rigidBody',
        bodyType: 'static',
        mass: 1,
        friction: 0.6,
        gravityScale: 1,
        moving: null
      };
    case 'character':
      return {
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
      };
    case 'behavior':
      return { type: 'behavior', behaviorId };
    case 'audio':
      return { type: 'audio', assetId: null, autoplay: false, looped: false, volumeDb: -6 };
    case 'prefabInstance':
      return { type: 'prefabInstance', prefabId: '', overrides: [] };
    case 'lightExt':
      return { type: 'lightExt', cookieAssetId: null, lightLayer: 1, shadowQuality: 'auto', bakeMode: '' };
    case 'materialExt':
      return {
        type: 'materialExt',
        normalTextureAssetId: null,
        roughnessTextureAssetId: null,
        metallicTextureAssetId: null,
        aoTextureAssetId: null,
        heightTextureAssetId: null,
        parallaxDepth: 0,
        uvOffset: [0, 0],
        triplanar: false,
        toon: false,
        outline: false,
        outlineColor: '#1b1b1b',
        materialPreset: '',
        materialId: null,
        materialVariant: null,
        materialOverrides: {}
      };
    case 'particle':
      return { type: 'particle', amount: 24, lifetime: 0.8, color: [1, 1, 1], emitting: true };
    default:
      return { type };
  }
}

export function meshShapeDefault(kind: string): MeshShapeLike {
  switch (kind) {
    case 'sphere':
      return { kind: 'sphere', radius: 0.5 };
    case 'cylinder':
      return { kind: 'cylinder', radius: 0.5, height: 2 };
    case 'capsule':
      return { kind: 'capsule', radius: 0.35, height: 1.6 };
    case 'plane':
      return { kind: 'plane', size: [10, 0.2, 10] };
    case 'ramp':
      return { kind: 'ramp', size: [3, 0.5, 4] };
    case 'cone':
      return { kind: 'cone', radius: 0.5, height: 1.5 };
    default:
      return { kind: 'box', size: [1, 1, 1] };
  }
}
