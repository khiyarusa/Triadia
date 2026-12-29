<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let catalog = $state<any[]>([]);
  let installed = $state<any[]>([]);
  let missing = $state<any[]>([]);
  let limits = $state<any>(null);
  let sandbox = $state<any>(null);
  let issues = $state<any[]>([]);
  let busy = $state('');
  let error = $state('');

  let pending = $state<any>(null);
  let grantChoice = $state<Record<string, boolean>>({});
  let runResult = $state<any>(null);
  let lastDiff = $state<any>(null);

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      const res = await api.plugins(pid);
      catalog = res.catalog ?? [];
      installed = res.installed ?? [];
      missing = res.missing ?? [];
      limits = res.limits ?? null;
      sandbox = res.sandbox ?? null;
      issues = res.issues ?? [];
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

  function openInstall(pluginId: string) {
    const item = catalog.find((c) => c.id === pluginId);
    if (!item) return;
    const chosen: Record<string, boolean> = {};
    for (const p of item.permissions ?? []) chosen[p.id] = true;
    grantChoice = chosen;
    pending = {
      action: 'install',
      pluginId,
      prompt: {
        pluginId: item.id,
        nameFa: item.nameFa,
        nameEn: item.nameEn,
        version: item.version,
        licence: item.licence,
        source: item.source,
        sourceUrl: item.sourceUrl,
        sha256: item.sha256,
        signature: 'unsigned',
        requestedPermissions: item.permissions ?? [],
        entryPoints: item.entryPoints ?? [],
      },
      preview: null,
    };
  }

  async function prepareChange(action: string, pluginId: string) {
    const pid = editor.projectId;
    if (!pid) return;
    busy = `preview:${action}:${pluginId}`;
    try {
      const res = await api.pluginPreview(pid, { action, pluginId });
      const chosen: Record<string, boolean> = {};
      const granted: string[] = res.prompt?.grantedPermissions ?? [];
      for (const p of res.prompt?.requestedPermissions ?? []) chosen[p.id] = granted.includes(p.id);
      grantChoice = chosen;
      pending = { action, pluginId, prompt: res.prompt, preview: res.preview };
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  function grantedList(): string[] {
    if (!pending) return [];
    return Object.entries(grantChoice)
      .filter(([, on]) => on)
      .map(([id]) => id);
  }

  async function confirmPending() {
    const pid = editor.projectId;
    if (!pid || !pending) return;
    busy = `apply:${pending.action}`;
    try {
      const payload: Record<string, unknown> = {
        action: pending.action,
        pluginId: pending.pluginId,
        confirmed: true,
      };
      if (pending.action === 'install' || pending.action === 'enable' || pending.action === 'update_permissions') {
        if (pending.prompt?.requestedPermissions?.length) payload.grantedPermissions = grantedList();
      }
      const res = await api.pluginApply(pid, payload);
      lastDiff = res.outcome?.diff ?? null;
      const name = loc(pending.prompt?.nameFa ?? pending.pluginId, pending.prompt?.nameEn ?? pending.pluginId);
      if (pending.action === 'install') toast(t('plugin.installedOk', { name }), 'ok');
      else if (pending.action === 'revoke') toast(t('plugin.revoked'), 'ok');
      else if (pending.action === 'enable') toast(t('plugin.enabledOk'), 'ok');
      else if (pending.action === 'uninstall') toast(t('plugin.uninstalled'), 'ok');
      pending = null;
      await refreshProject();
      await loadAll();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  function cancelPending() {
    pending = null;
    toast(t('plugin.cancelled'), 'info');
  }

  async function runEntry(pluginId: string, entryId: string) {
    const pid = editor.projectId;
    if (!pid) return;
    busy = `run:${pluginId}:${entryId}`;
    runResult = null;
    lastDiff = null;
    try {
      const res = await api.pluginRun(pid, { pluginId, entryId });
      runResult = res;
      if (res.status !== 'ok') {
        toast(`${t('plugin.runDenied')} ${loc(res.messageFa ?? '', res.messageEn ?? '')}`, 'error');
        return;
      }
      if (res.sceneChanged) {
        lastDiff = res.outcome?.diff ?? null;
        await refreshProject();
        toast(t('plugin.sceneChanged'), 'ok');
      }
      await loadAll();
    } catch (e) {
      error = errText(e);
      toast(`${t('plugin.runDenied')} ${errText(e)}`, 'error');
    } finally {
      busy = '';
    }
  }

  function kindLabel(kind: string): string {
    const key = `plugin.kind.${kind}` as TextKey;
    return t(key);
  }

  function diffLines(diff: any): string[] {
    if (!diff) return [];
    const lines = i18n.locale === 'fa' ? diff.humanFa : diff.humanEn;
    return Array.isArray(lines) ? lines.slice(0, 6) : [];
  }
</script>

<div class="plugin-panel" data-plugin-panel>
  <h3>{t('plugin.title')}</h3>
  <p class="muted small">{t('plugin.intro')}</p>
  {#if error}<p class="warn-line" data-plugin-error>{error}</p>{/if}

  {#if missing.length > 0}
    <section class="box warn-box" data-plugin-missing>
      <strong>{t('plugin.missing')}</strong>
      <p class="muted tiny">{t('plugin.missingHint')}</p>
      {#each missing as m}
        <p class="warn-line" data-plugin-missing-id={m.pluginId}>{loc(m.messageFa, m.messageEn)}</p>
      {/each}
    </section>
  {/if}

  <section class="box" data-plugin-catalog>
    <strong>{t('plugin.catalog')}</strong>
    {#each catalog as item}
      <div class="plugin-card" data-plugin-catalog-item={item.id}>
        <div class="head-row">
          <strong>{loc(item.nameFa, item.nameEn)}</strong>
          <span class="pill num" dir="ltr">v{item.version}</span>
        </div>
        <p class="muted tiny">{loc(item.descriptionFa, item.descriptionEn)}</p>
        <div class="meta tiny num" dir="ltr">
          {item.licence} · {item.sourceUrl} · sha256 {String(item.sha256 ?? '').slice(0, 12)}… · unsigned
        </div>
        <div class="chips">
          {#each item.permissions ?? [] as p}
            <span class="perm-pill" title={loc(p.descriptionFa, p.descriptionEn)}>{p.id}</span>
          {/each}
        </div>
        <div class="row-actions">
          {#if item.installed}
            <span class="ok-line" data-plugin-catalog-installed={item.id}>{t('plugin.installedOpen')}</span>
            {#if item.installedHashMatches === false}
              <span class="warn-line" data-plugin-hash-mismatch={item.id}>PLUGIN_HASH_MISMATCH</span>
            {/if}
          {:else}
            <button class="mini primary" data-plugin-install={item.id} onclick={() => openInstall(item.id)}>{t('plugin.install')}</button>
          {/if}
        </div>
      </div>
    {/each}
  </section>

  <section class="box" data-plugin-installed>
    <strong>{t('plugin.installed')}</strong>
    {#if installed.length === 0}
      <p class="muted small" data-plugin-empty>{t('plugin.noneInstalled')}</p>
    {:else}
      {#each installed as rec}
        <div class="plugin-card" data-plugin-row={rec.id} data-plugin-enabled={String(rec.enabled)}>
          <div class="head-row">
            <strong>{loc(rec.nameFa, rec.nameEn)}</strong>
            <span class={rec.enabled ? 'ok-line' : 'warn-line'} data-plugin-state={rec.id}>
              {rec.enabled ? t('plugin.enabled') : t('plugin.disabled')}
            </span>
          </div>
          <p class="muted tiny">{rec.licence} · {rec.source} · {rec.sourceUrl}</p>
          <p class="muted tiny num" dir="ltr">sha256 {rec.sha256} · {rec.signature} · {rec.installedBy}</p>
          <div class="chips">
            {#each rec.declaredPermissions ?? [] as p}
              <span class={rec.grantedPermissions?.includes(p) ? 'perm-pill on' : 'perm-pill'} data-plugin-perm="{rec.id}:{p}">
                {p} {rec.grantedPermissions?.includes(p) ? '✓' : '—'}
              </span>
            {/each}
          </div>
          {#each rec.entryPoints ?? [] as ep}
            <div class="entry-row" data-plugin-entry="{rec.id}:{ep.id}">
              <span class="entry-name">
                <span class="pill">{kindLabel(ep.kind)}</span>
                {loc(ep.nameFa, ep.nameEn)}
              </span>
              <button
                class="mini"
                data-plugin-run="{rec.id}:{ep.id}"
                disabled={!rec.enabled || busy === `run:${rec.id}:${ep.id}`}
                onclick={() => runEntry(rec.id, ep.id)}
              >
                {busy === `run:${rec.id}:${ep.id}` ? t('plugin.running') : t('plugin.run')}
              </button>
            </div>
          {/each}
          <div class="row-actions">
            {#if rec.enabled}
              <button class="mini" data-plugin-revoke={rec.id} disabled={busy.startsWith('preview:')} onclick={() => prepareChange('revoke', rec.id)}>
                {t('plugin.revoke')}
              </button>
            {:else}
              <button class="mini" data-plugin-enable={rec.id} disabled={busy.startsWith('preview:')} onclick={() => prepareChange('enable', rec.id)}>
                {t('plugin.enable')}
              </button>
            {/if}
            <button class="mini" data-plugin-uninstall={rec.id} disabled={busy.startsWith('preview:')} onclick={() => prepareChange('uninstall', rec.id)}>
              {t('plugin.uninstall')}
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </section>

  {#if runResult}
    <section class="box" data-plugin-run-result={runResult.status}>
      <strong>{t('plugin.panelRows')}</strong>
      <p class="muted tiny num">
        {t('plugin.runOk', {
          ms: localizedNumber(runResult.elapsedMs ?? 0),
          steps: localizedNumber(runResult.steps ?? 0),
          bytes: localizedNumber(runResult.memoryBytes ?? 0)
        })}
      </p>
      {#if runResult.sceneChanged}
        <p class="ok-line" data-plugin-scene-changed>{t('plugin.sceneChanged')}</p>
        <p class="muted tiny">{t('plugin.audit')}</p>
      {/if}
      {#each runResult.panelRows ?? [] as row}
        <div class="panel-row" data-plugin-panel-row={row.key}>
          <span class="muted tiny num">{row.key}</span>
          <span>{loc(row.valueFa, row.valueEn)}</span>
        </div>
      {/each}
      {#if runResult.exportTweaks && Object.keys(runResult.exportTweaks).length > 0}
        <strong class="tiny">{t('plugin.exportTweaks')}</strong>
        {#each Object.entries(runResult.exportTweaks) as [k, v]}
          <div class="panel-row" data-plugin-tweak={k}>
            <span class="muted tiny num">{k}</span>
            <span class="tiny">{String(v)}</span>
          </div>
        {/each}
      {/if}
      {#if lastDiff}
        <p class="muted tiny">{loc(lastDiff.summaryFa, lastDiff.summaryEn)}</p>
        {#each diffLines(lastDiff) as line}
          <p class="tiny diff-line">{line}</p>
        {/each}
      {/if}
    </section>
  {/if}

  {#if limits}
    <section class="box" data-plugin-limits>
      <strong>{t('plugin.limits')}</strong>
      <p class="muted tiny num">
        {t('plugin.limitsBody', {
          steps: localizedNumber(limits.maxSteps ?? 0),
          ms: localizedNumber(limits.maxWallMs ?? 0),
          kb: localizedNumber(Math.round((limits.maxMemoryBytes ?? 0) / 1024)),
          outs: localizedNumber(limits.maxOutputs ?? 0)
        })}
      </p>
      <p class="muted tiny">{loc(sandbox?.signatureNoteFa ?? '', sandbox?.signatureNoteEn ?? '')}</p>
      <p class="muted tiny">{t('plugin.retryHint')}</p>
      {#each issues as issue}
        <p class="warn-line">{loc(issue.messageFa, issue.messageEn)}</p>
      {/each}
    </section>
  {/if}

  {#if pending}
    <div class="modal-backdrop">
      <div class="modal-card" role="dialog" aria-modal="true" data-plugin-prompt={pending.action}>
        <h3>{t('plugin.installTitle')} · {loc(pending.prompt?.nameFa ?? '', pending.prompt?.nameEn ?? '')}</h3>
        <p class="small">{loc(pending.prompt?.bilingualPromptFa ?? t('plugin.permissionPrompt'), pending.prompt?.bilingualPromptEn ?? t('plugin.permissionPrompt'))}</p>
        {#if pending.prompt?.version}
          <p class="muted tiny num" dir="ltr">v{pending.prompt.version} · {pending.prompt.licence}</p>
          <p class="muted tiny">{t('plugin.source')}: {pending.prompt.source}</p>
          <p class="muted tiny num" dir="ltr">{pending.prompt.sourceUrl}</p>
          <p class="muted tiny num" dir="ltr">{t('plugin.hash')}: {pending.prompt.sha256}</p>
        {/if}
        {#if pending.prompt?.signature !== undefined || pending.action === 'install'}
          <p class="warn-line" data-plugin-unsigned>{t('plugin.signature')}: unsigned · {t('plugin.unsignedNote')}</p>
        {/if}
        {#if pending.prompt?.requestedPermissions?.length}
          <strong class="tiny">{t('plugin.permissions')}</strong>
          {#each pending.prompt.requestedPermissions as p}
            <label class="perm-row" data-plugin-prompt-perm={p.id}>
              <input type="checkbox" bind:checked={grantChoice[p.id]} />
              <span class="num" dir="ltr">{p.id}</span>
              <span class="muted tiny">{loc(p.descriptionFa, p.descriptionEn)}</span>
            </label>
          {/each}
        {/if}
        {#if pending.preview?.diff}
          <div class="box" data-plugin-prompt-diff>
            <strong class="tiny">{t('plugin.diff')}</strong>
            <p class="muted tiny">{loc(pending.preview.diff.summaryFa, pending.preview.diff.summaryEn)}</p>
            {#each diffLines(pending.preview.diff) as line}
              <p class="tiny diff-line">{line}</p>
            {/each}
          </div>
        {/if}
        <div class="row-actions">
          <button class="mini primary" data-plugin-confirm disabled={busy.startsWith('apply:')} onclick={confirmPending}>
            {pending.action === 'install' ? t('plugin.confirmInstall') : t('common.confirm')}
          </button>
          <button class="mini" data-plugin-cancel onclick={cancelPending}>{t('common.cancel')}</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .plugin-panel { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; font-size: 12px; padding: 10px 10px 24px; }
  h3 { margin: 2px 0; font-size: 13px; }
  .box { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; display: flex; flex-direction: column; gap: 5px; }
  .warn-box { border-color: rgba(255,183,3,0.45); }
  .plugin-card { border-top: 1px solid rgba(255,255,255,0.08); padding-top: 6px; display: flex; flex-direction: column; gap: 4px; }
  .head-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .row-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .chips { display: flex; gap: 4px; flex-wrap: wrap; }
  .perm-pill { border: 1px solid rgba(255,255,255,0.16); border-radius: 999px; padding: 1px 7px; font-size: 9.5px; opacity: 0.75; }
  .perm-pill.on { border-color: #4dd4c6; color: #4dd4c6; opacity: 1; }
  .entry-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .entry-name { display: inline-flex; align-items: center; gap: 5px; font-size: 11px; }
  .panel-row { display: flex; flex-direction: column; gap: 1px; border-top: 1px solid rgba(255,255,255,0.06); padding-top: 3px; }
  .diff-line { margin: 0; color: #4dd4c6; font-size: 10px; }
  .meta { opacity: 0.75; word-break: break-all; }
  .ok-line { color: #4dd4c6; margin: 1px 0; font-size: 10.5px; }
  .warn-line { color: #ffb703; margin: 1px 0; font-size: 10.5px; line-height: 1.45; word-break: break-word; }
  .tiny { font-size: 9.5px; }
  .modal-backdrop { position: fixed; inset: 0; background: rgba(0,0,0,0.55); display: flex; align-items: center; justify-content: center; z-index: 40; padding: 16px; }
  .modal-card { background: #16181f; color: #e8eaf0; border: 1px solid rgba(255,255,255,0.18); border-radius: 12px; padding: 14px; max-width: 440px; width: 100%; max-height: 82vh; overflow-y: auto; display: flex; flex-direction: column; gap: 7px; font-size: 12px; }
  .perm-row { display: flex; align-items: flex-start; gap: 6px; font-size: 11px; }
  .perm-row span { line-height: 1.45; }
</style>
