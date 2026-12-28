<script lang="ts">
  import { onDestroy } from 'svelte';
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { CutsceneConfig, CutsceneShot, CutsceneStats, CutsceneTrack, ValidationIssue } from '../lib/types';
  import { cutsceneDuration, sampleCutscene } from '../lib/cutscene';
  import { viewportBridge } from '../lib/viewport-bridge';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<CutsceneConfig | null>(project?.cutscene?.cutscenes?.length ? (project.cutscene as CutsceneConfig) : null);
  const cutscenes = $derived(cfg?.cutscenes ?? []);
  const issues = $derived((editor.issues ?? ([] as ValidationIssue[])).filter((i) => i.code.startsWith('CUTSCENE_')));
  let seed = $state(28);
  let descSeed = $state(28);
  let description = $state('dolly in, orbit around the beacon, crane up');
  let busy = $state(false);
  let time = $state(0);
  let playing = $state(false);
  let selectedCutscene = $state('');
  let selectedTrack = $state('');
  let report = $state<Record<string, unknown> | null>(null);
  let stats = $state<CutsceneStats | null>(null);
  let timer: ReturnType<typeof setInterval> | null = null;
  const presets = ['dolly', 'orbit', 'crane', 'static'];
  const easings = ['linear', 'easeIn', 'easeOut', 'easeInOut', 'step'];
  const trackKinds = ['camera', 'transform', 'animation', 'dialogue', 'audio', 'event'];

  const current = $derived(cutscenes.find((c) => c.id === selectedCutscene) ?? cutscenes[0] ?? null);
  const duration = $derived(current ? cutsceneDuration(current) : 1);
  const sample = $derived(current && cfg ? sampleCutscene(project, current.id, time) : null);
  const currentTrack = $derived<TrackLike | null>(
    current?.tracks.find((tr) => tr.id === selectedTrack) ?? current?.tracks[0] ?? null
  );
  const dialoguePreview = $derived(sample?.dialogue ?? null);
  const sceneNodes = $derived(project?.scenes?.[0]?.nodes ?? []);

  type TrackLike = CutsceneTrack;
  type KeyframeLike = { id: string; timeSecs: number; durationSecs: number; value: unknown; easing: string };

  function clone<T>(v: T): T { return JSON.parse(JSON.stringify(v)) as T; }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function refresh() {
    if (!editor.projectId) return;
    try {
      const res = await api.cutscene(editor.projectId);
      report = res.report;
      stats = res.stats;
    } catch { report = null; stats = null; }
  }
  $effect(() => { const h = editor.hash; void h; void refresh(); });
  $effect(() => {
    if (cutscenes.length && !cutscenes.some((c) => c.id === selectedCutscene)) {
      selectedCutscene = cutscenes[0].id;
      time = 0;
    }
    if (current && !current.tracks.some((tr) => tr.id === selectedTrack)) {
      selectedTrack = current.tracks[0]?.id ?? '';
    }
  });
  $effect(() => {
    const s = sample;
    if (s) viewportBridge.setCutsceneCamera(s.camera.position, s.camera.target, s.camera.fov);
  });
  onDestroy(() => { if (timer) clearInterval(timer); stopPlay(); });

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyCutsceneTemplate', variant: 'intro', seed: Number(seed) }] as never);
      if (ok) toast(t('cutscene.created'), 'ok');
    } finally { busy = false; }
  }
  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updateCutsceneTemplate' }] as never);
    if (ok) toast(t('cutscene.templateUpdated'), 'ok');
  }
  async function buildFromDescription() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'buildCutsceneFromDescription', description, seed: Number(descSeed) }] as never);
      if (ok) toast(t('cutscene.descCreated'), 'ok');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  function mutate(fn: (draft: CutsceneConfig) => void, message?: string) {
    if (!cfg) return;
    const draft = clone(cfg);
    fn(draft);
    void runCommands([{ type: 'setCutsceneConfig', cutscene: draft }] as never).then((ok) => {
      if (ok && message) toast(message, 'ok');
    });
  }
  function updateShot(id: string, patch: Partial<CutsceneShot>, lookPatch?: Record<string, unknown>) {
    mutate((d) => {
      const c = d.cutscenes.find((x) => x.id === current?.id);
      const s = c?.shots.find((x) => x.id === id);
      if (!s) return;
      Object.assign(s, patch);
      if (lookPatch) s.lookAt = { ...s.lookAt, ...lookPatch } as never;
    });
  }
  function addShot() {
    if (!cfg || !current) return;
    const id = `shot-${Date.now()}`;
    mutate((d) => {
      const c = d.cutscenes.find((x) => x.id === current.id);
      if (!c) return;
      const start = cutsceneDuration(c);
      const last = c.shots[c.shots.length - 1];
      const base = last ? { from: [...last.to] as [number, number, number], lookAt: clone(last.lookAt) } : { from: [0, 1.8, 8] as [number, number, number], lookAt: { kind: 'point', nodeId: null, point: [0, 1.5, 0] as [number, number, number] } };
      c.shots.push({
        id, nameFa: 'نمای تازه', nameEn: 'New shot', preset: 'dolly', startSecs: start, endSecs: start + 3,
        from: base.from, to: [base.from[0], base.from[1], base.from[2] - 3], lookAt: base.lookAt as never,
        fov: 55, easing: 'easeInOut', blendSecs: 0.3, collisionRadius: 0.3
      });
    });
  }
  function deleteShot(id: string) {
    mutate((d) => {
      const c = d.cutscenes.find((x) => x.id === current?.id);
      if (c) c.shots = c.shots.filter((s) => s.id !== id);
    });
  }
  function addKeyframe() {
    if (!cfg || !current || !currentTrack) return;
    const id = `kf-${Date.now()}`;
    const kind = currentTrack.kind;
    const existing = currentTrack.keyframes[currentTrack.keyframes.length - 1];
    let value: unknown = null;
    if (kind === 'transform') value = Array.isArray(existing?.value) ? clone(existing.value) : [0, 1, 0];
    else if (kind === 'animation') value = 'idle';
    else if (kind === 'audio') value = project?.audio?.clips?.[0]?.id ?? 'ambient_wind';
    else if (kind === 'event') value = 'handoff_in';
    else if (kind === 'camera') value = current.shots[0]?.id ?? '';
    else if (kind === 'dialogue') {
      const tree = project?.adventure?.dialogues?.[0];
      value = tree?.lines?.[0] ? { dialogueId: tree.id, lineId: tree.lines[0].id } : '';
    }
    mutate((d) => {
      const c = d.cutscenes.find((x) => x.id === current.id);
      c?.tracks.find((tr) => tr.id === currentTrack.id)?.keyframes.push({
        id, timeSecs: Math.round(time * 100) / 100, durationSecs: kind === 'dialogue' || kind === 'audio' ? 2 : 0,
        value, easing: 'easeInOut'
      });
    });
  }
  function updateKeyframe(trackId: string, kfId: string, patch: Partial<KeyframeLike>) {
    mutate((d) => {
      const c = d.cutscenes.find((x) => x.id === current?.id);
      const k = c?.tracks.find((tr) => tr.id === trackId)?.keyframes.find((x) => x.id === kfId);
      if (k) Object.assign(k, patch);
    });
  }
  function deleteKeyframe(trackId: string, kfId: string) {
    mutate((d) => {
      const c = d.cutscenes.find((x) => x.id === current?.id);
      const tr = c?.tracks.find((x) => x.id === trackId);
      if (tr) tr.keyframes = tr.keyframes.filter((x) => x.id !== kfId);
    });
  }
  function valueText(v: unknown): string {
    if (typeof v === 'string') return v;
    return JSON.stringify(v);
  }
  function parseValue(raw: string, previous: unknown): unknown {
    if (typeof previous === 'number') return Number(raw);
    if (typeof previous === 'string') return raw;
    try { return JSON.parse(raw); } catch { return raw; }
  }
  function updateAccess(patch: Record<string, unknown>) {
    mutate((d) => { d.accessibility = { ...d.accessibility, ...patch } as never; });
  }
  function updateMotion(patch: Record<string, unknown>) {
    mutate((d) => { d.accessibility.motionSickness = { ...d.accessibility.motionSickness, ...patch } as never; });
  }
  function scrubTo(v: number) {
    time = Math.max(0, Math.min(duration, Number(v) || 0));
  }
  function stopPlay() {
    playing = false;
    if (timer) { clearInterval(timer); timer = null; }
  }
  function togglePlay() {
    if (playing) { stopPlay(); return; }
    playing = true;
    timer = setInterval(() => {
      if (time >= duration - 0.01) { time = duration; stopPlay(); return; }
      time = Math.min(duration, Math.round((time + 0.05) * 100) / 100);
    }, 50);
  }
  async function validate() {
    if (!editor.projectId || !cfg || busy) return;
    busy = true;
    try {
      const res = await api.cutsceneValidate(editor.projectId, { cutscene: clone(cfg) });
      report = res.report;
      toast(res.valid ? t('cutscene.valid') : t('cutscene.invalid'), res.valid ? 'ok' : 'info');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  const n = (v: string) => Number(v);
</script>

<div class="cutscene-panel" data-cutscene-panel>
  <p class="muted small">{t('cutscene.subtitle')}</p>

  <section class="cs-section" data-cutscene-template>
    <h4>{t('cutscene.templateTitle')}</h4>
    {#if cfg}
      <div class="cs-grid">
        <div><span>{t('cutscene.templateId')}</span><strong>{cfg.templateId || 'custom'}</strong></div>
        <div><span>{t('cutscene.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('cutscene.cutscenes')}</span><strong class="num">{localizedNumber(cutscenes.length)}</strong></div>
        <div><span>{t('cutscene.shots')}</span><strong class="num">{localizedNumber(current?.shots.length ?? 0)}</strong></div>
        <div><span>{t('cutscene.tracks')}</span><strong class="num">{localizedNumber(current?.tracks.length ?? 0)}</strong></div>
        <div><span>{t('cutscene.duration')}</span><strong class="num">{localizedNumber(Math.round(duration * 100) / 100)}</strong></div>
      </div>
    {:else}
      <p class="muted small">{t('cutscene.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('cutscene.seed')}</span><input type="number" min="0" max="999999" step="1" data-cutscene-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-cutscene-create disabled={busy} onclick={applyTemplate}>{cfg ? t('cutscene.applySeed') : t('cutscene.create')}</button>
      {#if cfg}<button class="mini" data-cutscene-update onclick={updateTemplate}>{t('cutscene.updateTemplate')}</button>{/if}
    </div>
    <p class="muted tiny">{t('cutscene.templateHint')}</p>
  </section>

  {#if cfg && current}
    <section class="cs-section" data-cutscene-timeline>
      <h4>{t('cutscene.timelineTitle')}</h4>
      {#if cutscenes.length > 1}
        <label class="field"><span>{t('cutscene.selectCutscene')}</span>
          <select data-cutscene-select value={current.id} onchange={(e) => { selectedCutscene = e.currentTarget.value; time = 0; }}>
            {#each cutscenes as c}<option value={c.id}>{i18n.locale === 'fa' ? c.nameFa : c.nameEn}</option>{/each}
          </select>
        </label>
      {/if}
      <div class="timeline" data-cutscene-timeline-view>
        <div class="ruler"><span>0s</span><span>{Math.round(duration / 2)}s</span><span>{Math.round(duration)}s</span></div>
        <div class="shot-row">
          {#each current.shots as s}
            <button class="shot-block" data-cutscene-shot-block={s.id} style={`left:${(s.startSecs / duration) * 100}%;width:${Math.max(3, ((s.endSecs - s.startSecs) / duration) * 100)}%`} onclick={() => scrubTo(s.startSecs)} title={s.preset}>{t(`cutscene.preset.${s.preset}` as TextKey)}</button>
          {/each}
        </div>
        {#each current.tracks as tr}
          <div class="track-row" data-cutscene-track={tr.kind}>
            <span class="track-label">{tr.kind}</span>
            <div class="track-lane">
              {#each tr.keyframes as k}
                <span class="kf-dot" data-cutscene-kf-marker={tr.kind} style={`left:${Math.min(100, (k.timeSecs / duration) * 100)}%`} title={`${k.easing} · ${k.timeSecs}s`}></span>
              {/each}
            </div>
          </div>
        {/each}
        <input class="playhead-range" type="range" min="0" max={duration} step="0.05" value={time} data-cutscene-scrub oninput={(e) => { stopPlay(); scrubTo(n(e.currentTarget.value)); }} />
      </div>
      <div class="row-actions">
        <label class="field inline"><span>{t('cutscene.timeSec')}</span><input type="number" min="0" max={duration} step="0.05" data-cutscene-time value={time} onchange={(e) => scrubTo(n(e.currentTarget.value))} /></label>
        <button class="mini" data-cutscene-play onclick={togglePlay}>{playing ? t('cutscene.pause') : t('cutscene.play')}</button>
      </div>
      <div class="pose-box">
        <strong class="small">{t('cutscene.poseTitle')}</strong>
        {#if sample}
          <code class="pose-readout" data-cutscene-pose data-pose={JSON.stringify({ px: sample.camera.position[0], py: sample.camera.position[1], pz: sample.camera.position[2], tx: sample.camera.target[0], ty: sample.camera.target[1], tz: sample.camera.target[2], fov: sample.camera.fov, shotId: sample.camera.shotId, time: sample.time })}>
            {sample.camera.position[0].toFixed(2)}, {sample.camera.position[1].toFixed(2)}, {sample.camera.position[2].toFixed(2)} → {sample.camera.target[0].toFixed(2)}, {sample.camera.target[1].toFixed(2)}, {sample.camera.target[2].toFixed(2)} · FOV {sample.camera.fov.toFixed(1)}
          </code>
          <span class="shot-chip">{t(`cutscene.preset.${current.shots.find((x) => x.id === sample.camera.shotId)?.preset ?? 'dolly'}` as TextKey)}</span>
        {/if}
        <p class="muted tiny">{t('cutscene.poseHint')}</p>
      </div>
      <div class="subtitle-box" data-cutscene-subtitle>
        <span class="muted tiny">{t('cutscene.subtitlePreview')}</span>
        {#if dialoguePreview}
          <div class="sub-line" dir={i18n.dir()} style={`font-size:${Math.round(15 * cfg.accessibility.subtitleSize)}px`}>
            <strong>{i18n.locale === 'fa' ? dialoguePreview.speakerFa : dialoguePreview.speakerEn}:</strong>
            <span>{i18n.locale === 'fa' ? dialoguePreview.textFa : dialoguePreview.textEn}</span>
          </div>
        {:else}
          <span class="muted small">{t('cutscene.noDialogueAtTime')}</span>
        {/if}
      </div>
    </section>

    <section class="cs-section" data-cutscene-shots>
      <h4>{t('cutscene.shotsTitle')}</h4>
      {#each current.shots as s (s.id)}
        <div class="shot-card" data-cutscene-shot={s.id}>
          <div class="shot-head"><strong>{i18n.locale === 'fa' ? s.nameFa : s.nameEn}</strong><span class="muted tiny num">{s.id.slice(0, 8)}</span></div>
          <div class="grid-3">
            <label class="field"><span>{t('cutscene.preset')}</span>
              <select data-shot-preset value={s.preset} onchange={(e) => updateShot(s.id, { preset: e.currentTarget.value })}>
                {#each presets as p}<option value={p}>{t(`cutscene.preset.${p}` as TextKey)}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('cutscene.startSec')}</span><input type="number" step="0.1" min="0" data-shot-start value={s.startSecs} onchange={(e) => updateShot(s.id, { startSecs: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('cutscene.endSec')}</span><input type="number" step="0.1" min="0.1" data-shot-end value={s.endSecs} onchange={(e) => updateShot(s.id, { endSecs: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('cutscene.fov')}</span><input type="number" step="1" min="20" max="110" data-shot-fov value={s.fov} onchange={(e) => updateShot(s.id, { fov: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('cutscene.easing')}</span>
              <select data-shot-easing value={s.easing} onchange={(e) => updateShot(s.id, { easing: e.currentTarget.value })}>
                {#each easings as e2}<option value={e2}>{t(`cutscene.easing.${e2}` as TextKey)}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('cutscene.blendSecs')}</span><input type="number" step="0.1" min="0" max="5" data-shot-blend value={s.blendSecs} onchange={(e) => updateShot(s.id, { blendSecs: n(e.currentTarget.value) })} /></label>
          </div>
          <div class="grid-3">
            <label class="field"><span>{t('cutscene.lookAt')}</span>
              <select data-shot-look-kind value={s.lookAt.kind} onchange={(e) => updateShot(s.id, {}, { kind: e.currentTarget.value, nodeId: sceneNodes[0]?.id ?? null })}>
                <option value="point">{t('cutscene.lookPoint')}</option>
                <option value="node">{t('cutscene.lookNode')}</option>
              </select>
            </label>
            {#if s.lookAt.kind === 'node'}
              <label class="field span-2"><span>{t('cutscene.lookAtNode')}</span>
                <select data-shot-look-node value={s.lookAt.nodeId ?? ''} onchange={(e) => updateShot(s.id, {}, { nodeId: e.currentTarget.value })}>
                  {#each sceneNodes as nd}<option value={nd.id}>{nd.name}</option>{/each}
                </select>
              </label>
            {:else}
              <label class="field"><span>X</span><input type="number" step="0.1" data-shot-look-x value={s.lookAt.point[0]} onchange={(e) => updateShot(s.id, {}, { point: [n(e.currentTarget.value), s.lookAt.point[1], s.lookAt.point[2]] })} /></label>
              <label class="field"><span>Y</span><input type="number" step="0.1" data-shot-look-y value={s.lookAt.point[1]} onchange={(e) => updateShot(s.id, {}, { point: [s.lookAt.point[0], n(e.currentTarget.value), s.lookAt.point[2]] })} /></label>
              <label class="field"><span>Z</span><input type="number" step="0.1" data-shot-look-z value={s.lookAt.point[2]} onchange={(e) => updateShot(s.id, {}, { point: [s.lookAt.point[0], s.lookAt.point[1], n(e.currentTarget.value)] })} /></label>
            {/if}
          </div>
          <div class="grid-6">
            <label class="field"><span>{t('cutscene.from')} X</span><input type="number" step="0.1" data-shot-from-x value={s.from[0]} onchange={(e) => { const v = [...s.from] as [number, number, number]; v[0] = n(e.currentTarget.value); updateShot(s.id, { from: v }); }} /></label>
            <label class="field"><span>Y</span><input type="number" step="0.1" data-shot-from-y value={s.from[1]} onchange={(e) => { const v = [...s.from] as [number, number, number]; v[1] = n(e.currentTarget.value); updateShot(s.id, { from: v }); }} /></label>
            <label class="field"><span>Z</span><input type="number" step="0.1" data-shot-from-z value={s.from[2]} onchange={(e) => { const v = [...s.from] as [number, number, number]; v[2] = n(e.currentTarget.value); updateShot(s.id, { from: v }); }} /></label>
            <label class="field"><span>{t('cutscene.to')} X</span><input type="number" step="0.1" data-shot-to-x value={s.to[0]} onchange={(e) => { const v = [...s.to] as [number, number, number]; v[0] = n(e.currentTarget.value); updateShot(s.id, { to: v }); }} /></label>
            <label class="field"><span>Y</span><input type="number" step="0.1" data-shot-to-y value={s.to[1]} onchange={(e) => { const v = [...s.to] as [number, number, number]; v[1] = n(e.currentTarget.value); updateShot(s.id, { to: v }); }} /></label>
            <label class="field"><span>Z</span><input type="number" step="0.1" data-shot-to-z value={s.to[2]} onchange={(e) => { const v = [...s.to] as [number, number, number]; v[2] = n(e.currentTarget.value); updateShot(s.id, { to: v }); }} /></label>
          </div>
          <button class="mini danger" data-shot-delete onclick={() => deleteShot(s.id)}>{t('cutscene.deleteShot')}</button>
        </div>
      {/each}
      <button class="mini" data-cutscene-add-shot onclick={addShot}>{t('cutscene.addShot')}</button>
    </section>

    <section class="cs-section" data-cutscene-kf-editor>
      <h4>{t('cutscene.tracksEditTitle')}</h4>
      {#if currentTrack}
        <label class="field"><span>{t('cutscene.track')}</span>
          <select data-cutscene-track-select value={currentTrack.id} onchange={(e) => (selectedTrack = e.currentTarget.value)}>
            {#each current.tracks as tr}<option value={tr.id}>{tr.kind} · {tr.channel || '—'} · {tr.id.slice(0, 8)}</option>{/each}
          </select>
        </label>
        {#each currentTrack.keyframes as k (k.id)}
          <div class="kf-row" data-cutscene-kf-row={k.id}>
            <label class="field"><span>{t('cutscene.timeSec')}</span><input type="number" step="0.05" min="0" data-kf-time value={k.timeSecs} onchange={(e) => updateKeyframe(currentTrack.id, k.id, { timeSecs: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('cutscene.durationSecs')}</span><input type="number" step="0.1" min="0" data-kf-duration value={k.durationSecs} onchange={(e) => updateKeyframe(currentTrack.id, k.id, { durationSecs: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('cutscene.easing')}</span>
              <select data-kf-easing value={k.easing} onchange={(e) => updateKeyframe(currentTrack.id, k.id, { easing: e.currentTarget.value })}>
                {#each easings as e2}<option value={e2}>{t(`cutscene.easing.${e2}` as TextKey)}</option>{/each}
              </select>
            </label>
            <label class="field kf-value"><span>{t('cutscene.value')}</span><input type="text" data-kf-value value={valueText(k.value)} onchange={(e) => updateKeyframe(currentTrack.id, k.id, { value: parseValue(e.currentTarget.value, k.value) })} /></label>
            <button class="mini danger" data-kf-delete onclick={() => deleteKeyframe(currentTrack.id, k.id)}>{t('cutscene.deleteKeyframe')}</button>
          </div>
        {/each}
        <button class="mini" data-cutscene-add-kf onclick={addKeyframe}>{t('cutscene.addKeyframe')}</button>
      {/if}
    </section>

    <section class="cs-section" data-cutscene-access>
      <h4>{t('cutscene.accessTitle')}</h4>
      <div class="grid-3">
        <label class="field"><span>{t('cutscene.subtitleSize')}</span><input type="number" min="0.5" max="2.5" step="0.05" data-cutscene-subtitle-size value={cfg.accessibility.subtitleSize} onchange={(e) => updateAccess({ subtitleSize: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('cutscene.letterboxRatio')}</span><input type="number" min="0" max="0.3" step="0.01" data-cutscene-letterbox-ratio value={cfg.accessibility.letterboxRatio} onchange={(e) => updateAccess({ letterboxRatio: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('cutscene.maxTurnDegPerSec')}</span><input type="number" min="10" max="360" step="5" data-cutscene-max-turn value={cfg.accessibility.motionSickness.maxTurnDegPerSec} onchange={(e) => updateMotion({ maxTurnDegPerSec: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-cutscene-letterbox checked={cfg.accessibility.letterbox} onchange={(e) => updateAccess({ letterbox: e.currentTarget.checked })} /><span>{t('cutscene.letterbox')}</span></label>
        <label class="check-row"><input type="checkbox" data-cutscene-motion checked={cfg.accessibility.motionSickness.enabled} onchange={(e) => updateMotion({ enabled: e.currentTarget.checked })} /><span>{t('cutscene.motionSickness')}</span></label>
        <label class="check-row"><input type="checkbox" data-cutscene-fixed-horizon checked={cfg.accessibility.motionSickness.fixedHorizon} onchange={(e) => updateMotion({ fixedHorizon: e.currentTarget.checked })} /><span>{t('cutscene.fixedHorizon')}</span></label>
        <label class="check-row"><input type="checkbox" data-cutscene-reduce-fov checked={cfg.accessibility.motionSickness.reduceFovSwings} onchange={(e) => updateMotion({ reduceFovSwings: e.currentTarget.checked })} /><span>{t('cutscene.reduceFovSwings')}</span></label>
        <label class="check-row"><input type="checkbox" data-cutscene-steady-easing checked={cfg.accessibility.motionSickness.steadyEasing} onchange={(e) => updateMotion({ steadyEasing: e.currentTarget.checked })} /><span>{t('cutscene.steadyEasing')}</span></label>
      </div>
    </section>

    <section class="cs-section" data-cutscene-desc-section>
      <h4>{t('cutscene.descTitle')}</h4>
      <label class="field"><span>{t('cutscene.descHint')}</span>
        <input type="text" data-cutscene-desc placeholder={t('cutscene.descPlaceholder')} value={description} oninput={(e) => (description = e.currentTarget.value)} />
      </label>
      <div class="row-actions">
        <label class="field inline"><span>{t('cutscene.seed')}</span><input type="number" min="0" max="999999" step="1" data-cutscene-desc-seed value={descSeed} onchange={(e) => (descSeed = n(e.currentTarget.value))} /></label>
        <button class="mini primary" data-cutscene-build disabled={busy} onclick={buildFromDescription}>{t('cutscene.buildFromDesc')}</button>
      </div>
    </section>

    <section class="cs-section" data-cutscene-validate-section>
      <h4>{t('cutscene.validateTitle')}</h4>
      <div class="row-actions">
        <button class="mini primary" data-cutscene-validate disabled={busy} onclick={validate}>{t('cutscene.validate')}</button>
        <span class="muted tiny">{t('cutscene.perfNote', { shots: Number(stats?.budget?.maxShotsPerCutscene ?? 4), tracks: Number(stats?.budget?.maxTracksPerCutscene ?? 8), keyframes: Number(stats?.budget?.maxKeyframesPerCutscene ?? 64), preload: Number(stats?.budget?.maxPreloadItems ?? 8) })}</span>
      </div>
      {#if report}
        <div class="report-box" data-cutscene-report data-valid={String(Boolean(report['valid']))} data-stats-ok={String(Boolean(stats?.withinBudget ?? (report['stats'] as Record<string, unknown> | undefined)?.['withinBudget']))}>
          <p class="small" class:ok-text={report['valid']} class:bad-text={!report['valid']}>{i18n.locale === 'fa' ? String(report['messageFa'] ?? '') : String(report['messageEn'] ?? '')}</p>
          {#each (report['cutscenes'] as Array<Record<string, unknown>> | undefined) ?? [] as c, idx}
            <div class="report-card" data-cutscene-report-card={String(c['id'] ?? idx)}>
              <div class="report-line"><span>{t('cutscene.duration')}</span><strong class="num">{localizedNumber(Number(c['durationSecs'] ?? 0))}</strong></div>
              <div class="report-line" data-cutscene-skip-line><span>{t('cutscene.skipSafety')}</span><strong class:ok-text={Boolean(c['skipHashEqual'])} class:bad-text={!Boolean(c['skipHashEqual'])}>{c['skipHashEqual'] ? t('cutscene.skipEqual') : t('cutscene.skipDifferent')}</strong></div>
              <div class="report-line"><span>{t('cutscene.collisions')}</span><strong class="num">{localizedNumber((c['collisions'] as unknown[] | undefined)?.length ?? 0)}</strong></div>
              <div class="report-line"><span>{t('cutscene.shots')}</span><strong class="num">{localizedNumber((c['shots'] as unknown[] | undefined)?.length ?? 0)}</strong></div>
              <div class="report-line"><span>{t('cutscene.preload')}</span><strong class="num">{localizedNumber((c['preload'] as unknown[] | undefined)?.length ?? 0)}</strong></div>
            </div>
          {/each}
        </div>
        <p class="muted tiny">{t('cutscene.playNote')}</p>
      {/if}
      <div class="preload-list" data-cutscene-preload>
        <strong class="small">{t('cutscene.preloadTitle')}</strong>
        {#each ((report?.['cutscenes'] as Array<Record<string, unknown>> | undefined)?.[0]?.['preload'] as Array<Record<string, unknown>> | undefined) ?? [] as p}
          <code class="preload-item">{String(p['kind'])}:{String(p['id'])}</code>
        {/each}
      </div>
      <div class="meta-list" data-cutscene-triggers>
        <strong class="small">{t('cutscene.triggersTitle')}</strong>
        {#each current.triggers as tr}<code class="preload-item">{tr.kind}:{tr.refId}</code>{/each}
      </div>
      <div class="meta-list" data-cutscene-effects>
        <strong class="small">{t('cutscene.effectsTitle')}</strong>
        {#each current.effects as ef}<code class="preload-item">{ef.kind}:{ef.target}</code>{/each}
      </div>
    </section>
  {/if}

  {#if issues.length}
    <section class="cs-section" data-cutscene-issues>
      <h4>{t('cutscene.issues')}</h4>
      {#each issues as i}
        <p class="issue small" data-cutscene-issue={i.code}>{i.code}: {i18n.locale === 'fa' ? i.messageFa : i.messageEn}</p>
      {/each}
    </section>
  {:else if cfg}
    <p class="muted tiny">{t('cutscene.noIssues')}</p>
  {/if}
</div>

<style>
  .cutscene-panel { display: flex; flex-direction: column; gap: 12px; padding: 10px 12px 20px; }
  .cs-section { display: flex; flex-direction: column; gap: 8px; padding: 10px; border: 1px solid var(--border, #2a3440); border-radius: 10px; background: var(--panel-2, rgba(255, 255, 255, 0.02)); }
  .cs-section h4 { margin: 0; font-size: 0.95rem; }
  .cs-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; font-size: 0.8rem; }
  .cs-grid div { display: flex; justify-content: space-between; gap: 6px; padding: 4px 6px; border-radius: 6px; background: rgba(255, 255, 255, 0.04); }
  .row-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .timeline { display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 8px; background: rgba(0, 0, 0, 0.22); }
  .ruler { display: flex; justify-content: space-between; font-size: 0.72rem; opacity: 0.7; }
  .shot-row { position: relative; height: 26px; border-radius: 6px; background: rgba(255, 255, 255, 0.05); }
  .shot-block { position: absolute; top: 2px; height: 22px; border: 0; border-radius: 5px; background: linear-gradient(90deg, #4dd4c6, #e0a458); color: #101418; font-size: 0.7rem; padding: 0 4px; overflow: hidden; cursor: pointer; }
  .track-row { display: grid; grid-template-columns: 74px 1fr; align-items: center; gap: 6px; font-size: 0.74rem; }
  .track-label { opacity: 0.75; text-transform: capitalize; }
  .track-lane { position: relative; height: 14px; border-radius: 4px; background: rgba(255, 255, 255, 0.05); }
  .kf-dot { position: absolute; top: 3px; width: 8px; height: 8px; margin-left: -4px; border-radius: 50%; background: #ffd166; box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.4); }
  .playhead-range { width: 100%; }
  .pose-box, .subtitle-box { display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 8px; background: rgba(255, 255, 255, 0.04); }
  .pose-readout { font-size: 0.76rem; direction: ltr; }
  .shot-chip { align-self: flex-start; font-size: 0.7rem; padding: 2px 6px; border-radius: 999px; background: rgba(77, 212, 198, 0.18); }
  .sub-line { line-height: 1.55; padding: 6px 8px; border-radius: 6px; background: rgba(0, 0, 0, 0.35); }
  .shot-card { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 8px; background: rgba(255, 255, 255, 0.04); }
  .shot-head { display: flex; justify-content: space-between; align-items: center; }
  .grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .grid-6 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .span-2 { grid-column: span 2; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.72rem; min-width: 0; }
  .field input, .field select { width: 100%; min-width: 0; }
  .field.inline { flex-direction: row; align-items: center; gap: 6px; }
  .kf-row { display: grid; grid-template-columns: 70px 70px 1fr 1.3fr auto; gap: 6px; align-items: end; padding: 6px; border-radius: 8px; background: rgba(255, 255, 255, 0.04); }
  .checks { display: flex; flex-direction: column; gap: 4px; font-size: 0.78rem; }
  .check-row { display: flex; align-items: center; gap: 6px; }
  .report-box { display: flex; flex-direction: column; gap: 6px; }
  .report-card { display: grid; grid-template-columns: 1fr 1fr; gap: 4px 10px; padding: 8px; border-radius: 8px; background: rgba(255, 255, 255, 0.04); font-size: 0.78rem; }
  .report-line { display: flex; justify-content: space-between; gap: 6px; }
  .ok-text { color: #6ee7a8; }
  .bad-text { color: #ff8a8a; }
  .preload-list, .meta-list { display: flex; flex-wrap: wrap; gap: 4px; align-items: center; }
  .preload-item { font-size: 0.68rem; padding: 2px 5px; border-radius: 5px; background: rgba(255, 255, 255, 0.06); direction: ltr; }
  .issue { color: #ffb4a2; margin: 0; }
  .mini.danger { border-color: rgba(255, 120, 120, 0.4); }
</style>
