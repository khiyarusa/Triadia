import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43154';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s53';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-53');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (p, b) => api(p, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) });
function save() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'credits-api.log'), apiLog.join('\n') + '\n'); }
const c = await post('/api/projects', { nameFa: 'بازی من', nameEn: 'My Game', template: 'slice' });
const pid = c.data.project.id;
const getProj = () => api(`/api/projects/${pid}`);
const cred = await api(`/api/projects/${pid}/credits`);
apiLog.push(`GET credits status=${cred.status} ok=${cred.data?.report?.ok} creator=${cred.data?.report?.creator} assets=${cred.data?.report?.assets?.length} tools=${cred.data?.report?.tools?.length} links=${cred.data?.creatorCorner?.links?.length} htmlBytes=${cred.data?.html?.length} textFaBytes=${cred.data?.textFa?.length} noticesHasGodot=${cred.data?.thirdPartyNotices?.includes('Godot Engine 4.8-stable — MIT')} htmlRtl=${cred.data?.html?.includes('dir="rtl" lang="fa" data-credits-fa')} htmlLtr=${cred.data?.html?.includes('dir="ltr" lang="en" data-credits-en')}`);
save();
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const errors = [];
page.on('pageerror', (e) => errors.push(String(e.message)));
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(420); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); save(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(250); }
async function openCredits(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-credits-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'اعتبارنامه‌ها' : 'Credits';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-credits-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'اعتبارنامه‌ها' : 'Credits';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-credits-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
await openCredits('fa', true);
flow.push(`UI credits panel fa: ok=${await page.locator('[data-credits-summary]').getAttribute('data-credits-ok')} tools=${await page.locator('[data-credits-tool]').count()} assets=${await page.locator('[data-credits-asset]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('credits-panel-weak-fa');
await switchLang('en');
await shot('credits-panel-weak-en');
await switchLang('fa');
await page.locator('[data-credits-panel] .chips button').nth(1).evaluate((el) => el.click());
await page.waitForSelector('[data-credits-text]', { timeout: 5000 });
await shot('credits-licence-report-fa');
await switchLang('en');
await shot('credits-licence-report-en');
await switchLang('fa');
await page.locator('[data-credits-panel] .chips button').nth(2).evaluate((el) => el.click());
await page.waitForSelector('[data-credits-notices-text]', { timeout: 5000 });
await shot('credits-notices-fa');
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openCredits('fa', false);
await shot('credits-panel-ultra-fa');
await switchLang('en');
await shot('credits-panel-ultra-en');
flow.push(`console errors=${errors.length}`);
writeFileSync(resolve(outDir, 'console.log'), errors.length ? errors.join('\n') + '\n' : 'console errors: 0\n');
save();
await browser.close();
// Real Linux export -> CREDITS.html + CREDITS.txt screenshot from exported artifact.
const start = await post(`/api/projects/${pid}/export/start`, { target: 'linux', format: 'folder', confirmed: true, actor: { kind: 'user' } });
let status = start.data?.job?.status ?? start.data?.status;
for (let i = 0; i < 300 && status !== 'done' && status !== 'error'; i++) { await sleep(500); const st = (await api(`/api/projects/${pid}/export/status`)).data; status = st?.job?.status ?? status; }
const projDir = resolve(dataDir, 'projects', `${pid}.triadia`);
const exps = [];
function walk(dir) { if (!existsSync(dir)) return; for (const f of readdirSync(dir, { withFileTypes: true })) { const p = resolve(dir, f.name); if (f.isDirectory()) walk(p); else if (f.name.endsWith('.x86_64')) exps.push(p); } }
walk(resolve(projDir, 'exports', 'linux'));
const expDir = exps[0] ? resolve(exps[0], '..') : '';
const htmlPath = also => resolve(expDir, 'CREDITS.html');
const htmlExists = expDir && existsSync(resolve(expDir, 'CREDITS.html'));
const htmlText = htmlExists ? readFileSync(resolve(expDir, 'CREDITS.html'), 'utf8') : '';
let artifact = 'none', sha = '', bytes = 0;
if (exps[0]) {
  bytes = spawnSync('stat', ['-c', '%s', exps[0]], { encoding: 'utf8' }).stdout.trim();
  sha = spawnSync('sha256sum', [exps[0]], { encoding: 'utf8' }).stdout.split(' ')[0];
  artifact = exps[0];
}
const lines = [`export start=${start.status} final=${status} artifact=${artifact} bytes=${bytes} sha256=${sha}`, `CREDITS.html exists=${htmlExists} bytes=${htmlText.length} faRtl=${htmlText.includes('dir="rtl" lang="fa"')} enLtr=${htmlText.includes('dir="ltr" lang="en"')} godotMit=${htmlText.includes('Godot Engine 4.8-stable · MIT')} vazir=${htmlText.includes('Vazirmatn 33.003 · OFL-1.1')} creatorAmin=${htmlText.includes('Amin')}`, `CREDITS.html path=${htmlExists ? resolve(expDir, 'CREDITS.html') : 'missing'}`];
writeFileSync(resolve(outDir, 'export-credits.log'), lines.join('\n') + '\n');
if (htmlExists) {
  const browser2 = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage'] });
  const pg = await (await browser2.newContext({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 })).newPage();
  await pg.goto(`file://${resolve(expDir, 'CREDITS.html')}`);
  await pg.evaluate(() => document.fonts.ready); await pg.waitForTimeout(500);
  await pg.screenshot({ path: `${outDir}/credits-export-html.png`, fullPage: true });
  flow.push('captured credits-export-html.png from real exported CREDITS.html');
  await browser2.close();
  copyFileSync(resolve(expDir, 'CREDITS.html'), resolve(outDir, 'CREDITS.html'));
}
save();
for (const s of ['credits-panel-weak-fa','credits-panel-weak-en','credits-licence-report-fa','credits-licence-report-en','credits-notices-fa','credits-panel-ultra-fa','credits-panel-ultra-en','credits-export-html']) {
  if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-53-${s}.png`));
}
console.log(flow.join('\n')); console.log(apiLog.join('\n')); console.log(lines.join('\n'));
process.exit(errors.length ? 1 : 0);
