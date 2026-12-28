import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43127';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s25';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-25');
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

const lib = await get('/api/platformer/library');
writeFileSync(resolve(outDir, 'platformer-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`platformer library: template=${lib.data.templateId} v${lib.data.templateVersion} presets=${lib.data.feelPresets.join('/')} platforms=${lib.data.platformKinds.join('/')} hazards=${lib.data.hazardKinds.join('/')}`);

const created = await post('/api/projects', { nameFa: 'پلتفرمر', nameEn: 'Platformer pack', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });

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
  await page.waitForTimeout(220);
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
  await page.waitForTimeout(220);
}
async function domClick(sel, nth = 0) {
  await page.locator(sel).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(160);
}
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
const getHash = async () => (await getProject()).hash;
async function waitUntil(fn, label, tries = 160, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openPlatformer(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-platformer-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'پلتفرمر' : 'Platformer';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-platformer-panel]', { timeout: 9000 });
  await page.waitForTimeout(220);
}
async function setInput(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, String(value));
  await page.waitForTimeout(180);
}
async function scrollTo(sel) {
  await page.locator(sel).evaluate((el) => el.scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(220);
}

await openPlatformer('fa');
await shot('platformer-panel-empty-fa');
await switchLang('en');
await shot('platformer-panel-empty-en');
await switchLang('fa');

const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await setInput('[data-pf-seed]', 25);
await domClick('[data-pf-create]');
await waitUntil(async () => Boolean((await getProject()).project.platformer?.templateId), 'platformer template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI platformer template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const pc = afterApply.project.platformer;
flow.push(`UI created platformer pack: origin=${afterApply.project.templateOrigin} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} levels=${pc.levels.length} platforms=${pc.levels.reduce((s, l) => s + l.platforms.length, 0)} hazards=${pc.levels.reduce((s, l) => s + l.hazards.length, 0)} collectibles=${pc.levels.reduce((s, l) => s + l.collectibles.length, 0)} checkpoints=${pc.levels.reduce((s, l) => s + l.checkpointNodeIds.length, 0)} feel=${pc.movement.preset}`);
await page.waitForSelector('[data-platformer-template]', { timeout: 9000 });
await shot('platformer-template-fa');
await switchLang('en');
await shot('platformer-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo platformer template exact');
flow.push(`UI undo platformer template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo platformer template exact');
flow.push('UI redo platformer template restored exact post-template hash');

// Reachability validation in the UI.
await domClick('[data-pf-validate]');
await page.waitForSelector('[data-pf-reachability]', { timeout: 9000 });
const reachText = (await page.locator('[data-pf-reachability]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI reachability report: ${reachText}`);
await scrollTo('[data-pf-reach-box]');
await shot('platformer-reachability-fa');
await switchLang('en');
await shot('platformer-reachability-en');
await switchLang('fa');

// Movement feel preset + tuning edits.
await domClick('[data-pf-feel="floaty"]');
await waitUntil(async () => (await getProject()).project.platformer.movement.preset === 'floaty', 'floaty feel');
await setInput('[data-pf-run-speed]', 6.6);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.movement.runSpeed - 6.6) < 1e-6, 'run speed 6.6');
await setInput('[data-pf-jump-height]', 3.4);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.movement.jumpHeight - 3.4) < 1e-6, 'jump height 3.4');
await setInput('[data-pf-coyote]', 0.17);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.movement.coyoteTime - 0.17) < 1e-6, 'coyote 0.17');
await setInput('[data-pf-buffer]', 0.18);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.movement.jumpBuffer - 0.18) < 1e-6, 'buffer 0.18');
await setInput('[data-pf-camera-lookahead]', 3.2);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.camera.lookahead - 3.2) < 1e-6, 'lookahead 3.2');
flow.push('UI movement/camera edits: floaty preset, runSpeed 6.6, jumpHeight 3.4, coyote 0.17, buffer 0.18, lookahead 3.2');
await scrollTo('[data-pf-movement]');
await shot('platformer-movement-fa');
await switchLang('en');
await shot('platformer-movement-en');
await switchLang('fa');

// Levels, platform path editor, hazards.
await scrollTo('[data-pf-levels]');
await setInput('[data-pf-par-time]', 26);
await waitUntil(async () => (await getProject()).project.platformer.levels[0].parTimeSecs === 26, 'par time 26');
const firstPlat = pc.levels[0].platforms[0];
await setInput(`[data-pf-platform="${firstPlat.id}"] [data-pf-platform-speed]`, 1.9);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.levels[0].platforms[0].speed - 1.9) < 1e-6, 'platform speed 1.9');
await domClick(`[data-pf-platform="${firstPlat.id}"] [data-pf-add-path-point]`);
await waitUntil(async () => (await getProject()).project.platformer.levels[0].platforms[0].path.length === 4, 'path point added');
const firstHaz = pc.levels[0].hazards[0];
await setInput(`[data-pf-hazard="${firstHaz.id}"] [data-pf-hazard-damage]`, 30);
await waitUntil(async () => Math.abs((await getProject()).project.platformer.levels[0].hazards[0].damage - 30) < 1e-6, 'hazard damage 30');
flow.push(`UI level/platform/hazard edits: parTime 26, platform speed 1.9, path points ${pc.levels[0].platforms[0].path.length}->4, hazard damage 30`);
await shot('platformer-levels-fa');
await switchLang('en');
await shot('platformer-levels-en');
await switchLang('fa');

// Economy / flow edits.
await scrollTo('[data-pf-flow]');
await setInput('[data-pf-lives]', 5);
await waitUntil(async () => (await getProject()).project.platformer.flow.maxLives === 5, 'lives 5');
await setInput('[data-pf-coin-value]', 12);
await waitUntil(async () => (await getProject()).project.platformer.economy.coinValue === 12, 'coin value 12');
await setInput('[data-pf-grade-s]', 85);
await waitUntil(async () => (await getProject()).project.platformer.economy.gradeS === 85, 'grade S 85');
await page.locator('[data-pf-speedrun]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.platformer.flow.speedrunMode === false, 'speedrun toggled off');
await page.locator('[data-pf-speedrun]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.platformer.flow.speedrunMode === true, 'speedrun toggled back on');
flow.push('UI flow/economy edits: maxLives 5, coinValue 12, gradeS 85, speedrun toggle on->off->on verified');
await shot('platformer-flow-fa');
await switchLang('en');
await shot('platformer-flow-en');
await switchLang('fa');

// Agent path.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.platformer));
nextCfg.movement.runSpeed = 6.8;
nextCfg.flow.maxLives = 4;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setPlatformerConfig', platformer: nextCfg }] });
agentLog.push(`setPlatformerConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPlatformerConfig', platformer: nextCfg }], actor: { kind: 'agent', tool: 'platformer_tune_movement', tokenCost: 8 } });
agentLog.push(`agent unconfirmed setPlatformerConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPlatformerConfig', platformer: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'platformer_tune_movement', tokenCost: 8 } });
agentLog.push(`agent confirmed setPlatformerConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} runSpeed=${ok.data?.outcome?.project?.platformer?.movement?.runSpeed} lives=${ok.data?.outcome?.project?.platformer?.flow?.maxLives}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setPlatformerConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const reachRead = await post(`/api/projects/${projectId}/platformer/validate-reachability`, {});
agentLog.push(`platformer_validate_reachability read-only status ${reachRead.status}: valid=${reachRead.data?.report?.valid} jumpHeight=${reachRead.data?.report?.jump?.maxHeight} jumpDistance=${reachRead.data?.report?.jump?.distanceFlat} gaps=${reachRead.data?.report?.levels?.reduce((s, l) => s + l.checkedGaps, 0)} hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'platformer_tune_movement')}`);
saveLogs();

await openPlatformer('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('platformer-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('platformer-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

// Godot codegen + headless self-test.
const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen platformer pack: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--pf-force-touch=1', '--pf-test=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
const markers = stLog.split('\n').filter((l) => l.startsWith('TRIADIA_PF_'));
godotLog.push(...markers);
const realErrors = /SCRIPT ERROR|Parse Error|^ERROR:/m.test(stLog);
flow.push(`Godot headless platformer self-test exit=${selftest.status} errors=${realErrors} markers=${markers.length} jump=${stLog.includes('TRIADIA_PF_TEST_JUMP:') && stLog.includes(':within=true')} carry=${stLog.includes('TRIADIA_PF_TEST_CARRY:') && stLog.includes(':ok=true')} reach=${stLog.includes('TRIADIA_PF_TEST_REACH:gaps=9:valid=true')} hazard=${stLog.includes(':respawnedAtCheckpoint=true:ok=true')} economy=${stLog.includes('TRIADIA_PF_TEST_ECONOMY:')} flow=${stLog.includes('TRIADIA_PF_TEST_FLOW:')} platforms=${stLog.includes('TRIADIA_PF_TEST_PLATFORMS:kinds=5')} camera=${stLog.includes('TRIADIA_PF_TEST_CAMERA:')} touch=${stLog.includes('TRIADIA_PF_TEST_TOUCH:left=true:right=true:jump=true:dash=true:ok=true')} save=${stLog.includes('TRIADIA_PF_TEST_SAVE:ok=true')} done=${stLog.includes('TRIADIA_PF_TEST_DONE')}`);
perf.push(`headless platformer self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);
saveLogs();

// Real Godot Play capture fa + en (3 levels + world map/level select).
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `play-frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdgMovie = resolve(dataDir, `xdg-movie-${lang}`);
  rmSync(xdgMovie, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
  const tMovie = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '54', '--', '--skip-menu=1', '--pf-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
  const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-platformer-${lang}.log`), mvLog + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  flow.push(`Godot Play platformer ${lang} frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|^ERROR:/m.test(mvLog)} levels=${(mvLog.match(/TRIADIA_PF_LEVEL:/g) || []).length} worldMap=${mvLog.includes('TRIADIA_PF_WORLD_MAP')}`);
  perf.push(`weak platformer Xvfb write-movie 54 frames 1280x720 ${lang}: ${Math.round(performance.now() - tMovie)} ms wall`);
  godotLog.push(...mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_PF_')));
  const picks = [[10, 'level1'], [28, 'level2'], [42, 'level3'], [52, 'worldmap']];
  for (const [idx, name] of picks) {
    if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `platformer-play-${lang}-${name}.png`));
  }
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}

// Exported Linux build smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'platformer-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'platformer-export.x86_64');
  const tExp = performance.now();
  const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 240000 });
  const exLog = `${ex.stdout || ''}${ex.stderr || ''}`;
  const exportMs = Math.round(performance.now() - tExp);
  const size = existsSync(exe) ? statSync(exe).size : 0;
  let smokeLog = `export exit=${ex.status} bytes=${size} exportMs=${exportMs}\n${exLog}\n`;
  let smokeOk = ex.status === 0 && size > 0;
  if (smokeOk) {
    const env = { ...process.env, XDG_DATA_HOME: resolve(dataDir, 'xdg-export') };
    rmSync(env.XDG_DATA_HOME, { recursive: true, force: true });
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--language', 'fa', '--', '--skip-menu=1', '--pf-force-touch=1', '--pf-test=1'], { encoding: 'utf8', timeout: 180000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_PF_TEST_DONE') && runLog.includes('TRIADIA_PF_READY:template=platformer-template-v1') && runLog.includes('TRIADIA_PF_TEST_SAVE:ok=true') && !/SCRIPT ERROR|Parse Error|^ERROR:/m.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux platformer build smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux platformer build smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported platformer smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'platformer-panel-empty-fa', 'platformer-panel-empty-en', 'platformer-template-fa', 'platformer-template-en',
  'platformer-reachability-fa', 'platformer-reachability-en',
  'platformer-movement-fa', 'platformer-movement-en',
  'platformer-levels-fa', 'platformer-levels-en',
  'platformer-flow-fa', 'platformer-flow-en',
  'platformer-agent-audit-fa', 'platformer-agent-audit-en',
  'platformer-play-fa-level1', 'platformer-play-fa-level2', 'platformer-play-fa-level3', 'platformer-play-fa-worldmap',
  'platformer-play-en-level1', 'platformer-play-en-level2', 'platformer-play-en-level3', 'platformer-play-en-worldmap'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-25-${name.replace('platformer-', '')}.png`));
}
saveLogs();
console.log('STAGE25 CAPTURE OK');
console.log(flow.slice(-14).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
