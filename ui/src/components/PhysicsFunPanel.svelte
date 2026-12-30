<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let report = $state<any>(null);
  let draft = $state<any>({ destructibles: [], joints: [], ragdolls: [] });
  let previewDiff = $state<any>(null);
  let cost = $state<any>(null);
  let issues = $state<any[]>([]);
  let sentencesFa = $state<string[]>([]);
  let sentencesEn = $state<string[]>([]);
  let error = $state('');
  let busy = $state('');

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }
  function applyReport(res: any, keepDraft = false) {
    report = res;
    if (!keepDraft) draft = JSON.parse(JSON.stringify(res.config ?? { destructibles: [], joints: [], ragdolls: [] }));
    issues = res.issues ?? [];
    cost = res.cost ?? null;
    sentencesFa = res.sentencesFa ?? [];
    sentencesEn = res.sentencesEn ?? [];
  }
  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      applyReport(await api.physicsFun(pid));
      error = '';
    } catch (e) { error = errText(e); }
  }
  async function doPreview() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'preview'; error = '';
    try {
      const res = await api.physicsFunPreview(pid, { physicsFunConfig: draft });
      previewDiff = res.preview?.diff ?? null;
      report = { ...report, nodeNames: report?.nodeNames };
      cost = res.cost ?? cost; issues = res.issues ?? [];
      sentencesFa = res.sentencesFa ?? []; sentencesEn = res.sentencesEn ?? [];
      applyReport({ ...report, config: draft, cost: res.cost, issues: res.issues, sentencesFa, sentencesEn }, true);
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doApply() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'apply'; error = '';
    try {
      const res = await api.physicsFunApply(pid, { physicsFunConfig: draft, confirmed: true });
      previewDiff = res.outcome?.diff ?? null;
      applyReport(res.report ?? {});
      await refreshProject();
      toast(t('phys.applied'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doUndo() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'undo';
    try {
      await api.undo(pid);
      await refreshProject();
      await loadAll();
      toast(t('phys.undone'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  function loadPreset(p: any) {
    draft = JSON.parse(JSON.stringify(p.config));
    previewDiff = null; issues = []; error = '';
  }
  function addDestructible() {
    const n = (draft.destructibles?.length ?? 0) + 1;
    const node = report?.meshNodes?.[0]?.id ?? '';
    draft = { ...draft, destructibles: [...(draft.destructibles ?? []), { id: `crate-${n}`, nodeId: node, preset: 'crate', health: 100, debrisPieces: 6, debrisLifetimeSecs: 6, fadeSecs: 1, impulseThreshold: 4, colliderSize: [1, 1, 1], preCutAssetId: '' }] };
  }
  function addJoint() {
    const n = (draft.joints?.length ?? 0) + 1;
    const nodes = report?.meshNodes ?? [];
    draft = { ...draft, joints: [...(draft.joints ?? []), { id: `joint-${n}`, kind: 'hinge', nodeA: nodes[0]?.id ?? '', nodeB: nodes[1]?.id ?? nodes[0]?.id ?? '', anchorA: [0, 0, 0], anchorB: [0, 0, 0], axis: [0, 1, 0], lowerLimit: -1, upperLimit: 1, maxLength: 2, segments: 6, stiffness: 1 }] };
  }
  function addRagdoll() {
    const n = (draft.ragdolls?.length ?? 0) + 1;
    const ch = report?.characters?.[0];
    draft = { ...draft, ragdolls: [...(draft.ragdolls ?? []), { id: `ragdoll-${n}`, characterId: ch?.id ?? '', nodeId: ch ? '' : (report?.meshNodes?.[0]?.id ?? ''), rootBone: 'hips', boneNodes: ['hips', 'chest', 'head', 'arm_l', 'arm_r', 'leg_l', 'leg_r'], blendInSecs: 0.25, blendOutSecs: 0.25, maxAngularSpeed: 10, autoOnFall: true }] };
  }
  function removeItem(list: 'destructibles' | 'joints' | 'ragdolls', i: number) {
    const arr = [...(draft[list] ?? [])]; arr.splice(i, 1); draft = { ...draft, [list]: arr };
  }
  function nodeName(id: string) { return report?.nodeNames?.[id] ?? id.slice(0, 8); }
  function gizmoPos(id: string, idx: number) {
    const nodes = report?.meshNodes ?? [];
    const i = Math.max(0, nodes.findIndex((n: any) => n.id === id));
    const col = i % 5; const row = Math.floor(i / 5) % 2;
    return { x: 30 + col * 70 + (idx % 2) * 8, y: 28 + row * 48 };
  }

  onMount(() => { void loadAll(); });
</script>

<div class="phys-panel" data-phys-panel>
  <div class="head">
    <div>
      <h3>{t('phys.title')}</h3>
      <p class="muted tiny">{t('phys.intro')}</p>
    </div>
    <button class="mini" onclick={loadAll} disabled={busy !== ''}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-phys-error>{error}</p>{/if}

  <section class="box" data-phys-presets>
    <strong class="tiny">{t('phys.presets')}</strong>
    <div class="chips">
      {#each report?.presets ?? [] as p}
        <button class="mini" data-phys-preset={p.id} title={loc(p.descriptionFa, p.descriptionEn)} onclick={() => loadPreset(p)}>{loc(p.nameFa, p.nameEn)}</button>
      {/each}
    </div>
  </section>

  {#if cost}
    <section class="box" data-phys-cost data-phys-within={String(cost.withinBudget)}>
      <div class="row">
        <strong class="tiny">{t('phys.cost')}</strong>
        <span class="pill" class:ok={cost.withinBudget} class:bad={!cost.withinBudget}>{localizedNumber(cost.score)} / {localizedNumber(cost.budget)} · {cost.level} · {cost.preset}</span>
      </div>
      <p class="muted tiny">{t('phys.debris')}: {localizedNumber(cost.maxDebris)} · {t('phys.jointsCount')}: {localizedNumber(cost.joints)} · {t('phys.ragdollsCount')}: {localizedNumber(cost.ragdolls)} · {t('phys.maxSpeed')}: {localizedNumber(cost.maxSpeed)}</p>
      {#if cost.warningFa || cost.warningEn}<p class="warn-line" data-phys-warning>{loc(cost.warningFa, cost.warningEn)}</p>{/if}
    </section>
  {/if}

  <section class="box" data-phys-destructibles>
    <div class="row">
      <strong class="tiny">{t('phys.destructibles')}</strong>
      <button class="mini" data-phys-add-destructible onclick={addDestructible}>{t('phys.addDestructible')}</button>
    </div>
    {#each draft.destructibles ?? [] as d, i}
      <div class="item" data-phys-destructible={d.id}>
        <div class="row"><strong class="tiny">{d.id}</strong><button class="mini" onclick={() => removeItem('destructibles', i)} aria-label={t('common.delete')}>×</button></div>
        <div class="grid2">
          <label>{t('phys.node')}
            <select data-phys-node value={d.nodeId} onchange={(e) => (draft.destructibles[i].nodeId = e.currentTarget.value)}>
              {#each report?.meshNodes ?? [] as n}<option value={n.id}>{n.name}</option>{/each}
            </select>
          </label>
          <label>{t('phys.fracture')}
            <select data-phys-fracture value={d.preset} onchange={(e) => (draft.destructibles[i].preset = e.currentTarget.value)}>
              {#each report?.fracturePresets ?? ['glass', 'wood', 'stone', 'crate'] as f}<option value={f}>{t(`phys.fracture.${f}` as TextKey)}</option>{/each}
            </select>
          </label>
          <label>{t('phys.health')}<input type="number" min="1" max="10000" data-phys-health value={d.health} onchange={(e) => (draft.destructibles[i].health = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.pieces')}<input type="number" min="2" max="64" data-phys-pieces value={d.debrisPieces} onchange={(e) => (draft.destructibles[i].debrisPieces = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.lifetime')}<input type="number" min="0.5" max="120" step="0.5" data-phys-lifetime value={d.debrisLifetimeSecs} onchange={(e) => (draft.destructibles[i].debrisLifetimeSecs = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.threshold')}<input type="number" min="0" max="500" step="0.5" data-phys-threshold value={d.impulseThreshold} onchange={(e) => (draft.destructibles[i].impulseThreshold = Number(e.currentTarget.value))} /></label>
        </div>
      </div>
    {/each}
  </section>

  <section class="box" data-phys-joints>
    <div class="row">
      <strong class="tiny">{t('phys.joints')}</strong>
      <button class="mini" data-phys-add-joint onclick={addJoint}>{t('phys.addJoint')}</button>
    </div>
    {#if (draft.joints ?? []).length}
      <svg class="gizmo" data-phys-gizmo viewBox="0 0 380 110" role="img" aria-label={t('phys.gizmo')}>
        {#each draft.joints ?? [] as j, i}
          {@const a = gizmoPos(j.nodeA, i)}
          {@const b = gizmoPos(j.nodeB, i + 1)}
          <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="currentColor" stroke-width="2" stroke-dasharray={j.kind === 'rope' || j.kind === 'chain' ? '5 3' : '0'} />
          <circle cx={a.x} cy={a.y} r="5" fill="#7ec8e3" />
          <circle cx={b.x} cy={b.y} r="5" fill="#f0b36a" />
          <text x={(a.x + b.x) / 2} y={(a.y + b.y) / 2 - 6} text-anchor="middle" font-size="9">{t(`phys.joint.${j.kind}` as TextKey)}</text>
        {/each}
      </svg>
    {/if}
    {#each draft.joints ?? [] as j, i}
      <div class="item" data-phys-joint={j.id}>
        <div class="row"><strong class="tiny">{j.id}</strong><button class="mini" onclick={() => removeItem('joints', i)} aria-label={t('common.delete')}>×</button></div>
        <div class="grid2">
          <label>{t('phys.kind')}
            <select data-phys-joint-kind value={j.kind} onchange={(e) => (draft.joints[i].kind = e.currentTarget.value)}>
              {#each report?.jointKinds ?? ['hinge', 'slider', 'rope', 'chain'] as k}<option value={k}>{t(`phys.joint.${k}` as TextKey)}</option>{/each}
            </select>
          </label>
          <label>{t('phys.length')}<input type="number" min="0.1" max="50" step="0.1" data-phys-length value={j.maxLength} onchange={(e) => (draft.joints[i].maxLength = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.nodeA')}
            <select data-phys-node-a value={j.nodeA} onchange={(e) => (draft.joints[i].nodeA = e.currentTarget.value)}>
              {#each report?.meshNodes ?? [] as n}<option value={n.id}>{n.name}</option>{/each}
            </select>
          </label>
          <label>{t('phys.nodeB')}
            <select data-phys-node-b value={j.nodeB} onchange={(e) => (draft.joints[i].nodeB = e.currentTarget.value)}>
              {#each report?.meshNodes ?? [] as n}<option value={n.id}>{n.name}</option>{/each}
            </select>
          </label>
          <label>{t('phys.segments')}<input type="number" min="2" max="24" data-phys-segments value={j.segments} onchange={(e) => (draft.joints[i].segments = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.stiffness')}<input type="number" min="0.05" max="2" step="0.05" data-phys-stiffness value={j.stiffness} onchange={(e) => (draft.joints[i].stiffness = Number(e.currentTarget.value))} /></label>
        </div>
        <p class="muted tiny">{t('phys.link')}: {nodeName(j.nodeA)} ↔ {nodeName(j.nodeB)}</p>
      </div>
    {/each}
  </section>

  <section class="box" data-phys-ragdolls>
    <div class="row">
      <strong class="tiny">{t('phys.ragdolls')}</strong>
      <button class="mini" data-phys-add-ragdoll onclick={addRagdoll}>{t('phys.addRagdoll')}</button>
    </div>
    {#each draft.ragdolls ?? [] as r, i}
      <div class="item" data-phys-ragdoll={r.id}>
        <div class="row"><strong class="tiny">{r.id}</strong><button class="mini" onclick={() => removeItem('ragdolls', i)} aria-label={t('common.delete')}>×</button></div>
        <div class="grid2">
          <label>{t('phys.character')}
            <select data-phys-character value={r.characterId} onchange={(e) => (draft.ragdolls[i].characterId = e.currentTarget.value)}>
              <option value="">—</option>
              {#each report?.characters ?? [] as c}<option value={c.id}>{loc(c.nameFa, c.nameEn)}</option>{/each}
            </select>
          </label>
          <label>{t('phys.blendIn')}<input type="number" min="0" max="2" step="0.05" data-phys-blend-in value={r.blendInSecs} onchange={(e) => (draft.ragdolls[i].blendInSecs = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.blendOut')}<input type="number" min="0" max="2" step="0.05" data-phys-blend-out value={r.blendOutSecs} onchange={(e) => (draft.ragdolls[i].blendOutSecs = Number(e.currentTarget.value))} /></label>
          <label>{t('phys.maxAngular')}<input type="number" min="0.5" max="40" step="0.5" data-phys-max-angular value={r.maxAngularSpeed} onchange={(e) => (draft.ragdolls[i].maxAngularSpeed = Number(e.currentTarget.value))} /></label>
        </div>
        <p class="muted tiny">{t('phys.bones')}: {(r.boneNodes ?? []).join(i18n.locale === 'fa' ? '، ' : ', ')}</p>
      </div>
    {/each}
  </section>

  <div class="actions">
    <button class="mini" data-phys-preview disabled={busy !== ''} onclick={doPreview}>{t('phys.preview')}</button>
    <button class="mini primary" data-phys-apply disabled={busy !== ''} onclick={doApply}>{t('phys.apply')}</button>
    <button class="mini" data-phys-undo disabled={busy !== ''} onclick={doUndo}>{t('common.undo')}</button>
  </div>

  {#if previewDiff}
    <section class="box" data-phys-diff>
      <strong class="tiny">{t('phys.diff')}</strong>
      {#each (i18n.locale === 'fa' ? previewDiff.humanFa ?? [] : previewDiff.humanEn ?? []) as line}<p class="tiny">{line}</p>{/each}
    </section>
  {/if}
  {#if sentencesFa.length || sentencesEn.length}
    <section class="box" data-phys-sentences>
      <strong class="tiny">{t('phys.sentences')}</strong>
      {#each (i18n.locale === 'fa' ? sentencesFa : sentencesEn) as s}<p class="sentence" data-phys-sentence>{s}</p>{/each}
    </section>
  {/if}
  {#if issues.length}
    <section class="box" data-phys-issues>
      <strong class="tiny">{t('phys.checks')}</strong>
      {#each issues as issue}<p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-phys-issue={issue.code}>{loc(issue.messageFa, issue.messageEn)}</p>{/each}
    </section>
  {/if}
</div>

<style>
  .phys-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .item { border: 1px dashed var(--border); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .grid2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 8px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); min-width: 0; }
  select, input { width: 100%; min-width: 0; font-size: 11px; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .pill { border-radius: 999px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .pill.ok { color: #7ee2a8; border-color: #2e6b45; }
  .pill.bad { color: #ff9c9c; border-color: #7a3333; }
  .gizmo { width: 100%; height: 104px; background: var(--panel); border: 1px solid var(--border); border-radius: 6px; color: var(--muted); }
  .actions { display: flex; gap: 6px; }
  .sentence { margin: 0; font-size: 11px; line-height: 1.6; }
  @media (max-width: 520px) { .grid2 { grid-template-columns: 1fr; } }
</style>
