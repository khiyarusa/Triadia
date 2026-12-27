<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const scene = $derived(activeScene());
  const preset = $derived((project?.settings.preset ?? 'balanced') as 'weak' | 'balanced' | 'ultra');
  const adv = $derived((project?.settings.advanced ?? {}) as Record<string, unknown>);
  const isCustom = $derived.by(() => {
    if (!project) return false;
    const d = presetDefaults(preset);
    const a = adv;
    const sameNum = (k: string, fallback: number) => num(a[k], fallback) === Number(d[k]);
    return !(
      sameNum('renderScale', 1) &&
      sameNum('fpsTarget', 60) &&
      String(a.shadowQuality ?? d.shadowQuality) === String(d.shadowQuality) &&
      sameNum('shadowDistance', Number(d.shadowDistance)) &&
      sameNum('maxLights', 8) &&
      sameNum('textureMax', 1024) &&
      sameNum('particleMultiplier', 1) &&
      String(a.aaMode ?? d.aaMode) === String(d.aaMode) &&
      sameNum('lodFar', Number(d.lodFar)) &&
      sameNum('physicsTickHz', 60) &&
      String(a.effects ?? d.effects) === String(d.effects) &&
      Boolean(a.dynamicResolution ?? false) === Boolean(d.dynamicResolution)
    );
  });

  interface Profile {
    key: string;
    nameFa: string;
    nameEn: string;
    renderer: string;
    rendererRestartRequired: boolean;
    renderScale: number;
    dynamicResolution: boolean;
    fpsTarget: number;
    shadowQuality: string;
    shadowDistance: number;
    maxLights: number;
    maxShadowLights: number;
    textureMax: number;
    particleMultiplier: number;
    aaMode: string;
    lodFar: number;
    physicsTickHz: number;
    effects: string;
  }
  interface Device {
    cpuCores: number;
    ramMb: number;
    gpuRenderer: string;
    gpuClass: string;
    mobile: boolean;
    os: string;
  }
  interface Suggestion {
    suggested: 'weak' | 'balanced' | 'ultra';
    suggestedKey: string;
    reasonFa: string;
    reasonEn: string;
    batteryNoteFa: string;
    batteryNoteEn: string;
  }
  interface AuditIssue {
    code: string;
    current: number;
    limit: number;
    messageFa: string;
    messageEn: string;
  }
  interface FixAction {
    action: string;
    nodeId?: string;
    amount?: number;
    shadows?: boolean;
    visible?: boolean;
    sceneId?: string;
    resolution?: number;
  }
  interface Fix {
    kind: string;
    labelFa: string;
    labelEn: string;
    nodeIds: string[];
    action: FixAction;
  }
  interface Audit {
    sceneId: string;
    preset: string;
    effective: Record<string, number | string | boolean>;
    usage: {
      triangles: number;
      lights: number;
      shadowLights: number;
      particles: number;
      meshes: number;
      materials: number;
      estimatedDrawCalls: number;
      materialTextureBytes: number;
    };
    issues: AuditIssue[];
    fixes: Fix[];
    notesFa: string[];
    notesEn: string[];
  }

  let profiles = $state<Profile[]>([]);
  let device = $state<Device | null>(null);
  let suggestion = $state<Suggestion | null>(null);
  let suggestionDismissed = $state(false);
  let audit = $state<Audit | null>(null);
  let advancedOpen = $state(false);
  let switchModal = $state<'weak' | 'balanced' | 'ultra' | null>(null);
  let preview = $state<{ summaryFa: string; summaryEn: string; humanFa: string[]; humanEn: string[]; commands: unknown[] } | null>(null);
  let busy = $state(false);

  const labels: Record<string, string> = {
    weak: 'graphics.summary.weak',
    balanced: 'graphics.summary.balanced',
    ultra: 'graphics.summary.ultra'
  };
  const shadowLabels: Record<string, string> = {
    blob: 'graphics.shadow.blob',
    low: 'graphics.shadow.low',
    medium: 'graphics.shadow.medium',
    high: 'graphics.shadow.high'
  };
  const effectLabels: Record<string, string> = {
    cheap: 'graphics.effects.cheap',
    standard: 'graphics.effects.standard',
    full: 'graphics.effects.full'
  };
  const budgetCodes = [
    'OVER_BUDGET_TRIANGLES',
    'OVER_BUDGET_LIGHTS',
    'OVER_BUDGET_PARTICLES',
    'OVER_BUDGET_DRAW_CALLS',
    'OVER_BUDGET_TEXTURES',
    'OVER_BUDGET_SHADOW_LIGHTS',
    'OVER_BUDGET_TERRAIN',
    'OVER_BUDGET_MATERIAL_TEXTURE',
    'ADVANCED_OVER_PRESET_BUDGET',
    'ADVANCED_GRAPHICS_RANGE'
  ];
  const warnings = $derived(editor.issues.filter((i) => budgetCodes.includes(i.code)));

  function presetDefaults(key: string): Record<string, unknown> {
    if (key === 'weak') {
      return {
        renderScale: 0.85,
        shadowQuality: 'low',
        maxLights: 4,
        textureMax: 512,
        particleMultiplier: 0.5,
        aaMode: 'none',
        shadowDistance: 20,
        lodFar: 60,
        physicsTickHz: 60,
        effects: 'cheap',
        dynamicResolution: true,
        fpsTarget: 30
      };
    }
    if (key === 'ultra') {
      return {
        renderScale: 1,
        shadowQuality: 'high',
        maxLights: 16,
        textureMax: 2048,
        particleMultiplier: 1,
        aaMode: 'msaa4x',
        shadowDistance: 80,
        lodFar: 180,
        physicsTickHz: 60,
        effects: 'full',
        dynamicResolution: false,
        fpsTarget: 60
      };
    }
    return {
      renderScale: 1,
      shadowQuality: 'medium',
      maxLights: 8,
      textureMax: 1024,
      particleMultiplier: 1,
      aaMode: 'fxaa',
      shadowDistance: 45,
      lodFar: 100,
      physicsTickHz: 60,
      effects: 'standard',
      dynamicResolution: false,
      fpsTarget: 60
    };
  }

  const num = (v: unknown, f: number) => (Number.isFinite(Number(v)) ? Number(v) : f);

  async function loadPresets() {
    try {
      const res = await fetch('/api/graphics/presets');
      const data = await res.json();
      profiles = data.presets ?? [];
      device = data.device ?? null;
      suggestion = data.suggestion ?? null;
    } catch {
      profiles = [];
    }
  }

  async function loadAudit() {
    if (!editor.projectId || !scene) return;
    try {
      const res = await fetch(`/api/projects/${editor.projectId}/graphics/audit`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ sceneId: scene.id })
      });
      const data = await res.json();
      if (res.ok) audit = data.audit;
    } catch {
      /* budget panel refresh is best effort */
    }
  }

  onMount(() => {
    void loadPresets();
  });

  $effect(() => {
    const sid = scene?.id;
    const hash = editor.hash;
    if (sid && editor.projectId) {
      void hash;
      void loadAudit();
    }
  });

  async function applyPreset(key: 'weak' | 'balanced' | 'ultra', keepAdvanced = false) {
    if (!project) return;
    if (isCustom && !keepAdvanced && switchModal !== key) {
      switchModal = key;
      return;
    }
    switchModal = null;
    const cmds = keepAdvanced
      ? [{ type: 'setPresetKeepAdvanced', preset: key }]
      : [{ type: 'setPreset', preset: key }];
    const ok = await runCommands(cmds);
    if (ok) {
      toast(t('graphics.presetApplied'), 'ok');
      preview = null;
    }
  }

  async function patchAdvanced(key: string, value: unknown) {
    if (!project) return;
    const next = { ...adv, [key]: value };
    const ok = await runCommands([{ type: 'setAdvancedGraphics', advanced: next }]);
    if (ok) toast(t('graphics.advancedSaved'), 'ok');
  }

  async function resetAdvanced() {
    const ok = await runCommands([{ type: 'resetAdvancedGraphics' }]);
    if (ok) toast(t('graphics.advancedReset'), 'ok');
  }

  function fixCommand(fix: Fix): unknown {
    const a = fix.action;
    switch (a.action) {
      case 'setParticleAmount':
        return { type: 'setComponentField', nodeId: a.nodeId, componentType: 'particle', field: 'amount', value: a.amount };
      case 'setLightShadows':
        return { type: 'setComponentField', nodeId: a.nodeId, componentType: 'light', field: 'shadows', value: a.shadows };
      case 'setNodeVisible':
        return { type: 'setVisible', nodeId: a.nodeId, visible: a.visible };
      case 'setTerrainResolution':
        return { type: 'terrainSetResolution', sceneId: a.sceneId, resolution: a.resolution };
      default:
        return null;
    }
  }

  async function previewCommands(commands: unknown[]) {
    if (!editor.projectId || !commands.length) return;
    busy = true;
    preview = null;
    try {
      const res = await fetch(`/api/projects/${editor.projectId}/commands/preview`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ commands })
      });
      const data = await res.json();
      if (!res.ok) {
        toast(data?.error?.messageFa && i18n.locale === 'fa' ? data.error.messageFa : data?.error?.messageEn || t('editor.errorGeneric'), 'error');
        return;
      }
      const diff = data.preview?.diff;
      preview = {
        summaryFa: diff?.summaryFa ?? '',
        summaryEn: diff?.summaryEn ?? '',
        humanFa: diff?.humanFa ?? [],
        humanEn: diff?.humanEn ?? [],
        commands
      };
    } finally {
      busy = false;
    }
  }

  async function previewFix(fix: Fix) {
    const cmd = fixCommand(fix);
    if (cmd) await previewCommands([cmd]);
  }

  async function previewAll() {
    if (!audit) return;
    const cmds = audit.fixes.map(fixCommand).filter(Boolean);
    await previewCommands(cmds);
  }

  async function applyPreview() {
    if (!preview) return;
    const ok = await runCommands(preview.commands);
    if (ok) {
      toast(t('graphics.fixApplied'), 'ok');
      preview = null;
    }
  }

  function bar(usage: number, limit: number): number {
    if (!limit) return 0;
    return Math.max(0, Math.min(100, Math.round((usage / limit) * 100)));
  }
  const usageRows = $derived.by(() => {
    if (!audit) return [];
    const e = audit.effective;
    return [
      { key: 'triangles', label: t('graphics.usage.triangles'), value: audit.usage.triangles, limit: num(e.maxTriangles, 0) },
      { key: 'lights', label: t('graphics.usage.lights'), value: audit.usage.lights, limit: num(e.maxLights, 0) },
      { key: 'shadows', label: t('graphics.usage.shadows'), value: audit.usage.shadowLights, limit: num(e.maxShadowLights, 0) },
      { key: 'particles', label: t('graphics.usage.particles'), value: audit.usage.particles, limit: num(e.maxParticles, 0) },
      { key: 'drawCalls', label: t('graphics.usage.drawCalls'), value: audit.usage.estimatedDrawCalls, limit: num(e.maxDrawCalls, 0) }
    ];
  });
  const shownSuggestion = $derived(suggestion && !suggestionDismissed && suggestion.suggested !== preset ? suggestion : null);
  const currentProfile = $derived(profiles.find((p) => p.key === preset));
</script>

<div class="graphics-panel" data-graphics-panel>
  <p class="muted small">{t('graphics.subtitle')}</p>

  {#if shownSuggestion && device}
    <section class="g-section detect-card" data-graphics-suggestion>
      <h4>{t('graphics.detect.title')}</h4>
      <div class="device-line num small">
        <span>{t('graphics.ram')}: {localizedNumber(Math.round(device.ramMb / 1024))} GB</span>
        <span>{t('graphics.cores')}: {localizedNumber(device.cpuCores)}</span>
        <span>{t('graphics.gpu')}: {device.gpuRenderer || device.gpuClass}</span>
      </div>
      <p class="small">{t('graphics.detect.why')}: {i18n.locale === 'fa' ? shownSuggestion.reasonFa : shownSuggestion.reasonEn}</p>
      <div class="row-actions">
        <button class="primary mini" data-graphics-suggest-apply onclick={() => applyPreset(shownSuggestion.suggested)}>
          {t('graphics.detect.apply')} · {t(('editor.preset.' + shownSuggestion.suggested) as TextKey)}
        </button>
        <button class="ghost mini" onclick={() => (suggestionDismissed = true)}>{t('graphics.detect.dismiss')}</button>
      </div>
    </section>
  {/if}

  <div class="preset-grid">
    {#each profiles as p}
      <button
        class="preset-card"
        class:active={p.key === preset}
        data-graphics-preset={p.key}
        onclick={() => applyPreset(p.key as 'weak' | 'balanced' | 'ultra')}
      >
        <span class="preset-name">
          {i18n.locale === 'fa' ? p.nameFa : p.nameEn}
          {#if p.key === preset && isCustom}<em class="badge">{t('graphics.customBadge')}</em>{/if}
        </span>
        <span class="preset-summary">{t(labels[p.key] as TextKey)}</span>
        <span class="preset-meta num">
          {localizedNumber(p.renderScale)}× · {p.maxLights} {t('graphics.usage.lights')} · {localizedNumber(p.textureMax)}px · {localizedNumber(p.fpsTarget)} fps
        </span>
      </button>
    {/each}
  </div>

  {#if currentProfile}
    <section class="g-section">
      <h4>{t('graphics.inGameTitle')}</h4>
      <p class="muted small">{t('graphics.inGameNote')}</p>
      <p class="muted small">{t('graphics.batteryNote')}</p>
    </section>
  {/if}

  <section class="g-section" data-graphics-budget>
    <div class="section-head">
      <h4>{t('graphics.budgetTitle')}</h4>
      <button class="ghost mini" onclick={() => loadAudit()}>{t('graphics.refresh')}</button>
    </div>
    {#if audit}
      <p class="small" class:ok={audit.issues.length === 0} class:over={audit.issues.length > 0}>
        {audit.issues.length === 0
          ? t('graphics.budgetOk', { preset: t(('editor.preset.' + preset) as TextKey) })
          : t('graphics.budgetOver', { preset: t(('editor.preset.' + preset) as TextKey) })}
      </p>
      {#each usageRows as row}
        <div class="bar-row" data-graphics-usage={row.key}>
          <span class="bar-label">{row.label}</span>
          <div class="bar-track"><div class="bar-fill" class:over={row.value > row.limit} style={`width: ${bar(row.value, row.limit)}%`}></div></div>
          <span class="bar-num num">{localizedNumber(row.value)} / {localizedNumber(row.limit)}</span>
        </div>
      {/each}
      {#if audit.issues.length}
        <div class="issue-list">
          {#each audit.issues as issue}
            <p class="warning-line small" data-graphics-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
          {/each}
        </div>
      {/if}
    {:else}
      <p class="muted small">{t('app.loading')}</p>
    {/if}
    {#if warnings.length}
      <details class="warnings">
        <summary>{t('graphics.budgetWarnings')} ({localizedNumber(warnings.length)})</summary>
        {#each warnings.slice(0, 8) as w}
          <p class="warning-line small">{i18n.locale === 'fa' ? w.messageFa : w.messageEn}</p>
        {/each}
      </details>
    {/if}
  </section>

  <section class="g-section" data-graphics-optimize>
    <h4>{t('graphics.optimizeTitle')}</h4>
    {#if audit && audit.fixes.length}
      <div class="fix-actions">
        <button class="ghost mini" data-graphics-preview-all disabled={busy} onclick={previewAll}>{t('graphics.preview')}</button>
      </div>
      {#each audit.fixes as fix, idx}
        <div class="fix-row" data-graphics-fix={fix.kind}>
          <span class="small">{i18n.locale === 'fa' ? fix.labelFa : fix.labelEn}</span>
          <button class="ghost mini" data-graphics-preview-fix={idx} disabled={busy} onclick={() => previewFix(fix)}>{t('graphics.preview')}</button>
        </div>
      {/each}
      {#if audit.notesFa.length}
        <p class="muted small">{i18n.locale === 'fa' ? audit.notesFa.join(' ') : audit.notesEn.join(' ')}</p>
      {/if}
    {:else}
      <p class="muted small">{t('graphics.optimizeEmpty')}</p>
    {/if}
    {#if preview}
      <div class="preview-card" data-graphics-preview>
        <strong class="small">{t('graphics.previewTitle')}</strong>
        <p class="small">{i18n.locale === 'fa' ? preview.summaryFa : preview.summaryEn}</p>
        <ul>
          {#each (i18n.locale === 'fa' ? preview.humanFa : preview.humanEn).slice(0, 6) as line}
            <li class="small">{line}</li>
          {/each}
        </ul>
        <button class="primary mini" data-graphics-apply disabled={busy} onclick={applyPreview}>{t('graphics.applyFix')}</button>
      </div>
    {/if}
  </section>

  <section class="g-section" data-graphics-advanced>
    <div class="section-head">
      <button class="ghost mini" data-graphics-advanced-toggle onclick={() => (advancedOpen = !advancedOpen)} aria-expanded={advancedOpen}>
        {advancedOpen ? '▾' : '▸'} {t('graphics.advancedToggle')}
      </button>
      {#if isCustom}
        <span class="badge">{t('graphics.customBadge')}</span>
        <button class="ghost mini" data-graphics-reset onclick={resetAdvanced}>{t('graphics.resetAdvanced')}</button>
      {/if}
    </div>
    {#if advancedOpen}
      <p class="muted small">{t('graphics.advancedHint')}</p>
      <div class="adv-grid">
        <label class="field">
          <span>{t('graphics.renderScale')}</span>
          <input data-adv="renderScale" type="number" min="0.5" max="1.5" step="0.05" value={num(adv.renderScale, 1)} onchange={(e) => patchAdvanced('renderScale', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.fpsTarget')}</span>
          <input data-adv="fpsTarget" type="number" min="15" max="240" step="1" value={num(adv.fpsTarget, 60)} onchange={(e) => patchAdvanced('fpsTarget', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.shadowQuality')}</span>
          <select data-adv="shadowQuality" value={String(adv.shadowQuality ?? 'medium')} onchange={(e) => patchAdvanced('shadowQuality', e.currentTarget.value)}>
            {#each Object.entries(shadowLabels) as [k, lk]}
              <option value={k}>{t(lk as TextKey)}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>{t('graphics.shadowDistance')}</span>
          <input data-adv="shadowDistance" type="number" min="5" max="200" step="1" value={num(adv.shadowDistance, 45)} onchange={(e) => patchAdvanced('shadowDistance', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.maxLights')}</span>
          <input data-adv="maxLights" type="number" min="1" max="32" step="1" value={num(adv.maxLights, 8)} onchange={(e) => patchAdvanced('maxLights', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.textureMax')}</span>
          <select data-adv="textureMax" value={String(num(adv.textureMax, 1024))} onchange={(e) => patchAdvanced('textureMax', Number(e.currentTarget.value))}>
            {#each [256, 512, 1024, 2048, 4096] as v}
              <option value={String(v)}>{localizedNumber(v)}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>{t('graphics.particleMultiplier')}</span>
          <input data-adv="particleMultiplier" type="number" min="0.1" max="4" step="0.1" value={num(adv.particleMultiplier, 1)} onchange={(e) => patchAdvanced('particleMultiplier', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.aaMode')}</span>
          <select data-adv="aaMode" value={String(adv.aaMode ?? 'fxaa')} onchange={(e) => patchAdvanced('aaMode', e.currentTarget.value)}>
            <option value="none">None</option>
            <option value="fxaa">FXAA</option>
            <option value="msaa2x">MSAA 2x</option>
            <option value="msaa4x">MSAA 4x</option>
          </select>
        </label>
        <label class="field">
          <span>{t('graphics.lodFar')}</span>
          <input data-adv="lodFar" type="number" min="10" max="1000" step="5" value={num(adv.lodFar, 100)} onchange={(e) => patchAdvanced('lodFar', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.physicsTick')}</span>
          <input data-adv="physicsTickHz" type="number" min="30" max="240" step="1" value={num(adv.physicsTickHz, 60)} onchange={(e) => patchAdvanced('physicsTickHz', Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('graphics.effects')}</span>
          <select data-adv="effects" value={String(adv.effects ?? 'standard')} onchange={(e) => patchAdvanced('effects', e.currentTarget.value)}>
            {#each Object.entries(effectLabels) as [k, lk]}
              <option value={k}>{t(lk as TextKey)}</option>
            {/each}
          </select>
        </label>
      </div>
      <label class="check-row">
        <input data-adv="dynamicResolution" type="checkbox" checked={Boolean(adv.dynamicResolution)} onchange={(e) => patchAdvanced('dynamicResolution', e.currentTarget.checked)} />
        <span>{t('graphics.dynamicRes', { fps: localizedNumber(num(adv.fpsTarget, 60)) })}</span>
      </label>
    {/if}
  </section>

  {#if switchModal}
    <div class="confirm-card" data-graphics-switch-modal role="dialog" aria-modal="true">
      <h4>{t('graphics.switchCustomTitle')}</h4>
      <p class="small">{t('graphics.switchCustomBody')}</p>
      <div class="row-actions">
        <button class="primary mini" data-graphics-keep onclick={() => applyPreset(switchModal!, true)}>{t('graphics.keepCustom')}</button>
        <button class="ghost mini" data-graphics-reset-switch onclick={() => applyPreset(switchModal!, false)}>{t('graphics.resetOnSwitch')}</button>
        <button class="ghost mini" onclick={() => (switchModal = null)}>{t('common.cancel')}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .graphics-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .g-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .g-section h4 { margin: 0; font-size: 0.9rem; }
  .section-head { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .section-head h4 { margin-inline-end: auto; }
  .preset-grid { display: grid; grid-template-columns: 1fr; gap: 7px; }
  .preset-card { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; text-align: start; padding: 9px; border: 1px solid var(--line); border-radius: 9px; background: color-mix(in srgb, var(--panel) 88%, transparent); color: inherit; cursor: pointer; }
  .preset-card:hover { border-color: color-mix(in srgb, var(--accent) 55%, var(--line)); }
  .preset-card.active { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 24%, transparent); }
  .preset-name { font-weight: 700; display: flex; align-items: center; gap: 6px; }
  .preset-summary { font-size: 0.76rem; color: var(--muted); line-height: 1.55; }
  .preset-meta { font-size: 0.7rem; color: var(--muted); }
  .badge { font-style: normal; font-size: 0.64rem; padding: 1px 6px; border-radius: 999px; background: color-mix(in srgb, var(--warn, #ffb454) 22%, transparent); color: var(--warn, #ffb454); border: 1px solid color-mix(in srgb, var(--warn, #ffb454) 45%, transparent); }
  .detect-card { border-color: color-mix(in srgb, var(--accent) 50%, var(--line)); background: color-mix(in srgb, var(--accent) 8%, transparent); }
  .device-line { display: flex; flex-wrap: wrap; gap: 7px; color: var(--muted); }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; }
  .bar-row { display: grid; grid-template-columns: 92px 1fr 88px; align-items: center; gap: 6px; font-size: 0.74rem; }
  .bar-label { color: var(--muted); }
  .bar-track { height: 7px; border-radius: 999px; background: color-mix(in srgb, var(--line) 65%, transparent); overflow: hidden; }
  .bar-fill { height: 100%; border-radius: 999px; background: var(--accent); }
  .bar-fill.over { background: var(--danger, #e5534b); }
  .bar-num { text-align: end; color: var(--muted); }
  .ok { color: var(--ok, #4cc38a); }
  .over { color: var(--danger, #e5534b); }
  .issue-list { display: flex; flex-direction: column; gap: 4px; }
  .warning-line { color: var(--warn, #ffb454); margin: 0; line-height: 1.55; }
  .warnings summary { cursor: pointer; font-size: 0.78rem; }
  .fix-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; border-top: 1px dashed var(--line); padding-top: 5px; }
  .preview-card { border: 1px solid var(--line); border-radius: 7px; padding: 8px; display: flex; flex-direction: column; gap: 5px; background: color-mix(in srgb, var(--panel) 70%, transparent); }
  .preview-card ul { margin: 0; padding-inline-start: 16px; display: flex; flex-direction: column; gap: 2px; }
  .adv-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 7px; }
  .field { display: flex; flex-direction: column; gap: 3px; font-size: 0.72rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.76rem; }
  .check-row input { width: auto; }
  .confirm-card { border: 1px solid var(--accent); border-radius: 9px; padding: 10px; display: flex; flex-direction: column; gap: 7px; background: color-mix(in srgb, var(--accent) 8%, var(--panel)); }
  .confirm-card h4 { margin: 0; font-size: 0.88rem; }
  @media (max-width: 520px) { .adv-grid { grid-template-columns: 1fr; } }
</style>
