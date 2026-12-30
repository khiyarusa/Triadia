<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let report = $state<any>(null);
  let draft = $state<any>({});
  let previewDiff = $state<any>(null);
  let issues = $state<any[]>([]);
  let checker = $state<any[]>([]);
  let contrast = $state<number>(0);
  let error = $state('');
  let busy = $state('');
  let focusLog = $state('');

  const matrices: Record<string, string> = {
    deuteranopia: '0.625 0.375 0 0 0  0.7 0.3 0 0 0  0 0.3 0.7 0 0  0 0 0 1 0',
    protanopia: '0.567 0.433 0 0 0  0.558 0.442 0 0 0  0 0.242 0.758 0 0  0 0 0 1 0',
    tritanopia: '0.95 0.05 0 0 0  0 0.433 0.567 0 0  0 0.475 0.525 0 0  0 0 0 1 0'
  };
  const FILTER_ID = 'triadia-a11y-filter';

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }
  function ensureSvg() {
    if (typeof document === 'undefined' || document.getElementById(FILTER_ID)) return;
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    svg.setAttribute('width', '0'); svg.setAttribute('height', '0'); svg.style.position = 'absolute';
    for (const [name, vals] of Object.entries(matrices)) {
      const f = document.createElementNS(ns, 'filter');
      f.setAttribute('id', `${FILTER_ID}-${name}`);
      f.setAttribute('color-interpolation-filters', 'sRGB');
      const m = document.createElementNS(ns, 'feColorMatrix');
      m.setAttribute('type', 'matrix');
      m.setAttribute('values', vals);
      f.appendChild(m); svg.appendChild(f);
    }
    document.body.appendChild(svg);
  }
  function applyPrefs(cfg: any) {
    if (typeof document === 'undefined') return;
    const scale = Number(cfg?.uiScale ?? 1) || 1;
    document.documentElement.style.setProperty('--a11y-zoom', String(scale));
    try { document.body.style.zoom = String(scale); } catch { /* ignore */ }
    document.body.classList.toggle('a11y-high-contrast', Boolean(cfg?.highContrast));
    document.body.classList.toggle('a11y-no-focus', cfg?.focusRing === false);
    ensureSvg();
    const canvas = document.querySelector('.canvas-wrap canvas') as HTMLElement | null;
    const filter = String(cfg?.colorFilter ?? 'off');
    if (canvas) {
      canvas.style.filter = filter !== 'off' && matrices[filter] ? `url(#${FILTER_ID}-${filter})` : '';
      canvas.dataset.a11yFilter = filter;
    }
  }
  function applyReport(res: any, keepDraft = false) {
    report = res;
    if (!keepDraft) draft = JSON.parse(JSON.stringify(res.config ?? {}));
    issues = res.issues ?? [];
    checker = res.checker ?? [];
    contrast = Number(res.contrastRatio ?? 0);
    applyPrefs(draft);
  }
  async function loadAll() {
    const pid = editor.projectId; if (!pid) return;
    try { applyReport(await api.accessibility(pid)); error = ''; } catch (e) { error = errText(e); }
  }
  async function doPreview() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'preview'; error = '';
    try {
      const res = await api.accessibilityPreview(pid, { accessibilityConfig: draft });
      previewDiff = res.preview?.diff ?? null;
      issues = res.issues ?? [];
      checker = res.checker ?? checker;
      contrast = Number(res.contrastRatio ?? contrast);
      applyPrefs(draft);
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doApply() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'apply'; error = '';
    try {
      const res = await api.accessibilityApply(pid, { accessibilityConfig: draft, confirmed: true });
      previewDiff = res.outcome?.diff ?? null;
      applyReport(res.report ?? {});
      await refreshProject();
      toast(t('a11y.applied'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doUndo() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'undo';
    try {
      await api.undo(pid);
      await refreshProject();
      await loadAll();
      toast(t('a11y.undone'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  function loadPreset(p: any) { draft = JSON.parse(JSON.stringify(p.config)); previewDiff = null; issues = []; applyPrefs(draft); }
  function addCue() {
    const n = (draft.subtitleCues?.length ?? 0) + 1;
    draft = { ...draft, subtitleCues: [...(draft.subtitleCues ?? []), { id: `cue-${n}`, kind: 'sfx', key: 'new', textFa: 'پیام صدا', textEn: 'Sound cue' }] };
  }
  function removeCue(i: number) { const arr = [...(draft.subtitleCues ?? [])]; arr.splice(i, 1); draft = { ...draft, subtitleCues: arr }; }
  function setRemap(action: string, key: string) {
    const remaps = { ...(draft.keyboardRemaps ?? {}) };
    if (key.trim()) remaps[action] = key; else delete remaps[action];
    draft = { ...draft, keyboardRemaps: remaps };
  }
  function setTouchAlt(action: string, value: string) {
    const alts = { ...(draft.touchAlternatives ?? {}) };
    if (value.trim()) alts[action] = value; else delete alts[action];
    draft = { ...draft, touchAlternatives: alts };
  }
  function onKeydown(e: KeyboardEvent) {
    const el = document.activeElement as HTMLElement | null;
    if (!el) return;
    const tag = el.tagName.toLowerCase();
    if (e.key === 'Tab' && (tag === 'button' || tag === 'input' || tag === 'select' || tag === 'textarea' || tag === 'a')) {
      const label = el.getAttribute('aria-label') || el.textContent?.trim().slice(0, 32) || el.getAttribute('data-a11y-panel') || tag;
      focusLog = `${label}`;
    }
  }
  onMount(() => {
    void loadAll();
    window.addEventListener('keydown', onKeydown);
  });
  onDestroy(() => {
    window.removeEventListener('keydown', onKeydown);
    if (typeof document !== 'undefined') {
      document.body.style.zoom = '';
      document.documentElement.style.removeProperty('--a11y-zoom');
      document.body.classList.remove('a11y-high-contrast', 'a11y-no-focus');
      const canvas = document.querySelector('.canvas-wrap canvas') as HTMLElement | null;
      if (canvas) { canvas.style.filter = ''; delete canvas.dataset.a11yFilter; }
    }
  });
</script>

<div class="a11y-panel" data-a11y-panel>
  <div class="head">
    <div><h3>{t('a11y.title')}</h3><p class="muted tiny">{t('a11y.intro')}</p></div>
    <button class="mini" onclick={loadAll} disabled={busy !== ''}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-a11y-error>{error}</p>{/if}

  <section class="box" data-a11y-presets>
    <strong class="tiny">{t('a11y.presets')}</strong>
    <div class="chips">
      {#each report?.presets ?? [] as p}
        <button class="mini" data-a11y-preset={p.id} title={loc(p.descriptionFa, p.descriptionEn)} onclick={() => loadPreset(p)}>{loc(p.nameFa, p.nameEn)}</button>
      {/each}
    </div>
  </section>

  <section class="box" data-a11y-maker>
    <strong class="tiny">{t('a11y.maker')}</strong>
    <div class="grid2">
      <label>{t('a11y.uiScale')} <span class="num">×{localizedNumber(draft.uiScale ?? 1, 2)}</span>
        <input type="range" min="0.8" max="1.6" step="0.05" data-a11y-ui-scale value={draft.uiScale ?? 1} oninput={(e) => { draft = { ...draft, uiScale: Number(e.currentTarget.value) }; applyPrefs(draft); }} />
      </label>
      <label>{t('a11y.minFont')}
        <input type="number" min="11" max="32" data-a11y-min-font value={draft.minFontPx ?? 14} onchange={(e) => (draft = { ...draft, minFontPx: Number(e.currentTarget.value) })} />
      </label>
      <label>{t('a11y.bg')}<input type="color" data-a11y-bg value={draft.uiBackground ?? '#111820'} oninput={(e) => (draft = { ...draft, uiBackground: e.currentTarget.value })} /></label>
      <label>{t('a11y.text')}<input type="color" data-a11y-text value={draft.uiText ?? '#eef4fb'} oninput={(e) => (draft = { ...draft, uiText: e.currentTarget.value })} /></label>
    </div>
    <div class="chips">
      <label class="check"><input type="checkbox" data-a11y-high-contrast checked={Boolean(draft.highContrast)} onchange={(e) => { draft = { ...draft, highContrast: e.currentTarget.checked }; applyPrefs(draft); }} /><span>{t('a11y.highContrast')}</span></label>
      <label class="check"><input type="checkbox" data-a11y-focus-ring checked={draft.focusRing ?? true} onchange={(e) => { draft = { ...draft, focusRing: e.currentTarget.checked }; applyPrefs(draft); }} /><span>{t('a11y.focusRing')}</span></label>
    </div>
    <p class="muted tiny" data-a11y-focus-log>{t('a11y.focusNow')}: {focusLog || '—'}</p>
  </section>

  <section class="box" data-a11y-game>
    <strong class="tiny">{t('a11y.game')}</strong>
    <div class="chips">
      <label class="check"><input type="checkbox" data-a11y-subtitles checked={draft.subtitles ?? true} onchange={(e) => (draft = { ...draft, subtitles: e.currentTarget.checked })} /><span>{t('a11y.subtitles')}</span></label>
      <label class="check"><input type="checkbox" data-a11y-speaker-names checked={draft.speakerNames ?? true} onchange={(e) => (draft = { ...draft, speakerNames: e.currentTarget.checked })} /><span>{t('a11y.speakerNames')}</span></label>
      <label class="check"><input type="checkbox" data-a11y-reduce-motion checked={Boolean(draft.reduceMotion)} onchange={(e) => (draft = { ...draft, reduceMotion: e.currentTarget.checked })} /><span>{t('a11y.reduceMotion')}</span></label>
    </div>
    <div class="grid2">
      <label>{t('a11y.subtitleSize')}
        <select data-a11y-subtitle-size value={draft.subtitleSize ?? 'medium'} onchange={(e) => (draft = { ...draft, subtitleSize: e.currentTarget.value })}>
          {#each report?.subtitleSizes ?? ['small', 'medium', 'large'] as s}<option value={s}>{t(`a11y.size.${s}` as TextKey)}</option>{/each}
        </select>
      </label>
      <label>{t('a11y.subtitleBg')}
        <input type="range" min="0" max="1" step="0.05" data-a11y-subtitle-bg value={draft.subtitleBackground ?? 0.65} oninput={(e) => (draft = { ...draft, subtitleBackground: Number(e.currentTarget.value) })} />
      </label>
      <label>{t('a11y.colorFilter')}
        <select data-a11y-filter value={draft.colorFilter ?? 'off'} onchange={(e) => { draft = { ...draft, colorFilter: e.currentTarget.value }; applyPrefs(draft); }}>
          {#each report?.colorFilters ?? ['off', 'deuteranopia', 'protanopia', 'tritanopia'] as f}<option value={f}>{t(`profile.filter.${f}` as TextKey)}</option>{/each}
        </select>
      </label>
      <label>{t('a11y.flashRate')}
        <input type="range" min="0.5" max="3" step="0.1" data-a11y-flash-rate value={draft.flashRateHz ?? 3} oninput={(e) => (draft = { ...draft, flashRateHz: Number(e.currentTarget.value) })} />
      </label>
      <label>{t('a11y.flashCap')}
        <input type="range" min="0" max="1" step="0.05" data-a11y-flash-cap value={draft.flashIntensityCap ?? 0.6} oninput={(e) => (draft = { ...draft, flashIntensityCap: Number(e.currentTarget.value) })} />
      </label>
    </div>
  </section>

  <section class="box" data-a11y-remap>
    <strong class="tiny">{t('a11y.remap')}</strong>
    <p class="muted tiny">{t('a11y.remapHint')}</p>
    <div class="remap-list">
      {#each report?.actions ?? [] as action}
        <div class="remap-row" data-a11y-action={action}>
          <span class="tiny">{t(`a11y.action.${action}` as TextKey)}</span>
          <input class="key" data-a11y-key={action} placeholder={t('a11y.defaultKey')} value={(draft.keyboardRemaps ?? {})[action] ?? ''} onchange={(e) => setRemap(action, e.currentTarget.value)} />
          <input class="key" data-a11y-touch={action} placeholder={t('a11y.touchAlt')} value={(draft.touchAlternatives ?? {})[action] ?? ''} onchange={(e) => setTouchAlt(action, e.currentTarget.value)} />
        </div>
      {/each}
    </div>
  </section>

  <section class="box" data-a11y-cues>
    <div class="row"><strong class="tiny">{t('a11y.cues')}</strong><button class="mini" data-a11y-add-cue onclick={addCue}>{t('a11y.addCue')}</button></div>
    {#each draft.subtitleCues ?? [] as c, i}
      <div class="cue-row" data-a11y-cue={c.id}>
        <input data-a11y-cue-key value={c.key} onchange={(e) => (draft.subtitleCues[i].key = e.currentTarget.value)} />
        <input data-a11y-cue-fa value={c.textFa} onchange={(e) => (draft.subtitleCues[i].textFa = e.currentTarget.value)} />
        <input data-a11y-cue-en value={c.textEn} onchange={(e) => (draft.subtitleCues[i].textEn = e.currentTarget.value)} />
        <button class="mini" onclick={() => removeCue(i)} aria-label={t('common.delete')}>×</button>
      </div>
    {/each}
  </section>

  <section class="box" data-a11y-checker>
    <div class="row">
      <strong class="tiny">{t('a11y.checker')}</strong>
      <span class="pill" data-a11y-contrast>{localizedNumber(contrast, 2)}:1</span>
    </div>
    {#each checker as row}
      <div class="check-row" data-a11y-check-row={row.id} data-a11y-status={row.status}>
        <span class="pill" class:ok={row.status === 'ok'} class:warn={row.status === 'warn'} class:bad={row.status === 'fail'}>{row.status}</span>
        <span class="tiny">{loc(row.labelFa, row.labelEn)}</span>
        <span class="muted tiny detail">{loc(row.detailFa, row.detailEn)}</span>
      </div>
    {/each}
  </section>

  <div class="actions">
    <button class="mini" data-a11y-preview disabled={busy !== ''} onclick={doPreview}>{t('a11y.preview')}</button>
    <button class="mini primary" data-a11y-apply disabled={busy !== ''} onclick={doApply}>{t('a11y.apply')}</button>
    <button class="mini" data-a11y-undo disabled={busy !== ''} onclick={doUndo}>{t('common.undo')}</button>
  </div>

  {#if previewDiff}
    <section class="box" data-a11y-diff>
      <strong class="tiny">{t('a11y.diff')}</strong>
      {#each (i18n.locale === 'fa' ? previewDiff.humanFa ?? [] : previewDiff.humanEn ?? []) as line}<p class="tiny">{line}</p>{/each}
    </section>
  {/if}

  {#if issues.length}
    <section class="box" data-a11y-issues>
      <strong class="tiny">{t('a11y.issues')}</strong>
      {#each issues as issue}<p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-a11y-issue={issue.code}>{loc(issue.messageFa, issue.messageEn)}</p>{/each}
    </section>
  {/if}
  {#if report?.limits}
    <p class="muted tiny" data-a11y-limits>{loc(report.limits.noteFa, report.limits.noteEn)}</p>
  {/if}
</div>

<style>
  .a11y-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .grid2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 8px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); min-width: 0; }
  label.check { flex-direction: row; align-items: center; gap: 5px; color: var(--text); }
  select, input { width: 100%; min-width: 0; font-size: 11px; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border-radius: 999px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .pill.ok { color: #7ee2a8; border-color: #2e6b45; }
  .pill.warn { color: #ffd27a; border-color: #7a5a24; }
  .pill.bad { color: #ff9c9c; border-color: #7a3333; }
  .remap-list { display: flex; flex-direction: column; gap: 4px; max-height: 170px; overflow: auto; }
  .remap-row { display: grid; grid-template-columns: 1fr 0.8fr 0.9fr; gap: 4px; align-items: center; }
  .remap-row .key { font-family: var(--font-mono); font-size: 10px; }
  .cue-row { display: grid; grid-template-columns: 0.7fr 1.1fr 1.1fr auto; gap: 4px; align-items: center; }
  .check-row { display: grid; grid-template-columns: auto 0.9fr 1.2fr; gap: 6px; align-items: center; }
  .detail { min-width: 0; }
  .actions { display: flex; gap: 6px; }
  @media (max-width: 520px) { .grid2 { grid-template-columns: 1fr; } .remap-row, .cue-row { grid-template-columns: 1fr; } }
</style>
