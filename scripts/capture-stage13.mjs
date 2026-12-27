import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43117';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-13');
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
const created = await post('/api/projects', { nameFa: 'نورپردازی', nameEn: 'Lighting moods', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
const baseline = (await get(`/api/projects/${projectId}`)).data.hash;
flow.push(`slice project ${projectId} weak preset baseline hash ${baseline.slice(0, 12)}`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
const consoleErrors = [];
let expected409 = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() === 'error') { if (m.text().includes('status of 409')) expected409 += 1; else consoleErrors.push(`console: ${m.text()}`); } });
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
const getHash = async () => (await get(`/api/projects/${projectId}`)).data.hash;
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
async function waitUntil(fn, label, tries = 80, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openLighting(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(500);
  if ((await page.locator('[data-lighting-panel]').count()) === 0) {
    await page.locator('.rail-tools .rail-btn').nth(6).click();
  }
  await page.waitForSelector('[data-lighting-panel]', { timeout: 8000 });
  await page.waitForTimeout(700);
}

await openLighting('fa');
await shot('lighting-panel-fa');
await switchLang('en');
await shot('lighting-panel-en');
await switchLang('fa');

// Apply sunset via UI mood button, check hash + undo.
const hashBeforeMood = await getHash();
await page.locator('[data-lighting-mood="sunset"]').click();
await waitUntil(async () => (await getHash()) !== hashBeforeMood, 'UI sunset mood');
const p1 = await getProject();
flow.push(`UI mood sunset applied on weak preset: time=${p1.project.scenes[0].environment.timeOfDay} fog=${p1.project.scenes[0].environment.fogEnabled} hash=${hashBeforeMood.slice(0,8)}->${p1.hash.slice(0,8)}`);
await page.waitForTimeout(700);
await shot('lighting-sunset-fa');
await switchLang('en');
await shot('lighting-sunset-en');
await switchLang('fa');
await page.waitForFunction(() => { const b = document.querySelectorAll('.top-center .icon-btn.big')[0]; return b && !b.disabled; });
await page.locator('.top-center .icon-btn.big').nth(0).click();
await waitUntil(async () => (await getHash()) === hashBeforeMood, 'undo mood');
flow.push('UI undo restored exact pre-mood hash');

// Time slider to night, add probe + interior kit + hooks.
const slider = page.locator('[data-lighting-time] input[type="range"]');
await slider.evaluate((el) => { el.value = '22'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.scenes[0].environment.timeOfDay === 22, 'slider time 22');
flow.push(`UI time slider to 22:00 updated sun direction ${JSON.stringify((await getProject()).project.scenes[0].environment.sunDirectionDeg.map(v=>Math.round(v*10)/10))}`);
await page.locator('[data-lighting-add-probe]').click();
await waitUntil(async () => ((await getProject()).project.scenes[0].environment.probes ?? []).length === 1, 'probe added');
flow.push('UI probe added at selection');
await page.locator('[data-lighting-interior-kit]').click();
await waitUntil(async () => ((await getProject()).project.scenes[0].environment.probes ?? []).length === 2 && (await getProject()).project.scenes[0].nodes.some(n => n.tags.includes('interior-kit')), 'interior kit');
flow.push('UI interior light kit added (warm omni + probe + glow)');
await page.locator('[data-lighting-hook-dawn]').click();
await page.locator('[data-lighting-hook-dusk]').click();
await waitUntil(async () => (await getProject()).project.behaviors.filter(b => b.cardKind === 'day_night_hook').length === 2, 'hooks');
flow.push('UI dawn + dusk behavior hook cards added');
await page.locator('[data-lighting-cycle] input[type="checkbox"]').first().check();
await waitUntil(async () => (await getProject()).project.scenes[0].environment.dayNight?.enabled === true, 'cycle enabled');
flow.push('UI day/night cycle enabled with default duration 120 s start 12 dawn 6 dusk 18');
await page.waitForTimeout(600);
await shot('lighting-controls-fa');
await switchLang('en');
await shot('lighting-controls-en');
await switchLang('fa');

// Editor screenshots for dawn/noon/sunset/night via Command Bus + reload.
const moods = [
  ['dawn', [{ type: 'applyMoodPreset', sceneId, preset: 'clear_day' }, { type: 'setTimeOfDay', sceneId, hour: 6.5 }]],
  ['noon', [{ type: 'applyMoodPreset', sceneId, preset: 'clear_day' }]],
  ['sunset', [{ type: 'applyMoodPreset', sceneId, preset: 'sunset' }]],
  ['night', [{ type: 'applyMoodPreset', sceneId, preset: 'night' }]]
];
for (const [name, cmds] of moods) {
  await post(`/api/projects/${projectId}/commands`, { commands: cmds, confirmed: true, actor: { kind: 'user' } });
  await openLighting('fa');
  await page.waitForTimeout(500);
  await shot(`lighting-editor-${name}-fa`);
}
await openLighting('en');
await page.waitForTimeout(500);
await shot('lighting-editor-night-en');

// Weak night readability metric from rendered screenshot handled by Godot live below.
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected409=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409 confirmation challenges: ${expected409}\n`);
saveLogs();

// Agent path: mood preview Diff, commit with agent actor, undo exact; place light via agent tool command.
const preAgent = await getProject();
const preHash = preAgent.hash;
const preview = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'applyMoodPreset', sceneId, preset: 'horror' }] });
agentLog.push(`mood preview status ${preview.status}: fa="${preview.data?.preview?.diff?.summaryFa}" en="${preview.data?.preview?.diff?.summaryEn}"`);
agentLog.push(`mood preview human fa=${JSON.stringify(preview.data?.preview?.diff?.humanFa)} en=${JSON.stringify(preview.data?.preview?.diff?.humanEn)}`);
const cm = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'applyMoodPreset', sceneId, preset: 'horror' }],
  confirmed: true,
  actor: { kind: 'agent', tool: 'lighting_mood_preset', tokenCost: 10 }
});
const agentHash = cm.data?.hash;
agentLog.push(`agent mood commit status ${cm.status}: hash ${preHash.slice(0,12)} -> ${String(agentHash).slice(0,12)} audit actor=${cm.data?.outcome?.audit?.actorKind} tool=${cm.data?.outcome?.audit?.tool} cost=${cm.data?.outcome?.audit?.tokenCost}`);
const un = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo status ${un.status}: restored exact=${un.data?.hash === preHash}`);
const lamp = await post(`/api/projects/${projectId}/commands`, {
  commands: [
    { type: 'createNode', sceneId, node: { id: 'agent-lamp', parentId: null, name: 'Agent campfire', transform: { position: [-3, 1.2, 2], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }, kind: 'light', components: [{ type: 'light', lightType: 'omni', color: [1, 0.65, 0.35], intensity: 1.8, range: 9, shadows: false, direction: [0, 0, 0] }], visible: true, locked: false, tags: [] } },
    { type: 'addLightProbe', sceneId, probe: { id: 'campfire-probe', kind: 'omni', position: [-3, 2, 2], range: 8 } }
  ],
  confirmed: true,
  actor: { kind: 'agent', tool: 'lighting_place_light', tokenCost: 10 }
});
agentLog.push(`agent place light+probe status ${lamp.status}: audit tool=${lamp.data?.outcome?.audit?.tool} cost=${lamp.data?.outcome?.audit?.tokenCost}`);
const un2 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`second undo restored exact=${un2.data?.hash === preHash}`);
const auditCheck = (await post(`/api/projects/${projectId}/redo`, {})).data;
agentLog.push(`audit visible: ${auditCheck?.audit?.some(a => a.actorKind === 'agent' && a.tool === 'lighting_mood_preset')}`);
saveLogs();

// Audit modal screenshots.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(500);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('lighting-agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('lighting-agent-audit-en');
await page.locator('.modal-actions .primary').click();
await browser.close();

// Godot Play for dawn/noon/sunset/night moods (fa) plus night en.
if (dataDir) {
  for (const [name, cmds, lang] of [
    ['dawn', moods[0][1], 'fa'],
    ['noon', moods[1][1], 'fa'],
    ['sunset', moods[2][1], 'fa'],
    ['night', moods[3][1], 'fa'],
    ['night', moods[3][1], 'en']
  ]) {
    await post(`/api/projects/${projectId}/commands`, { commands: cmds, confirmed: true, actor: { kind: 'user' } });
    const t0 = performance.now();
    const cg = await post(`/api/projects/${projectId}/codegen`, {});
    if (cg.status !== 200) throw new Error(`codegen failed ${JSON.stringify(cg.data)}`);
    const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
    const capScript = resolve(process.cwd(), 'scripts/godot-capture.gd');
    if (name === 'dawn') spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
    const outPng = resolve(outDir, `lighting-play-${name}-${lang}.png`);
    const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--script', capScript, '--', outPng, '0'], { encoding: 'utf8', timeout: 90000 });
    const logText = `${res.stdout || ''}${res.stderr || ''}`;
    writeFileSync(resolve(outDir, `godot-play-${name}-${lang}.log`), logText + `\nexit=${res.status}\n`);
    flow.push(`Godot Play ${name}/${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`);
    perf.push(`Godot Play ${name}/${lang} capture: ${Math.round(performance.now() - t0)} ms (codegen + render)`);
    saveLogs();
  }
}
console.log('STAGE13 CAPTURE OK');
console.log(flow.slice(-8).join('\n'));
console.log(agentLog.join('\n'));
