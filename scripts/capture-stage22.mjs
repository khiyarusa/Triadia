import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43124';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s22';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-22');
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

const lib = await get('/api/fps/library');
writeFileSync(resolve(outDir, 'fps-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`fps library: template=${lib.data.templateId} v${lib.data.templateVersion} variants=${lib.data.variants.map((v) => v.id).join('/')} tutorialCards=${lib.data.tutorialCards.length} crosshairStyles=${lib.data.crosshairStyles.join('/')}`);

const created = await post('/api/projects', { nameFa: 'میدان تیراندازی', nameEn: 'FPS template slice', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);
const setWeak = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
flow.push(`weak preset set: status=${setWeak.status} preset=${setWeak.data?.outcome?.project?.settings?.preset}`);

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
async function openFps(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(360);
  if ((await page.locator('[data-fps-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'اول‌شخص' : 'FPS';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(320);
  }
  await page.waitForSelector('[data-fps-panel]', { timeout: 9000 });
  await page.waitForTimeout(240);
}
async function setInput(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, String(value));
  await page.waitForTimeout(180);
}
async function setSelect(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, value);
  await page.waitForTimeout(180);
}

await openFps('fa');
await shot('fps-panel-empty-fa');
await switchLang('en');
await shot('fps-panel-empty-en');
await switchLang('fa');

// One-click creation through Command Bus; undo removes the whole template cleanly.
const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await domClick('[data-fps-variant="waves"]');
await domClick('[data-fps-create]');
await waitUntil(async () => Boolean((await getProject()).project.fps?.templateId), 'FPS template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI FPS waves template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
flow.push(`UI created FPS waves template: origin=${afterApply.project.templateOrigin} version=${afterApply.project.fps.templateVersion} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} enemies=${afterApply.project.ai.enemies.length} pickups=${afterApply.project.combat.pickups.length} hudWidgets=${afterApply.project.stateUi.hud.widgets.length} menus=${afterApply.project.stateUi.menus.screens.length} tutorialCards=${afterApply.project.fps.tutorialCards.length} lights=${afterApply.project.scenes[0].nodes.filter((n) => n.components.some((c) => c.type === 'light')).length}`);
await page.waitForSelector('[data-fps-controller]', { timeout: 9000 });
await shot('fps-template-fa');
await switchLang('en');
await shot('fps-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo FPS template exact');
flow.push(`UI undo FPS template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) and node count ${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo FPS template exact');
flow.push('UI redo FPS template restored exact post-template hash');

// Controller / viewmodel / crosshair / waves editors via real UI events.
await setInput('[data-fps-sensitivity]', '2.25');
await waitUntil(async () => (await getProject()).project.fps.controller.mouseSensitivity === 2.25, 'sensitivity');
await setInput('[data-fps-fov]', '88');
await waitUntil(async () => (await getProject()).project.fps.controller.fov === 88, 'fov');
await page.locator('[data-fps-invert-y]').evaluate((el) => { el.checked = true; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.fps.controller.invertY === true, 'invertY');
await setInput('[data-fps-sway]', '0.7');
await waitUntil(async () => (await getProject()).project.fps.viewmodel.sway === 0.7, 'sway');
await setSelect('[data-fps-crosshair-style]', 'ring');
await waitUntil(async () => (await getProject()).project.fps.crosshair.style === 'ring', 'crosshair ring');
flow.push('UI FPS edits: sensitivity 2.25, FOV 88, invert-Y true, sway 0.7, crosshair ring');
await shot('fps-controller-fa');
await page.locator('[data-fps-tutorials]').scrollIntoViewIfNeeded();
await page.waitForTimeout(180);
await domClick('[data-fps-tutorial="tut-waves"]');
flow.push('UI clicked tutorial card tut-waves (selects target entity in scene)');
await shot('fps-tutorials-fa');

// Template version update preserves user edits and restores missing tutorial card.
const cur = await getProject();
const oldCfg = JSON.parse(JSON.stringify(cur.project.fps));
oldCfg.templateVersion = 0;
oldCfg.tutorialCards = oldCfg.tutorialCards.filter((c) => c.id !== 'tut-hud');
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setFpsConfig', fps: oldCfg }], actor: { kind: 'user' } });
await page.reload({ waitUntil: 'networkidle' });
await openFps('fa');
await domClick('[data-fps-update]');
await waitUntil(async () => {
  const f = (await getProject()).project.fps;
  return f.templateVersion === 1 && f.tutorialCards.some((c) => c.id === 'tut-hud');
}, 'template version update');
const upd = (await getProject()).project.fps;
flow.push(`UI updateFpsTemplate v0->${upd.templateVersion} kept sensitivity=${upd.controller.mouseSensitivity} fov=${upd.controller.fov} invertY=${upd.controller.invertY} sway=${upd.viewmodel.sway} crosshair=${upd.crosshair.style} tutorialCards=${upd.tutorialCards.length}`);

// Range variant on a second project? Apply via API on this project is covered by tests; create quick range project and report.
const createdRange = await post('/api/projects', { nameFa: 'میدان هدف', nameEn: 'FPS range', template: 'slice' });
const rangeId = createdRange.data.project.id;
await post(`/api/projects/${rangeId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
const rangeRes = await post(`/api/projects/${rangeId}/commands`, { commands: [{ type: 'applyFpsTemplate', variant: 'range' }], actor: { kind: 'user' } });
const rangeProj = rangeRes.data.outcome.project;
writeFileSync(resolve(outDir, 'range-template.json'), JSON.stringify({ origin: rangeProj.templateOrigin, variant: rangeProj.fps.variant, nodes: rangeProj.scenes[0].nodes.length, enemies: rangeProj.ai?.enemies?.length ?? 0, targets: rangeProj.scenes[0].nodes.filter((n) => n.tags.includes('fps_target')).length, drag: rangeProj.fps.controller.mouseSensitivity, touch: rangeProj.fps.controller.touchControls }, null, 2) + '\n');
flow.push(`range variant applied: status=${rangeRes.status} origin=${rangeProj.templateOrigin} enemies=${rangeProj.ai?.enemies?.length ?? 0} targets=${rangeProj.scenes[0].nodes.filter((n) => n.tags.includes('fps_target')).length}`);

// Agent path: preview, unconfirmed 409, confirmed audit, undo exact, audit modal.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.fps));
nextCfg.controller.mouseSensitivity = 2.5;
nextCfg.crosshair.style = 'dot';
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setFpsConfig', fps: nextCfg }] });
agentLog.push(`setFpsConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setFpsConfig', fps: nextCfg }], actor: { kind: 'agent', tool: 'fps_configure_viewmodel', tokenCost: 8 } });
agentLog.push(`agent unconfirmed setFpsConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setFpsConfig', fps: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'fps_configure_viewmodel', tokenCost: 8 } });
agentLog.push(`agent confirmed setFpsConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} sensitivity=${ok.data?.outcome?.project?.fps?.controller?.mouseSensitivity} crosshair=${ok.data?.outcome?.project?.fps?.crosshair?.style}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setFpsConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'fps_configure_viewmodel')}`);
saveLogs();

await openFps('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('fps-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('fps-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

const finalProject = await getProject();
flow.push(`FPS config final: sens=${finalProject.project.fps.controller.mouseSensitivity} fov=${finalProject.project.fps.controller.fov} invertY=${finalProject.project.fps.controller.invertY} crosshair=${finalProject.project.fps.crosshair.style} version=${finalProject.project.fps.templateVersion}`);
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

// Codegen + real Godot headless FPS self-test.
const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen FPS template: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--', '--fps-test=1'], { encoding: 'utf8', timeout: 90000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
const fpsMarkers = stLog.split('\n').filter((l) => l.startsWith('TRIADIA_FPS'));
godotLog.push(...fpsMarkers);
const scriptErrors = /SCRIPT ERROR|Parse Error/.test(stLog);
flow.push(`Godot headless FPS self-test exit=${selftest.status} scriptErrors=${scriptErrors} markers=${fpsMarkers.length} look=${stLog.includes('TRIADIA_FPS_TEST_LOOK:yawChanged=true:pitchChanged=true')} ads=${stLog.includes('TRIADIA_FPS_TEST_ADS:active=true')} muzzle=${stLog.includes('TRIADIA_FPS_TEST_MUZZLE:visible=true')} reload=${stLog.includes('TRIADIA_FPS_TEST_RELOAD:active=true')} done=${stLog.includes('TRIADIA_FPS_TEST_DONE')}`);
perf.push(`headless FPS self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);
saveLogs();

// Real Godot Play frames under Xvfb for the weak FPS template (arena/HUD/crosshair/viewmodel).
const framesDir = resolve(outDir, 'play-frames');
rmSync(framesDir, { recursive: true, force: true });
mkdirSync(framesDir, { recursive: true });
const prefix = resolve(framesDir, 'frame.png');
const xdgMovie = resolve(dataDir, 'xdg-movie');
rmSync(xdgMovie, { recursive: true, force: true });
spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
const tMovie = performance.now();
const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', 'fa', '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '36', '--', '--fps-demo=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-play-fps-fa.log'), mvLog + `\nexit=${mv.status}\n`);
const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
const frameTimes = [...mvLog.matchAll(/frame_ms=([0-9.]+)/g)].map((m) => Number(m[1]));
flow.push(`Godot Play FPS frames=${frames.length} exit=${mv.status} errors=${/ERROR|SCRIPT ERROR/.test(mvLog)} fpsMarkers=${mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_FPS')).length} demoHit=${mvLog.includes('TRIADIA_FPS_MUZZLE')} crouch=${mvLog.includes('TRIADIA_FPS_CROUCH:active=true')}`);
perf.push(`weak FPS Xvfb write-movie 36 frames 1280x720: ${Math.round(performance.now() - tMovie)} ms wall`);
godotLog.push(...mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_FPS')));
for (const [idx, name] of [[4, 'fps-play-fa-idle'], [16, 'fps-play-fa-fire'], [26, 'fps-play-fa-crouch']]) {
  if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `${name}.png`));
}
for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
saveLogs();

// Exported Linux build smoke (Godot 4.8 export template): headless --fps-test on the binary.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'fps-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'fps-export.x86_64');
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
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--', '--fps-test=1'], { encoding: 'utf8', timeout: 90000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_FPS_TEST_DONE') && runLog.includes('TRIADIA_FPS_READY:template=fps-template-v1') && !/SCRIPT ERROR|Parse Error/.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux FPS build smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux FPS build smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported FPS smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'fps-panel-empty-fa', 'fps-panel-empty-en', 'fps-template-fa', 'fps-template-en',
  'fps-controller-fa', 'fps-tutorials-fa', 'fps-agent-audit-fa', 'fps-agent-audit-en',
  'fps-play-fa-idle', 'fps-play-fa-fire', 'fps-play-fa-crouch'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-22-${name.replace('fps-', '')}.png`));
}
saveLogs();
console.log('STAGE22 CAPTURE OK');
console.log(flow.slice(-16).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
