<script lang="ts">
  import { editor, refreshProject, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);

  let localData = $state<any>(null);
  let draft = $state<any>(null);
  let dirty = $state(false);
  let loadError = $state('');
  let applying = $state(false);
  let selectedControlId = $state('');
  let caseId = $state('phone_portrait');
  let frameEl = $state<HTMLDivElement | null>(null);
  let drag = $state<{ id: string; pointerId: number } | null>(null);
  let previewTimer: ReturnType<typeof setTimeout> | null = null;

  const presets = $derived<any[]>(localData?.presets ?? []);
  const matrixSizes = $derived<any[]>(localData?.matrixSizes ?? []);
  const matrix = $derived<any[]>(localData?.matrix ?? []);
  const issues = $derived<any[]>(localData?.issues ?? []);
  const selectedControl = $derived<any>(draft?.controls?.find((c: any) => c.id === selectedControlId) ?? null);
  const phoneCase = $derived(
    matrixSizes.find((m: any) => m.id === caseId) ??
      matrixSizes.find((m: any) => m.orientation === (draft?.orientation === 'landscape' ? 'landscape' : 'portrait')) ??
      { id: 'phone_portrait', orientation: 'portrait', width: 390, height: 844 }
  );
  const uncovered = $derived<string[]>(localData?.uncovered ?? []);
  const guidance = $derived<string[]>(localData?.guidance ?? []);
  const active = $derived(Boolean(localData?.active));

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  function applyReport(res: any) {
    if (!localData) return;
    localData = {
      ...localData,
      requiredActions: res.requiredActions ?? localData.requiredActions,
      coveredActions: res.coveredActions ?? localData.coveredActions,
      uncovered: res.uncovered ?? [],
      guidance: res.guidance ?? [],
      matrix: res.matrix ?? [],
      issues: res.issues ?? []
    };
  }

  async function previewDraft() {
    if (!editor.projectId || !draft) return;
    try {
      const res = await api.touchPreview(editor.projectId, { config: JSON.parse(JSON.stringify(draft)) });
      applyReport(res);
    } catch (e) {
      loadError = errText(e);
    }
  }

  function schedulePreview() {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => void previewDraft(), 140);
  }

  function defaultPreset() {
    const target = draft?.orientation === 'landscape' ? 'phone_landscape' : 'phone_portrait';
    if (matrixSizes.some((m: any) => m.id === target)) caseId = target;
  }

  async function load(pid: string) {
    try {
      const data = await api.touch(pid);
      localData = data;
      loadError = '';
      if (data.config && data.config.preset) {
        draft = JSON.parse(JSON.stringify(data.config));
      } else {
        const res = await api.touchPreview(pid, {
          preset: 'joystick_buttons',
          orientation: 'auto',
          leftHanded: false,
          resetLayout: true,
          haptics: false,
          safeMarginPx: 12,
          controlScale: 1.0,
          opacity: 0.72,
          swipeCamera: true,
          cameraSensitivity: 1.0,
          deadzone: 0.15,
          pauseOnInterruption: true
        });
        draft = res.config;
        applyReport(res);
      }
      dirty = false;
      selectedControlId = draft?.controls?.[0]?.id ?? '';
      defaultPreset();
    } catch (e) {
      loadError = errText(e);
    }
  }

  $effect(() => {
    const pid = editor.projectId;
    const h = editor.hash;
    void h;
    if (!pid) return;
    void load(pid);
  });

  async function rebuildPreset(preset: string, keepDirty = true) {
    if (!editor.projectId || !draft) return;
    try {
      const res = await api.touchPreview(editor.projectId, {
        preset,
        orientation: draft.orientation,
        leftHanded: draft.leftHanded,
        safeMarginPx: draft.safeMarginPx,
        controlScale: draft.controlScale,
        opacity: draft.opacity,
        haptics: draft.haptics,
        swipeCamera: draft.swipeCamera,
        cameraSensitivity: draft.cameraSensitivity,
        deadzone: draft.deadzone,
        pauseOnInterruption: draft.pauseOnInterruption,
        tapToMove: preset === 'tap_to_move',
        resetLayout: true
      });
      draft = res.config;
      applyReport(res);
      dirty = keepDirty;
      if (!draft.controls.some((c: any) => c.id === selectedControlId)) {
        selectedControlId = draft.controls[0]?.id ?? '';
      }
    } catch (e) {
      loadError = errText(e);
    }
  }

  async function applyLayout() {
    if (!draft || applying) return;
    applying = true;
    try {
      const ok = await runCommands([{ type: 'setTouchConfig', touch: JSON.parse(JSON.stringify(draft)) }]);
      if (ok) {
        dirty = false;
        await refreshProject();
        toast(t('touch.applied'), 'ok');
      }
    } finally {
      applying = false;
    }
  }

  function markDirty() {
    dirty = true;
    schedulePreview();
  }

  function effectiveSize(c: any): number {
    return Math.min(180, Math.max(48, Number(c.size) * Number(draft?.controlScale ?? 1)));
  }

  function controlStyle(c: any) {
    const w = Number(phoneCase.width) || 390;
    const h = Number(phoneCase.height) || 844;
    const sizePct = (effectiveSize(c) / w) * 100;
    return `left:${Number(c.x) * 100}%;top:${Number(c.y) * 100}%;width:${sizePct}%;opacity:${c.opacity ?? draft?.opacity ?? 0.72};`;
  }

  function frameAspect() {
    return `${Number(phoneCase.width) || 390} / ${Number(phoneCase.height) || 844}`;
  }

  function safeInsetPctX(): number {
    const w = Number(phoneCase.width) || 390;
    const h = Number(phoneCase.height) || 844;
    const notch = w > h ? 28 : 24;
    return ((Number(draft?.safeMarginPx ?? 12) + notch) / w) * 100;
  }
  function safeInsetPctY(): number {
    const w = Number(phoneCase.width) || 390;
    const h = Number(phoneCase.height) || 844;
    return (Number(draft?.safeMarginPx ?? 12) / h) * 100;
  }
  function hudPct(): number {
    const w = Number(phoneCase.width) || 390;
    const h = Number(phoneCase.height) || 844;
    return (w > h ? 0.14 : 0.13) * 100;
  }

  function onControlPointerDown(e: PointerEvent, c: any) {
    e.preventDefault();
    selectedControlId = c.id;
    drag = { id: c.id, pointerId: e.pointerId };
    (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
  }

  function onControlPointerMove(e: PointerEvent, c: any) {
    if (!drag || drag.id !== c.id || drag.pointerId !== e.pointerId) return;
    const rect = frameEl?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return;
    const vw = Number(phoneCase.width) || 390;
    const vh = Number(phoneCase.height) || 844;
    const notch = vw > vh ? 28 : 24;
    const margin = Number(draft.safeMarginPx ?? 12) + notch;
    const hud = (vw > vh ? 0.14 : 0.13) * vh;
    const size = effectiveSize(c);
    const half = size * 0.5;
    const minX = margin + half;
    const maxX = Math.max(minX, vw - margin - half);
    const minY = Math.max(margin, hud) + half;
    const maxY = Math.max(minY, vh - margin - half);
    const px = ((e.clientX - rect.left) / rect.width) * vw;
    const py = ((e.clientY - rect.top) / rect.height) * vh;
    c.x = Math.min(1, Math.max(0, Math.min(maxX, Math.max(minX, px)) / vw));
    c.y = Math.min(1, Math.max(0, Math.min(maxY, Math.max(minY, py)) / vh));
    dirty = true;
    schedulePreview();
  }

  function onControlPointerUp(e: PointerEvent) {
    if (drag && drag.pointerId === e.pointerId) drag = null;
  }

  function controlIcon(c: any): string {
    if (c.kind === 'joystick') return '◉';
    if (c.kind === 'look_pad') return '◌';
    if (c.kind === 'tap_zone') return '⌖';
    if (c.kind === 'swipe_zone') return '↔';
    return c.labelFa || c.labelEn || c.id;
  }
  function controlLabel(c: any): string {
    const fa = i18n.locale === 'fa';
    const label = fa ? c.labelFa : c.labelEn;
    if (c.kind === 'joystick' || c.kind === 'look_pad') return label || controlIcon(c);
    return fa ? (c.labelFa || c.id) : (c.labelEn || c.id);
  }
  function presetName(p: any): string {
    return i18n.locale === 'fa' ? p.nameFa : p.nameEn;
  }
  function presetDesc(p: any): string {
    return i18n.locale === 'fa' ? p.descriptionFa : p.descriptionEn;
  }
  function caseLabel(id: string): string {
    const key = ('touch.' + id.replace(/_([a-z])/g, (_m, ch) => ch.toUpperCase())) as TextKey;
    return t(key);
  }
</script>

<div class="touch-panel" data-touch-panel>
  <h3>{t('touch.title')}</h3>
  <p class="muted small">{t('touch.intro')}</p>
  {#if loadError}<p class="warn-line">{loadError}</p>{/if}
  {#if draft}
    <div class="preset-grid">
      {#each presets as p (p.id)}
        <button
          class="preset-card"
          class:active={draft.preset === p.id}
          data-touch-preset={p.id}
          onclick={() => void rebuildPreset(p.id)}
        >
          <strong>{presetName(p)}</strong>
          <span class="muted tiny">{presetDesc(p)}</span>
        </button>
      {/each}
    </div>
    <div class="field-grid">
      <label class="field-row">
        <span>{t('touch.orientation')}</span>
        <select data-touch-orientation value={draft.orientation} onchange={(e) => { draft.orientation = e.currentTarget.value; if (draft.orientation === 'landscape') caseId = 'phone_landscape'; if (draft.orientation === 'portrait') caseId = 'phone_portrait'; markDirty(); }}>
          <option value="auto">{t('touch.orientAuto')}</option>
          <option value="landscape">{t('touch.orientLandscape')}</option>
          <option value="portrait">{t('touch.orientPortrait')}</option>
        </select>
      </label>
      <label class="field-row">
        <span>{t('touch.viewport')}</span>
        <select data-touch-viewport value={caseId} onchange={(e) => (caseId = e.currentTarget.value)}>
          {#each matrixSizes as m (m.id)}
            <option value={m.id}>{caseLabel(m.id)}</option>
          {/each}
        </select>
      </label>
      <label class="field-row">
        <span>{t('touch.safeMargin')}</span>
        <input type="number" min="0" max="80" value={draft.safeMarginPx} data-touch-safe-margin oninput={(e) => { draft.safeMarginPx = Number(e.currentTarget.value); markDirty(); }} />
      </label>
      <label class="field-row">
        <span>{t('touch.controlScale')}</span>
        <input type="number" min="0.7" max="1.6" step="0.05" value={draft.controlScale} data-touch-scale oninput={(e) => { draft.controlScale = Number(e.currentTarget.value); markDirty(); }} />
      </label>
      <label class="field-row">
        <span>{t('touch.opacity')}</span>
        <input type="number" min="0.2" max="1" step="0.05" value={draft.opacity} data-touch-opacity oninput={(e) => { draft.opacity = Number(e.currentTarget.value); for (const c of draft.controls) c.opacity = draft.opacity; markDirty(); }} />
      </label>
      <label class="field-row">
        <span>{t('touch.sensitivity')}</span>
        <input type="number" min="0.3" max="3" step="0.1" value={draft.cameraSensitivity} data-touch-sensitivity oninput={(e) => { draft.cameraSensitivity = Number(e.currentTarget.value); markDirty(); }} />
      </label>
      <label class="field-row">
        <span>{t('touch.deadzone')}</span>
        <input type="number" min="0" max="0.6" step="0.05" value={draft.deadzone} data-touch-deadzone oninput={(e) => { draft.deadzone = Number(e.currentTarget.value); markDirty(); }} />
      </label>
    </div>
    <div class="check-grid">
      <label class="check-row"><input type="checkbox" checked={draft.leftHanded} data-touch-left-handed onchange={(e) => { draft.leftHanded = e.currentTarget.checked; void rebuildPreset(draft.preset); }} /><span>{t('touch.leftHanded')}</span></label>
      <label class="check-row"><input type="checkbox" checked={draft.haptics} data-touch-haptics onchange={(e) => { draft.haptics = e.currentTarget.checked; markDirty(); }} /><span>{t('touch.haptics')}</span></label>
      <label class="check-row"><input type="checkbox" checked={draft.swipeCamera} onchange={(e) => { draft.swipeCamera = e.currentTarget.checked; markDirty(); }} /><span>{t('touch.swipeCamera')}</span></label>
      <label class="check-row"><input type="checkbox" checked={draft.tapToMove} onchange={(e) => { draft.tapToMove = e.currentTarget.checked; markDirty(); }} /><span>{t('touch.tapToMove')}</span></label>
      <label class="check-row"><input type="checkbox" checked={draft.pauseOnInterruption} onchange={(e) => { draft.pauseOnInterruption = e.currentTarget.checked; markDirty(); }} /><span>{t('touch.pauseInterrupt')}</span></label>
    </div>

    <div class="actions-line">
      <button class="mini" data-touch-reset onclick={() => void rebuildPreset(draft.preset)}>{t('touch.resetPreset')}</button>
      <button class="mini primary" data-touch-apply disabled={applying || !draft.preset} onclick={applyLayout}>{t('touch.apply')}</button>
      {#if dirty}<span class="pill warn" data-touch-unsaved>{t('touch.unsaved')}</span>{/if}
      {#if !active}<span class="pill" data-touch-inactive>{t('touch.guidanceOff')}</span>{/if}
    </div>

    <div class="phone-section">
      <strong>{t('touch.phoneFrame')}</strong>
      <div
        class="phone-frame"
        class:landscape={phoneCase.width > phoneCase.height}
        bind:this={frameEl}
        style={`aspect-ratio:${frameAspect()};`}
        data-touch-frame={phoneCase.id}
      >
        <div class="hud-band" style={`height:${hudPct()}%;`}><span>{t('touch.hudBand')}</span></div>
        <div class="safe-band" style={`left:${safeInsetPctX()}%;right:${safeInsetPctX()}%;top:${safeInsetPctY()}%;bottom:${safeInsetPctY()}%;`}></div>
        <div class="mock-scene" aria-hidden="true"></div>
        {#each draft.controls.filter((c: any) => c.visible) as c (c.id)}
          <div
            class="touch-control kind-{c.kind}"
            class:selected={selectedControlId === c.id}
            style={controlStyle(c)}
            data-touch-control={c.id}
            role="button"
            tabindex="0"
            onpointerdown={(e) => onControlPointerDown(e, c)}
            onpointermove={(e) => onControlPointerMove(e, c)}
            onpointerup={onControlPointerUp}
            onpointercancel={onControlPointerUp}
            onclick={() => (selectedControlId = c.id)}
            onkeydown={(e) => e.key === 'Enter' && (selectedControlId = c.id)}
          >
            <span>{controlLabel(c)}</span>
          </div>
        {/each}
      </div>
      <p class="muted tiny">{t('touch.explainer')}</p>
    </div>

    <div class="matrix-box" data-touch-matrix>
      <strong>{t('touch.matrix')}</strong>
      <table>
        <tbody>
          {#each matrix as row}
            <tr data-touch-matrix-row={row.id} class:bad={!row.safeAreaOk || row.hudOverlap || row.tinyControls > 0}>
              <td>{caseLabel(row.id)}</td>
              <td class="num">{localizedNumber(row.width)}×{localizedNumber(row.height)}</td>
              <td>{row.safeAreaOk ? t('touch.matrixSafe') : t('touch.matrixUnsafe')}{#if row.hudOverlap} · {t('touch.matrixHud')}{/if}</td>
              <td class="num">{localizedNumber(row.minSizePx)} px</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    <div class="coverage-box">
      <p class="small num">
        {t('touch.requiredActions', { count: localizedNumber((localData?.requiredActions ?? []).length) })} ·
        {t('touch.coveredActions', { covered: localizedNumber((localData?.coveredActions ?? []).length), required: localizedNumber((localData?.requiredActions ?? []).length) })}
      </p>
      {#if uncovered.length === 0 && active}
        <p class="ok-line">{t('touch.allCovered')}</p>
      {:else if guidance.length > 0}
        <p class="warn-line">{t('touch.keyboardOnly')} <strong dir="ltr">{guidance.join(', ')}</strong></p>
      {/if}
    </div>

    <div class="issues-box" data-touch-issues>
      <strong>{t('touch.warnings')}</strong>
      {#if issues.length === 0}
        <p class="ok-line">{t('touch.none')}</p>
      {:else}
        {#each issues as issue}
          <p class="warn-line" data-touch-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
        {/each}
      {/if}
    </div>

    <div class="control-list">
      <strong>{t('touch.controls')}</strong>
      {#each draft.controls as c (c.id)}
        {@const isSel = selectedControlId === c.id}
        <div class="control-row" class:selected={isSel} data-touch-control-row={c.id}>
          <div class="control-head">
            <button class="mini" data-touch-select={c.id} onclick={() => (selectedControlId = c.id)}>
              {controlIcon(c)} {c.id}
            </button>
            <span class="pill">{c.kind}</span>
            <span class="muted tiny" dir="ltr">{(c.actions ?? []).join(', ')}</span>
          </div>
          {#if isSel}
            <div class="field-grid two">
              <label class="field-row">
                <span>{t('touch.sizePx')}</span>
                <input type="number" min="48" max="180" value={c.size} data-touch-control-size oninput={(e) => { c.size = Number(e.currentTarget.value); markDirty(); }} />
              </label>
              <label class="field-row">
                <span>{t('touch.opacityShort')}</span>
                <input type="number" min="0.2" max="1" step="0.05" value={c.opacity} oninput={(e) => { c.opacity = Number(e.currentTarget.value); markDirty(); }} />
              </label>
              <label class="field-row">
                <span>{t('touch.labels')} fa</span>
                <input dir="rtl" value={c.labelFa} oninput={(e) => { c.labelFa = e.currentTarget.value; markDirty(); }} />
              </label>
              <label class="field-row">
                <span>{t('touch.labels')} en</span>
                <input dir="ltr" value={c.labelEn} oninput={(e) => { c.labelEn = e.currentTarget.value; markDirty(); }} />
              </label>
            </div>
            <div class="check-grid">
              <label class="check-row"><input type="checkbox" checked={c.haptic} onchange={(e) => { c.haptic = e.currentTarget.checked; markDirty(); }} /><span>{t('touch.haptic')}</span></label>
              <label class="check-row"><input type="checkbox" checked={c.visible} onchange={(e) => { c.visible = e.currentTarget.checked; markDirty(); }} /><span>{t('touch.visible')}</span></label>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .touch-panel { display: flex; flex-direction: column; gap: 8px; font-size: 12px; padding: 2px 2px 20px; }
  h3 { margin: 2px 0; font-size: 13px; }
  .preset-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .preset-card { text-align: start; border: 1px solid rgba(255,255,255,0.12); border-radius: 8px; padding: 6px 7px; background: rgba(255,255,255,0.03); display: flex; flex-direction: column; gap: 2px; cursor: pointer; font-family: inherit; }
  .preset-card.active { border-color: var(--accent); background: rgba(77,212,198,0.1); }
  .preset-card strong { font-size: 11px; }
  .field-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 4px 8px; }
  .field-grid.two { grid-template-columns: 1fr; }
  .field-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-size: 11px; }
  .field-row input, .field-row select { width: 88px; font-size: 11px; }
  .check-grid { display: flex; flex-direction: column; gap: 3px; }
  .check-row { display: flex; align-items: flex-start; gap: 5px; font-size: 10.5px; line-height: 1.4; }
  .actions-line { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .phone-section { display: flex; flex-direction: column; gap: 5px; align-items: center; }
  .phone-frame { position: relative; width: 210px; max-width: 100%; border: 2px solid rgba(255,255,255,0.25); border-radius: 16px; overflow: hidden; background: linear-gradient(180deg, #1b2b33 0%, #253d38 55%, #3c4a3b 100%); touch-action: none; user-select: none; }
  .phone-frame.landscape { width: 100%; }
  .mock-scene { position: absolute; inset: 0; background: radial-gradient(circle at 35% 75%, rgba(127,200,227,0.25), transparent 45%), linear-gradient(160deg, transparent 55%, rgba(46,125,85,0.45) 56%); }
  .hud-band { position: absolute; left: 0; right: 0; top: 0; background: rgba(255,183,3,0.12); border-bottom: 1px dashed rgba(255,183,3,0.5); display: flex; align-items: center; justify-content: center; font-size: 8px; color: #ffd166; pointer-events: none; }
  .safe-band { position: absolute; border: 1px dashed rgba(77,212,198,0.55); border-radius: 8px; pointer-events: none; }
  .touch-control { position: absolute; transform: translate(-50%, -50%); display: flex; align-items: center; justify-content: center; text-align: center; font-size: 8.5px; line-height: 1.1; color: #eafffb; background: rgba(15, 28, 32, 0.72); border: 2px solid rgba(77,212,198,0.7); border-radius: 50%; cursor: grab; touch-action: none; overflow: hidden; padding: 2px; }
  .touch-control.kind-button { border-radius: 14px; background: rgba(20, 36, 40, 0.85); }
  .touch-control.kind-tap_zone, .touch-control.kind-swipe_zone { border-radius: 10px; border-style: dashed; background: rgba(15,28,32,0.25); }
  .touch-control.selected { box-shadow: 0 0 0 2px rgba(255,255,255,0.75); }
  .matrix-box, .coverage-box, .issues-box { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; display: flex; flex-direction: column; gap: 4px; }
  .matrix-box table { width: 100%; border-collapse: collapse; font-size: 10px; }
  .matrix-box td { padding: 2px 3px; border-bottom: 1px solid rgba(255,255,255,0.06); }
  .matrix-box tr.bad td { color: #ffb703; }
  .control-list { display: flex; flex-direction: column; gap: 5px; }
  .control-row { border: 1px solid rgba(255,255,255,0.09); border-radius: 7px; padding: 5px 6px; display: flex; flex-direction: column; gap: 4px; }
  .control-row.selected { border-color: var(--accent); }
  .control-head { display: flex; align-items: center; gap: 5px; flex-wrap: wrap; }
  .ok-line { margin: 1px 0; color: #4dd4c6; font-size: 10.5px; }
  .warn-line { margin: 1px 0; color: #ffb703; font-size: 10.5px; line-height: 1.45; }
  .tiny { font-size: 9.5px; margin: 0; }
</style>
