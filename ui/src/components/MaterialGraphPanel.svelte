<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import * as THREE from 'three';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  const NODE_W = 176;
  const NODE_H = 76;

  let report = $state<any>(null);
  let draft = $state<any>({ schemaVersion: 1, activeGraphId: '', graphs: [], assignments: [] });
  let selectedGraphId = $state('');
  let selectedNodeId = $state('');
  let assignedNodeId = $state('');
  let pendingConn = $state<any>(null);
  let preview = $state<any>(null);
  let issues = $state<any[]>([]);
  let compiled = $state<any>(null);
  let sentencesFa = $state<string[]>([]);
  let sentencesEn = $state<string[]>([]);
  let cost = $state<any>(null);
  let rejectMsg = $state('');
  let error = $state('');
  let busy = $state('');
  let expanded = $state(false);
  let dragState = $state<any>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);

  let current = $derived(
    draft.graphs.find((g: any) => g.id === selectedGraphId) ?? draft.graphs[0] ?? null
  );
  let selectedNode = $derived(
    current ? current.nodes.find((n: any) => n.id === selectedNodeId) ?? null : null
  );
  let uniforms = $derived(compiled?.threeUniforms ?? null);

  let renderer: THREE.WebGLRenderer | null = null;
  let sphereMat: THREE.MeshStandardMaterial | null = null;
  let sphere: THREE.Mesh | null = null;
  let raf = 0;
  let shaderUniforms: Record<string, { value: any }> = {};

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  function applyReport(res: any, keepDraft = false) {
    if (!keepDraft) {
      draft = {
        schemaVersion: res.schemaVersion ?? 1,
        activeGraphId: res.activeGraphId ?? '',
        graphs: res.graphs ?? [],
        assignments: res.assignments ?? []
      };
      selectedGraphId = draft.activeGraphId || draft.graphs[0]?.id || '';
      const a = draft.assignments.find((x: any) => x.graphId === selectedGraphId);
      assignedNodeId = a?.nodeId ?? '';
    }
    report = res;
    issues = res.issues ?? [];
    compiled = res.compiled ?? null;
    sentencesFa = compiled?.sentencesFa ?? [];
    sentencesEn = compiled?.sentencesEn ?? [];
    cost = res.cost ?? compiled?.cost ?? null;
    error = '';
  }

  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      const res = await api.materialGraph(pid);
      applyReport(res, false);
    } catch (e) {
      error = errText(e);
    }
  }

  onMount(() => void loadAll());
  onDestroy(() => {
    if (raf) cancelAnimationFrame(raf);
    if (renderer) {
      renderer.dispose();
      renderer = null;
    }
  });

  $effect(() => {
    const h = editor.hash;
    const pid = editor.projectId;
    void h;
    if (!pid) return;
    void loadAll();
  });

  $effect(() => {
    if (typeof document === 'undefined') return;
    document.body.classList.toggle('triadia-mat-expanded', expanded);
    return () => document.body.classList.remove('triadia-mat-expanded');
  });

  $effect(() => {
    const canvas = canvasEl;
    if (!canvas) return;
    if (!renderer) {
      renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
      renderer.setPixelRatio(Math.min(2, window.devicePixelRatio || 1));
      renderer.setSize(260, 180, false);
    }
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(38, 260 / 180, 0.1, 20);
    camera.position.set(0, 0.25, 3.1);
    camera.lookAt(0, 0, 0);
    const geo = new THREE.SphereGeometry(1, 48, 32);
    sphereMat = new THREE.MeshStandardMaterial({ color: '#cccccc', roughness: 0.5, metalness: 0 });
    sphere = new THREE.Mesh(geo, sphereMat);
    scene.add(sphere);
    const key = new THREE.DirectionalLight('#ffffff', 2.4);
    key.position.set(2, 3, 4);
    scene.add(key);
    const rimLight = new THREE.DirectionalLight('#9bd7ff', 1.1);
    rimLight.position.set(-3, 1, -2);
    scene.add(rimLight);
    scene.add(new THREE.AmbientLight('#404a5c', 1.2));
    const start = performance.now();
    const tick = () => {
      raf = requestAnimationFrame(tick);
      if (sphere) sphere.rotation.y = (performance.now() - start) * 0.00025;
      if (shaderUniforms.uTime) shaderUniforms.uTime.value = (performance.now() - start) / 1000;
      if (renderer) renderer.render(scene, camera);
    };
    tick();
    return () => {
      cancelAnimationFrame(raf);
      geo.dispose();
      sphereMat?.dispose();
    };
  });

  $effect(() => {
    const u = uniforms;
    if (!sphereMat || !u) return;
    sphereMat.color.set(u.baseColor ?? '#cccccc');
    sphereMat.roughness = Number(u.roughness ?? 0.5);
    sphereMat.metalness = Number(u.metallic ?? 0);
    sphereMat.emissive.set(u.emission ?? '#000000');
    sphereMat.emissiveIntensity = Number(u.emissionStrength ?? 0);
    sphereMat.transparent = Boolean(u.transparent);
    sphereMat.opacity = Number(u.alpha ?? 1);
    sphereMat.needsUpdate = true;
    if (!sphereMat.userData.triGraph) {
      sphereMat.userData.triGraph = true;
      const shaderU = {
        uTime: { value: 0 },
        uFresnel: { value: 0 },
        uNoiseAmp: { value: 0 },
        uNoiseScale: { value: 2 },
        uTimeSpeed: { value: 0 },
        uToon: { value: 0 }
      };
      shaderUniforms = shaderU;
      sphereMat.userData.shaderUniforms = shaderU;
      sphereMat.onBeforeCompile = (shader) => {
        Object.assign(shader.uniforms, shaderU);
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
float triNoiseM(vec2 p) {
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
float tN = triNoiseM(nUv);
diffuseColor.rgb *= mix(1.0, 0.65 + 0.7 * tN, min(1.0, uNoiseAmp));
if (uToon > 0.5) {
  diffuseColor.rgb *= mix(0.58, 1.0, step(0.0, normal.y));
}
float tRim = pow(1.0 - clamp(dot(normalize(normal), normalize(vViewPosition)), 0.0, 1.0), 3.0);
totalEmissiveRadiance += vec3(0.55, 0.78, 1.0) * tRim * uFresnel;
totalEmissiveRadiance += diffuseColor.rgb * tN * uNoiseAmp * 0.15;`
          );
      };
      sphereMat.customProgramCacheKey = () => 'tri-mat-panel';
    }
    sphereMat.userData.shaderUniforms.uFresnel.value = Number(u.fresnel ?? 0);
    sphereMat.userData.shaderUniforms.uNoiseAmp.value = Number(u.noiseStrength ?? 0);
    sphereMat.userData.shaderUniforms.uNoiseScale.value = Number(u.noiseScale ?? 2);
    sphereMat.userData.shaderUniforms.uTimeSpeed.value = Number(u.timeSpeed ?? 0);
    sphereMat.userData.shaderUniforms.uToon.value = u.toon ? 1 : 0;
  });

  async function runPreview() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'preview';
    try {
      const res = await api.materialGraphPreview(pid, { materialGraphConfig: draft });
      preview = res.preview;
      compiled = res.compiled;
      issues = res.issues ?? [];
      sentencesFa = res.sentencesFa ?? [];
      sentencesEn = res.sentencesEn ?? [];
      cost = res.cost ?? res.compiled?.cost ?? null;
      error = '';
    } catch (e) {
      preview = null;
      error = errText(e);
      if (e instanceof ApiError && e.busError) {
        const be = e.busError as any;
        issues = be.issues?.length ? be.issues : [be];
      }
    } finally {
      busy = '';
    }
  }

  async function applyGraph() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'apply';
    try {
      const res = await api.materialGraphApply(pid, { materialGraphConfig: draft, confirmed: true });
      preview = null;
      toast(t('mat.applied'), 'ok');
      await refreshProject();
      applyReport(res.report, false);
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function undoChange() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'undo';
    try {
      await api.undo(pid);
      toast(t('mat.undone'), 'ok');
      await refreshProject();
      await loadAll();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  function loadTemplate(id: string) {
    const tpl = (report?.templates ?? []).find((g: any) => g.id === id);
    if (!tpl) return;
    const copy = JSON.parse(JSON.stringify(tpl));
    draft.graphs = [copy];
    draft.activeGraphId = copy.id;
    draft.assignments = draft.assignments.filter((a: any) => a.graphId === copy.id);
    selectedGraphId = copy.id;
    selectedNodeId = '';
    pendingConn = null;
    toast(t('mat.templateLoaded'), 'info');
    void runPreview();
  }

  function updateAssignment(value: string) {
    assignedNodeId = value;
    if (!current) return;
    draft.assignments = draft.assignments.filter((a: any) => a.graphId !== current.id);
    if (value) draft.assignments.push({ nodeId: value, graphId: current.id });
    void runPreview();
  }

  function spec(kind: string): any {
    return (report?.nodeCatalog ?? []).find((s: any) => s.kind === kind);
  }
  function pinsOf(kind: string): any[] {
    return spec(kind)?.pins ?? [];
  }
  function nodeName(kind: string): string {
    const s = spec(kind);
    return s ? loc(s.nameFa, s.nameEn) : kind;
  }
  function nodeSummary(n: any): string {
    if (n.kind === 'color' || n.kind === 'emission') return n.color;
    if (n.kind === 'texture' || n.kind === 'normal') return n.assetId || '—';
    if (n.kind === 'roughness' || n.kind === 'metalness' || n.kind === 'value') return String(n.value);
    if (n.kind === 'emission' || n.kind === 'fresnel' || n.kind === 'refraction') return String(n.strength);
    if (n.kind === 'noise' || n.kind === 'time') return `${n.scale || 1} × ${n.speed || 0}`;
    return '';
  }
  function pinColor(kind: string): string {
    return kind === 'color' ? '#ffb703' : kind === 'texture' ? '#9bd65b' : '#4dd4c6';
  }
  function maxX(): number {
    return current && current.nodes.length ? Math.max(...current.nodes.map((n: any) => Number(n.x) || 0)) : 0;
  }
  function maxY(): number {
    return current && current.nodes.length ? Math.max(...current.nodes.map((n: any) => Number(n.y) || 0)) : 0;
  }
  function viewW(): number {
    return Math.max(720, maxX() + NODE_W + 60);
  }
  function viewH(): number {
    return Math.max(340, maxY() + NODE_H + 50);
  }
  function pinPos(node: any, pin: any): { x: number; y: number } {
    const siblings = pinsOf(node.kind).filter((p: any) => p.direction === pin.direction);
    const idx = Math.max(0, siblings.findIndex((p: any) => p.id === pin.id));
    const x = pin.direction === 'out' ? Number(node.x) + NODE_W : Number(node.x);
    return { x, y: Number(node.y) + 24 + idx * 15 };
  }
  function edgePath(e: any): string {
    if (!current) return '';
    const from = current.nodes.find((n: any) => n.id === e.from);
    const to = current.nodes.find((n: any) => n.id === e.to);
    if (!from || !to) return '';
    const fp = pinsOf(from.kind).find((p: any) => p.id === e.fromPin && p.direction === 'out');
    const tp = pinsOf(to.kind).find((p: any) => p.id === e.toPin && p.direction === 'in');
    if (!fp || !tp) return '';
    const a = pinPos(from, fp);
    const b = pinPos(to, tp);
    const dx = Math.max(30, Math.abs(b.x - a.x) * 0.45) * (b.x >= a.x ? 1 : -1);
    return `M ${a.x} ${a.y} C ${a.x + dx} ${a.y}, ${b.x - dx} ${b.y}, ${b.x} ${b.y}`;
  }
  function svgPoint(ev: PointerEvent) {
    const rect = (document.querySelector('[data-mat-svg]') as SVGSVGElement).getBoundingClientRect();
    return { x: ((ev.clientX - rect.left) / rect.width) * viewW(), y: ((ev.clientY - rect.top) / rect.height) * viewH() };
  }
  function startDrag(ev: PointerEvent, node: any) {
    if ((ev.target as HTMLElement).closest('[data-mat-pin]')) return;
    selectedNodeId = node.id;
    const p = svgPoint(ev);
    dragState = { id: node.id, dx: Number(node.x) - p.x, dy: Number(node.y) - p.y };
  }
  function moveDrag(ev: PointerEvent) {
    if (!dragState || !current) return;
    const n = current.nodes.find((x: any) => x.id === dragState.id);
    if (!n) return;
    const p = svgPoint(ev);
    n.x = Math.max(0, Math.round(p.x + dragState.dx));
    n.y = Math.max(0, Math.round(p.y + dragState.dy));
  }
  function endDrag() {
    if (dragState) {
      dragState = null;
      void runPreview();
    }
  }
  function clickPin(nodeId: string, pin: any) {
    rejectMsg = '';
    if (pin.direction === 'out') {
      pendingConn = { nodeId, pinId: pin.id, kind: pin.kind };
      return;
    }
    if (!pendingConn) {
      rejectMsg = t('mat.connectHint');
      return;
    }
    if (pendingConn.nodeId === nodeId) {
      rejectMsg = t('mat.connectRejected', { reason: loc('گره به خودش وصل نمی‌شه', 'a node cannot connect to itself') });
      pendingConn = null;
      return;
    }
    if (pendingConn.kind !== pin.kind) {
      rejectMsg = t('mat.connectRejected', { reason: loc(`نوع ${pendingConn.kind} به ${pin.kind}`, `${pendingConn.kind} to ${pin.kind}`) });
      pendingConn = null;
      return;
    }
    if (!current) return;
    if (current.edges.some((e: any) => e.to === nodeId && e.toPin === pin.id)) {
      rejectMsg = t('mat.connectRejected', { reason: loc('این ورودی اتصال داره', 'input is already connected') });
      pendingConn = null;
      return;
    }
    let n = current.edges.length + 1;
    let id = `e${n}`;
    while (current.edges.some((e: any) => e.id === id)) id = `e${++n}`;
    current.edges.push({ id, from: pendingConn.nodeId, fromPin: pendingConn.pinId, to: nodeId, toPin: pin.id });
    pendingConn = null;
    void runPreview();
  }
  function addNode(kind: string) {
    if (!current) return;
    const g = current;
    let i = g.nodes.length + 1;
    let id = `${kind}${i}`;
    while (g.nodes.some((n: any) => n.id === id)) id = `${kind}${++i}`;
    const node: any = {
      id,
      kind,
      color: kind === 'emission' ? '#ff7a18' : '#c9d1d9',
      value: kind === 'roughness' ? 0.5 : 0,
      strength: 1,
      scale: 2,
      speed: 0,
      assetId: '',
      x: 40 + (g.nodes.length % 3) * 210,
      y: 50 + Math.floor(g.nodes.length / 3) * 140
    };
    g.nodes.push(node);
    selectedNodeId = id;
    void runPreview();
  }
  function deleteSelectedNode() {
    if (!current || !selectedNode) return;
    current.nodes = current.nodes.filter((n: any) => n.id !== selectedNode.id);
    current.edges = current.edges.filter((e: any) => e.from !== selectedNode.id && e.to !== selectedNode.id);
    selectedNodeId = '';
    void runPreview();
  }
  function shownSentences(): string[] {
    return i18n.locale === 'fa' ? sentencesFa : sentencesEn;
  }
</script>

<div class="mat-panel" class:expanded data-mat-panel>
  <div class="head-row">
    <h3>{t('mat.title')}</h3>
    <button class="mini primary" data-mat-expand onclick={() => (expanded = !expanded)}>
      {expanded ? t('mat.collapse') : t('mat.expand')}
    </button>
  </div>
  <p class="muted small">{t('mat.intro')}</p>
  {#if error}<p class="warn-line" data-mat-error>{error}</p>{/if}

  {#if report}
    <section class="box" data-mat-preview-box>
      <div class="head-row">
        <strong class="tiny">{t('mat.preview')}</strong>
        <span class="muted tiny">{t('mat.previewHint')}</span>
      </div>
      <div class="preview-wrap">
        <canvas bind:this={canvasEl} width="260" height="180" data-mat-preview-canvas></canvas>
        {#if cost}
          <div class="cost-card" data-mat-cost data-mat-within={String(cost.withinBudget)}>
            <span class="tiny">{t('mat.cost')}</span>
            <strong class="num">{localizedNumber(cost.score)} / {localizedNumber(cost.budget)}</strong>
            <span class="muted tiny">{cost.level} · {cost.preset}</span>
            <span class={cost.withinBudget ? 'ok-line tiny' : 'warn-line tiny'}>
              {cost.withinBudget ? t('mat.costOk') : t('mat.costOver')}
            </span>
          </div>
        {/if}
      </div>
      {#if cost?.warningFa || cost?.warningEn}
        <p class="warn-line" data-mat-warning>{loc(cost.warningFa ?? '', cost.warningEn ?? '')}</p>
      {/if}
      <p class="muted tiny">{t('mat.compatNote')}</p>
      <p class="muted tiny">{t('mat.srgb')}</p>
    </section>

    <section class="box" data-mat-templates>
      <strong class="tiny">{t('mat.presets')}</strong>
      <div class="chips">
        {#each report.templatesMeta ?? [] as tpl}
          <button class="mini" data-mat-template={tpl.id} title={loc(tpl.descriptionFa, tpl.descriptionEn)} onclick={() => loadTemplate(tpl.id)}>
            {loc(tpl.nameFa, tpl.nameEn)}
          </button>
        {/each}
      </div>
    </section>

    {#if current}
      <div class="row-actions">
        <button class="mini primary" data-mat-apply disabled={busy === 'apply' || busy === 'preview'} onclick={applyGraph}>{t('mat.apply')}</button>
        <button class="mini" data-mat-undo disabled={busy === 'undo'} onclick={undoChange}>{t('mat.undo')}</button>
        <span class="muted tiny num" data-mat-count>{localizedNumber(current.nodes.length)} / {localizedNumber(current.edges.length)}</span>
      </div>
      <label class="field">
        <span class="tiny">{t('mat.assign')}</span>
        <select data-mat-assign value={assignedNodeId} onchange={(e) => updateAssignment(e.currentTarget.value)}>
          <option value="">{t('mat.noAssign')}</option>
          {#each report.meshNodes ?? [] as n}
            <option value={n.id}>{n.name}</option>
          {/each}
        </select>
      </label>

      {#if preview?.diff}
        <section class="box" data-mat-diff>
          <strong class="tiny">{t('mat.diff')}</strong>
          <p class="muted tiny">{loc(preview.diff.summaryFa, preview.diff.summaryEn)}</p>
          {#each (i18n.locale === 'fa' ? preview.diff.humanFa : preview.diff.humanEn ?? []).slice(0, 4) as line}
            <p class="diff-line tiny">{line}</p>
          {/each}
        </section>
      {/if}

      {#if issues.length > 0}
        <section class="box" data-mat-issues>
          <strong class="tiny">{t('mat.issues')}</strong>
          {#each issues.slice(0, 4) as issue}
            <p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-mat-issue={issue.code}>
              {loc(issue.messageFa, issue.messageEn)}
              {#if issue.hintFa || issue.hintEn}<br /><span class="muted tiny">{loc(issue.hintFa, issue.hintEn)}</span>{/if}
            </p>
          {/each}
        </section>
      {/if}

      <section class="box" data-mat-sentences>
        <strong class="tiny">{t('mat.sentences')}</strong>
        {#each shownSentences() as s}
          <p class="sentence" data-mat-sentence>{s}</p>
        {/each}
      </section>

      <section class="box" data-mat-editor>
        <div class="head-row">
          <strong class="tiny">{t('mat.editor')}</strong>
          <span class="muted tiny">{t('mat.connectHint')}</span>
        </div>
        {#if pendingConn}<p class="ok-line tiny" data-mat-connect-active>output → input</p>{/if}
        {#if rejectMsg}<p class="warn-line" data-mat-reject>{rejectMsg}</p>{/if}
        <div class="canvas-scroll">
          <svg class="mat-svg" data-mat-svg width={viewW()} height={viewH()} viewBox={`0 0 ${viewW()} ${viewH()}`} onpointermove={moveDrag} onpointerup={endDrag} onpointerleave={endDrag} role="img" aria-label={t('mat.editor')}>
            {#each current.edges as e}
              <g data-mat-edge={e.id}>
                <path class="edge-hit" d={edgePath(e)} onclick={(ev) => { ev.stopPropagation(); selectedNodeId = ''; }} />
                <path class="edge-line" d={edgePath(e)} />
              </g>
            {/each}
            {#each current.nodes as n}
              <g
                data-mat-node={n.id}
                data-mat-node-kind={n.kind}
                class="node"
                class:selected={selectedNodeId === n.id}
                transform={`translate(${Number(n.x) || 0}, ${Number(n.y) || 0})`}
              >
                <rect class="node-bg" width={NODE_W} height={NODE_H} rx="10" onpointerdown={(ev) => startDrag(ev, n)} />
                <text class="node-title" x={i18n.locale === 'fa' ? NODE_W - 10 : 10} y="18" text-anchor={i18n.locale === 'fa' ? 'end' : 'start'} onpointerdown={(ev) => startDrag(ev, n)}>{nodeName(n.kind)}</text>
                <text class="node-kind" x={i18n.locale === 'fa' ? NODE_W - 10 : 10} y="34" text-anchor={i18n.locale === 'fa' ? 'end' : 'start'}>{n.kind}</text>
                {#if nodeSummary(n)}
                  <text class="node-param" x={i18n.locale === 'fa' ? NODE_W - 10 : 10} y="51" text-anchor={i18n.locale === 'fa' ? 'end' : 'start'}>{nodeSummary(n).slice(0, 22)}</text>
                {/if}
              </g>
              {#each pinsOf(n.kind) as pin}
                {@const pos = pinPos(n, pin)}
                <circle
                  class="pin"
                  data-mat-pin={`${n.id}:${pin.id}:${pin.direction}`}
                  cx={pos.x}
                  cy={pos.y}
                  r="5.5"
                  fill={pinColor(pin.kind)}
                  stroke={pendingConn && pendingConn.nodeId === n.id && pendingConn.pinId === pin.id ? '#ffffff' : '#10141c'}
                  stroke-width="2"
                  onclick={(ev) => { ev.stopPropagation(); clickPin(n.id, pin); }}
                ><title>{`${pin.id} (${pin.kind}, ${pin.direction})`}</title></circle>
              {/each}
            {/each}
          </svg>
        </div>
      </section>

      <section class="box" data-mat-palette>
        <strong class="tiny">{t('mat.palette')}</strong>
        <div class="chips">
          {#each report.nodeCatalog ?? [] as s}
            <button class="mini tiny-btn" data-mat-add={s.kind} onclick={() => addNode(s.kind)} title={loc(s.descriptionFa, s.descriptionEn)}>
              + {loc(s.nameFa, s.nameEn)}
            </button>
          {/each}
        </div>
      </section>

      {#if selectedNode}
        <section class="box" data-mat-inspector={selectedNode.id}>
          <div class="head-row">
            <strong class="tiny">{t('mat.inspector')} · {nodeName(selectedNode.kind)}</strong>
            <button class="mini" data-mat-delete-node onclick={deleteSelectedNode}>{t('mat.deleteNode')}</button>
          </div>
          {#if selectedNode.kind === 'color' || selectedNode.kind === 'emission'}
            <label class="field"><span class="tiny">{t('mat.nodeColor')}</span><input data-mat-field="color" value={selectedNode.color} onchange={(e) => { selectedNode.color = e.currentTarget.value; void runPreview(); }} /></label>
          {/if}
          {#if selectedNode.kind === 'emission' || selectedNode.kind === 'fresnel' || selectedNode.kind === 'refraction' || selectedNode.kind === 'noise'}
            <label class="field"><span class="tiny">{t('mat.nodeStrength')}</span><input type="number" step="0.05" data-mat-field="strength" value={selectedNode.strength} onchange={(e) => { selectedNode.strength = Number(e.currentTarget.value) || 0; void runPreview(); }} /></label>
          {/if}
          {#if selectedNode.kind === 'roughness' || selectedNode.kind === 'metalness' || selectedNode.kind === 'value'}
            <label class="field"><span class="tiny">{t('mat.nodeValue')}</span><input type="number" step="0.05" data-mat-field="value" value={selectedNode.value} onchange={(e) => { selectedNode.value = Number(e.currentTarget.value) || 0; void runPreview(); }} /></label>
          {/if}
          {#if selectedNode.kind === 'noise' || selectedNode.kind === 'time'}
            <label class="field"><span class="tiny">{t('mat.nodeScale')}</span><input type="number" step="0.1" data-mat-field="scale" value={selectedNode.scale} onchange={(e) => { selectedNode.scale = Number(e.currentTarget.value) || 0; void runPreview(); }} /></label>
            <label class="field"><span class="tiny">{t('mat.nodeSpeed')}</span><input type="number" step="0.1" data-mat-field="speed" value={selectedNode.speed} onchange={(e) => { selectedNode.speed = Number(e.currentTarget.value) || 0; void runPreview(); }} /></label>
          {/if}
          {#if selectedNode.kind === 'texture' || selectedNode.kind === 'normal'}
            <label class="field"><span class="tiny">{t('mat.nodeAsset')}</span><input data-mat-field="assetId" value={selectedNode.assetId} onchange={(e) => { selectedNode.assetId = e.currentTarget.value; void runPreview(); }} /></label>
          {/if}
          {#if selectedNode.kind === 'output'}
            <p class="muted tiny">{t('mat.connectHint')}</p>
          {/if}
        </section>
      {/if}

      {#if compiled?.godotShader}
        <details class="box" data-mat-shader>
          <summary class="tiny">{t('mat.godotShader')}</summary>
          <pre class="shader-code" dir="ltr">{compiled.godotShader}</pre>
        </details>
      {/if}
    {:else}
      <section class="box"><p class="muted small">{t('mat.presets')}</p></section>
    {/if}
  {/if}
</div>

<style>
  .mat-panel { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; font-size: 12px; padding: 10px 10px 24px; }
  .mat-panel.expanded { padding: 14px 18px 28px; font-size: 13px; }
  .mat-panel.expanded .mat-svg { width: 100%; height: auto; max-height: 50vh; }
  :global(body.triadia-mat-expanded .drawer.right) { position: fixed; inset: 56px 16px 16px 16px; width: auto; max-width: none; z-index: 30; background: #12161f; border: 1px solid rgba(255,255,255,0.18); border-radius: 12px; box-shadow: 0 18px 50px rgba(0,0,0,0.55); overflow: hidden; }
  h3 { margin: 2px 0; font-size: 13px; }
  .box { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; display: flex; flex-direction: column; gap: 5px; }
  .head-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .row-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .chips { display: flex; gap: 4px; flex-wrap: wrap; }
  .tiny-btn { font-size: 9.5px; padding: 2px 6px; }
  .preview-wrap { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .preview-wrap canvas { width: 260px; height: 180px; border-radius: 10px; background: radial-gradient(circle at 50% 35%, #1d2634, #0b0f16); border: 1px solid rgba(255,255,255,0.12); flex: 0 0 auto; }
  .cost-card { display: flex; flex-direction: column; gap: 2px; border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 6px 8px; min-width: 120px; }
  .canvas-scroll { overflow-x: auto; overflow-y: hidden; border: 1px solid rgba(255,255,255,0.08); border-radius: 8px; background: rgba(8,12,18,0.55); }
  .mat-svg { display: block; touch-action: none; user-select: none; }
  .node-bg { fill: #1b2230; stroke: #4c5a70; stroke-width: 1.5; cursor: grab; }
  .node.selected .node-bg { stroke: #4dd4c6; stroke-width: 2.5; }
  .node-title { fill: #eef2f8; font-size: 11px; font-weight: 700; pointer-events: none; }
  .node-kind { fill: #8b98ad; font-size: 9px; pointer-events: none; }
  .node-param { fill: #ffd166; font-size: 9.5px; pointer-events: none; }
  .pin { cursor: pointer; }
  .edge-line { fill: none; stroke: #7f8ea3; stroke-width: 2.2; pointer-events: none; }
  .edge-hit { fill: none; stroke: transparent; stroke-width: 12; }
  .sentence { margin: 0; font-size: 11px; line-height: 1.55; color: #dfe6f0; }
  .diff-line { margin: 0; color: #4dd4c6; }
  .ok-line { color: #4dd4c6; margin: 1px 0; font-size: 10.5px; }
  .warn-line { color: #ffb703; margin: 1px 0; font-size: 10.5px; line-height: 1.45; word-break: break-word; }
  .tiny { font-size: 9.5px; }
  .field { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-size: 11px; }
  .field input, .field select { max-width: 62%; }
  .shader-code { margin: 4px 0 0; max-height: 180px; overflow: auto; font-size: 9.5px; line-height: 1.4; color: #b8e6df; background: #0a0e14; padding: 6px; border-radius: 6px; }
  summary { cursor: pointer; }
</style>
