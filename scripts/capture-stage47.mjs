import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43149';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s47';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-47');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [], perf = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {}
  return { status: res.status, data, text };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'profiles-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}
const c = await post('/api/projects', { nameFa: 'ذخیره', nameEn: 'Saves', template: 'slice' });
const pid = c.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const hash = async () => (await getProj()).data.hash;
const h0 = await hash();
const rep = (await get(`/api/projects/${pid}/profiles-saves`)).data;
const presets = Object.fromEntries(rep.presets.map((p) => [p.id, p]));
apiLog.push(`GET profiles-saves presets=${rep.presets.length} saveVersion=${rep.saveVersion} saveFormat=${rep.saveFormat} telemetry=${rep.privacy.telemetry} slots=${rep.slotPreviews.length} toastFa="${rep.toastFa}" toastEn="${rep.toastEn}"`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(420); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(250);
}
async function openProfile(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-profile-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'پروفایل و ذخیره' : 'Profiles and saves';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-profile-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'پروفایل و ذخیره' : 'Profiles and saves';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-profile-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
async function scrollTo(sel) { const loc = page.locator(sel); if (await loc.count()) await loc.first().scrollIntoViewIfNeeded(); await page.waitForTimeout(250); }

await openProfile('fa', false);
flow.push(`UI profile panel fa: presets=${await page.locator('[data-profile-preset]').count()} profiles=${await page.locator('[data-profile-card]').count()} slots=${await page.locator('[data-profile-slot]').count()} telemetry=${rep.privacy.telemetry}`);
await shot('profile-empty-fa');
await switchLang('en');
await shot('profile-empty-en');
await switchLang('fa');
await page.locator('[data-profile-preset="starter_offline"]').evaluate((el) => el.click());
await page.waitForTimeout(300);
await page.locator('[data-profile-preview]').evaluate((el) => el.click());
await page.waitForSelector('[data-profile-diff]', { timeout: 15000 });
flow.push(`UI starter preview fa: profiles=${await page.locator('[data-profile-card]').count()} slots=${await page.locator('[data-profile-slot]').count()} diff="${(await page.locator('[data-profile-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 140)}" toast="${(await page.locator('[data-profile-toast]').innerText()).replace(/\s+/g, ' ').slice(0, 100)}"`);
await shot('profile-starter-fa');
await switchLang('en');
await shot('profile-starter-en');
await switchLang('fa');
await scrollTo('[data-profile-slots]');
await shot('profile-slots-fa');
await switchLang('en');
await shot('profile-slots-en');
await switchLang('fa');
await scrollTo('[data-profile-achievements]');
await shot('profile-achievements-fa');
await switchLang('en');
await shot('profile-achievements-en');
await switchLang('fa');
const hBefore = await hash();
await page.locator('[data-profile-apply]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) !== hBefore) break; await sleep(150); }
const hApplied = await hash();
flow.push(`UI apply starter: hash ${hBefore.slice(0, 12)}→${hApplied.slice(0, 12)} changed=${hApplied !== hBefore}`);
await sleep(700);
await page.waitForSelector('[data-profile-undo]:not([disabled])', { timeout: 10000 });
await page.locator('[data-profile-undo]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) === hBefore) break; await sleep(150); }
flow.push(`UI undo starter: restored=${(await hash()) === hBefore}`);
await sleep(500);
// Re-apply starter via API for toast/export/screenshots.
await post(`/api/projects/${pid}/profiles-saves/apply`, { profileSaveConfig: presets.starter_offline.config, confirmed: true, actor: { kind: 'user' } });
await openProfile('fa', true);
await scrollTo('[data-profile-achievements]');
await page.locator('[data-profile-test-unlock="first_score"]').evaluate((el) => el.click());
await page.waitForTimeout(500);
flow.push(`UI test unlock toast fa="${(await page.locator('[data-profile-toast]').innerText()).replace(/\s+/g, ' ').slice(0, 100)}" fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('profile-toast-weak-fa');
await switchLang('en');
flow.push(`UI test unlock toast en="${(await page.locator('[data-profile-toast]').innerText()).replace(/\s+/g, ' ').slice(0, 100)}"`);
await shot('profile-toast-weak-en');
await switchLang('fa');
// Export / import profile file via UI.
await scrollTo('[data-profile-file]');
await page.locator('[data-profile-export]').evaluate((el) => el.click());
for (let i = 0; i < 60; i++) { if ((await page.locator('[data-profile-export-text]').inputValue()).length > 20) break; await sleep(120); }
const exportVal = await page.locator('[data-profile-export-text]').inputValue();
await page.locator('[data-profile-import]').evaluate((el) => el.click());
await page.waitForSelector('[data-profile-import-msg]', { timeout: 10000 });
const importMsg = (await page.locator('[data-profile-import-msg]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI profile export bytes=${exportVal.length} hasFormat=${exportVal.includes('triadia-profile-v1')} telemetryFalse=${exportVal.includes('"telemetry": false')} import="${importMsg}"`);
// Ultra panel screenshot.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openProfile('fa', false);
await page.locator('[data-profile-preset="family_two_profiles"]').evaluate((el) => el.click());
await page.waitForTimeout(300);
await page.locator('[data-profile-preview]').evaluate((el) => el.click());
await page.waitForSelector('[data-profile-diff]', { timeout: 15000 });
flow.push(`UI family ultra fa: profiles=${await page.locator('[data-profile-card]').count()} slots=${await page.locator('[data-profile-slot]').count()}`);
await shot('profile-family-ultra-fa');
await switchLang('en');
await shot('profile-family-ultra-en');
await switchLang('fa');
flow.push(`console errors=${consoleErrors.length}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// API agent gate and export/import evidence.
const hA = await hash();
const agentUn = await post(`/api/projects/${pid}/profiles-saves/apply`, { profileSaveConfig: presets.family_two_profiles.config, confirmed: false, actor: { kind: 'agent', tool: 'add_achievement', tokenCost: 12 } });
apiLog.push(`agent add_achievement unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tool=${agentUn.data?.error?.tool} cost=${agentUn.data?.error?.cost} hashUnchanged=${(await hash()) === hA}`);
const agentOk = await post(`/api/projects/${pid}/profiles-saves/apply`, { profileSaveConfig: presets.family_two_profiles.config, confirmed: true, actor: { kind: 'agent', tool: 'add_achievement', tokenCost: 12 } });
apiLog.push(`agent add_achievement confirmed: status=${agentOk.status} audit actor=${agentOk.data?.outcome?.audit?.actorKind} tool=${agentOk.data?.outcome?.audit?.tool} cost=${agentOk.data?.outcome?.audit?.tokenCost}`);
const testUn = await post(`/api/projects/${pid}/profiles-saves/test-unlock`, { achievementId: 'win_game', confirmed: false, actor: { kind: 'agent', tool: 'test_unlock', tokenCost: 8 } });
apiLog.push(`agent test_unlock unconfirmed: status=${testUn.status} code=${testUn.data?.error?.code} tool=${testUn.data?.error?.tool} cost=${testUn.data?.error?.cost} previewEn="${testUn.data?.error?.preview?.toastEn}"`);
const testOk = await post(`/api/projects/${pid}/profiles-saves/test-unlock`, { achievementId: 'win_game', confirmed: true, actor: { kind: 'agent', tool: 'test_unlock', tokenCost: 8 } });
apiLog.push(`agent test_unlock confirmed: status=${testOk.status} toastFa="${testOk.data?.toastFa}" toastEn="${testOk.data?.toastEn}" oncePerProfile=${testOk.data?.oncePerProfile}`);
const exp = await get(`/api/projects/${pid}/profiles-saves/export`);
apiLog.push(`HTTP export profile status=${exp.status} format=${exp.data?.format} bytes=${exp.data?.text?.length} telemetry=${exp.data?.telemetry} hasAchievements=${exp.data?.text?.includes('first_score')}`);
const imp = await post(`/api/projects/${pid}/profiles-saves/import`, { text: exp.data?.text ?? '' });
apiLog.push(`HTTP import profile status=${imp.status} ok=${imp.data?.ok} profile=${imp.data?.profile?.id}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has add_achievement=${tools.text.includes('add_achievement')} test_unlock=${tools.text.includes('test_unlock')}`);
saveLogs();

// Godot Play demo with achievement toast fa/en.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/profiles-saves/apply`, { profileSaveConfig: presets.starter_offline.config, confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true }); mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '10', '--quit-after', '22', '--', '--skip-menu=1', '--profile-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s47-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [10, 16].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `profile-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play profile ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} toast=${text.includes('TRIADIA_ACHIEVEMENT_TOAST')}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}
// Headless corruption-recovery + profile selftest log.
const testLog = [];
for (const lang of ['fa', 'en']) {
  const run = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', lang, '--quit-after', '40', '--', '--skip-menu=1', '--profile-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s47-xdg-test-${lang}`) } });
  const text = `${run.stdout || ''}${run.stderr || ''}`;
  testLog.push(`--- headless profile-test ${lang} exit=${run.status} ---`);
  testLog.push(text.split('\n').filter((l) => l.includes('TRIADIA_PROFILE') || l.includes('TRIADIA_LOAD') || l.includes('TRIADIA_ACHIEVEMENT') || l.includes('TRIADIA_SAVE')).join('\n'));
  perf.push(`Godot headless profile ${lang}: exit=${run.status} recovered=${text.includes('recovered=true:backup=1')} ok=${text.includes('ok=true')}`);
}
writeFileSync(resolve(outDir, 'corruption-recovery.log'), testLog.join('\n') + '\n');
saveLogs();

// Linux export + exported binary profile selftest.
const start = await post(`/api/projects/${pid}/export/start`, { target: 'linux', format: 'folder', confirmed: true, actor: { kind: 'user' } });
let status = start.data?.job?.status ?? start.data?.status;
for (let i = 0; i < 300 && status !== 'done' && status !== 'error'; i++) { await sleep(500); const st = (await get(`/api/projects/${pid}/export/status`)).data; status = st?.job?.status ?? status; }
const projDir = resolve(dataDir, 'projects', `${pid}.triadia`);
const exps = [];
function walk(dir) { if (!existsSync(dir)) return; for (const f of readdirSync(dir, { withFileTypes: true })) { const p = resolve(dir, f.name); if (f.isDirectory()) walk(p); else if (f.name.endsWith('.x86_64')) exps.push(p); } }
walk(resolve(projDir, 'exports', 'linux'));
const expLines = [`export start status=${start.status} final=${status} artifact=${exps[0] ?? 'none'}`];
if (exps[0]) {
  const stat = spawnSync('stat', ['-c', '%s', exps[0]], { encoding: 'utf8' }).stdout.trim();
  const sh = spawnSync('sha256sum', [exps[0]], { encoding: 'utf8' }).stdout.split(' ')[0];
  expLines.push(`artifact=${exps[0]} bytes=${stat} sha256=${sh}`);
  for (const lang of ['fa', 'en']) {
    const run = spawnSync(exps[0], ['--headless', '--language', lang, '--quit-after', '40', '--', '--skip-menu=1', '--profile-test=1'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s47-xdg-exp-${lang}`) } });
    const text = `${run.stdout || ''}${run.stderr || ''}`;
    expLines.push(`--- exported binary ${lang} exit=${run.status} ---`);
    expLines.push(text.split('\n').filter((l) => l.includes('TRIADIA_PROFILE') || l.includes('TRIADIA_LOAD') || l.includes('TRIADIA_ACHIEVEMENT') || l.includes('TRIADIA_LOCALE')).join('\n'));
  }
}
writeFileSync(resolve(outDir, 'export-smoke.log'), expLines.join('\n') + '\n');

const shots = ['profile-empty-fa','profile-empty-en','profile-starter-fa','profile-starter-en','profile-slots-fa','profile-slots-en','profile-achievements-fa','profile-achievements-en','profile-toast-weak-fa','profile-toast-weak-en','profile-family-ultra-fa','profile-family-ultra-en','profile-play-fa-1','profile-play-fa-2','profile-play-en-1','profile-play-en-2'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-47-${s}.png`));
console.log(flow.join('\n')); console.log(apiLog.join('\n')); console.log(perf.join('\n')); console.log(expLines.join('\n'));
process.exit(consoleErrors.length ? 1 : 0);
