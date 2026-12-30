import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43147';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s45';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-45');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [], perf = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const text = await res.text();
  let data = null;
  try { data = JSON.parse(text); } catch {}
  return { status: res.status, data, text };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'environment-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}
const c = await post('/api/projects', { nameFa: 'محیط', nameEn: 'Environment', template: 'slice' });
const pid = c.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const hash = async () => (await getProj()).data.hash;
const h0 = await hash();
const rep = (await get(`/api/projects/${pid}/environment`)).data;
const presets = Object.fromEntries(rep.presets.map((p) => [p.id, p]));
apiLog.push(`GET environment presets=${rep.presets.length} waterPresets=${rep.waterPresets.length} weatherKinds=${rep.weatherKinds.length} renderer=${rep.renderer} costScore=${rep.cost.score}/${rep.cost.budget} snow=${presets.snow_day.dynamics.schedule.phases.length}phases`);

async function setPreset(presetId) {
  await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: presetId }], confirmed: true, actor: { kind: 'user' } });
}
async function applyEnv(envId, presetId, extra = {}) {
  const p = presets[envId];
  await setPreset(presetId);
  const res = await post(`/api/projects/${pid}/environment/apply`, {
    environmentConfig: p.dynamics,
    weather: p.weather,
    timeOfDay: p.hour,
    ...extra,
    confirmed: true,
    actor: { kind: 'user' }
  });
  if (res.status !== 200) throw new Error(`apply ${envId} failed ${res.status}: ${res.text.slice(0, 200)}`);
  return res.data;
}
// UI flow: lake_noon preview/apply/undo, fa/en, weak FPS chip.
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(450);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(250);
}
async function openEnv(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-env-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'محیط' : 'Environment';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-env-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'محیط' : 'Environment';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-env-panel]', { timeout: 10000 });
  await page.waitForTimeout(800);
}

await openEnv('fa', false);
flow.push(`UI env panel fa: presets=${await page.locator('[data-env-preset]').count()} water=${await page.locator('[data-env-water]').count()} weather=${await page.locator('[data-env-weather]').count()} time=${await page.locator('[data-env-time]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('env-empty-fa');
await switchLang('en');
await shot('env-empty-en');
await switchLang('fa');
await page.locator('[data-env-preset="lake_noon"]').evaluate((el) => el.click());
await page.waitForTimeout(300);
await page.locator('[data-env-preview]').evaluate((el) => el.click());
await page.waitForSelector('[data-env-diff]', { timeout: 15000 });
const diffText = (await page.locator('[data-env-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 140);
const costText = (await page.locator('[data-env-cost]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI lake preview fa diff="${diffText}" cost="${costText}" sentences=${await page.locator('[data-env-sentence]').count()}`);
await shot('env-lake-noon-fa');
await switchLang('en');
flow.push(`UI lake preview en sentence="${(await page.locator('[data-env-sentence]').first().innerText()).replace(/\s+/g, ' ').slice(0, 140)}"`);
await shot('env-lake-noon-en');
await switchLang('fa');
const hBeforeApply = await hash();
await page.locator('[data-env-apply]').evaluate((el) => el.click());
await page.waitForFunction(async () => true, null, { timeout: 2000 }).catch(() => {});
for (let i = 0; i < 100; i++) { if ((await hash()) !== hBeforeApply) break; await sleep(150); }
const hApplied = await hash();
flow.push(`UI apply lake: hash ${hBeforeApply.slice(0, 12)}→${hApplied.slice(0, 12)} changed=${hApplied !== hBeforeApply}`);
await page.locator('[data-env-undo]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) === hBeforeApply) break; await sleep(150); }
const hUndone = await hash();
flow.push(`UI undo lake: restored=${hUndone === hBeforeApply}`);

// Weak rainy storm with FPS overlay chip visible.
await applyEnv('rain_storm', 'weak');
apiLog.push(`weak rain_storm applied hash=${(await hash()).slice(0, 12)}`);
await openEnv('fa', true);
flow.push(`UI weak rain fa: cost="${(await page.locator('[data-env-cost]').innerText()).replace(/\s+/g, ' ')}" fps="${(await page.locator('[data-fps]').innerText()).trim()}" phases=${await page.locator('[data-env-phase]').count()}`);
await shot('env-rain-weak-fa');
await switchLang('en');
await shot('env-rain-weak-en');
await switchLang('fa');

await applyEnv('snow_day', 'weak');
await openEnv('fa', true);
await shot('env-snow-weak-fa');
await switchLang('en');
await shot('env-snow-weak-en');
await switchLang('fa');

await applyEnv('fog_morning', 'weak');
await openEnv('fa', true);
await shot('env-fog-weak-fa');
await switchLang('en');
await shot('env-fog-weak-en');
await switchLang('fa');

await applyEnv('ocean_sunset', 'ultra');
await openEnv('fa', false);
await shot('env-lake-sunset-ultra-fa');
await switchLang('en');
await shot('env-lake-sunset-ultra-en');
await switchLang('fa');

await applyEnv('rain_storm', 'ultra');
const hUltra = await hash();
apiLog.push(`ultra rain_storm applied hash=${hUltra.slice(0, 12)}`);
await openEnv('fa', false);
flow.push(`UI ultra rain fa: cost="${(await page.locator('[data-env-cost]').innerText()).replace(/\s+/g, ' ')}" fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('env-rain-ultra-fa');
await switchLang('en');
await shot('env-rain-ultra-en');
await switchLang('fa');
flow.push(`console errors=${consoleErrors.length}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// Agent tool gate evidence via API.
const oceanCfg = presets.ocean_sunset;
const hA = await hash();
const agentUn = await post(`/api/projects/${pid}/environment/apply`, {
  environmentConfig: oceanCfg.dynamics,
  confirmed: false,
  actor: { kind: 'agent', tool: 'add_water', tokenCost: 12 }
});
apiLog.push(`agent add_water unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tool=${agentUn.data?.error?.tool} cost=${agentUn.data?.error?.cost} hashUnchanged=${(await hash()) === hA}`);
const agentOk = await post(`/api/projects/${pid}/environment/apply`, {
  environmentConfig: oceanCfg.dynamics,
  confirmed: true,
  actor: { kind: 'agent', tool: 'add_water', tokenCost: 12 }
});
apiLog.push(`agent add_water confirmed: status=${agentOk.status} audit actor=${agentOk.data?.outcome?.audit?.actorKind} tool=${agentOk.data?.outcome?.audit?.tool} cost=${agentOk.data?.outcome?.audit?.tokenCost}`);
const agTime = await post(`/api/projects/${pid}/environment/apply`, {
  timeOfDay: 20.0,
  dayNight: { enabled: true, durationSecs: 90, startHour: 20, dawnHour: 6, duskHour: 18, loops: true, moonEnabled: true, autoLamps: true, skyTopDay: '#4f9be8', skyTopNight: '#071226', skyHorizonDusk: '#ff8a4c' },
  confirmed: true,
  actor: { kind: 'agent', tool: 'set_time', tokenCost: 12 }
});
apiLog.push(`agent set_time confirmed: status=${agTime.status} audit actor=${agTime.data?.outcome?.audit?.actorKind} tool=${agTime.data?.outcome?.audit?.tool} hour=${(await getProj()).data.project.scenes[0].environment.timeOfDay}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has set_weather=${tools.text.includes('set_weather')} set_time=${tools.text.includes('set_time')} add_water=${tools.text.includes('add_water')}`);
saveLogs();

// Real Godot Play write-movie fa/en with rain + water scene.
await applyEnv('rain_storm', 'ultra');
await post(`/api/projects/${pid}/environment/apply`, { environmentConfig: { ...presets.rain_storm.dynamics, water: presets.ocean_sunset.dynamics.water }, weather: presets.rain_storm.weather, timeOfDay: 17.0, confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '10', '--quit-after', '24', '--', '--skip-menu=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s45-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [12].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `env-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play environment ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} shaderErrors=${/SHADER ERROR|shader error/i.test(text)} ready=${text.includes('TRIADIA_ENVIRONMENT_READY:water=true')}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}
saveLogs();

// Real Linux export + headless environment selftest from exported binary.
const exp = await post(`/api/projects/${pid}/export/start`, { target: 'linux', format: 'folder', confirmed: true, actor: { kind: 'user' } });
let status = exp.data?.job?.status ?? exp.data?.status;
for (let i = 0; i < 300 && status !== 'done' && status !== 'error'; i++) {
  await sleep(500);
  const st = (await get(`/api/projects/${pid}/export/status`)).data;
  status = st?.job?.status ?? status;
}
const projDir = resolve(dataDir, 'projects', `${pid}.triadia`);
const exps = [];
function walk(dir) { if (!existsSync(dir)) return; for (const f of readdirSync(dir, { withFileTypes: true })) { const p = resolve(dir, f.name); if (f.isDirectory()) walk(p); else if (f.name.endsWith('.x86_64') || f.name.endsWith('.exe')) exps.push(p); } }
walk(resolve(projDir, 'exports', 'linux'));
const expLines = [`export start status=${exp.status} final=${status} artifact=${exps[0] ?? 'none'}`];
if (exps[0]) {
  const stat = spawnSync('stat', ['-c', '%s', exps[0]], { encoding: 'utf8' }).stdout.trim();
  const sh = spawnSync('sha256sum', [exps[0]], { encoding: 'utf8' }).stdout.split(' ')[0];
  expLines.push(`artifact=${exps[0]} bytes=${stat} sha256=${sh}`);
  for (const lang of ['fa', 'en']) {
    const run = spawnSync('xvfb-run', ['-a', exps[0], '--headless', '--language', lang, '--quit-after', '60', '--', '--skip-menu=1', '--environment-test=1'], { encoding: 'utf8', timeout: 120000 });
    const text = `${run.stdout || ''}${run.stderr || ''}`;
    expLines.push(`--- exported binary ${lang} exit=${run.status} ---`);
    expLines.push(text.split('\n').filter((l) => l.includes('TRIADIA_ENVIRONMENT') || l.includes('TRIADIA_LOCALE')).join('\n'));
  }
}
writeFileSync(resolve(outDir, 'export-smoke.log'), expLines.join('\n') + '\n');

const shots = ['env-empty-fa','env-empty-en','env-lake-noon-fa','env-lake-noon-en','env-rain-weak-fa','env-rain-weak-en','env-snow-weak-fa','env-snow-weak-en','env-fog-weak-fa','env-fog-weak-en','env-lake-sunset-ultra-fa','env-lake-sunset-ultra-en','env-rain-ultra-fa','env-rain-ultra-en','env-play-fa-1','env-play-en-1'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-45-${s}.png`));
console.log(flow.join('\n'));
console.log(apiLog.join('\n'));
console.log(perf.join('\n'));
console.log(expLines.join('\n'));
if (consoleErrors.length) process.exit(1);
