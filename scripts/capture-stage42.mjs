import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43142';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s42';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-42');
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
  writeFileSync(resolve(outDir, 'graph-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}

// --- API project evidence ---
const createdApi = await post('/api/projects', { nameFa: 'گراف', nameEn: 'Graph API', template: 'slice' });
const apid = createdApi.data.project.id;
const graphOf = (id) => get(`/api/projects/${id}/graph`);
const g0 = (await graphOf(apid)).data;
const r0 = await get(`/api/projects/${apid}`);
const h0 = r0.data.hash;
apiLog.push(`GET graph: active=${g0.active} catalogue=${g0.catalogue.length} templates=${g0.templatesMeta.map((x) => x.id).join(',')} limits=${g0.limits.maxGraphs}graphs/${g0.limits.maxNodes}nodes/${g0.limits.maxEdges}edges budget=${g0.budget.maxNodesPerFrame} pinKinds=${g0.pinKinds.join(',')} soundHooks=${g0.soundHooks.length}`);
const demo = g0.templates.find((x) => x.id === 'behaviour-demo');
const cfg = { schemaVersion: 1, activeGraphId: 'behaviour-demo', layoutRtl: false, graphs: [demo] };
const pv = await post(`/api/projects/${apid}/graph/preview`, { graphConfig: cfg });
apiLog.push(`preview template behaviour-demo: status=${pv.status} diffEn="${pv.data.preview.diff.summaryEn}" confirmRequired=${pv.data.preview.confirmation.required} sentencesFa=${pv.data.sentencesFa.length} sentencesEn=${pv.data.sentencesEn.length} budget=${pv.data.budget.estimatedNodesPerFrame}/${pv.data.budget.maxNodesPerFrame} within=${pv.data.budget.withinBudget} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
const un = await post(`/api/projects/${apid}/graph/apply`, { graphConfig: cfg });
apiLog.push(`unconfirmed apply: status=${un.status} code=${un.data?.error?.code} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
const applied = await post(`/api/projects/${apid}/graph/apply`, { graphConfig: cfg, confirmed: true });
const h1 = (await get(`/api/projects/${apid}`)).data.hash;
apiLog.push(`confirmed apply: status=${applied.status} hash ${h0.slice(0, 12)}→${h1.slice(0, 12)} audit actor=${applied.data.outcome.audit.actorKind} kind=${applied.data.outcome.audit.commandKinds.join(',')} diffEn="${applied.data.outcome.diff.summaryEn}"`);
const sim = await post(`/api/projects/${apid}/graph/simulate`, {});
apiLog.push(`simulate demo: status=${sim.status} summary=${JSON.stringify(sim.data.summary)} frames=${sim.data.frames.length} fires=${sim.data.fires.length} firstFiringTick=${sim.data.frames[0]?.tick} firstNodes=${sim.data.frames[0]?.firingNodeIds.join('+')}`);
const badCfg = JSON.parse(JSON.stringify(cfg));
badCfg.graphs[0].edges.push({ id: 'bad', from: 'n_amount', fromPin: 'value', to: 'n_win', toPin: 'exec' });
const bad = await post(`/api/projects/${apid}/graph/preview`, { graphConfig: badCfg });
apiLog.push(`invalid pin type preview: status=${bad.status} code=${bad.data?.error?.code} messageEn="${bad.data?.error?.messageEn}" hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === h1}`);
// Undo, then agent preview/write gate.
const undoApi = await post(`/api/projects/${apid}/undo`, {});
apiLog.push(`undo apply: status=${undoApi.status} hashRestored=${(await get(`/api/projects/${apid}`)).data.hash === h0}`);
const agentUn = await post(`/api/projects/${apid}/graph/apply`, { graphConfig: cfg, confirmed: false, actor: { kind: 'agent', tool: 'graph_write', tokenCost: 12 } });
const hA = (await get(`/api/projects/${apid}`)).data.hash;
apiLog.push(`agent graph_write unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tier=${agentUn.data?.error?.tier} cost=${agentUn.data?.error?.cost} tool=${agentUn.data?.error?.tool} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === hA} diffPreview="${agentUn.data?.error?.preview?.diff?.summaryEn}"`);
const agentOk = await post(`/api/projects/${apid}/graph/apply`, { graphConfig: cfg, confirmed: true, actor: { kind: 'agent', tool: 'graph_write', tokenCost: 12 } });
apiLog.push(`agent graph_write confirmed: status=${agentOk.status} audit actor=${agentOk.data.outcome.audit.actorKind} tool=${agentOk.data.outcome.audit.tool} cost=${agentOk.data.outcome.audit.tokenCost} kind=${agentOk.data.outcome.audit.commandKinds.join(',')}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools catalogue has graph_read=${tools.text.includes('graph_read')} graph_write=${tools.text.includes('graph_write')}`);

// --- Real Godot Play write-movie frames (HUD debug highlight) ---
const apiProject = await get(`/api/projects/${apid}`);
if (!existsSync(resolve(dataDir, 'projects', `${apid}.triadia`, 'generated', 'godot', 'project.godot'))) {
  await post(`/api/projects/${apid}/play/start`, { resolution: '1280x720', weakSimulation: true, actor: { kind: 'user' } });
  await sleep(1500);
  await post(`/api/projects/${apid}/play/stop`, {});
}
for (const lang of ['fa', 'en']) {
  const genDir = resolve(dataDir, 'projects', `${apid}.triadia`, 'generated', 'godot');
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '56', '--', '--skip-menu=1', '--graph-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve(outDir, `xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  const picked = [8, 27];
  picked.forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `graph-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play write-movie ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} graphReady=${text.includes('TRIADIA_GRAPH_READY')} fireLines=${(text.match(/TRIADIA_GRAPH_FIRE/g) || []).length}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}

// --- UI flow ---
const created = await post('/api/projects', { nameFa: 'گراف', nameEn: 'Graph UI', template: 'slice' });
const pid = created.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
let hash0 = (await getProj()).data.hash;
flow.push(`created project ${pid}; template slice hash=${hash0.slice(0, 12)}`);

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
  await page.waitForTimeout(340);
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
async function openGraph(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-graph-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'گراف' : 'Graph';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-graph-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-graph-templates]').count()) > 0, 'graph templates', 120, 150);
}

await openGraph('fa');
flow.push(`UI graph panel fa: templates=${await page.locator('[data-graph-template]').count()} empty=${await page.locator('[data-graph-empty]').count()} issues=${await page.locator('[data-graph-issue]').count()}`);
await shot('graph-empty-fa');
await switchLang('en');
await shot('graph-empty-en');
await switchLang('fa');

// Load behaviour-demo template into draft -> preview Diff + sentences.
await page.locator('[data-graph-template="behaviour-demo"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-graph-preview]').count()) > 0 && (await page.locator('[data-graph-node]').count()) === 12, 'template preview', 160, 150);
flow.push(`template preview: nodes=${await page.locator('[data-graph-node]').count()} edges=${await page.locator('[data-graph-edge]').count()} sentencesFa=${await page.locator('[data-graph-sentence]').count()} preview="${(await page.locator('[data-graph-preview]').innerText()).replace(/\s+/g, ' ').slice(0, 180)}" hashUnchanged=${(await getProj()).data.hash === hash0}`);
await shot('graph-template-preview-fa', true);
await switchLang('en');
await shot('graph-template-preview-en');
await switchLang('fa');

// Apply template from UI.
await page.locator('[data-graph-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== hash0, 'graph applied hash', 160, 150);
await waitUntil(async () => (await page.locator('[data-graph-preview]').count()) === 0, 'preview cleared after apply', 160, 150);
const hApplied = (await getProj()).data.hash;
flow.push(`UI applied template: hash ${hash0.slice(0, 12)}→${hApplied.slice(0, 12)} nodes=${await page.locator('[data-graph-node]').count()} edges=${await page.locator('[data-graph-edge]').count()} sentences=${await page.locator('[data-graph-sentence]').count()} issues=${await page.locator('[data-graph-issue]').count()}`);
await page.locator('[data-graph-sentences]').scrollIntoViewIfNeeded();
await shot('graph-sentences-fa', true);
await switchLang('en');
await page.locator('[data-graph-sentences]').scrollIntoViewIfNeeded();
await shot('graph-sentences-en');
await switchLang('fa');

await page.locator('[data-graph-expand]').evaluate((el) => el.click());
await page.waitForTimeout(250);
// Typed-pin refusal in UI: number output to string input.
await page.locator('[data-graph-pin="n_amount:value:out"]').evaluate((el) => el.dispatchEvent(new MouseEvent("click", { bubbles: true })));
await page.locator('[data-graph-pin="n_hello:text:in"]').evaluate((el) => el.dispatchEvent(new MouseEvent("click", { bubbles: true })));
await waitUntil(async () => (await page.locator('[data-graph-reject]').count()) > 0, 'pin rejection', 80, 150);
const rejectText = (await page.locator('[data-graph-reject]').innerText()).replace(/\s+/g, ' ');
flow.push(`typed pin rejection: "${rejectText}" edgesStill=${await page.locator('[data-graph-edge]').count()}`);
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await shot('graph-pin-reject-fa');

// Add node, connect exec pins, preview, apply, then Undo via UI.
await page.locator('[data-graph-add="action_text"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-graph-node]').count()) === 13, 'node added', 120, 150);
const newNodeId = await page.locator('[data-graph-node]').last().getAttribute('data-graph-node');
await page.locator('[data-graph-pin="n_start:exec:out"]').evaluate((el) => el.dispatchEvent(new MouseEvent("click", { bubbles: true })));
await page.locator(`[data-graph-pin="${newNodeId}:exec:in"]`).evaluate((el) => el.dispatchEvent(new MouseEvent("click", { bubbles: true })));
await waitUntil(async () => (await page.locator('[data-graph-edge]').count()) === 10, 'edge connected', 120, 150);
await waitUntil(async () => (await page.locator('[data-graph-preview]').count()) > 0, 'edit preview', 120, 150);
flow.push(`UI edit: added ${newNodeId} and connected n_start→${newNodeId}; preview="${(await page.locator('[data-graph-preview]').innerText()).replace(/\s+/g, ' ').slice(0, 130)}"`);
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await shot('graph-edit-preview-fa');
await page.locator('[data-graph-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== hApplied, 'edit applied', 160, 150);
const hEdited = (await getProj()).data.hash;
flow.push(`UI edit applied: hash ${hApplied.slice(0, 12)}→${hEdited.slice(0, 12)} nodes=${(await getProj()).data.project.graph.graphs[0].nodes.length} edges=${(await getProj()).data.project.graph.graphs[0].edges.length}`);
await shot('graph-applied-fa');
await page.locator('[data-graph-undo]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash === hApplied, 'undo restored hash', 160, 150);
await page.waitForTimeout(700);
await waitUntil(async () => (await page.locator('[data-graph-node]').count()) === 12, 'undo reloaded 12 nodes', 80, 150);
flow.push(`UI undo: hash restored=${(await getProj()).data.hash === hApplied} nodes=${await page.locator('[data-graph-node]').count()} edges=${await page.locator('[data-graph-edge]').count()}`);
await shot('graph-undone-fa');

// Copy/paste subgraph preview (select n_touch then copy).
await page.locator('[data-graph-svg] [data-graph-node="n_touch"] rect').evaluate((el) => el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, clientX: 5, clientY: 5 })));
await page.locator('[data-graph-copy]').evaluate((el) => el.click());
await page.locator('[data-graph-paste]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-graph-node]').count()) > 12, 'paste nodes', 120, 150);
flow.push(`UI copy/paste subgraph: nodes=${await page.locator('[data-graph-node]').count()} edges=${await page.locator('[data-graph-edge]').count()} preview="${(await page.locator('[data-graph-preview]').innerText()).replace(/\s+/g, ' ').slice(0, 110)}"`);
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await shot('graph-paste-preview-fa');
// Reload applied graph to drop draft.
await openGraph('fa');
await waitUntil(async () => (await page.locator('[data-graph-node]').count()) === 12, 'graph reload 12 nodes', 160, 150);
await page.locator('[data-graph-expand]').evaluate((el) => el.click());
await page.waitForTimeout(250);

// RTL layout toggle.
await page.locator('[data-graph-layout-rtl]').check();
await waitUntil(async () => (await page.locator('[data-graph-preview]').count()) > 0, 'rtl preview', 120, 150);
flow.push(`UI RTL layout toggle: preview="${(await page.locator('[data-graph-preview]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await shot('graph-layout-rtl-fa');
await page.locator('[data-graph-layout-rtl]').uncheck();
await openGraph('fa');
await page.locator('[data-graph-expand]').evaluate((el) => el.click());
await page.waitForTimeout(250);

// Debug timeline highlight.
await page.locator('[data-graph-debug-run]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-graph-firing]').count()) > 0, 'debug timeline firing', 80, 150);
const fireText = (await page.locator('[data-graph-firing]').innerText()).replace(/\s+/g, ' ');
const fireNodes = await page.locator('[data-graph-node-fire="true"]').count();
flow.push(`UI debug timeline: firing="${fireText}" highlightedNodes=${fireNodes} state="${(await page.locator('[data-graph-debug-state]').innerText()).replace(/\s+/g, ' ')}"`);
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await shot('graph-debug-fa', true);
await page.locator('[data-graph-debug]').scrollIntoViewIfNeeded();
await shot('graph-debug-state-fa');
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await switchLang('en');
await shot('graph-debug-en');
await switchLang('fa');
await page.locator('[data-graph-debug-run]').evaluate((el) => el.click());

// Live debug during real Godot Play (server passes --graph-demo=1).
await page.locator('[data-graph-play]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-graph-firing]').count()) > 0, 'Play live debug starting', 200, 200);
for (let i = 0; i < 120; i++) {
  const st = await get(`/api/projects/${pid}/play/status`);
  const hit = (st.data.lines || []).some((l) => String(l.raw || '').includes('TRIADIA_GRAPH_FIRE') && String(l.raw || '').includes('won=true'));
  if (hit) break;
  await sleep(150);
}
await sleep(750);
await waitUntil(async () => (await page.locator('[data-graph-node-fire="true"]').count()) > 0, 'Play live debug highlight', 80, 150);
const playFire = (await page.locator('[data-graph-firing]').innerText()).replace(/\s+/g, ' ');
const playNodes = await page.locator('[data-graph-node-fire="true"]').count();
const playStatus = await get(`/api/projects/${pid}/play/status`);
flow.push(`UI debug in Play: running=${playStatus.data.running} firing="${playFire}" highlightedNodes=${playNodes} fireLines=${(playStatus.data.lines || []).filter((l) => String(l.raw || '').includes('TRIADIA_GRAPH_FIRE')).length}`);
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await shot('graph-play-debug-fa', true);
await page.locator('[data-graph-debug]').scrollIntoViewIfNeeded();
await shot('graph-play-debug-state-fa');
await page.locator('[data-graph-editor]').scrollIntoViewIfNeeded();
await switchLang('en');
await shot('graph-play-debug-en');
await switchLang('fa');
await page.locator('[data-graph-play]').evaluate((el) => el.click());
await waitUntil(async () => !(await get(`/api/projects/${pid}/play/status`)).data.running, 'play stopped', 120, 200);
await page.locator('[data-graph-expand]').evaluate((el) => el.click());
await page.waitForTimeout(250);

// Weak and strong (ultra) preset passes.
await openGraph('fa', true);
await page.locator('[data-graph-sentences]').scrollIntoViewIfNeeded();
await shot('graph-weak-fa');
await switchLang('en');
await shot('graph-weak-en');
await switchLang('fa');
const setPreset = await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
flow.push(`preset command status=${setPreset.status} preset=${(await getProj()).data.project.settings.preset}`);
await openGraph('fa', false);
await waitUntil(async () => (await page.locator('[data-graph-budget]').getAttribute('data-graph-within')) === 'true', 'ultra budget', 120, 150);
flow.push(`ultra preset graph budget: ${(await page.locator('[data-graph-budget]').innerText()).replace(/\s+/g, ' ').slice(0, 180)}`);
await page.locator('[data-graph-sentences]').scrollIntoViewIfNeeded();
await shot('graph-ultra-fa');
await switchLang('en');
await shot('graph-ultra-en');

flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// Demo GIF from real UI frames (template preview -> sentences -> debug -> Play).
const gifScript = `
import glob, os
from PIL import Image
files = sorted(glob.glob('${outDir}/gif-frames/*.png'))
files.sort(key=lambda f: ['graph-template-preview-fa','graph-sentences-fa','graph-debug-fa','graph-play-debug-fa'].index(os.path.basename(f)[:-4]) if os.path.basename(f)[:-4] in ['graph-template-preview-fa','graph-sentences-fa','graph-debug-fa','graph-play-debug-fa'] else 99)
files = [f for f in files if os.path.basename(f)[:-4] in ['graph-template-preview-fa','graph-sentences-fa','graph-debug-fa','graph-play-debug-fa']]
imgs = []
for f in files:
    im = Image.open(f).convert('RGB').resize((640, 360))
    imgs.append(im)
if len(imgs) >= 2:
    imgs[0].save('${outDir}/graph-behaviour-demo.gif', save_all=True, append_images=imgs[1:], duration=1300, loop=0, optimize=True)
    print('gif frames', len(imgs), 'bytes', os.path.getsize('${outDir}/graph-behaviour-demo.gif'))
`;
const gifRes = spawnSync('python3', ['-c', gifScript], { encoding: 'utf8' });
if (gifRes.stdout) perf.push(gifRes.stdout.trim());

const shots = [
  'graph-empty-fa', 'graph-empty-en', 'graph-template-preview-fa', 'graph-template-preview-en',
  'graph-sentences-fa', 'graph-sentences-en', 'graph-pin-reject-fa', 'graph-edit-preview-fa',
  'graph-applied-fa', 'graph-undone-fa', 'graph-paste-preview-fa', 'graph-layout-rtl-fa',
  'graph-debug-fa', 'graph-debug-state-fa', 'graph-debug-en', 'graph-play-debug-fa', 'graph-play-debug-state-fa', 'graph-play-debug-en',
  'graph-weak-fa', 'graph-weak-en', 'graph-ultra-fa', 'graph-ultra-en',
  'graph-play-fa-1', 'graph-play-fa-2', 'graph-play-en-1', 'graph-play-en-2'
];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-42-${s}.png`));
console.log(flow.join('\n'));
console.log(apiLog.join('\n'));
console.log(perf.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
if (consoleErrors.length) process.exit(1);
