<script lang="ts">
  import {
    editor,
    activeScene,
    selectedNode,
    runCommands,
    toast
  } from '../lib/editor.svelte';
  import { api, ApiError } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { Component, Diff, Node, PrefabDef, PrefabOverride } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  const project = $derived(editor.project);
  const prefabs = $derived(project?.prefabs ?? []);
  const sel = $derived(selectedNode());
  const selectedIds = $derived(editor.selectedIds);
  const instComp = $derived(
    sel?.components.find((c) => c.type === 'prefabInstance') as
      | (Component & { prefabId?: string; overrides?: PrefabOverride[] })
      | undefined
  );
  const instPrefab = $derived(prefabs.find((p) => p.id === instComp?.prefabId) ?? null);

  let nameFa = $state('پیش‌ساز تازه');
  let nameEn = $state('New prefab');
  let insertPos: [number, number, number] = $state([0, 0.5, 0]);
  let scatterPrefabId = $state('');
  let scatterCount = $state(16);
  let scatterCenterX = $state(0);
  let scatterCenterZ = $state(0);
  let scatterRadius = $state(10);
  let scatterSeed = $state(5);
  let scatterSpacing = $state(2.2);
  let scatterScaleMin = $state(0.8);
  let scatterScaleMax = $state(1.2);
  let scatterRotation = $state(true);
  let scatterGroup = $state('scatter-group-1');
  let arrangeMode = $state('minX');
  let distributeSpacing = $state(1.5);
  let copyMode = $state<'array' | 'path' | 'mirror'>('array');
  let copies = $state(3);
  let offsetX = $state(2);
  let offsetY = $state(0);
  let offsetZ = $state(0);
  let mirrorAxis = $state<'x' | 'y' | 'z'>('x');
  let mirrorPlane = $state(0);
  let pathText = $state('0,0,0; 4,0,0; 8,0,0');
  let folderName = $state('پوشهٔ تازه');
  let setTag = $state('set:main');
  let overrideColor = $state('#ff8a3d');
  let prefabColor = $state('#7ec8e3');
  let previewDiff = $state<Diff | null>(null);
  let pendingCommands: unknown[] = [];
  let pendingLabel = $state('');

  $effect(() => {
    if (!scatterPrefabId && prefabs.length) scatterPrefabId = prefabs[0].id;
    if (scatterPrefabId && prefabs.length && !prefabs.some((p) => p.id === scatterPrefabId)) {
      scatterPrefabId = prefabs[0]?.id ?? '';
    }
  });

  const prefabMaterialNode = $derived.by(() => {
    if (!instPrefab) return null;
    for (const n of instPrefab.nodes) {
      const comp = n.components.find((c) => c.type === 'material') as
        | (Component & { color?: string })
        | undefined;
      if (comp) return { node: n, color: String(comp.color ?? '#7ec8e3') };
    }
    return null;
  });
  const previewMaterialNode = $derived.by(() => {
    const p = prefabs.find((x) => x.id === instPrefab?.id);
    if (!p) return null;
    for (const n of p.nodes) {
      const comp = n.components.find((c) => c.type === 'material') as
        | (Component & { color?: string })
        | undefined;
      if (comp) return { node: n, color: String(comp.color ?? '#7ec8e3') };
    }
    return null;
  });

  const levelWarnings = $derived(
    editor.issues.filter((i) =>
      ['OVERLAPPING_COLLIDERS', 'FLOATING_OBJECT', 'OUT_OF_BOUNDS', 'PREFAB_INSTANCE_BUDGET'].includes(i.code)
    )
  );

  function labelFa(): boolean {
    return i18n.locale === 'fa';
  }

  async function previewCommands(commands: unknown[], label: string) {
    if (!project) return;
    try {
      const res = await api.previewCommands(project.id, commands);
      previewDiff = res.preview.diff;
      pendingCommands = commands;
      pendingLabel = label;
    } catch (e) {
      if (e instanceof ApiError && e.busError) {
        toast(labelFa() ? e.busError.messageFa : e.busError.messageEn, 'error');
      } else {
        toast(t('editor.errorGeneric'), 'error');
      }
    }
  }

  async function applyPreview() {
    if (!pendingCommands.length) return;
    const ok = await runCommands(pendingCommands, { confirmed: true });
    if (ok) toast(t('level.applied'), 'ok');
    previewDiff = null;
    pendingCommands = [];
    pendingLabel = '';
  }

  function cancelPreview() {
    previewDiff = null;
    pendingCommands = [];
    pendingLabel = '';
  }

  async function createPrefab() {
    if (!scene || !selectedIds.length) {
      toast(t('level.selectFirst'), 'error');
      return;
    }
    if (!nameFa.trim() || !nameEn.trim()) {
      toast(t('level.nameNeeded'), 'error');
      return;
    }
    const ok = await runCommands([
      {
        type: 'createPrefabFromNodes',
        sceneId: scene.id,
        nodeIds: [...selectedIds],
        nameFa: nameFa.trim(),
        nameEn: nameEn.trim()
      }
    ]);
    if (ok) toast(t('level.prefabCreated'), 'ok');
  }

  async function insertPrefab(prefab: PrefabDef) {
    if (!scene) return;
    let pos = [...insertPos] as [number, number, number];
    try {
      const snapped = await api.snap({
        point: pos,
        grid: editor.snapGrid,
        gridEnabled: editor.snapEnabled,
        mode: 'grid',
        angleStep: editor.snapAngle
      });
      pos = snapped.result.point;
    } catch {
      // keep raw position if snap service is unavailable
    }
    const count = scene.nodes.filter((n) =>
      n.components.some((c) => c.type === 'prefabInstance' && c.prefabId === prefab.id)
    ).length;
    pos = [pos[0] + count * 2.5, pos[1], pos[2]];
    const ok = await runCommands([
      {
        type: 'insertPrefabInstance',
        sceneId: scene.id,
        prefabId: prefab.id,
        position: pos,
        rotationDeg: [0, 0, 0],
        scale: [1, 1, 1]
      }
    ]);
    if (ok) toast(t('level.inserted'), 'ok');
  }

  async function scatter() {
    if (!scene || !scatterPrefabId) return;
    const cmd = {
      type: 'scatterPlace',
      sceneId: scene.id,
      prefabId: scatterPrefabId,
      count: scatterCount,
      center: [scatterCenterX, 0, scatterCenterZ],
      radius: scatterRadius,
      seed: scatterSeed,
      minSpacing: scatterSpacing,
      scaleMin: scatterScaleMin,
      scaleMax: scatterScaleMax,
      randomRotation: scatterRotation,
      groupTag: scatterGroup
    };
    await previewCommands([cmd], t('level.scatter'));
  }

  async function rerollScatter() {
    if (!scene || !scatterPrefabId) return;
    scatterSeed += 1;
    const cmd = {
      type: 'scatterPlace',
      sceneId: scene.id,
      prefabId: scatterPrefabId,
      count: scatterCount,
      center: [scatterCenterX, 0, scatterCenterZ],
      radius: scatterRadius,
      seed: scatterSeed,
      minSpacing: scatterSpacing,
      scaleMin: scatterScaleMin,
      scaleMax: scatterScaleMax,
      randomRotation: scatterRotation,
      groupTag: scatterGroup
    };
    await previewCommands([cmd], t('level.reroll'));
  }

  async function alignOrDistribute(mode: string) {
    if (!scene || selectedIds.length === 0) return;
    if (mode === 'distribute') {
      const cmds = ['x', 'y', 'z'].map((axis) => ({
        type: 'distributeNodes',
        sceneId: scene.id,
        nodeIds: [...selectedIds],
        axis,
        mode: 'spacing',
        spacing: distributeSpacing
      }));
      // Distribute along the axis with the largest spread; ask Rust via preview of x/y/z separately is noisy, use x/y/z buttons instead.
      const axis = arrangeMode === 'distributeY' ? 'y' : arrangeMode === 'distributeZ' ? 'z' : 'x';
      void cmds;
      previewCommands(
        [
          {
            type: 'distributeNodes',
            sceneId: scene.id,
            nodeIds: [...selectedIds],
            axis,
            mode: 'spacing',
            spacing: distributeSpacing
          }
        ],
        t('level.distribute')
      );
      return;
    }
    previewCommands(
      [{ type: 'alignNodes', sceneId: scene.id, nodeIds: [...selectedIds], mode }],
      t('level.align')
    );
  }

  async function duplicateModeApply() {
    if (!scene || !selectedIds.length) return;
    const ns = `ui-${Date.now()}`;
    if (copyMode === 'array') {
      previewCommands(
        [
          {
            type: 'arrayDuplicate',
            sceneId: scene.id,
            nodeIds: [...selectedIds],
            copies,
            offset: [offsetX, offsetY, offsetZ],
            idNamespace: ns
          }
        ],
        t('level.array')
      );
    } else if (copyMode === 'mirror') {
      previewCommands(
        [
          {
            type: 'mirrorDuplicate',
            sceneId: scene.id,
            nodeIds: [...selectedIds],
            axis: mirrorAxis,
            plane: mirrorPlane,
            idNamespace: ns
          }
        ],
        t('level.mirror')
      );
    } else {
      const points = pathText
        .split(';')
        .map((part) => part.split(',').map((v) => Number(v.trim())))
        .filter((p) => p.length === 3 && p.every((n) => Number.isFinite(n))) as [number, number, number][];
      if (!points.length) {
        toast(t('level.pathInvalid'), 'error');
        return;
      }
      previewCommands(
        [
          {
            type: 'duplicateAlongPath',
            sceneId: scene.id,
            nodeIds: [...selectedIds],
            points,
            idNamespace: ns
          }
        ],
        t('level.path')
      );
    }
  }

  async function groupFolder() {
    if (!scene || !folderName.trim()) return;
    const id =
      typeof crypto !== 'undefined' && 'randomUUID' in crypto
        ? `folder-${crypto.randomUUID()}`
        : `folder-${Date.now()}`;
    const folder: Node = {
      id,
      parentId: null,
      name: folderName.trim(),
      transform: { position: [0, 0, 0], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
      kind: 'group',
      components: [],
      visible: true,
      locked: false,
      tags: ['folder']
    };
    const cmds: unknown[] = [{ type: 'createNode', sceneId: scene.id, node: folder }];
    for (const nid of selectedIds) {
      cmds.push({ type: 'reparentNode', nodeId: nid, newParentId: id });
    }
    const ok = await runCommands(cmds);
    if (ok) toast(t('level.folderCreated'), 'ok');
  }

  async function applyColorTag(color: string) {
    if (!scene || !selectedIds.length) return;
    const nodes = scene.nodes.filter((n) => selectedIds.includes(n.id));
    const cmds = nodes.map((n) => ({
      type: 'setTags',
      nodeId: n.id,
      tags: [...n.tags.filter((tag) => !tag.startsWith('color:')), `color:${color}`]
    }));
    await runCommands(cmds);
  }

  async function setVisibilityOrLock(kind: 'show' | 'hide' | 'lock' | 'unlock') {
    if (!scene) return;
    const tag = setTag.trim();
    const matched = scene.nodes.filter((n) => n.tags.includes(tag));
    if (!matched.length) {
      toast(t('level.noSetNodes'), 'error');
      return;
    }
    const cmds = matched.map((n) =>
      kind === 'show' || kind === 'hide'
        ? { type: 'setVisible', nodeId: n.id, visible: kind === 'show' }
        : { type: 'setLocked', nodeId: n.id, locked: kind === 'lock' }
    );
    const ok = await runCommands(cmds);
    if (ok) toast(t('level.setApplied'), 'ok');
  }

  async function previewOverride() {
    if (!sel || !prefabMaterialNode) return;
    previewCommands(
      [
        {
          type: 'setPrefabOverride',
          nodeId: sel.id,
          prefabNodeId: prefabMaterialNode.node.id,
          field: 'material.color',
          value: overrideColor
        }
      ],
      t('level.overrideColor')
    );
  }

  async function resetOverride(ov: PrefabOverride) {
    if (!sel) return;
    previewCommands(
      [
        {
          type: 'clearPrefabOverride',
          nodeId: sel.id,
          prefabNodeId: ov.nodeId,
          field: ov.field
        }
      ],
      t('level.resetOverride')
    );
  }

  async function previewUpdatePrefab() {
    if (!instPrefab || !previewMaterialNode) return;
    const next: PrefabDef = {
      ...instPrefab,
      nodes: instPrefab.nodes.map((n) =>
        n.id === previewMaterialNode.node.id
          ? {
              ...n,
              components: n.components.map((c) =>
                c.type === 'material' ? { ...c, color: prefabColor } : c
              )
            }
          : n
      )
    };
    previewCommands([{ type: 'updatePrefab', prefab: next }], t('level.updatePrefab'));
  }

  const colors = ['red', 'orange', 'green', 'blue', 'purple'];
  const colorHex: Record<string, string> = {
    red: '#ff5d6c',
    orange: '#ff8a3d',
    green: '#5fd38d',
    blue: '#5aa9ff',
    purple: '#c77dff'
  };
</script>

<div class="panel-body level-panel" data-level-panel>
  {#if !scene}
    <p class="muted">{t('editor.noSelection')}</p>
  {:else}
    <section class="level-section" data-level-prefabs>
      <h4>{t('level.prefabs')}</h4>
      <div class="row-2">
        <label class="field"><span>{t('level.prefabNameFa')}</span><input type="text" bind:value={nameFa} /></label>
        <label class="field"><span>{t('level.prefabNameEn')}</span><input type="text" bind:value={nameEn} /></label>
      </div>
      <button class="primary mini" data-level-create-prefab onclick={createPrefab}>
        {t('level.createPrefab')} ({localizedNumber(selectedIds.length)})
      </button>
      {#if prefabs.length === 0}
        <p class="muted small">{t('level.noPrefabs')}</p>
      {:else}
        {#each prefabs as prefab (prefab.id)}
          <div class="prefab-row">
            <span class="prefab-name">{labelFa() ? prefab.nameFa : prefab.nameEn}</span>
            <span class="muted num small">{localizedNumber(prefab.nodes.length)}</span>
            <button class="ghost mini" data-prefab-insert onclick={() => insertPrefab(prefab)}>{t('level.insert')}</button>
          </div>
        {/each}
      {/if}
    </section>

    {#if instComp && instPrefab}
      <section class="level-section" data-level-instance>
        <h4>{t('level.instanceTitle')}</h4>
        <p class="muted small">
          {labelFa() ? instPrefab.nameFa : instPrefab.nameEn}
        </p>
        {#if prefabMaterialNode}
          <div class="row-2">
            <label class="field">
              <span>{t('level.overrideColor')}</span>
              <input type="color" bind:value={overrideColor} data-level-override-color />
            </label>
            <button class="ghost mini" data-level-override-apply onclick={previewOverride}>
              {t('level.applyOverride')}
            </button>
          </div>
        {/if}
        {#if (instComp.overrides ?? []).length}
          {#each instComp.overrides ?? [] as ov}
            <div class="override-row">
              <span class="num small">{ov.nodeId} · {ov.field} = {String(ov.value)}</span>
              <button class="mini danger" data-level-reset-override onclick={() => resetOverride(ov)}>
                {t('level.reset')}
              </button>
            </div>
          {/each}
        {:else}
          <p class="muted small">{t('level.noOverrides')}</p>
        {/if}
        {#if previewMaterialNode}
          <div class="row-2">
            <label class="field">
              <span>{t('level.prefabColor')}</span>
              <input type="color" bind:value={prefabColor} data-level-prefab-color />
            </label>
            <button class="ghost mini" data-level-update-prefab onclick={previewUpdatePrefab}>
              {t('level.updatePrefab')}
            </button>
          </div>
        {/if}
      </section>
    {/if}

    <section class="level-section" data-level-scatter>
      <h4>{t('level.scatterTitle')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('level.prefab')}</span>
          <select bind:value={scatterPrefabId}>
            {#each prefabs as p}
              <option value={p.id}>{labelFa() ? p.nameFa : p.nameEn}</option>
            {/each}
          </select>
        </label>
        <label class="field"><span>{t('level.count')}</span><input type="number" min="1" max="20000" bind:value={scatterCount} /></label>
        <label class="field"><span>{t('level.centerX')}</span><input type="number" step="1" bind:value={scatterCenterX} /></label>
        <label class="field"><span>{t('level.centerZ')}</span><input type="number" step="1" bind:value={scatterCenterZ} /></label>
        <label class="field"><span>{t('level.radius')}</span><input type="number" min="0.5" max="1024" step="0.5" bind:value={scatterRadius} /></label>
        <label class="field"><span>{t('level.seed')}</span><input type="number" step="1" bind:value={scatterSeed} /></label>
        <label class="field"><span>{t('level.spacing')}</span><input type="number" min="0" step="0.1" bind:value={scatterSpacing} /></label>
        <label class="field"><span>{t('level.scaleRange')}</span><input type="number" min="0.1" step="0.1" bind:value={scatterScaleMin} /></label>
        <label class="field"><span>&nbsp;</span><input type="number" min="0.1" step="0.1" bind:value={scatterScaleMax} /></label>
        <label class="field"><span>{t('level.group')}</span><input type="text" bind:value={scatterGroup} /></label>
      </div>
      <label class="check-row"><input type="checkbox" bind:checked={scatterRotation} /><span>{t('level.randomRotation')}</span></label>
      <div class="row-actions">
        <button class="primary mini" data-level-scatter-apply disabled={!scatterPrefabId} onclick={scatter}>{t('level.scatter')}</button>
        <button class="ghost mini" data-level-reroll disabled={!scatterPrefabId} onclick={rerollScatter}>{t('level.reroll')}</button>
      </div>
    </section>

    <section class="level-section" data-level-arrange>
      <h4>{t('level.arrangeTitle')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('level.alignMode')}</span>
          <select bind:value={arrangeMode}>
            <option value="minX">{t('level.minX')}</option>
            <option value="centerX">{t('level.centerX')}</option>
            <option value="maxX">{t('level.maxX')}</option>
            <option value="minY">{t('level.minY')}</option>
            <option value="centerY">{t('level.centerY')}</option>
            <option value="maxY">{t('level.maxY')}</option>
            <option value="minZ">{t('level.minZ')}</option>
            <option value="centerZ">{t('level.centerZ')}</option>
            <option value="maxZ">{t('level.maxZ')}</option>
            <option value="distributeX">{t('level.distributeX')}</option>
            <option value="distributeY">{t('level.distributeY')}</option>
            <option value="distributeZ">{t('level.distributeZ')}</option>
          </select>
        </label>
        <label class="field"><span>{t('level.distSpacing')}</span><input type="number" min="0.1" step="0.1" bind:value={distributeSpacing} /></label>
      </div>
      <button class="ghost mini" data-level-align-apply onclick={() => alignOrDistribute(arrangeMode)}>
        {t('level.applyAlign')}
      </button>
      <h5>{t('level.duplicateTitle')}</h5>
      <div class="row-2">
        <label class="field">
          <span>{t('level.duplicateMode')}</span>
          <select bind:value={copyMode}>
            <option value="array">{t('level.array')}</option>
            <option value="path">{t('level.path')}</option>
            <option value="mirror">{t('level.mirror')}</option>
          </select>
        </label>
        {#if copyMode === 'array'}
          <label class="field"><span>{t('level.copies')}</span><input type="number" min="1" max="500" bind:value={copies} /></label>
          <label class="field"><span>X</span><input type="number" step="0.5" bind:value={offsetX} /></label>
          <label class="field"><span>Y</span><input type="number" step="0.5" bind:value={offsetY} /></label>
          <label class="field"><span>Z</span><input type="number" step="0.5" bind:value={offsetZ} /></label>
        {:else if copyMode === 'mirror'}
          <label class="field">
            <span>{t('level.axis')}</span>
            <select bind:value={mirrorAxis}><option value="x">X</option><option value="y">Y</option><option value="z">Z</option></select>
          </label>
          <label class="field"><span>{t('level.plane')}</span><input type="number" step="0.5" bind:value={mirrorPlane} /></label>
        {:else}
          <label class="field path-field"><span>{t('level.pathPoints')}</span><input type="text" bind:value={pathText} /></label>
        {/if}
      </div>
      <button class="ghost mini" data-level-duplicate-apply onclick={duplicateModeApply}>{t('level.applyDuplicate')}</button>
    </section>

    <section class="level-section" data-level-organize>
      <h4>{t('level.organizeTitle')}</h4>
      <div class="row-2">
        <label class="field"><span>{t('level.folderName')}</span><input type="text" bind:value={folderName} /></label>
        <button class="ghost mini" data-level-folder onclick={groupFolder}>{t('level.makeFolder')}</button>
      </div>
      <div class="swatches" role="group" aria-label={t('level.colorTags')}>
        {#each colors as c}
          <button
            class="swatch"
            style={`background:${colorHex[c]}`}
            title={c}
            aria-label={c}
            data-level-color={c}
            onclick={() => applyColorTag(c)}
          ></button>
        {/each}
      </div>
      <div class="row-2">
        <label class="field"><span>{t('level.setTag')}</span><input type="text" bind:value={setTag} /></label>
      </div>
      <div class="row-actions">
        <button class="ghost mini" data-level-set="show" onclick={() => setVisibilityOrLock('show')}>{t('level.setShow')}</button>
        <button class="ghost mini" data-level-set="hide" onclick={() => setVisibilityOrLock('hide')}>{t('level.setHide')}</button>
        <button class="ghost mini" data-level-set="lock" onclick={() => setVisibilityOrLock('lock')}>{t('level.setLock')}</button>
        <button class="ghost mini" data-level-set="unlock" onclick={() => setVisibilityOrLock('unlock')}>{t('level.setUnlock')}</button>
      </div>
    </section>

    {#if previewDiff}
      <section class="level-section preview-box" data-level-diff>
        <h4>{pendingLabel} · {t('level.previewTitle')}</h4>
        <p class="diff-summary">{labelFa() ? previewDiff.summaryFa : previewDiff.summaryEn}</p>
        <ul class="diff-lines">
          {#each (labelFa() ? previewDiff.humanFa : previewDiff.humanEn).slice(0, 6) as line}
            <li>{line}</li>
          {/each}
        </ul>
        {#if previewDiff.changedFields.length}
          <div class="changed-list">
            {#each previewDiff.changedFields.slice(0, 5) as field}
              <span class="pill" data-level-diff-field={field.field}>
                {labelFa() ? field.labelFa : field.labelEn}
              </span>
            {/each}
          </div>
        {/if}
        <div class="row-actions">
          <button class="ghost mini" data-level-cancel onclick={cancelPreview}>{t('common.cancel')}</button>
          <button class="primary mini" data-level-apply onclick={applyPreview}>{t('diff.apply')}</button>
        </div>
      </section>
    {/if}

    {#if levelWarnings.length}
      <section class="level-section warnings" data-level-warnings>
        <h4>{t('level.warnings')}</h4>
        {#each levelWarnings.slice(0, 8) as w}
          <p class="warning-line small">{labelFa() ? w.messageFa : w.messageEn}</p>
        {/each}
      </section>
    {/if}
  {/if}
</div>

<style>
  .level-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .level-section {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .level-section h4,
  .level-section h5 {
    margin: 0;
    font-size: 0.9rem;
  }
  .prefab-row,
  .override-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.8rem;
  }
  .prefab-name {
    flex: 1;
  }
  .swatches {
    display: flex;
    gap: 6px;
  }
  .swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid var(--line);
    cursor: pointer;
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
  .path-field {
    grid-column: 1 / -1;
  }
  .diff-lines {
    margin: 0;
    padding-inline-start: 16px;
    font-size: 0.78rem;
  }
  .warning-line {
    color: var(--warn, #ffb454);
    margin: 0;
  }
</style>
