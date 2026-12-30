// CI golden render report for stage 44: fixed material set (lava preset on the
// slice project), real Three.js editor canvas vs real Godot Play capture via
// /play/parity, compared at the documented tolerance.
import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { writeFileSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43146';
const outPath = process.env.GOLDEN_REPORT || resolve('docs/evidence/stage-44/golden-render-report.json');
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

const created = await post('/api/projects', { nameFa: 'رندر طلایی', nameEn: 'Golden render', template: 'slice' });
if (created.status !== 201) throw new Error(`create project failed ${created.status}: ${created.text.slice(0, 200)}`);
const pid = created.data.project.id;
const mr = (await get(`/api/projects/${pid}/material-graph`)).data;
const node = (mr.meshNodes.find((n) => n.name.includes('Moving')) ?? mr.meshNodes[1] ?? mr.meshNodes[0]).id;
const lava = mr.templates.find((g) => g.id === 'lava');
const cfg = { schemaVersion: 1, activeGraphId: 'lava', graphs: [lava], assignments: [{ nodeId: node, graphId: 'lava' }] };
const applied = await post(`/api/projects/${pid}/material-graph/apply`, { materialGraphConfig: cfg, confirmed: true });
if (applied.status !== 200) throw new Error(`apply failed ${applied.status}: ${applied.text.slice(0, 200)}`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
await page.goto(`${base}/?lang=en&theme=dark&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 20000 });
await sleep(1500);
const canvasPng = await page.locator('.canvas-wrap canvas').screenshot();
await browser.close();
const gen = await post(`/api/projects/${pid}/codegen`, {});
if (gen.status !== 200) throw new Error(`codegen failed ${gen.status}: ${gen.text.slice(0, 200)}`);
const parity = await post(`/api/projects/${pid}/play/parity`, {
  editorPngBase64: canvasPng.toString('base64'),
  viewpoint: 'orbit',
  meanLimit: 64,
});
if (parity.status !== 200) throw new Error(`parity failed ${parity.status}: ${parity.text.slice(0, 200)}`);
const rep = parity.data.report ?? parity.data;
const keep = Object.fromEntries(['editorSize', 'godotSize', 'maxDifference', 'meanDifference', 'meanLimit', 'percentOverThreshold', 'sampleSize', 'summaryEn', 'summaryFa', 'threshold', 'verdict'].map((k) => [k, rep[k]]));
if (outPath !== '-') {
  mkdirSync(dirname(resolve(outPath)), { recursive: true });
  writeFileSync(resolve(outPath), JSON.stringify(keep, null, 2) + '\n');
}
console.log(`golden render parity verdict=${keep.verdict} meanDifference=${keep.meanDifference} limit=${keep.meanLimit} (${(Number(keep.meanLimit)*100).toFixed(1)}%) overThreshold=${keep.percentOverThreshold}%`);
if (keep.verdict !== 'within_documented_parity') throw new Error(`golden render parity failed: ${keep.verdict}`);
// Server report returns meanDifference and meanLimit as fractions (0..1);
// meanLimit is the documented tolerance fraction, not a percentage.
if (typeof keep.meanDifference === 'number' && keep.meanLimit > 0 && keep.meanDifference > keep.meanLimit) {
  throw new Error(`golden render mean difference ${keep.meanDifference} above limit ${keep.meanLimit}`);
}
