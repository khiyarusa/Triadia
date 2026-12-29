<script lang="ts">
  import { editor, activeScene, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { profiler } from '../lib/profiler.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());

  let report = $state<any>(null);
  let issues = $state<any[]>([]);
  let target = $state<'preset' | 'weak' | 'balanced' | 'ultra'>('preset');
  let loading = $state(false);
  let busyFix = $state('');
  let error = $state('');
  let updatedAt = $state('');

  async function fetchReport() {
    const pid = editor.projectId;
    if (!pid) return;
    loading = true;
    try {
      const rt = profiler.runtime;
      const query: Record<string, string | number> = {
        source: 'preview',
        fps: rt.fps,
        frameMs: rt.frameMs,
        drawCalls: rt.drawCalls,
        triangles: rt.triangles,
        entities: rt.entities,
        textureBytes: Math.round(profiler.textureMb * 1048576)
      };
      if (scene?.id) query.sceneId = scene.id;
      if (target !== 'preset') query.targetPreset = target;
      const res = await api.profiler(pid, query);
      report = res.report;
      issues = res.issues ?? [];
      profiler.textureMb = Math.round(((res.report?.recount?.textureBytes ?? 0) / 1048576) * 10) / 10;
      updatedAt = new Date().toLocaleTimeString();
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const pid = editor.projectId;
    const h = editor.hash;
    const sid = scene?.id;
    const tp = target;
    void h;
    void sid;
    void tp;
    if (!pid) return;
    void fetchReport();
    const timer = setInterval(() => void fetchReport(), 1600);
    return () => clearInterval(timer);
  });

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : String(e);
  }

  function statusText(status: string): string {
    if (status === 'green') return t('prof.green');
    if (status === 'amber') return t('prof.amber');
    return t('prof.red');
  }

  function kindLabel(kind: string): string {
    if (kind === 'light_limits') return t('prof.kindLight');
    if (kind === 'lod') return t('prof.kindLod');
    if (kind === 'texture_resize') return t('prof.kindTexture');
    if (kind === 'instancing') return t('prof.kindInstancing');
    return kind;
  }

  function rowValue(row: any): string {
    const v = Number(row.actual ?? 0);
    const limit = Number(row.limit ?? 0);
    const show = row.unit === 'MB' || row.unit === 'ms' || row.unit === 'fps' ? localizedNumber(v, 1) : localizedNumber(Math.round(v));
    const showLimit = row.unit === 'MB' || row.unit === 'ms' || row.unit === 'fps' ? localizedNumber(limit, 1) : localizedNumber(Math.round(limit));
    const suffixUnit = row.unit === 'MB' ? 'MB' : row.unit === 'ms' ? 'ms' : row.unit === 'fps' ? 'fps' : '';
    return `${show}${suffixUnit ? ' ' + suffixUnit : ''} / ${showLimit}${suffixUnit ? ' ' + suffixUnit : ''}`;
  }

  function rowLabel(row: any): string {
    const map: Record<string, TextKey> = {
      triangles: 'prof.triangles',
      drawCalls: 'prof.drawCalls',
      textureMb: 'prof.textureMb',
      entities: 'prof.entities',
      lights: 'prof.unitLight',
      shadowLights: 'prof.shadowLights',
      particles: 'prof.unitParticle'
    };
    if (row.id === 'runtimeFps') return t('prof.fps');
    if (row.id === 'runtimeFrameMs') return t('prof.frameMs');
    const key = map[row.id];
    return key ? t(key) : i18n.locale === 'fa' ? row.labelFa : row.labelEn;
  }

  async function applyFix(fix: any) {
    const pid = editor.projectId;
    if (!pid || busyFix) return;
    busyFix = fix.id;
    try {
      if (fix.kind === 'texture_resize') {
        const nodeId = fix.nodeIds?.[0];
        if (!nodeId) throw new Error('missing node');
        await api.downscaleMaterial(pid, nodeId);
        toast(t('prof.textureFixApplied'), 'ok');
      } else {
        await api.profilerApplyFix(pid, {
          sceneId: scene?.id,
          targetPreset: target === 'preset' ? undefined : target,
          fixId: fix.id,
          actor: { kind: 'user' }
        });
        toast(t('prof.fixApplied'), 'ok');
      }
      await refreshProject();
      await fetchReport();
    } catch (e) {
      toast(t('prof.fixFailed', { reason: errText(e) }), 'error');
    } finally {
      busyFix = '';
    }
  }

  function downloadBenchmark() {
    if (!report) return;
    const blob = new Blob([JSON.stringify(report.benchmark, null, 2) + '\n'], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `triadia-benchmark-${report.preset}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<div class="prof-panel" data-profiler-panel>
  <h3>{t('prof.title')}</h3>
  <p class="muted small">{t('prof.intro')}</p>
  <div class="top-row">
    <label class="field-row">
      <span>{t('prof.targetPreset')}</span>
      <select data-prof-preset value={target} onchange={(e) => (target = e.currentTarget.value as any)}>
        <option value="preset">{t('prof.presetEffective')}</option>
        <option value="weak">weak</option>
        <option value="balanced">balanced</option>
        <option value="ultra">ultra</option>
      </select>
    </label>
    <label class="check-row">
      <input type="checkbox" checked={profiler.overlayOn} data-prof-overlay-toggle onchange={(e) => (profiler.overlayOn = e.currentTarget.checked)} />
      <span>{t('prof.overlay')}</span>
    </label>
    <button class="mini" data-prof-refresh onclick={() => void fetchReport()} disabled={loading}>{t('prof.refresh')}</button>
  </div>
  {#if error}<p class="warn-line">{error}</p>{/if}
  {#if report}
    {@const rec = report.recount}
    <div class="overall overall-{report.overall}" data-prof-overall={report.overall}>
      <span class="dot {report.overall}"></span>
      <strong>{t('prof.overall')}: {statusText(report.overall)}</strong>
      <span class="pill">{report.presetEn}</span>
      <span class="muted tiny num">{t('prof.scene')}: {report.sceneId.slice(0, 10)}</span>
    </div>

    <div class="live-grid" data-prof-runtime>
      <strong class="span2">{t('prof.runtime')}</strong>
      <span>{t('prof.fps')}</span><strong class="num" data-prof-live-fps>{localizedNumber(Math.round(profiler.runtime.fps))}</strong>
      <span>{t('prof.frameMs')}</span><strong class="num">{localizedNumber(profiler.runtime.frameMs, 1)}</strong>
      <span>{t('prof.drawCalls')}</span><strong class="num">{localizedNumber(profiler.runtime.drawCalls)}</strong>
      <span>{t('prof.triangles')}</span><strong class="num">{localizedNumber(profiler.runtime.triangles)}</strong>
      <span>{t('prof.textureMb')}</span><strong class="num" data-prof-live-texture>{localizedNumber((rec.textureBytes ?? 0) / 1048576, 1)}</strong>
      <span>{t('prof.entities')}</span><strong class="num">{localizedNumber(profiler.runtime.entities)}</strong>
      <span>{t('prof.instances')}</span><strong class="num">{localizedNumber(rec.instancedGroups ?? 0)}</strong>
    </div>
    <p class="muted tiny">{t('prof.updated')}</p>

    <div class="rows-box" data-prof-rows>
      <strong>{t('prof.budgetRows')}</strong>
      {#each report.rows as row (row.id)}
        <div class="budget-row status-{row.status}" data-prof-row={row.id} data-prof-status={row.status}>
          <span class="dot {row.status}"></span>
          <span class="row-label">{rowLabel(row)}</span>
          <span class="num">{rowValue(row)}</span>
          <span class="pct num">{localizedNumber(Number(row.percent ?? 0), 0)}%</span>
          <span class="row-msg">{i18n.locale === 'fa' ? row.messageFa : row.messageEn}</span>
        </div>
      {/each}
    </div>

    <div class="runtime-box" data-prof-compare>
      <strong>{t('prof.runtimeComparison')}</strong>
      <p class={report.runtimeComparison?.withinTolerance ? 'ok-line' : 'warn-line'}>
        {report.runtimeComparison?.withinTolerance ? t('prof.withinTolerance') : t('prof.outsideTolerance')}
        {i18n.locale === 'fa' ? report.runtimeComparison?.messageFa : report.runtimeComparison?.messageEn}
      </p>
      <p class="muted tiny num">
        {t('prof.tol', {
          tri: localizedNumber(report.runtimeComparison?.tolerancePct?.[0] ?? 0),
          dc: localizedNumber(report.runtimeComparison?.tolerancePct?.[1] ?? 0),
          tex: localizedNumber(report.runtimeComparison?.tolerancePct?.[2] ?? 0)
        })}
      </p>
    </div>

    <div class="fixes-box" data-prof-fixes>
      <strong>{t('prof.fixes')}</strong>
      {#if (report.fixes ?? []).length === 0}
        <p class="ok-line">{t('prof.noFixes')}</p>
      {:else}
        {#each report.fixes as fix (fix.id)}
          <div class="fix-row" data-prof-fix={fix.id} data-prof-fix-kind={fix.kind}>
            <div class="fix-info">
              <span class="pill">{kindLabel(fix.kind)}</span>
              <span class="small">{i18n.locale === 'fa' ? fix.labelFa : fix.labelEn}</span>
              <span class="muted tiny num" dir="ltr">{(fix.nodeIds ?? []).slice(0, 3).join(', ')}</span>
            </div>
            <button class="mini primary" data-prof-apply-fix={fix.id} disabled={busyFix === fix.id} onclick={() => applyFix(fix)}>
              {t('prof.applyFix')}
            </button>
          </div>
        {/each}
      {/if}
    </div>

    <div class="issues-box" data-prof-issues>
      <strong>{t('prof.issues')}</strong>
      {#if issues.length === 0}
        <p class="ok-line">{t('prof.noIssues')}</p>
      {:else}
        {#each issues as issue}
          <p class="warn-line">{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
        {/each}
      {/if}
    </div>

    <div class="bench-box">
      <div class="bench-head">
        <strong>{t('prof.benchmark')}</strong>
        <button class="mini" data-prof-bench-download onclick={downloadBenchmark}>JSON</button>
      </div>
      <pre class="bench-code" dir="ltr">{JSON.stringify(report.benchmark, null, 1)}</pre>
    </div>
  {/if}
</div>

<style>
  .prof-panel { display: flex; flex-direction: column; gap: 8px; font-size: 12px; padding: 2px 2px 20px; }
  h3 { margin: 2px 0; font-size: 13px; }
  .top-row { display: flex; flex-direction: column; gap: 5px; }
  .field-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; font-size: 11px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 11px; }
  .overall { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; padding: 6px 8px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.12); }
  .overall-green { border-color: rgba(77,212,198,0.5); background: rgba(77,212,198,0.08); }
  .overall-amber { border-color: rgba(255,183,3,0.5); background: rgba(255,183,3,0.08); }
  .overall-red { border-color: rgba(255,93,93,0.6); background: rgba(255,93,93,0.09); }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: #4dd4c6; display: inline-block; flex: 0 0 auto; }
  .dot.amber { background: #ffb703; }
  .dot.red { background: #ff5d5d; }
  .live-grid { display: grid; grid-template-columns: 1fr auto; gap: 2px 8px; padding: 7px 8px; border-radius: 8px; background: rgba(255,255,255,0.035); font-size: 11px; }
  .live-grid .span2 { grid-column: 1 / -1; }
  .rows-box, .fixes-box, .issues-box, .runtime-box, .bench-box { display: flex; flex-direction: column; gap: 5px; border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; }
  .budget-row { display: grid; grid-template-columns: 12px 1fr auto auto; gap: 4px 6px; align-items: center; font-size: 10.5px; padding: 3px 0; border-bottom: 1px solid rgba(255,255,255,0.05); }
  .budget-row .row-msg { grid-column: 2 / -1; font-size: 9.5px; color: #9fb0b5; line-height: 1.4; }
  .budget-row.status-red .row-msg { color: #ff9c9c; }
  .budget-row.status-amber .row-msg { color: #ffd166; }
  .fix-row { display: flex; flex-direction: column; gap: 4px; padding: 5px 0; border-bottom: 1px solid rgba(255,255,255,0.06); }
  .fix-info { display: flex; flex-direction: column; gap: 2px; }
  .fix-row .mini { align-self: flex-start; }
  .ok-line { margin: 1px 0; color: #4dd4c6; font-size: 10.5px; }
  .warn-line { margin: 1px 0; color: #ffb703; font-size: 10.5px; line-height: 1.45; }
  .bench-head { display: flex; justify-content: space-between; align-items: center; }
  .bench-code { margin: 0; font-size: 9px; max-height: 130px; overflow: auto; background: rgba(0,0,0,0.25); padding: 5px; border-radius: 5px; }
  .tiny { font-size: 9.5px; margin: 0; }
</style>
