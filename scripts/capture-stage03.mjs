import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME =
  process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43113';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-03');
mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader']
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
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

async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
}

async function waitEditor() {
  await page.waitForSelector('.editor', { timeout: 15000 });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(400);
}

async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const data = await res.json().catch(() => null);
  return { status: res.status, data };
}

// 1) Home screenshots from the real running app.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0`, { waitUntil: 'networkidle' });
await page.waitForSelector('.home-shell');
flow.push(`home title: ${await page.title()}`);
await shot('home-fa-dark');
await page.goto(`${base}/?lang=en&theme=light&weak=0`, { waitUntil: 'networkidle' });
await page.waitForSelector('.home-shell');
await shot('home-en-light');

// 2) Create the playable slice template through the real UI form.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0`, { waitUntil: 'networkidle' });
await page.waitForSelector('.create-btn');
await page.fill('.name-row input >> nth=0', 'شهر نمونه');
await page.fill('.name-row input >> nth=1', 'Sample city');
await page.locator('.template-card[data-template="slice"]').click();
await page.click('.create-btn');
await waitEditor();
const projectId = await page.evaluate(() => location.hash.replace(/^#\/project\//, ''));
flow.push(`created slice project via UI: ${projectId}`);

// Select a star so the inspector shows a real component stack.
await page.locator('.tree-row').filter({ hasText: 'Star 1' }).click();
await page.waitForTimeout(250);

// Layout / canvas share metrics at 1280x720.
const m = await page.evaluate(() => {
  const rect = (sel) => {
    const el = document.querySelector(sel);
    if (!el) return null;
    const b = el.getBoundingClientRect();
    return { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.width), h: Math.round(b.height) };
  };
  const railTexts = Array.from(document.querySelectorAll('.rail-text')).map((el) => {
    const b = el.getBoundingClientRect();
    return { text: el.textContent, w: Math.round(b.width), h: Math.round(b.height) };
  });
  return {
    viewport: { w: innerWidth, h: innerHeight },
    editor: rect('.editor'),
    topbar: rect('.topbar'),
    statusbar: rect('.statusbar'),
    railHierarchy: rect('.rail-hierarchy'),
    railTools: rect('.rail-tools'),
    stage: rect('.stage'),
    drawerLeft: rect('.drawer.left'),
    drawerRight: rect('.drawer.right'),
    canvas: rect('.canvas-wrap canvas'),
    railTexts,
    treeRows: document.querySelectorAll('.tree-row').length,
    behaviorCards: 0
  };
});
const canvasShareW = m.canvas.w / m.viewport.w;
const canvasShareH = m.canvas.h / m.viewport.h;
metrics.push(`viewport ${m.viewport.w}x${m.viewport.h}`);
metrics.push(`topbar ${m.topbar.w}x${m.topbar.h}; statusbar ${m.statusbar.h}px; rails ${m.railHierarchy.w}px / ${m.railTools.w}px`);
metrics.push(`canvas ${m.canvas.w}x${m.canvas.h} => share ${(canvasShareW * 100).toFixed(1)}% width x ${(canvasShareH * 100).toFixed(1)}% height`);
metrics.push(`tree rows ${m.treeRows}; selected inspector groups ${await page.locator('.inspector .group').count()}`);
flow.push(`fa RTL rail geometry: hierarchy x=${m.railHierarchy.x}, tools x=${m.railTools.x}, drawer-left x=${m.drawerLeft.x}, drawer-right x=${m.drawerRight.x}`);
metrics.push(`fa RTL: hierarchy rail at x=${m.railHierarchy.x} (inline-start right), tools rail at x=${m.railTools.x}`);

// 3) fa/en x dark/light editor screenshots.
await shot('editor-fa-dark');
const hashFa = (await api(`/api/projects/${projectId}`)).data.hash;
await page.locator('.top-actions .lang button').nth(1).click();
await page.waitForTimeout(200);
const hashEn = (await api(`/api/projects/${projectId}`)).data.hash;
flow.push(`locale fa->en IR hash unchanged: ${hashFa === hashEn} (${hashFa.slice(0, 12)})`);
metrics.push(`locale switch IR hash unchanged: ${hashFa === hashEn}`);
await shot('editor-en-dark');
await page.locator('.top-actions .ghost').nth(2).click();
await page.waitForTimeout(200);
await shot('editor-en-light');
await page.locator('.top-actions .lang button').nth(0).click();
await page.waitForTimeout(200);
await page.locator('.top-actions .ghost').nth(2).click();
await page.waitForTimeout(200);
await shot('editor-fa-light');

// 4) Collapsed rails (drawer closed, icon rail still visible).
await page.locator('.rail-hierarchy .rail-btn').click();
await page.locator('.rail-tools .rail-btn').nth(0).click();
await page.waitForTimeout(200);
const collapsedLeft = await page.locator('.drawer.left').count();
const collapsedRight = await page.locator('.drawer.right').count();
metrics.push(`collapsed rails: left drawer=${collapsedLeft}, right drawer=${collapsedRight}`);
await shot('editor-fa-collapsed');

// 5) Layout persistence per project: reload keeps drawers closed; reset restores.
await page.reload({ waitUntil: 'networkidle' });
await waitEditor();
const persistedLeft = await page.locator('.drawer.left').count();
flow.push(`layout persisted after reload (left drawer count ${persistedLeft})`);
await page.locator('.link-btn').click();
await page.waitForTimeout(250);
const resetLeft = await page.locator('.drawer.left').count();
flow.push(`reset layout restored drawers (left drawer count ${resetLeft})`);
metrics.push(`layout persistence: after reload left=${persistedLeft}, after reset left=${resetLeft}`);

// 6) Weak mode screenshot + computed blur check.
await page.goto(`${base}/?lang=fa&theme=dark&weak=1#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
const weakInfo = await page.evaluate(() => ({
  weak: document.documentElement.dataset.weak,
  blur: getComputedStyle(document.querySelector('.drawer.right')).backdropFilter
}));
metrics.push(`weak mode: data-weak=${weakInfo.weak}, drawer blur=${weakInfo.blur}`);
await shot('editor-fa-weak');
await page.goto(`${base}/?lang=en&theme=light&weak=1#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
await shot('editor-en-weak');

// 7) Behaviors panel screenshot (fa, dark, non-weak).
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
await page.locator('.rail-tools .rail-btn').nth(2).click();
await page.waitForTimeout(250);
flow.push(`behavior cards visible: ${await page.locator('.behavior-card').count()}`);
await shot('editor-fa-behaviors');

// 8) Confirmation property in the real UI: selecting three nodes + Delete asks
// for confirmation through the Command Bus and leaves IR untouched on cancel.
const beforeConfirm = (await api(`/api/projects/${projectId}`)).data.hash;
if ((await page.locator('.drawer.left').count()) === 0) {
  await page.locator('.rail-hierarchy .rail-btn').click();
  await page.waitForTimeout(150);
}
const rows = page.locator('.tree-row');
await rows.nth(0).click();
await rows.nth(1).click({ modifiers: ['Control'] });
await rows.nth(2).click({ modifiers: ['Control'] });
await page.keyboard.press('Delete');
await page.waitForSelector('.confirm-msg', { timeout: 5000 });
const confirmText = (await page.textContent('.confirm-msg'))?.trim();
flow.push(`delete confirmation shown: ${confirmText}`);
await page.locator('.modal-actions .ghost').click();
await page.waitForTimeout(200);
const afterConfirm = (await api(`/api/projects/${projectId}`)).data.hash;
flow.push(`cancelled delete kept hash: ${beforeConfirm === afterConfirm}`);
metrics.push(`confirmation cancel kept hash: ${beforeConfirm === afterConfirm}`);

// 9) Add entity -> Undo -> Redo in UI.
const beforeRows = await page.locator('.tree-row').count();
await page.locator('.toolbar .add-wrap > button').click();
await page.locator('.menu button').first().click();
await page.waitForTimeout(350);
const addedRows = await page.locator('.tree-row').count();
await page.keyboard.press('Control+z');
await page.waitForTimeout(350);
const undoRows = await page.locator('.tree-row').count();
await page.keyboard.press('Control+Shift+z');
await page.waitForTimeout(350);
const redoRows = await page.locator('.tree-row').count();
flow.push(`add/undo/redo rows: ${beforeRows} -> ${addedRows} -> ${undoRows} -> ${redoRows}`);
metrics.push(`add/undo/redo rows: ${beforeRows} -> ${addedRows} -> ${undoRows} -> ${redoRows}`);

// 10) Agent path through the Command Bus HTTP API on the same project:
// preview Diff, agent actor/tool/cost commit, audit trail visible in UI, UI Undo.
const agentPre = (await api(`/api/projects/${projectId}`)).data;
const sceneId = agentPre.project.scenes[0].id;
const agentCommands = [
  {
    type: 'createNode',
    sceneId,
    node: {
      id: 'n-agent-demo',
      parentId: null,
      name: 'Agent platform',
      transform: { position: [1.5, 0.25, 1.5], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
      kind: 'platform',
      components: [
        { type: 'mesh', shape: { kind: 'box', size: [3, 0.5, 3] } },
        {
          type: 'material',
          color: '#7ec8e3',
          roughness: 0.65,
          metalness: 0.05,
          emissive: '#000000',
          emissiveStrength: 0,
          textureAssetId: null,
          transparency: 0,
          uvScale: 1
        },
        {
          type: 'collider',
          shape: 'box',
          size: [3, 0.5, 3],
          radius: 0.5,
          height: 2,
          trigger: false,
          layer: 'World'
        }
      ],
      visible: true,
      locked: false,
      tags: ['agent']
    }
  }
];
const agentLog = [];
const preview = await api(`/api/projects/${projectId}/commands/preview`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ commands: agentCommands })
});
agentLog.push(`preview status ${preview.status}`);
agentLog.push(`diff summary fa: ${preview.data.preview.diff.summaryFa}`);
agentLog.push(`diff summary en: ${preview.data.preview.diff.summaryEn}`);
agentLog.push(`added nodes: ${JSON.stringify(preview.data.preview.diff.addedNodes)}`);
const commit = await api(`/api/projects/${projectId}/commands`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    commands: agentCommands,
    confirmed: true,
    actor: { kind: 'agent', tool: 'add_platform', tokenCost: 88 }
  })
});
agentLog.push(`commit status ${commit.status}, actor ${commit.data.outcome.audit.actorKind}, tool ${commit.data.outcome.audit.tool}, cost ${commit.data.outcome.audit.tokenCost}`);
const hashAfterAgent = commit.data.hash;
agentLog.push(`hash before ${agentPre.hash}, after agent ${hashAfterAgent}`);
// Reload editor, open audit trail and screenshot it showing the agent entry.
await page.reload({ waitUntil: 'networkidle' });
await waitEditor();
await page.locator('.top-actions .ghost').nth(0).click();
await page.waitForSelector('.audit-list li', { timeout: 5000 });
const auditRows = await page.locator('.audit-list li').count();
const auditText = (await page.locator('.audit-list li').first().textContent())?.trim();
agentLog.push(`audit modal rows ${auditRows}, latest: ${auditText}`);
await shot('agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForTimeout(150);
// Undo via visible top bar button.
await page.locator('.top-center .icon-btn.big').first().click();
await page.waitForTimeout(400);
const afterUndo = (await api(`/api/projects/${projectId}`)).data;
agentLog.push(`undo restored exact pre hash: ${afterUndo.hash === agentPre.hash} (${afterUndo.hash.slice(0, 12)})`);
flow.push(`agent path undo hash equal: ${afterUndo.hash === agentPre.hash}`);

// 11) Weak-profile interactive timing: navigation to interactive editor, 3 runs.
for (let i = 0; i < 3; i++) {
  const started = Date.now();
  await page.goto(`${base}/?lang=fa&theme=dark&weak=1#/project/${projectId}`, {
    waitUntil: 'domcontentloaded'
  });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForFunction(() => document.querySelectorAll('.tree-row').length > 0, null, {
    timeout: 15000
  });
  const elapsed = Date.now() - started;
  perf.push(`run ${i + 1}: ${elapsed} ms (budget < 2000 ms, weak=1)`);
}
const perfAvg = perf
  .map((l) => Number(l.match(/: (\d+) ms/)[1]))
  .reduce((a, b) => a + b, 0) / perf.length;
perf.push(`average: ${Math.round(perfAvg)} ms`);

flow.push(`console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);
flow.push(`expected 409 confirmations: ${expectedConsole.length}`);

writeFileSync(`${outDir}/layout-metrics.log`, metrics.join('\n') + '\n');
writeFileSync(`${outDir}/ui-flow.log`, flow.join('\n') + '\n');
writeFileSync(`${outDir}/performance.log`, perf.join('\n') + '\n');
writeFileSync(`${outDir}/agent-path.log`, agentLog.join('\n') + '\n');
writeFileSync(
  `${outDir}/console.log`,
  `page/console errors (excluding expected 409 confirmation): ${consoleErrors.length}\n${consoleErrors.join('\n')}\nexpected 409 responses: ${expectedConsole.length}\n`
);
console.log(metrics.join('\n'));
console.log(flow.join('\n'));
console.log(perf.join('\n'));
console.log(agentLog.join('\n'));
await browser.close();
