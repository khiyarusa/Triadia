<script lang="ts">
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { CoopConfig, CoopStats, ValidationIssue } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<CoopConfig | null>(project?.coop?.slots?.length ? (project.coop as CoopConfig) : null);
  const issues = $derived((editor.issues ?? ([] as ValidationIssue[])).filter((i) => i.code.startsWith('COOP_')));
  let seed = $state(29);
  let variant = $state<'platformer' | 'third_person'>('platformer');
  let convertMode = $state<'shared' | 'split'>('shared');
  let busy = $state(false);
  let report = $state<Record<string, unknown> | null>(null);
  let stats = $state<CoopStats | null>(null);
  let saveResult = $state<Record<string, unknown> | null>(null);
  const devices = ['keyboard', 'gamepad', 'touch_left', 'touch_right'];
  const actions = ['move_forward', 'move_back', 'move_left', 'move_right', 'jump', 'run'];
  const anchors = ['top_left', 'top_right', 'bottom_left', 'bottom_right'];
  const cameraModes = ['shared_leash', 'split_follow', 'fixed'];
  const splitOrientations = ['horizontal', 'vertical', 'dynamic'];
  const scoreModes = ['shared', 'individual', 'competitive'];
  const reviveModes = ['teammate', 'timer', 'instant'];
  const disconnectRules = ['drop_to_single', 'pause', 'keep_slot'];
  const pauseOwners = ['host', 'any'];
  const listeners = ['shared_mix', 'focus_p1', 'focus_active'];
  const sceneNodes = $derived(project?.scenes?.[0]?.nodes ?? []);

  function clone<T>(v: T): T { return JSON.parse(JSON.stringify(v)) as T; }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function refresh() {
    if (!editor.projectId) return;
    try {
      const res = await api.coop(editor.projectId);
      report = res.report;
      stats = res.stats;
    } catch { report = null; stats = null; }
  }
  $effect(() => { const h = editor.hash; void h; void refresh(); });

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyCoopTemplate', variant: String(variant), seed: Number(seed) }] as never);
      if (ok) toast(t('coop.created'), 'ok');
    } finally { busy = false; }
  }
  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updateCoopTemplate' }] as never);
    if (ok) toast(t('coop.templateUpdated'), 'ok');
  }
  function mutate(fn: (draft: CoopConfig) => void, message?: string) {
    if (!cfg) return;
    const draft = clone(cfg);
    fn(draft);
    void runCommands([{ type: 'setCoopConfig', coop: draft }] as never).then((ok) => { if (ok && message) toast(message, 'ok'); });
  }
  function updateSlot(id: string, patch: Record<string, unknown>) {
    mutate((d) => { const s = d.slots.find((x) => x.id === id); if (s) Object.assign(s, patch); });
  }
  function updateSlotInput(id: string, patch: Record<string, unknown>) {
    mutate((d) => { const s = d.slots.find((x) => x.id === id); if (s) s.input = { ...s.input, ...patch } as never; });
  }
  function updateBinding(id: string, action: string, key: string) {
    mutate((d) => { const s = d.slots.find((x) => x.id === id); if (s) s.input.keyboardBindings = { ...s.input.keyboardBindings, [action]: key } as never; });
  }
  function updateCamera(patch: Record<string, unknown>) { mutate((d) => { d.camera = { ...d.camera, ...patch } as never; }); }
  function updateHud(patch: Record<string, unknown>) { mutate((d) => { d.hud = { ...d.hud, ...patch } as never; }); }
  function updateRules(patch: Record<string, unknown>) { mutate((d) => { d.rules = { ...d.rules, ...patch } as never; }); }
  function updateInput(patch: Record<string, unknown>) { mutate((d) => { d.input = { ...d.input, ...patch } as never; }); }
  function updateAudio(patch: Record<string, unknown>) { mutate((d) => { d.audio = { ...d.audio, ...patch } as never; }); }
  async function convertScene() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'convertSceneToCoop', mode: convertMode }] as never);
      if (ok) toast(t('coop.converted'), 'ok');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  async function validate() {
    if (!editor.projectId || !cfg || busy) return;
    busy = true;
    try {
      const res = await api.coopValidate(editor.projectId, { coop: clone(cfg) });
      report = res.report;
      toast(res.valid ? t('coop.valid') : t('coop.invalid'), res.valid ? 'ok' : 'info');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  async function saveTest() {
    if (!editor.projectId || busy) return;
    busy = true;
    try {
      const res = await api.coopSaveRoundtrip(editor.projectId);
      saveResult = res as unknown as Record<string, unknown>;
      toast(res.ok ? t('coop.saveOk') : t('coop.saveBad'), res.ok ? 'ok' : 'error');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  const n = (v: string) => Number(v);
</script>

<div class="coop-panel" data-coop-panel>
  <p class="muted small">{t('coop.subtitle')}</p>

  <section class="cp-section" data-coop-template>
    <h4>{t('coop.templateTitle')}</h4>
    {#if cfg}
      <div class="cp-grid">
        <div><span>{t('coop.templateId')}</span><strong>{cfg.templateId || 'custom'}</strong></div>
        <div><span>{t('coop.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('coop.mode')}</span><strong>{t(`coop.mode.${cfg.mode === 'split' ? 'split' : 'shared'}` as TextKey)}</strong></div>
        <div><span>{t('coop.slots')}</span><strong class="num">{localizedNumber(cfg.slots.length)}</strong></div>
        <div><span>{t('coop.players')}</span><strong class="num">{localizedNumber(stats?.players ?? cfg.slots.filter((s) => s.enabled).length)}</strong></div>
        <div><span>{t('coop.frameCost')}</span><strong class="num">{localizedNumber(stats?.frameCostMultiplier ?? (cfg.mode === 'split' ? 2 : 1))}×</strong></div>
      </div>
    {:else}
      <p class="muted small">{t('coop.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('coop.variant')}</span>
        <select data-coop-variant value={variant} onchange={(e) => (variant = e.currentTarget.value as 'platformer' | 'third_person')}>
          <option value="platformer">{t('coop.variant.platformer')}</option>
          <option value="third_person">{t('coop.variant.third_person')}</option>
        </select>
      </label>
      <label class="field inline"><span>{t('coop.seed')}</span><input type="number" min="0" max="999999" step="1" data-coop-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-coop-create disabled={busy} onclick={applyTemplate}>{cfg ? t('coop.applySeed') : t('coop.create')}</button>
      {#if cfg}<button class="mini" data-coop-update onclick={updateTemplate}>{t('coop.updateTemplate')}</button>{/if}
    </div>
    <p class="muted tiny">{t('coop.templateHint')}</p>
    {#if stats?.weakGuidanceEn || stats?.weakGuidanceFa}
      <p class="guidance small" data-coop-guidance>{i18n.locale === 'fa' ? (stats?.weakGuidanceFa ?? '') : (stats?.weakGuidanceEn ?? '')}</p>
    {/if}
  </section>

  {#if cfg}
    <section class="cp-section" data-coop-slots>
      <h4>{t('coop.slotsTitle')}</h4>
      {#each cfg.slots as s (s.id)}
        <div class="slot-card" data-coop-slot={s.id}>
          <div class="slot-head"><strong>{i18n.locale === 'fa' ? s.nameFa : s.nameEn}</strong><span class="shape-badge" style={`color:${s.color}`}>{s.markerShape === 'triangle' ? '▲' : '●'}</span></div>
          <div class="grid-3">
            <label class="field"><span>{t('coop.device')}</span>
              <select data-coop-device={s.id} value={s.input.device} onchange={(e) => updateSlotInput(s.id, { device: e.currentTarget.value })}>
                {#each devices as d}<option value={d}>{t(`coop.device.${d}` as TextKey)}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('coop.gamepadId')}</span><input type="number" min="0" max="3" step="1" data-coop-gamepad={s.id} value={s.input.gamepadId} onchange={(e) => updateSlotInput(s.id, { gamepadId: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('coop.color')}</span><input type="text" data-coop-color={s.id} value={s.color} onchange={(e) => updateSlot(s.id, { color: e.currentTarget.value })} /></label>
            <label class="field"><span>{t('coop.markerShape')}</span>
              <select data-coop-shape={s.id} value={s.markerShape} onchange={(e) => updateSlot(s.id, { markerShape: e.currentTarget.value })}>
                <option value="circle">{t('coop.shape.circle')}</option>
                <option value="triangle">{t('coop.shape.triangle')}</option>
              </select>
            </label>
            <label class="field"><span>{t('coop.lives')}</span><input type="number" min="1" max="9" step="1" data-coop-lives={s.id} value={s.lives} onchange={(e) => updateSlot(s.id, { lives: n(e.currentTarget.value) })} /></label>
            <label class="field"><span>{t('coop.respawnDelay')}</span><input type="number" min="0" max="10" step="0.1" data-coop-respawn={s.id} value={s.respawnDelaySecs} onchange={(e) => updateSlot(s.id, { respawnDelaySecs: n(e.currentTarget.value) })} /></label>
          </div>
          <div class="row-actions">
            <label class="check-row"><input type="checkbox" data-coop-shake={s.id} checked={s.shakeEnabled} onchange={(e) => updateSlot(s.id, { shakeEnabled: e.currentTarget.checked })} /><span>{t('coop.shake')}</span></label>
            <label class="check-row"><input type="checkbox" data-coop-enabled={s.id} checked={s.enabled} onchange={(e) => updateSlot(s.id, { enabled: e.currentTarget.checked })} /><span>{t('coop.slot')} {s.id}</span></label>
          </div>
          <div class="keys-grid">
            {#each actions as a}
              <label class="field"><span>{t(`coop.key.${a}` as TextKey)}</span><input type="text" data-coop-key={`${s.id}:${a}`} value={s.input.keyboardBindings[a] ?? ''} onchange={(e) => updateBinding(s.id, a, e.currentTarget.value)} /></label>
            {/each}
          </div>
          <div class="fields-row">
            <label class="field"><span>{t('coop.slot')} · node</span>
              <select data-coop-node={s.id} value={s.nodeId} onchange={(e) => updateSlot(s.id, { nodeId: e.currentTarget.value })}>
                {#each sceneNodes.filter((nd) => nd.kind === 'character') as nd}<option value={nd.id}>{nd.name}</option>{/each}
              </select>
            </label>
            <label class="field"><span>spawn</span>
              <select data-coop-spawn={s.id} value={s.spawnNodeId} onchange={(e) => updateSlot(s.id, { spawnNodeId: e.currentTarget.value })}>
                {#each sceneNodes as nd}<option value={nd.id}>{nd.name}</option>{/each}
              </select>
            </label>
          </div>
        </div>
      {/each}
    </section>

    <section class="cp-section" data-coop-camera>
      <h4>{t('coop.cameraTitle')}</h4>
      <div class="grid-3">
        <label class="field"><span>{t('coop.mode')}</span>
          <select data-coop-mode value={cfg.mode} onchange={(e) => mutate((d) => { d.mode = e.currentTarget.value; d.camera.mode = e.currentTarget.value === 'split' ? 'split_follow' : 'shared_leash'; })}>
            <option value="shared">{t('coop.mode.shared')}</option>
            <option value="split">{t('coop.mode.split')}</option>
          </select>
        </label>
        <label class="field"><span>{t('coop.cameraMode')}</span>
          <select data-coop-camera-mode value={cfg.camera.mode} onchange={(e) => { const v = e.currentTarget.value; updateCamera({ mode: v }); mutate((d) => { d.mode = v === 'split_follow' ? 'split' : 'shared'; }); }}>
            {#each cameraModes as m}<option value={m}>{t(`coop.cameraMode.${m}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.splitOrientation')}</span>
          <select data-coop-split-orientation value={cfg.camera.splitOrientation} onchange={(e) => updateCamera({ splitOrientation: e.currentTarget.value })}>
            {#each splitOrientations as o}<option value={o}>{t(`coop.splitOrientation.${o}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.leash')}</span><input type="number" min="2" max="40" step="0.5" data-coop-leash value={cfg.camera.sharedLeashRadius} onchange={(e) => updateCamera({ sharedLeashRadius: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('coop.minDistance')}</span><input type="number" min="0" max="30" step="0.5" data-coop-min-distance value={cfg.camera.sharedMinDistance} onchange={(e) => updateCamera({ sharedMinDistance: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('coop.scoreMode')}</span>
          <select data-coop-score-mode value={cfg.hud.scoreMode} onchange={(e) => mutate((d) => { d.hud.scoreMode = e.currentTarget.value; d.rules.scoreMode = e.currentTarget.value; })}>
            {#each scoreModes as m}<option value={m}>{t(`coop.scoreMode.${m}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.hudP1')}</span>
          <select data-coop-hud-p1 value={cfg.hud.p1Anchor} onchange={(e) => updateHud({ p1Anchor: e.currentTarget.value })}>
            {#each anchors as a}<option value={a}>{t(`coop.anchor.${a}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.hudP2')}</span>
          <select data-coop-hud-p2 value={cfg.hud.p2Anchor} onchange={(e) => updateHud({ p2Anchor: e.currentTarget.value })}>
            {#each anchors as a}<option value={a}>{t(`coop.anchor.${a}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.listener')}</span>
          <select data-coop-listener value={cfg.audio.listenerPolicy} onchange={(e) => updateAudio({ listenerPolicy: e.currentTarget.value })}>
            {#each listeners as l}<option value={l}>{t(`coop.listener.${l}` as TextKey)}</option>{/each}
          </select>
        </label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-coop-zoom-sep checked={cfg.camera.zoomWithSeparation} onchange={(e) => updateCamera({ zoomWithSeparation: e.currentTarget.checked })} /><span>{t('coop.zoomWithSeparation')}</span></label>
        <label class="check-row"><input type="checkbox" data-coop-per-player checked={cfg.hud.perPlayer} onchange={(e) => updateHud({ perPlayer: e.currentTarget.checked })} /><span>{t('coop.perPlayerHud')}</span></label>
        <label class="check-row"><input type="checkbox" data-coop-colorblind checked={cfg.hud.colorblindMarkers} onchange={(e) => updateHud({ colorblindMarkers: e.currentTarget.checked })} /><span>{t('coop.colorblindMarkers')}</span></label>
        <label class="check-row"><input type="checkbox" data-coop-shake-independent checked={cfg.hud.independentShake} onchange={(e) => updateHud({ independentShake: e.currentTarget.checked })} /><span>{t('coop.independentShake')}</span></label>
      </div>
    </section>

    <section class="cp-section" data-coop-rules>
      <h4>{t('coop.rulesTitle')}</h4>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-coop-revive checked={cfg.rules.revive} onchange={(e) => updateRules({ revive: e.currentTarget.checked })} /><span>{t('coop.revive')}</span></label>
        <label class="check-row"><input type="checkbox" data-coop-shared-inv checked={cfg.rules.sharedInventory} onchange={(e) => updateRules({ sharedInventory: e.currentTarget.checked })} /><span>{t('coop.sharedInventory')}</span></label>
        <label class="check-row"><input type="checkbox" data-coop-friendly-fire checked={cfg.rules.friendlyFire} onchange={(e) => updateRules({ friendlyFire: e.currentTarget.checked })} /><span>{t('coop.friendlyFire')}</span></label>
        <label class="check-row"><input type="checkbox" data-coop-press-join checked={cfg.input.pressToJoin} onchange={(e) => updateInput({ pressToJoin: e.currentTarget.checked })} /><span>{t('coop.pressToJoin')}</span></label>
      </div>
      <div class="grid-3">
        <label class="field"><span>{t('coop.reviveMode')}</span>
          <select data-coop-revive-mode value={cfg.rules.reviveMode} onchange={(e) => updateRules({ reviveMode: e.currentTarget.value })}>
            {#each reviveModes as m}<option value={m}>{t(`coop.reviveMode.${m}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.reviveSeconds')}</span><input type="number" min="0.5" max="30" step="0.5" data-coop-revive-seconds value={cfg.rules.reviveSeconds} onchange={(e) => updateRules({ reviveSeconds: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('coop.reviveHealth')}</span><input type="number" min="1" max="100" step="5" data-coop-revive-health value={cfg.rules.reviveHealth} onchange={(e) => updateRules({ reviveHealth: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('coop.disconnect')}</span>
          <select data-coop-disconnect value={cfg.input.disconnectBehavior} onchange={(e) => updateInput({ disconnectBehavior: e.currentTarget.value })}>
            {#each disconnectRules as r}<option value={r}>{t(`coop.disconnect.${r}` as TextKey)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>{t('coop.pauseOwner')}</span>
          <select data-coop-pause-owner value={cfg.input.pauseOwner} onchange={(e) => updateInput({ pauseOwner: e.currentTarget.value })}>
            {#each pauseOwners as p}<option value={p}>{t(`coop.pauseOwner.${p}` as TextKey)}</option>{/each}
          </select>
        </label>
      </div>
    </section>

  {/if}

  <section class="cp-section" data-coop-convert-section>
    <h4>{t('coop.convertTitle')}</h4>
    <p class="muted tiny">{t('coop.convertHint')}</p>
    <div class="row-actions">
      <label class="field inline"><span>{t('coop.mode')}</span>
        <select data-coop-convert-mode value={convertMode} onchange={(e) => (convertMode = e.currentTarget.value as 'shared' | 'split')}>
          <option value="shared">{t('coop.mode.shared')}</option>
          <option value="split">{t('coop.mode.split')}</option>
        </select>
      </label>
      <button class="mini primary" data-coop-convert disabled={busy} onclick={convertScene}>{t('coop.convert')}</button>
    </div>
  </section>
  <section class="cp-section" data-coop-validate-section>
    <h4>{t('coop.validateTitle')}</h4>
    <div class="row-actions">
      <button class="mini primary" data-coop-validate disabled={busy || !cfg} onclick={validate}>{t('coop.validate')}</button>
      <button class="mini" data-coop-save-test disabled={busy || !cfg} onclick={saveTest}>{t('coop.saveTest')}</button>
    </div>
    {#if stats}
      <p class="muted tiny">{t('coop.perfNote', { cost: localizedNumber(stats.budget?.splitFrameCostMultiplier ?? 2) })}</p>
    {/if}
    {#if report}
      <div class="report-box" data-coop-report data-valid={String(Boolean(report['valid']))} data-dropout-ok={String(Boolean(report['dropoutPreservesRemaining']))}>
        <p class="small" class:ok-text={report['valid']} class:bad-text={!report['valid']}>{i18n.locale === 'fa' ? String(report['messageFa'] ?? '') : String(report['messageEn'] ?? '')}</p>
        <div class="report-line" data-coop-dropout-line><span>{t('coop.dropout')}</span><strong class:ok-text={Boolean(report['dropoutPreservesRemaining'])} class:bad-text={!Boolean(report['dropoutPreservesRemaining'])}>{report['dropoutPreservesRemaining'] ? t('coop.dropoutOk') : t('coop.dropoutBad')}</strong></div>
        <div class="report-line"><span>{t('coop.splitViewports')}</span><strong class="num">{localizedNumber(Number(stats?.splitViewports ?? 0))}</strong></div>
        <div class="report-line"><span>{t('coop.budget')}</span><strong class:ok-text={Boolean(stats?.withinBudget)} class:bad-text={!Boolean(stats?.withinBudget)}>{stats?.withinBudget ? t('coop.withinBudget') : t('coop.overBudget')}</strong></div>
      </div>
    {/if}
    {#if saveResult}
      <p class="small ok-text" data-coop-save-result data-ok={String(Boolean(saveResult['ok']))}>format={String(saveResult['format'])} channel={String(saveResult['channel'])} players={String(saveResult['players'])} equal={String(saveResult['equal'])} corruptRejected={String(saveResult['corruptRejected'])}</p>
    {/if}
    <p class="muted tiny">{t('coop.onlineNote')}</p>
  </section>

  {#if issues.length}
    <section class="cp-section" data-coop-issues>
      <h4>{t('coop.issues')}</h4>
      {#each issues as i}<p class="issue small" data-coop-issue={i.code}>{i.code}: {i18n.locale === 'fa' ? i.messageFa : i.messageEn}</p>{/each}
    </section>
  {:else if cfg}
    <p class="muted tiny">{t('coop.noIssues')}</p>
  {/if}
</div>

<style>
  .coop-panel { display: flex; flex-direction: column; gap: 12px; padding: 10px 12px 20px; }
  .cp-section { display: flex; flex-direction: column; gap: 8px; padding: 10px; border: 1px solid var(--border, #2a3440); border-radius: 10px; background: var(--panel-2, rgba(255, 255, 255, 0.02)); }
  .cp-section h4 { margin: 0; font-size: 0.95rem; }
  .cp-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; font-size: 0.8rem; }
  .cp-grid div { display: flex; justify-content: space-between; gap: 6px; padding: 4px 6px; border-radius: 6px; background: rgba(255, 255, 255, 0.04); }
  .row-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .guidance { margin: 0; padding: 6px 8px; border-radius: 6px; background: rgba(255, 193, 7, 0.12); }
  .slot-card { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 8px; background: rgba(255, 255, 255, 0.04); }
  .slot-head { display: flex; justify-content: space-between; align-items: center; }
  .shape-badge { font-size: 1.1rem; }
  .grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .keys-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .fields-row { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.72rem; min-width: 0; }
  .field input, .field select { width: 100%; min-width: 0; }
  .field.inline { flex-direction: row; align-items: center; gap: 6px; }
  .checks { display: flex; flex-direction: column; gap: 4px; font-size: 0.78rem; }
  .check-row { display: flex; align-items: center; gap: 6px; }
  .report-box { display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 8px; background: rgba(255, 255, 255, 0.04); font-size: 0.78rem; }
  .report-line { display: flex; justify-content: space-between; gap: 6px; }
  .ok-text { color: #6ee7a8; }
  .bad-text { color: #ff8a8a; }
  .issue { color: #ffb4a2; margin: 0; }
</style>
