<script lang="ts">
  import {
    editor,
    selectedNode,
    setComponentField,
    setTransform,
    setTags,
    renameNode,
    addComponent,
    removeComponent
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { componentSchemas, componentOrder, meshShapeDefault } from '../lib/schemas';
  import type { Component, MeshShapeLike, Transform, Vec3 } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const node = $derived(selectedNode());
  const project = $derived(editor.project);
  const multiCount = $derived(editor.selectedIds.length);
  const watchedVars = $derived((project?.stateUi?.variables ?? []).filter((v) => v.watched));
  let addType = $state('material');
  let tagsDraft = $state('');
  let tagsFor = $state('');

  $effect(() => {
    if (node && tagsFor !== node.id) {
      tagsFor = node.id;
      tagsDraft = node.tags.join(', ');
    }
  });

  function numInput(e: Event): number {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    return Number.isFinite(v) ? v : 0;
  }

  function updateVec3(transform: Transform, field: 'position' | 'rotationEulerDeg' | 'scale', index: number, value: number) {
    if (!node) return;
    const next = { ...transform, [field]: [...transform[field]] as Vec3 };
    next[field][index] = value;
    setTransform(node.id, next);
  }

  function updateField(comp: Component, key: string, value: unknown) {
    if (!node) return;
    setComponentField(node.id, String(comp.type), key, value);
  }

  function updateVec3Field(comp: Component, key: string, current: unknown, index: number, value: number) {
    const arr = Array.isArray(current) ? [...(current as number[])] : [0, 0, 0];
    arr[index] = value;
    updateField(comp, key, arr);
  }

  function changeShape(comp: Component, kind: string) {
    updateField(comp, 'shape', meshShapeDefault(kind));
  }

  function updateShape(comp: Component, field: 'size' | 'radius' | 'height', index: number, value: number) {
    const shape = { ...((comp.shape as MeshShapeLike) ?? meshShapeDefault('box')) } as MeshShapeLike;
    if (field === 'size') {
      const arr = [...((shape.size as number[]) ?? [1, 1, 1])];
      arr[index] = value;
      shape.size = arr as [number, number, number];
    } else {
      shape[field] = value;
    }
    updateField(comp, 'shape', shape);
  }

  function toggleMover(comp: Component, enabled: boolean) {
    if (enabled) {
      updateField(comp, 'moving', { to: [0, 1, 0], speed: 2, pause: 1 });
    } else {
      updateField(comp, 'moving', null);
    }
  }

  function updateMover(comp: Component, key: string, value: unknown) {
    const moving = { ...((comp.moving as Record<string, unknown>) ?? { to: [0, 1, 0], speed: 2, pause: 1 }) };
    moving[key] = value;
    updateField(comp, 'moving', moving);
  }

  function updateMoverTo(comp: Component, index: number, value: number) {
    const moving = { ...((comp.moving as Record<string, unknown>) ?? { to: [0, 1, 0], speed: 2, pause: 1 }) };
    const to = [...((moving.to as number[]) ?? [0, 0, 0])];
    to[index] = value;
    moving.to = to;
    updateField(comp, 'moving', moving);
  }

  function commitTags() {
    if (!node) return;
    const tags = tagsDraft
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
    setTags(node.id, tags);
  }

  function componentLabel(type: string): string {
    const schema = componentSchemas[type];
    return schema ? t(schema.label) : type;
  }
</script>

<div class="panel-body inspector">
  {#if watchedVars.length}
    <section class="group watch-box" data-inspector-watch>
      <strong class="small">{t('state.watchTitle')}</strong>
      {#each watchedVars as v}
        <div class="watch-row">
          <span class="pill">{v.name}</span>
          <span class="muted tiny num">{v.kind}: {String(v.default)}</span>
        </div>
      {/each}
    </section>
  {/if}
  {#if multiCount > 1}
    <div class="empty-state">
      <strong>{t('editor.multiSelection', { count: localizedNumber(multiCount) })}</strong>
      <p class="muted">{t('editor.multiHint')}</p>
    </div>
  {:else if !node}
    <div class="empty-state">
      <strong>{t('editor.noSelection')}</strong>
      <p class="muted">{t('editor.noSelectionHint')}</p>
    </div>
  {:else}
    <section class="group">
      <label class="field">
        <span>{t('editor.name')}</span>
        <input
          type="text"
          value={node.name}
          onchange={(e) => renameNode(node.id, e.currentTarget.value)}
        />
      </label>
      <div class="row-2">
        <div class="field static">
          <span>{t('editor.kind')}</span>
          <span class="pill">{t(('kind.' + node.kind) as TextKey)}</span>
        </div>
        <label class="field">
          <span>{t('editor.tags')}</span>
          <input
            type="text"
            placeholder={t('editor.tagsHint')}
            bind:value={tagsDraft}
            onchange={commitTags}
          />
        </label>
      </div>
    </section>

    <section class="group">
      <h3>{t('editor.transform')}</h3>
      {#each [{ key: 'position', label: 'editor.position' }, { key: 'rotationEulerDeg', label: 'editor.rotation' }, { key: 'scale', label: 'editor.scale' }] as item}
        <div class="vec-row">
          <span class="vec-label">{t(item.label as TextKey)}</span>
          <div class="vec-inputs num">
            {#each [0, 1, 2] as index}
              <input
                type="number"
                step={item.key === 'rotationEulerDeg' ? 1 : 0.1}
                value={node.transform[item.key as 'position' | 'rotationEulerDeg' | 'scale'][index]}
                onchange={(e) =>
                  updateVec3(
                    node.transform,
                    item.key as 'position' | 'rotationEulerDeg' | 'scale',
                    index,
                    numInput(e)
                  )}
                aria-label={`${t(item.label as TextKey)} ${index + 1}`}
              />
            {/each}
          </div>
        </div>
      {/each}
    </section>

    <section class="group">
      <div class="group-head">
        <h3>{t('editor.components')}</h3>
      </div>
      {#if node.components.length === 0}
        <p class="muted small">{t('editor.noComponents')}</p>
      {/if}
      {#each node.components as comp, ci (comp.type + '-' + ci)}
        {@const schema = componentSchemas[comp.type]}
        <div class="component-card">
          <div class="component-head">
            <strong>{componentLabel(comp.type)}</strong>
            <button
              class="mini danger"
              onclick={() => removeComponent(node.id, String(comp.type))}
              aria-label={`${t('editor.removeComponent')} ${componentLabel(comp.type)}`}
            >
              {t('editor.removeComponent')}
            </button>
          </div>
          {#if schema}
            {#each schema.fields as field (field.key)}
              <label class="field">
                <span>{t(field.label)}</span>
                {#if field.kind === 'number'}
                  <input
                    class="num"
                    type="number"
                    min={field.min}
                    max={field.max}
                    step={field.step ?? 0.1}
                    value={Number(comp[field.key] ?? 0)}
                    onchange={(e) => updateField(comp, field.key, numInput(e))}
                  />
                {:else if field.kind === 'vec3'}
                  <div class="vec-inputs num compact">
                    {#each [0, 1, 2] as index}
                      <input
                        type="number"
                        step={field.step ?? 0.1}
                        value={Number((comp[field.key] as number[])?.[index] ?? 0)}
                        onchange={(e) => updateVec3Field(comp, field.key, comp[field.key], index, numInput(e))}
                        aria-label={`${t(field.label)} ${index + 1}`}
                      />
                    {/each}
                  </div>
                {:else if field.kind === 'color'}
                  <div class="color-row">
                    <input
                      type="color"
                      value={String(comp[field.key] ?? '#7ec8e3')}
                      onchange={(e) => updateField(comp, field.key, e.currentTarget.value)}
                    />
                    <code class="num">{String(comp[field.key] ?? '')}</code>
                  </div>
                {:else if field.kind === 'bool'}
                  <input
                    type="checkbox"
                    checked={Boolean(comp[field.key])}
                    onchange={(e) => updateField(comp, field.key, e.currentTarget.checked)}
                  />
                {:else if field.kind === 'select'}
                  <select
                    value={String(comp[field.key] ?? '')}
                    onchange={(e) => {
                      const v = e.currentTarget.value;
                      if (field.key === 'layer' || comp.type === 'collider' || comp.type === 'rigidBody' || comp.type === 'light') {
                        updateField(comp, field.key, v);
                      } else {
                        updateField(comp, field.key, v);
                      }
                    }}
                  >
                    {#each field.options ?? [] as opt}
                      <option value={opt.value}>{t(opt.label)}</option>
                    {/each}
                  </select>
                {:else if field.kind === 'string'}
                  <input
                    type="text"
                    value={String(comp[field.key] ?? '')}
                    onchange={(e) => updateField(comp, field.key, e.currentTarget.value)}
                  />
                {:else if field.kind === 'assetRef'}
                  <select
                    value={String(comp[field.key] ?? '')}
                    onchange={(e) => updateField(comp, field.key, e.currentTarget.value || null)}
                  >
                    <option value="">—</option>
                    {#each project?.assets ?? [] as asset}
                      <option value={asset.id}>{asset.originalName || asset.id}</option>
                    {/each}
                  </select>
                {:else if field.kind === 'behaviorRef'}
                  <select
                    value={String(comp[field.key] ?? '')}
                    onchange={(e) => updateField(comp, field.key, e.currentTarget.value)}
                  >
                    {#each project?.behaviors ?? [] as b}
                      <option value={b.id}>
                        {t(('editor.behavior.' + b.cardKind) as TextKey)} · {b.id.slice(0, 6)}
                      </option>
                    {/each}
                    {#if (project?.behaviors ?? []).length === 0}
                      <option value="">—</option>
                    {/if}
                  </select>
                {:else if field.kind === 'meshShape'}
                  {@const shape = (comp.shape as MeshShapeLike) ?? meshShapeDefault('box')}
                  <div class="shape-controls">
                    <select value={shape.kind} onchange={(e) => changeShape(comp, e.currentTarget.value)}>
                      {#each ['box', 'sphere', 'cylinder', 'capsule', 'plane', 'ramp', 'cone'] as kind}
                        <option value={kind}>{t(('option.' + kind) as TextKey)}</option>
                      {/each}
                    </select>
                    {#if shape.size}
                      <div class="vec-inputs num compact">
                        {#each [0, 1, 2] as index}
                          <input
                            type="number"
                            step="0.1"
                            value={Number(shape.size[index])}
                            onchange={(e) => updateShape(comp, 'size', index, numInput(e))}
                            aria-label={`${t('field.size')} ${index + 1}`}
                          />
                        {/each}
                      </div>
                    {/if}
                    {#if shape.radius !== undefined}
                      <label class="sub-field">
                        <span>{t('field.radius')}</span>
                        <input
                          class="num"
                          type="number"
                          step="0.05"
                          value={shape.radius}
                          onchange={(e) => updateShape(comp, 'radius', 0, numInput(e))}
                        />
                      </label>
                    {/if}
                    {#if shape.height !== undefined}
                      <label class="sub-field">
                        <span>{t('field.height')}</span>
                        <input
                          class="num"
                          type="number"
                          step="0.05"
                          value={shape.height}
                          onchange={(e) => updateShape(comp, 'height', 0, numInput(e))}
                        />
                      </label>
                    {/if}
                  </div>
                {:else if field.kind === 'mover'}
                  {@const moving = comp.moving as Record<string, unknown> | null}
                  <div class="shape-controls">
                    <label class="checkline">
                      <input
                        type="checkbox"
                        checked={Boolean(moving)}
                        onchange={(e) => toggleMover(comp, e.currentTarget.checked)}
                      />
                      <span>{t('field.moving')}</span>
                    </label>
                    {#if moving}
                      <div class="sub-field">
                        <span>{t('field.moverTo')}</span>
                        <div class="vec-inputs num compact">
                          {#each [0, 1, 2] as index}
                            <input
                              type="number"
                              step="0.1"
                              value={Number((moving.to as number[])?.[index] ?? 0)}
                              onchange={(e) => updateMoverTo(comp, index, numInput(e))}
                            />
                          {/each}
                        </div>
                      </div>
                      <div class="row-2">
                        <label class="sub-field">
                          <span>{t('field.moverSpeed')}</span>
                          <input
                            class="num"
                            type="number"
                            step="0.1"
                            min="0.1"
                            value={Number(moving.speed ?? 2)}
                            onchange={(e) => updateMover(comp, 'speed', numInput(e))}
                          />
                        </label>
                        <label class="sub-field">
                          <span>{t('field.moverPause')}</span>
                          <input
                            class="num"
                            type="number"
                            step="0.1"
                            min="0"
                            value={Number(moving.pause ?? 1)}
                            onchange={(e) => updateMover(comp, 'pause', numInput(e))}
                          />
                        </label>
                      </div>
                    {/if}
                  </div>
                {/if}
              </label>
            {/each}
          {:else}
            <p class="muted small">{comp.type}</p>
          {/if}
        </div>
      {/each}
      <div class="add-row">
        <select bind:value={addType}>
          {#each componentOrder as type}
            {#if !['behavior'].includes(type) || (project?.behaviors?.length ?? 0) > 0}
              <option value={type}>{componentLabel(type)}</option>
            {/if}
          {/each}
        </select>
        <button class="mini" onclick={() => addComponent(node.id, addType)}>{t('editor.addComponent')}</button>
      </div>
    </section>
  {/if}
</div>
