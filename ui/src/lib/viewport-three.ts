import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { TransformControls } from 'three/addons/controls/TransformControls.js';
import type { Transform, Vec3 } from './types';
import { sampleHeight, type DecodedTerrain } from './terrain';
import {
  applyWorldDelta,
  boundsCenter,
  boundsRadius,
  buildPickBvh,
  cleanVec3,
  cleanZero,
  collectSnapCandidates,
  computeWorldMatrices,
  defaultCameraState,
  degToRad,
  distanceForRadius,
  EULER_ORDER,
  orbitPosition,
  qualityForPreset,
  radToDeg,
  raycastPickBvh,
  transformBounds,
  type AxisLock,
  type PickBvh,
  type PickItem,
  type PresetName,
  type ViewMode,
  type ViewportTool,
  type Viewpoint
} from './viewport-math';
import {
  localBoundsForPreviewNode,
  materialKey,
  planInstanceBuckets,
  type PreviewDescriptor,
  type PreviewGeometry,
  type PreviewMaterial,
  type PreviewNode
} from './preview-scene';

export interface AiDebugEnemy {
  id: string;
  archetype: string;
  position: Vec3;
  yawDeg: number;
  sightRadius: number;
  sightConeDeg: number;
  hearingRadius: number;
  alert?: string;
  patrolPoints?: Vec3[];
  patrolLoop?: boolean;
}
export interface AiDebugGrid {
  minX: number;
  minZ: number;
  cell: number;
  width: number;
  height: number;
  groundY: number[];
  walkable: number[];
}

export interface ViewportOptions {
  preset: PresetName;
  weakUi: boolean;
  theme: 'dark' | 'light';
}

export interface InteractionState {
  selectedIds: string[];
  tool: ViewportTool;
  space: 'world' | 'local';
  snapEnabled: boolean;
  snapGrid: number;
  snapAngle: number;
  snapVertexEdge: boolean;
  axisLock: AxisLock;
  terrainTool?: string;
  terrainRadius?: number;
}

export interface DragReadout {
  position: Vec3;
  rotationDeg: Vec3;
  scale: Vec3;
  count: number;
}

export interface ViewportStats {
  fps: number;
  frameMs: number;
  drawCalls: number;
  renderedTriangles: number;
  instances: number;
}

export interface SnapBadge {
  kind: 'grid' | 'angle' | 'vertex' | 'edge';
}

export interface ViewportCallbacks {
  onPick: (id: string | null, additive: boolean) => void;
  onBoxSelect: (ids: string[], additive: boolean) => void;
  onCommit: (updates: { nodeId: string; transform: Transform }[]) => void;
  onDragReadout: (readout: DragReadout | null) => void;
  onSnap: (snap: SnapBadge | null) => void;
  onStats: (stats: ViewportStats) => void;
  onMarquee: (rect: { x: number; y: number; w: number; h: number } | null) => void;
  onTerrainBrush?: (hit: [number, number, number] | null, phase: 'down' | 'move' | 'up') => void;
}

interface NodeEntry {
  data: PreviewNode;
  world: THREE.Matrix4;
  group: THREE.Group;
  mesh: THREE.Mesh | null;
  geometryKey: string;
  materialKey: string;
  markerKey: string;
  light: THREE.Light | null;
  lightTarget: THREE.Object3D | null;
  bucketKey: string | null;
  instanced: boolean;
}

const MARKER_COLORS: Record<string, string> = {
  camera: '#4dd4c6',
  light: '#ffd166',
  spawn: '#7ec8e3',
  checkpoint: '#c77dff',
  collectible: '#ffd166',
  enemy: '#ff5d6c',
  trigger: '#4dd4c6',
  prop: '#9aa5b1',
  group: '#98a4b8'
};

const sameTransform = (a: Transform, b: Transform): boolean =>
  a.position[0] === b.position[0] &&
  a.position[1] === b.position[1] &&
  a.position[2] === b.position[2] &&
  a.rotationEulerDeg[0] === b.rotationEulerDeg[0] &&
  a.rotationEulerDeg[1] === b.rotationEulerDeg[1] &&
  a.rotationEulerDeg[2] === b.rotationEulerDeg[2] &&
  a.scale[0] === b.scale[0] &&
  a.scale[1] === b.scale[1] &&
  a.scale[2] === b.scale[2];

export function supportsWebGL(): boolean {
  if (typeof document === 'undefined') return false;
  try {
    const probe = document.createElement('canvas');
    return Boolean(
      probe.getContext('webgl2') ||
        probe.getContext('webgl') ||
        probe.getContext('experimental-webgl')
    );
  } catch {
    return false;
  }
}

function makeSkyMaterial(): THREE.ShaderMaterial {
  return new THREE.ShaderMaterial({
    side: THREE.BackSide,
    depthWrite: false,
    fog: false,
    uniforms: {
      topColor: { value: new THREE.Color('#477fd9') },
      bottomColor: { value: new THREE.Color('#d9ebff') }
    },
    vertexShader: `
      varying float vHeight;
      void main() {
        vHeight = normalize(position).y;
        gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
      }
    `,
    fragmentShader: `
      uniform vec3 topColor;
      uniform vec3 bottomColor;
      varying float vHeight;
      void main() {
        float t = clamp(vHeight * 0.5 + 0.5, 0.0, 1.0);
        gl_FragColor = vec4(mix(bottomColor, topColor, pow(t, 0.8)), 1.0);
      }
    `
  });
}

function makeOutline(bounds: { min: Vec3; max: Vec3 }, color: string): THREE.LineSegments {
  const w = Math.max(0.08, bounds.max[0] - bounds.min[0]);
  const h = Math.max(0.08, bounds.max[1] - bounds.min[1]);
  const d = Math.max(0.08, bounds.max[2] - bounds.min[2]);
  const geo = new THREE.EdgesGeometry(new THREE.BoxGeometry(w, h, d));
  const mat = new THREE.LineBasicMaterial({
    color,
    depthTest: false,
    transparent: true,
    opacity: 0.95
  });
  const lines = new THREE.LineSegments(geo, mat);
  lines.renderOrder = 20;
  lines.matrixAutoUpdate = false;
  return lines;
}

export class ViewportThree {
  private readonly host: HTMLElement;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene: THREE.Scene;
  private readonly perspCamera: THREE.PerspectiveCamera;
  private readonly orthoCamera: THREE.OrthographicCamera;
  private activeCamera: THREE.Camera;
  private readonly orbit: OrbitControls;
  private readonly transform: TransformControls;
  private readonly transformHelper: THREE.Object3D;
  private readonly pivot: THREE.Object3D;
  private readonly raycaster = new THREE.Raycaster();

  private readonly geometryCache = new Map<string, THREE.BufferGeometry>();
  private readonly materialCache = new Map<string, THREE.MeshStandardMaterial>();
  private readonly markerGeoCache = new Map<string, THREE.BufferGeometry>();
  private readonly markerMatCache = new Map<string, THREE.MeshStandardMaterial>();
  private readonly entries = new Map<string, NodeEntry>();
  private readonly world = new Map<string, THREE.Matrix4>();
  private readonly instanceBuckets = new Map<
    string,
    { mesh: THREE.InstancedMesh; geometryKey: string; materialKey: string }
  >();
  private readonly dirtyBuckets = new Set<string>();
  private instancePlan = new Map<string, { key: string; geometryKey: string; materialKey: string; ids: string[] }>();

  private descriptor: PreviewDescriptor = {
    nodes: [],
    environment: {
      skyPreset: 'day',
      skyTop: '#477fd9',
      skyBottom: '#d9ebff',
      ground: '#52705c',
      ambientColor: [0.62, 0.72, 0.9],
      ambientEnergy: 0.45,
      fogEnabled: false,
      fogColor: '#c2d6eb',
      fogDensity: 0.008,
      sunColor: [1, 0.94, 0.82],
      sunEnergy: 1.15,
      sunDirectionDeg: [-50, -35, 0],
      exposure: 1,
      clouds: false,
      stars: false
    },
    triangles: 0,
    meshCount: 0,
    lightCount: 0
  };
  private options: ViewportOptions = { preset: 'balanced', weakUi: false, theme: 'dark' };
  private interaction: InteractionState = {
    selectedIds: [],
    tool: 'select',
    space: 'world',
    snapEnabled: true,
    snapGrid: 0.5,
    snapAngle: 15,
    snapVertexEdge: false,
    axisLock: 'all'
  };
  private viewMode: ViewMode = 'persp';
  private pickBvh: PickBvh = { items: [], root: null };
  private readonly callbacks: ViewportCallbacks;

  private readonly skyMat = makeSkyMaterial();
  private readonly skyMesh: THREE.Mesh;
  private sun!: THREE.DirectionalLight;
  private hemi!: THREE.HemisphereLight;
  private grid: THREE.GridHelper | null = null;
  private axes: THREE.AxesHelper | null = null;
  private readonly selectionGroup = new THREE.Group();
  private readonly terrainRoot = new THREE.Group();
  private readonly terrainTiles = new Map<
    string,
    { mesh: THREE.Mesh; key: string; geometry: THREE.BufferGeometry }
  >();
  private terrainData: DecodedTerrain | null = null;
  private terrainMaterial: THREE.MeshStandardMaterial | null = null;
  private waterMesh: THREE.Mesh | null = null;
  private weatherPoints: THREE.Points | null = null;
  private waterKey = '';
  private weatherKey = '';
  private terrainBrushActive = false;
  private brushRing: THREE.Mesh | null = null;
  private hoverLine: THREE.LineSegments | null = null;
  private hoverId: string | null = null;
  private lastVisibilityKey = '';

  private dragActive = false;
  private gizmoDragged = false;
  private altFree = false;
  private dragIds: string[] = [];
  private dragBase = new Map<string, Transform>();
  private dragStartPivot = new THREE.Matrix4();
  private dragUpdates = new Map<string, Transform>();

  private pointerDown: { x: number; y: number; additive: boolean } | null = null;
  private pointerMoved = false;
  private marquee: { x: number; y: number; x1: number; y1: number } | null = null;

  private raf = 0;
  private disposed = false;
  private lastFrame = 0;
  private fpsSmoothed = 60;
  private lastStatsAt = 0;
  private resizeObserver: ResizeObserver | null = null;
  private prefersReducedMotion = false;

  constructor(host: HTMLElement, callbacks: ViewportCallbacks) {
    this.host = host;
    this.callbacks = callbacks;
    const quality = qualityForPreset(this.options.preset, this.options.weakUi);
    this.renderer = new THREE.WebGLRenderer({
      antialias: quality.antialias,
      preserveDrawingBuffer: true,
      powerPreference: 'high-performance'
    });
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 1;
    this.renderer.shadowMap.enabled = quality.shadows;
    this.renderer.shadowMap.type = THREE.PCFShadowMap;
    this.renderer.domElement.setAttribute('aria-label', '3D viewport');
    this.renderer.domElement.style.display = 'block';
    this.renderer.domElement.style.width = '100%';
    this.renderer.domElement.style.height = '100%';
    this.renderer.domElement.style.touchAction = 'none';
    this.host.prepend(this.renderer.domElement);

    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color('#477fd9');
    this.perspCamera = new THREE.PerspectiveCamera(50, 1, 0.1, 2000);
    this.orthoCamera = new THREE.OrthographicCamera(-10, 10, 10, -10, 0.1, 2000);
    this.activeCamera = this.perspCamera;

    this.skyMesh = new THREE.Mesh(new THREE.SphereGeometry(600, 24, 16), this.skyMat);
    this.skyMesh.frustumCulled = false;
    this.skyMesh.renderOrder = -10;
    this.scene.add(this.skyMesh);

    this.hemi = new THREE.HemisphereLight(0x9cb8e6, 0x526e58, 0.45);
    this.scene.add(this.hemi);
    this.sun = new THREE.DirectionalLight(0xfff0d1, 2.2);
    this.sun.position.set(-12, 16, 8);
    this.sun.shadow.camera.left = -32;
    this.sun.shadow.camera.right = 32;
    this.sun.shadow.camera.top = 32;
    this.sun.shadow.camera.bottom = -32;
    this.sun.shadow.camera.near = 0.5;
    this.sun.shadow.camera.far = 120;
    this.sun.shadow.bias = -0.0005;
    this.scene.add(this.sun);
    this.scene.add(this.sun.target);

    this.selectionGroup.name = 'triadia-selection';
    this.scene.add(this.selectionGroup);
    this.terrainRoot.name = 'triadia-terrain';
    this.scene.add(this.terrainRoot);
    const ringGeo = new THREE.RingGeometry(0.92, 1.0, 40);
    ringGeo.rotateX(-Math.PI / 2);
    this.brushRing = new THREE.Mesh(
      ringGeo,
      new THREE.MeshBasicMaterial({ color: '#ff8a3d', transparent: true, opacity: 0.9, side: THREE.DoubleSide })
    );
    this.brushRing.visible = false;
    this.brushRing.renderOrder = 5;
    this.scene.add(this.brushRing);

    this.pivot = new THREE.Object3D();
    this.pivot.name = 'triadia-pivot';
    this.scene.add(this.pivot);

    this.orbit = new OrbitControls(this.perspCamera, this.renderer.domElement);
    this.orbit.enableDamping = true;
    this.orbit.dampingFactor = 0.12;
    this.orbit.screenSpacePanning = true;
    this.orbit.minDistance = 1.5;
    this.orbit.maxDistance = 400;
    this.orbit.mouseButtons = {
      LEFT: THREE.MOUSE.ROTATE,
      MIDDLE: THREE.MOUSE.DOLLY,
      RIGHT: THREE.MOUSE.PAN
    };

    this.transform = new TransformControls(this.perspCamera, this.renderer.domElement);
    this.transform.setSize(0.95);
    this.transform.addEventListener('dragging-changed', (event) => {
      const dragging = Boolean((event as unknown as { value?: unknown }).value);
      this.orbit.enabled = !dragging && !this.marquee;
      if (dragging) this.beginDrag();
      else if (this.dragActive) this.endDrag();
    });
    this.transform.addEventListener('objectChange', () => {
      if (this.dragActive) this.onGizmoMove();
    });
    this.transformHelper = this.transform.getHelper();
    this.scene.add(this.transformHelper);

    this.renderer.domElement.addEventListener('pointerdown', this.onPointerDown);
    window.addEventListener('pointermove', this.onPointerMove);
    window.addEventListener('pointerup', this.onPointerUp);
    window.addEventListener('keydown', this.onAltKey);
    window.addEventListener('keyup', this.onAltKey);

    if (typeof window !== 'undefined' && window.matchMedia) {
      this.prefersReducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    }
    if (typeof ResizeObserver !== 'undefined') {
      this.resizeObserver = new ResizeObserver(() => this.resize());
      this.resizeObserver.observe(this.host);
    }
    this.resize();
    this.applyTheme();
    this.applyViewMode('persp');
    this.loop();
  }

  get canvas(): HTMLCanvasElement {
    return this.renderer.domElement;
  }

  get isDragging(): boolean {
    return this.dragActive;
  }

  private resize(): void {
    const w = Math.max(1, this.host.clientWidth);
    const h = Math.max(1, this.host.clientHeight);
    const quality = qualityForPreset(this.options.preset, this.options.weakUi);
    const dpr = Math.min(window.devicePixelRatio || 1, quality.maxDpr);
    this.renderer.setPixelRatio(Math.max(0.5, dpr * quality.renderScale));
    this.renderer.setSize(w, h, false);
    const aspect = w / h;
    this.perspCamera.aspect = aspect;
    this.perspCamera.updateProjectionMatrix();
    this.updateOrthoFrustum();
    this.renderOnce();
  }

  private updateOrthoFrustum(): void {
    const w = Math.max(1, this.host.clientWidth);
    const h = Math.max(1, this.host.clientHeight);
    const aspect = w / h;
    const target = this.orbit?.target ?? new THREE.Vector3(0, 1.2, 0);
    const dist = this.orthoCamera.position.distanceTo(target) || 24;
    const half = Math.max(0.5, dist * Math.tan(degToRad(50) / 2));
    this.orthoCamera.left = -half * aspect;
    this.orthoCamera.right = half * aspect;
    this.orthoCamera.top = half;
    this.orthoCamera.bottom = -half;
    this.orthoCamera.updateProjectionMatrix();
  }

  private applyTheme(): void {
    if (this.grid) {
      this.scene.remove(this.grid);
      this.grid.geometry.dispose();
      (this.grid.material as THREE.Material).dispose();
      this.grid = null;
    }
    const dark = this.options.theme === 'dark';
    this.grid = new THREE.GridHelper(60, 60, dark ? 0x3b4860 : 0xb6c4d8, dark ? 0x232c3c : 0xdbe4f0);
    this.grid.position.y = 0.015;
    const gridMat = this.grid.material as THREE.LineBasicMaterial;
    gridMat.transparent = true;
    gridMat.opacity = 0.72;
    this.scene.add(this.grid);
    if (!this.axes) {
      this.axes = new THREE.AxesHelper(2.2);
      this.axes.position.y = 0.03;
      this.scene.add(this.axes);
    }
  }

  private qualityKey = '';
  private applyQuality(): void {
    const quality = qualityForPreset(this.options.preset, this.options.weakUi);
    const key = `${this.options.preset}:${this.options.weakUi}`;
    if (key === this.qualityKey) return;
    this.qualityKey = key;
    this.renderer.shadowMap.enabled = quality.shadows;
    this.sun.castShadow = quality.shadows;
    this.sun.shadow.mapSize.set(quality.shadowMapSize, quality.shadowMapSize);
    if (this.sun.shadow.map) {
      this.sun.shadow.map.dispose();
      this.sun.shadow.map = null;
    }
    this.orbit.enableDamping = !this.options.weakUi && !this.prefersReducedMotion;
    this.resize();
  }

  private applyWaterAndWeather(desc: PreviewDescriptor): void {
    const w = desc.water ?? null;
    const wKey = w ? JSON.stringify(w) : '';
    if (wKey !== this.waterKey) {
      this.waterKey = wKey;
      if (this.waterMesh) {
        this.scene.remove(this.waterMesh);
        this.waterMesh.geometry.dispose();
        (this.waterMesh.material as THREE.Material).dispose();
        this.waterMesh = null;
      }
      if (w) {
        const geo = new THREE.PlaneGeometry(w.size[0], w.size[1], 24, 16);
        geo.rotateX(-Math.PI / 2);
        const mat = new THREE.MeshStandardMaterial({
          color: w.shallowColor,
          roughness: 0.14,
          metalness: 0.2,
          transparent: true,
          opacity: w.reflection === 'none' ? 0.86 : 0.78,
          emissive: w.deepColor,
          emissiveIntensity: 0.08,
          side: THREE.DoubleSide
        });
        const mesh = new THREE.Mesh(geo, mat);
        mesh.name = 'WaterPreview';
        mesh.position.set(w.position[0], w.position[1] + w.level, w.position[2]);
        mesh.userData.waveHeight = w.waveHeight;
        this.scene.add(mesh);
        this.waterMesh = mesh;
      }
    }
    const wx = desc.weatherFx ?? null;
    const wxKey = wx ? JSON.stringify(wx) : '';
    if (wxKey !== this.weatherKey) {
      this.weatherKey = wxKey;
      if (this.weatherPoints) {
        this.scene.remove(this.weatherPoints);
        this.weatherPoints.geometry.dispose();
        (this.weatherPoints.material as THREE.Material).dispose();
        this.weatherPoints = null;
      }
      if (wx && wx.enabled && (wx.kind === 'rain' || wx.kind === 'snow')) {
        const maxCount = this.options.preset === 'weak' ? 90 : this.options.preset === 'balanced' ? 180 : 320;
        const count = Math.max(12, Math.round(Math.min(1, wx.density) * maxCount));
        const positions = new Float32Array(count * 3);
        for (let i = 0; i < count; i++) {
          positions[i * 3] = ((i * 73) % 260) / 10 - 13;
          positions[i * 3 + 1] = 1 + ((i * 37) % 110) / 10;
          positions[i * 3 + 2] = ((i * 53) % 140) / 10 - 7;
        }
        const geo = new THREE.BufferGeometry();
        geo.setAttribute('position', new THREE.BufferAttribute(positions, 3));
        const mat = new THREE.PointsMaterial({
          color: wx.kind === 'rain' ? '#9fd7ff' : '#ffffff',
          size: wx.kind === 'rain' ? 0.09 : 0.14,
          transparent: true,
          opacity: wx.kind === 'rain' ? 0.75 : 0.9,
          depthWrite: false
        });
        const pts = new THREE.Points(geo, mat);
        pts.name = 'WeatherPreview' + wx.kind;
        pts.userData.fallSpeed = wx.kind === 'rain' ? 18 : 2.4;
        this.scene.add(pts);
        this.weatherPoints = pts;
      }
      if (wx && (wx.kind === 'fog' || wx.kind === 'rain') && !desc.environment.fogEnabled) {
        this.scene.fog = new THREE.FogExp2(desc.environment.fogColor, Math.min(0.12, Math.max(0.008, wx.fogDensity)));
      } else {
        this.applyEnvironment(desc.environment);
      }
    }
  }

  private applyEnvironment(env: PreviewDescriptor['environment']): void {
    (this.skyMat.uniforms.topColor.value as THREE.Color).set(env.skyTop);
    (this.skyMat.uniforms.bottomColor.value as THREE.Color).set(env.skyBottom);
    (this.scene.background as THREE.Color).set(env.skyTop);
    this.scene.fog = env.fogEnabled
      ? new THREE.FogExp2(env.fogColor, Math.max(0, env.fogDensity))
      : null;

    this.hemi.color.setRGB(env.ambientColor[0], env.ambientColor[1], env.ambientColor[2]);
    this.hemi.groundColor.set(env.ground);
    this.hemi.intensity = Math.max(0, env.ambientEnergy) * 1.6;

    this.renderer.toneMappingExposure = Math.max(0.1, env.exposure ?? 1);
    this.sun.color.setRGB(env.sunColor[0], env.sunColor[1], env.sunColor[2]);
    this.sun.intensity = Math.max(0, env.sunEnergy) * 2.2;
    const dir = new THREE.Vector3(0, 0, -1).applyEuler(
      new THREE.Euler(
        degToRad(env.sunDirectionDeg[0]),
        degToRad(env.sunDirectionDeg[1]),
        degToRad(env.sunDirectionDeg[2]),
        EULER_ORDER
      )
    );
    this.sun.position.set(-dir.x * 32, -dir.y * 32, -dir.z * 32);
    this.sun.target.position.set(0, 0, 0);
    this.sun.target.updateMatrixWorld();
  }

  private geometryFor(geom: PreviewGeometry): THREE.BufferGeometry {
    const cached = this.geometryCache.get(geom.key);
    if (cached) return cached;
    let geometry: THREE.BufferGeometry;
    if (geom.kind === 'sphere') {
      geometry = new THREE.SphereGeometry(geom.radius ?? 0.5, 24, 16);
    } else if (geom.kind === 'cylinder') {
      geometry = new THREE.CylinderGeometry(geom.radius ?? 0.5, geom.radius ?? 0.5, geom.height ?? 2, 24);
    } else if (geom.kind === 'cone') {
      geometry = new THREE.ConeGeometry(geom.radius ?? 0.5, geom.height ?? 2, 24);
    } else if (geom.kind === 'capsule') {
      const r = geom.radius ?? 0.35;
      const total = geom.height ?? 1.6;
      const mid = Math.max(0.02, total - r * 2);
      geometry = new THREE.CapsuleGeometry(r, mid, 6, 16);
    } else {
      const s = geom.size ?? [1, 1, 1];
      const h = geom.kind === 'plane' ? Math.max(0.04, s[1]) : s[1];
      geometry = new THREE.BoxGeometry(s[0], h, s[2]);
    }
    geometry.computeBoundingSphere();
    this.geometryCache.set(geom.key, geometry);
    return geometry;
  }

  private materialFor(mat: PreviewMaterial): THREE.MeshStandardMaterial {
    const key = materialKey(mat);
    const cached = this.materialCache.get(key);
    if (cached) return cached;
    const sg = mat.shader ?? null;
    const material = new THREE.MeshStandardMaterial({
      color: sg ? sg.baseColor : mat.color,
      roughness: sg ? sg.roughness : mat.roughness,
      metalness: sg ? sg.metallic : mat.metalness,
      emissive: sg ? sg.emission : mat.emissive,
      emissiveIntensity: sg ? sg.emissionStrength : mat.emissiveStrength,
      transparent: mat.transparency > 0.001 || Boolean(sg?.transparent),
      opacity: sg ? sg.alpha : 1 - Math.min(0.95, Math.max(0, mat.transparency))
    });
    if (sg) {
      const uniforms = {
        uTime: { value: 0 },
        uFresnel: { value: sg.fresnel },
        uNoiseAmp: { value: sg.noiseStrength },
        uNoiseScale: { value: sg.noiseScale },
        uTimeSpeed: { value: sg.timeSpeed },
        uToon: { value: sg.toon ? 1 : 0 }
      };
      material.userData.shaderUniforms = uniforms;
      material.onBeforeCompile = (shader) => {
        Object.assign(shader.uniforms, uniforms);
        shader.fragmentShader = shader.fragmentShader
          .replace(
            '#include <common>',
            `#include <common>
uniform float uTime;
uniform float uFresnel;
uniform float uNoiseAmp;
uniform float uNoiseScale;
uniform float uTimeSpeed;
uniform float uToon;
float triNoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = fract(sin(dot(i, vec2(127.1, 311.7))) * 43758.5453);
  float b = fract(sin(dot(i + vec2(1.0, 0.0), vec2(127.1, 311.7))) * 43758.5453);
  float c = fract(sin(dot(i + vec2(0.0, 1.0), vec2(127.1, 311.7))) * 43758.5453);
  float d = fract(sin(dot(i + vec2(1.0, 1.0), vec2(127.1, 311.7))) * 43758.5453);
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}`
          )
          .replace(
            '#include <emissivemap_fragment>',
            `#include <emissivemap_fragment>
float tF = uTime * uTimeSpeed;
vec2 nUv = vViewPosition.xy * 0.18 * uNoiseScale + vec2(tF * 0.35, tF * -0.2);
float tNoise = triNoise(nUv);
diffuseColor.rgb *= mix(1.0, 0.65 + 0.7 * tNoise, min(1.0, uNoiseAmp));
if (uToon > 0.5) {
  diffuseColor.rgb *= mix(0.62, 1.0, step(0.0, normal.y));
}
float tRim = pow(1.0 - clamp(dot(normalize(normal), normalize(vViewPosition)), 0.0, 1.0), 3.0);
totalEmissiveRadiance += vec3(0.55, 0.78, 1.0) * tRim * uFresnel;
totalEmissiveRadiance += diffuseColor.rgb * tNoise * uNoiseAmp * 0.15;`
          );
      };
      material.customProgramCacheKey = () => `tri-shader-${key}`;
    }
    this.materialCache.set(key, material);
    return material;
  }

  private markerGeometry(kind: string): THREE.BufferGeometry {
    const key = kind;
    const cached = this.markerGeoCache.get(key);
    if (cached) return cached;
    let geometry: THREE.BufferGeometry;
    if (kind === 'light') geometry = new THREE.OctahedronGeometry(0.32, 0);
    else if (kind === 'camera') geometry = new THREE.ConeGeometry(0.3, 0.65, 4);
    else if (kind === 'enemy') geometry = new THREE.TetrahedronGeometry(0.36);
    else if (kind === 'trigger') geometry = new THREE.TorusGeometry(0.32, 0.08, 8, 18);
    else if (kind === 'spawn' || kind === 'checkpoint') geometry = new THREE.CylinderGeometry(0.12, 0.3, 0.6, 8);
    else geometry = new THREE.IcosahedronGeometry(0.3, 0);
    this.markerGeoCache.set(key, geometry);
    return geometry;
  }

  private markerMaterial(kind: string): THREE.MeshStandardMaterial {
    const key = kind;
    const cached = this.markerMatCache.get(key);
    if (cached) return cached;
    const color = MARKER_COLORS[kind] ?? '#98a4b8';
    const mat = new THREE.MeshStandardMaterial({
      color,
      roughness: 0.5,
      metalness: 0.1,
      emissive: color,
      emissiveIntensity: 0.35,
      wireframe: kind === 'group'
    });
    this.markerMatCache.set(key, mat);
    return mat;
  }

  private makeLight(light: PreviewNode['light']): THREE.Light {
    if (!light) return new THREE.PointLight(0xffffff, 1);
    const color = new THREE.Color().setRGB(light.color[0], light.color[1], light.color[2]);
    const type = light.lightType;
    if (type === 'directional') {
      return new THREE.DirectionalLight(color, light.intensity * 2.2);
    }
    if (type === 'spot') {
      return new THREE.SpotLight(color, light.intensity * 8, light.range * 4, degToRad(38), 0.45, 1.4);
    }
    return new THREE.PointLight(color, light.intensity * 8, light.range, 1.8);
  }

  clearTerrain: () => void = () => {
    for (const tile of this.terrainTiles.values()) {
      this.terrainRoot.remove(tile.mesh);
      tile.geometry.dispose();
    }
    this.terrainTiles.clear();
    this.terrainData = null;
    if (this.brushRing) this.brushRing.visible = false;
  };

  private ensureTerrainMaterial(): THREE.MeshStandardMaterial {
    if (!this.terrainMaterial) {
      this.terrainMaterial = new THREE.MeshStandardMaterial({
        vertexColors: true,
        roughness: 0.92,
        metalness: 0.02,
        side: THREE.DoubleSide
      });
    }
    return this.terrainMaterial;
  }

  setTerrain(data: DecodedTerrain | null): void {
    if (!data) {
      this.clearTerrain();
      return;
    }
    this.terrainData = data;
    const material = this.ensureTerrainMaterial();
    const authored = Math.max(2, data.resolution);
    const eff = Math.max(2, Math.min(data.effectiveResolution || authored, authored));
    const cells = eff - 1;
    const dx = data.size[0] / cells;
    const dz = data.size[1] / cells;
    const tilesPerAxis = eff >= 64 ? 4 : 2;
    const tileCells = Math.max(1, Math.ceil(cells / tilesPerAxis));
    const gridH = new Float32Array(eff * eff);
    const gridHole = new Uint8Array(eff * eff);
    const gridWeight = new Float32Array(eff * eff * Math.max(1, data.layerCount));
    for (let gz = 0; gz < eff; gz++) {
      for (let gx = 0; gx < eff; gx++) {
        const wx = -data.size[0] / 2 + gx * dx;
        const wz = -data.size[1] / 2 + gz * dz;
        gridH[gz * eff + gx] = sampleHeight(data, wx, wz);
        const ax = Math.min(authored - 1, Math.round((gx * (authored - 1)) / cells));
        const az = Math.min(authored - 1, Math.round((gz * (authored - 1)) / cells));
        gridHole[gz * eff + gx] = data.holes[az * authored + ax] ?? 0;
        for (let l = 0; l < data.layerCount; l++) {
          const idx = (az * authored + ax) * data.layerCount + l;
          gridWeight[(gz * eff + gx) * data.layerCount + l] = (data.splat[idx] ?? 0) / 255;
        }
      }
    }
    const colors = data.layers.map((l) => new THREE.Color().setRGB(l.color[0], l.color[1], l.color[2]));
    const keep = new Set<string>();
    const fnv = (acc: number, value: number) => {
      acc ^= value;
      return Math.imul(acc, 16777619) >>> 0;
    };
    for (let ty = 0; ty < tilesPerAxis; ty++) {
      for (let tx = 0; tx < tilesPerAxis; tx++) {
        const gx0 = tx * tileCells;
        const gz0 = ty * tileCells;
        if (gx0 >= cells || gz0 >= cells) continue;
        const gx1 = Math.min(cells, gx0 + tileCells);
        const gz1 = Math.min(cells, gz0 + tileCells);
        const w = gx1 - gx0 + 1;
        const h = gz1 - gz0 + 1;
        const key = `${tx}:${ty}:${w}x${h}`;
        keep.add(key);
        let fp = fnv(2166136261, eff);
        for (let lz = 0; lz < h; lz++) {
          for (let lx = 0; lx < w; lx++) {
            const gx = gx0 + lx;
            const gz = gz0 + lz;
            fp = fnv(fp, Math.round(gridH[gz * eff + gx] * 100000));
            fp = fnv(fp, gridHole[gz * eff + gx]);
            for (let l = 0; l < data.layerCount; l++) {
              fp = fnv(fp, Math.round(gridWeight[(gz * eff + gx) * data.layerCount + l] * 1000));
            }
          }
        }
        const existing = this.terrainTiles.get(key);
        if (existing && existing.key === `${fp}`) continue;
        const positions = new Float32Array(w * h * 3);
        const normals = new Float32Array(w * h * 3);
        const colorsArr = new Float32Array(w * h * 3);
        const uvs = new Float32Array(w * h * 2);
        for (let lz = 0; lz < h; lz++) {
          for (let lx = 0; lx < w; lx++) {
            const gx = gx0 + lx;
            const gz = gz0 + lz;
            const vi = lz * w + lx;
            const gidx = gz * eff + gx;
            positions[vi * 3] = -data.size[0] / 2 + gx * dx;
            positions[vi * 3 + 1] = gridH[gidx];
            positions[vi * 3 + 2] = -data.size[1] / 2 + gz * dz;
            const hl = gridH[gz * eff + Math.max(0, gx - 1)];
            const hr = gridH[gz * eff + Math.min(cells, gx + 1)];
            const hd = gridH[Math.max(0, gz - 1) * eff + gx];
            const hu = gridH[Math.min(cells, gz + 1) * eff + gx];
            const nx = (hl - hr) / (2 * dx);
            const nz = (hd - hu) / (2 * dz);
            const len = Math.hypot(nx, 1, nz) || 1;
            normals[vi * 3] = nx / len;
            normals[vi * 3 + 1] = 1 / len;
            normals[vi * 3 + 2] = nz / len;
            let r = 0.5;
            let g = 0.5;
            let b = 0.5;
            let total = 0;
            for (let l = 0; l < data.layerCount; l++) {
              const weight = gridWeight[gidx * data.layerCount + l];
              const c = colors[l] ?? colors[0];
              if (c) {
                r += c.r * weight;
                g += c.g * weight;
                b += c.b * weight;
              }
              total += weight;
            }
            const denom = total > 0.0001 ? total : 1;
            colorsArr[vi * 3] = Math.max(0, Math.min(1, r / denom));
            colorsArr[vi * 3 + 1] = Math.max(0, Math.min(1, g / denom));
            colorsArr[vi * 3 + 2] = Math.max(0, Math.min(1, b / denom));
            uvs[vi * 2] = gx / cells;
            uvs[vi * 2 + 1] = gz / cells;
          }
        }
        const indices: number[] = [];
        for (let lz = 0; lz < h - 1; lz++) {
          for (let lx = 0; lx < w - 1; lx++) {
            const gx = gx0 + lx;
            const gz = gz0 + lz;
            const i0 = lz * w + lx;
            const i1 = i0 + 1;
            const i2 = i0 + w;
            const i3 = i2 + 1;
            if (gridHole[gz * eff + gx] || gridHole[gz * eff + gx + 1] || gridHole[(gz + 1) * eff + gx]) {
              // skip triangle touching a hole
            } else {
              indices.push(i0, i2, i1);
            }
            if (gridHole[gz * eff + gx + 1] || gridHole[(gz + 1) * eff + gx + 1] || gridHole[(gz + 1) * eff + gx]) {
              // skip second triangle
            } else {
              indices.push(i1, i2, i3);
            }
          }
        }
        const geometry = new THREE.BufferGeometry();
        geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
        geometry.setAttribute('normal', new THREE.BufferAttribute(normals, 3));
        geometry.setAttribute('color', new THREE.BufferAttribute(colorsArr, 3));
        geometry.setAttribute('uv', new THREE.BufferAttribute(uvs, 2));
        geometry.setIndex(indices);
        geometry.computeBoundingSphere();
        if (existing) {
          this.terrainRoot.remove(existing.mesh);
          existing.geometry.dispose();
        }
        const mesh = new THREE.Mesh(geometry, material);
        mesh.name = `terrain-${tx}-${ty}`;
        mesh.receiveShadow = true;
        mesh.castShadow = false;
        mesh.matrixAutoUpdate = false;
        mesh.updateMatrix();
        this.terrainRoot.add(mesh);
        this.terrainTiles.set(key, { mesh, key: `${fp}`, geometry });
      }
    }
    for (const [key, tile] of [...this.terrainTiles.entries()]) {
      if (!keep.has(key)) {
        this.terrainRoot.remove(tile.mesh);
        tile.geometry.dispose();
        this.terrainTiles.delete(key);
      }
    }
    this.renderOnce();
  }

  pickTerrain(clientX: number, clientY: number): [number, number, number] | null {
    if (!this.terrainTiles.size) return null;
    const rect = this.renderer.domElement.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;
    const ndc = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1
    );
    this.raycaster.setFromCamera(ndc, this.activeCamera);
    const meshes = [...this.terrainTiles.values()].map((t) => t.mesh);
    const hits = this.raycaster.intersectObjects(meshes, false);
    if (!hits.length) return null;
    const p = hits[0].point;
    return [p.x, p.y, p.z];
  }

  setBrushCursor(hit: [number, number, number] | null, radius: number): void {
    if (!this.brushRing) return;
    if (!hit || !this.interaction.terrainTool || this.interaction.terrainTool === 'select') {
      this.brushRing.visible = false;
      return;
    }
    this.brushRing.visible = true;
    this.brushRing.position.set(hit[0], hit[1] + 0.08, hit[2]);
    const r = Math.max(0.2, radius);
    this.brushRing.scale.set(r, 1, r);
  }

  private aiDebugGroup: THREE.Group | null = null;

  setAiDebug(enemies: AiDebugEnemy[], extra: unknown[] = []): void {
    if (this.aiDebugGroup) {
      this.scene.remove(this.aiDebugGroup);
      this.aiDebugGroup.traverse((obj) => {
        const line = obj as THREE.LineSegments;
        if (line.geometry) line.geometry.dispose();
        const mat = line.material as THREE.Material | THREE.Material[] | undefined;
        if (Array.isArray(mat)) mat.forEach((m) => m.dispose());
        else if (mat) mat.dispose();
      });
      this.aiDebugGroup = null;
    }
    if (!enemies.length) return;
    const group = new THREE.Group();
    group.name = 'AiDebugOverlay';
    for (const e of enemies) {
      const color =
        e.archetype === 'ranged' ? 0xc77dff : e.archetype === 'chaser' ? 0xff5d6c : e.archetype === 'guard' ? 0xffb454 : 0x4dd4c6;
      const points: THREE.Vector3[] = [];
      const [px, py, pz] = e.position;
      const eye = new THREE.Vector3(px, py + 1.0, pz);
      const yaw = (e.yawDeg * Math.PI) / 180;
      const forward = new THREE.Vector2(-Math.sin(yaw), -Math.cos(yaw));
      if (forward.lengthSq() < 0.001) forward.set(0, -1);
      const baseAngle = Math.atan2(forward.x, forward.y);
      const half = ((e.sightConeDeg ?? 70) * Math.PI) / 360;
      const segs = 14;
      let prev = new THREE.Vector3(
        eye.x + Math.sin(baseAngle - half) * e.sightRadius,
        eye.y - 0.75,
        eye.z + Math.cos(baseAngle - half) * e.sightRadius
      );
      points.push(eye.clone(), prev.clone());
      for (let i = 1; i <= segs; i++) {
        const a = baseAngle - half + (2 * half * i) / segs;
        const next = new THREE.Vector3(
          eye.x + Math.sin(a) * e.sightRadius,
          eye.y - 0.75,
          eye.z + Math.cos(a) * e.sightRadius
        );
        points.push(prev.clone(), next.clone());
        prev = next;
      }
      if ((e.hearingRadius ?? 0) > 0.05) {
        const ringSegs = 28;
        let prevR: THREE.Vector3 | null = null;
        for (let i = 0; i <= ringSegs; i++) {
          const a = (i / ringSegs) * Math.PI * 2;
          const p = new THREE.Vector3(px + Math.sin(a) * e.hearingRadius, py + 0.06, pz + Math.cos(a) * e.hearingRadius);
          if (prevR) points.push(prevR.clone(), p.clone());
          prevR = p;
        }
      }
      const geo = new THREE.BufferGeometry().setFromPoints(points);
      const mat = new THREE.LineBasicMaterial({ color });
      const lines = new THREE.LineSegments(geo, mat);
      group.add(lines);
    }
    for (const raw of extra) {
      const ex = raw as Record<string, unknown> | null;
      if (!ex) continue;
      if (ex.kind === 'nav' && ex.grid) {
        const g = ex.grid as AiDebugGrid;
        const pts: THREE.Vector3[] = [];
        const w = g.width;
        const h = g.height;
        const walk = (x: number, z: number) => x >= 0 && z >= 0 && x < w && z < h && g.walkable[z * w + x] === 1;
        for (let z = 0; z < h; z++) {
          for (let x = 0; x < w; x++) {
            if (!walk(x, z)) continue;
            const y = (g.groundY[z * w + x] ?? 0) + 0.07;
            const x0 = g.minX + x * g.cell;
            const z0 = g.minZ + z * g.cell;
            const x1 = x0 + g.cell;
            const z1 = z0 + g.cell;
            const seg = (ax: number, ay: number, az: number, bx: number, by: number, bz: number) =>
              pts.push(new THREE.Vector3(ax, ay, az), new THREE.Vector3(bx, by, bz));
            if (!walk(x - 1, z)) seg(x0, y, z0, x0, y, z1);
            if (!walk(x + 1, z)) seg(x1, y, z0, x1, y, z1);
            if (!walk(x, z - 1)) seg(x0, y, z0, x1, y, z0);
            if (!walk(x, z + 1)) seg(x0, y, z1, x1, y, z1);
            if (x % 4 === 0 && z % 4 === 0) {
              seg(x0 - 0.1, y, z0, x0 + 0.1, y, z0);
              seg(x0, y, z0 - 0.1, x0, y, z0 + 0.1);
            }
          }
        }
        if (pts.length) {
          const geo = new THREE.BufferGeometry().setFromPoints(pts);
          const mat = new THREE.LineBasicMaterial({ color: 0x35d48a, transparent: true, opacity: 0.85 });
          group.add(new THREE.LineSegments(geo, mat));
        }
      }
      if (ex.kind === 'patrol' && Array.isArray(ex.points)) {
        const pts = ex.points as Vec3[];
        const loop = ex.loop !== false;
        if (pts.length >= 2) {
          const linePts: THREE.Vector3[] = [];
          for (let i = 0; i < pts.length; i++) {
            const a = pts[i];
            linePts.push(new THREE.Vector3(a[0], a[1] + 0.16, a[2]));
            const nextIdx = i + 1 < pts.length ? i + 1 : loop ? 0 : -1;
            if (nextIdx >= 0) {
              const b = pts[nextIdx];
              linePts.push(new THREE.Vector3(b[0], b[1] + 0.16, b[2]));
            }
          }
          const geo = new THREE.BufferGeometry().setFromPoints(linePts);
          const mat = new THREE.LineBasicMaterial({ color: 0xffd166 });
          group.add(new THREE.LineSegments(geo, mat));
        }
      }
    }
    this.aiDebugGroup = group;
    this.scene.add(group);
  }

  private removeEntry(id: string): void {
    const entry = this.entries.get(id);
    if (!entry) return;
    if (entry.bucketKey) this.dirtyBuckets.add(entry.bucketKey);
    this.scene.remove(entry.group);
    if (entry.light) {
      this.scene.remove(entry.light);
      if (entry.lightTarget) this.scene.remove(entry.lightTarget);
    }
    this.entries.delete(id);
  }

  sync(desc: PreviewDescriptor, opts: ViewportOptions): void {
    const themeChanged = this.options.theme !== opts.theme;
    this.options = { ...opts };
    this.descriptor = desc;
    this.applyQuality();
    if (themeChanged) this.applyTheme();
    this.applyEnvironment(desc.environment);
    this.applyWaterAndWeather(desc);

    const worlds = computeWorldMatrices(desc.nodes);
    this.world.clear();
    for (const [id, m] of worlds) this.world.set(id, m);
    const byId = new Map(desc.nodes.map((n) => [n.id, n]));
    for (const id of [...this.entries.keys()]) {
      if (!byId.has(id)) this.removeEntry(id);
    }

    this.instancePlan = planInstanceBuckets(desc);
    const instancedIds = new Set<string>();
    const bucketOf = new Map<string, string>();
    for (const bucket of this.instancePlan.values()) {
      for (const id of bucket.ids) {
        instancedIds.add(id);
        bucketOf.set(id, bucket.key);
      }
    }
    // Drop buckets that no longer qualify.
    for (const key of [...this.instanceBuckets.keys()]) {
      if (!this.instancePlan.has(key)) {
        const old = this.instanceBuckets.get(key)!;
        this.scene.remove(old.mesh);
        old.mesh.dispose();
        this.instanceBuckets.delete(key);
      }
    }

    const maxLights = qualityForPreset(this.options.preset, this.options.weakUi).maxLights;
    let lightCount = 0;
    for (const node of desc.nodes) {
      const world = worlds.get(node.id) ?? new THREE.Matrix4();
      let entry = this.entries.get(node.id);
      if (!entry) {
        const group = new THREE.Group();
        group.name = node.name;
        group.matrixAutoUpdate = false;
        this.scene.add(group);
        entry = {
          data: node,
          world: world.clone(),
          group,
          mesh: null,
          geometryKey: '',
          materialKey: '',
          markerKey: '',
          light: null,
          lightTarget: null,
          bucketKey: null,
          instanced: false
        };
        group.matrix.copy(world);
        group.matrixWorldNeedsUpdate = true;
        this.entries.set(node.id, entry);
      } else {
        entry.data = node;
        if (!entry.world.equals(world)) {
          entry.world.copy(world);
          entry.group.matrix.copy(world);
          entry.group.matrixWorldNeedsUpdate = true;
          if (entry.bucketKey) this.dirtyBuckets.add(entry.bucketKey);
        }
      }

      const wantBucket = bucketOf.get(node.id) ?? null;
      const wantInstanced = wantBucket !== null;
      if (entry.instanced !== wantInstanced || entry.bucketKey !== wantBucket) {
        if (entry.bucketKey && entry.bucketKey !== wantBucket) this.dirtyBuckets.add(entry.bucketKey);
        if (wantBucket) this.dirtyBuckets.add(wantBucket);
        if (wantInstanced) {
          if (entry.mesh) {
            entry.group.remove(entry.mesh);
            entry.mesh = null;
          }
        }
        entry.instanced = wantInstanced;
        entry.bucketKey = wantBucket;
      }

      const gKey = node.geometry ? node.geometry.key : '';
      const mKey = node.material ? materialKey(node.material) : '';
      const mkKey = node.geometry ? '' : node.marker ?? 'group';
      if (!wantInstanced) {
        const needsMesh =
          !entry.mesh || entry.geometryKey !== gKey || entry.materialKey !== mKey || entry.markerKey !== mkKey;
        if (needsMesh) {
          if (entry.mesh) entry.group.remove(entry.mesh);
          if (node.geometry && node.material) {
            entry.mesh = new THREE.Mesh(this.geometryFor(node.geometry), this.materialFor(node.material));
            entry.mesh.castShadow = true;
            entry.mesh.receiveShadow = true;
            entry.mesh.userData.nodeId = node.id;
          } else {
            entry.mesh = new THREE.Mesh(this.markerGeometry(mkKey), this.markerMaterial(mkKey));
            entry.mesh.castShadow = false;
            entry.mesh.receiveShadow = false;
          }
          entry.mesh.matrixAutoUpdate = false;
          entry.group.add(entry.mesh);
          entry.geometryKey = gKey;
          entry.materialKey = mKey;
          entry.markerKey = mkKey;
        }
      } else {
        entry.geometryKey = gKey;
        entry.materialKey = mKey;
        entry.markerKey = '';
      }

      // Light nodes render as real lights (bounded by the active preset).
      if (node.light) {
        if (lightCount < maxLights) {
          lightCount++;
          if (!entry.light) {
            entry.light = this.makeLight(node.light);
            this.scene.add(entry.light);
            if (node.light.lightType === 'directional' || node.light.lightType === 'spot') {
              entry.lightTarget = new THREE.Object3D();
              this.scene.add(entry.lightTarget);
              const l = entry.light as THREE.DirectionalLight | THREE.SpotLight;
              l.target = entry.lightTarget;
            }
          }
          const l = entry.light;
          const lightData = node.light;
          l.color.setRGB(lightData.color[0], lightData.color[1], lightData.color[2]);
          l.castShadow = lightData.shadows && qualityForPreset(this.options.preset, this.options.weakUi).shadows;
          if (l instanceof THREE.DirectionalLight) {
            l.intensity = lightData.intensity * 2.2;
            if (l.shadow.mapSize.x !== 1024) l.shadow.mapSize.set(1024, 1024);
          } else if (l instanceof THREE.SpotLight) {
            l.intensity = lightData.intensity * 8;
            l.distance = lightData.range * 4;
          } else if (l instanceof THREE.PointLight) {
            l.intensity = lightData.intensity * 8;
            l.distance = lightData.range;
          }
          const pos = new THREE.Vector3().setFromMatrixPosition(world);
          if (node.light.lightType === 'directional' || node.light.lightType === 'spot') {
            const dir = new THREE.Vector3(0, 0, -1).applyEuler(
              new THREE.Euler(
                degToRad(node.light.direction[0]),
                degToRad(node.light.direction[1]),
                degToRad(node.light.direction[2]),
                EULER_ORDER
              )
            );
            l.position.copy(pos);
            if (entry.lightTarget) {
              entry.lightTarget.position.copy(pos).add(dir.multiplyScalar(10));
              entry.lightTarget.updateMatrixWorld();
            }
          } else {
            l.position.copy(pos);
          }
        } else if (entry.light) {
          this.scene.remove(entry.light);
          if (entry.lightTarget) this.scene.remove(entry.lightTarget);
          entry.light = null;
          entry.lightTarget = null;
        }
      } else if (entry.light) {
        this.scene.remove(entry.light);
        if (entry.lightTarget) this.scene.remove(entry.lightTarget);
        entry.light = null;
        entry.lightTarget = null;
      }
    }

    const visibilityKey = this.visibilityKey();
    const visibilityChanged = visibilityKey !== this.lastVisibilityKey;
    if (visibilityChanged) {
      this.lastVisibilityKey = visibilityKey;
      for (const key of this.instancePlan.keys()) this.dirtyBuckets.add(key);
    }
    this.applyVisibility();
    this.rebuildDirtyBuckets();
    this.rebuildPickBvh();
    this.refreshInteraction();
    this.renderOnce();
  }

  private visibilityKey(): string {
    return `${this.interaction.selectedIds.join(',')}`;
  }

  private isNodeVisible(node: PreviewNode): boolean {
    if (!node.visible) return false;
    if (!this.isolated) return true;
    return this.interaction.selectedIds.includes(node.id);
  }

  private isolated = false;

  private applyVisibility(): void {
    const selected = new Set(this.interaction.selectedIds);
    for (const [id, entry] of this.entries) {
      const visible = entry.data.visible && (!this.isolated || selected.has(id));
      entry.group.visible = visible;
      if (entry.light) entry.light.visible = visible;
    }
  }

  private rebuildDirtyBuckets(): void {
    const selected = new Set(this.interaction.selectedIds);
    for (const key of this.dirtyBuckets) {
      const plan = this.instancePlan.get(key);
      const existing = this.instanceBuckets.get(key);
      if (existing) {
        this.scene.remove(existing.mesh);
        existing.mesh.dispose();
        this.instanceBuckets.delete(key);
      }
      if (!plan) continue;
      const visibleIds = plan.ids.filter((id) => {
        const entry = this.entries.get(id);
        if (!entry) return false;
        if (!entry.data.visible) return false;
        if (this.isolated && !selected.has(id)) return false;
        return true;
      });
      if (!visibleIds.length) continue;
      const geomNode = this.entries.get(visibleIds[0]);
      if (!geomNode?.data.geometry || !geomNode.data.material) continue;
      const geometry = this.geometryFor(geomNode.data.geometry);
      const material = this.materialFor(geomNode.data.material);
      const inst = new THREE.InstancedMesh(geometry, material, visibleIds.length);
      inst.castShadow = true;
      inst.receiveShadow = true;
      inst.frustumCulled = false;
      for (let i = 0; i < visibleIds.length; i++) {
        const e = this.entries.get(visibleIds[i])!;
        inst.setMatrixAt(i, e.world);
      }
      inst.instanceMatrix.needsUpdate = true;
      this.scene.add(inst);
      this.instanceBuckets.set(key, {
        mesh: inst,
        geometryKey: plan.geometryKey,
        materialKey: plan.materialKey
      });
    }
    this.dirtyBuckets.clear();
  }

  private rebuildPickBvh(): void {
    const items: PickItem[] = [];
    for (const node of this.descriptor.nodes) {
      if (!this.isNodeVisible(node)) continue;
      const world = this.world.get(node.id);
      if (!world) continue;
      const bounds = localBoundsForPreviewNode(node);
      const box = transformBounds(bounds.min, bounds.max, world);
      items.push({ id: node.id, min: box.min, max: box.max });
    }
    this.pickBvh = buildPickBvh(items);
  }

  setInteraction(state: InteractionState, isolated: boolean): void {
    const wasIsolated = this.isolated;
    this.isolated = isolated && state.selectedIds.length > 0;
    this.interaction = { ...state, selectedIds: [...state.selectedIds] };
    this.applySnapSettings();
    if (wasIsolated !== this.isolated || this.lastVisibilityKey !== this.visibilityKey()) {
      this.lastVisibilityKey = this.visibilityKey();
      for (const key of this.instancePlan.keys()) this.dirtyBuckets.add(key);
      this.applyVisibility();
      this.rebuildDirtyBuckets();
      this.rebuildPickBvh();
    }
    if (!this.dragActive) this.refreshInteraction();
    this.renderOnce();
  }

  private applySnapSettings(): void {
    const s = this.interaction;
    const active = s.snapEnabled && !this.altFree;
    this.transform.setTranslationSnap(active ? s.snapGrid : null);
    this.transform.setRotationSnap(active ? degToRad(s.snapAngle) : null);
    this.transform.setScaleSnap(active ? 0.1 : null);
    this.transform.space = s.space;
    this.transform.showX = s.axisLock === 'all' || s.axisLock === 'x';
    this.transform.showY = s.axisLock === 'all' || s.axisLock === 'y';
    this.transform.showZ = s.axisLock === 'all' || s.axisLock === 'z';
  }

  private refreshInteraction(): void {
    const s = this.interaction;
    const selected = new Set(s.selectedIds);
    for (const id of selected) {
      const e = this.entries.get(id);
      if (!e) continue;
    }
    // selection outlines
    for (const child of [...this.selectionGroup.children]) {
      this.selectionGroup.remove(child);
      const line = child as THREE.LineSegments;
      line.geometry.dispose();
      (line.material as THREE.Material).dispose();
    }
    for (const id of s.selectedIds) {
      const entry = this.entries.get(id);
      if (!entry) continue;
      const bounds = localBoundsForPreviewNode(entry.data);
      const line = makeOutline(bounds, '#ff8a3d');
      const center = boundsCenter(bounds.min, bounds.max);
      const m = new THREE.Matrix4().makeTranslation(center[0], center[1], center[2]);
      line.matrix.copy(entry.world.clone().multiply(m));
      line.matrixWorldNeedsUpdate = true;
      this.selectionGroup.add(line);
    }

    if (s.tool === 'select' || s.selectedIds.length === 0 || (s.terrainTool && s.terrainTool !== 'select')) {
      this.transform.detach();
      this.pivot.visible = false;
      if (!this.dragActive) this.callbacks.onDragReadout(null);
      return;
    }
    if (this.dragActive) return;

    const entries = s.selectedIds.map((id) => this.entries.get(id)).filter(Boolean) as NodeEntry[];
    if (!entries.length) {
      this.transform.detach();
      return;
    }
    if (entries.length === 1) {
      const pos = new THREE.Vector3();
      const quat = new THREE.Quaternion();
      const scale = new THREE.Vector3();
      entries[0].world.decompose(pos, quat, scale);
      this.pivot.position.copy(pos);
      this.pivot.quaternion.copy(quat);
      this.pivot.scale.copy(scale);
    } else {
      const centroid = new THREE.Vector3();
      for (const e of entries) {
        const p = new THREE.Vector3().setFromMatrixPosition(e.world);
        centroid.add(p);
      }
      centroid.multiplyScalar(1 / entries.length);
      this.pivot.position.copy(centroid);
      this.pivot.quaternion.identity();
      this.pivot.scale.set(1, 1, 1);
    }
    this.pivot.visible = true;
    this.pivot.updateMatrix();
    this.pivot.updateMatrixWorld(true);
    this.transform.mode =
      s.tool === 'move' ? 'translate' : s.tool === 'rotate' ? 'rotate' : 'scale';
    this.transform.attach(this.pivot);
  }

  private beginDrag(): void {
    const ids = this.interaction.selectedIds.filter((id) => this.entries.has(id));
    if (!ids.length) return;
    this.dragActive = true;
    this.gizmoDragged = true;
    this.dragIds = ids;
    this.dragBase = new Map();
    for (const id of ids) {
      const entry = this.entries.get(id)!;
      this.dragBase.set(id, {
        position: [...entry.data.transform.position] as Vec3,
        rotationEulerDeg: [...entry.data.transform.rotationEulerDeg] as Vec3,
        scale: [...entry.data.transform.scale] as Vec3
      });
    }
    this.pivot.updateMatrixWorld(true);
    this.dragStartPivot.copy(this.pivot.matrixWorld);
    this.dragUpdates = new Map();
  }

  private onGizmoMove(): void {
    if (!this.dragActive) return;
    this.pivot.updateMatrixWorld(true);
    const delta = this.pivot.matrixWorld.clone().multiply(this.dragStartPivot.clone().invert());
    const s = this.interaction;
    const activeSnap = s.snapEnabled && !this.altFree;
    let snapBadge: SnapBadge | null = null;
    if (activeSnap) {
      if (s.tool === 'move') snapBadge = { kind: 'grid' };
      else if (s.tool === 'rotate') snapBadge = { kind: 'angle' };
    }
    if (s.tool === 'move' && s.snapVertexEdge && activeSnap) {
      const selected = new Set(this.dragIds);
      const boxes: { id: string; min: Vec3; max: Vec3 }[] = [];
      for (const node of this.descriptor.nodes) {
        if (selected.has(node.id)) continue;
        if (!this.isNodeVisible(node)) continue;
        const world = this.world.get(node.id);
        if (!world) continue;
        const bounds = localBoundsForPreviewNode(node);
        const box = transformBounds(bounds.min, bounds.max, world);
        boxes.push({ id: node.id, min: box.min, max: box.max });
      }
      const candidates = collectSnapCandidates(boxes);
      const pivotPos = new THREE.Vector3().setFromMatrixPosition(this.pivot.matrixWorld);
      const nearest = nearestCandidate(
        [pivotPos.x, pivotPos.y, pivotPos.z],
        candidates,
        0.9,
        s.axisLock
      );
      if (nearest) {
        const diff = new THREE.Vector3(
          nearest.point[0] - pivotPos.x,
          nearest.point[1] - pivotPos.y,
          nearest.point[2] - pivotPos.z
        );
        delta.premultiply(new THREE.Matrix4().makeTranslation(diff.x, diff.y, diff.z));
        snapBadge = { kind: nearest.candidate.kind };
      }
    }

    const updates = applyWorldDelta(this.descriptor.nodes, this.dragIds, delta, this.dragBase);
    this.dragUpdates = updates;
    const overrides = new Map<string, Transform>(this.dragBase);
    for (const [id, t] of updates) overrides.set(id, t);
    const worlds = computeWorldMatrices(this.descriptor.nodes, overrides);
    for (const [id, entry] of this.entries) {
      const w = worlds.get(id);
      if (!w) continue;
      if (!entry.world.equals(w)) {
        entry.world.copy(w);
        entry.group.matrix.copy(w);
        entry.group.matrixWorldNeedsUpdate = true;
        if (entry.bucketKey) this.dirtyBuckets.add(entry.bucketKey);
      }
    }
    if (this.dirtyBuckets.size) this.rebuildDirtyBuckets();

    const pos = new THREE.Vector3();
    const quat = new THREE.Quaternion();
    const scale = new THREE.Vector3();
    this.pivot.matrixWorld.decompose(pos, quat, scale);
    const euler = new THREE.Euler().setFromQuaternion(quat, EULER_ORDER);
    this.callbacks.onDragReadout({
      position: cleanVec3([pos.x, pos.y, pos.z], 2),
      rotationDeg: cleanVec3([radToDeg(euler.x), radToDeg(euler.y), radToDeg(euler.z)], 1),
      scale: cleanVec3([scale.x, scale.y, scale.z], 2),
      count: this.dragIds.length
    });
    this.callbacks.onSnap(snapBadge);
    this.renderOnce();
  }

  private endDrag(): void {
    if (!this.dragActive) return;
    const delta = this.pivot.matrixWorld.clone().multiply(this.dragStartPivot.clone().invert());
    const updates = applyWorldDelta(this.descriptor.nodes, this.dragIds, delta, this.dragBase);
    const commits: { nodeId: string; transform: Transform }[] = [];
    for (const [nodeId, transform] of updates) {
      const before = this.dragBase.get(nodeId);
      if (!before || !sameTransform(before, transform)) commits.push({ nodeId, transform });
    }
    this.dragActive = false;
    this.dragIds = [];
    this.dragUpdates = new Map();
    this.callbacks.onDragReadout(null);
    this.callbacks.onSnap(null);
    this.orbit.enabled = !this.marquee;
    this.pivot.visible = false;
    if (commits.length) this.callbacks.onCommit(commits);
  }

  cancelDrag(): boolean {
    if (!this.dragActive) return false;
    const overrides = new Map<string, Transform>(this.dragBase);
    const worlds = computeWorldMatrices(this.descriptor.nodes, overrides);
    for (const [id, entry] of this.entries) {
      const w = worlds.get(id);
      if (!w) continue;
      entry.world.copy(w);
      entry.group.matrix.copy(w);
      entry.group.matrixWorldNeedsUpdate = true;
      if (entry.bucketKey) this.dirtyBuckets.add(entry.bucketKey);
    }
    if (this.dirtyBuckets.size) this.rebuildDirtyBuckets();
    this.dragActive = false;
    this.dragIds = [];
    this.dragUpdates = new Map();
    this.transform.detach();
    this.callbacks.onDragReadout(null);
    this.callbacks.onSnap(null);
    this.orbit.enabled = !this.marquee;
    this.refreshInteraction();
    this.renderOnce();
    return true;
  }

  setAltFree(value: boolean): void {
    if (this.altFree === value) return;
    this.altFree = value;
    this.applySnapSettings();
  }

  private onAltKey = (event: KeyboardEvent): void => {
    if (event.key === 'Alt') this.setAltFree(event.type === 'keydown');
  };

  private ndcFromEvent(event: PointerEvent | MouseEvent): { x: number; y: number } {
    const rect = this.renderer.domElement.getBoundingClientRect();
    return {
      x: ((event.clientX - rect.left) / Math.max(1, rect.width)) * 2 - 1,
      y: -((event.clientY - rect.top) / Math.max(1, rect.height)) * 2 + 1
    };
  }

  pickAt(ndcX: number, ndcY: number): string | null {
    this.raycaster.setFromCamera(new THREE.Vector2(ndcX, ndcY), this.activeCamera);
    const o = this.raycaster.ray.origin;
    const d = this.raycaster.ray.direction;
    return raycastPickBvh(this.pickBvh, {
      origin: [o.x, o.y, o.z],
      dir: [d.x, d.y, d.z]
    });
  }

  private onPointerDown = (event: PointerEvent): void => {
    if (event.button !== 0) return;
    if (this.interaction.terrainTool && this.interaction.terrainTool !== 'select' && this.terrainData) {
      const hit = this.pickTerrain(event.clientX, event.clientY);
      if (hit) {
        this.terrainBrushActive = true;
        this.orbit.enabled = false;
        this.transform.detach();
        this.callbacks.onTerrainBrush?.(hit, 'down');
        this.setBrushCursor(hit, this.interaction.terrainRadius ?? 6);
        return;
      }
    }
    this.gizmoDragged = false;
    const additive = event.ctrlKey || event.metaKey;
    this.pointerDown = { x: event.clientX, y: event.clientY, additive };
    this.pointerMoved = false;
    if (this.interaction.tool === 'select' && additive) {
      const rect = this.renderer.domElement.getBoundingClientRect();
      this.marquee = {
        x: event.clientX - rect.left,
        y: event.clientY - rect.top,
        x1: event.clientX - rect.left,
        y1: event.clientY - rect.top
      };
      this.orbit.enabled = false;
    }
  };

  private onPointerMove = (event: PointerEvent): void => {
    if (this.terrainBrushActive) {
      const hit = this.pickTerrain(event.clientX, event.clientY);
      if (hit) this.callbacks.onTerrainBrush?.(hit, 'move');
      this.setBrushCursor(hit, this.interaction.terrainRadius ?? 6);
      return;
    }
    if (
      this.interaction.terrainTool &&
      this.interaction.terrainTool !== 'select' &&
      this.terrainData &&
      event.buttons === 0 &&
      !this.marquee
    ) {
      const hit = this.pickTerrain(event.clientX, event.clientY);
      this.setBrushCursor(hit, this.interaction.terrainRadius ?? 6);
    }
    if (this.marquee) {
      const rect = this.renderer.domElement.getBoundingClientRect();
      this.marquee.x1 = Math.max(0, Math.min(rect.width, event.clientX - rect.left));
      this.marquee.y1 = Math.max(0, Math.min(rect.height, event.clientY - rect.top));
      this.callbacks.onMarquee(marqueeRect(this.marquee));
      return;
    }
    if (this.pointerDown) {
      const dx = event.clientX - this.pointerDown.x;
      const dy = event.clientY - this.pointerDown.y;
      if (dx * dx + dy * dy > 16) this.pointerMoved = true;
    }
    if (this.dragActive || event.buttons !== 0) return;
    const ndc = this.ndcFromEvent(event);
    const hit = this.pickAt(ndc.x, ndc.y);
    if (hit !== this.hoverId) {
      this.hoverId = hit;
      this.updateHover();
    }
  };

  private onPointerUp = (event: PointerEvent): void => {
    if (this.terrainBrushActive) {
      this.terrainBrushActive = false;
      this.orbit.enabled = !this.marquee;
      this.callbacks.onTerrainBrush?.(null, 'up');
      return;
    }
    if (this.marquee) {
      const rectIds = this.idsInScreenRect(this.marquee);
      const rect = marqueeRect(this.marquee);
      this.marquee = null;
      this.callbacks.onMarquee(null);
      this.orbit.enabled = true;
      if (rect && (rect.w > 4 || rect.h > 4)) {
        this.callbacks.onBoxSelect(rectIds, false);
        this.pointerDown = null;
        return;
      }
    }
    if (event.button !== 0 || !this.pointerDown) return;
    const state = this.pointerDown;
    this.pointerDown = null;
    if (this.gizmoDragged || this.pointerMoved) return;
    if (this.dragActive) return;
    const rect = this.renderer.domElement.getBoundingClientRect();
    if (
      event.clientX < rect.left ||
      event.clientX > rect.right ||
      event.clientY < rect.top ||
      event.clientY > rect.bottom
    ) {
      return;
    }
    const ndc = this.ndcFromEvent(event);
    const hit = this.pickAt(ndc.x, ndc.y);
    this.callbacks.onPick(hit, state.additive);
  };

  private updateHover(): void {
    if (this.hoverLine) {
      this.scene.remove(this.hoverLine);
      this.hoverLine.geometry.dispose();
      (this.hoverLine.material as THREE.Material).dispose();
      this.hoverLine = null;
    }
    if (!this.hoverId || this.interaction.selectedIds.includes(this.hoverId)) return;
    const entry = this.entries.get(this.hoverId);
    if (!entry || !entry.group.visible) return;
    const bounds = localBoundsForPreviewNode(entry.data);
    const line = makeOutline(bounds, '#4dd4c6');
    (line.material as THREE.LineBasicMaterial).opacity = 0.8;
    const center = boundsCenter(bounds.min, bounds.max);
    const m = new THREE.Matrix4().makeTranslation(center[0], center[1], center[2]);
    line.matrix.copy(entry.world.clone().multiply(m));
    line.matrixWorldNeedsUpdate = true;
    this.scene.add(line);
    this.hoverLine = line;
  }

  private projectToScreen(worldPos: THREE.Vector3): [number, number] | null {
    const v = worldPos.clone().project(this.activeCamera);
    if (v.z < -1 || v.z > 1) return null;
    const w = this.host.clientWidth;
    const h = this.host.clientHeight;
    return [((v.x + 1) / 2) * w, ((1 - v.y) / 2) * h];
  }

  idsInScreenRect(rect: { x: number; y: number; x1: number; y1: number }): string[] {
    const x0 = Math.min(rect.x, rect.x1);
    const x1 = Math.max(rect.x, rect.x1);
    const y0 = Math.min(rect.y, rect.y1);
    const y1 = Math.max(rect.y, rect.y1);
    const out: string[] = [];
    for (const node of this.descriptor.nodes) {
      if (!this.isNodeVisible(node)) continue;
      const world = this.world.get(node.id);
      if (!world) continue;
      const p = new THREE.Vector3().setFromMatrixPosition(world);
      const screen = this.projectToScreen(p);
      if (!screen) continue;
      if (screen[0] >= x0 && screen[0] <= x1 && screen[1] >= y0 && screen[1] <= y1) out.push(node.id);
    }
    return out;
  }

  applyViewMode(mode: ViewMode): void {
    this.viewMode = mode;
    const state = defaultCameraState(mode);
    this.applyViewState(state);
  }

  private applyViewState(state: {
    mode: ViewMode;
    target: Vec3;
    yawDeg: number;
    pitchDeg: number;
    distance: number;
    zoom?: number;
  }): void {
    this.viewMode = state.mode;
    const target = new THREE.Vector3(state.target[0], state.target[1], state.target[2]);
    if (state.mode === 'persp') {
      const pos = orbitPosition({
        mode: 'persp',
        target: state.target,
        yawDeg: state.yawDeg,
        pitchDeg: state.pitchDeg,
        distance: state.distance
      });
      this.perspCamera.up.set(0, 1, 0);
      this.perspCamera.position.set(pos[0], pos[1], pos[2]);
      this.perspCamera.lookAt(target);
      this.orbit.object = this.perspCamera;
      this.orbit.enableRotate = true;
      this.activeCamera = this.perspCamera;
    } else {
      const cam = this.orthoCamera;
      if (state.mode === 'top') cam.up.set(0, 0, -1);
      else cam.up.set(0, 1, 0);
      if (state.mode === 'top') {
        cam.position.set(target.x, target.y + state.distance, target.z);
      } else if (state.mode === 'front') {
        cam.position.set(target.x, target.y, target.z + state.distance);
      } else {
        cam.position.set(target.x + state.distance, target.y, target.z);
      }
      cam.zoom = state.zoom ?? 1;
      cam.lookAt(target);
      this.activeCamera = cam;
      this.orbit.object = cam;
      this.orbit.enableRotate = false;
    }
    this.orbit.target.copy(target);
    const tcAny = this.transform as unknown as { camera: THREE.Camera };
    tcAny.camera = this.activeCamera;
    this.updateOrthoFrustum();
    this.orbit.update();
    this.renderOnce();
  }

  getViewState(): {
    mode: ViewMode;
    target: Vec3;
    yawDeg: number;
    pitchDeg: number;
    distance: number;
    zoom?: number;
  } {
    const target = this.orbit.target;
    if (this.viewMode === 'persp') {
      const offset = this.perspCamera.position.clone().sub(target);
      const distance = Math.max(0.1, offset.length());
      const yawDeg = radToDeg(Math.atan2(offset.x, offset.z));
      const pitchDeg = radToDeg(Math.asin(Math.max(-1, Math.min(1, offset.y / distance))));
      return {
        mode: 'persp',
        target: cleanVec3([target.x, target.y, target.z]),
        yawDeg: cleanZero(yawDeg, 2),
        pitchDeg: cleanZero(pitchDeg, 2),
        distance: cleanZero(distance, 2)
      };
    }
    const dist = this.orthoCamera.position.distanceTo(target);
    const def = defaultCameraState(this.viewMode);
    return {
      mode: this.viewMode,
      target: cleanVec3([target.x, target.y, target.z]),
      yawDeg: def.yawDeg,
      pitchDeg: def.pitchDeg,
      distance: cleanZero(dist, 2),
      zoom: cleanZero(this.orthoCamera.zoom, 3)
    };
  }

  applyViewpoint(viewpoint: Viewpoint & { zoom?: number }): void {
    this.applyViewState(viewpoint);
  }

  setCutsceneCamera(position: Vec3, target: Vec3, fov: number): void {
    this.viewMode = 'persp';
    const t = new THREE.Vector3(target[0], target[1], target[2]);
    this.perspCamera.up.set(0, 1, 0);
    this.perspCamera.position.set(position[0], position[1], position[2]);
    this.perspCamera.fov = Math.max(20, Math.min(110, fov));
    this.perspCamera.updateProjectionMatrix();
    this.perspCamera.lookAt(t);
    this.orbit.object = this.perspCamera;
    this.orbit.target.copy(t);
    this.orbit.enableRotate = true;
    this.orbit.update();
    this.activeCamera = this.perspCamera;
    const tcAny = this.transform as unknown as { camera: THREE.Camera };
    tcAny.camera = this.activeCamera;
    this.renderOnce();
  }

  focusSelected(): void {
    if (!this.interaction.selectedIds.length) {
      this.frameAll();
      return;
    }
    this.frameNodes(this.interaction.selectedIds);
  }

  frameAll(): void {
    const ids: string[] = [];
    for (const node of this.descriptor.nodes) {
      if (this.isNodeVisible(node)) ids.push(node.id);
    }
    this.frameNodes(ids);
  }

  private frameNodes(ids: string[]): void {
    const boxes: { min: Vec3; max: Vec3 }[] = [];
    for (const id of ids) {
      const entry = this.entries.get(id);
      if (!entry || !entry.group.visible) continue;
      const bounds = localBoundsForPreviewNode(entry.data);
      boxes.push(transformBounds(bounds.min, bounds.max, entry.world));
    }
    if (!boxes.length) {
      this.applyViewMode(this.viewMode);
      return;
    }
    const union = unionBoxes(boxes);
    const center = boundsCenter(union.min, union.max);
    const radius = Math.max(1.5, boundsRadius(union.min, union.max));
    const distance = distanceForRadius(radius);
    const target = new THREE.Vector3(center[0], center[1], center[2]);
    if (this.viewMode === 'persp') {
      const dir = this.perspCamera.position.clone().sub(this.orbit.target);
      if (dir.lengthSq() < 1e-6) dir.set(0.5, 0.35, 1);
      dir.normalize();
      this.perspCamera.position.copy(target).add(dir.multiplyScalar(distance));
      this.orbit.target.copy(target);
      this.orbit.update();
    } else {
      const state = defaultCameraState(this.viewMode);
      this.applyViewState({
        ...state,
        target: center,
        distance,
        zoom: 1
      });
    }
    this.renderOnce();
  }

  capture(clean = false): string | null {
    try {
      this.renderOnce();
      if (!clean) return this.renderer.domElement.toDataURL('image/png');
      const hidden: { obj: THREE.Object3D; visible: boolean }[] = [];
      const hide = (obj: THREE.Object3D | null) => {
        if (!obj) return;
        hidden.push({ obj, visible: obj.visible });
        obj.visible = false;
      };
      hide(this.grid);
      hide(this.axes);
      hide(this.selectionGroup);
      hide(this.hoverLine);
      hide(this.transformHelper);
      this.renderer.render(this.scene, this.activeCamera);
      const url = this.renderer.domElement.toDataURL('image/png');
      for (const h of hidden) h.obj.visible = h.visible;
      this.renderOnce();
      return url;
    } catch {
      return null;
    }
  }

  private renderOnce(): void {
    if (this.disposed) return;
    this.orbit.update();
    const now = performance.now();
    for (const mat of this.materialCache.values()) {
      const u = mat.userData?.shaderUniforms;
      if (u?.uTime) u.uTime.value = now / 1000;
    }
    this.renderer.render(this.scene, this.activeCamera);
  }

  private loop = (): void => {
    if (this.disposed) return;
    this.raf = requestAnimationFrame(this.loop);
    const now = performance.now();
    const targetFps = qualityForPreset(this.options.preset, this.options.weakUi).targetFps;
    const minDelta = 1000 / targetFps;
    if (this.lastFrame && now - this.lastFrame < minDelta - 1) return;
    const dt = this.lastFrame ? now - this.lastFrame : 16;
    this.lastFrame = now;
    if (dt > 0) {
      const instant = 1000 / dt;
      this.fpsSmoothed = this.fpsSmoothed * 0.9 + instant * 0.1;
    }
    this.orbit.update();
    const t = now / 1000;
    if (this.waterMesh) {
      const wh = Number(this.waterMesh.userData.waveHeight ?? 0.2);
      this.waterMesh.position.y = this.waterMesh.userData.baseY ?? (this.waterMesh.userData.baseY = this.waterMesh.position.y);
      this.waterMesh.position.y += Math.sin(t * 1.4) * wh * 0.08;
    }
    if (this.weatherPoints) {
      const pos = this.weatherPoints.geometry.getAttribute('position') as THREE.BufferAttribute;
      const speed = Number(this.weatherPoints.userData.fallSpeed ?? 10);
      for (let i = 0; i < pos.count; i++) {
        let y = pos.getY(i) - speed * (dt / 1000);
        if (y < -2) y += 12.5;
        pos.setY(i, y);
      }
      pos.needsUpdate = true;
    }
    this.renderer.render(this.scene, this.activeCamera);
    if (now - this.lastStatsAt > 300) {
      this.lastStatsAt = now;
      const fpsRounded = Math.round(this.fpsSmoothed);
      this.callbacks.onStats({
        fps: fpsRounded,
        frameMs: Math.round((1000 / Math.max(this.fpsSmoothed, 1)) * 10) / 10,
        drawCalls: this.renderer.info.render.calls,
        renderedTriangles: this.renderer.info.render.triangles,
        instances: this.instanceBuckets.size
      });
    }
  };

  dispose(): void {
    this.disposed = true;
    cancelAnimationFrame(this.raf);
    this.resizeObserver?.disconnect();
    this.renderer.domElement.removeEventListener('pointerdown', this.onPointerDown);
    window.removeEventListener('pointermove', this.onPointerMove);
    window.removeEventListener('pointerup', this.onPointerUp);
    window.removeEventListener('keydown', this.onAltKey);
    window.removeEventListener('keyup', this.onAltKey);
    this.transform.detach();
    this.transform.dispose();
    this.orbit.dispose();
    for (const entry of this.entries.values()) {
      this.scene.remove(entry.group);
      if (entry.light) this.scene.remove(entry.light);
      if (entry.lightTarget) this.scene.remove(entry.lightTarget);
    }
    this.entries.clear();
    for (const bucket of this.instanceBuckets.values()) {
      this.scene.remove(bucket.mesh);
      bucket.mesh.dispose();
    }
    this.instanceBuckets.clear();
    for (const geo of this.geometryCache.values()) geo.dispose();
    for (const mat of this.materialCache.values()) mat.dispose();
    for (const geo of this.markerGeoCache.values()) geo.dispose();
    for (const mat of this.markerMatCache.values()) mat.dispose();
    if (this.aiDebugGroup) {
      this.scene.remove(this.aiDebugGroup);
      this.aiDebugGroup = null;
    }
    this.clearTerrain();
    this.terrainMaterial?.dispose();
    if (this.brushRing) {
      this.brushRing.geometry.dispose();
      (this.brushRing.material as THREE.Material).dispose();
    }
    this.geometryCache.clear();
    this.materialCache.clear();
    this.markerGeoCache.clear();
    this.markerMatCache.clear();
    this.skyMesh.geometry.dispose();
    this.skyMat.dispose();
    if (this.grid) {
      this.grid.geometry.dispose();
      (this.grid.material as THREE.Material).dispose();
    }
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}

function marqueeRect(m: { x: number; y: number; x1: number; y1: number }) {
  return {
    x: Math.min(m.x, m.x1),
    y: Math.min(m.y, m.y1),
    w: Math.abs(m.x1 - m.x),
    h: Math.abs(m.y1 - m.y)
  };
}

function unionBoxes(boxes: { min: Vec3; max: Vec3 }[]): { min: Vec3; max: Vec3 } {
  const min: Vec3 = [Infinity, Infinity, Infinity];
  const max: Vec3 = [-Infinity, -Infinity, -Infinity];
  for (const b of boxes) {
    for (let i = 0; i < 3; i++) {
      if (b.min[i] < min[i]) min[i] = b.min[i];
      if (b.max[i] > max[i]) max[i] = b.max[i];
    }
  }
  return { min, max };
}

function nearestCandidate(
  point: Vec3,
  candidates: { id: string; point: Vec3; kind: 'vertex' | 'edge' }[],
  maxDistance: number,
  axisLock: AxisLock
): { point: Vec3; candidate: { id: string; point: Vec3; kind: 'vertex' | 'edge' } } | null {
  let best: { point: Vec3; candidate: { id: string; point: Vec3; kind: 'vertex' | 'edge' } } | null =
    null;
  let bestDist = maxDistance;
  for (const c of candidates) {
    const dx = axisLock === 'all' || axisLock === 'x' ? c.point[0] - point[0] : 0;
    const dy = axisLock === 'all' || axisLock === 'y' ? c.point[1] - point[1] : 0;
    const dz = axisLock === 'all' || axisLock === 'z' ? c.point[2] - point[2] : 0;
    const dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
    if (dist <= bestDist) {
      bestDist = dist;
      best = {
        candidate: c,
        point: [
          axisLock === 'all' || axisLock === 'x' ? c.point[0] : point[0],
          axisLock === 'all' || axisLock === 'y' ? c.point[1] : point[1],
          axisLock === 'all' || axisLock === 'z' ? c.point[2] : point[2]
        ]
      };
    }
  }
  return best;
}
