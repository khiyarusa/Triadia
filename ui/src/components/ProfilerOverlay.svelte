<script lang="ts">
  import { editor } from '../lib/editor.svelte';
  import { api } from '../lib/api';
  import { profiler } from '../lib/profiler.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  let report = $state<any>(null);

  $effect(() => {
    const on = profiler.overlayOn;
    const pid = editor.projectId;
    const h = editor.hash;
    void h;
    if (!on || !pid) return;
    let stopped = false;
    const tick = async () => {
      if (stopped) return;
      const rt = profiler.runtime;
      try {
        const res = await api.profiler(pid, {
          source: 'preview',
          fps: rt.fps,
          frameMs: rt.frameMs,
          drawCalls: rt.drawCalls,
          triangles: rt.triangles,
          entities: rt.entities,
          textureBytes: Math.round(profiler.textureMb * 1048576)
        });
        if (!stopped && res.report) {
          report = res.report;
          const mb = Math.round(((res.report.recount?.textureBytes ?? 0) / 1048576) * 10) / 10;
          profiler.textureMb = mb;
        }
      } catch {
        /* keep last snapshot */
      }
    };
    void tick();
    const timer = setInterval(tick, 1400);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  });
</script>

{#if profiler.overlayOn}
  <div class="profiler-overlay" data-profiler-overlay data-profiler-overall={report?.overall ?? 'green'}>
    <div class="ov-head">
      <span class="dot {report?.overall ?? 'green'}"></span>
      <strong>{t('prof.panel')}</strong>
      <span class="pill">{report?.presetEn ?? ''}</span>
    </div>
    <div class="ov-grid num">
      <span>{t('prof.fps')}</span><strong data-prof-fps>{localizedNumber(Math.round(profiler.runtime.fps))}</strong>
      <span>{t('prof.frameMs')}</span><strong data-prof-frame-ms>{localizedNumber(profiler.runtime.frameMs, 1)}</strong>
      <span>{t('prof.drawCalls')}</span><strong data-prof-drawcalls>{localizedNumber(profiler.runtime.drawCalls)}</strong>
      <span>{t('prof.triangles')}</span><strong data-prof-triangles>{localizedNumber(profiler.runtime.triangles)}</strong>
      <span>{t('prof.textureMb')}</span><strong data-prof-texture>{localizedNumber(profiler.textureMb, 1)}</strong>
      <span>{t('prof.entities')}</span><strong data-prof-entities>{localizedNumber(profiler.runtime.entities)}</strong>
    </div>
  </div>
{/if}

<style>
  .profiler-overlay {
    position: fixed;
    top: 54px;
    left: 56px;
    z-index: 40;
    background: rgba(8, 14, 16, 0.86);
    border: 1px solid rgba(255, 255, 255, 0.18);
    border-radius: 10px;
    padding: 8px 10px;
    font-size: 11px;
    color: #e8f0f2;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.35);
    pointer-events: none;
    min-width: 190px;
  }
  .ov-head { display: flex; align-items: center; gap: 6px; margin-bottom: 4px; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: #4dd4c6; display: inline-block; }
  .dot.amber { background: #ffb703; }
  .dot.red { background: #ff5d5d; }
  .ov-grid { display: grid; grid-template-columns: auto auto; gap: 1px 12px; align-items: center; }
  .ov-grid span { opacity: 0.75; font-size: 10px; }
  .ov-grid strong { text-align: end; font-family: ui-monospace, monospace; }
</style>
