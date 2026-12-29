import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s31';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-31');
mkdirSync(outDir, { recursive: true });
const flow = [], agentLog = [], parity = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const data = await res.json().catch(() => null);
  return { status: res.status, data };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'parity.log'), parity.join('\n') + '\n');
}
function dataUrlToFile(src, name) {
  const m = /^data:image\/png;base64,(.*)$/.exec(src || '');
  if (!m) return false;
  writeFileSync(resolve(outDir, name), Buffer.from(m[1], 'base64'));
  return true;
}

const created = await post('/api/projects', { nameFa: 'دید', nameEn: 'Vision', template: 'slice' });
const projectId = created.data.project.id;
const toolsRes = await get(`/api/projects/${projectId}/agent/tools`);
writeFileSync(resolve(outDir, 'tools.json'), JSON.stringify(toolsRes.data, null, 2) + '\n');
flow.push(`tools registry: ${toolsRes.data?.tools?.length} scene tools=${toolsRes.data?.tools?.map((t) => t.id).join(',')} viewpoints=${toolsRes.data?.viewpoints?.join('/')} caps=${toolsRes.data?.maxIterations}/${toolsRes.data?.maxSteps}/${toolsRes.data?.maxBudgetTokens}`);
const initProject = (await get(`/api/projects/${projectId}`)).data;
const initHash = initProject.hash;
const nodesBefore = initProject.project.scenes[0].nodes.length;
flow.push(`created slice project ${projectId}; hash ${initHash.slice(0, 12)} nodes=${nodesBefore}`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
const page = await context.newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected += 1; return; }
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
  await page.evaluate((target) => { const b = document.querySelectorAll('.top-actions .lang button'); b[target === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
  await page.waitForTimeout(220);
}
async function domClick(sel, nth = 0) {
  await page.locator(sel).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(180);
}
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
const getHash = async () => (await getProject()).hash;
async function waitUntil(fn, label, tries = 400, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function scrollTo(sel) {
  await page.locator(sel).first().evaluate((el) => el.scrollIntoView({ block: 'center', inline: 'nearest' }));
  await page.waitForTimeout(260);
}
async function openAgent(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if (!(await page.locator('[data-agent-panel]').count())) {
    const label = lang === 'fa' ? 'دستیار' : 'Assistant';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(280);
  }
  await page.waitForSelector('[data-agent-panel]', { timeout: 9000 });
  await page.waitForTimeout(260);
}

await openAgent('fa');
await scrollTo('[data-agent-tools-section]');
// UI typed tool runner: preview then execute through Command Bus.
await domClick('[data-tool-preview]');
await waitUntil(async () => ((await page.locator('[data-tool-result]').innerText().catch(() => '')) || '').length > 0, 'tool preview result');
const previewTxt = (await page.locator('[data-tool-result]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI typed tool preview: ${previewTxt}`);
await domClick('[data-tool-run]');
await waitUntil(async () => ((await page.locator('[data-tool-result]').innerText().catch(() => '')) || '').includes('place_box') || ((await page.locator('[data-tool-result]').innerText().catch(() => '')) || '').length > 0, 'tool run result');
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length === nodesBefore + 1, 'tool node added');
const toolRunTxt = (await page.locator('[data-tool-result]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI typed tool run: ${toolRunTxt} nodes=${nodesBefore}->${(await getProject()).project.scenes[0].nodes.length}`);
await shot('agent-tools-fa');
await switchLang('en');
await shot('agent-tools-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === initHash, 'undo tool exact');
flow.push(`UI undo tool restored exact initial hash ${initHash.slice(0, 12)} nodes=${(await getProject()).project.scenes[0].nodes.length}`);

// Vision section: capture Three.js preview + Godot Play before, run loop, capture after.
await scrollTo('[data-agent-vision-section]');
await waitUntil(async () => (await page.locator('[data-vision-brief]').count()) > 0, 'vision controls');
await domClick('[data-vision-capture-preview]');
await page.waitForSelector('[data-vision-preview-image]', { timeout: 20000 });
let previewSrc = await page.locator('[data-vision-preview-image]').getAttribute('src');
dataUrlToFile(previewSrc, 'vision-before-preview-orbit.png');
flow.push(`UI preview capture before: ${(await page.locator('[data-vision-capture-info]').innerText()).replace(/\s+/g, ' ')}`);
await domClick('[data-vision-capture-play]');
await page.waitForSelector('[data-vision-play-image]', { timeout: 60000 });
let playSrc = await page.locator('[data-vision-play-image]').getAttribute('src');
dataUrlToFile(playSrc, 'vision-before-play-orbit.png');
flow.push(`UI play capture before: ${(await page.locator('[data-vision-capture-info]').innerText()).replace(/\s+/g, ' ')}`);
await scrollTo('.canvas-wrap');
await shot('agent-vision-before-fa');
await switchLang('en');
await shot('agent-vision-before-en');
await switchLang('fa');
await scrollTo('[data-agent-vision-section]');
await domClick('[data-vision-run]');
flow.push('UI vision loop started (button busy)');
await page.waitForSelector('[data-vision-run][data-vision-status="done"]', { timeout: 180000 });
await page.waitForTimeout(400);
const vrun = (await getProject()).project.agent.visionRuns[0];
writeFileSync(resolve(outDir, 'vision-run.json'), JSON.stringify(vrun, null, 2) + '\n');
const decisionsPath = resolve(dataDir, 'projects', `${projectId}.triadia/.triadia/vision/decisions.jsonl`);
if (existsSync(decisionsPath)) copyFileSync(decisionsPath, resolve(outDir, 'decisions.jsonl'));
const afterProj = await getProject();
const afterNodes = afterProj.project.scenes[0].nodes;
const roomCount = afterNodes.filter((n) => n.tags?.includes('agent_room')).length;
const lightCount = afterNodes.filter((n) => n.tags?.includes('vision_light')).length;
const spawnCount = afterNodes.filter((n) => n.tags?.includes('vision_spawn')).length;
flow.push(`UI vision loop done: run=${vrun.id} status=${vrun.status} iterations=${vrun.iterations.length} totalTokens=${vrun.totalTokens} firstPassed=${vrun.iterations[0].passed} lastPassed=${vrun.iterations[vrun.iterations.length - 1].passed} corrections=${vrun.iterations[0].corrections.length} sceneNodes=${nodesBefore}->${afterNodes.length} roomBoxes=${roomCount} lights=${lightCount} spawns=${spawnCount} stop="${vrun.stoppedReasonEn}"`);
playSrc = await page.locator('[data-vision-play-image]').getAttribute('src');
dataUrlToFile(playSrc, 'vision-after-play-orbit.png');
// Capture Three.js preview after the loop at the same viewpoint.
const [previewResp] = await Promise.all([
  page.waitForResponse((r) => r.url().includes('/agent/vision/capture') && r.request().method() === 'POST', { timeout: 20000 }),
  domClick('[data-vision-capture-preview]')
]);
await previewResp.finished();
await page.waitForTimeout(500);
previewSrc = await page.locator('[data-vision-preview-image]').getAttribute('src');
dataUrlToFile(previewSrc, 'vision-after-preview-orbit.png');
flow.push(`UI preview capture after: ${(await page.locator('[data-vision-capture-info]').innerText()).replace(/\s+/g, ' ')}`);
await scrollTo('.canvas-wrap');
await shot('agent-vision-after-fa');
await scrollTo('[data-vision-run]');
await shot('agent-vision-panel-fa');
await switchLang('en');
await scrollTo('.canvas-wrap');
await shot('agent-vision-after-en');
await switchLang('fa');
await scrollTo('[data-vision-run]');

// Image comparison (Three.js preview vs Godot Play at the same IR + viewpoint).
const diffRes = spawnSync('python3', ['-c', `
from PIL import Image, ImageChops
import json, os
out = '${outDir}'
def mean_diff(a, b):
    ia = Image.open(os.path.join(out, a)).convert('RGB')
    ib = Image.open(os.path.join(out, b)).convert('RGB')
    if ia.size != ib.size:
        ib = ib.resize(ia.size)
    d = ImageChops.difference(ia, ib)
    px = list(d.getdata())
    m = sum(sum(p) for p in px) / (len(px) * 3.0)
    over = sum(1 for p in px if (p[0]+p[1]+p[2])/3.0 > 32) / float(len(px))
    return round(m, 2), round(over * 100.0, 2)
res = {}
res['before'] = mean_diff('vision-before-preview-orbit.png', 'vision-before-play-orbit.png')
res['after'] = mean_diff('vision-after-preview-orbit.png', 'vision-after-play-orbit.png')
print(json.dumps(res))
`], { encoding: 'utf8' });
const diff = JSON.parse((diffRes.stdout || '{}').trim() || '{}');
flow.push(`image diff preview-vs-play: before meanAbs=${diff.before?.[0]} over32=${diff.before?.[1]}% ; after meanAbs=${diff.after?.[0]} over32=${diff.after?.[1]}% (tolerance documented in docs/AGENT-TOOLS.md)`);
parity.push(`PREVIEW_VS_PLAY before meanAbsRgb=${diff.before?.[0]}/255 over32=${diff.before?.[1]}% after meanAbsRgb=${diff.after?.[0]}/255 over32=${diff.after?.[1]}%`);
// Save preview snapshots + decisions into evidence.
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected blocked responses: ${expected}\n`);
await browser.close();

// API agent path proof on a fresh project.
{
  const r = await post('/api/projects', { nameFa: 'مسیر دید', nameEn: 'Vision path', template: 'slice' });
  const pid = r.data.project.id;
  const p0 = (await get(`/api/projects/${pid}`)).data;
  const h0 = p0.hash;
  const a = await post(`/api/projects/${pid}/agent/tools/run`, { tool: 'place_box', args: { name: 'Brief platform', position: [0, 1, 0], size: [4, 0.4, 3], color: '#4dd4c6' }, preview: true });
  agentLog.push(`tool preview place_box: status=${a.status} previewChanged=${a.data?.preview?.diff?.changed} summaryEn="${a.data?.preview?.diff?.humanEn?.[0]}"`);
  const b = await post(`/api/projects/${pid}/agent/tools/run`, { tool: 'place_box', args: { name: 'Brief platform', position: [0, 1, 0], size: [4, 0.4, 3], color: '#4dd4c6' } });
  agentLog.push(`tool run place_box: status=${b.status} hash ${h0.slice(0, 8)}->${String(b.data?.hash).slice(0, 8)} addedNodes=${b.data?.diff?.addedNodes?.length} auditActor=${b.data?.audit?.actorKind} tool=${b.data?.audit?.tool} cost=${b.data?.audit?.tokenCost}`);
  const bad = await post(`/api/projects/${pid}/agent/tools/run`, { tool: 'place_box', args: { name: 'Too big', position: [0, 0, 0], size: [500, 1, 1] } });
  agentLog.push(`tool out-of-range rejected: status=${bad.status} code=${bad.data?.error?.code} fa="${bad.data?.error?.messageFa}" en="${bad.data?.error?.messageEn}"`);
  const u = await post(`/api/projects/${pid}/undo`, {});
  agentLog.push(`undo tool run: restored exact=${u.data?.hash === h0}`);
  const badTerr = await post(`/api/projects/${pid}/agent/tools/run`, { tool: 'generate_terrain', args: { preset: 'hills', seed: 7, amplitude: 6.0 } });
  agentLog.push(`broad terrain unconfirmed: status=${badTerr.status} code=${badTerr.data?.error?.code}`);
  const hist = await get(`/api/projects/${pid}/history`);
  agentLog.push(`audit visible: place_box=${hist.data?.audit?.some((x) => x.tool === 'place_box' && x.actorKind === 'agent')}`);
  const mainHist = await get(`/api/projects/${projectId}/history`);
  agentLog.push(`main scene vision audit: place_box=${mainHist.data?.audit?.some((x) => x.tool === 'place_box')} place_light=${mainHist.data?.audit?.some((x) => x.tool === 'place_light')} place_spawn=${mainHist.data?.audit?.some((x) => x.tool === 'place_spawn')} agent_vision=${mainHist.data?.audit?.some((x) => x.tool === 'agent_vision')} totalAgent=${mainHist.data?.audit?.filter((x) => x.actorKind === 'agent').length}`);
  saveLogs();
}

const wanted = [
  'agent-tools-fa', 'agent-tools-en', 'agent-vision-before-fa', 'agent-vision-before-en',
  'agent-vision-after-fa', 'agent-vision-after-en', 'agent-vision-panel-fa',
  'vision-before-preview-orbit', 'vision-before-play-orbit',
  'vision-after-preview-orbit', 'vision-after-play-orbit'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-31-${name.replace('agent-', '').replace('vision-', 'vision-')}.png`));
}
saveLogs();
console.log('STAGE31 CAPTURE OK');
console.log(flow.join('\n'));
console.log(agentLog.join('\n'));
console.log(parity.join('\n'));
process.exit(0);
