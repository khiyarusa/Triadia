<script lang="ts">
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { PlatformerConfig, ReachabilityReport, ValidationIssue } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<PlatformerConfig | null>(project?.platformer?.templateId ? (project.platformer as PlatformerConfig) : null);
  const issues = $derived((editor.issues ?? ([] as ValidationIssue[])).filter((i) => i.code.startsWith('PF_')));
  let seed = $state(25);
  let busy = $state(false);
  let levelIdx = $state(0);
  let report = $state<ReachabilityReport | null>(null);
  let presetMap = $state<Record<string, Record<string, unknown>>>({});
  const totalNodes = $derived(project?.scenes?.[0]?.nodes?.length ?? 0);
  const level = $derived(cfg?.levels?.[Math.min(levelIdx, Math.max((cfg?.levels?.length ?? 1) - 1, 0))] ?? null);
  const totalGaps = $derived((cfg?.levels ?? []).reduce((sum, l) => sum + (l.gaps?.length ?? 0), 0));

  function clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function loadLibrary() {
    try {
      const lib = (await api.platformerLibrary()) as unknown as { movementPresets?: Record<string, Record<string, unknown>> };
      presetMap = lib.movementPresets ?? {};
    } catch {
      presetMap = {};
    }
  }
  void loadLibrary();

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyPlatformerTemplate', variant: 'level-pack', seed: Number(seed) }] as never);
      if (ok) {
        toast(t('platformer.created'), 'ok');
        report = null;
        levelIdx = 0;
      }
    } finally {
      busy = false;
    }
  }
  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updatePlatformerTemplate' }] as never);
    if (ok) toast(t('platformer.templateUpdated'), 'ok');
  }
  async function patch(next: PlatformerConfig, message?: string) {
    const ok = await runCommands([{ type: 'setPlatformerConfig', platformer: next }] as never);
    if (ok && message) toast(message, 'ok');
    return ok;
  }
  function mutate(fn: (draft: PlatformerConfig) => void, message?: string) {
    if (!cfg) return;
    const draft = clone(cfg);
    fn(draft);
    void patch(draft, message);
  }
  function patchMovement(patchM: Partial<PlatformerConfig['movement']>, message?: string) {
    mutate((d) => {
      d.movement = { ...d.movement, ...patchM };
    }, message);
  }
  function pickFeel(name: string) {
    if (!cfg) return;
    const preset = presetMap[name] as unknown as PlatformerConfig['movement'] | undefined;
    if (preset) {
      const clean = clone(preset);
      clean.preset = name;
      mutate((d) => {
        d.movement = clean;
      }, t('platformer.saved'));
      return;
    }
    const fallback: Record<string, Partial<PlatformerConfig['movement']>> = {
      tight: { runSpeed: 7.4, walkSpeed: 4.5, jumpHeight: 3.0, gravity: 26, coyoteTime: 0.12, jumpBuffer: 0.12, accel: 32, decel: 28 },
      floaty: { runSpeed: 6.4, walkSpeed: 4.0, jumpHeight: 3.3, gravity: 16, coyoteTime: 0.16, jumpBuffer: 0.16, accel: 20, decel: 16 },
      classic: { runSpeed: 7.0, walkSpeed: 4.2, jumpHeight: 2.8, gravity: 22, coyoteTime: 0.1, jumpBuffer: 0.1, accel: 36, decel: 36 }
    };
    patchMovement({ preset: name, ...(fallback[name] ?? {}) }, t('platformer.saved'));
  }
  function patchLevel(fn: (lv: PlatformerConfig['levels'][number]) => void) {
    if (!cfg || !level) return;
    mutate((d) => {
      const lv = d.levels.find((x) => x.id === level.id);
      if (lv) fn(lv);
    });
  }
  function updatePlatform(pid: string, patchP: Record<string, unknown>) {
    patchLevel((lv) => {
      const p = lv.platforms.find((x) => x.id === pid);
      if (p) Object.assign(p, patchP);
    });
  }
  function updateHazard(hid: string, patchH: Record<string, unknown>) {
    patchLevel((lv) => {
      const h = lv.hazards.find((x) => x.id === hid);
      if (h) Object.assign(h, patchH);
    });
  }
  function pathText(path: [number, number, number][]): string {
    return (path ?? []).map((p) => p.map((n) => String(n)).join(',')).join('; ');
  }
  function parsePath(text: string): [number, number, number][] {
    const out: [number, number, number][] = [];
    for (const chunk of text.split(';')) {
      const parts = chunk.split(',').map((v) => Number(v.trim()));
      if (parts.length === 3 && parts.every((n) => Number.isFinite(n))) out.push([parts[0], parts[1], parts[2]]);
    }
    return out;
  }
  function addPathPoint(pid: string) {
    if (!level) return;
    const p = level.platforms.find((x) => x.id === pid);
    if (!p) return;
    const path = parsePath(pathText(p.path));
    const last = path.length ? path[path.length - 1] : [0, 0, 0];
    path.push([Number(last[0]) + 1, Number(last[1]), Number(last[2])]);
    updatePlatform(pid, { path });
  }
  function patchCamera(patchC: Partial<PlatformerConfig['camera']>) {
    mutate((d) => {
      d.camera = { ...d.camera, ...patchC };
    });
  }
  function patchFlow(patchF: Partial<PlatformerConfig['flow']>) {
    mutate((d) => {
      d.flow = { ...d.flow, ...patchF };
    });
  }
  function patchEconomy(patchE: Partial<PlatformerConfig['economy']>) {
    mutate((d) => {
      d.economy = { ...d.economy, ...patchE };
    });
  }
  async function validateReachability() {
    if (!editor.projectId || !cfg || busy) return;
    busy = true;
    try {
      const res = await api.platformerValidateReachability(editor.projectId, { platformer: clone(cfg) });
      report = res.report;
      toast(res.report.valid ? t('platformer.valid') : t('platformer.invalid'), res.report.valid ? 'ok' : 'info');
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      busy = false;
    }
  }
  const n = (v: string) => Number(v);
</script>

<div class="pf-panel" data-platformer-panel>
  <p class="muted small">{t('platformer.subtitle')}</p>

  <section class="pf-section" data-platformer-template>
    <h4>{t('platformer.templateTitle')}</h4>
    {#if cfg}
      <div class="status-grid">
        <div><span>{t('platformer.templateId')}</span><strong>{cfg.templateId}</strong></div>
        <div><span>{t('platformer.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('platformer.levelsCount', { levels: localizedNumber(cfg.levels.length), gaps: localizedNumber(totalGaps) })}</span></div>
      </div>
    {:else}
      <p class="muted small">{t('platformer.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('platformer.seed')}</span><input type="number" min="0" max="999999" step="1" data-pf-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-pf-create disabled={busy} onclick={applyTemplate}>{cfg ? t('platformer.applySeed') : t('platformer.create')}</button>
      {#if cfg}<button class="mini" data-pf-update onclick={updateTemplate}>{t('platformer.updateTemplate')}</button>{/if}
    </div>
    <p class="muted tiny">{t('platformer.templateHint')}</p>
  </section>

  {#if cfg}
    <section class="pf-section" data-pf-reach-box>
      <h4>{t('platformer.reachability')}</h4>
      <div class="row-actions">
        <button class="primary mini" data-pf-validate disabled={busy} onclick={validateReachability}>{t('platformer.validate')}</button>
      </div>
      {#if report}
        <div class="sub-box" data-pf-reachability>
          <strong class:ok={report.valid} class:warn={!report.valid}>{i18n.locale === 'fa' ? report.messageFa : report.messageEn}</strong>
          <span class="muted tiny num">{t('platformer.jumpArc', { height: localizedNumber(Number(report.jump.maxHeight.toFixed(2))), distance: localizedNumber(Number(report.jump.distanceFlat.toFixed(2))), air: localizedNumber(Number(report.jump.airTimeSecs.toFixed(2))) })}</span>
          {#each report.levels as lv}
            <span class="tiny" class:ok={lv.valid} class:warn={!lv.valid}>#{lv.levelId}: {localizedNumber(lv.checkedGaps)} gaps · {lv.valid ? 'OK' : lv.unreachableGaps.join(', ')}</span>
          {/each}
        </div>
      {/if}
    </section>

    <section class="pf-section" data-pf-movement>
      <h4>{t('platformer.movementTitle')}</h4>
      <div class="row-actions">
        {#each ['tight', 'floaty', 'classic'] as p}
          <button class="chip" class:active={cfg.movement.preset === p} data-pf-feel={p} onclick={() => pickFeel(p)}>{t(('platformer.feel.' + p) as TextKey)}</button>
        {/each}
      </div>
      <div class="grid-2">
        <label class="field"><span>{t('platformer.runSpeed')}</span><input type="number" min="2" max="16" step="0.1" data-pf-run-speed value={cfg.movement.runSpeed} onchange={(e) => patchMovement({ runSpeed: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.walkSpeed')}</span><input type="number" min="1" max="12" step="0.1" value={cfg.movement.walkSpeed} onchange={(e) => patchMovement({ walkSpeed: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.jumpHeight')}</span><input type="number" min="0.5" max="8" step="0.1" data-pf-jump-height value={cfg.movement.jumpHeight} onchange={(e) => patchMovement({ jumpHeight: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.gravity')}</span><input type="number" min="6" max="60" step="0.5" value={cfg.movement.gravity} onchange={(e) => patchMovement({ gravity: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.coyote')}</span><input type="number" min="0.02" max="0.4" step="0.01" data-pf-coyote value={cfg.movement.coyoteTime} onchange={(e) => patchMovement({ coyoteTime: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.jumpBuffer')}</span><input type="number" min="0.02" max="0.4" step="0.01" data-pf-buffer value={cfg.movement.jumpBuffer} onchange={(e) => patchMovement({ jumpBuffer: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.jumpCut')}</span><input type="number" min="0.1" max="0.9" step="0.05" value={cfg.movement.jumpCutMultiplier} onchange={(e) => patchMovement({ jumpCutMultiplier: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.wallSlide')}</span><input type="number" min="0" max="10" step="0.2" value={cfg.movement.wallSlideSpeed} onchange={(e) => patchMovement({ wallSlideSpeed: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.wallJump')}</span><input type="number" min="0.5" max="6" step="0.1" value={cfg.movement.wallJumpHeight} onchange={(e) => patchMovement({ wallJumpHeight: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.dashSpeed')}</span><input type="number" min="5" max="40" step="0.5" value={cfg.movement.dashSpeed} onchange={(e) => patchMovement({ dashSpeed: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.dashDistance')}</span><input type="number" min="1" max="15" step="0.5" value={cfg.movement.dashDistance} onchange={(e) => patchMovement({ dashDistance: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.accel')}</span><input type="number" min="5" max="100" step="1" value={cfg.movement.accel} onchange={(e) => patchMovement({ accel: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-pf-variable-jump checked={cfg.movement.variableJump} onchange={(e) => patchMovement({ variableJump: e.currentTarget.checked })} /><span>{t('platformer.variableJump')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.movement.dashStub} onchange={(e) => patchMovement({ dashStub: e.currentTarget.checked })} /><span>{t('platformer.dashStub')}</span></label>
      </div>
      <p class="muted tiny">{t('platformer.movementHint')}</p>
    </section>

    <section class="pf-section" data-pf-camera>
      <h4>{t('platformer.cameraTitle')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('platformer.cameraDistance')}</span><input type="number" min="3" max="30" step="0.5" value={cfg.camera.distance} onchange={(e) => patchCamera({ distance: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.cameraHeight')}</span><input type="number" min="0.5" max="12" step="0.1" value={cfg.camera.height} onchange={(e) => patchCamera({ height: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.lookahead')}</span><input type="number" min="0" max="8" step="0.1" data-pf-camera-lookahead value={cfg.camera.lookahead} onchange={(e) => patchCamera({ lookahead: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.deadZoneX')}</span><input type="number" min="0" max="6" step="0.1" value={cfg.camera.deadZoneX} onchange={(e) => patchCamera({ deadZoneX: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.deadZoneY')}</span><input type="number" min="0" max="6" step="0.1" value={cfg.camera.deadZoneY} onchange={(e) => patchCamera({ deadZoneY: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.catchup')}</span><input type="number" min="1" max="20" step="0.5" value={cfg.camera.verticalCatchupSpeed} onchange={(e) => patchCamera({ verticalCatchupSpeed: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.smoothing')}</span><input type="number" min="1" max="20" step="0.5" value={cfg.camera.smoothing} onchange={(e) => patchCamera({ smoothing: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.fov')}</span><input type="number" min="30" max="90" step="1" value={cfg.camera.fov} onchange={(e) => patchCamera({ fov: n(e.currentTarget.value) })} /></label>
      </div>
    </section>

    {#if level}
      <section class="pf-section" data-pf-levels data-pf-level-id={level.id}>
        <h4>{t('platformer.levelsTitle')}</h4>
        <div class="grid-2">
          <label class="field"><span>{t('platformer.level')}</span>
            <select data-pf-level-select value={level.id} onchange={(e) => (levelIdx = Math.max(0, cfg.levels.findIndex((x) => x.id === e.currentTarget.value)))}>
              {#each cfg.levels as lv}<option value={lv.id}>{i18n.locale === 'fa' ? lv.nameFa : lv.nameEn}</option>{/each}
            </select>
          </label>
          <label class="field"><span>{t('platformer.parTime')}</span><input type="number" min="1" max="3600" step="1" data-pf-par-time value={level.parTimeSecs} onchange={(e) => patchLevel((lv) => { lv.parTimeSecs = n(e.currentTarget.value); })} /></label>
          <label class="field"><span>{t('platformer.difficulty')}</span><input type="number" min="1" max="99" step="1" data-pf-difficulty value={level.difficulty} onchange={(e) => patchLevel((lv) => { lv.difficulty = n(e.currentTarget.value); })} /></label>
          <label class="field"><span>{t('platformer.level')} (fa / en)</span>
            <div class="triple">
              <input value={level.nameFa} onchange={(e) => patchLevel((lv) => { lv.nameFa = e.currentTarget.value; })} />
              <input value={level.nameEn} onchange={(e) => patchLevel((lv) => { lv.nameEn = e.currentTarget.value; })} />
            </div>
          </label>
        </div>
        <span class="muted tiny num">{t('platformer.gaps')}: {localizedNumber(level.gaps.length)} · {t('platformer.platforms')}: {localizedNumber(level.platforms.length)} · {t('platformer.hazards')}: {localizedNumber(level.hazards.length)} · {t('platformer.collectibles')}: {localizedNumber(level.collectibles.length)} · {t('platformer.checkpoints')}: {localizedNumber(level.checkpointNodeIds.length)}</span>
        <div class="sub-head"><strong class="small">{t('platformer.platforms')}</strong></div>
        {#each level.platforms as p}
          <div class="card-row" data-pf-platform={p.id}>
            <strong class="tiny">{p.kind} · {p.id.slice(0, 8)}</strong>
            <div class="grid-3">
              <label class="field"><span>{t('platformer.platformSpeed')}</span><input type="number" min="0.1" max="30" step="0.1" data-pf-platform-speed value={p.speed} onchange={(e) => updatePlatform(p.id, { speed: n(e.currentTarget.value) })} /></label>
              <label class="field"><span>{t('platformer.moveDistance')}</span><input type="number" min="0" max="60" step="0.2" value={p.moveDistance} onchange={(e) => updatePlatform(p.id, { moveDistance: n(e.currentTarget.value) })} /></label>
              <label class="field"><span>{t('platformer.platformKind')}</span><input value={p.kind} disabled /></label>
            </div>
            <label class="field"><span>{t('platformer.path')}</span><textarea rows="2" data-pf-platform-path value={pathText(p.path)} onchange={(e) => updatePlatform(p.id, { path: parsePath(e.currentTarget.value) })}></textarea></label>
            <div class="row-actions"><button class="mini" data-pf-add-path-point onclick={() => addPathPoint(p.id)}>{t('platformer.addPathPoint')}</button><span class="muted tiny num">{localizedNumber((p.path ?? []).length)} pts</span></div>
          </div>
        {/each}
        <p class="muted tiny">{t('platformer.pathHint')}</p>
        <div class="sub-head"><strong class="small">{t('platformer.hazards')}</strong></div>
        {#each level.hazards as h}
          <div class="card-row" data-pf-hazard={h.id}>
            <strong class="tiny">{h.kind} · {h.id.slice(0, 8)}</strong>
            <div class="grid-3">
              <label class="field"><span>{t('platformer.hazardDamage')}</span><input type="number" min="1" max="100" step="1" data-pf-hazard-damage value={h.damage} onchange={(e) => updateHazard(h.id, { damage: n(e.currentTarget.value) })} /></label>
              <label class="field"><span>{t('platformer.hazardPeriod')}</span><input type="number" min="0" max="20" step="0.1" value={h.periodSecs} onchange={(e) => updateHazard(h.id, { periodSecs: n(e.currentTarget.value) })} /></label>
              <label class="field"><span>{t('platformer.hazardKind')}</span><input value={h.kind} disabled /></label>
            </div>
          </div>
        {/each}
      </section>
    {/if}

    <section class="pf-section" data-pf-flow>
      <h4>{t('platformer.economyTitle')}</h4>
      <div class="grid-3">
        <label class="field"><span>{t('platformer.coinValue')}</span><input type="number" min="1" max="1000" step="1" data-pf-coin-value value={cfg.economy.coinValue} onchange={(e) => patchEconomy({ coinValue: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.starValue')}</span><input type="number" min="1" max="1000" step="1" value={cfg.economy.starValue} onchange={(e) => patchEconomy({ starValue: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.secretValue')}</span><input type="number" min="1" max="1000" step="1" value={cfg.economy.secretValue} onchange={(e) => patchEconomy({ secretValue: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.gradeS')}</span><input type="number" min="1" max="100" step="1" data-pf-grade-s value={cfg.economy.gradeS} onchange={(e) => patchEconomy({ gradeS: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.gradeA')}</span><input type="number" min="1" max="100" step="1" value={cfg.economy.gradeA} onchange={(e) => patchEconomy({ gradeA: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.gradeB')}</span><input type="number" min="1" max="100" step="1" value={cfg.economy.gradeB} onchange={(e) => patchEconomy({ gradeB: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="grid-2">
        <label class="field"><span>{t('platformer.maxLives')}</span><input type="number" min="1" max="9" step="1" data-pf-lives value={cfg.flow.maxLives} onchange={(e) => patchFlow({ maxLives: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('platformer.respawnDelay')}</span><input type="number" min="0.1" max="5" step="0.1" value={cfg.flow.respawnDelay} onchange={(e) => patchFlow({ respawnDelay: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-pf-speedrun checked={cfg.flow.speedrunMode} onchange={(e) => patchFlow({ speedrunMode: e.currentTarget.checked })} /><span>{t('platformer.speedrun')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.flow.worldMapStub} onchange={(e) => patchFlow({ worldMapStub: e.currentTarget.checked })} /><span>{t('platformer.worldMap')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.flow.levelSelect} onchange={(e) => patchFlow({ levelSelect: e.currentTarget.checked })} /><span>{t('platformer.levelSelect')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.flow.ghostStub} onchange={(e) => patchFlow({ ghostStub: e.currentTarget.checked })} /><span>{t('platformer.ghostStub')}</span></label>
        <label class="check-row"><input type="checkbox" data-pf-ghost-reuse checked={cfg.flow.ghostReuseRacingModel} onchange={(e) => patchFlow({ ghostReuseRacingModel: e.currentTarget.checked })} /><span>{t('platformer.ghostReuse')}</span></label>
        <label class="check-row"><input type="checkbox" data-pf-touch checked={cfg.touchControls} onchange={(e) => mutate((d) => { d.touchControls = e.currentTarget.checked; })} /><span>{t('platformer.touchControls')}</span></label>
      </div>
      <p class="muted tiny">{t('platformer.economyHint')}</p>
    </section>

    <section class="pf-section" data-pf-issues>
      <h4>{t('platformer.issues')}</h4>
      {#if issues.length === 0}
        <p class="ok small">{t('platformer.noIssues')}</p>
      {:else}
        {#each issues.slice(0, 8) as issue}
          <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-pf-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
        {/each}
      {/if}
      <p class="muted tiny">{t('platformer.perfNote', { fps: localizedNumber(30), nodes: localizedNumber(totalNodes) })}</p>
    </section>
  {/if}
</div>

<style>
  .pf-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .pf-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .pf-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .grid-3 { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 6px; }
  .triple { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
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
</style>
