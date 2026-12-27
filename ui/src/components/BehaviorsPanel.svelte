<script lang="ts">
  import { onMount } from 'svelte';
  import {
    editor,
    activeScene,
    selectedNode,
    addBehaviorCard,
    removeBehaviorCard,
    runCommands,
    toast
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { BehaviorDef, CardDef } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const behaviors = $derived(editor.project?.behaviors ?? []);
  const scene = $derived(activeScene());
  const selected = $derived(selectedNode());

  interface ParamDef {
    name: string;
    kind: string;
    required: boolean;
    default: unknown;
    descriptionFa: string;
    descriptionEn: string;
    min?: number;
    max?: number;
    options?: string[];
  }
  interface CardTypeDef {
    cardType: string;
    role: string;
    nameFa: string;
    nameEn: string;
    descriptionFa: string;
    descriptionEn: string;
    icon: string;
    params: ParamDef[];
  }
  interface Recipe {
    id: string;
    nameFa: string;
    nameEn: string;
    descriptionFa: string;
    descriptionEn: string;
    cardKind: string;
    cards: CardDef[];
  }

  let library = $state<CardTypeDef[]>([]);
  let recipes = $state<Recipe[]>([]);
  let newCardType = $state<Record<string, string>>({});
  let recipeId = $state('collect_coin');
  let targetId = $state('');
  let dragCard = $state<{ behaviorId: string; cardId: string } | null>(null);
  let dragKey = $state('');

  const legacyKinds = [
    'player_move',
    'collectible',
    'patrol_enemy',
    'moving_platform',
    'goal_win',
    'respawn_fall',
    'checkpoint',
    'day_night_hook'
  ];
  let legacyKind = $state('collectible');

  const legacyBehaviors = $derived(behaviors.filter((b) => !(b.cards && b.cards.length)));
  const stackBehaviors = $derived(behaviors.filter((b) => b.cards && b.cards.length));
  const cardDefs = $derived(new Map(library.map((c) => [c.cardType, c])));

  $effect(() => {
    if (!targetId && scene?.nodes.length) targetId = scene.nodes[0].id;
    if (targetId && scene && !scene.nodes.some((n) => n.id === targetId)) {
      targetId = scene.nodes[0]?.id ?? '';
    }
  });

  $effect(() => {
    const key = editor.highlightedCard;
    if (!key) return;
    const el = document.getElementById(`card-row-${key.replace(/[^a-zA-Z0-9_-]/g, '_')}`);
    if (el) el.scrollIntoView({ block: 'center', behavior: 'smooth' });
  });

  onMount(() => {
    void loadLibrary();
  });

  async function loadLibrary() {
    try {
      const res = await fetch('/api/cards/library');
      const data = await res.json();
      library = data.library ?? [];
      recipes = data.recipes ?? [];
      for (const c of library) {
        if (!newCardType[c.role]) newCardType[c.role] = c.cardType;
      }
    } catch {
      library = [];
      recipes = [];
    }
  }

  function nodeName(id: string): string {
    return scene?.nodes.find((n) => n.id === id)?.name ?? id.slice(0, 8);
  }
  function cardName(card: CardDef): string {
    const def = cardDefs.get(card.cardType);
    if (!def) return card.cardType;
    return i18n.locale === 'fa' ? def.nameFa : def.nameEn;
  }
  function cardIcon(card: CardDef): string {
    return cardDefs.get(card.cardType)?.icon ?? '•';
  }
  function roleLabel(role: string): string {
    return t((`cards.role.${role}` as TextKey));
  }
  function roleOf(card: CardDef): string {
    return cardDefs.get(card.cardType)?.role ?? 'action';
  }
  function defaultsFor(cardType: string): Record<string, unknown> {
    const def = cardDefs.get(cardType);
    const out: Record<string, unknown> = {};
    if (def) for (const p of def.params) out[p.name] = p.default;
    return out;
  }
  function newId(): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return crypto.randomUUID();
    return `c-${Math.random().toString(36).slice(2, 10)}`;
  }
  function rowDomId(behaviorId: string, cardId: string): string {
    return `card-row-${`${behaviorId}:${cardId}`.replace(/[^a-zA-Z0-9_-]/g, '_')}`;
  }

  async function insertRecipe(id: string) {
    if (!targetId) return;
    const ok = await runCommands([
      { type: 'insertCardRecipe', recipeId: id, targetNodeId: targetId, seed: newId() }
    ]);
    if (ok) toast(t('cards.recipeAdded'), 'ok');
  }

  async function addStackCard(behavior: BehaviorDef) {
    const role = 'action';
    const cardType = newCardType[role] || library.find((c) => c.role === 'action')?.cardType;
    if (!cardType) return;
    const card: CardDef = {
      id: newId(),
      cardType,
      params: defaultsFor(cardType),
      enabled: true,
      breakpoint: false
    };
    const ok = await runCommands([
      { type: 'addCard', behaviorId: behavior.id, card, index: (behavior.cards ?? []).length }
    ]);
    if (ok) toast(t('cards.cardAdded'), 'ok');
  }

  async function addChosenCard(behavior: BehaviorDef, role: string) {
    const cardType = newCardType[role];
    if (!cardType) return;
    const card: CardDef = {
      id: newId(),
      cardType,
      params: defaultsFor(cardType),
      enabled: true,
      breakpoint: false
    };
    const ok = await runCommands([
      { type: 'addCard', behaviorId: behavior.id, card, index: (behavior.cards ?? []).length }
    ]);
    if (ok) toast(t('cards.cardAdded'), 'ok');
  }

  async function updateCard(behaviorId: string, card: CardDef, patch: Partial<CardDef>) {
    const next: CardDef = {
      ...card,
      ...patch,
      params: patch.params ? { ...card.params, ...patch.params } : card.params,
      enabled: patch.enabled ?? card.enabled,
      breakpoint: patch.breakpoint ?? card.breakpoint
    };
    const ok = await runCommands([{ type: 'updateCard', behaviorId, card: next }]);
    if (ok) toast(t('cards.cardUpdated'), 'ok');
  }

  async function setParam(behaviorId: string, card: CardDef, name: string, value: unknown) {
    await updateCard(behaviorId, card, { params: { ...card.params, [name]: value } });
  }

  async function toggleCardEnabled(behaviorId: string, card: CardDef, enabled: boolean) {
    await runCommands([{ type: 'setCardEnabled', behaviorId, cardId: card.id, enabled }]);
  }
  async function toggleBreakpoint(behaviorId: string, card: CardDef, breakpoint: boolean) {
    await runCommands([{ type: 'setCardBreakpoint', behaviorId, cardId: card.id, breakpoint }]);
    if (breakpoint) toast(t('cards.breakpointHint'), 'info');
  }
  async function duplicateCard(behavior: BehaviorDef, card: CardDef) {
    const copy: CardDef = { ...card, id: newId(), params: { ...card.params } };
    const list = behavior.cards ?? [];
    const idx = list.findIndex((c) => c.id === card.id);
    const ok = await runCommands([
      { type: 'addCard', behaviorId: behavior.id, card: copy, index: idx + 1 }
    ]);
    if (ok) toast(t('cards.cardAdded'), 'ok');
  }
  async function removeCard(behaviorId: string, cardId: string) {
    const ok = await runCommands([{ type: 'removeCardFromStack', behaviorId, cardId }]);
    if (ok) toast(t('cards.cardRemoved'), 'ok');
  }
  async function reorder(behavior: BehaviorDef, fromId: string, toId: string) {
    if (fromId === toId) return;
    const ids = (behavior.cards ?? []).map((c) => c.id);
    const from = ids.indexOf(fromId);
    const to = ids.indexOf(toId);
    if (from < 0 || to < 0) return;
    ids.splice(to, 0, ids.splice(from, 1)[0]);
    await runCommands([{ type: 'reorderCards', behaviorId: behavior.id, cardIds: ids }]);
  }
  async function moveCard(behavior: BehaviorDef, cardId: string, delta: number) {
    const ids = (behavior.cards ?? []).map((c) => c.id);
    const idx = ids.indexOf(cardId);
    const next = idx + delta;
    if (idx < 0 || next < 0 || next >= ids.length) return;
    [ids[idx], ids[next]] = [ids[next], ids[idx]];
    await runCommands([{ type: 'reorderCards', behaviorId: behavior.id, cardIds: ids }]);
  }
  function onDrop(behavior: BehaviorDef, targetCardId: string) {
    if (dragCard && dragCard.behaviorId === behavior.id) {
      void reorder(behavior, dragCard.cardId, targetCardId);
    }
    dragCard = null;
    dragKey = '';
  }

  async function saveRuntime(behavior: BehaviorDef) {
    if (!editor.projectId) return;
    const el = document.querySelector(`[data-runtime-form="${behavior.id}"]`) as HTMLElement | null;
    const enabledEl = el?.querySelector('[data-runtime="enabled"]') as HTMLInputElement | null;
    const onceEl = el?.querySelector('[data-runtime="once"]') as HTMLInputElement | null;
    const cooldownEl = el?.querySelector('[data-runtime="cooldown"]') as HTMLInputElement | null;
    const priorityEl = el?.querySelector('[data-runtime="priority"]') as HTMLInputElement | null;
    const cooldown = Number(cooldownEl?.value ?? 0);
    if (!Number.isFinite(cooldown) || cooldown < 0 || cooldown > 3600) {
      toast(t('cards.cooldownInvalid'), 'error');
      return;
    }
    const ok = await runCommands([
      {
        type: 'setBehaviorRuntime',
        behaviorId: behavior.id,
        enabled: Boolean(enabledEl?.checked),
        once: Boolean(onceEl?.checked),
        cooldownSecs: cooldown,
        priority: Number(priorityEl?.value ?? 0)
      }
    ]);
    if (ok) toast(t('cards.runtimeSaved'), 'ok');
  }

  async function removeStack(behavior: BehaviorDef) {
    const ok = await runCommands([{ type: 'removeBehaviorCard', behaviorId: behavior.id }]);
    if (ok) toast(t('cards.stackRemoved'), 'ok');
  }

  function exportStack(behavior: BehaviorDef) {
    const payload = {
      schema: 'triadia-card-recipe-v1',
      behavior: {
        id: behavior.id,
        targetNodeId: behavior.targetNodeId,
        cardKind: behavior.cardKind,
        params: behavior.params,
        sentenceFa: behavior.sentenceFa,
        sentenceEn: behavior.sentenceEn,
        cards: behavior.cards ?? [],
        enabled: behavior.enabled !== false,
        once: Boolean(behavior.once),
        cooldownSecs: Number(behavior.cooldownSecs ?? 0),
        priority: Number(behavior.priority ?? 0)
      }
    };
    const blob = new Blob([JSON.stringify(payload, null, 2) + '\n'], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `triadia-card-stack-${behavior.id.slice(0, 8)}.json`;
    a.click();
    URL.revokeObjectURL(url);
  }

  async function importStack(ev: Event) {
    const input = ev.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    try {
      const parsed = JSON.parse(await file.text());
      const source = parsed?.behavior ?? parsed;
      const cards = Array.isArray(source?.cards) ? source.cards : [];
      if (!cards.length) throw new Error('no cards');
      const behavior: BehaviorDef = {
        id: newId(),
        targetNodeId: scene?.nodes.some((n) => n.id === source.targetNodeId) ? source.targetNodeId : targetId,
        cardKind: String(source.cardKind || 'card_stack'),
        params: {},
        sentenceFa: String(source.sentenceFa || 'دفتر کارت واردشده'),
        sentenceEn: String(source.sentenceEn || 'Imported card stack'),
        cards: cards.map((c: Record<string, unknown>) => ({
          id: newId(),
          cardType: String(c.cardType || ''),
          params: (c.params as Record<string, unknown>) || {},
          enabled: c.enabled !== false,
          breakpoint: Boolean(c.breakpoint)
        })),
        enabled: source.enabled !== false,
        once: Boolean(source.once),
        cooldownSecs: Number(source.cooldownSecs ?? 0),
        priority: Number(source.priority ?? 0)
      };
      const ok = await runCommands([{ type: 'addBehaviorCard', behavior }]);
      if (ok) toast(t('cards.imported'), 'ok');
    } catch {
      toast(t('cards.invalidImport'), 'error');
    }
  }

  function paramOptions(p: ParamDef): { value: string; label: string }[] {
    if (p.kind === 'entity_ref') {
      const opts = (scene?.nodes ?? []).map((n) => ({ value: n.id, label: n.name }));
      if (!p.required || p.default === '' || p.default === 'self') {
        opts.unshift({ value: '', label: t('cards.selfRef') });
      }
      return opts;
    }
    if (p.kind === 'asset_ref') {
      return (editor.project?.assets ?? [])
        .filter((a) => a.kind === 'audio')
        .map((a) => ({ value: a.id, label: a.originalName || a.id }));
    }
    if (p.kind === 'enum') {
      return (p.options ?? []).map((o) => ({ value: o, label: o }));
    }
    return [];
  }
</script>

<div class="panel-body behaviors" data-cards-panel data-highlighted-card={editor.highlightedCard}>
  <section class="card-section" data-card-recipes>
    <h4>{t('cards.recipesTitle')}</h4>
    <p class="muted small">{t('cards.recipesHint')}</p>
    <div class="row-2">
      <label class="field">
        <span>{t('cards.recipeTarget')}</span>
        <select bind:value={targetId} data-card-target>
          {#each scene?.nodes ?? [] as n}
            <option value={n.id}>{n.name}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        <span>{t('cards.recipeTarget')}</span>
        <select bind:value={recipeId} data-card-recipe-select>
          {#each recipes as r}
            <option value={r.id}>{i18n.locale === 'fa' ? r.nameFa : r.nameEn}</option>
          {/each}
        </select>
      </label>
    </div>
    <button class="primary mini" data-insert-recipe disabled={!targetId || !recipeId} onclick={() => insertRecipe(recipeId)}>
      + {t('cards.insertRecipe')}
    </button>
    <div class="recipe-grid">
      {#each recipes as r}
        <button class="recipe-chip" data-recipe={r.id} title={i18n.locale === 'fa' ? r.descriptionFa : r.descriptionEn} onclick={() => insertRecipe(r.id)}>
          {i18n.locale === 'fa' ? r.nameFa : r.nameEn}
        </button>
      {/each}
    </div>
  </section>

  {#if stackBehaviors.length === 0}
    <p class="muted small">{t('cards.noCards')}</p>
  {/if}

  {#each stackBehaviors as behavior (behavior.id)}
    <article class="stack-card" data-card-stack={behavior.id}>
      <div class="behavior-head">
        <span class="pill">{i18n.locale === 'fa' ? behavior.sentenceFa : behavior.sentenceEn}</span>
        <div class="head-actions">
          <button class="ghost mini" data-export-stack onclick={() => exportStack(behavior)}>{t('cards.exportJson')}</button>
          <button class="mini danger" data-remove-stack onclick={() => removeStack(behavior)}>{t('common.delete')}</button>
        </div>
      </div>
      <p class="muted small">
        {t('editor.behaviorTarget')}: {nodeName(behavior.targetNodeId)} · {localizedNumber((behavior.cards ?? []).length)} {t('cards.stackTitle')}
        {#if behavior.enabled === false}<span class="badge">{t('cards.disabled')}</span>{/if}
      </p>

      <details class="runtime-box" data-runtime-form={behavior.id}>
        <summary>{t('cards.stackSettings')}</summary>
        <div class="runtime-grid">
          <label class="check-row">
            <input type="checkbox" data-runtime="enabled" checked={behavior.enabled !== false} />
            <span>{t('cards.enabled')}</span>
          </label>
          <label class="check-row">
            <input type="checkbox" data-runtime="once" checked={Boolean(behavior.once)} />
            <span>{t('cards.once')}</span>
          </label>
          <label class="field">
            <span>{t('cards.cooldown')}</span>
            <input type="number" data-runtime="cooldown" min="0" max="3600" step="0.1" value={Number(behavior.cooldownSecs ?? 0)} />
          </label>
          <label class="field">
            <span>{t('cards.priority')}</span>
            <input type="number" data-runtime="priority" step="1" value={Number(behavior.priority ?? 0)} />
          </label>
        </div>
        <button class="ghost mini" data-save-runtime onclick={() => saveRuntime(behavior)}>{t('cards.saveRuntime')}</button>
      </details>

      <div class="card-stack" data-card-list>
        {#each behavior.cards ?? [] as card, idx (card.id)}
          {@const def = cardDefs.get(card.cardType)}
          <div
            class="card-row"
            class:disabled={!card.enabled}
            class:highlight={editor.highlightedCard === `${behavior.id}:${card.id}`}
            class:dragging={dragKey === `${behavior.id}:${card.id}`}
            id={rowDomId(behavior.id, card.id)}
            data-card-key={`${behavior.id}:${card.id}`}
            data-card-type={card.cardType}
            draggable="true"
            ondragstart={(e) => { dragCard = { behaviorId: behavior.id, cardId: card.id }; dragKey = `${behavior.id}:${card.id}`; e.dataTransfer?.setData('text/plain', card.id); }}
            ondragover={(e) => e.preventDefault()}
            ondrop={(e) => { e.preventDefault(); onDrop(behavior, card.id); }}
          >
            <div class="card-row-head">
              <span class="drag-handle" aria-hidden="true">⋮⋮</span>
              <span class="card-icon" aria-hidden="true">{cardIcon(card)}</span>
              <span class="role-pill role-{roleOf(card)}">{roleLabel(roleOf(card))}</span>
              <strong class="card-name">{cardName(card)}</strong>
              {#if !card.enabled}<span class="badge">{t('cards.disabled')}</span>{/if}
              {#if editor.highlightedCard === `${behavior.id}:${card.id}`}<span class="badge highlight-badge">{t('cards.highlightedHint')}</span>{/if}
              <div class="card-actions">
                <button class="mini ghost" title={t('cards.moveUp')} disabled={idx === 0} onclick={() => moveCard(behavior, card.id, -1)}>↑</button>
                <button class="mini ghost" title={t('cards.moveDown')} disabled={idx === (behavior.cards ?? []).length - 1} onclick={() => moveCard(behavior, card.id, 1)}>↓</button>
                <button class="mini ghost" title={t('cards.duplicate')} onclick={() => duplicateCard(behavior, card)}>⧉</button>
                <button class="mini danger" title={t('cards.removeCard')} onclick={() => removeCard(behavior.id, card.id)}>×</button>
              </div>
            </div>
            {#if def}
              <p class="muted tiny card-desc">{i18n.locale === 'fa' ? def.descriptionFa : def.descriptionEn}</p>
            {/if}
            <div class="card-toggles">
              <label class="check-row">
                <input type="checkbox" checked={card.enabled} data-card-enabled onchange={(e) => toggleCardEnabled(behavior.id, card, e.currentTarget.checked)} />
                <span>{t('cards.enabled')}</span>
              </label>
              <label class="check-row">
                <input type="checkbox" checked={card.breakpoint} data-card-breakpoint onchange={(e) => toggleBreakpoint(behavior.id, card, e.currentTarget.checked)} />
                <span>{t('cards.breakpoint')}</span>
              </label>
            </div>
            {#if def && def.params.length}
              <div class="param-grid">
                {#each def.params as p}
                  <label class="field" data-card-param={p.name}>
                    <span>{i18n.locale === 'fa' ? p.descriptionFa : p.descriptionEn}</span>
                    {#if p.kind === 'bool'}
                      <input type="checkbox" checked={Boolean(card.params[p.name] ?? p.default)} onchange={(e) => setParam(behavior.id, card, p.name, e.currentTarget.checked)} />
                    {:else if p.kind === 'number'}
                      <input type="number" min={p.min ?? undefined} max={p.max ?? undefined} step="any" value={Number(card.params[p.name] ?? p.default ?? 0)} onchange={(e) => setParam(behavior.id, card, p.name, Number(e.currentTarget.value))} />
                    {:else if p.kind === 'entity_ref' || p.kind === 'asset_ref' || p.kind === 'enum'}
                      <select value={String(card.params[p.name] ?? p.default ?? '')} onchange={(e) => setParam(behavior.id, card, p.name, e.currentTarget.value)}>
                        {#if !p.required && p.kind !== 'enum'}<option value="">{t('cards.selfRef')}</option>{/if}
                        {#each paramOptions(p) as opt}
                          <option value={opt.value}>{opt.label}</option>
                        {/each}
                      </select>
                    {:else}
                      <input type="text" value={String(card.params[p.name] ?? p.default ?? '')} dir="ltr" onchange={(e) => setParam(behavior.id, card, p.name, e.currentTarget.value)} />
                    {/if}
                  </label>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>
      <p class="muted tiny">{t('cards.dragHint')}</p>
      <div class="add-card-row">
        {#each ['condition', 'action'] as role}
          <label class="field">
            <span>{roleLabel(role)} · {t('cards.cardType')}</span>
            <select data-add-role={role} value={newCardType[role]} onchange={(e) => (newCardType = { ...newCardType, [role]: e.currentTarget.value })}>
              {#each library.filter((c) => c.role === role) as c}
                <option value={c.cardType}>{c.icon} {i18n.locale === 'fa' ? c.nameFa : c.nameEn}</option>
              {/each}
            </select>
          </label>
          <button class="ghost mini" data-add-card={role} onclick={() => addChosenCard(behavior, role)}>+ {t('cards.addCard')}</button>
        {/each}
      </div>
    </article>
  {/each}

  <div class="import-row">
    <label class="ghost mini file-label">
      {t('cards.importJson')}
      <input type="file" accept="application/json,.json" data-import-stack onchange={importStack} />
    </label>
  </div>

  <details class="legacy-box" open={legacyBehaviors.length > 0}>
    <summary>{t('cards.legacyTitle')} ({localizedNumber(legacyBehaviors.length)})</summary>
    <div class="behavior-add">
      <label class="field">
        <span>{t('cards.legacyKind')}</span>
        <select bind:value={legacyKind}>
          {#each legacyKinds as k}
            <option value={k}>{t(('editor.behavior.' + k) as TextKey)}</option>
          {/each}
        </select>
      </label>
      <label class="field">
        <span>{t('editor.behaviorTarget')}</span>
        <select bind:value={targetId}>
          {#each scene?.nodes ?? [] as n}
            <option value={n.id}>{n.name}</option>
          {/each}
        </select>
      </label>
      <button class="ghost mini" disabled={!targetId} onclick={() => addBehaviorCard(legacyKind, targetId)}>
        + {t('cards.addLegacy')}
      </button>
    </div>
    {#each legacyBehaviors as card (card.id)}
      <article class="behavior-card">
        <div class="behavior-head">
          <span class="pill">{t(('editor.behavior.' + card.cardKind) as TextKey)}</span>
          <button class="mini danger" onclick={() => removeBehaviorCard(card.id)} aria-label={t('editor.removeBehavior')}>
            {t('editor.removeBehavior')}
          </button>
        </div>
        <p class="sentence">{i18n.locale === 'fa' ? card.sentenceFa : card.sentenceEn}</p>
        <p class="muted small">{t('editor.behaviorTarget')}: {nodeName(card.targetNodeId)}</p>
      </article>
    {/each}
  </details>
  <p class="muted small num">{localizedNumber(behaviors.length)}</p>
</div>

<style>
  .card-section, .stack-card, .legacy-box { border: 1px solid var(--line); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; }
  .card-section h4 { margin: 0; font-size: 0.9rem; }
  .row-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .recipe-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; }
  .recipe-chip { font-size: 0.72rem; padding: 5px 6px; border: 1px solid var(--line); border-radius: 6px; background: transparent; color: inherit; cursor: pointer; text-align: start; }
  .recipe-chip:hover { border-color: var(--accent); }
  .head-actions { display: flex; gap: 4px; }
  .stack-card { border-color: color-mix(in srgb, var(--accent) 40%, var(--line)); }
  .card-stack { display: flex; flex-direction: column; gap: 6px; }
  .card-row { border: 1px solid var(--line); border-radius: 7px; padding: 6px; display: flex; flex-direction: column; gap: 5px; background: color-mix(in srgb, var(--panel) 75%, transparent); }
  .card-row.disabled { opacity: 0.62; border-style: dashed; }
  .card-row.highlight { border-color: var(--warn, #ffb454); box-shadow: 0 0 0 2px color-mix(in srgb, var(--warn, #ffb454) 28%, transparent); }
  .card-row.dragging { opacity: 0.45; }
  .card-row-head { display: flex; align-items: center; gap: 5px; flex-wrap: wrap; }
  .drag-handle { cursor: grab; color: var(--muted); user-select: none; }
  .card-icon { font-size: 0.9rem; }
  .role-pill { font-size: 0.62rem; padding: 1px 5px; border-radius: 999px; border: 1px solid var(--line); }
  .role-trigger { border-color: color-mix(in srgb, var(--accent) 60%, var(--line)); }
  .role-condition { border-color: color-mix(in srgb, var(--warn, #ffb454) 60%, var(--line)); }
  .role-action { border-color: color-mix(in srgb, var(--ok, #4cc38a) 60%, var(--line)); }
  .card-name { font-size: 0.78rem; margin-inline-end: auto; }
  .card-actions { display: flex; gap: 2px; }
  .card-desc { margin: 0; line-height: 1.5; }
  .card-toggles { display: flex; flex-wrap: wrap; gap: 8px; }
  .param-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .check-row { display: flex; align-items: center; gap: 4px; font-size: 0.74rem; }
  .check-row input { width: auto; }
  .add-card-row { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; align-items: end; }
  .runtime-box summary, .legacy-box summary { cursor: pointer; font-size: 0.78rem; font-weight: 600; }
  .runtime-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; margin: 5px 0; }
  .badge { font-size: 0.62rem; padding: 1px 5px; border-radius: 999px; background: color-mix(in srgb, var(--warn, #ffb454) 22%, transparent); color: var(--warn, #ffb454); }
  .highlight-badge { background: color-mix(in srgb, var(--warn, #ffb454) 24%, transparent); }
  .import-row { display: flex; justify-content: flex-start; }
  .file-label { position: relative; overflow: hidden; display: inline-flex; align-items: center; cursor: pointer; }
  .file-label input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  .behavior-add { display: grid; grid-template-columns: 1fr; gap: 5px; }
  @media (max-width: 560px) { .param-grid, .runtime-grid, .row-2 { grid-template-columns: 1fr; } }
</style>
