<script lang="ts">
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { VfxConfig, VfxEmitter, VfxStats, ValidationIssue } from '../lib/types';

  const PRESETS = ['fire', 'smoke', 'sparks', 'magic', 'rain', 'snow', 'dust', 'explosion', 'heal', 'confetti'] as const;
  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<VfxConfig | null>(project?.vfx?.templateId ? (project.vfx as VfxConfig) : null);
  const issues = $derived((editor.issues ?? ([] as ValidationIssue[])).filter((i) => i.code.startsWith('VFX_')));
  let seed = $state(26);
  let busy = $state(false);
  let stats = $state<VfxStats | null>(null);
  let presetLib = $state<Record<string, unknown>[]>([]);
  let selectedEmitter = $state('');
  const hour = $derived(Number(project?.scenes?.[0]?.environment?.timeOfDay ?? 21));

  function clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function loadLibrary() {
    try {
      const lib = (await api.vfxLibrary()) as unknown as { presets?: Record<string, unknown>[] };
      presetLib = lib.presets ?? [];
    } catch {
      presetLib = [];
    }
  }
  void loadLibrary();
  async function refresh() {
    if (!editor.projectId) return;
    try {
      const res = await api.vfx(editor.projectId);
      stats = res.stats;
    } catch {
      stats = null;
    }
  }
  $effect(() => {
    const h = editor.hash;
    void h;
    void refresh();
  });

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyVfxTemplate', variant: 'board', seed: Number(seed) }] as never);
      if (ok) {
        toast(t('vfx.created'), 'ok');
        selectedEmitter = '';
      }
    } finally {
      busy = false;
    }
  }
  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updateVfxTemplate' }] as never);
    if (ok) toast(t('vfx.templateUpdated'), 'ok');
  }
  async function patch(next: VfxConfig, message?: string) {
    const ok = await runCommands([{ type: 'setVfxConfig', vfx: next }] as never);
    if (ok && message) toast(message, 'ok');
    return ok;
  }
  function mutate(fn: (draft: VfxConfig) => void, message?: string) {
    if (!cfg) return;
    const draft = clone(cfg);
    fn(draft);
    void patch(draft, message);
  }
  function updateEmitter(id: string, p: Partial<VfxEmitter>) {
    mutate((d) => {
      const e = d.emitters.find((x) => x.id === id);
      if (e) Object.assign(e, p);
    });
  }
  function firePreview(name: string) {
    if (!cfg) return;
    const existing = cfg.emitters.find((e) => e.preset === name);
    if (existing) {
      selectedEmitter = existing.id;
      toast(t('vfx.presetApplied'), 'ok');
      return;
    }
    const raw = presetLib.find((p) => p.id === name);
    if (!raw) return;
    const id = `vfx-${name}-${cfg.emitters.length + 1}`;
    const e: VfxEmitter = {
      id,
      nameFa: String(raw.nameFa ?? name),
      nameEn: String(raw.nameEn ?? name),
      preset: name,
      nodeId: null,
      position: [0, 1.5, 0],
      shape: String(raw.shape ?? 'sphere'),
      shapeSize: [1.6, 0.3, 1.2],
      radius: 0.4,
      amount: Number(raw.amount ?? 40),
      lifetime: Number(raw.lifetime ?? 1.2),
      rate: Number(raw.rate ?? 18),
      velocity: [0, 1.6, 0],
      spreadDeg: 35,
      gravity: [0, 0, 0],
      colorStart: String(raw.colorStart ?? '#ffb347'),
      colorEnd: String(raw.colorEnd ?? '#d64545'),
      sizeCurve: { start: 0.6, end: 1.0, easing: 'ease_out' },
      alphaStart: 1,
      alphaEnd: 0.2,
      sizeStart: 0.35,
      emissive: true,
      additive: Boolean(raw.additive ?? false),
      subEmitterStub: Boolean(raw.subEmitterStub ?? false),
      collision: Boolean(raw.collision ?? false),
      collisionCost: Number(raw.collisionCost ?? 0),
      mode: String(raw.mode ?? 'gpu'),
      seed: 26,
      trailId: null,
      decalStub: false,
      flashIntensity: Number(raw.flashIntensity ?? 0.2),
      enabled: true,
      oneShot: Boolean(raw.oneShot ?? false)
    };
    mutate((d) => d.emitters.push(e), t('vfx.presetApplied'));
    selectedEmitter = id;
  }
  function updateWeather(p: Partial<VfxConfig['weather']>) {
    mutate((d) => {
      d.weather = { ...d.weather, ...p };
    });
  }
  function toggleHook(hook: string) {
    if (!cfg) return;
    const hooks = cfg.weather.gameplayHooks ?? [];
    const next = hooks.includes(hook) ? hooks.filter((h) => h !== hook) : [...hooks, hook];
    updateWeather({ gameplayHooks: next });
  }
  function updateTrail(id: string, p: Partial<VfxConfig['trails'][number]>) {
    mutate((d) => {
      const tr = d.trails.find((x) => x.id === id);
      if (tr) Object.assign(tr, p);
    });
  }
  function updateDecal(id: string, p: Partial<VfxConfig['decals'][number]>) {
    mutate((d) => {
      const dc = d.decals.find((x) => x.id === id);
      if (dc) Object.assign(dc, p);
    });
  }
  function updateAccess(p: Partial<VfxConfig['accessibility']>) {
    mutate((d) => {
      d.accessibility = { ...d.accessibility, ...p };
    });
  }
  async function checkBudget() {
    if (!editor.projectId || !cfg || busy) return;
    busy = true;
    try {
      const res = await api.vfxBudgetCheck(editor.projectId, { vfx: clone(cfg) });
      stats = res.stats;
      toast(res.stats.withinBudget ? t('vfx.budgetValid') : t('vfx.invalidBudget'), res.stats.withinBudget ? 'ok' : 'info');
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      busy = false;
    }
  }
  async function setNight() {
    const ok = await runCommands([{ type: 'setTimeOfDay', hour: 21 }] as never);
    if (ok) toast(t('vfx.saved'), 'ok');
  }
  const n = (v: string) => Number(v);
  function effectiveFlash(e: VfxEmitter): number {
    if (!cfg || !cfg.accessibility.flashingEnabled || e.flashIntensity <= 0) return 0;
    let v = Math.min(e.flashIntensity, cfg.accessibility.flashIntensityCap);
    if (cfg.accessibility.reduceMotion) v *= 0.5;
    return Math.round(v * 1000) / 1000;
  }
</script>

<div class="vfx-panel" data-vfx-panel>
  <p class="muted small">{t('vfx.subtitle')}</p>

  <section class="vfx-section" data-vfx-template>
    <h4>{t('vfx.templateTitle')}</h4>
    {#if cfg}
      <div class="status-grid">
        <div><span>{t('vfx.templateId')}</span><strong>{cfg.templateId}</strong></div>
        <div><span>{t('vfx.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('vfx.weatherTitle')}</span><strong class="num">{cfg.weather.enabled ? cfg.weather.kind : 'clear'} · {localizedNumber(hour)}:00</strong></div>
        <div><span>{t('vfx.emittersTitle')}</span><strong class="num">{localizedNumber(cfg.emitters.length)}</strong></div>
      </div>
    {:else}
      <p class="muted small">{t('vfx.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('vfx.seed')}</span><input type="number" min="0" max="999999" step="1" data-vfx-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-vfx-create disabled={busy} onclick={applyTemplate}>{cfg ? t('vfx.applySeed') : t('vfx.create')}</button>
      {#if cfg}<button class="mini" data-vfx-update onclick={updateTemplate}>{t('vfx.updateTemplate')}</button>{/if}
    </div>
    <p class="muted tiny">{t('vfx.templateHint')}</p>
  </section>

  {#if cfg}
    <section class="vfx-section" data-vfx-budget-section>
      <h4>{t('vfx.budgetTitle')}</h4>
      <div class="row-actions">
        <button class="primary mini" data-vfx-check disabled={busy} onclick={checkBudget}>{t('vfx.checkBudget')}</button>
      </div>
      {#if stats}
        <div class="sub-box" data-vfx-budget data-vfx-within={stats.withinBudget}>
          <strong class:ok={stats.withinBudget} class:warn={!stats.withinBudget}>{i18n.locale === 'fa' ? stats.messageFa : stats.messageEn}</strong>
          <span class="muted tiny num">{t('vfx.budgetLine', { preset: stats.preset, capped: localizedNumber(stats.cappedParticles), max: localizedNumber(stats.budget.maxParticles), weather: localizedNumber(stats.weatherParticles), emitters: localizedNumber(stats.emitterCount), ok: String(stats.withinBudget) })}</span>
          <span class="muted tiny num">{t('vfx.requested', { count: localizedNumber(stats.requestedParticles), capped: localizedNumber(stats.cappedParticles) })}</span>
          {#if stats.capsApplied.length > 0}<span class="muted tiny">{t('vfx.caps', { caps: stats.capsApplied.join(' · ') })}</span>{/if}
          <span class="muted tiny">{t('vfx.perfNote', { particles: localizedNumber(stats.budget.maxParticles), weather: localizedNumber(stats.budget.maxWeatherParticles) })}</span>
        </div>
      {/if}
    </section>

    <section class="vfx-section" data-vfx-presets>
      <h4>{t('vfx.presetsTitle')}</h4>
      <div class="preset-grid">
        {#each PRESETS as p}
          <button class="preset-card" class:active={cfg.emitters.some((e) => e.preset === p)} data-vfx-preset={p} data-vfx-preview={p} onclick={() => firePreview(p)}>
            <span class="live-preview preview-{p}" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>
            <span class="preset-name">{t(('vfx.preset.' + p) as TextKey)}</span>
          </button>
        {/each}
      </div>
      <p class="muted tiny">{t('vfx.previewNote')}</p>
    </section>

    <section class="vfx-section" data-vfx-emitters>
      <h4>{t('vfx.emittersTitle')} <span class="num">{localizedNumber(cfg.emitters.length)}</span></h4>
      {#each cfg.emitters as e}
        <div class="card-row" class:selected={selectedEmitter === e.id} data-vfx-emitter={e.id} data-vfx-emitter-preset={e.preset}>
          <strong class="tiny">{t(('vfx.preset.' + e.preset) as TextKey)} · {e.preset}</strong>
          <div class="grid-3">
            <label class="field"><span>{t('vfx.amount')}</span><input type="number" min="1" max="2000" step="1" data-vfx-amount value={e.amount} onchange={(ev) => updateEmitter(e.id, { amount: n(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('vfx.lifetime')}</span><input type="number" min="0.05" max="20" step="0.05" value={e.lifetime} onchange={(ev) => updateEmitter(e.id, { lifetime: n(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('vfx.shape')}</span>
              <select value={e.shape} onchange={(ev) => updateEmitter(e.id, { shape: ev.currentTarget.value })}>
                {#each ['point', 'sphere', 'box', 'cone', 'ring'] as sh}<option value={sh}>{sh}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('vfx.mode')}</span>
              <select value={e.mode} onchange={(ev) => updateEmitter(e.id, { mode: ev.currentTarget.value })}>
                <option value="gpu">{t('vfx.mode.gpu')}</option>
                <option value="cpu">{t('vfx.mode.cpu')}</option>
              </select>
            </label>
            <label class="field"><span>{t('vfx.easing')}</span>
              <select data-vfx-easing value={e.sizeCurve.easing} onchange={(ev) => updateEmitter(e.id, { sizeCurve: { ...e.sizeCurve, easing: ev.currentTarget.value } })}>
                {#each ['linear', 'ease_in', 'ease_out', 'ease_in_out'] as ez}<option value={ez}>{t(('vfx.easing.' + ez) as TextKey)}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('vfx.flashIntensity')}</span><input type="number" min="0" max="1" step="0.05" data-vfx-flash value={e.flashIntensity} onchange={(ev) => updateEmitter(e.id, { flashIntensity: n(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('vfx.curveStart')}</span><input type="number" min="0" max="20" step="0.1" data-vfx-curve-start value={e.sizeCurve.start} onchange={(ev) => updateEmitter(e.id, { sizeCurve: { ...e.sizeCurve, start: n(ev.currentTarget.value) } })} /></label>
            <label class="field"><span>{t('vfx.curveEnd')}</span><input type="number" min="0" max="20" step="0.1" data-vfx-curve-end value={e.sizeCurve.end} onchange={(ev) => updateEmitter(e.id, { sizeCurve: { ...e.sizeCurve, end: n(ev.currentTarget.value) } })} /></label>
            <label class="field"><span>{t('vfx.colorStart')}</span><input type="color" value={e.colorStart} onchange={(ev) => updateEmitter(e.id, { colorStart: ev.currentTarget.value })} /></label>
          </div>
          <div class="checks">
            <label class="check-row"><input type="checkbox" data-vfx-additive checked={e.additive} onchange={(ev) => updateEmitter(e.id, { additive: ev.currentTarget.checked })} /><span>{t('vfx.additive')}</span></label>
            <label class="check-row"><input type="checkbox" data-vfx-collision checked={e.collision} onchange={(ev) => updateEmitter(e.id, { collision: ev.currentTarget.checked, collisionCost: ev.currentTarget.checked ? Math.max(1, e.collisionCost) : 0 })} /><span>{t('vfx.collision')}</span></label>
            <label class="check-row"><input type="checkbox" checked={e.subEmitterStub} onchange={(ev) => updateEmitter(e.id, { subEmitterStub: ev.currentTarget.checked })} /><span>{t('vfx.subEmitter')}</span></label>
          </div>
          <span class="muted tiny num" data-vfx-flash-applied={effectiveFlash(e)}>{t('vfx.flashIntensity')}: {localizedNumber(e.flashIntensity, 2)} → {localizedNumber(effectiveFlash(e), 2)}</span>
        </div>
      {/each}
    </section>

    <section class="vfx-section" data-vfx-trails>
      <h4>{t('vfx.trailsTitle')}</h4>
      {#each cfg.trails as tr}
        <div class="card-row" data-vfx-trail={tr.id}>
          <strong class="tiny">{tr.id}</strong>
          <div class="grid-3">
            <label class="field"><span>{t('vfx.trailWidth')}</span><input type="number" min="0.01" max="5" step="0.01" value={tr.widthStart} onchange={(ev) => updateTrail(tr.id, { widthStart: n(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('vfx.trailLifetime')}</span><input type="number" min="0.05" max="10" step="0.05" value={tr.lifetime} onchange={(ev) => updateTrail(tr.id, { lifetime: n(ev.currentTarget.value) })} /></label>
            <label class="check-row"><input type="checkbox" data-vfx-ribbon checked={tr.ribbon} onchange={(ev) => updateTrail(tr.id, { ribbon: ev.currentTarget.checked })} /><span>{t('vfx.ribbon')}</span></label>
          </div>
        </div>
      {/each}
      {#each cfg.decals as dc}
        <div class="card-row" data-vfx-decal={dc.id}>
          <strong class="tiny">{t('vfx.decals')} · {dc.id}</strong>
          <label class="field"><span>{t('vfx.decalMax')}</span><input type="number" min="1" max="64" data-vfx-decal-max value={dc.maxCount} onchange={(ev) => updateDecal(dc.id, { maxCount: n(ev.currentTarget.value) })} /></label>
        </div>
      {/each}
    </section>

    <section class="vfx-section" data-vfx-weather-section>
      <h4>{t('vfx.weatherTitle')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('vfx.weatherKind')}</span>
          <select data-vfx-weather value={cfg.weather.kind} onchange={(ev) => updateWeather({ kind: ev.currentTarget.value, enabled: ev.currentTarget.value !== 'clear' ? true : cfg.weather.enabled })}>
            {#each ['clear', 'rain', 'snow', 'fog'] as k}<option value={k}>{t(('vfx.weather.' + k) as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('vfx.weatherDensity')}</span><input type="number" min="0" max="1" step="0.05" data-vfx-density value={cfg.weather.density} onchange={(ev) => updateWeather({ density: n(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('vfx.fogDensity')}</span><input type="number" min="0" max="0.2" step="0.005" data-vfx-fog value={cfg.weather.fogDensity} onchange={(ev) => updateWeather({ fogDensity: n(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('vfx.weatherWind')}</span><input value={cfg.weather.wind.join(', ')} onchange={(ev) => { const p = ev.currentTarget.value.split(',').map((v) => Number(v.trim())); if (p.length === 3 && p.every((x) => Number.isFinite(x))) updateWeather({ wind: [p[0], p[1], p[2]] }); }} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-vfx-weather-enabled checked={cfg.weather.enabled} onchange={(ev) => updateWeather({ enabled: ev.currentTarget.checked })} /><span>{t('vfx.weatherEnabled')}</span></label>
        <label class="check-row"><input type="checkbox" data-vfx-splash checked={cfg.weather.splashCollision} onchange={(ev) => updateWeather({ splashCollision: ev.currentTarget.checked })} /><span>{t('vfx.splashCollision')}</span></label>
      </div>
      <div class="row-actions">
        {#each ['wet_ground', 'rain_splash', 'reduced_traction', 'cold_damage', 'visibility_fog', 'audio_rain'] as hk}
          <button class="chip" class:active={cfg.weather.gameplayHooks.includes(hk)} data-vfx-hook={hk} onclick={() => toggleHook(hk)}>{t(('vfx.hook.' + hk) as TextKey)}</button>
        {/each}
      </div>
      <div class="row-actions">
        <button class="mini" data-vfx-night onclick={setNight}>{i18n.locale === 'fa' ? 'تنظیم صحنه به شب ۲۱:۰۰' : 'Set scene to night 21:00'}</button>
        <span class="muted tiny num">hour={localizedNumber(hour)}</span>
      </div>
      <p class="muted tiny">{t('vfx.weatherHint')}</p>
    </section>

    <section class="vfx-section" data-vfx-access>
      <h4>{t('vfx.accessTitle')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('vfx.flashCap')}</span><input type="number" min="0" max="1" step="0.05" data-vfx-flash-cap value={cfg.accessibility.flashIntensityCap} onchange={(ev) => updateAccess({ flashIntensityCap: n(ev.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-vfx-flashing checked={cfg.accessibility.flashingEnabled} onchange={(ev) => updateAccess({ flashingEnabled: ev.currentTarget.checked })} /><span>{t('vfx.flashingEnabled')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.accessibility.reduceMotion} onchange={(ev) => updateAccess({ reduceMotion: ev.currentTarget.checked })} /><span>{t('vfx.reduceMotion')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.accessibility.keepGameplayVisible} onchange={(ev) => updateAccess({ keepGameplayVisible: ev.currentTarget.checked })} /><span>{t('vfx.keepGameplay')}</span></label>
      </div>
      <p class="muted tiny">{t('vfx.accessHint')}</p>
    </section>

    <section class="vfx-section" data-vfx-issues>
      <h4>{t('vfx.issues')}</h4>
      {#if issues.length === 0}
        <p class="ok small">{t('vfx.noIssues')}</p>
      {:else}
        {#each issues.slice(0, 8) as issue}
          <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-vfx-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
        {/each}
      {/if}
    </section>
  {/if}
</div>

<style>
  .vfx-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .vfx-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .vfx-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .grid-3 { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field.inline { flex-direction: row; align-items: center; gap: 5px; }
  .field input, .field select { width: 100%; }
  .field.inline input { width: 92px; }
  .chip { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 4px 8px; border: 1px solid var(--line); border-radius: 7px; background: transparent; color: inherit; cursor: pointer; font-size: 0.78rem; }
  .chip.active { border-color: var(--accent); }
  .status-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; font-size: 0.72rem; }
  .status-grid > div { border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 1px; }
  .status-grid span { color: var(--muted); font-size: 0.64rem; }
  .card-row { border: 1px solid var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .card-row.selected { border-color: var(--accent); }
  .checks { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.74rem; }
  .check-row input { width: auto; }
  .sub-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .note { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .preset-grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 5px; }
  .preset-card { border: 1px solid var(--line); border-radius: 8px; background: rgba(255,255,255,0.02); color: inherit; cursor: pointer; display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 5px 3px; font-size: 0.68rem; }
  .preset-card.active { border-color: var(--accent); }
  .live-preview { position: relative; width: 100%; height: 42px; overflow: hidden; border-radius: 5px; background: #0b1018; display: block; }
  .live-preview i { position: absolute; left: 50%; top: 50%; width: 5px; height: 5px; border-radius: 50%; background: #ffb347; animation: vfx-rise 1.25s infinite ease-out; opacity: 0; }
  .live-preview i:nth-child(2) { left: 32%; animation-delay: 0.2s; }
  .live-preview i:nth-child(3) { left: 66%; animation-delay: 0.45s; }
  .live-preview i:nth-child(4) { left: 44%; animation-delay: 0.7s; }
  .live-preview i:nth-child(5) { left: 58%; animation-delay: 0.95s; }
  .preview-fire i { background: #ff8a3d; box-shadow: 0 0 6px #ff6a00; }
  .preview-smoke i { background: #9aa0a8; box-shadow: 0 0 7px rgba(160,170,180,0.5); }
  .preview-sparks i { background: #ffe27a; width: 3px; height: 9px; border-radius: 2px; }
  .preview-magic i { background: #b388ff; box-shadow: 0 0 8px #39d5ff; }
  .preview-rain i { background: #7fc8ff; width: 2px; height: 10px; border-radius: 1px; animation-name: vfx-fall; }
  .preview-snow i { background: #ffffff; animation-name: vfx-fall; animation-duration: 2.4s; }
  .preview-dust i { background: #c9b48a; animation-name: vfx-drift; }
  .preview-explosion i { background: #ffd166; box-shadow: 0 0 9px #ff4d1c; animation-name: vfx-burst; }
  .preview-heal i { background: #8dffb0; box-shadow: 0 0 8px #2bd67b; }
  .preview-confetti i { background: #ff5fa2; border-radius: 1px; animation-name: vfx-burst; }
  .preview-confetti i:nth-child(3) { background: #42c7ff; }
  @keyframes vfx-rise { 0% { transform: translate(-50%, 8px) scale(0.6); opacity: 0; } 25% { opacity: 1; } 100% { transform: translate(-50%, -22px) scale(1.3); opacity: 0; } }
  @keyframes vfx-fall { 0% { transform: translate(-50%, -18px); opacity: 0; } 20% { opacity: 1; } 100% { transform: translate(-50%, 18px); opacity: 0; } }
  @keyframes vfx-drift { 0% { transform: translate(-60%, 6px); opacity: 0; } 35% { opacity: 0.8; } 100% { transform: translate(-30%, -14px); opacity: 0; } }
  @keyframes vfx-burst { 0% { transform: translate(-50%, -50%) scale(0.4); opacity: 1; } 100% { transform: translate(calc(-50% + var(--dx, 12px)), calc(-50% + var(--dy, -10px))) scale(1.2); opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .live-preview i { animation: none; opacity: 0.7; } }
</style>
