import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43145';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s44';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-44');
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
  writeFileSync(resolve(outDir, 'material-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}
function cfgFor(report, templateId, nodeId) {
  const tpl = report.templates.find((g) => g.id === templateId);
  return {
    schemaVersion: 1,
    activeGraphId: templateId,
    graphs: [tpl],
    assignments: nodeId ? [{ nodeId, graphId: templateId }] : []
  };
}

// --- API project evidence ---
const cApi = await post('/api/projects', { nameFa: 'متریال', nameEn: 'Material API', template: 'slice' });
const apid = cApi.data.project.id;
const mr = (await get(`/api/projects/${apid}/material-graph`)).data;
const meshNodes = mr.meshNodes;
const platform = meshNodes.find((n) => n.name.includes('Moving')) ?? meshNodes[1] ?? meshNodes[0];
apiLog.push(`GET material-graph: templates=${mr.templates.length} catalog=${mr.nodeCatalog.length} limits=${mr.limits.maxNodes}/${mr.limits.maxEdges} renderer=${mr.renderer} meshNodes=${meshNodes.length} srgbNoteEn="${mr.srgbNoteEn}" compatNoteEn="${mr.unsupportedNoteEn}"`);
const h0 = (await get(`/api/projects/${apid}`)).data.hash;
const lavaCfg = cfgFor(mr, 'lava', platform.id);
const pv = await post(`/api/projects/${apid}/material-graph/preview`, { materialGraphConfig: lavaCfg });
const cost = pv.data?.compiled?.cost;
apiLog.push(`preview lava assigned ${platform.id} (${platform.name}): status=${pv.status} diffEn="${pv.data?.preview?.diff?.summaryEn}" shaderHasSpatial=${pv.data?.compiled?.godotShader?.includes('shader_type spatial;')} cost=${cost?.score}/${cost?.budget} level=${cost?.level} within=${cost?.withinBudget} noiseLayers=${cost?.noiseLayers} sentencesFa="${pv.data?.sentencesFa?.[0]}" sentencesEn="${pv.data?.sentencesEn?.[0]}" hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
const badCfg = JSON.parse(JSON.stringify(lavaCfg));
badCfg.graphs[0].edges.push({ id: 'bad', from: 'r', fromPin: 'roughness', to: 'out', toPin: 'emission' });
const bad = await post(`/api/projects/${apid}/material-graph/preview`, { materialGraphConfig: badCfg });
apiLog.push(`invalid pin preview: status=${bad.status} code=${bad.data?.error?.code} messageFa="${bad.data?.error?.messageFa}" hintEn="${bad.data?.error?.hintEn}" issues=${bad.data?.error?.issues?.length} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
const un = await post(`/api/projects/${apid}/material-graph/apply`, { materialGraphConfig: lavaCfg });
apiLog.push(`unconfirmed apply: status=${un.status} code=${un.data?.error?.code} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
const ok = await post(`/api/projects/${apid}/material-graph/apply`, { materialGraphConfig: lavaCfg, confirmed: true });
const h1 = (await get(`/api/projects/${apid}`)).data.hash;
apiLog.push(`confirmed apply: status=${ok.status} hash ${h0.slice(0, 12)}→${h1.slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} kind=${ok.data?.outcome?.audit?.commandKinds?.join(',')}`);
const undo = await post(`/api/projects/${apid}/undo`, {});
apiLog.push(`undo apply: status=${undo.status} hashRestored=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
// Weak glass fallback in project report after preset weak.
await post(`/api/projects/${apid}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
const weakCfg = cfgFor(mr, 'glass', platform.id);
const glass = await post(`/api/projects/${apid}/material-graph/preview`, { materialGraphConfig: weakCfg });
apiLog.push(`weak glass preview: status=${glass.status} compatibilityFallback=${glass.data?.compiled?.cost?.compatibilityFallback} warningEn="${glass.data?.compiled?.cost?.warningEn}" warningFa="${glass.data?.compiled?.cost?.warningFa}" screenTextureInWeak=${glass.data?.compiled?.godotShader?.includes('hint_screen_texture')}`);
const agentUn = await post(`/api/projects/${apid}/material-graph/apply`, { materialGraphConfig: weakCfg, confirmed: false, actor: { kind: 'agent', tool: 'material_graph_write', tokenCost: 12 } });
const hA = (await get(`/api/projects/${apid}`)).data.hash;
apiLog.push(`agent material_graph_write unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tool=${agentUn.data?.error?.tool} cost=${agentUn.data?.error?.cost} previewDiffHasGraph=${String(agentUn.data?.error?.preview?.diff?.summaryEn).includes('material graph')} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === hA}`);
const agentOk = await post(`/api/projects/${apid}/material-graph/apply`, { materialGraphConfig: weakCfg, confirmed: true, actor: { kind: 'agent', tool: 'material_graph_write', tokenCost: 12 } });
apiLog.push(`agent confirmed: status=${agentOk.status} audit actor=${agentOk.data?.outcome?.audit?.actorKind} tool=${agentOk.data?.outcome?.audit?.tool} cost=${agentOk.data?.outcome?.audit?.tokenCost}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has material_graph_read=${tools.text.includes('material_graph_read')} material_graph_write=${tools.text.includes('material_graph_write')}`);

// --- UI project ---
const cUi = await post('/api/projects', { nameFa: 'متریال', nameEn: 'Material UI', template: 'slice' });
const pid = cUi.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const hStart = (await getProj()).data.hash;
const mrUi = (await get(`/api/projects/${pid}/material-graph`)).data;
const platformUi = (mrUi.meshNodes.find((n) => n.name.includes('Moving')) ?? mrUi.meshNodes[1] ?? mrUi.meshNodes[0]).id;
flow.push(`created project ${pid} slice hash=${hStart.slice(0, 12)}; assign target ${platformUi}`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; }
  consoleErrors.push(`console: ${m.text()}`);
  });
async function shot(name, gifFrames = false) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(420);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  if (gifFrames) {
    const gd = resolve(outDir, 'gif-frames');
    mkdirSync(gd, { recursive: true });
    await page.screenshot({ path: `${gd}/${name}.png` });
  }
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(300);
}
async function waitUntil(fn, label, tries = 250, ms = 150) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openMat(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-mat-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'گراف متریال' : 'Material graph';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-mat-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-mat-template]').count()) === 6, 'material templates', 120, 150);
}
async function loadPreset(id, nodeId) {
  await page.locator(`[data-mat-template="${id}"]`).evaluate((el) => el.click());
  await waitUntil(async () => (await page.locator('[data-mat-preview-canvas]').count()) === 1 && (await page.locator('[data-mat-node]').count()) > 0, `preset ${id}`, 120, 150);
  await page.locator('[data-mat-assign]').selectOption(nodeId);
  await waitUntil(async () => (await page.locator('[data-mat-diff]').count()) > 0, `assign diff ${id}`, 120, 150);
}

await openMat('fa');
flow.push(`UI material panel fa: templates=${await page.locator('[data-mat-template]').count()} canvas=${await page.locator('[data-mat-preview-canvas]').count()} catalogNotice="${(await page.locator('[data-mat-panel]').innerText()).includes('Three.js')}"`);
await shot('mat-empty-fa');
await switchLang('en');
await shot('mat-empty-en');
await switchLang('fa');

await loadPreset('lava', platformUi);
await waitUntil(async () => (await page.locator('[data-mat-cost]').count()) > 0, 'lava cost', 120, 150);
const costText = (await page.locator('[data-mat-cost]').innerText()).replace(/\s+/g, ' ');
const sentFa = (await page.locator('[data-mat-sentence]').first().innerText()).replace(/\s+/g, ' ');
flow.push(`UI lava preview fa: cost="${costText}" sentence="${sentFa}" nodes=${await page.locator('[data-mat-node]').count()} edges=${await page.locator('[data-mat-edge]').count()} diff="${(await page.locator('[data-mat-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 140)}"`);
await page.locator('[data-mat-preview-box]').scrollIntoViewIfNeeded();
await shot('mat-lava-preview-fa', true);
await switchLang('en');
const sentEn = (await page.locator('[data-mat-sentence]').first().innerText()).replace(/\s+/g, ' ');
flow.push(`UI lava preview en sentence="${sentEn}"`);
await shot('mat-lava-preview-en');
await switchLang('fa');

// Typed pin refusal in UI: roughness (float) -> emission (color).
await page.locator('[data-mat-editor]').scrollIntoViewIfNeeded();
await page.locator('[data-mat-pin="r:roughness:out"]').evaluate((el) => el.dispatchEvent(new MouseEvent('click', { bubbles: true })));
await page.locator('[data-mat-pin="out:emission:in"]').evaluate((el) => el.dispatchEvent(new MouseEvent('click', { bubbles: true })));
await waitUntil(async () => (await page.locator('[data-mat-reject]').count()) > 0, 'pin rejection', 80, 150);
flow.push(`typed pin refusal: "${(await page.locator('[data-mat-reject]').innerText()).replace(/\s+/g, ' ')}" edgesStill=${await page.locator('[data-mat-edge]').count()}`);
await shot('mat-pin-reject-fa');

// Apply lava assigned to platform.
await page.locator('[data-mat-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== hStart, 'material applied', 160, 150);
const hApplied = (await getProj()).data.hash;
flow.push(`UI apply lava: hash ${hStart.slice(0, 12)}→${hApplied.slice(0, 12)} assignments=${(await getProj()).data.project.materialGraph.assignments.length}`);
await page.locator('[data-mat-expand]').evaluate((el) => el.click());
await page.waitForTimeout(300);
await shot('mat-graph-lava-fa', true);
await switchLang('en');
await shot('mat-graph-lava-en');
await switchLang('fa');
// Edit color node -> preview diff -> apply -> undo via UI.
await page.locator('[data-mat-node="c"] rect').evaluate((el) => el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: 5, clientY: 5 })));
await page.locator('[data-mat-field="color"]').fill('#ff3355');
await page.locator('[data-mat-field="color"]').dispatchEvent('change');
await waitUntil(async () => (await page.locator('[data-mat-diff]').count()) > 0, 'color diff', 120, 150);
flow.push(`UI edit colour preview diff="${(await page.locator('[data-mat-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await page.locator('[data-mat-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== hApplied, 'colour applied', 160, 150);
const hEdited = (await getProj()).data.hash;
await page.locator('[data-mat-undo]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash === hApplied, 'undo restored', 160, 150);
flow.push(`UI edit+undo colour: hash ${hApplied.slice(0, 12)}→${hEdited.slice(0, 12)}→${hApplied.slice(0, 12)} restored=${(await getProj()).data.hash === hApplied}`);
await page.locator('[data-mat-expand]').evaluate((el) => el.click());
await page.waitForTimeout(250);

// Weak preset glass compatibility fallback.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
await openMat('fa', true);
await loadPreset('glass', platformUi);
await waitUntil(async () => (await page.locator('[data-mat-warning]').count()) > 0, 'compat warning', 120, 150);
flow.push(`UI weak glass: renderer=${(await getMatReport()).renderer} warning="${(await page.locator('[data-mat-warning]').innerText()).replace(/\s+/g, ' ')}" cost="${(await page.locator('[data-mat-cost]').innerText()).replace(/\s+/g, ' ')}"`);
await shot('mat-glass-weak-fa');
await switchLang('en');
await shot('mat-glass-weak-en');
await switchLang('fa');

async function getMatReport() {
  return (await get(`/api/projects/${pid}/material-graph`)).data;
}

// Strong preset ultra lava applied + side-by-side panel + main viewport.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openMat('fa', false);
await loadPreset('lava', platformUi);
await waitUntil(async () => (await page.locator('[data-mat-cost]').getAttribute('data-mat-within')) === 'true', 'ultra cost', 120, 150);
await page.locator('[data-mat-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== hEdited, 'ultra apply', 160, 150);
await page.waitForTimeout(900);
flow.push(`UI ultra lava: cost="${(await page.locator('[data-mat-cost]').innerText()).replace(/\s+/g, ' ')}" hash=${(await getProj()).data.hash.slice(0, 12)}`);
await shot('mat-sidebyside-ultra-fa');
await switchLang('en');
await shot('mat-sidebyside-ultra-en');
await switchLang('fa');

// Weak side-by-side screenshot too.
await page.locator('[data-mat-expand]').evaluate((el) => el.click());
await shot('mat-expanded-ultra-fa', true);
await page.locator('[data-mat-expand]').evaluate((el) => el.click());

// Golden render report: Three.js editor viewport vs real Godot parity capture via /play/parity.
await post(`/api/projects/${pid}/codegen`, {});
const canvasPng = await page.locator('.canvas-wrap canvas').screenshot();
writeFileSync(resolve(outDir, 'preview-canvas.png'), canvasPng);
const parity = await post(`/api/projects/${pid}/play/parity`, {
  editorPngBase64: canvasPng.toString('base64'),
  viewpoint: 'orbit',
  meanLimit: 64
});
if (parity.status !== 200) {
  flow.push(`golden parity endpoint status=${parity.status} body=${parity.text.slice(0, 200)}`);
} else {
  const rep = parity.data.report ?? parity.data;
  const keep = Object.fromEntries(['editorSize','godotSize','maxDifference','meanDifference','meanLimit','percentOverThreshold','sampleSize','summaryEn','summaryFa','threshold','verdict'].map((k) => [k, rep[k]]));
  writeFileSync(resolve(outDir, 'golden-render-report.json'), JSON.stringify(keep, null, 2) + '\n');
  flow.push(`golden render parity status=${parity.status} verdict=${keep.verdict} meanDifference=${keep.meanDifference} maxDifference=${keep.maxDifference} meanLimit=${keep.meanLimit} threshold=${keep.threshold} percentOverThreshold=${keep.percentOverThreshold}`);
}

// Real Godot Play frames of assigned lava shader (fa/en).
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '10', '--quit-after', '24', '--', '--skip-menu=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s44-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [10].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `mat-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play material ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} shaderErrors=${/SHADER ERROR|shader error/i.test(text)}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}

flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

const gifScript = `
import glob, os
from PIL import Image
want = ['mat-lava-preview-fa','mat-pin-reject-fa','mat-graph-lava-fa','mat-glass-weak-fa','mat-sidebyside-ultra-fa','mat-expanded-ultra-fa']
files = [f for f in sorted(glob.glob('${outDir}/gif-frames/*.png')) if os.path.basename(f)[:-4] in want]
files.sort(key=lambda f: want.index(os.path.basename(f)[:-4]))
imgs = [Image.open(f).convert('RGB').resize((640, 360)) for f in files]
if len(imgs) >= 2:
    imgs[0].save('${outDir}/material-graph-demo.gif', save_all=True, append_images=imgs[1:], duration=1300, loop=0, optimize=True)
    print('gif frames', len(imgs), 'bytes', os.path.getsize('${outDir}/material-graph-demo.gif'))
`;
const gifRes = spawnSync('python3', ['-c', gifScript], { encoding: 'utf8' });
if (gifRes.stdout) perf.push(gifRes.stdout.trim());
saveLogs();

const shots = [
  'mat-empty-fa','mat-empty-en','mat-lava-preview-fa','mat-lava-preview-en','mat-pin-reject-fa',
  'mat-graph-lava-fa','mat-graph-lava-en','mat-glass-weak-fa','mat-glass-weak-en',
  'mat-sidebyside-ultra-fa','mat-sidebyside-ultra-en','mat-expanded-ultra-fa',
  'mat-play-fa-1','mat-play-en-1'
];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-44-${s}.png`));
console.log(flow.join('\n'));
console.log(apiLog.join('\n'));
console.log(perf.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
if (consoleErrors.length) process.exit(1);
