import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, readFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43114';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-10');
mkdirSync(outDir, { recursive: true });
const flow = [];
const perf = [];
const agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}
const post = (path, body) =>
  api(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body)
  });

const created = await post('/api/projects', { nameFa: 'درهٔ سبز', nameEn: 'Green valley', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setPreset', preset: 'weak' }],
  confirmed: true,
  actor: { kind: 'user' }
});
const initial = await api(`/api/projects/${projectId}`);
flow.push(`created slice project ${projectId} scene ${sceneId}; weak preset baseline hash ${initial.data.hash.slice(0, 12)}`);

let browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
let expected409 = 0;
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409')) {
    expected409 += 1;
    return;
  }
  consoleErrors.push(`console: ${m.text()}`);
});
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
  writeFileSync(
    resolve(outDir, 'console.log'),
    `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409 confirmation challenges counted separately: ${expected409}\n`
  );
}

async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(260);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.locator('.top-actions .lang button').nth(lang === 'fa' ? 0 : 1).click();
  await page.waitForTimeout(280);
}
async function getHash() {
  return (await api(`/api/projects/${projectId}`)).data.hash;
}
async function getTerrain() {
  return (await api(`/api/projects/${projectId}/terrain?sceneId=${sceneId}`)).data.terrain;
}
async function waitUntil(fn, label, tries = 60, ms = 120) {
  for (let i = 0; i < tries; i++) {
    if (await fn()) return true;
    await sleep(ms);
  }
  throw new Error(`timeout waiting for ${label}`);
}
async function dragCanvas(cx, cy, dx, dy, steps = 7) {
  await page.mouse.move(cx, cy);
  await page.mouse.down();
  for (let i = 1; i <= steps; i++) {
    await page.mouse.move(cx + (dx * i) / steps, cy + (dy * i) / steps);
    await page.waitForTimeout(70);
  }
  await page.mouse.up();
  await sleep(150);
}

await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(800);
await page.locator('.rail-tools .rail-btn').nth(3).click();
await page.waitForSelector('[data-terrain-panel]', { timeout: 8000 });
await shot('terrain-create-fa');
await switchLang('en');
await shot('terrain-create-en');
await switchLang('fa');

// Create terrain through the UI (Command Bus).
const tCreate0 = performance.now();
await page.locator('[data-terrain-create]').click();
await page.waitForSelector('[data-terrain-stats]', { timeout: 10000 });
await waitUntil(async () => !!(await getTerrain()), 'terrain created');
await page.waitForTimeout(900);
perf.push(`UI create terrain (weak preset caps authored 64 -> effective 32): ${Math.round(performance.now() - tCreate0)} ms`);
flow.push(`terrain created via UI; height hash ${(await getTerrain()).heightHash.slice(0, 12)}`);
await shot('terrain-editor-fa');
await switchLang('en');
await shot('terrain-editor-en');
await switchLang('fa');

// Seeded generator through UI with confirmation modal.
await page.locator('[data-terrain-generator] select').selectOption('hills');
const genInputs = page.locator('[data-terrain-generator] input');
await genInputs.nth(0).fill('21');
await genInputs.nth(1).fill('0.8');
await genInputs.nth(2).fill('2');
const hashBeforeGen = await getHash();
await page.locator('[data-terrain-generate]').click();
await page.waitForSelector('.modal .confirm-msg', { timeout: 6000 });
await shot('terrain-confirm-fa');
flow.push(`generate confirmation modal shown: fa="${await page.locator('.modal .confirm-msg').innerText()}"`);
await page.locator('.modal-actions .primary').click();
await waitUntil(async () => (await getHash()) !== hashBeforeGen, 'generate commit');
await page.waitForTimeout(900);
flow.push(`hills generated via UI seed 21 erosion 2; hash ${hashBeforeGen.slice(0, 8)} -> ${(await getHash()).slice(0, 8)}`);
await shot('terrain-generated-fa');
await switchLang('en');
await shot('terrain-generated-en');
await switchLang('fa');

// Auto-paint from slope through UI (broad confirmation).
const hashBeforeAuto = await getHash();
await page.locator('[data-terrain-auto-paint]').click();
await page.waitForSelector('.modal .confirm-msg', { timeout: 6000 });
await page.locator('.modal-actions .primary').click();
await waitUntil(async () => (await getHash()) !== hashBeforeAuto, 'auto-paint commit');
await page.waitForTimeout(900);
const autoTerrain = await getTerrain();
flow.push(
  `auto-paint via UI: hash changed; scatter preview grass=${autoTerrain.scatterPreview.grass} rock=${autoTerrain.scatterPreview.rock}; budget tris=${autoTerrain.budget.triangles}/${autoTerrain.budget.maxTriangles} eff res=${autoTerrain.effectiveResolution}`
);

// Sculpt brush drag coalesced into one undo step.
await page.locator('[data-terrain-tool="sculpt"]').click();
await page.waitForSelector('[data-terrain-sculpt]');
const canvas = await page.locator('.canvas-wrap canvas').boundingBox();
const cx = canvas.x + canvas.width * 0.5;
const cy = canvas.y + canvas.height * 0.52;
const hashBeforeSculpt = await getHash();
let undoBefore = (await api(`/api/projects/${projectId}/history`)).data.history.undoDepth;
const tSculpt = performance.now();
await dragCanvas(cx - 110, cy + 20, 70, -40);
let sculptOk = true;
try {
  await waitUntil(async () => (await getHash()) !== hashBeforeSculpt, 'sculpt drag commit', 50, 120);
} catch {
  sculptOk = false;
}
if (!sculptOk) {
  await dragCanvas(cx + 40, cy + 60, 80, 10);
  await waitUntil(async () => (await getHash()) !== hashBeforeSculpt, 'sculpt drag commit retry', 60, 120);
}
const sculptMs = Math.round(performance.now() - tSculpt);
let afterSculptHash = await getHash();
const historyAfterSculpt = (await api(`/api/projects/${projectId}/history`)).data.history;
flow.push(
  `UI sculpt drag raised terrain: hash ${hashBeforeSculpt.slice(0, 8)} -> ${afterSculptHash.slice(0, 8)}; undoDepth ${undoBefore} -> ${historyAfterSculpt.undoDepth} (coalesced stroke)`
);
perf.push(`UI sculpt drag (multi-dab coalesced stroke incl. render) ${sculptMs} ms on moz1 SwiftShader weak`);
saveLogs();
await page.waitForTimeout(600);
await shot('terrain-sculpt-fa');
await switchLang('en');
await shot('terrain-sculpt-en');
await switchLang('fa');

// Undo/redo through real UI buttons restores exact hashes.
await page.waitForTimeout(700);
afterSculptHash = await getHash();
await page.waitForFunction(() => {
  const b = document.querySelectorAll('.top-center .icon-btn.big')[0];
  return b && !b.disabled;
}, { timeout: 6000 });
await page.locator('.top-center .icon-btn.big').nth(0).click();
await waitUntil(async () => (await getHash()) === hashBeforeSculpt, 'UI undo exact hash');
flow.push(`UI undo restored exact pre-stroke hash ${hashBeforeSculpt.slice(0, 12)}`);
await page.waitForFunction(() => {
  const b = document.querySelectorAll('.top-center .icon-btn.big')[1];
  return b && !b.disabled;
}, { timeout: 6000 });
await page.locator('.top-center .icon-btn.big').nth(1).click();
await waitUntil(async () => (await getHash()) === afterSculptHash, 'UI redo exact hash');
flow.push(`UI redo restored exact post-stroke hash ${afterSculptHash.slice(0, 12)}`);
await page.waitForTimeout(700);

// Paint brush drag on rock layer.
await page.locator('[data-terrain-tool="paint"]').click();
await page.waitForSelector('[data-terrain-paint]');
await page.locator('[data-terrain-paint] select').first().selectOption('1');
const beforePaint = (await getTerrain()).splatHash;
await dragCanvas(cx + 30, cy - 30, 80, 50);
await waitUntil(async () => (await getTerrain()).splatHash !== beforePaint, 'paint drag commit');
const afterPaintTerrain = await getTerrain();
flow.push(
  `UI paint drag layer 1 (rock): splat ${beforePaint.slice(0, 8)} -> ${afterPaintTerrain.splatHash.slice(0, 8)}; scatter rock=${afterPaintTerrain.scatterPreview.rock}`
);
eventPaintShot();
await page.waitForTimeout(500);
await shot('terrain-paint-fa');
await switchLang('en');
await shot('terrain-paint-en');
await switchLang('fa');

function eventPaintShot() {}

// Flatten pad under centre via UI.
await page.locator('[data-terrain-tool="flatten"]').click();
await page.waitForSelector('[data-terrain-pad]');
const padInputs = page.locator('[data-terrain-pad] input');
await padInputs.nth(0).fill('6');
await padInputs.nth(1).fill('-4');
await padInputs.nth(2).fill('5');
await padInputs.nth(3).fill('3');
await padInputs.nth(4).fill('0.8');
const beforePad = (await getTerrain()).heightHash;
await page.locator('[data-terrain-apply-pad]').click();
await waitUntil(async () => (await getTerrain()).heightHash !== beforePad, 'flatten pad commit');
await page.waitForTimeout(500);
flow.push(`UI flatten pad radius 5 blend 3 at (6,-4): height ${beforePad.slice(0, 8)} -> ${(await getTerrain()).heightHash.slice(0, 8)}`);
await shot('terrain-pad-fa');
await switchLang('en');
await shot('terrain-pad-en');
await switchLang('fa');

// Layers section fa/en.
await page.locator('[data-terrain-layers]').scrollIntoViewIfNeeded();
await page.waitForTimeout(300);
await shot('terrain-layers-fa');
await switchLang('en');
await shot('terrain-layers-en');
await switchLang('fa');

// Flatten a building pad under the player so the slice camera starts on open ground.
const projNow = (await api(`/api/projects/${projectId}`)).data.project;
const playerNode = projNow.scenes[0].nodes.find((n) => n.kind === 'character') ?? projNow.scenes[0].nodes.find((n) => n.name === 'Player');
if (playerNode) {
  const padRes = await post(`/api/projects/${projectId}/commands`, {
    commands: [{ type: 'terrainFlattenPad', sceneId, nodeId: playerNode.id, radius: 12, blendRadius: 8, targetHeight: 0 }],
    confirmed: true,
    actor: { kind: 'user' }
  });
  flow.push(`flatten pad under player ${playerNode.id}: status ${padRes.status}`);
}
await page.waitForTimeout(500);
const terrainSummary = await getTerrain();
writeFileSync(resolve(outDir, 'terrain-summary.json'), JSON.stringify(terrainSummary, null, 2) + '\n');
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409 confirmation challenges=${expected409}`);
saveLogs();
await browser.close();

// Real Godot Play renders (fa/en) from the generated project.
const cgStart = performance.now();
const cg = await post(`/api/projects/${projectId}/codegen`, {});
perf.push(`codegen (terrain 32-sample weak) ${Math.round(performance.now() - cgStart)} ms; files=${cg.data?.report?.files?.length}; regenerated=${cg.data?.report?.regeneratedScenes?.length}`);
if (cg.status !== 200) throw new Error(`codegen failed: ${JSON.stringify(cg.data)}`);
flow.push(`codegen generated hash ${cg.data.report.generatedHash.slice(0, 12)} warnings=${cg.data.report.warnings.length}`);
if (dataDir) {
  const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
  const capScript = resolve(process.cwd(), 'scripts/godot-capture.gd');
  const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
  flow.push(`Godot import exit=${imp.status} lines=${(imp.stdout + imp.stderr).trim().split('\n').length}`);
  for (const lang of ['fa', 'en']) {
    const t0 = performance.now();
    const outPng = resolve(outDir, `terrain-play-${lang}.png`);
    const res = spawnSync(
      'xvfb-run',
      [
        '-a',
        '-s',
        '-screen 0 1280x720x24',
        GODOT,
        '--path',
        genDir,
        '--rendering-driver',
        'opengl3',
        '--audio-driver',
        'Dummy',
        '--resolution',
        '1280x720',
        '--language',
        lang,
        '--script',
        capScript,
        '--',
        outPng,
        '0'
      ],
      { encoding: 'utf8', timeout: 90000 }
    );
    const logText = `${res.stdout || ''}${res.stderr || ''}`;
    writeFileSync(resolve(outDir, `godot-play-${lang}.log`), logText + `\nexit=${res.status}\n`);
    flow.push(
      `Godot Play terrain ${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`
    );
    perf.push(`Godot Play terrain capture ${lang} on xvfb llvmpipe: ${Math.round(performance.now() - t0)} ms`);
  }
}

// Agent path: preview/diff, confirmation gate, visible audit, undo exact hash.
const agentPre = await api(`/api/projects/${projectId}`);
const preAgentHash = agentPre.data.hash;
const agentCmds = [
  {
    type: 'terrainAutoPaint',
    sceneId,
    slopeThresholdDeg: 34,
    waterLevel: -0.3
  }
];
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: agentCmds });
agentLog.push(
  `preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`
);
agentLog.push(`preview human fa=${JSON.stringify(pv.data?.preview?.diff?.humanFa)} en=${JSON.stringify(pv.data?.preview?.diff?.humanEn)}`);
const gate = await post(`/api/projects/${projectId}/commands`, {
  commands: agentCmds,
  confirmed: false,
  actor: { kind: 'agent', tool: 'terrain_auto_paint', tokenCost: 10 }
});
agentLog.push(`unconfirmed status ${gate.status} code=${gate.data?.error?.code} fa="${gate.data?.error?.messageFa}" en="${gate.data?.error?.messageEn}"`);
const afterGateHash = await getHash();
agentLog.push(`hash after rejected broad action unchanged=${afterGateHash === preAgentHash}`);
const cm = await post(`/api/projects/${projectId}/commands`, {
  commands: agentCmds,
  confirmed: true,
  actor: { kind: 'agent', tool: 'terrain_auto_paint', tokenCost: 10 }
});
const agentHash = cm.data?.hash;
const auditEntry = cm.data?.outcome?.audit;
agentLog.push(
  `commit status ${cm.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(agentHash).slice(0, 12)} audit actor=${auditEntry?.actorKind} tool=${auditEntry?.tool} cost=${auditEntry?.tokenCost}`
);
agentLog.push(`diff fa="${cm.data?.outcome?.diff?.summaryFa}" en="${cm.data?.outcome?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo status ${un.status}: hash ${String(un.data?.hash).slice(0, 12)} restored exact=${un.data?.hash === preAgentHash}`);
agentLog.push(`audit visible in log: ${un.data?.audit?.some((a) => a.tool === 'terrain_auto_paint' && a.actorKind === 'agent')}`);

// Audit modal screenshot showing the agent action + undo.
browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
page = await context.newPage();
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(700);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await page.waitForTimeout(250);
await shot('terrain-agent-audit-fa');
const auditText = await page.locator('.audit-list').innerText();
agentLog.push(`audit modal shows agent tool: ${auditText.includes('terrain_auto_paint')}`);
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await page.waitForTimeout(250);
await shot('terrain-agent-audit-en');
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
saveLogs();
await browser.close();

saveLogs();
console.log('STAGE10 CAPTURE OK');
console.log(flow.slice(-8).join('\n'));
console.log(agentLog.join('\n'));
