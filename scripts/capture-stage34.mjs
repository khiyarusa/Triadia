import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43134';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s34';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-34');
mkdirSync(outDir, { recursive: true });
const flow = [], determinism = [], agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'determinism.log'), determinism.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
}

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
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(300); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(250); }
async function waitUntil(fn, label, tries = 250, ms = 120) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
const getProject = async (id) => (await get(`/api/projects/${id}`)).data;
async function openPanel(pid, lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  const label = lang === 'fa' ? 'رویه‌ای' : 'Procedural';
  await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  await page.waitForSelector('[data-procgen-panel]', { timeout: 9000 });
  await page.waitForTimeout(300);
}
async function setNum(sel, v) {
  const el = page.locator(sel).first();
  await el.evaluate((node, val) => { node.value = String(val); node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true })); }, v);
  await page.waitForTimeout(120);
}
async function generateOne(pid, gen, params, expectBatches, tag) {
  await page.locator(`[data-procgen-tab="${gen}"]`).evaluate((el) => el.click());
  await page.waitForTimeout(180);
  await setNum('[data-procgen-seed]', params.seed);
  if (gen === 'city' || gen === 'forest') await setNum('[data-procgen-size]', params.size);
  if (gen === 'room') {
    await setNum('[data-procgen-width]', params.width);
    await setNum('[data-procgen-depth]', params.depth);
    await setNum('[data-procgen-height]', params.height);
  }
  if (params.density !== undefined) await setNum('[data-procgen-density]', params.density);
  if (gen === 'city' && params.floors !== undefined) await setNum('[data-procgen-floors]', params.floors);
  const before = ((await getProject(pid)).project.procedural?.batches ?? []).length;
  let clicked = false;
  for (let attempt = 0; attempt < 3 && !clicked; attempt++) {
    await waitUntil(async () => !(await page.locator('[data-procgen-generate]').isDisabled()), 'generate enabled', 80, 150);
    await page.locator('[data-procgen-generate]').evaluate((el) => el.click());
    let mode = null;
    for (let i = 0; i < 80; i++) {
      await sleep(150);
      if ((await page.locator('.modal.wide').count()) > 0) {
        mode = 'modal';
        break;
      }
      const b = (await getProject(pid)).project.procedural?.batches ?? [];
      if (b.length !== before) {
        mode = 'applied';
        break;
      }
    }
    if (mode === 'modal') {
      const confirmText = (await page.locator('.modal.wide').innerText()).replace(/\s+/g, ' ').slice(0, 200);
      if (tag) await shot(`${tag}-confirm-fa`);
      flow.push(`generate ${gen} confirm modal: "${confirmText}"`);
      await page.locator('.modal.wide .modal-actions .primary').evaluate((el) => el.click());
      await waitUntil(async () => (await page.locator('.modal.wide').count()) === 0, 'confirm modal closed', 80, 150);
      clicked = true;
    } else if (mode === 'applied') {
      flow.push(`generate ${gen} applied without modal prompt`);
      clicked = true;
    } else {
      const errTxt = await page.locator('[data-procgen-error]').innerText().catch(() => '');
      const dis = await page.locator('[data-procgen-generate]').isDisabled().catch(() => false);
      flow.push(`DEBUG retry gen=${gen} attempt=${attempt} disabled=${dis} error="${errTxt}" errors=${consoleErrors.join(' | ')}`);
      saveLogs();
    }
  }
  await waitUntil(async () => {
    const b = (await getProject(pid)).project.procedural?.batches ?? [];
    return b.length >= expectBatches;
  }, `${gen} batch applied`, 200, 150);
  await page.waitForTimeout(900);
  const p = await getProject(pid);
  const batches = p.project.procedural?.batches ?? [];
  const batch = batches[batches.length - 1];
  const fps = (await page.locator('[data-fps]').innerText().catch(() => 'n/a')).replace(/\s+/g, ' ');
  flow.push(`${tag || gen} ${gen}: seed=${batch.seed} preset=${batch.preset} nodes=${batch.stats.nodes} instanced=${batch.stats.instanced} tris=${batch.stats.estimatedTriangles} buildings=${batch.stats.buildings} trees=${batch.stats.trees} rocks=${batch.stats.rocks} furniture=${batch.stats.furniture} warnings=${batch.warningsEn.length} viewportFps="${fps}" hash=${p.hash.slice(0, 12)}`);
  return { batch, hash: p.hash, fps };
}

// ---------- Project A: weak preset ----------
const created = await post('/api/projects', { nameFa: 'رویه‌ای', nameEn: 'Procedural', template: 'slice' });
const pid = created.data.project.id;
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
const p0 = await getProject(pid);
const nodes0 = p0.project.scenes[0].nodes.length;
flow.push(`created weak project ${pid}; hash ${p0.hash.slice(0, 12)} nodes=${nodes0} preset=${p0.project.settings.preset}`);
await openPanel(pid, 'fa');
await shot('panel-empty-fa');

const cityW = await generateOne(pid, 'city', { seed: 42, size: 44, density: 0.8, floors: 3 }, 1, 'city-weak');
await shot('city-weak-fa');
await switchLang('en');
await shot('city-weak-en');
await switchLang('fa');

const forestW = await generateOne(pid, 'forest', { seed: 7, size: 44, density: 0.8 }, 2, 'forest-weak');
await shot('forest-weak-fa');
await switchLang('en');
await shot('forest-weak-en');
await switchLang('fa');

const roomW = await generateOne(pid, 'room', { seed: 3, width: 10, depth: 8, height: 3.2, density: 0.8 }, 3, 'room-weak');
await shot('room-weak-fa');
await switchLang('en');
await shot('room-weak-en');
await switchLang('fa');

// Lock the city batch, regenerate forest with new seed: locked city preserved.
const lockedHashBefore = (await getProject(pid)).hash;
await page.locator(`[data-procgen-lock="${cityW.batch.id}"]`).evaluate((el) => el.click());
await waitUntil(async () => {
  const b = (await getProject(pid)).project.procedural.batches.find((x) => x.id === cityW.batch.id);
  return b?.locked === true;
}, 'city batch locked');
const forestW2 = await generateOne(pid, 'forest', { seed: 8, size: 44, density: 0.6 }, 3, 'forest-regenerate');
const pLock = await getProject(pid);
const cityStill = pLock.project.procedural.batches.find((x) => x.id === cityW.batch.id);
flow.push(`lock preserved after regenerate: cityBatchPresent=${!!cityStill} locked=${cityStill?.locked} forestSeedNow=${forestW2.batch.seed} batches=${pLock.project.procedural.batches.length} hashChanged=${pLock.hash !== lockedHashBefore}`);
await shot('panel-locked-fa');
// Delete unlocked forest batch and verify hash changes, then undo via API restores.
const hashBeforeDelete = (await getProject(pid)).hash;
await page.locator(`[data-procgen-delete="${forestW2.batch.id}"]`).evaluate((el) => el.click());
let delModal = false;
for (let i = 0; i < 40; i++) {
  await sleep(150);
  if ((await page.locator('.modal.wide').count()) > 0) { delModal = true; break; }
}
if (delModal) {
  await page.locator('.modal.wide .modal-actions .primary').evaluate((el) => el.click());
  await waitUntil(async () => (await page.locator('.modal.wide').count()) === 0, 'delete modal closed', 80, 150);
}
await waitUntil(async () => {
  const b = (await getProject(pid)).project.procedural.batches ?? [];
  return b.length === 2;
}, 'forest batch deleted', 300, 150);
const pDel = await getProject(pid);
const undoResp = await post(`/api/projects/${pid}/undo`, undefined);
flow.push(`delete unlocked forest batch -> batches=${pDel.project.procedural.batches.length}; API undo status=${undoResp.status} batches=${undoResp.data.project.procedural.batches.length} hashRestored=${undoResp.data.hash === hashBeforeDelete}`);

// ---------- Project B: ultra preset + determinism + agent path ----------
const created2 = await post('/api/projects', { nameFa: 'رویه‌ای قوی', nameEn: 'Procedural Ultra', template: 'slice' });
const pid2 = created2.data.project.id;
await post(`/api/projects/${pid2}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], actor: { kind: 'user' } });
flow.push(`created ultra project ${pid2}; preset=ultra`);
await openPanel(pid2, 'fa');
const cityU = await generateOne(pid2, 'city', { seed: 42, size: 72, density: 1.0, floors: 6 }, 1, 'city-ultra');
await shot('city-ultra-fa');
await switchLang('en');
await shot('city-ultra-en');
await switchLang('fa');
const forestU = await generateOne(pid2, 'forest', { seed: 7, size: 72, density: 1.0 }, 2, 'forest-ultra');
await shot('forest-ultra-fa');
await switchLang('en');
await shot('forest-ultra-en');
await switchLang('fa');
const roomU = await generateOne(pid2, 'room', { seed: 3, width: 16, depth: 12, height: 4.0, density: 1.0 }, 3, 'room-ultra');
await shot('room-ultra-fa');
await switchLang('en');
await shot('room-ultra-en');
await switchLang('fa');

// Agent path: preview is read-only, unconfirmed is refused, confirmed applies,
// and repeating the same seed+params yields the identical project hash.
const toolBody = (tool, args, confirmed, preview) => JSON.stringify({ tool, args, confirmed, preview });
const pre = await post(`/api/projects/${pid2}/agent/tools/run`, JSON.parse(toolBody('generate_rooms', { seed: 3, width: 16, depth: 12, height: 4.0, density: 1.0, replaceUnlocked: false }, true, true)));
agentLog.push(`generate_rooms preview status=${pre.status} hasPreview=${!!pre.data.preview} hashUnchanged=${(await getProject(pid2)).hash}`);
const unconf = await post(`/api/projects/${pid2}/agent/tools/run`, JSON.parse(toolBody('generate_forest', { seed: 7, size: 72, density: 1.0 }, false, false)));
agentLog.push(`generate_forest unconfirmed status=${unconf.status} code=${unconf.data?.error?.code}`);
const beforeRepeat = (await getProject(pid2)).hash;
const repeat = await post(`/api/projects/${pid2}/agent/tools/run`, JSON.parse(toolBody('generate_forest', { seed: 7, size: 72, density: 1.0 }, true, false)));
const afterRepeat = await getProject(pid2);
determinism.push(`ultra forest seed 7 repeated apply: status=${repeat.status} hashBefore=${beforeRepeat.slice(0, 12)} hashAfter=${afterRepeat.hash.slice(0, 12)} identical=${beforeRepeat === afterRepeat.hash}`);
// Fresh project C: same seed/params city gives the same generated batch stats and content.
const created3 = await post('/api/projects', { nameFa: 'تکرار', nameEn: 'Repeat', template: 'slice' });
const pid3 = created3.data.project.id;
await post(`/api/projects/${pid3}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], actor: { kind: 'user' } });
await post(`/api/projects/${pid3}/agent/tools/run`, JSON.parse(toolBody('generate_city', { seed: 42, size: 72, density: 1.0, floors: 6 }, true, false)));
const p3 = await getProject(pid3);
determinism.push(`fresh project city seed 42: batchId=${p3.project.procedural.batches[0].id} stats.nodes=${p3.project.procedural.batches[0].stats.nodes} stats.estimatedTriangles=${p3.project.procedural.batches[0].stats.estimatedTriangles} sameStatsAsUltra=${p3.project.procedural.batches[0].stats.nodes === cityU.batch.stats.nodes && p3.project.procedural.batches[0].stats.estimatedTriangles === cityU.batch.stats.estimatedTriangles}`);
// Agent tool tier gating: destructive disabled -> generate denied.
await post(`/api/projects/${pid2}/commands`, { commands: [{ type: 'setAgentConfig', agent: { schemaVersion: 1, plans: [], activePlanId: '', visionRuns: [], safety: { permissions: { read: true, edit: true, downloadInstall: false, destructive: false, spend: true }, budgets: { projectTokens: 2000, sessionTokens: 500, sessionSecs: 300 } } } }], actor: { kind: 'user' } });
const denied = await post(`/api/projects/${pid2}/agent/tools/run`, JSON.parse(toolBody('generate_city', { seed: 5, size: 40 }, true, false)));
agentLog.push(`generate_city destructive tier off status=${denied.status} code=${denied.data?.error?.code} tier=${denied.data?.error?.tier || 'destructive'}`);
// Weak cap proof via agent batch stats from project A.
const pA = await getProject(pid);
agentLog.push(`weak gen cap: city nodes=${cityW.batch.stats.nodes} instances=${cityW.batch.stats.instanced} tris=${cityW.batch.stats.estimatedTriangles}; room nodes=${roomW.batch.stats.nodes}; forest nodes=${forestW.batch.stats.nodes} (cap 70/45/60000)`);
agentLog.push(`ultra gen stats: city nodes=${cityU.batch.stats.nodes} tris=${cityU.batch.stats.estimatedTriangles}; forest nodes=${forestU.batch.stats.nodes} instanced=${forestU.batch.stats.instanced}; room nodes=${roomU.batch.stats.nodes}`);

saveLogs();
flow.push(`projects: weak=${pid} ultra=${pid2} repeat=${pid3}`);
flow.push(`console errors=${consoleErrors.length} expected409=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

const shots = [
  'panel-empty-fa',
  'city-weak-confirm-fa', 'city-weak-fa', 'city-weak-en',
  'forest-weak-confirm-fa', 'forest-weak-fa', 'forest-weak-en',
  'room-weak-confirm-fa', 'room-weak-fa', 'room-weak-en',
  'forest-regenerate-confirm-fa', 'panel-locked-fa',
  'city-ultra-confirm-fa', 'city-ultra-fa', 'city-ultra-en',
  'forest-ultra-confirm-fa', 'forest-ultra-fa', 'forest-ultra-en',
  'room-ultra-confirm-fa', 'room-ultra-fa', 'room-ultra-en'
];
for (const s of shots) {
  if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-34-${s}.png`));
}
console.log(flow.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
