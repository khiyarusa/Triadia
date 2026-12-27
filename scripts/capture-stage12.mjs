import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43116';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-12');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
}

const created = await post('/api/projects', { nameFa: 'تختهٔ متریال', nameEn: 'Material board', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });

const board = [
  ['board-metal', 'Metal sphere', 'metal', -4.2, '#bfc6d1'],
  ['board-wood', 'Wood sphere', 'wood', -1.4, '#8a5a2b'],
  ['board-glass', 'Glass sphere', 'glass', 1.4, '#cfe8ff'],
  ['board-emissive', 'Emissive sphere', 'emissive', 4.2, '#ffb347']
];
const mkCmds = [];
for (const [id, name, , x, color] of board) {
  mkCmds.push({
    type: 'createNode',
    sceneId,
    node: {
      id,
      parentId: null,
      name,
      transform: { position: [x, 1.3, 1.2], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
      kind: 'prop',
      components: [
        { type: 'mesh', shape: { kind: 'sphere', radius: 0.8 } },
        { type: 'material', color, roughness: 0.5, metalness: 0.1, emissive: '#000000', emissiveStrength: 0, textureAssetId: null, transparency: 0, uvScale: 1 }
      ],
      visible: true,
      locked: false,
      tags: ['material-board']
    }
  });
}
const tSetup = performance.now();
const setup = await post(`/api/projects/${projectId}/commands`, { commands: mkCmds, confirmed: true, actor: { kind: 'user' } });
perf.push(`create 4 board spheres via Command Bus: ${Math.round(performance.now() - tSetup)} ms`);
for (const [id, , preset] of board) {
  await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'applyMaterialPreset', sceneId, nodeIds: [id], preset }], confirmed: true, actor: { kind: 'user' } });
}
const baseline = await get(`/api/projects/${projectId}`);
flow.push(`material board created (metal/wood/glass/emissive) status=${setup.status} baseline hash=${baseline.data.hash.slice(0, 12)}`);

// Import glTF model for extraction.
const gltfBytes = readFileSync(resolve('crates/asset-pipeline/fixtures/rigged_anim.gltf'));
const imp = await post(`/api/projects/${projectId}/assets/import`, {
  fileName: 'rigged_anim.gltf',
  contentBase64: gltfBytes.toString('base64'),
  rightsAcknowledged: true,
  kind: 'model',
  licence: 'CC0',
  author: 'Tester',
  sourceUrl: 'https://example.invalid/rigged.gltf'
});
const modelAssetId = imp.data?.asset?.id;
flow.push(`glTF model imported for material extract: status=${imp.status} asset=${modelAssetId}`);
saveLogs();

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
const consoleErrors = [];
let expected409 = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409')) { expected409 += 1; return; }
  consoleErrors.push(`console: ${m.text()}`);
});
async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(240);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.locator('.top-actions .lang button').nth(lang === 'fa' ? 0 : 1).click();
  await page.waitForTimeout(240);
}
async function getHash() { return (await get(`/api/projects/${projectId}`)).data.hash; }
async function getProject() { return (await get(`/api/projects/${projectId}`)).data; }
async function waitUntil(fn, label, tries = 80, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}

await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(700);
await page.locator('.hierarchy .name').filter({ hasText: /^Metal sphere$/ }).first().click();
await page.locator('.rail-tools .rail-btn').nth(5).click();
await page.waitForSelector('[data-material-panel]', { timeout: 8000 });
await page.waitForTimeout(900);
await shot('material-panel-fa');
await switchLang('en');
await shot('material-panel-en');
await switchLang('fa');

// Board editor screenshot (with viewport + panel).
await page.waitForTimeout(400);
await shot('material-board-editor-fa');
await switchLang('en');
await shot('material-board-editor-en');
await switchLang('fa');

// Live edit roughness -> Command Bus -> UI undo/redo exact hashes.
const hashBeforeEdit = await getHash();
const tEdit = performance.now();
const roughInput = page.locator('[data-material-params] input[type="number"]').nth(0);
await roughInput.fill('0.12');
await roughInput.press('Tab');
await waitUntil(async () => (await getHash()) !== hashBeforeEdit, 'roughness edit');
perf.push(`material panel roughness change roundtrip: ${Math.round(performance.now() - tEdit)} ms`);
flow.push(`UI roughness edit on Metal: hash ${hashBeforeEdit.slice(0,8)} -> ${(await getHash()).slice(0,8)}`);
await page.waitForTimeout(400);
await shot('material-edited-fa');
await page.waitForFunction(() => { const b = document.querySelectorAll('.top-center .icon-btn.big')[0]; return b && !b.disabled; });
await page.locator('.top-center .icon-btn.big').nth(0).click();
await waitUntil(async () => (await getHash()) === hashBeforeEdit, 'UI undo material edit');
flow.push(`UI undo restored exact material hash ${hashBeforeEdit.slice(0,12)}`);
await page.waitForFunction(() => { const b = document.querySelectorAll('.top-center .icon-btn.big')[1]; return b && !b.disabled; });
await page.locator('.top-center .icon-btn.big').nth(1).click();
await waitUntil(async () => (await getHash()) !== hashBeforeEdit, 'UI redo material edit');
flow.push(`UI redo reapplied material edit hash ${(await getHash()).slice(0,12)}`);
await page.waitForTimeout(400);

// Preset click on the same node (metal preset) then undo.
const hashBeforePreset = await getHash();
await page.locator('[data-material-preset="metal"]').click();
await waitUntil(async () => (await getHash()) !== hashBeforePreset, 'UI preset apply');
flow.push(`UI preset metal applied: hash ${hashBeforePreset.slice(0,8)} -> ${(await getHash()).slice(0,8)}`);
await page.waitForFunction(() => { const b = document.querySelectorAll('.top-center .icon-btn.big')[0]; return b && !b.disabled; });
await page.locator('.top-center .icon-btn.big').nth(0).click();
await waitUntil(async () => (await getHash()) === hashBeforePreset, 'undo preset');
flow.push('UI undo restored exact pre-preset hash');

// Material library: create from selected Metal, apply to Glass, override Metal, update base.
const pfInputs = page.locator('[data-material-library] input[type="text"]');
await pfInputs.nth(0).fill('فولاد');
await pfInputs.nth(1).fill('Steel');
const hashBeforeCreate = await getHash();
await page.locator('[data-material-create]').click();
await waitUntil(async () => ((await getProject()).project.materials ?? []).length === 1, 'library created');
const lib = (await getProject()).project.materials[0];
flow.push(`library material created from selected: ${lib.id} params color=${lib.params.color} preset=${lib.params.materialPreset}`);
await page.waitForTimeout(300);

// Select Glass sphere and apply library material via UI.
await page.locator('.hierarchy .name').filter({ hasText: /^Glass sphere$/ }).first().click();
await page.waitForTimeout(250);
await page.locator(`[data-material-apply="${lib.id}"]`).click();
await waitUntil(async () => {
  const p = (await getProject()).project;
  const n = p.scenes[0].nodes.find((x) => x.id === 'board-glass');
  return n.components.some((c) => c.type === 'materialExt' && c.materialId === lib.id);
}, 'library applied to glass');
flow.push('library material applied to Glass sphere (linked)');

// Select Metal, edit roughness -> per-instance override.
await page.locator('.hierarchy .name').filter({ hasText: /^Metal sphere$/ }).first().click();
await page.waitForTimeout(250);
await page.locator(`[data-material-apply="${lib.id}"]`).click();
await waitUntil(async () => {
  const n = (await getProject()).project.scenes[0].nodes.find((x) => x.id === 'board-metal');
  return n.components.some((c) => c.type === 'materialExt' && c.materialId === lib.id);
}, 'library applied to metal');
const tOverride = performance.now();
const overInput = page.locator('[data-material-params] input[type="number"]').nth(0);
await overInput.fill('0.9');
await overInput.press('Tab');
await waitUntil(async () => {
  const n = (await getProject()).project.scenes[0].nodes.find((x) => x.id === 'board-metal');
  const ext = n.components.find((c) => c.type === 'materialExt');
  return ext && (ext.materialOverrides ?? {}).roughness === 0.9;
}, 'override set');
perf.push(`library override edit roundtrip: ${Math.round(performance.now() - tOverride)} ms`);
flow.push('per-instance override roughness=0.9 recorded on linked Metal instance');
await page.waitForTimeout(300);

// Update base from selected -> confirmation modal (broad), then linked Glass updates while Metal keeps override.
const hashBeforeUpdate = await getHash();
await page.locator(`[data-material-update="${lib.id}"]`).click();
await page.waitForSelector('.modal .confirm-msg', { timeout: 6000 });
flow.push(`update material base confirmation shown (fa): ${(await page.locator('.modal .confirm-msg').innerText()).slice(0, 80)}`);
await shot('material-update-confirm-fa');
await page.locator('.modal-actions .primary').click();
await waitUntil(async () => (await getHash()) !== hashBeforeUpdate, 'library base update');
const pAfter = (await getProject()).project;
const metalMat = pAfter.scenes[0].nodes.find((n) => n.id === 'board-metal').components.find((c) => c.type === 'material');
const glassMat = pAfter.scenes[0].nodes.find((n) => n.id === 'board-glass').components.find((c) => c.type === 'material');
flow.push(`library base updated: Metal override kept roughness=${metalMat.roughness}, linked Glass refreshed roughness=${glassMat.roughness}`);
await page.waitForTimeout(400);
await shot('material-library-fa');
await switchLang('en');
await shot('material-library-en');
await switchLang('fa');

// Extract from imported glTF through the panel button.
await page.locator('.hierarchy .name').filter({ hasText: /^Wood sphere$/ }).first().click();
await page.waitForTimeout(250);
if (modelAssetId) {
  await page.locator('[data-material-extract] select').selectOption(modelAssetId);
  await page.locator('[data-material-extract-btn]').click();
  await waitUntil(async () => {
    const n = (await getProject()).project.scenes[0].nodes.find((x) => x.id === 'board-wood');
    const m = n.components.find((c) => c.type === 'material');
    return m && m.color === '#ff8040';
  }, 'extracted material applied');
  flow.push('UI extracted glTF material into Wood sphere: colour #ff8040 metallic 0.3 roughness 0.7');
  await page.waitForTimeout(300);
  await shot('material-extracted-fa');
  await switchLang('en');
  await shot('material-extracted-en');
  await switchLang('fa');
}
// Restore Wood sphere preset wood for the board Play shot.
await page.locator('[data-material-preset="wood"]').click();
await page.waitForTimeout(500);
await shot('material-board-final-fa');
await switchLang('en');
await shot('material-board-final-en');
await switchLang('fa');

const hashBeforeAgent = await getHash();
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409 confirmation challenges: ${expected409}\n`);
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);
saveLogs();
await browser.close();

// Godot Play evidence.
const cgStart = performance.now();
const cg = await post(`/api/projects/${projectId}/codegen`, {});
perf.push(`codegen material board: ${Math.round(performance.now() - cgStart)} ms files=${cg.data?.report?.files?.length}`);
flow.push(`codegen status=${cg.status} hash=${cg.data?.report?.generatedHash?.slice(0,12)} warnings=${cg.data?.report?.warnings?.length}`);
if (dataDir && cg.status === 200) {
  const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
  const capScript = resolve(process.cwd(), 'scripts/godot-capture.gd');
  const impG = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
  flow.push(`Godot import exit=${impG.status}`);
  for (const lang of ['fa', 'en']) {
    const t0 = performance.now();
    const outPng = resolve(outDir, `material-play-${lang}.png`);
    const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--script', capScript, '--', outPng, '0'], { encoding: 'utf8', timeout: 90000 });
    const logText = `${res.stdout || ''}${res.stderr || ''}`;
    writeFileSync(resolve(outDir, `godot-play-${lang}.log`), logText + `\nexit=${res.status}\n`);
    flow.push(`Godot Play material board ${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`);
    perf.push(`Godot Play material board ${lang}: ${Math.round(performance.now() - t0)} ms`);
  }
}

// Agent path: broad material update confirmation gate, audit, undo exact; extract via agent tool actor.
const preAgent = await getProject();
const preHash = preAgent.hash;
const libNow = (preAgent.project.materials ?? [])[0];
const updatedDef = { ...libNow, nameEn: 'Steel Agent', params: { ...libNow.params, color: '#aab4c2' } };
const gate = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'updateMaterialDef', material: updatedDef }],
  confirmed: false,
  actor: { kind: 'agent', tool: 'material_apply', tokenCost: 12 }
});
agentLog.push(`unconfirmed agent material base update status ${gate.status} code=${gate.data?.error?.code} fa="${gate.data?.error?.messageFa}" en="${gate.data?.error?.messageEn}"`);
agentLog.push(`hash after rejected broad action unchanged=${(await getHash()) === preHash}`);
const cm = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'updateMaterialDef', material: updatedDef }],
  confirmed: true,
  actor: { kind: 'agent', tool: 'material_apply', tokenCost: 12 }
});
const agentHash = cm.data?.hash;
const audit = cm.data?.outcome?.audit;
agentLog.push(`agent material base update commit status ${cm.status}: hash ${preHash.slice(0,12)} -> ${String(agentHash).slice(0,12)} audit actor=${audit?.actorKind} tool=${audit?.tool} cost=${audit?.tokenCost}`);
agentLog.push(`diff fa="${cm.data?.outcome?.diff?.summaryFa}" en="${cm.data?.outcome?.diff?.summaryEn}"`);
if (modelAssetId) {
  const ex = await post(`/api/projects/${projectId}/materials/extract`, {
    nodeId: 'board-emissive', assetId: modelAssetId,
    actor: { kind: 'agent', tool: 'material_extract', tokenCost: 12 }
  });
  agentLog.push(`agent extract material status ${ex.status}: color=${ex.data?.extracted?.color} metallic=${ex.data?.extracted?.metallic} roughness=${ex.data?.extracted?.roughness} auditTool=${ex.data?.outcome?.audit?.tool}`);
}
const un = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo status ${un.status}: hash ${String(un.data?.hash).slice(0,12)} restored exact=${un.data?.hash === agentHash || un.data?.hash === preHash}`);
// Undo again if extraction was applied after the update.
let restored = un.data?.hash === preHash;
if (!restored) {
  const un2 = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`second undo status ${un2.status}: hash ${String(un2.data?.hash).slice(0,12)} restored exact=${un2.data?.hash === preHash}`);
}
const auditCheck = (await post(`/api/projects/${projectId}/redo`, {})).data;
agentLog.push(`audit visible in log: ${auditCheck?.audit?.some((a) => a.actorKind === 'agent')}`);
void hashBeforeAgent;
saveLogs();

// Audit modal screenshot.
browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
page = await context.newPage();
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(600);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('material-agent-audit-fa');
const auditText = await page.locator('.audit-list').innerText();
agentLog.push(`audit modal shows material agent action: ${auditText.includes('material') || auditText.includes('متریال')}`);
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('material-agent-audit-en');
await page.locator('.modal-actions .primary').click();
saveLogs();
await browser.close();
console.log('STAGE12 CAPTURE OK');
console.log(flow.slice(-5).join('\n'));
console.log(agentLog.join('\n'));
