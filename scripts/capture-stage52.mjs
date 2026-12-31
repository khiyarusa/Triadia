import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43153';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-52');
mkdirSync(outDir, { recursive: true });
const flow = [];
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const errors = [];
page.on('pageerror', (e) => errors.push(String(e.message)));
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
async function shot(name, full = false) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(450); await page.screenshot({ path: `${outDir}/${name}.png`, fullPage: full }); flow.push(`captured ${name}.png`); }
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(250);
}
await page.goto(`${base}/?lang=fa&theme=dark&t=${Date.now()}`, { waitUntil: 'networkidle' });
await page.waitForSelector('[data-onboarding-gallery]', { timeout: 15000 });
await page.waitForSelector('[data-gallery-sample]', { timeout: 10000 });
flow.push(`UI onboarding/gallery fa: steps=${await page.locator('[data-onboarding-step]').count()} samples=${await page.locator('[data-gallery-sample]').count()} progress="${(await page.locator('[data-onboarding-progress]').innerText()).replace(/\s+/g, ' ')}" licence0="${(await page.locator('[data-gallery-licence="puzzle_coins"]').innerText()).slice(0, 80)}"`);
await shot('home-onboarding-gallery-fa', true);
await switchLang('en');
await shot('home-onboarding-gallery-en', true);
await switchLang('fa');
// Complete first step, reload and resume identity (localStorage only).
await page.locator('[data-onboarding-done="open_project"]').evaluate((el) => el.click());
await page.waitForTimeout(200);
const progress1 = (await page.locator('[data-onboarding-progress]').innerText()).replace(/\s+/g, ' ');
await page.reload({ waitUntil: 'networkidle' });
await page.waitForSelector('[data-onboarding-gallery]', { timeout: 15000 });
await page.waitForTimeout(300);
const progress2 = (await page.locator('[data-onboarding-progress]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI onboarding resume: progress1="${progress1}" afterReload="${progress2}" step="${await page.locator('[data-onboarding-step]').getAttribute('data-onboarding-step')}" storageHasTelemetry=${(await page.evaluate(() => localStorage.getItem('triadia.onboarding.v1') ?? '')).includes('telemetry')}`);
await page.locator('[data-onboarding-skip]').evaluate((el) => el.click());
await page.waitForSelector('[data-onboarding-skipped]', { timeout: 5000 });
await shot('onboarding-skipped-fa');
await switchLang('en');
await shot('onboarding-skipped-en');
await switchLang('fa');
await page.locator('[data-onboarding-resume]').evaluate((el) => el.click());
await page.waitForSelector('[data-onboarding-step]', { timeout: 5000 });
flow.push(`UI onboarding resume button step=${await page.locator('[data-onboarding-step]').getAttribute('data-onboarding-step')}`);
await page.locator('[data-onboarding-reset]').evaluate((el) => el.click());
// Gallery remix platformer opens real editor.
await page.locator('[data-gallery-remix="platformer_hop"]').evaluate((el) => el.click());
await page.waitForSelector('.canvas-wrap canvas', { timeout: 25000 });
await page.waitForTimeout(1400);
flow.push(`UI remix platformer: opened hash=${await page.evaluate(() => location.hash)} canvas=1 title="${await page.evaluate(() => document.title)}"`);
await shot('gallery-remix-platformer-fa');
await switchLang('en');
await shot('gallery-remix-platformer-en');
flow.push(`console errors=${errors.length}`);
writeFileSync(resolve(outDir, 'console.log'), errors.length ? errors.join('\n') + '\n' : 'console errors: 0\n');
writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
await browser.close();
for (const s of ['home-onboarding-gallery-fa','home-onboarding-gallery-en','onboarding-skipped-fa','onboarding-skipped-en','gallery-remix-platformer-fa','gallery-remix-platformer-en']) {
  if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-52-${s}.png`));
}
console.log(flow.join('\n'));
process.exit(errors.length ? 1 : 0);
