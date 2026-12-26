import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43112';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-02');
mkdirSync(outDir, { recursive: true });
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader'] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
for (const [name, lang, theme] of [
  ['diff-fa.png', 'fa', 'dark'],
  ['diff-en.png', 'en', 'light']
]) {
  await page.goto(`${base}/?lang=${lang}&theme=${theme}&demo=diff`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.diff-modal .diff-summary', { timeout: 15000 });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${outDir}/${name}` });
  console.log('captured', `${outDir}/${name}`);
}
await browser.close();
