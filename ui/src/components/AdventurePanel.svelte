<script lang="ts">
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type {
    AdventureConfig,
    AdventureIconRecord,
    AdventureStoryValidation,
    DialogueChoice,
    DialogueLine,
    DialogueTree,
    ItemDef,
    QuestDef,
    QuestObjective,
    QuestStage,
    StoryEffect,
    ValidationIssue
  } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<AdventureConfig | null>(project?.adventure?.templateId ? (project.adventure as AdventureConfig) : null);
  const issues = $derived((editor.issues ?? ([] as ValidationIssue[])).filter((i) => i.code.startsWith('ADVENTURE_')));
  let seed = $state(24);
  let busy = $state(false);
  let tab = $state<'dialogue' | 'quests' | 'items' | 'settings'>('dialogue');
  let treeIdx = $state(0);
  let lineIdx = $state(0);
  let questIdx = $state(0);
  let stageIdx = $state(0);
  let story = $state<AdventureStoryValidation | null>(null);
  let icons = $state<AdventureIconRecord[]>([]);
  let presets = $state<Record<string, unknown>[]>([]);
  let missing = $state<string[]>([]);

  function clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function loadLibrary() {
    try {
      const lib = (await api.adventureLibrary()) as unknown as { icons?: AdventureIconRecord[]; itemPresets?: Record<string, unknown>[] };
      icons = lib.icons ?? [];
      presets = lib.itemPresets ?? [];
    } catch {
      icons = [];
    }
  }
  void loadLibrary();

  const tree = $derived<DialogueTree | null>(cfg?.dialogues?.[Math.min(treeIdx, Math.max(cfg.dialogues.length - 1, 0))] ?? null);
  const line = $derived<DialogueLine | null>(tree?.lines?.[Math.min(lineIdx, Math.max(tree.lines.length - 1, 0))] ?? null);
  const quest = $derived<QuestDef | null>(cfg?.quests?.[Math.min(questIdx, Math.max((cfg?.quests?.length ?? 1) - 1, 0))] ?? null);
  const stage = $derived<QuestStage | null>(quest?.stages?.[Math.min(stageIdx, Math.max(quest.stages.length - 1, 0))] ?? null);
  const variables = $derived((project?.stateUi?.variables ?? []).map((v) => v.name));

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyAdventureTemplate', variant: 'village', seed: Number(seed) }] as never);
      if (ok) {
        toast(t('adventure.created'), 'ok');
        story = null;
        treeIdx = 0;
        lineIdx = 0;
        questIdx = 0;
        stageIdx = 0;
      }
    } finally {
      busy = false;
    }
  }
  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updateAdventureTemplate' }] as never);
    if (ok) toast(t('adventure.templateUpdated'), 'ok');
  }
  async function patch(next: AdventureConfig, message?: string) {
    const ok = await runCommands([{ type: 'setAdventureConfig', adventure: next }] as never);
    if (ok && message) toast(message, 'ok');
    return ok;
  }
  function mutate(fn: (draft: AdventureConfig) => void, message?: string) {
    if (!cfg) return;
    const draft = clone(cfg);
    fn(draft);
    void patch(draft, message);
  }
  function updateLine(patchLine: Partial<DialogueLine>) {
    if (!tree || !line) return;
    mutate((d) => {
      const tr = d.dialogues.find((x) => x.id === tree.id);
      const ln = tr?.lines.find((x) => x.id === line.id);
      if (ln) Object.assign(ln, patchLine);
    });
  }
  function updateChoice(choiceId: string, patchChoice: Partial<DialogueChoice>) {
    if (!tree || !line) return;
    mutate((d) => {
      const tr = d.dialogues.find((x) => x.id === tree.id);
      const ln = tr?.lines.find((x) => x.id === line.id);
      const ch = ln?.choices.find((x) => x.id === choiceId);
      if (ch) Object.assign(ch, patchChoice);
    });
  }
  function addChoice() {
    if (!tree || !line) return;
    const endLine = tree.lines.find((l) => l.ending) ?? line;
    let idx = line.choices.length + 1;
    while (line.choices.some((c) => c.id === `choice-${idx}`)) idx += 1;
    const ch: DialogueChoice = {
      id: `choice-${idx}`,
      textFa: 'گزینهٔ تازه',
      textEn: 'New choice',
      nextLineId: endLine.id,
      conditions: [],
      effects: [],
      once: false
    };
    updateLine({ choices: [...line.choices, ch] });
  }
  function removeChoice(choiceId: string) {
    if (!line) return;
    updateLine({ choices: line.choices.filter((c) => c.id !== choiceId) });
  }
  function addCondition() {
    if (!line) return;
    updateLine({ conditions: [...(line.conditions ?? []), { variable: variables[0] ?? 'has_lantern', op: '==', value: 1 }] });
  }
  function updateCondition(i: number, patchC: Record<string, unknown>) {
    if (!line) return;
    const list = clone(line.conditions ?? []);
    list[i] = { ...list[i], ...patchC } as never;
    updateLine({ conditions: list });
  }
  function removeCondition(i: number) {
    if (!line) return;
    updateLine({ conditions: (line.conditions ?? []).filter((_, idx) => idx !== i) });
  }
  function addEffect() {
    if (!line) return;
    const e: StoryEffect = { kind: 'addVar', target: variables[0] ?? 'reputation_elder', value: 1 };
    updateLine({ effects: [...(line.effects ?? []), e] });
  }
  function updateEffect(i: number, patchE: Record<string, unknown>) {
    if (!line) return;
    const list = clone(line.effects ?? []);
    list[i] = { ...list[i], ...patchE } as never;
    updateLine({ effects: list });
  }
  function removeEffect(i: number) {
    if (!line) return;
    updateLine({ effects: (line.effects ?? []).filter((_, idx) => idx !== i) });
  }
  function updateQuest(patchQ: Partial<QuestDef>) {
    if (!quest) return;
    mutate((d) => {
      const q = d.quests.find((x) => x.id === quest.id);
      if (q) Object.assign(q, patchQ);
    });
  }
  function updateStage(patchStage: Partial<QuestStage>) {
    if (!quest || !stage) return;
    mutate((d) => {
      const q = d.quests.find((x) => x.id === quest.id);
      const st = q?.stages.find((x) => x.id === stage.id);
      if (st) Object.assign(st, patchStage);
    });
  }
  function updateObjective(objId: string, patchObj: Partial<QuestObjective>) {
    if (!stage) return;
    const list = clone(stage.objectives ?? []);
    const idx = list.findIndex((o) => o.id === objId);
    if (idx < 0) return;
    list[idx] = { ...list[idx], ...patchObj };
    updateStage({ objectives: list });
  }
  function addStage() {
    if (!quest) return;
    let idx = quest.stages.length + 1;
    while (quest.stages.some((s) => s.id === `stage-${idx}`)) idx += 1;
    const st: QuestStage = {
      id: `stage-${idx}`,
      nameFa: 'مرحلهٔ تازه',
      nameEn: 'New stage',
      objectives: [
        {
          id: `objective-${idx}`,
          kind: 'custom',
          target: 'story',
          count: 1,
          textFa: 'کار تازه',
          textEn: 'New task',
          markerNodeId: null,
          markerRadius: 1.5,
          optional: false
        }
      ],
      nextStageId: null,
      rewards: []
    };
    updateQuest({ stages: [...quest.stages, st] });
  }
  function updateItem(itemId: string, patchItem: Partial<ItemDef>) {
    mutate((d) => {
      const it = d.items.find((x) => x.id === itemId);
      if (it) Object.assign(it, patchItem);
    });
  }
  function pickIcon(itemId: string, iconId: string) {
    const rec = icons.find((x) => x.id === iconId);
    if (!rec) return;
    updateItem(itemId, {
      iconAssetId: rec.id,
      iconSourceUrl: rec.sourceUrl,
      iconLicence: rec.licence,
      iconLicenceUrl: rec.licenceUrl,
      iconAuthor: rec.author,
      iconHash: rec.hash
    });
  }
  function addPresetItem() {
    if (!cfg) return;
    const used = new Set(cfg.items.map((i) => i.id));
    const raw = presets.find((p) => !used.has(String(p.id ?? '')));
    if (!raw) return;
    const rec = icons.find((x) => x.id === String(raw.iconAssetId ?? ''));
    const it: ItemDef = {
      id: String(raw.id ?? `item-${cfg.items.length + 1}`),
      nameFa: String(raw.nameFa ?? ''),
      nameEn: String(raw.nameEn ?? ''),
      descriptionFa: String(raw.descriptionFa ?? raw.nameFa ?? ''),
      descriptionEn: String(raw.descriptionEn ?? raw.nameEn ?? ''),
      icon: String(raw.icon ?? '•'),
      iconAssetId: rec?.id ?? null,
      iconSourceUrl: rec?.sourceUrl ?? '',
      iconLicence: rec?.licence ?? '',
      iconLicenceUrl: rec?.licenceUrl ?? '',
      iconAuthor: rec?.author ?? '',
      iconHash: rec?.hash ?? '',
      stackable: Boolean(raw.stackable ?? true),
      maxStack: Number(raw.maxStack ?? 9),
      weight: Number(raw.weight ?? 0.5),
      usable: Boolean(raw.usable ?? false),
      equipSlot: null,
      useEffects: [],
      tags: ['adventure_item']
    };
    mutate((d) => d.items.push(it));
  }
  function patchInventory(patchInv: Partial<AdventureConfig['inventory']>) {
    mutate((d) => {
      d.inventory = { ...d.inventory, ...patchInv };
    });
  }
  function patchAccessibility(patchAcc: Partial<AdventureConfig['accessibility']>) {
    mutate((d) => {
      d.accessibility = { ...d.accessibility, ...patchAcc };
    });
  }
  function updateNpc(npcId: string, patchNpc: Record<string, unknown>) {
    mutate((d) => {
      const n = d.npcs.find((x) => x.id === npcId);
      if (n) Object.assign(n, patchNpc);
    });
  }
  function pickSpeedPreset(preset: string) {
    const speeds: Record<string, number> = { slow: 22, normal: 42, fast: 66, instant: 200 };
    patchAccessibility({ textSpeedPreset: preset, textSpeedCharsPerSec: speeds[preset] ?? 42 });
  }
  async function validateStory() {
    if (!editor.projectId || busy) return;
    busy = true;
    try {
      const res = await api.adventureValidateStory(editor.projectId, {});
      story = res.story;
      missing = res.missingTranslations ?? [];
      toast(res.story.valid ? t('adventure.valid') : t('adventure.invalid'), res.story.valid ? 'ok' : 'info');
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      busy = false;
    }
  }
  const n = (v: string) => Number(v);
</script>

<div class="adv-panel" data-adventure-panel>
  <p class="muted small">{t('adventure.subtitle')}</p>

  <section class="adv-section" data-adventure-template>
    <h4>{t('adventure.templateTitle')}</h4>
    {#if cfg}
      <div class="status-grid">
        <div><span>{t('adventure.templateId')}</span><strong>{cfg.templateId}</strong></div>
        <div><span>{t('adventure.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('adventure.stats', { dialogues: localizedNumber(cfg.dialogues.length), quests: localizedNumber(cfg.quests.length), items: localizedNumber(cfg.items.length), npcs: localizedNumber(cfg.npcs.length) })}</span></div>
      </div>
    {:else}
      <p class="muted small">{t('adventure.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('adventure.seed')}</span><input type="number" min="0" max="999999" step="1" data-adventure-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-adventure-create disabled={busy} onclick={applyTemplate}>{cfg ? t('adventure.applySeed') : t('adventure.create')}</button>
      {#if cfg}<button class="mini" data-adventure-update onclick={updateTemplate}>{t('adventure.updateTemplate')}</button>{/if}
    </div>
    <p class="muted tiny">{t('adventure.templateHint')}</p>
  </section>

  {#if cfg}
    <section class="adv-section" data-adventure-validation-box>
      <h4>{t('adventure.validation')}</h4>
      <div class="row-actions">
        <button class="primary mini" data-adventure-validate disabled={busy} onclick={validateStory}>{t('adventure.validate')}</button>
        {#each ['dialogue', 'quests', 'items', 'settings'] as id}
          <button class="chip" class:active={tab === id} data-adventure-tab={id} onclick={() => (tab = id as typeof tab)}>{t(('adventure.tab.' + id) as TextKey)}</button>
        {/each}
      </div>
      {#if story}
        <div class="sub-box" data-adventure-validation>
          <strong class:ok={story.valid} class:warn={!story.valid}>{i18n.locale === 'fa' ? story.messageFa : story.messageEn}</strong>
          <span class="muted tiny num">{t('adventure.stats', { dialogues: localizedNumber(story.dialogCount), quests: localizedNumber(story.questCount), items: localizedNumber(story.itemCount), npcs: localizedNumber(cfg.npcs.length) })}</span>
          {#if missing.length > 0}
            <span class="warn tiny">{t('adventure.missingTranslations', { count: localizedNumber(missing.length) })}</span>
          {/if}
        </div>
      {/if}
    </section>

    {#if tab === 'dialogue' && tree && line}
      <section class="adv-section" data-adventure-dialogue>
        <h4>{t('adventure.dialogueTitle')}</h4>
        <div class="grid-2">
          <label class="field"><span>{t('adventure.tree')}</span>
            <select data-adventure-tree value={tree.id} onchange={(e) => { treeIdx = Math.max(0, cfg.dialogues.findIndex((x) => x.id === e.currentTarget.value)); lineIdx = 0; }}>
              {#each cfg.dialogues as tr}
                <option value={tr.id}>{i18n.locale === 'fa' ? tr.nameFa : tr.nameEn}</option>
              {/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.line')}</span>
            <select data-adventure-line value={line.id} onchange={(e) => (lineIdx = Math.max(0, tree.lines.findIndex((x) => x.id === e.currentTarget.value)))}>
              {#each tree.lines as ln}
                <option value={ln.id}>{ln.id}</option>
              {/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.speakerFa')}</span><input value={line.speakerFa} onchange={(e) => updateLine({ speakerFa: e.currentTarget.value })} /></label>
          <label class="field"><span>{t('adventure.speakerEn')}</span><input value={line.speakerEn} onchange={(e) => updateLine({ speakerEn: e.currentTarget.value })} /></label>
        </div>
        <label class="field"><span>{t('adventure.textFa')}</span><textarea rows="2" data-adventure-text-fa value={line.textFa} onchange={(e) => updateLine({ textFa: e.currentTarget.value })}></textarea></label>
        <label class="field"><span>{t('adventure.textEn')}</span><textarea rows="2" data-adventure-text-en value={line.textEn} onchange={(e) => updateLine({ textEn: e.currentTarget.value })}></textarea></label>
        <div class="grid-2">
          <label class="field"><span>{t('adventure.textSpeed')}</span><input type="number" min="5" max="200" step="1" data-adventure-line-speed value={line.textSpeed ?? ''} placeholder="auto" onchange={(e) => updateLine({ textSpeed: e.currentTarget.value === '' ? null : n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('adventure.nextLine')}</span>
            <select value={line.nextLineId ?? ''} onchange={(e) => updateLine({ nextLineId: e.currentTarget.value || null })}>
              <option value="">—</option>
              {#each tree.lines as ln}<option value={ln.id}>{ln.id}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.cameraMove')}</span><input value={line.cameraMove ?? ''} onchange={(e) => updateLine({ cameraMove: e.currentTarget.value || null })} /></label>
          <label class="field"><span>{t('adventure.timelineCue')}</span><input value={line.timelineCue ?? ''} onchange={(e) => updateLine({ timelineCue: e.currentTarget.value || null })} /></label>
          <label class="field"><span>{t('adventure.icon')} / portrait</span><input value={line.portraitAssetId ?? ''} placeholder="CC0 asset id" onchange={(e) => updateLine({ portraitAssetId: e.currentTarget.value || null })} /></label>
          <label class="field"><span>Voice hook</span><input value={line.voiceAssetId ?? ''} placeholder="audio asset id" onchange={(e) => updateLine({ voiceAssetId: e.currentTarget.value || null })} /></label>
        </div>
        <div class="checks">
          <label class="check-row"><input type="checkbox" data-adventure-ending checked={line.ending} onchange={(e) => updateLine({ ending: e.currentTarget.checked })} /><span>{t('adventure.ending')}</span></label>
          <label class="check-row"><input type="checkbox" checked={line.voiceStub ?? true} onchange={(e) => updateLine({ voiceStub: e.currentTarget.checked })} /><span>{t('adventure.voiceStub')}</span></label>
        </div>
        <div class="sub-head"><strong class="small">{t('adventure.choices')} ({localizedNumber(line.choices.length)})</strong><button class="mini" data-adventure-add-choice onclick={addChoice}>{t('adventure.addChoice')}</button></div>
        {#each line.choices as ch, ci}
          <div class="card-row" data-adventure-choice={ch.id}>
            <strong class="tiny">{t('adventure.choice')} {localizedNumber(ci + 1)} · {ch.id}</strong>
            <label class="field"><span>{t('adventure.choiceTextFa')}</span><input data-adventure-choice-fa value={ch.textFa} onchange={(e) => updateChoice(ch.id, { textFa: e.currentTarget.value })} /></label>
            <label class="field"><span>{t('adventure.choiceTextEn')}</span><input data-adventure-choice-en value={ch.textEn} onchange={(e) => updateChoice(ch.id, { textEn: e.currentTarget.value })} /></label>
            <div class="row-actions">
              <label class="field inline"><span>{t('adventure.nextLine')}</span>
                <select value={ch.nextLineId ?? ''} onchange={(e) => updateChoice(ch.id, { nextLineId: e.currentTarget.value || null })}>
                  <option value="">—</option>
                  {#each tree.lines as ln}<option value={ln.id}>{ln.id}</option>{/each}
                </select>
              </label>
              <button class="mini danger" data-adventure-remove-choice onclick={() => removeChoice(ch.id)}>{t('adventure.removeChoice')}</button>
            </div>
            {#each ch.conditions ?? [] as cond, ki}
              <div class="triple">
                <select data-adventure-cond-var value={cond.variable} onchange={(e) => updateCondition(ki, { variable: e.currentTarget.value })}>
                  {#each variables as v}<option value={v}>{v}</option>{/each}
                </select>
                <select data-adventure-cond-op value={cond.op} onchange={(e) => updateCondition(ki, { op: e.currentTarget.value })}>
                  {#each ['==', '!=', '>', '>=', '<', '<=', 'has'] as op}<option value={op}>{op}</option>{/each}
                </select>
                <input data-adventure-cond-val value={String(cond.value ?? '')} onchange={(e) => updateCondition(ki, { value: e.currentTarget.value })} />
              </div>
            {/each}
            {#each ch.effects ?? [] as eff, ei}
              <div class="triple">
                <select data-adventure-eff-kind value={eff.kind} onchange={(e) => updateEffect(ei, { kind: e.currentTarget.value })}>
                  {#each ['setVar', 'addVar', 'giveItem', 'takeItem', 'startQuest', 'setQuestStage', 'advanceQuest', 'addReputation', 'cameraMove'] as k}<option value={k}>{k}</option>{/each}
                </select>
                <input data-adventure-eff-target value={eff.target} onchange={(e) => updateEffect(ei, { target: e.currentTarget.value })} />
                <input data-adventure-eff-value value={String(eff.value ?? '')} onchange={(e) => updateEffect(ei, { value: e.currentTarget.value })} />
                <button class="mini" onclick={() => removeEffect(ei)}>×</button>
              </div>
            {/each}
          </div>
        {/each}
        <div class="row-actions">
          <button class="mini" data-adventure-add-condition onclick={addCondition}>{t('adventure.addCondition')}</button>
          <button class="mini" data-adventure-add-effect onclick={addEffect}>{t('adventure.addEffect')}</button>
        </div>
        <p class="muted tiny">{t('adventure.typewriterNote')}</p>
      </section>
    {/if}

    {#if tab === 'quests' && quest && stage}
      <section class="adv-section" data-adventure-quests>
        <h4>{t('adventure.questsTitle')}</h4>
        <div class="grid-2">
          <label class="field"><span>{t('adventure.quest')}</span>
            <select data-adventure-quest value={quest.id} onchange={(e) => { questIdx = Math.max(0, cfg.quests.findIndex((x) => x.id === e.currentTarget.value)); stageIdx = 0; }}>
              {#each cfg.quests as q}<option value={q.id}>{i18n.locale === 'fa' ? q.nameFa : q.nameEn}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.stage')}</span>
            <select data-adventure-stage value={stage.id} onchange={(e) => (stageIdx = Math.max(0, quest.stages.findIndex((x) => x.id === e.currentTarget.value)))}>
              {#each quest.stages as st}<option value={st.id}>{st.id}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.stageNameFa')}</span><input data-adventure-stage-fa value={stage.nameFa} onchange={(e) => updateStage({ nameFa: e.currentTarget.value })} /></label>
          <label class="field"><span>{t('adventure.stageNameEn')}</span><input data-adventure-stage-en value={stage.nameEn} onchange={(e) => updateStage({ nameEn: e.currentTarget.value })} /></label>
          <label class="field"><span>{t('adventure.stageNext')}</span>
            <select value={stage.nextStageId ?? ''} onchange={(e) => updateStage({ nextStageId: e.currentTarget.value || null })}>
              <option value="">—</option>
              {#each quest.stages as st}<option value={st.id}>{st.id}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.quest')} (fa / en)</span>
            <div class="triple">
              <input value={quest.nameFa} onchange={(e) => updateQuest({ nameFa: e.currentTarget.value })} />
              <input value={quest.nameEn} onchange={(e) => updateQuest({ nameEn: e.currentTarget.value })} />
            </div>
          </label>
        </div>
        <div class="sub-head"><strong class="small">{t('adventure.objectives')} ({localizedNumber(stage.objectives.length)})</strong><button class="mini" data-adventure-add-stage onclick={addStage}>{t('adventure.addStage')}</button></div>
        {#each stage.objectives as obj}
          <div class="card-row" data-adventure-objective={obj.id}>
            <div class="triple">
              <select value={obj.kind} onchange={(e) => updateObjective(obj.id, { kind: e.currentTarget.value })}>
                {#each ['talk', 'fetch', 'return', 'reach', 'custom'] as k}<option value={k}>{k}</option>{/each}
              </select>
              <input value={obj.target} onchange={(e) => updateObjective(obj.id, { target: e.currentTarget.value })} />
              <input type="number" min="1" max="99" value={obj.count} onchange={(e) => updateObjective(obj.id, { count: n(e.currentTarget.value) })} />
            </div>
            <label class="field"><span>{t('adventure.objectiveFa')}</span><input data-adventure-obj-fa value={obj.textFa} onchange={(e) => updateObjective(obj.id, { textFa: e.currentTarget.value })} /></label>
            <label class="field"><span>{t('adventure.objectiveEn')}</span><input data-adventure-obj-en value={obj.textEn} onchange={(e) => updateObjective(obj.id, { textEn: e.currentTarget.value })} /></label>
            <label class="field"><span>{t('adventure.markerNode')}</span><input value={obj.markerNodeId ?? ''} onchange={(e) => updateObjective(obj.id, { markerNodeId: e.currentTarget.value || null })} /></label>
          </div>
        {/each}
        <div class="sub-box">
          <strong class="small">{t('adventure.rewards')} ({localizedNumber(stage.rewards.length)})</strong>
          {#each stage.rewards as rw}
            <span class="muted tiny">{rw.kind} → {rw.target} ({String(rw.value)})</span>
          {/each}
        </div>
        <p class="muted tiny">{t('adventure.questsHint')}</p>
      </section>
    {/if}

    {#if tab === 'items'}
      <section class="adv-section" data-adventure-items>
        <h4>{t('adventure.itemsTitle')} <span class="num">{localizedNumber(cfg.items.length)}</span></h4>
        <div class="row-actions"><button class="mini" data-adventure-add-item onclick={addPresetItem}>{t('adventure.addItem')}</button></div>
        {#each cfg.items as it}
          <div class="card-row" data-adventure-item={it.id}>
            <strong class="tiny">{it.icon} {it.id}</strong>
            <div class="grid-2">
              <label class="field"><span>{t('adventure.itemNameFa')}</span><input data-adventure-item-fa value={it.nameFa} onchange={(e) => updateItem(it.id, { nameFa: e.currentTarget.value })} /></label>
              <label class="field"><span>{t('adventure.itemNameEn')}</span><input value={it.nameEn} onchange={(e) => updateItem(it.id, { nameEn: e.currentTarget.value })} /></label>
              <label class="field"><span>{t('adventure.maxStack')}</span><input type="number" min="1" max="999" data-adventure-item-stack value={it.maxStack} onchange={(e) => updateItem(it.id, { maxStack: n(e.currentTarget.value), stackable: n(e.currentTarget.value) > 1, icon: it.icon })} /></label>
              <label class="field"><span>{t('adventure.weight')}</span><input type="number" min="0" max="100" step="0.05" value={it.weight} onchange={(e) => updateItem(it.id, { weight: n(e.currentTarget.value) })} /></label>
              <label class="field"><span>{t('adventure.iconSource')}</span>
                <select data-adventure-icon value={it.iconAssetId ?? ''} onchange={(e) => pickIcon(it.id, e.currentTarget.value)}>
                  <option value="">—</option>
                  {#each icons as ic}<option value={ic.id}>{ic.name}</option>{/each}
                </select>
              </label>
              <label class="field"><span>{t('adventure.equipSlot')}</span>
                <select value={it.equipSlot ?? ''} onchange={(e) => updateItem(it.id, { equipSlot: e.currentTarget.value || null })}>
                  <option value="">—</option>
                  {#each ['weapon', 'armor', 'trinket'] as sl}<option value={sl}>{sl}</option>{/each}
                </select>
              </label>
            </div>
            <label class="check-row"><input type="checkbox" checked={it.usable} onchange={(e) => updateItem(it.id, { usable: e.currentTarget.checked })} /><span>{t('adventure.usable')}</span></label>
            {#if it.iconAssetId}
              <span class="muted tiny mono" data-adventure-icon-licence={it.id}>{t('adventure.iconLicence', { licence: it.iconLicence ?? '', source: it.iconSourceUrl ?? '', hash: (it.iconHash ?? '').slice(0, 10) })}</span>
            {/if}
          </div>
        {/each}
        <h4>{t('adventure.inventoryTitle')}</h4>
        <div class="row-actions">
          {#each ['grid', 'list'] as lay}
            <button class="chip" class:active={cfg.inventory.layout === lay} data-adventure-layout={lay} onclick={() => patchInventory({ layout: lay })}>{t(('adventure.layout.' + lay) as TextKey)}</button>
          {/each}
        </div>
        <div class="grid-2">
          <label class="field"><span>{t('adventure.columns')}</span><input type="number" min="1" max="8" data-adventure-columns value={cfg.inventory.columns} onchange={(e) => patchInventory({ columns: n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('adventure.capacity')}</span><input type="number" min="1" max="64" data-adventure-capacity value={cfg.inventory.capacity} onchange={(e) => patchInventory({ capacity: n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('adventure.weightLimit')}</span><input type="number" min="0.1" max="500" step="0.5" value={cfg.inventory.weightLimit} onchange={(e) => patchInventory({ weightLimit: n(e.currentTarget.value) })} /></label>
        </div>
        <div class="checks">
          <label class="check-row"><input type="checkbox" checked={cfg.inventory.showWeight} onchange={(e) => patchInventory({ showWeight: e.currentTarget.checked })} /><span>{t('adventure.showWeight')}</span></label>
          <label class="check-row"><input type="checkbox" data-adventure-rtl checked={cfg.inventory.rtlMirror} onchange={(e) => patchInventory({ rtlMirror: e.currentTarget.checked })} /><span>{t('adventure.rtlMirror')}</span></label>
          <label class="check-row"><input type="checkbox" checked={cfg.inventory.controllerNav} onchange={(e) => patchInventory({ controllerNav: e.currentTarget.checked })} /><span>{t('adventure.controllerNav')}</span></label>
          <label class="check-row"><input type="checkbox" checked={cfg.inventory.touchNav} onchange={(e) => patchInventory({ touchNav: e.currentTarget.checked })} /><span>{t('adventure.touchNav')}</span></label>
        </div>
        <p class="muted tiny">{t('adventure.inventoryHint')}</p>
      </section>
    {/if}

    {#if tab === 'settings'}
      <section class="adv-section" data-adventure-settings>
        <h4>{t('adventure.settingsTitle')}</h4>
        <div class="grid-2">
          <label class="field"><span>{t('adventure.textSpeedPreset')}</span>
            <select data-adventure-speed-preset value={cfg.accessibility.textSpeedPreset} onchange={(e) => pickSpeedPreset(e.currentTarget.value)}>
              {#each ['slow', 'normal', 'fast', 'instant'] as sp}<option value={sp}>{sp}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('adventure.textSpeedCps')}</span><input type="number" min="5" max="200" step="1" data-adventure-speed-cps value={cfg.accessibility.textSpeedCharsPerSec} onchange={(e) => patchAccessibility({ textSpeedCharsPerSec: n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('adventure.backlog')}</span><input type="number" min="10" max="200" step="5" data-adventure-backlog value={cfg.accessibility.backlogSize} onchange={(e) => patchAccessibility({ backlogSize: n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('adventure.subtitleScale')}</span><input type="number" min="0.75" max="2" step="0.05" value={cfg.accessibility.subtitleScale} onchange={(e) => patchAccessibility({ subtitleScale: n(e.currentTarget.value) })} /></label>
        </div>
        <div class="checks">
          <label class="check-row"><input type="checkbox" checked={cfg.accessibility.skippable} onchange={(e) => patchAccessibility({ skippable: e.currentTarget.checked })} /><span>{t('adventure.skippable')}</span></label>
          <label class="check-row"><input type="checkbox" checked={cfg.accessibility.fastForward} onchange={(e) => patchAccessibility({ fastForward: e.currentTarget.checked })} /><span>{t('adventure.fastForward')}</span></label>
          <label class="check-row"><input type="checkbox" checked={cfg.accessibility.autoAdvance} onchange={(e) => patchAccessibility({ autoAdvance: e.currentTarget.checked })} /><span>{t('adventure.autoAdvance')}</span></label>
        </div>
        {#each cfg.npcs as npc}
          <div class="card-row" data-adventure-npc={npc.id}>
            <strong class="tiny">{t('adventure.npc')} · {npc.id}</strong>
            <div class="grid-2">
              <label class="field"><span>{t('adventure.promptFa')}</span><input data-adventure-npc-prompt-fa value={npc.promptFa} onchange={(e) => updateNpc(npc.id, { promptFa: e.currentTarget.value })} /></label>
              <label class="field"><span>{t('adventure.promptEn')}</span><input value={npc.promptEn} onchange={(e) => updateNpc(npc.id, { promptEn: e.currentTarget.value })} /></label>
              <label class="field"><span>{t('adventure.facingRange')}</span><input type="number" min="0.5" max="8" step="0.1" value={npc.facingRange} onchange={(e) => updateNpc(npc.id, { facingRange: n(e.currentTarget.value) })} /></label>
              <label class="field"><span>{t('adventure.scheduleStub')}</span><input value={npc.scheduleStub} onchange={(e) => updateNpc(npc.id, { scheduleStub: e.currentTarget.value })} /></label>
              <label class="field"><span>{t('adventure.reputation')}</span>
                <select value={npc.reputationVariable} onchange={(e) => updateNpc(npc.id, { reputationVariable: e.currentTarget.value })}>
                  {#each variables as v}<option value={v}>{v}</option>{/each}
                </select>
              </label>
              <label class="check-row"><input type="checkbox" checked={npc.facePlayer} onchange={(e) => updateNpc(npc.id, { facePlayer: e.currentTarget.checked })} /><span>{t('adventure.facePlayer')}</span></label>
            </div>
          </div>
        {/each}
      </section>
    {/if}

    <section class="adv-section" data-adventure-issues>
      <h4>{t('adventure.issues')}</h4>
      {#if issues.length === 0}
        <p class="ok small">{t('adventure.noIssues')}</p>
      {:else}
        {#each issues.slice(0, 8) as issue}
          <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-adventure-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
        {/each}
      {/if}
      <p class="muted tiny">{t('adventure.perfNote', { fps: localizedNumber(30), items: localizedNumber(cfg.items.length), dialogues: localizedNumber(cfg.dialogues.length) })}</p>
    </section>
  {/if}
</div>

<style>
  .adv-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .adv-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .adv-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .triple { display: grid; grid-template-columns: 1fr 0.8fr 0.8fr auto; gap: 4px; align-items: center; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field.inline { flex-direction: row; align-items: center; gap: 5px; }
  .field input, .field select, .field textarea { width: 100%; }
  .field.inline input { width: 92px; }
  .chip { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 4px 8px; border: 1px solid var(--line); border-radius: 7px; background: transparent; color: inherit; cursor: pointer; font-size: 0.78rem; }
  .chip.active { border-color: var(--accent); }
  .status-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; font-size: 0.72rem; }
  .status-grid > div { border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 1px; }
  .status-grid span { color: var(--muted); font-size: 0.64rem; }
  .card-row { border: 1px solid var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .sub-head { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .checks { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.74rem; }
  .check-row input { width: auto; }
  .sub-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .note { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .mono { font-family: ui-monospace, monospace; font-size: 0.68rem; word-break: break-all; }
</style>
