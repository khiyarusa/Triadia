import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, rmSync, readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || resolve(process.env.HOME || '', '.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64');
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43137';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s37';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-37');
mkdirSync(outDir, { recursive: true });
const flow = [], perfLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'profiler-path.log'), perfLog.join('\n') + '\n'); }

// Heavy slice: repeated boxes, sphere LOD, extra lights, textured box.
const created = await post('/api/projects', { nameFa: 'پروفایلر', nameEn: 'Profiler', template: 'slice' });
const pid = created.data.project.id;
const cmds = [];
for (let i = 0; i < 6; i++) {
  cmds.push({ type: 'createNode', node: {
    id: `rep-${i}`, parentId: null, name: `Repeated box ${i}`,
    transform: { position: [i - 2, 0.5, 2.0], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
    kind: 'prop',
    components: [
      { type: 'mesh', shape: { kind: 'box', size: [1, 1, 1] } },
      { type: 'material', color: '#4dd4c6', roughness: 0.7, metalness: 0, emissive: '#000000', emissiveStrength: 0, textureAssetId: null, transparency: 0, uvScale: 1 }
    ], visible: true, locked: false, tags: []
  }});
}
cmds.push({ type: 'createNode', node: {
  id: 'ball-1', parentId: null, name: 'LOD sphere',
  transform: { position: [4, 1, 2], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
  kind: 'prop',
  components: [
    { type: 'mesh', shape: { kind: 'sphere', radius: 1.0 } },
    { type: 'material', color: '#ffb703', roughness: 0.5, metalness: 0, emissive: '#000000', emissiveStrength: 0, textureAssetId: null, transparency: 0, uvScale: 1 }
  ], visible: true, locked: false, tags: []
}});
for (let i = 0; i < 6; i++) {
  cmds.push({ type: 'createNode', node: {
    id: `lamp-${i}`, parentId: null, name: `Extra lamp ${i}`,
    transform: { position: [i * 2.0, 3.0, -2.0], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
    kind: 'light',
    components: [{ type: 'light', lightType: 'omni', color: [1, 1, 1], intensity: 1.0, range: 8, shadows: false, direction: [0, -90, 0] }],
    visible: true, locked: false, tags: []
  }});
}
// Import a real CC0 texture fixture into the project and use it on one box.
const png = readFileSync(resolve('crates/asset-pipeline/fixtures/material_set/albedo.png'));
const imp = await post(`/api/projects/${pid}/assets/import`, {
  fileName: 'albedo.png', contentBase64: png.toString('base64'), rightsAcknowledged: true,
  licence: 'CC0 1.0 Universal', actor: { kind: 'user' }
});
let texId = null;
if (imp.status === 200 && imp.data.asset) {
  texId = imp.data.asset.id;
  cmds.push({ type: 'createNode', node: {
    id: 'tex-box', parentId: null, name: 'Textured box',
    transform: { position: [-4, 0.5, 2], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] },
    kind: 'prop',
    components: [
      { type: 'mesh', shape: { kind: 'box', size: [1, 1, 1] } },
      { type: 'material', color: '#ffffff', roughness: 0.7, metalness: 0, emissive: '#000000', emissiveStrength: 0, textureAssetId: texId, transparency: 0, uvScale: 1 }
    ], visible: true, locked: false, tags: []
  }});
}
let save = await post(`/api/projects/${pid}/commands`, { commands: cmds, actor: { kind: 'user' } });
flow.push(`created project ${pid}; added repeated boxes + sphere + 6 lights + texture(${texId ? 'yes' : 'no'}); status=${save.status}`);
const p0 = (await get(`/api/projects/${pid}`)).data;
flow.push(`project hash=${p0.hash.slice(0, 12)} nodes=${p0.project.scenes[0].nodes.length}`);
let report = (await get(`/api/projects/${pid}/profiler?targetPreset=weak`)).data.report;
flow.push(`API profiler weak: overall=${report.overall} rows=${report.rows.map((r) => r.id + ':' + r.actual + '/' + r.limit + '=' + r.status).join(', ')}`);
flow.push(`fixes=${report.fixes.map((f) => f.kind + ':' + f.id).join(', ')}`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(320); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(260); }
async function waitUntil(fn, label, tries = 200, ms = 150) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
const getProject = async () => (await get(`/api/projects/${pid}`)).data;
async function openProfiler(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  const label = lang === 'fa' ? 'پروفایلر' : 'Profiler';
  await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  await page.waitForSelector('[data-profiler-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-prof-row]').count()) > 0, 'profiler rows', 100, 150);
}
await openProfiler('fa');
await page.locator('[data-prof-preset]').evaluate((el) => { el.value = 'weak'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await sleep(900);
flow.push(`UI profiler loaded fa: rows=${await page.locator('[data-prof-row]').count()} fixes=${await page.locator('[data-prof-fix]').count()} overall=${await page.locator('[data-prof-overall]').getAttribute('data-prof-overall')}`);
await shot('panel-fa');
await page.locator('[data-prof-overlay-toggle]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-profiler-overlay]').count()) > 0, 'overlay shown');
await sleep(1200);
const overlayText = (await page.locator('[data-profiler-overlay]').innerText()).replace(/\s+/g, ' ');
flow.push(`overlay weak fa: "${overlayText}"`);
await shot('overlay-weak-fa');
await switchLang('en');
await page.locator('[data-prof-preset]').evaluate((el) => { el.value = 'weak'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await sleep(900);
await shot('panel-en');
await shot('overlay-weak-en');
await switchLang('fa');
for (const preset of ['balanced', 'ultra']) {
  await page.locator('[data-prof-preset]').evaluate((el, p) => { el.value = p; el.dispatchEvent(new Event('change', { bubbles: true })); }, preset);
  await sleep(1000);
  flow.push(`overlay ${preset}: overall=${await page.locator('[data-prof-overall]').getAttribute('data-prof-overall')} fps="${await page.locator('[data-prof-live-fps]').innerText()}"`);
  await shot(`overlay-${preset}-fa`);
}
await page.locator('[data-prof-preset]').evaluate((el) => { el.value = 'weak'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await sleep(900);
// Apply instancing fix from the UI and verify report + Undo.
const h0 = (await getProject()).hash;
await page.locator('[data-prof-fix-kind="instancing"] [data-prof-apply-fix]').first().evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).hash !== h0, 'instancing fix applied', 250, 150);
await waitUntil(async () => {
  const rep = (await get(`/api/projects/${pid}/profiler?targetPreset=weak`)).data.report;
  return (rep.recount?.instancedGroups ?? 0) >= 1;
}, 'instanced groups > 0');
const repAfter = (await get(`/api/projects/${pid}/profiler?targetPreset=weak`)).data.report;
tempLog(`instancing fix: drawCalls ${report.recount.drawCalls}->${repAfter.recount.drawCalls} instancedGroups=${repAfter.recount.instancedGroups} hash=${h0.slice(0, 12)}->${(await getProject()).hash.slice(0, 12)}`);
await sleep(500);
await shot('fix-instancing-fa');
const undo1 = await post(`/api/projects/${pid}/undo`, undefined);
perfLog.push(`instancing undo hashRestored=${undo1.data?.hash === h0}`);
// Apply LOD fix from UI.
await page.locator('[data-prof-preset]').evaluate((el) => { el.value = 'weak'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await sleep(900);
const lodId = await page.locator('[data-prof-fix-kind="lod"]').first().getAttribute('data-prof-fix');
await page.locator(`[data-prof-apply-fix="${lodId}"]`).evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).hash !== h0, 'lod fix applied', 250, 150);
const repLod = (await get(`/api/projects/${pid}/profiler?targetPreset=weak`)).data.report;
perfLog.push(`LOD fix: triangles ${report.recount.triangles}->${repLod.recount.triangles} hashChanged=true`);
await sleep(400);
await shot('fix-lod-fa');
await post(`/api/projects/${pid}/undo`, undefined);
// Runtime comparison API semantics.
const rtMatch = await get(`/api/projects/${pid}/profiler?source=play&fps=30&frameMs=33.3&drawCalls=${report.recount.drawCalls}&triangles=${report.recount.triangles}&entities=${report.recount.entities}`);
const rtFar = await get(`/api/projects/${pid}/profiler?source=play&fps=8&frameMs=125&drawCalls=${report.recount.drawCalls * 4 + 20}&triangles=${report.recount.triangles * 4 + 100}&entities=${report.recount.entities}`);
perfLog.push(`preview-vs-play matching withinTolerance=${rtMatch.data.report.runtimeComparison.withinTolerance} delta=${rtMatch.data.report.runtimeComparison.trianglesDeltaPct}%`);
perfLog.push(`preview-vs-play far withinTolerance=${rtFar.data.report.runtimeComparison.withinTolerance} fpsStatus=${rtFar.data.report.rows.find((r) => r.id === 'runtimeFps')?.status}`);
// Texture fix through UI materials/downscale path if present.
const texFix = report.fixes.find((f) => f.kind === 'texture_resize');
if (texFix) {
  const texNode = texFix.nodeIds[0];
  const res = await post(`/api/projects/${pid}/materials/downscale`, { nodeId: texNode, actor: { kind: 'user' } });
  perfLog.push(`texture fix node=${texNode} status=${res.status} updatedSlots=${(res.data?.updatedSlots ?? []).length} resized=${(res.data?.resizedAssets ?? []).length}`);
}
flow.push(`console errors=${consoleErrors.length} expected409/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// Godot Play perf overlay capture fa/en with extended metrics.
const codegenRes = await post(`/api/projects/${pid}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status}`);
const genDir = resolve(dataDir, 'projects', `${pid}.triadia/generated/godot`);
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `perf-frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdg = resolve(dataDir, `xdg-perf-${lang}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '45', '--', '--skip-menu=1', '--perf-overlay=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-perf-${lang}.log`), log + `\nexit=${mv.status}\n`);
  const perfLines = log.split('\n').filter((l) => l.startsWith('TRIADIA_PERF:'));
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  if (frames[Math.min(28, frames.length - 1)]) copyFileSync(resolve(framesDir, frames[Math.min(28, frames.length - 1)]), resolve(outDir, `godot-perf-${lang}.png`));
  perfLog.push(`Godot Play perf overlay ${lang}: frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|Parse Error/.test(log)} perfLines=${perfLines.length} last=${perfLines[perfLines.length - 1] ?? 'none'}`);
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
}
saveLogs();
function tempLog(s) { perfLog.push(s); }
const shots = ['panel-fa', 'panel-en', 'overlay-weak-fa', 'overlay-weak-en', 'overlay-balanced-fa', 'overlay-ultra-fa', 'fix-instancing-fa', 'fix-lod-fa', 'godot-perf-fa', 'godot-perf-en'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-37-${s}.png`));
console.log(flow.join('\n'));
console.log(perfLog.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
