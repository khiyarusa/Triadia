import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME =
  process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43113';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-08');
mkdirSync(outDir, { recursive: true });

const flow = [];
const perf = [];
const agentLog = [];

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}
async function post(path, body) {
  return api(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body)
  });
}
function sleep(ms) {
  return new Promise((r) => setTimeout(r, ms));
}
function alive(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

// 1) Create slice project, set weak preset through Command Bus.
const created = await post('/api/projects', {
  nameFa: 'پروژهٔ اجرا',
  nameEn: 'Play project',
  template: 'slice'
});
const projectId = created.data.project.id;
const setWeak = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setPreset', preset: 'weak' }],
  confirmed: true,
  actor: { kind: 'user' }
});
flow.push(`created slice project ${projectId}; weak preset commit ${setWeak.status}`);
const hashBase = (await api(`/api/projects/${projectId}`)).data.hash;

let browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
let context = await browser.newContext({
  viewport: { width: 1280, height: 720 },
  deviceScaleFactor: 1,
  acceptDownloads: true
});
let page = await context.newPage();
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`);
});

async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
}

async function waitEditor() {
  await page.waitForSelector('.editor', { timeout: 15000 });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForFunction(
    () => /[0-9۰-۹]/.test(document.querySelector('[data-drawcalls]')?.textContent || ''),
    null,
    { timeout: 15000 }
  );
  await page.waitForTimeout(500);
}

// 2) Editor Play button launches Godot 4.8 from the current IR.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
const startClick = Date.now();
await page.locator('[data-play-toggle]').click();
await page.waitForSelector('[data-play-logs] .log-line', { timeout: 25000 });
await page.waitForFunction(
  () => document.querySelector('.play-status')?.classList.contains('running'),
  null,
  { timeout: 15000 }
);
const playStartMs = Date.now() - startClick;
perf.push(`Play start from editor button to Godot logs visible: ${playStartMs} ms (moz1, 960x540/1280x720 preset)`);
const statusRunning = (await api(`/api/projects/${projectId}/play/status`)).data;
flow.push(`Play running pid=${statusRunning.pid} resolution=${statusRunning.resolution} weakSim=${statusRunning.weakSimulation} lines=${statusRunning.lines.length}`);
await shot('play-running-fa');

// 3) Live tweak channel (non-persistent) on selected Player.
await page.locator('.tree-row').filter({ hasText: 'Player' }).click();
await page.waitForTimeout(250);
await page.locator('[data-tweak-property]').selectOption('walk_speed');
await page.locator('[data-tweak-value]').fill('6.5');
await page.locator('[data-apply-tweak]').click();
await page.waitForFunction(
  () => {
    const el = document.querySelector('[data-play-logs]');
    return el && el.textContent && el.textContent.includes('TRIADIA_TWEAK');
  },
  null,
  { timeout: 8000 }
);
const statusAfterTweak = (await api(`/api/projects/${projectId}/play/status`)).data;
const tweakLine = statusAfterTweak.lines.find((l) => l.raw.includes('TRIADIA_TWEAK'))?.raw;
flow.push(`live tweak applied in running Godot: ${tweakLine}`);
const hashAfterTweak = (await api(`/api/projects/${projectId}`)).data.hash;
flow.push(`live tweak did not mutate IR: ${hashBase === hashAfterTweak}`);
await shot('live-tweak-fa');
await page.locator('.top-actions .lang button').nth(1).click();
await page.waitForTimeout(300);
await shot('live-tweak-en');
await page.locator('.top-actions .lang button').nth(0).click();
await page.waitForTimeout(250);

// 4) Focus window + clean Stop (no orphan).
const pid1 = statusRunning.pid;
const focus = await post(`/api/projects/${projectId}/play/focus`, {});
flow.push(`focus window: ${JSON.stringify(focus.data)}`);
await page.locator('[data-play-stop]').click();
await page.waitForFunction(
  () => !document.querySelector('.play-status')?.classList.contains('running'),
  null,
  { timeout: 10000 }
);
await sleep(300);
const orphan1 = alive(pid1);
flow.push(`Stop clean: original pid ${pid1} alive=${orphan1}`);
if (orphan1) throw new Error('Stop left an orphan Godot process');
await shot('play-stopped-fa');

// 5) Crash surfacing: start again, SIGKILL the Godot process, verify fa/en crash state.
await page.locator('[data-play-toggle]').click();
await page.waitForFunction(
  () => document.querySelector('.play-status')?.classList.contains('running'),
  null,
  { timeout: 20000 }
);
const pid2 = (await api(`/api/projects/${projectId}/play/status`)).data.pid;
process.kill(pid2, 'SIGKILL');
await page.waitForFunction(
  () => document.querySelector('.play-status')?.classList.contains('crashed'),
  null,
  { timeout: 10000 }
);
const crashStatus = (await api(`/api/projects/${projectId}/play/status`)).data;
flow.push(`crash surfaced: crashed=${crashStatus.crashed} exit=${crashStatus.exitCode} fa=${crashStatus.messageFa}`);
await shot('play-crashed-fa');

// Fresh browser session for parity so a Godot capture never competes with the
// earlier Play process and screenshots in the same software-GL browser.
await browser.close();
browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
page = await context.newPage();
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`);
});
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await waitEditor();
await page.locator('.rail-tools .rail-btn').nth(3).click();
await page.waitForSelector('[data-run-parity]', { timeout: 8000 });
await page.waitForTimeout(500);

// 6) Screenshot parity harness from the Play panel (clean editor capture vs Godot capture).
const [parityResp] = await Promise.all([
  page.waitForResponse((r) => r.url().includes(`/api/projects/${projectId}/play/parity`), {
    timeout: 90000
  }),
  page.locator('[data-run-parity]').click()
]);
const parityJson = await parityResp.json();
if (parityResp.status() !== 200) throw new Error(`parity failed: ${JSON.stringify(parityJson)}`);
await page.waitForSelector('[data-parity-summary]', { timeout: 10000 });
await page.locator('.play-section').filter({ hasText: 'تطابق' }).scrollIntoViewIfNeeded();
await page.waitForTimeout(350);
await shot('parity-fa');
const report = parityJson.report;
writeFileSync(`${outDir}/parity-report.json`, JSON.stringify(report, null, 2) + '\n');
const editorB64 = await page
  .locator('[data-parity-editor]')
  .getAttribute('src')
  .then((s) => (s || '').split(',')[1] || '');
const godotB64 = parityJson.godotPngBase64 || '';
const diffB64 = report.diffPngBase64 || '';
writeFileSync(`${outDir}/parity-editor.png`, Buffer.from(editorB64, 'base64'));
writeFileSync(`${outDir}/parity-godot.png`, Buffer.from(godotB64, 'base64'));
writeFileSync(`${outDir}/parity-diff.png`, Buffer.from(diffB64, 'base64'));
flow.push(
  `parity verdict=${report.verdict} mean=${(report.meanDifference * 100).toFixed(1)}% over=${report.percentOverThreshold.toFixed(1)}% sizes editor=${report.editorSize.join('x')} godot=${report.godotSize.join('x')}`
);
perf.push(`parity capture+diff via editor UI: ${parityResp.request().timing().responseEnd?.toFixed?.(0) ?? 'n/a'} ms; Godot capture + Rust diff on moz1`);

// Switch to en and capture parity panel too (result persists in UI state).
await page.locator('.top-actions .lang button').nth(1).click();
await page.waitForTimeout(350);
await page.locator('.play-section').filter({ hasText: 'Screenshot parity' }).scrollIntoViewIfNeeded();
await page.waitForTimeout(250);
await shot('parity-en');
await page.locator('.top-actions .lang button').nth(0).click();
await page.waitForTimeout(200);
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);

// 7) Agent Play path via the same HTTP routes (start -> logs -> capture -> stop), IR unchanged.
const agentPre = (await api(`/api/projects/${projectId}`)).data;
const agentStart = await post(`/api/projects/${projectId}/play/start`, {
  resolution: '960x540',
  weakSimulation: true,
  actor: { kind: 'agent', tool: 'play_test', tokenCost: 12 }
});
agentLog.push(`agent play start HTTP ${agentStart.status} pid=${agentStart.data?.session?.pid}`);
if (agentStart.status === 200) {
  let agentStatus = (await api(`/api/projects/${projectId}/play/status`)).data;
  for (let i = 0; i < 20; i++) {
    if (agentStatus.lines.some((l) => l.raw.includes('TRIADIA_LOCALE'))) break;
    await sleep(400);
    agentStatus = (await api(`/api/projects/${projectId}/play/status`)).data;
  }
  agentLog.push(`agent status running=${agentStatus.running} lines=${agentStatus.lines.length}`);
  const localeLine = agentStatus.lines.find((l) => l.raw.includes('TRIADIA_LOCALE'))?.raw;
  agentLog.push(`agent log marker: ${localeLine}`);
  const cap = await post(`/api/projects/${projectId}/play/capture`, {
    language: 'fa',
    moveFrames: 25
  });
  if (cap.status === 200) {
    writeFileSync(`${outDir}/agent-play-capture.png`, Buffer.from(cap.data.pngBase64, 'base64'));
    agentLog.push(`agent capture HTTP 200 bytes=${cap.data.bytes} path=${cap.data.path}`);
  } else {
    agentLog.push(`agent capture failed: ${JSON.stringify(cap.data)}`);
  }
  const agentStop = await post(`/api/projects/${projectId}/play/stop`, {});
  agentLog.push(`agent stop HTTP ${agentStop.status} clean=${agentStop.data?.clean} orphan=${agentStop.data?.orphan}`);
}
const agentPost = (await api(`/api/projects/${projectId}`)).data;
agentLog.push(`Play never mutated IR: ${agentPre.hash === agentPost.hash}`);
flow.push(`agent Play path IR unchanged: ${agentPre.hash === agentPost.hash}`);

writeFileSync(`${outDir}/ui-flow.log`, flow.join('\n') + '\n');
writeFileSync(`${outDir}/performance.log`, perf.join('\n') + '\n');
writeFileSync(`${outDir}/agent-path.log`, agentLog.join('\n') + '\n');
writeFileSync(
  `${outDir}/console.log`,
  `editor page/console errors: ${consoleErrors.length}\n${consoleErrors.join('\n')}\n`
);
for (const [from, to] of [
  ['play-running-fa', 'stage-08-play-running-fa.png'],
  ['live-tweak-fa', 'stage-08-live-tweak-fa.png'],
  ['play-crashed-fa', 'stage-08-play-crashed-fa.png'],
  ['parity-fa', 'stage-08-parity-fa.png'],
  ['parity-en', 'stage-08-parity-en.png'],
  ['parity-editor', 'stage-08-parity-editor.png'],
  ['parity-godot', 'stage-08-parity-godot.png'],
  ['parity-diff', 'stage-08-parity-diff.png']
]) {
  copyFileSync(`${outDir}/${from}.png`, resolve(process.cwd(), 'screenshots', to));
}

console.log(flow.join('\n'));
console.log(perf.join('\n'));
console.log(agentLog.join('\n'));
await browser.close();
