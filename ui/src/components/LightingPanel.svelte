<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, selectedNode, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { Component, Node } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  const project = $derived(editor.project);
  const env = $derived(scene?.environment);
  const node = $derived(selectedNode());
  const lightComp = $derived(node?.components.find((c) => c.type === 'light') as (Component & Record<string, unknown>) | undefined);
  const lightExt = $derived(node?.components.find((c) => c.type === 'lightExt') as (Component & Record<string, unknown>) | undefined);
  const textures = $derived((project?.assets ?? []).filter((a) => a.kind === 'texture'));
  const preset = $derived(project?.settings.preset ?? 'balanced');
  const shadowBudget = $derived(preset === 'weak' ? 0 : preset === 'ultra' ? 4 : 2);
  const shadowLights = $derived(
    (scene?.nodes ?? []).filter((n) => n.components.some((c) => c.type === 'light' && c.shadows && String(c.lightType) !== 'ambient')).length
  );
  const warnings = $derived(
    editor.issues.filter((i) => ['OVER_BUDGET_SHADOW_LIGHTS', 'LIGHTING_RANGE', 'LIGHT_PROBE_INVALID', 'LIGHT_EXT_RANGE', 'DAY_NIGHT_HOOK_EVENT'].includes(i.code))
  );
  const probes = $derived(
    Array.isArray(env?.probes) ? (env?.probes as { id: string; kind: string; range: number }[]) : []
  );
  const labels: Record<string, TextKey> = {
    clear_day: 'lighting.mood.clear_day',
    sunset: 'lighting.mood.sunset',
    night: 'lighting.mood.night',
    horror: 'lighting.mood.horror',
    underwater: 'lighting.mood.underwater'
  };
  let moods = $state<{ name: string; environment: Record<string, unknown> }[]>([]);
  let probeKind = $state('omni');

  async function loadMoods() {
    try {
      const res = await fetch('/api/lighting/moods');
      const data = await res.json();
      moods = data.moods ?? [];
    } catch {
      moods = [];
    }
  }

  onMount(() => {
    void loadMoods();
  });

  const num = (v: unknown, f: number) => (Number.isFinite(Number(v)) ? Number(v) : f);
  const arr3 = (v: unknown, f: number[]): number[] =>
    Array.isArray(v) && v.length >= 3 ? v.slice(0, 3).map(Number) : f;
  function hex(v: unknown, fallback: string): string {
    const a = arr3(v, [0, 0, 0]);
    if (!Array.isArray(v)) return fallback;
    const b = (x: number) => Math.max(0, Math.min(255, Math.round(x * 255))).toString(16).padStart(2, '0');
    return `#${b(a[0])}${b(a[1])}${b(a[2])}`;
  }
  function swatch(environment: Record<string, unknown>): string {
    const top = hex(environment.skyTopColor, '#4a7bd9');
    const bottom = hex(environment.skyBottomColor, '#d9ebff');
    return `background: linear-gradient(180deg, ${top}, ${bottom});`;
  }

  async function applyMood(name: string) {
    if (!scene) return;
    const ok = await runCommands([{ type: 'applyMoodPreset', sceneId: scene.id, preset: name }]);
    if (ok) toast(t('lighting.moodApplied'), 'ok');
  }

  async function patchEnv(patch: Record<string, unknown>) {
    if (!scene || !env) return;
    const next = { ...env, ...patch };
    await runCommands([{ type: 'setEnvironment', sceneId: scene.id, environment: next }]);
  }

  async function setTime(hour: number) {
    if (!scene) return;
    await runCommands([{ type: 'setTimeOfDay', sceneId: scene.id, hour }]);
  }

  async function toggleCycle(enabled: boolean) {
    if (!scene) return;
    const d = env?.dayNight as Record<string, unknown> | undefined;
    const next = {
      enabled,
      durationSecs: num(d?.durationSecs, 120),
      startHour: num(d?.startHour, 12),
      dawnHour: num(d?.dawnHour, 6),
      duskHour: num(d?.duskHour, 18),
      loops: d?.loops !== false
    };
    await runCommands([{ type: 'setDayNight', sceneId: scene.id, dayNight: next }]);
  }

  async function patchCycle(key: string, value: unknown) {
    if (!scene) return;
    const d = (env?.dayNight as Record<string, unknown> | undefined) ?? {
      enabled: true,
      durationSecs: 120,
      startHour: 12,
      dawnHour: 6,
      duskHour: 18,
      loops: true
    };
    const next = { ...d, [key]: value };
    await runCommands([{ type: 'setDayNight', sceneId: scene.id, dayNight: next }]);
  }

  async function addProbe() {
    if (!scene) return;
    const pos = node ? node.transform.position : [0, 0, 0];
    const probe = {
      id: `probe-${Date.now().toString(36)}`,
      kind: probeKind,
      position: pos,
      range: 8
    };
    const ok = await runCommands([{ type: 'addLightProbe', sceneId: scene.id, probe }]);
    if (ok) toast(t('lighting.probeAdded'), 'ok');
  }

  async function removeProbe(probeId: string) {
    if (!scene) return;
    await runCommands([{ type: 'removeLightProbe', sceneId: scene.id, probeId }]);
  }

  async function interiorKit() {
    if (!scene || !env) return;
    const center = node ? node.transform.position : [0, 0, 0];
    const lightNode: Node = {
      id: `interior-omni-${Date.now().toString(36)}`,
      parentId: null,
      name: 'Interior omni light',
      transform: {
        position: [center[0], center[1] + 2.5, center[2]],
        rotationEulerDeg: [0, 0, 0],
        scale: [1, 1, 1]
      },
      kind: 'light',
      components: [
        {
          type: 'light',
          lightType: 'omni',
          color: [1, 0.78, 0.55],
          intensity: 1.4,
          range: 12,
          shadows: false,
          direction: [0, 0, 0]
        }
      ],
      visible: true,
      locked: false,
      tags: ['interior-kit']
    };
    const probe = {
      id: `probe-interior-${Date.now().toString(36)}`,
      kind: 'omni',
      position: [center[0], center[1] + 1.8, center[2]],
      range: 10
    };
    const nextEnv = { ...env, probes: [...probes, probe], glowEnabled: true, glowStrength: num(env.glowStrength, 0.6) };
    const ok = await runCommands([
      { type: 'createNode', sceneId: scene.id, node: lightNode },
      { type: 'addLightProbe', sceneId: scene.id, probe },
      { type: 'setEnvironment', sceneId: scene.id, environment: nextEnv }
    ]);
    if (ok) toast(t('lighting.kitAdded'), 'ok');
  }

  async function setLightExt(key: string, value: unknown) {
    if (!node) return;
    const cmds: unknown[] = [];
    if (!lightExt) {
      cmds.push({
        type: 'addComponent',
        nodeId: node.id,
        component: {
          type: 'lightExt',
          cookieAssetId: null,
          lightLayer: 1,
          shadowQuality: 'auto',
          bakeMode: ''
        }
      });
    }
    cmds.push({ type: 'setComponentField', nodeId: node.id, componentType: 'lightExt', field: key, value });
    await runCommands(cmds);
  }

  async function addHook(event: 'dawn' | 'dusk') {
    if (!scene) return;
    const target = scene.nodes.find((n) => n.kind === 'character') ?? scene.nodes[0];
    if (!target) return;
    const id = `hook-${event}-${Date.now().toString(36)}`;
    const ok = await runCommands([
      {
        type: 'addBehaviorCard',
        behavior: {
          id,
          targetNodeId: target.id,
          cardKind: 'day_night_hook',
          params: { event },
          sentenceFa: event === 'dawn' ? 'وقتی صبح شد، یه اتفاق بیفته' : 'وقتی شب شد، یه اتفاق بیفته',
          sentenceEn: event === 'dawn' ? 'When dawn breaks, trigger an event' : 'When night falls, trigger an event'
        }
      }
    ]);
    if (ok) toast(t('lighting.hookAdded', { event }), 'ok');
  }
</script>

<div class="panel-body lighting-panel" data-lighting-panel>
  {#if !scene || !env}
    <p class="muted">{t('editor.noSelection')}</p>
  {:else}
    <section class="light-section" data-lighting-moods>
      <h4>{t('lighting.moods')}</h4>
      <div class="mood-grid">
        {#each moods as mood}
          <button class="mood" data-lighting-mood={mood.name} onclick={() => applyMood(mood.name)}>
            <span class="mood-swatch" style={swatch(mood.environment)}></span>
            <span>{t(labels[mood.name] ?? 'lighting.moods')}</span>
          </button>
        {/each}
      </div>
    </section>

    <section class="light-section" data-lighting-time>
      <h4>{t('lighting.timeTitle')}</h4>
      <label class="field">
        <span>{t('lighting.timeOfDay')}: {localizedNumber(num(env.timeOfDay, 12), 1)}</span>
        <input
          type="range"
          min="0"
          max="24"
          step="0.5"
          value={num(env.timeOfDay, 12)}
          onchange={(e) => setTime(Number(e.currentTarget.value))}
        />
      </label>
      <div class="row-2">
        <label class="field">
          <span>{t('lighting.exposure')}</span>
          <input type="number" min="0.1" max="8" step="0.05" value={num(env.exposure, 1)} onchange={(e) => patchEnv({ exposure: Number(e.currentTarget.value) })} />
        </label>
        <label class="field">
          <span>{t('lighting.tonemap')}</span>
          <select value={String(env.tonemap ?? 'filmic')} onchange={(e) => patchEnv({ tonemap: e.currentTarget.value })}>
            <option value="linear">Linear</option>
            <option value="reinhard">Reinhard</option>
            <option value="filmic">Filmic</option>
            <option value="aces">ACES</option>
          </select>
        </label>
        <label class="field">
          <span>{t('lighting.glowStrength')}</span>
          <input type="number" min="0" max="4" step="0.1" value={num(env.glowStrength, 0.6)} onchange={(e) => patchEnv({ glowStrength: Number(e.currentTarget.value), glowEnabled: true })} />
        </label>
        <label class="field">
          <span>{t('lighting.ambientEnergy')}</span>
          <input type="number" min="0" max="4" step="0.05" value={num(env.ambientEnergy, 0.45)} onchange={(e) => patchEnv({ ambientEnergy: Number(e.currentTarget.value) })} />
        </label>
      </div>
      <div class="checks">
        <label class="check-row"><input type="checkbox" checked={Boolean(env.glowEnabled)} onchange={(e) => patchEnv({ glowEnabled: e.currentTarget.checked })} /><span>{t('lighting.glow')}</span></label>
        <label class="check-row"><input type="checkbox" checked={Boolean(env.clouds)} onchange={(e) => patchEnv({ clouds: e.currentTarget.checked })} /><span>{t('lighting.clouds')}</span></label>
        <label class="check-row"><input type="checkbox" checked={Boolean(env.stars)} onchange={(e) => patchEnv({ stars: e.currentTarget.checked })} /><span>{t('lighting.stars')}</span></label>
        <label class="check-row"><input type="checkbox" checked={Boolean(env.fogEnabled)} onchange={(e) => patchEnv({ fogEnabled: e.currentTarget.checked })} /><span>{t('lighting.fog')}</span></label>
        <label class="check-row"><input type="checkbox" checked={Boolean(env.fogVolumetric)} onchange={(e) => patchEnv({ fogVolumetric: e.currentTarget.checked })} /><span>{t('lighting.fogVolumetric')}</span></label>
      </div>
      <div class="row-2">
        <label class="field"><span>{t('lighting.fogDensity')}</span><input type="number" min="0" max="0.2" step="0.002" value={num(env.fogDensity, 0.008)} onchange={(e) => patchEnv({ fogDensity: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('lighting.fogHeight')}</span><input type="number" min="-50" max="100" step="0.5" value={num(env.fogHeight, 0)} onchange={(e) => patchEnv({ fogHeight: Number(e.currentTarget.value) })} /></label>
      </div>
    </section>

    <section class="light-section" data-lighting-cycle>
      <h4>{t('lighting.cycleTitle')}</h4>
      <label class="check-row">
        <input type="checkbox" checked={Boolean((env.dayNight as Record<string, unknown> | undefined)?.enabled)} onchange={(e) => toggleCycle(e.currentTarget.checked)} />
        <span>{t('lighting.cycleEnabled')}</span>
      </label>
      {#if env.dayNight}
        {@const d = env.dayNight as Record<string, unknown>}
        <div class="row-2">
          <label class="field"><span>{t('lighting.duration')}</span><input type="number" min="1" max="86400" step="1" value={num(d.durationSecs, 120)} onchange={(e) => patchCycle('durationSecs', Number(e.currentTarget.value))} /></label>
          <label class="field"><span>{t('lighting.startHour')}</span><input type="number" min="0" max="24" step="0.5" value={num(d.startHour, 12)} onchange={(e) => patchCycle('startHour', Number(e.currentTarget.value))} /></label>
          <label class="field"><span>{t('lighting.dawnHour')}</span><input type="number" min="0" max="24" step="0.5" value={num(d.dawnHour, 6)} onchange={(e) => patchCycle('dawnHour', Number(e.currentTarget.value))} /></label>
          <label class="field"><span>{t('lighting.duskHour')}</span><input type="number" min="0" max="24" step="0.5" value={num(d.duskHour, 18)} onchange={(e) => patchCycle('duskHour', Number(e.currentTarget.value))} /></label>
        </div>
        <label class="check-row"><input type="checkbox" checked={d.loops !== false} onchange={(e) => patchCycle('loops', e.currentTarget.checked)} /><span>{t('lighting.loops')}</span></label>
      {/if}
      <div class="row-actions">
        <button class="ghost mini" data-lighting-hook-dawn onclick={() => addHook('dawn')}>{t('lighting.addDawnHook')}</button>
        <button class="ghost mini" data-lighting-hook-dusk onclick={() => addHook('dusk')}>{t('lighting.addDuskHook')}</button>
      </div>
    </section>

    <section class="light-section" data-lighting-budget>
      <h4>{t('lighting.shadowBudget')}</h4>
      <p class="small num">
        {t('lighting.shadowLights')}: {localizedNumber(shadowLights)} / {localizedNumber(shadowBudget)} · {t(('editor.preset.' + preset) as TextKey)}
      </p>
      <p class="muted small">{t('lighting.shadowHint')}</p>
      {#if warnings.length}
        {#each warnings.slice(0, 5) as w}
          <p class="warning-line small">{i18n.locale === 'fa' ? w.messageFa : w.messageEn}</p>
        {/each}
      {/if}
    </section>

    <section class="light-section" data-lighting-probes>
      <h4>{t('lighting.probesTitle')}</h4>
      <div class="row-2">
        <label class="field">
          <span>{t('lighting.lightmapMode')}</span>
          <select value={String(env.lightmapMode ?? '')} onchange={(e) => patchEnv({ lightmapMode: e.currentTarget.value })}>
            <option value="">{t('lighting.lightmapNone')}</option>
            <option value="voxelgi">VoxelGI</option>
            <option value="lightmapgi">LightmapGI</option>
          </select>
        </label>
        <label class="field">
          <span>{t('lighting.probeKind')}</span>
          <select bind:value={probeKind}><option value="omni">Omni</option><option value="reflection">Reflection</option></select>
        </label>
      </div>
      <div class="row-actions">
        <button class="ghost mini" data-lighting-add-probe onclick={addProbe}>{t('lighting.addProbe')}</button>
        <button class="primary mini" data-lighting-interior-kit onclick={interiorKit}>{t('lighting.interiorKit')}</button>
      </div>
      {#each probes as probe}
        <div class="probe-row">
          <span class="num small">{probe.id} · {probe.kind} · {localizedNumber(probe.range)} m</span>
          <button class="mini danger" onclick={() => removeProbe(probe.id)} aria-label={t('common.delete')}>×</button>
        </div>
      {/each}
      <p class="muted small">{t('lighting.bakeHint')}</p>
    </section>

    {#if node && lightComp}
      <section class="light-section" data-lighting-light>
        <h4>{t('lighting.selectedLight')} · {node.name}</h4>
        <div class="row-2">
          <label class="field">
            <span>{t('lighting.cookie')}</span>
            <select value={String(lightExt?.cookieAssetId ?? '')} onchange={(e) => setLightExt('cookieAssetId', e.currentTarget.value || null)}>
              <option value="">{t('materials.noTexture')}</option>
              {#each textures as asset}<option value={asset.id}>{asset.originalName || asset.id}</option>{/each}
            </select>
          </label>
          <label class="field">
            <span>{t('lighting.layer')}</span>
            <input type="number" min="1" max="5" step="1" value={num(lightExt?.lightLayer, 1)} onchange={(e) => setLightExt('lightLayer', Number(e.currentTarget.value))} />
          </label>
          <label class="field">
            <span>{t('lighting.shadowQuality')}</span>
            <select value={String(lightExt?.shadowQuality ?? 'auto')} onchange={(e) => setLightExt('shadowQuality', e.currentTarget.value)}>
              <option value="auto">{t('lighting.auto')}</option>
              <option value="pcf">PCF</option>
              <option value="soft">Soft</option>
              <option value="blob">Blob</option>
            </select>
          </label>
          <label class="field">
            <span>{t('lighting.bakeMode')}</span>
            <select value={String(lightExt?.bakeMode ?? '')} onchange={(e) => setLightExt('bakeMode', e.currentTarget.value)}>
              <option value="">{t('lighting.auto')}</option>
              <option value="dynamic">Dynamic</option>
              <option value="baked">Baked</option>
            </select>
          </label>
        </div>
        <p class="muted small">{t('lighting.cookieStub')}</p>
      </section>
    {/if}
  {/if}
</div>

<style>
  .lighting-panel { display: flex; flex-direction: column; gap: 10px; }
  .light-section { border: 1px solid var(--line); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; }
  .light-section h4 { margin: 0; font-size: 0.9rem; }
  .mood-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .mood { display: flex; flex-direction: column; align-items: center; gap: 3px; padding: 4px; font-size: 0.7rem; border: 1px solid var(--line); border-radius: 6px; background: transparent; cursor: pointer; }
  .mood-swatch { width: 34px; height: 24px; border-radius: 5px; display: block; border: 1px solid var(--line); }
  .checks { display: flex; flex-wrap: wrap; gap: 8px; }
  .check-row { display: flex; align-items: center; gap: 4px; font-size: 0.78rem; }
  .check-row input { width: auto; }
  .probe-row { display: flex; align-items: center; gap: 6px; font-size: 0.78rem; }
  .warning-line { color: var(--warn, #ffb454); margin: 0; }
</style>
