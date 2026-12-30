import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43148';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s46';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-46');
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
  writeFileSync(resolve(outDir, 'physics-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}
const c = await post('/api/projects', { nameFa: 'فیزیک', nameEn: 'Physics', template: 'slice' });
const pid = c.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const hash = async () => (await getProj()).data.hash;
const h0 = await hash();
const rep = (await get(`/api/projects/${pid}/physics-fun`)).data;
const presets = Object.fromEntries(rep.presets.map((p) => [p.id, p]));
apiLog.push(`GET physics-fun presets=${rep.presets.length} fracturePresets=${rep.fracturePresets.length} jointKinds=${rep.jointKinds.length} maxDebris=${rep.budget.maxDebris} maxSpeed=${rep.safety.safeSpeed} presetsCrates=${presets.breakable_crate_wall.config.destructibles.length} joints=${presets.rope_bridge.config.joints.length} ragdolls=${presets.ragdoll_fall.config.ragdolls.length}`);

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
async function openPhys(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-phys-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'فیزیک' : 'Physics fun';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-phys-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'فیزیک' : 'Physics fun';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-phys-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
async function loadPresetUi(id) {
  await page.locator(`[data-phys-preset="${id}"]`).evaluate((el) => el.click());
  await page.waitForTimeout(200);
  await page.locator('[data-phys-preview]').evaluate((el) => el.click());
  await page.waitForSelector('[data-phys-diff]', { timeout: 15000 });
}

await openPhys('fa', false);
flow.push(`UI phys panel fa: presets=${await page.locator('[data-phys-preset]').count()} destr=${await page.locator('[data-phys-destructibles]').count()} joints=${await page.locator('[data-phys-joints]').count()} ragdolls=${await page.locator('[data-phys-ragdolls]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('phys-empty-fa');
await switchLang('en');
await shot('phys-empty-en');
await switchLang('fa');

await loadPresetUi('breakable_crate_wall');
const crateDiff = (await page.locator('[data-phys-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 140);
flow.push(`UI crates preview fa diff="${crateDiff}" cost="${(await page.locator('[data-phys-cost]').innerText()).replace(/\s+/g, ' ')}" sentences=${await page.locator('[data-phys-sentence]').count()}`);
await shot('phys-crates-preview-fa');
await switchLang('en');
await shot('phys-crates-preview-en');
await switchLang('fa');
const hBefore = await hash();
await page.locator('[data-phys-apply]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) !== hBefore) break; await sleep(150); }
const hApplied = await hash();
flow.push(`UI apply crates: hash ${hBefore.slice(0, 12)}→${hApplied.slice(0, 12)} changed=${hApplied !== hBefore}`);
await page.locator('[data-phys-undo]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) === hBefore) break; await sleep(150); }
flow.push(`UI undo crates: restored=${(await hash()) === hBefore}`);
await sleep(800);
await page.waitForSelector('[data-phys-preview]:not([disabled])', { timeout: 15000 });
await page.locator('[data-phys-preset="rope_bridge"]').evaluate((el) => el.click());
await page.waitForSelector('[data-phys-joint]', { timeout: 10000 });
await page.waitForSelector('[data-phys-gizmo]', { timeout: 10000 });
await page.locator('[data-phys-preview]').evaluate((el) => el.click());
await page.waitForFunction(() => (document.querySelector('[data-phys-diff]')?.textContent ?? '').length > 0, null, { timeout: 15000 });
await page.waitForTimeout(400);
flow.push(`UI rope bridge fa: gizmo=${await page.locator('[data-phys-gizmo]').count()} jointRows=${await page.locator('[data-phys-joint]').count()} diff="${(await page.locator('[data-phys-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await shot('phys-rope-bridge-fa');
await switchLang('en');
await shot('phys-rope-bridge-en');
await switchLang('fa');

await loadPresetUi('ragdoll_fall');
flow.push(`UI ragdoll fa: ragdollRows=${await page.locator('[data-phys-ragdoll]').count()} diff="${(await page.locator('[data-phys-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await shot('phys-ragdoll-fa');
await switchLang('en');
await shot('phys-ragdoll-en');
await switchLang('fa');

// Apply all three together via API on weak to show over-budget warning + FPS chip.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
const combined = { destructibles: [...presets.breakable_crate_wall.config.destructibles], joints: [], ragdolls: [...presets.ragdoll_fall.config.ragdolls] };
for (let k = 0; k < 6; k++) combined.joints.push({ ...presets.rope_bridge.config.joints[0], id: `rope-${k + 1}` });
const weakRes = await post(`/api/projects/${pid}/physics-fun/apply`, { physicsFunConfig: combined, confirmed: true, actor: { kind: 'user' } });
apiLog.push(`weak combined apply status=${weakRes.status} cost=${weakRes.data?.report?.cost?.score}/${weakRes.data?.report?.cost?.budget} within=${weakRes.data?.report?.cost?.withinBudget} warningEn="${weakRes.data?.report?.cost?.warningEn}"`);
await openPhys('fa', true);
flow.push(`UI weak combined fa: cost="${(await page.locator('[data-phys-cost]').innerText()).replace(/\s+/g, ' ')}" warning="${(await page.locator('[data-phys-warning]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}" fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('phys-weak-overbudget-fa');
await switchLang('en');
await shot('phys-weak-overbudget-en');
await switchLang('fa');

// Ultra combined for Play/export evidence.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
const ultraRes = await post(`/api/projects/${pid}/physics-fun/apply`, { physicsFunConfig: combined, confirmed: true, actor: { kind: 'user' } });
apiLog.push(`ultra combined apply status=${ultraRes.status} cost=${ultraRes.data?.report?.cost?.score}/${ultraRes.data?.report?.cost?.budget} within=${ultraRes.data?.report?.cost?.withinBudget} hash=${(await hash()).slice(0, 12)}`);
await openPhys('fa', false);
flow.push(`UI ultra combined fa: cost="${(await page.locator('[data-phys-cost]').innerText()).replace(/\s+/g, ' ')}" fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('phys-ultra-fa');
await switchLang('en');
await shot('phys-ultra-en');
await switchLang('fa');

// Agent gate evidence.
const hA = await hash();
const agentUn = await post(`/api/projects/${pid}/physics-fun/apply`, { physicsFunConfig: presets.ragdoll_fall.config, confirmed: false, actor: { kind: 'agent', tool: 'ragdoll_setup', tokenCost: 12 } });
apiLog.push(`agent ragdoll_setup unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tool=${agentUn.data?.error?.tool} cost=${agentUn.data?.error?.cost} hashUnchanged=${(await hash()) === hA}`);
const agentOk = await post(`/api/projects/${pid}/physics-fun/apply`, { physicsFunConfig: presets.ragdoll_fall.config, confirmed: true, actor: { kind: 'agent', tool: 'ragdoll_setup', tokenCost: 12 } });
apiLog.push(`agent ragdoll_setup confirmed: status=${agentOk.status} audit actor=${agentOk.data?.outcome?.audit?.actorKind} tool=${agentOk.data?.outcome?.audit?.tool} cost=${agentOk.data?.outcome?.audit?.tokenCost}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has make_destructible=${tools.text.includes('make_destructible')} add_joint=${tools.text.includes('add_joint')} ragdoll_setup=${tools.text.includes('ragdoll_setup')}`);
saveLogs();

// Restore ultra combined for Godot Play/export.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/physics-fun/apply`, { physicsFunConfig: combined, confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true }); mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '10', '--quit-after', '30', '--', '--skip-menu=1', '--physics-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s46-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [12, 22].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `phys-play-${lang}-${i + 1}.png`)); });
  if (lang === 'fa') {
    const gd = resolve(outDir, 'gif-frames'); rmSync(gd, { recursive: true, force: true }); mkdirSync(gd, { recursive: true });
    [8, 12, 16, 22].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(gd, `f${i}.png`)); });
  }
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play physics ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} ready=${text.includes('TRIADIA_PHYSICS_READY')}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}
// Headless physics test + profiler peak markers from generated project.
const ht = spawnSync(GODOT, ['--headless', '--path', genDir, '--quit-after', '30', '--', '--skip-menu=1', '--physics-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', 's46-xdg-test') } });
writeFileSync(resolve(outDir, 'godot-physics-test.log'), `${ht.stdout || ''}${ht.stderr || ''}`);
perf.push(`Godot headless physics test exit=${ht.status} budget=${(String(ht.stdout).match(/TRIADIA_PHYSICS_BUDGET:[^\n]+/) ?? [''])[0]} test=${(String(ht.stdout).match(/TRIADIA_PHYSICS_TEST:[^\n]+/) ?? [''])[0]}`);
saveLogs();
// GIF via PIL if available.
const gifScript = `
import glob, os
from PIL import Image
files = sorted(glob.glob('${outDir}/gif-frames/*.png'))
if len(files) >= 2:
    imgs = [Image.open(f).convert('RGB').resize((640, 360)) for f in files]
    imgs[0].save('${outDir}/physics-demo.gif', save_all=True, append_images=imgs[1:], duration=700, loop=0, optimize=True)
    print('gif frames', len(imgs), 'bytes', os.path.getsize('${outDir}/physics-demo.gif'))
`;
const gifRes = spawnSync('python3', ['-c', gifScript], { encoding: 'utf8' });
if (gifRes.stdout) perf.push(gifRes.stdout.trim());
saveLogs();

// Linux export + exported binary physics selftest.
const exp = await post(`/api/projects/${pid}/export/start`, { target: 'linux', format: 'folder', confirmed: true, actor: { kind: 'user' } });
let status = exp.data?.job?.status ?? exp.data?.status;
for (let i = 0; i < 300 && status !== 'done' && status !== 'error'; i++) { await sleep(500); const st = (await get(`/api/projects/${pid}/export/status`)).data; status = st?.job?.status ?? status; }
const projDir = resolve(dataDir, 'projects', `${pid}.triadia`);
const exps = [];
function walk(dir) { if (!existsSync(dir)) return; for (const f of readdirSync(dir, { withFileTypes: true })) { const p = resolve(dir, f.name); if (f.isDirectory()) walk(p); else if (f.name.endsWith('.x86_64')) exps.push(p); } }
walk(resolve(projDir, 'exports', 'linux'));
const expLines = [`export start status=${exp.status} final=${status} artifact=${exps[0] ?? 'none'}`];
if (exps[0]) {
  const stat = spawnSync('stat', ['-c', '%s', exps[0]], { encoding: 'utf8' }).stdout.trim();
  const sh = spawnSync('sha256sum', [exps[0]], { encoding: 'utf8' }).stdout.split(' ')[0];
  expLines.push(`artifact=${exps[0]} bytes=${stat} sha256=${sh}`);
  for (const lang of ['fa', 'en']) {
    const run = spawnSync(exps[0], ['--headless', '--language', lang, '--quit-after', '60', '--', '--skip-menu=1', '--physics-test=1'], { encoding: 'utf8', timeout: 60000 });
    const text = `${run.stdout || ''}${run.stderr || ''}`;
    expLines.push(`--- exported binary ${lang} exit=${run.status} ---`);
    expLines.push(text.split('\n').filter((l) => l.includes('TRIADIA_PHYSICS') || l.includes('TRIADIA_LOCALE')).join('\n'));
  }
}
writeFileSync(resolve(outDir, 'export-smoke.log'), expLines.join('\n') + '\n');
flow.push(`console errors=${consoleErrors.length}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();

const shots = ['phys-empty-fa','phys-empty-en','phys-crates-preview-fa','phys-crates-preview-en','phys-rope-bridge-fa','phys-rope-bridge-en','phys-ragdoll-fa','phys-ragdoll-en','phys-weak-overbudget-fa','phys-weak-overbudget-en','phys-ultra-fa','phys-ultra-en','phys-play-fa-1','phys-play-fa-2','phys-play-en-1','phys-play-en-2'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-46-${s}.png`));
console.log(flow.join('\n')); console.log(apiLog.join('\n')); console.log(perf.join('\n')); console.log(expLines.join('\n'));
if (consoleErrors.length) process.exit(1);
