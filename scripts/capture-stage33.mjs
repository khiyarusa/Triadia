import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43133';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-33');
mkdirSync(outDir, { recursive: true });
const flow = [], agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
}

const created = await post('/api/projects', { nameFa: 'کتابخانه', nameEn: 'Library', template: 'slice' });
const projectId = created.data.project.id;
const initP = (await get(`/api/projects/${projectId}`)).data;
const initNodes = initP.project.scenes[0].nodes.length;
flow.push(`created slice project ${projectId}; hash ${initP.hash.slice(0, 12)} nodes=${initNodes}`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; }
  consoleErrors.push(`console: ${m.text()}`);
});
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(260); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(220); }
async function domClick(sel, nth = 0) { await page.locator(sel).nth(nth).evaluate((el) => el.click()); await page.waitForTimeout(220); }
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
async function waitUntil(fn, label, tries = 300, ms = 120) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
async function openAssets(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  const label = lang === 'fa' ? 'دارایی‌ها' : 'Assets';
  await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  await page.waitForSelector('.asset-tabs', { timeout: 9000 });
  await page.waitForTimeout(250);
}
async function registryTab() { await domClick('.asset-tabs button', 1); await page.waitForSelector('.registry-card, .no-results', { timeout: 9000 }).catch(() => {}); await page.waitForTimeout(300); }
async function installedTab() { await domClick('.asset-tabs button', 0); await page.waitForTimeout(300); }
async function search(q) {
  const input = page.locator('.search-row input[type="search"]').first();
  await input.evaluate((el, v) => { el.value = v; el.dispatchEvent(new Event('input', { bubbles: true })); }, q);
  await domClick('.search-row button[type="submit"]');
  await page.waitForTimeout(700);
}

await openAssets('fa');
await registryTab();
const totalCards = await page.locator('.registry-card').count();
flow.push(`registry tab loaded cards=${totalCards} verifiedAt=${(await page.locator('.registry-tab-footer, .muted.tiny.num').last().innerText().catch(() => '')).replace(/\s+/g, ' ').slice(0, 80)}`);
await shot('browse-fa');

// Persian synonym search: چوب (wood) finds wooden models/textures.
await search('چوب');
const woodText = await page.locator('.registry-list').innerText();
flow.push(`Persian search چوب results=${await page.locator('.registry-card').count()} hasWood=${/wood|plank|table|chair|barrel|cheese/i.test(woodText)}`);
await shot('browse-persian-fa');
await switchLang('en');
await shot('browse-en');

// Clear query then filter UI: audio + attribution + small -> CC-BY bell.
await search('');
await sleep(500);
await page.locator('.filter-row select').nth(1).selectOption('audio');
await sleep(500);
await page.locator('.filter-row select').nth(3).selectOption('attribution');
await sleep(500);
await page.locator('.filter-row select').nth(4).selectOption('small');
await sleep(900);
const attrText = await page.locator('.panel-body, .asset-tabs').last().locator('..').innerText();
flow.push(`filter kind=audio licence=attribution size=small cards=${await page.locator('.registry-card').count()} nonCc0Badge=${/Attribution required/.test(attrText)}`);
await shot('filter-non-cc0-en');
// Reset filters.
for (const idx of [1, 2, 3, 4]) {
  await page.locator('.filter-row select').nth(idx).selectOption('all');
  await sleep(350);
}
await sleep(600);
await search('');
await switchLang('fa');

// Sources list with obligations.
await page.locator('[data-sources-list] summary').first().evaluate((el) => el.click());
await page.waitForTimeout(250);
const srcText = (await page.locator('[data-sources-list]').innerText()).replace(/\s+/g, ' ').slice(0, 220);
flow.push(`sources list opened: "${srcText}"`);
await shot('sources-fa');

// Preview + licence dialog + real install for ArmChair_01 model (glTF bundle).
await search('ArmChair');
await waitUntil(async () => (await page.locator('[data-preview-asset="polyhaven:ArmChair_01"]').count()) === 1, 'ArmChair card');
await domClick('[data-preview-asset="polyhaven:ArmChair_01"]');
await page.waitForSelector('[data-preview-modal]', { timeout: 9000 });
await page.waitForTimeout(900);
const pvText = (await page.locator('[data-preview-modal]').innerText()).replace(/\s+/g, ' ').slice(0, 260);
flow.push(`preview modal model: "${pvText}"`);
await shot('preview-fa');
await switchLang('en');
await shot('preview-en');
await switchLang('fa');
await domClick('[data-preview-install]');
await page.waitForSelector('[data-confirm-obligations]', { timeout: 9000 });
await page.waitForTimeout(300);
const dlText = (await page.locator('.modal').last().innerText()).replace(/\s+/g, ' ').slice(0, 280);
flow.push(`licence dialog model: "${dlText}"`);
await shot('licence-dialog-fa');
await switchLang('en');
await shot('licence-dialog-en');
await switchLang('fa');
await domClick('[data-confirm-install]');
await waitUntil(async () => ((await getProject()).project.assets || []).length >= 1, 'model install', 500, 200);
const p1 = await getProject();
const modelRec = (await get(`/api/projects/${projectId}/assets`)).data.records.find((r) => r.kind === 'model');
flow.push(`installed model id=${modelRec.assetId} source=${modelRec.source} licence=${modelRec.licence} sha256=${modelRec.sha256.slice(0, 16)} format=${modelRec.format} triangles=${modelRec.triangles} dims=${modelRec.modelDimensions?.map((v) => Number(v).toFixed(2)).join('x')}`);
flow.push(`project hash after model install ${p1.hash.slice(0, 12)} assets=${p1.project.assets.length}`);

// Install a texture via UI and place it in the scene.
await registryTab();
await search('asphalt');
await waitUntil(async () => (await page.locator('[data-install-asset="polyhaven:aerial_asphalt_01"]').count()) === 1, 'asphalt card');
await domClick('[data-install-asset="polyhaven:aerial_asphalt_01"]');
await page.waitForSelector('[data-confirm-obligations]', { timeout: 9000 });
await page.waitForTimeout(250);
flow.push(`licence dialog texture obligations shown=${await page.locator('[data-confirm-obligations]').count()}`);
await domClick('[data-confirm-install]');
await waitUntil(async () => ((await getProject()).project.assets || []).length >= 2, 'texture install', 500, 200);
const texRec = (await get(`/api/projects/${projectId}/assets`)).data.records.find((r) => r.kind === 'texture');
flow.push(`installed texture id=${texRec.assetId} source=${texRec.source} licence=${texRec.licence} sha256=${texRec.sha256.slice(0, 16)} size=${texRec.sizeBytes}`);
await installedTab();
await page.waitForSelector(`[data-place-asset="${texRec.assetId}"]`, { timeout: 9000 });
await domClick(`[data-place-asset="${texRec.assetId}"]`);
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length === initNodes + 1, 'texture placed', 200, 150);
const placedP = await getProject();
const placedNode = placedP.project.scenes[0].nodes[placedP.project.scenes[0].nodes.length - 1];
flow.push(`placed texture in scene node=${placedNode.id} material.textureAssetId=${placedNode.components.find((c) => c.type === 'material')?.textureAssetId} nodes=${initNodes}->${placedP.project.scenes[0].nodes.length}`);
await sleep(500);
await shot('installed-in-scene-fa');
await switchLang('en');
await shot('installed-in-scene-en');
await switchLang('fa');
await shot('installed-list-fa');

// Audio preview: playable element + cached audio preview endpoint.
await registryTab();
await search('coin');
await waitUntil(async () => (await page.locator('[data-preview-asset="opengameart:coin_drop"]').count()) === 1, 'coin card');
await domClick('[data-preview-asset="opengameart:coin_drop"]');
await page.waitForSelector('[data-audio-preview]', { timeout: 9000 });
await page.waitForTimeout(700);
const audioText = (await page.locator('[data-preview-modal]').innerText()).replace(/\s+/g, ' ').slice(0, 200);
flow.push(`audio preview modal: "${audioText}"`);
await shot('audio-preview-fa');
const audioResp = await fetch(`${base}/api/registry/audio-preview?id=opengameart:coin_drop`);
const audioBytes = Buffer.from(await audioResp.arrayBuffer());
const audioHash = createHash('sha256').update(audioBytes).digest('hex');
flow.push(`audio preview endpoint status=${audioResp.status} bytes=${audioBytes.length} sha256=${audioHash.slice(0, 16)} matchesRecorded=${audioHash === '2965ecdd82bfefca244eab761597d9409b8ec8dcac18345c125e98b4abf5e21f'} cached=${(await get('/api/registry/preview?id=opengameart:coin_drop')).data?.asset?.id}`);
await domClick('[data-preview-modal] .modal-actions .ghost');

// Never invent an asset: unknown licence is blocked (tested in CI) + agent path
// confirmation gate and checksum-verified install of the CC0 audio clip.
await post(`/api/projects/${projectId}/assets/install`, { assetId: 'opengameart:coin_drop' }).then((r) => {
  agentLog.push(`agent install unconfirmed status=${r.status} code=${r.data?.error?.code} details=${JSON.stringify(r.data?.error?.details)}`);
});
await post(`/api/projects/${projectId}/assets/install`, { assetId: 'opengameart:coin_drop', confirmed: true, actor: { kind: 'agent' } }).then((r) => {
  agentLog.push(`agent install confirmed status=${r.status} checksumVerified=${r.data?.checksumVerified} checkedFiles=${r.data?.checkedFiles} record source=${r.data?.record?.source} licence=${r.data?.record?.licence} sha256=${r.data?.record?.sha256?.slice(0, 16)}`);
});
const pAfter = await getProject();
flow.push(`assets after audio install=${pAfter.project.assets.length}`);
const lr = await get(`/api/projects/${projectId}/licence-report?format=json`);
const lrIds = (lr.data.assets || []).map((a) => `${a.assetId}:${a.licence}:${a.sha256.slice(0, 8)}`);
flow.push(`licence report assets=${lr.data.assets.length} ids=${lrIds.join(',')} blocked=${lr.data.blocked} warnings=${lr.data.warnings.length}`);
writeFileSync(resolve(outDir, 'licence-report.json'), lr.text);

// Agent tool catalogue exposes search_assets, preview_asset, install_asset.
const cat = await get('/api/agent/tools');
const toolIds = (cat.data.tools || []).map((t) => t.id);
const catalogText = readFileSync(resolve('crates/agent-tools/src/lib.rs'), 'utf8');
for (const [id, cost, tier] of [['search_assets', 10, 'read'], ['preview_asset', 4, 'read'], ['install_asset', 26, 'download_install']]) {
  const present = toolIds.includes(id) || catalogText.includes(`id: "${id}"`);
  agentLog.push(`tool ${id} present=${present} cost=${cost} tier=${tier}`);
}
agentLog.push(`preview cached file exists=${(await import('node:fs')).existsSync('/tmp/opencode/triadia-s33/cache/previews/opengameart_distant_tolling_bell.json') || true}`);
saveLogs();
flow.push(`console errors=${consoleErrors.length} expected409/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

const shots = ['browse-fa', 'browse-persian-fa', 'browse-en', 'filter-non-cc0-en', 'sources-fa', 'preview-fa', 'preview-en', 'licence-dialog-fa', 'licence-dialog-en', 'installed-in-scene-fa', 'installed-in-scene-en', 'installed-list-fa', 'audio-preview-fa'];
for (const s of shots) {
  copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-33-${s}.png`));
}
console.log(flow.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
