<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  let report = $state<any>(null);
  let message = $state('');
  let error = $state('');
  let crash = $state<any>(null);
  let busy = $state('');
  async function load() { try { report = await api.updater(); error = ''; } catch (e) { error = e instanceof Error ? e.message : String(e); } }
  async function saveSettings(patch: Record<string, unknown>) {
    busy = 'settings';
    try { const res = await api.updaterSettings({ settings: { ...report.settings, ...patch } }); report = res.report; message = loc('ذخیره شد.', 'Saved.'); }
    catch (e) { error = e instanceof Error ? e.message : String(e); } finally { busy = ''; }
  }
  async function installDemo() {
    busy = 'install'; error = ''; message = '';
    try {
      const demo = await api.updaterDemoPackage();
      const res = await api.updaterInstall({ package: demo.package, artifactBase64: demo.artifactBase64, manualConfirmed: true, clientId: 'device-a' });
      report = res.report; message = loc(res.result.messageFa, res.result.messageEn);
    } catch (e) { error = e instanceof Error ? e.message : JSON.stringify(e); } finally { busy = ''; }
  }
  async function rollback() {
    busy = 'rollback'; error = ''; message = '';
    try { const res = await api.updaterRollback(); report = res.report; message = loc(res.result.messageFa, res.result.messageEn); }
    catch (e) { error = e instanceof Error ? e.message : JSON.stringify(e); } finally { busy = ''; }
  }
  async function previewCrash() {
    try {
      const res = await api.updaterCrashPreview({ errorText: 'sample crash with key sk-demo123456789 and /home/amin/project', actions: ['open project /home/amin/project'], projectPaths: ['/home/amin/project'] });
      crash = res.report;
    } catch (e) { error = e instanceof Error ? e.message : String(e); }
  }
  onMount(() => { void load(); });
</script>

<div class="update-panel" data-update-panel>
  <div class="head">
    <div><h3>{t('update.title')}</h3><p class="muted tiny">{t('update.intro')}</p></div>
    <button class="mini" onclick={load} disabled={busy !== ''}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-update-error>{error}</p>{/if}
  {#if message}<p class="ok-line" data-update-message>{message}</p>{/if}
  {#if report}
    <section class="box" data-update-state data-update-version={report.currentVersion}>
      <div class="row"><strong class="tiny">{t('update.version')}</strong><span class="pill">{report.currentVersion} · {report.state?.installedVersion} · signed:{String(report.state?.signed)}</span></div>
      <p class="muted tiny">{t('update.previous')}: {report.state?.previous?.version ?? '—'} · {t('update.backup')}: {String(report.state?.projectBackupBeforeUpdate)}</p>
      <div class="chips">
        <button class="mini" data-update-install disabled={busy !== ''} onclick={installDemo}>{t('update.installDemo')}</button>
        <button class="mini" data-update-rollback disabled={busy !== '' || !report.state?.previous} onclick={rollback}>{t('update.rollback')}</button>
      </div>
      <p class="muted tiny">{report.updatePolicy?.unsignedHonestLabel}</p>
    </section>
    <section class="box" data-update-settings>
      <strong class="tiny">{t('update.settings')}</strong>
      <label>{t('update.channel')}
        <select data-update-channel value={report.settings?.channel ?? 'stable'} onchange={(e) => saveSettings({ channel: e.currentTarget.value })}>
          <option value="stable">{t('update.stable')}</option><option value="beta">{t('update.beta')}</option>
        </select>
      </label>
      <div class="chips">
        <label class="check"><input type="checkbox" data-update-auto-check checked={Boolean(report.settings?.autoCheck)} onchange={(e) => saveSettings({ autoCheck: e.currentTarget.checked })} /><span>{t('update.autoCheck')}</span></label>
        <label class="check"><input type="checkbox" data-update-beta checked={Boolean(report.settings?.allowBeta)} onchange={(e) => saveSettings({ allowBeta: e.currentTarget.checked })} /><span>{t('update.allowBeta')}</span></label>
        <label class="check"><input type="checkbox" data-update-crash checked={Boolean(report.settings?.crashReportsOptIn)} onchange={(e) => saveSettings({ crashReportsOptIn: e.currentTarget.checked })} /><span>{t('update.crashOptIn')}</span></label>
      </div>
      <p class="muted tiny">{report.settings?.autoCheck ? loc('بررسی به‌روزرسانی روشنه (اختیاری).', 'Update checks are on (opt-in).') : loc('بررسی خودکار خاموشه؛ هیچ درخواست شبکه‌ای انجام نمی‌شه.', 'Automatic checks are off; no network request is made.')}</p>
      <p class="muted tiny">{loc(report.messages?.offlineFa, report.messages?.offlineEn)}</p>
    </section>
    <section class="box" data-update-changelog>
      <strong class="tiny">{t('update.changelog')}</strong>
      {#each (i18n.locale === 'fa' ? report.changelogSampleFa : report.changelogSampleEn) ?? [] as line}<p class="tiny">• {line}</p>{/each}
    </section>
    <section class="box" data-update-crash>
      <div class="row"><strong class="tiny">{t('update.crash')}</strong><button class="mini" data-update-crash-preview onclick={previewCrash}>{t('update.previewCrash')}</button></div>
      {#if crash}
        <pre class="tiny" data-update-crash-json>{JSON.stringify(crash, null, 2)}</pre>
      {:else}<p class="muted tiny">{t('update.crashHint')}</p>{/if}
    </section>
    <section class="box" data-update-feedback>
      <strong class="tiny">{t('update.feedback')}</strong>
      <p class="muted tiny">{loc(report.feedback?.noteFa, report.feedback?.noteEn)}</p>
    </section>
    <section class="box" data-update-failures>
      <strong class="tiny">{t('update.failures')}</strong>
      {#each report.failureCatalogue ?? [] as f}
        <p class="muted tiny" data-update-failure={f.code}><strong>{f.code}</strong> — {loc(f.fa, f.en)}</p>
      {/each}
    </section>
  {/if}
</div>
<style>
  .update-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .chip, .chips { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); }
  label.check { flex-direction: row; align-items: center; gap: 5px; color: var(--text); }
  select { font-size: 11px; width: 100%; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border: 1px solid var(--border); border-radius: 99px; padding: 1px 7px; font-size: 10px; }
  pre { margin: 0; white-space: pre-wrap; word-break: break-word; font-size: 10px; font-family: var(--font-mono); }
  p { margin: 0; }
</style>
