<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { api, ApiError } from '../lib/api';
  import type { ExportSnapshot } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { PreviewResponse } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);

  interface PresetForm {
    name: string;
    packageId: string;
    version: string;
    graphicsDefault: string;
    orientation: string;
    embedPck: boolean;
    iconAssetId: string | null;
    licenceReport: boolean;
  }

  let buildName = $state('Build');
  let version = $state('0.1.0');
  let packageId = $state('com.example.mygame');
  let win = $state<PresetForm>({
    name: 'Build',
    packageId: 'com.example.mygame',
    version: '0.1.0',
    graphicsDefault: 'balanced',
    orientation: 'landscape',
    embedPck: true,
    iconAssetId: null,
    licenceReport: true
  });
  let android = $state<PresetForm>({
    name: 'Build',
    packageId: 'com.example.mygame',
    version: '0.1.0',
    graphicsDefault: 'weak',
    orientation: 'landscape',
    embedPck: true,
    iconAssetId: null,
    licenceReport: true
  });
  let saving = $state(false);
  let preview = $state<PreviewResponse | null>(null);
  let job = $state<ExportSnapshot | null>(null);
  let lastWindows = $state<Record<string, unknown> | null>(null);
  let lastAndroid = $state<Record<string, unknown> | null>(null);
  let pending = $state<{ target: 'windows' | 'android' | 'linux'; format: 'apk' | 'aab'; messageFa: string; messageEn: string } | null>(null);
  let wizard = $state<any>(null);
  let wizardError = $state('');
  let wizardLoading = $state(false);
  let showCatalogue = $state(false);
  let pcPackage = $state<'folder' | 'zip'>('zip');
  let busyStart = $state(false);
  let timer: ReturnType<typeof setInterval> | null = null;

  $effect(() => {
    const p = editor.project;
    const exp = (p?.settings as { export?: { windows?: PresetForm; android?: PresetForm } } | undefined)?.export;
    if (!exp?.windows || !exp?.android) return;
    win = { ...exp.windows };
    android = { ...exp.android };
    buildName = exp.windows.name || exp.android.name || 'Build';
    version = exp.windows.version || exp.android.version || '0.1.0';
    packageId = exp.android.packageId || 'com.example.mygame';
  });

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }

  function exportPayload() {
    const winOut = { ...win, name: buildName, version, iconAssetId: win.iconAssetId ?? null };
    const androidOut = {
      ...android,
      name: buildName,
      version,
      packageId,
      licenceReport: win.licenceReport,
      iconAssetId: android.iconAssetId ?? null
    };
    return { windows: winOut, android: androidOut };
  }

  async function previewSave() {
    if (!editor.projectId || saving) return;
    saving = true;
    try {
      const p = await api.previewCommands(editor.projectId, [
        { type: 'setExportSettings', export: exportPayload() }
      ]);
      preview = p.preview;
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      saving = false;
    }
  }

  async function applySave() {
    if (!preview || saving) return;
    saving = true;
    const ok = await runCommands([{ type: 'setExportSettings', export: exportPayload() }]);
    saving = false;
    if (ok) {
      preview = null;
      toast(t('export.presetSaved'), 'ok');
    }
  }

  function stopPoll() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  async function pollOnce() {
    if (!editor.projectId) return;
    try {
      const res = await api.exportStatus(editor.projectId);
      job = res.job;
      lastWindows = (res.last?.windows as Record<string, unknown> | null) ?? null;
      lastAndroid = (res.last?.android as Record<string, unknown> | null) ?? null;
      if (!job || job.status !== 'running') stopPoll();
    } catch {
      /* keep last snapshot */
    }
  }

  function startPoll() {
    if (timer) return;
    timer = setInterval(() => void pollOnce(), 700);
  }

  async function startExport(target: 'windows' | 'android' | 'linux', confirmed = false, format: 'apk' | 'aab' = 'apk') {
    if (!editor.projectId || busyStart) return;
    busyStart = true;
    try {
      const sendFormat = target === 'android' ? format : pcPackage;
      const res = await api.exportStart(editor.projectId, target as 'windows' | 'android', { kind: 'user' }, confirmed, sendFormat as 'apk' | 'aab');
      job = res.job;
      pending = null;
      startPoll();
    } catch (e) {
      if (e instanceof ApiError && e.busError?.code === 'CONFIRMATION_REQUIRED') {
        pending = {
          target,
          format,
          messageFa: e.busError.messageFa,
          messageEn: e.busError.messageEn
        };
      } else {
        toast(errText(e), 'error');
      }
    } finally {
      busyStart = false;
    }
  }

  async function loadWizard() {
    if (!editor.projectId || wizardLoading) return;
    wizardLoading = true;
    wizardError = '';
    try {
      const res = await api.androidWizard(editor.projectId);
      wizard = res.wizard;
    } catch (e) {
      wizardError = errText(e);
    } finally {
      wizardLoading = false;
    }
  }

  function wizFaLoc(): boolean {
    return i18n.locale === 'fa';
  }

  async function cancelExport() {
    if (!editor.projectId) return;
    try {
      const res = await api.exportCancel(editor.projectId);
      if (res.job) job = res.job;
      void pollOnce();
    } catch (e) {
      toast(errText(e), 'error');
    }
  }

  function sizeText(bytes: number): string {
    if (bytes >= 1048576) return `${localizedNumber(bytes / 1048576, 1)} MB`;
    return `${localizedNumber(bytes / 1024, 0)} KB`;
  }

  onMount(() => {
    void pollOnce();
    void loadWizard();
    return () => stopPoll();
  });

  $effect(() => {
    const h = editor.hash;
    const pid = editor.projectId;
    void h;
    if (!pid) return;
    void loadWizard();
  });
</script>

<div class="panel-body export-panel">
  <p class="muted tiny">{t('export.settingsHint')}</p>

  <section class="play-section">
    <h4>{t('export.title')}</h4>
    <label class="field-row">
      <span>{t('export.name')}</span>
      <input bind:value={buildName} dir="ltr" data-export-name />
    </label>
    <label class="field-row">
      <span>{t('export.version')}</span>
      <input bind:value={version} dir="ltr" data-export-version />
    </label>
    <label class="field-row">
      <span>{t('export.packageId')}</span>
      <input bind:value={packageId} dir="ltr" data-export-package />
    </label>
    <div class="preset-grid">
      <span class="preset-col">Windows</span>
      <span class="preset-col">Android</span>
      <label class="field-row">
        <span>{t('export.graphicsDefault')}</span>
        <select bind:value={win.graphicsDefault}>
          <option value="weak">weak</option>
          <option value="balanced">balanced</option>
          <option value="ultra">ultra</option>
        </select>
      </label>
      <label class="field-row">
        <span>{t('export.graphicsDefault')}</span>
        <select bind:value={android.graphicsDefault}>
          <option value="weak">weak</option>
          <option value="balanced">balanced</option>
          <option value="ultra">ultra</option>
        </select>
      </label>
    </div>
    <label class="field-row">
      <span>{t('export.orientation')}</span>
      <select bind:value={android.orientation}>
        <option value="landscape">{t('export.orientationLandscape')}</option>
        <option value="portrait">{t('export.orientationPortrait')}</option>
        <option value="sensor">{t('export.orientationSensor')}</option>
      </select>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={win.embedPck} />
      <span>{t('export.embedPck')}</span>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={win.licenceReport} />
      <span>{t('export.licenceReport')}</span>
    </label>
    <button class="mini primary" data-export-save disabled={saving} onclick={previewSave}>
      {t('export.savePreset')}
    </button>
    {#if preview}
      <div class="preview-box" data-export-diff>
        <strong>{t('diff.title')}</strong>
        <p class="small">{i18n.locale === 'fa' ? preview.diff.summaryFa : preview.diff.summaryEn}</p>
        {#each (i18n.locale === 'fa' ? preview.diff.humanFa : preview.diff.humanEn).slice(0, 6) as line}
          <p class="muted tiny">• {line}</p>
        {/each}
        <div class="row-actions">
          <button class="mini ghost" onclick={() => (preview = null)}>{t('common.cancel')}</button>
          <button class="mini primary" data-export-apply onclick={applySave}>{t('diff.apply')}</button>
        </div>
      </div>
    {/if}
  </section>

  <section class="play-section" data-android-wizard>
    <div class="row-actions">
      <h4>{t('export.wizardTitle')}</h4>
      <button class="mini" data-wizard-check disabled={wizardLoading} onclick={loadWizard}>{t('export.wizardCheck')}</button>
    </div>
    {#if wizardError}<p class="warn-line">{wizardError}</p>{/if}
    {#if wizard}
      <div class="wizard-overall" class:ok={wizard.readyForApk} data-wizard-ready={String(wizard.readyForApk)}>
        <strong>{wizard.readyForApk ? t('export.wizardReady') : t('export.wizardNotReady')}</strong>
        {#if !wizard.readyForApk}<span class="muted tiny">{t('export.wizardNotReadyHint')}</span>{/if}
      </div>
      <div class="wiz-checks">
        {#each wizard.checks as check}
          <div class="wiz-check" class:ok={check.ok} data-wizard-check-item={check.id}>
            <span class="dot" class:ok={check.ok}></span>
            <div>
              <strong>{i18n.locale === 'fa' ? check.messageFa : check.messageEn}</strong>
              <div class="muted tiny num" dir="ltr">{check.expected}{check.detected ? ' · ' + check.detected : ''}</div>
              {#if !check.ok}
                <p class="warn-line">{i18n.locale === 'fa' ? check.fixFa : check.fixEn}</p>
              {/if}
            </div>
          </div>
        {/each}
      </div>
      <div class="wiz-grid">
        <div>
          <strong>{t('export.wizardIdentity')}</strong>
          <p class="small" class:bad={!wizard.identity.packageOk}>
            <span dir="ltr">{wizard.identity.packageId}</span> — {wizard.identity.packageOk ? t('export.wizardPackageOk') : (i18n.locale === 'fa' ? wizard.identity.packageMessageFa : wizard.identity.packageMessageEn)}
          </p>
          {#if !wizard.identity.packageOk}
            <p class="muted tiny">{t('export.wizardSuggested')}: <span dir="ltr">{wizard.identity.suggestedPackageId}</span></p>
          {/if}
          <p class="small">
            {wizard.identity.versionName} · versionCode {wizard.identity.versionCode} · {wizard.identity.versionOk ? t('export.wizardPackageOk') : (i18n.locale === 'fa' ? wizard.identity.versionMessageFa : wizard.identity.versionMessageEn)}
          </p>
        </div>
        <div>
          <strong>{t('export.wizardRenderer')}</strong>
          <p class="small">{wizard.identity.renderer.rendererLabel} · {wizard.identity.renderer.preset}</p>
          <p class="muted tiny">{i18n.locale === 'fa' ? wizard.identity.renderer.reasonFa : wizard.identity.renderer.reasonEn}</p>
        </div>
        <div>
          <strong>{t('export.wizardPermissions')}</strong>
          {#if wizard.permissions.length === 0}
            <p class="small">{t('export.wizardNoPermissions')}</p>
          {:else}
            {#each wizard.permissions as perm}
              <p class="small"><span class="pill">{perm.id}</span> {i18n.locale === 'fa' ? perm.reasonFa : perm.reasonEn}</p>
            {/each}
          {/if}
          <p class="muted tiny">{t('export.wizardPermissionsNote')}</p>
        </div>
        <div>
          <strong>{t('export.wizardKeystore')}</strong>
          <span class="pill" data-wizard-keystore-mode>{wizard.keystore.mode}</span>
          <p class="warn-line">{i18n.locale === 'fa' ? wizard.keystore.backupWarningFa : wizard.keystore.backupWarningEn}</p>
          <ol class="wiz-steps">
            {#each (i18n.locale === 'fa' ? wizard.keystore.stepsFa : wizard.keystore.stepsEn) as step}
              <li>{step}</li>
            {/each}
          </ol>
        </div>
      </div>
      {#if wizard.budget}
        <p class="small" data-wizard-budget={wizard.budget.overall}>
          {t('export.wizardBudget')}: <span class="pill" class:bad={wizard.budget.overall === 'red'} class:warn={wizard.budget.overall === 'amber'}>{wizard.budget.overall}</span>
          {#if wizard.budget.red > 0}<span class="warn-line">{t('export.wizardBudgetWarn')}</span>{/if}
        </p>
      {/if}
      <button class="mini" data-wizard-catalogue onclick={() => (showCatalogue = !showCatalogue)}>{t('export.wizardCatalogue')}</button>
      {#if showCatalogue}
        <ul class="wiz-catalogue">
          {#each wizard.failureCatalogue as failure}
            <li><strong>{i18n.locale === 'fa' ? failure.titleFa : failure.titleEn}</strong> — {i18n.locale === 'fa' ? failure.fixFa : failure.fixEn}</li>
          {/each}
        </ul>
      {/if}
    {/if}
  </section>

  <section class="play-section">
    <h4>{t('export.oneClick')}</h4>
    <div class="export-actions">
      <button class="primary mini" data-export-windows disabled={busyStart || job?.status === 'running'} onclick={() => startExport('windows')}>
        ⬇ {t('export.windows')}
      </button>
      <p class="muted tiny">{t('export.windowsHint')}</p>
      <button class="primary mini" data-export-android disabled={busyStart || job?.status === 'running'} onclick={() => startExport('android')}>
        ⬇ {t('export.android')}
      </button>
      <p class="muted tiny">{t('export.androidHint')}</p>
      <button class="mini" data-export-aab disabled={busyStart || job?.status === 'running'} onclick={() => startExport('android', false, 'aab')}>
        ⬇ {t('export.aab')}
      </button>
      <p class="muted tiny">{t('export.aabHint')}</p>
      <button class="primary mini" data-export-linux disabled={busyStart || job?.status === 'running'} onclick={() => startExport('linux')}>
        ⬇ {t('export.linux')}
      </button>
      <p class="muted tiny">{t('export.linuxHint')}</p>
      <label class="field-row">
        <span>{t('export.pcPackage')}</span>
        <select bind:value={pcPackage} data-export-package-format>
          <option value="zip">{t('export.pkgZip')}</option>
          <option value="folder">{t('export.pkgFolder')}</option>
        </select>
      </label>
    </div>
    <p class="muted tiny">{t('export.templatesNote')}</p>
    {#if pending}
      <div class="confirm-box" data-export-confirm>
        <p class="small">{i18n.locale === 'fa' ? pending.messageFa : pending.messageEn}</p>
        <div class="row-actions">
          <button class="mini ghost" onclick={() => (pending = null)}>{t('common.cancel')}</button>
          <button class="mini primary" data-export-confirm-yes onclick={() => startExport(pending!.target, true, pending!.format)}>
            {t('common.confirm')}
          </button>
        </div>
      </div>
    {/if}
  </section>

  <section class="play-section">
    <h4>{t('export.logs')}</h4>
    {#if job}
      <div class="job-status export-status" data-export-status class:done={job.status === 'done'} class:failed={job.status === 'error' || job.status === 'cancelled'}>
        <strong>
          {job.target === 'android' ? t('export.android') : t('export.windows')} — {job.status === 'running'
            ? t('export.running')
            : job.status === 'done'
              ? t('export.done')
              : job.status === 'cancelled'
                ? t('export.cancelled')
                : t('export.failed')}
        </strong>
        {#if job.status === 'running'}
          <button class="mini" data-export-cancel onclick={cancelExport}>{t('export.cancel')}</button>
        {/if}
      </div>
      {#if job.status === 'running'}
        <p class="muted tiny">{t('export.running')}</p>
      {/if}
      {#if job.error}
        <div class="error-box" data-export-error>
          <strong>{i18n.locale === 'fa' ? job.error.messageFa : job.error.messageEn}</strong>
          <p class="small">{t('export.errorHint')}: {i18n.locale === 'fa' ? job.error.suggestionFa : job.error.suggestionEn}</p>
          <span class="muted tiny num" dir="ltr">{job.error.code}</span>
        </div>
      {/if}
      <div class="log-console" data-export-logs>
        {#if job.lines.length === 0}
          <p class="muted small">{t('export.noLogs')}</p>
        {:else}
          {#each job.lines as line}
            <div class="log-line" class:error={line.level === 'error'}>
              {#if line.raw}
                <span class="log-raw num" dir="ltr">{line.raw}</span>
              {:else}
                <span>{i18n.locale === 'fa' ? line.messageFa : line.messageEn}</span>
              {/if}
            </div>
          {/each}
        {/if}
      </div>
    {:else}
      <p class="muted small">{t('export.noLogs')}</p>
    {/if}
  </section>

  {#if job?.result}
    {@const r = job.result}
    <section class="play-section" data-export-result>
      <h4>{t('export.done')}</h4>
      <p class="muted tiny">{t('export.artifact')}: <span class="num" dir="ltr">{r.artifactPath}</span></p>
      <p class="muted tiny">{t('export.outputFolder')}: <span class="num" dir="ltr">{r.outputDir}</span></p>
      <p class="small">{t('export.versionLabel')}: <span class="num">{r.version}</span> · {t('export.packageLabel')}: <span class="num" dir="ltr">{r.packageId}</span></p>
      {#if r.artifactSha256}
        <p class="muted tiny">SHA-256: <span class="num" dir="ltr">{r.artifactSha256}</span></p>
      {/if}
      <p class="small" data-export-verification>{i18n.locale === 'fa' ? r.verificationFa : r.verificationEn}</p>
      {#if r.shareEn || r.shareFa}
        <div class="note-box" data-export-share>
          <strong>{t('export.shareTitle')}</strong>
          <p class="muted tiny">{t('export.shareHint')}</p>
          <pre class="share-text" dir={i18n.locale === 'fa' ? 'rtl' : 'ltr'}>{i18n.locale === 'fa' ? r.shareFa : r.shareEn}</pre>
        </div>
      {/if}
      {#if r.unsignedNoteEn}
        <div class="note-box">
          <strong>{t('export.unsigned')}</strong>
          <p class="small">{i18n.locale === 'fa' ? r.unsignedNoteFa : r.unsignedNoteEn}</p>
        </div>
      {/if}
      {#if r.testSignedNoteEn}
        <div class="note-box">
          <strong>{t('export.testSigned')}</strong>
          <p class="small">{i18n.locale === 'fa' ? r.testSignedNoteFa : r.testSignedNoteEn}</p>
        </div>
      {/if}
      <div class="note-box">
        <strong>{t('export.tested')}</strong>
        <p class="small">{i18n.locale === 'fa' ? r.testedNoteFa : r.testedNoteEn}</p>
      </div>
      <p class="muted tiny">{t('export.licencePath')}: <span class="num" dir="ltr">{r.licenceReportPath}</span></p>
      <h4>{t('export.sizeReport')}</h4>
      <div class="muted tiny">
        {t('export.total')}: <span class="num">{sizeText(r.sizeReport.totalBytes)}</span>
        {#each r.sizeReport.entries as e}
          <div class="size-row">
            <span>{e.category}</span>
            <span class="num">{sizeText(e.bytes)} ({localizedNumber(e.percent, 1)}%)</span>
            <span class="muted tiny">{t('export.hint')}: {i18n.locale === 'fa' ? e.hintFa : e.hintEn}</span>
          </div>
        {/each}
      </div>
    </section>
  {/if}

  {#if lastWindows || lastAndroid}
    <section class="play-section">
      <h4>{t('export.oneClick')} — {t('export.artifact')}</h4>
      {#if lastWindows}
        <p class="muted tiny">Windows: <span class="num" dir="ltr">{String(lastWindows.artefact && (lastWindows.artefact as { path?: string }).path ? (lastWindows.artefact as { path: string }).path : lastWindows.outputDir ?? '')}</span></p>
      {/if}
      {#if lastAndroid}
        <p class="muted tiny">Android: <span class="num" dir="ltr">{String(lastAndroid.artefact && (lastAndroid.artefact as { path?: string }).path ? (lastAndroid.artefact as { path: string }).path : lastAndroid.outputDir ?? '')}</span></p>
      {/if}
    </section>
  {/if}
</div>


<style>
  .export-panel {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .preset-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 8px;
    margin-bottom: 5px;
  }

  .preset-col {
    font-size: 10px;
    color: var(--muted);
    text-transform: uppercase;
  }

  .field-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 5px;
    margin: 4px 0;
    font-size: 11px;
  }

  .preset-grid .field-row {
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
  }

  .field-row input,
  .field-row select {
    min-width: 0;
    max-width: 130px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--bg-soft);
    padding: 3px 6px;
    font-size: 11px;
  }

  .preset-grid .field-row input,
  .preset-grid .field-row select {
    max-width: none;
  }

  .check-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    margin: 4px 0;
  }

  .preview-box,
  .confirm-box,
  .note-box,
  .error-box {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 7px;
    background: var(--bg-elev);
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 6px;
  }

  .error-box {
    border-color: var(--danger);
  }

  .confirm-box {
    border-color: var(--accent);
  }

  .row-actions {
    display: flex;
    gap: 5px;
    justify-content: flex-end;
  }

  .export-actions {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .export-actions button {
    align-self: stretch;
  }

  .job-status {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    font-size: 11px;
    border: 1px solid var(--line);
    border-radius: 7px;
    padding: 5px 7px;
    background: var(--bg-elev);
  }

  .job-status.done {
    border-color: color-mix(in srgb, var(--ok) 55%, var(--line));
  }

  .job-status.failed {
    border-color: var(--danger);
  }

  .log-console {
    max-height: 180px;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg-soft);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin-top: 4px;
  }

  .log-line {
    font-size: 10px;
    border-inline-start: 2px solid transparent;
    padding-inline-start: 5px;
  }

  .log-line.error {
    border-color: var(--danger);
  }

  .log-raw {
    word-break: break-all;
    color: var(--muted);
  }

  .size-row {
    display: flex;
    flex-direction: column;
    gap: 1px;
    border-top: 1px solid var(--line);
    padding: 4px 0;
  }

  .tiny {
    font-size: 9.5px;
    margin: 2px 0;
  }
  .wizard-overall { display: flex; flex-direction: column; gap: 3px; padding: 7px 8px; border-radius: 8px; border: 1px solid rgba(255,183,3,0.5); background: rgba(255,183,3,0.08); margin-bottom: 6px; }
  .wizard-overall.ok { border-color: rgba(77,212,198,0.5); background: rgba(77,212,198,0.08); }
  .wiz-checks { display: flex; flex-direction: column; gap: 5px; margin-bottom: 6px; }
  .wiz-check { display: flex; gap: 6px; align-items: flex-start; }
  .wiz-check .dot { width: 9px; height: 9px; border-radius: 50%; background: #ffb703; margin-top: 4px; }
  .wiz-check .dot.ok { background: #4dd4c6; }
  .wiz-grid { display: grid; grid-template-columns: 1fr; gap: 7px; }
  .wiz-grid > div { border: 1px solid rgba(255,255,255,0.1); border-radius: 7px; padding: 6px 7px; }
  .wiz-steps { margin: 4px 0 0; padding-inline-start: 16px; font-size: 10.5px; line-height: 1.5; }
  .wiz-catalogue { margin: 5px 0 0; padding-inline-start: 16px; font-size: 10.5px; line-height: 1.5; }
  .bad { color: #ff9c9c; }
  .share-text { white-space: pre-wrap; font-size: 10px; max-height: 190px; overflow: auto; background: rgba(0,0,0,0.25); padding: 6px; border-radius: 6px; }
</style>
