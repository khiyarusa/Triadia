import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43158';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-57'); mkdirSync(outDir, { recursive: true });
const flow = [], audit = [];
const post = (p, b) => fetch(`${base}${p}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(b) }).then((r) => r.json());
const c = await post('/api/projects', { nameFa: 'صیقل', nameEn: 'Polish', template: 'slice' });
const pid = c.project.id;
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const errors = [];
async function newPage(opts = {}) {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, ...opts })).newPage();
  page.setDefaultTimeout(60000);
  page.on('pageerror', (e) => errors.push(String(e.message)));
  page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
  return page;
}
const page = await newPage();
async function shot(name, full = false) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(380); await page.screenshot({ path: `${outDir}/${name}.png`, fullPage: full }); flow.push(`captured ${name}.png`); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(220); }
// Home layout audit across widths.
for (const [w, h] of [[1280, 720], [1024, 768], [800, 600], [390, 844]]) {
  await page.setViewportSize({ width: w, height: h });
  await page.goto(`${base}/?lang=fa&theme=dark&t=${Date.now()}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('[data-onboarding-gallery]', { timeout: 15000 });
  await page.waitForTimeout(400);
  const m = await page.evaluate(() => ({ overflowX: document.documentElement.scrollWidth > document.documentElement.clientWidth + 2, heroVisible: !!document.querySelector('.home-hero h1')?.getBoundingClientRect().width, cards: document.querySelectorAll('.home-card').length }));
  audit.push(`home viewport=${w}x${h} overflowX=${m.overflowX} heroVisible=${m.heroVisible} cards=${m.cards}`);
}
await page.setViewportSize({ width: 1280, height: 720 });
await page.goto(`${base}/?lang=fa&theme=dark&t=${Date.now()}`, { waitUntil: 'networkidle' });
await page.waitForSelector('[data-onboarding-gallery]', { timeout: 15000 });
await page.waitForTimeout(600);
await shot('final-home-fa', true);
await switchLang('en'); await shot('final-home-en', true); await switchLang('fa');
// Editor canvas-first audit at desktop sizes.
for (const [w, h] of [[1280, 720], [1024, 768], [800, 600]]) {
  await page.setViewportSize({ width: w, height: h });
  await page.goto(`${base}/?lang=en&theme=dark&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(500);
  const m = await page.evaluate(() => {
    const ed = document.querySelector('.editor')?.getBoundingClientRect();
    const cv = document.querySelector('.canvas-wrap')?.getBoundingClientRect();
    const drawer = document.querySelector('.drawer.right')?.getBoundingClientRect();
    const top = document.querySelector('.topbar');
    return { edW: ed?.width ?? 0, edH: ed?.height ?? 0, cvW: cv?.width ?? 0, cvH: cv?.height ?? 0, drawerW: drawer?.width ?? 0, overflowX: document.documentElement.scrollWidth > document.documentElement.clientWidth + 2, topbarH: top?.getBoundingClientRect().height ?? 0 };
  });
  audit.push(`editor viewport=${w}x${h} canvasShareW=${(m.cvW / m.edW * 100).toFixed(1)}% canvasShareH=${(m.cvH / m.edH * 100).toFixed(1)}% drawerW=${m.drawerW.toFixed(0)}px (${(m.drawerW / m.edW * 100).toFixed(1)}%) topbarH=${m.topbarH} overflowX=${m.overflowX}`);
}
await page.setViewportSize({ width: 1280, height: 720 });
// Final screen set fa/en (editor panels).
const panels = [
  ['materials', { fa: 'متریال‌ها', en: 'Materials' }, '[data-material-panel]'],
  ['environment', { fa: 'محیط', en: 'Environment' }, '[data-env-panel]'],
  ['physics', { fa: 'فیزیک', en: 'Physics fun' }, '[data-phys-panel]'],
  ['graph', { fa: 'گراف', en: 'Graph' }, '[data-graph-panel]'],
  ['code', { fa: 'کد', en: 'Code' }, '[data-code-panel]'],
  ['accessibility', { fa: 'دسترس‌پذیری', en: 'Accessibility' }, '[data-a11y-panel]'],
  ['credits', { fa: 'اعتبارنامه‌ها', en: 'Credits' }, '[data-credits-panel]'],
  ['updates', { fa: 'به‌روزرسانی‌ها', en: 'Updates' }, '[data-update-panel]'],
  ['matrix', { fa: 'ماتریس تست', en: 'Test matrix' }, '[data-matrix-panel]'],
  ['security', { fa: 'امنیت', en: 'Security' }, '[data-security-panel]'],
  ['bots', { fa: 'ربات‌های تست', en: 'Playtest bots' }, '[data-bot-panel]'],
];
async function openPanel(lang, label, selector) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator(selector).count()) === 0) { const rail = page.locator(`button.rail-btn[aria-label="${label}"]`); if (await rail.count()) await rail.first().evaluate((el) => el.click()); await page.waitForTimeout(250); }
  if ((await page.locator(selector).count()) === 0) { const tab = page.locator('.tab-list button').filter({ hasText: label }); if (await tab.count()) await tab.first().evaluate((el) => el.click()); }
  await page.waitForSelector(selector, { timeout: 10000 });
  await page.waitForTimeout(550);
}
for (const [id, labels, sel] of panels) {
  await openPanel('fa', labels.fa, sel); await shot(`final-${id}-fa`);
  await switchLang('en'); await shot(`final-${id}-en`); await switchLang('fa');
}
// Reduced motion check on home.
const rm = await newPage({ reducedMotion: 'reduce' });
await rm.goto(`${base}/?lang=fa&theme=dark&t=${Date.now()}`, { waitUntil: 'networkidle' });
await rm.waitForSelector('.home-hero h1', { timeout: 15000 });
const anim = await rm.evaluate(() => { const cs = getComputedStyle(document.querySelector('.home-hero h1')); return { animationName: cs.animationName, transitionDuration: cs.transitionDuration }; });
audit.push(`reduced-motion home h1 animationName=${anim.animationName} transitionDuration=${anim.transitionDuration}`);
await rm.close();
audit.push(`console errors=${errors.length}`);
writeFileSync(resolve(outDir, 'layout-audit.log'), audit.join('\n') + '\n');
writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
writeFileSync(resolve(outDir, 'console.log'), errors.length ? errors.join('\n') + '\n' : 'console errors: 0\n');
await browser.close();
const finals = ['final-home-fa','final-home-en', ...panels.flatMap(([id]) => [`final-${id}-fa`, `final-${id}-en`])];
for (const s of finals) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-57-${s}.png`));
console.log(flow.length, 'screenshots'); console.log(audit.join('\n'));
process.exit(errors.length ? 1 : 0);
