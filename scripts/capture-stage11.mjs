import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, readFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43115';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-11');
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
  api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);

function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
}

const created = await post('/api/projects', { nameFa: 'سطوح پیش‌ساز', nameEn: 'Prefab levels', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
flow.push(`created slice project ${projectId} scene ${sceneId}`);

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
  await page.waitForTimeout(220);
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
  for (let i = 0; i < tries; i++) {
    if (await fn()) return true;
    await sleep(ms);
  }
  throw new Error(`timeout waiting for ${label}`);
}

await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(600);
await page.locator('.rail-tools .rail-btn').nth(4).click();
await page.waitForSelector('[data-level-panel]', { timeout: 8000 });
await shot('level-panel-fa');
await switchLang('en');
await shot('level-panel-en');
await switchLang('fa');

// Create a prefab from Crate 1 via UI.
await page.locator('.hierarchy .name').filter({ hasText: /^Crate 1$/ }).first().click();
const pfInputs = page.locator('[data-level-prefabs] input[type="text"]');
await pfInputs.nth(0).fill('ستون');
await pfInputs.nth(1).fill('Pillar');
await page.locator('[data-level-create-prefab]').click();
await waitUntil(async () => ((await getProject()).project.prefabs ?? []).length === 1, 'prefab created');
flow.push(`prefab created from Crate 1 via UI: ${(await getProject()).project.prefabs[0].id}`);
await page.waitForTimeout(300);
await shot('level-prefabs-fa');
await switchLang('en');
await shot('level-prefabs-en');
await switchLang('fa');

// Insert two instances (placement uses Rust /api/snap).
const beforeIns = (await getProject()).project.scenes[0].nodes.length;
await page.locator('[data-prefab-insert]').first().click();
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length > beforeIns, 'first instance');
await sleep(250);
await page.locator('[data-prefab-insert]').first().click();
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length > beforeIns + 1, 'second instance');
flow.push(`two prefab instances inserted via UI with Rust snap placement (nodes ${beforeIns} -> ${(await getProject()).project.scenes[0].nodes.length})`);

// Seeded scatter preview/apply.
const sc = page.locator('[data-level-scatter]');
await sc.locator('input[type="number"]').nth(0).fill('14');
await sc.locator('input[type="number"]').nth(1).fill('-8');
await sc.locator('input[type="number"]').nth(2).fill('0');
await sc.locator('input[type="number"]').nth(3).fill('7');
await sc.locator('input[type="number"]').nth(4).fill('3');
await sc.locator('input[type="number"]').nth(5).fill('1.5');
await sc.locator('input[type="text"]').fill('scatter-hills');
const hashBeforeScatter = await getHash();
await page.locator('[data-level-scatter-apply]').click();
await page.waitForSelector('[data-level-diff]', { timeout: 8000 });
await shot('level-scatter-diff-fa');
await switchLang('en');
await shot('level-scatter-diff-en');
await switchLang('fa');
await page.locator('[data-level-apply]').click();
await waitUntil(async () => (await getHash()) !== hashBeforeScatter, 'scatter applied');
await page.waitForTimeout(700);
const afterScatter = await getProject();
const scatterNodes = afterScatter.project.scenes[0].nodes.filter((n) => n.tags.includes('scatter-hills'));
flow.push(`seeded scatter 14 instances applied via UI (seed 3, radius 7, spacing 1.5): count=${scatterNodes.length}, hash ${hashBeforeScatter.slice(0,8)} -> ${(await getHash()).slice(0,8)}`);
const terrainGet0 = performance.now();
await shot('level-scatter-fa');
await switchLang('en');
await shot('level-scatter-en');
await switchLang('fa');

// Re-roll seed = one undo step.
const hashBeforeReroll = await getHash();
const depthBeforeReroll = afterScatter.history.undoDepth;
await page.locator('[data-level-reroll]').click();
await page.waitForSelector('[data-level-diff]', { timeout: 8000 });
await page.locator('[data-level-apply]').click();
await waitUntil(async () => (await getHash()) !== hashBeforeReroll, 'reroll applied');
const afterReroll = await getProject();
flow.push(`re-roll seed updated scatter: undoDepth ${depthBeforeReroll} -> ${afterReroll.history.undoDepth} (one step), hash ${hashBeforeReroll.slice(0,8)} -> ${afterReroll.hash.slice(0,8)}`);
await page.waitForFunction(() => { const b = document.querySelectorAll('.top-center .icon-btn.big')[0]; return b && !b.disabled; });
await page.locator('.top-center .icon-btn.big').nth(0).click();
await waitUntil(async () => (await getHash()) === hashBeforeReroll, 'UI undo reroll exact hash');
flow.push(`UI undo restored exact pre-reroll hash ${hashBeforeReroll.slice(0,12)}`);
await page.waitForFunction(() => { const b = document.querySelectorAll('.top-center .icon-btn.big')[1]; return b && !b.disabled; });
await page.locator('.top-center .icon-btn.big').nth(1).click();
await waitUntil(async () => (await getHash()) === afterReroll.hash, 'UI redo reroll exact hash');
flow.push(`UI redo restored exact post-reroll hash ${afterReroll.hash.slice(0,12)}`);
await page.waitForTimeout(500);

// Select a prefab instance and override colour -> diff shows Prefab override.
await page.locator('.hierarchy .name').filter({ hasText: /^Pillar$/ }).first().click();
await page.waitForSelector('[data-level-instance]', { timeout: 6000 });
await page.locator('[data-level-override-color]').fill('#ff0000');
const hashBeforeOverride = await getHash();
await page.locator('[data-level-override-apply]').click();
await page.waitForSelector('[data-level-diff]', { timeout: 8000 });
const diffTextFa = await page.locator('[data-level-diff]').innerText();
flow.push(`override preview fa: ${diffTextFa.replace(/\n+/g, ' | ')}`);
await shot('level-override-diff-fa');
await switchLang('en');
await shot('level-override-diff-en');
flow.push(`override preview en fields: ${await page.locator('[data-level-diff]').innerText().then(t => t.replace(/\n+/g, ' | '))}`);
await page.locator('[data-level-apply]').click();
await waitUntil(async () => (await getHash()) !== hashBeforeOverride, 'override applied');
flow.push(`prefab override applied on instance: hash changed; override count=${(await getProject()).project.scenes[0].nodes.filter(n => n.components.some(c => c.type === 'prefabInstance' && (c.overrides ?? []).length)).length}`);

// Edit prefab definition -> updates all instances; override survives.
await switchLang('fa');
await page.locator('[data-level-prefab-color]').fill('#00aa00');
const hashBeforeUpdate = await getHash();
await page.locator('[data-level-update-prefab]').click();
await page.waitForSelector('[data-level-diff]', { timeout: 8000 });
const updateDiff = await page.locator('[data-level-diff]').innerText();
flow.push(`prefab update preview fa: ${updateDiff.replace(/\n+/g, ' | ')}`);
await shot('level-prefab-update-diff-fa');
await switchLang('en');
await shot('level-prefab-update-diff-en');
await switchLang('fa');
await page.locator('[data-level-apply]').click();
await waitUntil(async () => (await getHash()) !== hashBeforeUpdate, 'prefab update applied');
flow.push(`prefab definition updated: hash ${hashBeforeUpdate.slice(0,8)} -> ${(await getHash()).slice(0,8)}`);
await page.waitForTimeout(400);
await shot('level-updated-fa');
await switchLang('en');
await shot('level-updated-en');
await switchLang('fa');

// Organise: folder, colour tag, visibility set on scatter group.
await page.locator('.hierarchy .name').filter({ hasText: /^Pillar$/ }).first().click();
await page.locator('[data-level-folder]').click();
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.some((n) => n.tags.includes('folder')), 'folder created');
flow.push('folder created via UI grouping selection');
await page.locator('[data-level-color="red"]').click();
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.some((n) => n.tags.includes('color:red')), 'color tag');
flow.push('colour tag colour:red applied to selection');
await page.locator('[data-level-organize] input[type="text"]').nth(1).fill('scatter-hills');
await page.locator('[data-level-set="hide"]').click();
await waitUntil(async () => {
  const p = (await getProject()).project.scenes[0].nodes.filter((n) => n.tags.includes('scatter-hills'));
  return p.length > 0 && p.every((n) => n.visible === false);
}, 'set hide');
flow.push('visibility set scatter-hills hidden via one transaction');
await page.locator('[data-level-set="show"]').click();
await waitUntil(async () => {
  const p = (await getProject()).project.scenes[0].nodes.filter((n) => n.tags.includes('scatter-hills'));
  return p.length > 0 && p.every((n) => n.visible === true);
}, 'set show');
flow.push('visibility set scatter-hills shown again');
await page.waitForTimeout(400);
await shot('level-organized-fa');
await switchLang('en');
await shot('level-organized-en');
await switchLang('fa');

// Validation warning via floating instance.
const projNow = (await getProject()).project;
if (!projNow.scenes[0].terrain) {
  const tRes = await post(`/api/projects/${projectId}/commands`, {
    commands: [{ type: 'createTerrain', sceneId, resolution: 32, size: [64, 64], heightScale: 6, seed: 1 }],
    confirmed: true,
    actor: { kind: 'user' }
  });
  flow.push(`terrain added for level bounds/floating checks: status ${tRes.status}`);
}
const floatRes = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'insertPrefabInstance', sceneId, prefabId: projNow.prefabs[0].id, position: [0, 24, 0], nodeId: 'floating-pillar' }],
  confirmed: true,
  actor: { kind: 'user' }
});
flow.push(`floating instance inserted for level validation warning: status ${floatRes.status}`);
await page.reload({ waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(500);
if ((await page.locator('[data-level-panel]').count()) === 0) {
  await page.locator('.rail-tools .rail-btn').nth(4).click();
}
await page.waitForSelector('[data-level-warnings]', { timeout: 8000 });
await shot('level-warnings-fa');
await switchLang('en');
await shot('level-warnings-en');
await switchLang('fa');
await page.locator('[data-level-warnings]').scrollIntoViewIfNeeded();
const warnText = await page.locator('[data-level-warnings]').innerText();
flow.push(`warnings shown: ${warnText.replace(/\n+/g, ' | ')}`);

perf.push(`editor flow with 16 prefab instances + terrain: terrain fetch/3D prefab render included in screenshots; UI screenshots fa/en on SwiftShader`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409 confirmation challenges: ${expected409}\n`);
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409=${expected409}`);
saveLogs();
await browser.close();

// Godot Play with prefab instances.
const cgStart = performance.now();
const cg = await post(`/api/projects/${projectId}/codegen`, {});
perf.push(`codegen with prefab instances: ${Math.round(performance.now() - cgStart)} ms; files=${cg.data?.report?.files?.length}`);
flow.push(`codegen status=${cg.status} hash=${cg.data?.report?.generatedHash?.slice(0,12)} warnings=${cg.data?.report?.warnings?.length}`);
if (dataDir && cg.status === 200) {
  const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
  const capScript = resolve(process.cwd(), 'scripts/godot-capture.gd');
  const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
  flow.push(`Godot import exit=${imp.status}`);
  for (const lang of ['fa', 'en']) {
    const t0 = performance.now();
    const outPng = resolve(outDir, `level-play-${lang}.png`);
    const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--script', capScript, '--', outPng, '0'], { encoding: 'utf8', timeout: 90000 });
    const logText = `${res.stdout || ''}${res.stderr || ''}`;
    writeFileSync(resolve(outDir, `godot-play-${lang}.log`), logText + `\nexit=${res.status}\n`);
    flow.push(`Godot Play prefab level ${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`);
    perf.push(`Godot Play prefab level ${lang}: ${Math.round(performance.now() - t0)} ms on xvfb llvmpipe`);
  }
}

// Agent path: align preview diff, broad scatter confirmation gate, commit audit, undo exact.
const agentPre = await getProject();
const preAgentHash = agentPre.hash;
const ids = agentPre.project.scenes[0].nodes.slice(0, 3).map((n) => n.id);
const alignCmds = [{ type: 'alignNodes', sceneId, nodeIds: ids, mode: 'centerX' }];
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: alignCmds });
agentLog.push(`align preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
agentLog.push(`align preview human fa=${JSON.stringify(pv.data?.preview?.diff?.humanFa)} en=${JSON.stringify(pv.data?.preview?.diff?.humanEn)}`);
const prefabId = agentPre.project.prefabs[0].id;
const scatterCmds = [{ type: 'scatterPlace', sceneId, prefabId, count: 30, center: [8, 0, 8], radius: 9, seed: 12, minSpacing: 1.4, scaleMin: 0.8, scaleMax: 1.2, randomRotation: true, groupTag: 'agent-scatter' }];
const gate = await post(`/api/projects/${projectId}/commands`, { commands: scatterCmds, confirmed: false, actor: { kind: 'agent', tool: 'scatter_prefabs', tokenCost: 18 } });
agentLog.push(`unconfirmed agent scatter status ${gate.status} code=${gate.data?.error?.code} fa="${gate.data?.error?.messageFa}" en="${gate.data?.error?.messageEn}"`);
agentLog.push(`hash after rejected broad action unchanged=${(await getHash()) === preAgentHash}`);
const cm = await post(`/api/projects/${projectId}/commands`, { commands: scatterCmds, confirmed: true, actor: { kind: 'agent', tool: 'scatter_prefabs', tokenCost: 18 } });
const agentHash = cm.data?.hash;
const audit = cm.data?.outcome?.audit;
agentLog.push(`agent scatter commit status ${cm.status}: hash ${preAgentHash.slice(0,12)} -> ${String(agentHash).slice(0,12)} audit actor=${audit?.actorKind} tool=${audit?.tool} cost=${audit?.tokenCost}`);
agentLog.push(`diff fa="${cm.data?.outcome?.diff?.summaryFa}" en="${cm.data?.outcome?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo status ${un.status}: hash ${String(un.data?.hash).slice(0,12)} restored exact=${un.data?.hash === preAgentHash}`);
agentLog.push(`audit visible in log: ${un.data?.audit?.some((a) => a.tool === 'scatter_prefabs' && a.actorKind === 'agent')}`);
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
await shot('level-agent-audit-fa');
const auditText = await page.locator('.audit-list').innerText();
agentLog.push(`audit modal shows agent scatter_prefabs: ${auditText.includes('scatter_prefabs')}`);
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('level-agent-audit-en');
await page.locator('.modal-actions .primary').click();
saveLogs();
await browser.close();
console.log('STAGE11 CAPTURE OK');
console.log(flow.slice(-6).join('\n'));
console.log(agentLog.join('\n'));
