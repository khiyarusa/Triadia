<script lang="ts">
  import { onMount } from 'svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { api } from '../lib/api';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  let report = $state<any>(null);
  let error = $state('');
  async function load() {
    try { report = await api.security(); error = ''; } catch (e) { error = e instanceof Error ? e.message : String(e); }
  }
  onMount(() => { void load(); });
</script>

<div class="security-panel" data-security-panel>
  <div class="head">
    <div><h3>{t('security.title')}</h3><p class="muted tiny">{t('security.intro')}</p></div>
    <button class="mini" onclick={load}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-security-error>{error}</p>{/if}
  {#if report}
    <section class="box" data-security-privacy>
      <strong class="tiny">{t('security.privacy')}</strong>
      <p class="muted tiny">{t('security.telemetry')}: {report.privacy?.telemetry ? 'on' : 'off'} · {t('security.accounts')}: {report.privacy?.accounts ? 'on' : 'off'} · {t('security.network')}: {report.privacy?.networkByDefault ? 'on' : 'off'}</p>
      <p class="muted tiny">{loc(report.secretsAudit?.allowedSecretVarsNoteFa, report.secretsAudit?.allowedSecretVarsNoteEn)}</p>
    </section>
    <section class="box" data-security-surface>
      <strong class="tiny">{t('security.surface')}</strong>
      {#each report.attackSurface ?? [] as row}
        <div class="row-card" data-security-row={row.id} data-security-status={row.status}>
          <div class="row"><strong class="tiny">{loc(row.areaFa, row.areaEn)}</strong><span class="pill" class:ok={row.status === 'hardened' || row.status === 'none-by-default'} class:warn={row.status.startsWith('design')}>{row.status}</span></div>
          <p class="muted tiny">{loc(row.mitigationFa, row.mitigationEn)}</p>
        </div>
      {/each}
    </section>
    <section class="box" data-security-messages>
      <strong class="tiny">{t('security.messages')}</strong>
      {#each report.messages ?? [] as msg}
        <div class="row-card" data-security-msg={msg.id}>
          <strong class="tiny">{loc(msg.titleFa, msg.titleEn)}</strong>
          <p class="muted tiny">{loc(msg.bodyFa, msg.bodyEn)}</p>
        </div>
      {/each}
    </section>
    <section class="box" data-security-fuzz>
      <strong class="tiny">{t('security.fuzz')}</strong>
      <p class="muted tiny">{t('security.corpus')}: {localizedNumber(report.fuzzCorpus?.length ?? 0, 0)} · {t('security.update')}: signed:{String(report.updateDesign?.signedRequired)}, {report.updateDesign?.honestNoteEn?.slice(0, 0)}</p>
      <p class="muted tiny">{loc(report.updateDesign?.honestNoteFa, report.updateDesign?.honestNoteEn)}</p>
    </section>
    {#if report.licenseCheck}
      <section class="box" data-security-licence>
        <strong class="tiny">{t('security.licence')}</strong>
        <p class="muted tiny">{t('security.crates')}: {localizedNumber(report.licenseCheck.crates, 0)} · {t('security.npm')}: {localizedNumber(report.licenseCheck.npm, 0)} · pins {String(report.licenseCheck.pinsVerified)}</p>
        <p class="muted tiny">{report.licenseCheck.vulnerabilityDb}</p>
      </section>
    {/if}
  {/if}
</div>

<style>
  .security-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .row-card { border: 1px dashed var(--border); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border-radius: 999px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .pill.ok { color: #7ee2a8; border-color: #2e6b45; }
  .pill.warn { color: #ffd27a; border-color: #7a5a24; }
  p { margin: 0; }
</style>
