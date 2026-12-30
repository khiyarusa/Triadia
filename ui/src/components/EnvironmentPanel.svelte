<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let report = $state<any>(null);
  let dyn = $state<any>({ water: {}, schedule: { phases: [], looped: false, lightning: false, lightningIntervalSecs: 9 } });
  let weather = $state<any>({ enabled: false, kind: 'clear', density: 0.5, wind: [0.6, 0, 0.2], fogDensity: 0.01, splashCollision: true, gameplayHooks: [] });
  let timeOfDay = $state<number>(12);
  let dayNight = $state<any>(null);
  let previewDiff = $state<any>(null);
  let cost = $state<any>(null);
  let issues = $state<any[]>([]);
  let sentencesFa = $state<string[]>([]);
  let sentencesEn = $state<string[]>([]);
  let waterShader = $state<string>('');
  let error = $state('');
  let busy = $state('');
  let phaseKind = $state('rain');
  let phaseAt = $state(0);
  let phaseDensity = $state(0.6);

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }
  function applyReport(res: any) {
    report = res;
    dyn = res.config ?? dyn;
    weather = res.weather ?? weather;
    timeOfDay = Number(res.timeOfDay ?? 12);
    dayNight = res.dayNight ?? null;
    cost = res.cost ?? null;
    issues = res.issues ?? [];
    sentencesFa = res.sentencesFa ?? [];
    sentencesEn = res.sentencesEn ?? [];
  }
  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      const res = await api.environment(pid);
      applyReport(res);
      error = '';
    } catch (e) {
      error = errText(e);
    }
  }
  function payload() {
    return {
      environmentConfig: JSON.parse(JSON.stringify(dyn)),
      weather: JSON.parse(JSON.stringify(weather)),
      timeOfDay,
      dayNight: dayNight ? JSON.parse(JSON.stringify(dayNight)) : null
    };
  }
  async function doPreview() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'preview';
    error = '';
    try {
      const res = await api.environmentPreview(pid, payload());
      previewDiff = res.preview?.diff ?? null;
      cost = res.cost ?? cost;
      issues = res.issues ?? [];
      sentencesFa = res.sentencesFa ?? [];
      sentencesEn = res.sentencesEn ?? [];
      waterShader = res.waterShader ?? '';
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }
  async function doApply() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'apply';
    error = '';
    try {
      const res = await api.environmentApply(pid, { ...payload(), confirmed: true });
      previewDiff = res.outcome?.diff ?? null;
      applyReport(res.report ?? {});
      await refreshProject();
      toast(t('env.applied'), 'ok');
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }
  async function doUndo() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'undo';
    try {
      await api.undo(pid);
      await refreshProject();
      await loadAll();
      toast(t('env.undone'), 'ok');
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }
  function loadPreset(p: any) {
    timeOfDay = Number(p.hour ?? 12);
    weather = JSON.parse(JSON.stringify(p.weather));
    dyn = JSON.parse(JSON.stringify(p.dynamics));
    issues = [];
    error = '';
  }
  function addPhase() {
    const phases = [...(dyn.schedule.phases ?? [])];
    phases.push({
      id: `phase-${phases.length + 1}`,
      atSecs: Number(phaseAt) || 0,
      kind: phaseKind,
      density: Number(phaseDensity) || 0.5,
      fogDensity: phaseKind === 'fog' ? 0.04 : 0.01,
      wind: [0.6, 0, 0.2],
      durationSecs: 20
    });
    phases.sort((a, b) => Number(a.atSecs) - Number(b.atSecs));
    dyn = { ...dyn, schedule: { ...dyn.schedule, phases } };
  }
  function removePhase(i: number) {
    const phases = [...(dyn.schedule.phases ?? [])];
    phases.splice(i, 1);
    dyn = { ...dyn, schedule: { ...dyn.schedule, phases } };
  }
  function enableDayNight(on: boolean) {
    dayNight = on
      ? dayNight ?? {
          enabled: true,
          durationSecs: 120,
          startHour: timeOfDay,
          dawnHour: 6,
          duskHour: 18,
          loops: true,
          moonEnabled: true,
          autoLamps: true,
          skyTopDay: '#4f9be8',
          skyTopNight: '#071226',
          skyHorizonDusk: '#ff8a4c'
        }
      : null;
  }

  onMount(() => {
    void loadAll();
  });
</script>

<div class="env-panel" data-env-panel>
  <div class="head">
    <div>
      <h3>{t('env.title')}</h3>
      <p class="muted tiny">{t('env.intro')}</p>
    </div>
    <button class="mini" onclick={loadAll} disabled={busy !== ''}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-env-error>{error}</p>{/if}

  <section class="box" data-env-presets>
    <strong class="tiny">{t('env.presets')}</strong>
    <div class="chips">
      {#each report?.presets ?? [] as p}
        <button class="mini" data-env-preset={p.id} title={loc(p.descriptionFa, p.descriptionEn)} onclick={() => loadPreset(p)}>
          {loc(p.nameFa, p.nameEn)}
        </button>
      {/each}
    </div>
  </section>

  {#if cost}
    <section class="box cost-card" data-env-cost data-env-within={String(cost.withinBudget)}>
      <div class="row">
        <strong class="tiny">{t('env.cost')}</strong>
        <span class="pill" class:ok={cost.withinBudget} class:bad={!cost.withinBudget}>
          {localizedNumber(cost.score)} / {localizedNumber(cost.budget)} · {cost.level} · {cost.preset}
        </span>
      </div>
      <p class="muted tiny">
        {t('env.particles')}: {localizedNumber(cost.weatherParticles)} · {t('env.reflection')}: {cost.reflectionEffective}
      </p>
      {#if cost.warningFa || cost.warningEn}
        <p class="warn-line" data-env-warning>{loc(cost.warningFa, cost.warningEn)}</p>
      {/if}
    </section>
  {/if}

  <section class="box" data-env-water>
    <label class="check">
      <input type="checkbox" data-env-water-enabled checked={Boolean(dyn.water?.enabled)} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, enabled: e.currentTarget.checked } })} />
      <span>{t('env.water')}</span>
    </label>
    <div class="grid2">
      <label>{t('env.waterPreset')}
        <select data-env-water-preset value={dyn.water?.preset ?? 'lake'} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, preset: e.currentTarget.value } })}>
          {#each report?.waterPresets ?? ['plane', 'lake', 'ocean'] as w}
            <option value={w}>{t(`env.water.${w}` as TextKey)}</option>
          {/each}
        </select>
      </label>
      <label>{t('env.waterReflection')}
        <select data-env-reflection value={dyn.water?.reflection ?? 'probe'} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, reflection: e.currentTarget.value } })}>
          {#each report?.reflectionModes ?? ['none', 'probe', 'screen'] as r}
            <option value={r}>{t(`env.reflection.${r}` as TextKey)}</option>
          {/each}
        </select>
      </label>
      <label>{t('env.waveHeight')}
        <input type="range" min="0" max="2" step="0.05" data-env-wave-height value={dyn.water?.waveHeight ?? 0.25} oninput={(e) => (dyn = { ...dyn, water: { ...dyn.water, waveHeight: Number(e.currentTarget.value) } })} />
      </label>
      <label>{t('env.waveSpeed')}
        <input type="range" min="0" max="8" step="0.1" data-env-wave-speed value={dyn.water?.waveSpeed ?? 1} oninput={(e) => (dyn = { ...dyn, water: { ...dyn.water, waveSpeed: Number(e.currentTarget.value) } })} />
      </label>
      <label>{t('env.level')}
        <input type="number" step="0.1" data-env-level value={dyn.water?.level ?? 0} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, level: Number(e.currentTarget.value) } })} />
      </label>
      <label>{t('env.width')}
        <input type="number" min="1" max="400" data-env-width value={dyn.water?.size?.[0] ?? 24} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, size: [Number(e.currentTarget.value), dyn.water?.size?.[1] ?? 18] } })} />
      </label>
      <label>{t('env.depth')}
        <input type="number" min="1" max="400" data-env-depth value={dyn.water?.size?.[1] ?? 18} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, size: [dyn.water?.size?.[0] ?? 24, Number(e.currentTarget.value)] } })} />
      </label>
      <label>{t('env.shallowColor')}
        <input type="color" data-env-shallow value={dyn.water?.shallowColor ?? '#2f8fb8'} oninput={(e) => (dyn = { ...dyn, water: { ...dyn.water, shallowColor: e.currentTarget.value } })} />
      </label>
    </div>
    <div class="chips">
      <label class="check"><input type="checkbox" data-env-refraction checked={dyn.water?.refraction ?? true} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, refraction: e.currentTarget.checked } })} /><span>{t('env.refraction')}</span></label>
      <label class="check"><input type="checkbox" data-env-foam checked={dyn.water?.foam ?? true} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, foam: e.currentTarget.checked } })} /><span>{t('env.foam')}</span></label>
      <label class="check"><input type="checkbox" data-env-buoyancy checked={dyn.water?.buoyancy ?? true} onchange={(e) => (dyn = { ...dyn, water: { ...dyn.water, buoyancy: e.currentTarget.checked } })} /><span>{t('env.buoyancy')}</span></label>
    </div>
  </section>

  <section class="box" data-env-weather>
    <strong class="tiny">{t('env.weather')}</strong>
    <div class="grid2">
      <label>{t('env.kind')}
        <select data-env-kind value={weather.kind ?? 'clear'} onchange={(e) => {
          const kind = e.currentTarget.value;
          weather = { ...weather, kind, enabled: kind !== 'clear', gameplayHooks: kind === 'rain' ? ['wet_ground', 'reduced_traction', 'rain_splash', 'audio_rain'] : kind === 'fog' ? ['visibility_fog'] : kind === 'snow' ? ['wet_ground', 'reduced_traction'] : [] };
        }}>
          {#each report?.weatherKinds ?? ['clear', 'rain', 'snow', 'fog'] as k}
            <option value={k}>{t(`env.kind.${k}` as TextKey)}</option>
          {/each}
        </select>
      </label>
      <label>{t('env.density')}
        <input type="range" min="0" max="1" step="0.05" data-env-density value={weather.density ?? 0.5} oninput={(e) => (weather = { ...weather, density: Number(e.currentTarget.value) })} />
      </label>
      <label>{t('env.fogDensity')}
        <input type="range" min="0" max="0.2" step="0.005" data-env-fog value={weather.fogDensity ?? 0.01} oninput={(e) => (weather = { ...weather, fogDensity: Number(e.currentTarget.value) })} />
      </label>
      <label>{t('env.wind')}
        <input type="range" min="-3" max="3" step="0.1" data-env-wind value={weather.wind?.[0] ?? 0.6} oninput={(e) => (weather = { ...weather, wind: [Number(e.currentTarget.value), 0, weather.wind?.[2] ?? 0.2] })} />
      </label>
    </div>
    <label class="check"><input type="checkbox" data-env-lightning checked={Boolean(dyn.schedule?.lightning)} onchange={(e) => (dyn = { ...dyn, schedule: { ...dyn.schedule, lightning: e.currentTarget.checked } })} /><span>{t('env.lightning')}</span></label>
    <label class="check"><input type="checkbox" data-env-looped checked={Boolean(dyn.schedule?.looped)} onchange={(e) => (dyn = { ...dyn, schedule: { ...dyn.schedule, looped: e.currentTarget.checked } })} /><span>{t('env.looped')}</span></label>
    <div class="phase-add">
      <select data-env-phase-kind value={phaseKind} onchange={(e) => (phaseKind = e.currentTarget.value)}>
        {#each ['clear', 'rain', 'snow', 'fog'] as k}
          <option value={k}>{t(`env.kind.${k}` as TextKey)}</option>
        {/each}
      </select>
      <input type="number" min="0" step="1" data-env-phase-at value={phaseAt} onchange={(e) => (phaseAt = Number(e.currentTarget.value))} title={t('env.phaseAt')} />
      <input type="number" min="0" max="1" step="0.05" data-env-phase-density value={phaseDensity} onchange={(e) => (phaseDensity = Number(e.currentTarget.value))} title={t('env.density')} />
      <button class="mini" data-env-phase-add onclick={addPhase}>{t('env.addPhase')}</button>
    </div>
    <ul class="phases" data-env-phases>
      {#each dyn.schedule?.phases ?? [] as ph, i}
        <li data-env-phase={ph.id}>
          <span class="num">{localizedNumber(ph.atSecs)}s</span>
          <span>{t(`env.kind.${ph.kind}` as TextKey)}</span>
          <span class="muted">{localizedNumber(ph.density, 2)}</span>
          <button class="mini" onclick={() => removePhase(i)} aria-label={t('common.delete')}>×</button>
        </li>
      {/each}
    </ul>
  </section>

  <section class="box" data-env-time>
    <strong class="tiny">{t('env.dayNight')}</strong>
    <label>{t('env.hour')} <span class="num">{localizedNumber(timeOfDay)}</span>
      <input type="range" min="0" max="24" step="0.1" data-env-hour value={timeOfDay} oninput={(e) => (timeOfDay = Number(e.currentTarget.value))} />
    </label>
    <label class="check"><input type="checkbox" data-env-cycle-enabled checked={dayNight?.enabled ?? false} onchange={(e) => enableDayNight(e.currentTarget.checked)} /><span>{t('env.cycleEnabled')}</span></label>
    {#if dayNight}
      <div class="grid2">
        <label>{t('env.cycleDuration')}
          <input type="number" min="1" max="86400" data-env-cycle-duration value={dayNight.durationSecs} onchange={(e) => (dayNight = { ...dayNight, durationSecs: Number(e.currentTarget.value) })} />
        </label>
        <label>{t('env.startHour')}
          <input type="number" min="0" max="24" step="0.1" data-env-start-hour value={dayNight.startHour} onchange={(e) => (dayNight = { ...dayNight, startHour: Number(e.currentTarget.value) })} />
        </label>
        <label>{t('env.dawnHour')}
          <input type="number" min="0" max="24" step="0.1" data-env-dawn value={dayNight.dawnHour} onchange={(e) => (dayNight = { ...dayNight, dawnHour: Number(e.currentTarget.value) })} />
        </label>
        <label>{t('env.duskHour')}
          <input type="number" min="0" max="24" step="0.1" data-env-dusk value={dayNight.duskHour} onchange={(e) => (dayNight = { ...dayNight, duskHour: Number(e.currentTarget.value) })} />
        </label>
      </div>
      <div class="chips">
        <label class="check"><input type="checkbox" data-env-moon checked={dayNight.moonEnabled ?? true} onchange={(e) => (dayNight = { ...dayNight, moonEnabled: e.currentTarget.checked })} /><span>{t('env.moon')}</span></label>
        <label class="check"><input type="checkbox" data-env-auto-lamps checked={dayNight.autoLamps ?? true} onchange={(e) => (dayNight = { ...dayNight, autoLamps: e.currentTarget.checked })} /><span>{t('env.autoLamps')}</span></label>
      </div>
    {/if}
  </section>

  <div class="actions">
    <button class="mini" data-env-preview disabled={busy !== ''} onclick={doPreview}>{t('env.preview')}</button>
    <button class="mini primary" data-env-apply disabled={busy !== ''} onclick={doApply}>{t('env.apply')}</button>
    <button class="mini" data-env-undo disabled={busy !== ''} onclick={doUndo}>{t('common.undo')}</button>
  </div>

  {#if previewDiff}
    <section class="box" data-env-diff>
      <strong class="tiny">{t('env.diff')}</strong>
      {#each (i18n.locale === 'fa' ? previewDiff.humanFa ?? [] : previewDiff.humanEn ?? []) as line}
        <p class="tiny">{line}</p>
      {/each}
    </section>
  {/if}

  {#if sentencesFa.length || sentencesEn.length}
    <section class="box" data-env-sentences>
      <strong class="tiny">{t('env.sentences')}</strong>
      {#each (i18n.locale === 'fa' ? sentencesFa : sentencesEn) as s}
        <p class="sentence" data-env-sentence>{s}</p>
      {/each}
    </section>
  {/if}

  {#if issues.length}
    <section class="box" data-env-issues>
      <strong class="tiny">{t('env.issues')}</strong>
      {#each issues as issue}
        <p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-env-issue={issue.code}>{loc(issue.messageFa, issue.messageEn)}</p>
      {/each}
    </section>
  {/if}
</div>

<style>
  .env-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .grid2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 8px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); min-width: 0; }
  label.check { flex-direction: row; align-items: center; gap: 5px; color: var(--text); }
  select, input[type='number'] { width: 100%; min-width: 0; font-size: 11px; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border-radius: 999px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .pill.ok { color: #7ee2a8; border-color: #2e6b45; }
  .pill.bad { color: #ff9c9c; border-color: #7a3333; }
  .phase-add { display: grid; grid-template-columns: 1.2fr 0.7fr 0.7fr auto; gap: 4px; align-items: center; }
  .phases { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  .phases li { display: flex; align-items: center; gap: 6px; font-size: 11px; }
  .phases li .muted { flex: 1; }
  .actions { display: flex; gap: 6px; }
  .sentence { margin: 0; font-size: 11px; line-height: 1.6; }
  @media (max-width: 520px) { .grid2 { grid-template-columns: 1fr; } }
</style>
