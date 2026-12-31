<script lang="ts">
  import { onMount } from 'svelte';
  import {
    editor,
    activeScene,
    closeProject,
    undo,
    redo,
    deleteSelected,
    duplicateSelected,
    toggleTheme,
    setLocale,
    toggleLeft,
    toggleRight,
    setRightTab,
    resetLayout,
    toggleWeakUi,
    setPreset,
    confirmPending,
    cancelPending,
    setProjectName
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { activeScene as getScene } from '../lib/editor.svelte';
  import HierarchyPanel from './HierarchyPanel.svelte';
  import InspectorPanel from './InspectorPanel.svelte';
  import AssetsPanel from './AssetsPanel.svelte';
  import BehaviorsPanel from './BehaviorsPanel.svelte';
  import SceneCanvas from './SceneCanvas.svelte';
  import PlayPanel from './PlayPanel.svelte';
  import ExportPanel from './ExportPanel.svelte';
  import TerrainPanel from './TerrainPanel.svelte';
  import LevelPanel from './LevelPanel.svelte';
  import MaterialPanel from './MaterialPanel.svelte';
  import LightingPanel from './LightingPanel.svelte';
  import GraphicsPanel from './GraphicsPanel.svelte';
  import SentencePanel from './SentencePanel.svelte';
  import StatePanel from './StatePanel.svelte';
  import AiPanel from './AiPanel.svelte';
  import AnimationPanel from './AnimationPanel.svelte';
  import CharactersPanel from './CharactersPanel.svelte';
  import CombatPanel from './CombatPanel.svelte';
  import FpsPanel from './FpsPanel.svelte';
  import RacingPanel from './RacingPanel.svelte';
  import AdventurePanel from './AdventurePanel.svelte';
  import PlatformerPanel from './PlatformerPanel.svelte';
  import VfxPanel from './VfxPanel.svelte';
  import AudioPanel from './AudioPanel.svelte';
  import CutscenePanel from './CutscenePanel.svelte';
  import CoopPanel from './CoopPanel.svelte';
  import ProcgenPanel from './ProcgenPanel.svelte';
  import LocalisationPanel from './LocalisationPanel.svelte';
  import TouchPanel from './TouchPanel.svelte';
  import ProfilerPanel from './ProfilerPanel.svelte';
  import ProfilerOverlay from './ProfilerOverlay.svelte';
  import ProjectPanel from './ProjectPanel.svelte';
  import PluginPanel from './PluginPanel.svelte';
  import GraphPanel from './GraphPanel.svelte';
  import CodePanel from './CodePanel.svelte';
  import MaterialGraphPanel from './MaterialGraphPanel.svelte';
  import EnvironmentPanel from './EnvironmentPanel.svelte';
  import PhysicsFunPanel from './PhysicsFunPanel.svelte';
  import ProfilePanel from './ProfilePanel.svelte';
  import AccessibilityPanel from './AccessibilityPanel.svelte';
  import BotPanel from './BotPanel.svelte';
  import SecurityPanel from './SecurityPanel.svelte';
  import CreditsPanel from './CreditsPanel.svelte';
  import UpdatePanel from './UpdatePanel.svelte';
  import MatrixPanel from './MatrixPanel.svelte';
  import AgentPanel from './AgentPanel.svelte';
  import { togglePlay } from '../lib/play.svelte';
  import { viewportBridge } from '../lib/viewport-bridge';

  let { productName }: { productName: string } = $props();
  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const scene = $derived(getScene());

  const budgets: Record<string, { maxLights: number; maxTexture: number; maxTriangles: number; maxDrawCalls: number; maxParticles: number }> = {
    weak: { maxLights: 4, maxTexture: 512, maxTriangles: 250000, maxDrawCalls: 120, maxParticles: 500 },
    balanced: { maxLights: 8, maxTexture: 1024, maxTriangles: 750000, maxDrawCalls: 300, maxParticles: 2000 },
    ultra: { maxLights: 16, maxTexture: 2048, maxTriangles: 2500000, maxDrawCalls: 800, maxParticles: 8000 }
  };

  function estimateTriangles(shape: Record<string, unknown> | undefined): number {
    const kind = String(shape?.kind ?? 'box');
    switch (kind) {
      case 'sphere':
        return 960;
      case 'cylinder':
        return 128;
      case 'capsule':
        return 320;
      case 'cone':
        return 96;
      default:
        return 12;
    }
  }

  const stats = $derived.by(() => {
    let triangles = 0;
    let lights = 0;
    let particles = 0;
    let meshes = 0;
    for (const n of scene?.nodes ?? []) {
      for (const c of n.components) {
        if (c.type === 'mesh') {
          triangles += estimateTriangles(c.shape as Record<string, unknown>);
          meshes++;
        }
        if (c.type === 'light' && String(c.lightType ?? '') !== 'ambient') lights++;
        if (c.type === 'particle' && Boolean(c.emitting)) particles += Number(c.amount ?? 0);
      }
    }
    const drawCalls = Math.min(meshes * 2, 9999);
    const preset = project?.settings.preset ?? 'balanced';
    const adv = (project?.settings.advanced ?? {}) as Record<string, unknown>;
    const base = budgets[preset] ?? budgets.balanced;
    const b = {
      ...base,
      maxLights: Number.isFinite(Number(adv.maxLights)) ? Number(adv.maxLights) : base.maxLights,
      maxTexture: Number.isFinite(Number(adv.textureMax)) ? Number(adv.textureMax) : base.maxTexture,
      maxParticles: Math.round(base.maxParticles * (Number.isFinite(Number(adv.particleMultiplier)) ? Number(adv.particleMultiplier) : 1))
    };
    const over: string[] = [];
    if (triangles > b.maxTriangles) over.push(`${t('editor.triangles')}: ${localizedNumber(triangles)} / ${localizedNumber(b.maxTriangles)}`);
    if (lights > b.maxLights) over.push(`${t('editor.lights')}: ${localizedNumber(lights)} / ${localizedNumber(b.maxLights)}`);
    if (drawCalls > b.maxDrawCalls) over.push(`${t('editor.drawCalls')}: ${localizedNumber(drawCalls)} / ${localizedNumber(b.maxDrawCalls)}`);
    if (particles > b.maxParticles) over.push(`${t('editor.particles')}: ${localizedNumber(particles)} / ${localizedNumber(b.maxParticles)}`);
    return { triangles, lights, particles, meshes, drawCalls, preset, budget: b, over };
  });

  let planetNameFa = $state('');
  let planetNameEn = $state('');
  let renameOpen = $state(false);

  function openRename() {
    planetNameFa = project?.nameFa ?? '';
    planetNameEn = project?.nameEn ?? '';
    renameOpen = true;
  }

  async function saveRename() {
    if (!planetNameFa.trim() || !planetNameEn.trim()) return;
    renameOpen = false;
    await setProjectName(planetNameFa.trim(), planetNameEn.trim());
  }

  function isTypingTarget(e: KeyboardEvent): boolean {
    const el = e.target as HTMLElement | null;
    if (!el) return false;
    const tag = el.tagName;
    return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
  }

  function onKeydown(e: KeyboardEvent) {
    if (isTypingTarget(e)) {
      if (e.key === 'Escape') (e.target as HTMLElement).blur();
      return;
    }
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === 'z') {
      e.preventDefault();
      if (e.shiftKey) redo();
      else undo();
      return;
    }
    if (mod && e.key.toLowerCase() === 'y') {
      e.preventDefault();
      redo();
      return;
    }
    if (mod && e.key.toLowerCase() === 'd') {
      e.preventDefault();
      duplicateSelected();
      return;
    }
    if (!mod && !e.altKey) {
      const key = e.key.toLowerCase();
      if (key === 'f') {
        e.preventDefault();
        viewportBridge.focusSelected();
        return;
      }
      if (e.key === 'Home') {
        e.preventDefault();
        viewportBridge.frameAll();
        return;
      }
      if (key === 'q') {
        editor.viewportTool = 'select';
        return;
      }
      if (key === 'w') {
        editor.viewportTool = 'move';
        return;
      }
      if (key === 'e') {
        editor.viewportTool = 'rotate';
        return;
      }
      if (key === 'r') {
        editor.viewportTool = 'scale';
        return;
      }
      if (key === 'x' || key === 'y' || key === 'z') {
        editor.axisLock = editor.axisLock === key ? 'all' : key;
        return;
      }
    }
    if (e.key === 'Delete' || e.key === 'Backspace') {
      e.preventDefault();
      deleteSelected();
      return;
    }
    if (e.key === '?') {
      e.preventDefault();
      editor.shortcutsOpen = true;
      return;
    }
    if (e.key === 'Escape') {
      if (viewportBridge.cancelDrag()) return;
      if (editor.confirmState) cancelPending();
      else if (editor.shortcutsOpen) editor.shortcutsOpen = false;
      else if (editor.creatorOpen) editor.creatorOpen = false;
      else if (editor.auditOpen) editor.auditOpen = false;
      else if (renameOpen) renameOpen = false;
      else if (editor.selectedIds.length) editor.selectedIds = [];
    }
    if (e.key === 'F1') {
      e.preventDefault();
      editor.shortcutsOpen = true;
    }
  }

  onMount(() => {
    window.addEventListener('keydown', onKeydown);
    return () => window.removeEventListener('keydown', onKeydown);
  });

  const panelTitles: Record<string, TextKey> = {
    inspector: 'editor.inspector',
    assets: 'editor.assets',
    behaviors: 'editor.behaviors',
    terrain: 'terrain.panel',
    level: 'level.panel',
    materials: 'materials.panel',
    lighting: 'lighting.panel',
    graphics: 'graphics.panel',
    play: 'play.panel',
    export: 'export.panel',
    sentences: 'sentences.panel',
    state: 'state.panel',
    ai: 'ai.panel',
    combat: 'combat.panel',
    anim: 'anim.panel',
    characters: 'characters.panel',
    fps: 'fps.panel',
    racing: 'racing.panel',
    adventure: 'adventure.panel',
    platformer: 'platformer.panel',
    vfx: 'vfx.panel',
    audio: 'audio.panel',
    cutscene: 'cutscene.panel',
    coop: 'coop.panel',
    procgen: 'procedural.panel',
    localisation: 'loc.panel',
    touch: 'touch.panel',
    profiler: 'prof.panel',
    project: 'proj.panel',
    plugin: 'plugin.panel',
    graph: 'graph.panel',
    code: 'code.panel',
    mat: 'mat.panel',
    env: 'env.panel',
    phys: 'phys.panel',
    profile: 'profile.panel',
    a11y: 'a11y.panel',
    bot: 'bot.panel',
    security: 'security.panel',
    credits: 'credits.panel',
    update: 'update.panel',
    matrix: 'matrix.panel',
    agent: 'agent.panel'
  };
  const railTabs = [
    { id: 'inspector', glyph: '◈', label: 'editor.inspector' },
    { id: 'assets', glyph: '▤', label: 'editor.assets' },
    { id: 'behaviors', glyph: '⚙', label: 'editor.behaviors' },
    { id: 'terrain', glyph: '⛰', label: 'terrain.panel' },
    { id: 'level', glyph: '▦', label: 'level.panel' },
    { id: 'materials', glyph: '◐', label: 'materials.panel' },
    { id: 'lighting', glyph: '☀', label: 'lighting.panel' },
    { id: 'graphics', glyph: '◫', label: 'graphics.panel' },
    { id: 'play', glyph: '▶', label: 'play.panel' },
    { id: 'export', glyph: '⇩', label: 'export.panel' },
    { id: 'sentences', glyph: '✎', label: 'sentences.panel' },
    { id: 'state', glyph: '▣', label: 'state.panel' },
    { id: 'ai', glyph: '⚑', label: 'ai.panel' },
    { id: 'combat', glyph: '⚔', label: 'combat.panel' },
    { id: 'anim', glyph: '⏯', label: 'anim.panel' },
    { id: 'characters', glyph: '☺', label: 'characters.panel' },
    { id: 'fps', glyph: '⌖', label: 'fps.panel' },
    { id: 'racing', glyph: '⚑', label: 'racing.panel' },
    { id: 'adventure', glyph: '❖', label: 'adventure.panel' },
    { id: 'platformer', glyph: '⇅', label: 'platformer.panel' },
    { id: 'vfx', glyph: '✦', label: 'vfx.panel' },
    { id: 'audio', glyph: '♪', label: 'audio.panel' },
    { id: 'cutscene', glyph: '🎬', label: 'cutscene.panel' },
    { id: 'coop', glyph: '👥', label: 'coop.panel' },
    { id: 'procgen', glyph: '🏙', label: 'procedural.panel' },
    { id: 'localisation', glyph: '🌐', label: 'loc.panel' },
    { id: 'touch', glyph: '🕹', label: 'touch.panel' },
    { id: 'profiler', glyph: '📈', label: 'prof.panel' },
    { id: 'project', glyph: '💾', label: 'proj.panel' },
    { id: 'plugin', glyph: '🧩', label: 'plugin.panel' },
    { id: 'graph', glyph: '🕸', label: 'graph.panel' },
    { id: 'code', glyph: '⌨', label: 'code.panel' },
    { id: 'mat', glyph: '🎨', label: 'mat.panel' },
    { id: 'env', glyph: '☁', label: 'env.panel' },
    { id: 'phys', glyph: '⚛', label: 'phys.panel' },
    { id: 'profile', glyph: '👤', label: 'profile.panel' },
    { id: 'a11y', glyph: '♿', label: 'a11y.panel' },
    { id: 'bot', glyph: '🤖', label: 'bot.panel' },
    { id: 'security', glyph: '🛡', label: 'security.panel' },
    { id: 'credits', glyph: '✦', label: 'credits.panel' },
    { id: 'update', glyph: '⟳', label: 'update.panel' },
    { id: 'matrix', glyph: '▦', label: 'matrix.panel' },
    { id: 'agent', glyph: '✦', label: 'agent.panel' }
  ] as const;
</script>

<div class="editor" dir={i18n.dir()}>
  <header class="topbar" aria-label={t('editor.topBar')}>
    <div class="top-start">
      <button class="brand-btn" onclick={closeProject} title={t('common.back')} aria-label={t('common.back')}>
        <span class="mark" aria-hidden="true"></span>
        <span class="brand-name">{productName}</span>
      </button>
      <span class="divider" aria-hidden="true"></span>
      <button class="project-name" onclick={openRename} title={t('editor.rename')}>
        {i18n.locale === 'fa' ? project?.nameFa : project?.nameEn}
      </button>
      <span class="scene-chip muted">{scene ? (i18n.locale === 'fa' ? scene.nameFa : scene.nameEn) : ''}</span>
    </div>
    <div class="top-center">
      <button class="icon-btn big" disabled={!editor.history.canUndo || editor.busy} onclick={undo} aria-label={t('common.undo')} title={t('common.undo')}>
        ↶
      </button>
      <button class="icon-btn big" disabled={!editor.history.canRedo || editor.busy} onclick={redo} aria-label={t('common.redo')} title={t('common.redo')}>
        ↷
      </button>
      <button
        class="ghost sm play-toggle"
        class:active={editor.playRunning}
        data-play-toggle
        disabled={editor.playBusy}
        onclick={togglePlay}
        title={t('play.panel')}
      >
        {editor.playRunning ? `■ ${t('play.stop')}` : `▶ ${t('play.action')}`}
      </button>
      <span class="save-state muted small">
        {editor.busy ? t('editor.applying') : t('editor.saved')}
      </span>
    </div>
    <div class="top-actions">
      <button class="ghost sm" onclick={() => (editor.auditOpen = true)}>{t('editor.audit')}</button>
      <button class="ghost sm" onclick={() => (editor.shortcutsOpen = true)}>{t('common.shortcuts')}</button>
      <button class="ghost sm" onclick={toggleTheme}>{editor.theme === 'dark' ? t('common.light') : t('common.dark')}</button>
      <div class="lang" role="group" aria-label={t('common.language')}>
        <button class:active={i18n.locale === 'fa'} onclick={() => setLocale('fa')}>{t('common.fa')}</button>
        <button class:active={i18n.locale === 'en'} onclick={() => setLocale('en')}>English</button>
      </div>
    </div>
  </header>

  <div class="work">
    <nav class="rail rail-hierarchy" aria-label={t('editor.hierarchy')}>
      <button
        class="rail-btn"
        class:active={editor.layout.leftOpen}
        onclick={toggleLeft}
        aria-label={t('editor.hierarchy')}
        title={t('editor.hierarchy')}
      >
        <span class="rail-glyph" aria-hidden="true">☰</span>
        <span class="rail-text">{t('editor.hierarchy')}</span>
      </button>
      <span class="rail-count num" aria-hidden="true">{localizedNumber(scene?.nodes.length ?? 0)}</span>
    </nav>

    <main class="stage">
      <SceneCanvas />
      <ProfilerOverlay />
      {#if editor.layout.leftOpen}
        <aside class="drawer left" aria-label={t('editor.hierarchy')}>
          <div class="drawer-head">
            <strong>{t('editor.hierarchy')}</strong>
            <button class="icon-btn" onclick={toggleLeft} aria-label={t('common.collapse')}>×</button>
          </div>
          <HierarchyPanel />
        </aside>
      {/if}

      {#if editor.layout.rightOpen}
        <aside class="drawer right" aria-label={t(panelTitles[editor.layout.rightTab])}>
          <div class="drawer-head tabs">
            <div class="tab-list" role="tablist">
              {#each railTabs as tab}
                <button
                  role="tab"
                  aria-selected={editor.layout.rightTab === tab.id}
                  class:active={editor.layout.rightTab === tab.id}
                  onclick={() => setRightTab(tab.id)}
                >
                  {t(tab.label)}
                </button>
              {/each}
            </div>
            <button class="icon-btn" onclick={toggleRight} aria-label={t('common.collapse')}>×</button>
          </div>
          {#if editor.layout.rightTab === 'inspector'}
            <InspectorPanel />
          {:else if editor.layout.rightTab === 'assets'}
            <AssetsPanel />
          {:else if editor.layout.rightTab === 'behaviors'}
            <BehaviorsPanel />
          {:else if editor.layout.rightTab === 'terrain'}
            <TerrainPanel />
          {:else if editor.layout.rightTab === 'level'}
            <LevelPanel />
          {:else if editor.layout.rightTab === 'materials'}
            <MaterialPanel />
          {:else if editor.layout.rightTab === 'lighting'}
            <LightingPanel />
          {:else if editor.layout.rightTab === 'graphics'}
            <GraphicsPanel />
          {:else if editor.layout.rightTab === 'play'}
            <PlayPanel />
          {:else if editor.layout.rightTab === 'sentences'}
            <SentencePanel />
          {:else if editor.layout.rightTab === 'state'}
            <StatePanel />
          {:else if editor.layout.rightTab === 'ai'}
            <AiPanel />
          {:else if editor.layout.rightTab === 'anim'}
            <AnimationPanel />
          {:else if editor.layout.rightTab === 'characters'}
            <CharactersPanel />
          {:else if editor.layout.rightTab === 'fps'}
            <FpsPanel />
          {:else if editor.layout.rightTab === 'racing'}
            <RacingPanel />
          {:else if editor.layout.rightTab === 'adventure'}
            <AdventurePanel />
          {:else if editor.layout.rightTab === 'platformer'}
            <PlatformerPanel />
          {:else if editor.layout.rightTab === 'vfx'}
            <VfxPanel />
          {:else if editor.layout.rightTab === 'audio'}
            <AudioPanel />
          {:else if editor.layout.rightTab === 'cutscene'}
            <CutscenePanel />
          {:else if editor.layout.rightTab === 'coop'}
            <CoopPanel />
          {:else if editor.layout.rightTab === 'procgen'}
            <ProcgenPanel />
          {:else if editor.layout.rightTab === 'localisation'}
            <LocalisationPanel />
          {:else if editor.layout.rightTab === 'touch'}
            <TouchPanel />
          {:else if editor.layout.rightTab === 'profiler'}
            <ProfilerPanel />
          {:else if editor.layout.rightTab === 'project'}
            <ProjectPanel />
          {:else if editor.layout.rightTab === 'plugin'}
            <PluginPanel />
          {:else if editor.layout.rightTab === 'graph'}
            <GraphPanel />
          {:else if editor.layout.rightTab === 'code'}
            <CodePanel />
          {:else if editor.layout.rightTab === 'mat'}
            <MaterialGraphPanel />
          {:else if editor.layout.rightTab === 'env'}
            <EnvironmentPanel />
          {:else if editor.layout.rightTab === 'phys'}
            <PhysicsFunPanel />
          {:else if editor.layout.rightTab === 'profile'}
            <ProfilePanel />
          {:else if editor.layout.rightTab === 'a11y'}
            <AccessibilityPanel />
          {:else if editor.layout.rightTab === 'bot'}
            <BotPanel />
          {:else if editor.layout.rightTab === 'security'}
            <SecurityPanel />
          {:else if editor.layout.rightTab === 'credits'}
            <CreditsPanel />
          {:else if editor.layout.rightTab === 'update'}
            <UpdatePanel />
          {:else if editor.layout.rightTab === 'matrix'}
            <MatrixPanel />
          {:else if editor.layout.rightTab === 'agent'}
            <AgentPanel />
          {:else if editor.layout.rightTab === 'combat'}
            <CombatPanel />
          {:else}
            <ExportPanel />
          {/if}
        </aside>
      {/if}

      <footer class="statusbar">
        <div class="status-group">
          <label class="status-field">
            <span class="muted">{t('editor.preset')}</span>
            <select
              value={stats.preset}
              onchange={(e) => setPreset(e.currentTarget.value as 'weak' | 'balanced' | 'ultra')}
            >
              <option value="weak">{t('editor.preset.weak')}</option>
              <option value="balanced">{t('editor.preset.balanced')}</option>
              <option value="ultra">{t('editor.preset.ultra')}</option>
            </select>
          </label>
          <span class="budget-item num" title={t('editor.triangles')}>
            △ {localizedNumber(stats.triangles)}
          </span>
          <span class="budget-item num" title={t('editor.lights')}>
            ☀ {localizedNumber(stats.lights)}
          </span>
          <span class="budget-item num" title={t('editor.drawCalls')}>
            ▭ {localizedNumber(stats.drawCalls)}
          </span>
          {#if stats.over.length}
            <span class="over-budget" title={stats.over.join(' · ')}>
              {t('editor.budgetOver')}: {stats.over[0]}
            </span>
          {:else}
            <span class="ok-budget">{t('editor.budgetOk')}</span>
          {/if}
        </div>
        <div class="status-group">
          <button class="creator-link" onclick={() => (editor.creatorOpen = true)}>
            <span class="creator-dot" aria-hidden="true"></span>{t('creator.label')}
          </button>
          <label class="status-check">
            <input type="checkbox" checked={editor.weakUi} onchange={toggleWeakUi} />
            <span>{t('editor.weakUi')}</span>
          </label>
          <button class="link-btn" onclick={resetLayout}>{t('common.resetLayout')}</button>
          <span class="hash num muted" title={editor.hash}>{t('editor.hash')}: {editor.hash.slice(0, 8)}</span>
        </div>
      </footer>
    </main>

    <nav class="rail rail-tools" aria-label={t('common.settings')}>
      {#each railTabs as tab}
        <button
          class="rail-btn"
          class:active={editor.layout.rightOpen && editor.layout.rightTab === tab.id}
          onclick={() => {
            if (editor.layout.rightOpen && editor.layout.rightTab === tab.id) toggleRight();
            else setRightTab(tab.id);
          }}
          aria-label={t(tab.label)}
          title={t(tab.label)}
        >
          <span class="rail-glyph" aria-hidden="true">{tab.glyph}</span>
          <span class="rail-text">{t(tab.label)}</span>
        </button>
      {/each}
      <button class="rail-btn" onclick={() => (editor.shortcutsOpen = true)} aria-label={t('common.shortcuts')} title={t('common.shortcuts')}>
        <span class="rail-glyph" aria-hidden="true">?</span>
      </button>
    </nav>
  </div>

  {#if editor.confirmState}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('diff.confirmTitle')}>
      <div class="modal wide">
        <h2>{t('diff.confirmTitle')}</h2>
        <p class="confirm-msg">{i18n.locale === 'fa' ? editor.confirmState.messageFa : editor.confirmState.messageEn}</p>
        {#if editor.confirmState.preview}
          {@const d = editor.confirmState.preview.diff}
          <p class="diff-summary">{i18n.locale === 'fa' ? d.summaryFa : d.summaryEn}</p>
          {#if d.changedFields.length}
            <div class="changed-list">
              {#each d.changedFields.slice(0, 12) as change}
                <div class="changed-row">
                  <span class="pill">{change.targetName}</span>
                  <span>{i18n.locale === 'fa' ? change.labelFa : change.labelEn}</span>
                </div>
              {/each}
            </div>
          {/if}
          <p class="confirm-impact small" data-confirm-costline>{Number(editor.confirmState.preview.costEstimateTokens ?? 0) > 0 ? t('agent.confirmCost', { cost: localizedNumber(Number(editor.confirmState.preview.costEstimateTokens ?? 0)) }) : t('agent.confirmNoCost')}</p>
          <p class="confirm-impact small" data-confirm-licence>{(editor.confirmState.preview.licenceImpact?.length ?? 0) > 0 ? t('agent.confirmLicence', { licence: (editor.confirmState.preview.licenceImpact ?? []).map((l) => `${l.licence} · ${l.hash.slice(0, 8)}`).join(' | ') }) : t('agent.confirmNoLicence')}</p>
        {/if}
        <div class="modal-actions">
          <button class="ghost" onclick={cancelPending}>{t('common.cancel')}</button>
          <button class="primary danger-btn" onclick={confirmPending}>{t('common.confirm')}</button>
        </div>
      </div>
    </div>
  {/if}

  {#if renameOpen}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('editor.rename')}>
      <div class="modal">
        <h2>{t('editor.rename')}</h2>
        <label class="field">
          <span>{t('home.nameFa')}</span>
          <input type="text" bind:value={planetNameFa} />
        </label>
        <label class="field">
          <span>{t('home.nameEn')}</span>
          <input type="text" bind:value={planetNameEn} />
        </label>
        <div class="modal-actions">
          <button class="ghost" onclick={() => (renameOpen = false)}>{t('common.cancel')}</button>
          <button class="primary" onclick={saveRename}>{t('common.save')}</button>
        </div>
      </div>
    </div>
  {/if}

  {#if editor.shortcutsOpen}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('editor.shortcutsTitle')} onclick={() => (editor.shortcutsOpen = false)}>
      <div class="modal wide" role="document" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <h2>{t('editor.shortcutsTitle')}</h2>
        <dl class="shortcut-list">
          <dt class="num">Ctrl / ⌘ + Z</dt><dd>{t('editor.scUndo')}</dd>
          <dt class="num">Ctrl / ⌘ + Shift + Z</dt><dd>{t('editor.scRedo')}</dd>
          <dt class="num">Ctrl / ⌘ + D</dt><dd>{t('editor.scDuplicate')}</dd>
          <dt class="num">Q / W / E / R</dt><dd>{t('editor.scTools')}</dd>
          <dt class="num">F · Home</dt><dd>{t('editor.scFocus')} · {t('editor.scFrameAll')}</dd>
          <dt class="num">X / Y / Z</dt><dd>{t('editor.scAxis')}</dd>
          <dt class="num">Alt</dt><dd>{t('editor.scSnap')}</dd>
          <dt class="num">Delete</dt><dd>{t('editor.scDelete')}</dd>
          <dt class="num">Esc</dt><dd>{t('editor.scEscape')}</dd>
          <dt class="num">?</dt><dd>{t('editor.scHelp')}</dd>
          <dt>—</dt><dd>{t('editor.scSave')}</dd>
        </dl>
        <div class="modal-actions">
          <button class="primary" onclick={() => (editor.shortcutsOpen = false)}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  {/if}

  {#if editor.auditOpen}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('editor.audit')} onclick={() => (editor.auditOpen = false)}>
      <div class="modal wide" role="document" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <h2>{t('editor.audit')}</h2>
        {#if editor.audit.length === 0}
          <p class="muted">{t('editor.auditEmpty')}</p>
        {:else}
          <ul class="audit-list">
            {#each editor.audit.slice(0, 20) as entry}
              <li>
                <div class="audit-top">
                  <span class="pill">{t(('editor.actor.' + entry.actorKind) as TextKey)}</span>
                  <strong>{i18n.locale === 'fa' ? entry.labelFa : entry.labelEn}</strong>
                </div>
                <div class="audit-meta muted num">
                  {entry.commandKinds.join(', ')} · {entry.beforeHash.slice(0, 6)} → {entry.afterHash.slice(0, 6)}
                  {#if entry.tool} · {entry.tool}{/if}
                </div>
              </li>
            {/each}
          </ul>
        {/if}
        <div class="modal-actions">
          <button class="primary" onclick={() => (editor.auditOpen = false)}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  {/if}

  {#if editor.creatorOpen}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('creator.title')} onclick={() => (editor.creatorOpen = false)}>
      <div class="modal" role="document" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <h2>{t('creator.title')}</h2>
        <p>{t('creator.body')}</p>
        <p class="muted">{t('creator.nameNote')}</p>
        <div class="modal-actions">
          <button class="primary" onclick={() => (editor.creatorOpen = false)}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  {/if}

  <div class="toasts" aria-live="polite">
    {#each editor.toasts as item (item.id)}
      <div class="toast" class:error={item.kind === 'error'} class:ok={item.kind === 'ok'}>{item.text}</div>
    {/each}
  </div>
</div>

<style>
  .editor {
    height: calc(100vh / var(--a11y-zoom, 1));
    width: calc(100vw / var(--a11y-zoom, 1));
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg);
  }

  .topbar {
    height: 46px;
    flex: 0 0 46px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding-inline: 10px;
    border-bottom: 1px solid var(--line);
    background: var(--bg-elev);
    z-index: 5;
  }

  .top-start,
  .top-center,
  .top-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .brand-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    border: 0;
    background: transparent;
    padding: 3px 4px;
    font-weight: 700;
  }

  .mark {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
  }

  .brand-name {
    font-size: 14px;
  }

  .divider {
    width: 1px;
    height: 20px;
    background: var(--line);
  }

  .project-name {
    border: 0;
    background: transparent;
    font-weight: 600;
    padding: 4px 6px;
    border-radius: 6px;
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .project-name:hover {
    background: var(--bg-soft);
  }

  .scene-chip {
    font-size: 12px;
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 1px 9px;
  }

  .icon-btn,
  .ghost,
  .primary {
    border-radius: 7px;
    border: 1px solid var(--line);
    background: transparent;
    padding: 4px 9px;
    line-height: 1.3;
  }

  .icon-btn:hover:not(:disabled),
  .ghost:hover:not(:disabled) {
    border-color: var(--accent-2);
  }

  .icon-btn:disabled,
  .ghost:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .icon-btn.big {
    font-size: 17px;
    width: 32px;
    height: 30px;
    padding: 0;
  }

  .primary {
    background: var(--accent);
    color: var(--accent-ink);
    border-color: transparent;
    font-weight: 600;
  }

  .ghost.sm {
    font-size: 12px;
    padding: 4px 8px;
  }

  .play-toggle.active {
    border-color: var(--ok);
    color: var(--ok);
  }

  .save-state {
    font-size: 11px;
    white-space: nowrap;
  }

  .lang {
    display: flex;
    border: 1px solid var(--line);
    border-radius: 7px;
    overflow: hidden;
  }

  .lang button {
    border: 0;
    background: transparent;
    padding: 4px 8px;
    font-size: 12px;
  }

  .lang button.active {
    background: var(--accent-2);
    color: #06231f;
    font-weight: 600;
  }

  .work {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: row;
  }

  .rail {
    width: 48px;
    flex: 0 0 48px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding-block: 8px;
    background: var(--bg-elev);
    border-inline: 1px solid var(--line);
    z-index: 3;
  }

  .rail-btn {
    width: 40px;
    min-height: 40px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
    padding: 4px 2px;
  }

  .rail-btn:hover {
    color: var(--text);
    background: var(--bg-soft);
  }

  .rail-btn.active {
    color: var(--accent);
    border-color: color-mix(in srgb, var(--accent) 40%, transparent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }

  .rail-glyph {
    font-size: 17px;
    line-height: 1;
  }

  .rail-text {
    font-size: 8.5px;
    line-height: 1.1;
    text-align: center;
    max-width: 44px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rail-count {
    font-size: 10px;
    color: var(--muted);
    margin-top: 4px;
  }

  .stage {
    position: relative;
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .drawer {
    position: absolute;
    top: 0;
    bottom: 0;
    width: min(284px, 31vw);
    max-width: 300px;
    animation: drawer-in 0.16s cubic-bezier(0.2, 0.7, 0.2, 1) both;
    display: flex;
    flex-direction: column;
    background: color-mix(in srgb, var(--bg-elev) 94%, transparent);
    border-inline: 1px solid var(--line);
    box-shadow: var(--shadow);
    z-index: 4;
    backdrop-filter: blur(6px);
  }

  .drawer.left {
    inset-inline-start: 0;
    width: min(248px, 26vw);
  }
  @keyframes drawer-in {
    from {
      opacity: 0.4;
      transform: translateY(4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .drawer.right {
    inset-inline-end: 0;
  }

  .drawer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
    min-height: 38px;
  }

  .drawer-head.tabs {
    padding-inline-start: 4px;
  }

  .tab-list {
    display: flex;
    gap: 2px;
  }

  .tab-list button {
    border: 0;
    border-radius: 6px;
    background: transparent;
    padding: 5px 8px;
    border-radius: 6px;
    font-size: 12px;
    color: var(--muted);
  }

  .tab-list button.active {
    background: var(--bg-soft);
    color: var(--text);
    font-weight: 600;
  }

  .statusbar {
    height: 30px;
    flex: 0 0 30px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding-inline: 10px;
    background: var(--bg-elev);
    border-top: 1px solid var(--line);
    font-size: 11px;
    z-index: 5;
    overflow: hidden;
  }

  .status-group {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .status-field {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .status-field select {
    background: var(--bg);
    border: 1px solid var(--line);
    border-radius: 5px;
    padding: 1px 4px;
    font-size: 11px;
  }

  .budget-item {
    color: var(--muted);
    white-space: nowrap;
  }

  .ok-budget {
    color: var(--ok);
    white-space: nowrap;
  }

  .over-budget {
    color: var(--danger);
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status-check {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
  }

  .link-btn,
  .creator-link {
    border: 0;
    background: transparent;
    padding: 0;
    font-size: 11px;
    color: var(--muted);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }

  .link-btn:hover,
  .creator-link:hover {
    color: var(--text);
  }

  .creator-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  .hash {
    white-space: nowrap;
  }

  .overlay {
    position: fixed;
    inset: 0;
    z-index: 30;
    display: grid;
    place-items: center;
    background: rgba(5, 8, 13, 0.58);
    padding: 18px;
  }

  .modal {
    width: min(440px, 100%);
    max-height: 86vh;
    overflow: auto;
    background: var(--bg-elev);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: var(--shadow);
    padding: 18px;
  }

  .modal.wide {
    width: min(680px, 100%);
  }

  .modal h2 {
    margin: 0 0 10px;
    font-size: 17px;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }

  .danger-btn {
    background: var(--danger);
    color: white;
  }

  .confirm-msg {
    margin: 0 0 10px;
    line-height: 1.8;
  }

  .diff-summary {
    margin: 10px 0;
    padding: 9px 11px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--accent-2) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-2) 35%, var(--line));
    font-size: 13px;
  }

  .changed-list {
    display: grid;
    gap: 4px;
  }

  .changed-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }

  .pill {
    font-size: 11px;
    padding: 1px 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    color: var(--accent);
    white-space: nowrap;
  }

  .field {
    display: grid;
    gap: 4px;
    margin-bottom: 10px;
    font-size: 12px;
  }

  .field input {
    width: 100%;
  }

  .shortcut-list {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 14px;
    font-size: 13px;
    margin: 0;
  }

  .shortcut-list dt {
    color: var(--accent-2);
    direction: ltr;
    text-align: start;
  }

  .shortcut-list dd {
    margin: 0;
  }

  .audit-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }

  .audit-list li {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px 10px;
    background: var(--bg);
  }

  .audit-top {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
  }

  .audit-meta {
    font-size: 11px;
    direction: ltr;
    text-align: start;
    margin-top: 2px;
  }

  .toasts {
    position: fixed;
    inset-inline-end: 16px;
    bottom: 42px;
    z-index: 40;
    display: grid;
    gap: 6px;
    max-width: 360px;
  }

  .toast {
    padding: 8px 12px;
    border-radius: 8px;
    background: var(--bg-elev);
    border: 1px solid var(--line);
    box-shadow: var(--shadow);
    font-size: 12.5px;
  }

  .toast.error {
    border-color: var(--danger);
    color: var(--danger);
  }

  .toast.ok {
    border-color: var(--ok);
  }

  .muted {
    color: var(--muted);
  }

  .small {
    font-size: 11px;
  }
</style>
