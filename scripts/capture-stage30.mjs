import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync, spawn } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s30';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-30');
mkdirSync(outDir, { recursive: true });
const flow = [], agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const data = await res.json().catch(() => null);
  return { status: res.status, data };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
}

// Main ready server checks.
const status = await get('/api/agent/status');
flow.push(`agent status ready: state=${status.data?.state} hasKey=${status.data?.hasKey} online=${status.data?.online} provider=${status.data?.provider} networkCall=${status.data?.networkCall}`);
const created = await post('/api/projects', { nameFa: 'دستیار', nameEn: 'Agent', template: 'slice' });
const projectId = created.data.project.id;
const initProj = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initProj.hash.slice(0, 12)} nodes=${initProj.project.scenes[0].nodes.length}`);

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
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function gifShot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(160);
  await page.screenshot({ path: `${outDir}/gif-frames/${name}.png` });
}
async function switchLang(lang) {
  await page.evaluate((target) => {
    const buttons = document.querySelectorAll('.top-actions .lang button');
    buttons[target === 'fa' ? 0 : 1]?.click();
  }, lang);
  await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
  await page.waitForTimeout(200);
}
async function domClick(sel, nth = 0) {
  await page.locator(sel).nth(nth).evaluate((el) => el.click());
  await page.waitForTimeout(160);
}
const getProject = async (id = projectId) => (await get(`/api/projects/${id}`)).data;
const getHash = async (id = projectId) => (await getProject(id)).hash;
async function waitUntil(fn, label, tries = 220, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openAgent(lang = 'fa', targetBase = base, pid = projectId) {
  await page.goto(`${targetBase}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(300);
  if ((await page.locator('[data-agent-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'دستیار' : 'Assistant';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(280);
  }
  await page.waitForSelector('[data-agent-panel]', { timeout: 9000 });
  await page.waitForTimeout(250);
}
async function setInput(sel, value, evt = 'input') {
  await page.locator(sel).first().evaluate((el, args) => {
    el.value = args.v;
    el.dispatchEvent(new Event(args.evt, { bubbles: true }));
  }, { v: String(value), evt });
  await page.waitForTimeout(150);
}
async function scrollTo(sel) {
  await page.locator(sel).first().evaluate((el) => el.scrollIntoView({ block: 'center', inline: 'nearest' }));
  await page.waitForTimeout(200);
}
mkdirSync(resolve(outDir, 'gif-frames'), { recursive: true });

await openAgent('fa');
await shot('agent-empty-fa');
await switchLang('en');
await shot('agent-empty-en');
await switchLang('fa');

// Plan draft from fa chat; scene nodes stay 16 before approval.
const sceneNodes0 = (await getProject()).project.scenes[0].nodes.length;
await setInput('[data-agent-chat-input]', 'یه سکو و یه نور اضافه کن');
await domClick('[data-agent-send]');
await waitUntil(async () => Boolean((await getProject()).project.agent?.plans?.length), 'plan saved');
const chatMsgText = (await page.locator('[data-agent-message-role="assistant"]').last().innerText()).replace(/\s+/g, ' ');
flow.push(`UI fa chat: prompt="یه سکو و یه نور اضافه کن" assistant="${chatMsgText.slice(0, 160)}"`);
const plan1 = (await getProject()).project.agent.plans[0];
flow.push(`UI draft plan: id=${plan1.id} status=${plan1.status} approved=${plan1.approved} steps=${plan1.steps.length} tools=${plan1.steps.map((s) => s.toolId).join(',')} cost=${plan1.estimatedCostTokens} risk=${plan1.riskFlags.join(',') || 'none'} sceneNodes=${sceneNodes0}->${(await getProject()).project.scenes[0].nodes.length}`);
await scrollTo('[data-agent-plan]');
await shot('agent-plan-fa');
await gifShot('01-draft');
await switchLang('en');
await shot('agent-plan-en');
await switchLang('fa');

// Approve; no scene change yet.
await domClick('[data-agent-approve]');
await waitUntil(async () => (await getProject()).project.agent.plans[0].status === 'approved', 'plan approved');
flow.push(`UI approve: status=approved sceneNodes=${(await getProject()).project.scenes[0].nodes.length} (unchanged before Run)`);
await gifShot('02-approved');

// Run step 1: platform added through Command Bus, checklist updates.
await domClick('[data-agent-run]');
await waitUntil(async () => (await getProject()).project.agent.plans[0].steps[0].status === 'done', 'step 1 done');
const afterStep1 = await getProject();
flow.push(`UI run step 1: step=${afterStep1.project.agent.plans[0].steps[0].status} plan=${afterStep1.project.agent.plans[0].status} sceneNodes=${afterStep1.project.scenes[0].nodes.length} diff=${(await page.locator('[data-agent-diff]').innerText()).replace(/\s+/g, ' ')}`);
await scrollTo('[data-agent-plan]');
await shot('agent-midrun-fa');
await gifShot('03-step1-done');
await switchLang('en');
await shot('agent-midrun-en');
await switchLang('fa');

// Pause blocks running; resume then finish step 2.
await sleep(450);
await page.waitForSelector('[data-agent-pause]:not([disabled])', { timeout: 8000 });
await domClick('[data-agent-pause]');
await waitUntil(async () => (await getProject()).project.agent.plans[0].status === 'paused', 'plan paused');
flow.push(`UI pause: status=paused doneSteps=${(await getProject()).project.agent.plans[0].steps.filter((s) => s.status === 'done').length}`);
await gifShot('04-paused');
await page.waitForSelector('[data-agent-resume]:not([disabled])', { timeout: 8000 });
await domClick('[data-agent-resume]');
await waitUntil(async () => (await getProject()).project.agent.plans[0].status === 'running', 'plan resumed');
await sleep(350);
await page.waitForSelector('[data-agent-run]:not([disabled])', { timeout: 8000 });
await domClick('[data-agent-run]');
await waitUntil(async () => (await getProject()).project.agent.plans[0].status === 'done', 'plan done');
const afterDone = await getProject();
flow.push(`UI run step 2: plan=done steps=${afterDone.project.agent.plans[0].steps.map((s) => s.status).join('/')} sceneNodes=${afterDone.project.scenes[0].nodes.length} subtitle? no`);
await shot('agent-done-fa');
await switchLang('en');
await shot('agent-done-en');
await switchLang('fa');

// Second plan for cancel at step 1 + undo-all with GIF frames.
const beforePlan2Nodes = (await getProject()).project.scenes[0].nodes.length;
const beforePlan2Hash = await getHash();
await setInput('[data-agent-chat-input]', 'add a platform and a light');
await domClick('[data-agent-send]');
await waitUntil(async () => (await getProject()).project.agent.plans.length === 2, 'plan2 saved');
const curP2 = await getProject();
const plan2 = curP2.project.agent.plans.find((p) => p.id === curP2.project.agent.activePlanId) ?? curP2.project.agent.plans[curP2.project.agent.plans.length - 1];
await domClick('[data-agent-approve]');
await waitUntil(async () => (await getProject()).project.agent.plans.find((p) => p.id === plan2.id).status === 'approved', 'plan2 approved');
await sleep(300);
await page.waitForSelector('[data-agent-run]:not([disabled])', { timeout: 8000 });
await domClick('[data-agent-run]');
await waitUntil(async () => (await getProject()).project.agent.plans.find((p) => p.id === plan2.id).steps[0].status === 'done', 'plan2 step1 done');
await sleep(450);
await page.waitForSelector('[data-agent-pause]:not([disabled])', { timeout: 8000 });
await domClick('[data-agent-pause]');
await waitUntil(async () => (await getProject()).project.agent.plans.find((p) => p.id === plan2.id).status === 'paused', 'plan2 paused');
await sleep(300);
await page.waitForSelector('[data-agent-cancel-plan]:not([disabled])', { timeout: 8000 });
await domClick('[data-agent-cancel-plan]');
await waitUntil(async () => (await getProject()).project.agent.plans.find((p) => p.id === plan2.id).status === 'cancelled', 'plan2 cancelled');
const afterCancel = await getProject();
flow.push(`UI plan2 cancel at step 1: plan=cancelled steps=${afterCancel.project.agent.plans.find((p) => p.id === plan2.id).steps.map((s) => s.status).join('/')} sceneNodes=${beforePlan2Nodes}->${afterCancel.project.scenes[0].nodes.length} (completed step kept)`);
await scrollTo('[data-agent-plan]');
await shot('agent-cancelled-fa');
await gifShot('05-cancelled');
await domClick('[data-agent-undo-all]');
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length === beforePlan2Nodes, 'undo all nodes restored');
const afterUndoAll = await getProject();
flow.push(`UI undo-all plan: sceneNodes=${afterCancel.project.scenes[0].nodes.length}->${afterUndoAll.project.scenes[0].nodes.length} plan=${afterUndoAll.project.agent.plans.find((p) => p.id === plan2.id).status} doneSteps=${afterUndoAll.project.agent.plans.find((p) => p.id === plan2.id).steps.filter((s) => s.status === 'done').length} hash=${afterUndoAll.hash.slice(0, 12)}`);
await gifShot('06-undone');
await shot('agent-undone-fa');
await switchLang('en');
await shot('agent-undone-en');
await switchLang('fa');

await browser.close();
browser = null;

// API agent path evidence on a fresh project.
{
  const r = await post('/api/projects', { nameFa: 'مسیر دستیار', nameEn: 'Agent path', template: 'slice' });
  const pid = r.data.project.id;
  const p0 = await get(`/api/projects/${pid}`);
  const h0 = p0.data.hash;
  agentLog.push(`agent status: state=${status.data?.state} provider=${status.data?.provider} networkCall=${status.data?.networkCall}`);
  const ch = await post(`/api/projects/${pid}/agent/chat`, { message: 'add a platform and a light', locale: 'en' });
  const planId = ch.data?.planId;
  agentLog.push(`chat plan draft: status=${ch.status} state=${ch.data?.state} planId=${planId} planStatus=${ch.data?.plan?.status} approved=${ch.data?.plan?.approved} steps=${ch.data?.plan?.steps?.length} tools=${ch.data?.plan?.steps?.map((s) => s.toolId).join(',')} auditTool=${ch.data?.audit?.tool} cost=${ch.data?.audit?.tokenCost} hashBefore=${String(ch.data?.hashBefore).slice(0, 12)} hash=${String(ch.data?.hash).slice(0, 12)} sceneNodes=${(await get(`/api/projects/${pid}`)).data.project.scenes[0].nodes.length} diffEn="${ch.data?.diff?.humanEn?.[0]}"`);
  const hAfterChat = (await getProject(pid)).hash;
  const un = await post(`/api/projects/${pid}/agent/run-step`, {});
  agentLog.push(`run-step before approval: status=${un.status} code=${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash(pid)) === hAfterChat}`);
  const ap = await post(`/api/projects/${pid}/agent/approve`, { planId });
  agentLog.push(`approve plan: status=${ap.status} planStatus=${ap.data?.plan?.status} approved=${ap.data?.plan?.approved}`);
  const run1 = await post(`/api/projects/${pid}/agent/run-step`, {});
  agentLog.push(`run step 1: status=${run1.status} ok=${run1.data?.ok} stepStatus=${run1.data?.plan?.steps?.[0]?.status} plan=${run1.data?.plan?.status} addedNodes=${run1.data?.diff?.addedNodes?.length} removedNodes=${run1.data?.diff?.removedNodes?.length} changedFields=${run1.data?.diff?.changedFields?.length} auditActor=${run1.data?.audit?.actorKind} tool=${run1.data?.audit?.tool} cost=${run1.data?.audit?.tokenCost} hash=${String(run1.data?.hash).slice(0, 12)}`);
  const pa = await post(`/api/projects/${pid}/agent/action`, { action: 'pause' });
  const blocked = await post(`/api/projects/${pid}/agent/run-step`, {});
  agentLog.push(`pause + run blocked: pauseStatus=${pa.data?.plan?.status} blockedStatus=${blocked.status} code=${blocked.data?.error?.code} fa="${blocked.data?.error?.messageFa}" en="${blocked.data?.error?.messageEn}"`);
  await post(`/api/projects/${pid}/agent/action`, { action: 'resume' });
  const run2 = await post(`/api/projects/${pid}/agent/run-step`, {});
  agentLog.push(`resume + run step 2: plan=${run2.data?.plan?.status} steps=${run2.data?.plan?.steps?.map((s) => s.status).join('/')} nodes=${(await get(`/api/projects/${pid}`)).data.project.scenes[0].nodes.length} auditTool=${run2.data?.audit?.tool} cost=${run2.data?.audit?.tokenCost}`);
  const ch2 = await post(`/api/projects/${pid}/agent/chat`, { message: 'add a platform and a light', locale: 'fa' });
  const plan2 = ch2.data?.planId;
  await post(`/api/projects/${pid}/agent/approve`, { planId: plan2 });
  const nodesBefore2 = (await get(`/api/projects/${pid}`)).data.project.scenes[0].nodes.length;
  await post(`/api/projects/${pid}/agent/run-step`, {});
  await post(`/api/projects/${pid}/agent/action`, { action: 'cancel' });
  const nodesAfterCancel = (await get(`/api/projects/${pid}`)).data.project.scenes[0].nodes.length;
  const ua = await post(`/api/projects/${pid}/agent/action`, { action: 'undo-all' });
  const nodesAfterUndo = (await get(`/api/projects/${pid}`)).data.project.scenes[0].nodes.length;
  const pl2 = (await get(`/api/projects/${pid}`)).data.project.agent.plans.find((p) => p.id === plan2);
  agentLog.push(`cancel + undo-all: nodes ${nodesBefore2}->${nodesAfterCancel}->${nodesAfterUndo} undone=${ua.data?.undone} planStatus=${pl2?.status} doneSteps=${pl2?.steps?.filter((s) => s.status === 'done').length}`);
  const hist = await get(`/api/projects/${pid}/history`);
  agentLog.push(`audit visible: agent_plan=${hist.data?.audit?.some((a) => a.tool === 'agent_plan')} add_primitive=${hist.data?.audit?.some((a) => a.kind === 'agent' || a.actorKind === 'agent' && a.tool === 'add_primitive')} totalAgentAudit=${hist.data?.audit?.filter((a) => a.actorKind === 'agent').length}`);
  saveLogs();
}

// Provider state panels on secondary servers (no_key / offline / rate_limited).
async function waitServer(port) {
  for (let i = 0; i < 80; i++) {
    try { const res = await fetch(`http://127.0.0.1:${port}/api/agent/status`); if (res.ok) return await res.json(); } catch { /* retry */ }
    await sleep(120);
  }
  throw new Error(`server did not start on ${port}`);
}
const stateCases = []; // provider-state panels are captured by scripts/capture-stage30-states.mjs
let portSeq = 43131;
for (const [stateName, extraEnv, extraFlags] of stateCases) {
  const port = portSeq++;
  const ddir = `/tmp/opencode/triadia-s30-${stateName}`;
  rmSync(ddir, { recursive: true, force: true });
  const env = { ...process.env, TRIADIA_UI_DIR: 'ui/dist', ...extraEnv };
  delete env.TRIADIA_AGENT_API_KEY;
  delete env.TRIADIA_AGENT_OFFLINE;
  delete env.TRIADIA_AGENT_RATE_LIMITED;
  Object.assign(env, Object.fromEntries(extraFlags));
  const child = spawn('./target/debug/app-shell', ['--data-dir', ddir, '--port', String(port)], { env, stdio: 'ignore', detached: true });
  const statusObj = await waitServer(port);
  flow.push(`state server ${stateName}: state=${statusObj.state} messageFa="${statusObj.messageFa}" messageEn="${statusObj.messageEn}"`);
  const pbase = `http://127.0.0.1:${port}`;
  const pr = await fetch(`${pbase}/api/projects`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ nameFa: 'وضعیت', nameEn: 'State', template: 'slice' }) }).then((x) => x.json());
  const spid = pr.project.id;
  browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
  context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
  page = await context.newPage();
  page.setDefaultTimeout(60000);
  consoleErrors.length = 0; expected = 0;
  page.on('pageerror', (e) => consoleErrors.push(`state ${stateName} pageerror: ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error' && !m.text().includes('status of 409') && !m.text().includes('status of 400')) consoleErrors.push(`state ${stateName} console: ${m.text()}`); });
  await openAgent('fa', pbase, spid);
  await page.waitForSelector(`[data-agent-status="${stateName}"]`, { timeout: 8000 });
  await shot(`agent-${stateName}-fa`);
  await setInput('[data-agent-chat-input]', 'یه سکو اضافه کن');
  await domClick('[data-agent-send]');
  await page.waitForSelector('[data-agent-message-role="assistant"]', { timeout: 8000 });
  await page.waitForTimeout(700);
  const reply = (await page.locator('[data-agent-message-role="assistant"]').last().innerText()).replace(/\s+/g, ' ');
  flow.push(`state ${stateName} chat recovery fa: "${reply.slice(0, 140)}"`);
  await switchLang('en');
  await shot(`agent-${stateName}-en`);
  await switchLang('fa');
  await browser.close();
  browser = null;
  try { process.kill(-child.pid, 'SIGKILL'); } catch { try { child.kill('SIGKILL'); } catch {} }
  await sleep(150);
}
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected blocked responses: ${expected}\n`);

// Assemble GIF of approve -> run -> pause -> cancel -> undo from real screenshots.
const gifRes = spawnSync('python3', ['-c', `
from PIL import Image
import glob, os
files = sorted(glob.glob('${outDir}/gif-frames/*.png'))
imgs = []
for f in files:
    im = Image.open(f).convert('RGB')
    im.thumbnail((720, 405))
    canvas = Image.new('RGB', (720, 405), (18, 22, 28))
    canvas.paste(im, ((720-im.width)//2, (405-im.height)//2))
    imgs.append(canvas)
if imgs:
    imgs[0].save('${outDir}/agent-approve-pause-cancel-undo.gif', save_all=True, append_images=imgs[1:], duration=1100, loop=0, optimize=True)
print('frames', len(imgs), 'bytes', os.path.getsize('${outDir}/agent-approve-pause-cancel-undo.gif'))
`], { encoding: 'utf8' });
flow.push(`gif assembled: ${(gifRes.stdout || '').trim()}`);
saveLogs();

const wanted = [
  'agent-empty-fa', 'agent-empty-en', 'agent-plan-fa', 'agent-plan-en', 'agent-midrun-fa', 'agent-midrun-en',
  'agent-done-fa', 'agent-done-en', 'agent-cancelled-fa', 'agent-undone-fa', 'agent-undone-en',
  'agent-delete-confirm-fa', 'agent-empty-after-delete-fa', 'agent-empty-after-delete-en',
  'agent-no_key-fa', 'agent-no_key-en', 'agent-offline-fa', 'agent-offline-en', 'agent-rate_limited-fa', 'agent-rate_limited-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-30-${name.replace('agent-', '')}.png`));
}
saveLogs();
console.log('STAGE30 CAPTURE OK');
console.log(flow.slice(-12).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
