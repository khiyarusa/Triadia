<script lang="ts">
  import { onMount } from 'svelte';
  import { editor } from '../lib/editor.svelte';
  import { api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  let data = $state<any>(null);
  let error = $state('');
  let view = $state<'credits' | 'licence' | 'notices'>('credits');
  async function load() {
    const pid = editor.projectId; if (!pid) return;
    try { data = await api.credits(pid); error = ''; } catch (e) { error = e instanceof Error ? e.message : String(e); }
  }
  onMount(() => { void load(); });
  let report = $derived(data?.report ?? null);
  let creator = $derived(data?.creatorCorner ?? null);
</script>

<div class="credits-panel" data-credits-panel>
  <div class="head">
    <div><h3>{t('credits.title')}</h3><p class="muted tiny">{t('credits.intro')}</p></div>
    <button class="mini" onclick={load}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-credits-error>{error}</p>{/if}
  {#if creator}
    <section class="box" data-credits-creator>
      <strong class="tiny">{t('credits.creator')}</strong>
      <p class="tiny">{loc(creator.bioFa, creator.bioEn)}</p>
      <p class="muted tiny">{loc(creator.linksNoteFa, creator.linksNoteEn)}</p>
    </section>
  {/if}
  {#if report}
    <section class="box" data-credits-summary data-credits-ok={String(report.ok)}>
      <div class="chips">
        <button class="mini" class:primary={view === 'credits'} onclick={() => (view = 'credits')}>{t('credits.tabCredits')}</button>
        <button class="mini" class:primary={view === 'licence'} onclick={() => (view = 'licence')}>{t('credits.tabLicence')}</button>
        <button class="mini" class:primary={view === 'notices'} onclick={() => (view = 'notices')}>{t('credits.tabNotices')}</button>
      </div>
      {#if !report.ok}
        <p class="warn-line" data-credits-missing>{t('credits.missing')}: {report.missingLicence.join(' · ')}</p>
      {/if}
      {#if report.obligationsFa?.length || report.obligationsEn?.length}
        <div class="oblig" data-credits-obligations>
          <strong class="tiny">{t('credits.obligations')}</strong>
          {#each (i18n.locale === 'fa' ? report.obligationsFa : report.obligationsEn) as obl}<p class="tiny">{obl}</p>{/each}
        </div>
      {/if}
    </section>
    {#if view === 'credits'}
      <section class="box" data-credits-assets>
        <strong class="tiny">{t('credits.assets')} · {localizedNumber(report.assets?.length ?? 0, 0)}</strong>
        {#each report.assets ?? [] as a}
          <div class="row-card" data-credits-asset={a.id}>
            <strong class="tiny">{a.id} · {a.kind}</strong>
            <p class="muted tiny">{t('credits.source')}: {a.source} · {t('credits.licence')}: {a.licence}</p>
            <p class="muted tiny num">{a.sha256}</p>
          </div>
        {/each}
      </section>
      <section class="box" data-credits-tools>
        <strong class="tiny">{t('credits.tools')}</strong>
        {#each report.tools ?? [] as tool}
          <div class="row-card" data-credits-tool={tool.name}>
            <strong class="tiny">{tool.name} {tool.version} · {tool.licence}</strong>
            <p class="muted tiny">{loc(tool.roleFa, tool.roleEn)}</p>
          </div>
        {/each}
      </section>
    {:else if view === 'licence'}
      <section class="box" data-credits-licence-report>
        <strong class="tiny">{t('credits.licenceReport')}</strong>
        <pre data-credits-text>{loc(data.textFa, data.textEn)}</pre>
      </section>
    {:else}
      <section class="box" data-credits-notices>
        <strong class="tiny">{t('credits.notices')}</strong>
        <pre data-credits-notices-text>{data.thirdPartyNotices}</pre>
      </section>
    {/if}
  {/if}
</div>

<style>
  .credits-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .row-card { border: 1px dashed var(--border); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .chips { display: flex; gap: 5px; flex-wrap: wrap; }
  .oblig { border: 1px solid #7a5a24; border-radius: 6px; padding: 6px; }
  pre { margin: 0; white-space: pre-wrap; word-break: break-word; font-size: 10.5px; line-height: 1.6; font-family: var(--font-mono); }
  p { margin: 0; }
</style>
