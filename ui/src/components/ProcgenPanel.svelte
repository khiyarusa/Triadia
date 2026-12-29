<script lang="ts">
  import { editor, refreshProject, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { ProcBatch, ProcParams } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const batches = $derived(project?.procedural?.batches ?? []);
  const preset = $derived(project?.settings?.preset ?? 'balanced');
  const issues = $derived(
    (editor.issues ?? []).filter((i) =>
      ['PROCGEN_BUDGET', 'PROCGEN_TRIANGLES', 'PROCGEN_CAPPED', 'PROCGEN_GENERATOR', 'PROCGEN_SEED'].includes(i.code)
    )
  );

  const capsByPreset: Record<string, { nodes: number; instances: number; triangles: number }> = {
    weak: { nodes: 70, instances: 45, triangles: 60000 },
    balanced: { nodes: 180, instances: 120, triangles: 180000 },
    ultra: { nodes: 450, instances: 320, triangles: 500000 }
  };
  const caps = $derived(capsByPreset[preset] ?? capsByPreset.balanced);

  let generator = $state<'city' | 'forest' | 'room'>('city');
  let seed = $state(42);
  let size = $state(60);
  let density = $state(0.6);
  let floors = $state(2);
  let width = $state(10);
  let depth = $state(8);
  let height = $state(3);
  let replaceUnlocked = $state(true);
  let busy = $state(false);
  let error = $state('');

  function paramsFromState(): ProcParams {
    return { size, density, floors, width, depth, height };
  }

  function generatorLabel(gen: string): string {
    if (gen === 'city') return t('procedural.city');
    if (gen === 'forest') return t('procedural.forest');
    return t('procedural.room');
  }

  async function generateWith(gen: 'city' | 'forest' | 'room', s: number, params: ProcParams, replace = true) {
    if (busy) return;
    error = '';
    if (!Number.isInteger(s) || s < 0 || s > 999999999) {
      error = t('procedural.seedInvalid');
      return;
    }
    busy = true;
    try {
      const ok = await runCommands([
        {
          type: 'generateProc',
          generator: gen,
          seed: s,
          params,
          replaceUnlocked: replace
        }
      ]);
      if (ok) {
        const latest = editor.project?.procedural?.batches ?? [];
        const batch = latest[latest.length - 1];
        toast(t('procedural.created', { generator: generatorLabel(gen), nodes: localizedNumber(batch?.stats?.nodes ?? 0) }), 'ok');
      }
    } finally {
      busy = false;
    }
  }

  async function generate() {
    await generateWith(generator, Number(seed), paramsFromState(), replaceUnlocked);
  }

  async function regenerate(batch: ProcBatch) {
    const nextSeed = (Number(batch.seed) + 1) % 1000000000;
    generator = (batch.generator === 'city' || batch.generator === 'forest' ? batch.generator : 'room');
    seed = nextSeed;
    size = batch.params.size;
    density = batch.params.density;
    floors = batch.params.floors;
    width = batch.params.width;
    depth = batch.params.depth;
    height = batch.params.height;
    replaceUnlocked = true;
    await generateWith(generator, nextSeed, batch.params, true);
  }

  async function toggleLock(batch: ProcBatch) {
    const ok = await runCommands([
      { type: 'setProcBatchLocked', batchId: batch.id, locked: !batch.locked }
    ]);
    if (ok) {
      await refreshProject();
      toast(t('procedural.lockedToast'), 'info');
    }
  }

  async function deleteBatch(batch: ProcBatch) {
    if (batch.locked) return;
    const ok = await runCommands([{ type: 'deleteProcBatch', batchId: batch.id }]);
    if (ok) {
      await refreshProject();
      toast(t('procedural.deleted'), 'info');
    }
  }

  function applyBatchToForm(batch: ProcBatch) {
    generator = (batch.generator === 'city' || batch.generator === 'forest' ? batch.generator : 'room');
    seed = batch.seed;
    size = batch.params.size;
    density = batch.params.density;
    floors = batch.params.floors;
    width = batch.params.width;
    depth = batch.params.depth;
    height = batch.params.height;
  }
</script>

<div class="proc-panel" data-procgen-panel>
  <h3>{t('procedural.title')}</h3>
  <p class="muted small">{t('procedural.intro')}</p>

  <div class="gen-tabs" role="tablist" aria-label={t('procedural.generator')}>
    {#each ['city', 'forest', 'room'] as const as gen}
      <button
        class="mini"
        class:active={generator === gen}
        data-procgen-tab={gen}
        onclick={() => (generator = gen)}
      >
        {generatorLabel(gen)}
      </button>
    {/each}
  </div>

  <div class="field-grid">
    <label class="field-row">
      <span>{t('procedural.seed')}</span>
      <input type="number" min="0" max="999999999" step="1" bind:value={seed} data-procgen-seed />
    </label>
    {#if generator === 'city' || generator === 'forest'}
      <label class="field-row">
        <span>{t('procedural.size')}</span>
        <input type="number" min="12" max="200" step="1" bind:value={size} data-procgen-size />
      </label>
    {:else}
      <label class="field-row">
        <span>{t('procedural.width')}</span>
        <input type="number" min="4" max="40" step="0.5" bind:value={width} data-procgen-width />
      </label>
      <label class="field-row">
        <span>{t('procedural.depth')}</span>
        <input type="number" min="4" max="40" step="0.5" bind:value={depth} data-procgen-depth />
      </label>
      <label class="field-row">
        <span>{t('procedural.height')}</span>
        <input type="number" min="2.2" max="6" step="0.1" bind:value={height} data-procgen-height />
      </label>
    {/if}
    <label class="field-row">
      <span>{t('procedural.density')}</span>
      <input type="number" min="0.1" max="1" step="0.05" bind:value={density} data-procgen-density />
    </label>
    {#if generator === 'city'}
      <label class="field-row">
        <span>{t('procedural.floors')}</span>
        <input type="number" min="1" max="8" step="1" bind:value={floors} data-procgen-floors />
      </label>
    {/if}
  </div>
  <label class="check-row">
    <input type="checkbox" bind:checked={replaceUnlocked} data-procgen-replace />
    <span>{t('procedural.replaceUnlocked')}</span>
  </label>
  <p class="caps-note small" data-procgen-caps>
    {t('procedural.caps', {
      preset: t(('editor.preset.' + preset) as TextKey),
      nodes: localizedNumber(caps.nodes),
      instances: localizedNumber(caps.instances),
      triangles: localizedNumber(caps.triangles)
    })}
  </p>
  {#if error}
    <p class="warn-line" data-procgen-error>{error}</p>
  {/if}
  <button class="primary generate-btn" data-procgen-generate onclick={generate} disabled={busy}>
    {t('procedural.generate')}
  </button>
  <p class="muted tiny">{t('procedural.generateHint')} {t('procedural.budgetNote')}</p>

  <h4>{t('procedural.batches')}</h4>
  {#if batches.length === 0}
    <p class="muted small">{t('procedural.batchesEmpty')}</p>
  {:else}
    <div class="batch-list">
      {#each batches as batch (batch.id)}
        <article class="batch-card" class:locked={batch.locked} data-procgen-batch={batch.id}>
          <div class="batch-head">
            <strong>{generatorLabel(batch.generator)}</strong>
            {#if batch.locked}<span class="pill ok">{t('procedural.locked')}</span>{/if}
            <span class="pill">{t(('editor.preset.' + batch.preset) as TextKey)}</span>
          </div>
          <p class="muted small num">
            {t('procedural.batchMeta', {
              seed: localizedNumber(batch.seed),
              nodes: localizedNumber(batch.stats.nodes),
              instanced: localizedNumber(batch.stats.instanced),
              triangles: localizedNumber(batch.stats.estimatedTriangles)
            })}
          </p>
          <p class="muted tiny num">
            {t('procedural.batchCounts', {
              buildings: localizedNumber(batch.stats.buildings),
              trees: localizedNumber(batch.stats.trees),
              rocks: localizedNumber(batch.stats.rocks),
              furniture: localizedNumber(batch.stats.furniture)
            })}
            · {t('procedural.instances', { count: localizedNumber(batch.instanceGroups.length) })}
          </p>
          {#if batch.warningsFa.length}
            {#each batch.warningsFa as _w, i}
              <p class="warn-line" data-procgen-warning>
                {i18n.locale === 'fa' ? batch.warningsFa[i] : batch.warningsEn[i]}
              </p>
            {/each}
          {/if}
          <div class="batch-actions">
            <button class="mini" data-procgen-apply onclick={() => applyBatchToForm(batch)}>
              {t('procedural.regenerate')}
            </button>
            <button
              class="mini"
              class:active={batch.locked}
              data-procgen-lock={batch.id}
              onclick={() => toggleLock(batch)}
            >
              {batch.locked ? t('procedural.unlock') : t('procedural.lock')}
            </button>
            <button
              class="mini danger"
              data-procgen-delete={batch.id}
              disabled={batch.locked}
              onclick={() => deleteBatch(batch)}
            >
              {t('procedural.delete')}
            </button>
          </div>
        </article>
      {/each}
    </div>
  {/if}
  {#if issues.length}
    <div class="issues-box">
      {#each issues as issue}
        <p class="warn-line">{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  .proc-panel {
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 12px;
    padding: 2px 2px 18px;
  }
  h3,
  h4 {
    margin: 2px 0;
    font-size: 13px;
  }
  .gen-tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .gen-tabs .mini.active {
    border-color: var(--accent);
    color: var(--accent);
  }
  .field-grid {
    display: grid;
    grid-template-columns: 1fr;
    gap: 2px;
  }
  .field-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .field-row input {
    width: 96px;
  }
  .check-row {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    line-height: 1.45;
    font-size: 11px;
  }
  .caps-note {
    padding: 6px 8px;
    border-radius: 7px;
    background: rgba(77, 212, 198, 0.08);
    line-height: 1.5;
  }
  .generate-btn {
    width: 100%;
  }
  .batch-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .batch-card {
    border: 1px solid var(--border, rgba(255, 255, 255, 0.1));
    border-radius: 9px;
    padding: 8px 9px;
    background: rgba(255, 255, 255, 0.03);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .batch-card.locked {
    border-color: rgba(77, 212, 198, 0.55);
  }
  .batch-head {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }
  .batch-actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 3px;
  }
  .warn-line {
    margin: 2px 0;
    font-size: 10.5px;
    color: #ffb703;
    line-height: 1.45;
  }
  .issues-box {
    border-top: 1px dashed rgba(255, 255, 255, 0.14);
    padding-top: 6px;
  }
  .tiny {
    font-size: 9.5px;
    margin: 0;
  }
</style>
