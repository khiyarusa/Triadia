<script lang="ts">
  import { editor } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const assets = $derived(editor.project?.assets ?? []);
</script>

<div class="panel-body assets">
  <p class="muted small">{t('editor.assetsCount', { count: localizedNumber(assets.length) })}</p>
  {#if assets.length === 0}
    <div class="empty-state">
      <p class="muted">{t('editor.assetsEmpty')}</p>
    </div>
  {:else}
    {#each assets as asset (asset.id)}
      <article class="asset-card">
        <div class="asset-head">
          <strong>{asset.originalName || asset.id}</strong>
          <span class="pill">{asset.kind}</span>
        </div>
        <dl class="meta">
          <dt>{t('editor.assetProvenance')}</dt>
          <dd class="num">{asset.licence}</dd>
          <dt>{t('editor.sourceUrl')}</dt>
          <dd class="url" dir="ltr">{asset.sourceUrl}</dd>
          <dt>{t('editor.fileHash')}</dt>
          <dd class="num hash" title={asset.hash}>{asset.hash.slice(0, 16)}…</dd>
        </dl>
      </article>
    {/each}
  {/if}
</div>
