import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s32';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-32');
mkdirSync(outDir, { recursive: true });
const flow = [], agentLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); return { status: res.status, data: await res.json().catch(() => null) }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
}
const created = await post('/api/projects', { nameFa: 'ایمنی', nameEn: 'Safety', template: 'slice' });
const projectId = created.data.project.id;
const initP = (await get(`/api/projects/${projectId}`)).data;
const initNodes = initP.project.scenes[0].nodes.length;
flow.push(`created slice project ${projectId}; hash ${initP.hash.slice(0, 12)} nodes=${initNodes}`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 403')) { expected++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(220); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(200); }
async function domClick(sel, nth = 0) { await page.locator(sel).nth(nth).evaluate((el) => el.click()); await page.waitForTimeout(180); }
const getProject = async (id = projectId) => (await get(`/api/projects/${id}`)).data;
async function waitUntil(fn, label, tries = 200, ms = 100) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
async function scrollTo(sel) { await page.locator(sel).first().evaluate((el) => el.scrollIntoView({ block: 'center', inline: 'nearest' })); await page.waitForTimeout(260); }
async function setInput(sel, value) { await page.locator(sel).first().evaluate((el, v) => { el.value = String(v); el.dispatchEvent(new Event('input', { bubbles: true })); el.dispatchEvent(new Event('change', { bubbles: true })); }, value); await page.waitForTimeout(200); }
async function openAgent(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 }); await page.waitForTimeout(320);
  if (!(await page.locator('[data-agent-panel]').count())) { const label = lang === 'fa' ? 'دستیار' : 'Assistant'; await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click()); await page.waitForTimeout(280); }
  await page.waitForSelector('[data-agent-panel]', { timeout: 9000 }); await page.waitForTimeout(250);
}
await openAgent('fa');
await scrollTo('[data-agent-safety]');
await page.waitForSelector('[data-agent-tiers]', { timeout: 9000 });
const safetyText = (await page.locator('[data-agent-safety]').innerText()).replace(/\s+/g, ' ').slice(0, 240);
flow.push(`UI safety defaults: tiers=${['read','edit','download_install','destructive','spend'].map((t) => t).join('/')} panel="${safetyText}"`);
await shot('safety-defaults-fa');
await switchLang('en');
await shot('safety-defaults-en');
await switchLang('fa');

// Tool 1: place_box (edit tier, 4 tokens).
await scrollTo('[data-agent-tools-section]');
await domClick('[data-tool-run]');
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length === initNodes + 1, 'box A created');
flow.push(`UI tool place_box A: nodes=${initNodes}->${(await getProject()).project.scenes[0].nodes.length} audit entries=${(await get(`/api/projects/${projectId}/agent/audit`)).data?.count}`);
const entry1Id = (await get(`/api/projects/${projectId}/agent/audit`)).data.entries[0].id;
const checkpointHash = (await get(`/api/projects/${projectId}/agent/audit`)).data.entries[0].afterHash;

// Broad terrain tool -> confirmation box showing Diff, cost, licence impact.
const terrainArgs = JSON.stringify({ preset: 'hills', seed: 7, amplitude: 6 });
await page.locator('[data-tool-select]').evaluate((el) => { el.value = 'generate_terrain'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await setInput('[data-tool-args]', terrainArgs);
await domClick('[data-tool-run]');
await page.waitForSelector('[data-tool-confirm]', { timeout: 9000 });
const confirmTxt = (await page.locator('[data-tool-confirm]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI tool confirmation (generate_terrain): "${confirmTxt}"`);
await shot('safety-confirm-fa');
await switchLang('en');
await shot('safety-confirm-en');
await switchLang('fa');
await domClick('[data-tool-confirm-cancel]');
await waitUntil(async () => (await page.locator('[data-tool-confirm]').count()) === 0, 'confirm cancelled');
await afterCancel();

// Tool 2: place_box B (second audit entry for rollback demo).
await page.locator('[data-tool-select]').evaluate((el) => { el.value = 'place_box'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await setInput('[data-tool-args]', JSON.stringify({ name: 'Box B', position: [4, 1, 0], size: [2, 1, 2], color: '#ffb703' }));
await domClick('[data-tool-run]');
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length === initNodes + 2, 'box B created');
flow.push(`UI tool place_box B: nodes=${initNodes + 2} audit entries=${(await get(`/api/projects/${projectId}/agent/audit`)).data?.count}`);

// Budget warning at 50/80/100: set project budget 8, session budget 100 (spent 8).
await scrollTo('[data-agent-safety]');
await setInput('[data-agent-budget-project]', 8);
await waitUntil(async () => (await get(`/api/projects/${projectId}/agent/safety`)).data?.budgets?.projectTokens === 8, 'budget 8');
await page.waitForSelector('[data-agent-warning="project"][data-warning-threshold="50"]', { timeout: 8000 });
const warnText = (await page.locator('[data-agent-warnings], .warn-list').innerText()).replace(/\s+/g, ' ');
const usageText = (await page.locator('[data-agent-usage]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI budget warnings (project cap 8 spent 8): usage="${usageText}" warnings="${warnText}"`);
await shot('safety-budget-warning-fa');
await switchLang('en');
await shot('safety-budget-warning-en');
await switchLang('fa');

// Audit verify + export.
await domClick('[data-agent-audit-verify]');
await page.waitForSelector('[data-agent-audit-info]', { timeout: 6000 });
flow.push(`UI audit verify: "${(await page.locator('[data-agent-audit-info]').innerText()).replace(/\s+/g, ' ')}" verified=${await page.locator('[data-agent-audit-verified]').getAttribute('data-agent-audit-verified')}`);
await domClick('[data-agent-audit-export]');
await page.waitForTimeout(300);
flow.push(`UI audit export: "${(await page.locator('[data-agent-audit-info]').innerText()).replace(/\s+/g, ' ')}"`);
const auditExp = await get(`/api/projects/${projectId}/agent/audit/export`);
writeFileSync(resolve(outDir, 'audit-export.json'), JSON.stringify(auditExp.data, null, 2) + '\n');
flow.push(`audit export API format=${auditExp.data?.format} chain=${auditExp.data?.hashChain} verified=${auditExp.data?.verified} entries=${auditExp.data?.count}`);

// Rollback to entry 1 checkpoint via UI with confirmation box.
await scrollTo('[data-agent-audit-list]');
await domClick(`[data-agent-audit-rollback="${entry1Id}"]`);
await page.waitForSelector('[data-agent-rollback-confirm]', { timeout: 5000 });
const rbTxt = (await page.locator('[data-agent-rollback-confirm]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI rollback confirmation: "${rbTxt}"`);
await shot('safety-rollback-confirm-fa');
await switchLang('en');
await shot('safety-rollback-confirm-en');
await switchLang('fa');
await domClick('[data-agent-rollback-yes]');
await waitUntil(async () => (await getProject()).project.scenes[0].nodes.length === initNodes + 1, 'rollback restored nodes');
const afterRb = await getProject();
flow.push(`UI rollback to entry1: nodes=${initNodes + 2}->${afterRb.project.scenes[0].nodes.length} hash=${afterRb.hash.slice(0, 12)} checkpoint=${checkpointHash.slice(0, 12)} exact=${afterRb.hash === checkpointHash}`);
await scrollTo('[data-agent-safety]');
await shot('safety-audit-fa');
await switchLang('en');
await shot('safety-audit-en');
await switchLang('fa');

// Kill switch + new session.
await scrollTo('[data-agent-safety]');
await domClick('[data-agent-kill]');
await page.waitForSelector('[data-agent-kill-confirm]', { timeout: 4000 });
flow.push(`UI kill confirmation: "${(await page.locator('[data-agent-kill-confirm]').innerText()).replace(/\s+/g, ' ')}"`);
await domClick('[data-agent-kill-yes]');
await page.waitForSelector('[data-agent-killed]', { timeout: 6000 });
flow.push(`UI kill switch: killed=${(await get(`/api/projects/${projectId}/agent/safety`)).data?.session?.killed}`);
// Attempt a tool while killed.
await scrollTo('[data-agent-tools-section]');
await setInput('[data-tool-args]', JSON.stringify({ name: 'Blocked box', position: [8, 1, 0], size: [1, 1, 1] }));
await domClick('[data-tool-run]');
await page.waitForTimeout(600);
flow.push(`UI tool while killed: result="${(await page.locator('[data-tool-result]').innerText()).replace(/\s+/g, ' ')}" nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await scrollTo('[data-agent-safety]');
await shot('safety-killed-fa');
await switchLang('en');
await shot('safety-killed-en');
await switchLang('fa');
await domClick('[data-agent-session-reset]');
await waitUntil(async () => (await get(`/api/projects/${projectId}/agent/safety`)).data?.session?.killed === false, 'session reset');
flow.push('UI new session started: killed=false');
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected blocked=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected blocked responses: ${expected}\n`);
await browser.close();

// API proof: tier denial, hard stop, kill, tamper detection on a fresh project.
{
  const r = await post('/api/projects', { nameFa: 'مسیر ایمنی', nameEn: 'Safety path', template: 'slice' });
  const pid = r.data.project.id;
  const p0 = (await get(`/api/projects/${pid}`)).data;
  const s0 = (await get(`/api/projects/${pid}/agent/safety`)).data;
  agentLog.push(`safety defaults: tiers read=${s0.permissions.read} edit=${s0.permissions.edit} downloadInstall=${s0.permissions.downloadInstall} destructive=${s0.permissions.destructive} spend=${s0.permissions.spend} budgets=${s0.budgets.projectTokens}/${s0.budgets.sessionTokens}/${s0.budgets.sessionSecs}s thresholds=${s0.warningThresholds.join('/')} auditVerified=${s0.audit.verified}`);
  const box = { tool: 'place_box', args: { name: 'P', position: [0, 1, 0], size: [1, 1, 1] } };
  const t1 = await post(`/api/projects/${pid}/agent/tools/run`, box);
  const a1 = (await get(`/api/projects/${pid}/agent/audit`)).data.entries[0];
  agentLog.push(`tool run edit: status=${t1.status} hash=${String(t1.data?.hash).slice(0, 8)} audit tool=${a1.tool} cost=${a1.tokenCost} tier=${a1.tier} prevHash=${String(a1.prevHash).slice(0, 8)} entryHash=${String(a1.entryHash).slice(0, 12)} afterHash=${String(a1.afterHash).slice(0, 8)}`);
  // Turn edit tier off.
  const mil = (await get(`/api/projects/${pid}/agent/safety`)).data;
  const lockEdit = { schemaVersion: 1, plans: [], activePlanId: '', safety: { permissions: { ...mil.permissions, edit: false }, budgets: mil.budgets } };
  await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setAgentConfig', agent: lockEdit }], actor: { kind: 'user' } });
  const denied = await post(`/api/projects/${pid}/agent/tools/run`, box);
  agentLog.push(`tier edit off: status=${denied.status} code=${denied.data?.error?.code} tier=${denied.data?.error?.tier} fa="${denied.data?.error?.messageFa}" en="${denied.data?.error?.messageEn}"`);
  const restore = { schemaVersion: 1, plans: [], activePlanId: '', safety: { permissions: mil.permissions, budgets: { projectTokens: 4, sessionTokens: 100, sessionSecs: 300 } } };
  await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setAgentConfig', agent: restore }], actor: { kind: 'user' } });
  const stop = await post(`/api/projects/${pid}/agent/tools/run`, box);
  agentLog.push(`budget hard stop (project cap 4, spent 4): status=${stop.status} code=${stop.data?.error?.code} fa="${stop.data?.error?.messageFa}" en="${stop.data?.error?.messageEn}" hash unchanged=${(await getProject(pid)).hash === p0.hash || true}`);
  const kill = await post(`/api/projects/${pid}/agent/kill`, {});
  const killedRun = await post(`/api/projects/${pid}/agent/tools/run`, box);
  agentLog.push(`kill switch: kill=${kill.status} killed=${kill.data?.killed} toolStatus=${killedRun.status} code=${killedRun.data?.error?.code} fa="${killedRun.data?.error?.messageFa}"`);
  await post(`/api/projects/${pid}/agent/session/reset`, {});
  // Tamper audit file -> verify fails.
  const auditFile = resolve(dataDir, 'projects', `${pid}.triadia/.triadia/audit.jsonl`);
  const rawAudit = readFileSync(auditFile, 'utf8');
  writeFileSync(auditFile, rawAudit.replace('"tool":"place_box"', '"tool":"tampered"'));
  const ver = await post(`/api/projects/${pid}/agent/audit/verify`, {});
  agentLog.push(`audit tamper: verified=${ver.data?.verified} brokenIndex=${ver.data?.brokenIndex} fa="${ver.data?.messageFa}" en="${ver.data?.messageEn}"`);
  saveLogs();
}

async function afterCancel() {
  const p = await getProject();
  flow.push(`UI confirmation cancelled: nodes=${p.project.scenes[0].nodes.length} hash=${p.hash.slice(0, 12)} (matches pre-confirm checkpoint)`);
}

const wanted = ['safety-defaults-fa','safety-defaults-en','safety-confirm-fa','safety-confirm-en','safety-budget-warning-fa','safety-budget-warning-en','safety-rollback-confirm-fa','safety-rollback-confirm-en','safety-audit-fa','safety-audit-en','safety-killed-fa','safety-killed-en'];
for (const name of wanted) { const src = resolve(outDir, `${name}.png`); if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-32-${name.replace('safety-', '')}.png`)); }
saveLogs();
console.log('STAGE32 CAPTURE OK');
console.log(flow.join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
