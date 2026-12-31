<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { openProject, toast } from '../lib/editor.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const loc = (fa: string, en: string) => (i18n.locale === 'fa' ? fa : en);
  const KEY = 'triadia.onboarding.v1';

  let data = $state<any>(null);
  let guide = $state<any>({ version: 1, skipped: false, stepIndex: 0, completed: [] });
  let busy = $state('');
  let error = $state('');

  function persist() {
    if (typeof localStorage !== 'undefined') localStorage.setItem(KEY, JSON.stringify(guide));
  }
  function loadState() {
    if (typeof localStorage === 'undefined') return;
    const raw = localStorage.getItem(KEY);
    if (!raw) return;
    try {
      const parsed = JSON.parse(raw);
      if (parsed?.version === 1) guide = parsed;
    } catch { /* corrupt onboarding guide safely resets */ }
  }
  function complete(id: string) {
    if (!guide.completed.includes(id)) guide.completed = [...guide.completed, id];
    const steps = data?.onboarding?.steps ?? [];
    const next = steps.findIndex((s: any) => !guide.completed.includes(s.id));
    guide.stepIndex = next >= 0 ? next : Math.max(0, steps.length - 1);
    persist();
  }
  function skip() { guide = { ...guide, skipped: true }; persist(); }
  function resume() { guide = { ...guide, skipped: false }; persist(); }
  function reset() { guide = { version: 1, skipped: false, stepIndex: 0, completed: [] }; persist(); }
  async function remix(sample: any) {
    busy = sample.id; error = '';
    const suffix = loc(' من', ' mine');
    try {
      const res = await api.galleryRemix({
        sampleId: sample.id,
        nameFa: `${sample.titleFa}${suffix}`,
        nameEn: `${sample.titleEn}${i18n.locale === 'fa' ? '' : ' mine'}`
      });
      toast(t('gallery.remixed'), 'ok');
      await openProject(res.project.id);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally { busy = ''; }
  }
  onMount(async () => {
    loadState();
    try { data = await api.onboarding(); } catch (e) { error = e instanceof Error ? e.message : String(e); }
  });
  let steps = $derived(data?.onboarding?.steps ?? []);
  let current = $derived(steps[guide.stepIndex] ?? steps[0] ?? null);
  let progress = $derived(steps.length ? Math.round((guide.completed.length / steps.length) * 100) : 0);
</script>

<section class="guide-gallery" data-onboarding-gallery>
  {#if error}<p class="warn-line">{error}</p>{/if}
  <section class="onboard-card" data-onboarding>
    <div class="row">
      <div>
        <h2>{t('onboard.title')}</h2>
        <p class="muted tiny">{t('onboard.localOnly')}</p>
      </div>
      <div class="chips">
        {#if guide.skipped}
          <button class="mini" data-onboarding-resume onclick={resume}>{t('onboard.resume')}</button>
        {:else}
          <button class="mini" data-onboarding-skip onclick={skip}>{t('onboard.skip')}</button>
        {/if}
        <button class="mini" data-onboarding-reset onclick={reset}>{t('onboard.reset')}</button>
      </div>
    </div>
    {#if !guide.skipped && current}
      <div class="progress"><span style={`width:${progress}%`}></span></div>
      <p class="muted tiny" data-onboarding-progress>{t('onboard.stepOf', { current: localizedNumber(guide.stepIndex + 1, 0), total: localizedNumber(steps.length, 0) })} · {localizedNumber(progress, 0)}%</p>
      <div class="step" data-onboarding-step={current.id}>
        <strong>{loc(current.titleFa, current.titleEn)}</strong>
        <p class="tiny">{loc(current.tipFa, current.tipEn)}</p>
        <button class="mini primary" data-onboarding-done={current.id} onclick={() => complete(current.id)}>{t('onboard.done')}</button>
      </div>
      <ol class="step-list">
        {#each steps as s, i}
          <li class:done={guide.completed.includes(s.id)} class:active={i === guide.stepIndex}>
            <span>{localizedNumber(i + 1, 0)}</span>
            <span>{loc(s.titleFa, s.titleEn)}</span>
          </li>
        {/each}
      </ol>
    {:else if guide.skipped}
      <p class="muted tiny" data-onboarding-skipped>{t('onboard.skippedNote')}</p>
    {/if}
  </section>

  <section class="gallery-card" data-gallery>
    <div class="row">
      <div>
        <h2>{t('gallery.title')}</h2>
        <p class="muted tiny">{t('gallery.intro')}</p>
      </div>
      <span class="pill">{localizedNumber(data?.gallery?.length ?? 0, 0)}</span>
    </div>
    <div class="gallery-grid">
      {#each data?.gallery ?? [] as sample}
        <article class="sample" data-gallery-sample={sample.id}>
          <strong>{loc(sample.titleFa, sample.titleEn)}</strong>
          <p class="muted tiny">{loc(sample.descriptionFa, sample.descriptionEn)}</p>
          <p class="tiny">{t('gallery.teaches')}: {loc(sample.teachesFa, sample.teachesEn)}</p>
          <p class="muted tiny licence" data-gallery-licence={sample.id}>{t('gallery.licence')}: {sample.licence}</p>
          <p class="muted tiny">{sample.source} · {loc(sample.weakPresetNoteFa, sample.weakPresetNoteEn)}</p>
          <button class="mini primary" data-gallery-remix={sample.id} disabled={busy !== ''} onclick={() => remix(sample)}>{t('gallery.remix')}</button>
        </article>
      {/each}
    </div>
    <p class="muted tiny">{loc(data?.licenceNoteFa ?? '', data?.licenceNoteEn ?? '')}</p>
  </section>
</section>

<style>
  .guide-gallery { display: grid; grid-template-columns: 1fr 1.4fr; gap: 14px; margin-top: 14px; }
  .onboard-card, .gallery-card { border: 1px solid var(--line); border-radius: var(--radius); background: var(--bg-elev); padding: 14px; display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  h2 { margin: 0; font-size: 16px; }
  .row { display: flex; justify-content: space-between; align-items: flex-start; gap: 8px; }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .progress { height: 7px; border-radius: 99px; background: var(--bg-soft); overflow: hidden; }
  .progress span { display: block; height: 100%; background: var(--accent-2); transition: width 0.25s ease; }
  .step { border: 1px dashed var(--line); border-radius: 8px; padding: 10px; display: flex; flex-direction: column; gap: 5px; align-items: flex-start; }
  .step p { margin: 0; }
  .step-list { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 4px; }
  .step-list li { display: flex; gap: 6px; font-size: 11px; color: var(--muted); }
  .step-list li.active { color: var(--text); font-weight: 500; }
  .step-list li.done { text-decoration: line-through; opacity: 0.7; }
  .pill { border: 1px solid var(--line); border-radius: 99px; padding: 2px 8px; font-size: 11px; }
  .gallery-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .sample { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 4px; background: var(--bg-soft); min-width: 0; }
  .sample p { margin: 0; line-height: 1.55; }
  .sample button { align-self: flex-start; margin-top: 3px; }
  .licence { word-break: break-word; }
  @media (max-width: 900px) { .guide-gallery { grid-template-columns: 1fr; } }
  @media (max-width: 620px) { .gallery-grid { grid-template-columns: 1fr; } }
</style>
