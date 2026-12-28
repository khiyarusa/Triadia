<script lang="ts">
  import { editor, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { AudioConfig, AudioStats, LoudnessReport, ValidationIssue } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const cfg = $derived<AudioConfig | null>(project?.audio?.templateId ? (project.audio as AudioConfig) : null);
  const issues = $derived((editor.issues ?? ([] as ValidationIssue[])).filter((i) => i.code.startsWith('AUDIO_')));
  let seed = $state(27);
  let busy = $state(false);
  let stats = $state<AudioStats | null>(null);
  let loudness = $state<LoudnessReport | null>(null);
  const hooksList = ['footstep', 'jump', 'land', 'impact', 'ui_click', 'ui_back', 'weapon_fire', 'weapon_reload', 'hit', 'enemy_alert', 'pickup', 'dialogue_blip'];

  function clone<T>(v: T): T { return JSON.parse(JSON.stringify(v)) as T; }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  async function refresh() {
    if (!editor.projectId) return;
    try {
      const res = await api.audio(editor.projectId);
      stats = res.stats;
      loudness = res.loudness;
    } catch { stats = null; }
  }
  $effect(() => { const h = editor.hash; void h; void refresh(); });

  async function applyTemplate() {
    if (busy) return;
    busy = true;
    try {
      const ok = await runCommands([{ type: 'applyAudioTemplate', variant: 'showcase', seed: Number(seed) }] as never);
      if (ok) toast(t('audio.created'), 'ok');
    } finally { busy = false; }
  }
  async function updateTemplate() {
    const ok = await runCommands([{ type: 'updateAudioTemplate' }] as never);
    if (ok) toast(t('audio.templateUpdated'), 'ok');
  }
  function mutate(fn: (draft: AudioConfig) => void, message?: string) {
    if (!cfg) return;
    const draft = clone(cfg);
    fn(draft);
    void runCommands([{ type: 'setAudioConfig', audio: draft }] as never).then((ok) => { if (ok && message) toast(message, 'ok'); });
  }
  function updateBus(name: string, p: Record<string, unknown>) {
    mutate((d) => { const b = d.buses.find((x) => x.name === name); if (b) Object.assign(b, p); });
  }
  function updateClip(id: string, p: Record<string, unknown>) {
    mutate((d) => { const c = d.clips.find((x) => x.id === id); if (c) Object.assign(c, p); });
  }
  function updateEmitter(id: string, p: Record<string, unknown>) {
    mutate((d) => { const e = d.emitters.find((x) => x.id === id); if (e) Object.assign(e, p); });
  }
  function updateMusic(id: string, p: Record<string, unknown>) {
    mutate((d) => { const m = d.music.states.find((x) => x.id === id); if (m) Object.assign(m, p); });
  }
  function updateFootstep(surface: string, p: Record<string, unknown>) {
    mutate((d) => { const f = d.footsteps.find((x) => x.surface === surface); if (f) Object.assign(f, p); });
  }
  function updateHook(hook: string, p: Record<string, unknown>) {
    mutate((d) => { const h = d.hooks.find((x) => x.hook === hook); if (h) Object.assign(h, p); });
  }
  function updateAccess(p: Record<string, unknown>) {
    mutate((d) => { d.accessibility = { ...d.accessibility, ...p } as never; });
  }
  function updateExport(p: Record<string, unknown>) {
    mutate((d) => { d.exportAudio = { ...d.exportAudio, ...p } as never; });
  }
  async function checkLoudness() {
    if (!editor.projectId || !cfg || busy) return;
    busy = true;
    try {
      const res = await api.audioLoudness(editor.projectId, { audio: clone(cfg) });
      loudness = res.loudness;
      toast(res.loudness.valid ? t('audio.loudnessValid') : t('audio.loudnessInvalid'), res.loudness.valid ? 'ok' : 'info');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  const n = (v: string) => Number(v);
</script>

<div class="audio-panel" data-audio-panel>
  <p class="muted small">{t('audio.subtitle')}</p>

  <section class="audio-section" data-audio-template>
    <h4>{t('audio.templateTitle')}</h4>
    {#if cfg}
      <div class="status-grid">
        <div><span>{t('audio.templateId')}</span><strong>{cfg.templateId}</strong></div>
        <div><span>{t('audio.version')}</span><strong class="num">v{cfg.templateVersion}</strong></div>
        <div><span>{t('audio.clipsTitle')}</span><strong class="num">{localizedNumber(cfg.clips.length)}</strong></div>
        <div><span>{t('audio.budgetTitle')}</span><strong class="num">{localizedNumber(stats?.activeEmitters ?? cfg.emitters.length)}/{localizedNumber(stats?.budget.maxVoices ?? 12)}</strong></div>
      </div>
    {:else}
      <p class="muted small">{t('audio.empty')}</p>
    {/if}
    <div class="row-actions">
      <label class="field inline"><span>{t('audio.seed')}</span><input type="number" min="0" max="999999" step="1" data-audio-seed value={seed} onchange={(e) => (seed = n(e.currentTarget.value))} /></label>
      <button class="primary mini" data-audio-create disabled={busy} onclick={applyTemplate}>{cfg ? t('audio.applySeed') : t('audio.create')}</button>
      {#if cfg}<button class="mini" data-audio-update onclick={updateTemplate}>{t('audio.updateTemplate')}</button>{/if}
    </div>
    <p class="muted tiny">{t('audio.templateHint')}</p>
  </section>

  {#if cfg}
    <section class="audio-section" data-audio-mixer data-audio-buses>
      <h4>{t('audio.mixerTitle')}</h4>
      {#each cfg.buses as b}
        <div class="bus-row" data-audio-bus={b.name}>
          <span class="bus-name">{b.name}</span>
          <div class="vu" aria-hidden="true"><i style={`animation-delay:${(b.volumeDb + 80) * 0.02}s`}></i></div>
          <label class="field"><span>{t('audio.volumeDb')}</span><input type="number" min="-80" max="6" step="0.5" data-audio-bus-vol={b.name} value={b.volumeDb} onchange={(e) => updateBus(b.name, { volumeDb: n(e.currentTarget.value) })} /></label>
          <label class="check-row"><input type="checkbox" data-audio-bus-mute={b.name} checked={b.muted} onchange={(e) => updateBus(b.name, { muted: e.currentTarget.checked })} /><span>{t('audio.mute')}</span></label>
          <span class="muted tiny">{b.duckUnder ? `${t('audio.duckUnder')} ${b.duckUnder} ${localizedNumber(b.duckDb)} dB` : '—'}</span>
        </div>
      {/each}
      <p class="muted tiny">{t('audio.monoNote')}</p>
    </section>

    <section class="audio-section" data-audio-loudness-section>
      <h4>{t('audio.loudnessTitle')}</h4>
      <div class="row-actions"><button class="primary mini" data-audio-loudness-check disabled={busy} onclick={checkLoudness}>{t('audio.checkLoudness')}</button></div>
      {#if loudness}
        <div class="sub-box" data-audio-loudness data-audio-valid={loudness.valid}>
          <strong class:ok={loudness.valid} class:warn={!loudness.valid}>{i18n.locale === 'fa' ? loudness.messageFa : loudness.messageEn}</strong>
          <span class="muted tiny num">{t('audio.mixPeak', { peak: localizedNumber(loudness.mixPeakDb, 1), duck: localizedNumber(loudness.mixPeakVoiceDuckDb, 1), clip: String(loudness.clipping), mono: String(loudness.monoCompatible) })}</span>
          <span class="muted tiny num">{t('audio.loudnessTitle')}: {loudness.clips.length} · {localizedNumber(loudness.clips.filter((c) => c.clipping || c.tooLoud).length)} flags</span>
        </div>
      {/if}
      {#if stats}
        <div class="sub-box" data-audio-budget data-audio-within={stats.withinBudget}>
          <span class="muted tiny num">{t('audio.budgetLine', { preset: stats.preset, active: localizedNumber(stats.activeEmitters), max: localizedNumber(stats.budget.maxVoices), spatial: localizedNumber(stats.activeSpatial), maxSpatial: localizedNumber(stats.budget.maxSpatial), layers: localizedNumber(stats.musicLayers), maxLayers: localizedNumber(stats.budget.maxMusicLayers), steal: String(stats.budget.priorityStealing), ok: String(stats.withinBudget) })}</span>
          <span class="muted tiny">{t('audio.perfNote', { voices: localizedNumber(stats.budget.maxVoices), spatial: localizedNumber(stats.budget.maxSpatial) })}</span>
        </div>
      {/if}
    </section>

    <section class="audio-section" data-audio-clips>
      <h4>{t('audio.clipsTitle')} <span class="num">{localizedNumber(cfg.clips.length)}</span></h4>
      {#each cfg.clips.slice(0, 8) as c}
        <div class="card-row" data-audio-clip={c.id}>
          <strong class="tiny">{i18n.locale === 'fa' ? c.nameFa : c.nameEn} · {c.kind} · {c.bus} {c.looped ? '· loop' : ''}</strong>
          <span class="muted tiny mono" data-audio-provenance={c.id}>{t('audio.source')}: {c.sourceUrl} · {t('audio.licence')}: {c.licence} · {t('audio.hash')}: {c.hash.slice(0, 10)}</span>
          <div class="grid-3">
            <label class="field"><span>{t('audio.gainDb')}</span><input type="number" min="-60" max="6" step="0.5" data-audio-clip-gain={c.id} value={c.gainDb} onchange={(e) => updateClip(c.id, { gainDb: n(e.currentTarget.value) })} /></label>
            <span class="muted tiny num">{t('audio.peakDb')}: {localizedNumber(c.peakDb, 1)} · {t('audio.lufs')}: {localizedNumber(c.loudnessLufs ?? 0, 1)}</span>
            <span class="muted tiny num">{c.procedural ? `proc ${c.procedural.waveform} ${localizedNumber(c.procedural.frequencyHz)}Hz` : 'asset'}</span>
          </div>
        </div>
      {/each}
      {#if cfg.clips.length > 8}<p class="muted tiny">+{localizedNumber(cfg.clips.length - 8)} more clips…</p>{/if}
    </section>

    <section class="audio-section" data-audio-emitters>
      <h4>{t('audio.emittersTitle')}</h4>
      {#each cfg.emitters as e}
        <div class="card-row" data-audio-emitter={e.id} data-audio-emitter-clip={e.clipId}>
          <strong class="tiny">{e.clipId} · {e.bus}</strong>
          <div class="grid-3">
            <label class="field"><span>{t('audio.maxDistance')}</span><input type="number" min="1" max="200" step="1" data-audio-max-distance value={e.maxDistance} onchange={(ev) => updateEmitter(e.id, { maxDistance: n(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('audio.attenuation')}</span>
              <select data-audio-attenuation value={e.attenuationModel} onchange={(ev) => updateEmitter(e.id, { attenuationModel: ev.currentTarget.value })}>
                {#each ['inverse', 'linear', 'exponential'] as am}<option value={am}>{t(('audio.attenuation.' + am) as TextKey)}</option>{/each}
              </select>
            </label>
            <label class="field"><span>{t('audio.priority')}</span><input type="number" min="0" max="10" step="1" value={e.priority} onchange={(ev) => updateEmitter(e.id, { priority: n(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('audio.volumeDb')}</span><input type="number" min="-60" max="6" step="0.5" data-audio-emitter-vol value={e.volumeDb} onchange={(ev) => updateEmitter(e.id, { volumeDb: n(ev.currentTarget.value) })} /></label>
            <label class="check-row"><input type="checkbox" data-audio-spatial checked={e.spatial} onchange={(ev) => updateEmitter(e.id, { spatial: ev.currentTarget.checked })} /><span>{t('audio.spatial')}</span></label>
            <label class="check-row"><input type="checkbox" checked={e.autoplay} onchange={(ev) => updateEmitter(e.id, { autoplay: ev.currentTarget.checked })} /><span>{t('audio.autoplay')}</span></label>
          </div>
          {#if e.subtitleFa || e.subtitleEn}
            <div class="grid-2">
              <label class="field"><span>{t('audio.subtitleFa')}</span><input value={e.subtitleFa} onchange={(ev) => updateEmitter(e.id, { subtitleFa: ev.currentTarget.value })} /></label>
              <label class="field"><span>{t('audio.subtitleEn')}</span><input value={e.subtitleEn} onchange={(ev) => updateEmitter(e.id, { subtitleEn: ev.currentTarget.value })} /></label>
            </div>
          {/if}
        </div>
      {/each}
      {#each cfg.music.states as m}
        <div class="card-row" data-audio-music={m.id}>
          <strong class="tiny">{i18n.locale === 'fa' ? m.nameFa : m.nameEn} · {m.id}</strong>
          <div class="grid-3">
            <label class="field"><span>{t('audio.crossfade')}</span><input type="number" min="0" max="10" step="0.1" data-audio-crossfade value={m.crossfadeSecs} onchange={(ev) => updateMusic(m.id, { crossfadeSecs: n(ev.currentTarget.value) })} /></label>
            <span class="muted tiny num">{t('audio.layers')}: {localizedNumber(m.layers.length)} · {m.layers.map((l) => l.clipId).join(', ')}</span>
            <span class="muted tiny num">{t('audio.enterEvents')}: {m.enterEvents.join(', ')}</span>
          </div>
        </div>
      {/each}
    </section>

    <section class="audio-section" data-audio-footsteps>
      <h4>{t('audio.footstepsTitle')}</h4>
      {#each cfg.footsteps as f}
        <div class="card-row" data-audio-footstep={f.surface}>
          <strong class="tiny">{f.surface} → {f.clipId}</strong>
          <div class="grid-2">
            <label class="field"><span>{t('audio.volumeDb')}</span><input type="number" min="-60" max="6" step="0.5" value={f.volumeDb} onchange={(ev) => updateFootstep(f.surface, { volumeDb: n(ev.currentTarget.value) })} /></label>
            <span class="muted tiny">{t('audio.tags')}: {f.tags.join(', ')}</span>
          </div>
        </div>
      {/each}
    </section>

    <section class="audio-section" data-audio-hooks>
      <h4>{t('audio.hooksTitle')}</h4>
      <div class="hooks-grid">
        {#each hooksList as hk}
          {@const h = cfg.hooks.find((x) => x.hook === hk)}
          <div class="card-row" data-audio-hook={hk}>
            <strong class="tiny">{hk}</strong>
            {#if h}
              <span class="muted tiny num">{h.clipId}</span>
              <label class="check-row"><input type="checkbox" data-audio-hook-subtitle checked={h.subtitleImportant} onchange={(ev) => updateHook(hk, { subtitleImportant: ev.currentTarget.checked })} /><span>{t('audio.hookSubtitle')}</span></label>
            {:else}
              <span class="warn tiny">{t('audio.loudnessInvalid')}</span>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <section class="audio-section" data-audio-reverb>
      <h4>{t('audio.reverbTitle')}</h4>
      {#each cfg.reverbZones as z}
        <div class="card-row" data-audio-reverb-zone={z.id}>
          <strong class="tiny">{z.id} · {z.reverbType}</strong>
          <span class="muted tiny num">{t('audio.wet')}: {localizedNumber(z.wet, 2)} · {z.size.join(' × ')}</span>
        </div>
      {/each}
    </section>

    <section class="audio-section" data-audio-access>
      <h4>{t('audio.accessTitle')}</h4>
      <div class="grid-2">
        <label class="field"><span>{t('audio.subtitleSize')}</span><input type="number" min="0.5" max="2.5" step="0.05" data-audio-subtitle-size value={cfg.accessibility.subtitleSize} onchange={(e) => updateAccess({ subtitleSize: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('audio.desktopKbps')}</span><input type="number" min="32" max="320" step="8" data-audio-desktop-kbps value={cfg.exportAudio.desktopBitrateKbps} onchange={(e) => updateExport({ desktopBitrateKbps: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('audio.mobileKbps')}</span><input type="number" min="32" max="320" step="8" value={cfg.exportAudio.mobileBitrateKbps} onchange={(e) => updateExport({ mobileBitrateKbps: n(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('audio.webKbps')}</span><input type="number" min="32" max="320" step="8" value={cfg.exportAudio.webBitrateKbps} onchange={(e) => updateExport({ webBitrateKbps: n(e.currentTarget.value) })} /></label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" data-audio-subtitles checked={cfg.accessibility.subtitlesEnabled} onchange={(e) => updateAccess({ subtitlesEnabled: e.currentTarget.checked })} /><span>{t('audio.subtitlesEnabled')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.accessibility.visualSoundIndicators} onchange={(e) => updateAccess({ visualSoundIndicators: e.currentTarget.checked })} /><span>{t('audio.visualIndicators')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.accessibility.monoCompatCheck} onchange={(e) => updateAccess({ monoCompatCheck: e.currentTarget.checked })} /><span>{t('audio.monoCheck')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.exportAudio.monoForMobile} onchange={(e) => updateExport({ monoForMobile: e.currentTarget.checked })} /><span>{t('audio.monoMobile')}</span></label>
        <label class="check-row"><input type="checkbox" checked={cfg.exportAudio.compressOnExport} onchange={(e) => updateExport({ compressOnExport: e.currentTarget.checked })} /><span>{t('audio.compress')}</span></label>
      </div>
      <p class="muted tiny">{t('audio.processHint')}</p>
    </section>

    <section class="audio-section" data-audio-issues>
      <h4>{t('audio.issues')}</h4>
      {#if issues.length === 0}
        <p class="ok small">{t('audio.noIssues')}</p>
      {:else}
        {#each issues.slice(0, 8) as issue}
          <p class={issue.severity === 'error' ? 'warn small' : 'note small'} data-audio-issue={issue.code}>{i18n.locale === 'fa' ? issue.messageFa : issue.messageEn}</p>
        {/each}
      {/if}
    </section>
  {/if}
</div>

<style>
  .audio-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 24px; }
  .audio-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .audio-section h4 { margin: 0; font-size: 0.9rem; }
  .row-actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .grid-3 { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field.inline { flex-direction: row; align-items: center; gap: 5px; }
  .field input, .field select { width: 100%; }
  .field.inline input { width: 92px; }
  .status-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; font-size: 0.72rem; }
  .status-grid > div { border: 1px solid var(--line); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 1px; }
  .status-grid span { color: var(--muted); font-size: 0.64rem; }
  .card-row { border: 1px solid var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .checks { display: grid; grid-template-columns: 1fr 1fr; gap: 4px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.74rem; }
  .check-row input { width: auto; }
  .sub-box { border: 1px dashed var(--line); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 3px; }
  .bus-row { display: grid; grid-template-columns: 64px 44px 1fr auto; gap: 5px; align-items: end; border: 1px solid var(--line); border-radius: 6px; padding: 5px; }
  .bus-name { font-size: 0.75rem; font-weight: 600; }
  .vu { height: 34px; width: 12px; background: #101722; border-radius: 3px; overflow: hidden; position: relative; }
  .vu i { position: absolute; bottom: 0; left: 0; right: 0; background: linear-gradient(#ffb454, #4cc38a); animation: audio-vu 1.1s infinite ease-in-out alternate; }
  @keyframes audio-vu { 0% { height: 18%; } 55% { height: 78%; } 100% { height: 42%; } }
  @media (prefers-reduced-motion: reduce) { .vu i { animation: none; height: 55%; } }
  .hooks-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 5px; }
  .ok { color: var(--ok, #4cc38a); margin: 0; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .note { color: var(--warn, #ffb454); margin: 0; line-height: 1.5; }
  .mono { font-family: ui-monospace, monospace; font-size: 0.65rem; word-break: break-all; }
</style>
