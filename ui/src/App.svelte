<script lang="ts">
  import { onMount } from 'svelte';
  import { i18n, type Locale, type TextKey } from './lib/i18n.svelte';

  type Health = {
    productName: string;
    version: string;
    irVersion: number;
    godotPin: string;
    layoutVersion: number;
  };

  let health = $state<Health | null>(null);
  let error = $state(false);
  let loading = $state(true);
  let showCreator = $state(false);
  let showLogs = $state(false);
  let logs = $state<string[]>([]);
  let logError = $state('');

  const t = (key: TextKey) => i18n.t(key);

  function applyChrome() {
    document.documentElement.lang = i18n.locale;
    document.documentElement.dir = i18n.dir();
  }

  async function loadHealth() {
    loading = true;
    error = false;
    try {
      const res = await fetch('/api/health');
      if (!res.ok) throw new Error('health failed');
      health = await res.json();
      document.title = i18n.locale === 'fa' ? `${health!.productName} — بازی‌ساز سه‌بعدی` : `${health!.productName} — 3D game maker`;
    } catch {
      error = true;
    } finally {
      loading = false;
    }
  }

  async function loadLogs() {
    logError = '';
    try {
      const res = await fetch('/api/logs');
      if (!res.ok) throw new Error('log failed');
      const data = await res.json();
      logs = data.lines ?? [];
    } catch {
      logError = i18n.locale === 'fa' ? 'خواندن گزارش‌ها نشد.' : 'Could not read the log.';
    }
  }

  function setLocale(locale: Locale) {
    i18n.locale = locale;
    applyChrome();
  }

  function toggleTheme() {
    const root = document.documentElement;
    const next = root.dataset.theme === 'light' ? 'dark' : 'light';
    root.dataset.theme = next;
    localStorage.setItem('triadia.theme', next);
  }

  function openLogs() {
    showLogs = true;
    loadLogs();
  }

  onMount(() => {
    const params = new URLSearchParams(location.search);
    const queryLang = params.get('lang');
    if (queryLang === 'fa' || queryLang === 'en') i18n.locale = queryLang;
    const queryTheme = params.get('theme');
    const storedTheme = localStorage.getItem('triadia.theme');
    document.documentElement.dataset.theme =
      queryTheme === 'light' || queryTheme === 'dark' ? queryTheme : storedTheme === 'light' ? 'light' : 'dark';
    applyChrome();
    loadHealth();
  });
</script>

<div class="shell">
  <div class="backdrop" aria-hidden="true">
    <div class="orb orb-a"></div>
    <div class="orb orb-b"></div>
    <div class="grid-floor"></div>
  </div>

  <header class="topline">
    <div class="brand">
      <span class="mark" aria-hidden="true"></span>
      <span class="brand-name">{health?.productName ?? 'Triadia'}</span>
      <span class="tentative">{t('brand.tentative')}</span>
    </div>
    <div class="top-actions">
      <button class="ghost" onclick={openLogs}>
        <span>{t('common.logs')}</span>
      </button>
      <button class="ghost" onclick={toggleTheme} aria-label={t('common.theme')}>
        <span>{t('common.theme')}</span>
      </button>
      <div class="lang" role="group" aria-label={t('common.language')}>
        <button class:active={i18n.locale === 'fa'} onclick={() => setLocale('fa')}>{t('common.fa')}</button>
        <button class:active={i18n.locale === 'en'} onclick={() => setLocale('en')}>English</button>
      </div>
    </div>
  </header>

  <main class="hero">
    {#if loading}
      <p class="muted">{t('app.loading')}</p>
    {:else if error}
      <div class="card error-card">
        <p>{t('app.offlineCore')}</p>
        <button class="primary" onclick={loadHealth}>{t('app.retry')}</button>
      </div>
    {:else if health}
      <section class="intro">
        <h1>{t('app.tagline')}</h1>
        <p class="lead">{t('app.subtitle')}</p>
        <div class="steps">
          <div class="step"><span class="tick">✓</span>{t('boot.step.dirs')}</div>
          <div class="step"><span class="tick">✓</span>{t('boot.step.core')}</div>
          <div class="step"><span class="tick">✓</span>{t('boot.step.pins')}</div>
        </div>
        <div class="version-row num">
          <span>v{health.version}</span>
          <span>IR v{health.irVersion}</span>
          <span>{health.godotPin}</span>
        </div>
      </section>
    {/if}
  </main>

  <footer class="footer">
    <button class="creator" onclick={() => (showCreator = true)}>
      <span class="creator-dot" aria-hidden="true"></span>
      <span>{t('creator.label')}</span>
    </button>
  </footer>

  {#if showCreator}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('creator.title')} onclick={() => (showCreator = false)}>
      <div class="modal" role="document" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <h2>{t('creator.title')}</h2>
        <p>{t('creator.body')}</p>
        <p class="muted">{t('creator.nameNote')}</p>
        <div class="modal-actions">
          <button class="primary" onclick={() => (showCreator = false)}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  {/if}

  {#if showLogs}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('common.logs')} onclick={() => (showLogs = false)}>
      <div class="modal wide" role="document" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <h2>{t('common.logs')}</h2>
        {#if logError}
          <p class="error-text">{logError}</p>
        {:else if logs.length === 0}
          <p class="muted">{t('common.logsEmpty')}</p>
        {:else}
          <pre class="logbox">{logs.join('\n')}</pre>
        {/if}
        <div class="modal-actions">
          <button class="ghost" onclick={loadLogs}>{t('common.refresh')}</button>
          <button class="primary" onclick={() => (showLogs = false)}>{t('common.close')}</button>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .shell {
    position: relative;
    min-height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 0;
    overflow: hidden;
    background:
      radial-gradient(1200px 700px at 15% 0%, color-mix(in srgb, var(--accent) 12%, transparent), transparent 60%),
      radial-gradient(900px 600px at 90% 20%, color-mix(in srgb, var(--accent-2) 10%, transparent), transparent 60%),
      var(--bg);
  }

  .orb {
    position: absolute;
    border-radius: 50%;
    filter: blur(2px);
    opacity: 0.55;
  }

  .orb-a {
    width: 340px;
    height: 340px;
    inset-inline-end: 8%;
    top: 12%;
    background: radial-gradient(circle at 35% 30%, var(--accent), transparent 68%);
    animation: float 9s ease-in-out infinite alternate;
  }

  .orb-b {
    width: 260px;
    height: 260px;
    inset-inline-start: 10%;
    bottom: 8%;
    background: radial-gradient(circle at 60% 40%, var(--accent-2), transparent 70%);
    animation: float 11s ease-in-out infinite alternate-reverse;
  }

  .grid-floor {
    position: absolute;
    inset-inline: -20%;
    bottom: -18%;
    height: 55%;
    background-image:
      linear-gradient(color-mix(in srgb, var(--line) 55%, transparent) 1px, transparent 1px),
      linear-gradient(90deg, color-mix(in srgb, var(--line) 55%, transparent) 1px, transparent 1px);
    background-size: 48px 48px;
    transform: perspective(520px) rotateX(62deg);
    mask-image: linear-gradient(to top, black, transparent 82%);
    opacity: 0.65;
  }

  @keyframes float {
    from { transform: translate3d(0, -10px, 0) scale(1); }
    to { transform: translate3d(0, 18px, 0) scale(1.05); }
  }

  .topline {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 22px;
    gap: 12px;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
    font-size: 16px;
  }

  .mark {
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: linear-gradient(135deg, var(--accent), var(--accent-2));
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 16%, transparent);
  }

  .tentative {
    font-size: 11px;
    font-weight: 500;
    color: var(--muted);
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 1px 8px;
  }

  .top-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ghost,
  .primary {
    border-radius: 8px;
    padding: 6px 12px;
    border: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg-elev) 82%, transparent);
    transition: background 0.16s ease, border-color 0.16s ease;
  }

  .ghost:hover {
    border-color: var(--accent-2);
  }

  .primary {
    background: var(--accent);
    color: var(--accent-ink);
    border-color: transparent;
    font-weight: 600;
  }

  .lang {
    display: flex;
    border: 1px solid var(--line);
    border-radius: 8px;
    overflow: hidden;
    background: color-mix(in srgb, var(--bg-elev) 82%, transparent);
  }

  .lang button {
    border: 0;
    background: transparent;
    padding: 6px 10px;
  }

  .lang button.active {
    background: var(--accent-2);
    color: #06231f;
    font-weight: 600;
  }

  .hero {
    position: relative;
    z-index: 1;
    flex: 1;
    display: grid;
    place-items: center;
    padding: 24px;
  }

  .intro {
    max-width: 720px;
    text-align: center;
  }

  .intro h1 {
    font-size: clamp(28px, 5vw, 54px);
    line-height: 1.25;
    margin: 0 0 12px;
    letter-spacing: -0.01em;
  }

  .lead {
    font-size: 18px;
    color: var(--muted);
    margin: 0 0 24px;
  }

  .steps {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-bottom: 18px;
  }

  .step {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 7px 13px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--bg-elev) 85%, transparent);
    border: 1px solid var(--line);
    font-size: 13px;
  }

  .tick {
    color: var(--ok);
    font-weight: 700;
  }

  .version-row {
    display: inline-flex;
    gap: 14px;
    font-size: 12px;
    color: var(--muted);
  }

  .card {
    padding: 22px;
    border-radius: var(--radius);
    background: var(--bg-elev);
    border: 1px solid var(--line);
    box-shadow: var(--shadow);
  }

  .error-card {
    display: grid;
    gap: 12px;
    justify-items: center;
  }

  .muted {
    color: var(--muted);
  }

  .error-text {
    color: var(--danger);
  }

  .footer {
    position: relative;
    z-index: 2;
    display: flex;
    justify-content: flex-end;
    padding: 12px 20px;
  }

  .creator {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    border: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg-elev) 72%, transparent);
    color: var(--muted);
    border-radius: 999px;
    padding: 5px 11px;
    font-size: 12px;
  }

  .creator:hover {
    color: var(--text);
    border-color: var(--accent);
  }

  .creator-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
  }

  .overlay {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: grid;
    place-items: center;
    background: rgba(5, 8, 13, 0.62);
    padding: 20px;
  }

  .modal {
    width: min(440px, 100%);
    background: var(--bg-elev);
    border: 1px solid var(--line);
    border-radius: 14px;
    box-shadow: var(--shadow);
    padding: 22px;
  }

  .modal.wide {
    width: min(760px, 100%);
  }

  .modal h2 {
    margin: 0 0 10px;
    font-size: 18px;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }

  .logbox {
    max-height: 320px;
    overflow: auto;
    padding: 12px;
    border-radius: 8px;
    background: var(--bg);
    border: 1px solid var(--line);
    font-family: var(--font-mono);
    font-size: 12px;
    direction: ltr;
    text-align: left;
    white-space: pre-wrap;
  }
</style>
