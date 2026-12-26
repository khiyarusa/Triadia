<script lang="ts">
  import { onMount } from 'svelte';
  import {
    editor,
    refreshProject,
    runCommands,
    toast
  } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import type { AssetDetails, ProvenanceRecord, RegistryAsset } from '../lib/api';
  import type { Project } from '../lib/types';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const assets = $derived(project?.assets ?? []);

  let tab = $state<'installed' | 'registry' | 'import'>('installed');
  let details = $state<AssetDetails | null>(null);
  let detailError = $state('');

  let regQuery = $state('');
  let regSource = $state('all');
  let regKind = $state('all');
  let regItems = $state<RegistryAsset[]>([]);
  let regLoading = $state(false);
  let regError = $state('');
  let regVerifiedAt = $state('');

  let confirmInstall = $state<RegistryAsset | null>(null);
  let installMaxTexture = $state(0);
  let installing = $state(false);
  let confirmRemove = $state<Project['assets'][number] | null>(null);

  let fileInputEl = $state<HTMLInputElement | null>(null);
  let chosenFile = $state<File | null>(null);
  let rightsAck = $state(false);
  let licenceChoice = $state<'user' | 'cc0'>('user');
  let importMaxTexture = $state(0);
  let importNormalize = $state(false);
  let importing = $state(false);
  let importError = $state('');
  let importWarnings = $state<string[]>([]);

  const recordMap = $derived.by(() => {
    const m = new Map<string, ProvenanceRecord>();
    for (const r of details?.records ?? []) m.set(r.assetId, r);
    return m;
  });

  $effect(() => {
    const pid = editor.projectId;
    const projectKey = editor.hash;
    void projectKey;
    if (!pid) return;
    let cancelled = false;
    detailError = '';
    api
      .assetDetails(pid)
      .then((d) => {
        if (!cancelled) details = d;
      })
      .catch((e) => {
        if (!cancelled) detailError = e instanceof Error ? e.message : 'load failed';
      });
    return () => {
      cancelled = true;
    };
  });

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }

  function formatBytes(bytes: number): string {
    if (bytes >= 1024 * 1024) {
      return t('assets.unitMb', { mb: localizedNumber(bytes / (1024 * 1024), 1) });
    }
    return t('assets.unitKb', { kb: localizedNumber(bytes / 1024, 0) });
  }

  function isCc0(licence: string): boolean {
    return licence.toLowerCase().includes('cc0');
  }

  function issuesFor(assetId: string) {
    return (details?.issues ?? []).filter((i) => i.assetId === assetId);
  }

  async function runSearch(): Promise<void> {
    regLoading = true;
    regError = '';
    try {
      const res = await api.registrySearch(regQuery, regSource, regKind);
      regItems = res.items;
      regVerifiedAt = res.verifiedAt;
    } catch (e) {
      regError = errText(e);
    } finally {
      regLoading = false;
    }
  }

  onMount(() => {
    void runSearch();
  });

  function openInstall(item: RegistryAsset) {
    confirmInstall = item;
    installMaxTexture = 0;
  }

  async function doInstall() {
    const item = confirmInstall;
    if (!item || installing) return;
    installing = true;
    try {
      const opts = installMaxTexture > 0 ? { maxTextureSize: installMaxTexture } : undefined;
      await api.installAsset(editor.projectId, {
        assetId: item.id,
        confirmed: true,
        options: opts,
        actor: { kind: 'user' }
      });
      await refreshProject();
      toast(t('assets.installedToast', { name: item.name }), 'ok');
      confirmInstall = null;
    } catch (e) {
      toast(t('assets.importFailed', { reason: errText(e) }), 'error');
    } finally {
      installing = false;
    }
  }

  async function doRemove() {
    const asset = confirmRemove;
    if (!asset) return;
    confirmRemove = null;
    const ok = await runCommands([{ type: 'removeAsset', assetId: asset.id }]);
    if (ok) {
      await refreshProject();
      toast(t('assets.remove'), 'info');
    }
  }

  function chooseFile() {
    fileInputEl?.click();
  }

  function onFileChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    chosenFile = input.files?.[0] ?? null;
    importError = '';
    importWarnings = [];
  }

  function bytesToBase64(bytes: Uint8Array): string {
    let binary = '';
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
    }
    return btoa(binary);
  }

  async function doImport() {
    if (importing) return;
    importError = '';
    importWarnings = [];
    if (!chosenFile) {
      importError = t('assets.noFile');
      return;
    }
    if (!rightsAck) {
      importError = t('assets.rightsRequired');
      return;
    }
    importing = true;
    try {
      const buf = new Uint8Array(await chosenFile.arrayBuffer());
      const res = await api.importAsset(editor.projectId, {
        fileName: chosenFile.name,
        contentBase64: bytesToBase64(buf),
        rightsAcknowledged: true,
        licence: licenceChoice === 'cc0' ? 'CC0 1.0 Universal' : undefined,
        options: {
          maxTextureSize: importMaxTexture > 0 ? importMaxTexture : undefined,
          normalizeAudio: importNormalize
        },
        actor: { kind: 'user' }
      });
      await refreshProject();
      importWarnings = res.warnings.map((w) => (i18n.locale === 'fa' ? w.messageFa : w.messageEn));
      toast(t('assets.importOk'), 'ok');
      chosenFile = null;
      rightsAck = false;
      if (fileInputEl) fileInputEl.value = '';
      tab = 'installed';
    } catch (e) {
      importError = t('assets.importFailed', { reason: errText(e) });
    } finally {
      importing = false;
    }
  }

  function openLicenceReport(format: 'txt' | 'json') {
    const url = api.licenceReportUrl(editor.projectId, format);
    const link = document.createElement('a');
    link.href = url;
    link.download = `licence-report.${format}`;
    document.body.appendChild(link);
    link.click();
    link.remove();
  }
</script>

<div class="panel-body assets">
  <div class="asset-tabs" role="tablist">
    <button class:active={tab === 'installed'} onclick={() => (tab = 'installed')}>
      {t('assets.tabInstalled')}
      <span class="num">{localizedNumber(assets.length)}</span>
    </button>
    <button class:active={tab === 'registry'} onclick={() => { tab = 'registry'; if (!regItems.length) void runSearch(); }}>
      {t('assets.tabRegistry')}
    </button>
    <button class:active={tab === 'import'} onclick={() => (tab = 'import')}>
      {t('assets.tabImport')}
    </button>
  </div>

  {#if tab === 'installed'}
    <div class="asset-actions">
      <button class="mini" data-report-txt onclick={() => openLicenceReport('txt')}>
        {t('assets.licenceReport')}
      </button>
      <button class="mini" data-report-json onclick={() => openLicenceReport('json')}>
        {t('assets.licenceReportJson')}
      </button>
    </div>

    {#if details}
      <div class="budget-box" class:over={details.issues.length > 0}>
        <strong>{t('assets.budgetTitle', { preset: t(('editor.preset.' + details.preset) as TextKey) })}</strong>
        {#if details.issues.length === 0}
          <p class="muted small">
            {t('assets.budgetOk', { preset: t(('editor.preset.' + details.preset) as TextKey) })}
          </p>
        {:else}
          <ul class="warn-list">
            {#each details.issues as issue}
              <li>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}

    {#if assets.length === 0}
      <div class="empty-state">
        <p class="muted">{t('editor.assetsEmpty')}</p>
      </div>
    {:else}
      {#each assets as asset (asset.id)}
        {@const rec = recordMap.get(asset.id)}
        <article class="asset-card" data-asset-id={asset.id}>
          <div class="asset-head">
            <div class="asset-thumb">
              {#if rec?.thumbnail}
                <img src={api.assetThumbUrl(editor.projectId, asset.id)} alt={t('assets.thumbnail')} loading="lazy" />
              {:else}
                <span aria-hidden="true">◈</span>
              {/if}
            </div>
            <div class="asset-title">
              <strong>{rec?.displayName || asset.originalName || asset.id}</strong>
              <span class="badges">
                <span class="pill">{rec?.kind || asset.kind}</span>
                <span class="pill" class:ok={isCc0(asset.licence)} class:warn={!isCc0(asset.licence)}>
                  {isCc0(asset.licence) ? t('assets.cc0') : asset.licence}
                </span>
              </span>
            </div>
          </div>
          {#if rec}
            <dl class="meta">
              <dt>{t('assets.sourceLicence')}</dt>
              <dd class="num">{asset.licence}</dd>
              <dt>{t('assets.author')}</dt>
              <dd>{asset.author || rec.author || '—'}</dd>
              <dt>{t('editor.sourceUrl')}</dt>
              <dd class="url" dir="ltr">{asset.sourceUrl}</dd>
              <dt>{t('editor.fileHash')}</dt>
              <dd class="num hash" title={asset.hash}>{asset.hash.slice(0, 16)}…</dd>
              <dt>{t('assets.size')}</dt>
              <dd class="num">
                {formatBytes(rec.sizeBytes)}
                {#if rec.optimizedBytes && rec.optimizedBytes !== rec.sizeBytes}
                  → {formatBytes(rec.optimizedBytes)}
                {/if}
              </dd>
              {#if rec.textureWidth > 0}
                <dt>{t('assets.kind')}</dt>
                <dd class="num">
                  {rec.textureFormat.toUpperCase()} {localizedNumber(rec.textureWidth)}×{localizedNumber(rec.textureHeight)} · {rec.textureColourSpace}
                </dd>
              {/if}
              {#if rec.triangles > 0}
                <dt>{t('assets.triangles')}</dt>
                <dd class="num">{localizedNumber(rec.triangles)}</dd>
              {/if}
              {#if rec.rigBones > 0 || rec.animations.length}
                <dt>{t('assets.kind')}</dt>
                <dd>
                  {t('assets.rig', {
                    bones: localizedNumber(rec.rigBones),
                    clips: localizedNumber(rec.animations.length)
                  })}
                </dd>
              {/if}
              {#if rec.textureMaps.length}
                <dt>{t('assets.maps')}</dt>
                <dd class="maps">
                  {#each rec.textureMaps as map}
                    <span class="map-tag" dir="ltr">{map}</span>
                  {/each}
                </dd>
              {/if}
              {#if rec.optimizedVariants.length}
                <dt>{t('assets.kind')}</dt>
                <dd class="num">{rec.optimizedVariants.join(' · ')}</dd>
              {/if}
              <dt>{t('assets.provenanceTitle')}</dt>
              <dd class="small muted">{rec.licenceEvidence}</dd>
            </dl>
            {#if rec.warningsEn.length}
              <div class="asset-warnings">
                <strong>{t('assets.warnings')}</strong>
                {#each rec.warningsEn as w}
                  <span>{i18n.locale === 'fa' ? rec.warningsFa[rec.warningsEn.indexOf(w)] ?? w : w}</span>
                {/each}
              </div>
            {/if}
          {:else}
            <p class="asset-warnings">{t('assets.recordsMissing')}</p>
          {/if}
          {#each issuesFor(asset.id) as issue}
            <p class="asset-warnings">{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
          {/each}
          <div class="asset-foot">
            <span class="muted small num">{rec?.retrievedAt ?? asset.retrievedAt}</span>
            <button class="mini danger" onclick={() => (confirmRemove = asset)}>{t('assets.remove')}</button>
          </div>
        </article>
      {/each}
    {/if}
  {:else if tab === 'registry'}
    <p class="muted small">{t('assets.registryNote')}</p>
    <form
      class="search-row"
      onsubmit={(e) => {
        e.preventDefault();
        void runSearch();
      }}
    >
      <input
        type="search"
        placeholder={t('assets.searchPlaceholder')}
        bind:value={regQuery}
        aria-label={t('assets.searchPlaceholder')}
      />
      <button class="mini primary" type="submit">{t('assets.search')}</button>
    </form>
    <div class="filter-row">
      <select bind:value={regSource} onchange={() => runSearch()} aria-label={t('assets.allSources')}>
        <option value="all">{t('assets.allSources')}</option>
        <option value="polyhaven">Poly Haven</option>
        <option value="ambientcg">ambientCG</option>
      </select>
      <select bind:value={regKind} onchange={() => runSearch()} aria-label={t('assets.allKinds')}>
        <option value="all">{t('assets.allKinds')}</option>
        <option value="texture">{t('assets.kindTexture')}</option>
        <option value="material">{t('assets.kindMaterial')}</option>
      </select>
    </div>
    {#if regLoading}
      <p class="muted small">{t('assets.searching')}</p>
    {:else if regError}
      <p class="asset-warnings">{regError}</p>
    {:else if regItems.length === 0}
      <p class="muted small">{t('assets.noResults')}</p>
    {:else}
      <div class="registry-list">
        {#each regItems as item (item.id)}
          <article class="registry-card" data-registry-id={item.id}>
            <div class="registry-thumb">
              {#if item.thumbnailUrl}
                <img
                  src={api.registryThumbUrl(item.id)}
                  alt={item.name}
                  loading="lazy"
                  onerror={(e) => ((e.currentTarget as HTMLImageElement).style.display = 'none')}
                />
              {:else}
                <span aria-hidden="true">◈</span>
              {/if}
            </div>
            <div class="registry-info">
              <strong>{item.name}</strong>
              <span class="muted small">
                {item.sourceName} · {t('assets.by', { author: item.author })}
              </span>
              <span class="muted small num">
                {item.resolution.toUpperCase()} · {formatBytes(item.downloadSize)} · {item.kind}
              </span>
              <span class="badges">
                <span class="pill ok">{t('assets.cc0')}</span>
              </span>
              <button class="mini primary" onclick={() => openInstall(item)}>
                {t('assets.install')}
              </button>
            </div>
          </article>
        {/each}
      </div>
      <p class="muted tiny num">Poly Haven + ambientCG · {regVerifiedAt}</p>
    {/if}
  {:else}
    <h3>{t('assets.importTitle')}</h3>
    <p class="muted small">{t('assets.importHint')}</p>
    <input
      bind:this={fileInputEl}
      class="hidden-input"
      type="file"
      accept=".gltf,.glb,.png,.jpg,.jpeg,.webp,.wav,.ogg,.mp3"
      onchange={onFileChange}
    />
    <button class="mini" onclick={chooseFile}>{t('assets.chooseFile')}</button>
    {#if chosenFile}
      <p class="chosen-file small num" dir="ltr">{chosenFile.name} · {formatBytes(chosenFile.size)}</p>
    {/if}
    <label class="field-row">
      <span>{t('assets.sourceLicence')}</span>
      <select bind:value={licenceChoice}>
        <option value="user">{t('assets.licenceUser')}</option>
        <option value="cc0">{t('assets.licenceCc0')}</option>
      </select>
    </label>
    <label class="field-row">
      <span>{t('assets.optimizeMax')}</span>
      <select bind:value={importMaxTexture}>
        <option value={0}>{t('assets.optimizeNone')}</option>
        <option value={512}>512 px</option>
        <option value={1024}>1024 px</option>
        <option value={2048}>2048 px</option>
      </select>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={importNormalize} />
      <span>{t('assets.normalizeAudio')}</span>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={rightsAck} data-rights />
      <span>{t('assets.rightsLabel')}</span>
    </label>
    <button class="primary import-btn" data-import onclick={doImport} disabled={importing}>
      {importing ? t('assets.searching') : t('assets.importButton')}
    </button>
    {#if importError}
      <p class="asset-warnings" data-import-error>{importError}</p>
    {/if}
    {#if importWarnings.length}
      <ul class="warn-list">
        {#each importWarnings as w}
          <li>{w}</li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

{#if confirmInstall}
  <div class="overlay" role="dialog" aria-modal="true" aria-label={t('assets.confirmInstallTitle')}>
    <div class="modal">
      <h2>{t('assets.confirmInstallTitle')}</h2>
      <p class="confirm-msg">
        {t('assets.confirmDownloadBody', {
          name: confirmInstall.name,
          source: confirmInstall.sourceName,
          licence: confirmInstall.licence,
          size: formatBytes(confirmInstall.downloadSize)
        })}
      </p>
      <dl class="meta confirm-meta">
        <dt>{t('editor.sourceUrl')}</dt>
        <dd class="url" dir="ltr">{confirmInstall.sourceUrl}</dd>
        <dt>{t('assets.author')}</dt>
        <dd>{confirmInstall.author}</dd>
        <dt>{t('assets.sourceLicence')}</dt>
        <dd>{confirmInstall.licence}</dd>
      </dl>
      <label class="field-row">
        <span>{t('assets.optimizeMax')}</span>
        <select bind:value={installMaxTexture}>
          <option value={0}>{t('assets.optimizeNone')}</option>
          <option value={512}>512 px</option>
          <option value={1024}>1024 px</option>
          <option value={2048}>2048 px</option>
        </select>
      </label>
      <div class="modal-actions">
        <button class="ghost" onclick={() => (confirmInstall = null)}>{t('common.cancel')}</button>
        <button class="primary" data-confirm-install onclick={doInstall} disabled={installing}>
          {t('assets.confirmAndInstall')}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if confirmRemove}
  <div class="overlay" role="dialog" aria-modal="true" aria-label={t('assets.confirmRemoveTitle')}>
    <div class="modal">
      <h2>{t('assets.confirmRemoveTitle')}</h2>
      <p class="confirm-msg">
        {t('assets.confirmRemoveBody', { name: confirmRemove.originalName || confirmRemove.id })}
      </p>
      <div class="modal-actions">
        <button class="ghost" onclick={() => (confirmRemove = null)}>{t('common.cancel')}</button>
        <button class="primary danger-btn" onclick={doRemove}>{t('assets.remove')}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .asset-tabs {
    display: flex;
    gap: 3px;
    padding: 3px;
    border: 1px solid var(--line);
    border-radius: 8px;
    margin-bottom: 8px;
    background: var(--bg-soft);
  }

  .asset-tabs button {
    flex: 1;
    border: 0;
    background: transparent;
    border-radius: 6px;
    padding: 4px 3px;
    font-size: 10.5px;
    color: var(--muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
  }

  .asset-tabs button.active {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
  }

  .asset-actions {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
    margin-bottom: 8px;
  }

  .budget-box {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 7px 9px;
    margin-bottom: 8px;
    font-size: 11px;
  }

  .budget-box.over {
    border-color: var(--danger);
  }

  .warn-list {
    margin: 4px 0 0;
    padding-inline-start: 16px;
    font-size: 10.5px;
    color: var(--danger);
  }

  .asset-card {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .asset-head {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }

  .asset-thumb {
    width: 44px;
    height: 44px;
    flex: 0 0 44px;
    border-radius: 7px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: var(--bg-soft);
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .asset-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .asset-title {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .asset-title strong {
    font-size: 12px;
    word-break: break-word;
  }

  .badges {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }

  .pill.ok {
    background: color-mix(in srgb, var(--ok) 18%, transparent);
    color: var(--ok);
  }

  .pill.warn {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
  }

  .maps {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .map-tag {
    font-size: 9.5px;
    color: var(--muted);
  }

  .asset-warnings {
    margin: 0;
    font-size: 10.5px;
    color: var(--danger);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .asset-foot {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
  }

  .search-row {
    display: flex;
    gap: 5px;
    margin: 8px 0 6px;
  }

  .search-row input {
    min-width: 0;
    flex: 1;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg-soft);
    padding: 5px 8px;
    font-size: 11.5px;
  }

  .filter-row {
    display: flex;
    gap: 5px;
    margin-bottom: 8px;
  }

  .filter-row select,
  .field-row select {
    min-width: 0;
    flex: 1;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg-soft);
    padding: 4px 6px;
    font-size: 11px;
  }

  .registry-list {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .registry-card {
    display: flex;
    gap: 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    padding: 7px;
    background: var(--bg-elev);
  }

  .registry-thumb {
    width: 66px;
    height: 66px;
    flex: 0 0 66px;
    border-radius: 7px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: var(--bg-soft);
    display: grid;
    place-items: center;
    color: var(--muted);
  }

  .registry-thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .registry-info {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
    font-size: 11px;
  }

  .registry-info strong {
    font-size: 12px;
  }

  .registry-info .mini {
    align-self: flex-start;
    margin-top: 2px;
  }

  .hidden-input {
    display: none;
  }

  .chosen-file {
    word-break: break-all;
    margin: 6px 0;
  }

  .field-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin: 7px 0;
    font-size: 11px;
  }

  .check-row {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 7px 0;
    font-size: 11px;
    line-height: 1.4;
  }

  .import-btn {
    width: 100%;
    margin-top: 6px;
  }

  .confirm-meta {
    margin: 8px 0;
    font-size: 11px;
  }

  .danger-btn {
    background: var(--danger);
    color: #fff;
  }

  .tiny {
    font-size: 9.5px;
    margin: 8px 0 0;
  }
</style>
