import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43121';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s17';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-17');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [], godotLog = [];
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
  writeFileSync(resolve(outDir, 'godot-runtime.log'), godotLog.join('\n') + '\n');
}

const lib = await get('/api/state/library');
writeFileSync(resolve(outDir, 'state-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`state library: kinds=${lib.data.variableKinds.join('/')} widgets=${lib.data.widgetKinds.join('/')} anchors=${lib.data.anchors.length} defaultMenus=${lib.data.defaultMenus.screens.length} screens`);

const created = await post('/api/projects', { nameFa: 'رابط و وضعیت', nameEn: 'State UI', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
const nodesBefore = JSON.stringify(initial.project.scenes[0].nodes);
const playerId = initial.project.scenes[0].nodes.find((n) => n.kind === 'character').id;
const firstNode = initial.project.scenes[0].nodes[0].id;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}; player ${playerId.slice(0, 8)}`);

const variable = (id, name, kind, def, extra = {}) => ({
  id, name, kind, default: def, scope: 'global', saveable: true, watched: true, ...extra
});
const widgets = [
  { id: 'w-coins', kind: 'counter', variable: 'coins', labelFa: 'سکه‌ها', labelEn: 'Coins', anchor: 'top_right', x: -210, y: 16, width: 190, height: 44, color: '#ffd166', max: 100, icon: '★', visible: true },
  { id: 'w-name', kind: 'text', variable: 'player_name', labelFa: 'بازیکن', labelEn: 'Player', anchor: 'bottom_left', x: 16, y: -72, width: 240, height: 40, color: '#ffffff', max: 100, icon: '', visible: true },
  { id: 'w-bar', kind: 'bar', variable: 'coins', labelFa: 'پیشرفت', labelEn: 'Progress', anchor: 'bottom_center', x: -160, y: -84, width: 320, height: 48, color: '#4fb8ea', max: 20, icon: '', visible: true },
  { id: 'w-map', kind: 'minimap_stub', variable: '', labelFa: 'نقشهٔ کوچک', labelEn: 'Minimap stub', anchor: 'top_left', x: 16, y: 130, width: 140, height: 100, color: '#223344', max: 100, icon: '', visible: true }
];
const menus = JSON.parse(JSON.stringify(lib.data.defaultMenus));
menus.showMainOnStart = true;
menus.resumeCountdownSecs = 1.0;
const saveCfg = { enabled: true, autosave: true, autosaveIntervalSecs: 30, slots: 3, saveableEntities: [playerId], formatVersion: 1 };
const setupCmds = [
  { type: 'addVariable', variable: variable('v-coins', 'coins', 'number', 5) },
  { type: 'addVariable', variable: variable('v-name', 'player_name', 'text', 'Amin') },
  { type: 'addVariable', variable: variable('v-mastered', 'mastered', 'bool', false, { watched: false }) },
  { type: 'setHudConfig', hud: { widgets } },
  { type: 'setMenus', menus },
  { type: 'setSaveConfig', save: saveCfg }
];
const preview = await post(`/api/projects/${projectId}/commands/preview`, { commands: setupCmds });
flow.push(`state setup preview: status=${preview.status} changed=${preview.data?.preview?.diff?.changed} summaryFa="${preview.data?.preview?.diff?.summaryFa}"`);
const setup = await post(`/api/projects/${projectId}/commands`, { commands: setupCmds, confirmed: true, actor: { kind: 'user' } });
const hash1 = setup.data.hash;
flow.push(`state setup committed: hash ${initial.hash.slice(0, 8)}->${hash1.slice(0, 8)}; scene nodes identical=${JSON.stringify(setup.data.outcome.project.scenes[0].nodes) === nodesBefore}; variables=3 widgets=4 menus=5 screens saveSlots=3 saveable=1`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, acceptDownloads: true });
let page = await context.newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
let expected409 = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 422')) { expected409 += 1; return; }
  consoleErrors.push(`console: ${m.text()}`);
});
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
    buttons[target === 'fa' ? 0 : 1]?.click();
  }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
  await page.waitForTimeout(280);
}
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
const getHash = async () => (await getProject()).hash;
async function waitUntil(fn, label, tries = 120, ms = 100) {
  for (let i = 0; i < tries; i++) {
    if (await fn()) return true;
    await sleep(ms);
  }
  throw new Error(`timeout waiting for ${label}`);
}
async function openPanel(lang = 'fa', tabIndex = 11) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(420);
  await page.locator('.rail-tools .rail-btn').nth(tabIndex).click();
  await page.waitForTimeout(650);
}

// UI state panel fa/en: variables, HUD preview, menus, save.
await openPanel('fa', 11);
await page.waitForSelector('[data-state-panel]', { timeout: 9000 });
await shot('state-panel-fa');
await switchLang('en');
await shot('state-panel-en');
await switchLang('fa');
// Aspect ratio previews.
await page.locator('[data-aspect="tall"]').evaluate((el) => el.click());
await page.waitForTimeout(300);
await shot('state-hud-preview-tall-fa');
await page.locator('[data-aspect="classic"]').evaluate((el) => el.click());
await page.waitForTimeout(250);
await shot('state-hud-preview-classic-fa');
await page.locator('[data-aspect="wide"]').evaluate((el) => el.click());

// HUD edit through UI: move coins widget x, verify, undo exact.
const beforeHudEdit = await getHash();
const xInput = page.locator('[data-hud-widget="w-coins"] .row-grid input[type="number"]').first();
await xInput.evaluate((el) => { el.value = '-245'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.stateUi.hud.widgets.find((w) => w.id === 'w-coins').x === -245, 'UI HUD widget x edit');
flow.push('UI HUD builder: coins widget x edited -210 -> -245 through form');
await page.waitForTimeout(300);
await shot('state-hud-edited-fa');
await page.locator('.top-center .icon-btn.big').nth(0).evaluate((el) => el.click());
await waitUntil(async () => (await getHash()) === beforeHudEdit, 'undo HUD edit exact');
flow.push(`UI undo HUD edit exact=true x=${(await getProject()).project.stateUi.hud.widgets.find((w) => w.id === 'w-coins').x}`);

// Menus section screenshots + edit title + undo.
await page.locator('[data-state-menus]').scrollIntoViewIfNeeded();
await page.waitForTimeout(300);
await shot('state-menus-fa');
await switchLang('en');
await shot('state-menus-en');
await switchLang('fa');
const beforeTitleEdit = await getHash();
const mainTitle = page.locator('[data-menu-screen="main"] input[type="text"]').first();
await mainTitle.evaluate((el) => { el.value = 'ماجراجویی سکه'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.stateUi.menus.screens.find((s) => s.kind === 'main').titleFa === 'ماجراجویی سکه', 'UI menu title edit');
flow.push('UI menu editor: main title edited to «ماجراجویی سکه»');
await page.locator('.top-center .icon-btn.big').nth(0).evaluate((el) => el.click());
await waitUntil(async () => (await getHash()) === beforeTitleEdit, 'undo title edit exact');
flow.push('UI undo menu title edit exact=true');

// Save config section screenshot + edit slots + undo.
await page.locator('[data-state-save]').scrollIntoViewIfNeeded();
await page.waitForTimeout(250);
await shot('state-save-fa');
const beforeSlots = await getHash();
const slotInput = page.locator('[data-state-save] input[type="number"]').nth(1);
await slotInput.evaluate((el) => { el.value = '4'; el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => (await getProject()).project.stateUi.save.slots === 4, 'UI save slots 4');
flow.push('UI save config: slots edited 3->4');
await page.locator('.top-center .icon-btn.big').nth(0).evaluate((el) => el.click());
await waitUntil(async () => (await getHash()) === beforeSlots, 'undo slots exact');

// Inspector watch shows watched variables.
await page.locator('.rail-tools .rail-btn').nth(0).evaluate((el) => el.click());
await page.waitForSelector('[data-inspector-watch]', { timeout: 6000 });
const watchText = await page.locator('[data-inspector-watch]').innerText();
flow.push(`inspector watch shows watched variables: ${watchText.replace(/\s+/g, ' ').slice(0, 120)}`);
await shot('state-inspector-watch-fa');
await switchLang('en');
await shot('state-inspector-watch-en');
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected409=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/422 challenges: ${expected409}\n`);
saveLogs();

// Agent path: variable, HUD bind, menus build, save config, save roundtrip tool; confirmations + audits + undo exact.
const preAgent = await getProject();
const preHash = preAgent.hash;
const extraVar = variable('v-agent', 'agent_score', 'number', 3, { watched: false });
const pvVar = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'addVariable', variable: extraVar }] });
agentLog.push(`variable preview status ${pvVar.status}: fa="${pvVar.data?.preview?.diff?.summaryFa}" en="${pvVar.data?.preview?.diff?.summaryEn}"`);
const unVar = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'addVariable', variable: extraVar }], actor: { kind: 'agent', tool: 'state_create_variable', tokenCost: 8 } });
agentLog.push(`agent unconfirmed state_create_variable status ${unVar.status}: ${unVar.data?.error?.code} fa="${unVar.data?.error?.messageFa}" en="${unVar.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preHash}`);
const okVar = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'addVariable', variable: extraVar }], confirmed: true, actor: { kind: 'agent', tool: 'state_create_variable', tokenCost: 8 } });
agentLog.push(`agent confirmed state_create_variable status ${okVar.status}: audit actor=${okVar.data?.outcome?.audit?.actorKind} tool=${okVar.data?.outcome?.audit?.tool} cost=${okVar.data?.outcome?.audit?.tokenCost}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo variable exact=${un1.data?.hash === preHash}`);

const agentWidgets = { widgets: [...widgets, { id: 'w-agent', kind: 'text', variable: 'coins', labelFa: 'امتیاز', labelEn: 'Score', anchor: 'top_center', x: -80, y: 14, width: 160, height: 38, color: '#ffffff', max: 100, icon: '', visible: true }] };
const pvHud = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setHudConfig', hud: agentWidgets }] });
agentLog.push(`HUD preview status ${pvHud.status}: fa="${pvHud.data?.preview?.diff?.summaryFa}" en="${pvHud.data?.preview?.diff?.summaryEn}"`);
const unHud = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setHudConfig', hud: agentWidgets }], actor: { kind: 'agent', tool: 'state_bind_hud_widget', tokenCost: 10 } });
agentLog.push(`agent unconfirmed state_bind_hud_widget status ${unHud.status}: ${unHud.data?.error?.code} hash unchanged=${(await getHash()) === preHash}`);
const okHud = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setHudConfig', hud: agentWidgets }], confirmed: true, actor: { kind: 'agent', tool: 'state_bind_hud_widget', tokenCost: 10 } });
agentLog.push(`agent confirmed state_bind_hud_widget status ${okHud.status}: audit tool=${okHud.data?.outcome?.audit?.tool} cost=${okHud.data?.outcome?.audit?.tokenCost}`);
const un2 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo HUD exact=${un2.data?.hash === preHash}`);

const agentMenus = JSON.parse(JSON.stringify(menus));
agentMenus.resumeCountdownSecs = 2.0;
const pvMenus = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setMenus', menus: agentMenus }] });
agentLog.push(`menus preview status ${pvMenus.status}: fa="${pvMenus.data?.preview?.diff?.summaryFa}" en="${pvMenus.data?.preview?.diff?.summaryEn}"`);
const unMenus = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setMenus', menus: agentMenus }], actor: { kind: 'agent', tool: 'state_build_menus', tokenCost: 12 } });
agentLog.push(`agent unconfirmed state_build_menus status ${unMenus.status}: ${unMenus.data?.error?.code} hash unchanged=${(await getHash()) === preHash}`);
const okMenus = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setMenus', menus: agentMenus }], confirmed: true, actor: { kind: 'agent', tool: 'state_build_menus', tokenCost: 12 } });
agentLog.push(`agent confirmed state_build_menus status ${okMenus.status}: audit tool=${okMenus.data?.outcome?.audit?.tool} cost=${okMenus.data?.outcome?.audit?.tokenCost}`);
const un3 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo menus exact=${un3.data?.hash === preHash}`);

const agentSave = { ...saveCfg, slots: 4, autosaveIntervalSecs: 20 };
const unSave = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setSaveConfig', save: agentSave }], actor: { kind: 'agent', tool: 'state_configure_save', tokenCost: 8 } });
agentLog.push(`agent unconfirmed state_configure_save status ${unSave.status}: ${unSave.data?.error?.code} hash unchanged=${(await getHash()) === preHash}`);
const okSave = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setSaveConfig', save: agentSave }], confirmed: true, actor: { kind: 'agent', tool: 'state_configure_save', tokenCost: 8 } });
agentLog.push(`agent confirmed state_configure_save status ${okSave.status}: audit tool=${okSave.data?.outcome?.audit?.tool} cost=${okSave.data?.outcome?.audit?.tokenCost}`);
const un4 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo save config exact=${un4.data?.hash === preHash}`);
const rt = await post(`/api/projects/${projectId}/state/save-roundtrip`, {});
agentLog.push(`state_test_save_roundtrip status ${rt.status}: ok=${rt.data?.ok} equal=${rt.data?.equal} corruptRejected=${rt.data?.corruptRejected} newerRejected=${rt.data?.newerRejected} vars=${rt.data?.variableCount} entities=${rt.data?.entityCount}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'state_build_menus')}`);
saveLogs();

// Audit modal screenshots fa/en.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(450);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('state-agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('state-agent-audit-en');
await page.locator('.modal-actions .primary').click();
await browser.close();

// Real Godot: codegen, headless save/settings/menu/HUD runtime test, exported Linux build screenshots fa/en.
const cg = await post(`/api/projects/${projectId}/codegen`, {});
if (cg.status !== 200) throw new Error(`codegen failed ${JSON.stringify(cg.data)}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const saveTest = spawnSync(GODOT, ['--headless', '--path', genDir, '--script', resolve(process.cwd(), 'scripts/godot-save-test.gd'), '--', '--start-game=1'], {
  encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(outDir, 'tmp-user-save') }
});
const stText = `${saveTest.stdout || ''}${saveTest.stderr || ''}`;
writeFileSync(resolve(outDir, 'save-test.log'), stText + `\nexit=${saveTest.status}\n`);
const rtLine = stText.split('\n').find((l) => l.includes('TRIADIA_SAVE_ROUNDTRIP:')) || '';
const corruptLine = stText.split('\n').find((l) => l.includes('TRIADIA_SAVE_CORRUPT:')) || '';
const newerLine = stText.split('\n').find((l) => l.includes('TRIADIA_SAVE_NEWER:')) || '';
const migrateLine = stText.split('\n').find((l) => l.includes('TRIADIA_SAVE_MIGRATE:')) || '';
const settingsLine = stText.split('\n').find((l) => l.includes('TRIADIA_SETTINGS_PERSIST:')) || '';
const hudLine = stText.split('\n').find((l) => l.includes('TRIADIA_HUD_WIDGETS:')) || '';
const pauseLine = stText.split('\n').find((l) => l.includes('TRIADIA_MENU_PAUSE:')) || '';
const resumeLine = stText.split('\n').find((l) => l.includes('TRIADIA_MENU_RESUME:')) || '';
godotLog.push(`headless save test exit=${saveTest.status} errors=${/SCRIPT ERROR|FAIL/.test(stText)}`);
for (const l of [rtLine, corruptLine, newerLine, migrateLine, settingsLine, hudLine, pauseLine, resumeLine]) if (l) godotLog.push(l.trim());
flow.push(`real Godot headless save/HUD/menu test: exit=${saveTest.status} roundtripExact=${rtLine.includes('exact=true')} corruptRecovered=${corruptLine.includes('ok=false:code=SAVE_CORRUPT')} newerRejected=${newerLine.includes('SAVE_TOO_NEW')} legacyMigrated=${migrateLine.includes('ok=true')} settingsSeparate=${settingsLine.includes('survivesSaveDelete=true')} hudWidgets4=${hudLine.endsWith(':4')} pausePaused=${pauseLine.includes('treePaused=true')}`);
saveLogs();

// Build a real Linux export of the generated project and capture menus/HUD with --write-movie frames.
const exportExe = resolve(outDir, 'linux-export.x86_64');
const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${exportExe}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exportExe], { encoding: 'utf8', timeout: 120000 });
writeFileSync(resolve(outDir, 'export-linux.log'), `${ex.stdout || ''}${ex.stderr || ''}\nexit=${ex.status}\n`);
if (ex.status !== 0 || !existsSync(exportExe)) {
  flow.push(`Linux export failed exit=${ex.status}`);
  saveLogs();
  throw new Error('Linux export failed');
}
flow.push(`real Godot 4.8 Linux exported build: ${readFileSync(exportExe).length} bytes`);
const captures = [
  ['menu-main-fa', 'fa', ['--open-menu=main']],
  ['menu-main-en', 'en', ['--open-menu=main']],
  ['menu-pause-fa', 'fa', ['--open-menu=pause', '--menu-demo-save=1']],
  ['menu-pause-en', 'en', ['--open-menu=pause', '--menu-demo-save=1']],
  ['menu-win-fa', 'fa', ['--open-menu=win']],
  ['menu-win-en', 'en', ['--open-menu=win']],
  ['hud-fa', 'fa', ['--start-game=1']],
  ['hud-en', 'en', ['--start-game=1']]
];
for (const [name, lang, args] of captures) {
  const t0 = performance.now();
  const prefix = resolve(outDir, `frame-${name}.png`);
  const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', exportExe, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '2', '--quit-after', '4', '--', ...args], {
    encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(outDir, `tmp-user-${name}`) }
  });
  const logText = `${res.stdout || ''}${res.stderr || ''}`;
  writeFileSync(resolve(outDir, `export-${name}.log`), logText + `\nexit=${res.status}\n`);
  const frames = readdirSync(outDir).filter((f) => f.startsWith(`frame-${name}`) && f.endsWith('.png')).sort();
  if (frames.length) copyFileSync(resolve(outDir, frames[frames.length - 1]), resolve(outDir, `state-${name}.png`));
  for (const f of frames) { try { rmSync(resolve(outDir, f)); } catch {} }
  try { rmSync(resolve(outDir, `frame-${name}.wav`)); } catch {}
  const markers = logText.split('\n').filter((l) => l.startsWith('TRIADIA_MENU') || l.includes('TRIADIA_SAVE') || l.includes('TRIADIA_SETTINGS_READY') || l.startsWith('TRIADIA_LOCALE')).map((l) => l.trim());
  godotLog.push(`export ${name}: exit=${res.status} errors=${/ERROR|SCRIPT ERROR/.test(logText)} bytes=${existsSync(resolve(outDir, `state-${name}.png`)) ? readFileSync(resolve(outDir, `state-${name}.png`)).length : 0} markers=${markers.join(' ; ')}`);
  flow.push(`exported Linux ${name}: exit=${res.status} errors=${/ERROR|SCRIPT ERROR/.test(logText)} markers=${markers.length}`);
  perf.push(`exported Linux capture ${name}: ${Math.round(performance.now() - t0)} ms`);
  saveLogs();
}
try { rmSync(exportExe); } catch {}
try { rmSync(resolve(genDir, 'export_presets.cfg')); } catch {}

// Copy screenshots to repo index.
const wanted = [
  'state-panel-fa', 'state-panel-en', 'state-hud-preview-tall-fa', 'state-hud-preview-classic-fa',
  'state-hud-edited-fa', 'state-menus-fa', 'state-menus-en', 'state-save-fa',
  'state-inspector-watch-fa', 'state-inspector-watch-en', 'state-agent-audit-fa', 'state-agent-audit-en',
  'state-menu-main-fa', 'state-menu-main-en', 'state-menu-pause-fa', 'state-menu-pause-en',
  'state-menu-win-fa', 'state-menu-win-en', 'state-hud-fa', 'state-hud-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-17-${name.replace('state-', '')}.png`));
}
saveLogs();
console.log('STAGE17 CAPTURE OK');
console.log(flow.slice(-10).join('\n'));
console.log(agentLog.join('\n'));
console.log(godotLog.join('\n'));
