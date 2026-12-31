import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43156';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-55'); mkdirSync(outDir, { recursive: true });
const flow = [];
const post = (p, b) => fetch(`${base}${p}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) }).then((r) => r.json());
const c = await post('/api/projects', { nameFa: 'ماتریس', nameEn: 'Matrix', template: 'slice' });
const pid = c.project.id;
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const errors = []; page.on('pageerror', (e) => errors.push(String(e.message))); page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
async function shot(n) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(420); await page.screenshot({ path: `${outDir}/${n}.png` }); flow.push(`captured ${n}.png`); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(250); }
async function openM(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-matrix-panel]').count()) === 0) { const label = lang === 'fa' ? 'ماتریس تست' : 'Test matrix'; const rail = page.locator(`button.rail-btn[aria-label="${label}"]`); if (await rail.count()) await rail.first().evaluate((el) => el.click()); await page.waitForTimeout(300); }
  if ((await page.locator('[data-matrix-panel]').count()) === 0) { const label = lang === 'fa' ? 'ماتریس تست' : 'Test matrix'; const tab = page.locator('.tab-list button').filter({ hasText: label }); if (await tab.count()) await tab.first().evaluate((el) => el.click()); }
  await page.waitForSelector('[data-matrix-panel]', { timeout: 10000 }); await page.waitForTimeout(700);
}
await openM('fa', true);
flow.push(`UI matrix fa: cells=${await page.locator('[data-matrix-cell]').count()} manual=${await page.locator('[data-matrix-manual-item]').count()} known=${await page.locator('[data-matrix-known-item]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('matrix-panel-weak-fa'); await switchLang('en'); await shot('matrix-panel-weak-en'); await switchLang('fa');
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openM('fa', false); await shot('matrix-panel-ultra-fa'); await switchLang('en'); await shot('matrix-panel-ultra-en');
flow.push(`console errors=${errors.length}`);
writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'console.log'), errors.length ? errors.join('\n') + '\n' : 'console errors: 0\n');
await browser.close();
for (const s of ['matrix-panel-weak-fa','matrix-panel-weak-en','matrix-panel-ultra-fa','matrix-panel-ultra-en']) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-55-${s}.png`));
console.log(flow.join('\n')); process.exit(errors.length ? 1 : 0);
