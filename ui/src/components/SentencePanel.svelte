<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { BehaviorDef, CardDef } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  const project = $derived(editor.project);

  interface SlotDef {
    id: string;
    kind: string;
    required: boolean;
    default: unknown;
    labelFa: string;
    labelEn: string;
    placeholderFa: string;
    placeholderEn: string;
    min?: number;
    max?: number;
    unitFa?: string;
    unitEn?: string;
    options?: string[];
  }
  interface TemplateDef {
    id: string;
    recipeId?: string | null;
    nameFa: string;
    nameEn: string;
    descriptionFa: string;
    descriptionEn: string;
    patternFa: string;
    patternEn: string;
    keywordsFa: string[];
    keywordsEn: string[];
    targetSlot: string;
    cardKind: string;
    slots: SlotDef[];
    cards: CardDef[];
  }
  interface CardTypeLite {
    cardType: string;
    role: string;
    nameFa: string;
    nameEn: string;
    icon: string;
  }
  interface Analysis {
    behaviorId: string;
    targetNodeId: string;
    templateId?: string | null;
    matched: boolean;
    slots: Record<string, unknown>;
    sentenceFa: string;
    sentenceEn: string;
    cards: CardDef[];
  }

  let templates = $state<TemplateDef[]>([]);
  let cardTypes = $state<Record<string, CardTypeLite>>({});
  let analyses = $state<Analysis[]>([]);
  let selectedId = $state('');
  let draftSlots = $state<Record<string, unknown>>({});
  let editingBehaviorId = $state('');
  let faDigits = $state(true);
  let searchQuery = $state('');
  let searchResults = $state<TemplateDef[] | null>(null);
  let slotSearch = $state<Record<string, string>>({});
  let busy = $state(false);

  const selected = $derived(templates.find((x) => x.id === selectedId) ?? null);
  const entities = $derived(scene?.nodes ?? []);
  const audioAssets = $derived((project?.assets ?? []).filter((a) => a.kind === 'audio'));
  const animationAssets = $derived((project?.assets ?? []).filter((a) => a.kind === 'animation'));
  const variables = $derived.by(() => {
    const set = new Set<string>(['state', 'score', 'coins']);
    for (const a of analyses) {
      for (const v of Object.values(a.slots)) {
        if (typeof v === 'string' && /^[A-Za-z_][A-Za-z0-9_]*$/.test(v)) set.add(v);
      }
    }
    return Array.from(set);
  });
  const listedTemplates = $derived(searchResults ?? templates);
  const existingSentences = $derived(analyses);

  function newId(): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return crypto.randomUUID();
    return `s-${Math.random().toString(36).slice(2, 10)}`;
  }
  function faDigitize(s: string): string {
    return s.replace(/[0-9]/g, (d) => '۰۱۲۳۴۵۶۷۸۹'[Number(d)]);
  }
  function formatNumber(n: number, fa: boolean): string {
    const raw = Number.isInteger(n) ? String(n) : String(Number(n.toFixed(2)));
    return fa ? faDigitize(raw) : raw;
  }
  function displaySlotValue(def: SlotDef, value: unknown, locale: string): string {
    if (def.kind === 'entity_ref') {
      const id = String(value ?? '');
      const node = entities.find((n) => n.id === id);
      return node ? node.name : id ? id.slice(0, 8) : '؟';
    }
    if (def.kind === 'sound') {
      const id = String(value ?? '');
      const asset = audioAssets.find((a) => a.id === id);
      return asset ? asset.originalName || asset.id : '؟';
    }
    if (def.kind === 'number') {
      const n = Number(value ?? 0);
      return formatNumber(Number.isFinite(n) ? n : 0, locale === 'fa' && faDigits);
    }
    if (def.kind === 'bool') {
      const b = Boolean(value);
      if (locale === 'fa') return b ? 'بله' : 'خیر';
      return b ? 'yes' : 'no';
    }
    return String(value ?? '');
  }
  function renderLocal(template: TemplateDef, slots: Record<string, unknown>, locale: string): string {
    let out = locale === 'fa' ? template.patternFa : template.patternEn;
    for (const def of template.slots) {
      const token = `{${def.id}}`;
      const value = slots[def.id] ?? def.default;
      out = out.split(token).join(displaySlotValue(def, value, locale));
    }
    return out;
  }
  const previewFa = $derived(selected ? renderLocal(selected, draftSlots, 'fa') : '');
  const previewEn = $derived(selected ? renderLocal(selected, draftSlots, 'en') : '');
  const previewCards = $derived.by((): CardDef[] => {
    if (!selected) return [];
    if (editingBehaviorId) {
      const existing = analyses.find((a) => a.behaviorId === editingBehaviorId);
      if (existing && existing.matched) return existing.cards;
    }
    return selected.cards.map((c, i) => {
      const params: Record<string, unknown> = {};
      for (const [k, v] of Object.entries(c.params ?? {})) {
        if (typeof v === 'string' && v.startsWith('{') && v.endsWith('}')) {
          const key = v.slice(1, -1);
          params[k] = draftSlots[key] ?? selected.slots.find((s) => s.id === key)?.default ?? v;
        } else {
          params[k] = v;
        }
      }
      return { ...c, id: c.id || `preview-${i}`, params };
    });
  });

  onMount(() => {
    void loadCatalogue();
  });

  $effect(() => {
    const pid = editor.projectId;
    const hash = editor.hash;
    if (pid) {
      void hash;
      void loadAnalysis();
    }
  });

  async function loadCatalogue() {
    try {
      const [catRes, cardRes] = await Promise.all([
        fetch('/api/sentences/catalogue'),
        fetch('/api/cards/library')
      ]);
      const cat = await catRes.json();
      const cards = await cardRes.json();
      templates = cat.templates ?? [];
      const map: Record<string, CardTypeLite> = {};
      for (const c of cards.library ?? []) map[c.cardType] = c;
      cardTypes = map;
    } catch {
      templates = [];
    }
  }
  async function loadAnalysis() {
    if (!editor.projectId) return;
    try {
      const res = await fetch(`/api/projects/${editor.projectId}/sentences`);
      const data = await res.json();
      analyses = data.sentences ?? [];
    } catch {
      analyses = [];
    }
  }

  function initSlots(template: TemplateDef, base?: Record<string, unknown>) {
    const next: Record<string, unknown> = {};
    for (const def of template.slots) {
      let value = base && def.id in base ? base[def.id] : def.default;
      if (def.kind === 'entity_ref') {
        let id = String(value ?? '');
        if (!id || !entities.some((n) => n.id === id)) {
          id = entities[0]?.id ?? '';
        }
        value = id;
      } else if (def.kind === 'sound') {
        let id = String(value ?? '');
        if (!id || !audioAssets.some((a) => a.id === id)) {
          id = audioAssets[0]?.id ?? '';
        }
        value = id;
      } else if (def.kind === 'number') {
        const n = Number(value);
        const min = def.min ?? -Infinity;
        const max = def.max ?? Infinity;
        value = Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : Number(def.default ?? 0);
      } else if (def.kind === 'text' || def.kind === 'animation' || def.kind === 'variable') {
        value = String(value ?? '');
      }
      next[def.id] = value;
    }
    draftSlots = next;
    slotSearch = {};
  }

  function selectTemplate(template: TemplateDef) {
    selectedId = template.id;
    editingBehaviorId = '';
    initSlots(template);
  }

  function selectExisting(a: Analysis) {
    if (!a.templateId) {
      selectTemplate(templates[0] ?? (null as never));
      toast(t('sentences.customSelected'), 'info');
      return;
    }
    const template = templates.find((x) => x.id === a.templateId);
    if (!template) return;
    selectedId = template.id;
    editingBehaviorId = a.behaviorId;
    initSlots(template, a.slots);
  }

  function setSlot(def: SlotDef, raw: unknown) {
    let value = raw;
    if (def.kind === 'number') {
      const n = Number(raw);
      const min = def.min ?? -Infinity;
      const max = def.max ?? Infinity;
      value = Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : Number(def.default ?? 0);
    }
    draftSlots = { ...draftSlots, [def.id]: value };
  }

  async function onSearch() {
    const q = searchQuery.trim();
    if (!q) {
      searchResults = null;
      return;
    }
    try {
      const res = await fetch(`/api/sentences/search?q=${encodeURIComponent(q)}`);
      const data = await res.json();
      searchResults = data.results ?? [];
    } catch {
      searchResults = [];
    }
  }

  async function saveSentence() {
    if (!selected || busy) return;
    for (const def of selected.slots) {
      if (def.required && (draftSlots[def.id] === undefined || draftSlots[def.id] === '')) {
        toast(`${t('sentences.slotEmpty')} (${i18n.locale === 'fa' ? def.labelFa : def.labelEn})`, 'error');
        return;
      }
    }
    busy = true;
    try {
      const ok = editingBehaviorId
        ? await runCommands([
            { type: 'setSentence', behaviorId: editingBehaviorId, templateId: selected.id, slots: draftSlots }
          ])
        : await runCommands([
            { type: 'insertSentence', templateId: selected.id, slots: draftSlots, seed: newId() }
          ]);
      if (ok) toast(t(editingBehaviorId ? 'sentences.updated' : 'sentences.saved'), 'ok');
    } finally {
      busy = false;
    }
  }

  function filteredEntities(slotId: string) {
    const q = (slotSearch[slotId] ?? '').trim().toLowerCase();
    if (!q) return entities;
    return entities.filter((n) => n.name.toLowerCase().includes(q) || n.id.toLowerCase().includes(q));
  }
  function filteredAudio(slotId: string) {
    const q = (slotSearch[slotId] ?? '').trim().toLowerCase();
    if (!q) return audioAssets;
    return audioAssets.filter((a) => (a.originalName || a.id).toLowerCase().includes(q) || a.id.toLowerCase().includes(q));
  }
  function cardTypeName(cardType: string): string {
    const def = cardTypes[cardType];
    if (!def) return cardType;
    return i18n.locale === 'fa' ? def.nameFa : def.nameEn;
  }
  function cardTypeIcon(cardType: string): string {
    return cardTypes[cardType]?.icon ?? '•';
  }
  function slotIdSafe(id: string): string {
    return `sentence-slot-${id}`;
  }
  function unitOf(def: SlotDef): string {
    return i18n.locale === 'fa' ? def.unitFa ?? '' : def.unitEn ?? '';
  }
</script>

<div class="panel-body sentence-panel" data-sentence-panel>
  <header class="sentence-head">
    <h3>{t('sentences.title')}</h3>
    <p class="muted small">{t('sentences.subtitle')}</p>
  </header>

  <section class="onboarding-card" data-sentence-onboarding>
    <h4>{t('sentences.onboardingTitle')}</h4>
    <ol>
      <li>{t('sentences.step1')}</li>
      <li>{t('sentences.step2')}</li>
      <li>{t('sentences.step3')}</li>
    </ol>
    <button class="primary mini" data-sentence-start onclick={() => { const c = templates.find((x) => x.id === 'collect_coin'); if (c) selectTemplate(c); }}>
      {t('sentences.onboardingStart')}
    </button>
    <p class="muted tiny">{t('sentences.keyboardHint')}</p>
  </section>

  <label class="field">
    <span>{t('sentences.searchPlaceholder')}</span>
    <input
      type="search"
      data-sentence-search
      placeholder={t('sentences.searchPlaceholder')}
      value={searchQuery}
      oninput={(e) => { searchQuery = e.currentTarget.value; void onSearch(); }}
    />
  </label>
  {#if searchResults}
    <p class="muted tiny" data-sentence-search-count>{t('sentences.searchResults')}: {localizedNumber(searchResults.length)}</p>
  {/if}

  <section class="sentence-section">
    <h4>{t('sentences.templatesTitle')}</h4>
    {#if listedTemplates.length === 0}
      <p class="muted small">{t('sentences.noResults')}</p>
    {/if}
    <div class="template-grid" data-sentence-templates>
      {#each listedTemplates as tpl}
        <button
          class="template-card"
          class:active={selectedId === tpl.id}
          data-sentence-template={tpl.id}
          onclick={() => selectTemplate(tpl)}
          title={i18n.locale === 'fa' ? tpl.descriptionFa : tpl.descriptionEn}
        >
          <strong>{i18n.locale === 'fa' ? tpl.nameFa : tpl.nameEn}</strong>
          <span class="muted tiny">{i18n.locale === 'fa' ? tpl.descriptionFa : tpl.descriptionEn}</span>
        </button>
      {/each}
    </div>
  </section>

  {#if selected}
    <div class="builder-grid">
      <section class="sentence-section">
        <h4>{t('sentences.slotsTitle')} · {i18n.locale === 'fa' ? selected.nameFa : selected.nameEn}</h4>
        {#each selected.slots as def}
          <div class="slot-row" data-sentence-slot={def.id} data-slot-kind={def.kind}>
            <label class="field" for={slotIdSafe(def.id)}>
              <span>{i18n.locale === 'fa' ? def.labelFa : def.labelEn} {#if unitOf(def)}<em class="unit">({unitOf(def)})</em>{/if}</span>
              {#if def.kind === 'entity_ref'}
                <input
                  type="search"
                  placeholder={t('sentences.entitySearch')}
                  value={slotSearch[def.id] ?? ''}
                  oninput={(e) => (slotSearch = { ...slotSearch, [def.id]: e.currentTarget.value })}
                  aria-label={`${t('sentences.entitySearch')} ${i18n.locale === 'fa' ? def.labelFa : def.labelEn}`}
                />
                <select id={slotIdSafe(def.id)} value={String(draftSlots[def.id] ?? '')} onchange={(e) => setSlot(def, e.currentTarget.value)}>
                  {#if filteredEntities(def.id).length === 0}
                    <option value="">{t('sentences.pickEntity')}</option>
                  {/if}
                  {#each filteredEntities(def.id) as n}
                    <option value={n.id}>◈ {n.name}</option>
                  {/each}
                </select>
              {:else if def.kind === 'sound'}
                <input
                  type="search"
                  placeholder={t('sentences.soundSearch')}
                  value={slotSearch[def.id] ?? ''}
                  oninput={(e) => (slotSearch = { ...slotSearch, [def.id]: e.currentTarget.value })}
                  aria-label={`${t('sentences.soundSearch')} ${i18n.locale === 'fa' ? def.labelFa : def.labelEn}`}
                />
                {#if audioAssets.length === 0}
                  <p class="warning-line small">{t('sentences.noAudio')}</p>
                  <select id={slotIdSafe(def.id)} disabled><option value="">{t('sentences.pickSound')}</option></select>
                {:else}
                  <select id={slotIdSafe(def.id)} value={String(draftSlots[def.id] ?? '')} onchange={(e) => setSlot(def, e.currentTarget.value)}>
                    {#each filteredAudio(def.id) as a}
                      <option value={a.id}>♪ {a.originalName || a.id}</option>
                    {/each}
                  </select>
                {/if}
              {:else if def.kind === 'number'}
                <input
                  id={slotIdSafe(def.id)}
                  type="number"
                  min={def.min}
                  max={def.max}
                  step="any"
                  value={Number(draftSlots[def.id] ?? def.default ?? 0)}
                  oninput={(e) => setSlot(def, e.currentTarget.value)}
                />
              {:else if def.kind === 'bool'}
                <input id={slotIdSafe(def.id)} type="checkbox" checked={Boolean(draftSlots[def.id])} onchange={(e) => setSlot(def, e.currentTarget.checked)} />
              {:else if def.kind === 'enum'}
                <select id={slotIdSafe(def.id)} value={String(draftSlots[def.id] ?? '')} onchange={(e) => setSlot(def, e.currentTarget.value)}>
                  {#each def.options ?? [] as opt}
                    <option value={opt}>{opt}</option>
                  {/each}
                </select>
              {:else if def.kind === 'animation'}
                <input
                  id={slotIdSafe(def.id)}
                  type="text"
                  list="sentence-animations"
                  value={String(draftSlots[def.id] ?? '')}
                  oninput={(e) => setSlot(def, e.currentTarget.value)}
                />
              {:else if def.kind === 'variable'}
                <input
                  id={slotIdSafe(def.id)}
                  type="text"
                  list="sentence-variables"
                  dir="ltr"
                  value={String(draftSlots[def.id] ?? '')}
                  oninput={(e) => setSlot(def, e.currentTarget.value)}
                />
              {:else}
                <input
                  id={slotIdSafe(def.id)}
                  type="text"
                  value={String(draftSlots[def.id] ?? '')}
                  oninput={(e) => setSlot(def, e.currentTarget.value)}
                />
              {/if}
            </label>
          </div>
        {/each}
        <datalist id="sentence-animations">
          {#each ['idle', 'walk', 'run', 'jump', ...animationAssets.map((a) => a.originalName || a.id)] as anim}
            <option value={anim}></option>
          {/each}
        </datalist>
        <datalist id="sentence-variables">
          {#each variables as v}
            <option value={v}></option>
          {/each}
        </datalist>
      </section>

      <section class="sentence-section preview-column">
        <div class="preview-card">
          <h4>{t('sentences.previewFa')}</h4>
          <p class="sentence-preview fa" dir="rtl" data-sentence-preview-fa>{previewFa}</p>
          <h4>{t('sentences.previewEn')}</h4>
          <p class="sentence-preview en" dir="ltr" data-sentence-preview-en>{previewEn}</p>
          <label class="check-row">
            <input type="checkbox" data-sentence-fa-digits bind:checked={faDigits} />
            <span>{t('sentences.faDigits')}</span>
          </label>
        </div>
        <div class="preview-card cards-preview">
          <h4>{t('sentences.cardsTitle')}</h4>
          <p class="muted tiny">{t('sentences.cardsHint')}</p>
          <ol class="card-echo-list" data-sentence-card-preview>
            {#each previewCards as card}
              <li class:card-echo-disabled={!card.enabled}>
                <span class="echo-role">{cardTypes[card.cardType]?.role ?? ''}</span>
                <span>{cardTypeIcon(card.cardType)} {cardTypeName(card.cardType)}</span>
                <code dir="ltr">{JSON.stringify(card.params)}</code>
              </li>
            {/each}
          </ol>
        </div>
        <div class="row-actions">
          <button class="primary" data-sentence-save disabled={busy} onclick={saveSentence}>
            {editingBehaviorId ? t('sentences.updateExisting') : t('sentences.saveNew')}
          </button>
          {#if editingBehaviorId}
            <button class="ghost" onclick={() => { editingBehaviorId = ''; if (selected) initSlots(selected); }}>
              {t('common.reset')}
            </button>
          {/if}
        </div>
        <p class="muted tiny">{t('sentences.deleteHint')}</p>
      </section>
    </div>
  {/if}

  <section class="sentence-section" data-sentence-existing>
    <h4>{t('sentences.existingTitle')}</h4>
    {#if existingSentences.length === 0}
      <p class="muted small">{t('sentences.existingEmpty')}</p>
    {:else}
      <div class="existing-list">
        {#each existingSentences as a}
          <button
            class="existing-card"
            class:active={editingBehaviorId === a.behaviorId}
            data-existing-sentence={a.behaviorId}
            onclick={() => selectExisting(a)}
          >
            <span class="small">{i18n.locale === 'fa' ? a.sentenceFa : a.sentenceEn}</span>
            {#if !a.matched}<em class="muted tiny">{t('sentences.customCards')}</em>{/if}
          </button>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .sentence-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 28px; }
  .sentence-head h3 { margin: 0 0 4px; font-size: 1rem; }
  .onboarding-card { border: 1px solid color-mix(in srgb, var(--accent) 50%, var(--line)); border-radius: 10px; padding: 10px; background: color-mix(in srgb, var(--accent) 7%, transparent); display: flex; flex-direction: column; gap: 6px; }
  .onboarding-card h4 { margin: 0; font-size: 0.88rem; }
  .onboarding-card ol { margin: 0; padding-inline-start: 20px; font-size: 0.78rem; line-height: 1.9; }
  .sentence-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .sentence-section h4 { margin: 0; font-size: 0.86rem; }
  .template-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .template-card { display: flex; flex-direction: column; align-items: flex-start; gap: 3px; text-align: start; min-height: 56px; padding: 8px; border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--panel) 88%, transparent); color: inherit; cursor: pointer; }
  .template-card.active { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 24%, transparent); }
  .template-card strong { font-size: 0.8rem; }
  .builder-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; align-items: start; }
  .slot-row .field { gap: 4px; }
  .slot-row input, .slot-row select { min-height: 44px; font-size: 0.86rem; }
  .slot-row input[type='checkbox'] { min-height: auto; width: 22px; height: 22px; }
  .unit { font-style: normal; color: var(--muted); }
  .preview-column { gap: 8px; }
  .preview-card { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 5px; background: color-mix(in srgb, var(--panel) 70%, transparent); }
  .preview-card h4 { font-size: 0.78rem; color: var(--muted); }
  .sentence-preview { margin: 0; font-size: 1.02rem; line-height: 1.9; font-weight: 600; }
  .sentence-preview.fa { font-family: Vazirmatn, sans-serif; }
  .card-echo-list { margin: 0; padding-inline-start: 18px; display: flex; flex-direction: column; gap: 6px; }
  .card-echo-list li { display: flex; flex-direction: column; gap: 2px; font-size: 0.76rem; }
  .card-echo-disabled { opacity: 0.5; text-decoration: line-through; }
  .echo-role { font-size: 0.62rem; color: var(--muted); }
  .card-echo-list code { font-size: 0.66rem; color: var(--muted); overflow-wrap: anywhere; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; }
  .row-actions button { min-height: 44px; }
  .existing-list { display: flex; flex-direction: column; gap: 5px; }
  .existing-card { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; min-height: 44px; padding: 7px; border: 1px solid var(--line); border-radius: 7px; background: transparent; color: inherit; cursor: pointer; text-align: start; }
  .existing-card.active { border-color: var(--accent); }
  .warning-line { color: var(--warn, #ffb454); margin: 0; }
  .check-row { display: flex; align-items: center; gap: 6px; font-size: 0.76rem; }
  .check-row input { width: auto; }
  .field { display: flex; flex-direction: column; gap: 3px; font-size: 0.74rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .sentence-panel input[type='search'] { min-height: 44px; }
  .sentence-panel .primary, .sentence-panel .ghost { min-height: 44px; }
  @media (max-width: 720px) { .builder-grid { grid-template-columns: 1fr; } }
  @media (max-width: 520px) { .template-grid { grid-template-columns: 1fr; } }
</style>
