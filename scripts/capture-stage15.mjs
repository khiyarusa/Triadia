import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43119';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s15';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-15');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [], playLog = [];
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
  writeFileSync(resolve(outDir, 'play-log-mapping.log'), playLog.join('\n') + '\n');
}

const libSnap = await get('/api/cards/library');
writeFileSync(resolve(outDir, 'library.json'), JSON.stringify(libSnap.data, null, 2) + '\n');
flow.push(`card library: ${libSnap.data.library.length} card types, ${libSnap.data.recipes.length} starter recipes, schema ${libSnap.data.schema}`);

const created = await post('/api/projects', { nameFa: 'کارت‌های رفتاری', nameEn: 'Behavior cards', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
const initial = (await get(`/api/projects/${projectId}`)).data;
const sceneBefore = JSON.stringify(initial.project.scenes[0].nodes);
const firstNode = initial.project.scenes[0].nodes[0].id;
flow.push(`created slice project ${projectId} scene ${sceneId} hash ${initial.hash.slice(0, 12)}`);

const card = (id, cardType, params = {}) => ({ id, cardType, params, enabled: true, breakpoint: false });
const starBehaviors = initial.project.behaviors.filter((b) => b.cardKind === 'collectible');
const goalBehaviors = initial.project.behaviors.filter((b) => b.cardKind === 'goal_win');
const convertCmds = [];
for (const b of starBehaviors) {
  convertCmds.push({
    type: 'setBehaviorCard',
    behavior: {
      ...b,
      params: {},
      cards: [card('t', 'on_area_enter', { filter: 'player', radius: 1.0 }), card('a', 'collect_self', { value: 1 })],
      enabled: true,
      once: true,
      cooldownSecs: 0,
      priority: 0
    }
  });
}
for (const b of goalBehaviors) {
  convertCmds.push({
    type: 'setBehaviorCard',
    behavior: {
      ...b,
      params: {},
      cards: [card('t', 'on_area_enter', { filter: 'player', radius: 1.0 }), card('a', 'win_game', {})],
      enabled: true,
      once: true,
      cooldownSecs: 0,
      priority: 0
    }
  });
}
const preview = await post(`/api/projects/${projectId}/commands/preview`, { commands: convertCmds });
flow.push(`preview cards rebuild status ${preview.status}: fa="${preview.data?.preview?.diff?.summaryFa}" en="${preview.data?.preview?.diff?.summaryEn}"`);
const rebuilt = await post(`/api/projects/${projectId}/commands`, { commands: convertCmds, confirmed: true, actor: { kind: 'user' } });
flow.push(`rebuilt slice collectibles (${starBehaviors.length}) + goal (${goalBehaviors.length}) purely with cards: hash ${initial.hash.slice(0, 8)}->${String(rebuilt.data?.hash).slice(0, 8)}; scene nodes identical=${JSON.stringify(rebuilt.data?.outcome?.project?.scenes?.[0]?.nodes) === sceneBefore}`);
const rebuiltHash = rebuilt.data.hash;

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
    const btn = buttons[target === 'fa' ? 0 : 1];
    if (btn) btn.click();
  }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
  await page.waitForTimeout(260);
}
async function jsClick(selector, nth = 0) {
  await page.locator(selector).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(180);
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
async function openBehaviors(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(420);
  if ((await page.locator('[data-cards-panel]').count()) === 0) {
    await page.locator('.rail-tools .rail-btn').nth(2).click();
  }
  await page.waitForSelector('[data-cards-panel]', { timeout: 8000 });
  await page.waitForTimeout(650);
}

// 1) Behaviors panel fa/en with rebuilt card stacks + recipes.
await openBehaviors('fa');
await shot('cards-panel-fa');
await switchLang('en');
await shot('cards-panel-en');
await switchLang('fa');

// 2) Recipe insert through UI, then add a card and reorder it.
const beforeRecipeHash = await getHash();
await jsClick('[data-recipe="dialogue_intro"]');
await waitUntil(async () => (await getProject()).project.behaviors.length === initial.project.behaviors.length + 1, 'UI recipe insert');
const afterRecipe = await getProject();
const recipeBehavior = afterRecipe.project.behaviors[afterRecipe.project.behaviors.length - 1];
flow.push(`UI inserted recipe dialogue_intro: behavior ${recipeBehavior.id.slice(0, 8)} cards=${recipeBehavior.cards.map(c => c.cardType).join('>')} hash ${beforeRecipeHash.slice(0,8)}->${afterRecipe.hash.slice(0,8)}`);
await page.waitForTimeout(400);
await shot('cards-recipe-fa');

// Edit collectible card value through UI, verify project then undo exact.
const editKey = `${starBehaviors[0].id}:a`;
await page.waitForSelector(`[data-card-key="${editKey}"]`, { timeout: 8000 });
const editInput = page.locator(`[data-card-key="${editKey}"] [data-card-param="value"] input`);
await editInput.evaluate((el) => { el.value = '2'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => {
  const p = await getProject();
  const b = p.project.behaviors.find((x) => x.id === starBehaviors[0].id);
  return b?.cards?.find((c) => c.id === 'a')?.params?.value === 2;
}, 'UI card param edit');
flow.push('UI card editor: collect_self value edited to 2 through typed param field');
await shot('cards-edited-fa');
const hashAfterEdit = await getHash();
await jsClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === beforeRecipeHash || (await getHash()) !== hashAfterEdit, 'undo card edit');
flow.push(`UI undo card edit restored card value=${(await getProject()).project.behaviors.find((x) => x.id === starBehaviors[0].id).cards.find((c) => c.id === 'a').params.value}`);

// Add an action card to the inserted stack, reorder via drag/arrow, then undo all the way.
await openBehaviors('fa');
const stackSel = `[data-card-stack="${recipeBehavior.id}"]`;
await page.waitForSelector(stackSel, { timeout: 8000 });
await page.locator(`${stackSel} [data-add-role="action"]`).selectOption('add_score');
await jsClick(`${stackSel} [data-add-card="action"]`);
await waitUntil(async () => {
  const p = await getProject();
  return p.project.behaviors.find((x) => x.id === recipeBehavior.id)?.cards?.length === 3;
}, 'UI add action card');
const beforeReorder = (await getProject()).project.behaviors.find((x) => x.id === recipeBehavior.id).cards.map((c) => c.cardType);
const addedRowKey = `${recipeBehavior.id}:${(await getProject()).project.behaviors.find((x) => x.id === recipeBehavior.id).cards[2].id}`;
const targetRowKey = `${recipeBehavior.id}:${(await getProject()).project.behaviors.find((x) => x.id === recipeBehavior.id).cards[1].id}`;
let reorderedVia = 'arrows';
try {
  await page.locator(`[data-card-key="${addedRowKey}"]`).dragTo(page.locator(`[data-card-key="${targetRowKey}"]`), { timeout: 4000 });
  await page.waitForTimeout(500);
  const order = (await getProject()).project.behaviors.find((x) => x.id === recipeBehavior.id).cards.map((c) => c.cardType);
  if (order[1] !== 'add_score') throw new Error('drag did not reorder');
  reorderedVia = 'drag';
} catch {
  await jsClick(`[data-card-key="${addedRowKey}"] .card-actions button`, 0);
  await waitUntil(async () => {
    const p = await getProject();
    const cs = p.project.behaviors.find((x) => x.id === recipeBehavior.id)?.cards ?? [];
    return cs[1]?.cardType === 'add_score';
  }, 'UI move card up');
}
const afterReorder = (await getProject()).project.behaviors.find((x) => x.id === recipeBehavior.id).cards.map((c) => c.cardType);
flow.push(`UI added action card + reordered (${reorderedVia}): ${beforeReorder.join('>')} -> ${afterReorder.join('>')}`);
await shot('cards-reorder-fa');

// Breakpoint toggle via UI on the inserted dialogue action.
const dialogueRow = `[data-card-key="${recipeBehavior.id}:${recipeBehavior.cards[1].id}"]`;
await page.locator(`${dialogueRow} [data-card-breakpoint]`).check();
await waitUntil(async () => (await getProject()).project.behaviors.find((x) => x.id === recipeBehavior.id).cards.some((c) => c.breakpoint === true), 'UI breakpoint');
flow.push('UI breakpoint toggle set on dialogue card');
await shot('cards-breakpoint-fa');

// Delete card asks for confirmation; cancel to keep the stack.
await jsClick(`${dialogueRow} .card-actions button.danger`, 0);
await page.waitForSelector('.overlay .confirm-msg', { timeout: 6000 });
const confirmText = await page.locator('.overlay .confirm-msg').innerText();
flow.push(`UI delete-card confirmation shown: ${confirmText.slice(0, 90)}`);
await shot('cards-remove-confirm-fa');
await jsClick('.overlay .modal-actions .ghost');
await page.waitForSelector('.overlay', { state: 'detached' });

// Export stack JSON then import it as a new shareable recipe stack.
await openBehaviors('fa');
const downloadPromise = page.waitForEvent('download', { timeout: 15000 });
await jsClick(`[data-card-stack="${recipeBehavior.id}"] [data-export-stack]`);
const download = await downloadPromise;
const exportPath = resolve(outDir, 'exported-stack.json');
await download.saveAs(exportPath);
const exported = JSON.parse(readFileSync(exportPath, 'utf8'));
flow.push(`UI exported stack JSON ${download.suggestedFilename()}: schema=${exported.schema} cards=${exported.behavior.cards.length}`);
const beforeImportCount = (await getProject()).project.behaviors.length;
await page.locator('[data-import-stack]').setInputFiles(exportPath);
await waitUntil(async () => (await getProject()).project.behaviors.length === beforeImportCount + 1, 'UI import stack');
flow.push(`UI imported stack JSON -> behaviors ${beforeImportCount}->${beforeImportCount + 1}`);

// Undo chain back to the rebuilt-cards baseline.
for (let i = 0; i < 9; i++) {
  const h = await getHash();
  if (h === rebuiltHash) break;
  await post(`/api/projects/${projectId}/undo`, {});
}
flow.push(`undo chain returned to rebuilt cards baseline exact=${(await getHash()) === rebuiltHash}`);

// Validation endpoint evidence with explicit fa/en messages.
const invalidBehavior = {
  id: 'bad-demo', targetNodeId: firstNode, cardKind: 'card_stack', params: {},
  sentenceFa: 'کارت مشکل‌دار', sentenceEn: 'Broken stack',
  cards: [card('t', 'on_tick', { interval: 0 }), card('a', 'spawn_entity', { entity: firstNode })]
};
const valRes = await post(`/api/projects/${projectId}/cards/validate`, { behavior: invalidBehavior });
flow.push(`validate endpoint invalid stack: valid=${valRes.data?.valid} codes=${valRes.data?.issues?.map(i => i.code).join(',')} fa="${valRes.data?.issues?.[0]?.messageFa}" en="${valRes.data?.issues?.[0]?.messageEn}"`);

// 3) Agent path: preview, confirmation, audit, undo exact.
const preAgentHash = await getHash();
const composed = {
  id: 'b-agent-intro', targetNodeId: firstNode, cardKind: 'card_stack', params: {},
  sentenceFa: 'پیام شروع بازی', sentenceEn: 'Intro message',
  cards: [card('t', 'on_start', {}), card('a', 'show_dialogue', { text_fa: 'سلام!', text_en: 'Hello!', seconds: 2.0 })],
  enabled: true, once: true, cooldownSecs: 0, priority: 0
};
const cpv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'addBehaviorCard', behavior: composed }] });
agentLog.push(`compose preview status ${cpv.status}: fa="${cpv.data?.preview?.diff?.summaryFa}" en="${cpv.data?.preview?.diff?.summaryEn}"`);
const composeUn = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'addBehaviorCard', behavior: composed }], actor: { kind: 'agent', tool: 'cards_compose_stack', tokenCost: 16 } });
agentLog.push(`agent unconfirmed cards_compose_stack status ${composeUn.status}: ${composeUn.data?.error?.code} fa="${composeUn.data?.error?.messageFa}" en="${composeUn.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const composeOk = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'addBehaviorCard', behavior: composed }], confirmed: true, actor: { kind: 'agent', tool: 'cards_compose_stack', tokenCost: 16 } });
agentLog.push(`agent confirmed compose status ${composeOk.status}: audit actor=${composeOk.data?.outcome?.audit?.actorKind} tool=${composeOk.data?.outcome?.audit?.tool} cost=${composeOk.data?.outcome?.audit?.tokenCost} hash ${preAgentHash.slice(0,12)} -> ${String(composeOk.data?.hash).slice(0,12)}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo compose exact=${un1.data?.hash === preAgentHash}`);

const recipeUn = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'insertCardRecipe', recipeId: 'jump_pad', targetNodeId: firstNode, seed: 'agent-1' }], actor: { kind: 'agent', tool: 'cards_insert_recipe', tokenCost: 12 } });
agentLog.push(`agent unconfirmed cards_insert_recipe status ${recipeUn.status}: ${recipeUn.data?.error?.code}`);
const recipeOk = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'insertCardRecipe', recipeId: 'jump_pad', targetNodeId: firstNode, seed: 'agent-1' }], confirmed: true, actor: { kind: 'agent', tool: 'cards_insert_recipe', tokenCost: 12 } });
agentLog.push(`agent confirmed insert recipe status ${recipeOk.status}: audit tool=${recipeOk.data?.outcome?.audit?.tool} cost=${recipeOk.data?.outcome?.audit?.tokenCost}`);
const un2 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo recipe exact=${un2.data?.hash === preAgentHash}`);

// Compose a stack as user then agent delete needs confirmation.
const userAdd = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'addBehaviorCard', behavior: { ...composed, id: 'b-delete-me' } }], confirmed: true, actor: { kind: 'user' } });
const beforeDeleteHash = userAdd.data.hash;
const rmUn = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'removeBehaviorCard', behaviorId: 'b-delete-me' }], actor: { kind: 'agent', tool: 'cards_remove_stack', tokenCost: 6 } });
agentLog.push(`agent unconfirmed cards_remove_stack status ${rmUn.status}: ${rmUn.data?.error?.code} hash unchanged=${(await getHash()) === beforeDeleteHash}`);
const rmOk = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'removeBehaviorCard', behaviorId: 'b-delete-me' }], confirmed: true, actor: { kind: 'agent', tool: 'cards_remove_stack', tokenCost: 6 } });
agentLog.push(`agent confirmed remove stack status ${rmOk.status}: audit tool=${rmOk.data?.outcome?.audit?.tool} cost=${rmOk.data?.outcome?.audit?.tokenCost}`);
const un3 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo remove stack exact=${un3.data?.hash === beforeDeleteHash}`);
await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`second undo back to pre-agent baseline exact=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: compose=${hist.data?.audit?.some(a => a.tool === 'cards_compose_stack')} recipe=${hist.data?.audit?.some(a => a.tool === 'cards_insert_recipe')} remove=${hist.data?.audit?.some(a => a.tool === 'cards_remove_stack')}`);
saveLogs();

// Audit modal screenshots.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(450);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('cards-agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('cards-agent-audit-en');
await page.locator('.modal-actions .primary').click();

// 4) Play proof: breakpoint on a star card, codegen, headless Godot playthrough.
const bpCmds = starBehaviors.map((b) => ({ type: 'setCardBreakpoint', behaviorId: b.id, cardId: 'a', breakpoint: true }));
await post(`/api/projects/${projectId}/commands`, { commands: bpCmds, confirmed: true, actor: { kind: 'user' } });
const cg = await post(`/api/projects/${projectId}/codegen`, {});
if (cg.status !== 200) throw new Error(`codegen failed ${JSON.stringify(cg.data)}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const mapping = JSON.parse(readFileSync(resolve(genDir, 'mapping.json'), 'utf8'));
flow.push(`codegen mapping cards=${mapping.cards?.length ?? 0} all have sourceLine=${(mapping.cards ?? []).every(c => Number.isInteger(c.sourceLine))}`);
const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 60000 });
if (imp.status !== 0) throw new Error(`import failed ${imp.stderr}`);
const pt = spawnSync(GODOT, ['--headless', '--path', genDir, '--script', resolve(process.cwd(), 'scripts/godot-playthrough.gd')], { encoding: 'utf8', timeout: 120000 });
const ptText = `${pt.stdout || ''}${pt.stderr || ''}`;
writeFileSync(resolve(outDir, 'card-playthrough.log'), ptText + `\nexit=${pt.status}\n`);
const scoreLine = ptText.split('\n').find((l) => l.includes('TRIADIA_PLAYTEST_SCORE:')) || '';
const goalLine = ptText.split('\n').find((l) => l.includes('TRIADIA_PLAYTEST_GOAL:')) || '';
const winLine = ptText.split('\n').find((l) => l.includes('TRIADIA_PLAYTEST_WIN:')) || '';
const cardActionLines = ptText.split('\n').filter((l) => l.includes('TRIADIA_CARD_ACTION:')).length;
const cardBreakLines = ptText.split('\n').filter((l) => l.includes('TRIADIA_CARD_BREAK:')).length;
flow.push(`headless Godot playthrough on card-rebuilt slice: exit=${pt.status} errors=${/SCRIPT ERROR|TRIADIA_PLAYTEST_FAIL/.test(ptText)} cardActions=${cardActionLines} cardBreaks=${cardBreakLines} | ${scoreLine.trim()} | ${goalLine.trim()} | ${winLine.trim()}`);
perf.push(`headless card playthrough exit=${pt.status} cardActions=${cardActionLines} cardBreaks=${cardBreakLines}`);

// Real Godot Play screenshot (fa/en) of the card-built slice.
for (const lang of ['fa', 'en']) {
  const t0 = performance.now();
  const outPng = resolve(outDir, `cards-play-${lang}.png`);
  const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--script', resolve(process.cwd(), 'scripts/godot-stage14-capture.gd'), '--', outPng, '0'], { encoding: 'utf8', timeout: 120000 });
  const logText = `${res.stdout || ''}${res.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), logText + `\nexit=${res.status}\n`);
  flow.push(`Godot Play card slice ${lang}: exit=${res.status} bytes=${existsSync(outPng) ? readFileSync(outPng).length : 0} errors=${/ERROR|SCRIPT ERROR/.test(logText)}`);
  perf.push(`Godot Play capture ${lang}: ${Math.round(performance.now() - t0)} ms`);
  saveLogs();
}

// 5) Runtime card error -> Play log mapped back to exact card, highlighted in editor.
await post(`/api/projects/${projectId}/commands`, {
  commands: [{
    type: 'addBehaviorCard',
    behavior: {
      id: 'b-anim-probe', targetNodeId: firstNode, cardKind: 'card_stack', params: {},
      sentenceFa: 'آزمون انیمیشن', sentenceEn: 'Animation probe',
      cards: [card('t', 'on_start', {}), card('a', 'play_animation', { entity: firstNode, name: 'missing_anim' })],
      enabled: true, once: true, cooldownSecs: 0, priority: 0
    }
  }],
  confirmed: true,
  actor: { kind: 'user' }
});
await post(`/api/projects/${projectId}/codegen`, {});
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(350);
// Start Play from the editor button (server was started with a DISPLAY so real Godot runs).
await page.locator('[data-play-toggle]').click();
let status;
for (let i = 0; i < 40; i++) {
  status = (await get(`/api/projects/${projectId}/play/status`)).data;
  if (status?.lines?.some((l) => l.cardId === 'a' && l.behaviorId === 'b-anim-probe')) break;
  await sleep(400);
}
if (!status?.lines?.some((l) => l.cardId === 'a' && l.behaviorId === 'b-anim-probe')) {
  // Also try direct HTTP start if the UI button had focus/permission issues.
  await post(`/api/projects/${projectId}/play/start`, { resolution: '960x540', weakSimulation: true, actor: { kind: 'user' } });
  for (let i = 0; i < 40; i++) {
    status = (await get(`/api/projects/${projectId}/play/status`)).data;
    if (status?.lines?.some((l) => l.cardId === 'a' && l.behaviorId === 'b-anim-probe')) break;
    await sleep(400);
  }
}
const mappedLine = status?.lines?.find((l) => l.cardId === 'a' && l.behaviorId === 'b-anim-probe');
playLog.push(`Play status running=${status?.running} cardMapped=${Boolean(mappedLine)} behaviorId=${mappedLine?.behaviorId} cardId=${mappedLine?.cardId} cardType=${mappedLine?.cardType} nodePath=${mappedLine?.nodePath}`);
playLog.push(`mapped fa="${mappedLine?.messageFa}" en="${mappedLine?.messageEn}"`);
if (mappedLine) playLog.push(`raw="${mappedLine.raw}"`);
saveLogs();
if (!mappedLine) throw new Error('card runtime error was not mapped in Play status');
await sleep(400);
// Pause the software-rendered Godot process while inspecting logs/highlight in
// the browser so the 2-core host is not starved; Play status stays live.
if (status?.pid) { try { process.kill(status.pid, 'SIGSTOP'); } catch {} }
await sleep(300);
// Play tab is already opened by the Play button; make sure it stays open.
if ((await page.locator('[data-play-logs]').count()) === 0) {
  await page.locator('.rail-tools .rail-btn').nth(8).click();
}
await page.waitForSelector('[data-play-show-card]', { timeout: 12000 });
await page.waitForTimeout(400);
await shot('cards-play-log-fa');
const showCardSel = `[data-play-show-card="${mappedLine.cardId}"]`;
await page.locator(showCardSel).first().evaluate((el) => el.click());
await page.waitForSelector('[data-cards-panel]', { timeout: 15000 });
for (let i = 0; i < 60; i++) {
  const ok = await page.evaluate((key) => {
    const el = document.querySelector(`[data-card-key="${key}"]`);
    return Boolean(el && el.classList.contains('highlight'));
  }, `${mappedLine.behaviorId}:${mappedLine.cardId}`);
  if (ok) break;
  await page.waitForTimeout(150);
}
const hlCount = await page.locator(`[data-card-key="${mappedLine.behaviorId}:${mappedLine.cardId}"].highlight`).count();
flow.push(`UI highlight from Play log: card ${mappedLine.behaviorId}:${mappedLine.cardId} highlighted=${hlCount > 0}`);
if (!hlCount) throw new Error('card row not highlighted');
await page.waitForTimeout(500);
await shot('cards-play-highlight-fa');
await switchLang('en');
await shot('cards-play-highlight-en');
await switchLang('fa');
if (status?.pid) { try { process.kill(status.pid, 'SIGCONT'); } catch {} }
await post(`/api/projects/${projectId}/play/stop`, {});
await waitUntil(async () => (await get(`/api/projects/${projectId}/play/status`)).data?.running === false, 'Play stopped');
const stopped = (await get(`/api/projects/${projectId}/play/status`)).data;
flow.push(`Play stopped cleanly running=${stopped?.running}`);
await browser.close();

// Copy screenshots and logs to repo index.
const wanted = [
  'cards-panel-fa', 'cards-panel-en', 'cards-recipe-fa', 'cards-edited-fa', 'cards-reorder-fa',
  'cards-breakpoint-fa', 'cards-remove-confirm-fa', 'cards-agent-audit-fa', 'cards-agent-audit-en',
  'cards-play-fa', 'cards-play-en', 'cards-play-log-fa', 'cards-play-highlight-fa', 'cards-play-highlight-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-15-${name.replace('cards-','')}.png`));
}
saveLogs();
console.log('STAGE15 CAPTURE OK');
console.log(flow.slice(-12).join('\n'));
console.log(agentLog.join('\n'));
console.log(playLog.join('\n'));
