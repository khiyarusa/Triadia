import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43151';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s49';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-49');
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
  writeFileSync(resolve(outDir, 'bots-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}
const c = await post('/api/projects', { nameFa: 'ربات', nameEn: 'Bots', template: 'slice' });
const pid = c.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const hash = async () => (await getProj()).data.hash;
const h0 = await hash();
const rep = (await get(`/api/projects/${pid}/bots`)).data;
const presets = Object.fromEntries(rep.presets.map((p) => [p.id, p]));
apiLog.push(`GET bots presets=${rep.presets.length} kinds=${rep.kinds.length} ciSuite=${rep.ciSuite.length} defaultRuns=${rep.config.runs?.length ?? 0}`);
writeFileSync(resolve(outDir, 'bot-report-sample.json'), JSON.stringify({ presets: rep.presets.map((p) => ({ id: p.id, nameFa: p.nameFa, nameEn: p.nameEn })), kinds: rep.kinds, ciSuite: rep.ciSuite, limits: rep.limits }, null, 2) + '\n');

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
async function openBots(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-bot-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'ربات‌های تست' : 'Playtest bots';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-bot-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'ربات‌های تست' : 'Playtest bots';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-bot-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
async function scrollTo(sel) { const loc = page.locator(sel); if (await loc.count()) await loc.first().scrollIntoViewIfNeeded(); await page.waitForTimeout(250); }

await openBots('fa', true);
flow.push(`UI bots panel fa: presets=${await page.locator('[data-bot-preset]').count()} runs=${await page.locator('[data-bot-run]').count()} kinds=${rep.kinds.length} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('bots-empty-weak-fa');
await switchLang('en');
await shot('bots-empty-weak-en');
await switchLang('fa');
await page.locator('[data-bot-preset="full_suite"]').evaluate((el) => el.click());
await page.waitForTimeout(250);
await page.locator('[data-bot-preview]').evaluate((el) => el.click());
await page.waitForSelector('[data-bot-diff]', { timeout: 15000 });
flow.push(`UI full suite preview fa: runs=${await page.locator('[data-bot-run]').count()} diff="${(await page.locator('[data-bot-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 140)}"`);
await shot('bots-suite-preview-fa');
await switchLang('en');
await shot('bots-suite-preview-en');
await switchLang('fa');
const hBefore = await hash();
await page.locator('[data-bot-apply]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) !== hBefore) break; await sleep(150); }
const hApplied = await hash();
flow.push(`UI apply bot suite: hash ${hBefore.slice(0, 12)}→${hApplied.slice(0, 12)} changed=${hApplied !== hBefore}`);
await sleep(700);
await page.waitForSelector('[data-bot-undo]:not([disabled])', { timeout: 10000 });
await page.locator('[data-bot-undo]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) === hBefore) break; await sleep(150); }
flow.push(`UI undo bot suite: restored=${(await hash()) === hBefore}`);
await sleep(500);
// Re-apply full suite for runs/report.
await post(`/api/projects/${pid}/bots/apply`, { botConfig: presets.full_suite.config, confirmed: true, actor: { kind: 'user' } });
await openBots('fa', true);
await page.locator('[data-bot-run-suite]').evaluate((el) => el.click());
await page.waitForSelector('[data-bot-report]', { timeout: 15000 });
await scrollTo('[data-bot-map]');
const summary = (await page.locator('[data-bot-summary]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI run bots fa: results=${await page.locator('[data-bot-result]').count()} markers=${await page.locator('[data-bot-map] circle').count()} outcome=${await page.locator('[data-bot-report]').getAttribute('data-bot-outcome')} summary="${summary.slice(0, 140)}"`);
await shot('bots-report-fa');
await switchLang('en');
await shot('bots-report-en');
await switchLang('fa');
await scrollTo('[data-bot-run-injected]');
await page.locator('[data-bot-run-injected]').evaluate((el) => el.click());
await page.waitForFunction(() => document.querySelector('[data-bot-report]')?.getAttribute('data-bot-outcome') === 'soft_lock', null, { timeout: 15000 });
await scrollTo('[data-bot-map]');
flow.push(`UI injected softlock fa: outcome=${await page.locator('[data-bot-report]').getAttribute('data-bot-outcome')} summary="${(await page.locator('[data-bot-summary]').innerText()).replace(/\s+/g, ' ').slice(0, 140)}"`);
await shot('bots-softlock-fa');
await switchLang('en');
await shot('bots-softlock-en');
await switchLang('fa');
// Replay current report via UI.
await scrollTo('[data-bot-replay]');
await page.locator('[data-bot-replay-run]').evaluate((el) => el.click());
await page.waitForSelector('[data-bot-replay-msg]', { timeout: 15000 });
flow.push(`UI replay: msg="${(await page.locator('[data-bot-replay-msg]').innerText()).replace(/\s+/g, ' ')}" outcome=${await page.locator('[data-bot-report]').getAttribute('data-bot-outcome')}`);
// Ultra screenshots.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openBots('fa', false);
await page.locator('[data-bot-run-suite]').evaluate((el) => el.click());
await page.waitForSelector('[data-bot-report]', { timeout: 15000 });
await scrollTo('[data-bot-map]');
flow.push(`UI ultra fa report: outcome=${await page.locator('[data-bot-report]').getAttribute('data-bot-outcome')} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('bots-report-ultra-fa');
await switchLang('en');
await shot('bots-report-ultra-en');
await switchLang('fa');
flow.push(`console errors=${consoleErrors.length}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// API evidence.
const hA = await hash();
const run1 = await post(`/api/projects/${pid}/bots/run`, {});
const run2 = await post(`/api/projects/${pid}/bots/run`, {});
apiLog.push(`POST bots/run status=${run1.status} reports=${run1.data?.reports?.length} readOnly=${run1.data?.readOnly} hashUnchanged=${(await hash()) === hA} deterministic=${JSON.stringify(run1.data?.reports) === JSON.stringify(run2.data?.reports)}`);
const first = run1.data?.reports?.[0];
const replay = await post(`/api/projects/${pid}/bots/replay`, { replay: first?.replay });
apiLog.push(`POST bots/replay status=${replay.status} sameOutcome=${replay.data?.report?.outcome === first?.outcome} sameEndHash=${replay.data?.report?.endStateHash === first?.endStateHash} readOnly=${replay.data?.readOnly}`);
const soft = await post(`/api/projects/${pid}/bots/run`, { kind: 'goal_seek', seed: 5, maxSeconds: 10, softlockSecs: 3, injectedSoftlock: true });
apiLog.push(`POST bots/run injectedSoftlock status=${soft.status} outcome=${soft.data?.reports?.[0]?.outcome} softLock=${soft.data?.reports?.[0]?.softLock} stuckPoints=${soft.data?.reports?.[0]?.stuckPoints} summaryEn="${soft.data?.reports?.[0]?.summaryEn?.slice(0, 120)}"`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has run_bots=${tools.text.includes('run_bots')}`);
saveLogs();

// Restore full suite + ultra for Play/export.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/bots/apply`, { botConfig: presets.full_suite.config, confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true }); mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '10', '--quit-after', '26', '--', '--skip-menu=1', '--bot-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s49-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [14, 22].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `bot-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play bot ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} demo=${text.includes('TRIADIA_BOT_DEMO')}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}
const testLog = [];
for (const lang of ['fa', 'en']) {
  const run = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', lang, '--quit-after', '1500', '--', '--skip-menu=1', '--bot-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s49-xdg-test-${lang}`) } });
  const text = `${run.stdout || ''}${run.stderr || ''}`;
  testLog.push(`--- headless bot-test ${lang} exit=${run.status} ---`);
  testLog.push(text.split('\n').filter((l) => l.includes('TRIADIA_BOT')).join('\n'));
  perf.push(`Godot headless bot ${lang}: exit=${run.status} reportLines=${(text.match(/TRIADIA_BOT_REPORT/g) || []).length} ok=${text.includes('ok=true')}`);
}
writeFileSync(resolve(outDir, 'bot-test.log'), testLog.join('\n') + '\n');
saveLogs();

// CI bot run on template games (slice + platformer) via cargo test log.
const ciRun = spawnSync('cargo', ['test', '-p', 'ir', '--test', 'playtest_bots_tests', 'stage49_ci_template_bot_suite_green', '--', '--nocapture'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, CARGO_INCREMENTAL: '0' } });
writeFileSync(resolve(outDir, 'ci-bot-template-run.log'), `${ciRun.stdout || ''}${ciRun.stderr || ''}`);

// Linux export + exported binary bot selftest.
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
    const run = spawnSync(exps[0], ['--headless', '--language', lang, '--quit-after', '1500', '--', '--skip-menu=1', '--bot-test=1'], { encoding: 'utf8', timeout: 90000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s49-xdg-exp-${lang}`) } });
    const text = `${run.stdout || ''}${run.stderr || ''}`;
    expLines.push(`--- exported binary ${lang} exit=${run.status} ---`);
    expLines.push(text.split('\n').filter((l) => l.includes('TRIADIA_BOT') || l.includes('TRIADIA_LOCALE')).join('\n'));
  }
}
writeFileSync(resolve(outDir, 'export-smoke.log'), expLines.join('\n') + '\n');

const shots = ['bots-empty-weak-fa','bots-empty-weak-en','bots-suite-preview-fa','bots-suite-preview-en','bots-report-fa','bots-report-en','bots-softlock-fa','bots-softlock-en','bots-report-ultra-fa','bots-report-ultra-en','bot-play-fa-1','bot-play-fa-2','bot-play-en-1','bot-play-en-2'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-49-${s}.png`));
console.log(flow.join('\n')); console.log(apiLog.join('\n')); console.log(perf.join('\n')); console.log(expLines.join('\n'));
process.exit(consoleErrors.length ? 1 : 0);
