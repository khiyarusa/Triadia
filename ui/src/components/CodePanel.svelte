<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { startPlay, stopPlay } from '../lib/play.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let report = $state<any>(null);
  let draft = $state<{ schemaVersion: number; modules: any[] }>({ schemaVersion: 1, modules: [] });
  let activeId = $state('');
  let source = $state('');
  let preview = $state<any>(null);
  let issues = $state<any[]>([]);
  let analysis = $state<any>(null);
  let error = $state('');
  let busy = $state('');
  let suggestions = $state<string[]>([]);
  let testResult = $state<any>(null);
  let snippetNote = $state('');
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  let overlayEl = $state<HTMLPreElement | null>(null);
  let gutterEl = $state<HTMLDivElement | null>(null);

  let activeModule = $derived(draft.modules.find((m: any) => m.id === activeId) ?? draft.modules[0] ?? null);
  let lines = $derived(source.split('\n'));
  let errorLine = $derived(issues.length > 0 && issues[0]?.line ? Number(issues[0].line) : 0);

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) {
      return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    }
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }

  function syncDraftFromReport(res: any, keepId = '') {
    report = res;
    draft = {
      schemaVersion: res.schemaVersion ?? 1,
      modules: (res.modules ?? []).map((m: any) => ({
        id: m.id,
        nameFa: m.nameFa,
        nameEn: m.nameEn,
        language: m.language ?? 'gdscript-safe-subset',
        source: m.source ?? '',
        enabled: m.enabled !== false,
        history: m.history ?? []
      }))
    };
    const pick = keepId && draft.modules.some((m: any) => m.id === keepId)
      ? keepId
      : draft.modules[0]?.id ?? '';
    activeId = pick;
    const m = draft.modules.find((x: any) => x.id === activeId);
    source = m?.source ?? '';
    analysis = res.modules?.find((x: any) => x.id === activeId)?.analysis ?? null;
    if (res.issues?.length) issues = res.issues;
  }

  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try {
      const res = await api.code(pid);
      syncDraftFromReport(res, activeId);
      error = '';
    } catch (e) {
      error = errText(e);
    }
  }

  onMount(() => void loadAll());
  onDestroy(() => {
    if (previewTimer) clearTimeout(previewTimer);
  });

  $effect(() => {
    const h = editor.hash;
    const pid = editor.projectId;
    void h;
    if (!pid) return;
    void loadAll();
  });

  function syncActiveSource() {
    const m = draft.modules.find((x: any) => x.id === activeId);
    if (m) m.source = source;
  }

  async function runPreview() {
    const pid = editor.projectId;
    if (!pid) return;
    syncActiveSource();
    busy = 'preview';
    try {
      const res = await api.codePreview(pid, { codeConfig: draft });
      preview = res.preview;
      issues = res.issues ?? [];
      const a = (res.analyses ?? []).find((x: any) => x.id === activeId);
      analysis = a?.analysis ?? analysis;
      error = '';
    } catch (e) {
      preview = null;
      if (e instanceof ApiError && e.busError) {
        const be = e.busError as any;
        issues = be.issues?.length ? be.issues : [be];
      } else {
        issues = [];
      }
      error = '';
    } finally {
      busy = '';
    }
  }

  function schedulePreview() {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => void runPreview(), 260);
  }

  function onSourceInput(e: Event) {
    const ta = e.currentTarget as HTMLTextAreaElement;
    source = ta.value;
    syncActiveSource();
    computeSuggestions(ta.value, ta.selectionStart);
    schedulePreview();
  }

  function computeSuggestions(value: string, pos: number) {
    const before = value.slice(0, pos);
    const m = before.match(/[A-Za-z_][A-Za-z0-9_]*$/);
    if (!m) {
      suggestions = [];
      return;
    }
    const prefix = m[0];
    const userFuncs: string[] = (analysis?.functions ?? []).map((f: any) => f.name);
    const pool = [...(report?.apiFunctions ?? []), ...(report?.builtins ?? []), ...userFuncs];
    suggestions = Array.from(new Set(pool as string[]))
      .filter((x) => x.startsWith(prefix) && x !== prefix)
      .slice(0, 8);
  }

  function insertSuggestion(name: string) {
    const ta = document.querySelector('[data-code-textarea]') as HTMLTextAreaElement | null;
    const pos = ta?.selectionStart ?? source.length;
    const before = source.slice(0, pos).replace(/[A-Za-z_][A-Za-z0-9_]*$/, '');
    const after = source.slice(pos);
    const insert = `${name}()`;
    source = before + insert + after;
    syncActiveSource();
    suggestions = [];
    schedulePreview();
    requestAnimationFrame(() => {
      if (ta) {
        ta.focus();
        const at = before.length + insert.length - 1;
        ta.setSelectionRange(at, at);
      }
    });
  }

  function syncScroll(e: Event) {
    const ta = e.currentTarget as HTMLTextAreaElement;
    if (overlayEl) {
      overlayEl.scrollTop = ta.scrollTop;
      overlayEl.scrollLeft = ta.scrollLeft;
    }
    if (gutterEl) gutterEl.scrollTop = ta.scrollTop;
  }

  function esc(s: string): string {
    return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  }
  const KEYWORDS = new Set(['func', 'var', 'if', 'elif', 'else', 'for', 'in', 'range', 'return', 'pass', 'break', 'continue', 'true', 'false', 'null', 'and', 'or', 'not']);
  function highlight(line: string): string {
    let out = '';
    let i = 0;
    while (i < line.length) {
      const rest = line.slice(i);
      const c = line[i];
      if (c === '#') {
        out += `<span class="h-com">${esc(rest)}</span>`;
        break;
      }
      if (c === '"' || c === "'") {
        let j = i + 1;
        while (j < line.length) {
          if (line[j] === '\\') { j += 2; continue; }
          if (line[j] === c) { j += 1; break; }
          j += 1;
        }
        out += `<span class="h-str">${esc(line.slice(i, j))}</span>`;
        i = j;
        continue;
      }
      if (/[A-Za-z_]/.test(c)) {
        let j = i + 1;
        while (j < line.length && /[A-Za-z0-9_]/.test(line[j])) j += 1;
        const word = line.slice(i, j);
        const cls = KEYWORDS.has(word)
          ? 'h-kw'
          : (report?.apiFunctions ?? []).includes(word)
            ? 'h-api'
            : (report?.builtins ?? []).includes(word)
              ? 'h-builtin'
              : (analysis?.functions ?? []).some((f: any) => f.name === word)
                ? 'h-fn'
                : 'h-plain';
        out += `<span class="${cls}">${esc(word)}</span>`;
        i = j;
        continue;
      }
      if (/[0-9]/.test(c)) {
        let j = i + 1;
        while (j < line.length && /[0-9.]/.test(line[j])) j += 1;
        out += `<span class="h-num">${esc(line.slice(i, j))}</span>`;
        i = j;
        continue;
      }
      out += esc(c);
      i += 1;
    }
    return out || ' ';
  }
  function highlightedSource(): string {
    return source.split('\n').map(highlight).join('\n') + '\n';
  }

  function addModule() {
    const n = draft.modules.length + 1;
    let id = `code-${n}`;
    while (draft.modules.some((m: any) => m.id === id)) id = `code-${n}-${Date.now().toString(36).slice(-3)}`;
    const mod = {
      id,
      nameFa: `${t('code.defaultNameFa')} ${localizedNumber(n)}`,
      nameEn: `${t('code.defaultNameEn')} ${localizedNumber(n)}`,
      language: 'gdscript-safe-subset',
      source: t('code.emptyEditor').replace(/\\n/g, '\n'),
      enabled: true,
      history: []
    };
    draft.modules.push(mod);
    activeId = id;
    source = mod.source;
    issues = [];
    preview = null;
    void runPreview();
  }

  function deleteModule() {
    if (!activeModule) return;
    const id = activeModule.id;
    draft.modules = draft.modules.filter((m: any) => m.id !== id);
    activeId = draft.modules[0]?.id ?? '';
    source = draft.modules[0]?.source ?? '';
    issues = [];
    preview = null;
    void runPreview();
  }

  function selectModule(id: string) {
    activeId = id;
    const m = draft.modules.find((x: any) => x.id === id);
    source = m?.source ?? '';
    issues = [];
    preview = null;
    suggestions = [];
    void runPreview();
  }

  function loadSnippet(sn: any) {
    if (!activeModule) {
      const n = (draft.modules.length ?? 0) + 1;
      const id = `code-${n}`;
      const mod = {
        id,
        nameFa: `${t('code.defaultNameFa')} ${localizedNumber(n)}`,
        nameEn: `${t('code.defaultNameEn')} ${localizedNumber(n)}`,
        language: 'gdscript-safe-subset',
        source: sn.source,
        enabled: true,
        history: []
      };
      draft.modules.push(mod);
      activeId = id;
      source = sn.source;
    } else {
      source = sn.source;
      syncActiveSource();
    }
    snippetNote = loc(sn.descriptionFa, sn.descriptionEn);
    issues = [];
    toast(t('code.snippetLoaded', { name: loc(sn.nameFa, sn.nameEn) }), 'ok');
    void runPreview();
  }

  function restoreHistory(h: any) {
    if (!activeModule) return;
    source = h.source;
    syncActiveSource();
    issues = [];
    toast(t('code.restored'), 'info');
    void runPreview();
  }

  async function applyCode() {
    const pid = editor.projectId;
    if (!pid) return;
    syncActiveSource();
    busy = 'apply';
    try {
      await api.codeApply(pid, { codeConfig: draft, confirmed: true });
      preview = null;
      suggestions = [];
      toast(t('code.applied'), 'ok');
      await refreshProject();
      await loadAll();
    } catch (e) {
      if (e instanceof ApiError && e.busError) {
        const be = e.busError as any;
        issues = be.issues?.length ? be.issues : [be];
      }
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function undoCode() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'undo';
    try {
      await api.undo(pid);
      toast(t('code.undone'), 'ok');
      await refreshProject();
      await loadAll();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function testWithGraph() {
    const pid = editor.projectId;
    if (!pid) return;
    busy = 'test';
    try {
      const res = await api.graphSimulate(pid, {});
      testResult = res.summary ?? null;
      error = '';
    } catch (e) {
      error = errText(e);
    } finally {
      busy = '';
    }
  }

  async function togglePlay() {
    if (editor.playRunning) {
      await stopPlay();
      return;
    }
    await startPlay();
  }
</script>

<div class="code-panel" data-code-panel>
  <h3>{t('code.title')}</h3>
  <p class="muted small">{t('code.intro')}</p>
  {#if error}<p class="warn-line" data-code-error>{error}</p>{/if}

  {#if report}
    <section class="box" data-code-modules>
      <div class="head-row">
        <strong class="tiny">{t('code.modules')}</strong>
        <span class="row-actions">
          <button class="mini" data-code-add-module onclick={addModule}>{t('code.addModule')}</button>
          {#if activeModule}
            <button class="mini" data-code-delete-module onclick={deleteModule}>{t('code.deleteModule')}</button>
          {/if}
        </span>
      </div>
      {#if draft.modules.length === 0}
        <p class="muted small" data-code-empty>{t('code.empty')}</p>
      {:else}
        <div class="chips">
          {#each draft.modules as m}
            <button class="mini" class:primary={m.id === activeId} data-code-module={m.id} onclick={() => selectModule(m.id)}>
              {loc(m.nameFa, m.nameEn)}
            </button>
          {/each}
        </div>
        {#if activeModule}
          <div class="row-actions">
            <label class="field-inline tiny">
              <span>{t('code.nameFa')}</span>
              <input value={activeModule.nameFa} data-code-name-fa onchange={(e) => { activeModule.nameFa = e.currentTarget.value; void runPreview(); }} />
            </label>
            <label class="field-inline tiny">
              <span>{t('code.nameEn')}</span>
              <input value={activeModule.nameEn} data-code-name-en onchange={(e) => { activeModule.nameEn = e.currentTarget.value; void runPreview(); }} />
            </label>
            <label class="check tiny">
              <input type="checkbox" data-code-enabled bind:checked={activeModule.enabled} onchange={() => void runPreview()} />
              {t('code.enabled')}
            </label>
            <span class={issues.length === 0 ? 'ok-line' : 'warn-line'} data-code-status={issues.length === 0 ? 'ok' : 'error'}>
              {issues.length === 0 ? t('code.statusOk') : t('code.statusError')}
            </span>
          </div>
        {/if}
      {/if}
    </section>

    <section class="box" data-code-snippets>
      <strong class="tiny">{t('code.snippets')}</strong>
      <div class="chips">
        {#each report.snippets ?? [] as sn}
          <button class="mini" data-code-snippet={sn.id} title={loc(sn.descriptionFa, sn.descriptionEn)} onclick={() => loadSnippet(sn)}>
            {loc(sn.nameFa, sn.nameEn)}
          </button>
        {/each}
      </div>
      {#if snippetNote}<p class="muted tiny" data-code-snippet-note>{snippetNote}</p>{/if}
    </section>

    {#if activeModule}
      <section class="box" data-code-editor>
        <div class="head-row">
          <strong class="tiny">{t('code.editor')}</strong>
          <span class="muted tiny">{t('code.editorHint')}</span>
        </div>
        <div class="editor-wrap" dir="ltr">
          <div class="gutter" bind:this={gutterEl} aria-hidden="true">
            {#each lines as _, idx}
              <div class:err={errorLine === idx + 1}>{idx + 1}</div>
            {/each}
          </div>
          <div class="code-area">
            <pre class="highlight" bind:this={overlayEl} aria-hidden="true">{@html highlightedSource()}</pre>
            <textarea
              class="code-input"
              dir="ltr"
              spellcheck="false"
              autocapitalize="off"
              autocomplete="off"
              data-code-textarea
              data-code-error-line={errorLine || undefined}
              value={source}
              oninput={onSourceInput}
              onscroll={syncScroll}
              onblur={() => (suggestions = [])}
              aria-label={t('code.editor')}
            ></textarea>
          </div>
        </div>
        {#if suggestions.length > 0}
          <div class="suggest" data-code-suggest>
            <span class="muted tiny">{t('code.suggestions')}:</span>
            {#each suggestions as sug}
              <button class="mini tiny-btn" data-code-suggest-item={sug} onmousedown={(e) => { e.preventDefault(); insertSuggestion(sug); }}>
                {sug}
              </button>
            {/each}
          </div>
        {/if}
        {#if issues.length > 0}
          <div class="issues" data-code-issues>
            <strong class="tiny">{t('code.issues')}</strong>
            {#each issues.slice(0, 4) as issue}
              <div class="issue" data-code-issue={issue.code}>
                <span class="warn-line">
                  {#if issue.line}{t('code.line', { n: localizedNumber(issue.line) })} · {/if}
                  {loc(issue.messageFa ?? '', issue.messageEn ?? '')}
                </span>
                {#if issue.hintFa || issue.hintEn}
                  <span class="muted tiny">{t('code.hint')}: {loc(issue.hintFa ?? '', issue.hintEn ?? '')}</span>
                {/if}
              </div>
            {/each}
          </div>
        {:else if preview}
          <p class="ok-line tiny" data-code-valid>{t('code.noIssues')}</p>
        {/if}
        {#if preview?.diff}
          <div class="box" data-code-preview>
            <strong class="tiny">{t('code.preview')}</strong>
            <p class="muted tiny">{loc(preview.diff.summaryFa, preview.diff.summaryEn)}</p>
            {#each (i18n.locale === 'fa' ? preview.diff.humanFa : preview.diff.humanEn ?? []).slice(0, 4) as line}
              <p class="diff-line tiny">{line}</p>
            {/each}
          </div>
        {/if}
        <div class="row-actions">
          <button class="mini primary" data-code-apply disabled={busy === 'apply' || issues.length > 0} onclick={applyCode}>{t('code.apply')}</button>
          <button class="mini" data-code-undo disabled={busy === 'undo'} onclick={undoCode}>{t('code.undo')}</button>
          <button class="mini" data-code-test disabled={busy === 'test'} onclick={testWithGraph}>{t('code.test')}</button>
          <button class="mini" class:primary={editor.playRunning} data-code-play onclick={togglePlay}>
            {editor.playRunning ? t('code.stopPlay') : t('code.play')}
          </button>
        </div>
        {#if testResult}
          <p class="ok-line tiny" data-code-test-result>
            {t('code.testResult', {
              score: localizedNumber(testResult.score ?? 0),
              coins: localizedNumber(testResult.vars?.coins ?? 0),
              won: testResult.won ? t('graph.boolTrue') : t('graph.boolFalse'),
              errors: localizedNumber(testResult.codeErrors?.length ?? 0)
            })}
          </p>
        {/if}
      </section>

      <section class="box" data-code-functions>
        <strong class="tiny">{t('code.functions')}</strong>
        {#if (analysis?.functions ?? []).length === 0}
          <p class="muted tiny">{t('code.noFunctions')}</p>
        {:else}
          <div class="chips">
            {#each analysis.functions as f}
              <span class="pill tiny num" dir="ltr">func {f.name}({f.params.join(', ')}) · {t('code.line', { n: localizedNumber(f.line) })}</span>
            {/each}
          </div>
        {/if}
      </section>

      <section class="box" data-code-history>
        <strong class="tiny">{t('code.history')}</strong>
        {#if (activeModule.history ?? []).length === 0}
          <p class="muted tiny">{t('code.noHistory')}</p>
        {:else}
          {#each activeModule.history as h, idx}
            <div class="history-row" data-code-history-row={idx}>
              <span class="muted tiny">{t('code.line', { n: localizedNumber(h.revision) })} · {h.summaryFa ? loc(h.summaryFa, h.summaryEn) : loc('نسخهٔ قبلی', 'Previous version')}</span>
              <button class="mini" data-code-restore={idx} onclick={() => restoreHistory(h)}>{t('code.restore')}</button>
            </div>
          {/each}
        {/if}
      </section>
    {/if}

    <section class="box" data-code-api>
      <strong class="tiny">{t('code.apiHelp')}</strong>
      {#each report.apiHelp ?? [] as a}
        <div class="api-row" data-code-api-item={a.name}>
          <code dir="ltr">{a.name}({a.args})</code>
          <span class="muted tiny">{loc(a.fa, a.en)}</span>
        </div>
      {/each}
    </section>

    <section class="box" data-code-limits>
      <strong class="tiny">{t('code.limits')}</strong>
      <p class="muted tiny">
        {t('code.limitsBody', {
          modules: localizedNumber(report.limits?.maxModules ?? 0),
          bytes: localizedNumber(report.limits?.maxSourceBytes ?? 0),
          lines: localizedNumber(report.limits?.maxLines ?? 0),
          funcs: localizedNumber(report.limits?.maxFunctions ?? 0),
          span: localizedNumber(report.limits?.maxLoopSpan ?? 0),
          ops: localizedNumber(report.limits?.maxRuntimeOps ?? 0)
        })}
      </p>
      <p class="muted tiny">{t('code.readonlyNote')}</p>
    </section>
  {/if}
</div>

<style>
  .code-panel { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; font-size: 12px; padding: 10px 10px 24px; }
  h3 { margin: 2px 0; font-size: 13px; }
  .box { border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 7px 8px; display: flex; flex-direction: column; gap: 5px; }
  .head-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
  .row-actions { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .chips { display: flex; gap: 4px; flex-wrap: wrap; }
  .tiny-btn { font-size: 9.5px; padding: 2px 6px; }
  .tiny { font-size: 9.5px; }
  .field-inline { display: inline-flex; align-items: center; gap: 4px; }
  .field-inline input { width: 78px; font-size: 10px; padding: 2px 4px; }
  .editor-wrap { display: flex; border: 1px solid rgba(255,255,255,0.12); border-radius: 8px; background: #0d1118; overflow: hidden; height: 250px; direction: ltr; }
  .gutter { width: 30px; flex: 0 0 30px; overflow: hidden; background: #0a0e14; color: #5f6c80; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; line-height: 1.5; padding: 8px 0; text-align: right; user-select: none; }
  .gutter div { padding: 0 5px 0 0; }
  .gutter div.err { background: rgba(255,90,90,0.22); color: #ff9a9a; font-weight: 700; }
  .code-area { position: relative; flex: 1; min-width: 0; }
  .highlight, .code-input { position: absolute; inset: 0; margin: 0; padding: 8px 9px; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 11px; line-height: 1.5; white-space: pre; tab-size: 4; border: 0; outline: none; overflow: auto; }
  .highlight { pointer-events: none; background: transparent; color: #dbe4f0; overflow: hidden; }
  .code-input { background: transparent; color: transparent; caret-color: #ffffff; resize: none; -webkit-text-fill-color: transparent; }
  .code-input::selection { background: rgba(77,212,198,0.35); }
  :global(.h-kw) { color: #ff7aa2; font-weight: 600; }
  :global(.h-api) { color: #4dd4c6; font-weight: 600; }
  :global(.h-builtin) { color: #9bd65b; }
  :global(.h-fn) { color: #ffd166; }
  :global(.h-str) { color: #f0b978; }
  :global(.h-num) { color: #b69cff; }
  :global(.h-com) { color: #6d7b90; font-style: italic; }
  .suggest { display: flex; gap: 4px; flex-wrap: wrap; align-items: center; border: 1px solid rgba(77,212,198,0.3); border-radius: 6px; padding: 4px 6px; }
  .issues { display: flex; flex-direction: column; gap: 4px; }
  .issue { border: 1px solid rgba(255,183,3,0.35); border-radius: 6px; padding: 4px 6px; display: flex; flex-direction: column; gap: 2px; }
  .history-row { display: flex; align-items: center; justify-content: space-between; gap: 6px; border-top: 1px solid rgba(255,255,255,0.06); padding-top: 4px; }
  .api-row { display: flex; flex-direction: column; gap: 1px; border-top: 1px solid rgba(255,255,255,0.06); padding-top: 3px; }
  code { color: #4dd4c6; font-size: 10px; }
  .ok-line { color: #4dd4c6; margin: 1px 0; font-size: 10.5px; }
  .warn-line { color: #ffb703; margin: 1px 0; font-size: 10.5px; line-height: 1.45; word-break: break-word; }
  .diff-line { margin: 0; color: #4dd4c6; }
  .pill { border: 1px solid rgba(255,255,255,0.14); border-radius: 999px; padding: 1px 6px; font-size: 9px; }
  .check { display: inline-flex; align-items: center; gap: 4px; }
</style>
