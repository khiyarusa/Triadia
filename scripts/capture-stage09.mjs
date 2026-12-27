import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43113';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-09');
mkdirSync(outDir, { recursive: true });
const flow = [];
const perf = [];
const agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });

// 1) Create slice project + weak preset through Command Bus.
const created = await post('/api/projects', { nameFa: 'بستهٔ نهایی', nameEn: 'Final slice', template: 'slice' });
const projectId = created.data.project.id;
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
flow.push(`created slice project ${projectId}; weak preset committed`);
const hashBeforeUi = (await api(`/api/projects/${projectId}`)).data.hash;

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, acceptDownloads: true });
let page = await context.newPage();
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`); });

async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(260);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
}
async function switchLang(lang) {
  await page.locator('.top-actions .lang button').nth(lang === 'fa' ? 0 : 1).click();
  await page.waitForTimeout(300);
}

await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(900);
// Editor screenshot (fa) for the screenshot pack.
await shot('pack-editor-fa');
await switchLang('en');
await shot('pack-editor-en');
await switchLang('fa');

// 2) Open Export rail tab, edit IR export preset through Command Bus, save.
await page.locator('.rail-tools .rail-btn').nth(4).click();
await page.waitForSelector('.export-panel', { timeout: 8000 });
await page.waitForTimeout(300);
await page.fill('[data-export-name]', 'slice');
await page.fill('[data-export-package]', 'com.triadia.slice');
await page.fill('[data-export-version]', '0.1.0');
await shot('export-settings-fa');
await page.locator('[data-export-save]').click();
await page.waitForSelector('[data-export-diff]', { timeout: 8000 });
await sleep(300);
await switchLang('en');
await shot('export-settings-en');
await switchLang('fa');
await page.locator('[data-export-apply]').click();
await sleep(900);
const hashAfterSave = (await api(`/api/projects/${projectId}`)).data.hash;
flow.push(`export settings saved through Command Bus preview/Diff/apply: hash changed=${hashBeforeUi !== hashAfterSave}`);

// 3) One-click Windows export.
const winStart = Date.now();
await page.locator('[data-export-windows]').click();
await page.waitForSelector('.export-status.done, [data-export-error]', { timeout: 180000 });
const winMs = Date.now() - winStart;
perf.push(`Windows one-click export (IR validate+codegen+Godot export+size report): ${winMs} ms`);
await page.waitForSelector('[data-export-result]', { timeout: 5000 });
await page.locator('[data-export-result]').scrollIntoViewIfNeeded();
await page.waitForTimeout(250);
await shot('export-windows-fa');
await switchLang('en');
await shot('export-windows-en');
await switchLang('fa');
const winStatus = (await api(`/api/projects/${projectId}/export/status`)).data.job;
const winRes = winStatus?.result;
flow.push(`Windows export status=${winStatus?.status} artifact=${winRes?.artifactPath} total=${winRes?.sizeReport?.totalBytes} files=${winRes?.files?.length}`);
if (!winRes) throw new Error(`Windows export failed: ${JSON.stringify(winStatus?.error)}`);

// 4) Android test APK export via the same core job (browser closed to keep memory low).
await browser.close();
const andStart = Date.now();
const andJob = await post(`/api/projects/${projectId}/export/start`, { target: 'android', actor: { kind: 'user' } });
let andStatus = null;
for (let i = 0; i < 240; i++) {
  await sleep(500);
  const r = await api(`/api/projects/${projectId}/export/status`);
  andStatus = r.data.job;
  if (andStatus && andStatus.status !== 'running') break;
}
const andMs = Date.now() - andStart;
perf.push(`Android test APK one-click export: ${andMs} ms`);
const andRes = andStatus?.result;
flow.push(`Android export status=${andStatus?.status} artifact=${andRes?.artifactPath} total=${andRes?.sizeReport?.totalBytes} start=${andJob.status}`);
browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, acceptDownloads: true });
page = await context.newPage();
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`); });
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(700);
await page.locator('.rail-tools .rail-btn').nth(4).click();
await page.waitForSelector('.export-panel', { timeout: 8000 });
if (andRes) {
  await page.waitForSelector('[data-export-result]', { timeout: 8000 });
  await page.locator('[data-export-result]').scrollIntoViewIfNeeded();
  await page.waitForTimeout(300);
  await shot('export-android-fa');
  await switchLang('en');
  await shot('export-android-en');
  await switchLang('fa');
} else {
  await page.waitForSelector('[data-export-error]', { timeout: 8000 }).catch(() => {});
  await shot('export-android-error-fa');
  throw new Error(`Android export failed: ${JSON.stringify(andStatus?.error)} lines=${JSON.stringify(andStatus?.lines?.slice(-4))}`);
}
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);
await browser.close();

// 5) Save evidence copies of export logs/reports and verify APK signature/manifest.
if (dataDir) {
  const projDir = resolve(dataDir, 'projects', `${projectId}.triadia`);
  const winDir = resolve(projDir, 'exports/windows', winRes.buildName);
  const andDir = resolve(projDir, 'exports/android', andRes.buildName);
  const copies = [
    [resolve(winDir, 'export.log'), 'export-windows.log'],
    [resolve(winDir, 'LICENCE-REPORT.txt'), 'licence-report-windows.txt'],
    [resolve(winDir, 'build-size-report.json'), 'build-size-windows.json'],
    [resolve(winDir, 'build-size-report.txt'), 'build-size-windows.txt'],
    [resolve(winDir, 'export-report.json'), 'export-report-windows.json'],
    [resolve(andDir, 'export.log'), 'export-android.log'],
    [resolve(andDir, 'LICENCE-REPORT.txt'), 'licence-report-android.txt'],
    [resolve(andDir, 'TEST-SIGNED.txt'), 'TEST-SIGNED.txt'],
    [resolve(andDir, 'build-size-report.json'), 'build-size-android.json'],
    [resolve(andDir, 'build-size-report.txt'), 'build-size-android.txt'],
    [resolve(andDir, 'export-report.json'), 'export-report-android.json']
  ];
  for (const [from, to] of copies) {
    if (existsSync(from)) copyFileSync(from, resolve(outDir, to));
  }
  const apk = resolve(andDir, `${andRes.buildName}-test.apk`);
  const jdk = process.env.JAVA_HOME || `${process.env.HOME}/.cache/triadia/android-toolchain/jdk17`;
  const sdk = process.env.TRIADIA_ANDROID_SDK || process.env.ANDROID_HOME || `${process.env.HOME}/.cache/triadia/android-toolchain/sdk`;
  const buildTools = resolve(sdk, 'build-tools/36.1.0');
  const env = { ...process.env, JAVA_HOME: jdk, PATH: `${jdk}/bin:${buildTools}:${process.env.PATH || ''}` };
  const verify1 = spawnSync(resolve(buildTools, 'apksigner'), ['verify', '--verbose', '--print-certs', apk], { encoding: 'utf8', env });
  const verify2 = spawnSync(resolve(buildTools, 'aapt2'), ['dump', 'badging', apk], { encoding: 'utf8', env });
  const verifyLog = [
    `APK: ${apk} (${readFileSync(apk).length} bytes)`,
    `--- apksigner verify exit=${verify1.status} ---`, verify1.stdout || '', verify1.stderr || '',
    `--- aapt2 dump badging exit=${verify2.status} ---`,
    (verify2.stdout || '').split('\n').filter((l) => /^(package:|sdkVersion:|targetSdkVersion:|application-label:|launchable-activity:|uses-feature:)/.test(l)).join('\n'),
    verify2.stderr || ''
  ].join('\n');
  writeFileSync(resolve(outDir, 'apk-verify.log'), verifyLog + '\n');
  flow.push(`apk verify apksigner=${verify1.status} aapt2=${verify2.status}`);
}

// 6) Real Godot Play screenshots fa/en for the screenshot pack.
if (dataDir) {
  const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
  const capScript = resolve(process.cwd(), 'scripts/godot-capture.gd');
  const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
  flow.push(`Godot import for Play pack exit=${imp.status}`);
  for (const lang of ['fa', 'en']) {
    const outPng = resolve(outDir, `pack-godot-play-${lang}.png`);
    const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--script', capScript, '--', outPng, '0'], { encoding: 'utf8', timeout: 90000 });
    flow.push(`Play pack ${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0}`);
  }
}

// 7) Agent path: preview/commit export settings via Command Bus (Diff + Undo), export job never mutates IR.
const agentPre = (await api(`/api/projects/${projectId}`)).data;
const exp = agentPre.project.settings.export;
const nextExport = {
  windows: { ...exp.windows, name: 'slice-agent', version: '0.2.0' },
  android: { ...exp.android, name: 'slice-agent', version: '0.2.0' }
};
const cmds = [{ type: 'setExportSettings', export: nextExport }];
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: cmds });
agentLog.push(`preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const cm = await post(`/api/projects/${projectId}/commands`, { commands: cmds, confirmed: true, actor: { kind: 'agent', tool: 'export_build', tokenCost: 15 } });
const hashAfterAgentCommit = cm.data?.hash;
agentLog.push(`commit status ${cm.status} actor=${cm.data?.outcome?.audit?.actorKind} tool=${cm.data?.outcome?.audit?.tool} cost=${cm.data?.outcome?.audit?.tokenCost} commands=${JSON.stringify(cm.data?.outcome?.audit?.commandKinds)}`);
const jobUnconfirmed = await post(`/api/projects/${projectId}/export/start`, { target: 'windows', actor: { kind: 'agent', tool: 'export_build', tokenCost: 40 } });
agentLog.push(`agent export without confirmation HTTP ${jobUnconfirmed.status} code=${jobUnconfirmed.data?.error?.code}`);
const jobStart = await post(`/api/projects/${projectId}/export/start`, { target: 'windows', confirmed: true, actor: { kind: 'agent', tool: 'export_build', tokenCost: 40 } });
agentLog.push(`agent export confirmed start HTTP ${jobStart.status} target=windows job=${jobStart.data?.job?.jobId?.slice(0, 8)}`);
let asnap = null;
for (let i = 0; i < 300; i++) {
  await sleep(500);
  const r = await api(`/api/projects/${projectId}/export/status`);
  asnap = r.data.job;
  if (asnap && asnap.status !== 'running') break;
}
agentLog.push(`agent export result status=${asnap?.status} artifact=${asnap?.result?.artifactPath?.split('/').slice(-2).join('/')} hashUnchangedByExport=${(await api(`/api/projects/${projectId}`)).data.hash === hashAfterAgentCommit}`);
const undo = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo restored exact pre-agent hash: ${undo.data?.hash === agentPre.hash}`);
flow.push(`agent path undo exact hash: ${undo.data?.hash === agentPre.hash}`);

writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
writeFileSync(resolve(outDir, 'console.log'), `editor page/console errors: ${consoleErrors.length}\n${consoleErrors.join('\n')}\n`);
for (const [from, to] of [
  ['pack-editor-fa', 'stage-09-editor-fa.png'],
  ['pack-editor-en', 'stage-09-editor-en.png'],
  ['pack-godot-play-fa', 'stage-09-godot-play-fa.png'],
  ['pack-godot-play-en', 'stage-09-godot-play-en.png'],
  ['export-settings-fa', 'stage-09-export-settings-fa.png'],
  ['export-settings-en', 'stage-09-export-settings-en.png'],
  ['export-windows-fa', 'stage-09-windows-export-fa.png'],
  ['export-windows-en', 'stage-09-windows-export-en.png'],
  ['export-android-fa', 'stage-09-android-export-fa.png'],
  ['export-android-en', 'stage-09-android-export-en.png']
]) {
  const fromPath = resolve(outDir, `${from}.png`);
  if (existsSync(fromPath)) copyFileSync(fromPath, resolve(process.cwd(), 'screenshots', to));
}
console.log(flow.join('\n'));
console.log(perf.join('\n'));
console.log(agentLog.join('\n'));
