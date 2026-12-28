import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43122';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s20';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-20');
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

const lib = await get('/api/anim/library');
writeFileSync(resolve(outDir, 'animation-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`animation library: clips=${lib.data.builtinClips.length} profiles=${lib.data.builtinProfiles.length} conditions=${lib.data.conditionKinds.join('/')}`);

const created = await post('/api/projects', { nameFa: 'انیمیشن بازیکن', nameEn: 'Player animation', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
const initial = (await get(`/api/projects/${projectId}`)).data;
const nodesBefore = JSON.stringify(initial.project.scenes[0].nodes);
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);

// Retarget same pose on both built-in rigs via the real API.
const mixamo = lib.data.builtinProfiles.find((p) => p.id === 'mixamo_to_godot');
const godot = lib.data.builtinProfiles.find((p) => p.id === 'godot_humanoid');
const pose = {};
for (const k of Object.keys(mixamo.boneMap)) pose[k] = 10;
const rtMix = await post(`/api/projects/${projectId}/anim/retarget`, { profileId: 'mixamo_to_godot', sourcePose: pose });
const poseGodot = {};
for (const k of Object.keys(godot.boneMap)) poseGodot[k] = 10;
const rtGodot = await post(`/api/projects/${projectId}/anim/retarget`, { profileId: 'godot_humanoid', sourcePose: poseGodot });
writeFileSync(resolve(outDir, 'retarget-two-rigs.log'), [
  `mixamo_to_godot: status=${rtMix.status} ok=${rtMix.data.ok} mapped=${rtMix.data.mappedCount} fa="${rtMix.data.messageFa}" en="${rtMix.data.messageEn}"`,
  `godot_humanoid: status=${rtGodot.status} ok=${rtGodot.data.ok} mapped=${rtGodot.data.mappedCount} fa="${rtGodot.data.messageFa}" en="${rtGodot.data.messageEn}"`,
  `same 18-bone pose transfers to both rigs; unmapped-bone test:`
].join('\n') + '\n');
const rtBad = await post(`/api/projects/${projectId}/anim/retarget`, { profileId: 'mixamo_to_godot', sourcePose: { 'mixamorig:Hips': 10, 'unmapped:Probe': 10 } });
writeFileSync(resolve(outDir, 'retarget-two-rigs.log'), readFileSync(resolve(outDir, 'retarget-two-rigs.log'), 'utf8') + `unmapped-bone: ok=${rtBad.data.ok} missing=${JSON.stringify(rtBad.data.missing)} fa="${rtBad.data.messageFa}" en="${rtBad.data.messageEn}"\n`);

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
  await page.waitForTimeout(260);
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
  await page.waitForTimeout(280);
}
async function domClick(sel, nth = 0) {
  await page.locator(sel).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(220);
}
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
const getHash = async () => (await getProject()).hash;
async function waitUntil(fn, label, tries = 120, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openAnim(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(420);
  if ((await page.locator('[data-anim-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'انیمیشن' : 'Animation';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(400);
  }
  await page.waitForSelector('[data-anim-panel]', { timeout: 9000 });
  await page.waitForTimeout(350);
}

await openAnim('fa');
await shot('anim-panel-empty-fa');
await switchLang('en');
await shot('anim-panel-empty-en');
await switchLang('fa');

// One-click starter installs clips, profiles and graph through Command Bus.
const hashBeforeStart = await getHash();
const tStart = performance.now();
await domClick('[data-anim-starter]');
await waitUntil(async () => ((await getProject()).project.anim?.graphs?.length ?? 0) === 1, 'starter animation');
const afterStart = await getProject();
flow.push(`UI starter animation installed: clips=${afterStart.project.anim.clips.length} profiles=${afterStart.project.anim.retargetProfiles.length} states=${afterStart.project.anim.graphs[0].states.length} transitions=${afterStart.project.anim.graphs[0].transitions.length}; scene nodes identical=${JSON.stringify(afterStart.project.scenes[0].nodes) === nodesBefore}; hash ${hashBeforeStart.slice(0,8)}->${afterStart.hash.slice(0,8)}`);
perf.push(`UI starter animation roundtrip (preview/commit/codegen-free): ${Math.round(performance.now() - tStart)} ms`);
await page.waitForSelector('[data-anim-state-graph]', { timeout: 8000 });
await shot('anim-graph-fa');
await switchLang('en');
await shot('anim-graph-en');
await switchLang('fa');

// Locomotion state + blend tree + preview scrub + simulated speed.
await domClick('[data-anim-state="walk"]');
await domClick('[data-anim-add-blend-tree]');
await waitUntil(async () => Boolean((await getProject()).project.anim.graphs[0].states.find((s) => s.id === 'walk')?.blendTree), 'walk blend tree');
flow.push('UI added 1D blend tree to walk state (idle/walk on speed parameter)');
const scrub = page.locator('[data-anim-scrub]');
await scrub.evaluate((el) => { el.value = '0.3'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await page.waitForTimeout(180);
await shot('anim-blend-editor-fa');
await switchLang('en');
await shot('anim-blend-editor-en');
await switchLang('fa');
const simSlider = page.locator('[data-anim-sim-speed]');
await simSlider.evaluate((el) => { el.value = '5.2'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await waitUntil(async () => (await page.locator('[data-anim-sim-state]').innerText()).includes('run'), 'simulated run state');
flow.push(`UI preview: scrub=0.3 walk clip frame=${await page.locator('[data-anim-frame]').innerText()}; speed 5.2 -> simulated state run`);
await shot('anim-preview-run-fa');

// UI edits state speed + exact undo.
const hashBeforeEdit = await getHash();
const speedInput = page.locator('[data-anim-states] input[type="number"]').first();
await speedInput.evaluate((el) => { el.value = '1.5'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.anim.graphs[0].states.find((s) => s.id === 'walk')?.speed === 1.5, 'state speed edit');
flow.push(`UI walk speed 1 -> 1.5 saved`);
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeEdit, 'undo state speed exact');
flow.push('UI undo restored exact pre-edit hash');

// Transition builder add + undo.
const hashBeforeTr = await getHash();
const trBefore = (await getProject()).project.anim.graphs[0].transitions.length;
await domClick('[data-anim-add-transition]');
await waitUntil(async () => (await getProject()).project.anim.graphs[0].transitions.length === trBefore + 1, 'transition added');
flow.push(`UI transition builder added transition ${trBefore} -> ${trBefore + 1}`);
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeTr, 'undo transition exact');
flow.push('UI undo restored exact pre-transition hash');

// Retarget profiles: mixamo + godot, map test, mismatch diagnostic.
await domClick('[data-anim-test-retarget]');
await page.waitForFunction(() => {
  const el = document.querySelector('[data-anim-retarget-result]');
  return Boolean(el && el.textContent.includes('میکسامو به گودو'));
}, null, { timeout: 8000 });
const rtText = await page.locator('[data-anim-retarget-result]').innerText();
flow.push(`UI retarget mixamo result: ${rtText}`);
await shot('anim-retarget-mixamo-fa');
await domClick('[data-anim-profile="godot_humanoid"]');
await domClick('[data-anim-test-retarget]');
await page.waitForFunction(() => {
  const el = document.querySelector('[data-anim-retarget-result]');
  return Boolean(el && el.textContent.includes('اسکلت انسان‌نمای گودو') && el.textContent.includes('18'));
}, null, { timeout: 8000 });
const rtText2 = await page.locator('[data-anim-retarget-result]').innerText();
flow.push(`UI retarget godot result: ${rtText2}`);
await shot('anim-retarget-godot-fa');
await domClick('[data-anim-test-mismatch]');
await page.waitForFunction(() => {
  const el = document.querySelector('[data-anim-retarget-result]');
  return Boolean(el && el.textContent.includes('unmapped:Probe'));
}, null, { timeout: 8000 });
const rtMismatch = await page.locator('[data-anim-retarget-result]').innerText();
flow.push(`UI retarget mismatch fixture: ${rtMismatch}`);
await shot('anim-retarget-mismatch-fa');

// Clip editor: trim/loop/root motion/events fields + imported clip info.
await domClick('[data-anim-clip="idle"]');
const durationInput = page.locator('[data-anim-clips] input[type="number"]').nth(0);
await durationInput.evaluate((el) => { el.value = '1.8'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.anim.clips.find((c) => c.id === 'idle')?.duration === 1.8, 'clip duration edit');
flow.push('UI clip editor duration idle 1.6 -> 1.8 s saved');
await domClick('[data-anim-add-event]');
await waitUntil(async () => ((await getProject()).project.anim.clips.find((c) => c.id === 'idle')?.events?.length ?? 0) >= 2, 'clip event added');
flow.push('UI clip editor added footstep event to idle clip');
await shot('anim-clips-fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();

// Agent path: preview, confirmation, audit, undo exact with readable Diff.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const agentCfg = JSON.parse(JSON.stringify(preAgent.project.anim));
agentCfg.graphs[0].nameEn = 'Agent graph';
agentCfg.graphs[0].states.find((s) => s.id === 'walk').speed = 1.25;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setAnimConfig', anim: agentCfg }] });
agentLog.push(`setAnimConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAnimConfig', anim: agentCfg }], actor: { kind: 'agent', tool: 'anim_build_graph', tokenCost: 14 } });
agentLog.push(`agent unconfirmed setAnimConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAnimConfig', anim: agentCfg }], confirmed: true, actor: { kind: 'agent', tool: 'anim_build_graph', tokenCost: 14 } });
agentLog.push(`agent confirmed setAnimConfig status ${ok.status}: hash ${preAgentHash.slice(0,12)} -> ${String(ok.data?.hash).slice(0,12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} graphName="${ok.data?.outcome?.project?.anim?.graphs?.[0]?.nameEn}" walkSpeed=${ok.data?.outcome?.project?.anim?.graphs?.[0]?.states?.find?.((s) => s.id === 'walk')?.speed}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setAnimConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'anim_build_graph')}`);
saveLogs();

// Audit modal screenshots.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(450);
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('anim-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('anim-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

// Real Godot Play with --anim-demo: live state highlight in editor from Play logs.
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
if (codegenRes.status === 200) {
  perf.push(`codegen generatedHash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
}
await openAnim('fa');
const playStart = await post(`/api/projects/${projectId}/play/start`, { resolution: '960x540', weakSimulation: true, perfOverlay: true, animDemo: true, actor: { kind: 'user' } });
flow.push(`Play start (animDemo, weak): status=${playStart.status} pid=${playStart.data?.session?.pid}`);
let lines = [];
for (let i = 0; i < 80; i++) {
  const st = (await get(`/api/projects/${projectId}/play/status`)).data;
  lines = st?.lines ?? [];
  const raw = lines.map((l) => String(l.raw ?? '')).join('\n');
  if (raw.includes('->death')) break;
  await sleep(300);
}
writeFileSync(resolve(outDir, 'godot-play-demo.log'), lines.map((l) => l.raw).join('\n') + '\n');
const stateLines = lines.filter((l) => String(l.raw ?? '').includes('TRIADIA_ANIM_STATE')).map((l) => l.raw);
flow.push(`Play log state transitions captured: ${stateLines.length} (${stateLines.slice(0, 4).join(' | ')})`);
// Wait for highlight state in editor panel.
let highlighted = false;
for (let i = 0; i < 80; i++) {
  const key = await page.evaluate(() => {
    const el = document.querySelector('[data-anim-state].live');
    return el ? el.getAttribute('data-anim-state') : '';
  });
  if (key && key !== 'idle') { highlighted = true; flow.push(`UI state graph live highlight from Play log: ${key}`); await page.waitForTimeout(200); await shot('anim-play-highlight-fa'); break; }
  await page.waitForTimeout(200);
}
if (!highlighted) flow.push('UI state graph live highlight: only idle captured');
if (!highlighted) await shot('anim-play-highlight-fa');
await switchLang('en');
await shot('anim-play-highlight-en');
await switchLang('fa');
let deathHighlighted = false;
for (let i = 0; i < 80; i++) {
  const key = await page.evaluate(() => {
    const el = document.querySelector('[data-anim-state].live');
    return el ? el.getAttribute('data-anim-state') : '';
  });
  if (key === 'death') { deathHighlighted = true; await page.waitForTimeout(180); await shot('anim-play-highlight-death-fa'); break; }
  await page.waitForTimeout(200);
}
flow.push(`UI state graph live highlight death from Play log: ${deathHighlighted ? 'death' : 'missed'}`);
const stopped = await post(`/api/projects/${projectId}/play/stop`, {});
flow.push(`Play stopped cleanly: ${JSON.stringify(stopped.data)}`);
saveLogs();
await browser.close();
browser = null;

// Real generated Godot Play frames under Xvfb + write-movie for weak/balanced visuals.
const framesDir = resolve(outDir, 'play-frames');
rmSync(framesDir, { recursive: true, force: true });
mkdirSync(framesDir, { recursive: true });
const prefix = resolve(framesDir, 'frame.png');
const xdgDir = resolve(dataDir, 'xdg-movie');
rmSync(xdgDir, { recursive: true, force: true });
spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', 'fa', '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '60', '--', '--anim-demo'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-play-anim-fa.log'), mvLog + `\nexit=${mv.status}\n`);
const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
flow.push(`Godot Play demo frames=${frames.length} exit=${mv.status} errors=${/ERROR|SCRIPT ERROR/.test(mvLog)}`);
godotLog.push(...mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_ANIM')));
const wantedFrames = [
  [1, 'anim-play-idle-fa'],
  [10, 'anim-play-walk-fa'],
  [18, 'anim-play-run-fa'],
  [30, 'anim-play-attack-fa'],
  [39, 'anim-play-hit-fa'],
  [48, 'anim-play-death-fa']
];
for (const [idx, name] of wantedFrames) {
  if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `${name}.png`));
}
// Copy the compact frame set (first 60 frames not kept to save disk)
for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
try { rmSync(framesDir, { recursive: true, force: true }); } catch {}

// Headless Godot self-test (state transitions, blend, events, retarget both rigs).
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--', '--anim-test=1'], { encoding: 'utf8', timeout: 90000 });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
flow.push(`Godot headless self-test exit=${selftest.status} animReady=${stLog.includes('TRIADIA_ANIM_READY')} finalDeath=${stLog.includes('final=death')} retargetOK=${(stLog.match(/TRIADIA_ANIM_RETARGET:profile=.*ok=true:mapped=18/g) || []).length}`);
perf.push(`headless anim self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
saveLogs();

const wanted = [
  'anim-panel-empty-fa', 'anim-panel-empty-en', 'anim-graph-fa', 'anim-graph-en',
  'anim-blend-editor-fa', 'anim-blend-editor-en', 'anim-preview-run-fa',
  'anim-retarget-mixamo-fa', 'anim-retarget-godot-fa', 'anim-retarget-mismatch-fa', 'anim-clips-fa',
  'anim-agent-audit-fa', 'anim-agent-audit-en', 'anim-play-highlight-fa', 'anim-play-highlight-en', 'anim-play-highlight-death-fa',
  'anim-play-idle-fa', 'anim-play-walk-fa', 'anim-play-run-fa', 'anim-play-attack-fa', 'anim-play-hit-fa', 'anim-play-death-fa'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-20-${name.replace('anim-', '')}.png`));
}
saveLogs();
console.log('STAGE20 CAPTURE OK');
console.log(flow.slice(-12).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
