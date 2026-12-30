<script lang="ts">
  import { onMount } from 'svelte';
  import {
    editor,
    activeScene,
    select,
    applyTransformBatch,
    toast,
    runCommands,
    loadTerrainData,
    terrainLoadKey
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { buildPreviewDescriptor, expandSceneNodes } from '../lib/preview-scene';
  import {
    ViewportThree,
    supportsWebGL,
    type DragReadout,
    type SnapBadge,
    type ViewportStats
  } from '../lib/viewport-three';
  import { viewportBridge } from '../lib/viewport-bridge';
  import { profiler } from '../lib/profiler.svelte';
  import {
    GRAPHICS_BUDGETS,
    type AxisLock,
    type PresetName,
    type ViewMode,
    type Viewpoint
  } from '../lib/viewport-math';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  const project = $derived(editor.project);

  let hostEl = $state<HTMLDivElement | null>(null);
  let vp: ViewportThree | null = null;
  let ready = $state(false);
  let webglOk = $state(true);
  let webglError = $state('');
  let lastAppliedMode: ViewMode = 'persp';
  let aiNavGrid = $state<Record<string, unknown> | null>(null);
  let aiGridKey = '';

  let stats = $state<ViewportStats>({ fps: 0, frameMs: 0, drawCalls: 0, renderedTriangles: 0, instances: 0 });
  let sceneStats = $state({ triangles: 0, lights: 0, meshes: 0, entities: 0 });
  let readout = $state<DragReadout | null>(null);
  let snapBadge = $state<SnapBadge | null>(null);
  let marquee = $state<{ x: number; y: number; w: number; h: number } | null>(null);
  let viewpoints = $state<Viewpoint[]>([]);
  let terrainStrokeId = 0;
  let terrainFlushing = false;
  let terrainTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingDabs: {
    center: [number, number];
    radius: number;
    strength: number;
    falloff: number;
    mirrorX: boolean;
  }[] = [];

  async function flushTerrainDabs(): Promise<void> {
    if (terrainFlushing || pendingDabs.length === 0) return;
    const sc = activeScene();
    const b = editor.terrainBrush;
    if (!sc || !sc.terrain) {
      pendingDabs = [];
      return;
    }
    terrainFlushing = true;
    const dabs = pendingDabs.splice(0, pendingDabs.length);
    let cmd: Record<string, unknown>;
    if (b.tool === 'sculpt') {
      cmd = {
        type: 'terrainSculpt',
        sceneId: sc.id,
        stroke: { mode: b.sculptMode, dabs, flattenHeight: b.flattenHeight }
      };
    } else if (b.tool === 'paint') {
      cmd = {
        type: 'terrainPaint',
        sceneId: sc.id,
        stroke: { layer: b.paintLayer, dabs, erase: b.paintErase, opacity: b.paintOpacity }
      };
    } else {
      cmd = { type: 'terrainHoleBrush', sceneId: sc.id, dabs, hole: b.holeMode };
    }
    await runCommands([cmd], { coalesceKey: `terrain-${b.tool}:${sc.id}:${terrainStrokeId}` });
    terrainFlushing = false;
    if (pendingDabs.length) void flushTerrainDabs();
    else await loadTerrainData(activeScene(), activePreset);
  }

  function onTerrainBrush(hit: [number, number, number] | null, phase: 'down' | 'move' | 'up'): void {
    if (phase === 'down') {
      terrainStrokeId += 1;
      pendingDabs = [];
    }
    if (hit) {
      const b = editor.terrainBrush;
      pendingDabs.push({
        center: [Math.round(hit[0] * 1000) / 1000, Math.round(hit[2] * 1000) / 1000],
        radius: b.radius,
        strength: b.tool === 'paint' ? b.strength : b.tool === 'hole' ? 1 : b.strength,
        falloff: b.falloff,
        mirrorX: b.mirrorX
      });
    }
    if (phase === 'up') {
      if (terrainTimer) {
        clearTimeout(terrainTimer);
        terrainTimer = null;
      }
      void flushTerrainDabs();
      return;
    }
    if (phase === 'down') {
      void flushTerrainDabs();
    } else if (!terrainTimer) {
      terrainTimer = setTimeout(() => {
        terrainTimer = null;
        void flushTerrainDabs();
      }, 80);
    }
  }

  const activePreset = $derived((project?.settings.preset ?? 'balanced') as PresetName);
  const budget = $derived.by(() => {
    const base = GRAPHICS_BUDGETS[activePreset];
    const adv = (project?.settings.advanced ?? {}) as Record<string, unknown>;
    return {
      ...base,
      maxLights: Number.isFinite(Number(adv.maxLights)) ? Number(adv.maxLights) : base.maxLights,
      maxTexture: Number.isFinite(Number(adv.textureMax)) ? Number(adv.textureMax) : base.maxTexture,
      maxParticles: Math.round(base.maxParticles * (Number.isFinite(Number(adv.particleMultiplier)) ? Number(adv.particleMultiplier) : 1))
    };
  });
  const drawCalls = $derived(stats.drawCalls);
  const overBudget = $derived.by(() => {
    const out: string[] = [];
    if (sceneStats.triangles > budget.maxTriangles) {
      out.push(`${t('editor.triangles')}: ${localizedNumber(sceneStats.triangles)} / ${localizedNumber(budget.maxTriangles)}`);
    }
    if (sceneStats.lights > budget.maxLights) {
      out.push(`${t('editor.lights')}: ${localizedNumber(sceneStats.lights)} / ${localizedNumber(budget.maxLights)}`);
    }
    if (drawCalls > budget.maxDrawCalls) {
      out.push(`${t('editor.drawCalls')}: ${localizedNumber(drawCalls)} / ${localizedNumber(budget.maxDrawCalls)}`);
    }
    return out;
  });

  function percent(value: number, max: number): number {
    if (!(max > 0)) return 0;
    return Math.max(0, Math.min(100, Math.round((value / max) * 100)));
  }

  const selectedNodes = $derived.by(() => {
    const sc = activeScene();
    if (!sc) return [];
    return sc.nodes.filter((n) => editor.selectedIds.includes(n.id));
  });

  const readoutValues = $derived.by(() => {
    if (readout) return { ...readout, live: true };
    if (!selectedNodes.length) return null;
    const n = selectedNodes[0];
    return {
      position: n.transform.position.map((v) => Math.round(v * 100) / 100) as [number, number, number],
      rotationDeg: n.transform.rotationEulerDeg.map((v) => Math.round(v * 10) / 10) as [number, number, number],
      scale: n.transform.scale.map((v) => Math.round(v * 100) / 100) as [number, number, number],
      count: selectedNodes.length,
      live: false
    };
  });

  function fmt(v: number, digits = 2): string {
    const rounded = Math.round(v * 10 ** digits) / 10 ** digits;
    return localizedNumber(rounded, digits);
  }

  function localVec(v: [number, number, number], digits = 2): string {
    return v.map((x) => fmt(x, digits)).join(' · ');
  }

  function mapPickedId(id: string | null): string | null {
    if (!id) return null;
    const sc = activeScene();
    if (sc?.nodes.some((n) => n.id === id)) return id;
    const idx = id.indexOf(':');
    if (idx > 0) {
      const root = id.slice(0, idx);
      if (sc?.nodes.some((n) => n.id === root)) return root;
    }
    return id;
  }

  function viewportInsets(): string {
    const start = editor.layout.leftOpen ? '276px' : '10px';
    const end = editor.layout.rightOpen ? '312px' : '10px';
    return `inset-inline-start:${start};inset-inline-end:${end};`;
  }

  function startInset(): string {
    return `inset-inline-start:${editor.layout.leftOpen ? '276px' : '12px'};`;
  }

  function endInset(): string {
    return `inset-inline-end:${editor.layout.rightOpen ? '312px' : '12px'};`;
  }

  function viewLabel(mode: ViewMode): TextKey {
    if (mode === 'persp') return 'editor.canvasPersp';
    if (mode === 'top') return 'editor.canvasTop';
    if (mode === 'front') return 'editor.canvasFront';
    return 'editor.canvasSide';
  }

  function toolLabel(tool: string): TextKey {
    if (tool === 'move') return 'editor.toolMove';
    if (tool === 'rotate') return 'editor.toolRotate';
    if (tool === 'scale') return 'editor.toolScale';
    return 'editor.toolSelect';
  }

  function chooseView(mode: ViewMode) {
    if (editor.viewMode === mode) {
      if (vp) {
        vp.applyViewMode(mode);
        lastAppliedMode = mode;
      }
    } else {
      editor.viewMode = mode;
    }
  }

  function setTool(tool: 'select' | 'move' | 'rotate' | 'scale') {
    editor.viewportTool = tool;
  }

  function toggleAxis(axis: 'x' | 'y' | 'z') {
    const next: AxisLock = editor.axisLock === axis ? 'all' : axis;
    editor.axisLock = next;
  }

  function viewpointsKey(id: string): string {
    return `triadia.viewpoints.${id}`;
  }

  function loadViewpoints(): void {
    if (!editor.projectId || typeof localStorage === 'undefined') {
      viewpoints = [];
      return;
    }
    try {
      const raw = localStorage.getItem(viewpointsKey(editor.projectId));
      const parsed = raw ? (JSON.parse(raw) as Viewpoint[]) : [];
      viewpoints = Array.isArray(parsed)
        ? parsed.filter((v) => v && typeof v.id === 'string' && typeof v.mode === 'string')
        : [];
    } catch {
      viewpoints = [];
    }
  }

  function saveViewpoints(): void {
    if (!editor.projectId || typeof localStorage === 'undefined') return;
    try {
      localStorage.setItem(viewpointsKey(editor.projectId), JSON.stringify(viewpoints));
    } catch {
      // storage full or unavailable: viewpoints stay in memory this session
    }
  }

  function saveViewpoint(): void {
    if (!vp) return;
    const state = vp.getViewState();
    const id = `vp-${Date.now()}`;
    const name = t('editor.viewpointName', { n: localizedNumber(viewpoints.length + 1) });
    viewpoints = [
      ...viewpoints,
      {
        id,
        name,
        mode: state.mode,
        target: state.target,
        yawDeg: state.yawDeg,
        pitchDeg: state.pitchDeg,
        distance: state.distance,
        zoom: state.zoom
      } as Viewpoint & { zoom?: number }
    ];
    saveViewpoints();
    toast(t('editor.viewpointSaved'), 'ok');
  }

  function applyViewpoint(v: Viewpoint & { zoom?: number }): void {
    if (!vp) return;
    editor.viewMode = v.mode;
    lastAppliedMode = v.mode;
    if (editor.viewportTool === 'select' && editor.selectedIds.length) {
      // keep current tool; viewpoint only changes camera
    }
    vp.applyViewpoint(v);
  }

  function deleteViewpoint(id: string): void {
    viewpoints = viewpoints.filter((v) => v.id !== id);
    saveViewpoints();
  }

  function captureScreenshot(): void {
    if (!vp) return;
    const url = vp.capture(false);
    if (!url) return;
    const link = document.createElement('a');
    link.href = url;
    link.download = `triadia-viewport-${Date.now()}.png`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    toast(t('editor.screenshotSaved'), 'ok');
  }

  onMount(() => {
    if (!hostEl) return;
    if (!supportsWebGL()) {
      webglOk = false;
      return;
    }
    try {
      vp = new ViewportThree(hostEl, {
        onPick: (id, additive) => select(mapPickedId(id), additive),
        onBoxSelect: (ids) => {
          editor.selectedIds = [...new Set(ids.map((id) => mapPickedId(id)).filter(Boolean) as string[])];
        },
        onCommit: async (updates) => {
          await applyTransformBatch(updates);
        },
        onDragReadout: (r) => {
          readout = r;
        },
        onSnap: (s) => {
          snapBadge = s;
        },
        onStats: (s) => {
          stats = s;
          profiler.runtime.fps = s.fps;
          profiler.runtime.frameMs = s.frameMs;
          profiler.runtime.drawCalls = s.drawCalls;
          profiler.runtime.triangles = s.renderedTriangles;
          profiler.runtime.entities = sceneStats.entities;
          profiler.runtime.instances = s.instances;
        },
        onMarquee: (r) => {
          marquee = r;
        },
        onTerrainBrush: (hit, phase) => onTerrainBrush(hit, phase)
      });
      viewportBridge.focusSelected = () => vp?.focusSelected();
      viewportBridge.frameAll = () => vp?.frameAll();
      viewportBridge.cancelDrag = () => vp?.cancelDrag() ?? false;
      viewportBridge.capture = (clean) => vp?.capture(clean) ?? null;
      viewportBridge.isDragging = () => vp?.isDragging ?? false;
      viewportBridge.setCutsceneCamera = (position, target, fov) => vp?.setCutsceneCamera(position, target, fov);
      lastAppliedMode = editor.viewMode;
      vp.applyViewMode(editor.viewMode);
      loadViewpoints();
      ready = true;
    } catch (e) {
      webglOk = false;
      webglError = e instanceof Error ? e.message : '';
      if (vp) {
        vp.dispose();
        vp = null;
      }
    }
    return () => {
      viewportBridge.focusSelected = () => {};
      viewportBridge.frameAll = () => {};
      viewportBridge.cancelDrag = () => false;
      viewportBridge.capture = () => null;
      viewportBridge.isDragging = () => false;
      viewportBridge.setCutsceneCamera = () => {};
      if (vp) {
        vp.dispose();
        vp = null;
      }
      ready = false;
    };
  });

  $effect(() => {
    if (!editor.projectId) return;
    loadViewpoints();
    void ready;
  });

  $effect(() => {
    if (!vp || !ready) return;
    const sc = scene;
    const preset = activePreset;
    void editor.hash;
    void editor.theme;
    void editor.weakUi;
    if (!sc) return;
    const expanded = { ...sc, nodes: expandSceneNodes(sc, project) };
    const desc = buildPreviewDescriptor(expanded, project?.materialGraph, project?.environmentDynamics, project?.vfx?.weather);
    sceneStats = {
      triangles: desc.triangles + (editor.terrainDecoded?.budget.triangles ?? 0),
      lights: desc.lightCount,
      meshes: desc.meshCount,
      entities: desc.nodes.length
    };
    vp.sync(desc, { preset, weakUi: editor.weakUi, theme: editor.theme });
  });

  $effect(() => {
    if (!vp || !ready) return;
    const sc = scene;
    const preset = activePreset;
    const key = terrainLoadKey(sc, preset);
    if (!key) {
      vp.setTerrain(null);
      if (editor.terrainDecoded) {
        editor.terrainDecoded = null;
        editor.terrainLoadedKey = '';
      }
      return;
    }
    if (editor.terrainDecoded && editor.terrainLoadedKey === key) {
      vp.setTerrain(editor.terrainDecoded);
      return;
    }
    void loadTerrainData(sc, preset);
  });

  $effect(() => {
    if (!vp || !ready) return;
    const d = editor.terrainDecoded;
    const key = terrainLoadKey(scene, activePreset);
    if (d && key && editor.terrainLoadedKey === key) vp.setTerrain(d);
    else if (!scene?.terrain) vp.setTerrain(null);
  });

  $effect(() => {
    if (!vp || !ready) return;
    const cfg = project?.ai;
    const sc = scene;
    if (!editor.aiDebug || !cfg || !cfg.enemies?.length || !sc) {
      vp.setAiDebug([], []);
      return;
    }
    void editor.hash;
    const key = `${editor.projectId ?? ''}:${editor.hash}`;
    if (editor.projectId && key !== aiGridKey) {
      aiGridKey = key;
      void fetch(`/api/projects/${editor.projectId}/ai?debug=1`)
        .then((r) => r.json())
        .then((d) => {
          aiNavGrid = d?.grid?.gridDebug ?? null;
        })
        .catch(() => {
          aiNavGrid = null;
        });
    }
    const map = new Map(sc.nodes.map((n) => [n.id, n.transform.position]));
    const enabled = cfg.enemies.filter((e) => e.enabled);
    const list = enabled.map((e) => ({
      id: e.id,
      archetype: e.archetype,
      position: map.get(e.nodeId) ?? [0, 0, 0],
      yawDeg: sc.nodes.find((n) => n.id === e.nodeId)?.transform.rotationEulerDeg[1] ?? 0,
      sightRadius: e.senses.sightRadius,
      sightConeDeg: e.senses.sightConeDeg,
      hearingRadius: e.senses.hearingRadius,
      alert: 'idle',
      patrolPoints: e.patrolPoints ?? [],
      patrolLoop: e.patrolLoop !== false
    }));
    const extras: unknown[] = [];
    if (aiNavGrid) extras.push({ kind: 'nav', grid: aiNavGrid });
    for (const e of enabled) {
      if ((e.patrolPoints?.length ?? 0) >= 2) {
        extras.push({ kind: 'patrol', points: e.patrolPoints, loop: e.patrolLoop !== false });
      }
    }
    vp.setAiDebug(list, extras);
  });

  $effect(() => {
    if (!vp || !ready) return;
    const state = {
      selectedIds: [...editor.selectedIds],
      tool: editor.viewportTool,
      space: editor.gizmoSpace,
      snapEnabled: editor.snapEnabled,
      snapGrid: editor.snapGrid,
      snapAngle: editor.snapAngle,
      snapVertexEdge: editor.snapVertexEdge,
      axisLock: editor.axisLock,
      terrainTool: editor.terrainBrush.tool,
      terrainRadius:
        editor.terrainBrush.tool === 'flatten'
          ? editor.terrainBrush.padRadius
          : editor.terrainBrush.radius
    };
    vp.setInteraction(state, editor.isolateSelected);
  });

  $effect(() => {
    const mode = editor.viewMode;
    if (!vp || !ready) return;
    if (mode !== lastAppliedMode) {
      vp.applyViewMode(mode);
      lastAppliedMode = mode;
    }
  });
</script>

<div class="canvas-wrap" bind:this={hostEl}>
  {#if !webglOk}
    <div class="webgl-fallback" role="alert">
      <div class="fallback-card">
        <div class="fallback-icon" aria-hidden="true">◫</div>
        <h3>{t('editor.webglUnavailable')}</h3>
        <p>{t('editor.webglHint')}</p>
        {#if webglError}
          <p class="muted small num">{webglError}</p>
        {/if}
      </div>
    </div>
  {/if}

  {#if marquee}
    <div
      class="marquee"
      style={`left:${marquee.x}px;top:${marquee.y}px;width:${marquee.w}px;height:${marquee.h}px`}
    ></div>
  {/if}

  {#if webglOk}
    <div class="canvas-tools" style={viewportInsets()}>
      <div class="seg" role="group" aria-label={t('editor.views')}>
        {#each ['persp', 'top', 'front', 'side'] as const as mode}
          <button
            class:active={editor.viewMode === mode}
            data-view={mode}
            onclick={() => chooseView(mode)}
            title={t(viewLabel(mode))}
          >
            {t(viewLabel(mode))}
          </button>
        {/each}
      </div>
      <div class="seg" role="group" aria-label={t('editor.tools')}>
        {#each ['select', 'move', 'rotate', 'scale'] as const as tool}
          <button
            class:active={editor.viewportTool === tool}
            data-tool={tool}
            onclick={() => setTool(tool)}
            title={t(toolLabel(tool))}
          >
            {t(toolLabel(tool))}
          </button>
        {/each}
      </div>
      <div class="seg snap-seg" class:active={editor.snapEnabled}>
        <button
          class:active={editor.snapEnabled}
          data-snap-toggle
          onclick={() => (editor.snapEnabled = !editor.snapEnabled)}
          title={t('editor.snapOff')}
        >
          {t('editor.snap')}
        </button>
        <select
          aria-label={t('editor.snapGrid')}
          value={String(editor.snapGrid)}
          onchange={(e) => (editor.snapGrid = Number(e.currentTarget.value))}
        >
          <option value="0.25">{fmt(0.25)}</option>
          <option value="0.5">{fmt(0.5)}</option>
          <option value="1">{fmt(1, 0)}</option>
        </select>
        <select
          aria-label={t('editor.snapAngle')}
          value={String(editor.snapAngle)}
          onchange={(e) => (editor.snapAngle = Number(e.currentTarget.value))}
        >
          <option value="5">{fmt(5, 0)}°</option>
          <option value="15">{fmt(15, 0)}°</option>
          <option value="30">{fmt(30, 0)}°</option>
          <option value="45">{fmt(45, 0)}°</option>
        </select>
        <button
          class:active={editor.snapVertexEdge}
          data-snap-vertex
          onclick={() => (editor.snapVertexEdge = !editor.snapVertexEdge)}
          title={t('editor.snapVertexEdge')}
        >
          {t('editor.snapVertex')}
        </button>
      </div>
      <div class="seg" role="group" aria-label={t('editor.gizmoSpace')}>
        <button class:active={editor.gizmoSpace === 'world'} onclick={() => (editor.gizmoSpace = 'world')}>
          {t('editor.spaceWorld')}
        </button>
        <button class:active={editor.gizmoSpace === 'local'} onclick={() => (editor.gizmoSpace = 'local')}>
          {t('editor.spaceLocal')}
        </button>
      </div>
      <div class="seg" role="group" aria-label={t('editor.axisLock')}>
        <button class:active={editor.axisLock === 'all'} onclick={() => (editor.axisLock = 'all')}>XYZ</button>
        <button class:active={editor.axisLock === 'x'} onclick={() => toggleAxis('x')}>X</button>
        <button class:active={editor.axisLock === 'y'} onclick={() => toggleAxis('y')}>Y</button>
        <button class:active={editor.axisLock === 'z'} onclick={() => toggleAxis('z')}>Z</button>
      </div>
      <div class="seg">
        <button
          class:active={editor.isolateSelected}
          data-isolate
          onclick={() => (editor.isolateSelected = !editor.isolateSelected)}
          title={t('editor.isolate')}
        >
          {t('editor.isolate')}
        </button>
        <button data-frame-all onclick={() => vp?.frameAll()} title={t('editor.frameAll')}>
          {t('editor.frameAll')}
        </button>
        <button data-capture onclick={captureScreenshot} title={t('editor.capture')}>
          {t('editor.capture')}
        </button>
      </div>
      <div class="seg viewpoints">
        <button data-save-viewpoint onclick={saveViewpoint} title={t('editor.saveViewpoint')}>
          + {t('editor.saveViewpoint')}
        </button>
        {#each viewpoints as v (v.id)}
          <span class="viewpoint-chip">
            <button data-viewpoint={v.id} onclick={() => applyViewpoint(v as Viewpoint & { zoom?: number })}>
              {v.name}
            </button>
            <button
              class="chip-x"
              aria-label={t('common.delete')}
              onclick={() => deleteViewpoint(v.id)}
            >×</button>
          </span>
        {/each}
      </div>
    </div>

    {#if snapBadge}
      <div class="snap-badge" aria-live="polite">
        <span class="snap-dot" aria-hidden="true"></span>
        {t(
          snapBadge.kind === 'angle'
            ? 'editor.snapAngleBadge'
            : snapBadge.kind === 'vertex'
              ? 'editor.snapVertexBadge'
              : snapBadge.kind === 'edge'
                ? 'editor.snapEdgeBadge'
                : 'editor.snapGridBadge'
        )}
        <span class="num">{fmt(editor.snapGrid)} {t('editor.meters')}</span>
      </div>
    {/if}

    <div class="compass" style={endInset()} aria-label={t('editor.compass')}>
      <svg viewBox="0 0 64 64" width="58" height="58" role="img" aria-label={t('editor.compass')}>
        {#if editor.viewMode === 'top'}
          <line x1="32" y1="32" x2="54" y2="32" stroke="#ff8a3d" stroke-width="2.5" />
          <text x="55" y="30" fill="#ff8a3d" font-size="10">X</text>
          <line x1="32" y1="32" x2="32" y2="54" stroke="#4dd4c6" stroke-width="2.5" />
          <text x="28" y="62" fill="#4dd4c6" font-size="10">Z</text>
        {:else if editor.viewMode === 'front'}
          <line x1="32" y1="32" x2="54" y2="32" stroke="#ff8a3d" stroke-width="2.5" />
          <text x="55" y="30" fill="#ff8a3d" font-size="10">X</text>
          <line x1="32" y1="32" x2="32" y2="10" stroke="#5fd38d" stroke-width="2.5" />
          <text x="28" y="9" fill="#5fd38d" font-size="10">Y</text>
        {:else if editor.viewMode === 'side'}
          <line x1="32" y1="32" x2="54" y2="32" stroke="#4dd4c6" stroke-width="2.5" />
          <text x="55" y="30" fill="#4dd4c6" font-size="10">Z</text>
          <line x1="32" y1="32" x2="32" y2="10" stroke="#5fd38d" stroke-width="2.5" />
          <text x="28" y="9" fill="#5fd38d" font-size="10">Y</text>
        {:else}
          <line x1="32" y1="36" x2="54" y2="42" stroke="#ff8a3d" stroke-width="2.5" />
          <text x="55" y="45" fill="#ff8a3d" font-size="10">X</text>
          <line x1="32" y1="36" x2="32" y2="12" stroke="#5fd38d" stroke-width="2.5" />
          <text x="28" y="10" fill="#5fd38d" font-size="10">Y</text>
          <line x1="32" y1="36" x2="12" y2="46" stroke="#4dd4c6" stroke-width="2.5" />
          <text x="4" y="54" fill="#4dd4c6" font-size="10">Z</text>
        {/if}
        <circle cx="32" cy="32" r="3" fill="var(--muted)" />
      </svg>
    </div>

    <div class="hud" style={startInset()}>
      <div class="hud-summary">
        <span class="hud-chip num" data-entities>
          {t('editor.entities')}: {localizedNumber(sceneStats.entities)}
        </span>
        <span class="hud-chip num" data-drawcalls title={t('editor.drawCalls')}>
          {t('editor.drawCalls')}: {localizedNumber(drawCalls)}
        </span>
        <span class="hud-chip num" data-fps>
          {localizedNumber(stats.fps)} FPS
        </span>
        {#if stats.instances > 0}
          <span class="hud-chip num" title={t('editor.instancing')}>
            ⧉ {localizedNumber(stats.instances)}
          </span>
        {/if}
      </div>
      <div class="meter-block" data-budget-meter>
        <div class="meter-row" class:over={sceneStats.triangles > budget.maxTriangles}>
          <span>△</span>
          <div class="meter"><i style={`width:${percent(sceneStats.triangles, budget.maxTriangles)}%`}></i></div>
          <span class="num">
            {localizedNumber(sceneStats.triangles)}/{localizedNumber(budget.maxTriangles)}
          </span>
        </div>
        <div class="meter-row" class:over={sceneStats.lights > budget.maxLights}>
          <span>☀</span>
          <div class="meter"><i style={`width:${percent(sceneStats.lights, budget.maxLights)}%`}></i></div>
          <span class="num">{localizedNumber(sceneStats.lights)}/{localizedNumber(budget.maxLights)}</span>
        </div>
        <div class="meter-row" class:over={drawCalls > budget.maxDrawCalls}>
          <span>▭</span>
          <div class="meter"><i style={`width:${percent(drawCalls, budget.maxDrawCalls)}%`}></i></div>
          <span class="num">{localizedNumber(drawCalls)}/{localizedNumber(budget.maxDrawCalls)}</span>
        </div>
        {#if overBudget.length}
          <div class="budget-warning">{t('editor.budgetOver')}: {overBudget[0]}</div>
        {:else}
          <div class="budget-ok">{t('editor.budgetOk')} · {t(('editor.preset.' + activePreset) as TextKey)}</div>
        {/if}
      </div>
    </div>

    {#if readoutValues}
      <div class="readout" class:live={readoutValues.live} style={endInset()} data-readout>
        <div class="readout-head">
          <strong>{t('editor.readout')}</strong>
          <span class="muted num">
            {readoutValues.count > 1 ? t('editor.multiSelected', { count: localizedNumber(readoutValues.count) }) : ''}
          </span>
        </div>
        <div class="readout-row">
          <span class="muted">{t('editor.rdPosition')}</span>
          <span class="num">{localVec(readoutValues.position)} {t('editor.meters')}</span>
        </div>
        <div class="readout-row">
          <span class="muted">{t('editor.rdRotation')}</span>
          <span class="num">{localVec(readoutValues.rotationDeg, 1)}°</span>
        </div>
        <div class="readout-row">
          <span class="muted">{t('editor.rdScale')}</span>
          <span class="num">{localVec(readoutValues.scale)}</span>
        </div>
      </div>
    {/if}

    <div class="canvas-hint muted" style={endInset()}>
      {editor.viewportTool === 'select' ? t('editor.hoverHint') : t('editor.gizmoHint')}
    </div>
  {/if}
</div>

<style>
  .canvas-wrap {
    position: relative;
    flex: 1;
    min-height: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg);
  }

  .canvas-wrap :global(canvas) {
    display: block;
    width: 100% !important;
    height: 100% !important;
    touch-action: none;
    user-select: none;
  }

  .webgl-fallback {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: radial-gradient(circle at 30% 20%, var(--bg-soft), var(--bg) 70%);
    padding: 24px;
  }

  .fallback-card {
    max-width: 420px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--bg-elev);
    padding: 22px 24px;
    text-align: center;
  }

  .fallback-icon {
    font-size: 34px;
    color: var(--accent);
    line-height: 1;
    margin-bottom: 8px;
  }

  .fallback-card h3 {
    margin: 0 0 6px;
    font-size: 16px;
  }

  .fallback-card p {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .marquee {
    position: absolute;
    border: 1.5px dashed var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    pointer-events: none;
    z-index: 6;
  }

  .canvas-tools {
    position: absolute;
    top: 10px;
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    pointer-events: auto;
    z-index: 5;
  }

  .seg {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: color-mix(in srgb, var(--bg-elev) 90%, transparent);
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.16);
    backdrop-filter: blur(6px);
  }

  .seg button {
    border: 0;
    background: transparent;
    border-radius: 6px;
    padding: 3px 7px;
    font-size: 11.5px;
    color: var(--muted);
    white-space: nowrap;
  }

  .seg button:hover {
    color: var(--text);
    background: var(--bg-soft);
  }

  .seg button.active {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
  }

  .seg select {
    border: 0;
    background: transparent;
    font-size: 11px;
    color: var(--text);
    padding: 2px 2px;
    border-radius: 5px;
  }

  .seg select:hover {
    background: var(--bg-soft);
  }

  .snap-seg.active {
    border-color: color-mix(in srgb, var(--accent-2) 55%, var(--line));
  }

  .snap-badge {
    position: absolute;
    top: 86px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 5;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--text);
    padding: 3px 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg-elev) 88%, transparent);
    pointer-events: none;
  }

  .snap-dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent-2);
    margin-inline-end: 5px;
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-2) 30%, transparent);
  }

  .compass {
    position: absolute;
    top: 110px;
    display: flex;
    justify-content: flex-end;
    pointer-events: none;
    z-index: 5;
  }

  .compass svg {
    border: 1px solid var(--line);
    border-radius: 50%;
    background: color-mix(in srgb, var(--bg-elev) 82%, transparent);
    backdrop-filter: blur(5px);
  }

  .hud {
    position: absolute;
    bottom: 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    align-items: flex-start;
    pointer-events: none;
    z-index: 5;
    max-width: 260px;
  }

  .hud-summary {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }

  .hud-chip {
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg-elev) 88%, transparent);
    color: var(--text);
  }

  .meter-block {
    width: 230px;
    padding: 6px 8px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg-elev) 88%, transparent);
    backdrop-filter: blur(5px);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .meter-row {
    display: grid;
    grid-template-columns: 14px 1fr auto;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    color: var(--muted);
  }

  .meter-row .num {
    font-size: 9.5px;
    min-width: 70px;
    text-align: end;
  }

  .meter-row.over {
    color: var(--danger);
  }

  .meter {
    height: 4px;
    border-radius: 999px;
    background: var(--bg-soft);
    overflow: hidden;
  }

  .meter i {
    display: block;
    height: 100%;
    background: var(--accent-2);
    border-radius: inherit;
  }

  .meter-row.over .meter i {
    background: var(--danger);
  }

  .budget-ok {
    font-size: 9.5px;
    color: var(--ok);
    margin-top: 1px;
  }

  .budget-warning {
    font-size: 9.5px;
    color: var(--danger);
    margin-top: 1px;
  }

  .readout {
    position: absolute;
    bottom: 10px;
    padding: 7px 10px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg-elev) 90%, transparent);
    backdrop-filter: blur(5px);
    font-size: 11px;
    min-width: 200px;
    pointer-events: none;
    z-index: 5;
  }

  .readout.live {
    border-color: var(--accent);
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 45%, transparent);
  }

  .readout-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 2px;
  }

  .readout-head strong {
    font-size: 10.5px;
    color: var(--accent);
  }

  .readout-row {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    line-height: 1.5;
  }

  .readout-row .muted {
    font-size: 10px;
  }

  .readout-row .num {
    font-size: 10.5px;
  }

  .viewpoints {
    max-width: 100%;
  }

  .viewpoint-chip {
    display: inline-flex;
    align-items: center;
    border-radius: 6px;
    overflow: hidden;
    background: color-mix(in srgb, var(--accent-2) 14%, transparent);
  }

  .viewpoint-chip button {
    padding: 3px 6px;
    font-size: 11px;
    color: var(--text);
  }

  .viewpoint-chip .chip-x {
    padding-inline: 4px;
    color: var(--muted);
  }

  .canvas-hint {
    position: absolute;
    bottom: 10px;
    font-size: 10.5px;
    padding: 3px 9px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--bg-elev) 82%, transparent);
    border: 1px solid var(--line);
    pointer-events: none;
    max-width: 46%;
    text-align: end;
    z-index: 4;
  }

  :global(:root[data-weak='1']) .seg,
  :global(:root[data-weak='1']) .meter-block,
  :global(:root[data-weak='1']) .readout,
  :global(:root[data-weak='1']) .compass svg {
    backdrop-filter: none !important;
  }
</style>
