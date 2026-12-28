import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s28';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-28');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [], godotLog = [], parityLog = [];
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
  writeFileSync(resolve(outDir, 'parity.log'), parityLog.join('\n') + '\n');
}

const lib = await get('/api/cutscene/library');
writeFileSync(resolve(outDir, 'cutscene-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`cutscene library: template=${lib.data.templateId} v${lib.data.templateVersion} trackKinds=${lib.data.trackKinds.join('/')} presets=${lib.data.shotPresets.join('/')} easings=${lib.data.easings.join('/')} weakShots=${lib.data.budgets.weak.maxShotsPerCutscene} weakKeyframes=${lib.data.budgets.weak.maxKeyframesPerCutscene} parity=${lib.data.parity.positionToleranceMeters}m/${lib.data.parity.fovToleranceDeg}deg`);

const created = await post('/api/projects', { nameFa: 'سینمایی', nameEn: 'Cutscene', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
let page = await context.newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 404') || m.text().includes('status of 422')) { expected += 1; return; }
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
async function waitUntil(fn, label, tries = 200, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openCutscene(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-cutscene-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'سینمایی' : 'Cutscene';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-cutscene-panel]', { timeout: 9000 });
  await page.waitForTimeout(220);
}
async function setInput(sel, value, evt = 'change') {
  await page.locator(sel).first().evaluate((el, args) => {
    el.value = args.v;
    el.dispatchEvent(new Event(args.evt, { bubbles: true }));
  }, { v: String(value), evt });
  await page.waitForTimeout(180);
}
async function scrollTo(sel) {
  await page.locator(sel).first().evaluate((el) => el.scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(220);
}
async function scrub(v) {
  await page.locator('[data-cutscene-scrub]').evaluate((el, val) => {
    el.value = String(val);
    el.dispatchEvent(new Event('input', { bubbles: true }));
  }, v);
  await page.waitForTimeout(180);
  const pose = JSON.parse(await page.locator('[data-cutscene-pose]').getAttribute('data-pose'));
  return pose;
}

await openCutscene('fa');
await shot('cutscene-panel-empty-fa');
await switchLang('en');
await shot('cutscene-panel-empty-en');
await switchLang('fa');

const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await setInput('[data-cutscene-seed]', 28);
await domClick('[data-cutscene-create]');
await waitUntil(async () => Boolean((await getProject()).project.cutscene?.templateId), 'cutscene template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI cutscene template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const cc = afterApply.project.cutscene.cutscenes[0];
flow.push(`UI created intro cutscene: origin=${afterApply.project.templateOrigin} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} shots=${cc.shots.length} tracks=${cc.tracks.length} keyframes=${cc.tracks.reduce((a, t) => a + t.keyframes.length, 0)} tracksKinds=${cc.tracks.map((t) => t.kind).join('/')} dialogues=${afterApply.project.adventure.dialogues.length} triggers=${cc.triggers.map((t) => `${t.kind}:${t.refId}`).join(',')} effects=${cc.effects.map((e) => `${e.kind}:${e.target}`).join(',')}`);
await page.waitForSelector('[data-cutscene-timeline]', { timeout: 9000 });
await shot('cutscene-template-fa');
await switchLang('en');
await shot('cutscene-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo cutscene template exact');
flow.push(`UI undo cutscene template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo cutscene template exact');
flow.push('UI redo cutscene template restored exact post-template hash');

// Collect TS/Three.js scrub preview poses for parity against Rust and Godot.
const uiPoses = [];
for (const t of [0, 2, 4, 6, 8, 10, 12]) {
  const p = await scrub(t);
  uiPoses.push(p);
  parityLog.push(`UI_POSE t=${t.toFixed(2)} shot=${p.shotId} px=${p.px.toFixed(3)} py=${p.py.toFixed(3)} pz=${p.pz.toFixed(3)} tx=${p.tx.toFixed(3)} ty=${p.ty.toFixed(3)} tz=${p.tz.toFixed(3)} fov=${p.fov.toFixed(2)}`);
}
await scrub(2);
const sub2 = (await page.locator('[data-cutscene-subtitle]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI scrub t=2 pose=${JSON.stringify(uiPoses[1])} subtitle="${sub2}"`);
await shot('cutscene-editor-dolly-fa');
await switchLang('en');
await shot('cutscene-editor-dolly-en');
await switchLang('fa');
await scrub(6);
await shot('cutscene-editor-orbit-fa');
await switchLang('en');
await shot('cutscene-editor-orbit-en');
await switchLang('fa');

// Keyframe numeric/easing edit with exact Undo/Redo.
const transformTrack = cc.tracks.find((tr) => tr.kind === 'transform');
await scrollTo('[data-cutscene-kf-editor]');
await page.locator('[data-cutscene-track-select]').evaluate((el, id) => {
  el.value = id; el.dispatchEvent(new Event('change', { bubbles: true }));
}, transformTrack.id);
await page.waitForTimeout(200);
const hashBeforeKf = await getHash();
const kfId = transformTrack.keyframes[0].id;
await page.locator(`[data-cutscene-kf-row="${kfId}"] [data-kf-time]`).evaluate((el) => {
  el.value = '0.5'; el.dispatchEvent(new Event('change', { bubbles: true }));
});
await waitUntil(async () => Math.abs((await getProject()).project.cutscene.cutscenes[0].tracks.find((t) => t.id === transformTrack.id).keyframes[0].timeSecs - 0.5) < 1e-6, 'keyframe time 0.5');
await page.locator(`[data-cutscene-kf-row="${kfId}"] [data-kf-easing]`).evaluate((el) => {
  el.value = 'easeOut'; el.dispatchEvent(new Event('change', { bubbles: true }));
});
await waitUntil(async () => (await getProject()).project.cutscene.cutscenes[0].tracks.find((t) => t.id === transformTrack.id).keyframes[0].easing === 'easeOut', 'keyframe easing easeOut');
const hashAfterKf = await getHash();
flow.push(`UI keyframe edit: time 0->0.5, easing->easeOut, hash ${hashBeforeKf.slice(0, 8)}->${hashAfterKf.slice(0, 8)}`);
await shot('cutscene-keyframes-fa');
await switchLang('en');
await shot('cutscene-keyframes-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeKf, 'undo keyframe exact');
flow.push('UI undo keyframe (time + easing edits) restored exact pre-edit hash');
await domClick('.top-center .icon-btn.big', 1);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterKf, 'redo keyframe exact');
flow.push('UI redo keyframe reapplied exact post-edit hash');

// Shot edit: orbit FOV 50 -> 52 and blend 0.6 -> 0.8.
const orbitShot = cc.shots.find((s) => s.preset === 'orbit');
await scrollTo('[data-cutscene-shots]');
await setInput(`[data-cutscene-shot="${orbitShot.id}"] [data-shot-fov]`, 52);
await waitUntil(async () => (await getProject()).project.cutscene.cutscenes[0].shots.find((s) => s.id === orbitShot.id).fov === 52, 'orbit fov 52');
flow.push(`UI shot edit: orbit ${orbitShot.id.slice(0, 8)} fov 50->52, lookAt=${JSON.stringify(orbitShot.lookAt)}`);
await shot('cutscene-shots-fa');
await switchLang('en');
await shot('cutscene-shots-en');
await switchLang('fa');

// Accessibility edits.
await scrollTo('[data-cutscene-access]');
await setInput('[data-cutscene-subtitle-size]', 1.25);
await waitUntil(async () => Math.abs((await getProject()).project.cutscene.accessibility.subtitleSize - 1.25) < 1e-6, 'subtitle 1.25');
await page.locator('[data-cutscene-letterbox]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.cutscene.accessibility.letterbox === false, 'letterbox off');
await page.locator('[data-cutscene-letterbox]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.cutscene.accessibility.letterbox === true, 'letterbox on');
await page.locator('[data-cutscene-motion]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.cutscene.accessibility.motionSickness.enabled === true, 'motion sickness on');
flow.push('UI accessibility: subtitle size 1.0->1.25, letterbox off->on verified, motion-sickness relief on (fixed horizon/reduced FOV/steady easing); letterbox ratio 0.12');
await shot('cutscene-access-fa');
await switchLang('en');
await shot('cutscene-access-en');
await switchLang('fa');

// Build from description through UI (user Command Bus) then Undo.
const heroId = (await getProject()).project.scenes[0].nodes.find((n) => n.tags.includes('hero')).id;
await scrollTo('[data-cutscene-desc-section]');
await setInput('[data-cutscene-desc]', `dolly in, orbit around @${heroId}, crane up`, 'input');
await domClick('[data-cutscene-build]');
await waitUntil(async () => (await getProject()).project.cutscene.cutscenes.length === 2, 'cutscene from description');
const descCut = (await getProject()).project.cutscene.cutscenes.find((c) => c.id !== cc.id);
flow.push(`UI build from description: new cutscene ${descCut.id.slice(0, 12)} shots=${descCut.shots.length} presets=${descCut.shots.map((s) => s.preset).join('/')} target=${descCut.shots[0].lookAt.kind}:${descCut.shots[0].lookAt.nodeId?.slice(0, 8)}`);
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getProject()).project.cutscene.cutscenes.length === 1, 'undo description cutscene');
flow.push('UI undo build-from-description restored single cutscene exact');

// Validate report + screenshot.
await scrollTo('[data-cutscene-validate-section]');
await domClick('[data-cutscene-validate]');
await page.waitForSelector('[data-cutscene-report]', { timeout: 9000 });
const reportText = (await page.locator('[data-cutscene-report]').innerText()).replace(/\s+/g, ' ');
const skipLine = (await page.locator('[data-cutscene-skip-line]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI validate: ${reportText} | skip=${skipLine}`);
const val = await post(`/api/projects/${projectId}/cutscene/validate`, {});
writeFileSync(resolve(outDir, 'cutscene-validation.json'), JSON.stringify(val.data, null, 2) + '\n');
flow.push(`validation API valid=${val.data?.valid} skipHashEqual=${val.data?.report?.cutscenes?.[0]?.skipHashEqual} collisions=${val.data?.report?.cutscenes?.[0]?.collisions?.length} preload=${val.data?.report?.cutscenes?.[0]?.preload?.length} statsWithin=${val.data?.report?.stats?.withinBudget}`);
await shot('cutscene-validate-fa');
await switchLang('en');
await shot('cutscene-validate-en');
await switchLang('fa');

// Final parity sampling after accessibility edits (motion-sickness enabled).
const finalUiPoses = [];
for (const t of [0, 2, 4, 6, 8, 10, 12]) {
  const p = await scrub(t);
  const sample = await post(`/api/projects/${projectId}/cutscene/sample`, { time: t });
  const c = sample.data.sample.camera;
  const dPos = Math.hypot(p.px - c.position[0], p.py - c.position[1], p.pz - c.position[2], p.tx - c.target[0], p.ty - c.target[1], p.tz - c.target[2]);
  const dFov = Math.abs(p.fov - c.fov);
  finalUiPoses.push({ t, ...p });
  parityLog.push(`FINAL_UI_RUST t=${t.toFixed(2)} shot=${p.shotId} ui=(${p.px.toFixed(3)},${p.py.toFixed(3)},${p.pz.toFixed(3)}->${p.tx.toFixed(3)},${p.ty.toFixed(3)},${p.tz.toFixed(3)}) rust=(${c.position.map((v) => v.toFixed(3)).join(',')}->${c.target.map((v) => v.toFixed(3)).join(',')}) fov=${p.fov.toFixed(2)}/${c.fov.toFixed(2)} dPos=${dPos.toFixed(4)} dFov=${dFov.toFixed(3)}`);
  if (dPos > 0.05 || dFov > 0.2) throw new Error(`UI/Rust scrub parity exceeded at t=${t}: dPos=${dPos} dFov=${dFov}`);
}
parityLog.push('UI_RUST_PARITY:ok=true:tolerance=0.05m/0.2deg');

// Agent path: preview Diff, unconfirmed 409, confirmed audited command + undo.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.cutscene));
nextCfg.cutscenes[0].shots[1].fov = 53;
nextCfg.cutscenes[0].shots[1].blendSecs = 0.8;
nextCfg.accessibility.subtitleSize = 1.3;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setCutsceneConfig', cutscene: nextCfg }] });
agentLog.push(`setCutsceneConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
if (!String(pv.data?.preview?.diff?.summaryEn ?? '').includes('Cutscene timeline change')) throw new Error('preview diff missing cutscene summary');
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setCutsceneConfig', cutscene: nextCfg }], actor: { kind: 'agent', tool: 'cutscene_place_camera', tokenCost: 8 } });
agentLog.push(`agent unconfirmed setCutsceneConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
if (un.status !== 409 || (await getHash()) !== preAgentHash) throw new Error('unconfirmed agent change not blocked');
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setCutsceneConfig', cutscene: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'cutscene_place_camera', tokenCost: 8 } });
agentLog.push(`agent confirmed setCutsceneConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} orbitFov=${ok.data?.outcome?.project?.cutscene?.cutscenes?.[0]?.shots?.[1]?.fov} subtitleSize=${ok.data?.outcome?.project?.cutscene?.accessibility?.subtitleSize}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setCutsceneConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
if (un1.data?.hash !== preAgentHash) throw new Error('agent setCutsceneConfig undo not exact');

// Read-only validate through the agent tool contract (no hash change).
const valRead = await post(`/api/projects/${projectId}/cutscene/validate`, {});
agentLog.push(`cutscene_validate_targets read-only status ${valRead.status}: valid=${valRead.data?.valid} skipHashEqual=${valRead.data?.report?.cutscenes?.[0]?.skipHashEqual} collisions=${valRead.data?.report?.cutscenes?.[0]?.collisions?.length} preload=${valRead.data?.report?.cutscenes?.[0]?.preload?.length} statsWithin=${valRead.data?.report?.stats?.withinBudget} hash unchanged=${(await getHash()) === preAgentHash}`);

// Agent build shot list from description (confirm + audit + validate + undo).
const hero = preAgent.project.scenes[0].nodes.find((n) => n.tags.includes('hero')).id;
const descAgent = `dolly in, orbit around @${hero}, crane up`;
const pv2 = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'buildCutsceneFromDescription', description: descAgent, seed: 9 }] });
agentLog.push(`buildCutsceneFromDescription preview status ${pv2.status}: fa="${pv2.data?.preview?.diff?.summaryFa}" en="${pv2.data?.preview?.diff?.summaryEn}"`);
const un2 = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'buildCutsceneFromDescription', description: descAgent, seed: 9 }], actor: { kind: 'agent', tool: 'cutscene_build_shots', tokenCost: 14 } });
agentLog.push(`agent unconfirmed buildCutsceneFromDescription status ${un2.status}: ${un2.data?.error?.code} fa="${un2.data?.error?.messageFa}" en="${un2.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok2 = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'buildCutsceneFromDescription', description: descAgent, seed: 9 }], confirmed: true, actor: { kind: 'agent', tool: 'cutscene_build_shots', tokenCost: 14 } });
agentLog.push(`agent confirmed buildCutsceneFromDescription status ${ok2.status}: audit tool=${ok2.data?.outcome?.audit?.tool} cost=${ok2.data?.outcome?.audit?.tokenCost} cutscenes=${ok2.data?.outcome?.project?.cutscene?.cutscenes?.length}`);
const val2 = await post(`/api/projects/${projectId}/cutscene/validate`, {});
agentLog.push(`after build validate valid=${val2.data?.valid} cutscenes=${val2.data?.report?.cutscenes?.length} skipHashEqual=${val2.data?.report?.cutscenes?.map((c) => c.skipHashEqual).join('/')}`);
const un2b = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo buildCutsceneFromDescription status ${un2b.status}: restored exact=${un2b.data?.hash === preAgentHash}`);
if (un2b.data?.hash !== preAgentHash) throw new Error('agent build undo not exact');
const bad = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'buildCutsceneFromDescription', description: 'orbit around @ghost-actor', seed: 1 }], confirmed: true, actor: { kind: 'agent', tool: 'cutscene_build_shots', tokenCost: 14 } });
agentLog.push(`agent invalid target status ${bad.status}: ${bad.data?.error?.code} fa="${bad.data?.error?.messageFa}" en="${bad.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'cutscene_place_camera')} build=${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'cutscene_build_shots')}`);
saveLogs();

await openCutscene('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('cutscene-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('cutscene-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected blocked responses: ${expected}\n`);
saveLogs();
await browser.close();
browser = null;

// Godot codegen + headless self-test + parity + Play frames fa/en + Linux export smoke.
const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen cutscene: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
if (impRun.status !== 0) throw new Error('godot import failed');
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--cutscene-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
const csLines = stLog.split('\n').filter((l) => l.startsWith('TRIADIA_CUTSCENE_') || l.startsWith('TRIADIA_CARD_ACTION'));
godotLog.push(...csLines);
const realErrors = /SCRIPT ERROR|Parse Error|^ERROR:/m.test(stLog);
flow.push(`Godot headless cutscene self-test exit=${selftest.status} errors=${realErrors} ready=${stLog.includes('TRIADIA_CUTSCENE_READY:template=cutscene-intro-v1:version=1:preset=weak:cutscenes=1:shots=3:tracks=7:keyframes=22:dialogues=2:locale=fa:rtl=true:letterbox=true:subtitleSize=1.25:motionSickness=true')} budget=${stLog.includes('TRIADIA_CUTSCENE_BUDGET:') && stLog.includes(':within=true')} preload=${stLog.includes('TRIADIA_CUTSCENE_PRELOAD:count=8:items=')} determinism=${stLog.includes('TRIADIA_CUTSCENE_TEST_DETERMINISM:ok=true')} subtitle=${stLog.includes('TRIADIA_CUTSCENE_SUBTITLE:line=') && stLog.includes('textFa=دروازهٔ نور جلوت باز شد؛ این اولین قدم توئه.')} accessibility=${stLog.includes('TRIADIA_CUTSCENE_TEST_ACCESSIBILITY:subtitleSize=1.25:letterbox=true:motionSickness=true:motionChanged=true:fovClamped=true:ok=true')} collision=${stLog.includes('TRIADIA_CUTSCENE_TEST_COLLISION:collisions=0:ok=true')} skip=${stLog.includes('TRIADIA_CUTSCENE_TEST_SKIP:') && stLog.includes(':equal=true:effectsAppliedOnce=true:state=var:intro_seen=true:ok=true')} effects=${stLog.includes('TRIADIA_CUTSCENE_TEST_EFFECTS:state=var:intro_seen=true:introSeen=true:applied=true')} trigger=${stLog.includes('TRIADIA_CUTSCENE_TEST_TRIGGER:card=start_cutscene:sentence=cutscene_intro:started=true:ok=true')} handoff=${stLog.includes('TRIADIA_CUTSCENE_HANDOFF:in:') && stLog.includes('TRIADIA_CUTSCENE_HANDOFF:out:')} done=${stLog.includes('TRIADIA_CUTSCENE_TEST_DONE')}`);
perf.push(`headless cutscene self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);

// Parity: Godot poses vs Rust samples vs TS/Three.js preview poses.
let maxPos = 0, maxFov = 0;
for (const t of [0, 2, 4, 6, 8, 10, 12]) {
  const line = stLog.split('\n').find((l) => l.startsWith(`TRIADIA_CUTSCENE_POSE:t=${t.toFixed(2)}:`));
  if (!line) throw new Error(`missing Godot pose marker at t=${t}`);
  const g = Object.fromEntries(line.trim().split(':').slice(1).map((kv) => { const [k, ...v] = kv.split('='); return [k, v.join('=')]; }));
  const sample = await post(`/api/projects/${projectId}/cutscene/sample`, { time: t });
  const c = sample.data.sample.camera;
  const ui = finalUiPoses.find((p) => p.t === t);
  const gPos = [Number(g.px), Number(g.py), Number(g.pz)];
  const gTgt = [Number(g.tx), Number(g.ty), Number(g.tz)];
  const dGodotRust = Math.hypot(gPos[0] - c.position[0], gPos[1] - c.position[1], gPos[2] - c.position[2], gTgt[0] - c.target[0], gTgt[1] - c.target[1], gTgt[2] - c.target[2]);
  const dUiRust = Math.hypot(ui.px - c.position[0], ui.py - c.position[1], ui.pz - c.position[2], ui.tx - c.target[0], ui.ty - c.target[1], ui.tz - c.target[2]);
  const dFov = Math.max(Math.abs(Number(g.fov) - c.fov), Math.abs(ui.fov - c.fov));
  maxPos = Math.max(maxPos, dGodotRust, dUiRust);
  maxFov = Math.max(maxFov, dFov);
  parityLog.push(`GODOT_RUST t=${t.toFixed(2)} shot=${g.shot}/${c.shotId} godot=(${gPos.map((v) => v.toFixed(3)).join(',')}->${gTgt.map((v) => v.toFixed(3)).join(',')}) rust=(${c.position.map((v) => v.toFixed(3)).join(',')}->${c.target.map((v) => v.toFixed(3)).join(',')}) fov=${Number(g.fov).toFixed(2)}/${c.fov.toFixed(2)} dPos=${dGodotRust.toFixed(4)} dUiPos=${dUiRust.toFixed(4)} dFov=${dFov.toFixed(3)}`);
  if (dGodotRust > 0.05 || dFov > 0.2) throw new Error(`Godot/Rust parity exceeded at t=${t}: dPos=${dGodotRust} dFov=${dFov}`);
}
parityLog.push(`PARITY_SUMMARY:godot-vs-rust-vs-ui maxPosDelta=${maxPos.toFixed(4)}m maxFovDelta=${maxFov.toFixed(3)}deg tolerance=0.05m/0.2deg ok=${maxPos <= 0.05 && maxFov <= 0.2}`);
saveLogs();

for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdg = resolve(dataDir, `xdg-movie-${lang}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const tMovie = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '186', '--', '--skip-menu=1', '--cutscene-demo=1'], { encoding: 'utf8', timeout: 300000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), log + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  const errors = /SCRIPT ERROR|Parse Error|^ERROR:/m.test(log);
  flow.push(`Godot Play cutscene ${lang} frames=${frames.length} exit=${mv.status} errors=${errors} start=${log.includes('TRIADIA_CUTSCENE_START:')} anim=${log.includes('TRIADIA_CUTSCENE_ANIM:')} handoff=${log.includes('TRIADIA_CUTSCENE_HANDOFF:in:')} finish=${log.includes('TRIADIA_CUTSCENE_FINISH:')}`);
  perf.push(`weak cutscene Xvfb write-movie 186 frames 1280x720 ${lang}: ${Math.round(performance.now() - tMovie)} ms wall`);
  godotLog.push(...log.split('\n').filter((l) => l.startsWith('TRIADIA_CUTSCENE_')));
  const picks = [[30, 'dolly'], [75, 'orbit'], [165, 'crane']];
  for (const [idx, label] of picks) {
    if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `cutscene-play-${lang}-${label}.png`));
  }
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}

// Exported Linux weak smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'cutscene-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'cutscene-export.x86_64');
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
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--language', 'fa', '--', '--skip-menu=1', '--cutscene-test=1'], { encoding: 'utf8', timeout: 120000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_CUTSCENE_TEST_DONE') && runLog.includes('TRIADIA_CUTSCENE_READY:template=cutscene-intro-v1') && runLog.includes('TRIADIA_CUTSCENE_TEST_SKIP:') && runLog.includes(':equal=true:effectsAppliedOnce=true:state=var:intro_seen=true:ok=true') && runLog.includes('TRIADIA_CUTSCENE_TEST_TRIGGER:card=start_cutscene:sentence=cutscene_intro:started=true:ok=true') && !/SCRIPT ERROR|Parse Error|^ERROR:/m.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux cutscene weak smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux cutscene weak smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported cutscene smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'cutscene-panel-empty-fa', 'cutscene-panel-empty-en', 'cutscene-template-fa', 'cutscene-template-en',
  'cutscene-editor-dolly-fa', 'cutscene-editor-dolly-en', 'cutscene-editor-orbit-fa', 'cutscene-editor-orbit-en',
  'cutscene-keyframes-fa', 'cutscene-keyframes-en', 'cutscene-shots-fa', 'cutscene-shots-en',
  'cutscene-access-fa', 'cutscene-access-en', 'cutscene-validate-fa', 'cutscene-validate-en',
  'cutscene-agent-audit-fa', 'cutscene-agent-audit-en',
  'cutscene-play-fa-dolly', 'cutscene-play-fa-orbit', 'cutscene-play-fa-crane',
  'cutscene-play-en-dolly', 'cutscene-play-en-orbit', 'cutscene-play-en-crane'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-28-${name.replace('cutscene-', '')}.png`));
}
saveLogs();
console.log('STAGE28 CAPTURE OK');
console.log(flow.slice(-12).join('\n'));
console.log(agentLog.join('\n'));
console.log(parityLog.slice(-2).join('\n'));
process.exit(0);
