<script lang="ts">
  import { onMount } from 'svelte';
  import Editor from './components/Editor.svelte';
  import OnboardingGallery from './components/OnboardingGallery.svelte';
  import { api, type Health } from './lib/api';
  import {
    editor,
    initTheme,
    applyChrome,
    toggleTheme,
    setLocale,
    refreshProject,
    openProject,
    closeProject,
    toast
  } from './lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from './lib/i18n.svelte';
  import type { ProjectSummary } from './lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  let health = $state<Health | null>(null);
  let projects = $state<ProjectSummary[]>([]);
  let loadingProjects = $state(true);
  let routeId = $state('');
  let loadError = $state('');
  let nameFa = $state('بازی تازه');
  let nameEn = $state('New game');
  let template = $state<'blank' | 'slice'>('slice');
  let creating = $state(false);

  function updateTitle() {
    if (typeof document === 'undefined') return;
    const name = health?.productName ?? '';
    const suffix = i18n.locale === 'fa' ? 'بازی‌ساز سه‌بعدی' : '3D game maker';
    document.title = name ? `${name} — ${suffix}` : suffix;
  }

  async function loadProjects() {
    loadingProjects = true;
    try {
      const data = await api.listProjects();
      projects = data.projects;
    } catch {
      projects = [];
    } finally {
      loadingProjects = false;
    }
  }

  async function createProject() {
    if (!nameFa.trim() || !nameEn.trim()) {
      toast(t('home.nameRequired'), 'error');
      return;
    }
    creating = true;
    try {
      const data = await api.createProject({
        nameFa: nameFa.trim(),
        nameEn: nameEn.trim(),
        template
      });
      await openProject(data.project.id);
    } catch {
      toast(t('editor.errorGeneric'), 'error');
    } finally {
      creating = false;
    }
  }

  async function syncRoute() {
    const match = location.hash.match(/^#\/project\/(.+)$/);
    if (match) {
      const id = decodeURIComponent(match[1]);
      routeId = id;
      if (editor.projectId !== id || !editor.project) {
        await refreshProject(id);
      }
      if (editor.error) loadError = editor.error;
    } else {
      routeId = '';
      closeProject();
      await loadProjects();
    }
  }

  onMount(() => {
    initTheme();
    api.health().then((h) => {
      health = h;
      updateTitle();
    }).catch(() => (health = null));
    const onHash = () => syncRoute();
    window.addEventListener('hashchange', onHash);
    syncRoute();
    return () => window.removeEventListener('hashchange', onHash);
  });

  $effect(() => {
    applyChrome();
    updateTitle();
  });
</script>

{#if routeId}
  {#if editor.project && editor.projectId === routeId}
    <Editor productName={health?.productName ?? ''} />
  {:else if loadError}
    <div class="home-shell">
      <div class="offline-card">
        <h1>{loadError}</h1>
        <button class="primary" onclick={() => closeProject()}>{t('common.back')}</button>
      </div>
    </div>
  {:else}
    <div class="home-shell">
      <p class="muted">{t('app.loading')}</p>
    </div>
  {/if}
{:else}
  <div class="home-shell">
    <header class="home-top">
      <div class="brand">
        <span class="mark" aria-hidden="true"></span>
        <span class="brand-name">{health?.productName ?? ''}</span>
        <span class="tentative">{t('brand.tentative')}</span>
      </div>
      <div class="top-actions">
        <button class="ghost" onclick={toggleTheme}>{editor.theme === 'dark' ? t('common.light') : t('common.dark')}</button>
        <div class="lang" role="group" aria-label={t('common.language')}>
          <button class:active={i18n.locale === 'fa'} onclick={() => setLocale('fa')}>{t('common.fa')}</button>
          <button class:active={i18n.locale === 'en'} onclick={() => setLocale('en')}>English</button>
        </div>
      </div>
    </header>

    <main class="home-main">
      <section class="home-hero">
        <h1>{t('app.tagline')}</h1>
        <p class="lead">{t('app.subtitle')}</p>
        <div class="version-row num">
          {#if health}
            <span>v{health.version}</span>
            <span>IR v{health.irVersion}</span>
            <span>{health.godotPin}</span>
          {/if}
        </div>
      </section>

      <div class="home-grid">
        <section class="home-card">
          <h2>{t('home.recent')}</h2>
          {#if loadingProjects}
            <p class="muted">{t('app.loading')}</p>
          {:else if projects.length === 0}
            <p class="muted">{t('home.recentEmpty')}</p>
          {:else}
            <ul class="project-list">
              {#each projects.slice(0, 8) as p (p.id)}
                <li>
                  <button class="project-row" onclick={() => openProject(p.id)}>
                    <span class="project-title">{i18n.locale === 'fa' ? p.nameFa : p.nameEn}</span>
                    <span class="project-meta muted num">
                      {localizedNumber(p.nodeCount)} {t('home.entities')} · {t(('editor.preset.' + p.preset) as TextKey)}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </section>

        <section class="home-card create-card">
          <h2>{t('home.newTitle')}</h2>
          <div class="name-row">
            <label class="field">
              <span>{t('home.nameFa')}</span>
              <input type="text" bind:value={nameFa} dir="rtl" />
            </label>
            <label class="field">
              <span>{t('home.nameEn')}</span>
              <input type="text" bind:value={nameEn} dir="ltr" />
            </label>
          </div>
          <div class="template-row" role="radiogroup" aria-label={t('home.template')}>
            <button
              class="template-card"
              data-template="slice"
              class:active={template === 'slice'}
              role="radio"
              aria-checked={template === 'slice'}
              onclick={() => (template = 'slice')}
            >
              <strong>{t('home.templateSlice')}</strong>
              <span class="muted small">{t('home.templateSliceHint')}</span>
            </button>
            <button
              class="template-card"
              data-template="blank"
              class:active={template === 'blank'}
              role="radio"
              aria-checked={template === 'blank'}
              onclick={() => (template = 'blank')}
            >
              <strong>{t('home.templateBlank')}</strong>
              <span class="muted small">{t('home.templateBlankHint')}</span>
            </button>
          </div>
          <button class="primary create-btn" disabled={creating} onclick={createProject}>
            {creating ? t('home.creating') : t('home.create')}
          </button>
        </section>
      </div>
      <OnboardingGallery />
    </main>

    <footer class="home-footer">
      <button class="creator" onclick={() => (editor.creatorOpen = true)}>
        <span class="creator-dot" aria-hidden="true"></span>
        <span>{t('creator.label')}</span>
      </button>
    </footer>
  </div>
{/if}

{#if !routeId && editor.creatorOpen}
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

{#if !routeId}
  <div class="toasts" aria-live="polite">
    {#each editor.toasts as item (item.id)}
      <div class="toast" class:error={item.kind === 'error'} class:ok={item.kind === 'ok'}>{item.text}</div>
    {/each}
  </div>
{/if}
