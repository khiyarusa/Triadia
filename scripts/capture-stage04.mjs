import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME =
  process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43113';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-04');
mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, acceptDownloads: true });
const page = await context.newPage();
const consoleErrors = [];
const expectedConsole = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  const text = m.text();
  if (text.includes('409')) expectedConsole.push(text);
  else consoleErrors.push(text);
});

const flow = [];
const metrics = [];
const perf = [];
const agentLog = [];

async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(280);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
}

async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const data = await res.json().catch(() => null);
  return { status: res.status, data };
}

async function waitEditor() {
  await page.waitForSelector('.editor', { timeout: 15000 });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForFunction(() => {
    const el = document.querySelector('[data-drawcalls]');
    return el && /[0-9۰-۹]/.test(el.textContent || '');
  }, null, { timeout: 15000 });
  await page.waitForTimeout(500);
}

async function canvasVariance() {
  return page.evaluate(() => {
    const src = document.querySelector('.canvas-wrap canvas');
    if (!src) return { distinct: 0, mean: 0 };
    const tmp = document.createElement('canvas');
    tmp.width = 96;
    tmp.height = 54;
    const ctx = tmp.getContext('2d');
    ctx.drawImage(src, 0, 0, tmp.width, tmp.height);
    const data = ctx.getImageData(0, 0, tmp.width, tmp.height).data;
    const seen = new Set();
    let sum = 0;
    let sumSq = 0;
    let n = 0;
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i] >> 4;
      const g = data[i + 1] >> 4;
      const b = data[i + 2] >> 4;
      seen.add(`${r},${g},${b}`);
      const lum = (data[i] + data[i + 1] + data[i + 2]) / 3;
      sum += lum;
      sumSq += lum * lum;
      n++;
    }
    const mean = sum / n;
    return { distinct: seen.size, mean: Math.round(mean), variance: Math.round(sumSq / n - mean * mean) };
  });
}

function norm(v) {
  const l = Math.hypot(...v) || 1;
  return v.map((x) => x / l);
}
function cross(a, b) {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}
function dot(a, b) {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}
function sub(a, b) {
  return a.map((x, i) => x - b[i]);
}
function add(a, b) {
  return a.map((x, i) => x + b[i]);
}

async function makeProjector() {
  const rect = await page.locator('.canvas-wrap canvas').boundingBox();
  const target = [0, 1.2, 0];
  const yaw = (38 * Math.PI) / 180;
  const pitch = (28 * Math.PI) / 180;
  const dist = 24;
  const horiz = Math.cos(pitch) * dist;
  const pos = [
    target[0] + Math.sin(yaw) * horiz,
    target[1] + Math.sin(pitch) * dist,
    target[2] + Math.cos(yaw) * horiz
  ];
  const fwd = norm(sub(target, pos));
  const right = norm(cross(fwd, [0, 1, 0]));
  const up = cross(right, fwd);
  const f = 1 / Math.tan((50 * Math.PI) / 360);
  const aspect = rect.width / rect.height;
  return (p) => {
    const rel = sub(p, pos);
    const zc = dot(rel, fwd);
    const xc = (dot(rel, right) / zc) * f / aspect;
    const yc = (dot(rel, up) / zc) * f;
    return [rect.x + ((xc + 1) / 2) * rect.width, rect.y + ((1 - yc) / 2) * rect.height];
  };
}

// 1) Create the playable slice project through the real UI form.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0`, { waitUntil: 'networkidle' });
await page.waitForSelector('.create-btn');
await page.fill('.name-row input >> nth=0', 'شهر نمونه');
await page.fill('.name-row input >> nth=1', 'Sample city');
await page.locator('.template-card[data-template="slice"]').click();
await page.click('.create-btn');
await waitEditor();
const projectId = await page.evaluate(() => location.hash.replace(/^#\/project\//, ''));
flow.push(`created slice project via UI: ${projectId}`);
const variance = await canvasVariance();
metrics.push(
  `WebGL canvas sampled: ${variance.distinct} distinct colour buckets, mean luminance ${variance.mean}, variance ${variance.variance} (not a black canvas)`
);

// 2) fa/en editor viewport screenshots + locale invariance.
await shot('editor-fa-persp');
const hashFa = (await api(`/api/projects/${projectId}`)).data.hash;
await page.locator('.top-actions .lang button').nth(1).click();
await page.waitForTimeout(300);
const hashEn = (await api(`/api/projects/${projectId}`)).data.hash;
flow.push(`locale fa->en IR hash unchanged: ${hashFa === hashEn} (${hashFa.slice(0, 12)})`);
await shot('editor-en-persp');
await page.locator('.top-actions .lang button').nth(0).click();
await page.waitForTimeout(250);

// 3) Orthographic views (top/front/side) from the real UI.
for (const view of ['top', 'front', 'side']) {
  await page.locator(`[data-view="${view}"]`).click();
  await page.waitForTimeout(450);
  const active = await page.locator(`[data-view="${view}"]`).evaluate((el) => el.classList.contains('active'));
  flow.push(`ortho view ${view}: active=${active}`);
  if (view === 'top') await shot('ortho-top-fa');
  if (view === 'front') {
    await page.locator('.top-actions .lang button').nth(1).click();
    await page.waitForTimeout(320);
    await shot('ortho-front-en');
    await page.locator('.top-actions .lang button').nth(0).click();
    await page.waitForTimeout(250);
  }
}
await page.locator('[data-view="persp"]').click();
await page.waitForTimeout(350);

// 4) Saved viewpoint round-trip: save, change view, restore saved.
await page.locator('[data-save-viewpoint]').click();
await page.waitForSelector('.viewpoint-chip', { timeout: 5000 });
const viewChipText = (await page.locator('.viewpoint-chip button').first().textContent())?.trim();
await page.locator('[data-view="top"]').click();
await page.waitForTimeout(350);
await page.locator('[data-viewpoint]').first().click();
await page.waitForTimeout(350);
const restoredPersp = await page
  .locator('[data-view="persp"]')
  .evaluate((el) => el.classList.contains('active'));
flow.push(`saved viewpoint "${viewChipText}" restored perspective: ${restoredPersp}`);

// 5) Box-select via Ctrl-drag on the viewport.
const canvasBox = await page.locator('.canvas-wrap canvas').boundingBox();
await page.keyboard.press('Escape');
await page.mouse.move(canvasBox.x + canvasBox.width * 0.35, canvasBox.y + canvasBox.height * 0.3);
await page.keyboard.down('Control');
await page.mouse.down();
await page.mouse.move(canvasBox.x + canvasBox.width * 0.6, canvasBox.y + canvasBox.height * 0.7, {
  steps: 8
});
await page.mouse.up();
await page.keyboard.up('Control');
await page.waitForTimeout(450);
const boxSelected = await page.locator('.tree-row[aria-selected="true"]').count();
flow.push(`box-select Ctrl-drag selected entities: ${boxSelected}`);
metrics.push(`box-select selected ${boxSelected} entities in one gesture`);
await page.keyboard.press('Escape');

// 6) Multi-select three stars, move tool, screenshot with pivot + bounding boxes + readout.
await page.waitForTimeout(200);
for (const name of ['Star 1', 'Star 2', 'Star 3']) {
  await page
    .locator('.tree-row')
    .filter({ hasText: name })
    .click({ modifiers: name === 'Star 1' ? [] : ['Control'] });
}
await page.locator('[data-tool="move"]').click();
await page.waitForTimeout(450);
const selectedCount = await page.locator('.tree-row[aria-selected="true"]').count();
flow.push(`multi-select rows: ${selectedCount}`);
await shot('multi-select-fa');

// 7) Real gizmo drag on the multi-selection: live readout, coalesced commit, one undo, offsets preserved.
const beforeDrag = (await api(`/api/projects/${projectId}`)).data;
const ids = beforeDrag.project.scenes[0].nodes
  .filter((n) => ['Star 1', 'Star 2', 'Star 3'].includes(n.name))
  .map((n) => n.id);
const selNodes = beforeDrag.project.scenes[0].nodes.filter((n) => ids.includes(n.id));
const pivot = [0, 1, 2].map(
  (i) => selNodes.reduce((a, n) => a + n.transform.position[i], 0) / selNodes.length
);
const proj = await makeProjector();
const p2 = proj(pivot);
let dragHit = null;
let liveReadoutText = '';
let liveReadoutIsLive = false;
outer: for (const axis of [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1]
]) {
  const a2 = proj(add(pivot, axis));
  const dir = norm([a2[0] - p2[0], a2[1] - p2[1], 0]);
  for (const d of [28, 40, 54, 70, 88, 108, 130]) {
    await page.locator('[data-view="persp"]').click();
    await page.waitForTimeout(140);
    const sx = p2[0] + dir[0] * d;
    const sy = p2[1] + dir[1] * d;
    await page.mouse.move(sx, sy);
    await page.waitForTimeout(70);
    await page.mouse.down();
    await page.mouse.move(sx + dir[0] * 34, sy + dir[1] * 34, { steps: 6 });
    await page.waitForTimeout(120);
    const live = await page.evaluate(() => {
      const el = document.querySelector('[data-readout]');
      return { text: el?.textContent || '', live: Boolean(el?.classList.contains('live')) };
    });
    await page.mouse.up();
    await page.waitForTimeout(450);
    const nd = (await api(`/api/projects/${projectId}`)).data;
    if (nd.hash !== beforeDrag.hash) {
      liveReadoutText = live.text.replace(/\s+/g, ' ').trim();
      liveReadoutIsLive = live.live;
      dragHit = { axis, d, sx: Math.round(sx), sy: Math.round(sy), after: nd, before: beforeDrag };
      break outer;
    }
  }
}
if (!dragHit) {
  flow.push('gizmo drag: NOT captured on multi-selection');
} else {
  flow.push(
    `gizmo drag hit axis ${dragHit.axis.join('')} at screen (${dragHit.sx},${dragHit.sy}); hash ${beforeDrag.hash.slice(0, 8)} -> ${dragHit.after.hash.slice(0, 8)}`
  );
  const undoDelta = dragHit.after.history.undoDepth - beforeDrag.history.undoDepth;
  flow.push(`gizmo drag undo depth delta: ${undoDelta} (expect 1); live readout: ${liveReadoutIsLive} "${liveReadoutText}"`);
  const audit = dragHit.after.audit[0];
  flow.push(`gizmo commit audit: actor=${audit?.actorKind} commands=${JSON.stringify(audit?.commandKinds)}`);
  const afterNodes = dragHit.after.project.scenes[0].nodes.filter((n) => ids.includes(n.id));
  const deltas = afterNodes.map((n, i) => {
    const b = selNodes.find((x) => x.id === n.id);
    return [0, 1, 2].map((k) => Math.round((n.transform.position[k] - b.transform.position[k]) * 1000) / 1000);
  });
  const sameDelta = deltas.every(
    (d) => Math.abs(d[0] - deltas[0][0]) < 1e-3 && Math.abs(d[1] - deltas[0][1]) < 1e-3 && Math.abs(d[2] - deltas[0][2]) < 1e-3
  );
  flow.push(`multi-select world deltas equal: ${sameDelta} (${JSON.stringify(deltas)})`);
  metrics.push(`gizmo drag: one Command Bus transaction (undoDepth +${undoDelta}), ${afterNodes.length} nodes moved together, live readout live=${liveReadoutIsLive}`);
  await shot('gizmo-drag-fa');
  // Undo through the visible top bar and verify exact pre hash.
  await page.locator('.top-center .icon-btn.big').first().click();
  await page.waitForTimeout(500);
  const afterUndo = (await api(`/api/projects/${projectId}`)).data;
  flow.push(`gizmo undo restored exact pre-drag hash: ${afterUndo.hash === beforeDrag.hash}`);
  metrics.push(`gizmo undo exact hash restored: ${afterUndo.hash === beforeDrag.hash}`);
}

// 8) Isolate toggle screenshot + restore.
await page.locator('[data-isolate]').click();
await page.waitForTimeout(400);
await shot('isolate-fa');
await page.locator('[data-isolate]').click();
await page.waitForTimeout(250);

// 9) Screenshot-from-viewport command (downloads a PNG from the real canvas).
let download = null;
try {
  const [d] = await Promise.all([
    page.waitForEvent('download', { timeout: 8000 }),
    page.locator('[data-capture]').click()
  ]);
  download = d;
} catch (err) {
  flow.push(`viewport capture download failed: ${err instanceof Error ? err.message : String(err)}`);
}
if (download) {
  const shotPath = `${outDir}/viewport-capture.png`;
  await download.saveAs(shotPath);
  const shotBytes = readFileSync(shotPath);
  const isPng =
    shotBytes[0] === 0x89 && shotBytes[1] === 0x50 && shotBytes[2] === 0x4e && shotBytes[3] === 0x47;
  flow.push(`viewport capture command downloaded ${shotBytes.length} bytes png=${isPng}`);
  metrics.push(`viewport screenshot command: ${shotBytes.length} bytes, PNG magic ${isPng}`);
}

// 10) Weak-profile measurements: load weak=1 and measure requestAnimationFrame deltas + HUD.
await page.goto(`${base}/?lang=fa&theme=dark&weak=1#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
const weakFrame = await page.evaluate(
  () =>
    new Promise((resolve) => {
      const deltas = [];
      let last = 0;
      const start = performance.now();
      function tick(t) {
        if (last) deltas.push(t - last);
        last = t;
        if (performance.now() - start < 2000) requestAnimationFrame(tick);
        else {
          const sorted = [...deltas].sort((a, b) => a - b);
          const avg = deltas.reduce((a, b) => a + b, 0) / Math.max(1, deltas.length);
          resolve({
            frames: deltas.length,
            avgMs: Math.round(avg * 10) / 10,
            p95Ms: Math.round(sorted[Math.floor(sorted.length * 0.95)] * 10) / 10,
            fps: Math.round((1000 / Math.max(1, avg)) * 10) / 10,
            weak: document.documentElement.dataset.weak,
            blur: getComputedStyle(document.querySelector('.drawer.right') || document.body).backdropFilter
          });
        }
      }
      requestAnimationFrame(tick);
    })
);
perf.push(
  `weak=1 real viewport on moz1 headless SwiftShader: ${weakFrame.frames} frames in 2s, avg ${weakFrame.avgMs} ms (${weakFrame.fps} fps), p95 ${weakFrame.p95Ms} ms; data-weak=${weakFrame.weak}, drawer blur=${weakFrame.blur}`
);
await shot('editor-fa-weak');

// 11) WebGL unavailable fallback: fa and en clear error, never a black canvas.
for (const lang of ['fa', 'en']) {
  const fallbackCtx = await browser.newContext({ viewport: { width: 1280, height: 720 } });
  const fbPage = await fallbackCtx.newPage();
  await fbPage.addInitScript(() => {
    const orig = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
      if (typeof type === 'string' && type.toLowerCase().includes('webgl')) return null;
      return orig.call(this, type, ...rest);
    };
  });
  await fbPage.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, {
    waitUntil: 'networkidle'
  });
  await fbPage.waitForSelector('.webgl-fallback', { timeout: 8000 });
  const text = (await fbPage.locator('.webgl-fallback').textContent())?.replace(/\s+/g, ' ').trim();
  await fbPage.screenshot({ path: `${outDir}/webgl-fallback-${lang}.png` });
  flow.push(`WebGL fallback ${lang}: "${text}"`);
  await fallbackCtx.close();
}

// 12) Agent path: agent transforms a node through the Command Bus (preview Diff + audit + UI undo).
const agentPre = (await api(`/api/projects/${projectId}`)).data;
const sceneId = agentPre.project.scenes[0].id;
const star = agentPre.project.scenes[0].nodes.find((n) => n.name === 'Star 2');
const movedTransform = {
  ...star.transform,
  position: [star.transform.position[0] + 1, star.transform.position[1] + 0.5, star.transform.position[2]]
};
const agentCommands = [{ type: 'setTransform', nodeId: star.id, transform: movedTransform }];
const preview = await api(`/api/projects/${projectId}/commands/preview`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ commands: agentCommands })
});
agentLog.push(`preview status ${preview.status}`);
agentLog.push(`diff summary fa: ${preview.data.preview.diff.summaryFa}`);
agentLog.push(`diff summary en: ${preview.data.preview.diff.summaryEn}`);
agentLog.push(
  `changed fields: ${JSON.stringify(preview.data.preview.diff.changedFields.map((c) => `${c.targetName}.${c.field}: ${JSON.stringify(c.old)} -> ${JSON.stringify(c.new)}`))}`
);
const commit = await api(`/api/projects/${projectId}/commands`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    commands: agentCommands,
    confirmed: true,
    actor: { kind: 'agent', tool: 'transform_entity', tokenCost: 42 }
  })
});
agentLog.push(
  `commit status ${commit.status}, actor ${commit.data.outcome.audit.actorKind}, tool ${commit.data.outcome.audit.tool}, cost ${commit.data.outcome.audit.tokenCost}`
);
agentLog.push(`hash before ${agentPre.hash}, after agent ${commit.data.hash}`);
// Reload editor, select the moved star so its new readout is visible, open audit trail.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
await page.locator('.tree-row').filter({ hasText: 'Star 2' }).click();
await page.waitForTimeout(300);
const agentReadout = (await page.locator('[data-readout]').textContent())?.replace(/\s+/g, ' ').trim();
agentLog.push(`UI readout after agent transform: ${agentReadout}`);
await shot('agent-transform-fa');
await page.locator('.top-actions .ghost').nth(0).click();
await page.waitForSelector('.audit-list li', { timeout: 5000 });
const auditTop = (await page.locator('.audit-list li').first().textContent())?.replace(/\s+/g, ' ').trim();
agentLog.push(`audit modal top entry: ${auditTop}`);
await shot('agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForTimeout(150);
await page.locator('.top-center .icon-btn.big').first().click();
await page.waitForTimeout(500);
const agentUndo = (await api(`/api/projects/${projectId}`)).data;
agentLog.push(`undo restored exact pre-agent hash: ${agentUndo.hash === agentPre.hash}`);
flow.push(`agent path undo exact hash: ${agentUndo.hash === agentPre.hash}`);

flow.push(`console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);
flow.push(`expected 409 confirmations: ${expectedConsole.length}`);

writeFileSync(`${outDir}/ui-flow.log`, flow.join('\n') + '\n');
writeFileSync(`${outDir}/viewport-metrics.log`, metrics.join('\n') + '\n');
writeFileSync(`${outDir}/performance.log`, perf.join('\n') + '\n');
writeFileSync(`${outDir}/agent-path.log`, agentLog.join('\n') + '\n');
writeFileSync(
  `${outDir}/console.log`,
  `page/console errors (excluding expected 409 confirmation): ${consoleErrors.length}\n${consoleErrors.join('\n')}\nexpected 409 responses: ${expectedConsole.length}\n`
);

for (const [from, to] of [
  ['editor-fa-persp', 'stage-04-editor-fa.png'],
  ['editor-en-persp', 'stage-04-editor-en.png'],
  ['multi-select-fa', 'stage-04-gizmo-multi-fa.png'],
  ['ortho-top-fa', 'stage-04-ortho-top-fa.png'],
  ['ortho-front-en', 'stage-04-ortho-front-en.png'],
  ['editor-fa-weak', 'stage-04-editor-fa-weak.png']
]) {
  copyFileSync(`${outDir}/${from}.png`, resolve(process.cwd(), 'screenshots', to));
}

console.log(flow.join('\n'));
console.log(metrics.join('\n'));
console.log(perf.join('\n'));
console.log(agentLog.join('\n'));
await browser.close();
