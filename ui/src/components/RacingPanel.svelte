<script lang="ts">
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { LapValidation, RacingConfig, ValidationIssue } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<RacingConfig | null>(project?.racing?.templateId ? project.racing : null);
  const issues = $derived((editor.issues ?? []).filter((i: ValidationIssue) => i.code.startsWith('RACE_')));
  let seed = $state(23);
  let trackHash = $state('');
  let lapResult = $state<LapValidation | null>(null);
  let samples = $state(0);
  let busy = $state(false);

  function clone<T>(v: T): T {
    return JSON.parse(JSON.stringify(v)) as T;
  }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function refreshInfo() {
    if (!editor.projectId) return;
    try {
      const res = (await api.racing(editor.projectId)) as unknown as {
        trackHash: string;
        samples: number;
      };
      trackHash = res.trackHash;
      samples = res.samples;
    } catch {
      trackHash = '';
    }
  }
  void refreshInfo();
  $effect(() => {
    const h = editor.hash;
    void h;
    void refreshInfo();
  });

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyRacingTemplate', variant: 'circuit', seed: Number(seed) }] as never);
      if (ok) {
        toast(t('racing.created'), 'ok');
        lapResult = null;
      }
    } finally {
      busy = false;
    }
  }

  async function patch(next: RacingConfig, message?: string) {
    const ok = await runCommands([{ type: 'setRacingConfig', racing: next }] as never);
    if (ok && message) toast(message, 'ok');
  }
  function patchVehicle(patchObj: Partial<RacingConfig['vehicle']>, message?: string) {
    if (!cfg) return;
    void patch({ ...clone(cfg), vehicle: { ...clone(cfg.vehicle), ...patchObj } }, message);
  }
  function patchTrack(patchObj: Partial<RacingConfig['track']>, message?: string) {
    if (!cfg) return;
    const next: RacingConfig = { ...clone(cfg), track: { ...clone(cfg.track), ...patchObj } };
    if (patchObj.laps !== undefined) next.race = { ...clone(cfg.race), laps: patchObj.laps };
    void patch(next, message);
  }
  function patchCamera(patchObj: Partial<RacingConfig['camera']>) {
    if (!cfg) return;
    void patch({ ...clone(cfg), camera: { ...clone(cfg.camera), ...patchObj } });
  }
  function patchAi(idx: number, patchObj: Partial<RacingConfig['aiRacers'][number]>) {
    if (!cfg) return;
    const list = clone(cfg.aiRacers);
    list[idx] = { ...list[idx], ...patchObj };
    void patch({ ...clone(cfg), aiRacers: list });
  }
  function pickPreset(preset: string) {
    if (!cfg) return;
    // Let the IR preset defaults be applied by setting preset and kind; server
    // runtime uses tuned numbers stored in IR, so reset common defaults here.
    const defaults: Record<string, Partial<RacingConfig['vehicle']>> = {
      arcade: { maxSpeed: 34, acceleration: 15, braking: 24, steering: 1.6, grip: 7, driftGrip: 2, boostForce: 14, airborneControl: 0.25 },
      drift: { maxSpeed: 31, acceleration: 13, braking: 22, steering: 1.9, grip: 5.2, driftGrip: 1.2, boostForce: 12, airborneControl: 0.25 },
      sim_lite: { maxSpeed: 37, acceleration: 11, braking: 28, steering: 1.35, grip: 8.5, driftGrip: 4, boostForce: 10, airborneControl: 0.15 }
    };
    patchVehicle({ preset, ...(defaults[preset] ?? {}) }, t('racing.presetApplied'));
  }
  function pickKind(kind: string) {
    const colors: Record<string, Partial<RacingConfig['vehicle']>> = {
      car: { bodyColor: '#d64545', accentColor: '#f5f5f5', wheelColor: '#1f2328' },
      bike: { bodyColor: '#2f8f6b', accentColor: '#e8f5e9', wheelColor: '#111111' },
      kart: { bodyColor: '#f2b134', accentColor: '#c0392b', wheelColor: '#222222' }
    };
    patchVehicle({ kind, ...(colors[kind] ?? {}) });
  }
  async function validateLaps() {
    if (!editor.projectId || busy) return;
    busy = true;
    try {
      const res = await api.racingValidateLaps(editor.projectId, {});
      lapResult = res.validation;
      trackHash = res.trackHash;
      toast(res.validation.valid ? t('racing.lapOk') : t('racing.lapBad'), res.validation.valid ? 'ok' : 'info');
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      busy = false;
    }
  }
  function n(v: string): number {
    return Number(v);
  }
  const vehicle = $derived(cfg?.vehicle);
  const track = $derived(cfg?.track);
  const cam = $derived(cfg?.camera);
</script>

<div class="race-panel" data-racing-panel>
  <p class="muted small">{t('racing.subtitle')}</p>

  <section class="race-section" data-race-template>
    <h4>{t('racing.templateTitle')}</h4>
    {#if cfg}
      <div class="status-grid">
        <div><span>{t('racing.templateId')}</span><strong>{cfg.templateId}</strong></div>
        <div><span>{t('racing.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('racing.seed')}</span><strong class="num">{localizedNumber(cfg.track.seed)}</strong></div>
        <div><span>{t('racing.samples')}</span><strong class="num">{localizedNumber(samples)}</strong></div>
        <div><span>{t('racing.checkpoints')}</span><strong class="num">{localizedNumber(cfg.track.checkpoints.length)}</strong></div>
        <div><span>{t('racing.trackHash')}</span><strong class="mono">{trackHash.slice(0, 10)}</strong></div>
      </div>
    {:else}
      <p class="muted small">{t('racing.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('racing.seed')}</span><input type="number" min="0" max="999999" step="1" data-race-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-race-create disabled={busy} onclick={applyTemplate}>{cfg ? t('racing.applySeed') : t('racing.create')}</button>
    </div>
    <p class="muted tiny">{t('racing.templateHint')}</p>
  </section>

  {#if cfg && vehicle && track && cam}
    <section class="race-section" data-race-handling>
      <h4>{t('racing.handling')}</h4>
      <div class="row-actions">
        {#each ['arcade', 'drift', 'sim_lite'] as p}
          <button class="chip" class:active={vehicle.preset === p} data-race-preset={p} onclick={() => pickPreset(p)}>{t(('racing.preset.' + p) as TextKey)}</button>
        {/each}
      </div>
      <div class="row-actions">
        {#each ['car', 'bike', 'kart'] as k}
          <button class="chip" class:active={vehicle.kind === k} data-race-kind={k} onclick={() => pickKind(k)}>{t(('racing.kind.' + k) as TextKey)}</button>
        {/each}
      </div>
      <div class="grid-2">
        <label class="field"><span>{t('racing.maxSpeed')}</span><input type="number" min="8" max="90" step="0.5" data-race-max-speed value={vehicle.maxSpeed} onchange={(e) => patchVehicle({ maxSpeed: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.accel')}</span><input type="number" min="2" max="60" step="0.5" value={vehicle.acceleration} onchange={(e) => patchVehicle({ acceleration: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.braking')}</span><input type="number" min="4" max="80" step="0.5" value={vehicle.braking} onchange={(e) => patchVehicle({ braking: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.steering')}</span><input type="number" min="0.5" max="3" step="0.05" data-race-steering value={vehicle.steering} onchange={(e) => patchVehicle({ steering: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.grip')}</span><input type="number" min="1" max="16" step="0.1" value={vehicle.grip} onchange={(e) => patchVehicle({ grip: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.driftGrip')}</span><input type="number" min="0.3" max="12" step="0.1" value={vehicle.driftGrip} onchange={(e) => patchVehicle({ driftGrip: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.boostForce')}</span><input type="number" min="0" max="60" step="0.5" data-race-boost value={vehicle.boostForce} onchange={(e) => patchVehicle({ boostForce: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.airControl')}</span><input type="number" min="0" max="1" step="0.05" value={vehicle.airborneControl} onchange={(e) => patchVehicle({ airborneControl: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="grid-3">
        <label class="field"><span>{t('racing.bodyColor')}</span><input type="color" data-race-body-color value={vehicle.bodyColor} onchange={(e) => patchVehicle({ bodyColor: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('racing.accentColor')}</span><input type="color" value={vehicle.accentColor} onchange={(e) => patchVehicle({ accentColor: e.currentTarget.value })} /></label>
        <label class="field"><span>{t('racing.wheelColor')}</span><input type="color" value={vehicle.wheelColor} onchange={(e) => patchVehicle({ wheelColor: e.currentTarget.value })} /></label>
      </div>
      <p class="muted tiny">{t('racing.handlingHint')}</p>
    </section>

    <section class="race-section" data-race-track>
      <h4>{t('racing.trackTitle')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('racing.roadWidth')}</span><input type="number" min="4" max="24" step="0.5" data-race-width value={track.roadWidth} onchange={(e) => patchTrack({ roadWidth: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.banking')}</span><input type="number" min="-12" max="12" step="1" data-race-banking value={track.bankingDeg} onchange={(e) => patchTrack({ bankingDeg: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.laps')}</span><input type="number" min="1" max="99" step="1" data-race-laps value={track.laps} onchange={(e) => patchTrack({ laps: n(e.currentTarget.value) }, t('racing.saved'))} /></label>
        <label class="field"><span>{t('racing.countdown')}</span><input type="number" min="0.5" max="10" step="0.5" value={track.countdownSecs} onchange={(e) => patchTrack({ countdownSecs: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="checkpoints">
        <strong class="small">{t('racing.checkpoints')} ({(track.checkpoints ?? []).length})</strong>
        <div class="cp-row">
          {#each track.checkpoints ?? [] as cp, i}
            <span class="pill num" data-race-checkpoint={cp.id}>{localizedNumber(i)}: #{localizedNumber(cp.sampleIndex)}</span>
          {/each}
        </div>
      </div>
      <div class="row-actions">
        <button class="primary mini" data-race-validate disabled={busy} onclick={validateLaps}>{t('racing.validateLaps')}</button>
      </div>
      {#if lapResult}
        <div class="sub-box" data-race-lap-result>
          <strong class:ok={lapResult.valid} class:warn={!lapResult.valid}>{i18n.locale === 'fa' ? lapResult.messageFa : lapResult.messageEn}</strong>
          <span class="muted tiny num">
            {t('racing.lapProof', {
              laps: localizedNumber(lapResult.lapsCompleted),
              time: localizedNumber(Number(lapResult.lapTimeSecs.toFixed(2))),
              wrong: localizedNumber(lapResult.wrongWayEvents),
              shortcuts: localizedNumber(lapResult.shortcutRejected)
            })}
          </span>
        </div>
      {/if}
      <p class="muted tiny">{t('racing.trackHint')}</p>
    </section>

    <section class="race-section" data-race-ai>
      <h4>{t('racing.aiTitle')} <span class="num">{localizedNumber(cfg.aiRacers.length)}</span></h4>
      {#each cfg.aiRacers as racer, i}
        <div class="racer-row" data-race-ai-racer={racer.id}>
          <strong class="small">{i18n.locale === 'fa' ? racer.nameFa : racer.nameEn}</strong>
          <label class="field"><span>{t('racing.skill')}</span><input type="number" min="0.1" max="1" step="0.05" value={racer.skill} onchange={(e) => patchAi(i, { skill: n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('racing.lineOffset')}</span><input type="number" min="-6" max="6" step="0.25" value={racer.lineOffset} onchange={(e) => patchAi(i, { lineOffset: n(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('racing.rubberBand')}</span><input type="number" min="0" max="1" step="0.05" value={racer.rubberBand} onchange={(e) => patchAi(i, { rubberBand: n(e.currentTarget.value) })} /></label>
        </div>
      {/each}
      <p class="muted tiny">{t('racing.aiHint')}</p>
    </section>

    <section class="race-section" data-race-camera>
      <h4>{t('racing.cameraTitle')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('racing.cameraMode')}</span>
          <select value={cam.mode} onchange={(e) => patchCamera({ mode: e.currentTarget.value })}>
            <option value="chase">{t('racing.camera.chase')}</option>
            <option value="hood">{t('racing.camera.hood')}</option>
          </select>
        </label>
        <label class="field"><span>{t('racing.fov')}</span><input type="number" min="40" max="110" step="1" value={cam.fov} onchange={(e) => patchCamera({ fov: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.camDistance')}</span><input type="number" min="3" max="15" step="0.5" value={cam.distance} onchange={(e) => patchCamera({ distance: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.camHeight')}</span><input type="number" min="0.8" max="8" step="0.1" value={cam.height} onchange={(e) => patchCamera({ height: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('racing.kickAmount')}</span><input type="number" min="0" max="30" step="1" data-race-kick value={cam.kickAmount} onchange={(e) => patchCamera({ kickAmount: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-race-fov-kick checked={cam.speedFovKick} onchange={(e) => patchCamera({ speedFovKick: e.currentTarget.checked })} /><span>{t('racing.fovKick')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cam.replayStub} onchange={(e) => patchCamera({ replayStub: e.currentTarget.checked })} /><span>{t('racing.replayStub')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.touch.buttons} onchange={(e) => patch({ ...clone(cfg), touch: { ...clone(cfg.touch), buttons: e.currentTarget.checked } })} /><span>{t('racing.touchButtons')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.touch.tiltStub} onchange={(e) => patch({ ...clone(cfg), touch: { ...clone(cfg.touch), tiltStub: e.currentTarget.checked } })} /><span>{t('racing.tiltStub')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.race.ghostStub} onchange={(e) => patch({ ...clone(cfg), race: { ...clone(cfg.race), ghostStub: e.currentTarget.checked } })} /><span>{t('racing.ghostStub')}</span></label>
      </div>
      <p class="muted tiny">{t('racing.cameraHint')}</p>
    </section>

    <section class="race-section" data-race-issues>
      <h4>{t('racing.issues')}</h4>
      {#if issues.length === 0}
        <p class="ok small">{t('racing.noIssues')}</p>
      {:else}
        {#each issues.slice(0, 8) as issue}
          <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-race-issue={issue.code}>
            {i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}
          </p>
        {/each}
      {/if}
      <p class="muted tiny">{t('racing.perfNote', { fps: localizedNumber(30) })}</p>
    </section>
  {/if}
</div>

<style>
  .race-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .race-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .race-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .grid-3 { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field.inline { flex-direction: row; align-items: center; gap: 5px; }
  .field input, .field select { width: 100%; }
  .field.inline input { width: 92px; }
  .chip { display: inline-flex; flex-direction: column; align-items: flex-start; gap: 1px; padding: 4px 8px; border: 1px solid var(--line); border-radius: 7px; background: transparent; color: inherit; cursor: pointer; font-size: 0.78rem; }
  .chip.active { border-color: var(--accent); }
  .status-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; font-size: 0.72rem; }
  .status-grid > div { border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 1px; }
  .status-grid span { color: var(--muted); font-size: 0.64rem; }
  .mono { font-family: ui-monospace, monospace; font-size: 0.7rem; }
  .checkpoints { display: flex; flex-direction: column; gap: 4px; }
  .cp-row { display: flex; flex-wrap: wrap; gap: 4px; }
  .pill { font-size: 0.68rem; border: 1px solid var(--line); border-radius: 999px; padding: 1px 7px; }
  .racer-row { display: grid; grid-template-columns: 1.2fr 1fr 1fr 1fr; gap: 5px; align-items: end; border: 1px solid var(--line); border-radius: 6px; padding: 5px; }
  .checks { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.74rem; }
  .check-row input { width: auto; }
  .sub-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .note { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
</style>
