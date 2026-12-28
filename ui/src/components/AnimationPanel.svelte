<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, selectedNode, runCommands, toast } from '../lib/editor.svelte';
  import { refreshPlayStatus } from '../lib/play.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { AnimConfig, AnimGraph, AnimState, AnimTransition, ClipDef, RetargetProfile } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const scene = $derived(activeScene());
  const cfg = $derived<AnimConfig>(project?.anim ?? { clips: [], retargetProfiles: [], graphs: [], defaultRetargetProfile: '' });
  const issues = $derived(editor.issues.filter((i) => i.code.startsWith('ANIM_') || i.code === 'OVER_BUDGET_ANIMATED'));

  interface Library {
    builtinClips: ClipDef[];
    builtinProfiles: RetargetProfile[];
    conditionKinds: string[];
    eventKinds: string[];
    presetSettings: { preset: string; fps: number; maxAnimatedCharacters: number; compression: string }[];
    starterGraph: AnimGraph;
  }
  let library = $state<Library | null>(null);
  let graphId = $state('');
  let stateId = $state('');
  let clipId = $state('');
  let profileId = $state('');
  let scrub = $state(0.35);
  let simSpeed = $state(0);
  let newStateId = $state('');
  let newTransition = $state({ from: '', to: '', kind: 'trigger', variable: '', value: 0, boolValue: true, trigger: 'attack', duration: 0.2 });
  let newBone = $state({ src: '', dst: '' });
  let retargetResult = $state<{ ok: boolean; count: number; missing: string[]; messageFa: string; messageEn: string } | null>(null);

  const graph = $derived(cfg.graphs.find((g) => g.id === graphId) ?? cfg.graphs[0] ?? null);
  const selState = $derived(graph?.states.find((s) => s.id === stateId) ?? graph?.states[0] ?? null);
  const clip = $derived(cfg.clips.find((c) => c.id === clipId) ?? cfg.clips[0] ?? null);
  const profile = $derived(cfg.retargetProfiles.find((p) => p.id === profileId) ?? cfg.retargetProfiles[0] ?? null);
  const presetInfo = $derived(library?.presetSettings.find((p) => p.preset === (project?.settings.preset ?? 'balanced')));

  onMount(() => {
    void loadLibrary();
    const timer = setInterval(() => {
      if (editor.projectId) void refreshPlayStatus();
    }, 500);
    return () => clearInterval(timer);
  });

  async function loadLibrary() {
    try {
      const res = await fetch('/api/anim/library');
      library = await res.json();
    } catch {
      library = null;
    }
  }

  function nodeName(id: string): string {
    return scene?.nodes.find((n) => n.id === id)?.name ?? id.slice(0, 8);
  }
  function newId(prefix: string): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return `${prefix}-${crypto.randomUUID().slice(0, 8)}`;
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
  }

  async function saveAnim(next: AnimConfig, message = t('anim.saved')) {
    const ok = await runCommands([{ type: 'setAnimConfig', anim: next }]);
    if (ok) toast(message, 'ok');
    return ok;
  }

  async function addStarter() {
    if (!library) return;
    const target = selectedNode() ?? scene?.nodes.find((n) => n.kind === 'character') ?? scene?.nodes[0];
    if (!target) return;
    const existingClips = [...cfg.clips];
    for (const c of library.builtinClips) if (!existingClips.some((x) => x.id === c.id)) existingClips.push(JSON.parse(JSON.stringify(c)));
    const profiles = [...cfg.retargetProfiles];
    for (const p of library.builtinProfiles) if (!profiles.some((x) => x.id === p.id)) profiles.push(JSON.parse(JSON.stringify(p)));
    let graphs = [...cfg.graphs];
    if (!graphs.some((g) => g.nodeId === target.id)) {
      const g: AnimGraph = JSON.parse(JSON.stringify(library.starterGraph));
      g.id = graphs.some((x) => x.id === 'graph-player') ? newId('graph') : 'graph-player';
      g.nodeId = target.id;
      graphs.push(g);
      graphId = g.id;
    }
    await saveAnim({ clips: existingClips, retargetProfiles: profiles, graphs, defaultRetargetProfile: cfg.defaultRetargetProfile || 'mixamo_to_godot' });
  }

  async function patchGraph(patch: Partial<AnimGraph>) {
    if (!graph) return;
    await saveAnim({ ...cfg, graphs: cfg.graphs.map((g) => (g.id === graph.id ? { ...g, ...patch } : g)) });
  }
  async function addGraph() {
    const target = selectedNode() ?? scene?.nodes.find((n) => n.kind === 'character') ?? scene?.nodes[0];
    if (!target || !library) return;
    const g: AnimGraph = JSON.parse(JSON.stringify(library.starterGraph));
    g.id = newId('graph');
    g.nodeId = target.id;
    g.nameFa = 'گراف تازه';
    g.nameEn = 'New graph';
    await saveAnim({ ...cfg, graphs: [...cfg.graphs, g] });
    graphId = g.id;
  }
  async function removeGraph() {
    if (!graph) return;
    await saveAnim({ ...cfg, graphs: cfg.graphs.filter((g) => g.id !== graph.id) });
  }

  async function patchState(patch: Partial<AnimState>) {
    if (!graph || !selState) return;
    await patchGraph({ states: graph.states.map((s) => (s.id === selState.id ? { ...s, ...patch } : s)) });
  }
  async function addState() {
    if (!graph || !newStateId.trim() || !clip) return;
    const id = newStateId.trim();
    if (graph.states.some((s) => s.id === id)) return;
    const st: AnimState = { id, nameFa: id, nameEn: id, clipId: clip.id, speed: 1, looped: true, blendTree: null };
    await patchGraph({ states: [...graph.states, st] });
    stateId = id;
    newStateId = '';
  }
  async function removeState() {
    if (!graph || !selState || graph.states.length <= 1) return;
    const states = graph.states.filter((s) => s.id !== selState.id);
    const initial = graph.initialState === selState.id ? states[0].id : graph.initialState;
    await patchGraph({ states, transitions: graph.transitions.filter((tr) => tr.fromState !== selState.id && tr.toState !== selState.id), initialState: initial });
  }
  async function addBlendTree() {
    if (!selState || !clip) return;
    const other = cfg.clips.find((c) => c.id !== selState.clipId) ?? clip;
    await patchState({
      blendTree: {
        kind: '1d',
        parameter: 'speed',
        parameter2: '',
        clips: [
          { clipId: selState.clipId, threshold: 0, threshold2: 0 },
          { clipId: other.id, threshold: 5, threshold2: 0 }
        ]
      }
    });
  }

  async function addTransition() {
    if (!graph) return;
    const tr: AnimTransition = {
      id: newId('tr'),
      fromState: newTransition.from || graph.states[0]?.id || '',
      toState: newTransition.to || graph.states[1]?.id || graph.states[0]?.id || '',
      condition: {
        kind: newTransition.kind,
        variable: newTransition.variable,
        value: Number(newTransition.value),
        boolValue: newTransition.boolValue,
        trigger: newTransition.trigger
      },
      duration: Number(newTransition.duration),
      priority: 0
    };
    await patchGraph({ transitions: [...graph.transitions, tr] });
  }
  async function removeTransition(id: string) {
    if (!graph) return;
    await patchGraph({ transitions: graph.transitions.filter((tr) => tr.id !== id) });
  }

  async function addImportedClip() {
    const asset = (project?.assets ?? []).find((a) => a.kind === 'animation' && !cfg.clips.some((c) => c.assetId === a.id));
    if (!asset) {
      toast(i18n.locale === 'fa' ? 'دارایی انیمیشن واردشده‌ای برای افزودن نیست؛ اول یک glTF انیمیشن‌دار وارد کن.' : 'No imported animation asset is available; import a rigged glTF first.', 'info');
      return;
    }
    const c: ClipDef = {
      id: asset.id,
      nameFa: asset.originalName || asset.id,
      nameEn: asset.originalName || asset.id,
      builtin: false,
      animationName: asset.originalName?.replace(/\.[^.]+$/, '') || 'Walk',
      assetId: asset.id,
      looped: true,
      speed: 1,
      duration: 1,
      trimStart: 0,
      trimEnd: 1,
      rootMotion: false,
      rootMotionSpeed: 4,
      events: [],
      compression: 'auto'
    };
    await saveAnim({ ...cfg, clips: [...cfg.clips, c] }, t('anim.clipAdded'));
    clipId = c.id;
  }
  async function patchClip(patch: Partial<ClipDef>) {
    if (!clip) return;
    await saveAnim({ ...cfg, clips: cfg.clips.map((c) => (c.id === clip.id ? { ...c, ...patch } : c)) });
  }
  async function removeClip() {
    if (!clip || clip.builtin) return;
    await saveAnim({ ...cfg, clips: cfg.clips.filter((c) => c.id !== clip.id) });
  }
  async function addEvent() {
    if (!clip) return;
    await patchClip({ events: [...clip.events, { time: Math.min(clip.duration, 0.2), eventKind: 'footstep', trigger: 'footstep' }] });
  }
  async function patchEvent(idx: number, patch: Partial<ClipDef['events'][number]>) {
    if (!clip) return;
    await patchClip({ events: clip.events.map((e, i) => (i === idx ? { ...e, ...patch } : e)) });
  }

  async function addProfiles() {
    if (!library) return;
    const profiles = [...cfg.retargetProfiles];
    for (const p of library.builtinProfiles) if (!profiles.some((x) => x.id === p.id)) profiles.push(JSON.parse(JSON.stringify(p)));
    await saveAnim({ ...cfg, retargetProfiles: profiles, defaultRetargetProfile: cfg.defaultRetargetProfile || 'mixamo_to_godot' }, t('anim.profileAdded'));
  }
  async function patchProfile(patch: Partial<RetargetProfile>) {
    if (!profile) return;
    await saveAnim({ ...cfg, retargetProfiles: cfg.retargetProfiles.map((p) => (p.id === profile.id ? { ...p, ...patch } : p)) });
  }
  async function addBone() {
    if (!profile || !newBone.src.trim() || !newBone.dst.trim()) return;
    await patchProfile({ boneMap: { ...profile.boneMap, [newBone.src.trim()]: newBone.dst.trim() } });
    newBone = { src: '', dst: '' };
  }
  async function removeBone(src: string) {
    if (!profile) return;
    const map = { ...profile.boneMap };
    delete map[src];
    await patchProfile({ boneMap: map });
  }
  async function testRetarget(addUnknown = false) {
    if (!editor.projectId || !profile) return;
    const pose: Record<string, number> = {};
    for (const src of Object.keys(profile.boneMap)) pose[src] = 10;
    if (addUnknown) pose['unmapped:Probe'] = 10;
    const res = await fetch(`/api/projects/${editor.projectId}/anim/retarget`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ profileId: profile.id, sourcePose: pose })
    });
    const data = await res.json();
    if (res.ok) {
      retargetResult = { ok: data.ok, count: data.mappedCount, missing: data.missing ?? [], messageFa: data.messageFa, messageEn: data.messageEn };
    }
  }

  function condLabel(kind: string): string {
    return t((`anim.cond.${kind}`) as TextKey);
  }
  function stateSimulated(g: AnimGraph): string {
    if (simSpeed > 4.8 && g.states.some((s) => s.id === 'run')) return 'run';
    if (simSpeed > 0.2 && g.states.some((s) => s.id === 'walk')) return 'walk';
    return g.initialState;
  }
  function previewStyle(): string {
    const st = selState;
    const c = clip;
    if (!st || !c) return 'transform: translateY(0px);';
    const dur = Math.max(0.05, c.trimEnd - c.trimStart);
    const phase = Math.min(1, Math.max(0, (scrub % dur) / dur));
    const clipId = st.clipId;
    if (clipId === 'walk') return `transform: translateY(${-Math.abs(Math.sin(scrub * 8)) * 12}px) rotate(${Math.sin(scrub * 8) * 4}deg);`;
    if (clipId === 'run') return `transform: translateY(${-Math.abs(Math.sin(scrub * 12)) * 18}px) rotate(${Math.sin(scrub * 12) * 7}deg) translateX(${phase * 10}px);`;
    if (clipId === 'jump') return `transform: translateY(${-Math.sin(phase * Math.PI) * 46}px) scaleY(${1 + Math.sin(phase * Math.PI) * 0.1});`;
    if (clipId === 'attack') return `transform: rotate(${Math.sin(phase * Math.PI) * 42}deg) scaleX(${1 + Math.sin(phase * Math.PI) * 0.12});`;
    if (clipId === 'hit') return `transform: translateX(${Math.sin(scrub * 42) * 10 * (1 - phase)}px) rotate(${-10 * (1 - phase)}deg);`;
    if (clipId === 'death') return `transform: rotate(${-phase * 88}deg) translateY(${phase * 34}px);`;
    return `transform: translateY(${Math.sin(scrub * 2) * 3}px);`;
  }
  function playStateIs(g: AnimGraph, s: AnimState): boolean {
    return editor.playAnimState === `${g.id}:${s.id}` || editor.playAnimState.endsWith(`:${g.id}:${s.id}`);
  }
  function clockLabel(value: number): string {
    return localizedNumber(Number(value.toFixed(2)));
  }
</script>

<div class="anim-panel" data-anim-panel>
  <p class="muted small">{t('anim.subtitle')}</p>
  {#if presetInfo}
    <p class="muted tiny" data-anim-preset-note>{t('anim.presetNote', { preset: t(('editor.preset.' + presetInfo.preset) as TextKey), fps: localizedNumber(presetInfo.fps), budget: localizedNumber(presetInfo.maxAnimatedCharacters), comp: presetInfo.compression })}</p>
  {/if}
  <section class="anim-section">
    <div class="row-actions">
      <button class="primary mini" data-anim-starter onclick={addStarter}>{t('anim.starter')}</button>
      <button class="ghost mini" data-anim-add-graph onclick={addGraph}>{t('anim.addGraph')}</button>
    </div>
    <p class="muted tiny">{t('anim.starterHint')}</p>
  </section>

  <section class="anim-section" data-anim-graphs>
    <h4>{t('anim.graph')}</h4>
    <div class="row-actions">
      {#each cfg.graphs as g}
        <button class="chip" class:active={graph?.id === g.id} data-anim-graph={g.id} onclick={() => { graphId = g.id; stateId = g.states[0]?.id ?? ''; }}>{i18n.locale === 'fa' ? g.nameFa : g.nameEn}</button>
      {/each}
    </div>
    {#if graph}
      <div class="grid-2">
        <label class="field"><span>{t('anim.graphNameFa')}</span><input value={graph.nameFa} onchange={(e) => patchGraph({ nameFa: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('anim.graphNameEn')}</span><input value={graph.nameEn} onchange={(e) => patchGraph({ nameEn: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('anim.node')}</span>
          <select value={graph.nodeId} onchange={(e) => patchGraph({ nodeId: e.currentTarget.value })}>
            {#each scene?.nodes ?? [] as n}<option value={n.id}>{n.name}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('anim.initial')}</span>
          <select value={graph.initialState} onchange={(e) => patchGraph({ initialState: e.currentTarget.value })}>
            {#each graph.states as st}<option value={st.id}>{st.id}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('anim.profile')}</span>
          <select value={graph.retargetProfileId} onchange={(e) => patchGraph({ retargetProfileId: e.currentTarget.value })}>
            <option value="">—</option>
            {#each cfg.retargetProfiles as p}<option value={p.id}>{i18n.locale === 'fa' ? p.nameFa : p.nameEn}</option>{/each}
          </select>
        </label>
      </div>
      <button class="mini danger" data-anim-remove-graph onclick={removeGraph}>{t('anim.removeGraph')}</button>
    {/if}
  </section>

  {#if graph}
    <section class="anim-section" data-anim-states>
      <h4>{t('anim.states')}</h4>
      <div class="state-graph" data-anim-state-graph>
        {#each graph.states as st}
          <button
            class="state-node"
            class:selected={selState?.id === st.id}
            class:initial={graph.initialState === st.id}
            class:live={playStateIs(graph, st)}
            data-anim-state={st.id}
            onclick={() => (stateId = st.id)}
          >
            <strong>{st.id}</strong>
            <span class="muted tiny">{st.clipId}</span>
            {#if graph.initialState === st.id}<em class="badge">start</em>{/if}
            {#if playStateIs(graph, st)}<em class="badge live-badge">live</em>{/if}
          </button>
        {/each}
      </div>
      {#if selState}
        <div class="grid-2">
          <label class="field"><span>{t('anim.clip')}</span>
            <select data-anim-state-clip value={selState.clipId} onchange={(e) => patchState({ clipId: e.currentTarget.value })}>
              {#each cfg.clips as c}<option value={c.id}>{i18n.locale === 'fa' ? c.nameFa : c.nameEn} ({c.id})</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('anim.stateSpeed')}</span><input type="number" min="0.05" max="10" step="0.05" value={selState.speed} onchange={(e) => patchState({ speed: Number(e.currentTarget.value) })} /></label>
          <label class="check-row"><input type="checkbox" checked={selState.looped} onchange={(e) => patchState({ looped: e.currentTarget.checked })} /><span>{t('anim.loop')}</span></label>
        </div>
        {#if selState.blendTree}
          <div class="sub-box">
            <strong class="small">{t('anim.blendTree')}</strong>
            <div class="grid-3">
              <label class="field"><span>{t('anim.blendKind')}</span>
                <select value={selState.blendTree.kind} onchange={(e) => patchState({ blendTree: { ...selState.blendTree!, kind: e.currentTarget.value as '1d' | '2d' } })}>
                  <option value="1d">1D</option><option value="2d">2D</option>
                </select>
              </label>
              <label class="field"><span>{t('anim.blendParam')}</span><input value={selState.blendTree.parameter} onchange={(e) => patchState({ blendTree: { ...selState.blendTree!, parameter: e.currentTarget.value } })} /></label>
              <label class="field"><span>{t('anim.blendParam2')}</span><input value={selState.blendTree.parameter2} onchange={(e) => patchState({ blendTree: { ...selState.blendTree!, parameter2: e.currentTarget.value } })} /></label>
            </div>
            {#each selState.blendTree.clips as bc, i}
              <div class="bone-row num">
                <span>{bc.clipId} @ {clockLabel(bc.threshold)}</span>
                <button class="mini ghost" onclick={() => patchState({ blendTree: { ...selState.blendTree!, clips: selState.blendTree!.clips.filter((_, idx) => idx !== i) } })}>×</button>
              </div>
            {/each}
            <button class="ghost mini" data-anim-add-blend onclick={() => patchState({ blendTree: { ...selState.blendTree!, clips: [...selState.blendTree!.clips, { clipId: cfg.clips[0]?.id ?? 'idle', threshold: 1, threshold2: 0 }] } })}>{t('anim.addBlendClip')}</button>
          </div>
        {:else}
          <button class="ghost mini" data-anim-add-blend-tree onclick={addBlendTree}>+ {t('anim.blendTree')}</button>
        {/if}
        <button class="mini danger" disabled={graph.states.length <= 1} onclick={removeState}>{t('anim.removeState')}</button>
      {/if}
      <div class="row-actions">
        <input placeholder={t('anim.stateId')} bind:value={newStateId} data-anim-new-state />
        <button class="ghost mini" disabled={!newStateId.trim()} onclick={addState}>{t('anim.addState')}</button>
      </div>
    </section>

    <section class="anim-section" data-anim-transitions>
      <h4>{t('anim.transitions')}</h4>
      {#each graph.transitions as tr}
        <div class="transition-row" data-anim-transition={tr.id}>
          <span class="pill">{tr.fromState} → {tr.toState}</span>
          <span class="tiny">{condLabel(tr.condition.kind)} {tr.condition.value !== 0 ? clockLabel(tr.condition.value) : ''} {tr.condition.trigger}</span>
          <span class="muted tiny num">{clockLabel(tr.duration)}s</span>
          <button class="mini ghost" onclick={() => removeTransition(tr.id)}>×</button>
        </div>
      {/each}
      <div class="sub-box">
        <div class="grid-3">
          <label class="field"><span>{t('anim.from')}</span><select bind:value={newTransition.from}>{#each graph.states as st}<option value={st.id}>{st.id}</option>{/each}</select></label>
          <label class="field"><span>{t('anim.to')}</span><select bind:value={newTransition.to}>{#each graph.states as st}<option value={st.id}>{st.id}</option>{/each}</select></label>
          <label class="field"><span>{t('anim.condition')}</span>
            <select bind:value={newTransition.kind}>
              {#each library?.conditionKinds ?? [] as k}<option value={k}>{condLabel(k)}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('anim.variable')}</span><input bind:value={newTransition.variable} placeholder="speed" /></label>
          <label class="field"><span>{t('anim.value')}</span><input type="number" step="0.1" bind:value={newTransition.value} /></label>
          <label class="field"><span>{t('anim.trigger')}</span><input bind:value={newTransition.trigger} /></label>
          <label class="field"><span>{t('anim.duration')}</span><input type="number" min="0" max="5" step="0.05" bind:value={newTransition.duration} /></label>
          <label class="check-row"><input type="checkbox" bind:checked={newTransition.boolValue} /><span>{t('anim.boolValue')}</span></label>
        </div>
        <button class="primary mini" data-anim-add-transition onclick={addTransition}>{t('anim.addTransition')}</button>
      </div>
    </section>

    <section class="anim-section" data-anim-ik>
      <h4>{t('anim.ik')}</h4>
      <div class="row-actions">
        <label class="check-row"><input type="checkbox" checked={graph.footIk} data-anim-foot-ik onchange={(e) => patchGraph({ footIk: e.currentTarget.checked })} /><span>{t('anim.footIk')}</span></label>
        <label class="check-row"><input type="checkbox" checked={graph.lookAtIk} onchange={(e) => patchGraph({ lookAtIk: e.currentTarget.checked })} /><span>{t('anim.lookAtIk')}</span></label>
        <label class="check-row"><input type="checkbox" checked={graph.rootMotion} onchange={(e) => patchGraph({ rootMotion: e.currentTarget.checked })} /><span>{t('anim.rootMotionGraph')}</span></label>
      </div>
      {#if graph.lookAtIk}
        <label class="field"><span>{t('anim.lookAtTarget')}</span>
          <select value={graph.lookAtTarget ?? ''} onchange={(e) => patchGraph({ lookAtTarget: e.currentTarget.value || null })}>
            <option value="">—</option>
            {#each scene?.nodes ?? [] as n}<option value={n.id}>{n.name}</option>{/each}
          </select>
        </label>
      {/if}
    </section>

    <section class="anim-section" data-anim-timeline>
      <h4>{t('anim.timeline')}</h4>
      <div class="preview-row">
        <div class="preview-stage">
          <div class="capsule" data-anim-preview style={previewStyle()}></div>
        </div>
        <div class="preview-info">
          <p class="small"><strong>{selState?.id ?? '—'}</strong> · {clip?.id ?? '—'} · {t('anim.frame')}: <span class="num" data-anim-frame>{localizedNumber(Math.round(scrub * (presetInfo?.fps ?? 30)))}</span></p>
          <input type="range" min="0" max={clip?.duration ?? 1} step="0.01" value={scrub} data-anim-scrub oninput={(e) => (scrub = Number(e.currentTarget.value))} />
          <p class="muted tiny">{t('anim.previewNote')}</p>
          <label class="field"><span>{t('anim.previewState')} (speed {clockLabel(simSpeed)} m/s)</span><input type="range" min="0" max="8" step="0.1" value={simSpeed} data-anim-sim-speed oninput={(e) => (simSpeed = Number(e.currentTarget.value))} /></label>
          <p class="small" data-anim-sim-state>{t('anim.previewState')}: <strong>{stateSimulated(graph)}</strong> · {t('anim.playState')}: <strong data-anim-live-state>{editor.playAnimState || '—'}</strong></p>
        </div>
      </div>
    </section>
  {/if}

  <section class="anim-section" data-anim-clips>
    <h4>{t('anim.clips')}</h4>
    <div class="row-actions">
      <button class="ghost mini" data-anim-add-clip onclick={addImportedClip}>{t('anim.addClip')}</button>
    </div>
    <div class="clip-list">
      {#each cfg.clips as c}
        <button class="chip" class:active={clip?.id === c.id} data-anim-clip={c.id} onclick={() => (clipId = c.id)}>
          {i18n.locale === 'fa' ? c.nameFa : c.nameEn}
          <span class="muted tiny">{c.builtin ? t('anim.builtin') : t('anim.imported')}</span>
        </button>
      {/each}
    </div>
    {#if clip}
      <div class="grid-2">
        <label class="field"><span>{t('anim.animationName')}</span><input value={clip.animationName} onchange={(e) => patchClip({ animationName: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('anim.duration')}</span><input type="number" min="0.05" max="3600" step="0.05" value={clip.duration} onchange={(e) => patchClip({ duration: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('anim.trimStart')}</span><input type="number" min="0" max={clip.duration} step="0.05" value={clip.trimStart} onchange={(e) => patchClip({ trimStart: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('anim.trimEnd')}</span><input type="number" min="0.05" max={clip.duration} step="0.05" value={clip.trimEnd} onchange={(e) => patchClip({ trimEnd: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('anim.stateSpeed')}</span><input type="number" min="0.05" max="10" step="0.05" value={clip.speed} onchange={(e) => patchClip({ speed: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('anim.compression')}</span>
          <select value={clip.compression} onchange={(e) => patchClip({ compression: e.currentTarget.value })}>
            <option value="auto">auto</option><option value="low">low</option><option value="high">high</option>
          </select>
        </label>
        <label class="check-row"><input type="checkbox" checked={clip.looped} onchange={(e) => patchClip({ looped: e.currentTarget.checked })} /><span>{t('anim.loop')}</span></label>
        <label class="check-row"><input type="checkbox" checked={clip.rootMotion} onchange={(e) => patchClip({ rootMotion: e.currentTarget.checked })} /><span>{t('anim.rootMotion')}</span></label>
      </div>
      {#if clip.rootMotion}
        <label class="field"><span>{t('anim.rootMotionSpeed')}</span><input type="number" min="0" max="100" step="0.1" value={clip.rootMotionSpeed} onchange={(e) => patchClip({ rootMotionSpeed: Number(e.currentTarget.value) })} /></label>
      {/if}
      {#if !clip.builtin}
        <button class="mini danger" onclick={removeClip}>{t('anim.removeClip')}</button>
      {/if}
      <div class="sub-box">
        <strong class="small">{t('anim.events')}</strong>
        {#each clip.events as ev, i}
          <div class="event-row">
            <input type="number" min="0" max={clip.duration} step="0.05" value={ev.time} onchange={(e) => patchEvent(i, { time: Number(e.currentTarget.value) })} />
            <select value={ev.eventKind} onchange={(e) => patchEvent(i, { eventKind: e.currentTarget.value })}>
              {#each library?.eventKinds ?? [] as k}<option value={k}>{k}</option>{/each}
            </select>
            <input value={ev.trigger} onchange={(e) => patchEvent(i, { trigger: e.currentTarget.value })} />
          </div>
        {/each}
        <button class="ghost mini" data-anim-add-event onclick={addEvent}>+ {t('anim.addEvent')}</button>
      </div>
    {/if}
  </section>

  <section class="anim-section" data-anim-retarget>
    <h4>{t('anim.retarget')}</h4>
    <div class="row-actions">
      <button class="ghost mini" data-anim-add-profiles onclick={addProfiles}>{t('anim.addProfile')}</button>
      <button class="primary mini" data-anim-test-retarget disabled={!profile} onclick={() => testRetarget(false)}>{t('anim.testRetarget')}</button>
      <button class="ghost mini" data-anim-test-mismatch disabled={!profile} onclick={() => testRetarget(true)}>{t('anim.testRetargetMismatch')}</button>
    </div>
    <div class="row-actions">
      {#each cfg.retargetProfiles as p}
        <button class="chip" class:active={profile?.id === p.id} data-anim-profile={p.id} onclick={() => (profileId = p.id)}>{i18n.locale === 'fa' ? p.nameFa : p.nameEn}</button>
      {/each}
    </div>
    {#if profile}
      <div class="grid-2">
        <label class="field"><span>{t('anim.sourceRig')}</span><input value={profile.sourceRig} onchange={(e) => patchProfile({ sourceRig: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('anim.scale')}</span><input type="number" min="0.01" max="100" step="0.01" value={profile.scaleRatio} onchange={(e) => patchProfile({ scaleRatio: Number(e.currentTarget.value) })} /></label>
      </div>
      <p class="muted tiny">{t('anim.boneMap')}: {Object.keys(profile.boneMap).length}</p>
      <div class="bone-list">
        {#each Object.entries(profile.boneMap) as [src, dst]}
          <div class="bone-row num">
            <span dir="ltr">{src} → {dst}</span>
            <button class="mini ghost" onclick={() => removeBone(src)}>×</button>
          </div>
        {/each}
      </div>
      <div class="row-actions">
        <input placeholder={t('anim.sourceBone')} bind:value={newBone.src} data-anim-bone-src />
        <input placeholder={t('anim.targetBone')} bind:value={newBone.dst} data-anim-bone-dst />
        <button class="ghost mini" onclick={addBone}>{t('anim.addBone')}</button>
      </div>
      {#if retargetResult}
        <p class="small" class:ok={retargetResult.ok} class:warn={!retargetResult.ok} data-anim-retarget-result>
          {i18n.locale === 'fa' ? retargetResult.messageFa : retargetResult.messageEn}
        </p>
      {/if}
      <p class="muted tiny">{t('anim.retargetHint')}</p>
    {/if}
  </section>

  <section class="anim-section" data-anim-issues>
    <h4>{t('anim.issues')}</h4>
    {#if issues.length === 0}
      <p class="ok small">{t('anim.noIssues')}</p>
    {:else}
      {#each issues.slice(0, 8) as issue}
        <p class="warn small" data-anim-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
      {/each}
    {/if}
  </section>
</div>

<style>
  .anim-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .anim-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .anim-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .grid-3 { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.76rem; }
  .check-row input { width: auto; }
  .chip { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 4px 8px; border: 1px solid var(--line); border-radius: 7px; background: transparent; color: inherit; cursor: pointer; font-size: 0.78rem; }
  .chip.active { border-color: var(--accent); }
  .state-graph { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .state-node { display: flex; flex-direction: column; align-items: center; gap: 2px; padding: 6px 4px; border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--panel) 75%, transparent); color: inherit; cursor: pointer; }
  .state-node.selected { border-color: var(--accent); }
  .state-node.initial { border-style: dashed; }
  .state-node.live { border-color: var(--ok, #4cc38a); box-shadow: 0 0 0 2px color-mix(in srgb, var(--ok, #4cc38a) 30%, transparent); }
  .badge { font-style: normal; font-size: 0.58rem; padding: 0 5px; border-radius: 999px; background: color-mix(in srgb, var(--accent) 20%, transparent); }
  .live-badge { background: color-mix(in srgb, var(--ok, #4cc38a) 24%, transparent); }
  .sub-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .transition-row, .bone-row, .event-row { display: flex; align-items: center; gap: 5px; font-size: 0.74rem; }
  .event-row input, .event-row select { min-width: 0; flex: 1; }
  .bone-row { justify-content: space-between; }
  .clip-list { display: flex; flex-wrap: wrap; gap: 5px; max-height: 150px; overflow: auto; }
  .bone-list { max-height: 150px; overflow: auto; display: flex; flex-direction: column; gap: 3px; }
  .preview-row { display: grid; grid-template-columns: 120px 1fr; gap: 10px; align-items: start; }
  .preview-stage { height: 130px; border: 1px solid var(--line); border-radius: 8px; display: flex; align-items: center; justify-content: center; background: color-mix(in srgb, var(--accent) 6%, transparent); overflow: hidden; }
  .capsule { width: 34px; height: 74px; border-radius: 17px; background: linear-gradient(180deg, var(--accent), var(--accent-2)); transform-origin: bottom center; }
  .preview-info { display: flex; flex-direction: column; gap: 5px; }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.55; }
  input[type='range'] { width: 100%; }
</style>
