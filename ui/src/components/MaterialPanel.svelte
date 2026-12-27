<script lang="ts">
  import { onMount } from 'svelte';
  import * as THREE from 'three';
  import { editor, activeScene, selectedNode, runCommands, toast } from '../lib/editor.svelte';
  import { api, ApiError } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { Component, MaterialDef, Node } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  const project = $derived(editor.project);
  const node = $derived(selectedNode());
  const mat = $derived(node?.components.find((c) => c.type === 'material') as (Component & Record<string, unknown>) | undefined);
  const ext = $derived(node?.components.find((c) => c.type === 'materialExt') as (Component & Record<string, unknown>) | undefined);
  const linkedId = $derived((ext?.materialId as string | undefined) ?? '');
  const library = $derived(project?.materials ?? []);
  const textures = $derived((project?.assets ?? []).filter((a) => a.kind === 'texture' || a.kind === 'material'));
  const warnings = $derived(
    editor.issues.filter((i) => i.code === 'OVER_BUDGET_MATERIAL_TEXTURE' || i.code === 'MATERIAL_EXT_RANGE' || i.code === 'DANGLING_ASSET_REF')
  );

  let presets = $state<{ name: string; params: Record<string, unknown> }[]>([]);
  let matNameFa = $state('متریال تازه');
  let matNameEn = $state('New material');
  let variantId = $state('default');
  let copiedFrom = $state('');
  let libraryVariant = $state('');
  let extractAsset = $state('');
  let sphereHost = $state<HTMLDivElement | null>(null);
  let renderer: THREE.WebGLRenderer | null = null;
  let sphereMat: THREE.MeshStandardMaterial | null = null;
  let raf = 0;
  let disposed = false;

  const num = (v: unknown, fallback: number): number => {
    const n = Number(v);
    return Number.isFinite(n) ? n : fallback;
  };
  const isLinked = $derived(Boolean(linkedId && library.some((m) => m.id === linkedId)));

  const sideForPreset = $derived(
    (project?.settings.preset ?? 'balanced') === 'weak' ? 512 : (project?.settings.preset === 'ultra' ? 2048 : 1024)
  );
  const textureSlots = $derived(
    ['textureAssetId', 'normalTextureAssetId', 'roughnessTextureAssetId', 'metallicTextureAssetId', 'aoTextureAssetId', 'heightTextureAssetId'].filter((k) => {
      const value = mat?.[k] ?? ext?.[k];
      return Boolean(value);
    }).length
  );
  const budgetBytes = $derived(textureSlots * sideForPreset * sideForPreset * 4);
  const budgetCap = $derived(
    (project?.settings.preset ?? 'balanced') === 'weak' ? 4 * 1024 * 1024 : (project?.settings.preset === 'ultra' ? 64 * 1024 * 1024 : 16 * 1024 * 1024)
  );

  $effect(() => {
    if (!extractAsset && (project?.assets ?? []).length) {
      const model = (project?.assets ?? []).find((a) => a.kind === 'model');
      if (model) extractAsset = model.id;
    }
  });

  onMount(() => {
    if (!sphereHost) return;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
      renderer.setPixelRatio(1);
      renderer.setSize(140, 140);
      renderer.outputColorSpace = THREE.SRGBColorSpace;
      renderer.domElement.style.width = '140px';
      renderer.domElement.style.height = '140px';
      sphereHost.appendChild(renderer.domElement);
      const scene3 = new THREE.Scene();
      const camera = new THREE.PerspectiveCamera(38, 1, 0.1, 50);
      camera.position.set(0, 0.35, 3.4);
      camera.lookAt(0, 0, 0);
      scene3.add(new THREE.HemisphereLight(0xffffff, 0x333344, 1.4));
      const key = new THREE.DirectionalLight(0xffffff, 2.4);
      key.position.set(2, 3, 4);
      scene3.add(key);
      sphereMat = new THREE.MeshStandardMaterial({ color: '#b8bec7', roughness: 0.6, metalness: 0.1 });
      const mesh = new THREE.Mesh(new THREE.SphereGeometry(1, 48, 32), sphereMat);
      scene3.add(mesh);
      const loop = () => {
        if (disposed || !renderer) return;
        mesh.rotation.y += 0.006;
        renderer.render(scene3, camera);
        raf = requestAnimationFrame(loop);
      };
      loop();
    } catch {
      renderer = null;
    }
    void fetchPresets();
    return () => {
      disposed = true;
      cancelAnimationFrame(raf);
      renderer?.dispose();
      renderer?.domElement.remove();
      renderer = null;
    };
  });

  $effect(() => {
    if (!sphereMat) return;
    const color = String(mat?.color ?? '#b8bec7');
    const roughness = num(mat?.roughness, 0.6);
    const metalness = num(mat?.metalness, 0.1);
    const emissive = String(mat?.emissive ?? '#000000');
    const strength = num(mat?.emissiveStrength, 0);
    const transparency = num(mat?.transparency, 0);
    const outline = Boolean(ext?.outline);
    const toon = Boolean(ext?.toon);
    sphereMat.color.set(color);
    sphereMat.roughness = roughness;
    sphereMat.metalness = metalness;
    sphereMat.emissive.set(emissive);
    sphereMat.emissiveIntensity = strength;
    sphereMat.transparent = transparency > 0.001;
    sphereMat.opacity = 1 - Math.min(0.95, Math.max(0, transparency));
    sphereMat.wireframe = outline && toon ? false : false;
  });

  async function fetchPresets() {
    try {
      const res = await fetch('/api/materials/presets');
      const data = await res.json();
      presets = data.presets ?? [];
    } catch {
      presets = [];
    }
  }

  function swatchStyle(params: Record<string, unknown>): string {
    const color = String(params.color ?? '#888888');
    const metal = num(params.metalness, 0);
    const rough = num(params.roughness, 0.6);
    const emissive = String(params.emissive ?? '#000000');
    const strength = num(params.emissiveStrength, 0);
    const highlight = `rgba(255,255,255,${0.45 - rough * 0.3})`;
    const glow = strength > 0.05 ? `0 0 14px ${emissive}` : 'none';
    return `background: radial-gradient(circle at 32% 28%, ${highlight}, ${color} ${45 + metal * 20}%, rgba(0,0,0,${0.25 + rough * 0.45}) 100%); box-shadow: ${glow};`;
  }

  function extDefaults(): Component {
    return {
      type: 'materialExt',
      normalTextureAssetId: null,
      roughnessTextureAssetId: null,
      metallicTextureAssetId: null,
      aoTextureAssetId: null,
      heightTextureAssetId: null,
      parallaxDepth: 0,
      uvOffset: [0, 0],
      triplanar: false,
      toon: false,
      outline: false,
      outlineColor: '#1b1b1b',
      materialPreset: '',
      materialId: null,
      materialVariant: null,
      materialOverrides: {}
    };
  }

  function fieldValue(comp: 'material' | 'materialExt', key: string): unknown {
    if (comp === 'material') return mat?.[key];
    return ext?.[key];
  }

  async function setField(comp: 'material' | 'materialExt', key: string, value: unknown) {
    if (!node || !mat) return;
    if (isLinked && comp === 'material') {
      const cmd = { type: 'setMaterialOverride', nodeId: node.id, field: key, value };
      const ok = await runCommands([cmd]);
      if (!ok) await report();
      return;
    }
    if (comp === 'material') {
      const ok = await runCommands([
        { type: 'setComponentField', nodeId: node.id, componentType: 'material', field: key, value }
      ]);
      if (!ok) await report();
      return;
    }
    const cmds: unknown[] = [];
    if (!ext) {
      cmds.push({ type: 'addComponent', nodeId: node.id, component: extDefaults() });
    }
    const nextExt = { ...(ext ?? extDefaults()), [key]: value };
    delete (nextExt as Record<string, unknown>).type;
    cmds.push({
      type: 'setComponentField',
      nodeId: node.id,
      componentType: 'materialExt',
      field: key,
      value
    });
    const ok = await runCommands(cmds);
    if (!ok) await report();
  }

  async function report() {
    if (editor.error) toast(editor.error, 'error');
  }

  function numberInput(e: Event): number {
    return Number((e.currentTarget as HTMLInputElement).value);
  }

  async function applyPreset(name: string) {
    if (!node || !mat) {
      toast(t('materials.selectFirst'), 'error');
      return;
    }
    const ok = await runCommands([
      { type: 'applyMaterialPreset', sceneId: scene?.id, nodeIds: editor.selectedIds, preset: name }
    ]);
    if (ok) toast(t('materials.presetApplied'), 'ok');
  }

  async function createFromSelected() {
    if (!node || !mat || !project) return;
    if (!matNameFa.trim() || !matNameEn.trim()) {
      toast(t('materials.nameNeeded'), 'error');
      return;
    }
    const params = paramDefaults();
    const cmd = {
      type: 'createMaterialDef',
      material: {
        id: `mat-${Date.now().toString(36)}`,
        nameFa: matNameFa.trim(),
        nameEn: matNameEn.trim(),
        params,
        variants: variantId.trim()
          ? [
              {
                id: variantId.trim(),
                nameFa: variantId.trim(),
                nameEn: variantId.trim(),
                overrides: {}
              }
            ]
          : []
      }
    };
    const ok = await runCommands([cmd]);
    if (ok) toast(t('materials.created'), 'ok');
  }

  function paramDefaults(): Record<string, unknown> {
    return {
      color: String(mat?.color ?? '#b8bec7'),
      roughness: num(mat?.roughness, 0.6),
      metalness: num(mat?.metalness, 0.1),
      emissive: String(mat?.emissive ?? '#000000'),
      emissiveStrength: num(mat?.emissiveStrength, 0),
      textureAssetId: mat?.textureAssetId ?? null,
      transparency: num(mat?.transparency, 0),
      uvScale: num(mat?.uvScale, 1),
      normalTextureAssetId: ext?.normalTextureAssetId ?? null,
      roughnessTextureAssetId: ext?.roughnessTextureAssetId ?? null,
      metallicTextureAssetId: ext?.metallicTextureAssetId ?? null,
      aoTextureAssetId: ext?.aoTextureAssetId ?? null,
      heightTextureAssetId: ext?.heightTextureAssetId ?? null,
      parallaxDepth: num(ext?.parallaxDepth, 0),
      uvOffset: Array.isArray(ext?.uvOffset) ? ext?.uvOffset : [0, 0],
      triplanar: Boolean(ext?.triplanar),
      toon: Boolean(ext?.toon),
      outline: Boolean(ext?.outline),
      outlineColor: String(ext?.outlineColor ?? '#1b1b1b'),
      materialPreset: String(ext?.materialPreset ?? '')
    };
  }

  async function applyLibrary(def: MaterialDef, variant: string) {
    if (!editor.selectedIds.length) {
      toast(t('materials.selectFirst'), 'error');
      return;
    }
    const ok = await runCommands([
      {
        type: 'applyMaterialDef',
        sceneId: scene?.id,
        nodeIds: editor.selectedIds,
        materialId: def.id,
        variant: variant || null
      }
    ]);
    if (ok) toast(t('materials.applied'), 'ok');
  }

  async function updateLibrary(def: MaterialDef) {
    if (!node || !mat) return;
    const ok = await runCommands([
      {
        type: 'updateMaterialDef',
        material: { ...def, params: { ...def.params, ...paramDefaults() } }
      }
    ]);
    if (ok) toast(t('materials.updated'), 'ok');
  }

  async function resetOverrides() {
    if (!node) return;
    const ok = await runCommands([{ type: 'resetMaterialOverrides', nodeId: node.id }]);
    if (ok) toast(t('materials.resetDone'), 'ok');
  }

  async function extractFromModel() {
    if (!node || !project || !extractAsset) return;
    try {
      const res = await api.extractMaterial(project.id, node.id, extractAsset);
      editor.project = res.outcome.project;
      editor.issues = res.issues;
      editor.history = res.history;
      editor.hash = res.hash;
      editor.audit = [res.outcome.audit, ...editor.audit].slice(0, 100);
      toast(t('materials.extracted', { color: res.extracted.color }), 'ok');
    } catch (e) {
      if (e instanceof ApiError && e.busError) {
        toast(i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn, 'error');
      } else {
        toast(t('editor.errorGeneric'), 'error');
      }
    }
  }

  function hexPreview(v: unknown): string {
    return /^#[0-9a-fA-F]{6}$/.test(String(v ?? '')) ? String(v) : '#000000';
  }
  function textureSelectValue(key: string): string {
    return String((mat?.[key] ?? ext?.[key] ?? '') as string);
  }
  function setTexture(comp: 'material' | 'materialExt', key: string, value: string) {
    const v = value || null;
    if (key === 'textureAssetId') void setField('material', key, v);
    else void setField('materialExt', key, v);
  }
  const slotDefs = [
    ['textureAssetId', 'materials.slotAlbedo'],
    ['normalTextureAssetId', 'materials.slotNormal'],
    ['roughnessTextureAssetId', 'materials.slotRoughness'],
    ['metallicTextureAssetId', 'materials.slotMetallic'],
    ['aoTextureAssetId', 'materials.slotAo'],
    ['heightTextureAssetId', 'materials.slotHeight']
  ] as const;
</script>

<div class="panel-body material-panel" data-material-panel>
  {#if !node || !mat}
    <p class="muted">{t('materials.selectMaterialNode')}</p>
  {:else}
    <div class="material-head">
      <div class="sphere-host" bind:this={sphereHost} aria-label={t('materials.previewSphere')}></div>
      <div class="material-meta">
        <strong>{node.name}</strong>
        {#if isLinked}
          <span class="pill" data-material-linked>{t('materials.linked')}</span>
        {/if}
        <span class="muted small num">
          {t('materials.budget')}: {localizedNumber(Math.round((budgetBytes / 1048576) * 10) / 10, 1)} / {localizedNumber(budgetCap / 1048576)} MB
        </span>
        {#if isLinked}
          <button class="ghost mini" data-material-reset-overrides onclick={resetOverrides}>{t('materials.resetOverrides')}</button>
        {/if}
        <button class="ghost mini" data-material-downscale onclick={async () => {
          if (!node || !project) return;
          try {
            const res = await api.downscaleMaterial(project.id, node.id);
            editor.project = res.outcome.project;
            editor.issues = res.issues;
            editor.history = res.history;
            editor.hash = res.hash;
            editor.audit = [res.outcome.audit, ...editor.audit].slice(0, 100);
            toast(t('materials.downscaled', { count: res.resizedAssets.length }), 'ok');
          } catch (e) {
            if (e instanceof ApiError && e.busError) toast(i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn, 'error');
            else toast(t('editor.errorGeneric'), 'error');
          }
        }}>{t('materials.downscale')}</button>
      </div>
    </div>

    <section class="material-section" data-material-presets>
      <h4>{t('materials.presets')}</h4>
      <div class="preset-grid">
        {#each presets as preset}
          <button
            class="preset"
            data-material-preset={preset.name}
            title={t(('materials.preset.' + preset.name) as TextKey)}
            onclick={() => applyPreset(preset.name)}
          >
            <span class="swatch" style={swatchStyle(preset.params)}></span>
            <span>{t(('materials.preset.' + preset.name) as TextKey)}</span>
          </button>
        {/each}
      </div>
      <p class="muted small">{t('materials.paletteNote')}</p>
    </section>

    <section class="material-section" data-material-params>
      <h4>{t('materials.params')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('materials.albedo')}</span>
          <input type="color" value={hexPreview(mat.color)} oninput={(e) => setField('material', 'color', e.currentTarget.value)} />
        </label>
        <label class="field">
          <span>{t('materials.emissive')}</span>
          <input type="color" value={hexPreview(mat.emissive)} oninput={(e) => setField('material', 'emissive', e.currentTarget.value)} />
        </label>
        <label class="field">
          <span>{t('materials.roughness')}</span>
          <input type="number" min="0" max="1" step="0.02" value={num(mat.roughness, 0.6)} onchange={(e) => setField('material', 'roughness', numberInput(e))} />
        </label>
        <label class="field">
          <span>{t('materials.metallic')}</span>
          <input type="number" min="0" max="1" step="0.02" value={num(mat.metalness, 0.1)} onchange={(e) => setField('material', 'metalness', numberInput(e))} />
        </label>
        <label class="field">
          <span>{t('materials.emissiveStrength')}</span>
          <input type="number" min="0" max="10" step="0.1" value={num(mat.emissiveStrength, 0)} onchange={(e) => setField('material', 'emissiveStrength', numberInput(e))} />
        </label>
        <label class="field">
          <span>{t('materials.transparency')}</span>
          <input type="number" min="0" max="1" step="0.02" value={num(mat.transparency, 0)} onchange={(e) => setField('material', 'transparency', numberInput(e))} />
        </label>
        <label class="field">
          <span>{t('materials.uvScale')}</span>
          <input type="number" min="0.1" max="16" step="0.25" value={num(mat.uvScale, 1)} onchange={(e) => setField('material', 'uvScale', numberInput(e))} />
        </label>
        <label class="field">
          <span>{t('materials.uvOffsetX')}</span>
          <input type="number" step="0.1" value={num(Array.isArray(ext?.uvOffset) ? (ext?.uvOffset as number[])[0] : 0, 0)} onchange={(e) => {
            const arr = Array.isArray(ext?.uvOffset) ? [...(ext?.uvOffset as number[])] : [0, 0];
            arr[0] = numberInput(e);
            setField('materialExt', 'uvOffset', arr);
          }} />
        </label>
        <label class="field">
          <span>{t('materials.uvOffsetY')}</span>
          <input type="number" step="0.1" value={num(Array.isArray(ext?.uvOffset) ? (ext?.uvOffset as number[])[1] : 0, 0)} onchange={(e) => {
            const arr = Array.isArray(ext?.uvOffset) ? [...(ext?.uvOffset as number[])] : [0, 0];
            arr[1] = numberInput(e);
            setField('materialExt', 'uvOffset', arr);
          }} />
        </label>
        <label class="field">
          <span>{t('materials.parallax')}</span>
          <input type="number" min="0" max="0.1" step="0.005" value={num(ext?.parallaxDepth, 0)} onchange={(e) => setField('materialExt', 'parallaxDepth', numberInput(e))} />
        </label>
        <label class="field">
          <span>{t('materials.outlineColor')}</span>
          <input type="color" value={hexPreview(ext?.outlineColor ?? '#1b1b1b')} oninput={(e) => setField('materialExt', 'outlineColor', e.currentTarget.value)} />
        </label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" checked={Boolean(ext?.triplanar)} onchange={(e) => setField('materialExt', 'triplanar', e.currentTarget.checked)} /><span>{t('materials.triplanar')}</span></label>
        <label class="check-row"><input type="checkbox" checked={Boolean(ext?.toon)} onchange={(e) => setField('materialExt', 'toon', e.currentTarget.checked)} /><span>{t('materials.toon')}</span></label>
        <label class="check-row"><input type="checkbox" checked={Boolean(ext?.outline)} onchange={(e) => setField('materialExt', 'outline', e.currentTarget.checked)} /><span>{t('materials.outline')}</span></label>
      </div>
    </section>

    <section class="material-section" data-material-slots>
      <h4>{t('materials.textureSlots')}</h4>
      <p class="muted small">{t('materials.slotsHint')}</p>
      {#each slotDefs as [key, label]}
        <label class="field">
          <span>{t(label)}</span>
          <select value={textureSelectValue(key)} onchange={(e) => setTexture(key === 'textureAssetId' ? 'material' : 'materialExt', key, e.currentTarget.value)}>
            <option value="">{t('materials.noTexture')}</option>
            {#each textures as asset}
              <option value={asset.id}>{asset.originalName || asset.id} · {asset.licence}</option>
            {/each}
          </select>
        </label>
      {/each}
      <button class="ghost mini" onclick={() => toast(t('materials.browseHint'), 'info')}>{t('materials.cc0Browser')}</button>
    </section>

    <section class="material-section" data-material-library>
      <h4>{t('materials.library')}</h4>
      <div class="row-2">
        <label class="field"><span>{t('materials.nameFa')}</span><input type="text" bind:value={matNameFa} /></label>
        <label class="field"><span>{t('materials.nameEn')}</span><input type="text" bind:value={matNameEn} /></label>
        <label class="field"><span>{t('materials.variantId')}</span><input type="text" bind:value={variantId} /></label>
      </div>
      <div class="row-actions">
        <button class="primary mini" data-material-create onclick={createFromSelected}>{t('materials.create')}</button>
        <button class="ghost mini" data-material-copy onclick={() => {
          if (!node) return;
          copiedFrom = node.id;
          toast(t('materials.copied'), 'ok');
        }}>{t('materials.copy')}</button>
        <button class="ghost mini" data-material-paste disabled={!copiedFrom} onclick={async () => {
          if (!copiedFrom || !editor.selectedIds.length) return;
          const ok = await runCommands([{ type: 'copyMaterial', fromNodeId: copiedFrom, toNodeIds: [...editor.selectedIds] }]);
          if (ok) toast(t('materials.pasted'), 'ok');
        }}>{t('materials.paste')}</button>
      </div>
      {#if library.length === 0}
        <p class="muted small">{t('materials.noLibrary')}</p>
      {:else}
        {#each library as def (def.id)}
          <div class="lib-row">
            <span class="lib-name">{i18n.locale === 'fa' ? def.nameFa : def.nameEn}</span>
            <select bind:value={libraryVariant} aria-label={t('materials.variant')}>
              <option value="">{t('materials.base')}</option>
              {#each def.variants ?? [] as v}
                <option value={v.id}>{i18n.locale === 'fa' ? v.nameFa : v.nameEn}</option>
              {/each}
            </select>
            <button class="ghost mini" data-material-apply={def.id} onclick={() => applyLibrary(def, libraryVariant)}>{t('materials.apply')}</button>
            <button class="ghost mini" data-material-update={def.id} onclick={() => updateLibrary(def)}>{t('materials.update')}</button>
          </div>
        {/each}
      {/if}
    </section>

    <section class="material-section" data-material-extract>
      <h4>{t('materials.extractTitle')}</h4>
      <div class="row-actions">
        <select bind:value={extractAsset} aria-label={t('materials.modelAsset')}>
          <option value="">{t('materials.chooseModel')}</option>
          {#each (project?.assets ?? []).filter((a) => a.kind === 'model') as asset}
            <option value={asset.id}>{asset.originalName || asset.id}</option>
          {/each}
        </select>
        <button class="ghost mini" data-material-extract-btn disabled={!extractAsset} onclick={extractFromModel}>{t('materials.extract')}</button>
      </div>
    </section>

    {#if warnings.length}
      <section class="material-section warnings" data-material-warnings>
        {#each warnings.slice(0, 4) as w}
          <p class="small">{i18n.locale === 'fa' ? w.messageFa : w.messageEn}</p>
        {/each}
      </section>
    {/if}
  {/if}
</div>

<style>
  .material-panel { display: flex; flex-direction: column; gap: 10px; }
  .material-head { display: flex; gap: 10px; align-items: center; border: 1px solid var(--line); border-radius: 8px; padding: 8px; }
  .sphere-host { width: 140px; height: 140px; flex: 0 0 140px; border-radius: 8px; overflow: hidden; background: radial-gradient(circle at 50% 40%, var(--bg-elev), var(--bg)); }
  .material-meta { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .material-section { border: 1px solid var(--line); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; }
  .material-section h4 { margin: 0; font-size: 0.9rem; }
  .preset-grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; }
  .preset { display: flex; flex-direction: column; align-items: center; gap: 3px; padding: 4px; font-size: 0.7rem; background: transparent; border: 1px solid var(--line); border-radius: 6px; cursor: pointer; }
  .swatch { width: 34px; height: 34px; border-radius: 50%; display: block; }
  .checks { display: flex; flex-wrap: wrap; gap: 8px; }
  .check-row { display: flex; align-items: center; gap: 4px; font-size: 0.78rem; }
  .check-row input { width: auto; }
  .lib-row { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; font-size: 0.78rem; }
  .lib-name { flex: 1 1 80px; }
  .warnings { color: var(--warn, #ffb454); }
</style>
