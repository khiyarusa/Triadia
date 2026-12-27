<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, selectedNode, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { AiDifficulty, EnemyAgent, NavMeshConfig } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const scene = $derived(activeScene());
  const selected = $derived(selectedNode());
  const cfg = $derived(project?.ai);
  const enemies = $derived(cfg?.enemies ?? []);
  const nav = $derived(cfg?.nav ?? defaultNav());
  const difficulty = $derived<AiDifficulty>(cfg?.difficulty ?? { reactionSecs: 0.45, accuracy: 0.8, damageMultiplier: 1.0 });
  const issues = $derived(
    editor.issues.filter((i) => i.code.startsWith('AI_') || i.code === 'OVER_BUDGET_ENEMIES')
  );

  interface ArchetypeDef {
    archetype: string;
    nameFa: string;
    nameEn: string;
    icon: string;
    summaryFa: string;
    summaryEn: string;
    defaults: EnemyAgent;
  }
  interface Library {
    archetypes: ArchetypeDef[];
    alertStates: string[];
    brainPrimitives: string[];
    navDefaults: NavMeshConfig;
    maxPerPreset: Record<string, number>;
    ranges: Record<string, number[]>;
  }
  interface ReachResult {
    sceneId: string;
    signature: string;
    bakedSignature: string;
    stale: boolean;
    width: number;
    height: number;
    cell: number;
    walkableCells: number;
    enemies: { enemyId: string; patrolPoints: { index: number; onNavmesh: boolean }[]; goalOnNavmesh: boolean }[];
  }

  function defaultNav(): NavMeshConfig {
    return {
      enabled: true,
      agentRadius: 0.45,
      agentHeight: 1.8,
      cellSize: 0.5,
      cellHeight: 0.25,
      maxClimb: 0.5,
      bakeOnStart: true,
      timeSliceSecs: 0.35,
      offMeshLinks: [],
      bakedSignature: ''
    };
  }

  let library = $state<Library | null>(null);
  let libraryError = $state('');
  let selectedId = $state('');
  let newArchetype = $state('patroller');
  let reach = $state<ReachResult | null>(null);
  let busy = $state(false);

  onMount(() => {
    void loadLibrary();
  });

  async function loadLibrary() {
    try {
      const res = await fetch('/api/ai/library');
      const data = await res.json();
      library = data as Library;
      libraryError = '';
    } catch {
      libraryError = i18n.locale === 'fa' ? 'کتابخانهٔ هوش مصنوعی بارگذاری نشد.' : 'Could not load the AI library.';
    }
  }

  function newId(prefix: string): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return `${prefix}-${crypto.randomUUID().slice(0, 8)}`;
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
  }

  function archetypeDefaults(key: string): EnemyAgent | null {
    const a = library?.archetypes.find((x) => x.archetype === key);
    return a ? JSON.parse(JSON.stringify(a.defaults)) : null;
  }

  async function addEnemyToSelected() {
    if (!scene || !selected) {
      toast(t('editor.noSelection'), 'error');
      return;
    }
    if (enemies.some((e) => e.nodeId === selected.id)) {
      toast(i18n.locale === 'fa' ? 'این جسم از قبل مغز دشمن داره.' : 'This entity already has an enemy brain.', 'error');
      return;
    }
    const base = archetypeDefaults(newArchetype);
    if (!base) return;
    const enemy: EnemyAgent = {
      ...base,
      id: newId('enemy'),
      nodeId: selected.id,
      archetype: newArchetype
    };
    busy = true;
    const ok = await runCommands([{ type: 'addEnemyAgent', enemy }]);
    busy = false;
    if (ok) {
      selectedId = enemy.id;
      toast(t('ai.enemyAdded'), 'ok');
    }
  }

  async function addNewEnemyEntity() {
    if (!scene) return;
    const base = archetypeDefaults(newArchetype);
    if (!base) return;
    const id = newId('enemy-node');
    const spot = selected?.transform.position ?? [0, 0, 0];
    const pos = [spot[0] + 2.5, Math.max(0.85, spot[1] + 0.8), spot[2]];
    const enemy: EnemyAgent = {
      ...base,
      id: newId('enemy'),
      nodeId: id,
      archetype: newArchetype,
      patrolPoints: [
        [pos[0] - 2, 0, pos[2]],
        [pos[0] + 2, 0, pos[2]]
      ]
    };
    const node = {
      id,
      parentId: null,
      name: `Enemy ${newArchetype}`,
      transform: { position: pos, rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
      kind: 'enemy',
      components: [
        { type: 'mesh', shape: { kind: 'capsule', radius: 0.4, height: 1.7 } },
        {
          type: 'material',
          color: newArchetype === 'ranged' ? '#c77dff' : '#ff5d6c',
          roughness: 0.55,
          metalness: 0.1,
          emissive: '#000000',
          emissiveStrength: 0,
          textureAssetId: null,
          transparency: 0,
          uvScale: 1
        },
        { type: 'collider', shape: 'capsule', size: [0.8, 1.7, 0.8], radius: 0.4, height: 1.7, trigger: false, layer: 'Enemy' }
      ],
      visible: true,
      locked: false,
      tags: ['enemy']
    };
    busy = true;
    const ok = await runCommands([
      { type: 'createNode', sceneId: scene.id, node },
      { type: 'addEnemyAgent', enemy }
    ]);
    busy = false;
    if (ok) {
      selectedId = enemy.id;
      toast(t('ai.enemyAdded'), 'ok');
    }
  }

  async function updateEnemy(enemy: EnemyAgent, patch: Partial<EnemyAgent>) {
    const next: EnemyAgent = { ...enemy, ...patch };
    const ok = await runCommands([{ type: 'updateEnemyAgent', enemy: next }]);
    if (ok) toast(t('ai.enemyUpdated'), 'ok');
  }

  async function updateSenses(enemy: EnemyAgent, key: string, value: number) {
    await updateEnemy(enemy, { senses: { ...enemy.senses, [key]: value } });
  }
  async function updateDifficulty(enemy: EnemyAgent, key: string, value: number) {
    await updateEnemy(enemy, { difficulty: { ...enemy.difficulty, [key]: value } });
  }

  async function removeEnemy(id: string) {
    busy = true;
    const ok = await runCommands([{ type: 'removeEnemyAgent', enemyId: id }]);
    busy = false;
    if (ok) {
      if (selectedId === id) selectedId = '';
      toast(t('ai.enemyRemoved'), 'ok');
    }
  }

  function addPatrolPoint(enemy: EnemyAgent) {
    if (!selected) return;
    const p = selected.transform.position;
    const pts = [...enemy.patrolPoints, [p[0], p[1], p[2]] as [number, number, number]];
    void updateEnemy(enemy, { patrolPoints: pts });
  }
  function removePatrolPoint(enemy: EnemyAgent, idx: number) {
    void updateEnemy(enemy, { patrolPoints: enemy.patrolPoints.filter((_, i) => i !== idx) });
  }
  function setGoal(enemy: EnemyAgent) {
    if (!selected) return;
    const p = selected.transform.position;
    void updateEnemy(enemy, { goalPoint: [p[0], p[1], p[2]] });
  }

  async function patchNav(patch: Partial<NavMeshConfig>) {
    const next: NavMeshConfig = { ...nav, ...patch };
    const ok = await runCommands([{ type: 'setNavConfig', nav: next }]);
    if (ok) toast(t('ai.navSaved'), 'ok');
  }

  async function updateGlobalDifficulty(patch: Partial<AiDifficulty>) {
    const next: AiDifficulty = { ...difficulty, ...patch };
    const ok = await runCommands([{ type: 'setAiDifficulty', difficulty: next }]);
    if (ok) toast(t('ai.globalDifficultySaved'), 'ok');
  }
  async function addOffMeshLink() {
    const links = [...(nav.offMeshLinks ?? [])];
    const id = newId('link');
    links.push({ id, from: [0, 0, 0], to: [2, 0, 0], bidirectional: true });
    await patchNav({ offMeshLinks: links });
  }
  async function removeOffMeshLink(id: string) {
    await patchNav({ offMeshLinks: (nav.offMeshLinks ?? []).filter((l) => l.id !== id) });
  }

  async function rebakeNav() {
    if (!scene) return;
    const ok = await runCommands([{ type: 'rebakeNav', sceneId: scene.id }]);
    if (ok) toast(t('ai.rebaked'), 'ok');
    void checkReachability();
  }

  async function checkReachability() {
    if (!editor.projectId || !scene) return;
    busy = true;
    try {
      const res = await fetch(`/api/projects/${editor.projectId}/ai/reachability`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ sceneId: scene.id })
      });
      const data = await res.json();
      if (res.ok) {
        reach = data as ReachResult;
        toast(t('ai.checked'), 'ok');
      }
    } catch {
      /* best effort refresh */
    } finally {
      busy = false;
    }
  }

  function num(v: unknown, f: number): number {
    return Number.isFinite(Number(v)) ? Number(v) : f;
  }
</script>

<div class="panel-body ai-panel" data-ai-panel>
  <p class="muted small">{t('ai.subtitle')}</p>
  {#if libraryError}<p class="ai-warn small">{libraryError}</p>{/if}

  <section class="ai-section" data-ai-archetypes>
    <h4>{t('ai.archetypes')}</h4>
    <div class="archetype-grid">
      {#each library?.archetypes ?? [] as a}
        <button class="archetype-card" class:active={newArchetype === a.archetype} data-ai-archetype={a.archetype} onclick={() => (newArchetype = a.archetype)} title={i18n.locale === 'fa' ? a.summaryFa : a.summaryEn}>
          <span class="arch-icon" aria-hidden="true">{a.icon}</span>
          <strong>{i18n.locale === 'fa' ? a.nameFa : a.nameEn}</strong>
          <span class="muted tiny">{i18n.locale === 'fa' ? a.summaryFa : a.summaryEn}</span>
        </button>
      {/each}
    </div>
    <div class="row-actions">
      <button class="primary mini" data-ai-add-selected disabled={!selected || busy} onclick={addEnemyToSelected}>{t('ai.addToSelected')}</button>
      <button class="ghost mini" data-ai-add-new disabled={!scene || busy} onclick={addNewEnemyEntity}>{t('ai.addNew')}</button>
    </div>
  </section>

  <section class="ai-section" data-ai-enemies>
    <h4>{t('ai.enemies')} <span class="muted num">({localizedNumber(enemies.length)} / {localizedNumber(library?.maxPerPreset?.[project?.settings.preset ?? 'balanced'] ?? 0)})</span></h4>
    {#if enemies.length === 0}
      <p class="muted small">{t('ai.noEnemies')}</p>
    {/if}
    {#each enemies as e (e.id)}
      <article class="enemy-card" class:selected={selectedId === e.id} data-ai-enemy={e.id}>
        <div class="enemy-head">
          <button class="enemy-title" onclick={() => (selectedId = selectedId === e.id ? '' : e.id)}>
            <span class="pill">{e.archetype}</span>
            <strong>{e.id}</strong>
            <span class="muted tiny">{scene?.nodes.find((n) => n.id === e.nodeId)?.name ?? e.nodeId}</span>
          </button>
          <div class="head-actions">
            <label class="check-row"><input type="checkbox" checked={e.enabled} data-ai-enabled onchange={(ev) => updateEnemy(e, { enabled: ev.currentTarget.checked })} /><span>{t('ai.enabled')}</span></label>
            <button class="mini danger" data-ai-remove onclick={() => removeEnemy(e.id)} aria-label={t('ai.removeEnemy')}>×</button>
          </div>
        </div>
        {#if selectedId === e.id}
          <div class="ai-grid">
            <label class="field">
              <span>{t('ai.archetype')}</span>
              <select data-ai-field="archetype" value={e.archetype} onchange={(ev) => updateEnemy(e, { archetype: ev.currentTarget.value })}>
                {#each library?.archetypes ?? [] as a}<option value={a.archetype}>{i18n.locale === 'fa' ? a.nameFa : a.nameEn}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('ai.speed')}</span><input data-ai-field="speed" type="number" min="0.1" max="20" step="0.1" value={num(e.speed, 2)} onchange={(ev) => updateEnemy(e, { speed: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('ai.chaseSpeed')}</span><input data-ai-field="chaseSpeed" type="number" min="0.1" max="20" step="0.1" value={num(e.chaseSpeed, 3.6)} onchange={(ev) => updateEnemy(e, { chaseSpeed: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('ai.wait')}</span><input data-ai-field="patrolWait" type="number" min="0" max="60" step="0.1" value={num(e.patrolWaitSecs, 1)} onchange={(ev) => updateEnemy(e, { patrolWaitSecs: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('ai.maxHealth')}</span><input data-ai-field="maxHealth" type="number" min="1" max="100000" step="1" value={num(e.maxHealth, 100)} onchange={(ev) => updateEnemy(e, { maxHealth: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('ai.armor')}</span><input data-ai-field="armor" type="number" min="0" max="100000" step="1" value={num(e.armor, 0)} onchange={(ev) => updateEnemy(e, { armor: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('ai.damageType')}</span><input data-ai-field="damageType" type="text" value={e.difficulty.damageType ?? 'physical'} onchange={(ev) => updateEnemy(e, { difficulty: { ...e.difficulty, damageType: ev.currentTarget.value } })} /></label>
            <label class="field"><span>{t('ai.telegraph')}</span><input data-ai-field="telegraph" type="number" min="0" max="5" step="0.05" value={num(e.difficulty.telegraphSecs, 0.35)} onchange={(ev) => updateEnemy(e, { difficulty: { ...e.difficulty, telegraphSecs: Number(ev.currentTarget.value) } })} /></label>
          </div>
          <div class="senses-grid">
            <label class="field"><span>{t('ai.sightRadius')}</span><input data-ai-sense="sightRadius" type="number" min="1" max="100" step="0.5" value={num(e.senses.sightRadius, 12)} onchange={(ev) => updateSenses(e, 'sightRadius', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.sightCone')}</span><input data-ai-sense="sightConeDeg" type="number" min="10" max="180" step="5" value={num(e.senses.sightConeDeg, 70)} onchange={(ev) => updateSenses(e, 'sightConeDeg', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.hearingRadius')}</span><input data-ai-sense="hearingRadius" type="number" min="0" max="50" step="0.5" value={num(e.senses.hearingRadius, 6)} onchange={(ev) => updateSenses(e, 'hearingRadius', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.memory')}</span><input data-ai-sense="memorySecs" type="number" min="0" max="60" step="0.5" value={num(e.senses.memorySecs, 4)} onchange={(ev) => updateSenses(e, 'memorySecs', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.reaction')}</span><input data-ai-sense="reactionSecs" type="number" min="0" max="10" step="0.05" value={num(e.senses.reactionSecs, 0.45)} onchange={(ev) => updateSenses(e, 'reactionSecs', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.accuracy')}</span><input data-ai-diff="accuracy" type="number" min="0" max="1" step="0.05" value={num(e.difficulty.accuracy, 0.8)} onchange={(ev) => updateDifficulty(e, 'accuracy', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.damage')}</span><input data-ai-diff="damage" type="number" min="0" max="1000" step="1" value={num(e.difficulty.damage, 10)} onchange={(ev) => updateDifficulty(e, 'damage', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.attackRange')}</span><input data-ai-diff="attackRange" type="number" min="0.2" max="50" step="0.1" value={num(e.difficulty.attackRange, 1.7)} onchange={(ev) => updateDifficulty(e, 'attackRange', Number(ev.currentTarget.value))} /></label>
            <label class="field"><span>{t('ai.attackCooldown')}</span><input data-ai-diff="attackCooldown" type="number" min="0.1" max="60" step="0.1" value={num(e.difficulty.attackCooldown, 1.4)} onchange={(ev) => updateDifficulty(e, 'attackCooldown', Number(ev.currentTarget.value))} /></label>
          </div>
          <div class="patrol-box">
            <h5>{t('ai.patrol')}</h5>
            <p class="muted tiny">{t('ai.patrolHint')}</p>
            {#each e.patrolPoints as p, idx}
              <div class="patrol-row num">
                <span>#{idx + 1} · ({localizedNumber(p[0])}, {localizedNumber(p[1])}, {localizedNumber(p[2])})</span>
                <button class="mini ghost" onclick={() => removePatrolPoint(e, idx)}>{t('ai.removePoint')}</button>
              </div>
            {/each}
            <div class="row-actions">
              <button class="ghost mini" data-ai-add-point disabled={!selected} onclick={() => addPatrolPoint(e)}>{t('ai.addPoint')}</button>
              <button class="ghost mini" data-ai-set-goal disabled={!selected} onclick={() => setGoal(e)}>{t('ai.setGoal')}</button>
              {#if e.goalPoint}
                <button class="ghost mini" onclick={() => updateEnemy(e, { goalPoint: null })}>{t('ai.clearGoal')}</button>
              {/if}
            </div>
            <label class="check-row"><input type="checkbox" checked={e.patrolLoop} onchange={(ev) => updateEnemy(e, { patrolLoop: ev.currentTarget.checked })} /><span>{t('ai.loop')}</span></label>
            <p class="muted tiny">{t('ai.brain')}: {(e.brain ?? []).join(' → ') || (e.archetype === 'patroller' ? 'patrol → search' : e.archetype)}</p>
          </div>
        {/if}
      </article>
    {/each}
  </section>

  <section class="ai-section" data-ai-difficulty>
    <h4>{t('ai.globalDifficulty')}</h4>
    <p class="muted tiny">{t('ai.globalDifficultyHint')}</p>
    <div class="senses-grid">
      <label class="field"><span>{t('ai.globalReaction')}</span><input data-ai-global="reactionSecs" type="number" min="0" max="10" step="0.05" value={num(difficulty.reactionSecs, 0.45)} onchange={(ev) => updateGlobalDifficulty({ reactionSecs: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.globalAccuracy')}</span><input data-ai-global="accuracy" type="number" min="0" max="1" step="0.05" value={num(difficulty.accuracy, 0.8)} onchange={(ev) => updateGlobalDifficulty({ accuracy: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.globalDamage')}</span><input data-ai-global="damageMultiplier" type="number" min="0.1" max="20" step="0.1" value={num(difficulty.damageMultiplier, 1)} onchange={(ev) => updateGlobalDifficulty({ damageMultiplier: Number(ev.currentTarget.value) })} /></label>
    </div>
    <p class="muted tiny" dir="ltr">{t('ai.varNames')}</p>
  </section>

  <section class="ai-section" data-ai-offmesh>
    <h4>{t('ai.offmeshTitle')}</h4>
    <p class="muted tiny">{t('ai.offmeshHint')}</p>
    {#each nav.offMeshLinks ?? [] as link}
      <div class="patrol-row num" data-ai-link={link.id}>
        <span dir="ltr">{link.id} · ({link.from.join(', ')}) → ({link.to.join(', ')})</span>
        <button class="mini ghost" onclick={() => removeOffMeshLink(link.id)}>{t('ai.removeLink')}</button>
      </div>
    {/each}
    <div class="row-actions">
      <button class="ghost mini" data-ai-add-link disabled={busy} onclick={addOffMeshLink}>{t('ai.addLink')}</button>
    </div>
  </section>

  <section class="ai-section" data-ai-nav>
    <h4>{t('ai.nav')}</h4>
    <div class="ai-grid">
      <label class="field"><span>{t('ai.agentRadius')}</span><input data-ai-nav="agentRadius" type="number" min="0.1" max="5" step="0.05" value={num(nav.agentRadius, 0.45)} onchange={(ev) => patchNav({ agentRadius: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.agentHeight')}</span><input data-ai-nav="agentHeight" type="number" min="0.5" max="6" step="0.1" value={num(nav.agentHeight, 1.8)} onchange={(ev) => patchNav({ agentHeight: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.cellSize')}</span><input data-ai-nav="cellSize" type="number" min="0.1" max="2" step="0.05" value={num(nav.cellSize, 0.5)} onchange={(ev) => patchNav({ cellSize: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.cellHeight')}</span><input data-ai-nav="cellHeight" type="number" min="0.05" max="1" step="0.05" value={num(nav.cellHeight, 0.25)} onchange={(ev) => patchNav({ cellHeight: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.maxClimb')}</span><input data-ai-nav="maxClimb" type="number" min="0" max="2" step="0.05" value={num(nav.maxClimb, 0.5)} onchange={(ev) => patchNav({ maxClimb: Number(ev.currentTarget.value) })} /></label>
      <label class="field"><span>{t('ai.timeSlice')}</span><input data-ai-nav="timeSliceSecs" type="number" min="0.05" max="5" step="0.05" value={num(nav.timeSliceSecs, 0.35)} onchange={(ev) => patchNav({ timeSliceSecs: Number(ev.currentTarget.value) })} /></label>
    </div>
    <div class="row-actions">
      <label class="check-row"><input type="checkbox" checked={nav.bakeOnStart} data-ai-nav="bakeOnStart" onchange={(ev) => patchNav({ bakeOnStart: ev.currentTarget.checked })} /><span>{t('ai.bakeOnStart')}</span></label>
      <button class="primary mini" data-ai-rebake disabled={busy} onclick={rebakeNav}>{t('ai.rebake')}</button>
      <button class="ghost mini" data-ai-check disabled={busy} onclick={checkReachability}>{t('ai.check')}</button>
    </div>
    {#if reach}
      <div class="reach-box num" data-ai-reach>
        <p class="small">{t('ai.walkable')}: <strong>{localizedNumber(reach.walkableCells)}</strong> ({reach.width}×{reach.height})</p>
        <p class="small">{t('ai.signature')}: <span dir="ltr">{reach.signature.slice(0, 12)}</span></p>
        {#if reach.stale}
          <p class="ai-warn small" data-ai-stale>{t('ai.bakedStale')}</p>
        {:else}
          <p class="ai-ok small">{t('ai.bakedOk')}</p>
        {/if}
      </div>
    {/if}
    {#if nav.offMeshLinks?.length}
      <p class="muted tiny">{t('ai.offmesh')}: {localizedNumber(nav.offMeshLinks.length)}</p>
    {/if}
  </section>

  <section class="ai-section">
    <label class="check-row">
      <input type="checkbox" data-ai-debug checked={editor.aiDebug} onchange={(ev) => (editor.aiDebug = ev.currentTarget.checked)} />
      <span>{t('ai.debug')}</span>
    </label>
    <p class="muted tiny">{t('ai.debugHint')}</p>
    <p class="muted tiny">{t('ai.debugNav')}</p>
  </section>

  <section class="ai-section" data-ai-issues>
    <h4>{t('ai.issues')}</h4>
    {#if issues.length === 0}
      <p class="ai-ok small">{t('ai.noIssues')}</p>
    {:else}
      {#each issues.slice(0, 8) as issue}
        <p class="ai-warn small" data-ai-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
      {/each}
    {/if}
  </section>
</div>

<style>
  .ai-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .ai-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .ai-section h4, .ai-section h5 { margin: 0; font-size: 0.9rem; }
  .archetype-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .archetype-card { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; text-align: start; padding: 6px; border: 1px solid var(--line); border-radius: 8px; background: transparent; color: inherit; cursor: pointer; }
  .archetype-card.active { border-color: var(--accent); }
  .arch-icon { font-size: 1.05rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .enemy-card { border: 1px solid var(--line); border-radius: 8px; padding: 7px; display: flex; flex-direction: column; gap: 6px; }
  .enemy-card.selected { border-color: var(--accent); }
  .enemy-head { display: flex; justify-content: space-between; gap: 6px; align-items: center; }
  .enemy-title { display: flex; gap: 5px; align-items: center; flex-wrap: wrap; background: transparent; border: 0; color: inherit; cursor: pointer; text-align: start; padding: 0; }
  .head-actions { display: flex; gap: 6px; align-items: center; }
  .ai-grid, .senses-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .senses-grid { grid-template-columns: 1fr 1fr 1fr; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field input, .field select { width: 100%; }
  .patrol-box { border-top: 1px dashed var(--line); padding-top: 6px; display: flex; flex-direction: column; gap: 5px; }
  .patrol-row { display: flex; justify-content: space-between; align-items: center; font-size: 0.74rem; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.76rem; }
  .check-row input { width: auto; }
  .ai-warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.55; }
  .ai-ok { color: var(--ok, #4cc38a); margin: 0; }
  .reach-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; }
</style>
