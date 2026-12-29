import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43140';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s40';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-40');
mkdirSync(outDir, { recursive: true });
const flow = [], migLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'migration-report.log'), migLog.join('\n') + '\n'); }

const created = await post('/api/projects', { nameFa: 'پروژه', nameEn: 'Project Save', template: 'slice' });
const pid = created.data.project.id;
const png = readFileSync(resolve('crates/asset-pipeline/fixtures/material_set/albedo.png'));
const imp = await post(`/api/projects/${pid}/assets/import`, { fileName: 'albedo.png', contentBase64: png.toString('base64'), rightsAcknowledged: true, licence: 'CC0 1.0 Universal', actor: { kind: 'user' } });
const p0 = (await get(`/api/projects/${pid}`)).data;
const hash0 = p0.hash;
flow.push(`created project ${pid}; imported CC0 asset status=${imp.status}; hash=${hash0.slice(0, 12)} assets=${p0.project.assets.length}`);
const mig = (await get('/api/migrations')).data;
migLog.push(`migrations API: supportedIrVersion=${mig.supportedIrVersion} chain=${mig.chain.map((c) => c.from + '->' + c.to).join(',')} downgradeFa="${mig.downgradeMessageFa}" downgradeEn="${mig.downgradeMessageEn}"`);
migLog.push(`backup policy: ${mig.backupPolicyEn}`);
// Create a secret-looking file in project dir; bundle must not include it.
const projectDir = resolve(dataDir, 'projects', `${pid}.triadia`);
writeFileSync(resolve(projectDir, 'private.key'), 'TOPSECRETKEY');

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(320); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(260); }
async function waitUntil(fn, label, tries = 250, ms = 150) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
async function openProject(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-project-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'پروژه' : 'Project';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-project-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-project-integrity-ok]').count()) > 0, 'integrity loaded', 120, 150);
}
await openProject('fa');
flow.push(`UI project panel fa: integrity=${await page.locator('[data-project-integrity-ok]').getAttribute('data-project-integrity-ok')} backups=${await page.locator('[data-project-backup-row]').count()} storageProjects=${await page.locator('[data-storage-projects]').innerText()} cleanable=${await page.locator('[data-storage-cleanable]').innerText()}`);
await shot('project-panel-fa');
await switchLang('en');
await shot('project-panel-en');
await switchLang('fa');
// Create backup via UI.
await page.locator('[data-project-backup]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-project-backup-row]').count()) >= 1, 'backup created');
flow.push(`UI backup created: ${await page.locator('[data-project-backup-row]').first().getAttribute('data-project-backup-row')}`);
// Corrupt project file, check integrity detects, repair via UI restores backup.
writeFileSync(resolve(projectDir, 'project.ir.json'), '{broken');
await page.locator('[data-project-check]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-project-integrity-ok]').getAttribute('data-project-integrity-ok')) === 'false', 'integrity detects corruption');
const errText = (await page.locator('[data-project-integrity]').innerText()).replace(/\s+/g, ' ').slice(0, 220);
flow.push(`integrity error state: "${errText}"`);
await shot('integrity-error-fa');
await switchLang('en');
await shot('integrity-error-en');
await switchLang('fa');
await page.locator('[data-project-repair]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-project-repair-result]').count()) > 0, 'repair result');
await waitUntil(async () => (await page.locator('[data-project-integrity-ok]').getAttribute('data-project-integrity-ok')) === 'true', 'integrity ok after repair');
await sleep(400);
flow.push(`repair UI: ${(await page.locator('[data-project-repair-result]').innerText()).replace(/\s+/g, ' ')} integrityNow=${await page.locator('[data-project-integrity-ok]').getAttribute('data-project-integrity-ok').catch(() => '?')}`);
await shot('repaired-fa');
// Bundle download and inspect.
const bundleResp = await fetch(`${base}/api/projects/${pid}/bundle`);
const bundleBytes = Buffer.from(await bundleResp.arrayBuffer());
const bundlePath = resolve(outDir, 'bundle.zip');
writeFileSync(bundlePath, bundleBytes);
const zl = spawnSync('unzip', ['-l', bundlePath], { encoding: 'utf8' });
migLog.push(`bundle export status=${bundleResp.status} bytes=${bundleBytes.length} containsSecretKey=${bundleBytes.includes(Buffer.from('TOPSECRETKEY'))}`);
migLog.push(`bundle zip entries:\n${(zl.stdout || '').split('\n').slice(0, 20).join('\n')}`);
const hBeforeImport = (await get(`/api/projects/${pid}`)).data.hash;
await page.locator('[data-project-bundle-input]').setInputFiles(bundlePath);
await sleep(1400);
const hAfterImport = (await get(`/api/projects/${pid}`)).data.hash;
flow.push(`UI bundle import: hashBefore=${hBeforeImport.slice(0, 12)} hashAfter=${hAfterImport.slice(0, 12)} identical=${hBeforeImport === hAfterImport}`);
await page.locator('[data-project-bundle]').scrollIntoViewIfNeeded();
await sleep(250);
await shot('bundle-imported-fa');
// Storage cleanup: create a cache file then cleanup via UI.
const cacheDir = resolve(dataDir, 'cache', 'registry_thumbs');
mkdirSync(cacheDir, { recursive: true });
writeFileSync(resolve(cacheDir, 'fake.img'), Buffer.alloc(8192, 3));
const cleanableInit = await page.locator('[data-storage-cleanable]').innerText();
await page.locator('[data-storage-refresh]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-storage-cleanable]').innerText()) !== cleanableInit, 'storage refreshed');
const cleanableBefore = await page.locator('[data-storage-cleanable]').innerText();
await page.locator('[data-project-cleanup]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-storage-cleanable]').innerText()) !== cleanableBefore, 'storage cleaned');
await sleep(400);
flow.push(`storage cleanup: cleanableBefore=${cleanableBefore} cleanableAfter=${await page.locator('[data-storage-cleanable]').innerText()} projectFileStillThere=${existsSync(resolve(projectDir, 'project.ir.json'))}`);
await page.locator('[data-project-storage]').scrollIntoViewIfNeeded();
await sleep(250);
await shot('storage-clean-fa');
await switchLang('en');
await shot('storage-clean-en');
// Weak-preset pass for layout/budget sanity.
await page.goto(`${base}/?lang=fa&theme=dark&weak=1&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
if ((await page.locator('[data-project-panel]').count()) === 0) {
  await page.locator(`button.rail-btn[aria-label="پروژه"]`).evaluate((el) => el.click());
}
await page.waitForSelector('[data-project-panel]', { timeout: 9000 });
await waitUntil(async () => (await page.locator('[data-project-integrity-ok]').count()) > 0, 'weak integrity loaded', 120, 150);
await shot('project-panel-weak-fa');
await switchLang('en');
await shot('project-panel-weak-en');
flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();
const shots = ['project-panel-fa', 'project-panel-en', 'integrity-error-fa', 'integrity-error-en', 'repaired-fa', 'bundle-imported-fa', 'storage-clean-fa', 'storage-clean-en', 'project-panel-weak-fa', 'project-panel-weak-en'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-40-${s}.png`));
console.log(flow.join('\n'));
console.log(migLog.slice(0, 8).join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
if (consoleErrors.length) process.exit(1);
