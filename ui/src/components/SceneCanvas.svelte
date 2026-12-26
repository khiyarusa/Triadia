<script lang="ts">
  import { onMount } from 'svelte';
  import {
    editor,
    activeScene,
    select,
    setTransform
  } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { Node } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const scene = $derived(activeScene());
  let canvasEl = $state<HTMLCanvasElement | null>(null);
  let wrapEl = $state<HTMLDivElement | null>(null);
  let zoom = $state(26);
  let panX = $state(0);
  let panY = $state(0);
  let hoverId = $state<string | null>(null);
  let dragInfo = $state<{ id: string; x: number; z: number } | null>(null);
  let scale = 26;
  let boxes: { id: string; x: number; y: number; w: number; h: number }[] = [];

  function cssVar(name: string, fallback: string): string {
    if (!wrapEl) return fallback;
    const v = getComputedStyle(wrapEl).getPropertyValue(name).trim();
    return v || fallback;
  }

  function meshSize(node: Node): { x: number; y: number; z: number; shape: string } {
    const mesh = node.components.find((c) => c.type === 'mesh') as Record<string, unknown> | undefined;
    const s = (mesh?.shape as Record<string, unknown> | undefined) ?? null;
    if (!s) return { x: 0.8, y: 0.8, z: 0.8, shape: 'dot' };
    const kind = String(s.kind ?? 'box');
    if (kind === 'sphere') {
      const r = Number(s.radius ?? 0.5);
      return { x: r * 2, y: r * 2, z: r * 2, shape: kind };
    }
    if (kind === 'cylinder' || kind === 'cone') {
      const r = Number(s.radius ?? 0.5);
      return { x: r * 2, y: Number(s.height ?? 2), z: r * 2, shape: kind };
    }
    if (kind === 'capsule') {
      const r = Number(s.radius ?? 0.35);
      return { x: r * 2, y: Number(s.height ?? 1.6), z: r * 2, shape: kind };
    }
    const size = Array.isArray(s.size) ? (s.size as number[]) : [1, 1, 1];
    return { x: Number(size[0] ?? 1), y: Number(size[1] ?? 1), z: Number(size[2] ?? 1), shape: kind };
  }

  function materialColor(node: Node): string {
    const mat = node.components.find((c) => c.type === 'material') as Record<string, unknown> | undefined;
    if (mat && typeof mat.color === 'string') return mat.color;
    if (node.kind === 'light') return '#ffd166';
    if (node.kind === 'camera') return '#4dd4c6';
    return '#7ec8e3';
  }

  function draw() {
    const canvas = canvasEl;
    const wrap = wrapEl;
    if (!canvas || !wrap) return;
    const rect = wrap.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));
    if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
      canvas.width = Math.floor(w * dpr);
      canvas.height = Math.floor(h * dpr);
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const bg = cssVar('--bg', '#0f131a');
    const line = cssVar('--line', '#2a3344');
    const text = cssVar('--text', '#eef2f8');
    const muted = cssVar('--muted', '#98a4b8');
    const accent = cssVar('--accent', '#ff8a3d');
    const accent2 = cssVar('--accent-2', '#4dd4c6');
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, w, h);

    // gradient sky wash
    const grad = ctx.createLinearGradient(0, 0, 0, h);
    grad.addColorStop(0, editor.theme === 'dark' ? 'rgba(77,212,198,0.07)' : 'rgba(13,148,136,0.06)');
    grad.addColorStop(1, 'rgba(0,0,0,0)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    scale = zoom;
    const cx = w / 2 + panX;
    const cy = h / 2 + panY;
    const iso = editor.viewMode === 'iso';
    const project2d = (x: number, y: number, z: number): [number, number] => {
      if (editor.viewMode === 'top') {
        return [cx + x * scale, cy + z * scale];
      }
      const sx = (x - z) * 0.866 * scale;
      const sy = (x + z) * 0.5 * scale - y * 0.72 * scale;
      return [cx + sx, cy + sy];
    };

    // ground grid
    ctx.strokeStyle = line;
    ctx.lineWidth = 1;
    ctx.globalAlpha = 0.55;
    const extent = 20;
    const step = 1;
    if (editor.viewMode === 'top') {
      for (let i = -extent; i <= extent; i += step * 2) {
        const [x1, y1] = project2d(i, 0, -extent);
        const [x2, y2] = project2d(i, 0, extent);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
        const [x3, y3] = project2d(-extent, 0, i);
        const [x4, y4] = project2d(extent, 0, i);
        ctx.beginPath();
        ctx.moveTo(x3, y3);
        ctx.lineTo(x4, y4);
        ctx.stroke();
      }
    } else {
      for (let i = -extent; i <= extent; i += step * 2) {
        let [x1, y1] = project2d(i, 0, -extent);
        let [x2, y2] = project2d(i, 0, extent);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
        [x1, y1] = project2d(-extent, 0, i);
        [x2, y2] = project2d(extent, 0, i);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }
    }
    ctx.globalAlpha = 1;

    // origin axes
    const [ox, oy] = project2d(0, 0, 0);
    ctx.strokeStyle = accent;
    ctx.globalAlpha = 0.8;
    const [ax, ay] = project2d(2, 0, 0);
    ctx.beginPath();
    ctx.moveTo(ox, oy);
    ctx.lineTo(ax, ay);
    ctx.stroke();
    ctx.strokeStyle = accent2;
    const [bx, by] = project2d(0, 2, 0);
    ctx.beginPath();
    ctx.moveTo(ox, oy);
    ctx.lineTo(bx, by);
    ctx.stroke();
    ctx.globalAlpha = 1;
    ctx.fillStyle = muted;
    ctx.font = '11px Vazirmatn, sans-serif';
    ctx.textAlign = 'left';
    ctx.fillText('X', ax + 4, ay + 4);
    ctx.fillText('Y', bx + 4, by + 4);

    if (!scene) {
      boxes = [];
      return;
    }
    const sorted = [...scene.nodes].sort((a, b) => {
      const ya = a.transform.position[1];
      const yb = b.transform.position[1];
      return ya - yb;
    });
    boxes = [];
    for (const n of sorted) {
      if (!n.visible) continue;
      const pos = n.transform.position;
      const drag = dragInfo && dragInfo.id === n.id ? dragInfo : null;
      const px = drag ? drag.x : pos[0];
      const pz = drag ? drag.z : pos[2];
      const [sx, sy] = project2d(px, pos[1], pz);
      const sz = meshSize(n);
      let bw: number;
      let bh: number;
      if (editor.viewMode === 'top') {
        bw = Math.max(8, sz.x * scale);
        bh = Math.max(8, sz.z * scale);
      } else {
        bw = Math.max(8, (sz.x + sz.z) * 0.62 * scale);
        bh = Math.max(8, (sz.y * 0.8 + (sz.x + sz.z) * 0.25) * scale);
      }
      const x = sx - bw / 2;
      const y = sy - bh / 2;
      const selected = editor.selectedIds.includes(n.id);
      const hovered = hoverId === n.id;
      const color = materialColor(n);
      ctx.globalAlpha = n.locked ? 0.55 : 1;

      // shadow
      if (editor.viewMode !== 'top') {
        const [gx, gy] = project2d(px, 0, pz);
        ctx.fillStyle = 'rgba(0,0,0,0.22)';
        ctx.beginPath();
        ctx.ellipse(gx, gy, Math.max(6, bw * 0.45), Math.max(3, bw * 0.16), 0, 0, Math.PI * 2);
        ctx.fill();
      }

      ctx.fillStyle = color;
      ctx.strokeStyle = selected ? accent : hovered ? accent2 : 'rgba(0,0,0,0.35)';
      ctx.lineWidth = selected ? 2.5 : hovered ? 1.8 : 1;
      ctx.beginPath();
      if (sz.shape === 'sphere' || sz.shape === 'capsule' || sz.shape === 'dot') {
        ctx.ellipse(sx, sy, bw / 2, bh / 2, 0, 0, Math.PI * 2);
      } else if (editor.viewMode === 'top') {
        ctx.roundRect(x, y, bw, bh, 4);
      } else {
        const topY = sy - bh / 2;
        const hw = bw / 2;
        const depth = Math.min(hw * 0.6, bh * 0.5);
        ctx.moveTo(sx, topY - depth * 0.4);
        ctx.lineTo(sx + hw, topY + depth * 0.3);
        ctx.lineTo(sx + hw, topY + depth * 0.3 + bh * 0.7);
        ctx.lineTo(sx, topY + depth * 0.3 + bh * 0.7 + depth * 0.4);
        ctx.lineTo(sx - hw, topY + depth * 0.3 + bh * 0.7);
        ctx.lineTo(sx - hw, topY + depth * 0.3);
        ctx.closePath();
      }
      ctx.fill();
      ctx.stroke();

      if (selected) {
        ctx.strokeStyle = accent;
        ctx.setLineDash([4, 3]);
        ctx.lineWidth = 1.2;
        ctx.strokeRect(x - 5, y - 5, bw + 10, bh + 10);
        ctx.setLineDash([]);
      }

      // label
      ctx.globalAlpha = 1;
      ctx.font = `${selected ? '600 ' : ''}11px Vazirmatn, sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillStyle = selected ? accent : text;
      ctx.fillText(n.name, sx, y - 6);
      if (selected || drag) {
        ctx.fillStyle = muted;
        ctx.fillText(
          `${(drag ? drag.x : pos[0]).toFixed(1)}, ${pos[1].toFixed(1)}, ${(drag ? drag.z : pos[2]).toFixed(1)} ${t('editor.meters')}`,
          sx,
          y + bh + 14
        );
      }
      boxes.push({ id: n.id, x: x - 5, y: y - 16, w: bw + 10, h: bh + 30 });
    }
    // budget text bottom-left
    ctx.textAlign = 'left';
    ctx.fillStyle = muted;
    ctx.font = '11px Vazirmatn, sans-serif';
    ctx.fillText(`${localizedNumber(scene.nodes.length)} ${t('editor.entities')} · ${editor.viewMode === 'top' ? t('editor.canvasTop') : t('editor.canvasIso')}`, 14, h - 14);
  }

  $effect(() => {
    // depend on reactive state
    void editor.project;
    void editor.hash;
    void editor.selectedIds;
    void editor.viewMode;
    void editor.theme;
    void editor.weakUi;
    void hoverId;
    void dragInfo;
    void zoom;
    void panX;
    void panY;
    void scene;
    draw();
  });

  onMount(() => {
    const ro = new ResizeObserver(() => draw());
    if (wrapEl) ro.observe(wrapEl);
    return () => ro.disconnect();
  });

  function hitTest(px: number, py: number): string | null {
    for (let i = boxes.length - 1; i >= 0; i--) {
      const b = boxes[i];
      if (px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h) return b.id;
    }
    return null;
  }

  let pointerState: {
    mode: 'none' | 'pan' | 'drag' | 'click';
    id: string | null;
    startX: number;
    startY: number;
    panX0: number;
    panY0: number;
    pos0: [number, number, number];
    moved: boolean;
  } = {
    mode: 'none',
    id: null,
    startX: 0,
    startY: 0,
    panX0: 0,
    panY0: 0,
    pos0: [0, 0, 0],
    moved: false
  };

  function localPoint(e: PointerEvent | MouseEvent): [number, number] {
    const rect = wrapEl!.getBoundingClientRect();
    return [e.clientX - rect.left, e.clientY - rect.top];
  }

  function onPointerDown(e: PointerEvent) {
    if (!wrapEl) return;
    wrapEl.setPointerCapture(e.pointerId);
    const [px, py] = localPoint(e);
    const hit = hitTest(px, py);
    if (e.button === 1 || e.shiftKey || (!hit && e.button === 0)) {
      pointerState = {
        mode: hit && !e.shiftKey ? 'click' : 'pan',
        id: hit,
        startX: px,
        startY: py,
        panX0: panX,
        panY0: panY,
        pos0: [0, 0, 0],
        moved: false
      };
      return;
    }
    if (!hit) return;
    const node = scene?.nodes.find((n) => n.id === hit);
    if (!node) return;
    if (e.ctrlKey || e.metaKey) {
      select(hit, true);
      pointerState.mode = 'none';
      return;
    }
    select(hit, false);
    if (node.locked) {
      pointerState.mode = 'none';
      return;
    }
    pointerState = {
      mode: 'drag',
      id: hit,
      startX: px,
      startY: py,
      panX0: panX,
      panY0: panY,
      pos0: [...node.transform.position] as [number, number, number],
      moved: false
    };
    dragInfo = { id: hit, x: node.transform.position[0], z: node.transform.position[2] };
  }

  function onPointerMove(e: PointerEvent) {
    if (!wrapEl) return;
    const [px, py] = localPoint(e);
    if (pointerState.mode === 'none') {
      const hit = hitTest(px, py);
      if (hit !== hoverId) hoverId = hit;
      if (wrapEl) wrapEl.style.cursor = hit ? 'pointer' : 'default';
      return;
    }
    const dx = px - pointerState.startX;
    const dy = py - pointerState.startY;
    if (Math.abs(dx) > 2 || Math.abs(dy) > 2) pointerState.moved = true;
    if (pointerState.mode === 'pan') {
      panX = pointerState.panX0 + dx;
      panY = pointerState.panY0 + dy;
      return;
    }
    if (pointerState.mode === 'drag' && pointerState.id) {
      let wx: number;
      let wz: number;
      if (editor.viewMode === 'top') {
        wx = pointerState.pos0[0] + dx / scale;
        wz = pointerState.pos0[2] + dy / scale;
      } else {
        const A = dx / (0.866 * scale);
        const B = dy / (0.5 * scale);
        wx = pointerState.pos0[0] + (A + B) / 2;
        wz = pointerState.pos0[2] + (B - A) / 2;
      }
      const step = e.altKey ? 0.1 : 0.5;
      wx = Math.round(wx / step) * step;
      wz = Math.round(wz / step) * step;
      if (editor.weakUi) {
        // light mode keeps integer-ish grid
      }
      dragInfo = { id: pointerState.id, x: wx, z: wz };
    }
  }

  async function onPointerUp(e: PointerEvent) {
    if (!wrapEl) return;
    if (wrapEl.hasPointerCapture(e.pointerId)) wrapEl.releasePointerCapture(e.pointerId);
    const state = pointerState;
    pointerState = { ...pointerState, mode: 'none', id: null };
    if (state.mode === 'drag' && state.id && dragInfo && state.moved) {
      const node = scene?.nodes.find((n) => n.id === state.id);
      const info = dragInfo;
      dragInfo = null;
      if (node) {
        const next = {
          ...node.transform,
          position: [info.x, node.transform.position[1], info.z] as [number, number, number]
        };
        await setTransform(node.id, next);
      }
    } else {
      dragInfo = null;
      if (state.mode === 'click' && !state.moved) {
        select(state.id, e.ctrlKey || e.metaKey);
      }
    }
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.12 : 0.89;
    zoom = Math.max(10, Math.min(140, zoom * factor));
  }
</script>

<div class="canvas-wrap" bind:this={wrapEl}>
  <canvas
    bind:this={canvasEl}
    aria-label={t('editor.scene')}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={onPointerUp}
    onpointerleave={() => {
      if (pointerState.mode === 'none') hoverId = null;
    }}
    onwheel={onWheel}
  ></canvas>
  <div class="canvas-tools">
    <div class="seg" role="group" aria-label={t('editor.scene')}>
      <button class:active={editor.viewMode === 'iso'} onclick={() => (editor.viewMode = 'iso')}>{t('editor.canvasIso')}</button>
      <button class:active={editor.viewMode === 'top'} onclick={() => (editor.viewMode = 'top')}>{t('editor.canvasTop')}</button>
    </div>
    <div class="seg">
      <button onclick={() => (zoom = Math.max(10, zoom * 0.85))} aria-label={t('editor.zoomOut')}>−</button>
      <span class="num zoom-val">{localizedNumber(Math.round(zoom))}</span>
      <button onclick={() => (zoom = Math.min(140, zoom * 1.18))} aria-label={t('editor.zoomIn')}>+</button>
      <button onclick={() => { zoom = 26; panX = 0; panY = 0; }}>{t('common.reset')}</button>
    </div>
  </div>
  <div class="canvas-hint muted">{t('editor.canvasHint')}</div>
</div>

<style>
  .canvas-wrap {
    position: relative;
    flex: 1;
    min-height: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg);
  }

  canvas {
    display: block;
    width: 100%;
    height: 100%;
    touch-action: none;
    user-select: none;
  }

  .canvas-tools {
    position: absolute;
    top: 10px;
    inset-inline-start: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    pointer-events: auto;
  }

  .seg {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: color-mix(in srgb, var(--bg-elev) 88%, transparent);
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.16);
  }

  .seg button {
    border: 0;
    background: transparent;
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11.5px;
    color: var(--muted);
  }

  .seg button:hover {
    color: var(--text);
    background: var(--bg-soft);
  }

  .seg button.active {
    background: var(--accent);
    color: var(--accent-ink);
    font-weight: 600;
  }

  .zoom-val {
    min-width: 26px;
    text-align: center;
    font-size: 11px;
    color: var(--muted);
  }

  .canvas-hint {
    position: absolute;
    bottom: 10px;
    inset-inline-end: 12px;
    font-size: 11px;
    padding: 3px 9px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--bg-elev) 82%, transparent);
    border: 1px solid var(--line);
    pointer-events: none;
    max-width: 70%;
    text-align: end;
  }
</style>
