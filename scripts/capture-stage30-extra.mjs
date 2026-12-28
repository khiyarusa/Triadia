import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawn } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-30');
mkdirSync(outDir, { recursive: true });
const log = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function js(url, init) { const r = await fetch(url, init); return { status: r.status, data: await r.json().catch(() => null) }; }
async function shot(page, name, lang = 'fa') {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(180);
  await page.screenshot({ path: resolve(outDir, `${name}.png`) });
  log.push(`captured ${name}.png`);
}
async function switchLang(page, lang) {
  await page.evaluate((target) => { const b = document.querySelectorAll('.top-actions .lang button'); b[target === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 30000 });
  await page.waitForTimeout(180);
}
async function openAgent(page, b, pid, lang = 'fa') {
  await page.goto(`${b}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(300);
  if (!(await page.locator('[data-agent-panel]').count())) {
    const label = lang === 'fa' ? 'دستیار' : 'Assistant';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(280);
  }
  await page.waitForSelector('[data-agent-panel]', { timeout: 9000 });
  await page.waitForTimeout(260);
}
async function launch() {
  const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
  page.setDefaultTimeout(30000);
  return { browser, page };
}

// Export + delete transcript on a fresh project with real chat messages.
{
  const pr = await js(`${base}/api/projects`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ nameFa: 'چت', nameEn: 'Chat', template: 'slice' }) });
  const pid = pr.data.project.id;
  await js(`${base}/api/projects/${pid}/agent/chat`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ message: 'add a platform', locale: 'en' }) });
  const { browser, page } = await launch();
  await openAgent(page, base, pid, 'fa');
  await page.waitForSelector('[data-agent-message-role="assistant"]');
  await page.locator('[data-agent-chat]').evaluate((el) => el.scrollIntoView({ block: 'center', inline: 'nearest' }));
  await page.waitForTimeout(200);
  await page.locator('[data-agent-export]').evaluate((el) => el.click());
  await page.waitForSelector('[data-agent-export-info]', { timeout: 6000 });
  const info = (await page.locator('[data-agent-export-info]').innerText()).replace(/\s+/g, ' ');
  log.push(`UI chat export: ${info}`);
  const exp = await js(`${base}/api/projects/${pid}/agent/chat/export`);
  writeFileSync(resolve(outDir, 'agent-chat-export.json'), JSON.stringify(exp.data, null, 2) + '\n');
  log.push(`export API format=${exp.data?.format} messages=${exp.data?.messageCount}`);
  await page.locator('[data-agent-delete]').evaluate((el) => el.click());
  await page.waitForSelector('[data-agent-delete-confirm]', { timeout: 4000 });
  await shot(page, 'agent-delete-confirm-fa');
  await page.locator('[data-agent-delete-confirm]').click();
  await page.waitForSelector('[data-agent-empty]', { timeout: 6000 });
  log.push(`UI delete chat confirmed: transcript empty=${(await js(`${base}/api/projects/${pid}/agent/chat`)).data?.messages?.length === 0} plans kept=${(await js(`${base}/api/projects/${pid}`)).data?.project?.agent?.plans?.length}`);
  await shot(page, 'agent-empty-after-delete-fa');
  await switchLang(page, 'en');
  await shot(page, 'agent-empty-after-delete-en');
  await browser.close();
}

// Provider states: no_key, offline, rate_limited.
async function waitServer(port) {
  for (let i = 0; i < 80; i++) {
    try { const r = await fetch(`http://127.0.0.1:${port}/api/agent/status`); if (r.ok) return await r.json(); } catch { /* retry */ }
    await sleep(120);
  }
  throw new Error(`server did not start on ${port}`);
}
const cases = [
  ['no_key', {}, []],
  ['offline', {}, [['TRIADIA_AGENT_OFFLINE', '1']]],
  ['rate_limited', { TRIADIA_AGENT_API_KEY: 'k' }, [['TRIADIA_AGENT_RATE_LIMITED', '1']]]
];
let port = 43151;
for (const [name, envExtra, flags] of cases) {
  const p = port++;
  const ddir = `/tmp/opencode/triadia-s30-${name}`;
  rmSync(ddir, { recursive: true, force: true });
  const env = { ...process.env, TRIADIA_UI_DIR: 'ui/dist' };
  delete env.TRIADIA_AGENT_API_KEY;
  delete env.TRIADIA_AGENT_OFFLINE;
  delete env.TRIADIA_AGENT_RATE_LIMITED;
  Object.assign(env, envExtra);
  Object.assign(env, Object.fromEntries(flags));
  const child = spawn('./target/debug/app-shell', ['--data-dir', ddir, '--port', String(p)], { env, stdio: 'ignore', detached: true });
  const st = await waitServer(p);
  log.push(`state server ${name}: state=${st.state} recoveryFa="${st.messageFa}"`);
  const b = `http://127.0.0.1:${p}`;
  const pr = await js(`${b}/api/projects`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ nameFa: 'وضعیت', nameEn: 'State', template: 'slice' }) });
  const pid = pr.data.project.id;
  const { browser, page } = await launch();
  await openAgent(page, b, pid, 'fa');
  await page.waitForSelector(`[data-agent-status="${name}"]`, { timeout: 8000 });
  await shot(page, `agent-${name}-fa`);
  await page.locator('[data-agent-chat-input]').evaluate((el) => { el.value = 'یه سکو اضافه کن'; el.dispatchEvent(new Event('input', { bubbles: true })); });
  await page.locator('[data-agent-send]').evaluate((el) => el.click());
  await page.waitForSelector('[data-agent-message-role="assistant"]', { timeout: 8000 });
  await page.waitForTimeout(650);
  const reply = (await page.locator('[data-agent-message-role="assistant"]').last().innerText()).replace(/\s+/g, ' ');
  log.push(`state ${name} chat recovery: "${reply.slice(0, 150)}" planSaved=${Boolean((await js(`${b}/api/projects/${pid}`)).data?.project?.agent?.plans?.length)}`);
  await switchLang(page, 'en');
  await shot(page, `agent-${name}-en`);
  await browser.close();
  try { process.kill(-child.pid, 'SIGKILL'); } catch { try { child.kill('SIGKILL'); } catch {} }
  await sleep(120);
}
writeFileSync(resolve(outDir, 'state-export.log'), log.join('\n') + '\n');
console.log('STAGE30 EXTRA OK');
console.log(log.join('\n'));
process.exit(0);
