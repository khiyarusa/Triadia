<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { startPlay, stopPlay } from '../lib/play.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  const NODE_W = 176;
  const NODE_H = 78;

  let report = $state<any>(null);
  let draft = $state<any>({ schemaVersion: 1, activeGraphId: '', layoutRtl: false, graphs: [] });
  let selectedGraphId = $state('');
  let selectedNodeId = $state('');
  let selectedEdgeId = $state('');
  let pendingConn = $state<any>(null);
  let clipboard = $state<any>(null);
  let preview = $state<any>(null);
  let sentencesFa = $state<string[]>([]);
  let sentencesEn = $state<string[]>([]);
  let issues = $state<any[]>([]);
  let budget = $state<any>(null);
  let rejectMsg = $state('');
  let error = $state('');
  let busy = $state('');
  let debugFrames = $state<any[]>([]);
  let debugIndex = $state(-1);
  let debugSummary = $state<any>(null);
  let debugRunning = $state(false);
  let playFiring = $state<string[]>([]);
  let dragState = $state<any>(null);
  let expanded = $state(false);
  let debugTimer: ReturnType<typeof setInterval> | null = null;
  let playTicker: ReturnType<typeof setInterval> | null = null;

  let current = $derived(
    draft.graphs.find((g: any) => g.id === selectedGraphId) ?? draft.graphs[0] ?? null
  );
  let selectedNode = $derived(
    current ? current.nodes.find((n: any) => n.id === selectedNodeId) ?? null : null
  );
  let firingIds = $derived.by(() => {
    const set = new Set<string>(playFiring);
    if (debugIndex >= 0 && debugIndex < debugFrames.length) {
      for (const id of debugFrames[debugIndex]?.firingNodeIds ?? []) set.add(id);
    }
    return set;
  });

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  async function loadAll(keepDraft = false) {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      const res = await api.graph(pid);
      report = res;
      if (!keepDraft) {
        draft = {
          schemaVersion: res.schemaVersion ?? 1,
          activeGraphId: res.activeGraphId ?? '',
          layoutRtl: Boolean(res.layoutRtl),
          graphs: res.graphs ?? []
        };
        selectedGraphId = draft.activeGraphId || draft.graphs[0]?.id || '';
      }
      sentencesFa = res.sentencesFa ?? [];
      sentencesEn = res.sentencesEn ?? [];
      issues = res.issues ?? [];
      budget = res.budget ?? null;
      if (!selectedNodeId || !selectedNode) selectedNodeId = '';
      error = '';
    } catch (e) {
      error = errText(e);
    }
  }

  onMount(() => void loadAll());
  $effect(() => {
    if (typeof document === 'undefined') return;
    document.body.classList.toggle('triadia-graph-expanded', expanded);
    return () => document.body.classList.remove('triadia-graph-expanded');
  });
  onDestroy(() => {
    if (typeof document !== 'undefined') document.body.classList.remove('triadia-graph-expanded');
    if (debugTimer) clearInterval(debugTimer);
    if (playTicker) clearInterval(playTicker);
  });

  $effect(() => {
    const h = editor.hash;
    const pid = editor.projectId;
    void h;
    if (!pid) return;
    void loadAll();
  });

  $effect(() => {
    const running = editor.playRunning;
    if (running) {
      startPlayPoll();
    } else {
      if (playTicker) clearInterval(playTicker);
      playTicker = null;
      playFiring = [];
    }
  });

  async function runPreview() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'preview';
    try {
      const res = await api.graphPreview(pid, { graphConfig: draft });
      preview = res.preview;
      sentencesFa = res.sentencesFa ?? [];
      sentencesEn = res.sentencesEn ?? [];
      issues = res.issues ?? [];
      budget = res.budget ?? budget;
      error = '';
    } catch (e) {
      preview = null;
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function applyGraph() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'apply';
    try {
      const res = await api.graphApply(pid, { graphConfig: draft, confirmed: true });
      preview = null;
      sentencesFa = res.sentencesFa ?? sentencesFa;
      sentencesEn = res.sentencesEn ?? sentencesEn;
      toast(t('graph.applied'), 'ok');
      await refreshProject();
      await loadAll();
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
      toast(t('graph.undone'), 'ok');
      await refreshProject();
      await loadAll();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  function cloneTemplate(id: string) {
    const tpl = (report?.templates ?? []).find((g: any) => g.id === id);
    if (!tpl) return;
    const copy = JSON.parse(JSON.stringify(tpl));
    draft = { ...draft, activeGraphId: copy.id, graphs: [copy] };
    selectedGraphId = copy.id;
    selectedNodeId = '';
    selectedEdgeId = '';
    pendingConn = null;
    toast(t('graph.templateLoaded'), 'info');
    void runPreview();
  }

  function catalogueSpec(kind: string): any {
    return (report?.catalogue ?? []).find((s: any) => s.kind === kind);
  }

  function pinsOf(kind: string): any[] {
    return catalogueSpec(kind)?.pins ?? [];
  }

  function nodeName(kind: string): string {
    const spec = catalogueSpec(kind);
    if (!spec) return kind;
    return i18n.locale === 'fa' ? spec.nameFa : spec.nameEn;
  }

  function nodeSummary(n: any): string {
    if (n.text) return n.text;
    if (n.var) return `${n.var} ${n.op || ''} ${n.value ?? ''}`.trim().slice(0, 26);
    if (n.kind === 'condition_chance' || n.kind === 'action_score' || n.kind === 'value_number') {
      return String(n.amount);
    }
    return '';
  }

  function nodeValueStr(n: any): string {
    if (n.value === null || n.value === undefined) return '';
    return String(n.value);
  }

  function setNodeValue(n: any, raw: string) {
    const v = current?.variables?.find((x: any) => x.id === n.var);
    if (v?.kind === 'bool') {
      n.value = raw === 'true' || raw === 'بله';
    } else if (v?.kind === 'string') {
      n.value = raw;
    } else {
      const num = Number(raw);
      n.value = Number.isFinite(num) ? num : raw;
    }
    void runPreview();
  }

  function nextNodeId(graph: any, prefix: string): string {
    let i = graph.nodes.length + 1;
    let id = `${prefix}${i}`;
    while (graph.nodes.some((n: any) => n.id === id)) {
      i += 1;
      id = `${prefix}${i}`;
    }
    return id;
  }

  function addNode(kind: string) {
    if (!current) return;
    const g = current;
    const spec = catalogueSpec(kind);
    const cat = spec?.category ?? 'action';
    const firstVar = g.variables?.[0]?.id ?? '';
    const firstTimer = g.timers?.[0]?.id ?? '';
    const node: any = {
      id: nextNodeId(g, 'n'),
      kind,
      var: kind === 'condition_compare' || kind === 'action_set_var' ? firstVar : '',
      op: kind === 'condition_compare' ? 'gte' : kind === 'action_set_var' ? 'set' : '',
      amount: kind === 'condition_chance' ? 100 : 1,
      flag: false,
      text:
        kind === 'event_key'
          ? 'space'
          : kind === 'event_timer' || kind === 'action_timer'
            ? firstTimer
            : kind === 'action_sound'
              ? 'pickup'
              : kind === 'event_touch' || kind === 'action_spawn'
                ? 'coin'
                : kind === 'action_text'
                  ? 'hello'
                  : '',
      seconds: kind === 'action_timer' ? 0.5 : 0,
      value: kind === 'condition_compare' || kind === 'action_set_var' ? 0 : null,
      x: 40 + (g.nodes.length % 3) * 230,
      y: 60 + Math.floor(g.nodes.length / 3) * 150
    };
    if (kind === 'value_number') node.amount = 1;
    g.nodes.push(node);
    selectedNodeId = node.id;
    selectedEdgeId = '';
    toast(t('graph.addedNode', { name: nodeName(kind) }), 'info');
    void runPreview();
  }

  function deleteSelectedNode() {
    if (!current || !selectedNode) return;
    current.nodes = current.nodes.filter((n: any) => n.id !== selectedNode.id);
    current.edges = current.edges.filter((e: any) => e.from !== selectedNode.id && e.to !== selectedNode.id);
    selectedNodeId = '';
    void runPreview();
  }

  function deleteSelectedEdge() {
    if (!current || !selectedEdgeId) return;
    current.edges = current.edges.filter((e: any) => e.id !== selectedEdgeId);
    selectedEdgeId = '';
    void runPreview();
  }

  function clickPin(nodeId: string, pin: any) {
    rejectMsg = '';
    if (pin.direction === 'out') {
      pendingConn = { nodeId, pinId: pin.id, kind: pin.kind };
      return;
    }
    if (!pendingConn) {
      rejectMsg = t('graph.connectHint');
      return;
    }
    if (pendingConn.nodeId === nodeId) {
      rejectMsg = t('graph.connectSelf');
      pendingConn = null;
      return;
    }
    if (pendingConn.kind !== pin.kind) {
      rejectMsg = t('graph.connectType', { from: pendingConn.kind, to: pin.kind });
      pendingConn = null;
      return;
    }
    const g = current;
    if (!g) return;
    if (g.edges.some((e: any) => e.to === nodeId && e.toPin === pin.id)) {
      rejectMsg = t('graph.connectOccupied');
      pendingConn = null;
      return;
    }
    let n = g.edges.length + 1;
    let eid = `e${n}`;
    while (g.edges.some((e: any) => e.id === eid)) {
      n += 1;
      eid = `e${n}`;
    }
    g.edges.push({ id: eid, from: pendingConn.nodeId, fromPin: pendingConn.pinId, to: nodeId, toPin: pin.id });
    pendingConn = null;
    toast(t('graph.connected'), 'ok');
    void runPreview();
  }

  function maxX(): number {
    if (!current || current.nodes.length === 0) return 0;
    return Math.max(...current.nodes.map((n: any) => Number(n.x) || 0));
  }
  function maxY(): number {
    if (!current || current.nodes.length === 0) return 0;
    return Math.max(...current.nodes.map((n: any) => Number(n.y) || 0));
  }
  function displayX(n: any): number {
    const x = Number(n.x) || 0;
    return draft.layoutRtl ? maxX() - x : x;
  }
  function viewW(): number {
    return Math.max(760, maxX() + NODE_W + 100);
  }
  function viewH(): number {
    return Math.max(430, maxY() + NODE_H + 80);
  }
  function pinPos(node: any, pin: any): { x: number; y: number } {
    const side = draft.layoutRtl
      ? pin.direction === 'out'
        ? displayX(node)
        : displayX(node) + NODE_W
      : pin.direction === 'out'
        ? displayX(node) + NODE_W
        : displayX(node);
    const siblings = pinsOf(node.kind).filter((p: any) => p.direction === pin.direction);
    const idx = Math.max(0, siblings.findIndex((p: any) => p.id === pin.id));
    return { x: side, y: (Number(node.y) || 0) + 26 + idx * 16 };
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
    const dx = Math.max(40, Math.abs(b.x - a.x) * 0.45) * (b.x >= a.x ? 1 : -1);
    return `M ${a.x} ${a.y} C ${a.x + dx} ${a.y}, ${b.x - dx} ${b.y}, ${b.x} ${b.y}`;
  }
  function pinColor(kind: string): string {
    return kind === 'exec' ? '#ffb703' : kind === 'number' ? '#4dd4c6' : kind === 'bool' ? '#ff7aa2' : '#9bd65b';
  }

  function svgPoint(ev: PointerEvent): { x: number; y: number } {
    const svg = (ev.currentTarget as SVGElement).ownerSVGElement ?? (ev.currentTarget as SVGElement);
    const rect = (document.querySelector('[data-graph-svg]') as SVGSVGElement).getBoundingClientRect();
    const vbW = viewW();
    const vbH = viewH();
    return {
      x: ((ev.clientX - rect.left) / rect.width) * vbW,
      y: ((ev.clientY - rect.top) / rect.height) * vbH
    };
  }
  function startDrag(ev: PointerEvent, node: any) {
    if ((ev.target as HTMLElement).closest('[data-graph-pin]')) return;
    selectedNodeId = node.id;
    selectedEdgeId = '';
    const p = svgPoint(ev);
    dragState = { nodeId: node.id, dx: displayX(node) - p.x, dy: (Number(node.y) || 0) - p.y };
  }
  function moveDrag(ev: PointerEvent) {
    if (!dragState || !current) return;
    const node = current.nodes.find((n: any) => n.id === dragState.nodeId);
    if (!node) return;
    const p = svgPoint(ev);
    const nx = Math.max(0, Math.round(p.x + dragState.dx));
    const ny = Math.max(0, Math.round(p.y + dragState.dy));
    node.x = draft.layoutRtl ? Math.max(0, maxX() - nx) : nx;
    node.y = ny;
  }
  function endDrag() {
    if (dragState) {
      dragState = null;
      void runPreview();
    }
  }

  function copySubgraph() {
    if (!current || !selectedNode) {
      toast(t('graph.nothingCopied'), 'info');
      return;
    }
    const ids = new Set<string>([selectedNode.id]);
    let changed = true;
    while (changed) {
      changed = false;
      for (const e of current.edges) {
        if (ids.has(e.from) && !ids.has(e.to)) {
          ids.add(e.to);
          changed = true;
        }
      }
    }
    const nodes = current.nodes.filter((n: any) => ids.has(n.id)).map((n: any) => JSON.parse(JSON.stringify(n)));
    const edges = current.edges.filter((e: any) => ids.has(e.from) && ids.has(e.to)).map((e: any) => JSON.parse(JSON.stringify(e)));
    clipboard = { nodes, edges, graphId: current.id };
    toast(t('graph.copied', { nodes: localizedNumber(nodes.length), edges: localizedNumber(edges.length) }), 'ok');
  }
  function pasteSubgraph() {
    if (!current || !clipboard) {
      toast(t('graph.nothingCopied'), 'info');
      return;
    }
    const suffix = Date.now().toString(36).slice(-4);
    const map = new Map<string, string>();
    for (const n of clipboard.nodes) {
      let id = `${n.id}_${suffix}`;
      let k = 1;
      while (current.nodes.some((x: any) => x.id === id)) {
        id = `${n.id}_${suffix}${k}`;
        k += 1;
      }
      map.set(n.id, id);
    }
    for (const n of clipboard.nodes) {
      const copy = JSON.parse(JSON.stringify(n));
      copy.id = map.get(n.id);
      copy.x = Number(n.x) + 40;
      copy.y = Number(n.y) + 40;
      current.nodes.push(copy);
    }
    for (const e of clipboard.edges) {
      current.edges.push({
        ...JSON.parse(JSON.stringify(e)),
        id: `${e.id}_${suffix}_${current.edges.length + 1}`,
        from: map.get(e.from),
        to: map.get(e.to)
      });
    }
    toast(t('graph.pasted'), 'ok');
    void runPreview();
  }

  function addVariable() {
    if (!current) return;
    let i = (current.variables?.length ?? 0) + 1;
    let id = `v${i}`;
    while (current.variables.some((v: any) => v.id === id)) {
      i += 1;
      id = `v${i + 10}`;
    }
    current.variables.push({
      id,
      nameFa: `متغیر ${i}`,
      nameEn: `Variable ${i}`,
      kind: 'number',
      initial: 0,
      scope: 'game'
    });
    void runPreview();
  }
  function removeVariable(id: string) {
    if (!current) return;
    current.variables = current.variables.filter((v: any) => v.id !== id);
    void runPreview();
  }
  function addTimer() {
    if (!current) return;
    let i = (current.timers?.length ?? 0) + 1;
    let id = `timer${i}`;
    while (current.timers.some((x: any) => x.id === id)) {
      i += 1;
      id = `timer${i + 10}`;
    }
    current.timers.push({ id, nameFa: `تایمر ${i}`, nameEn: `Timer ${i}`, seconds: 0.5, repeating: false });
    void runPreview();
  }
  function removeTimer(id: string) {
    if (!current) return;
    current.timers = current.timers.filter((x: any) => x.id !== id);
    void runPreview();
  }
  function setInitial(v: any, raw: string) {
    if (v.kind === 'number') {
      const n = Number(raw);
      v.initial = Number.isFinite(n) ? n : 0;
    } else if (v.kind === 'bool') {
      v.initial = raw === 'true';
    } else {
      v.initial = raw;
    }
    void runPreview();
  }
  function initialStr(v: any): string {
    return typeof v.initial === 'string' ? v.initial : String(v.initial);
  }

  async function runDebug() {
    const pid = editor.projectId;
    if (!pid) return;
    if (debugRunning) {
      if (debugTimer) clearInterval(debugTimer);
      debugTimer = null;
      debugRunning = false;
      debugIndex = -1;
      return;
    }
    try {
      const res = await api.graphSimulate(pid, {});
      debugFrames = res.frames ?? [];
      debugSummary = res.summary ?? null;
      if (debugFrames.length === 0) return;
      debugRunning = true;
      debugIndex = 0;
      debugTimer = setInterval(() => {
        if (debugFrames.length === 0) return;
        debugIndex = (debugIndex + 1) % debugFrames.length;
      }, 420);
    } catch (e) {
      error = errText(e);
    }
  }

  function startPlayPoll() {
    if (playTicker) clearInterval(playTicker);
    playTicker = setInterval(async () => {
      const pid = editor.projectId;
      if (!pid || !editor.playRunning) return;
      try {
        const st = await api.playStatus(pid);
        let latest: string | null = null;
        let tick = -1;
        for (const line of st.lines ?? []) {
          const raw = String((line as any).raw ?? (line as any).line ?? line);
          const m = raw.match(/TRIADIA_GRAPH_FIRE:tick=(\d+):nodes=([^:]+)/);
          if (m && Number(m[1]) >= tick) {
            tick = Number(m[1]);
            latest = m[2];
          }
        }
        if (latest) playFiring = latest.split(',').filter(Boolean);
      } catch {
        // ignore polling errors while Play starts/stops
      }
    }, 380);
  }

  async function debugInPlay() {
    if (editor.playRunning) {
      await stopPlay();
      playFiring = [];
      return;
    }
    playFiring = [];
    await startPlay();
    if (editor.playRunning) startPlayPoll();
  }

  function firingLabel(ids: string[]): string {
    return ids.map((id) => nodeName(current?.nodes.find((n: any) => n.id === id)?.kind ?? '')).join(', ');
  }
  function debugFiringIds(): string[] {
    return debugIndex >= 0 && debugIndex < debugFrames.length ? debugFrames[debugIndex].firingNodeIds ?? [] : [];
  }
  function debugFiringLabel(): string {
    const ids = Array.from(new Set([...debugFiringIds(), ...playFiring]));
    return firingLabel(ids);
  }
  function debugScore(): number {
    if (debugIndex >= 0 && debugIndex < debugFrames.length) return debugFrames[debugIndex].score ?? 0;
    return debugSummary?.score ?? 0;
  }
  function debugWon(): boolean {
    if (debugIndex >= 0 && debugIndex < debugFrames.length) return Boolean(debugSummary?.won);
    return Boolean(debugSummary?.won);
  }
  function shownSentences(): string[] {
    return i18n.locale === 'fa' ? sentencesFa : sentencesEn;
  }
</script>

<div class="graph-panel" class:expanded data-graph-panel data-graph-expanded={String(expanded)}>
  <div class="head-row">
    <h3>{t('graph.title')}</h3>
    <button class="mini primary" data-graph-expand onclick={() => (expanded = !expanded)}>
      {expanded ? t('graph.collapse') : t('graph.expand')}
    </button>
  </div>
  <p class="muted small">{t('graph.intro')}</p>
  {#if error}<p class="warn-line" data-graph-error>{error}</p>{/if}

  {#if report}
    <section class="box" data-graph-templates>
      <strong>{t('graph.templates')}</strong>
      <div class="chips">
        {#each report.templatesMeta ?? [] as tpl}
          <button class="mini" data-graph-template={tpl.id} onclick={() => cloneTemplate(tpl.id)} title={loc(tpl.descriptionFa, tpl.descriptionEn)}>
            {loc(tpl.nameFa, tpl.nameEn)}
          </button>
        {/each}
      </div>
    </section>

    {#if current}
      <div class="row-actions">
        <button class="mini primary" data-graph-apply disabled={busy === 'apply' || busy === 'preview'} onclick={applyGraph}>{t('graph.apply')}</button>
        <button class="mini" data-graph-undo disabled={busy === 'undo'} onclick={undoChange}>{t('graph.undo')}</button>
        <label class="check small">
          <input type="checkbox" data-graph-layout-rtl bind:checked={draft.layoutRtl} onchange={() => void runPreview()} />
          {t('graph.layoutRtl')}
        </label>
        <span class="muted tiny num" data-graph-node-count>{t('graph.nodesCount', { nodes: localizedNumber(current.nodes.length), edges: localizedNumber(current.edges.length) })}</span>
      </div>

      {#if preview}
        <section class="box" data-graph-preview>
          <strong class="tiny">{t('graph.diff')}</strong>
          <p class="muted tiny">{loc(preview.diff.summaryFa, preview.diff.summaryEn)}</p>
          {#each (i18n.locale === 'fa' ? preview.diff.humanFa : preview.diff.humanEn ?? []).slice(0, 5) as line}
            <p class="diff-line tiny">{line}</p>
          {/each}
        </section>
      {/if}

      {#if issues.length > 0}
        <section class="box" data-graph-issues>
          <strong class="tiny">{t('graph.issues')}</strong>
          {#each issues.slice(0, 5) as issue}
            <p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-graph-issue={issue.code}>{loc(issue.messageFa, issue.messageEn)}</p>
          {/each}
        </section>
      {/if}

      <section class="box" data-graph-sentences>
        <strong class="tiny">{t('graph.sentences')} · {i18n.locale === 'fa' ? t('graph.sentencesFa') : t('graph.sentencesEn')}</strong>
        {#if shownSentences().length === 0}
          <p class="muted tiny">{t('graph.empty')}</p>
        {:else}
          {#each shownSentences() as s, i}
            <p class="sentence" data-graph-sentence={i}>{s}</p>
          {/each}
        {/if}
      </section>

      <section class="box" data-graph-editor>
        <div class="head-row">
          <strong class="tiny">{t('graph.editor')}</strong>
          <span class="muted tiny">{t('graph.connectHint')}</span>
        </div>
        {#if pendingConn}
          <p class="ok-line tiny" data-graph-connect-active>{t('graph.connectStart')}</p>
        {/if}
        {#if rejectMsg}
          <p class="warn-line" data-graph-reject>{rejectMsg}</p>
        {/if}
        <div class="canvas-scroll">
          <svg
            class="graph-svg"
            data-graph-svg
            width={viewW()}
            height={viewH()}
            viewBox={`0 0 ${viewW()} ${viewH()}`}
            onpointermove={moveDrag}
            onpointerup={endDrag}
            onpointerleave={endDrag}
            role="img"
            aria-label={t('graph.editor')}
          >
            {#each current.edges as e}
              <g data-graph-edge={e.id} class:selected={selectedEdgeId === e.id}>
                <path class="edge-hit" d={edgePath(e)} onclick={(ev) => { ev.stopPropagation(); selectedEdgeId = e.id; selectedNodeId = ''; }} />
                <path class="edge-line" d={edgePath(e)} stroke={selectedEdgeId === e.id ? '#ffb703' : '#7f8ea3'} />
              </g>
            {/each}
            {#each current.nodes as n}
              <g
                data-graph-node={n.id}
                data-graph-node-kind={n.kind}
                data-graph-node-fire={firingIds.has(n.id) ? 'true' : 'false'}
                class="node"
                class:selected={selectedNodeId === n.id}
                class:fire={firingIds.has(n.id)}
                transform={`translate(${displayX(n)}, ${Number(n.y) || 0})`}
              >
                <rect class="node-bg" width={NODE_W} height={NODE_H} rx="10" onpointerdown={(ev) => startDrag(ev, n)} />
                <text class="node-title" x={draft.layoutRtl ? NODE_W - 10 : 10} y="18" text-anchor={draft.layoutRtl ? 'end' : 'start'} onpointerdown={(ev) => startDrag(ev, n)}>
                  {nodeName(n.kind).slice(0, 24)}
                </text>
                <text class="node-kind" x={draft.layoutRtl ? NODE_W - 10 : 10} y="34" text-anchor={draft.layoutRtl ? 'end' : 'start'}>
                  {n.kind}
                </text>
                {#if nodeSummary(n)}
                  <text class="node-param" x={draft.layoutRtl ? NODE_W - 10 : 10} y="50" text-anchor={draft.layoutRtl ? 'end' : 'start'}>
                    {nodeSummary(n).slice(0, 24)}
                  </text>
                {/if}
              </g>
              {#each pinsOf(n.kind) as pin}
                {@const pos = pinPos(n, pin)}
                <circle
                  class="pin"
                  data-graph-pin={`${n.id}:${pin.id}:${pin.direction}`}
                  cx={pos.x}
                  cy={pos.y}
                  r="5.5"
                  fill={pinColor(pin.kind)}
                  stroke={pendingConn && pendingConn.nodeId === n.id && pendingConn.pinId === pin.id ? '#ffffff' : '#10141c'}
                  stroke-width="2"
                  onclick={(ev) => { ev.stopPropagation(); clickPin(n.id, pin); }}
                />
                <title>{`${pin.id} (${pin.kind}, ${pin.direction})`}</title>
              {/each}
            {/each}
          </svg>
        </div>
        <div class="row-actions">
          {#if selectedEdgeId}
            <button class="mini" data-graph-delete-edge onclick={deleteSelectedEdge}>{t('graph.deleteEdge')}</button>
          {/if}
          {#if selectedNode}
            <button class="mini" data-graph-delete-node onclick={deleteSelectedNode}>{t('graph.deleteNode')}</button>
          {/if}
          <button class="mini" data-graph-copy onclick={copySubgraph}>{t('graph.copy')}</button>
          <button class="mini" data-graph-paste onclick={pasteSubgraph} disabled={!clipboard}>{t('graph.paste')}</button>
        </div>
      </section>

      <section class="box" data-graph-palette>
        <strong class="tiny">{t('graph.nodePalette')}</strong>
        <div class="chips">
          {#each report.catalogue ?? [] as spec}
            <button class="mini tiny-btn" data-graph-add={spec.kind} onclick={() => addNode(spec.kind)} title={loc(spec.descriptionFa, spec.descriptionEn)}>
              + {i18n.locale === 'fa' ? spec.nameFa : spec.nameEn}
            </button>
          {/each}
        </div>
      </section>

      {#if selectedNode}
        <section class="box" data-graph-inspector={selectedNode.id}>
          <div class="head-row">
            <strong class="tiny">{t('graph.inspector')} · {nodeName(selectedNode.kind)}</strong>
            <button class="mini" data-graph-delete-node-inline onclick={deleteSelectedNode}>{t('graph.deleteNode')}</button>
          </div>
          {#if selectedNode.kind === 'condition_compare' || selectedNode.kind === 'action_set_var'}
            <label class="field">
              <span>{t('graph.nodeVar')}</span>
              <select data-graph-field="var" value={selectedNode.var} onchange={(e) => { selectedNode.var = e.currentTarget.value; void runPreview(); }}>
                {#each current.variables ?? [] as v}
                  <option value={v.id}>{loc(v.nameFa, v.nameEn)}</option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span>{t('graph.nodeOp')}</span>
              <select data-graph-field="op" value={selectedNode.op} onchange={(e) => { selectedNode.op = e.currentTarget.value; void runPreview(); }}>
                {#if selectedNode.kind === 'condition_compare'}
                  {#each report.compareOps ?? [] as op}
                    <option value={op}>{op}</option>
                  {/each}
                {:else}
                  {#each report.setOps ?? [] as op}
                    <option value={op}>{op}</option>
                  {/each}
                {/if}
              </select>
            </label>
            {#if selectedNode.kind === 'condition_compare'}
              <label class="field">
                <span>{t('graph.nodeValue')}</span>
                <input data-graph-field="value" value={nodeValueStr(selectedNode)} onchange={(e) => setNodeValue(selectedNode, e.currentTarget.value)} />
              </label>
            {:else}
              <label class="field">
                <span>{t('graph.nodeValue')}</span>
                <input data-graph-field="value" value={nodeValueStr(selectedNode)} onchange={(e) => setNodeValue(selectedNode, e.currentTarget.value)} />
              </label>
            {/if}
          {:else if selectedNode.kind === 'event_key'}
            <label class="field">
              <span>{t('graph.nodeText')}</span>
              <select data-graph-field="text" value={selectedNode.text} onchange={(e) => { selectedNode.text = e.currentTarget.value; void runPreview(); }}>
                {#each report.keyNames ?? [] as k}
                  <option value={k}>{k}</option>
                {/each}
              </select>
            </label>
          {:else if selectedNode.kind === 'event_timer' || selectedNode.kind === 'action_timer'}
            <label class="field">
              <span>{t('graph.nodeText')}</span>
              <select data-graph-field="text" value={selectedNode.text} onchange={(e) => { selectedNode.text = e.currentTarget.value; void runPreview(); }}>
                {#each current.timers ?? [] as tm}
                  <option value={tm.id}>{loc(tm.nameFa, tm.nameEn)}</option>
                {/each}
              </select>
            </label>
            {#if selectedNode.kind === 'action_timer'}
              <label class="field">
                <span>{t('graph.nodeSeconds')}</span>
                <input type="number" step="0.1" min="0" max="3600" data-graph-field="seconds" value={selectedNode.seconds} onchange={(e) => { selectedNode.seconds = Number(e.currentTarget.value) || 0; void runPreview(); }} />
              </label>
            {/if}
          {:else if selectedNode.kind === 'action_sound'}
            <label class="field">
              <span>{t('graph.nodeText')}</span>
              <select data-graph-field="text" value={selectedNode.text} onchange={(e) => { selectedNode.text = e.currentTarget.value; void runPreview(); }}>
                {#each report.soundHooks ?? [] as snd}
                  <option value={snd}>{snd}</option>
                {/each}
              </select>
            </label>
          {:else if selectedNode.kind === 'event_touch' || selectedNode.kind === 'action_spawn' || selectedNode.kind === 'action_text'}
            <label class="field">
              <span>{t('graph.nodeText')}</span>
              <input data-graph-field="text" value={selectedNode.text} onchange={(e) => { selectedNode.text = e.currentTarget.value; void runPreview(); }} />
            </label>
          {:else if selectedNode.kind === 'condition_chance' || selectedNode.kind === 'action_score' || selectedNode.kind === 'value_number'}
            <label class="field">
              <span>{t('graph.nodeAmount')}</span>
              <input type="number" step="1" data-graph-field="amount" value={selectedNode.amount} onchange={(e) => { selectedNode.amount = Number(e.currentTarget.value) || 0; void runPreview(); }} />
            </label>
          {:else if selectedNode.kind === 'value_bool'}
            <label class="check small">
              <input type="checkbox" data-graph-field="flag" bind:checked={selectedNode.flag} onchange={() => void runPreview()} />
              {t('graph.nodeFlag')}
            </label>
          {:else if selectedNode.kind === 'value_text'}
            <label class="field">
              <span>{t('graph.nodeText')}</span>
              <input data-graph-field="text" value={selectedNode.text} onchange={(e) => { selectedNode.text = e.currentTarget.value; void runPreview(); }} />
            </label>
          {:else}
            <p class="muted tiny">{t('graph.nodeNothing')}</p>
          {/if}
        </section>
      {/if}

      <section class="box" data-graph-vars>
        <div class="head-row">
          <strong class="tiny">{t('graph.variables')}</strong>
          <button class="mini" data-graph-add-variable onclick={addVariable}>{t('graph.addVariable')}</button>
        </div>
        {#each current.variables ?? [] as v}
          <div class="var-row" data-graph-variable={v.id}>
            <input class="short" value={v.nameFa} aria-label={t('graph.variableNameFa')} onchange={(e) => { v.nameFa = e.currentTarget.value; void runPreview(); }} />
            <input class="short" value={v.nameEn} aria-label={t('graph.variableNameEn')} onchange={(e) => { v.nameEn = e.currentTarget.value; void runPreview(); }} />
            <select value={v.kind} aria-label={t('graph.variableKind')} onchange={(e) => { v.kind = e.currentTarget.value; v.initial = v.kind === 'number' ? 0 : v.kind === 'bool' ? false : ''; void runPreview(); }}>
              {#each report.variableKinds ?? [] as kind}
                <option value={kind}>{kind}</option>
              {/each}
            </select>
            <input class="short" value={initialStr(v)} aria-label={t('graph.variableInitial')} onchange={(e) => setInitial(v, e.currentTarget.value)} />
            <button class="mini" data-graph-remove-variable={v.id} onclick={() => removeVariable(v.id)}>{t('graph.removeVariable')}</button>
          </div>
        {/each}
      </section>

      <section class="box" data-graph-timers>
        <div class="head-row">
          <strong class="tiny">{t('graph.timers')}</strong>
          <button class="mini" data-graph-add-timer onclick={addTimer}>{t('graph.addTimer')}</button>
        </div>
        {#each current.timers ?? [] as tm}
          <div class="var-row" data-graph-timer={tm.id}>
            <input class="short" value={tm.nameFa} aria-label={t('graph.timerNameFa')} onchange={(e) => { tm.nameFa = e.currentTarget.value; void runPreview(); }} />
            <input class="short" value={tm.nameEn} aria-label={t('graph.timerNameEn')} onchange={(e) => { tm.nameEn = e.currentTarget.value; void runPreview(); }} />
            <input class="secs" type="number" step="0.1" min="0.05" max="3600" value={tm.seconds} aria-label={t('graph.timerSeconds')} onchange={(e) => { tm.seconds = Number(e.currentTarget.value) || 0.5; void runPreview(); }} />
            <label class="check tiny"><input type="checkbox" bind:checked={tm.repeating} onchange={() => void runPreview()} />{t('graph.timerRepeating')}</label>
            <button class="mini" data-graph-remove-timer={tm.id} onclick={() => removeTimer(tm.id)}>{t('graph.removeVariable')}</button>
          </div>
        {/each}
      </section>

      {#if budget}
        <section class="box" data-graph-budget data-graph-within={String(budget.withinBudget)}>
          <strong class="tiny">{t('graph.budget')}</strong>
          <p class="muted tiny">
            {t('graph.budgetBody', {
              preset: budget.preset ?? 'balanced',
              max: localizedNumber(budget.maxNodesPerFrame ?? 0),
              est: localizedNumber(budget.estimatedNodesPerFrame ?? 0)
            })}
          </p>
          <p class={budget.withinBudget ? 'ok-line tiny' : 'warn-line'}>
            {budget.withinBudget ? t('graph.withinBudget') : t('graph.overBudget')}
          </p>
        </section>
      {/if}
    {:else}
      <section class="box" data-graph-empty>
        <p class="muted small">{t('graph.empty')}</p>
      </section>
    {/if}

    {#if current}
      <section class="box" data-graph-debug>
        <strong class="tiny">{t('graph.debug')}</strong>
        <div class="row-actions">
          <button class="mini" data-graph-debug-run class:primary={debugRunning} onclick={runDebug} disabled={!current}>
            {debugRunning ? t('graph.debugStop') : t('graph.debug')}
          </button>
          <button class="mini" data-graph-play class:primary={editor.playRunning} onclick={debugInPlay}>
            {editor.playRunning ? t('graph.debugStop') : t('graph.debugPlay')}
          </button>
        </div>
        {#if debugFiringLabel()}
          <p class="ok-line" data-graph-firing>{t('graph.debugFiring', { nodes: debugFiringLabel() })}</p>
          <p class="muted tiny num" data-graph-debug-state>
            {t('graph.debugState', {
              score: localizedNumber(debugScore()),
              won: debugWon() ? t('graph.boolTrue') : t('graph.boolFalse'),
              frame: localizedNumber(debugIndex >= 0 ? (debugIndex + 1) : 0)
            })}
          </p>
        {:else}
          <p class="muted tiny" data-graph-debug-idle>{t('graph.debugIdle')}</p>
        {/if}
      </section>
    {/if}
  {/if}
</div>

<style>
  .graph-panel { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; font-size: 12px; padding: 10px 10px 24px; }
  .graph-panel.expanded { padding: 14px 18px 28px; font-size: 13px; }
  .graph-panel.expanded .canvas-scroll { overflow: visible; }
  .graph-panel.expanded .graph-svg { width: 100%; height: auto; max-height: 55vh; }
  :global(body.triadia-graph-expanded .drawer.right) { position: fixed; inset: 56px 16px 16px 16px; width: auto; max-width: none; z-index: 30; background: #12161f; border: 1px solid rgba(255,255,255,0.18); border-radius: 12px; box-shadow: 0 18px 50px rgba(0,0,0,0.55); overflow: hidden; }
  h3 { margin: 2px 0; font-size: 13px; }
  .box { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; display: flex; flex-direction: column; gap: 5px; }
  .head-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .row-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .chips { display: flex; gap: 4px; flex-wrap: wrap; }
  .tiny-btn { font-size: 9.5px; padding: 2px 6px; }
  .canvas-scroll { overflow-x: auto; overflow-y: hidden; border: 1px solid rgba(255,255,255,0.08); border-radius: 8px; background: rgba(8,12,18,0.55); }
  .graph-svg { display: block; touch-action: none; user-select: none; }
  .node-bg { fill: #1b2230; stroke: #4c5a70; stroke-width: 1.5; cursor: grab; }
  .node.selected .node-bg { stroke: #4dd4c6; stroke-width: 2.5; }
  .node.fire .node-bg { fill: #244b47; stroke: #ffb703; stroke-width: 3; }
  .node-title { fill: #eef2f8; font-size: 11px; font-weight: 700; pointer-events: none; }
  .node-kind { fill: #8b98ad; font-size: 9px; pointer-events: none; }
  .node-param { fill: #ffd166; font-size: 9.5px; pointer-events: none; }
  .pin { cursor: pointer; }
  .edge-line { fill: none; stroke-width: 2.2; pointer-events: none; }
  .edge-hit { fill: none; stroke: transparent; stroke-width: 12; cursor: pointer; }
  .edge.selected .edge-line { stroke: #ffb703; stroke-width: 3; }
  .sentence { margin: 0; font-size: 11px; line-height: 1.55; color: #dfe6f0; }
  .diff-line { margin: 0; color: #4dd4c6; }
  .ok-line { color: #4dd4c6; margin: 1px 0; font-size: 10.5px; }
  .warn-line { color: #ffb703; margin: 1px 0; font-size: 10.5px; line-height: 1.45; }
  .tiny { font-size: 9.5px; }
  .field { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-size: 11px; }
  .field input, .field select { max-width: 58%; }
  .var-row { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
  .var-row input, .var-row select { font-size: 10px; padding: 2px 4px; min-width: 0; }
  .short { width: 62px; }
  .secs { width: 48px; }
  .check { display: inline-flex; align-items: center; gap: 4px; }
</style>
