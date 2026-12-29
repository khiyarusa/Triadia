import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, rmSync, readdirSync, statSync } from 'node:fs';
import { resolve, basename } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43139';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s39';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-39');
mkdirSync(outDir, { recursive: true });
const flow = [], artLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'artifact-list.log'), artLog.join('\n') + '\n'); }

const created = await post('/api/projects', { nameFa: 'رایانه', nameEn: 'PC Demo', template: 'slice' });
const pid = created.data.project.id;
const proj = (await get(`/api/projects/${pid}`)).data.project;
const exp = JSON.parse(JSON.stringify(proj.settings.export));
exp.windows.name = 'pc-demo';
exp.windows.version = '1.2.3';
exp.windows.embedPck = true;
exp.android.name = 'pc-demo';
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setExportSettings', export: exp }], actor: { kind: 'user' } });
flow.push(`created project ${pid}; PC identity pc-demo v1.2.3`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(90000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(320); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(260); }
async function waitUntil(fn, label, tries = 800, ms = 250) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
async function openExport(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-export-linux]').count()) === 0) {
    const label = lang === 'fa' ? 'خروجی' : 'Export';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-export-linux]', { timeout: 9000 });
  await page.waitForTimeout(350);
}
async function exportTarget(target) {
  const beforeId = (await get(`/api/projects/${pid}/export/status`)).data.job?.jobId ?? '';
  await page.locator(`[data-export-${target}]`).evaluate((el) => el.click());
  await waitUntil(async () => {
    const st = (await get(`/api/projects/${pid}/export/status`)).data;
    return st.job && st.job.jobId !== beforeId && st.job.status !== 'running';
  }, `${target} export finished`, 800, 250);
  const st = (await get(`/api/projects/${pid}/export/status`)).data;
  flow.push(`${target} export status=${st.job?.status} error=${JSON.stringify(st.job?.error)}`);
  return st.job;
}

await openExport('fa');
await page.locator('[data-export-package-format]').selectOption('zip');
flow.push(`PC package select=${await page.locator('[data-export-package-format]').inputValue()}`);
await page.locator('[data-export-linux]').scrollIntoViewIfNeeded();
await page.waitForTimeout(300);
await shot('export-dialog-fa');
await switchLang('en');
await shot('export-dialog-en');
await switchLang('fa');
const linuxJob = await exportTarget('linux');
if (linuxJob.status !== 'done') throw new Error(`linux export failed: ${JSON.stringify(linuxJob.error)}`);
const lr = linuxJob.result;
flow.push(`Linux artifact=${lr.artifactPath} sha256=${lr.artifactSha256} package=${lr.packageFormat} files=${lr.files.length}`);
flow.push(`Linux verification: ${lr.verificationEn}`);
const outLinux = lr.outputDir;
for (const name of ['SHARE-en.txt', 'SHARE-fa.txt', 'build-info.json', 'SHA256SUMS.txt', 'README-en.txt', 'UNSIGNED.txt']) {
  if (existsSync(resolve(outLinux, name))) copyFileSync(resolve(outLinux, name), resolve(outDir, `linux-${name}`));
}
const elfHead = readFileSync(lr.artifactPath).subarray(0, 4);
artLog.push(`linux artifact=${lr.artifactPath}`);
artLog.push(`linux sha256=${lr.artifactSha256} bytes=${statSync(lr.artifactPath).size} elfMagic=${elfHead.toString('hex')}`);
for (const f of lr.files) artLog.push(`linux file=${f.name} bytes=${f.bytes} sha256=${f.sha256}`);
const zipFile = lr.files.find((f) => f.name.endsWith('.zip'));
if (zipFile) {
  const zr = spawnSync('unzip', ['-l', zipFile.path], { encoding: 'utf8' });
  artLog.push(`linux zip listing:\n${(zr.stdout || zr.stderr || '').split('\n').slice(0, 25).join('\n')}`);
  const outZip = resolve(dataDir, 'unzip-check');
  rmSync(outZip, { recursive: true, force: true });
  const zu = spawnSync('unzip', ['-q', zipFile.path, '-d', outZip], { encoding: 'utf8' });
  artLog.push(`zip extract exit=${zu.status} files=${existsSync(outZip) ? readdirSync(outZip).length : 0}`);
}
// Launch the exported Linux binary under Xvfb and capture real frames fa/en.
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `linux-frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdg = resolve(dataDir, `xdg-linux-${lang}`);
  rmSync(xdg, { recursive: true, force: true });
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', lr.artifactPath, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '4', '--'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  if (frames[Math.min(2, frames.length - 1)]) copyFileSync(resolve(framesDir, frames[Math.min(2, frames.length - 1)]), resolve(outDir, `launch-linux-${lang}.png`));
  artLog.push(`linux launch ${lang}: frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|Parse Error|ERROR:/.test((mv.stderr || ''))}`);
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
}
await page.locator('[data-export-result]').scrollIntoViewIfNeeded();
await page.waitForTimeout(400);
await shot('linux-done-fa');
await switchLang('en');
await shot('linux-done-en');
await switchLang('fa');
// Windows export with folder package (or zip) from UI.
await page.locator('[data-export-package-format]').selectOption('folder');
await page.waitForTimeout(200);
const winJob = await exportTarget('windows');
if (winJob.status === 'done') {
  const wr = winJob.result;
  flow.push(`Windows artifact=${wr.artifactPath} sha256=${wr.artifactSha256} package=${wr.packageFormat} files=${wr.files.length}`);
  flow.push(`Windows verification: ${wr.verificationEn}`);
  const head = readFileSync(wr.artifactPath).subarray(0, 2).toString('latin1');
  artLog.push(`windows artifact=${wr.artifactPath}`);
  artLog.push(`windows sha256=${wr.artifactSha256} bytes=${statSync(wr.artifactPath).size} peMagic=${head}`);
  for (const f of wr.files) artLog.push(`windows file=${f.name} bytes=${f.bytes} sha256=${f.sha256}`);
  for (const name of ['SHARE-en.txt', 'SHARE-fa.txt', 'build-info.json']) {
    if (existsSync(resolve(wr.outputDir, name))) copyFileSync(resolve(wr.outputDir, name), resolve(outDir, `windows-${name}`));
  }
  await shot('windows-done-fa');
} else {
  flow.push(`Windows export error=${JSON.stringify(winJob.error)}`);
}
flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();
const shots = ['export-dialog-fa', 'export-dialog-en', 'linux-done-fa', 'linux-done-en', 'windows-done-fa', 'launch-linux-fa', 'launch-linux-en'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-39-${s}.png`));
console.log(flow.join('\n'));
console.log(artLog.slice(0, 20).join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
