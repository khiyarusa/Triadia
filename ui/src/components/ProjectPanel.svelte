<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);

  let migrations = $state<any>(null);
  let integrity = $state<any>(null);
  let backups = $state<any[]>([]);
  let storage = $state<any>(null);
  let repairResult = $state<any>(null);
  let busy = $state('');
  let error = $state('');
  let bundleInput = $state<HTMLInputElement | null>(null);

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      const [m, integ, b, st] = await Promise.all([
        api.migrations(),
        api.projectIntegrity(pid),
        api.projectBackups(pid),
        api.storageReport()
      ]);
      migrations = m;
      integrity = integ;
      backups = b.backups ?? [];
      storage = st;
      error = '';
    } catch (e) {
      error = errText(e);
    }
  }

  onMount(() => void loadAll());

  $effect(() => {
    const h = editor.hash;
    const pid = editor.projectId;
    void h;
    if (!pid) return;
    void loadAll();
  });

  async function checkIntegrity() {
    if (!editor.projectId) return;
    busy = 'check';
    try {
      integrity = await api.projectIntegrity(editor.projectId);
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function repair() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'repair';
    try {
      const res = await api.repairProject(pid);
      repairResult = res.repair;
      if (res.repair?.report) integrity = res.repair.report;
      await refreshProject();
      await loadAll();
      toast(t('proj.repairDone', { count: localizedNumber(res.repair?.repaired?.length ?? 0) }), 'ok');
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function makeBackup() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'backup';
    try {
      const res = await api.createBackup(pid, 'manual');
      backups = res.backups ?? [];
      toast(t('proj.backupCreated', { name: res.name }), 'ok');
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function restore(name: string) {
    const pid = editor.projectId;
    if (!pid) return;
    busy = `restore:${name}`;
    try {
      const res = await api.restoreBackup(pid, name);
      backupHashes[name] = String(res.hash).slice(0, 12);
      await refreshProject();
      await loadAll();
      toast(t('proj.restored', { hash: backupHashes[name] }), 'ok');
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  let backupHashes = $state<Record<string, string>>({});

  async function refreshStorage() {
    try {
      storage = await api.storageReport();
    } catch (e) {
      error = errText(e);
    }
  }

  async function cleanup() {
    busy = 'clean';
    try {
      const res = await api.cleanupStorage();
      storage = res.report;
      const mb = localizedNumber((res.freedBytes ?? 0) / 1048576, 1);
      toast(t('proj.cleaned', { dirs: (res.removed ?? []).length, mb }), 'ok');
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  function chooseBundle() {
    bundleInput?.click();
  }

  function bytesToBase64(bytes: Uint8Array): string {
    let binary = '';
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
    }
    return btoa(binary);
  }

  async function onBundleFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (!f) return;
    busy = 'import';
    try {
      const buf = new Uint8Array(await f.arrayBuffer());
      const res = await api.importBundle(bytesToBase64(buf));
      await refreshProject();
      await loadAll();
      toast(t('proj.imported', { hash: String(res.hash ?? '').slice(0, 12), actions: (res.actions ?? []).length }), 'ok');
    } catch (err) {
      toast(t('proj.importFailed', { reason: errText(err) }), 'error');
    } finally {
      busy = '';
      input.value = '';
    }
  }

  function mb(bytes: number): string {
    return `${localizedNumber((bytes ?? 0) / 1048576, 2)} MB`;
  }
</script>

<div class="proj-panel" data-project-panel>
  <h3>{t('proj.title')}</h3>
  <p class="muted small">{t('proj.intro')}</p>
  {#if error}<p class="warn-line" data-project-error>{error}</p>{/if}

  {#if migrations}
    <section class="box" data-project-migrations>
      <strong>{t('proj.migrations')}</strong>
      <p class="small num">{t('proj.supported', { v: localizedNumber(migrations.supportedIrVersion ?? 1) })}</p>
      <p class="small">{t('proj.chain', { count: localizedNumber(migrations.chain?.length ?? 0) })}</p>
      {#each migrations.chain ?? [] as step}
        <p class="muted tiny num" dir="ltr">{step.from} → {step.to} · {i18n.locale === 'fa' ? step.noteFa : step.noteEn}</p>
      {/each}
      <p class="muted tiny">{t('proj.downgrade', { msg: i18n.locale === 'fa' ? migrations.downgradeMessageFa : migrations.downgradeMessageEn })}</p>
    </section>
  {/if}

  <section class="box" data-project-integrity>
    <div class="head-row">
      <strong>{t('proj.integrity')}</strong>
      <span class="row-actions">
        <button class="mini" data-project-check disabled={busy === 'check'} onclick={checkIntegrity}>{t('proj.check')}</button>
        <button class="mini primary" data-project-repair disabled={busy === 'repair'} onclick={repair}>{t('proj.repair')}</button>
      </span>
    </div>
    {#if integrity}
      <p class={integrity.ok ? 'ok-line' : 'warn-line'} data-project-integrity-ok={String(integrity.ok)}>
        {integrity.ok ? t('proj.ok') : t('proj.broken', { count: localizedNumber(integrity.issues?.length ?? 0) })}
        {' · '}IR v{integrity.irVersion === null || integrity.irVersion === undefined ? '—' : localizedNumber(integrity.irVersion)} · assets {localizedNumber(integrity.okAssets ?? 0)}/{localizedNumber(integrity.checkedAssets ?? 0)}
      </p>
      {#each integrity.issues ?? [] as issue}
        <p class="warn-line" data-project-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
      {/each}
    {/if}
    {#if repairResult}
      <p class="ok-line" data-project-repair-result>
        {t('proj.repaired', { ok: String(repairResult.report?.ok ?? false) })}
        {#each repairResult.repaired ?? [] as a}
          <span class="pill">{a.action}</span>
        {/each}
      </p>
    {/if}
  </section>

  <section class="box" data-project-backups>
    <div class="head-row">
      <strong>{t('proj.backups')}</strong>
      <button class="mini" data-project-backup disabled={busy === 'backup'} onclick={makeBackup}>{t('proj.backupCreate')}</button>
    </div>
    {#if backups.length === 0}
      <p class="muted small">{t('proj.noBackups')}</p>
    {:else}
      {#each backups.slice(0, 10) as b}
        <div class="backup-row" data-project-backup-row={b.name}>
          <span class="num tiny" dir="ltr">{b.name}</span>
          <span class="muted tiny num">{localizedNumber((b.bytes ?? 0) / 1024, 1)} KB</span>
          <button class="mini" data-project-restore={b.name} disabled={busy === `restore:${b.name}`} onclick={() => restore(b.name)}>
            {t('proj.restore')}
          </button>
        </div>
      {/each}
    {/if}
  </section>

  <section class="box" data-project-bundle>
    <strong>{t('proj.bundle')}</strong>
    <p class="muted small">{t('proj.bundleHint')}</p>
    <div class="row-actions">
      <a class="mini primary" href={api.bundleUrl(editor.projectId)} target="_blank" rel="noreferrer" data-project-download>{t('proj.download')}</a>
      <input bind:this={bundleInput} type="file" accept=".zip,application/zip" onchange={onBundleFile} data-project-bundle-input />
      <button class="mini" data-project-import disabled={busy === 'import'} onclick={chooseBundle}>{t('proj.import')}</button>
    </div>
  </section>

  {#if storage}
    <section class="box" data-project-storage>
      <strong>{t('proj.storage')}</strong>
      <div class="storage-grid num">
        <span>{t('proj.projectsBytes')}</span><strong data-storage-projects>{mb(storage.projectsBytes)}</strong>
        <span>{t('proj.cacheBytes')}</span><strong data-storage-cache>{mb(storage.cacheBytes)}</strong>
        <span>{t('proj.logsBytes')}</span><strong>{mb(storage.logsBytes)}</strong>
        <span>{t('proj.configBytes')}</span><strong>{mb(storage.configBytes)}</strong>
        <span>{t('proj.cleanable')}</span><strong data-storage-cleanable>{mb(storage.cleanableCacheBytes)}</strong>
      </div>
      <p class="muted tiny">{i18n.locale === 'fa' ? storage.separationNoteFa : storage.separationNoteEn}</p>
      <div class="row-actions">
        <button class="mini" data-storage-refresh onclick={refreshStorage}>{t('proj.check')}</button>
        <button class="mini" data-project-cleanup disabled={busy === 'clean'} onclick={cleanup}>{t('proj.cleanup')}</button>
      </div>
    </section>
  {/if}
</div>

<style>
  .proj-panel { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; font-size: 12px; padding: 10px 10px 24px; }
  h3 { margin: 2px 0; font-size: 13px; }
  .box { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; display: flex; flex-direction: column; gap: 5px; }
  .head-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .row-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .backup-row { display: flex; align-items: center; gap: 6px; justify-content: space-between; flex-wrap: wrap; border-top: 1px solid rgba(255,255,255,0.06); padding-top: 4px; }
  .storage-grid { display: grid; grid-template-columns: 1fr auto; gap: 2px 8px; font-size: 11px; }
  .ok-line { color: #4dd4c6; margin: 1px 0; font-size: 10.5px; }
  .warn-line { color: #ffb703; margin: 1px 0; font-size: 10.5px; line-height: 1.45; }
  .tiny { font-size: 9.5px; }
</style>
