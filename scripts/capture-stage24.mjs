import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43126';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s24';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-24');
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

const lib = await get('/api/adventure/library');
writeFileSync(resolve(outDir, 'adventure-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`adventure library: template=${lib.data.templateId} v${lib.data.templateVersion} icons=${lib.data.icons.length} itemPresets=${lib.data.itemPresets.length} speeds=${lib.data.dialogueSpeeds.join('/')}`);

const created = await post('/api/projects', { nameFa: 'دهکده', nameEn: 'Adventure village', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
let expected409 = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400')) { expected409 += 1; return; }
  consoleErrors.push(`console: ${m.text()}`);
});
async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(220);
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
  await page.waitForTimeout(220);
}
async function domClick(sel, nth = 0) {
  await page.locator(sel).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(160);
}
const getProject = async () => (await get(`/api/projects/${projectId}`)).data;
const getHash = async () => (await getProject()).hash;
async function waitUntil(fn, label, tries = 160, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openAdventure(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-adventure-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'ماجراجویی' : 'Adventure';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-adventure-panel]', { timeout: 9000 });
  await page.waitForTimeout(220);
}
async function setInput(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, String(value));
  await page.waitForTimeout(180);
}

await openAdventure('fa');
await shot('adventure-panel-empty-fa');
await switchLang('en');
await shot('adventure-panel-empty-en');
await switchLang('fa');

// One-click village template through Command Bus; Undo removes cleanly.
const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await setInput('[data-adventure-seed]', 24);
await domClick('[data-adventure-create]');
await waitUntil(async () => Boolean((await getProject()).project.adventure?.templateId), 'adventure template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI adventure template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const ac = afterApply.project.adventure;
flow.push(`UI created adventure village: origin=${afterApply.project.templateOrigin} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} dialogues=${ac.dialogues.length} quests=${ac.quests.length} items=${ac.items.length} npcs=${ac.npcs.length} hudWidgets=${afterApply.project.stateUi.hud.widgets.length} menus=${afterApply.project.stateUi.menus.screens.length}`);
await page.waitForSelector('[data-adventure-template]', { timeout: 9000 });
await shot('adventure-template-fa');
await switchLang('en');
await shot('adventure-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo adventure template exact');
flow.push(`UI undo adventure template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo adventure template exact');
flow.push('UI redo adventure template restored exact post-template hash');

// Story validation in the UI.
await domClick('[data-adventure-validate]');
await page.waitForSelector('[data-adventure-validation]', { timeout: 9000 });
const validationText = (await page.locator('[data-adventure-validation]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI story validation: ${validationText}`);
await shot('adventure-validation-fa');
await switchLang('en');
await shot('adventure-validation-en');
await switchLang('fa');

// Dialogue editor: add a choice, edit texts/effects/conditions, line speed.
const treeSel = '[data-adventure-tree]';
const beforeChoices = (await getProject()).project.adventure.dialogues[0].lines[0].choices.length;
await domClick('[data-adventure-add-choice]');
await waitUntil(async () => (await getProject()).project.adventure.dialogues[0].lines[0].choices.length === beforeChoices + 1, 'choice added');
const newChoice = (await getProject()).project.adventure.dialogues[0].lines[0].choices[beforeChoices];
await setInput(`[data-adventure-choice="${newChoice.id}"] [data-adventure-choice-fa]`, 'یه سؤال دیگه دارم');
await waitUntil(async () => (await getProject()).project.adventure.dialogues[0].lines[0].choices.some((c) => c.textFa === 'یه سؤال دیگه دارم'), 'choice text updated');
await setInput('[data-adventure-line-speed]', 60);
await waitUntil(async () => (await getProject()).project.adventure.dialogues[0].lines[0].textSpeed === 60, 'line speed 60');
flow.push(`UI dialogue editor: added choice ${newChoice.id} -> text updated, line textSpeed=60, tree selector=${treeSel}`);
await page.locator('[data-adventure-dialogue]').scrollIntoViewIfNeeded();
await page.waitForTimeout(200);
await shot('adventure-dialogue-fa');
await switchLang('en');
await shot('adventure-dialogue-en');
await switchLang('fa');

// Quests tab: edit stage name and objective text.
await domClick('[data-adventure-tab="quests"]');
await page.waitForSelector('[data-adventure-quests]', { timeout: 6000 });
await page.locator('[data-adventure-stage]').evaluate((el) => {
  el.value = 'fetch';
  el.dispatchEvent(new Event('change', { bubbles: true }));
});
await page.waitForTimeout(200);
await setInput('[data-adventure-stage-en]', 'Fetch the old lantern');
await waitUntil(async () => (await getProject()).project.adventure.quests[0].stages[1].nameEn === 'Fetch the old lantern', 'stage name en');
await setInput('[data-adventure-obj-en]', 'Find the old lantern beside the well');
await waitUntil(async () => (await getProject()).project.adventure.quests[0].stages[1].objectives[0].textEn === 'Find the old lantern beside the well', 'objective text en');
flow.push('UI quest editor: stage fetch nameEn and lantern objective textEn updated');
await shot('adventure-quests-fa');
await switchLang('en');
await shot('adventure-quests-en');
await switchLang('fa');

// Items & inventory tab: CC0 icon licence visible, stack/weight/inventory layout edits.
await domClick('[data-adventure-tab="items"]');
await page.waitForSelector('[data-adventure-items]', { timeout: 6000 });
const licenceText = (await page.locator('[data-adventure-icon-licence="lantern"]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI item icon CC0 record: ${licenceText}`);
await setInput('[data-adventure-item="bread"] [data-adventure-item-stack]', 12);
await waitUntil(async () => (await getProject()).project.adventure.items.find((i) => i.id === 'bread').maxStack === 12, 'bread max stack 12');
await domClick('[data-adventure-layout="list"]');
await waitUntil(async () => (await getProject()).project.adventure.inventory.layout === 'list', 'inventory layout list');
await setInput('[data-adventure-columns]', 3);
await waitUntil(async () => (await getProject()).project.adventure.inventory.columns === 3, 'columns 3');
await setInput('[data-adventure-capacity]', 24);
await waitUntil(async () => (await getProject()).project.adventure.inventory.capacity === 24, 'capacity 24');
flow.push('UI items/inventory: bread maxStack 12, layout list, columns 3, capacity 24');
await page.locator('[data-adventure-items]').evaluate((el) => el.scrollIntoView({ block: 'start' }));
await page.waitForTimeout(220);
await shot('adventure-items-fa');
await switchLang('en');
await shot('adventure-items-en');
await switchLang('fa');

// Settings tab: accessibility text speed + backlog + NPC prompt.
await domClick('[data-adventure-tab="settings"]');
await page.waitForSelector('[data-adventure-settings]', { timeout: 6000 });
await page.locator('[data-adventure-speed-preset]').evaluate((el) => {
  el.value = 'fast';
  el.dispatchEvent(new Event('change', { bubbles: true }));
});
await waitUntil(async () => (await getProject()).project.adventure.accessibility.textSpeedPreset === 'fast', 'speed preset fast');
await setInput('[data-adventure-backlog]', 90);
await waitUntil(async () => (await getProject()).project.adventure.accessibility.backlogSize === 90, 'backlog 90');
await setInput('[data-adventure-npc="elder-npc"] [data-adventure-npc-prompt-fa]', 'برای حرف زدن با سالمند E رو بزن');
await waitUntil(async () => (await getProject()).project.adventure.npcs[0].promptFa === 'برای حرف زدن با سالمند E رو بزن', 'npc prompt fa');
flow.push('UI accessibility: speed fast/66, backlog 90; NPC elder prompt updated');
await shot('adventure-settings-fa');
await switchLang('en');
await shot('adventure-settings-en');
await switchLang('fa');

// Agent path.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.adventure));
nextCfg.dialogues[0].lines[0].textFa = 'سلام تازه، مسافر دهکده! فانوسم گم شده.';
nextCfg.dialogues[0].lines[0].textEn = 'Fresh welcome, village traveller! My lantern is lost.';
nextCfg.accessibility.backlogSize = 120;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setAdventureConfig', adventure: nextCfg }] });
agentLog.push(`setAdventureConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAdventureConfig', adventure: nextCfg }], actor: { kind: 'agent', tool: 'adventure_draft_dialogue', tokenCost: 12 } });
agentLog.push(`agent unconfirmed setAdventureConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAdventureConfig', adventure: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'adventure_draft_dialogue', tokenCost: 12 } });
agentLog.push(`agent confirmed setAdventureConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} lineFa="${ok.data?.outcome?.project?.adventure?.dialogues?.[0]?.lines?.[0]?.textFa}" backlog=${ok.data?.outcome?.project?.adventure?.accessibility?.backlogSize}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setAdventureConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const storyRead = await post(`/api/projects/${projectId}/adventure/validate-story`, {});
agentLog.push(`adventure_validate_story read-only status ${storyRead.status}: valid=${storyRead.data?.story?.valid} dialogues=${storyRead.data?.story?.dialogCount} quests=${storyRead.data?.story?.questCount} items=${storyRead.data?.story?.itemCount} missingTranslations=${storyRead.data?.missingTranslations?.length} hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'adventure_draft_dialogue')}`);
saveLogs();

await openAdventure('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('adventure-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('adventure-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

// Godot codegen + headless self-test (dialogue, quest, inventory, save, RTL).
const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen adventure village: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--adventure-test=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
const markers = stLog.split('\n').filter((l) => l.startsWith('TRIADIA_ADVENTURE'));
godotLog.push(...markers);
flow.push(`Godot headless adventure self-test exit=${selftest.status} errors=${/ERROR|SCRIPT ERROR|Parse Error/.test(stLog)} markers=${markers.length} dialogue=${stLog.includes('TRIADIA_ADVENTURE_TEST_DIALOGUE:tree=elder_dialogue:accepted=true:reachedTurnIn=true')} quest=${stLog.includes('TRIADIA_ADVENTURE_TEST_QUEST:quest=lost_lantern:stages=talk,fetch,return:completed=true')} inventory=${stLog.includes('TRIADIA_ADVENTURE_TEST_INVENTORY:breadUsed=true')} save=${stLog.includes('TRIADIA_ADVENTURE_TEST_SAVE:ok=true')} guard=${stLog.includes(':guard=true')} done=${stLog.includes('TRIADIA_ADVENTURE_TEST_DONE')}`);
perf.push(`headless adventure self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);
saveLogs();

// Real Godot Play capture fa + en (village overview, dialogue, inventory, quest journal).
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `play-frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdgMovie = resolve(dataDir, `xdg-movie-${lang}`);
  rmSync(xdgMovie, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
  const tMovie = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '54', '--', '--skip-menu=1', '--adventure-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
  const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-adventure-${lang}.log`), mvLog + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  flow.push(`Godot Play adventure ${lang} frames=${frames.length} exit=${mv.status} errors=${/ERROR|SCRIPT ERROR/.test(mvLog)} dialogue=${mvLog.includes('TRIADIA_ADVENTURE_DIALOGUE:tree=elder_dialogue')} choice=${mvLog.includes('TRIADIA_ADVENTURE_CHOICE:tree=elder_dialogue')} inventory=${mvLog.includes('TRIADIA_ADVENTURE_INVENTORY_OPEN')} journal=${mvLog.includes('TRIADIA_ADVENTURE_JOURNAL_OPEN')}`);
  perf.push(`weak adventure Xvfb write-movie 54 frames 1280x720 ${lang}: ${Math.round(performance.now() - tMovie)} ms wall`);
  godotLog.push(...mvLog.split('\n').filter((l) => l.startsWith('TRIADIA_ADVENTURE')));
  const picks = [[3, 'overview'], [18, 'dialogue'], [34, 'inventory'], [50, 'journal']];
  for (const [idx, name] of picks) {
    if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `adventure-play-${lang}-${name}.png`));
  }
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}

// Exported Linux build smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'adventure-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'adventure-export.x86_64');
  const tExp = performance.now();
  const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 240000 });
  const exLog = `${ex.stdout || ''}${ex.stderr || ''}`;
  const exportMs = Math.round(performance.now() - tExp);
  const size = existsSync(exe) ? statSync(exe).size : 0;
  let smokeLog = `export exit=${ex.status} bytes=${size} exportMs=${exportMs}\n${exLog}\n`;
  let smokeOk = ex.status === 0 && size > 0;
  if (smokeOk) {
    const env = { ...process.env, XDG_DATA_HOME: resolve(dataDir, 'xdg-export') };
    rmSync(env.XDG_DATA_HOME, { recursive: true, force: true });
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--language', 'fa', '--', '--skip-menu=1', '--adventure-test=1'], { encoding: 'utf8', timeout: 180000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_ADVENTURE_TEST_DONE') && runLog.includes('TRIADIA_ADVENTURE_READY:template=adventure-template-v1') && runLog.includes('TRIADIA_ADVENTURE_TEST_SAVE:ok=true') && !/SCRIPT ERROR|Parse Error|ERROR:/.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux adventure build smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux adventure build smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported adventure smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'adventure-panel-empty-fa', 'adventure-panel-empty-en', 'adventure-template-fa', 'adventure-template-en',
  'adventure-validation-fa', 'adventure-validation-en',
  'adventure-dialogue-fa', 'adventure-dialogue-en',
  'adventure-quests-fa', 'adventure-quests-en',
  'adventure-items-fa', 'adventure-items-en',
  'adventure-settings-fa', 'adventure-settings-en',
  'adventure-agent-audit-fa', 'adventure-agent-audit-en',
  'adventure-play-fa-overview', 'adventure-play-fa-dialogue', 'adventure-play-fa-inventory', 'adventure-play-fa-journal',
  'adventure-play-en-overview', 'adventure-play-en-dialogue', 'adventure-play-en-inventory', 'adventure-play-en-journal'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-24-${name.replace('adventure-', '')}.png`));
}
saveLogs();
console.log('STAGE24 CAPTURE OK');
console.log(flow.slice(-16).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
