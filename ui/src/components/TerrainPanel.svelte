<script lang="ts">
  import {
    editor,
    activeScene,
    runCommands,
    toast
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { TerrainLayer } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  const project = $derived(editor.project);
  const terrainIR = $derived(scene?.terrain ?? null);
  const decoded = $derived(
    editor.terrainDecoded && editor.terrainDecoded.sceneId === scene?.id
      ? editor.terrainDecoded
      : null
  );
  const brush = $derived(editor.terrainBrush);

  let resolution = $state(64);
  let sizeX = $state(64);
  let sizeZ = $state(64);
  let heightScale = $state(6);
  let seed = $state(7);
  let layerDraft = $state<TerrainLayer[]>([]);
  let layerDraftKey = '';
  let centerX = $state(0);
  let centerZ = $state(0);
  let padRadius = $state(4);
  let padBlend = $state(2);
  let padHeight = $state(0);
  let rampX1 = $state(-8);
  let rampZ1 = $state(0);
  let rampX2 = $state(8);
  let rampZ2 = $state(0);
  let rampWidth = $state(4);
  let rampH1 = $state(-0.2);
  let rampH2 = $state(0.2);
  let resampleTo = $state(64);
  let scatterEnabled = $state(true);
  let scatterGrass = $state(0.5);
  let scatterRock = $state(0.5);
  let scatterSeed = $state(7);

  $effect(() => {
    const layers = terrainIR?.layers;
    const key = `${scene?.id ?? ''}:${JSON.stringify(layers ?? [])}`;
    if (layers && key !== layerDraftKey) {
      layerDraft = JSON.parse(JSON.stringify(layers)) as TerrainLayer[];
      layerDraftKey = key;
    }
    if (scene?.terrain) {
      resampleTo = scene.terrain.resolution;
      scatterEnabled = scene.terrain.scatter.enabled;
      scatterGrass = scene.terrain.scatter.grassDensity;
      scatterRock = scene.terrain.scatter.rockDensity;
      scatterSeed = scene.terrain.scatter.seed;
    }
    const preset = project?.settings.preset ?? 'balanced';
    if (resolution === 64 && preset === 'weak') resolution = 32;
  });

  const textures = $derived(
    (project?.assets ?? []).filter((a) => a.kind === 'texture' || a.kind === 'material')
  );

  function layerName(layer: TerrainLayer): string {
    return i18n.locale === 'fa' ? layer.nameFa : layer.nameEn;
  }

  function setTool(tool: 'select' | 'sculpt' | 'paint' | 'hole' | 'flatten') {
    editor.terrainBrush.tool = tool;
  }

  async function createTerrain() {
    if (!scene) return;
    const ok = await runCommands([
      {
        type: 'createTerrain',
        sceneId: scene.id,
        resolution,
        size: [sizeX, sizeZ],
        heightScale,
        seed
      }
    ]);
    if (ok) toast(t('terrain.created'), 'ok');
  }

  async function terrainCommand(cmd: Record<string, unknown>, okKey: TextKey) {
    if (!scene || !scene.terrain) return;
    const ok = await runCommands([{ ...cmd, sceneId: scene.id }]);
    if (ok) toast(t(okKey), 'ok');
  }

  async function applyLayers() {
    await terrainCommand({ type: 'terrainSetLayers', layers: layerDraft }, 'terrain.layersApplied');
  }

  function addLayer() {
    if (layerDraft.length >= 8) {
      toast(t('terrain.maxLayers'), 'error');
      return;
    }
    let n = layerDraft.length + 1;
    while (layerDraft.some((l) => l.id === `layer-${n}`)) n++;
    layerDraft = [
      ...layerDraft,
      {
        id: `layer-${n}`,
        nameFa: `لایهٔ ${localizedNumber(n)}`,
        nameEn: `Layer ${n}`,
        textureAssetId: null,
        color: [0.55, 0.55, 0.55],
        tiling: 4,
        normalDetail: 0.5,
        roughness: 0.85,
        scatterKind: ''
      }
    ];
  }

  function removeLayer(index: number) {
    if (layerDraft.length <= 1) return;
    layerDraft = layerDraft.filter((_, i) => i !== index);
  }

  function setLayerColor(index: number, hex: string) {
    const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex.trim());
    if (!m) return;
    const rgb: [number, number, number] = [
      parseInt(m[1], 16) / 255,
      parseInt(m[2], 16) / 255,
      parseInt(m[3], 16) / 255
    ];
    layerDraft = layerDraft.map((l, i) => (i === index ? { ...l, color: rgb } : l));
  }

  function colorHex(color: [number, number, number]): string {
    const b = (v: number) =>
      Math.max(0, Math.min(255, Math.round(v * 255)))
        .toString(16)
        .padStart(2, '0');
    return `#${b(color[0])}${b(color[1])}${b(color[2])}`;
  }

  async function flattenPad() {
    if (!scene) return;
    const selected = editor.selectedIds[0] ?? null;
    const ok = await runCommands([
      {
        type: 'terrainFlattenPad',
        sceneId: scene.id,
        nodeId: selected,
        center: selected ? null : [centerX, centerZ],
        radius: padRadius,
        blendRadius: padBlend,
        targetHeight: padHeight
      }
    ]);
    if (ok) toast(t('terrain.padApplied'), 'ok');
  }

  async function applyRamp() {
    if (!scene || !scene.terrain) return;
    const h1 = rampH1 / scene.terrain.heightScale;
    const h2 = rampH2 / scene.terrain.heightScale;
    const ok = await runCommands([
      {
        type: 'terrainSculpt',
        sceneId: scene.id,
        stroke: {
          mode: 'ramp',
          dabs: [],
          ramp: {
            start: [rampX1, rampZ1],
            end: [rampX2, rampZ2],
            width: rampWidth,
            heightStart: h1,
            heightEnd: h2,
            falloff: brush.falloff,
            strength: brush.strength
          }
        }
      }
    ], { coalesceKey: `terrain-ramp:${scene.id}:${Date.now()}` });
    if (ok) toast(t('terrain.rampApplied'), 'ok');
  }

  async function generate() {
    await terrainCommand(
      {
        type: 'terrainGenerate',
        preset: brush.generator,
        seed: brush.generatorSeed,
        amplitude: brush.generatorAmplitude,
        erosionPasses: brush.erosionPasses
      },
      'terrain.generated'
    );
  }

  async function autoPaint() {
    await terrainCommand(
      {
        type: 'terrainAutoPaint',
        slopeThresholdDeg: brush.autoSlopeDeg,
        waterLevel: brush.autoWaterLevel
      },
      'terrain.autoPainted'
    );
  }

  async function applyScatter() {
    await terrainCommand(
      {
        type: 'terrainSetScatter',
        scatter: {
          enabled: scatterEnabled,
          grassDensity: scatterGrass,
          rockDensity: scatterRock,
          seed: scatterSeed
        }
      },
      'terrain.scatterApplied'
    );
  }

  async function resample() {
    await terrainCommand({ type: 'terrainSetResolution', resolution: resampleTo }, 'terrain.resampled');
  }

  async function deleteTerrain() {
    await terrainCommand({ type: 'deleteTerrain' }, 'terrain.deleted');
  }

  function mb(bytes: number): string {
    return localizedNumber(Math.round((bytes / (1024 * 1024)) * 10) / 10, 1);
  }
</script>

<div class="panel-body terrain-panel" data-terrain-panel>
  {#if !scene}
    <p class="muted">{t('editor.noSelection')}</p>
  {:else if !terrainIR}
    <div class="terrain-create">
      <h3>{t('terrain.createTitle')}</h3>
      <p class="muted small">{t('terrain.createHint')}</p>
      <div class="row-2">
        <label class="field">
          <span>{t('terrain.resolution')}</span>
          <select bind:value={resolution} data-terrain-new-resolution>
            <option value={32}>{t('terrain.resWeak')}</option>
            <option value={64}>{t('terrain.resBalanced')}</option>
            <option value={128}>{t('terrain.resUltra')}</option>
          </select>
        </label>
        <label class="field">
          <span>{t('terrain.heightScale')}</span>
          <input type="number" min="0.5" max="64" step="0.5" bind:value={heightScale} />
        </label>
        <label class="field">
          <span>{t('terrain.sizeX')}</span>
          <input type="number" min="4" max="512" bind:value={sizeX} />
        </label>
        <label class="field">
          <span>{t('terrain.sizeZ')}</span>
          <input type="number" min="4" max="512" bind:value={sizeZ} />
        </label>
        <label class="field">
          <span>{t('terrain.seed')}</span>
          <input type="number" min="0" step="1" bind:value={seed} />
        </label>
      </div>
      <button class="primary mini" data-terrain-create onclick={createTerrain}>
        {t('terrain.create')}
      </button>
    </div>
  {:else}
    <div class="terrain-stats" data-terrain-stats>
      <div class="stat-grid">
        <span class="muted">{t('terrain.resolution')}</span>
        <span class="num">
          {localizedNumber(terrainIR.resolution)}
          {#if decoded && decoded.effectiveResolution !== terrainIR.resolution}
            → {localizedNumber(decoded.effectiveResolution)}
          {/if}
        </span>
        <span class="muted">{t('terrain.trianglesShort')}</span>
        <span class="num">
          {localizedNumber(decoded?.budget.triangles ?? 0)} / {localizedNumber(decoded?.budget.maxTriangles ?? 0)}
        </span>
        <span class="muted">{t('terrain.textureMemory')}</span>
        <span class="num">
          {mb(decoded?.budget.textureBytes ?? 0)} / {mb(decoded?.budget.maxTextureBytes ?? 0)} MB
        </span>
        <span class="muted">{t('terrain.scatter')}</span>
        <span class="num">
          🌿 {localizedNumber(decoded?.scatterPreview.grass ?? 0)} · 🪨 {localizedNumber(decoded?.scatterPreview.rock ?? 0)}
        </span>
        <span class="muted">{t('terrain.hash')}</span>
        <span class="num" data-terrain-height-hash>{terrainIR.heightmap.hash.slice(0, 12)}</span>
      </div>
      {#if decoded && decoded.budgetWarnings.length}
        {#each decoded.budgetWarnings as warning}
          <div class="budget-warning" data-terrain-budget-warning>
            {i18n.locale === 'fa' ? warning.messageFa : warning.messageEn}
          </div>
        {/each}
      {:else}
        <div class="budget-ok">{t('terrain.budgetOk')}</div>
      {/if}
    </div>

    <div class="terrain-tools seg" role="group" aria-label={t('terrain.tools')}>
      {#each ['select', 'sculpt', 'paint', 'hole', 'flatten'] as const as tool}
        <button
          class:active={brush.tool === tool}
          data-terrain-tool={tool}
          onclick={() => setTool(tool)}
        >
          {t(('terrain.tool.' + tool) as TextKey)}
        </button>
      {/each}
    </div>

    {#if brush.tool === 'sculpt'}
      <section class="terrain-section" data-terrain-sculpt>
        <h4>{t('terrain.sculptTitle')}</h4>
        <div class="row-2">
          <label class="field">
            <span>{t('terrain.brushMode')}</span>
            <select bind:value={brush.sculptMode}>
              <option value="raise">{t('terrain.brush.raise')}</option>
              <option value="lower">{t('terrain.brush.lower')}</option>
              <option value="smooth">{t('terrain.brush.smooth')}</option>
              <option value="flatten">{t('terrain.brush.flatten')}</option>
            </select>
          </label>
          <label class="field">
            <span>{t('terrain.radius')}</span>
            <input type="number" min="0.5" max="64" step="0.5" bind:value={brush.radius} />
          </label>
          <label class="field">
            <span>{t('terrain.strength')}</span>
            <input type="number" min="0.05" max="1" step="0.05" bind:value={brush.strength} />
          </label>
          <label class="field">
            <span>{t('terrain.falloff')}</span>
            <input type="number" min="0" max="1" step="0.1" bind:value={brush.falloff} />
          </label>
          {#if brush.sculptMode === 'flatten'}
            <label class="field">
              <span>{t('terrain.flattenHeight')}</span>
              <input type="number" min="-1" max="1" step="0.05" bind:value={brush.flattenHeight} />
            </label>
          {/if}
        </div>
        <label class="check-row">
          <input type="checkbox" bind:checked={brush.mirrorX} />
          <span>{t('terrain.symmetryX')}</span>
        </label>
        <p class="muted small">{t('terrain.dragHint')}</p>
      </section>
      <section class="terrain-section" data-terrain-ramp>
        <h4>{t('terrain.rampTitle')}</h4>
        <div class="row-2">
          <label class="field"><span>{t('terrain.rampStartX')}</span><input type="number" step="1" bind:value={rampX1} /></label>
          <label class="field"><span>{t('terrain.rampStartZ')}</span><input type="number" step="1" bind:value={rampZ1} /></label>
          <label class="field"><span>{t('terrain.rampEndX')}</span><input type="number" step="1" bind:value={rampX2} /></label>
          <label class="field"><span>{t('terrain.rampEndZ')}</span><input type="number" step="1" bind:value={rampZ2} /></label>
          <label class="field"><span>{t('terrain.rampWidth')}</span><input type="number" min="0.5" max="64" step="0.5" bind:value={rampWidth} /></label>
          <label class="field"><span>{t('terrain.rampHeightStart')}</span><input type="number" step="0.1" bind:value={rampH1} /></label>
          <label class="field"><span>{t('terrain.rampHeightEnd')}</span><input type="number" step="0.1" bind:value={rampH2} /></label>
        </div>
        <button class="ghost mini" data-terrain-apply-ramp onclick={applyRamp}>{t('terrain.applyRamp')}</button>
      </section>
    {/if}

    {#if brush.tool === 'paint'}
      <section class="terrain-section" data-terrain-paint>
        <h4>{t('terrain.paintTitle')}</h4>
        <div class="row-2">
          <label class="field">
            <span>{t('terrain.paintLayer')}</span>
            <select bind:value={brush.paintLayer}>
              {#each terrainIR.layers as layer, i}
                <option value={i}>{layerName(layer)}</option>
              {/each}
            </select>
          </label>
          <label class="field">
            <span>{t('terrain.opacity')}</span>
            <input type="number" min="0.05" max="1" step="0.05" bind:value={brush.paintOpacity} />
          </label>
          <label class="field">
            <span>{t('terrain.radius')}</span>
            <input type="number" min="0.5" max="64" step="0.5" bind:value={brush.radius} />
          </label>
          <label class="field">
            <span>{t('terrain.falloff')}</span>
            <input type="number" min="0" max="1" step="0.1" bind:value={brush.falloff} />
          </label>
        </div>
        <label class="check-row">
          <input type="checkbox" bind:checked={brush.paintErase} />
          <span>{t('terrain.erase')}</span>
        </label>
        <p class="muted small">{t('terrain.paintHint')}</p>
      </section>
    {/if}

    {#if brush.tool === 'hole'}
      <section class="terrain-section" data-terrain-hole>
        <h4>{t('terrain.holeTitle')}</h4>
        <div class="row-2">
          <label class="field">
            <span>{t('terrain.radius')}</span>
            <input type="number" min="0.5" max="64" step="0.5" bind:value={brush.radius} />
          </label>
        </div>
        <label class="check-row">
          <input type="checkbox" bind:checked={brush.holeMode} />
          <span>{t('terrain.holeMode')}</span>
        </label>
        <p class="muted small">{t('terrain.holeHint')}</p>
      </section>
    {/if}

    {#if brush.tool === 'flatten'}
      <section class="terrain-section" data-terrain-pad>
        <h4>{t('terrain.padTitle')}</h4>
        <p class="muted small">{t('terrain.padHint')}</p>
        <div class="row-2">
          <label class="field"><span>{t('terrain.padCenterX')}</span><input type="number" step="1" bind:value={centerX} /></label>
          <label class="field"><span>{t('terrain.padCenterZ')}</span><input type="number" step="1" bind:value={centerZ} /></label>
          <label class="field"><span>{t('terrain.padRadius')}</span><input type="number" min="0.5" max="64" step="0.5" bind:value={padRadius} /></label>
          <label class="field"><span>{t('terrain.padBlend')}</span><input type="number" min="0" max="64" step="0.5" bind:value={padBlend} /></label>
          <label class="field"><span>{t('terrain.padHeight')}</span><input type="number" step="0.1" bind:value={padHeight} /></label>
        </div>
        <button class="primary mini" data-terrain-apply-pad onclick={flattenPad}>
          {t('terrain.applyPad')}
        </button>
      </section>
    {/if}

    <section class="terrain-section" data-terrain-layers>
      <h4>{t('terrain.layersTitle')}</h4>
      <p class="muted small">{t('terrain.layersHint')}</p>
      {#each layerDraft as layer, i (layer.id)}
        <article class="layer-card">
          <div class="layer-head">
            <strong>{layerName(layer)}</strong>
            <input
              class="color-input"
              type="color"
              value={colorHex(layer.color)}
              aria-label={t('terrain.layerColor')}
              oninput={(e) => setLayerColor(i, e.currentTarget.value)}
            />
            {#if layerDraft.length > 1}
              <button class="mini danger" onclick={() => removeLayer(i)} aria-label={t('common.delete')}>×</button>
            {/if}
          </div>
          <div class="row-2">
            <label class="field">
              <span>{t('terrain.layerTexture')}</span>
              <select
                value={layer.textureAssetId ?? ''}
                onchange={(e) => {
                  const v = e.currentTarget.value || null;
                  layerDraft = layerDraft.map((l, idx) =>
                    idx === i ? { ...l, textureAssetId: v } : l
                  );
                }}
              >
                <option value="">{t('terrain.noTexture')}</option>
                {#each textures as asset}
                  <option value={asset.id}>{asset.originalName || asset.id}</option>
                {/each}
              </select>
            </label>
            <label class="field">
              <span>{t('terrain.layerTiling')}</span>
              <input
                type="number"
                min="0.5"
                max="32"
                step="0.5"
                value={layer.tiling}
                oninput={(e) => {
                  const v = Number(e.currentTarget.value);
                  layerDraft = layerDraft.map((l, idx) => (idx === i ? { ...l, tiling: v } : l));
                }}
              />
            </label>
            <label class="field">
              <span>{t('terrain.layerNormal')}</span>
              <input
                type="number"
                min="0"
                max="1"
                step="0.05"
                value={layer.normalDetail}
                oninput={(e) => {
                  const v = Number(e.currentTarget.value);
                  layerDraft = layerDraft.map((l, idx) =>
                    idx === i ? { ...l, normalDetail: v } : l
                  );
                }}
              />
            </label>
            <label class="field">
              <span>{t('terrain.layerRoughness')}</span>
              <input
                type="number"
                min="0"
                max="1"
                step="0.05"
                value={layer.roughness}
                oninput={(e) => {
                  const v = Number(e.currentTarget.value);
                  layerDraft = layerDraft.map((l, idx) => (idx === i ? { ...l, roughness: v } : l));
                }}
              />
            </label>
          </div>
        </article>
      {/each}
      <div class="row-actions">
        <button class="ghost mini" data-terrain-add-layer onclick={addLayer}>+ {t('terrain.addLayer')}</button>
        <button class="primary mini" data-terrain-apply-layers onclick={applyLayers}>{t('terrain.applyLayers')}</button>
      </div>
    </section>

    <section class="terrain-section" data-terrain-generator>
      <h4>{t('terrain.generatorTitle')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('terrain.generatorPreset')}</span>
          <select bind:value={brush.generator}>
            <option value="hills">{t('terrain.gen.hills')}</option>
            <option value="canyon">{t('terrain.gen.canyon')}</option>
            <option value="island">{t('terrain.gen.island')}</option>
          </select>
        </label>
        <label class="field">
          <span>{t('terrain.seed')}</span>
          <input type="number" min="0" step="1" bind:value={brush.generatorSeed} />
        </label>
        <label class="field">
          <span>{t('terrain.amplitude')}</span>
          <input type="number" min="0.05" max="1" step="0.05" bind:value={brush.generatorAmplitude} />
        </label>
        <label class="field">
          <span>{t('terrain.erosion')}</span>
          <input type="number" min="0" max="64" step="1" bind:value={brush.erosionPasses} />
        </label>
      </div>
      <button class="primary mini" data-terrain-generate onclick={generate}>{t('terrain.generate')}</button>
    </section>

    <section class="terrain-section" data-terrain-autopaint>
      <h4>{t('terrain.autoPaintTitle')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('terrain.autoSlope')}</span>
          <input type="number" min="1" max="89" step="1" bind:value={brush.autoSlopeDeg} />
        </label>
        <label class="field">
          <span>{t('terrain.autoWater')}</span>
          <input type="number" step="0.1" bind:value={brush.autoWaterLevel} />
        </label>
      </div>
      <button class="ghost mini" data-terrain-auto-paint onclick={autoPaint}>{t('terrain.autoPaint')}</button>
    </section>

    <section class="terrain-section" data-terrain-scatter>
      <h4>{t('terrain.scatterTitle')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('terrain.scatterGrass')}</span>
          <input type="number" min="0" max="1" step="0.05" bind:value={scatterGrass} />
        </label>
        <label class="field">
          <span>{t('terrain.scatterRock')}</span>
          <input type="number" min="0" max="1" step="0.05" bind:value={scatterRock} />
        </label>
        <label class="field">
          <span>{t('terrain.seed')}</span>
          <input type="number" min="0" step="1" bind:value={scatterSeed} />
        </label>
      </div>
      <label class="check-row">
        <input type="checkbox" bind:checked={scatterEnabled} />
        <span>{t('terrain.scatterEnabled')}</span>
      </label>
      <button class="ghost mini" data-terrain-apply-scatter onclick={applyScatter}>{t('terrain.applyScatter')}</button>
    </section>

    <section class="terrain-section">
      <h4>{t('terrain.resolutionTitle')}</h4>
      <div class="row-actions">
        <select bind:value={resampleTo} aria-label={t('terrain.resolution')}>
          <option value={32}>{t('terrain.resWeak')}</option>
          <option value={64}>{t('terrain.resBalanced')}</option>
          <option value={128}>{t('terrain.resUltra')}</option>
        </select>
        <button class="ghost mini" data-terrain-resample onclick={resample}>{t('terrain.resample')}</button>
        <button class="ghost mini danger" data-terrain-delete onclick={deleteTerrain}>{t('terrain.delete')}</button>
      </div>
    </section>
  {/if}
</div>

<style>
  .terrain-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .terrain-create h3,
  .terrain-section h4 {
    margin: 0 0 6px;
    font-size: 0.92rem;
  }
  .stat-grid {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 3px 10px;
    font-size: 0.8rem;
  }
  .terrain-stats {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--bg-elev);
  }
  .terrain-tools {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .terrain-tools button {
    flex: 1 1 auto;
    font-size: 0.78rem;
    padding: 4px 6px;
  }
  .terrain-section {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .layer-card {
    border: 1px dashed var(--line);
    border-radius: 6px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .layer-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .layer-head strong {
    flex: 1;
    font-size: 0.82rem;
  }
  .color-input {
    width: 32px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: transparent;
  }
  .check-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.8rem;
  }
  .check-row input {
    width: auto;
  }
</style>
