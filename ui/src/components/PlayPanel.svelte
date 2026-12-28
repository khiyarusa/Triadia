<script lang="ts">
  import { onMount } from 'svelte';
  import {
    editor,
    selectedNode,
    select,
    toast,
    activeScene,
    setRightTab
  } from '../lib/editor.svelte';
  import {
    startPlay,
    stopPlay,
    restartPlay,
    refreshPlayStatus
  } from '../lib/play.svelte';
  import { viewportBridge } from '../lib/viewport-bridge';
  import { ApiError, api } from '../lib/api';
  import type { ParityReport, PlayStatus } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const selected = $derived(selectedNode());
  let status = $state<PlayStatus | null>(null);
  let logBoxEl = $state<HTMLDivElement | null>(null);

  let tweakKey = $state('position_x');
  let tweakValue = $state(0);
  let tweakBusy = $state(false);

  let parityBusy = $state(false);
  let parity = $state<{
    report: ParityReport;
    editor: string;
    godot: string;
    diff: string;
  } | null>(null);

  interface TweakOption {
    key: string;
    label: TextKey;
    value: number;
  }

  const tweakOptions = $derived.by((): TweakOption[] => {
    const n = selected;
    if (!n) return [];
    const out: TweakOption[] = [
      { key: 'position_x', label: 'play.tweakPositionX', value: n.transform.position[0] },
      { key: 'position_y', label: 'play.tweakPositionY', value: n.transform.position[1] },
      { key: 'position_z', label: 'play.tweakPositionZ', value: n.transform.position[2] }
    ];
    for (const c of n.components) {
      if (c.type === 'character') {
        out.push({ key: 'walk_speed', label: 'play.tweakWalkSpeed', value: Number(c.speed ?? 4.5) });
        out.push({ key: 'run_speed', label: 'play.tweakRunSpeed', value: Number(c.runSpeed ?? 7) });
        out.push({ key: 'jump_height', label: 'play.tweakJumpHeight', value: Number(c.jumpHeight ?? 1.6) });
        out.push({ key: 'gravity', label: 'play.tweakGravity', value: Number(c.gravity ?? 20) });
      } else if (c.type === 'camera') {
        out.push({ key: 'distance', label: 'play.tweakCameraDistance', value: Number(c.distance ?? 5.5) });
        out.push({ key: 'height', label: 'play.tweakCameraHeight', value: Number(c.height ?? 2.2) });
      } else if (c.type === 'light') {
        out.push({ key: 'light_energy', label: 'play.tweakLightEnergy', value: Number(c.intensity ?? 1) });
      }
    }
    const hasCollectible = (editor.project?.behaviors ?? []).some(
      (b) => b.targetNodeId === n.id && b.cardKind === 'collectible'
    );
    if (hasCollectible) {
      out.push({ key: 'value', label: 'play.tweakCollectibleValue', value: 1 });
    }
    return out;
  });

  let lastTweakNodeId = '';
  function syncTweakValue() {
    const opt = tweakOptions.find((o) => o.key === tweakKey);
    if (opt) tweakValue = Number(Number(opt.value).toFixed(3));
  }
  $effect(() => {
    const n = selected;
    if (!n) {
      lastTweakNodeId = '';
      return;
    }
    if (n.id !== lastTweakNodeId) {
      lastTweakNodeId = n.id;
      const opts = tweakOptions;
      if (opts.length && !opts.some((o) => o.key === tweakKey)) tweakKey = opts[0].key;
      syncTweakValue();
    }
  });

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }

  async function poll() {
    const s = await refreshPlayStatus();
    if (s) {
      status = s;
      let anim = editor.playAnimState;
      for (const line of s.lines) {
        const m = line.raw.match(/TRIADIA_ANIM_STATE:graph=([^:]+):[^>]+->([^:]+):/);
        if (m) anim = `${m[1]}:${m[2]}`;
      }
      editor.playAnimState = anim;
    }
  }

  onMount(() => {
    void poll();
    const timer = setInterval(() => void poll(), 900);
    return () => clearInterval(timer);
  });

  async function focusWindow() {
    if (!editor.projectId) return;
    try {
      const res = await api.playFocus(editor.projectId);
      toast(t('play.focusUnavailable', { note: res.note }), res.focused ? 'ok' : 'info');
    } catch (e) {
      toast(errText(e), 'error');
    }
  }

  async function applyTweak() {
    if (!editor.projectId || !selected || tweakBusy) return;
    tweakBusy = true;
    try {
      const numeric = Number(tweakValue);
      if (!Number.isFinite(numeric)) return;
      await api.playTweak(editor.projectId, {
        entityId: selected.id,
        property: tweakKey,
        value: numeric
      });
      toast(t('play.tweakApplied'), 'ok');
      void poll();
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      tweakBusy = false;
    }
  }

  async function runParity() {
    if (!editor.projectId || parityBusy) return;
    parityBusy = true;
    try {
      const dataUrl = viewportBridge.capture(true);
      if (!dataUrl) throw new Error('viewport capture unavailable');
      const editorB64 = dataUrl.split(',')[1] ?? '';
      const res = await api.playParity(editor.projectId, { editorPngBase64: editorB64 });
      parity = {
        report: res.report,
        editor: editorB64,
        godot: res.godotPngBase64,
        diff: res.report.diffPngBase64
      };
    } catch (e) {
      toast(t('play.parityFailed', { reason: errText(e) }), 'error');
    } finally {
      parityBusy = false;
    }
  }

  function showEntity(entityId: string) {
    const scene = activeScene();
    if (scene?.nodes.some((n) => n.id === entityId)) {
      select(entityId, false);
      toast(t('play.showInEditor'), 'info');
    }
  }

  function showCard(line: PlayStatus['lines'][number]) {
    if (!line.cardId) return;
    editor.highlightedCard = `${line.behaviorId ?? ''}:${line.cardId}`;
    if (line.entityId) showEntity(line.entityId);
    setRightTab('behaviors');
    toast(t('play.showCard'), 'info');
  }

  function lineMessage(line: PlayStatus['lines'][number]): string {
    return i18n.locale === 'fa' ? line.messageFa : line.messageEn;
  }
</script>

<div class="panel-body play-panel">
  <div class="play-status" class:running={editor.playRunning} class:crashed={editor.playCrashed}>
    <div class="status-row">
      <span class="status-dot" aria-hidden="true"></span>
      <strong>
        {editor.playRunning
          ? t('play.running')
          : editor.playCrashed
            ? t('play.crashed')
            : t('play.stopped')}
      </strong>
      {#if editor.playRunning && editor.playPid}
        <span class="muted small num">{t('play.pid')}: {editor.playPid}</span>
      {/if}
    </div>
    {#if editor.playMessageFa}
      <p class="status-msg small muted">
        {i18n.locale === 'fa' ? editor.playMessageFa : editor.playMessageEn}
      </p>
    {/if}
  </div>

  <div class="play-actions">
    <button class="primary mini" data-play-start disabled={editor.playBusy || editor.playRunning} onclick={() => startPlay()}>
      ▶ {t('play.start')}
    </button>
    <button class="mini" data-play-stop disabled={editor.playBusy || !editor.playRunning} onclick={() => stopPlay()}>
      ■ {t('play.stop')}
    </button>
    <button class="mini" data-play-restart disabled={editor.playBusy} onclick={() => restartPlay()}>
      ↻ {t('play.restart')}
    </button>
    <button class="mini" data-play-focus disabled={!editor.playRunning} onclick={focusWindow}>
      ◎ {t('play.focus')}
    </button>
  </div>

  <div class="play-options">
    <label class="field-row">
      <span>{t('play.resolution')}</span>
      <select bind:value={editor.playResolution} disabled={editor.playRunning}>
        <option value="960x540">{t('play.resolution960')}</option>
        <option value="1280x720">{t('play.resolution1280')}</option>
        <option value="1600x900">{t('play.resolution1600')}</option>
        <option value="1920x1080">{t('play.resolution1920')}</option>
      </select>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={editor.playWeakSimulation} disabled={editor.playRunning} />
      <span>{t('play.weakSim')}</span>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={editor.playPerfOverlay} disabled={editor.playRunning} data-play-perf-overlay />
      <span>{t('play.perfOverlay')}</span>
    </label>
    <label class="check-row">
      <input type="checkbox" bind:checked={editor.playRecordReplay} disabled={editor.playRunning} data-play-record-replay />
      <span>{t('play.recordReplay')}</span>
    </label>
    <p class="muted tiny">{t('play.weakSimOn')} {t('play.stopNote')}</p>
    {#if status?.replayPath && (status.replayLines ?? 0) > 0}
      <p class="muted tiny num" dir="ltr" data-play-replay>
        {t('play.replaySaved', { lines: status.replayLines ?? 0 })} {status.replayPath}
      </p>
    {/if}
  </div>

  <section class="play-section">
    <h4>{t('play.logs')}</h4>
    <p class="muted tiny">{t('play.logsMapped')}</p>
    <div class="log-console" bind:this={logBoxEl} data-play-logs>
      {#if !status || status.lines.length === 0}
        <p class="muted small">{t('play.noLogs')}</p>
      {:else}
        {#each status.lines as line, i (i)}
          <div class="log-line" class:error={line.severity === 'error'} class:warning={line.severity === 'warning'}>
            <span class="log-sev">{line.severity}</span>
            <span class="log-raw num" dir="ltr">{line.raw}</span>
            {#if line.entityId && (line.severity === 'error' || line.severity === 'warning')}
              <div class="log-map">
                <span>{lineMessage(line)}</span>
                <button class="mini" onclick={() => showEntity(line.entityId!)}>
                  {t('play.showInEditor')}
                </button>
                {#if line.cardId}
                  <button class="mini" data-play-show-card={line.cardId} onclick={() => showCard(line)}>
                    {t('play.showCard')}
                  </button>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  </section>

  <section class="play-section">
    <h4>{t('play.liveTweak')}</h4>
    <p class="muted tiny">{t('play.liveTweakHint')}</p>
    {#if !selected}
      <p class="muted small">{t('play.noSelection')}</p>
    {:else}
      <p class="small">
        <span class="pill">{selected.name}</span>
      </p>
      <label class="field-row">
        <span>{t('play.property')}</span>
        <select bind:value={tweakKey} onchange={syncTweakValue} data-tweak-property>
          {#each tweakOptions as opt}
            <option value={opt.key}>{t(opt.label)}</option>
          {/each}
        </select>
      </label>
      <label class="field-row">
        <span>{t('play.value')}</span>
        <input type="number" step="0.05" bind:value={tweakValue} data-tweak-value />
      </label>
      <button
        class="mini primary"
        data-apply-tweak
        disabled={!editor.playRunning || tweakBusy}
        onclick={applyTweak}
      >
        {t('play.applyTweak')}
      </button>
    {/if}
  </section>

  <section class="play-section">
    <h4>{t('play.parity')}</h4>
    <p class="muted tiny">{t('play.parityHint')} {t('play.parityLocaleNote')}</p>
    <button class="mini primary" data-run-parity disabled={parityBusy} onclick={runParity}>
      {parityBusy ? t('play.parityReading') : t('play.runParity')}
    </button>
    {#if parity}
      <div class="parity-summary" class:needs-review={parity.report.verdict !== 'within_documented_parity'}>
        <strong>
          {t('play.parityVerdict')}:
          {parity.report.verdict === 'within_documented_parity'
            ? t('play.parityWithin')
            : t('play.parityReview')}
        </strong>
        <div class="parity-metrics num">
          <span>{t('play.parityMean')}: {localizedNumber(parity.report.meanDifference * 100, 1)}%</span>
          <span>{t('play.parityOver')}: {localizedNumber(parity.report.percentOverThreshold, 1)}%</span>
        </div>
        <p class="small" data-parity-summary>
          {i18n.locale === 'fa' ? parity.report.summaryFa : parity.report.summaryEn}
        </p>
        <div class="parity-grid">
          <figure>
            <img data-parity-editor src={`data:image/png;base64,${parity.editor}`} alt={t('play.parityEditor')} />
            <figcaption>{t('play.parityEditor')}</figcaption>
          </figure>
          <figure>
            <img data-parity-godot src={`data:image/png;base64,${parity.godot}`} alt={t('play.parityGodot')} />
            <figcaption>{t('play.parityGodot')}</figcaption>
          </figure>
          <figure>
            <img data-parity-diff src={`data:image/png;base64,${parity.diff}`} alt={t('play.parityDiff')} />
            <figcaption>{t('play.parityDiff')}</figcaption>
          </figure>
        </div>
      </div>
    {/if}
  </section>

  <p class="muted tiny">{t('play.codegenNote')} {t('play.agentNote')}</p>
</div>

<style>
  .play-panel {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .play-status {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 7px 9px;
    background: var(--bg-elev);
  }

  .play-status.running {
    border-color: color-mix(in srgb, var(--ok) 55%, var(--line));
  }

  .play-status.crashed {
    border-color: var(--danger);
  }

  .status-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }

  .play-status.running .status-dot {
    background: var(--ok);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 25%, transparent);
  }

  .play-status.crashed .status-dot {
    background: var(--danger);
  }

  .status-msg {
    margin: 4px 0 0;
  }

  .play-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .play-options .field-row,
  .play-section .field-row {
    margin: 5px 0;
  }

  .play-options select,
  .play-section select,
  .play-section input[type='number'] {
    min-width: 0;
    max-width: 130px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--bg-soft);
    padding: 3px 6px;
    font-size: 11px;
  }

  .play-section {
    border-top: 1px solid var(--line);
    padding-top: 7px;
  }

  .play-section h4 {
    margin: 0 0 2px;
    font-size: 12px;
  }

  .log-console {
    max-height: 210px;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: 7px;
    background: var(--bg-soft);
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-top: 4px;
  }

  .log-line {
    font-size: 10px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    border-inline-start: 2px solid transparent;
    padding-inline-start: 5px;
  }

  .log-line.error {
    border-color: var(--danger);
  }

  .log-line.warning {
    border-color: var(--accent);
  }

  .log-sev {
    text-transform: uppercase;
    font-size: 8.5px;
    color: var(--muted);
  }

  .log-raw {
    word-break: break-all;
    color: var(--muted);
  }

  .log-map {
    display: flex;
    flex-direction: column;
    gap: 3px;
    color: var(--text);
  }

  .log-map button {
    align-self: flex-start;
  }

  .parity-summary {
    margin-top: 7px;
    border: 1px solid color-mix(in srgb, var(--ok) 40%, var(--line));
    border-radius: 8px;
    padding: 7px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .parity-summary.needs-review {
    border-color: var(--danger);
  }

  .parity-metrics {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 10.5px;
    color: var(--muted);
  }

  .parity-grid {
    display: grid;
    grid-template-columns: 1fr;
    gap: 6px;
  }

  .parity-grid figure {
    margin: 0;
  }

  .parity-grid img {
    width: 100%;
    border: 1px solid var(--line);
    border-radius: 6px;
    display: block;
  }

  .parity-grid figcaption {
    font-size: 9.5px;
    color: var(--muted);
    margin-top: 2px;
  }

  .tiny {
    font-size: 9.5px;
    margin: 2px 0;
  }
</style>
