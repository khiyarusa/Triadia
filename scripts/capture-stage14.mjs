import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync, existsSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43118';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s14';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-14');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [], fpsLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);

function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'fps.log'), fpsLog.join('\n') + '\n');
}

// Snapshot real presets + device suggestion for evidence.
const presetsSnap = await get('/api/graphics/presets');
writeFileSync(resolve(outDir, 'presets.json'), JSON.stringify(presetsSnap.data, null, 2) + '\n');
const device = presetsSnap.data.device;
const suggestion = presetsSnap.data.suggestion;
flow.push(`real device detected: ${device.cpuCores} cores, ${device.ramMb} MB RAM, gpu=${device.gpuRenderer} (${device.gpuClass}) -> suggested ${suggestion.suggested}`);

// Project 1: UI + budget + agent flow.
const created = await post('/api/projects', { nameFa: 'کیفیت گرافیک', nameEn: 'Graphics quality', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
const initial = (await get(`/api/projects/${projectId}`)).data;
const initialScene = JSON.stringify(initial.project.scenes[0]);
flow.push(`created slice project ${projectId} scene ${sceneId}, balanced default hash ${initial.hash.slice(0, 12)}`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
const consoleErrors = [];
let expected409 = 0;
page.setDefaultTimeout(60000);
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409')) { expected409 += 1; return; }
  consoleErrors.push(`console: ${m.text()}`);
});

async function jsClick(selector, nth = 0) {
  await page.locator(selector).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(160);
}
async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(260);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.evaluate((target) => {
    const buttons = document.querySelectorAll('.top-actions .lang button');
    const btn = buttons[target === 'fa' ? 0 : 1];
    if (btn) btn.click();
  }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
  await page.waitForTimeout(260);
}
const getHash = async () => (await get(`/api/projects/${projectId}`)).data.hash;
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
async function waitUntil(fn, label, tries = 100, ms = 100) {
  for (let i = 0; i < tries; i++) {
    if (await fn()) return true;
    await sleep(ms);
  }
  throw new Error(`timeout waiting for ${label}`);
}
async function openGraphics(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(450);
  if ((await page.locator('[data-graphics-panel]').count()) === 0) {
    await page.locator('.rail-tools .rail-btn').nth(7).click();
  }
  await page.waitForSelector('[data-graphics-panel]', { timeout: 8000 });
  await page.waitForTimeout(700);
}

await openGraphics('fa');
if ((await page.locator('[data-graphics-suggestion]').count()) > 0) {
  flow.push('UI device suggestion banner visible on first run (real moz1 weak suggestion)');
}
await shot('graphics-panel-fa');
await switchLang('en');
await shot('graphics-panel-en');
await switchLang('fa');

// Accept the on-device suggestion through the UI.
const hashBeforeSuggest = await getHash();
if ((await page.locator('[data-graphics-suggest-apply]').count()) > 0) {
  await jsClick('[data-graphics-suggest-apply]');
  await waitUntil(async () => (await getHash()) !== hashBeforeSuggest, 'suggestion preset apply');
  const p = await getProject();
  flow.push(`UI applied suggested preset -> ${p.project.settings.preset}; scene IR identical=${JSON.stringify(p.project.scenes[0]) === initialScene}`);
  await page.waitForTimeout(500);
}
await shot('graphics-weak-applied-fa');

// Same scene editor screenshots for weak / balanced / ultra.
for (const preset of ['weak', 'balanced', 'ultra']) {
  await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset }], confirmed: true, actor: { kind: 'user' } });
  await openGraphics('fa');
  await page.waitForTimeout(500);
  await shot(`graphics-editor-${preset}-fa`);
}
await openGraphics('en');
await page.waitForTimeout(450);
await shot('graphics-editor-ultra-en');

// Back to weak for advanced/budget steps.
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
await openGraphics('fa');
await jsClick('[data-graphics-advanced-toggle]');
await page.waitForSelector('[data-adv="renderScale"]', { timeout: 5000 });
await shot('graphics-advanced-fa');
await switchLang('en');
await shot('graphics-advanced-en');
await switchLang('fa');

// Edit one hidden advanced knob through the UI.
const hashBeforeAdv = await getHash();
const input = page.locator('[data-adv="renderScale"]');
await input.evaluate((el) => { el.value = '0.7'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.settings.advanced.renderScale === 0.7, 'advanced renderScale 0.7');
await page.waitForTimeout(500);
flow.push(`UI advanced renderScale=0.7 saved; custom badge=${(await page.locator('[data-graphics-budget] .badge, .g-section .badge').count()) > 0}; scene IR identical=${JSON.stringify((await getProject()).project.scenes[0]) === initialScene}; hash ${hashBeforeAdv.slice(0,8)}->${(await getHash()).slice(0,8)}`);
await shot('graphics-custom-fa');

// Switch preset while custom: modal asks keep-or-reset, keep custom knobs.
await jsClick('[data-graphics-preset="balanced"]');
await page.waitForSelector('[data-graphics-switch-modal]', { timeout: 5000 });
await shot('graphics-switch-custom-fa');
await jsClick('[data-graphics-keep]');
await waitUntil(async () => (await getProject()).project.settings.preset === 'balanced', 'keep custom preset switch');
const keptP = await getProject();
flow.push(`UI keep-or-reset modal: switched balanced keeping custom renderScale=${keptP.project.settings.advanced.renderScale}; scene IR identical=${JSON.stringify(keptP.project.scenes[0]) === initialScene}`);
await page.waitForTimeout(400);
// Reset to preset defaults.
await jsClick('[data-graphics-reset]');
await waitUntil(async () => (await getProject()).project.settings.advanced.renderScale === 1, 'reset advanced');
flow.push(`UI reset-to-preset restored advanced defaults (renderScale=1, aaMode=${(await getProject()).project.settings.advanced.aaMode})`);
await page.waitForTimeout(300);
await shot('graphics-reset-fa');

// Build an over-budget weak scene through the Command Bus.
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
const nodeCmds = [];
for (let i = 0; i < 4; i++) {
  nodeCmds.push({ type: 'createNode', sceneId, node: { id: `s14-light-${i}`, parentId: null, name: `Extra light ${i}`, transform: { position: [i, 3, 0], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }, kind: 'light', components: [{ type: 'light', lightType: 'omni', color: [1, 0.8, 0.6], intensity: 1.0, range: 8, shadows: true, direction: [0, 0, 0] }], visible: true, locked: false, tags: [] } });
}
nodeCmds.push({ type: 'createNode', sceneId, node: { id: 's14-dust', parentId: null, name: 'Dust storm', transform: { position: [0, 2, 0], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }, kind: 'prop', components: [{ type: 'particle', amount: 251, lifetime: 1.2, color: [1, 0.9, 0.7], emitting: true }], visible: true, locked: false, tags: [] } });
const stress = await post(`/api/projects/${projectId}/commands`, { commands: nodeCmds, confirmed: true, actor: { kind: 'user' } });
const hashOver = stress.data.hash;
flow.push(`stress scene committed via Command Bus: 4 extra shadow lights + 251 particles; hash ${hashOver.slice(0, 12)}`);
await openGraphics('fa');
await page.waitForTimeout(900);
if ((await page.locator('[data-graphics-issue]').count()) === 0) {
  await jsClick('[data-graphics-budget] button', 0);
}
await page.waitForSelector('[data-graphics-issue]', { timeout: 10000 });
const issueCodes = await page.locator('[data-graphics-issue]').evaluateAll((els) => els.map((e) => e.getAttribute('data-graphics-issue')));
flow.push(`UI budget panel shows over-budget issues: ${issueCodes.join(', ')}`);
await shot('graphics-budget-over-fa');
await switchLang('en');
await shot('graphics-budget-over-en');
await switchLang('fa');

// Preview all optimization fixes as Diff, then apply via UI and undo exact.
await jsClick('[data-graphics-preview-all]');
await page.waitForSelector('[data-graphics-preview]', { timeout: 7000 });
const previewText = await page.locator('[data-graphics-preview]').innerText();
flow.push(`UI optimization preview Diff: ${previewText.replace(/\s+/g, ' ').slice(0, 180)}`);
await shot('graphics-optimize-preview-fa');
await jsClick('[data-graphics-apply]');
await waitUntil(async () => (await getHash()) !== hashOver, 'optimization applied');
const appliedHash = await getHash();
const afterOpt = await getProject();
flow.push(`UI applied optimization: hash ${hashOver.slice(0, 8)}->${appliedHash.slice(0, 8)}; scene now has ${afterOpt.project.scenes[0].nodes.filter(n => n.id.startsWith('s14-') && !n.visible).length} hidden extra light(s); particles=${afterOpt.project.scenes[0].nodes.find(n => n.id === 's14-dust')?.components[0]?.amount}`);
await page.waitForTimeout(500);
await shot('graphics-optimized-fa');
await jsClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashOver, 'undo optimization exact');
flow.push('UI undo restored exact pre-optimization hash');
await page.waitForTimeout(300);

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected409=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409 confirmation challenges: ${expected409}\n`);
saveLogs();

// Agent path: preset preview/confirmation/audit/undo, then optimize tool confirmation/audit/undo.
const preAgent = await getProject();
const preHash = preAgent.hash;
const previewPreset = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setPreset', preset: 'balanced' }] });
agentLog.push(`setPreset preview status ${previewPreset.status}: fa="${previewPreset.data?.preview?.diff?.summaryFa}" en="${previewPreset.data?.preview?.diff?.summaryEn}"`);
const agentUn = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setPreset', preset: 'balanced' }],
  actor: { kind: 'agent', tool: 'graphics_set_preset', tokenCost: 8 }
});
agentLog.push(`agent unconfirmed setPreset status ${agentUn.status}: ${agentUn.data?.error?.code} fa="${agentUn.data?.error?.messageFa}" en="${agentUn.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preHash}`);
const agentPreset = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setPreset', preset: 'balanced' }],
  confirmed: true,
  actor: { kind: 'agent', tool: 'graphics_set_preset', tokenCost: 8 }
});
agentLog.push(`agent confirmed setPreset status ${agentPreset.status}: hash ${preHash.slice(0, 12)} -> ${String(agentPreset.data?.hash).slice(0, 12)} audit actor=${agentPreset.data?.outcome?.audit?.actorKind} tool=${agentPreset.data?.outcome?.audit?.tool} cost=${agentPreset.data?.outcome?.audit?.tokenCost}`);
const unPreset = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo preset status ${unPreset.status}: restored exact=${unPreset.data?.hash === preHash}`);

// Back to weak (hashOver) and ensure optimize has fixes.
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
const preOpt = await getProject();
const preOptHash = preOpt.hash;
const optPreview = await post(`/api/projects/${projectId}/graphics/optimize`, { sceneId });
agentLog.push(`optimize audit status ${optPreview.status}: issues=${optPreview.data?.audit?.issues?.map(i => i.code).join(',')} fixes=${optPreview.data?.commands?.length} previewDiff="${optPreview.data?.preview?.diff?.summaryFa}" / "${optPreview.data?.preview?.diff?.summaryEn}"`);
const optDenied = await post(`/api/projects/${projectId}/graphics/optimize/apply`, { sceneId, actor: { kind: 'agent', tool: 'graphics_optimize_budget', tokenCost: 14 } });
agentLog.push(`agent unconfirmed optimize status ${optDenied.status}: ${optDenied.data?.error?.code} fixCount=${optDenied.data?.error?.details?.fixCount} fa="${optDenied.data?.error?.messageFa}" en="${optDenied.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preOptHash}`);
const optApply = await post(`/api/projects/${projectId}/graphics/optimize/apply`, { sceneId, confirmed: true, actor: { kind: 'agent', tool: 'graphics_optimize_budget', tokenCost: 14 } });
agentLog.push(`agent confirmed optimize status ${optApply.status}: applied=${optApply.data?.applied?.length} audit actor=${optApply.data?.outcome?.audit?.actorKind} tool=${optApply.data?.outcome?.audit?.tool} cost=${optApply.data?.outcome?.audit?.tokenCost} hash ${preOptHash.slice(0, 12)} -> ${String(optApply.data?.hash).slice(0, 12)}`);
const auditAfter = await post(`/api/projects/${projectId}/graphics/audit`, { sceneId, targetPreset: 'weak' });
agentLog.push(`post-optimize audit issues=${auditAfter.data?.audit?.issues?.length} withinBudget=${auditAfter.data?.audit?.issues?.length === 0}`);
const unOpt = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo optimize status ${unOpt.status}: restored exact=${unOpt.data?.hash === preOptHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some(a => a.actorKind === 'agent' && a.tool === 'graphics_set_preset')} setPreset, ${hist.data?.audit?.some(a => a.actorKind === 'agent' && a.tool === 'graphics_optimize_budget')} optimize`);
saveLogs();

// Audit modal screenshots fa/en.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(500);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('graphics-agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('graphics-agent-audit-en');
await page.locator('.modal-actions .primary').click();
await browser.close();

// Project 2: same clean slice scene rendered by real Godot Play on weak / balanced / ultra.
const visual = await post('/api/projects', { nameFa: 'مقایسهٔ گرافیک', nameEn: 'Graphics comparison', template: 'slice' });
const visualId = visual.data.project.id;
const visualSceneId = visual.data.project.scenes[0].id;
const capScript = resolve(process.cwd(), 'scripts/godot-stage14-capture.gd');

for (const preset of ['weak', 'balanced', 'ultra']) {
  await post(`/api/projects/${visualId}/commands`, { commands: [{ type: 'setPreset', preset }], confirmed: true, actor: { kind: 'user' } });
  const t0 = performance.now();
  const cg = await post(`/api/projects/${visualId}/codegen`, {});
  if (cg.status !== 200) throw new Error(`codegen failed ${JSON.stringify(cg.data)}`);
  const genDir = resolve(dataDir, 'projects', `${visualId}.triadia/generated/godot`);
  if (preset === 'weak') spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
  const outPng = resolve(outDir, `graphics-play-${preset}-fa.png`);
  const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', 'fa', '--script', capScript, '--', outPng, '0'], { encoding: 'utf8', timeout: 120000 });
  const logText = `${res.stdout || ''}${res.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-${preset}-fa.log`), logText + `\nexit=${res.status}\n`);
  const perfLine = (logText.split('\n').find((l) => l.startsWith('TRIADIA_STAGE14_PERF:')) || '').trim();
  const capLine = (logText.split('\n').find((l) => l.startsWith('TRIADIA_CAPTURE:')) || '').trim();
  fpsLog.push(`${preset}/fa: ${perfLine || 'NO_PERF'} | ${capLine} | exit=${res.status} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`);
  flow.push(`Godot Play ${preset}/fa: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`);
  perf.push(`Godot Play ${preset}/fa codegen+capture wall: ${Math.round(performance.now() - t0)} ms`);
  saveLogs();
}

// Settings menu screenshots from the generated Godot game (fa + en), with live preset switch.
await post(`/api/projects/${visualId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${visualId}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${visualId}.triadia/generated/godot`);
for (const [name, lang, extra] of [
  ['graphics-settings-play-fa', 'fa', ['--open-settings']],
  ['graphics-settings-play-en', 'en', ['--open-settings', '--settings-switch-to=balanced']]
]) {
  const outPng = resolve(outDir, `${name}.png`);
  const t0 = performance.now();
  const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--script', capScript, '--', outPng, '0', ...extra], { encoding: 'utf8', timeout: 120000 });
  const logText = `${res.stdout || ''}${res.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-settings-${lang}.log`), logText + `\nexit=${res.status}\n`);
  const settingLines = logText.split('\n').filter((l) => l.startsWith('TRIADIA_SETTINGS') || l.startsWith('TRIADIA_DYN_RES')).map((l) => l.trim());
  fpsLog.push(`settings/${lang}: exit=${res.status} errors=${/ERROR|SCRIPT ERROR/.test(logText)} lines=${settingLines.join(' ; ')}`);
  flow.push(`Godot settings menu ${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} lines=${settingLines.length}`);
  perf.push(`Godot settings menu ${lang} capture wall: ${Math.round(performance.now() - t0)} ms`);
  saveLogs();
}

// Real exported Linux build from the generated project (Godot 4.8 template): settings menu fa/en.
{
  const genDir = resolve(dataDir, 'projects', `${visualId}.triadia/generated/godot`);
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'linux-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'linux-export.x86_64');
  const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 120000 });
  const exLog = `${ex.stdout || ''}${ex.stderr || ''}`;
  writeFileSync(resolve(outDir, 'export-linux.log'), exLog + `\nexit=${ex.status}\n`);
  if (ex.status === 0 && existsSync(exe)) {
    for (const [lang, extra] of [['fa', ['--open-settings']], ['en', ['--open-settings', '--settings-switch-to=balanced']]]) {
      const prefix = resolve(outDir, `export-frame-${lang}.png`);
      const t0 = performance.now();
      const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', exe, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '2', '--quit-after', '4', '--', ...extra], { encoding: 'utf8', timeout: 120000 });
      const logText = `${res.stdout || ''}${res.stderr || ''}`;
      writeFileSync(resolve(outDir, `export-settings-${lang}.log`), logText + `\nexit=${res.status}\n`);
      const basePrefix = prefix.replace(/\.png$/, '');
      const frames = readdirSync(outDir).filter((f) => f.startsWith(`export-frame-${lang}`) && f.endsWith('.png')).sort();
      if (frames.length) copyFileSync(resolve(outDir, frames[frames.length - 1]), resolve(outDir, `graphics-settings-export-${lang}.png`));
      for (const f of frames) { try { const { rmSync } = await import('node:fs'); rmSync(resolve(outDir, f)); } catch {} }
      try { const { rmSync } = await import('node:fs'); rmSync(resolve(outDir, `export-frame-${lang}.wav`)); } catch {}
      const settingLines = logText.split('\n').filter((l) => l.startsWith('TRIADIA_SETTINGS') || l.startsWith('TRIADIA_DYN_RES')).map((l) => l.trim());
      fpsLog.push(`exported-linux settings/${lang}: exit=${res.status} bytes=${existsSync(resolve(outDir, `graphics-settings-export-${lang}.png`)) ? readFileSync(resolve(outDir, `graphics-settings-export-${lang}.png`)).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)} lines=${settingLines.join(' ; ')}`);
      flow.push(`Exported Linux build settings menu ${lang}: exit=${res.status} exportBytes=${readFileSync(exe).length} lines=${settingLines.length}`);
      perf.push(`Exported Linux build settings ${lang} capture wall: ${Math.round(performance.now() - t0)} ms`);
      saveLogs();
    }
    try { const { rmSync } = await import('node:fs'); rmSync(exe); } catch {}
  } else {
    flow.push(`Exported Linux build failed: exit=${ex.status}`);
    saveLogs();
  }
}

// Copy a compact set of screenshots to screenshots/stage-14-*.png as repo evidence index.
const wanted = [
  'graphics-panel-fa', 'graphics-panel-en', 'graphics-advanced-fa', 'graphics-advanced-en',
  'graphics-custom-fa', 'graphics-switch-custom-fa', 'graphics-budget-over-fa', 'graphics-budget-over-en',
  'graphics-optimize-preview-fa', 'graphics-editor-weak-fa', 'graphics-editor-balanced-fa', 'graphics-editor-ultra-fa',
  'graphics-play-weak-fa', 'graphics-play-balanced-fa', 'graphics-play-ultra-fa',
  'graphics-settings-play-fa', 'graphics-settings-play-en', 'graphics-settings-export-fa', 'graphics-settings-export-en', 'graphics-agent-audit-fa', 'graphics-agent-audit-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-14-${name.replace('graphics-', '')}.png`));
}
saveLogs();
console.log('STAGE14 CAPTURE OK');
console.log(flow.slice(-10).join('\n'));
console.log(agentLog.join('\n'));
console.log(fpsLog.join('\n'));
