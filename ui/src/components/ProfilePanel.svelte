<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, refreshProject, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);

  let report = $state<any>(null);
  let draft = $state<any>({ profiles: [], activeProfileId: '', achievements: [], save: {} });
  let previewDiff = $state<any>(null);
  let issues = $state<any[]>([]);
  let slotPreviews = $state<any[]>([]);
  let toastText = $state<{ fa: string; en: string } | null>(null);
  let exportText = $state('');
  let importMsg = $state('');
  let error = $state('');
  let busy = $state('');

  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    if (e instanceof ApiError) return e.message;
    return e instanceof Error ? e.message : String(e);
  }
  function applyReport(res: any, keepDraft = false) {
    report = res;
    if (!keepDraft) draft = JSON.parse(JSON.stringify(res.config ?? { profiles: [], achievements: [], save: {} }));
    issues = res.issues ?? [];
    slotPreviews = res.slotPreviews ?? [];
  }
  async function loadAll() {
    const pid = editor.projectId;
    if (!pid) return;
    try { applyReport(await api.profilesSaves(pid)); error = ''; } catch (e) { error = errText(e); }
  }
  async function doPreview() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'preview'; error = '';
    try {
      const res = await api.profilesSavesPreview(pid, { profileSaveConfig: draft });
      previewDiff = res.preview?.diff ?? null;
      issues = res.issues ?? [];
      slotPreviews = res.slotPreviews ?? slotPreviews;
      toastText = res.toastFa ? { fa: res.toastFa, en: res.toastEn ?? res.toastFa } : null;
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doApply() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'apply'; error = '';
    try {
      const res = await api.profilesSavesApply(pid, { profileSaveConfig: draft, confirmed: true });
      previewDiff = res.outcome?.diff ?? null;
      applyReport(res.report ?? {});
      await refreshProject();
      toast(t('profile.applied'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  async function doUndo() {
    const pid = editor.projectId; if (!pid) return;
    busy = 'undo';
    try {
      await api.undo(pid);
      await refreshProject();
      await loadAll();
      toast(t('profile.undone'), 'ok');
    } catch (e) { error = errText(e); } finally { busy = ''; }
  }
  function loadPreset(p: any) {
    draft = JSON.parse(JSON.stringify(p.config));
    previewDiff = null; issues = []; error = '';
  }
  function addProfile() {
    const n = (draft.profiles?.length ?? 0) + 1;
    const id = `player-${n}`;
    draft = { ...draft, profiles: [...(draft.profiles ?? []), { id, name: loc('بازیکن', 'Player'), avatar: 'fox', color: '#4f9be8', locale: i18n.locale, settings: { graphicsPreset: 'balanced', masterVolume: 0.8, musicVolume: 0.8, sfxVolume: 0.8, reducedMotion: false, subtitles: true, colorFilter: 'off' } }], activeProfileId: draft.activeProfileId || id };
  }
  function removeProfile(i: number) {
    const arr = [...(draft.profiles ?? [])]; arr.splice(i, 1);
    let active = draft.activeProfileId;
    if (!arr.some((p) => p.id === active)) active = arr[0]?.id ?? '';
    draft = { ...draft, profiles: arr, activeProfileId: active };
  }
  function addAchievement() {
    const n = (draft.achievements?.length ?? 0) + 1;
    draft = { ...draft, achievements: [...(draft.achievements ?? []), { id: `achievement-${n}`, nameFa: 'دستاورد تازه', nameEn: 'New achievement', descriptionFa: 'شرح کوتاه دستاورد.', descriptionEn: 'Short achievement description.', icon: 'star', triggerKind: 'manual', triggerKey: '', threshold: 1, hidden: false }] };
  }
  function removeAchievement(i: number) {
    const arr = [...(draft.achievements ?? [])]; arr.splice(i, 1); draft = { ...draft, achievements: arr };
  }
  async function testUnlock(id: string) {
    const pid = editor.projectId; if (!pid) return;
    try {
      const res = await api.profileTestUnlock(pid, { achievementId: id });
      toastText = { fa: res.toastFa, en: res.toastEn };
    } catch (e) { error = errText(e); }
  }
  async function doExport() {
    const pid = editor.projectId; if (!pid) return;
    try {
      const res = await api.profileExport(pid);
      exportText = res.text ?? '';
      importMsg = '';
    } catch (e) { error = errText(e); }
  }
  async function doImport() {
    const pid = editor.projectId; if (!pid) return;
    try {
      const res = await api.profileImport(pid, { text: exportText });
      importMsg = loc(res.messageFa, res.messageEn);
    } catch (e) { error = errText(e); }
  }

  onMount(() => { void loadAll(); });
</script>

<div class="profile-panel" data-profile-panel>
  <div class="head">
    <div><h3>{t('profile.title')}</h3><p class="muted tiny">{t('profile.intro')}</p></div>
    <button class="mini" onclick={loadAll} disabled={busy !== ''}>{t('common.refresh')}</button>
  </div>
  {#if error}<p class="warn-line" data-profile-error>{error}</p>{/if}
  <section class="box" data-profile-presets>
    <strong class="tiny">{t('profile.presets')}</strong>
    <div class="chips">
      {#each report?.presets ?? [] as p}
        <button class="mini" data-profile-preset={p.id} title={loc(p.descriptionFa, p.descriptionEn)} onclick={() => loadPreset(p)}>{loc(p.nameFa, p.nameEn)}</button>
      {/each}
    </div>
    <p class="muted tiny" data-profile-privacy>{loc(report?.privacy?.noteFa ?? '', report?.privacy?.noteEn ?? '')}</p>
  </section>

  <section class="box" data-profile-list>
    <div class="row"><strong class="tiny">{t('profile.profiles')}</strong><button class="mini" data-profile-add onclick={addProfile}>{t('profile.addProfile')}</button></div>
    {#each draft.profiles ?? [] as p, i}
      <div class="item" data-profile-card={p.id}>
        <div class="row">
          <span class="avatar" style={`background:${p.color}`} aria-hidden="true">{p.avatar === 'fox' ? '🦊' : p.avatar === 'robot' ? '🤖' : p.avatar === 'star' ? '⭐' : p.avatar === 'rocket' ? '🚀' : '🐱'}</span>
          <strong class="tiny">{p.name}</strong>
          <button class="mini" class:primary={draft.activeProfileId === p.id} data-profile-active={p.id} onclick={() => (draft.activeProfileId = p.id)}>{draft.activeProfileId === p.id ? t('profile.active') : t('profile.switch')}</button>
          <button class="mini" onclick={() => removeProfile(i)} aria-label={t('common.delete')}>×</button>
        </div>
        <div class="grid2">
          <label>{t('profile.name')}<input data-profile-name value={p.name} onchange={(e) => (draft.profiles[i].name = e.currentTarget.value)} /></label>
          <label>{t('profile.avatar')}
            <select data-profile-avatar value={p.avatar} onchange={(e) => (draft.profiles[i].avatar = e.currentTarget.value)}>
              {#each report?.avatars ?? ['fox', 'robot', 'star', 'rocket', 'cat'] as a}<option value={a}>{t(`profile.avatar.${a}` as TextKey)}</option>{/each}
            </select>
          </label>
          <label>{t('profile.language')}
            <select data-profile-locale value={p.locale} onchange={(e) => (draft.profiles[i].locale = e.currentTarget.value)}>
              <option value="fa">فارسی</option><option value="en">English</option>
            </select>
          </label>
          <label>{t('profile.color')}<input type="color" data-profile-color value={p.color} oninput={(e) => (draft.profiles[i].color = e.currentTarget.value)} /></label>
          <label>{t('profile.graphics')}
            <select data-profile-preset-quality value={p.settings?.graphicsPreset ?? 'balanced'} onchange={(e) => (draft.profiles[i].settings.graphicsPreset = e.currentTarget.value)}>
              <option value="weak">{t('profile.graphics.weak')}</option><option value="balanced">{t('profile.graphics.balanced')}</option><option value="ultra">{t('profile.graphics.ultra')}</option>
            </select>
          </label>
          <label>{t('profile.colorFilter')}
            <select data-profile-filter value={p.settings?.colorFilter ?? 'off'} onchange={(e) => (draft.profiles[i].settings.colorFilter = e.currentTarget.value)}>
              {#each report?.colorFilters ?? ['off', 'deuteranopia', 'protanopia', 'tritanopia'] as f}<option value={f}>{t(`profile.filter.${f}` as TextKey)}</option>{/each}
            </select>
          </label>
          <label>{t('profile.master')}<input type="range" min="0" max="1" step="0.05" data-profile-master value={p.settings?.masterVolume ?? 0.8} oninput={(e) => (draft.profiles[i].settings.masterVolume = Number(e.currentTarget.value))} /></label>
          <label>{t('profile.sfx')}<input type="range" min="0" max="1" step="0.05" data-profile-sfx value={p.settings?.sfxVolume ?? 0.8} oninput={(e) => (draft.profiles[i].settings.sfxVolume = Number(e.currentTarget.value))} /></label>
        </div>
        <div class="chips">
          <label class="check"><input type="checkbox" data-profile-reduced checked={Boolean(p.settings?.reducedMotion)} onchange={(e) => (draft.profiles[i].settings.reducedMotion = e.currentTarget.checked)} /><span>{t('profile.reducedMotion')}</span></label>
          <label class="check"><input type="checkbox" data-profile-subtitles checked={p.settings?.subtitles ?? true} onchange={(e) => (draft.profiles[i].settings.subtitles = e.currentTarget.checked)} /><span>{t('profile.subtitles')}</span></label>
        </div>
      </div>
    {/each}
  </section>

  <section class="box" data-profile-slots>
    <div class="row">
      <strong class="tiny">{t('profile.slots')}</strong>
      <span class="pill">{t('profile.saveVersion')} {localizedNumber(report?.saveVersion ?? 2)} · {t('profile.backups')} {localizedNumber(draft.save?.backupRotation ?? 2)}</span>
    </div>
    <div class="slots">
      {#each slotPreviews as s}
        <div class="slot-card" data-profile-slot={s.slot}>
          <div class="thumb" style={`background:${s.thumbnailColor ?? '#4f9be8'}`} aria-hidden="true">{localizedNumber(s.slot)}</div>
          <div class="tiny">{t('profile.slot')} {localizedNumber(s.slot)}</div>
          <div class="muted tiny">{s.status === 'empty' ? t('profile.slotEmpty') : t('profile.slotSaved')}</div>
        </div>
      {/each}
    </div>
    <div class="grid2">
      <label>{t('profile.slotCount')}<input type="number" min="1" max="8" data-profile-slot-count value={draft.save?.slots ?? 3} onchange={(e) => (draft.save = { ...draft.save, slots: Number(e.currentTarget.value) })} /></label>
      <label>{t('profile.backupRotation')}<input type="number" min="1" max="5" data-profile-backup-rotation value={draft.save?.backupRotation ?? 2} onchange={(e) => (draft.save = { ...draft.save, backupRotation: Number(e.currentTarget.value) })} /></label>
    </div>
    <p class="muted tiny">{t('profile.safeSave')}</p>
  </section>

  <section class="box" data-profile-achievements>
    <div class="row"><strong class="tiny">{t('profile.achievements')}</strong><button class="mini" data-profile-add-ach onclick={addAchievement}>{t('profile.addAchievement')}</button></div>
    {#each draft.achievements ?? [] as a, i}
      <div class="item" data-profile-ach={a.id}>
        <div class="row">
          <strong class="tiny">{a.nameEn}</strong>
          <button class="mini" data-profile-test-unlock={a.id} onclick={() => testUnlock(a.id)}>{t('profile.testUnlock')}</button>
          <button class="mini" onclick={() => removeAchievement(i)} aria-label={t('common.delete')}>×</button>
        </div>
        <div class="grid2">
          <label>{t('profile.nameFa')}<input data-profile-ach-fa value={a.nameFa} onchange={(e) => (draft.achievements[i].nameFa = e.currentTarget.value)} /></label>
          <label>{t('profile.nameEn')}<input data-profile-ach-en value={a.nameEn} onchange={(e) => (draft.achievements[i].nameEn = e.currentTarget.value)} /></label>
          <label>{t('profile.trigger')}
            <select data-profile-ach-kind value={a.triggerKind} onchange={(e) => (draft.achievements[i].triggerKind = e.currentTarget.value)}>
              {#each report?.triggerKinds ?? ['score', 'variable', 'graph_event', 'manual'] as k}<option value={k}>{t(`profile.trigger.${k}` as TextKey)}</option>{/each}
            </select>
          </label>
          <label>{t('profile.triggerKey')}<input data-profile-ach-key value={a.triggerKey ?? ''} onchange={(e) => (draft.achievements[i].triggerKey = e.currentTarget.value)} /></label>
          <label>{t('profile.threshold')}<input type="number" min="0" step="1" data-profile-ach-threshold value={a.threshold} onchange={(e) => (draft.achievements[i].threshold = Number(e.currentTarget.value))} /></label>
        </div>
      </div>
    {/each}
  </section>

  {#if toastText || report?.toastFa}
    <div class="toast-banner" data-profile-toast role="status">
      <strong class="tiny">{t('profile.toast')}</strong>
      <p class="tiny">{loc(toastText?.fa ?? report?.toastFa ?? '', toastText?.en ?? report?.toastEn ?? '')}</p>
    </div>
  {/if}

  <div class="actions">
    <button class="mini" data-profile-preview disabled={busy !== ''} onclick={doPreview}>{t('profile.preview')}</button>
    <button class="mini primary" data-profile-apply disabled={busy !== ''} onclick={doApply}>{t('profile.apply')}</button>
    <button class="mini" data-profile-undo disabled={busy !== ''} onclick={doUndo}>{t('common.undo')}</button>
  </div>

  {#if previewDiff}
    <section class="box" data-profile-diff>
      <strong class="tiny">{t('profile.diff')}</strong>
      {#each (i18n.locale === 'fa' ? previewDiff.humanFa ?? [] : previewDiff.humanEn ?? []) as line}<p class="tiny">{line}</p>{/each}
    </section>
  {/if}

  <section class="box" data-profile-file>
    <strong class="tiny">{t('profile.file')}</strong>
    <div class="actions">
      <button class="mini" data-profile-export onclick={doExport}>{t('profile.export')}</button>
      <button class="mini" data-profile-import onclick={doImport}>{t('profile.import')}</button>
    </div>
    <textarea data-profile-export-text rows="3" readonly value={exportText}></textarea>
    {#if importMsg}<p class="ok-line tiny" data-profile-import-msg>{importMsg}</p>{/if}
  </section>

  {#if issues.length}
    <section class="box" data-profile-issues>
      <strong class="tiny">{t('profile.checks')}</strong>
      {#each issues as issue}<p class={issue.severity === 'error' ? 'warn-line' : 'muted tiny'} data-profile-issue={issue.code}>{loc(issue.messageFa, issue.messageEn)}</p>{/each}
    </section>
  {/if}
</div>

<style>
  .profile-panel { display: flex; flex-direction: column; gap: 8px; padding: 10px; overflow: auto; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .head h3 { margin: 0 0 2px; font-size: 14px; }
  .box { border: 1px solid var(--border); border-radius: 8px; padding: 8px; display: flex; flex-direction: column; gap: 6px; background: var(--panel-2); }
  .item { border: 1px dashed var(--border); border-radius: 6px; padding: 6px; display: flex; flex-direction: column; gap: 5px; }
  .grid2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 8px; }
  label { display: flex; flex-direction: column; gap: 2px; font-size: 11px; color: var(--muted); min-width: 0; }
  label.check { flex-direction: row; align-items: center; gap: 5px; color: var(--text); }
  select, input, textarea { width: 100%; min-width: 0; font-size: 11px; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; }
  .row { display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .avatar { width: 22px; height: 22px; border-radius: 50%; display: inline-flex; align-items: center; justify-content: center; font-size: 13px; }
  .pill { border-radius: 999px; padding: 1px 7px; font-size: 10px; border: 1px solid var(--border); }
  .slots { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .slot-card { border: 1px solid var(--border); border-radius: 6px; padding: 5px; display: flex; flex-direction: column; gap: 2px; align-items: center; text-align: center; }
  .thumb { width: 100%; height: 34px; border-radius: 4px; display: flex; align-items: center; justify-content: center; color: #fff; font-size: 11px; }
  .toast-banner { border: 1px solid #3a7bd5; background: rgba(30, 60, 110, 0.35); border-radius: 8px; padding: 8px; }
  .toast-banner p { margin: 2px 0 0; }
  .actions { display: flex; gap: 6px; }
  @media (max-width: 520px) { .grid2 { grid-template-columns: 1fr; } .slots { grid-template-columns: repeat(2, 1fr); } }
</style>
