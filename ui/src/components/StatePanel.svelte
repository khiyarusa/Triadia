<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { HudWidget, MenusConfig, MenuScreenDef, SaveConfig, VariableDef } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const scene = $derived(activeScene());
  const variables = $derived(project?.stateUi?.variables ?? []);
  const widgets = $derived(project?.stateUi?.hud?.widgets ?? []);
  const menus = $derived(project?.stateUi?.menus ?? null);
  const saveCfg = $derived(project?.stateUi?.save ?? null);

  let kinds = $state<string[]>(['number', 'bool', 'text']);
  let widgetKinds = $state<string[]>(['text', 'bar', 'counter', 'minimap_stub']);
  let anchors = $state<string[]>(['top_left', 'top_center', 'top_right', 'bottom_left', 'bottom_center', 'bottom_right']);
  let menuActions = $state<string[]>([]);
  let defaultMenus = $state<MenusConfig | null>(null);
  let defaultSave = $state<SaveConfig | null>(null);
  let aspect = $state<'wide' | 'tall' | 'classic'>('wide');
  let newName = $state('');
  let newKind = $state<'number' | 'bool' | 'text'>('number');
  let newDefault = $state('0');

  const nodes = $derived(scene?.nodes ?? []);

  onMount(() => {
    void loadLibrary();
  });

  async function loadLibrary() {
    try {
      const res = await fetch('/api/state/library');
      const data = await res.json();
      kinds = data.variableKinds ?? kinds;
      widgetKinds = data.widgetKinds ?? widgetKinds;
      anchors = data.anchors ?? anchors;
      menuActions = data.menuActions ?? [];
      defaultMenus = data.defaultMenus ?? null;
      defaultSave = data.defaultSave ?? null;
    } catch {
      /* defaults remain */
    }
  }

  function newId(prefix: string): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return `${prefix}-${crypto.randomUUID().slice(0, 8)}`;
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
  }
  const formKey = (id: string) => `state-var-form-${id}`;
  const widgetKey = (id: string) => `state-hud-form-${id}`;

  function parseDefault(kind: string, raw: unknown): unknown {
    if (kind === 'number') {
      const n = Number(raw);
      return Number.isFinite(n) ? n : 0;
    }
    if (kind === 'bool') return Boolean(raw);
    return String(raw ?? '');
  }

  async function addVariable() {
    const name = newName.trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name)) {
      toast(i18n.locale === 'fa' ? 'نام متغیر باید انگلیسی و با حرف یا _ شروع بشه.' : 'Variable name must be an ASCII identifier.', 'error');
      return;
    }
    const variable: VariableDef = {
      id: newId('var'),
      name,
      kind: newKind,
      default: parseDefault(newKind, newDefault),
      scope: 'global',
      saveable: true,
      watched: false
    };
    const ok = await runCommands([{ type: 'addVariable', variable }]);
    if (ok) {
      toast(t('state.variableAdded'), 'ok');
      newName = '';
      newDefault = newKind === 'number' ? '0' : newKind === 'bool' ? 'false' : '';
    }
  }

  async function updateVariable(v: VariableDef, patch: Partial<VariableDef>) {
    const next: VariableDef = { ...v, ...patch };
    if (patch.kind) next.default = parseDefault(patch.kind, next.kind === v.kind ? next.default : next.default);
    const ok = await runCommands([{ type: 'updateVariable', variable: next }]);
    if (ok) toast(t('state.variableUpdated'), 'ok');
  }

  async function removeVariable(id: string) {
    const ok = await runCommands([{ type: 'removeVariable', variableId: id }]);
    if (ok) toast(t('state.variableRemoved'), 'ok');
  }

  async function setWidgets(next: HudWidget[]) {
    const ok = await runCommands([{ type: 'setHudConfig', hud: { widgets: next } }]);
    if (ok) toast(t('state.stateUpdated'), 'ok');
  }
  async function addWidget() {
    const w: HudWidget = {
      id: newId('hud'),
      kind: 'text',
      variable: variables[0]?.name ?? '',
      labelFa: 'امتیاز',
      labelEn: 'Score',
      anchor: 'top_left',
      x: 16,
      y: 16,
      width: 220,
      height: 44,
      color: '#ffffff',
      max: 100,
      icon: '',
      visible: true
    };
    await setWidgets([...widgets, w]);
  }
  async function updateWidget(id: string, patch: Partial<HudWidget>) {
    await setWidgets(widgets.map((w) => (w.id === id ? { ...w, ...patch } : w)));
  }
  async function removeWidget(id: string) {
    await setWidgets(widgets.filter((w) => w.id !== id));
  }

  async function setMenusCfg(next: MenusConfig) {
    const ok = await runCommands([{ type: 'setMenus', menus: next }]);
    if (ok) toast(t('state.stateUpdated'), 'ok');
  }
  function editableMenus(): MenusConfig {
    if (menus && menus.screens.length) return JSON.parse(JSON.stringify(menus));
    if (defaultMenus) return JSON.parse(JSON.stringify(defaultMenus));
    return { screens: [], showMainOnStart: false, resumeCountdownSecs: 0, accentColor: '#4fb8ea', backgroundColor: '#101622' };
  }
  async function addDefaultMenus() {
    if (!defaultMenus) return;
    await setMenusCfg(JSON.parse(JSON.stringify(defaultMenus)));
  }
  async function updateScreen(idx: number, patch: Partial<MenuScreenDef>) {
    const next = editableMenus();
    next.screens[idx] = { ...next.screens[idx], ...patch };
    await setMenusCfg(next);
  }
  async function updateButton(si: number, bi: number, patch: Record<string, unknown>) {
    const next = editableMenus();
    next.screens[si].buttons[bi] = { ...next.screens[si].buttons[bi], ...patch };
    await setMenusCfg(next);
  }
  async function addButton(si: number) {
    const next = editableMenus();
    next.screens[si].buttons.push({ id: newId('btn'), labelFa: 'ادامه', labelEn: 'Continue', action: 'resume', args: {} });
    await setMenusCfg(next);
  }
  async function removeButton(si: number, bi: number) {
    const next = editableMenus();
    next.screens[si].buttons.splice(bi, 1);
    await setMenusCfg(next);
  }
  async function moveButton(si: number, bi: number, delta: number) {
    const next = editableMenus();
    const arr = next.screens[si].buttons;
    const to = bi + delta;
    if (to < 0 || to >= arr.length) return;
    [arr[bi], arr[to]] = [arr[to], arr[bi]];
    await setMenusCfg(next);
  }

  async function updateSave(patch: Partial<SaveConfig>) {
    if (!saveCfg) return;
    const ok = await runCommands([{ type: 'setSaveConfig', save: { ...saveCfg, ...patch } }]);
    if (ok) toast(t('state.stateUpdated'), 'ok');
  }
  async function toggleSaveable(nodeId: string, on: boolean) {
    if (!saveCfg) return;
    const set = new Set(saveCfg.saveableEntities);
    if (on) set.add(nodeId);
    else set.delete(nodeId);
    await updateSave({ saveableEntities: Array.from(set).sort() });
  }

  const anchorBase = (anchor: string): { bx: number; by: number } => {
    const bx = anchor.endsWith('right') ? 1 : anchor.includes('center') ? 0.5 : 0;
    const by = anchor.startsWith('bottom') ? 1 : 0;
    return { bx, by };
  };
  function widgetStyle(w: HudWidget): string {
    const { bx, by } = anchorBase(w.anchor);
    const left = ((bx * 1280 + w.x) / 1280) * 100;
    const top = ((by * 720 + w.y) / 720) * 100;
    const width = (w.width / 1280) * 100;
    const height = (w.height / 720) * 100;
    return `left:${left}%;top:${top}%;width:${width}%;height:${height}%;border-color:${w.color || '#ffffff'};`;
  }
  function widgetPreviewText(w: HudWidget): string {
    const v = variables.find((x) => x.name === w.variable);
    const val = v ? v.default : 0;
    const label = i18n.locale === 'fa' ? w.labelFa : w.labelEn;
    const num = typeof val === 'number' ? (i18n.locale === 'fa' ? String(val).replace(/[0-9]/g, (d) => '۰۱۲۳۴۵۶۷۸۹'[Number(d)]) : String(val)) : String(val);
    if (w.kind === 'minimap_stub') return i18n.locale === 'fa' ? 'نقشهٔ کوچک' : 'Minimap stub';
    return `${w.kind === 'counter' && w.icon ? w.icon : ''} ${label}: ${num}`.trim();
  }
  function barPercent(w: HudWidget): number {
    const v = variables.find((x) => x.name === w.variable);
    const val = Number(v?.default ?? 0);
    return Math.max(0, Math.min(100, Math.round((val / Math.max(1, Number(w.max) || 100)) * 100)));
  }
</script>

<div class="panel-body state-panel" data-state-panel>
  <header>
    <h3>{t('state.title')}</h3>
  </header>

  <section class="state-section" data-state-variables>
    <h4>{t('state.variablesTitle')}</h4>
    <p class="muted small">{t('state.variablesHint')}</p>
    {#if variables.length === 0}
      <p class="muted small">{t('state.noVariables')}</p>
    {/if}
    {#each variables as v (v.id)}
      <div class="variable-row" data-variable={v.name}>
        <div class="row-grid">
          <label class="field">
            <span>{t('state.varName')}</span>
            <input type="text" dir="ltr" value={v.name} onchange={(e) => updateVariable(v, { name: e.currentTarget.value.trim() })} />
          </label>
          <label class="field">
            <span>{t('state.varKind')}</span>
            <select value={v.kind} onchange={(e) => updateVariable(v, { kind: e.currentTarget.value as VariableDef['kind'] })}>
              {#each kinds as k}
                <option value={k}>{t(('state.varKind.' + k) as TextKey)}</option>
              {/each}
            </select>
          </label>
          <label class="field">
            <span>{t('state.varDefault')}</span>
            {#if v.kind === 'bool'}
              <input type="checkbox" checked={Boolean(v.default)} onchange={(e) => updateVariable(v, { default: e.currentTarget.checked })} />
            {:else if v.kind === 'number'}
              <input type="number" step="any" value={Number(v.default ?? 0)} onchange={(e) => updateVariable(v, { default: Number(e.currentTarget.value) })} />
            {:else}
              <input type="text" value={String(v.default ?? '')} onchange={(e) => updateVariable(v, { default: e.currentTarget.value })} />
            {/if}
          </label>
          <label class="field">
            <span>{t('state.varScope')}</span>
            <select value={v.scope} onchange={(e) => updateVariable(v, { scope: e.currentTarget.value as 'global' | 'entity' })}>
              <option value="global">{t('state.varScope.global')}</option>
              <option value="entity">{t('state.varScope.entity')}</option>
            </select>
          </label>
        </div>
        {#if v.scope === 'entity'}
          <label class="field">
            <span>{t('state.varEntity')}</span>
            <select value={v.entityId ?? ''} onchange={(e) => updateVariable(v, { entityId: e.currentTarget.value || null })}>
              {#each nodes as n}
                <option value={n.id}>{n.name}</option>
              {/each}
            </select>
          </label>
        {/if}
        <div class="row-checks">
          <label class="check-row"><input type="checkbox" checked={v.saveable !== false} onchange={(e) => updateVariable(v, { saveable: e.currentTarget.checked })} /><span>{t('state.varSaveable')}</span></label>
          <label class="check-row"><input type="checkbox" checked={Boolean(v.watched)} onchange={(e) => updateVariable(v, { watched: e.currentTarget.checked })} /><span>{t('state.varWatched')}</span></label>
          <button class="mini danger" onclick={() => removeVariable(v.id)}>{t('common.delete')}</button>
        </div>
      </div>
    {/each}
    <div class="add-row">
      <input type="text" dir="ltr" placeholder={t('state.varName')} bind:value={newName} />
      <select bind:value={newKind}>
        {#each kinds as k}<option value={k}>{t(('state.varKind.' + k) as TextKey)}</option>{/each}
      </select>
      <input type="text" dir="ltr" placeholder={t('state.varDefault')} bind:value={newDefault} />
      <button class="primary mini" data-add-variable onclick={addVariable}>+ {t('state.addVariable')}</button>
    </div>
  </section>

  <section class="state-section" data-state-hud>
    <h4>{t('state.hudTitle')}</h4>
    <p class="muted small">{t('state.hudHint')}</p>
    <div class="aspect-row">
      <span class="muted small">{t('state.aspect')}</span>
      {#each [['wide', 'state.aspect.wide'], ['tall', 'state.aspect.tall'], ['classic', 'state.aspect.classic']] as [id, label]}
        <button class="mini" class:active={aspect === id} data-aspect={id} onclick={() => (aspect = id as typeof aspect)}>{t(label as TextKey)}</button>
      {/each}
    </div>
    <div class="hud-preview-wrap">
      <div class="hud-preview aspect-{aspect}" data-hud-preview>
        <span class="hud-preview-tag">{t('state.hudPreview')}</span>
        {#each widgets as w (w.id)}
          <div class="hud-box" style={widgetStyle(w)} data-hud-widget-preview={w.kind}>
            {#if w.kind === 'bar'}
              <span class="hud-box-label">{widgetPreviewText(w)}</span>
              <div class="hud-bar"><i style={`width:${barPercent(w)}%`}></i></div>
            {:else if w.kind === 'minimap_stub'}
              <span class="hud-box-label">{widgetPreviewText(w)}</span>
            {:else}
              <span class="hud-box-label">{widgetPreviewText(w)}</span>
            {/if}
          </div>
        {/each}
      </div>
    </div>
    {#if widgets.length === 0}
      <p class="muted small">{t('state.noWidgets')}</p>
    {/if}
    {#each widgets as w (w.id)}
      <div class="widget-row" data-hud-widget={w.id}>
        <div class="row-grid">
          <label class="field">
            <span>{t('state.widgetKind')}</span>
            <select value={w.kind} onchange={(e) => updateWidget(w.id, { kind: e.currentTarget.value })}>
              {#each widgetKinds as k}<option value={k}>{t(('state.widgetKind.' + k) as TextKey)}</option>{/each}
            </select>
          </label>
          {#if w.kind !== 'minimap_stub'}
            <label class="field">
              <span>{t('state.widgetVariable')}</span>
              <select value={w.variable} onchange={(e) => updateWidget(w.id, { variable: e.currentTarget.value })}>
                {#each variables as v}<option value={v.name}>{v.name}</option>{/each}
              </select>
            </label>
          {/if}
          <label class="field">
            <span>{t('state.widgetAnchor')}</span>
            <select value={w.anchor} onchange={(e) => updateWidget(w.id, { anchor: e.currentTarget.value })}>
              {#each anchors as a}<option value={a}>{t(('state.anchor.' + a) as TextKey)}</option>{/each}
            </select>
          </label>
          <label class="field">
            <span>{t('state.widgetLabelFa')}</span>
            <input type="text" value={w.labelFa} onchange={(e) => updateWidget(w.id, { labelFa: e.currentTarget.value })} />
          </label>
          <label class="field">
            <span>{t('state.widgetLabelEn')}</span>
            <input type="text" dir="ltr" value={w.labelEn} onchange={(e) => updateWidget(w.id, { labelEn: e.currentTarget.value })} />
          </label>
          <label class="field"><span>{t('state.widgetX')}</span><input type="number" value={w.x} onchange={(e) => updateWidget(w.id, { x: Number(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('state.widgetY')}</span><input type="number" value={w.y} onchange={(e) => updateWidget(w.id, { y: Number(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('state.widgetWidth')}</span><input type="number" min="1" value={w.width} onchange={(e) => updateWidget(w.id, { width: Number(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('state.widgetHeight')}</span><input type="number" min="1" value={w.height} onchange={(e) => updateWidget(w.id, { height: Number(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('state.widgetIcon')}</span><input type="text" value={w.icon} onchange={(e) => updateWidget(w.id, { icon: e.currentTarget.value })} /></label>
          <label class="field"><span>{t('state.widgetMax')}</span><input type="number" min="1" value={w.max} onchange={(e) => updateWidget(w.id, { max: Number(e.currentTarget.value) })} /></label>
          <label class="field"><span>{t('state.widgetVisible')}</span><input type="checkbox" checked={w.visible !== false} onchange={(e) => updateWidget(w.id, { visible: e.currentTarget.checked })} /></label>
        </div>
        <button class="mini danger" onclick={() => removeWidget(w.id)}>{t('state.removeWidget')}</button>
      </div>
    {/each}
    <button class="primary mini" data-add-widget onclick={addWidget}>+ {t('state.addWidget')}</button>
  </section>

  <section class="state-section" data-state-menus>
    <h4>{t('state.menusTitle')}</h4>
    <p class="muted small">{t('state.menusHint')}</p>
    {#if !menus || menus.screens.length === 0}
      <p class="muted small">{t('state.noMenus')}</p>
      <button class="primary mini" data-add-default-menus onclick={addDefaultMenus}>{t('state.addDefaultMenus')}</button>
    {:else}
      <div class="row-checks">
        <label class="check-row"><input type="checkbox" checked={menus.showMainOnStart} onchange={(e) => setMenusCfg({ ...editableMenus(), showMainOnStart: e.currentTarget.checked })} /><span>{t('state.showMainOnStart')}</span></label>
        <label class="field inline"><span>{t('state.resumeCountdown')}</span><input type="number" min="0" max="10" step="0.5" value={menus.resumeCountdownSecs} onchange={(e) => setMenusCfg({ ...editableMenus(), resumeCountdownSecs: Number(e.currentTarget.value) })} /></label>
      </div>
      <p class="muted tiny">{t('state.pauseHint')}</p>
      {#each menus.screens as s, si (s.id)}
        <div class="menu-screen" data-menu-screen={s.kind}>
          <div class="row-grid">
            <span class="pill">{s.kind}</span>
            <label class="field"><span>{t('state.screenTitleFa')}</span><input type="text" value={s.titleFa} onchange={(e) => updateScreen(si, { titleFa: e.currentTarget.value })} /></label>
            <label class="field"><span>{t('state.screenTitleEn')}</span><input type="text" dir="ltr" value={s.titleEn} onchange={(e) => updateScreen(si, { titleEn: e.currentTarget.value })} /></label>
          </div>
          {#each s.buttons as b, bi (b.id)}
            <div class="menu-button-row">
              <input type="text" value={b.labelFa} placeholder={t('state.buttonLabelFa')} onchange={(e) => updateButton(si, bi, { labelFa: e.currentTarget.value })} />
              <input type="text" dir="ltr" value={b.labelEn} placeholder={t('state.buttonLabelEn')} onchange={(e) => updateButton(si, bi, { labelEn: e.currentTarget.value })} />
              <select value={b.action} onchange={(e) => updateButton(si, bi, { action: e.currentTarget.value })}>
                {#each [...menuActions, 'go_main'] as action}
                  <option value={action}>{t(('state.action.' + action) as TextKey)}</option>
                {/each}
              </select>
              <button class="mini ghost" disabled={bi === 0} title={t('state.moveUp')} onclick={() => moveButton(si, bi, -1)}>↑</button>
              <button class="mini ghost" disabled={bi === s.buttons.length - 1} title={t('state.moveDown')} onclick={() => moveButton(si, bi, 1)}>↓</button>
              <button class="mini danger" onclick={() => removeButton(si, bi)}>×</button>
            </div>
          {/each}
          <button class="ghost mini" onclick={() => addButton(si)}>+ {t('state.addButton')}</button>
        </div>
      {/each}
    {/if}
  </section>

  <section class="state-section" data-state-save>
    <h4>{t('state.saveTitle')}</h4>
    <p class="muted small">{t('state.saveHint')}</p>
    {#if saveCfg}
      <div class="row-checks">
        <label class="check-row"><input type="checkbox" checked={saveCfg.enabled} onchange={(e) => updateSave({ enabled: e.currentTarget.checked })} /><span>{t('state.saveEnabled')}</span></label>
        <label class="check-row"><input type="checkbox" checked={saveCfg.autosave} onchange={(e) => updateSave({ autosave: e.currentTarget.checked })} /><span>{t('state.autosave')}</span></label>
      </div>
      <div class="row-grid">
        <label class="field"><span>{t('state.autosaveInterval')}</span><input type="number" min="1" max="3600" value={saveCfg.autosaveIntervalSecs} onchange={(e) => updateSave({ autosaveIntervalSecs: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('state.saveSlots')}</span><input type="number" min="1" max="8" value={saveCfg.slots} onchange={(e) => updateSave({ slots: Number(e.currentTarget.value) })} /></label>
        <label class="field"><span>{t('state.formatVersion')}</span><input type="number" min="1" max="99" value={saveCfg.formatVersion} onchange={(e) => updateSave({ formatVersion: Number(e.currentTarget.value) })} /></label>
      </div>
      <p class="small">{t('state.saveableEntities')}</p>
      <div class="save-entities">
        {#each nodes as n}
          <label class="check-row">
            <input type="checkbox" checked={saveCfg.saveableEntities.includes(n.id)} onchange={(e) => toggleSaveable(n.id, e.currentTarget.checked)} />
            <span>{n.name}</span>
          </label>
        {/each}
      </div>
      {#if defaultSave && saveCfg.formatVersion !== defaultSave.formatVersion}
        <p class="muted tiny num">format v{localizedNumber(saveCfg.formatVersion)}</p>
      {/if}
    {/if}
  </section>
</div>

<style>
  .state-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 28px; }
  .state-panel h3 { margin: 0; font-size: 1rem; }
  .state-section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .state-section h4 { margin: 0; font-size: 0.88rem; }
  .variable-row, .widget-row, .menu-screen { border: 1px solid var(--line); border-radius: 7px; padding: 7px; display: flex; flex-direction: column; gap: 6px; background: color-mix(in srgb, var(--panel) 72%, transparent); }
  .row-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .row-checks { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.72rem; color: var(--muted); }
  .field.inline { flex-direction: row; align-items: center; gap: 4px; }
  .field input, .field select { width: 100%; }
  .check-row { display: flex; align-items: center; gap: 4px; font-size: 0.76rem; }
  .check-row input { width: auto; }
  .add-row { display: grid; grid-template-columns: 1fr 100px 90px auto; gap: 5px; }
  .add-row input, .add-row select { min-height: 36px; }
  .aspect-row { display: flex; gap: 5px; align-items: center; }
  .aspect-row button.active { border-color: var(--accent); color: var(--accent); }
  .hud-preview-wrap { display: flex; justify-content: center; background: #0b1020; border-radius: 8px; padding: 8px; }
  .hud-preview { position: relative; width: 100%; background: linear-gradient(180deg, #2b4d7a, #7da6c8 60%, #4d8b55); border: 1px solid var(--line); border-radius: 6px; overflow: hidden; }
  .hud-preview.aspect-wide { aspect-ratio: 16 / 9; max-width: 100%; }
  .hud-preview.aspect-tall { aspect-ratio: 9 / 16; width: 170px; }
  .hud-preview.aspect-classic { aspect-ratio: 4 / 3; width: 78%; }
  .hud-preview-tag { position: absolute; bottom: 3px; left: 5px; font-size: 0.55rem; color: rgba(255,255,255,0.6); }
  .hud-box { position: absolute; border: 1px solid rgba(255,255,255,0.8); background: rgba(10,16,28,0.6); border-radius: 3px; display: flex; flex-direction: column; justify-content: center; gap: 2px; padding: 0 4px; min-height: 8px; overflow: hidden; }
  .hud-box-label { font-size: 0.55rem; color: #fff; white-space: nowrap; text-overflow: ellipsis; overflow: hidden; }
  .hud-bar { height: 4px; background: rgba(255,255,255,0.2); border-radius: 99px; overflow: hidden; }
  .hud-bar i { display: block; height: 100%; background: var(--accent); }
  .menu-button-row { display: grid; grid-template-columns: 1fr 1fr 120px 28px 28px 28px; gap: 4px; align-items: center; }
  .save-entities { display: flex; flex-wrap: wrap; gap: 6px 10px; max-height: 130px; overflow: auto; }
  @media (max-width: 620px) { .row-grid, .add-row, .menu-button-row { grid-template-columns: 1fr 1fr; } }
</style>
