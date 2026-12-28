<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, runCommands, select, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { FpsConfig, FpsTutorialCard, ValidationIssue } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const defaultConfig = (): FpsConfig => ({
    templateId: '',
    templateVersion: 1,
    variant: '',
    playerNodeId: '',
    controller: {
      mouseSensitivity: 1,
      fov: 75,
      invertY: false,
      headBob: true,
      headBobAmount: 0.04,
      sprintMultiplier: 1.45,
      crouchHeight: 0.95,
      standHeight: 1.9,
      leanStub: false,
      footstepHooks: true,
      controllerSupport: true,
      touchControls: true
    },
    viewmodel: {
      sway: 0.35,
      adsStub: true,
      adsFov: 52,
      muzzleFlash: true,
      reloadHooks: true,
      offset: [0.26, -0.24, -0.46]
    },
    crosshair: { style: 'cross', size: 14, gap: 6, color: '#e8f7ff', opacity: 0.9, hitMarker: true },
    waves: {
      mode: 'waves',
      enabled: false,
      waveSize: 4,
      totalWaves: 3,
      spawnIntervalSecs: 2.5,
      targetCount: 5,
      targetDistance: 14,
      scoreGoal: 12
    },
    tutorialCards: []
  });
  const cfg = $derived<FpsConfig>(project?.fps ?? defaultConfig());
  const active = $derived(Boolean(cfg.templateId));
  const fpsIssues = $derived(
    (editor.issues ?? []).filter((i: ValidationIssue) => i.code.startsWith('FPS_'))
  );
  let library = $state<Record<string, unknown> | null>(null);
  let variant = $state<'waves' | 'range'>('waves');

  onMount(() => {
    void api
      .fpsLibrary()
      .then((res) => {
        library = res;
      })
      .catch(() => {
        library = null;
      });
  });

  function clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }

  async function applyTemplate(v: string) {
    const ok = await runCommands([{ type: 'applyFpsTemplate', variant: v }] as never);
    if (ok) toast(t('fps.created'), 'ok');
  }

  async function save(next: FpsConfig, message?: string) {
    const ok = await runCommands([{ type: 'setFpsConfig', fps: next }] as never);
    if (ok && message) toast(message, 'ok');
  }

  function patchController(patch: Partial<FpsConfig['controller']>, message?: string) {
    void save({ ...clone(cfg), controller: { ...clone(cfg.controller), ...patch } }, message);
  }
  function patchViewmodel(patch: Partial<FpsConfig['viewmodel']>, message?: string) {
    void save({ ...clone(cfg), viewmodel: { ...clone(cfg.viewmodel), ...patch } }, message);
  }
  function patchCrosshair(patch: Partial<FpsConfig['crosshair']>, message?: string) {
    void save({ ...clone(cfg), crosshair: { ...clone(cfg.crosshair), ...patch } }, message);
  }
  function patchWaves(patch: Partial<FpsConfig['waves']>, message?: string) {
    void save({ ...clone(cfg), waves: { ...clone(cfg.waves), ...patch } }, message);
  }

  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updateFpsTemplate' }] as never);
    if (ok) {
      toast(t('fps.updated'), 'ok');
    } else {
      toast(t('fps.updateUpToDate'), 'info');
    }
  }

  function openCard(card: FpsTutorialCard) {
    if (card.targetNodeId) {
      select(card.targetNodeId, false);
      toast(t('fps.tutorialSelected'), 'info');
    }
  }

  function num(value: string): number {
    return Number(value);
  }
  function clock(value: number): string {
    return localizedNumber(Number(Number(value).toFixed(2)));
  }
  const variants = $derived(
    ((library?.variants as Array<{ id: string; nameFa: string; nameEn: string; summaryFa: string; summaryEn: string }> | undefined) ?? [
      { id: 'waves', nameFa: 'میدان موج دشمن', nameEn: 'Enemy waves arena', summaryFa: '', summaryEn: '' },
      { id: 'range', nameFa: 'میدان تیراندازی هدف', nameEn: 'Target range', summaryFa: '', summaryEn: '' }
    ])
  );
</script>

<div class="fps-panel" data-fps-panel>
  <p class="muted small">{t('fps.subtitle')}</p>

  <section class="fps-section" data-fps-template>
    <h4>{t('fps.templateTitle')}</h4>
    {#if active}
      <div class="status-grid">
        <div><span>{t('fps.templateId')}</span><strong>{cfg.templateId}</strong></div>
        <div><span>{t('fps.variant')}</span><strong>{cfg.variant === 'range' ? t('fps.variantRange') : t('fps.variantWaves')}</strong></div>
        <div><span>{t('fps.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('fps.player')}</span><strong class="mono">{cfg.playerNodeId.slice(0, 12)}</strong></div>
      </div>
      <div class="row-actions">
        <button class="ghost mini" data-fps-update onclick={updateTemplate}>{t('fps.updateTemplate')}</button>
        <button class="ghost mini" data-fps-recreate-waves onclick={() => applyTemplate('waves')}>{t('fps.recreateWaves')}</button>
        <button class="ghost mini" data-fps-recreate-range onclick={() => applyTemplate('range')}>{t('fps.recreateRange')}</button>
      </div>
      <p class="muted tiny">{t('fps.versionHint')}</p>
    {:else}
      <p class="muted small">{t('fps.empty')}</p>
      <div class="variant-row">
        {#each variants as v}
          <button class="variant-card" class:active={variant === v.id} data-fps-variant={v.id} onclick={() => (variant = v.id as 'waves' | 'range')}>
            <strong>{i18n.locale === 'fa' ? v.nameFa : v.nameEn}</strong>
            <span class="muted tiny">{i18n.locale === 'fa' ? v.summaryFa : v.summaryEn}</span>
          </button>
        {/each}
      </div>
      <button class="primary" data-fps-create onclick={() => applyTemplate(variant)}>{t('fps.createOneClick')}</button>
      <p class="muted tiny">{t('fps.emptyHint')}</p>
    {/if}
  </section>

  {#if active}
    <section class="fps-section" data-fps-controller>
      <h4>{t('fps.controller')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('fps.sensitivity')}</span><input type="number" min="0.1" max="10" step="0.05" data-fps-sensitivity value={cfg.controller.mouseSensitivity} onchange={(e) => patchController({ mouseSensitivity: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.fov')}</span><input type="number" min="50" max="120" step="1" data-fps-fov value={cfg.controller.fov} onchange={(e) => patchController({ fov: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.sprintMultiplier')}</span><input type="number" min="1" max="3" step="0.05" value={cfg.controller.sprintMultiplier} onchange={(e) => patchController({ sprintMultiplier: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.crouchHeight')}</span><input type="number" min="0.4" max="1.6" step="0.05" value={cfg.controller.crouchHeight} onchange={(e) => patchController({ crouchHeight: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.standHeight')}</span><input type="number" min="0.8" max="3" step="0.05" value={cfg.controller.standHeight} onchange={(e) => patchController({ standHeight: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.headBobAmount')}</span><input type="number" min="0" max="0.2" step="0.01" value={cfg.controller.headBobAmount} onchange={(e) => patchController({ headBobAmount: num(e.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-fps-invert-y checked={cfg.controller.invertY} onchange={(e) => patchController({ invertY: e.currentTarget.checked }, t('fps.saved'))} /><span>{t('fps.invertY')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.controller.headBob} onchange={(e) => patchController({ headBob: e.currentTarget.checked })} /><span>{t('fps.headBob')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.controller.leanStub} onchange={(e) => patchController({ leanStub: e.currentTarget.checked })} /><span>{t('fps.leanStub')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.controller.footstepHooks} onchange={(e) => patchController({ footstepHooks: e.currentTarget.checked })} /><span>{t('fps.footstepHooks')}</span></label>
        <label class="check-row"><input type="checkbox" data-fps-controller checked={cfg.controller.controllerSupport} onchange={(e) => patchController({ controllerSupport: e.currentTarget.checked })} /><span>{t('fps.controllerSupport')}</span></label>
        <label class="check-row"><input type="checkbox" data-fps-touch checked={cfg.controller.touchControls} onchange={(e) => patchController({ touchControls: e.currentTarget.checked }, t('fps.saved'))} /><span>{t('fps.touchControls')}</span></label>
      </div>
      <p class="muted tiny">{t('fps.controllerHint')}</p>
    </section>

    <section class="fps-section" data-fps-viewmodel>
      <h4>{t('fps.viewmodel')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('fps.sway')}</span><input type="number" min="0" max="2" step="0.05" data-fps-sway value={cfg.viewmodel.sway} onchange={(e) => patchViewmodel({ sway: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.adsFov')}</span><input type="number" min="30" max="100" step="1" data-fps-ads-fov value={cfg.viewmodel.adsFov} onchange={(e) => patchViewmodel({ adsFov: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.offsetX')}</span><input type="number" step="0.01" value={cfg.viewmodel.offset[0]} onchange={(e) => patchViewmodel({ offset: [num(e.currentTarget.value), cfg.viewmodel.offset[1], cfg.viewmodel.offset[2]] })} /></label>
        <label class="field"><span>{t('fps.offsetY')}</span><input type="number" step="0.01" value={cfg.viewmodel.offset[1]} onchange={(e) => patchViewmodel({ offset: [cfg.viewmodel.offset[0], num(e.currentTarget.value), cfg.viewmodel.offset[2]] })} /></label>
        <label class="field"><span>{t('fps.offsetZ')}</span><input type="number" step="0.01" value={cfg.viewmodel.offset[2]} onchange={(e) => patchViewmodel({ offset: [cfg.viewmodel.offset[0], cfg.viewmodel.offset[1], num(e.currentTarget.value)] })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" checked={cfg.viewmodel.adsStub} onchange={(e) => patchViewmodel({ adsStub: e.currentTarget.checked })} /><span>{t('fps.adsStub')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.viewmodel.muzzleFlash} onchange={(e) => patchViewmodel({ muzzleFlash: e.currentTarget.checked })} /><span>{t('fps.muzzleFlash')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.viewmodel.reloadHooks} onchange={(e) => patchViewmodel({ reloadHooks: e.currentTarget.checked })} /><span>{t('fps.reloadHooks')}</span></label>
      </div>
      <p class="muted tiny">{t('fps.viewmodelHint')}</p>
    </section>

    <section class="fps-section" data-fps-crosshair>
      <h4>{t('fps.crosshair')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('fps.crosshairStyle')}</span>
          <select data-fps-crosshair-style value={cfg.crosshair.style} onchange={(e) => patchCrosshair({ style: e.currentTarget.value }, t('fps.crosshairSaved'))}>
            {#each ['dot', 'cross', 'ring', 'none'] as style}
              <option value={style}>{t(('fps.crosshair.' + style) as TextKey)}</option>
            {/each}
          </select>
        </label>
        <label class="field"><span>{t('fps.crosshairColor')}</span><input type="color" value={cfg.crosshair.color} onchange={(e) => patchCrosshair({ color: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('fps.crosshairSize')}</span><input type="number" min="2" max="64" step="1" value={cfg.crosshair.size} onchange={(e) => patchCrosshair({ size: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.crosshairGap')}</span><input type="number" min="0" max="32" step="1" value={cfg.crosshair.gap} onchange={(e) => patchCrosshair({ gap: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.crosshairOpacity')}</span><input type="number" min="0.1" max="1" step="0.05" value={cfg.crosshair.opacity} onchange={(e) => patchCrosshair({ opacity: num(e.currentTarget.value) })} /></label>
      </div>
      <label class="check-row"><input type="checkbox" checked={cfg.crosshair.hitMarker} onchange={(e) => patchCrosshair({ hitMarker: e.currentTarget.checked })} /><span>{t('fps.hitMarker')}</span></label>
      <p class="muted tiny">{t('fps.accessibilityHint')}</p>
    </section>

    <section class="fps-section" data-fps-waves>
      <h4>{t('fps.waves')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('fps.mode')}</span>
          <select value={cfg.waves.mode} onchange={(e) => patchWaves({ mode: e.currentTarget.value })}>
            <option value="waves">{t('fps.variantWaves')}</option>
            <option value="range">{t('fps.variantRange')}</option>
          </select>
        </label>
        <label class="field"><span>{t('fps.waveSize')}</span><input type="number" min="0" max="64" step="1" data-fps-wave-size value={cfg.waves.waveSize} onchange={(e) => patchWaves({ waveSize: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.totalWaves')}</span><input type="number" min="1" max="50" step="1" value={cfg.waves.totalWaves} onchange={(e) => patchWaves({ totalWaves: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.spawnInterval')}</span><input type="number" min="0.2" max="60" step="0.1" value={cfg.waves.spawnIntervalSecs} onchange={(e) => patchWaves({ spawnIntervalSecs: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.targetCount')}</span><input type="number" min="1" max="50" step="1" value={cfg.waves.targetCount} onchange={(e) => patchWaves({ targetCount: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.targetDistance')}</span><input type="number" min="2" max="100" step="1" value={cfg.waves.targetDistance} onchange={(e) => patchWaves({ targetDistance: num(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('fps.scoreGoal')}</span><input type="number" min="1" max="10000" step="1" value={cfg.waves.scoreGoal} onchange={(e) => patchWaves({ scoreGoal: num(e.currentTarget.value) })} /></label>
      </div>
      <label class="check-row"><input type="checkbox" checked={cfg.waves.enabled} onchange={(e) => patchWaves({ enabled: e.currentTarget.checked })} /><span>{t('fps.wavesEnabled')}</span></label>
      <p class="muted tiny">{t('fps.wavesHint', { preset: t(('editor.preset.' + (project?.settings.preset ?? 'balanced')) as TextKey) })}</p>
    </section>

    <section class="fps-section" data-fps-tutorials>
      <h4>{t('fps.tutorialTitle')} <span class="num">{localizedNumber(cfg.tutorialCards.length)}</span></h4>
      {#each cfg.tutorialCards as card}
        <button class="tutorial-card" data-fps-tutorial={card.id} onclick={() => openCard(card)}>
          <strong>{i18n.locale === 'fa' ? card.titleFa : card.titleEn}</strong>
          <span class="muted small">{i18n.locale === 'fa' ? card.bodyFa : card.bodyEn}</span>
          <span class="tag">{card.tag}</span>
        </button>
      {/each}
      <p class="muted tiny">{t('fps.tutorialHint')}</p>
    </section>

    <section class="fps-section" data-fps-issues>
      <h4>{t('fps.issues')}</h4>
      {#if fpsIssues.length === 0}
        <p class="ok small">{t('fps.noIssues')}</p>
      {:else}
        {#each fpsIssues.slice(0, 8) as issue}
          <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-fps-issue={issue.code}>
            {i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}
          </p>
        {/each}
      {/if}
      <p class="muted tiny">{t('fps.perfNote', { fps: localizedNumber(30) })}</p>
    </section>
  {/if}
</div>

<style>
  .fps-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .fps-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .fps-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .checks { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.74rem; }
  .check-row input { width: auto; }
  .status-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; font-size: 0.72rem; }
  .status-grid > div { border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 1px; }
  .status-grid span { color: var(--muted); font-size: 0.64rem; }
  .mono { font-family: ui-monospace, monospace; font-size: 0.7rem; }
  .variant-row { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .variant-card { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; padding: 7px; border: 1px solid var(--line); border-radius: 8px; background: transparent; color: inherit; cursor: pointer; text-align: start; }
  .variant-card.active { border-color: var(--accent); box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 40%, transparent); }
  .tutorial-card { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; padding: 7px; border: 1px solid var(--line); border-radius: 7px; background: color-mix(in srgb, var(--panel) 70%, transparent); color: inherit; cursor: pointer; text-align: start; }
  .tutorial-card:hover { border-color: var(--accent); }
  .tag { font-size: 0.6rem; padding: 1px 6px; border-radius: 999px; background: color-mix(in srgb, var(--accent) 18%, transparent); }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .note { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
</style>
