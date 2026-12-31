import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43155';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-54');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (p, b) => api(p, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) });
const save = () => { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'update-api.log'), apiLog.join('\n') + '\n'); };
const rep0 = await api('/api/updater');
apiLog.push(`GET updater status=${rep0.status} version=${rep0.data?.currentVersion} channel=${rep0.data?.channel} autoCheck=${rep0.data?.settings?.autoCheck} crashOptIn=${rep0.data?.settings?.crashReportsOptIn} offlineUsable=${rep0.data?.privacy?.offlineUsable} feedbackConfigured=${rep0.data?.feedback?.configured} failureCodes=${rep0.data?.failureCatalogue?.length} changelogFa=${rep0.data?.changelogSampleFa?.length} changelogEn=${rep0.data?.changelogSampleEn?.length}`);
const optOut = await post('/api/updater/install', { package: (await api('/api/updater/demo-package')).data.package, artifactBase64: (await api('/api/updater/demo-package')).data.artifactBase64, manualConfirmed: true, clientId: 'device-a' });
apiLog.push(`manual unsigned install while autoCheck off (offline optional): status=${optOut.status} installed=${optOut.data?.state?.installedVersion} signed=${optOut.data?.state?.signed}`);
await post('/api/updater/rollback', {});
await post('/api/updater/settings', { settings: { channel: 'stable', autoCheck: true, allowBeta: false, crashReportsOptIn: true, offlineUsable: true, keepProjectWorking: true } });
const demo = await api('/api/updater/demo-package');
const badPkg = { ...demo.data.package, sha256: '0'.repeat(64) };
const corrupt = await post('/api/updater/install', { package: badPkg, artifactBase64: demo.data.artifactBase64, manualConfirmed: true, clientId: 'device-a' });
apiLog.push(`corrupt package rejected: status=${corrupt.status} code=${corrupt.data?.error?.code} messageEn="${corrupt.data?.error?.messageEn?.slice(0, 90)}"`);
const installed = await post('/api/updater/install', { package: demo.data.package, artifactBase64: demo.data.artifactBase64, manualConfirmed: true, clientId: 'device-a' });
apiLog.push(`install demo signed:false: status=${installed.status} installed=${installed.data?.state?.installedVersion} signed=${installed.data?.state?.signed} previous=${installed.data?.state?.previous?.version} backup=${installed.data?.state?.projectBackupBeforeUpdate} hash=${installed.data?.state?.stateHash?.slice(0, 12)}`);
const rollback = await post('/api/updater/rollback', {});
apiLog.push(`rollback: status=${rollback.status} restored=${rollback.data?.state?.installedVersion} restoredArtifactHash=${rollback.data?.state?.artifactSha256?.slice(0, 12)} stateHash=${rollback.data?.state?.stateHash?.slice(0, 12)} exactRestore=${rollback.data?.state?.installedVersion === rep0.data?.state?.installedVersion && rollback.data?.state?.stateHash === rep0.data?.state?.stateHash}`);
const crash = await post('/api/updater/crash-preview', { errorText: 'boom key sk-secret123456789 at /home/amin/secret-project', actions: ['open /home/amin/secret-project'], projectPaths: ['/home/amin/secret-project'] });
const ctext = JSON.stringify(crash.data?.report ?? {});
apiLog.push(`crash preview opt-in: status=${crash.status} enabled=${crash.data?.report?.enabled} uploaded=${crash.data?.report?.uploaded} preview=${crash.data?.report?.preview} leaksSecret=${ctext.includes('sk-secret123456789')} leaksPath=${ctext.includes('/home/amin/secret-project')} redacted=${ctext.includes('[redacted]')}`);
save();
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const errors = [];
page.on('pageerror', (e) => errors.push(String(e.message)));
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
const c = await post('/api/projects', { nameFa: 'به‌روزرسانی', nameEn: 'Updates', template: 'slice' });
const pid = c.data.project.id;
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(400); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); save(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(250); }
async function openUpdate(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-update-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'به‌روزرسانی‌ها' : 'Updates';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-update-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'به‌روزرسانی‌ها' : 'Updates';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-update-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
await openUpdate('fa', true);
flow.push(`UI update panel fa: version=${await page.locator('[data-update-state]').getAttribute('data-update-version')} failures=${await page.locator('[data-update-failure]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await page.locator('[data-update-install]').evaluate((el) => el.click());
await page.waitForSelector('[data-update-message]', { timeout: 10000 });
flow.push(`UI install demo message="${(await page.locator('[data-update-message]').innerText()).replace(/\s+/g, ' ').slice(0, 100)}" state="${(await page.locator('[data-update-state]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await shot('update-installed-weak-fa');
await switchLang('en');
await shot('update-installed-weak-en');
await switchLang('fa');
await page.locator('[data-update-rollback]').evaluate((el) => el.click());
await page.waitForTimeout(600);
flow.push(`UI rollback message="${(await page.locator('[data-update-message]').innerText()).replace(/\s+/g, ' ').slice(0, 100)}"`);
await page.locator('[data-update-crash-preview]').evaluate((el) => el.click());
await page.waitForSelector('[data-update-crash-json]', { timeout: 10000 });
const crashUi = await page.locator('[data-update-crash-json]').innerText();
flow.push(`UI crash preview: leaksSecret=${crashUi.includes('sk-demo123456789')} redacted=${crashUi.includes('[redacted]')}`);
await shot('update-panel-weak-fa');
await switchLang('en');
await shot('update-panel-weak-en');
await switchLang('fa');
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openUpdate('fa', false);
await shot('update-panel-ultra-fa');
await switchLang('en');
await shot('update-panel-ultra-en');
flow.push(`console errors=${errors.length}`);
writeFileSync(resolve(outDir, 'console.log'), errors.length ? errors.join('\n') + '\n' : 'console errors: 0\n');
save();
await browser.close();
for (const s of ['update-installed-weak-fa','update-installed-weak-en','update-panel-weak-fa','update-panel-weak-en','update-panel-ultra-fa','update-panel-ultra-en']) {
  if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-54-${s}.png`));
}
console.log(flow.join('\n')); console.log(apiLog.join('\n'));
process.exit(errors.length ? 1 : 0);
