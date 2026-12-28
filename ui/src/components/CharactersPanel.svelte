<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { CharacterDef, CharacterRigProfile, RigCheckReport, ValidationIssue } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived(project?.characters ?? { characters: [], rigProfiles: [] });
  const chars = $derived(cfg.characters ?? []);
  const profiles = $derived(cfg.rigProfiles ?? []);
  const charIssues = $derived(
    (editor.issues ?? []).filter((i: ValidationIssue) => i.code.startsWith('CHAR_'))
  );

  interface PresetTemplate {
    id: string;
    nameFa: string;
    nameEn: string;
    def: CharacterDef;
  }
  interface OutfitInfo {
    style: string;
    prefabId: string;
    nameFa: string;
    nameEn: string;
    parts: number;
  }
  interface ExpressionInfo {
    id: string;
    nameFa: string;
    nameEn: string;
  }
  interface BudgetInfo {
    preset: string;
    maxBones: number;
    maxTriangles: number;
    maxAnimatedCharacters: number;
  }
  interface CharactersLibrary {
    presets: PresetTemplate[];
    outfits: OutfitInfo[];
    expressions: ExpressionInfo[];
    budgets: BudgetInfo[];
    rigTemplates: CharacterRigProfile[];
  }
  interface ModelAssetRow {
    asset: { id: string; originalName: string; licence: string; hash: string };
    record?: {
      triangles: number;
      rigBones: number;
      weightsNormalized: boolean;
      modelDimensions: [number, number, number];
      animations: { name: string }[];
      displayName: string;
    } | null;
  }

  let library = $state<CharactersLibrary | null>(null);
  let selectedId = $state('');
  let modelAssets = $state<ModelAssetRow[]>([]);
  let budgetReport = $state<Record<string, unknown> | null>(null);

  let wizardAssetId = $state('');
  let wizardScale = $state(1);
  let wizardFacing = $state(0);
  let wizardProfileId = $state('');
  let rigReport = $state<RigCheckReport | null>(null);
  let rigBusy = $state(false);

  let profileDraft = $state<CharacterRigProfile | null>(null);
  let newBoneSrc = $state('');
  let newBoneDst = $state('');

  const selected = $derived(chars.find((c) => c.id === selectedId) ?? chars[0] ?? null);
  const presetInfo = $derived(
    library?.budgets.find((b) => b.preset === (project?.settings.preset ?? 'balanced'))
  );
  const colorways: { id: string; nameFa: string; nameEn: string; colors: Partial<CharacterDef['colors']> }[] = [
    { id: 'classic', nameFa: 'کلاسیک', nameEn: 'Classic', colors: {} },
    {
      id: 'forest',
      nameFa: 'جنگل',
      nameEn: 'Forest',
      colors: { primary: '#2e7d32', secondary: '#33691e', accent: '#ffca28', hair: '#4e342e' }
    },
    {
      id: 'royal',
      nameFa: 'سلطنتی',
      nameEn: 'Royal',
      colors: { primary: '#4527a0', secondary: '#283593', accent: '#ffd54f', skin: '#f1c27d' }
    },
    {
      id: 'ember',
      nameFa: 'آتشین',
      nameEn: 'Ember',
      colors: { primary: '#bf360c', secondary: '#4e342e', accent: '#ffab40', eye: '#ff5722', hair: '#212121' }
    },
    {
      id: 'frost',
      nameFa: 'یخی',
      nameEn: 'Frost',
      colors: { skin: '#d7ccc8', primary: '#4fc3f7', secondary: '#37474f', accent: '#e1f5fe', hair: '#cfd8dc', eye: '#0277bd' }
    }
  ];

  onMount(() => {
    void loadLibrary();
  });

  $effect(() => {
    const pid = editor.projectId;
    const hash = editor.hash;
    if (!pid) return;
    void hash;
    let cancelled = false;
    Promise.all([api.characters(pid), api.charactersBudgetReport(pid)])
      .then(([res, report]) => {
        if (cancelled) return;
        modelAssets = (res.modelAssets as ModelAssetRow[]) ?? [];
        budgetReport = report.report;
      })
      .catch(() => {
        if (!cancelled) {
          modelAssets = [];
          budgetReport = null;
        }
      });
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    if (!selectedId && chars.length) selectedId = chars[0].id;
    if (selectedId && !chars.some((c) => c.id === selectedId)) selectedId = chars[0]?.id ?? '';
  });

  async function loadLibrary() {
    try {
      library = (await api.charactersLibrary()) as unknown as CharactersLibrary;
      if (!wizardProfileId && library.rigTemplates?.length) {
        wizardProfileId = library.rigTemplates[0].id;
      }
    } catch {
      library = null;
    }
  }

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }

  function newId(prefix: string): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return `${prefix}-${crypto.randomUUID().slice(0, 8)}`;
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
  }

  function clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }

  async function createProcedural(presetId: string) {
    const preset = library?.presets.find((p) => p.id === presetId);
    if (!preset) return;
    const n = chars.length + 1;
    const def = clone(preset.def);
    def.id = newId('char');
    def.nodeId = newId('char-node');
    def.nameFa = `${preset.nameFa} ${localizedNumber(n)}`;
    def.nameEn = `${preset.nameEn} ${n}`;
    def.preset = presetId;
    def.kind = 'procedural';
    def.expression = 'neutral';
    const h = def.proportions.heightM;
    const idx = chars.length;
    const res = await runCommands([
      {
        type: 'createCharacter',
        character: def,
        position: [3 + idx * 1.8, Math.round((h / 2) * 100) / 100, 6]
      }
    ] as never);
    if (res) {
      selectedId = def.id;
      toast(t('characters.created'), 'ok');
      void refreshReport();
    }
  }

  async function patchSelected(patch: Partial<CharacterDef>, message?: string) {
    if (!selected) return;
    const next: CharacterDef = { ...clone(selected), ...patch };
    const ok = await runCommands([{ type: 'updateCharacter', character: next }] as never);
    if (ok) {
      if (message) toast(message, 'ok');
      void refreshReport();
    }
  }

  function applyColorway(cw: (typeof colorways)[number]) {
    if (!selected) return;
    const base = clone(library?.presets.find((p) => p.id === selected.preset)?.def.colors ?? selected.colors);
    const colors = { ...base, ...cw.colors };
    void patchSelected({ colorway: cw.id, colors });
  }

  async function refreshReport() {
    if (!editor.projectId) return;
    try {
      const res = await api.charactersBudgetReport(editor.projectId);
      budgetReport = res.report;
    } catch {
      /* ignore */
    }
  }

  async function runRigCheck() {
    if (!editor.projectId || rigBusy) return;
    rigBusy = true;
    try {
      const res = await api.characterRigCheck(editor.projectId, {
        assetId: wizardAssetId || undefined,
        scaleFactor: Number(wizardScale),
        facingDeg: Number(wizardFacing),
        profileId: wizardProfileId || undefined
      });
      rigReport = res.report;
      toast(res.report.ok ? t('characters.rigOk') : t('characters.rigFix'), res.report.ok ? 'ok' : 'info');
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      rigBusy = false;
    }
  }

  function applyRigSuggestions() {
    if (!rigReport) return;
    wizardScale = rigReport.suggestedScale;
    wizardFacing = rigReport.suggestedFacingDeg;
  }

  async function createImported() {
    if (!editor.projectId || !rigReport || !rigReport.ok || !wizardAssetId) return;
    const asset = modelAssets.find((m) => m.asset.id === wizardAssetId);
    if (!asset) return;
    const n = chars.length + 1;
    const profileId = wizardProfileId || '';
    const def: CharacterDef = {
      id: newId('char'),
      nameFa: `شخصیت واردشده ${localizedNumber(n)}`,
      nameEn: `Imported character ${n}`,
      nodeId: newId('char-node'),
      kind: 'imported',
      preset: 'hero',
      colorway: 'classic',
      outfitStyle: '',
      outfitPrefabId: '',
      sourceAssetId: wizardAssetId,
      rigProfileId: profileId,
      proportions: {
        heightM: rigReport.capsule.height,
        shoulderWidthM: 0.42,
        torsoScale: 1,
        headScale: 1,
        armLength: 1,
        legLength: 1,
        belly: 0
      },
      colors: {
        skin: '#e0ac69',
        primary: '#2f6f8f',
        secondary: '#37474f',
        accent: '#f2b134',
        hair: '#3b2a20',
        eye: '#1c1c1c'
      },
      capsule: rigReport.capsule,
      expression: 'neutral',
      measurements: {
        heightM: rigReport.capsule.height,
        triangles: asset.record?.triangles ?? 0,
        bones: asset.record?.rigBones ?? 0,
        weightsNormalized: asset.record?.weightsNormalized ?? true,
        facingDeg: Number(wizardFacing),
        scaleFactor: Number(wizardScale),
        testAnimation: (asset.record?.animations?.length ?? 0) > 0,
        weightedVertices: 0
      }
    };
    const idx = chars.length;
    const commands: Record<string, unknown>[] = [];
    if (profileId) {
      const list = clone(profiles);
      if (!list.some((p) => p.id === profileId)) {
        const tpl =
          library?.rigTemplates.find((p) => p.id === profileId) ??
          profiles.find((p) => p.id === profileId);
        if (tpl) {
          const copy = clone(tpl);
          copy.sourceAssetId = wizardAssetId;
          copy.heightM = def.capsule.height;
          copy.boneCount = def.measurements.bones;
          copy.triangles = def.measurements.triangles;
          copy.weightsNormalized = def.measurements.weightsNormalized;
          copy.facingDeg = def.measurements.facingDeg;
          copy.scaleFactor = def.measurements.scaleFactor;
          list.push(copy);
        }
      }
      commands.push({
        type: 'setCharacterConfig',
        characters: { ...clone(cfg), rigProfiles: list }
      });
    }
    commands.push({
      type: 'createCharacter',
      character: def,
      position: [3 + idx * 1.8, Math.round((def.capsule.height / 2) * 100) / 100, 7.5]
    });
    const res = await runCommands(commands as never);
    if (res) {
      selectedId = def.id;
      toast(t('characters.importedCreated'), 'ok');
      void refreshReport();
    }
  }

  function editProfile(p: CharacterRigProfile) {
    profileDraft = clone(p);
    newBoneSrc = '';
    newBoneDst = '';
  }

  async function saveProfile(useForSelected = false) {
    if (!profileDraft) return;
    const list = clone(profiles);
    const idx = list.findIndex((p) => p.id === profileDraft!.id);
    if (idx >= 0) list[idx] = clone(profileDraft);
    else list.push(clone(profileDraft));
    const commands: Record<string, unknown>[] = [
      { type: 'setCharacterConfig', characters: { ...clone(cfg), rigProfiles: list } }
    ];
    if (useForSelected && selected) {
      commands.push({ type: 'updateCharacter', character: { ...clone(selected), rigProfileId: profileDraft.id } });
    }
    const ok = await runCommands(commands as never);
    if (ok) toast(t('characters.profileSaved'), 'ok');
  }

  function addBuiltinProfile(template: CharacterRigProfile) {
    if (profiles.some((p) => p.id === template.id)) {
      editProfile(profiles.find((p) => p.id === template.id)!);
      return;
    }
    profileDraft = clone(template);
    toast(t('characters.profileDraft'), 'info');
  }

  function addBoneRow() {
    if (!profileDraft || !newBoneSrc.trim() || !newBoneDst.trim()) return;
    profileDraft = {
      ...profileDraft,
      boneMap: { ...profileDraft.boneMap, [newBoneSrc.trim()]: newBoneDst.trim() }
    };
    newBoneSrc = '';
    newBoneDst = '';
  }

  function removeBoneRow(src: string) {
    if (!profileDraft) return;
    const map = { ...profileDraft.boneMap };
    delete map[src];
    profileDraft = { ...profileDraft, boneMap: map };
  }

  function mappedTargets(p: CharacterRigProfile | null): Set<string> {
    if (!p) return new Set();
    return new Set(Object.values(p.boneMap ?? {}));
  }

  function hasBone(p: CharacterRigProfile | null, name: string): boolean {
    const targets = mappedTargets(p);
    for (const tName of targets) {
      if (tName === name || tName.endsWith(name)) return true;
    }
    return false;
  }

  function outfitName(style: string): string {
    const o = library?.outfits.find((x) => x.style === style);
    return o ? (i18n.locale === 'fa' ? o.nameFa : o.nameEn) : style;
  }
  function expressionName(id: string): string {
    const e = library?.expressions.find((x) => x.id === id);
    return e ? (i18n.locale === 'fa' ? e.nameFa : e.nameEn) : id;
  }
  function profileName(p: CharacterRigProfile): string {
    return i18n.locale === 'fa' ? p.nameFa : p.nameEn;
  }
  function clock(value: number): string {
    return localizedNumber(Number(Number(value).toFixed(2)));
  }
  const budgetRows = $derived(
    ((budgetReport?.characters as Array<Record<string, unknown>> | undefined) ?? []).filter(Boolean)
  );
</script>

<div class="char-panel" data-characters-panel>
  <p class="muted small">{t('characters.subtitle')}</p>
  {#if presetInfo}
    <p class="muted tiny" data-char-budget-note>
      {t('characters.budgetNote', {
        preset: t(('editor.preset.' + presetInfo.preset) as TextKey),
        bones: localizedNumber(presetInfo.maxBones),
        triangles: localizedNumber(presetInfo.maxTriangles)
      })}
    </p>
  {/if}

  <section class="char-section" data-char-create>
    <h4>{t('characters.createTitle')}</h4>
    <div class="row-actions">
      {#each library?.presets ?? [] as preset}
        <button class="primary mini" data-char-preset={preset.id} onclick={() => createProcedural(preset.id)}>
          + {i18n.locale === 'fa' ? preset.nameFa : preset.nameEn}
        </button>
      {/each}
    </div>
    <p class="muted tiny">{t('characters.createHint')}</p>
  </section>

  <section class="char-section" data-char-list>
    <h4>{t('characters.list')} <span class="num">{localizedNumber(chars.length)}</span></h4>
    {#if chars.length === 0}
      <p class="muted small">{t('characters.empty')}</p>
    {:else}
      <div class="row-actions">
        {#each chars as c}
          <button class="chip" class:active={selected?.id === c.id} data-char-item={c.id} onclick={() => (selectedId = c.id)}>
            {i18n.locale === 'fa' ? c.nameFa : c.nameEn}
            <span class="muted tiny">{c.preset} · {c.kind === 'imported' ? t('characters.kindImported') : t('characters.kindProcedural')}</span>
          </button>
        {/each}
      </div>
    {/if}
  </section>

  {#if selected}
    <section class="char-section" data-char-selected={selected.id}>
      <h4>{t('characters.editor')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('characters.nameFa')}</span><input value={selected.nameFa} onchange={(e) => patchSelected({ nameFa: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('characters.nameEn')}</span><input value={selected.nameEn} onchange={(e) => patchSelected({ nameEn: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('characters.nodeId')}</span><input value={selected.nodeId} disabled /></label>
        <label class="field"><span>{t('characters.preset')}</span><input value={selected.preset} disabled /></label>
      </div>

      {#if selected.kind === 'procedural'}
        <div class="sub-box">
          <strong class="small">{t('characters.outfit')}</strong>
          <div class="row-actions">
            {#each library?.outfits ?? [] as o}
              <button class="chip" class:active={selected.outfitStyle === o.style} data-char-outfit={o.style} onclick={() => patchSelected({ outfitStyle: o.style }, t('characters.outfitChanged'))}>
                {i18n.locale === 'fa' ? o.nameFa : o.nameEn}
              </button>
            {/each}
          </div>
          <p class="muted tiny">{t('characters.outfitHint', { prefab: selected.outfitPrefabId })}</p>
        </div>

        <div class="sub-box">
          <strong class="small">{t('characters.colorway')}</strong>
          <div class="row-actions">
            {#each colorways as cw}
              <button class="chip" class:active={selected.colorway === cw.id} data-char-colorway={cw.id} onclick={() => applyColorway(cw)}>
                {i18n.locale === 'fa' ? cw.nameFa : cw.nameEn}
              </button>
            {/each}
          </div>
          <div class="color-grid">
            {#each [['skin', 'skin'], ['primary', 'primary'], ['secondary', 'secondary'], ['accent', 'accent'], ['hair', 'hair'], ['eye', 'eye']] as [key, label]}
              <label class="field color-field">
                <span>{t(('characters.color.' + label) as TextKey)}</span>
                <input
                  type="color"
                  data-char-color={key}
                  value={selected.colors[key as keyof CharacterDef['colors']]}
                  onchange={(e) => patchSelected({ colors: { ...selected.colors, [key]: e.currentTarget.value } })}
                />
              </label>
            {/each}
          </div>
        </div>

        <div class="sub-box">
          <strong class="small">{t('characters.proportions')}</strong>
          {#each [
            ['heightM', 0.8, 2.4, 0.02],
            ['shoulderWidthM', 0.2, 0.9, 0.01],
            ['torsoScale', 0.6, 1.6, 0.02],
            ['headScale', 0.6, 1.6, 0.02],
            ['armLength', 0.6, 1.6, 0.02],
            ['legLength', 0.6, 1.6, 0.02],
            ['belly', -0.3, 0.6, 0.02]
          ] as [key, min, max, step]}
            <label class="range-row">
              <span>{t(('characters.prop.' + key) as TextKey)} <em class="num">{clock(Number(selected.proportions[key as keyof CharacterDef['proportions']]))}</em></span>
              <input
                type="range"
                data-char-proportion={key}
                min={min}
                max={max}
                step={step}
                value={selected.proportions[key as keyof CharacterDef['proportions']]}
                onchange={(e) => patchSelected({ proportions: { ...selected.proportions, [key]: Number(e.currentTarget.value) } })}
              />
            </label>
          {/each}
        </div>
      {:else}
        <div class="sub-box">
          <strong class="small">{t('characters.importedSource')}</strong>
          <p class="small">{selected.sourceAssetId ?? '—'}</p>
          <p class="muted tiny">{t('characters.importedHint')}</p>
        </div>
      {/if}

      <div class="grid-2">
        <label class="field">
          <span>{t('characters.expression')}</span>
          <select data-char-expression value={selected.expression} onchange={(e) => patchSelected({ expression: e.currentTarget.value }, t('characters.expressionSaved'))}>
            {#each library?.expressions ?? [] as ex}
              <option value={ex.id}>{i18n.locale === 'fa' ? ex.nameFa : ex.nameEn}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>{t('characters.rigProfile')}</span>
          <select value={selected.rigProfileId} onchange={(e) => patchSelected({ rigProfileId: e.currentTarget.value })}>
            <option value="">—</option>
            {#each profiles as p}<option value={p.id}>{profileName(p)}</option>{/each}
          </select>
        </label>
      </div>
      <p class="muted tiny">{t('characters.faceStub')}</p>

      <div class="measure-grid" data-char-measurements>
        <div><span>{t('characters.mHeight')}</span><strong class="num">{clock(selected.capsule.height)} m</strong></div>
        <div><span>{t('characters.mCapsule')}</span><strong class="num">r {clock(selected.capsule.radius)} · h {clock(selected.capsule.height)}</strong></div>
        <div><span>{t('characters.mCamera')}</span><strong class="num">{clock(selected.capsule.cameraHeight)} m</strong></div>
        <div><span>{t('characters.mFoot')}</span><strong class="num">{clock(selected.capsule.footOffset)} m</strong></div>
        <div><span>{t('characters.mTriangles')}</span><strong class="num">{localizedNumber(selected.measurements.triangles)}</strong></div>
        <div><span>{t('characters.mBones')}</span><strong class="num">{localizedNumber(selected.measurements.bones)}</strong></div>
        <div><span>{t('characters.mWeights')}</span><strong class={selected.measurements.weightsNormalized ? 'ok' : 'warn'}>{selected.measurements.weightsNormalized ? t('characters.normalized') : t('characters.notNormalized')}</strong></div>
        <div><span>{t('characters.mTestAnim')}</span><strong class={selected.measurements.testAnimation ? 'ok' : 'warn'}>{selected.measurements.testAnimation ? t('characters.yes') : t('characters.no')}</strong></div>
      </div>
    </section>
  {/if}

  <section class="char-section" data-char-import>
    <h4>{t('characters.wizardTitle')}</h4>
    <p class="muted tiny">{t('characters.wizardHint')}</p>
    {#if modelAssets.length === 0}
      <p class="muted small">{t('characters.wizardNoAssets')}</p>
    {:else}
      <div class="grid-2">
        <label class="field">
          <span>{t('characters.wizardAsset')}</span>
          <select data-char-asset-select value={wizardAssetId} onchange={(e) => { wizardAssetId = e.currentTarget.value; rigReport = null; }}>
            <option value="">—</option>
            {#each modelAssets as m}
              <option value={m.asset.id}>{m.record?.displayName || m.asset.originalName || m.asset.id}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>{t('characters.wizardProfile')}</span>
          <select value={wizardProfileId} onchange={(e) => (wizardProfileId = e.currentTarget.value)}>
            <option value="">—</option>
            {#each [...profiles, ...(library?.rigTemplates ?? [])] as p}
              <option value={p.id}>{profileName(p)}</option>
            {/each}
          </select>
        </label>
        <label class="field">
          <span>{t('characters.wizardScale')}</span>
          <input type="number" min="0.001" max="1000" step="0.01" data-char-scale value={wizardScale} onchange={(e) => (wizardScale = Number(e.currentTarget.value))} />
        </label>
        <label class="field">
          <span>{t('characters.wizardFacing')}</span>
          <select data-char-facing value={wizardFacing} onchange={(e) => (wizardFacing = Number(e.currentTarget.value))}>
            <option value="0">0°</option>
            <option value="90">90°</option>
            <option value="180">180°</option>
            <option value="270">270°</option>
          </select>
        </label>
      </div>
      <div class="row-actions">
        <button class="primary mini" data-char-rig-check disabled={rigBusy} onclick={runRigCheck}>{t('characters.rigCheck')}</button>
        {#if rigReport}
          <button class="ghost mini" data-char-apply-suggest onclick={applyRigSuggestions}>{t('characters.applySuggest')}</button>
          <button class="primary mini" data-char-create-imported disabled={!rigReport.ok || !wizardAssetId} onclick={createImported}>{t('characters.createImported')}</button>
        {/if}
      </div>
      {#if rigReport}
        <div class="sub-box" data-char-rig-report>
          <strong class="small" class:ok={rigReport.ok} class:warn={!rigReport.ok}>
            {rigReport.ok ? t('characters.rigOk') : t('characters.rigFix')}
          </strong>
          {#each rigReport.checks as check}
            <div class="check-row" data-rig-check={check.id}>
              <span class={check.ok ? 'ok' : check.severity === 'error' ? 'warn' : 'note'}>{check.ok ? '✓' : check.severity === 'error' ? '✕' : '!'}</span>
              <span class="small">{i18n.locale === 'fa' ? check.messageFa : check.messageEn}</span>
            </div>
          {/each}
          <p class="muted tiny">
            {t('characters.capsuleFitted', {
              radius: clock(rigReport.capsule.radius),
              height: clock(rigReport.capsule.height),
              camera: clock(rigReport.capsule.cameraHeight)
            })}
          </p>
        </div>
      {/if}
    {/if}
  </section>

  <section class="char-section" data-char-profiles>
    <h4>{t('characters.profilesTitle')}</h4>
    <div class="row-actions">
      {#each profiles as p}
        <button class="chip" class:active={profileDraft?.id === p.id} data-char-profile={p.id} onclick={() => editProfile(p)}>
          {profileName(p)}
          <span class="muted tiny">{localizedNumber(Object.keys(p.boneMap).length)} {t('characters.bones')}</span>
        </button>
      {/each}
    </div>
    <div class="row-actions">
      {#each library?.rigTemplates ?? [] as tpl}
        <button class="ghost mini" data-char-profile-template={tpl.id} onclick={() => addBuiltinProfile(tpl)}>+ {profileName(tpl)}</button>
      {/each}
    </div>
    {#if profileDraft}
      <div class="grid-2">
        <label class="field"><span>{t('characters.profileNameFa')}</span><input value={profileDraft.nameFa} onchange={(e) => (profileDraft = { ...profileDraft!, nameFa: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('characters.profileNameEn')}</span><input value={profileDraft.nameEn} onchange={(e) => (profileDraft = { ...profileDraft!, nameEn: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('characters.profileHeight')}</span><input type="number" min="0.4" max="4" step="0.01" value={profileDraft.heightM} onchange={(e) => (profileDraft = { ...profileDraft!, heightM: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('characters.profileFacing')}</span><input type="number" min="-180" max="180" step="90" value={profileDraft.facingDeg} onchange={(e) => (profileDraft = { ...profileDraft!, facingDeg: Number(e.currentTarget.value) })} /></label>
      </div>
      <div class="skeleton-wrap">
        <svg viewBox="0 0 120 170" class="skeleton" data-skeleton-overlay role="img" aria-label={t('characters.skeletonOverlay')}>
          <circle cx="60" cy="24" r="14" class={hasBone(profileDraft, 'Head') ? 'on' : 'off'} />
          <line x1="60" y1="38" x2="60" y2="88" class={hasBone(profileDraft, 'Spine') ? 'on' : 'off'} />
          <line x1="60" y1="52" x2="30" y2="66" class={hasBone(profileDraft, 'LeftUpperArm') ? 'on' : 'off'} />
          <line x1="30" y1="66" x2="18" y2="92" class={hasBone(profileDraft, 'LeftLowerArm') ? 'on' : 'off'} />
          <line x1="60" y1="52" x2="90" y2="66" class={hasBone(profileDraft, 'RightUpperArm') ? 'on' : 'off'} />
          <line x1="90" y1="66" x2="102" y2="92" class={hasBone(profileDraft, 'RightLowerArm') ? 'on' : 'off'} />
          <line x1="60" y1="88" x2="44" y2="118" class={hasBone(profileDraft, 'LeftUpperLeg') ? 'on' : 'off'} />
          <line x1="44" y1="118" x2="42" y2="150" class={hasBone(profileDraft, 'LeftLowerLeg') ? 'on' : 'off'} />
          <line x1="60" y1="88" x2="76" y2="118" class={hasBone(profileDraft, 'RightUpperLeg') ? 'on' : 'off'} />
          <line x1="76" y1="118" x2="78" y2="150" class={hasBone(profileDraft, 'RightLowerLeg') ? 'on' : 'off'} />
          <circle cx="44" cy="118" r="4" class={hasBone(profileDraft, 'LeftUpperLeg') ? 'on' : 'off'} />
          <circle cx="76" cy="118" r="4" class={hasBone(profileDraft, 'RightUpperLeg') ? 'on' : 'off'} />
          <circle cx="30" cy="66" r="4" class={hasBone(profileDraft, 'LeftUpperArm') ? 'on' : 'off'} />
          <circle cx="90" cy="66" r="4" class={hasBone(profileDraft, 'RightUpperArm') ? 'on' : 'off'} />
        </svg>
        <div class="bone-list">
          {#each Object.entries(profileDraft.boneMap) as [src, dst]}
            <div class="bone-row num">
              <span dir="ltr">{src} → {dst}</span>
              <button class="mini ghost" onclick={() => removeBoneRow(src)}>×</button>
            </div>
          {/each}
        </div>
      </div>
      <div class="row-actions">
        <input placeholder={t('characters.boneSrc')} bind:value={newBoneSrc} data-char-bone-src />
        <input placeholder={t('characters.boneDst')} bind:value={newBoneDst} data-char-bone-dst />
        <button class="ghost mini" onclick={addBoneRow}>{t('characters.addBone')}</button>
      </div>
      <div class="row-actions">
        <button class="primary mini" data-char-profile-save onclick={() => saveProfile(false)}>{t('characters.saveProfile')}</button>
        {#if selected}
          <button class="ghost mini" data-char-profile-use onclick={() => saveProfile(true)}>{t('characters.saveAndUse')}</button>
        {/if}
      </div>
      <p class="muted tiny">{t('characters.skeletonHint', { count: localizedNumber(Object.keys(profileDraft.boneMap).length) })}</p>
    {/if}
  </section>

  <section class="char-section" data-char-budget>
    <h4>{t('characters.budgetTitle')}</h4>
    {#if budgetReport}
      <p class="small">
        {t('characters.budgetSummary', {
          preset: t(('editor.preset.' + (budgetReport.preset as string)) as TextKey),
          bones: localizedNumber(Number(budgetReport.maxBonesPerCharacter)),
          triangles: localizedNumber(Number(budgetReport.maxTrianglesPerCharacter))
        })}
      </p>
      {#if budgetRows.length === 0}
        <p class="muted small">{t('characters.budgetEmpty')}</p>
      {:else}
        {#each budgetRows as row}
          <div class="budget-row" class:over={Boolean(row.overBudget)}>
            <span>{String(i18n.locale === 'fa' ? row.nameFa : row.nameEn)}</span>
            <span class="num">{localizedNumber(Number(row.bones))} / {localizedNumber(Number(row.maxBones))} {t('characters.bones')}</span>
            <span class="num">{localizedNumber(Number(row.triangles))} / {localizedNumber(Number(row.maxTriangles))} △</span>
          </div>
        {/each}
      {/if}
    {:else}
      <p class="muted small">—</p>
    {/if}
  </section>

  <section class="char-section" data-char-issues>
    <h4>{t('characters.issues')}</h4>
    {#if charIssues.length === 0}
      <p class="ok small">{t('characters.noIssues')}</p>
    {:else}
      {#each charIssues.slice(0, 8) as issue}
        <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-char-issue={issue.code}>
          {i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}
        </p>
      {/each}
    {/if}
    <p class="muted tiny">{t('characters.gateNote')}</p>
  </section>
</div>

<style>
  .char-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .char-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .char-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .chip { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 4px 8px; border: 1px solid var(--line); border-radius: 7px; background: transparent; color: inherit; cursor: pointer; font-size: 0.78rem; }
  .chip.active { border-color: var(--accent); }
  .sub-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .color-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 5px; }
  .color-field input[type='color'] { height: 26px; padding: 1px; }
  .range-row { display: flex; flex-direction: column; gap: 2px; font-size: 0.72rem; color: var(--muted); }
  .range-row em { font-style: normal; color: inherit; }
  .measure-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; font-size: 0.72rem; }
  .measure-grid > div { border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 1px; }
  .measure-grid span { color: var(--muted); font-size: 0.64rem; }
  .check-row { display: flex; align-items: flex-start; gap: 5px; font-size: 0.72rem; }
  .skeleton-wrap { display: grid; grid-template-columns: 130px 1fr; gap: 8px; align-items: start; }
  .skeleton { width: 120px; height: 170px; background: color-mix(in srgb, var(--accent) 5%, transparent); border: 1px solid var(--line); border-radius: 6px; }
  .skeleton line { stroke-width: 3; stroke-linecap: round; }
  .skeleton line.on { stroke: var(--accent); }
  .skeleton line.off { stroke: var(--line); stroke-dasharray: 4 4; }
  .skeleton circle { fill: var(--panel); stroke-width: 2.5; }
  .skeleton circle.on { stroke: var(--accent); }
  .skeleton circle.off { stroke: var(--muted); stroke-dasharray: 3 3; }
  .bone-list { max-height: 170px; overflow: auto; display: flex; flex-direction: column; gap: 3px; }
  .bone-row { display: flex; justify-content: space-between; align-items: center; gap: 5px; font-size: 0.72rem; }
  .budget-row { display: grid; grid-template-columns: 1fr auto auto; gap: 6px; align-items: center; font-size: 0.74rem; padding: 3px 5px; border-radius: 5px; border: 1px solid var(--line); }
  .budget-row.over { border-color: var(--warn, #ffb454); }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .note { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  input[type='range'] { width: 100%; }
</style>
