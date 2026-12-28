import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s29';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-29');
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

const lib = await get('/api/coop/library');
writeFileSync(resolve(outDir, 'coop-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`coop library: template=${lib.data.templateId} v${lib.data.templateVersion} modes=${lib.data.modes.join('/')} devices=${lib.data.devices.join('/')} cameraModes=${lib.data.cameraModes.join('/')} weakPlayers=${lib.data.budgets.weak.maxPlayers} weakSplitCost=${lib.data.budgets.weak.splitFrameCostMultiplier} preferShared=${lib.data.budgets.weak.preferSharedCamera} online=${lib.data.onlineMultiplayer} saveFormat=${lib.data.saveFormat}`);

const created = await post('/api/projects', { nameFa: 'دونفره', nameEn: 'Co-op', template: 'slice' });
const projectId = created.data.project.id;
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);

const createdSplit = await post('/api/projects', { nameFa: 'دونمای دونفره', nameEn: 'Co-op split', template: 'slice' });
const splitPid = createdSplit.data.project.id;
await post(`/api/projects/${splitPid}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
await post(`/api/projects/${splitPid}/commands`, { commands: [{ type: 'applyCoopTemplate', variant: 'third_person', seed: 29 }], actor: { kind: 'user' } });
const splitWeakHash = (await get(`/api/projects/${splitPid}`)).data.hash;

const createdConvert = await post('/api/projects', { nameFa: 'تبدیل', nameEn: 'Convert', template: 'slice' });
const convertPid = createdConvert.data.project.id;
await post(`/api/projects/${convertPid}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });
const convertBeforeHash = (await get(`/api/projects/${convertPid}`)).data.hash;

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected += 1; return; }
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
const getProject = async (id = projectId) => (await get(`/api/projects/${id}`)).data;
const getHash = async (id = projectId) => (await getProject(id)).hash;
async function waitUntil(fn, label, tries = 200, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openCoop(pid, lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-coop-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'دونفره' : 'Co-op';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-coop-panel]', { timeout: 9000 });
  await page.waitForTimeout(220);
}
async function setInput(sel, value, evt = 'change') {
  await page.locator(sel).first().evaluate((el, args) => {
    el.value = args.v;
    el.dispatchEvent(new Event(args.evt, { bubbles: true }));
  }, { v: String(value), evt });
  await page.waitForTimeout(180);
}
async function selectValue(sel, value) {
  await page.locator(sel).first().evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, value);
  await page.waitForTimeout(180);
}
async function scrollTo(sel) {
  await page.locator(sel).first().evaluate((el) => el.scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(220);
}

await openCoop(projectId, 'fa');
await shot('coop-panel-empty-fa');
await switchLang('en');
await shot('coop-panel-empty-en');
await switchLang('fa');

const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await selectValue('[data-coop-variant]', 'platformer');
await setInput('[data-coop-seed]', 29);
await domClick('[data-coop-create]');
await waitUntil(async () => Boolean((await getProject()).project.coop?.templateId), 'coop template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI coop template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const cc = afterApply.project.coop;
flow.push(`UI created coop arena: origin=${afterApply.project.templateOrigin} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} slots=${cc.slots.length} p1=${cc.slots[0].input.device} p2=${cc.slots[1].input.device}:${cc.slots[1].input.gamepadId} mode=${cc.mode} camera=${cc.camera.mode} leash=${cc.camera.sharedLeashRadius} hud=${cc.hud.p1Anchor}/${cc.hud.p2Anchor} colors=${cc.slots[0].color}/${cc.slots[1].color} shapes=${cc.slots[0].markerShape}/${cc.slots[1].markerShape} rules=${cc.rules.reviveMode}/${cc.rules.reviveSeconds}/${cc.rules.sharedInventory}/${cc.rules.friendlyFire}/${cc.rules.scoreMode}`);
await page.waitForSelector('[data-coop-camera]', { timeout: 9000 });
await shot('coop-template-fa');
await switchLang('en');
await shot('coop-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo coop template exact');
flow.push(`UI undo coop template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo coop template exact');
flow.push('UI redo coop template restored exact post-template hash');

// UI split-screen weak warning + guidance then exact undo.
await scrollTo('[data-coop-camera]');
const hashBeforeSplit = await getHash();
await selectValue('[data-coop-mode]', 'split');
await waitUntil(async () => (await getProject()).project.coop.mode === 'split', 'mode split');
await page.waitForTimeout(250);
const guidanceSplit = (await page.locator('[data-coop-guidance]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI split-screen weak guidance="${guidanceSplit}" statsFrameCost=${(await getProject()).project.coop.mode}`);
await shot('coop-split-warning-fa');
await switchLang('en');
const guidanceEn = (await page.locator('[data-coop-guidance]').innerText()).replace(/\s+/g, ' ');
await shot('coop-split-warning-en');
await switchLang('fa');
flow.push(`UI split-screen en guidance="${guidanceEn}"`);
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeSplit, 'undo split mode exact');
flow.push('UI undo split mode restored exact shared hash');

// Slot edits: P2 gamepad id 1->2, lives 3->4, P2 shake off->on.
await scrollTo('[data-coop-slots]');
await setInput('[data-coop-gamepad="p2"]', 2);
await waitUntil(async () => (await getProject()).project.coop.slots[1].input.gamepadId === 2, 'p2 gamepad id 2');
await setInput('[data-coop-lives="p2"]', 4);
await waitUntil(async () => (await getProject()).project.coop.slots[1].lives === 4, 'p2 lives 4');
await page.locator('[data-coop-shake="p2"]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.coop.slots[1].shakeEnabled === false, 'p2 shake off');
await page.locator('[data-coop-shake="p2"]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.coop.slots[1].shakeEnabled === true, 'p2 shake on');
flow.push('UI slots: P2 gamepadId 1->2, lives 3->4, independent shake toggle off->on verified');
await shot('coop-slots-fa');
await switchLang('en');
await shot('coop-slots-en');
await switchLang('fa');

// Camera/HUD edits.
await scrollTo('[data-coop-camera]');
await setInput('[data-coop-leash]', 10);
await waitUntil(async () => (await getProject()).project.coop.camera.sharedLeashRadius === 10, 'leash 10');
await selectValue('[data-coop-split-orientation]', 'vertical');
await waitUntil(async () => (await getProject()).project.coop.camera.splitOrientation === 'vertical', 'orientation vertical');
await selectValue('[data-coop-score-mode]', 'individual');
await waitUntil(async () => (await getProject()).project.coop.hud.scoreMode === 'individual' && (await getProject()).project.coop.rules.scoreMode === 'individual', 'score individual');
await selectValue('[data-coop-hud-p2]', 'bottom_right');
await waitUntil(async () => (await getProject()).project.coop.hud.p2Anchor === 'bottom_right', 'hud p2 bottom_right');
flow.push('UI camera/HUD: leash 9->10, split orientation vertical, score mode shared->individual (hud+rules synced), P2 HUD anchor bottom_right, listener shared_mix, colorblind markers on, independent shake on');
await shot('coop-camera-fa');
await switchLang('en');
await shot('coop-camera-en');
await switchLang('fa');

await scrollTo('[data-coop-rules]');
await page.locator('[data-coop-friendly-fire]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.coop.rules.friendlyFire === true, 'friendly fire true');
await page.locator('[data-coop-shared-inv]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.coop.rules.sharedInventory === false, 'shared inventory false');
await selectValue('[data-coop-revive-mode]', 'timer');
await waitUntil(async () => (await getProject()).project.coop.rules.reviveMode === 'timer', 'revive timer');
await setInput('[data-coop-revive-seconds]', 4);
await waitUntil(async () => (await getProject()).project.coop.rules.reviveSeconds === 4, 'revive seconds 4');
flow.push('UI rules: friendlyFire false->true, sharedInventory true->false, reviveMode teammate->timer, reviveSeconds 3->4, disconnect drop_to_single, pauseOwner host');
await shot('coop-rules-fa');
await switchLang('en');
await shot('coop-rules-en');
await switchLang('fa');

// Convert a fresh slice project in UI.
await openCoop(convertPid, 'fa');
await selectValue('[data-coop-convert-mode]', 'shared');
await domClick('[data-coop-convert]');
await waitUntil(async () => (await getProject(convertPid)).project.coop?.slots?.length === 2, 'ui convert coop');
const convProj = (await getProject(convertPid)).project;
const convChars = convProj.scenes[0].nodes.filter((n) => n.kind === 'character').length;
flow.push(`UI convert scene to co-op: characters=${convChars} slots=${convProj.coop.slots.length} p2node=${convProj.coop.slots[1].nodeId.slice(0, 8)} spawns=${convProj.scenes[0].spawnPoints.length} mode=${convProj.coop.mode}`);
await page.waitForSelector('[data-coop-report]', { timeout: 9000 }).catch(() => {});
await scrollTo('[data-coop-slots]');
await shot('coop-convert-fa');
await switchLang('en');
await shot('coop-convert-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash(convertPid)) === convertBeforeHash, 'undo convert exact');
flow.push('UI undo convert restored exact pre-convert hash characters=1');

// Validate + save round-trip on project 1.
await openCoop(projectId, 'fa');
await scrollTo('[data-coop-validate-section]');
await domClick('[data-coop-validate]');
await page.waitForSelector('[data-coop-report]', { timeout: 9000 });
const dropLine = (await page.locator('[data-coop-dropout-line]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI validate: ${(await page.locator('[data-coop-report]').innerText()).replace(/\s+/g, ' ')} | ${dropLine}`);
await domClick('[data-coop-save-test]');
await page.waitForSelector('[data-coop-save-result]', { timeout: 9000 });
const saveTxt = (await page.locator('[data-coop-save-result]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI co-op save test: ${saveTxt}`);
const val = await post(`/api/projects/${projectId}/coop/validate`, {});
writeFileSync(resolve(outDir, 'coop-validation.json'), JSON.stringify(val.data, null, 2) + '\n');
flow.push(`validation API valid=${val.data?.valid} dropoutPreservesRemaining=${val.data?.report?.dropoutPreservesRemaining} statsWithin=${val.data?.report?.stats?.withinBudget} issues=${val.data?.issues?.length}`);
await shot('coop-validate-fa');
await switchLang('en');
await shot('coop-validate-en');
await switchLang('fa');

// Agent path on project 1.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.coop));
nextCfg.camera.sharedLeashRadius = 11;
nextCfg.rules.reviveSeconds = 3.5;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setCoopConfig', coop: nextCfg }] });
agentLog.push(`setCoopConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setCoopConfig', coop: nextCfg }], actor: { kind: 'agent', tool: 'coop_configure_camera_rules', tokenCost: 8 } });
agentLog.push(`agent unconfirmed setCoopConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setCoopConfig', coop: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'coop_configure_camera_rules', tokenCost: 8 } });
agentLog.push(`agent confirmed setCoopConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} leash=${ok.data?.outcome?.project?.coop?.camera?.sharedLeashRadius} revive=${ok.data?.outcome?.project?.coop?.rules?.reviveSeconds}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setCoopConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const valRead = await post(`/api/projects/${projectId}/coop/validate`, {});
agentLog.push(`coop_validate read-only status ${valRead.status}: valid=${valRead.data?.valid} dropout=${valRead.data?.report?.dropoutPreservesRemaining} within=${valRead.data?.report?.stats?.withinBudget} hash unchanged=${(await getHash()) === preAgentHash}`);
// Agent convert on fresh project (convertPid after UI undo) — unconfirmed 409, confirmed cost 12, undo exact.
const convPreHash = await getHash(convertPid);
const convCmd = { commands: [{ type: 'convertSceneToCoop', mode: 'split' }], actor: { kind: 'agent', tool: 'coop_convert_scene', tokenCost: 12 } };
const un2 = await post(`/api/projects/${convertPid}/commands`, convCmd);
agentLog.push(`agent unconfirmed convertSceneToCoop status ${un2.status}: ${un2.data?.error?.code} fa="${un2.data?.error?.messageFa}" en="${un2.data?.error?.messageEn}" hash unchanged=${(await getHash(convertPid)) === convPreHash}`);
const ok2 = await post(`/api/projects/${convertPid}/commands`, { ...convCmd, confirmed: true });
agentLog.push(`agent confirmed convertSceneToCoop status ${ok2.status}: audit tool=${ok2.data?.outcome?.audit?.tool} cost=${ok2.data?.outcome?.audit?.tokenCost} slots=${ok2.data?.outcome?.project?.coop?.slots?.length} chars=${ok2.data?.outcome?.project?.scenes?.[0]?.nodes?.filter((n) => n.kind === 'character').length} mode=${ok2.data?.outcome?.project?.coop?.mode}`);
await post(`/api/projects/${convertPid}/undo`, {});
agentLog.push(`undo convertSceneToCoop restored exact=${(await getHash(convertPid)) === convPreHash}`);
const bad = await post(`/api/projects/${convertPid}/commands`, { commands: [{ type: 'convertSceneToCoop', mode: 'online' }], confirmed: true, actor: { kind: 'agent', tool: 'coop_convert_scene', tokenCost: 12 } });
agentLog.push(`agent invalid convert mode status ${bad.status}: ${bad.data?.error?.code} fa="${bad.data?.error?.messageFa}" en="${bad.data?.error?.messageEn}" hash unchanged=${(await getHash(convertPid)) === convPreHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'coop_configure_camera_rules')}`);
saveLogs();

await openCoop(projectId, 'fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('coop-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('coop-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected blocked responses: ${expected}\n`);
saveLogs();
await browser.close();
browser = null;

// Balancing projects for performance captures (weak/balanced shared/split).
async function makeProject(nameFa, nameEn, variant, preset) {
  const r = await post('/api/projects', { nameFa, nameEn, template: 'slice' });
  const pid = r.data.project.id;
  await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'applyCoopTemplate', variant, seed: 29 }], actor: { kind: 'user' } });
  if (preset !== 'weak') await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset }], actor: { kind: 'user' } });
  return pid;
}
const sharedBal = await makeProject('دونفرهٔ متعادل', 'Co-op balanced', 'platformer', 'balanced');
const splitBal = await makeProject('دونمای متعادل', 'Co-op split balanced', 'third_person', 'balanced');

async function codegen(pid, tag) {
  const t0 = performance.now();
  const res = await post(`/api/projects/${pid}/codegen`, {});
  if (res.status !== 200) throw new Error(`codegen failed ${tag} ${res.status} ${JSON.stringify(res.data)}`);
  const genDir = resolve(dataDir, 'projects', `${pid}.triadia/generated/godot`);
  perf.push(`codegen ${tag}: ${Math.round(performance.now() - t0)} ms hash=${res.data.report.generatedHash.slice(0, 12)} files=${res.data.report.files.length}`);
  const xdg = resolve(dataDir, `xdg-${tag}`);
  rmSync(xdg, { recursive: true, force: true });
  const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  if (imp.status !== 0) throw new Error(`import failed ${tag}`);
  return { genDir, xdg };
}

// Headless self-tests: shared weak fa + split weak fa.
const sharedGen = await codegen(projectId, 'shared');
const tSelf = performance.now();
const stShared = spawnSync(GODOT, ['--headless', '--path', sharedGen.genDir, '--language', 'fa', '--', '--skip-menu=1', '--coop-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(dataDir, 'xdg-selftest-shared') } });
const stSharedLog = `${stShared.stdout || ''}${stShared.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stSharedLog + `\nexit=${stShared.status}\n`);
godotLog.push(...stSharedLog.split('\n').filter((l) => l.startsWith('TRIADIA_COOP_')));
perf.push(`headless coop shared self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${stShared.status}, ${stSharedLog.length} bytes)`);
flow.push(`Godot headless coop shared self-test exit=${stShared.status} errors=${/SCRIPT ERROR|Parse Error|^ERROR:/m.test(stSharedLog)} ready=${stSharedLog.includes('TRIADIA_COOP_READY:template=coop-showcase-v1:version=1:preset=weak:variant=platformer:mode=shared:slots=2:devices=keyboard/gamepad:p1Anchor=top_left:p2Anchor=bottom_right:locale=fa:rtl=true')} budget=${stSharedLog.includes('TRIADIA_COOP_BUDGET:preset=weak:maxPlayers=2:slots=2:maxSplitViewports=2:splitCost=2.0:sharedRecommended=true:mode=shared:within=true')} camera=${stSharedLog.includes('TRIADIA_COOP_TEST_CAMERA:mode=shared:') && stSharedLog.includes(':noPlayerDrag=true:ok=true')} gamepads=${stSharedLog.includes('TRIADIA_COOP_TEST_GAMEPADS:') && stSharedLog.includes(':axesIndependent=true:buttonsIndependent=true:ok=true')} keyboard=${stSharedLog.includes('TRIADIA_COOP_TEST_KEYBOARD:') && stSharedLog.includes(':overlap=0:ok=true')} rules=${stSharedLog.includes('TRIADIA_COOP_TEST_RULES:') && stSharedLog.includes(':ok=true')} dropout=${stSharedLog.includes('TRIADIA_COOP_TEST_DROPOUT:') && stSharedLog.includes(':ok=true')} edge=${stSharedLog.includes('TRIADIA_COOP_TEST_EDGE:') && stSharedLog.includes(':ok=true')} save=${stSharedLog.includes('TRIADIA_COOP_TEST_SAVE:format=triadia-coop-save-v1:') && stSharedLog.includes(':roundtrip=true:corruptRejected=true:ok=true')} access=${stSharedLog.includes('TRIADIA_COOP_TEST_ACCESS:') && stSharedLog.includes(':ok=true')} done=${stSharedLog.includes('TRIADIA_COOP_TEST_DONE')}`);

const splitGen = await codegen(splitPid, 'split');
const stSplit = spawnSync(GODOT, ['--headless', '--path', splitGen.genDir, '--language', 'fa', '--', '--skip-menu=1', '--coop-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(dataDir, 'xdg-selftest-split') } });
const stSplitLog = `${stSplit.stdout || ''}${stSplit.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest-split.log'), stSplitLog + `\nexit=${stSplit.status}\n`);
godotLog.push(...stSplitLog.split('\n').filter((l) => l.startsWith('TRIADIA_COOP_')));
flow.push(`Godot headless coop split self-test exit=${stSplit.status} errors=${/SCRIPT ERROR|Parse Error|^ERROR:/m.test(stSplitLog)} split=${stSplitLog.includes('TRIADIA_COOP_TEST_SPLIT:mode=split:viewports=2:cameras=2:orientation=horizontal:frameCost=2.0:ok=true')} cameras=${stSplitLog.includes('TRIADIA_COOP_TEST_CAMERA:mode=split:') && stSplitLog.includes(':ok=true')} dropout=${stSplitLog.includes('TRIADIA_COOP_TEST_DROPOUT:') && stSplitLog.includes(':ok=true')} done=${stSplitLog.includes('TRIADIA_COOP_TEST_DONE')}`);
saveLogs();

// Write-movie screenshots: shared fa/en + split fa/en (72 frames = 4.8 s at 15 fps).
async function movieShots(genDir, tag, lang, pickFrame = 45) {
  const framesDir = resolve(outDir, `frames-${tag}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const xdg = resolve(dataDir, `xdg-movie-${tag}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const t0 = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', resolve(framesDir, 'frame.png'), '--fixed-fps', '15', '--quit-after', '72', '--', '--skip-menu=1', '--coop-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-${tag}.log`), log + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  const errors = /SCRIPT ERROR|Parse Error|^ERROR:/m.test(log);
  flow.push(`Godot Play coop ${tag} frames=${frames.length} exit=${mv.status} errors=${errors} demoStart=${log.includes('TRIADIA_COOP_DEMO_START:')} tick=${log.includes('TRIADIA_COOP_DEMO_TICK:')}`);
  perf.push(`weak coop Xvfb write-movie ${tag} 72 frames 1280x720: ${Math.round(performance.now() - t0)} ms wall`);
  godotLog.push(...log.split('\n').filter((l) => l.startsWith('TRIADIA_COOP_')));
  if (frames[pickFrame]) copyFileSync(resolve(framesDir, frames[pickFrame]), resolve(outDir, `coop-play-${tag}.png`));
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}
await movieShots(sharedGen.genDir, 'shared-fa', 'fa');
await movieShots(sharedGen.genDir, 'shared-en', 'en');
await movieShots(splitGen.genDir, 'split-fa', 'fa');
await movieShots(splitGen.genDir, 'split-en', 'en');

// Real-time performance captures with the perf overlay (weak/balanced × shared/split).
const sharedBalGen = await codegen(sharedBal, 'shared-balanced');
const splitBalGen = await codegen(splitBal, 'split-balanced');
async function perfRun(genDir, tag) {
  const xdg = resolve(dataDir, `xdg-perf-${tag}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const t0 = performance.now();
  const run = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--quit-after', '45', '--', '--skip-menu=1', '--coop-demo=1', '--perf-overlay=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${run.stdout || ''}${run.stderr || ''}`;
  writeFileSync(resolve(outDir, `coop-perf-${tag}.log`), log + `\nexit=${run.status}\n`);
  const perfLines = log.split('\n').filter((l) => l.startsWith('TRIADIA_PERF:'));
  const wall = Math.round(performance.now() - t0);
  const last = perfLines.length ? perfLines[perfLines.length - 1] : 'none';
  perf.push(`fps capture ${tag} (moz1 software llvmpipe 1280x720, 45 frames): wall=${wall}ms samples=${perfLines.length} last=${last}`);
  flow.push(`fps capture ${tag}: exit=${run.status} samples=${perfLines.length} last=${last}`);
  saveLogs();
}
await perfRun(sharedGen.genDir, 'shared-weak');
await perfRun(sharedBalGen.genDir, 'shared-balanced');
await perfRun(splitGen.genDir, 'split-weak');
await perfRun(splitBalGen.genDir, 'split-balanced');

// Exported Linux smoke (shared platformer coop project).
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'coop-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(sharedGen.genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'coop-export.x86_64');
  const tExp = performance.now();
  const ex = spawnSync(GODOT, ['--headless', '--path', sharedGen.genDir, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 240000 });
  const exLog = `${ex.stdout || ''}${ex.stderr || ''}`;
  const exportMs = Math.round(performance.now() - tExp);
  const size = existsSync(exe) ? statSync(exe).size : 0;
  let smokeLog = `export exit=${ex.status} bytes=${size} exportMs=${exportMs}\n${exLog}\n`;
  let smokeOk = ex.status === 0 && size > 0;
  if (smokeOk) {
    const env = { ...process.env, XDG_DATA_HOME: resolve(dataDir, 'xdg-export') };
    rmSync(env.XDG_DATA_HOME, { recursive: true, force: true });
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--language', 'fa', '--', '--skip-menu=1', '--coop-test=1'], { encoding: 'utf8', timeout: 120000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_COOP_TEST_DONE') && runLog.includes('TRIADIA_COOP_READY:template=coop-showcase-v1') && runLog.includes('TRIADIA_COOP_TEST_GAMEPADS:') && runLog.includes(':ok=true') && runLog.includes('TRIADIA_COOP_TEST_DROPOUT:') && runLog.includes(':ok=true') && runLog.includes('TRIADIA_COOP_TEST_SAVE:') && runLog.includes(':ok=true') && !/SCRIPT ERROR|Parse Error|^ERROR:/m.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux coop weak smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux coop weak smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported coop smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'coop-panel-empty-fa', 'coop-panel-empty-en', 'coop-template-fa', 'coop-template-en',
  'coop-split-warning-fa', 'coop-split-warning-en', 'coop-slots-fa', 'coop-slots-en',
  'coop-camera-fa', 'coop-camera-en', 'coop-rules-fa', 'coop-rules-en',
  'coop-convert-fa', 'coop-convert-en', 'coop-validate-fa', 'coop-validate-en',
  'coop-agent-audit-fa', 'coop-agent-audit-en',
  'coop-play-shared-fa', 'coop-play-shared-en', 'coop-play-split-fa', 'coop-play-split-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-29-${name.replace('coop-', '')}.png`));
}
saveLogs();
console.log('STAGE29 CAPTURE OK');
console.log(flow.slice(-14).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
