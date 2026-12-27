<script lang="ts">
  import {
    editor,
    activeScene,
    select,
    renameNode,
    setVisible,
    setLocked,
    reparentNode,
    addEntity,
    deleteSelected,
    duplicateSelected
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { Node } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  let search = $state('');
  let addOpen = $state(false);
  let editingId = $state<string | null>(null);
  let nameDraft = $state('');
  let dragId = $state<string | null>(null);
  let dragTarget = $state<string | null>(null);

  type Row = { node: Node; depth: number };
  const rows = $derived.by<Row[]>(() => {
    if (!scene) return [];
    const nodes = scene.nodes;
    const ids = new Set(nodes.map((n) => n.id));
    const children = new Map<string | null, Node[]>();
    for (const n of nodes) {
      const parent = n.parentId && ids.has(n.parentId) ? n.parentId : null;
      if (!children.has(parent)) children.set(parent, []);
      children.get(parent)!.push(n);
    }
    for (const list of children.values()) list.sort((a, b) => a.name.localeCompare(b.name));
    const q = search.trim().toLowerCase();
    const matches = (n: Node) => {
      if (!q) return true;
      if (n.name.toLowerCase().includes(q) || n.kind.toLowerCase().includes(q)) return true;
      if (n.tags.some((t) => t.toLowerCase().includes(q))) return true;
      return n.components.some((c) => {
        if (c.type.toLowerCase().includes(q)) return true;
        const text = JSON.stringify(c).toLowerCase();
        return text.includes(q);
      });
    };
    const out: Row[] = [];
    const walk = (parent: string | null, depth: number) => {
      for (const n of children.get(parent) ?? []) {
        if (matches(n)) out.push({ node: n, depth });
        walk(n.id, depth + 1);
      }
    };
    walk(null, 0);
    if (q) {
      const seen = new Set(out.map((r) => r.node.id));
      for (const n of nodes) {
        if (!seen.has(n.id) && matches(n)) {
          out.push({ node: n, depth: 0 });
        }
      }
    }
    return out;
  });

  function colorTag(node: Node): string {
    const tag = node.tags.find((t) => t.startsWith('color:'));
    return tag ? tag.slice(6) : '';
  }

  function startRename(node: Node) {
    editingId = node.id;
    nameDraft = node.name;
  }

  function commitRename(node: Node) {
    const value = nameDraft.trim();
    editingId = null;
    if (value && value !== node.name) renameNode(node.id, value);
  }

  function onDragStart(e: DragEvent, id: string) {
    dragId = id;
    e.dataTransfer?.setData('text/plain', id);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }

  function onDrop(e: DragEvent, parentId: string | null) {
    e.preventDefault();
    e.stopPropagation();
    const id = e.dataTransfer?.getData('text/plain') || dragId;
    dragId = null;
    dragTarget = null;
    if (!id || id === parentId) return;
    reparentNode(id, parentId);
  }

  const addOptions = ['box', 'sphere', 'light', 'camera', 'character', 'trigger', 'group'] as const;
  const addLabel: Record<string, TextKey> = {
    box: 'editor.addBox',
    sphere: 'editor.addSphere',
    light: 'editor.addLight',
    camera: 'editor.addCamera',
    character: 'editor.addCharacter',
    trigger: 'editor.addTrigger',
    group: 'editor.addEntity'
  };

  async function chooseAdd(kind: string) {
    addOpen = false;
    await addEntity(kind);
  }

  function focusInput(node: HTMLInputElement) {
    node.focus();
    node.select();
  }
</script>

<div class="panel-body hierarchy">
  <div class="toolbar">
    <input
      class="search"
      type="search"
      placeholder={t('editor.searchEntities')}
      bind:value={search}
      aria-label={t('editor.searchEntities')}
    />
    <div class="add-wrap">
      <button class="primary mini" onclick={() => (addOpen = !addOpen)} aria-expanded={addOpen}>
        + {t('editor.add')}
      </button>
      {#if addOpen}
        <div class="menu" role="menu">
          {#each addOptions as kind}
            <button role="menuitem" onclick={() => chooseAdd(kind)}>{t(addLabel[kind])}</button>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="toolbar second">
    <button class="mini" onclick={duplicateSelected} disabled={editor.selectedIds.length === 0}>
      {t('common.duplicate')}
    </button>
    <button class="mini danger" onclick={deleteSelected} disabled={editor.selectedIds.length === 0}>
      {t('common.delete')}
    </button>
    <span class="count num muted">{localizedNumber(scene?.nodes.length ?? 0)}</span>
  </div>

  <div
    class="tree"
    role="tree"
    aria-label={t('editor.hierarchy')}
    ondragover={(e) => e.preventDefault()}
    ondrop={(e) => onDrop(e, null)}
  >
    {#if rows.length === 0}
      <p class="muted small empty-tree">{t('editor.sceneEmptyHierarchy')}</p>
    {/if}
    {#each rows as row (row.node.id)}
      {@const n = row.node}
      <div
        class="tree-row"
        class:selected={editor.selectedIds.includes(n.id)}
        class:drag-over={dragTarget === n.id}
        class:hidden-node={!n.visible}
        style={`--depth: ${row.depth}`}
        role="treeitem"
        aria-selected={editor.selectedIds.includes(n.id)}
        tabindex="0"
        draggable="true"
        ondragstart={(e) => onDragStart(e, n.id)}
        ondragover={(e) => {
          e.preventDefault();
          dragTarget = n.id;
        }}
        ondragleave={() => {
          if (dragTarget === n.id) dragTarget = null;
        }}
        ondrop={(e) => onDrop(e, n.id)}
        onclick={(e) => select(n.id, e.ctrlKey || e.metaKey)}
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            select(n.id, e.ctrlKey || e.metaKey);
          }
          if (e.key === 'F2') startRename(n);
        }}
      >
        <span class="kind-dot" data-kind={n.kind} aria-hidden="true"></span>
        {#if editingId === n.id}
          <input
            class="rename-input"
            bind:value={nameDraft}
            onblur={() => commitRename(n)}
            onkeydown={(e) => {
              if (e.key === 'Enter') commitRename(n);
              if (e.key === 'Escape') editingId = null;
            }}
            use:focusInput
            aria-label={t('editor.rename')}
          />
        {:else}
          {#if colorTag(n)}<span class="color-dot" style={`background:${colorTag(n) === 'red' ? '#ff5d6c' : colorTag(n) === 'orange' ? '#ff8a3d' : colorTag(n) === 'green' ? '#5fd38d' : colorTag(n) === 'blue' ? '#5aa9ff' : '#c77dff'}`}></span>{/if}
          <span class="name" ondblclick={() => startRename(n)} title={n.name}>{n.name}</span>
        {/if}
        <span class="row-actions">
          <button
            class="icon-btn"
            aria-label={n.visible ? t('editor.hide') : t('editor.show')}
            title={n.visible ? t('editor.hide') : t('editor.show')}
            onclick={(e) => {
              e.stopPropagation();
              setVisible(n.id, !n.visible);
            }}
          >
            {n.visible ? '◉' : '○'}
          </button>
          <button
            class="icon-btn"
            aria-label={n.locked ? t('editor.unlock') : t('editor.lock')}
            title={n.locked ? t('editor.unlock') : t('editor.lock')}
            onclick={(e) => {
              e.stopPropagation();
              setLocked(n.id, !n.locked);
            }}
          >
            {n.locked ? '▣' : '▢'}
          </button>
        </span>
      </div>
    {/each}
  </div>
  <p class="hint muted small">{t('editor.reparentHint')}</p>
</div>
