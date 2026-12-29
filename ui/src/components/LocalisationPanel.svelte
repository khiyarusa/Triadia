<script lang="ts">
  import { editor, refreshProject, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const assets = $derived(project?.assets ?? []);
  const imageAssets = $derived(assets.filter((a) => a.kind === 'texture' || a.kind === 'material' || a.kind === 'model'));

  let tab = $state<'dialogues' | 'strings' | 'files'>('dialogues');
  let localData = $state<any>(null);
  let loadError = $state('');
  let advDraft = $state<any>(null);
  let dirtyAdv = $state(false);
  let stringsDraft = $state<{ key: string; fa: string; en: string }[]>([]);
  let dirtyStrings = $state(false);
  let treeIdx = $state(0);
  let lineId = $state('');
  let boxChars = $state(42);
  let boxLines = $state(3);
  let checkFa = $state<any>(null);
  let checkEn = $state<any>(null);
  let applying = $state(false);
  let importFormat = $state<'csv' | 'json'>('csv');
  let importContent = $state('');
  let importError = $state('');
  let importResult = $state<any>(null);
  let fileInput = $state<HTMLInputElement | null>(null);

  const condOps = ['==', '!=', '>', '>=', '<', '<=', 'has'];
  const effectKinds = ['setVar', 'addVar', 'giveItem', 'takeItem', 'startQuest', 'setQuestStage', 'advanceQuest', 'addReputation', 'cameraMove'];
  const defaultVars = ['state', 'score', 'coins', 'has_lantern'];

  const tree = $derived(advDraft?.dialogues?.[treeIdx] ?? null);
  const line = $derived(tree?.lines?.find((l: any) => l.id === lineId) ?? tree?.lines?.[0] ?? null);
  const projectVarNames = $derived.by(() =>
    (localData?.variables ?? []).map((v: any) => String(v.name || v.id)).filter((x: string) => x.length > 0)
  );
  const variableIds = $derived.by(() => {
    const ids = new Set<string>(defaultVars);
    for (const n of projectVarNames) ids.add(n);
    for (const l of tree?.lines ?? []) {
      for (const c of l.conditions ?? []) if (c.variable) ids.add(String(c.variable));
      for (const e of l.effects ?? []) if (e.kind === 'setVar' || e.kind === 'addVar') ids.add(String(e.target ?? ''));
    }
    return Array.from(ids);
  });

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  async function load(pid: string) {
    try {
      const data = await api.localisation(pid);
      localData = data;
      loadError = '';
      if (!dirtyAdv || !advDraft) {
        advDraft = JSON.parse(JSON.stringify(data.adventure ?? { dialogues: [], quests: [], items: [], npcs: [] }));
        dirtyAdv = false;
        if (!tree || !tree.lines?.some((l: any) => l.id === lineId)) {
          const first = advDraft?.dialogues?.[0];
          treeIdx = 0;
          lineId = first?.lines?.[0]?.id ?? '';
        }
      }
      if (!dirtyStrings) {
        stringsDraft = (data.stringRows ?? []).map((r: any) => ({ key: r.key, fa: r.fa, en: r.en }));
        dirtyStrings = false;
      }
    } catch (e) {
      loadError = errText(e);
    }
  }

  $effect(() => {
    const pid = editor.projectId;
    const h = editor.hash;
    void h;
    if (!pid) return;
    void load(pid);
  });

  function nextId(prefix: string, existing: string[]): string {
    let n = existing.length + 1;
    while (existing.includes(`${prefix}-${n}`)) n++;
    return `${prefix}-${n}`;
  }

  function newDialogue() {
    if (!advDraft) advDraft = { dialogues: [], quests: [], items: [], npcs: [] };
    const ids: string[] = (advDraft.dialogues ?? []).map((t: any) => t.id);
    const id = nextId('dialogue', ids);
    const treeObj = {
      id,
      nameFa: 'گفت‌وگوی تازه',
      nameEn: 'New dialogue',
      npcNodeId: '',
      startLineId: 'start',
      repeatable: true,
      lines: [
        {
          id: 'start',
          speakerFa: 'راوی',
          speakerEn: 'Narrator',
          textFa: 'سلام! به دهکده خوش اومدی. کجا می‌خوای بری؟',
          textEn: 'Hello! Welcome to the village. Where do you want to go?',
          portraitAssetId: null,
          voiceAssetId: null,
          voiceStub: true,
          textSpeed: null,
          cameraMove: null,
          timelineCue: null,
          conditions: [],
          effects: [],
          nextLineId: null,
          choices: [
            { id: 'choice-1', textFa: 'بریم بازار', textEn: 'To the market', nextLineId: 'market', conditions: [], effects: [], once: false },
            { id: 'choice-2', textFa: 'فعلاً نه', textEn: 'Not now', nextLineId: 'bye', conditions: [], effects: [], once: false }
          ],
          ending: false
        },
        {
          id: 'market',
          speakerFa: 'راوی',
          speakerEn: 'Narrator',
          textFa: 'بازار شلوغه؛ فانوس گم‌شده شاید همون‌جا باشه.',
          textEn: 'The market is busy; the lost lantern might be there.',
          portraitAssetId: null,
          voiceAssetId: null,
          voiceStub: true,
          textSpeed: null,
          cameraMove: null,
          timelineCue: null,
          conditions: [],
          effects: [{ kind: 'setVar', target: 'state', value: 'market' }],
          nextLineId: 'bye',
          choices: [],
          ending: false
        },
        {
          id: 'bye',
          speakerFa: 'راوی',
          speakerEn: 'Narrator',
          textFa: 'خداحافظ!',
          textEn: 'Goodbye!',
          portraitAssetId: null,
          voiceAssetId: null,
          voiceStub: true,
          textSpeed: null,
          cameraMove: null,
          timelineCue: null,
          conditions: [],
          effects: [],
          nextLineId: null,
          choices: [],
          ending: true
        }
      ]
    };
    advDraft.dialogues = [...(advDraft.dialogues ?? []), treeObj];
    treeIdx = advDraft.dialogues.length - 1;
    lineId = 'start';
    dirtyAdv = true;
    void runPreviewCheck();
  }

  function addLine() {
    if (!tree) return;
    const id = nextId('line', tree.lines.map((l: any) => l.id));
    tree.lines = [...tree.lines, {
      id,
      speakerFa: 'راوی',
      speakerEn: 'Narrator',
      textFa: 'متن تازه',
      textEn: 'New line',
      portraitAssetId: null,
      voiceAssetId: null,
      voiceStub: true,
      textSpeed: null,
      cameraMove: null,
      timelineCue: null,
      conditions: [],
      effects: [],
      nextLineId: null,
      choices: [],
      ending: true
    }];
    lineId = id;
    dirtyAdv = true;
  }

  function removeLine() {
    if (!tree || !line) return;
    if (tree.lines.length <= 1) {
      toast(t('loc.needOneLine'), 'error');
      return;
    }
    tree.lines = tree.lines.filter((l: any) => l.id !== line.id);
    if (tree.startLineId === line.id) tree.startLineId = tree.lines[0].id;
    lineId = tree.lines[0].id;
    dirtyAdv = true;
  }

  function addChoice() {
    if (!line) return;
    const id = nextId('choice', (line.choices ?? []).map((c: any) => c.id));
    line.choices = [...(line.choices ?? []), { id, textFa: 'انتخاب تازه', textEn: 'New choice', nextLineId: null, conditions: [], effects: [], once: false }];
    dirtyAdv = true;
  }

  function removeChoice(idx: number) {
    if (!line) return;
    line.choices = line.choices.filter((_: any, i: number) => i !== idx);
    dirtyAdv = true;
  }

  function addCondition(owner: any) {
    const first = projectVarNames[0] || 'has_lantern';
    owner.conditions = [...(owner.conditions ?? []), { variable: first, op: '==', value: '1' }];
    dirtyAdv = true;
  }
  function removeCondition(owner: any, idx: number) {
    owner.conditions = owner.conditions.filter((_: any, i: number) => i !== idx);
    dirtyAdv = true;
  }
  function addEffect(owner: any) {
    owner.effects = [...(owner.effects ?? []), { kind: 'setVar', target: 'state', value: 'done' }];
    dirtyAdv = true;
  }
  function removeEffect(owner: any, idx: number) {
    owner.effects = owner.effects.filter((_: any, i: number) => i !== idx);
    dirtyAdv = true;
  }

  function unreachableSet(treeObj: any): Set<string> {
    const result = new Set<string>();
    if (!treeObj || !treeObj.lines?.length) return result;
    const ids = new Set<string>(treeObj.lines.map((l: any) => l.id));
    if (!ids.has(treeObj.startLineId)) {
      for (const id of ids) result.add(id);
      return result;
    }
    const seen = new Set<string>();
    const stack = [treeObj.startLineId];
    while (stack.length) {
      const cur = stack.pop()!;
      if (seen.has(cur)) continue;
      seen.add(cur);
      const l = treeObj.lines.find((x: any) => x.id === cur);
      if (!l) continue;
      if (l.nextLineId && ids.has(l.nextLineId)) stack.push(l.nextLineId);
      for (const c of l.choices ?? []) if (c.nextLineId && ids.has(c.nextLineId)) stack.push(c.nextLineId);
    }
    for (const id of ids) if (!seen.has(id)) result.add(id);
    return result;
  }

  const graph = $derived.by(() => {
    if (!tree) return { nodes: [] as any[], edges: [] as any[], unreachable: new Set<string>(), height: 80, pos: new Map<string, { x: number; y: number }>() };
    const unreachable = unreachableSet(tree);
    const nodes = tree.lines.map((l: any, i: number) => ({
      ...l,
      index: i,
      x: (i % 2) * 168 + 8,
      y: Math.floor(i / 2) * 72 + 10
    }));
    const pos = new Map<string, { x: number; y: number }>();
    for (const n of nodes) pos.set(n.id, { x: n.x, y: n.y });
    const edges: any[] = [];
    for (const l of tree.lines) {
      if (l.nextLineId && pos.has(l.nextLineId)) {
        edges.push({ from: l.id, to: l.nextLineId, label: l.id, kind: 'next' });
      }
      for (const c of l.choices ?? []) {
        if (c.nextLineId && pos.has(c.nextLineId)) edges.push({ from: l.id, to: c.nextLineId, label: c.id, kind: 'choice' });
      }
    }
    const rows = Math.ceil(nodes.length / 2);
    return { nodes, edges, unreachable, height: Math.max(90, rows * 72 + 16), pos };
  });

  let checkTimer: ReturnType<typeof setTimeout> | null = null;
  async function runPreviewCheck() {
    const pid = editor.projectId;
    if (!pid || !line) {
      checkFa = null;
      checkEn = null;
      return;
    }
    if (checkTimer) clearTimeout(checkTimer);
    const faText = String(line.textFa ?? '');
    const enText = String(line.textEn ?? '');
    checkTimer = setTimeout(async () => {
      try {
        const [fa, en] = await Promise.all([
          api.localisationCheck(pid, { text: faText, locale: 'fa', widthChars: Number(boxChars), maxLines: Number(boxLines) }),
          api.localisationCheck(pid, { text: enText, locale: 'en', widthChars: Number(boxChars), maxLines: Number(boxLines) })
        ]);
        checkFa = fa;
        checkEn = en;
      } catch {
        checkFa = null;
        checkEn = null;
      }
    }, 120);
  }

  $effect(() => {
    const txt = line?.textFa;
    const txtEn = line?.textEn;
    const w = boxChars;
    const h = boxLines;
    void txt;
    void txtEn;
    void w;
    void h;
    void runPreviewCheck();
  });

  const missingList = $derived<any[]>(localData?.report?.missing ?? []);

  async function applyDialogue() {
    if (!advDraft || applying) return;
    applying = true;
    try {
      const ok = await runCommands([{ type: 'setAdventureConfig', adventure: JSON.parse(JSON.stringify(advDraft)) }]);
      if (ok) {
        dirtyAdv = false;
        await refreshProject();
        toast(t('loc.dialogueApplied'), 'ok');
      }
    } finally {
      applying = false;
    }
  }

  function addStringRow() {
    const keys = stringsDraft.map((r) => r.key);
    let n = stringsDraft.length + 1;
    let key = `text.new${n}`;
    while (keys.includes(key)) {
      n++;
      key = `text.new${n}`;
    }
    stringsDraft = [...stringsDraft, { key, fa: '', en: '' }];
    dirtyStrings = true;
  }

  function removeStringRow(idx: number) {
    stringsDraft = stringsDraft.filter((_, i) => i !== idx);
    dirtyStrings = true;
  }

  async function saveStrings() {
    if (applying) return;
    applying = true;
    try {
      const fa: Record<string, string> = {};
      const en: Record<string, string> = {};
      for (const row of stringsDraft) {
        const key = row.key.trim();
        if (!key) continue;
        fa[key] = row.fa;
        en[key] = row.en;
      }
      const ok = await runCommands([
        { type: 'setStrings', locale: 'fa', entries: fa },
        { type: 'setStrings', locale: 'en', entries: en }
      ]);
      if (ok) {
        dirtyStrings = false;
        await refreshProject();
        toast(t('loc.stringsSaved'), 'ok');
      }
    } finally {
      applying = false;
    }
  }

  function rowReport(key: string): any | null {
    return (localData?.stringRows ?? []).find((r: any) => r.key === key) ?? null;
  }

  async function doImport() {
    const pid = editor.projectId;
    if (!pid || !importContent.trim()) {
      importError = t('loc.importEmpty');
      return;
    }
    importError = '';
    importResult = null;
    applying = true;
    try {
      const res = await api.importTranslations(pid, {
        format: importFormat,
        content: importContent,
        actor: { kind: 'user' }
      });
      importResult = res.report;
      dirtyAdv = false;
      dirtyStrings = false;
      await refreshProject();
      toast(t('loc.importOk', { missing: localizedNumber(res.report?.missing?.length ?? 0) }), 'ok');
    } catch (e) {
      importError = errText(e);
    } finally {
      applying = false;
    }
  }

  function onImportFile(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    const reader = new FileReader();
    reader.onload = () => {
      importContent = String(reader.result ?? '');
      if (f.name.toLowerCase().endsWith('.json')) importFormat = 'json';
      else importFormat = 'csv';
    };
    reader.readAsText(f);
  }
</script>

<div class="loc-panel" data-loc-panel>
  <h3>{t('loc.title')}</h3>
  <p class="muted small">{t('loc.intro')}</p>
  <div class="loc-tabs" role="tablist">
    <button class="mini" class:active={tab === 'dialogues'} data-loc-tab="dialogues" onclick={() => (tab = 'dialogues')}>
      {t('loc.tabDialogues')}
    </button>
    <button class="mini" class:active={tab === 'strings'} data-loc-tab="strings" onclick={() => (tab = 'strings')}>
      {t('loc.tabStrings')}
    </button>
    <button class="mini" class:active={tab === 'files'} data-loc-tab="files" onclick={() => (tab = 'files')}>
      {t('loc.tabFiles')}
    </button>
  </div>
  {#if loadError}
    <p class="warn-line">{loadError}</p>
  {/if}

  {#if tab === 'dialogues'}
    <div class="row-head">
      <select bind:value={treeIdx} data-loc-tree aria-label={t('loc.dialogueTree')}>
        {#each advDraft?.dialogues ?? [] as treeObj, i}
          <option value={i}>{(i18n.locale === 'fa' ? treeObj.nameFa : treeObj.nameEn) || treeObj.id}</option>
        {/each}
      </select>
      <button class="mini primary" data-loc-new-dialogue onclick={newDialogue}>{t('loc.newDialogue')}</button>
    </div>
    {#if tree}
      <div class="tree-fields">
        <label class="field-row">
          <span>{t('loc.treeNameFa')}</span>
          <input dir="rtl" value={tree.nameFa} oninput={(e) => { tree.nameFa = e.currentTarget.value; dirtyAdv = true; }} data-loc-tree-name-fa />
        </label>
        <label class="field-row">
          <span>{t('loc.treeNameEn')}</span>
          <input dir="ltr" value={tree.nameEn} oninput={(e) => { tree.nameEn = e.currentTarget.value; dirtyAdv = true; }} data-loc-tree-name-en />
        </label>
        <label class="field-row">
          <span>{t('loc.startLine')}</span>
          <select value={tree.startLineId} onchange={(e) => { tree.startLineId = e.currentTarget.value; dirtyAdv = true; }} data-loc-start-line>
            {#each tree.lines as l (l.id)}
              <option value={l.id}>{l.id}</option>
            {/each}
          </select>
        </label>
      </div>
      <div class="graph-wrap">
        <svg class="graph" viewBox="0 0 336 {graph.height}" role="img" aria-label={t('loc.graphLabel')}>
          {#each graph.edges as edge}
            {@const a = graph.pos.get(edge.from)}
            {@const b = graph.pos.get(edge.to)}
            {#if a && b}
              <line
                x1={a.x + 70}
                y1={a.y + 22}
                x2={b.x + 70}
                y2={b.y + 22}
                stroke={edge.kind === 'choice' ? '#ffb703' : '#4dd4c6'}
                stroke-width="1.6"
                stroke-dasharray={edge.kind === 'choice' ? '4 3' : ''}
              />
            {/if}
          {/each}
          {#each graph.nodes as n}
            <g
              class="graph-node"
              data-graph-node={n.id}
              role="button"
              tabindex="0"
              onclick={() => (lineId = n.id)}
              onkeydown={(e) => e.key === 'Enter' && (lineId = n.id)}
            >
              <rect
                x={n.x}
                y={n.y}
                width="144"
                height="48"
                rx="7"
                fill={lineId === n.id ? 'rgba(77,212,198,0.22)' : 'rgba(255,255,255,0.05)'}
                stroke={graph.unreachable.has(n.id) ? '#ff5d5d' : lineId === n.id ? '#4dd4c6' : 'rgba(255,255,255,0.18)'}
                stroke-width="1.4"
              />
              <text x={n.x + 7} y={n.y + 15} fill="#e8eef0" font-size="9" font-family="Vazirmatn, sans-serif">
                {n.id}{n.id === tree.startLineId ? ' ★' : ''}{graph.unreachable.has(n.id) ? ' ⚠' : ''}
              </text>
              <text x={n.x + 7} y={n.y + 29} fill="#9fb0b5" font-size="8" font-family="Vazirmatn, sans-serif">
                {(n.speakerFa || n.speakerEn || '').slice(0, 20)}
              </text>
              <text x={n.x + 7} y={n.y + 41} fill="#c8d6da" font-size="8" font-family="Vazirmatn, sans-serif">
                {(n.textFa || n.textEn || '').slice(0, 26)}…
              </text>
            </g>
          {/each}
        </svg>
      </div>
      <p class="muted tiny num" data-loc-graph-summary>
        {t('loc.graphSummary', {
          nodes: localizedNumber(tree.lines.length),
          edges: localizedNumber(graph.edges.length),
          unreachable: localizedNumber(graph.unreachable.size)
        })}
      </p>
      <div class="line-actions">
        <button class="mini" data-loc-add-line onclick={addLine}>{t('loc.addLine')}</button>
        <button class="mini danger" data-loc-remove-line onclick={removeLine}>{t('loc.removeLine')}</button>
        <button class="mini primary" data-loc-apply-dialogue disabled={applying} onclick={applyDialogue}>
          {t('loc.applyDialogue')}
        </button>
        {#if dirtyAdv}<span class="pill warn">{t('loc.unsaved')}</span>{/if}
      </div>
      {#if line}
        <div class="line-editor" data-loc-line-editor={line.id}>
          <div class="row-head">
            <strong>{t('loc.editingLine', { id: line.id })}</strong>
            <label class="check-row">
              <input type="checkbox" checked={line.ending} onchange={(e) => { line.ending = e.currentTarget.checked; dirtyAdv = true; }} data-loc-ending />
              <span>{t('loc.ending')}</span>
            </label>
          </div>
          <div class="field-grid two">
            <label class="field-row">
              <span>{t('loc.speakerFa')}</span>
              <input dir="rtl" value={line.speakerFa} oninput={(e) => { line.speakerFa = e.currentTarget.value; dirtyAdv = true; }} data-loc-speaker-fa />
            </label>
            <label class="field-row">
              <span>{t('loc.speakerEn')}</span>
              <input dir="ltr" value={line.speakerEn} oninput={(e) => { line.speakerEn = e.currentTarget.value; dirtyAdv = true; }} data-loc-speaker-en />
            </label>
          </div>
          <label class="field-block">
            <span>{t('loc.textFa')}</span>
            <textarea dir="rtl" rows="3" value={line.textFa} oninput={(e) => { line.textFa = e.currentTarget.value; dirtyAdv = true; }} data-loc-text-fa></textarea>
          </label>
          <label class="field-block">
            <span>{t('loc.textEn')}</span>
            <textarea dir="ltr" rows="3" value={line.textEn} oninput={(e) => { line.textEn = e.currentTarget.value; dirtyAdv = true; }} data-loc-text-en></textarea>
          </label>
          <div class="field-grid two">
            <label class="field-row">
              <span>{t('loc.portrait')}</span>
              <select
                value={line.portraitAssetId ?? ''}
                onchange={(e) => { line.portraitAssetId = e.currentTarget.value || null; dirtyAdv = true; }}
                data-loc-portrait
              >
                <option value="">{t('loc.none')}</option>
                {#each imageAssets as a (a.id)}
                  <option value={a.id}>{a.originalName || a.id}</option>
                {/each}
              </select>
            </label>
            <label class="field-row">
              <span>{t('loc.nextLine')}</span>
              <select
                value={line.nextLineId ?? ''}
                onchange={(e) => { line.nextLineId = e.currentTarget.value || null; dirtyAdv = true; }}
                data-loc-next-line
              >
                <option value="">{t('loc.noNext')}</option>
                {#each tree.lines as l (l.id)}
                  {#if l.id !== line.id}<option value={l.id}>{l.id}</option>{/if}
                {/each}
              </select>
            </label>
          </div>

          <div class="sub-section">
            <div class="sub-head">
              <strong>{t('loc.conditions')}</strong>
              <button class="mini" data-loc-add-condition onclick={() => addCondition(line)}>{t('loc.addCondition')}</button>
            </div>
            {#each line.conditions ?? [] as cond, ci}
              <div class="cond-row" data-loc-condition>
                <input list="loc-vars" value={cond.variable} oninput={(e) => { cond.variable = e.currentTarget.value; dirtyAdv = true; }} aria-label={t('loc.variable')} />
                <select value={cond.op} onchange={(e) => { cond.op = e.currentTarget.value; dirtyAdv = true; }}>
                  {#each condOps as op}<option value={op}>{op}</option>{/each}
                </select>
                <input value={String(cond.value ?? '')} oninput={(e) => { cond.value = e.currentTarget.value; dirtyAdv = true; }} aria-label={t('loc.value')} />
                <button class="mini danger" onclick={() => removeCondition(line, ci)}>×</button>
              </div>
            {/each}
            <div class="sub-head">
              <strong>{t('loc.effects')}</strong>
              <button class="mini" data-loc-add-effect onclick={() => addEffect(line)}>{t('loc.addEffect')}</button>
            </div>
            {#each line.effects ?? [] as eff, ei}
              <div class="cond-row" data-loc-effect>
                <select value={eff.kind} onchange={(e) => { eff.kind = e.currentTarget.value; dirtyAdv = true; }}>
                  {#each effectKinds as k}<option value={k}>{k}</option>{/each}
                </select>
                <input list="loc-vars" value={eff.target} oninput={(e) => { eff.target = e.currentTarget.value; dirtyAdv = true; }} aria-label={t('loc.target')} />
                <input value={String(eff.value ?? '')} oninput={(e) => { eff.value = e.currentTarget.value; dirtyAdv = true; }} aria-label={t('loc.value')} />
                <button class="mini danger" onclick={() => removeEffect(line, ei)}>×</button>
              </div>
            {/each}
            <datalist id="loc-vars">
              {#each variableIds as v}<option value={v}></option>{/each}
            </datalist>
          </div>

          <div class="sub-section">
            <div class="sub-head">
              <strong>{t('loc.choices')}</strong>
              <button class="mini" data-loc-add-choice onclick={addChoice}>{t('loc.addChoice')}</button>
            </div>
            {#each line.choices ?? [] as ch, chi}
              <div class="choice-card" data-loc-choice={ch.id}>
                <div class="cond-row">
                  <input value={ch.id} oninput={(e) => { ch.id = e.currentTarget.value; dirtyAdv = true; }} aria-label={t('loc.choiceId')} />
                  <select value={ch.nextLineId ?? ''} onchange={(e) => { ch.nextLineId = e.currentTarget.value || null; dirtyAdv = true; }}>
                    <option value="">{t('loc.noNext')}</option>
                    {#each tree.lines as l (l.id)}<option value={l.id}>{l.id}</option>{/each}
                  </select>
                  <button class="mini danger" onclick={() => removeChoice(chi)}>×</button>
                </div>
                <input dir="rtl" value={ch.textFa} oninput={(e) => { ch.textFa = e.currentTarget.value; dirtyAdv = true; }} placeholder={t('loc.textFa')} data-loc-choice-fa />
                <input dir="ltr" value={ch.textEn} oninput={(e) => { ch.textEn = e.currentTarget.value; dirtyAdv = true; }} placeholder={t('loc.textEn')} data-loc-choice-en />
                <div class="sub-head">
                  <span class="muted tiny">{t('loc.conditions')}</span>
                  <button class="mini" onclick={() => addCondition(ch)}>+</button>
                </div>
                {#each ch.conditions ?? [] as cond, cci}
                  <div class="cond-row">
                    <input list="loc-vars" value={cond.variable} oninput={(e) => { cond.variable = e.currentTarget.value; dirtyAdv = true; }} />
                    <select value={cond.op} onchange={(e) => { cond.op = e.currentTarget.value; dirtyAdv = true; }}>
                      {#each condOps as op}<option value={op}>{op}</option>{/each}
                    </select>
                    <input value={String(cond.value ?? '')} oninput={(e) => { cond.value = e.currentTarget.value; dirtyAdv = true; }} />
                    <button class="mini danger" onclick={() => removeCondition(ch, cci)}>×</button>
                  </div>
                {/each}
              </div>
            {/each}
          </div>
        </div>
        <div class="preview-box" data-loc-preview>
          <div class="sub-head">
            <strong>{t('loc.preview')}</strong>
            <span class="box-controls">
              <label>{t('loc.boxChars')} <input type="number" min="8" max="120" value={boxChars} oninput={(e) => (boxChars = Number(e.currentTarget.value))} data-loc-box-chars /></label>
              <label>{t('loc.boxLines')} <input type="number" min="1" max="10" value={boxLines} oninput={(e) => (boxLines = Number(e.currentTarget.value))} data-loc-box-lines /></label>
            </span>
          </div>
          <div class="preview-card" dir="rtl">
            <span class="preview-speaker">{line.speakerFa || '—'}</span>
            <p>{line.textFa}</p>
            {#if line.choices?.length}
              <ul class="preview-choices">
                {#each line.choices as ch}<li>{ch.textFa}</li>{/each}
              </ul>
            {/if}
            {#if checkFa}
              <div class="checks" data-loc-check-fa>
                <span class="pill" class:ok={!checkFa.overflow.overflow} class:warn={checkFa.overflow.overflow}>
                  {checkFa.overflow.messageFa}
                </span>
                {#each checkFa.shaping.checks as chk}
                  <span class="pill" class:ok={chk.severity === 'ok'} class:warn={chk.severity === 'warning'} class:bad={chk.severity === 'error'}>
                    {i18n.locale === 'fa' ? chk.messageFa : chk.messageEn}
                  </span>
                {/each}
              </div>
            {/if}
          </div>
          <div class="preview-card" dir="ltr">
            <span class="preview-speaker">{line.speakerEn || '—'}</span>
            <p>{line.textEn}</p>
            {#if line.choices?.length}
              <ul class="preview-choices">
                {#each line.choices as ch}<li>{ch.textEn}</li>{/each}
              </ul>
            {/if}
            {#if checkEn}
              <div class="checks" data-loc-check-en>
                <span class="pill" class:ok={!checkEn.overflow.overflow} class:warn={checkEn.overflow.overflow}>
                  {checkEn.overflow.messageEn}
                </span>
                {#each checkEn.shaping.checks as chk}
                  <span class="pill" class:ok={chk.severity === 'ok'} class:warn={chk.severity === 'warning'} class:bad={chk.severity === 'error'}>
                    {i18n.locale === 'fa' ? chk.messageFa : chk.messageEn}
                  </span>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/if}
    {:else}
      <p class="muted small">{t('loc.noDialogues')}</p>
    {/if}
  {:else if tab === 'strings'}
    <div class="sub-head">
      <strong>{t('loc.stringTable')}</strong>
      <span class="row-actions">
        <button class="mini" data-loc-add-string onclick={addStringRow}>{t('loc.addRow')}</button>
        <button class="mini primary" data-loc-save-strings disabled={applying || !dirtyStrings} onclick={saveStrings}>
          {t('loc.saveStrings')}
        </button>
      </span>
    </div>
    {#if dirtyStrings}<span class="pill warn">{t('loc.unsaved')}</span>{/if}
    <div class="string-list">
      {#each stringsDraft as row, ri}
        {@const rep = rowReport(row.key)}
        <div class="string-row" data-loc-string={row.key}>
          <input class="key-input" dir="ltr" value={row.key} oninput={(e) => { row.key = e.currentTarget.value; dirtyStrings = true; }} aria-label={t('loc.key')} data-loc-string-key />
          <input dir="rtl" value={row.fa} oninput={(e) => { row.fa = e.currentTarget.value; dirtyStrings = true; }} placeholder={t('loc.textFa')} data-loc-string-fa />
          <input dir="ltr" value={row.en} oninput={(e) => { row.en = e.currentTarget.value; dirtyStrings = true; }} placeholder={t('loc.textEn')} data-loc-string-en />
          <div class="row-checks">
            {#if !row.fa.trim() || !row.en.trim()}
              <span class="pill bad" data-loc-missing>{t('loc.missingOne')}</span>
            {/if}
            {#if rep?.shapingFa?.checks?.some((c: any) => c.severity === 'error')}
              <span class="pill bad" data-loc-string-shaping-fa>fa shaping</span>
            {/if}
            {#if rep?.shapingEn?.checks?.some((c: any) => c.severity === 'error')}
              <span class="pill bad" data-loc-string-shaping-en>en shaping</span>
            {/if}
            {#if rep?.overflowFa?.overflow || rep?.overflowEn?.overflow}
              <span class="pill warn" data-loc-string-overflow>{t('loc.overflowBadge')}</span>
            {/if}
            <button class="mini danger" onclick={() => removeStringRow(ri)}>×</button>
          </div>
        </div>
      {/each}
    </div>
    <div class="report-box" data-missing-report>
      <strong>
        {t('loc.missingTitle', {
          checked: localizedNumber(localData?.report?.checked ?? 0),
          missing: localizedNumber(localData?.report?.missing?.length ?? 0)
        })}
      </strong>
      {#if missingList.length === 0}
        <p class="ok-line">{t('loc.missingNone')}</p>
      {:else}
        <ul class="missing-list">
          {#each missingList.slice(0, 40) as m}
            <li data-missing-key={m.key}><code>{m.key}</code> <span class="pill warn">{m.locale}</span></li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="issues-box">
      {#each localData?.issues ?? [] as issue}
        <p class="warn-line">{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
      {/each}
    </div>
  {:else}
    <div class="files-box">
      <strong>{t('loc.exportTitle')}</strong>
      <p class="muted small">{t('loc.exportHint')}</p>
      <div class="row-actions">
        <a class="mini" href={api.translationsExportUrl(editor.projectId, 'csv')} target="_blank" rel="noreferrer" data-loc-export-csv>
          {t('loc.exportCsv')}
        </a>
        <a class="mini" href={api.translationsExportUrl(editor.projectId, 'json')} target="_blank" rel="noreferrer" data-loc-export-json>
          {t('loc.exportJson')}
        </a>
      </div>
      <strong>{t('loc.importTitle')}</strong>
      <p class="muted small">{t('loc.importHint')}</p>
      <div class="row-actions">
        <select bind:value={importFormat} data-loc-import-format>
          <option value="csv">CSV</option>
          <option value="json">JSON</option>
        </select>
        <input type="file" accept=".csv,.json,text/csv,application/json" onchange={onImportFile} />
      </div>
      <textarea
        class="import-text"
        rows="6"
        dir="ltr"
        bind:value={importContent}
        placeholder="key,fa,en,source"
        data-loc-import-content
      ></textarea>
      {#if importError}<p class="warn-line" data-loc-import-error>{importError}</p>{/if}
      <button class="mini primary" data-loc-import onclick={doImport} disabled={applying}>
        {t('loc.importButton')}
      </button>
      {#if importResult}
        <p class="ok-line" data-loc-import-result>
          {t('loc.importResult', {
            checked: localizedNumber(importResult.checked ?? 0),
            missing: localizedNumber(importResult.missing?.length ?? 0)
          })}
        </p>
      {/if}
      <div class="report-box">
        <strong>
          {t('loc.missingTitle', {
            checked: localizedNumber(localData?.report?.checked ?? 0),
            missing: localizedNumber(localData?.report?.missing?.length ?? 0)
          })}
        </strong>
        {#if missingList.length === 0}
          <p class="ok-line">{t('loc.missingNone')}</p>
        {:else}
          <ul class="missing-list">
            {#each missingList.slice(0, 24) as m}
              <li><code>{m.key}</code> <span class="pill warn">{m.locale}</span></li>
            {/each}
          </ul>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .loc-panel { display: flex; flex-direction: column; gap: 8px; font-size: 12px; padding: 2px 2px 20px; }
  h3 { margin: 2px 0; font-size: 13px; }
  .loc-tabs { display: flex; gap: 6px; flex-wrap: wrap; }
  .loc-tabs .mini.active { border-color: var(--accent); color: var(--accent); }
  .row-head { display: flex; align-items: center; gap: 6px; justify-content: space-between; flex-wrap: wrap; }
  .tree-fields .field-row, .field-grid.two .field-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
  .field-grid.two { display: grid; grid-template-columns: 1fr; gap: 4px; }
  .field-row input, .field-row select { width: 160px; max-width: 55%; }
  .field-block { display: flex; flex-direction: column; gap: 3px; margin-top: 4px; }
  .field-block textarea { width: 100%; resize: vertical; font-family: Vazirmatn, sans-serif; font-size: 12px; }
  .graph-wrap { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; background: rgba(0,0,0,0.18); overflow-x: auto; }
  .graph { width: 100%; min-width: 280px; display: block; }
  .graph-node { cursor: pointer; }
  .line-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .line-editor { display: flex; flex-direction: column; gap: 5px; border-top: 1px dashed rgba(255,255,255,0.14); padding-top: 8px; }
  .sub-section { display: flex; flex-direction: column; gap: 4px; margin-top: 5px; padding: 6px; border-radius: 7px; background: rgba(255,255,255,0.03); }
  .sub-head { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .cond-row { display: flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .cond-row input, .cond-row select { min-width: 0; flex: 1 1 70px; font-size: 11px; }
  .choice-card { display: flex; flex-direction: column; gap: 3px; padding: 5px; border-radius: 6px; background: rgba(255,183,3,0.05); }
  .preview-box { display: flex; flex-direction: column; gap: 6px; margin-top: 8px; border-top: 1px dashed rgba(255,255,255,0.14); padding-top: 8px; }
  .box-controls { display: flex; gap: 8px; align-items: center; font-size: 10px; }
  .box-controls input { width: 46px; }
  .preview-card { border: 1px solid rgba(77,212,198,0.35); border-radius: 8px; padding: 8px 10px; background: rgba(77,212,198,0.06); }
  .preview-card p { margin: 4px 0; line-height: 1.7; font-size: 12px; }
  .preview-speaker { font-size: 10px; opacity: 0.8; font-weight: 600; }
  .preview-choices { margin: 4px 0 0; padding-inline-start: 16px; font-size: 11px; opacity: 0.9; }
  .checks { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 5px; }
  .string-list { display: flex; flex-direction: column; gap: 6px; }
  .string-row { display: flex; flex-direction: column; gap: 4px; padding: 6px; border: 1px solid rgba(255,255,255,0.09); border-radius: 7px; }
  .string-row input { width: 100%; font-size: 11px; }
  .string-row .key-input { font-family: ui-monospace, monospace; font-size: 10px; }
  .row-checks { display: flex; gap: 5px; align-items: center; flex-wrap: wrap; }
  .row-actions { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .report-box, .files-box { display: flex; flex-direction: column; gap: 6px; border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 8px; }
  .missing-list { list-style: none; padding: 0; margin: 4px 0 0; display: flex; flex-direction: column; gap: 3px; max-height: 180px; overflow-y: auto; font-size: 10.5px; }
  .ok-line { margin: 2px 0; color: #4dd4c6; font-size: 11px; }
  .warn-line { margin: 2px 0; color: #ffb703; font-size: 10.5px; line-height: 1.45; }
  .issues-box { border-top: 1px dashed rgba(255,255,255,0.14); padding-top: 6px; }
  .import-text { width: 100%; font-family: ui-monospace, monospace; font-size: 10px; }
  .pill.bad { background: rgba(255,93,93,0.18); color: #ff9c9c; }
  .tiny { font-size: 9.5px; margin: 0; }
</style>
