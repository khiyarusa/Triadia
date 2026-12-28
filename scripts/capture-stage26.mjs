import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43128';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s26';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-26');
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

const lib = await get('/api/vfx/library');
writeFileSync(resolve(outDir, 'vfx-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`vfx library: template=${lib.data.templateId} v${lib.data.templateVersion} presets=${lib.data.presets.length} budgets weak=${lib.data.budgets.weak.maxParticles}/ultra=${lib.data.budgets.ultra.maxParticles} mapping=${lib.data.godotMapping.length}`);

const created = await post('/api/projects', { nameFa: 'جلوه‌ها', nameEn: 'VFX board', template: 'slice' });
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
async function openVfx(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-vfx-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'جلوه‌ها' : 'VFX';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-vfx-panel]', { timeout: 9000 });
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

await openVfx('fa');
await shot('vfx-panel-empty-fa');
await switchLang('en');
await shot('vfx-panel-empty-en');
await switchLang('fa');

const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await setInput('[data-vfx-seed]', 26);
await domClick('[data-vfx-create]');
await waitUntil(async () => Boolean((await getProject()).project.vfx?.templateId), 'vfx template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI VFX template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const vc = afterApply.project.vfx;
flow.push(`UI created VFX board: origin=${afterApply.project.templateOrigin} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} emitters=${vc.emitters.length} presets=${[...new Set(vc.emitters.map((e) => e.preset))].length} trails=${vc.trails.length} decals=${vc.decals.length} weather=${vc.weather.kind}/${vc.weather.density} hour=${afterApply.project.scenes[0].environment.timeOfDay} fog=${afterApply.project.scenes[0].environment.fogEnabled}`);
await page.waitForSelector('[data-vfx-template]', { timeout: 9000 });
await shot('vfx-template-fa');
await switchLang('en');
await shot('vfx-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo vfx template exact');
flow.push(`UI undo VFX template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo vfx template exact');
flow.push('UI redo VFX template restored exact post-template hash');

// Budget check in UI.
await domClick('[data-vfx-check]');
await page.waitForSelector('[data-vfx-budget]', { timeout: 9000 });
const budgetText = (await page.locator('[data-vfx-budget]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI VFX budget: ${budgetText}`);
await scrollTo('[data-vfx-budget-section]');
await shot('vfx-budget-fa');
await switchLang('en');
await shot('vfx-budget-en');
await switchLang('fa');

// Live preset previews + emitter/curve edits.
const previewCount = await page.locator('[data-vfx-preset]').count();
await domClick('[data-vfx-preset="fire"]');
flow.push(`UI live preset previews: ${previewCount} cards (CSS animated, no video); fire selected`);
const firstEmitter = vc.emitters[0];
await scrollTo('[data-vfx-presets]');
await shot('vfx-presets-fa');
await switchLang('en');
await shot('vfx-presets-en');
await switchLang('fa');
await scrollTo('[data-vfx-emitters]');
await setInput(`[data-vfx-emitter="${firstEmitter.id}"] [data-vfx-amount]`, 95);
await waitUntil(async () => (await getProject()).project.vfx.emitters[0].amount === 95, 'emitter amount 95');
await setInput(`[data-vfx-emitter="${firstEmitter.id}"] [data-vfx-curve-end]`, 1.5);
await waitUntil(async () => Math.abs((await getProject()).project.vfx.emitters[0].sizeCurve.end - 1.5) < 1e-6, 'curve end 1.5');
await page.locator(`[data-vfx-emitter="${firstEmitter.id}"] [data-vfx-easing]`).evaluate((el) => {
  el.value = 'ease_in_out';
  el.dispatchEvent(new Event('change', { bubbles: true }));
});
await waitUntil(async () => (await getProject()).project.vfx.emitters[0].sizeCurve.easing === 'ease_in_out', 'easing ease_in_out');
await setInput(`[data-vfx-emitter="${firstEmitter.id}"] [data-vfx-flash]`, 0.5);
await waitUntil(async () => (await getProject()).project.vfx.emitters[0].flashIntensity === 0.5, 'flash 0.5');
flow.push('UI emitter edits: fire amount 80->95, sizeCurve end 1.5 + easing ease_in_out, flashIntensity 0.5');
await shot('vfx-emitters-fa');
await switchLang('en');
await shot('vfx-emitters-en');
await switchLang('fa');

// Weather + accessibility.
await scrollTo('[data-vfx-weather-section]');
await setInput('[data-vfx-density]', 0.8);
await waitUntil(async () => Math.abs((await getProject()).project.vfx.weather.density - 0.8) < 1e-6, 'weather density 0.8');
await setInput('[data-vfx-fog]', 0.04);
await waitUntil(async () => Math.abs((await getProject()).project.vfx.weather.fogDensity - 0.04) < 1e-6, 'fog density 0.04');
await setInput('[data-vfx-flash-cap]', 0.25);
await waitUntil(async () => Math.abs((await getProject()).project.vfx.accessibility.flashIntensityCap - 0.25) < 1e-6, 'flash cap 0.25');
await page.locator('[data-vfx-flashing]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.vfx.accessibility.flashingEnabled === false, 'flashing off');
const appliedOff = await page.locator('[data-vfx-flash-applied]').first().getAttribute('data-vfx-flash-applied');
await page.locator('[data-vfx-flashing]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.vfx.accessibility.flashingEnabled === true, 'flashing on');
const appliedOn = await page.locator('[data-vfx-flash-applied]').first().getAttribute('data-vfx-flash-applied');
flow.push(`UI weather/access: density 0.8, fog 0.04, flash cap 0.25; flash toggle off->applied ${appliedOff}, on->applied ${appliedOn}; night hour=${(await getProject()).project.scenes[0].environment.timeOfDay}`);
await shot('vfx-weather-fa');
await switchLang('en');
await shot('vfx-weather-en');
await switchLang('fa');

// Agent path.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.vfx));
nextCfg.emitters[0].amount = 98;
nextCfg.accessibility.flashIntensityCap = 0.2;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setVfxConfig', vfx: nextCfg }] });
agentLog.push(`setVfxConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setVfxConfig', vfx: nextCfg }], actor: { kind: 'agent', tool: 'vfx_tune_curves', tokenCost: 8 } });
agentLog.push(`agent unconfirmed setVfxConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setVfxConfig', vfx: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'vfx_tune_curves', tokenCost: 8 } });
agentLog.push(`agent confirmed setVfxConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} amount=${ok.data?.outcome?.project?.vfx?.emitters?.[0]?.amount} flashCap=${ok.data?.outcome?.project?.vfx?.accessibility?.flashIntensityCap}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setVfxConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const budgetRead = await post(`/api/projects/${projectId}/vfx/budget-check`, {});
agentLog.push(`vfx_budget_check read-only status ${budgetRead.status}: preset=${budgetRead.data?.stats?.preset} requested=${budgetRead.data?.stats?.requestedParticles} capped=${budgetRead.data?.stats?.cappedParticles} max=${budgetRead.data?.stats?.budget?.maxParticles} weather=${budgetRead.data?.stats?.weatherParticles} within=${budgetRead.data?.stats?.withinBudget} hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'vfx_tune_curves')}`);
saveLogs();

await openVfx('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('vfx-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('vfx-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
async function codegenAndImport(tag) {
  const t0 = performance.now();
  const res = await post(`/api/projects/${projectId}/codegen`, {});
  if (res.status !== 200) throw new Error(`codegen failed ${res.status} ${JSON.stringify(res.data)}`);
  perf.push(`codegen VFX ${tag}: ${Math.round(performance.now() - t0)} ms hash=${res.data.report.generatedHash.slice(0, 12)} files=${res.data.report.files.length}`);
  const xdg = resolve(dataDir, `xdg-${tag}`);
  rmSync(xdg, { recursive: true, force: true });
  const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  writeFileSync(resolve(outDir, `godot-import-${tag}.log`), `${imp.stdout || ''}${imp.stderr || ''}\nexit=${imp.status}\n`);
}

// Weak preset: headless self-test, Play capture, exported Linux smoke.
await codegenAndImport('weak');
{
  const xdg = resolve(dataDir, 'xdg-selftest-weak');
  rmSync(xdg, { recursive: true, force: true });
  const tSelf = performance.now();
  const st = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--vfx-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${st.stdout || ''}${st.stderr || ''}`;
  writeFileSync(resolve(outDir, 'godot-selftest-weak.log'), log + `\nexit=${st.status}\n`);
  godotLog.push(...log.split('\n').filter((l) => l.startsWith('TRIADIA_VFX_')));
  const realErrors = /SCRIPT ERROR|Parse Error|^ERROR:/m.test(log);
  flow.push(`Godot headless VFX weak self-test exit=${st.status} errors=${realErrors} counts=${log.includes('TRIADIA_VFX_TEST_COUNTS:') && log.includes(':within=true:ok=true')} presets=${log.includes('TRIADIA_VFX_TEST_PRESETS:presets=10')} collision=${log.includes('TRIADIA_VFX_TEST_COLLISION:')} weather=${log.includes('TRIADIA_VFX_TEST_WEATHER:kind=rain:') && log.includes(':combined=true:')} trails=${log.includes('TRIADIA_VFX_TEST_TRAILS:trails=1:ribbon=true:decals=1:stub=true:ok=true')} flash=${log.includes('TRIADIA_VFX_TEST_FLASH:') && log.includes(':ok=true')} done=${log.includes('TRIADIA_VFX_TEST_DONE')}`);
  perf.push(`headless VFX weak self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${st.status}, ${log.length} bytes)`);
}
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `frames-weak-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdg = resolve(dataDir, `xdg-movie-weak-${lang}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const tMovie = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '36', '--', '--skip-menu=1', '--vfx-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-vfx-weak-${lang}.log`), log + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  flow.push(`Godot Play VFX weak ${lang} frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|^ERROR:/m.test(log)} ready=${log.includes('TRIADIA_VFX_READY:template=vfx-board-v1:version=1:preset=weak')} budget=${log.includes('TRIADIA_VFX_BUDGET:preset=weak')}`);
  perf.push(`weak VFX Xvfb write-movie 36 frames 1280x720 ${lang}: ${Math.round(performance.now() - tMovie)} ms wall`);
  godotLog.push(...log.split('\n').filter((l) => l.startsWith('TRIADIA_VFX_')));
  if (frames[18]) copyFileSync(resolve(framesDir, frames[18]), resolve(outDir, `vfx-play-weak-${lang}.png`));
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}
// Exported Linux weak smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'vfx-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'vfx-export.x86_64');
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
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--language', 'fa', '--', '--skip-menu=1', '--vfx-test=1'], { encoding: 'utf8', timeout: 120000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_VFX_TEST_DONE') && runLog.includes('TRIADIA_VFX_READY:template=vfx-board-v1') && runLog.includes('TRIADIA_VFX_TEST_COUNTS:') && runLog.includes(':ok=true') && !/SCRIPT ERROR|Parse Error|^ERROR:/m.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux VFX weak smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux VFX weak smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported VFX smoke failed: ${smokeLog.slice(0, 600)}`);
}

// Ultra preset: codegen + Play capture.
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], actor: { kind: 'user' } });
await codegenAndImport('ultra');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `frames-ultra-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdg = resolve(dataDir, `xdg-movie-ultra-${lang}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const tMovie = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '36', '--', '--skip-menu=1', '--vfx-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-vfx-ultra-${lang}.log`), log + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  flow.push(`Godot Play VFX ultra ${lang} frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|^ERROR:/m.test(log)} ready=${log.includes('TRIADIA_VFX_READY:template=vfx-board-v1:version=1:preset=ultra')} budget=${log.includes('TRIADIA_VFX_BUDGET:preset=ultra')}`);
  perf.push(`ultra VFX Xvfb write-movie 36 frames 1280x720 ${lang}: ${Math.round(performance.now() - tMovie)} ms wall`);
  godotLog.push(...log.split('\n').filter((l) => l.startsWith('TRIADIA_VFX_')));
  if (frames[18]) copyFileSync(resolve(framesDir, frames[18]), resolve(outDir, `vfx-play-ultra-${lang}.png`));
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}

const wanted = [
  'vfx-panel-empty-fa', 'vfx-panel-empty-en', 'vfx-template-fa', 'vfx-template-en',
  'vfx-budget-fa', 'vfx-budget-en', 'vfx-presets-fa', 'vfx-presets-en',
  'vfx-emitters-fa', 'vfx-emitters-en', 'vfx-weather-fa', 'vfx-weather-en',
  'vfx-agent-audit-fa', 'vfx-agent-audit-en',
  'vfx-play-weak-fa', 'vfx-play-weak-en', 'vfx-play-ultra-fa', 'vfx-play-ultra-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-26-${name.replace('vfx-', '')}.png`));
}
saveLogs();
console.log('STAGE26 CAPTURE OK');
console.log(flow.slice(-16).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
