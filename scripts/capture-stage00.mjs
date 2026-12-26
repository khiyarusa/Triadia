import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME =
  process.env.CHROME_PATH ||
  '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:4173';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-00');
mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader']
});
const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });

for (const [name, lang, theme] of [
  ['ui-empty-fa.png', 'fa', 'dark'],
  ['ui-empty-en.png', 'en', 'light']
]) {
  await page.goto(`${base}/?lang=${lang}&theme=${theme}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.intro h1');
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(350);
  await page.screenshot({ path: `${outDir}/${name}` });
  console.log('captured', `${outDir}/${name}`);
}
await browser.close();
