<script lang="ts">
  import {
    editor,
    activeScene,
    selectedNode,
    addBehaviorCard,
    removeBehaviorCard
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const behaviors = $derived(editor.project?.behaviors ?? []);
  const scene = $derived(activeScene());
  const kinds = [
    'player_move',
    'collectible',
    'patrol_enemy',
    'moving_platform',
    'goal_win',
    'respawn_fall',
    'checkpoint',
    'day_night_hook'
  ];
  let kind = $state('collectible');
  let targetId = $state('');

  $effect(() => {
    if (!targetId && scene?.nodes.length) targetId = scene.nodes[0].id;
    if (targetId && scene && !scene.nodes.some((n) => n.id === targetId)) targetId = scene.nodes[0]?.id ?? '';
  });

  function nodeName(id: string): string {
    return scene?.nodes.find((n) => n.id === id)?.name ?? id.slice(0, 8);
  }
</script>

<div class="panel-body behaviors">
  <div class="behavior-add">
    <label class="field">
      <span>{t('editor.behaviorKind')}</span>
      <select bind:value={kind}>
        {#each kinds as k}
          <option value={k}>{t(('editor.behavior.' + k) as TextKey)}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      <span>{t('editor.behaviorTarget')}</span>
      <select bind:value={targetId}>
        {#each scene?.nodes ?? [] as n}
          <option value={n.id}>{n.name}</option>
        {/each}
      </select>
    </label>
    <button
      class="primary mini"
      disabled={!targetId}
      onclick={() => addBehaviorCard(kind, targetId)}
    >
      + {t('editor.addBehavior')}
    </button>
  </div>

  {#if behaviors.length === 0}
    <div class="empty-state">
      <p class="muted">{t('editor.behaviorsEmpty')}</p>
    </div>
  {:else}
    {#each behaviors as card (card.id)}
      <article class="behavior-card">
        <div class="behavior-head">
          <span class="pill">{t(('editor.behavior.' + card.cardKind) as TextKey)}</span>
          <button
            class="mini danger"
            onclick={() => removeBehaviorCard(card.id)}
            aria-label={t('editor.removeBehavior')}
          >
            {t('editor.removeBehavior')}
          </button>
        </div>
        <p class="sentence">{i18n.locale === 'fa' ? card.sentenceFa : card.sentenceEn}</p>
        <p class="muted small">
          {t('editor.behaviorTarget')}: {nodeName(card.targetNodeId)}
        </p>
      </article>
    {/each}
  {/if}
  <p class="muted small num">{localizedNumber(behaviors.length)}</p>
</div>
