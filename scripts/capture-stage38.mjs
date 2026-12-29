import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43138';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s38';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-38');
mkdirSync(outDir, { recursive: true });
const flow = [], apkLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'apk-verify.log'), apkLog.join('\n') + '\n'); }

const created = await post('/api/projects', { nameFa: 'اندروید', nameEn: 'Android Game', template: 'slice' });
const pid = created.data.project.id;
// Enable touch haptics so the permission minimisation shows VIBRATE only.
const haptics = await post(`/api/projects/${pid}/touch/preview`, { preset: 'joystick_buttons', orientation: 'auto', leftHanded: false, resetLayout: true, haptics: true, safeMarginPx: 12, controlScale: 1.0, opacity: 0.72 });
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setTouchConfig', touch: haptics.data.config }], actor: { kind: 'user' } });
const p0 = (await get(`/api/projects/${pid}`)).data;
flow.push(`created project ${pid}; touch haptics=true; hash=${p0.hash.slice(0, 12)}`);
const wiz0 = (await get(`/api/projects/${pid}/android/wizard`)).data.wizard;
flow.push(`API wizard: readyForApk=${wiz0.readyForApk} aabAvailable=${wiz0.aabAvailable} jdk=${wiz0.jdk.ok} (${wiz0.jdk.detected}) sdk=${wiz0.sdk.ok} (platform36=${wiz0.sdk.platform36},bt=${wiz0.sdk.buildTools3610},apksigner=${wiz0.sdk.apksigner}) templates=${wiz0.templates.ok} freeGB=${((wiz0.templates.freeBytes ?? 0) / 1073741824).toFixed(2)} permissions=${wiz0.permissions.map((p) => p.id).join(',')} keystore=${wiz0.keystore.mode} budget=${wiz0.budget?.overall}`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(90000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(320); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(260); }
async function waitUntil(fn, label, tries = 400, ms = 150) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
async function openExport(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-android-wizard]').count()) === 0) {
    const label = lang === 'fa' ? 'خروجی' : 'Export';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-android-wizard]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-wizard-ready]').count()) > 0, 'wizard report loaded', 150, 150);
  await page.waitForTimeout(400);
}
await openExport('fa');
flow.push(`UI wizard ready=${await page.locator('[data-wizard-ready]').getAttribute('data-wizard-ready')} checks=${await page.locator('[data-wizard-check-item]').count()} perms=${(await page.locator('[data-android-wizard] .pill').allInnerTexts()).filter((x) => x.includes('permission')).join(',')}`);
await shot('wizard-ready-fa');
await switchLang('en');
await shot('wizard-ready-en');
await switchLang('fa');
// Invalid package id -> wizard error state.
const proj = (await get(`/api/projects/${pid}`)).data.project;
const badExport = JSON.parse(JSON.stringify(proj.settings.export));
badExport.android.packageId = 'Bad..Package';
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setExportSettings', export: badExport }], actor: { kind: 'user' } });
await openExport('fa');
const wizText = (await page.locator('[data-android-wizard]').innerText()).replace(/\s+/g, ' ').slice(0, 300);
flow.push(`UI wizard invalid package: ready=${await page.locator('[data-wizard-ready]').getAttribute('data-wizard-ready')} text="${wizText}"`);
await shot('wizard-error-fa');
await switchLang('en');
await shot('wizard-error-en');
await switchLang('fa');
// Fix package id and run the real APK export through the UI button.
const goodExport = JSON.parse(JSON.stringify(proj.settings.export));
goodExport.android.packageId = 'com.triadia.androiddemo';
goodExport.android.name = 'android-demo';
goodExport.android.version = '1.0.0';
goodExport.windows.name = 'android-demo';
goodExport.windows.version = '1.0.0';
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setExportSettings', export: goodExport }], actor: { kind: 'user' } });
await openExport('fa');
await waitUntil(async () => (await page.locator('[data-wizard-ready]').getAttribute('data-wizard-ready')) === 'true', 'wizard ready for apk', 150, 150);
await page.locator('[data-export-android]').evaluate((el) => el.click());
await waitUntil(async () => {
  const st = (await get(`/api/projects/${pid}/export/status`)).data;
  return st.job && st.job.status !== 'running';
}, 'android export finished', 800, 250);
const st = (await get(`/api/projects/${pid}/export/status`)).data;
flow.push(`UI Android export: status=${st.job?.status} error=${JSON.stringify(st.job?.error)}`);
if (st.job?.status === 'done') {
  const r = st.job.result;
  flow.push(`APK artifact=${r.artifactPath} bytes=${r.files?.reduce((a, f) => a + (f.bytes ?? 0), 0) ?? r.sizeReport?.totalBytes} sha256=${r.artifactSha256}`);
  flow.push(`APK verification: ${r.verificationEn}`);
  apkLog.push(`artifactPath=${r.artifactPath}`);
  apkLog.push(`artifactSha256=${r.artifactSha256}`);
  apkLog.push(`version=${r.version} packageId=${r.packageId} target=${r.target}`);
  if (existsSync(r.artifactPath)) {
    const apk = r.artifactPath;
    const sdk = process.env.TRIADIA_ANDROID_SDK || resolve(process.env.HOME, '.cache/triadia/android-toolchain/sdk');
    const bt = resolve(sdk, 'build-tools/36.1.0');
    for (const [label, cmd, args] of [
      ['sha256sum', 'sha256sum', [apk]],
      ['apksigner', resolve(bt, 'apksigner'), ['verify', '--verbose', '--print-certs', apk]],
      ['aapt2', resolve(bt, 'aapt2'), ['dump', 'badging', apk]],
      ['zip', 'unzip', ['-l', apk]]
    ]) {
      const jdk = process.env.TRIADIA_JAVA_HOME || resolve(process.env.HOME, '.cache/triadia/android-toolchain/jdk17');
      const res = spawnSync(cmd, args, { encoding: 'utf8', timeout: 60000, env: { ...process.env, JAVA_HOME: jdk, PATH: resolve(jdk, 'bin') + ':' + (process.env.PATH || '') } });
      let out = `${res.stdout || ''}${res.stderr || ''}`;
      if (label === 'zip') out = out.split('\n').filter((l) => /AndroidManifest\.xml|classes\.dex|lib\/arm64-v8a|META-INF/.test(l)).slice(0, 14).join('\n');
      if (label === 'aapt2') out = out.split('\n').slice(0, 16).join('\n');
      apkLog.push(`--- ${label} exit=${res.status} ---\n${out.trim()}`);
    }
  }
  await page.waitForTimeout(600);
  await shot('export-done-fa');
  await switchLang('en');
  await shot('export-done-en');
  await switchLang('fa');
} else {
  await shot('export-error-fa');
}
flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();
const shots = ['wizard-ready-fa', 'wizard-ready-en', 'wizard-error-fa', 'wizard-error-en', 'export-done-fa', 'export-done-en', 'export-error-fa'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-38-${s}.png`));
console.log(flow.join('\n'));
console.log(apkLog.slice(0, 12).join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
