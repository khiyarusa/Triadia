import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43112';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-02');
mkdirSync(outDir, { recursive: true });
const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader'] });
const page = await browser.newPage({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
const flow = [];
for (const [name, lang, theme] of [
  ['diff-fa.png', 'fa', 'dark'],
  ['diff-en.png', 'en', 'light']
]) {
  await page.goto(`${base}/?lang=${lang}&theme=${theme}&demo=diff`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.diff-modal .diff-summary', { timeout: 15000 });
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${outDir}/${name}` });
  flow.push(`captured ${name} (${lang}/${theme})`);
  console.log('captured', `${outDir}/${name}`);
}

// Real UI flow on the English preview: apply -> undo -> redo, reading the
// visible state messages from the running artifact (no mocks).
await page.goto(`${base}/?lang=en&theme=light&demo=diff`, { waitUntil: 'networkidle' });
await page.waitForSelector('.diff-modal .diff-summary', { timeout: 15000 });
await page.click('.diff-modal .modal-actions .primary');
await page.waitForSelector('.diff-modal .ok-text', { timeout: 10000 });
const appliedText = await page.textContent('.diff-modal .ok-text');
flow.push(`en apply: ${appliedText?.trim()}`);
await page.click('.diff-modal .modal-actions .primary');
await page.waitForFunction(
  () => document.querySelector('.diff-modal .ok-text')?.textContent?.toLowerCase().includes('undone'),
  null,
  { timeout: 10000 }
);
const undoneText = await page.textContent('.diff-modal .ok-text');
flow.push(`en undo: ${undoneText?.trim()}`);
await page.click('.diff-modal .modal-actions .ghost');
await page.waitForSelector('.diff-modal .ok-text', { timeout: 10000 });
const redoneText = await page.textContent('.diff-modal .ok-text');
flow.push(`en redo: ${redoneText?.trim()}`);
writeFileSync(`${outDir}/ui-flow.log`, flow.join('\n') + '\n');
console.log(flow.join('\n'));
await browser.close();
