<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let report = $state<any>(null);
  let draft = $state<any>({ runs: [], ciEnabled: true, timeBoxSecs: 30 });
  let previewDiff = $state<any>(null);
  let issues = $state<any[]>([]);
  let results = $state<any[]>([]);
  let selected = $state<number>(0);
  let replayText = $state('');
  let replayMsg = $state('');
  let error = $state('');
  let busy = $state('');

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }
  function applyReport(res: any, keepDraft = false) {
    report = res;
    if (!keepDraft) draft = JSON.parse(JSON.stringify(res.config ?? { runs: [], ciEnabled: true, timeBoxSecs: 30 }));
    issues = res.issues ?? [];
    results = (res.runs ?? []).map((r: any) => r.report).filter(Boolean);
    replayText = results[0]?.replay ? JSON.stringify(results[0].replay, null, 2) : '';
  }
  async function loadAll() {
    const pid = editor.projectId; if (!pid) return;
    try { applyReport(await api.bots(pid)); error = ''; } catch (e) { error = errText(e); }
  }
  async function doPreview() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'preview'; error = '';
    try {
      const res = await api.botsPreview(pid, { botConfig: draft });
      previewDiff = res.preview?.diff ?? null;
      issues = res.issues ?? [];
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doApply() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'apply'; error = '';
    try {
      const res = await api.botsApply(pid, { botConfig: draft, confirmed: true });
      previewDiff = res.outcome?.diff ?? null;
      applyReport(res.report ?? {}, true);
      await refreshProject();
      toast(t('bot.applied'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doUndo() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'undo';
    try { await api.undo(pid); await refreshProject(); await loadAll(); toast(t('bot.undone'), 'ok'); }
    catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function runBots() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'run'; error = '';
    try {
      const res = await api.botsRun(pid, {});
      results = res.reports ?? [];
      selected = 0;
      replayText = results[0]?.replay ? JSON.stringify(results[0].replay, null, 2) : '';
      replayMsg = '';
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function runInjected() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'inject';
    try {
      const res = await api.botsRun(pid, { kind: 'goal_seek', seed: 5, maxSeconds: 10, softlockSecs: 3, injectedSoftlock: true });
      results = res.reports ?? [];
      selected = 0;
      replayText = results[0]?.replay ? JSON.stringify(results[0].replay, null, 2) : '';
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doReplay() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'replay';
    try {
      const res = await api.botsReplay(pid, { replay: replayText });
      results = [res.report];
      selected = 0;
      replayMsg = loc('بازپخش اجرا شد.', 'Replay ran.');
    } catch (e) { replayMsg = errText(e); } finally { busy = ''; }
  }
  function loadPreset(p: any) { draft = JSON.parse(JSON.stringify(p.config)); previewDiff = null; issues = []; }
  function addRun() {
    const n = (draft.runs?.length ?? 0) + 1;
    draft = { ...draft, runs: [...(draft.runs ?? []), { id: `run-${n}`, kind: 'goal_seek', seed: n * 7, maxSeconds: 12, timeBoxSecs: 30, softlockSecs: 6 }] };
  }
  function removeRun(i: number) { const arr = [...(draft.runs ?? [])]; arr.splice(i, 1); draft = { ...draft, runs: arr }; }
  function markerPos(m: any, i: number) {
    const x = Number(m.pos?.[0] ?? 0); const z = Number(m.pos?.[2] ?? 0);
    const cx = Math.max(8, Math.min(132, 70 + x * 5));
    const cy = Math.max(8, Math.min(102, 55 + z * 5 + (i % 3) * 0.5));
    return { x: cx, y: cy };
  }
  let current = $derived(results[selected] ?? null);

  onMount(() => { void loadAll(); });
</script>

<div class="bot-panel" data-bot-panel>
  <div class="head">
    <div><h3>{t('bot.title')}</h3><p class="muted tiny">{t('bot.intro')}</p></div>
    <button class="mini" onclick={loadAll} disabled={busy !== ''}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-bot-error>{error}</p>{/if}

  <section class="box" data-bot-presets>
    <strong class="tiny">{t('bot.presets')}</strong>
    <div class="chips">
      {#each report?.presets ?? [] as p}
        <button class="mini" data-bot-preset={p.id} title={loc(p.descriptionFa, p.descriptionEn)} onclick={() => loadPreset(p)}>{loc(p.nameFa, p.nameEn)}</button>
      {/each}
    </div>
  </section>

  <section class="box" data-bot-runs>
    <div class="row"><strong class="tiny">{t('bot.runs')}</strong><button class="mini" data-bot-add-run onclick={addRun}>{t('bot.addRun')}</button></div>
    {#each draft.runs ?? [] as r, i}
      <div class="run" data-bot-run={r.id}>
        <div class="row"><strong class="tiny">{r.id}</strong><button class="mini" onclick={() => removeRun(i)} aria-label={t('common.delete')}>×</button></div>
        <div class="grid2">
          <label>{t('bot.kind')}
            <select data-bot-kind value={r.kind} onchange={(e) => (draft.runs[i].kind = e.currentTarget.value)}>
              {#each report?.kinds ?? ['wander', 'explore', 'goal_seek', 'fuzzer', 'replay'] as k}<option value={k}>{t(`bot.kind.${k}` as TextKey)}</option>{/each}
            </select>
          </label>
          <label>{t('bot.seed')}<input type="number" min="0" data-bot-seed value={r.seed} onchange={(e) => (draft.runs[i].seed = Number(e.currentTarget.value))} /></label>
          <label>{t('bot.maxSeconds')}<input type="number" min="1" max="300" data-bot-max value={r.maxSeconds} onchange={(e) => (draft.runs[i].maxSeconds = Number(e.currentTarget.value))} /></label>
          <label>{t('bot.softlock')}<input type="number" min="1" max="60" data-bot-softlock value={r.softlockSecs} onchange={(e) => (draft.runs[i].softlockSecs = Number(e.currentTarget.value))} /></label>
        </div>
      </div>
    {/each}
    <label class="check"><input type="checkbox" data-bot-ci checked={draft.ciEnabled ?? true} onchange={(e) => (draft.ciEnabled = e.currentTarget.checked)} /><span>{t('bot.ci')}</span></label>
  </section>

  <div class="actions">
    <button class="mini" data-bot-preview disabled={busy !== ''} onclick={doPreview}>{t('bot.preview')}</button>
    <button class="mini primary" data-bot-apply disabled={busy !== ''} onclick={doApply}>{t('bot.apply')}</button>
    <button class="mini" data-bot-undo disabled={busy !== ''} onclick={doUndo}>{t('common.undo')}</button>
  </div>
  {#if previewDiff}
    <section class="box" data-bot-diff>
      <strong class="tiny">{t('bot.diff')}</strong>
      {#each (i18n.locale === 'fa' ? previewDiff.humanFa ?? [] : previewDiff.humanEn ?? []) as line}<p class="tiny">{line}</p>{/each}
    </section>
  {/if}
  {#if issues.length}
    <section class="box" data-bot-issues>
      <strong class="tiny">{t('bot.checks')}</strong>
      {#each issues as issue}<p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-bot-issue={issue.code}>{loc(issue.messageFa, issue.messageEn)}</p>{/each}
    </section>
  {/if}

  <div class="actions">
    <button class="mini primary" data-bot-run-suite disabled={busy !== ''} onclick={runBots}>{t('bot.run')}</button>
    <button class="mini" data-bot-run-injected disabled={busy !== ''} onclick={runInjected}>{t('bot.runInjected')}</button>
  </div>

  {#if results.length}
    <section class="box" data-bot-results>
      <div class="chips">
        {#each results as r, i}
          <button class="mini" class:primary={selected === i} data-bot-result={r.runId} onclick={() => { selected = i; replayText = JSON.stringify(r.replay, null, 2); }}>{r.runId} · {r.outcome}</button>
        {/each}
      </div>
    </section>
  {/if}

  {#if current}
    <section class="box" data-bot-report data-bot-outcome={current.outcome}>
      <div class="row">
        <strong class="tiny">{current.runId} · {t(`bot.kind.${current.kind}` as TextKey)}</strong>
        <span class="pill" class:ok={current.outcome === 'goal_reached'} class:warn={current.outcome === 'timeout'} class:bad={current.outcome === 'soft_lock' || current.outcome === 'stuck' || current.outcome === 'died'}>{current.outcome}</span>
      </div>
      <p class="sentence" data-bot-summary>{loc(current.summaryFa, current.summaryEn)}</p>
      <div class="stats">
        <span>{t('bot.seed')}: {localizedNumber(current.seed, 0)}</span>
        <span>{t('bot.frames')}: {localizedNumber(current.frames, 0)}</span>
        <span>{t('bot.deaths')}: {localizedNumber(current.deaths, 0)}</span>
        <span>{t('bot.stars')}: {localizedNumber(current.collected, 0)}</span>
        <span>{t('bot.fpsDips')}: {localizedNumber(current.fpsDips, 0)}</span>
        <span>{t('bot.markers')}: {localizedNumber(current.markers.length, 0)}</span>
      </div>
      <svg class="map" data-bot-map viewBox="0 0 140 110" role="img" aria-label={t('bot.map')}>
        <rect x="2" y="2" width="136" height="106" rx="8" fill="none" stroke="currentColor" stroke-width="0.7" opacity="0.4" />
        {#each current.markers as m, i}
          {@const p = markerPos(m, i)}
          <circle cx={p.x} cy={p.y} r="3.2" fill={m.kind === 'goal' ? '#5fd38d' : m.kind === 'soft_lock' || m.kind === 'stuck' || m.kind === 'death' ? '#ff5d6c' : m.kind === 'star' ? '#ffd84d' : '#7ec8e3'} />
          <text x={p.x} y={p.y + 8} text-anchor="middle" font-size="5" fill="currentColor">{loc(m.labelFa, m.labelEn).slice(0, 12)}</text>
        {/each}
      </svg>
    </section>
  {/if}

  <section class="box" data-bot-replay>
    <div class="row"><strong class="tiny">{t('bot.replay')}</strong><button class="mini" data-bot-replay-run disabled={busy !== ''} onclick={doReplay}>{t('bot.replayRun')}</button></div>
    <textarea data-bot-replay-text rows="4" value={replayText} oninput={(e) => (replayText = e.currentTarget.value)}></textarea>
    {#if replayMsg}<p class="ok-line tiny" data-bot-replay-msg>{replayMsg}</p>{/if}
  </section>
  <p class="muted tiny" data-bot-limits>{loc(report?.limits?.noteFa ?? '', report?.limits?.noteEn ?? '')}</p>
</div>

<style>
  .bot-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .run { border: 1px dashed var(--border); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .grid2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 8px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); min-width: 0; }
  label.check { flex-direction: row; align-items: center; gap: 5px; color: var(--text); }
  select, input, textarea { width: 100%; min-width: 0; font-size: 11px; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border-radius: 999px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .pill.ok { color: #7ee2a8; border-color: #2e6b45; }
  .pill.warn { color: #ffd27a; border-color: #7a5a24; }
  .pill.bad { color: #ff9c9c; border-color: #7a3333; }
  .stats { display: flex; flex-wrap: wrap; gap: 4px 10px; font-size: 11px; color: var(--muted); }
  .map { width: 100%; max-height: 180px; background: var(--panel); border: 1px solid var(--border); border-radius: 6px; color: var(--muted); }
  .sentence { margin: 0; font-size: 11px; line-height: 1.6; }
  .actions { display: flex; gap: 6px; }
  @media (max-width: 520px) { .grid2 { grid-template-columns: 1fr; } }
</style>
