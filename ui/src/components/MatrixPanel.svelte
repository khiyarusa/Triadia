<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  const t = (key: TextKey) => i18n.t(key);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  let report = $state<any>(null);
  let error = $state('');
  let filter = $state('all');
  async function load() { try { report = await api.matrix(); error = ''; } catch (e) { error = e instanceof Error ? e.message : String(e); } }
  onMount(() => { void load(); });
  let cells = $derived((report?.cells ?? []).filter((c: any) => filter === 'all' || c.verdict === filter));
</script>
<div class="matrix-panel" data-matrix-panel>
  <div class="head">
    <div><h3>{t('matrix.title')}</h3><p class="muted tiny">{t('matrix.intro')}</p></div>
    <button class="mini" onclick={load}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-matrix-error>{error}</p>{/if}
  {#if report}
    <section class="box" data-matrix-summary>
      <div class="chips">
        <button class="mini" class:primary={filter === 'all'} onclick={() => (filter = 'all')}>{t('matrix.all')} · {localizedNumber(report.summary?.total ?? 0, 0)}</button>
        <button class="mini" class:primary={filter === 'pass'} onclick={() => (filter = 'pass')}>{t('matrix.pass')} · {localizedNumber(report.summary?.pass ?? 0, 0)}</button>
        <button class="mini" class:primary={filter === 'fail'} onclick={() => (filter = 'fail')}>{t('matrix.fail')} · {localizedNumber(report.summary?.fail ?? 0, 0)}</button>
        <button class="mini" class:primary={filter === 'partial'} onclick={() => (filter = 'partial')}>{t('matrix.partial')} · {localizedNumber(report.summary?.partial ?? 0, 0)}</button>
        <button class="mini" class:primary={filter === 'not_available'} onclick={() => (filter = 'not_available')}>{t('matrix.notAvailable')} · {localizedNumber(report.summary?.notAvailable ?? 0, 0)}</button>
      </div>
      <p class="muted tiny">{loc(report.summary?.noteFa, report.summary?.noteEn)}</p>
    </section>
    <section class="box" data-matrix-cells>
      <strong class="tiny">{t('matrix.cells')}</strong>
      {#each cells as cell}
        <div class="cell" data-matrix-cell={cell.id} data-matrix-verdict={cell.verdict}>
          <div class="row"><strong class="tiny">{cell.id}</strong><span class="pill" class:ok={cell.verdict === 'pass'} class:warn={cell.verdict === 'partial' || cell.verdict === 'not_available'} class:bad={cell.verdict === 'fail'}>{cell.verdict}</span></div>
          <p class="muted tiny">{cell.os} · {cell.gpuTier} · {cell.locale} · {cell.preset} · {cell.archetype} · {cell.suites?.join('/')}</p>
          <p class="tiny">{loc(cell.noteFa, cell.noteEn)}</p>
          <p class="muted tiny num">{cell.evidence}</p>
        </div>
      {/each}
    </section>
    <section class="box" data-matrix-manual>
      <strong class="tiny">{t('matrix.manual')}</strong>
      {#each report.manualChecklist ?? [] as m}
        <p class="muted tiny" data-matrix-manual-item={m.id}>{loc(m.itemFa, m.itemEn)} — {m.status}</p>
      {/each}
    </section>
    <section class="box" data-matrix-known>
      <strong class="tiny">{t('matrix.known')}</strong>
      {#each report.knownIssues ?? [] as k}
        <p class="muted tiny" data-matrix-known-item={k.id}>{loc(k.issueFa, k.issueEn)}</p>
      {/each}
    </section>
  {/if}
</div>
<style>
  .matrix-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .cell { border: 1px dashed var(--border); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border-radius: 99px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .pill.ok { color: #7ee2a8; border-color: #2e6b45; }
  .pill.warn { color: #ffd27a; border-color: #7a5a24; }
  .pill.bad { color: #ff9c9c; border-color: #7a3333; }
  p { margin: 0; }
</style>
