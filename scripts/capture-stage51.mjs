import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43152';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-51');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [];
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {}
  return { status: res.status, data, text };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function save() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'security-api.log'), apiLog.join('\n') + '\n'); }
const c = await post('/api/projects', { nameFa: 'امنیت', nameEn: 'Security', template: 'slice' });
const pid = c.data.project.id;
const sec = await get('/api/security');
apiLog.push(`GET /api/security status=${sec.status} surface=${sec.data?.attackSurface?.length} messages=${sec.data?.messages?.length} corpus=${sec.data?.fuzzCorpus?.length} telemetry=${sec.data?.privacy?.telemetry} accounts=${sec.data?.privacy?.accounts} updateSignedRequired=${sec.data?.updateDesign?.signedRequired} forcedUpdates=${sec.data?.updateDesign?.forcedUpdates} keysInBundles=${sec.data?.secretsAudit?.keysInBundles} crates=${sec.data?.licenseCheck?.crates} npm=${sec.data?.licenseCheck?.npm} pins=${sec.data?.licenseCheck?.pinsVerified}`);
apiLog.push(`secretLeakCheck sk=${sec.text.includes('sk-abc123')} akia=${sec.text.includes('AKIAABCDEFGHIJKLMNOP')} ghp=${sec.text.includes('ghp_1234567890abcdef')} pem=${sec.text.includes('MIIEow')}`);
const bundleRaw = await fetch(`${base}/api/projects/${pid}/bundle`);
const bundleBuf = Buffer.from(await bundleRaw.arrayBuffer());
const bundleRes = { status: bundleRaw.status };
writeFileSync('/tmp/opencode/s51-bundle.zip', bundleBuf);
import('node:child_process').then(() => {});
const { spawnSync } = await import('node:child_process');
const listing = spawnSync('python3', ['-c', "import zipfile;z=zipfile.ZipFile('/tmp/opencode/s51-bundle.zip');print(','.join(z.namelist()));print('bad=' + str(any(n.endswith('.key') or n.endswith('.pem') or n.startswith('config/') or n.startswith('exports/') or '..' in n for n in z.namelist())))"], { encoding: 'utf8' });
const names = (listing.stdout || '').split('\n')[0]; const bad = ((listing.stdout || '').split('\n')[1] || '').replace('bad=', '');
apiLog.push(`GET bundle status=${bundleRes.status} bytes=${bundleBuf.length} entries=${names} forbiddenPath=${bad}`);
const badImport = await post('/api/bundles/import', { dataBase64: Buffer.from('not a zip').toString('base64') });
apiLog.push(`POST bundles/import bad data status=${badImport.status} safeError=${badImport.status >= 400 && badImport.status < 500}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has security_check=${tools.text.includes('security_check')}`);
save();

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const errors = [];
page.on('pageerror', (e) => errors.push(String(e.message)));
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(400); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); save(); }
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(250);
}
async function openSecurity(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-security-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'امنیت' : 'Security';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-security-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'امنیت' : 'Security';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-security-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
await openSecurity('fa', true);
flow.push(`UI security panel fa: rows=${await page.locator('[data-security-row]').count()} messages=${await page.locator('[data-security-msg]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('security-panel-weak-fa');
await switchLang('en');
await shot('security-panel-weak-en');
await switchLang('fa');
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openSecurity('fa', false);
flow.push(`UI security panel ultra fa: rows=${await page.locator('[data-security-row]').count()} messages=${await page.locator('[data-security-msg]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('security-panel-ultra-fa');
await switchLang('en');
await shot('security-panel-ultra-en');
await switchLang('fa');
flow.push(`console errors=${errors.length}`);
writeFileSync(resolve(outDir, 'console.log'), errors.length ? errors.join('\n') + '\n' : 'console errors: 0\n');
save();
await browser.close();
for (const s of ['security-panel-weak-fa','security-panel-weak-en','security-panel-ultra-fa','security-panel-ultra-en']) {
  if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-51-${s}.png`));
}
console.log(flow.join('\n')); console.log(apiLog.join('\n'));
process.exit(errors.length ? 1 : 0);
