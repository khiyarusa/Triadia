import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43123';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s21';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-21');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [], godotLog = [];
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
  writeFileSync(resolve(outDir, 'godot-runtime.log'), godotLog.join('\n') + '\n');
}

const lib = await get('/api/characters/library');
writeFileSync(resolve(outDir, 'character-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`character library: presets=${lib.data.presets.length} outfits=${lib.data.outfits.length} expressions=${lib.data.expressions.length} budgets=${lib.data.budgets.length} rigTemplates=${lib.data.rigTemplates.length}`);

const created = await post('/api/projects', { nameFa: 'شخصیت‌ها', nameEn: 'Characters slice', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);
const setWeak = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
flow.push(`weak preset set: status=${setWeak.status} preset=${setWeak.data?.outcome?.project?.settings?.preset}`);
const nodesBefore = JSON.stringify(initial.project.scenes[0].nodes);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
let expected409 = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400')) { expected409 += 1; return; }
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
  await page.evaluate((target) => {
    const buttons = document.querySelectorAll('.top-actions .lang button');
    buttons[target === 'fa' ? 0 : 1]?.click();
  }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
  await page.waitForTimeout(260);
}
async function domClick(sel, nth = 0) {
  await page.locator(sel).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(180);
}
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
const getHash = async () => (await getProject()).hash;
async function waitUntil(fn, label, tries = 140, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openCharacters(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(380);
  if ((await page.locator('[data-characters-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'شخصیت‌ها' : 'Characters';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(360);
  }
  await page.waitForSelector('[data-characters-panel]', { timeout: 9000 });
  await page.waitForTimeout(260);
}
async function setSelect(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, value);
  await page.waitForTimeout(180);
}

await openCharacters('fa');
await shot('characters-panel-empty-fa');
await switchLang('en');
await shot('characters-panel-empty-en');
await switchLang('fa');

// Create procedural hero via UI; edit outfit, colourway, expression and proportions.
const tCreate = performance.now();
await domClick('[data-char-preset="hero"]');
await waitUntil(async () => ((await getProject()).project.characters?.characters?.length ?? 0) === 1, 'procedural character');
let p = await getProject();
const heroId = p.project.characters.characters[0].id;
flow.push(`UI created procedural hero ${heroId}: node=${p.project.characters.characters[0].nodeId} outfit=${p.project.characters.characters[0].outfitPrefabId} triangles=${p.project.characters.characters[0].measurements.triangles} capsule=${p.project.characters.characters[0].capsule.height}m camera=${p.project.characters.characters[0].capsule.cameraHeight}m`);
perf.push(`UI create procedural hero roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
await page.waitForSelector('[data-char-selected]', { timeout: 8000 });
await shot('characters-editor-fa');

await domClick('[data-char-outfit="guard"]');
await waitUntil(async () => (await getProject()).project.characters.characters.find((c) => c.id === heroId)?.outfitStyle === 'guard', 'outfit guard');
await domClick('[data-char-colorway="ember"]');
await waitUntil(async () => (await getProject()).project.characters.characters.find((c) => c.id === heroId)?.colorway === 'ember', 'colorway ember');
await setSelect('[data-char-expression]', 'happy');
await waitUntil(async () => (await getProject()).project.characters.characters.find((c) => c.id === heroId)?.expression === 'happy', 'expression happy');
const hashBeforeHeight = await getHash();
await page.locator('[data-char-proportion="heightM"]').evaluate((el) => {
  el.value = '2.06';
  el.dispatchEvent(new Event('change', { bubbles: true }));
});
await waitUntil(async () => {
  const c = (await getProject()).project.characters.characters.find((x) => x.id === heroId);
  return c?.proportions?.heightM === 2.06 && Math.abs((c?.capsule?.height ?? 0) - 2.06) < 0.001;
}, 'height 2.06 refit');
flow.push('UI edits: guard outfit prefab, ember colourway, happy expression, height 2.06 -> capsule/camera refit');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeHeight, 'undo height exact');
flow.push('UI undo height restored exact pre-edit hash');
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getProject()).project.characters.characters.find((x) => x.id === heroId)?.proportions?.heightM === 2.06, 'redo height');
flow.push('UI redo height reapplied exact');
await page.locator('[data-characters-panel]').evaluate((el) => el.closest('.drawer')?.scrollTo(0, 0));
await switchLang('en');
await shot('characters-editor-en');
await switchLang('fa');

// Import original CC0 rigged box fixture through the real asset route and run the wizard.
use_fixture: {
  const bytes = readFileSync(resolve(process.cwd(), 'crates/asset-pipeline/fixtures/rigged_box.gltf'));
  const imp = await post(`/api/projects/${projectId}/assets/import`, {
    fileName: 'rigged_box.gltf',
    contentBase64: bytes.toString('base64'),
    rightsAcknowledged: true,
    licence: 'CC0 1.0 Universal',
    author: 'Triadia test corpus',
    sourceUrl: 'https://example.invalid/fixtures/rigged_box.gltf',
    actor: { kind: 'user' }
  });
  if (imp.status !== 200) throw new Error(`fixture import failed ${imp.status} ${JSON.stringify(imp.data)}`);
  flow.push(`fixture imported: asset=${imp.data.asset.id} bones=${imp.data.record.rigBones} triangles=${imp.data.record.triangles} weightsNormalized=${imp.data.record.weightsNormalized} anims=${imp.data.record.animations.map((a) => a.name).join('/')}`);
  const assetId = imp.data.asset.id;
  const rc = await post(`/api/projects/${projectId}/characters/rig-check`, { assetId, scaleFactor: 1, facingDeg: 0, profileId: 'mixamo_to_godot' });
  writeFileSync(resolve(outDir, 'rig-check.json'), JSON.stringify(rc.data, null, 2) + '\n');
  flow.push(`rig-check API: status=${rc.status} ok=${rc.data.report.ok} checks=${rc.data.report.checks.map((c) => `${c.id}:${c.ok}`).join(',')}`);

  await openCharacters('fa');
  await page.waitForFunction(() => {
    const sel = document.querySelector('[data-char-asset-select]');
    return sel && sel.querySelectorAll('option').length > 1;
  }, null, { timeout: 9000 });
  const sel = page.locator('[data-char-asset-select]');
  const assetValue = await sel.evaluate((el) => Array.from(el.options).find((o) => o.value)?.value ?? '');
  await setSelect('[data-char-asset-select]', assetValue);
  await domClick('[data-char-rig-check]');
  await page.waitForSelector('[data-char-rig-report]', { timeout: 9000 });
  const reportText = await page.locator('[data-char-rig-report]').innerText();
  flow.push(`UI rig check report: ${reportText.replace(/\s+/g, ' ').slice(0, 180)}`);
  await page.locator('[data-char-rig-report]').scrollIntoViewIfNeeded();
  await page.waitForTimeout(220);
  await shot('characters-wizard-fa');
  await switchLang('en');
  await shot('characters-wizard-en');
  await switchLang('fa');
  const createImportedBtn = page.locator('[data-char-create-imported]');
  if (await createImportedBtn.isDisabled()) throw new Error('imported create button disabled');
  await domClick('[data-char-create-imported]');
  await waitUntil(async () => ((await getProject()).project.characters.characters.length === 2), 'imported character created');
  p = await getProject();
  const impChar = p.project.characters.characters.find((c) => c.kind === 'imported');
  flow.push(`UI created imported character ${impChar.id}: node=${impChar.nodeId} asset=${impChar.sourceAssetId} rigProfile=${impChar.rigProfileId} capsule=${impChar.capsule.height}m triangles=${impChar.measurements.triangles} bones=${impChar.measurements.bones} weights=${impChar.measurements.weightsNormalized}`);
  // Place the imported model in front of the camera for the slice Play frame.
  await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setTransform', nodeId: impChar.nodeId, transform: { position: [2.2, 0.9, 4.6], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] } }], actor: { kind: 'user' } });
}

// Reusable rig profile from built-in bone-map template + skeleton overlay.
await domClick('[data-char-profile-template="godot_humanoid"]');
await page.waitForSelector('[data-skeleton-overlay]', { timeout: 6000 });
await domClick('[data-char-profile-save]');
await waitUntil(async () => ((await getProject()).project.characters.rigProfiles?.length ?? 0) >= 2, 'rig profile saved');
flow.push(`UI saved reusable rig profile: ${(await getProject()).project.characters.rigProfiles.map((p) => `${p.id}:${Object.keys(p.boneMap).length}`).join(',')}`);
await page.locator('[data-skeleton-overlay]').scrollIntoViewIfNeeded();
await page.waitForTimeout(220);
await shot('characters-skeleton-profile-fa');

// Agent path: preview, unconfirmed 409, confirmed audit, undo exact, audit modal.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const hero = preAgent.project.characters.characters.find((c) => c.kind === 'procedural');
const nextHero = JSON.parse(JSON.stringify(hero));
nextHero.colors.accent = '#00e5ff';
nextHero.expression = 'surprised';
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'updateCharacter', character: nextHero }] });
agentLog.push(`updateCharacter preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'updateCharacter', character: nextHero }], actor: { kind: 'agent', tool: 'character_set_colourway', tokenCost: 8 } });
agentLog.push(`agent unconfirmed updateCharacter status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'updateCharacter', character: nextHero }], confirmed: true, actor: { kind: 'agent', tool: 'character_set_colourway', tokenCost: 8 } });
agentLog.push(`agent confirmed updateCharacter status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} accent=${ok.data?.outcome?.project?.characters?.characters?.find((c) => c.id === hero.id)?.colors?.accent} expression=${ok.data?.outcome?.project?.characters?.characters?.find((c) => c.id === hero.id)?.expression}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo updateCharacter status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const rcRead = await post(`/api/projects/${projectId}/characters/rig-check`, { assetId: preAgent.project.assets.find((a) => a.kind === 'model')?.id, scaleFactor: 1, facingDeg: 0, profileId: 'mixamo_to_godot' });
agentLog.push(`character_rig_check read-only status ${rcRead.status}: ok=${rcRead.data?.report?.ok} hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'character_set_colourway')}`);
saveLogs();

// Audit modal screenshots.
await openCharacters('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('characters-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('characters-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

const finalProject = await getProject();
flow.push(`scene nodes before/after character creation: nodesBefore=${JSON.parse(nodesBefore).length} nodesAfter=${finalProject.project.scenes[0].nodes.length} prefabs=${finalProject.project.prefabs.length}`);
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

// Budget report and weak-preset measurements.
const budget = await get(`/api/projects/${projectId}/characters/budget-report`);
writeFileSync(resolve(outDir, 'character-budget-report.json'), JSON.stringify(budget.data, null, 2) + '\n');
flow.push(`weak budget report: maxBones=${budget.data.report.maxBonesPerCharacter} maxTriangles=${budget.data.report.maxTrianglesPerCharacter} characters=${budget.data.report.characters.length} over=${budget.data.report.overBudgetCount} issues=${budget.data.issues.map((i) => i.code).join(',')}`);

// Codegen + real Godot headless runtime markers and expression stub test.
const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen characters+imported model: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const tSelf = performance.now();
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--', '--character-test=1'], { encoding: 'utf8', timeout: 90000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
const markers = stLog.split('\n').filter((l) => l.startsWith('TRIADIA_CHARACTER'));
godotLog.push(...markers);
flow.push(`Godot headless character runtime exit=${selftest.status} errors=${/ERROR|SCRIPT ERROR/.test(stLog)} characters=${markers.filter((l) => l.startsWith('TRIADIA_CHARACTER:node=')).length} expressions=${markers.filter((l) => l.startsWith('TRIADIA_CHARACTER_EXPRESSION')).length} testDone=${stLog.includes('TRIADIA_CHARACTER_TEST_DONE')}`);
perf.push(`headless character self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);
saveLogs();

// Real Godot Play frames under Xvfb (procedural hero + imported model in the slice).
const framesDir = resolve(outDir, 'play-frames');
rmSync(framesDir, { recursive: true, force: true });
mkdirSync(framesDir, { recursive: true });
const prefix = resolve(framesDir, 'frame.png');
const xdgMovie = resolve(dataDir, 'xdg-movie');
rmSync(xdgMovie, { recursive: true, force: true });
spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', 'fa', '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '36', '--'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-play-characters-fa.log'), mvLog + `\nexit=${mv.status}\n`);
const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
flow.push(`Godot Play character frames=${frames.length} exit=${mv.status} errors=${/ERROR|SCRIPT ERROR/.test(mvLog)} characterMarkers=${mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_CHARACTER:')).length}`);
godotLog.push(...mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_CHARACTER')));
if (frames[18]) copyFileSync(resolve(framesDir, frames[18]), resolve(outDir, 'characters-play-fa.png'));
if (frames[30]) copyFileSync(resolve(framesDir, frames[30]), resolve(outDir, 'characters-play-fa-2.png'));
for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
saveLogs();

const wanted = [
  'characters-panel-empty-fa', 'characters-panel-empty-en', 'characters-editor-fa', 'characters-editor-en',
  'characters-wizard-fa', 'characters-wizard-en', 'characters-skeleton-profile-fa',
  'characters-agent-audit-fa', 'characters-agent-audit-en', 'characters-play-fa', 'characters-play-fa-2'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-21-${name.replace('characters-', '')}.png`));
}
saveLogs();
console.log('STAGE21 CAPTURE OK');
console.log(flow.slice(-14).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
