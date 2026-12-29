import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43141';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-41');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const text = await res.text();
  let data = null;
  try { data = JSON.parse(text); } catch {}
  return { status: res.status, data, text };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'plugin-api.log'), apiLog.join('\n') + '\n');
}

const created = await post('/api/projects', { nameFa: 'افزونه', nameEn: 'Plugins', template: 'slice' });
const pid = created.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const nodesOf = async () => (await getProj()).data.project.scenes[0].nodes.length;
let hash0 = (await getProj()).data.hash;
const nodes0 = await nodesOf();
flow.push(`created project ${pid}; template slice nodes=${nodes0} hash=${hash0.slice(0, 12)}`);

// API evidence: catalog, preview prompt, unconfirmed 409, confirmed install, run, undo, revoke, agent confirmation gate.
const cat = (await get(`/api/projects/${pid}/plugins`)).data;
apiLog.push(`GET plugins: catalog=${cat.catalog.map((c) => c.id + ':' + c.entryPoints[0].kind).join(',')} installed=${cat.installed.length} sandbox.runtime=${cat.sandbox.runtime} native=${cat.sandbox.nativeCode} file=${cat.sandbox.fileAccess} network=${cat.sandbox.networkAccess} scene=${cat.sandbox.sceneAccess} limits=${cat.limits.maxSteps}steps/${cat.limits.maxWallMs}ms/${cat.limits.maxMemoryBytes}B/${cat.limits.maxOutputs}out permissions=${cat.permissions.map((p) => p.id).join(',')} licences=${cat.knownLicences.length}`);
const pv = await post(`/api/projects/${pid}/plugins/preview`, { action: 'install', pluginId: 'starlight-generator' });
apiLog.push(`preview install starlight-generator: status=${pv.status} promptFa="${pv.data.prompt.bilingualPromptFa}" promptEn="${pv.data.prompt.bilingualPromptEn}" permissions=${pv.data.prompt.requestedPermissions.map((p) => p.id).join(',')} signature=${pv.data.prompt.signature} sha256=${pv.data.prompt.sha256.slice(0, 16)}… licence=${pv.data.prompt.licence} source=${pv.data.prompt.sourceUrl} diffEn="${pv.data.preview.diff.summaryEn}" hashUnchanged=${(await getProj()).data.hash === hash0}`);
const un = await post(`/api/projects/${pid}/plugins/apply`, { action: 'install', pluginId: 'starlight-generator' });
apiLog.push(`unconfirmed install: status=${un.status} code=${un.data?.error?.code} hashUnchanged=${(await getProj()).data.hash === hash0}`);
const inst = await post(`/api/projects/${pid}/plugins/apply`, { action: 'install', pluginId: 'starlight-generator', confirmed: true });
const instHash = (await getProj()).data.hash;
apiLog.push(`confirmed install: status=${inst.status} hash ${hash0.slice(0, 12)}→${instHash.slice(0, 12)} audit actor=${inst.data.outcome.audit.actorKind} tool=${inst.data.outcome.audit.tool} licence=${inst.data.outcome.audit.licence} assetHash=${inst.data.outcome.audit.assetHash.slice(0, 16)}… source=${inst.data.outcome.audit.source}`);
const runPv = await post(`/api/projects/${pid}/plugins/run`, { pluginId: 'starlight-generator', entryId: 'lanterns', preview: true });
apiLog.push(`run preview: status=${runPv.status} sceneChanged=${runPv.data.sceneChanged} nodes=${await nodesOf()} hashUnchanged=${(await getProj()).data.hash === instHash} diffEn="${runPv.data.preview.diff.summaryEn}"`);
const runReal = await post(`/api/projects/${pid}/plugins/run`, { pluginId: 'starlight-generator', entryId: 'lanterns' });
const ranHash = (await getProj()).data.hash;
apiLog.push(`run real: status=${runReal.status} sceneChanged=${runReal.data.sceneChanged} commands=${runReal.data.commands} nodes ${nodes0}→${await nodesOf()} audit actor=${runReal.data.outcome.audit.actorKind} tool=${runReal.data.outcome.audit.tool} hash=${ranHash.slice(0, 12)}`);
const undo = await post(`/api/projects/${pid}/undo`, {});
apiLog.push(`undo: status=${undo.status} nodes=${await nodesOf()} hashRestored=${(await getProj()).data.hash === instHash}`);
// Agent install requires confirmation and download_install tier (off by default).
await post(`/api/projects/${pid}/plugins/apply`, { action: 'uninstall', pluginId: 'starlight-generator', confirmed: true });
const hAgent0 = (await getProj()).data.hash;
const agentUnconf = await post(`/api/projects/${pid}/plugins/apply`, { action: 'install', pluginId: 'starlight-generator', confirmed: false, actor: { kind: 'agent', tool: 'install_plugin', tokenCost: 24 } });
apiLog.push(`agent install default tier: status=${agentUnconf.status} code=${agentUnconf.data?.error?.code} tier=${agentUnconf.data?.error?.tier ?? '—'} hashUnchanged=${(await getProj()).data.hash === hAgent0}`);
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setAgentConfig', agent: { schemaVersion: 1, plans: [], activePlanId: '', visionRuns: [], safety: { permissions: { read: true, edit: true, downloadInstall: true, destructive: true, spend: true }, budgets: { projectTokens: 2000, sessionTokens: 500, sessionSecs: 300 } } } }], actor: { kind: 'user' } });
const hAgent1 = (await getProj()).data.hash;
const agentConfirm = await post(`/api/projects/${pid}/plugins/apply`, { action: 'install', pluginId: 'starlight-generator', confirmed: false, actor: { kind: 'agent', tool: 'install_plugin', tokenCost: 24 } });
apiLog.push(`agent install unconfirmed with tier on: status=${agentConfirm.status} code=${agentConfirm.data?.error?.code} tier=${agentConfirm.data?.error?.tier} cost=${agentConfirm.data?.error?.cost} promptPlugin=${agentConfirm.data?.error?.prompt?.pluginId} hashUnchanged=${(await getProj()).data.hash === hAgent1}`);
// Reset: remove plugin registry back to clean via undo? Uninstall it so UI starts empty.
await post(`/api/projects/${pid}/plugins/apply`, { action: 'uninstall', pluginId: 'starlight-generator', confirmed: true });
const cleanHash = (await getProj()).data.hash;

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; }
  consoleErrors.push(`console: ${m.text()}`);
});
async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(320);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(260);
}
async function waitUntil(fn, label, tries = 250, ms = 150) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openPluginPanel(lang, weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-plugin-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'افزونه‌ها' : 'Plugins';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-plugin-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-plugin-catalog-item]').count()) === 3, 'plugin catalog loaded', 120, 150);
}
async function uiInstall(pluginId) {
  await page.locator(`[data-plugin-install="${pluginId}"]`).evaluate((el) => el.click());
  await page.waitForSelector('[data-plugin-prompt="install"]', { timeout: 9000 });
  await page.locator('[data-plugin-confirm]').evaluate((el) => el.click());
  await waitUntil(async () => (await page.locator(`[data-plugin-row="${pluginId}"]`).count()) === 1 && (await page.locator('[data-plugin-prompt]').count()) === 0, `installed ${pluginId}`, 160, 150);
}

await openPluginPanel('fa');
flow.push(`UI plugins panel fa: catalog=${await page.locator('[data-plugin-catalog-item]').count()} installed=${await page.locator('[data-plugin-row]').count()} empty=${await page.locator('[data-plugin-empty]').count()} limits="${(await page.locator('[data-plugin-limits]').innerText()).replace(/\s+/g, ' ').slice(0, 160)}"`);
await shot('plugins-panel-fa');
await switchLang('en');
await shot('plugins-panel-en');
await switchLang('fa');

// Permission prompt fa/en screenshots.
await page.locator('[data-plugin-install="starlight-generator"]').evaluate((el) => el.click());
await page.waitForSelector('[data-plugin-prompt="install"]', { timeout: 9000 });
const promptText = (await page.locator('[data-plugin-prompt]').innerText()).replace(/\s+/g, ' ').slice(0, 260);
flow.push(`permission prompt fa: "${promptText}" perms=${await page.locator('[data-plugin-prompt-perm]').count()} unsigned=${await page.locator('[data-plugin-unsigned]').count()}`);
await shot('plugin-prompt-fa');
await switchLang('en');
await shot('plugin-prompt-en');
await switchLang('fa');
// Cancel first to verify nothing changes.
await page.locator('[data-plugin-cancel]').evaluate((el) => el.click());
await sleep(400);
flow.push(`cancel prompt: installedRows=${await page.locator('[data-plugin-row]').count()} hashUnchanged=${(await getProj()).data.hash === cleanHash}`);
await uiInstall('starlight-generator');
flow.push(`UI installed starlight-generator: state=${await page.locator('[data-plugin-state="starlight-generator"]').innerText()} perm=${await page.locator('[data-plugin-perm="starlight-generator:edit_scene"]').innerText()}`);
await shot('plugin-installed-fa');
// Run generator from UI.
const beforeRunNodes = await nodesOf();
await page.locator('[data-plugin-run="starlight-generator:lanterns"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-plugin-scene-changed]').count()) > 0, 'generator scene changed', 160, 150);
const afterRunNodes = await nodesOf();
flow.push(`UI run generator: status=${await page.locator('[data-plugin-run-result]').getAttribute('data-plugin-run-result')} nodes ${beforeRunNodes}→${afterRunNodes} tagNodes=${(await getProj()).data.project.scenes[0].nodes.filter((n) => n.tags.some((t) => t === 'plugin:starlight-generator:lanterns')).length}`);
await shot('plugin-run-fa');
await switchLang('en');
await shot('plugin-run-en');
await switchLang('fa');

// Install panel and exporter tweak examples via UI.
await uiInstall('scene-summary-panel');
await uiInstall('export-credit-note');
await page.locator('[data-plugin-run="scene-summary-panel:summary"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-plugin-panel-row="entities"]').count()) > 0, 'panel rows rendered', 160, 150);
flow.push(`UI run panel: rows=${await page.locator('[data-plugin-panel-row]').count()} entitiesFa="${await page.locator('[data-plugin-panel-row="entities"]').innerText()}"`);
await shot('plugin-panel-rows-fa');
await switchLang('en');
await shot('plugin-panel-rows-en');
await switchLang('fa');
await page.locator('[data-plugin-run="export-credit-note:credit_note"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-plugin-tweak="creditsLine"]').count()) > 0, 'export tweaks rendered', 160, 150);
flow.push(`UI run export tweak: tweaks=${await page.locator('[data-plugin-tweak]').count()} credits="${await page.locator('[data-plugin-tweak="creditsLine"]').innerText()}"`);
await shot('plugin-export-tweak-fa');

// Revoke starlight-generator: prompt + confirmation + missing notice + run disabled.
const beforeRevokeHash = (await getProj()).data.hash;
await page.locator('[data-plugin-revoke="starlight-generator"]').evaluate((el) => el.click());
await page.waitForSelector('[data-plugin-prompt="revoke"]', { timeout: 9000 });
await shot('plugin-revoke-prompt-fa');
await page.locator('[data-plugin-confirm]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-plugin-state="starlight-generator"]').innerText()) !== '', 'revoke applied', 160, 150);
await waitUntil(async () => (await page.locator('[data-plugin-missing]').count()) > 0, 'missing plugin notice', 160, 150);
flow.push(`UI revoke: state="${await page.locator('[data-plugin-state="starlight-generator"]').innerText()}" runDisabled=${await page.locator('[data-plugin-run="starlight-generator:lanterns"]').isDisabled()} missing="${(await page.locator('[data-plugin-missing]').innerText()).replace(/\s+/g, ' ').slice(0, 180)}" hashChanged=${(await getProj()).data.hash !== beforeRevokeHash}`);
await page.locator('[data-plugin-missing]').scrollIntoViewIfNeeded();
await sleep(250);
await shot('plugin-revoked-missing-fa');
await switchLang('en');
await shot('plugin-revoked-missing-en');
await switchLang('fa');
// Undo the revoke via API -> project still opens and integrity healthy.
const afterRevokeHash = (await getProj()).data.hash;
const undoRevoke = await post(`/api/projects/${pid}/undo`, {});
flow.push(`undo revoke: status=${undoRevoke.status} hashRestored=${(await getProj()).data.hash === beforeRevokeHash}`);
const integ = (await get(`/api/projects/${pid}/integrity`)).data;
apiLog.push(`project integrity after revoke/undo: ok=${integ.ok} irVersion=${integ.irVersion} issues=${integ.issues.length}`);

// Weak-preset pass fa/en.
await openPluginPanel('fa', true);
await shot('plugin-panel-weak-fa');
await switchLang('en');
await shot('plugin-panel-weak-en');

flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();
const shots = [
  'plugins-panel-fa', 'plugins-panel-en', 'plugin-prompt-fa', 'plugin-prompt-en',
  'plugin-installed-fa', 'plugin-run-fa', 'plugin-run-en', 'plugin-panel-rows-fa',
  'plugin-panel-rows-en', 'plugin-export-tweak-fa', 'plugin-revoke-prompt-fa',
  'plugin-revoked-missing-fa', 'plugin-revoked-missing-en', 'plugin-panel-weak-fa', 'plugin-panel-weak-en'
];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-41-${s}.png`));
console.log(flow.join('\n'));
console.log(apiLog.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
if (consoleErrors.length) process.exit(1);
