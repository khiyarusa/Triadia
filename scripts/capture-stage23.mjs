import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43125';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s23';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-23');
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

const lib = await get('/api/racing/library');
writeFileSync(resolve(outDir, 'racing-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`racing library: template=${lib.data.templateId} v${lib.data.templateVersion} presets=${lib.data.handlingPresets.join('/')} kinds=${lib.data.vehicleKinds.join('/')}`);

const created = await post('/api/projects', { nameFa: 'مسابقه', nameEn: 'Racing template', template: 'slice' });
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
async function waitUntil(fn, label, tries = 140, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openRacing(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-racing-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'مسابقه' : 'Racing';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-racing-panel]', { timeout: 9000 });
  await page.waitForTimeout(220);
}
async function setInput(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, String(value));
  await page.waitForTimeout(160);
}

await openRacing('fa');
await shot('racing-panel-empty-fa');
await switchLang('en');
await shot('racing-panel-empty-en');
await switchLang('fa');

// One-click racing template through Command Bus; Undo removes cleanly.
const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await setInput('[data-race-seed]', 23);
await domClick('[data-race-create]');
await waitUntil(async () => Boolean((await getProject()).project.racing?.templateId), 'racing template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI racing template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const rc = afterApply.project.racing;
flow.push(`UI created racing circuit: origin=${afterApply.project.templateOrigin} seed=${rc.track.seed} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} checkpoints=${rc.track.checkpoints.length} ai=${rc.aiRacers.length} hudWidgets=${afterApply.project.stateUi.hud.widgets.length} menus=${afterApply.project.stateUi.menus.screens.length} road=${afterApply.project.scenes[0].nodes.filter((n) => n.tags.includes('race_road')).length} barriers=${afterApply.project.scenes[0].nodes.filter((n) => n.tags.includes('race_barrier')).length}`);
await page.waitForSelector('[data-race-handling]', { timeout: 9000 });
await shot('racing-template-fa');
await switchLang('en');
await shot('racing-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo racing template exact');
flow.push(`UI undo racing template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo racing template exact');
flow.push('UI redo racing template restored exact post-template hash');

// UI handling/track/camera edits.
await domClick('[data-race-preset="drift"]');
await waitUntil(async () => (await getProject()).project.racing.vehicle.preset === 'drift', 'drift preset');
await setInput('[data-race-max-speed]', 33);
await waitUntil(async () => (await getProject()).project.racing.vehicle.maxSpeed === 33, 'max speed');
await setInput('[data-race-steering]', 2.05);
await waitUntil(async () => Math.abs((await getProject()).project.racing.vehicle.steering - 2.05) < 1e-6, 'steering');
await setInput('[data-race-laps]', 2);
await waitUntil(async () => (await getProject()).project.racing.track.laps === 2, 'laps 2');
await setInput('[data-race-kick]', 16);
await waitUntil(async () => (await getProject()).project.racing.camera.kickAmount === 16, 'fov kick');
flow.push(`UI racing edits: drift preset, maxSpeed 33, steering 2.05, laps 2, camera FOV kick 16`);
await shot('racing-handling-fa');
await domClick('[data-race-validate]');
await page.waitForSelector('[data-race-lap-result]', { timeout: 9000 });
const lapText = (await page.locator('[data-race-lap-result]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI lap validation: ${lapText}`);
await page.locator('[data-race-lap-result]').scrollIntoViewIfNeeded();
await page.waitForTimeout(200);
await shot('racing-validation-fa');
await switchLang('en');
await shot('racing-validation-en');
await switchLang('fa');

// Agent path.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.racing));
nextCfg.vehicle.maxSpeed = 35;
nextCfg.vehicle.steering = 2.2;
nextCfg.camera.kickAmount = 18;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setRacingConfig', racing: nextCfg }] });
agentLog.push(`setRacingConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setRacingConfig', racing: nextCfg }], actor: { kind: 'agent', tool: 'racing_tune_handling', tokenCost: 10 } });
agentLog.push(`agent unconfirmed setRacingConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setRacingConfig', racing: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'racing_tune_handling', tokenCost: 10 } });
agentLog.push(`agent confirmed setRacingConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} maxSpeed=${ok.data?.outcome?.project?.racing?.vehicle?.maxSpeed} steering=${ok.data?.outcome?.project?.racing?.vehicle?.steering}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setRacingConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const lapRead = await post(`/api/projects/${projectId}/racing/validate-laps`, {});
agentLog.push(`racing_validate_laps read-only status ${lapRead.status}: valid=${lapRead.data?.validation?.valid} laps=${lapRead.data?.validation?.lapsCompleted} lapTime=${lapRead.data?.validation?.lapTimeSecs} hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'racing_tune_handling')}`);
saveLogs();

await openRacing('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('racing-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('racing-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen racing template: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--', '--race-test=1'], { encoding: 'utf8', timeout: 90000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
const raceMarkers = stLog.split('\n').filter((l) => l.startsWith('TRIADIA_RACE'));
godotLog.push(...raceMarkers);
flow.push(`Godot headless racing self-test exit=${selftest.status} errors=${/ERROR|SCRIPT ERROR|Parse Error/.test(stLog)} markers=${raceMarkers.length} laps=${stLog.includes('TRIADIA_RACE_TEST_LAPS:laps=2:finished=true')} wrongWay=${stLog.includes('TRIADIA_RACE_TEST_WRONG_WAY')} reset=${stLog.includes('TRIADIA_RACE_TEST_RESET:onTrack=true')} ai=${stLog.includes('TRIADIA_RACE_TEST_AI:racers=3:moved=true')} done=${stLog.includes('TRIADIA_RACE_TEST_DONE')}`);
perf.push(`headless racing self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);
saveLogs();

const framesDir = resolve(outDir, 'play-frames');
rmSync(framesDir, { recursive: true, force: true });
mkdirSync(framesDir, { recursive: true });
const prefix = resolve(framesDir, 'frame.png');
const xdgMovie = resolve(dataDir, 'xdg-movie');
rmSync(xdgMovie, { recursive: true, force: true });
spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
const tMovie = performance.now();
const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', 'fa', '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '36', '--', '--race-demo=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-play-race-fa.log'), mvLog + `\nexit=${mv.status}\n`);
const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
flow.push(`Godot Play racing frames=${frames.length} exit=${mv.status} errors=${/ERROR|SCRIPT ERROR/.test(mvLog)} fpsMarkers=${mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_RACE')).length} checkpoint=${mvLog.includes('TRIADIA_RACE_CHECKPOINT')} lap=${mvLog.includes('TRIADIA_RACE_LAP')}`);
perf.push(`weak racing Xvfb write-movie 36 frames 1280x720: ${Math.round(performance.now() - tMovie)} ms wall`);
godotLog.push(...mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_RACE')));
for (const [idx, name] of [[4, 'racing-play-fa-start'], [18, 'racing-play-fa-turn'], [30, 'racing-play-fa-chase']]) {
  if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `${name}.png`));
}
for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
saveLogs();

// Exported Linux build smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'race-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'race-export.x86_64');
  const tExp = performance.now();
  const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 180000 });
  const exLog = `${ex.stdout || ''}${ex.stderr || ''}`;
  const exportMs = Math.round(performance.now() - tExp);
  const size = existsSync(exe) ? statSync(exe).size : 0;
  let smokeLog = `export exit=${ex.status} bytes=${size} exportMs=${exportMs}\n${exLog}\n`;
  let smokeOk = ex.status === 0 && size > 0;
  if (smokeOk) {
    const env = { ...process.env, XDG_DATA_HOME: resolve(dataDir, 'xdg-export') };
    rmSync(env.XDG_DATA_HOME, { recursive: true, force: true });
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--', '--race-test=1'], { encoding: 'utf8', timeout: 90000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_RACE_TEST_DONE') && runLog.includes('TRIADIA_RACE_READY:template=racing-template-v1') && !/SCRIPT ERROR|Parse Error|ERROR:/.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux racing build smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux racing build smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported racing smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'racing-panel-empty-fa', 'racing-panel-empty-en', 'racing-template-fa', 'racing-template-en',
  'racing-handling-fa', 'racing-validation-fa', 'racing-validation-en',
  'racing-agent-audit-fa', 'racing-agent-audit-en',
  'racing-play-fa-start', 'racing-play-fa-turn', 'racing-play-fa-chase'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-23-${name.replace('racing-', '')}.png`));
}
saveLogs();
console.log('STAGE23 CAPTURE OK');
console.log(flow.slice(-14).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
