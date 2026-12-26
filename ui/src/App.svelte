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
  let showDiff = $state(false);
  let diffPreview = $state<any>(null);
  let diffConfirmation = $state<any>(null);
  let diffCommands = $state<any[]>([]);
  let diffProjectId = $state('');
  let diffBusy = $state(false);
  let diffError = $state('');
  let diffMessage = $state('');
  let diffCommitted = $state(false);
  let diffUndone = $state(false);
  let diffWarnings = $state<any[]>([]);

  const t = (key: TextKey) => i18n.t(key);

  function formatDiffValue(change: any, value: any): string {
    const fa = i18n.locale === 'fa';
    if ((change.field === 'projectName' || change.field === 'sceneName') && Array.isArray(value) && value.length === 2) {
      return String(fa ? value[0] : value[1]);
    }
    if (value === null || value === undefined) return fa ? 'خالی' : 'none';
    if (typeof value === 'boolean') return value ? (fa ? 'بله' : 'yes') : fa ? 'خیر' : 'no';
    if (typeof value === 'number') return String(Number.isInteger(value) ? value : Number(value.toFixed(3)));
    if (typeof value === 'string') return fa ? `«${value}»` : `"${value}"`;
    if (Array.isArray(value)) {
      return value.map((item) => formatDiffValue(change, item)).join(fa ? '، ' : ', ');
    }
    if (typeof value === 'object' && typeof value.type === 'string') {
      return fa ? 'قطعه عوض می‌شه' : 'component changes';
    }
    return fa ? 'مقدار عوض می‌شه' : 'value changes';
  }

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

  function demoCommands() {
    return [
      {
        type: 'createNode',
        sceneId: null,
        node: {
          id: 'n-demo-platform',
          parentId: null,
          name: 'Sample platform',
          transform: { position: [0, 0.25, 0], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
          kind: 'platform',
          components: [
            { type: 'mesh', shape: { kind: 'box', size: [4, 0.5, 4] } },
            {
              type: 'material',
              color: '#ff8a3d',
              roughness: 0.62,
              metalness: 0.08,
              emissive: '#000000',
              emissiveStrength: 0,
              textureAssetId: null,
              transparency: 0,
              uvScale: 1
            },
            {
              type: 'collider',
              shape: 'box',
              size: [4, 0.5, 4],
              radius: 0.5,
              height: 1.5,
              trigger: false,
              layer: 'World'
            }
          ],
          visible: true,
          locked: false,
          tags: ['demo']
        }
      },
      {
        type: 'setProjectName',
        nameFa: 'پروژهٔ نمونه',
        nameEn: 'Sample project'
      }
    ];
  }

  async function openDiffDemo() {
    showDiff = true;
    diffBusy = true;
    diffError = '';
    diffMessage = '';
    diffCommitted = false;
    diffUndone = false;
    diffPreview = null;
    diffWarnings = [];
    try {
      const created = await fetch('/api/projects', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ nameFa: 'پروژهٔ تازه', nameEn: 'New project' })
      });
      if (!created.ok) throw new Error('create failed');
      const createdData = await created.json();
      diffProjectId = createdData.project.id;
      const commands = demoCommands();
      diffCommands = commands;
      const res = await fetch(`/api/projects/${diffProjectId}/commands/preview`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ commands })
      });
      const data = await res.json();
      if (!res.ok) throw new Error(data?.error?.messageEn || 'preview failed');
      diffPreview = data.preview.diff;
      diffConfirmation = data.preview.confirmation;
      diffWarnings = data.preview.warnings ?? [];
    } catch (e) {
      diffError = t('diff.error');
    } finally {
      diffBusy = false;
    }
  }

  async function applyDiff() {
    diffBusy = true;
    diffError = '';
    try {
      const res = await fetch(`/api/projects/${diffProjectId}/commands`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          commands: diffCommands,
          confirmed: true,
          actor: { kind: 'user' }
        })
      });
      const data = await res.json();
      if (!res.ok) throw new Error(data?.error?.messageEn || 'commit failed');
      diffPreview = data.outcome.diff;
      diffCommitted = true;
      diffUndone = false;
      diffMessage = t('diff.committed');
    } catch (e) {
      diffError = t('diff.error');
    } finally {
      diffBusy = false;
    }
  }

  async function undoDiff() {
    diffBusy = true;
    diffError = '';
    try {
      const res = await fetch(`/api/projects/${diffProjectId}/undo`, { method: 'POST' });
      if (!res.ok) throw new Error('undo failed');
      diffUndone = true;
      diffMessage = t('diff.undone');
    } catch (e) {
      diffError = t('diff.error');
    } finally {
      diffBusy = false;
    }
  }

  async function redoDiff() {
    diffBusy = true;
    diffError = '';
    try {
      const res = await fetch(`/api/projects/${diffProjectId}/redo`, { method: 'POST' });
      if (!res.ok) throw new Error('redo failed');
      diffUndone = false;
      diffMessage = t('diff.redone');
    } catch (e) {
      diffError = t('diff.error');
    } finally {
      diffBusy = false;
    }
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
    if (params.get('demo') === 'diff') {
      openDiffDemo();
    }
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
        <div class="demo-row">
          <button class="primary" onclick={openDiffDemo}>{t('diff.demoOpen')}</button>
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

  {#if showDiff}
    <div class="overlay" role="dialog" aria-modal="true" aria-label={t('diff.title')} onclick={() => (showDiff = false)}>
      <div class="modal wide diff-modal" role="document" tabindex="-1" onclick={(e) => e.stopPropagation()}>
        <div class="diff-head">
          <div>
            <h2>{t('diff.title')}</h2>
            <p class="muted">{t('diff.subtitle')}</p>
          </div>
          <button class="ghost" onclick={() => (showDiff = false)}>{t('diff.close')}</button>
        </div>
        {#if diffBusy && !diffPreview}
          <p class="muted">{t('diff.working')}</p>
        {:else if diffError}
          <p class="error-text">{diffError}</p>
        {:else if diffPreview}
          <p class="diff-summary">{i18n.locale === 'fa' ? diffPreview.summaryFa : diffPreview.summaryEn}</p>
          <div class="diff-grid">
            {#if diffPreview.addedNodes?.length}
              <div class="diff-block">
                <h3>{t('diff.added')}</h3>
                {#each diffPreview.addedNodes as node}
                  <div class="diff-item"><span class="atag">{node.kind}</span><span>{node.name}</span></div>
                {/each}
              </div>
            {/if}
            {#if diffPreview.removedNodes?.length}
              <div class="diff-block">
                <h3>{t('diff.removed')}</h3>
                {#each diffPreview.removedNodes as node}
                  <div class="diff-item"><span class="atag">{node.kind}</span><span>{node.name}</span></div>
                {/each}
              </div>
            {/if}
            {#if diffPreview.changedFields?.length}
              <div class="diff-block wide-block">
                <h3>{t('diff.fields')}</h3>
                {#each diffPreview.changedFields as change}
                  <div class="diff-item">
                    <span class="atag">{i18n.locale === 'fa' ? change.labelFa : change.labelEn}</span>
                    <span>{change.targetName}</span>
                    <span class="diff-old">{formatDiffValue(change, change.old)}</span>
                    <span class="diff-arrow">{i18n.dir() === 'rtl' ? '←' : '→'}</span>
                    <span class="diff-new">{formatDiffValue(change, change.new)}</span>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
          {#if diffWarnings.length}
            <div class="diff-warnings">
              <h3>{t('diff.warnings')}</h3>
              {#each diffWarnings as warning}
                <p>{i18n.locale === 'fa' ? warning.messageFa : warning.messageEn}</p>
              {/each}
            </div>
          {/if}
          <div class="hash-row num">
            <span>{t('diff.before')}: {diffPreview.beforeHash.slice(0, 10)}…</span>
            <span>{t('diff.after')}: {diffPreview.afterHash.slice(0, 10)}…</span>
          </div>
          {#if diffMessage}
            <p class="ok-text">{diffMessage}</p>
          {/if}
          {#if diffCommitted}
            <p class="muted small">{t('diff.audit')}</p>
          {/if}
        {/if}
        <div class="modal-actions">
          {#if !diffCommitted && diffPreview}
            <button class="ghost" onclick={() => (showDiff = false)}>{t('common.cancel')}</button>
            <button class="primary" disabled={diffBusy} onclick={applyDiff}>{t('diff.apply')}</button>
          {/if}
          {#if diffCommitted && !diffUndone}
            <button class="primary" disabled={diffBusy} onclick={undoDiff}>{t('diff.undo')}</button>
            <button class="ghost" onclick={() => (showDiff = false)}>{t('diff.close')}</button>
          {/if}
          {#if diffUndone}
            <button class="ghost" disabled={diffBusy} onclick={redoDiff}>{t('diff.redo')}</button>
            <button class="ghost" onclick={() => (showDiff = false)}>{t('diff.close')}</button>
          {/if}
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

  .demo-row {
    margin-top: 18px;
  }

  .diff-modal {
    width: min(720px, 100%);
    max-height: 86vh;
    overflow: auto;
  }

  .diff-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .diff-head p {
    margin: 0;
  }

  .diff-summary {
    margin: 14px 0;
    padding: 10px 12px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--accent-2) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-2) 35%, var(--line));
    line-height: 1.8;
  }

  .diff-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 10px;
  }

  .diff-block {
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--bg);
  }

  .wide-block {
    grid-column: 1 / -1;
  }

  .diff-block h3 {
    margin: 0 0 6px;
    font-size: 12px;
    color: var(--muted);
    font-weight: 600;
  }

  .diff-item {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 7px;
    padding: 4px 0;
    font-size: 13px;
  }

  .atag {
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent);
  }

  .diff-old {
    font-family: var(--font-mono);
    color: var(--danger);
    text-decoration: line-through;
  }

  .diff-new {
    font-family: var(--font-mono);
    color: var(--ok);
  }

  .diff-warnings {
    margin-top: 12px;
    padding: 8px 12px;
    border: 1px solid color-mix(in srgb, var(--warn, #d79b2f) 45%, var(--line));
    border-radius: 8px;
    font-size: 12px;
  }

  .diff-warnings h3 {
    margin: 0 0 4px;
    font-size: 12px;
    color: var(--muted);
  }

  .diff-warnings p {
    margin: 3px 0;
  }

  .hash-row {
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    margin-top: 12px;
    font-size: 11px;
    color: var(--muted);
  }

  .ok-text {
    color: var(--ok);
    margin: 10px 0 0;
  }

  .small {
    font-size: 12px;
    margin: 6px 0 0;
  }
</style>
