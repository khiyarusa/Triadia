import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43120';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-16');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [];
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
}

const cat = await get('/api/sentences/catalogue');
writeFileSync(resolve(outDir, 'sentences.json'), JSON.stringify(cat.data, null, 2) + '\n');
perf.push(`GET /api/sentences/catalogue: ${cat.ms} ms, ${cat.data?.templates?.length ?? 0} templates`);
flow.push(`sentence catalogue: ${cat.data.templates.length} templates, ${cat.data.templates.filter(t => t.recipeId).length} mirror starter recipes`);
const search1 = await get('/api/sentences/search?q=' + encodeURIComponent('سکه'));
const search2 = await get('/api/sentences/search?q=' + encodeURIComponent('جمع کردن'));
const search3 = await get('/api/sentences/search?q=' + encodeURIComponent('صدا'));
flow.push(`fuzzy Persian search: "سکه" -> ${search1.data.results.map(t => t.id).slice(0,3).join(',')}; "جمع کردن" -> ${search2.data.results.map(t => t.id).slice(0,3).join(',')}; "صدا" -> ${search3.data.results.map(t => t.id).slice(0,3).join(',')}`);
perf.push(`GET /api/sentences/search q=سکه: ${search1.ms} ms; q=جمع کردن: ${search2.ms} ms; q=صدا: ${search3.ms} ms`);

const created = await post('/api/projects', { nameFa: 'جمله‌ساز', nameEn: 'Sentence builder', template: 'slice' });
const projectId = created.data.project.id;
const sceneId = created.data.project.scenes[0].id;
const initial = (await get(`/api/projects/${projectId}`)).data;
const firstNode = initial.project.scenes[0].nodes[0].id;
const starNode = initial.project.scenes[0].nodes.find((n) => n.name.toLowerCase().includes('star'))?.id ?? firstNode;
flow.push(`created slice project ${projectId}; target star node ${starNode.slice(0, 8)}; hash ${initial.hash.slice(0, 12)}`);

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1, acceptDownloads: true });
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
async function openPanel(lang = 'fa', tabIndex = 10) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(420);
  await page.locator('.rail-tools .rail-btn').nth(tabIndex).click();
  await page.waitForTimeout(650);
}

await openPanel('fa', 10);
await page.waitForSelector('[data-sentence-panel]', { timeout: 8000 });
await page.waitForSelector('[data-sentence-template="collect_coin"]', { timeout: 8000 });
await shot('sentences-panel-fa');
await switchLang('en');
await shot('sentences-panel-en');
await switchLang('fa');

// Beginner onboarding: one click picks the first sentence template.
await jsClick('[data-sentence-start]');
await page.waitForSelector('[data-sentence-slot="who"]', { timeout: 5000 });
const tplPreview = await page.locator('[data-sentence-preview-fa]').innerText();
flow.push(`onboarding button selected collect_coin template; live fa preview="${tplPreview}"`);
await shot('sentences-collect-fa');

// Persian fuzzy search through the UI.
await page.locator('[data-sentence-search]').fill('سکه');
await page.waitForFunction(() => document.querySelectorAll('[data-sentence-template]').length >= 1 && document.querySelector('[data-sentence-search-count]'), null, { timeout: 8000 });
const searchCount = await page.locator('[data-sentence-search-count]').innerText();
const searchTops = await page.locator('[data-sentence-template]').evaluateAll((els) => els.slice(0, 3).map((e) => e.getAttribute('data-sentence-template')));
flow.push(`UI search "سکه": ${searchCount}; top=${searchTops.join(',')}`);
await shot('sentences-search-fa');
await page.locator('[data-sentence-search]').fill('');
await page.waitForFunction(() => !document.querySelector('[data-sentence-search-count]'), null, { timeout: 5000 });
await page.locator('[data-sentence-template="collect_coin"]').evaluate((el) => el.click());
await page.waitForTimeout(300);

// Fill slots through pickers and watch live preview + fa digits toggle.
await page.locator('#sentence-slot-who').selectOption(starNode);
const amountInput = page.locator('#sentence-slot-amount');
await amountInput.evaluate((el) => { el.value = '10'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await waitUntil(async () => (await page.locator('[data-sentence-preview-fa]').innerText()).includes('۱۰'), 'live fa preview ۱۰');
const liveFa = await page.locator('[data-sentence-preview-fa]').innerText();
const liveEn = await page.locator('[data-sentence-preview-en]').innerText();
flow.push(`live preview after slot edit: fa="${liveFa}" en="${liveEn}"`);
const cardsPreview = await page.locator('[data-sentence-card-preview]').innerText();
flow.push(`same-IR card preview: ${cardsPreview.replace(/\s+/g, ' ').slice(0, 160)}`);
await shot('sentences-live-fa');
await switchLang('en');
await shot('sentences-live-en');
await switchLang('fa');
// fa digits toggle off/on.
await page.locator('[data-sentence-fa-digits]').uncheck();
await page.waitForTimeout(150);
const latinFa = await page.locator('[data-sentence-preview-fa]').innerText();
flow.push(`fa digits toggle off -> preview fa="${latinFa}"`);
await page.locator('[data-sentence-fa-digits]').check();

// Save the sentence through Command Bus; cards + sentence enter the IR.
const beforeSaveIds = new Set(initial.project.behaviors.map((b) => b.id));
const hashBeforeSave = await getHash();
await jsClick('[data-sentence-save]');
await waitUntil(async () => (await getProject()).project.behaviors.length === beforeSaveIds.size + 1, 'sentence save');
const savedP = await getProject();
const savedBehavior = savedP.project.behaviors.find((b) => !beforeSaveIds.has(b.id));
flow.push(`saved sentence behavior ${savedBehavior.id.slice(0, 8)}: target=${savedBehavior.targetNodeId === starNode} cards=${savedBehavior.cards.map(c => c.cardType).join('>')} sentenceFa="${savedBehavior.sentenceFa}" sentenceEn="${savedBehavior.sentenceEn}" hash ${hashBeforeSave.slice(0,8)}->${savedP.hash.slice(0,8)}`);
await shot('sentences-saved-fa');
// Select existing sentence to show edit mode + actual cards.
await page.waitForSelector(`[data-existing-sentence="${savedBehavior.id}"]`, { timeout: 6000 });
await jsClick(`[data-existing-sentence="${savedBehavior.id}"]`);
await page.waitForTimeout(350);
await shot('sentences-existing-fa');

// Card side: edit collect_self value 10 -> 7 in Behaviors; sentence updates live.
const hashBeforeSync = await getHash();
await openPanel('fa', 2);
await page.waitForSelector(`[data-card-stack="${savedBehavior.id}"]`, { timeout: 8000 });
const cardValueInput = page.locator(`[data-card-key="${savedBehavior.id}:c2"] [data-card-param="value"] input`);
await cardValueInput.evaluate((el) => { el.value = '7'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await waitUntil(async () => {
  const p = await getProject();
  const b = p.project.behaviors.find((x) => x.id === savedBehavior.id);
  return b?.cards?.[1]?.params?.value === 7 && b?.sentenceFa?.includes('۷');
}, 'card edit sync sentence');
const synced = (await getProject()).project.behaviors.find((x) => x.id === savedBehavior.id);
flow.push(`card-side edit value 10->7 updated IR sentence: fa="${synced.sentenceFa}" en="${synced.sentenceEn}"`);
await shot('sentences-card-edit-sync-fa');
await openPanel('fa', 10);
await page.waitForSelector(`[data-existing-sentence="${savedBehavior.id}"]`, { timeout: 8000 });
await jsClick(`[data-existing-sentence="${savedBehavior.id}"]`);
await page.waitForTimeout(400);
const syncedPreview = await page.locator('[data-sentence-preview-fa]').innerText();
flow.push(`sentence panel reflects card edit live: previewFa="${syncedPreview}" contains۷=${syncedPreview.includes('۷')}`);
await shot('sentences-synced-fa');
await page.locator('.top-center .icon-btn.big').nth(0).evaluate((el) => el.click());
await waitUntil(async () => (await getHash()) === hashBeforeSync, 'undo card edit exact');
flow.push(`UI undo card edit restored exact hash and sentence amount=${(await getProject()).project.behaviors.find(x => x.id === savedBehavior.id).cards[1].params.value}`);
await page.waitForTimeout(300);
await shot('sentences-undo-fa');

// Invalid combination cannot be picked in UI (number clamped to max), and server rejects.
const h0 = await getHash();
const bad = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'insertSentence', templateId: 'collect_coin', slots: { who: starNode, amount: 99999 }, seed: 'bad' }],
  confirmed: true,
  actor: { kind: 'user' }
});
flow.push(`server rejects bad sentence slot: status=${bad.status} code=${bad.data?.error?.code} fa="${bad.data?.error?.messageFa}" en="${bad.data?.error?.messageEn}" hash unchanged=${(await getHash()) === h0}`);
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();

// Agent path: preview Diff with readable sentence, confirmation, audit, undo.
const preAgentHash = await getHash();
const jumpSlots = { who: firstNode, power: 12 };
const preview = await post(`/api/projects/${projectId}/commands/preview`, {
  commands: [{ type: 'insertSentence', templateId: 'jump_pad', slots: jumpSlots, seed: 'agent-1' }]
});
agentLog.push(`sentence preview status ${preview.status}: fa="${preview.data?.preview?.diff?.summaryFa}" en="${preview.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'insertSentence', templateId: 'jump_pad', slots: jumpSlots, seed: 'agent-1' }],
  actor: { kind: 'agent', tool: 'sentences_compose', tokenCost: 10 }
});
agentLog.push(`agent unconfirmed sentences_compose status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'insertSentence', templateId: 'jump_pad', slots: jumpSlots, seed: 'agent-1' }],
  confirmed: true,
  actor: { kind: 'agent', tool: 'sentences_compose', tokenCost: 10 }
});
const agentBehavior = ok.data?.outcome?.project?.behaviors?.slice(-1)?.[0];
agentLog.push(`agent confirmed compose status ${ok.status}: sentenceFa="${agentBehavior?.sentenceFa}" sentenceEn="${agentBehavior?.sentenceEn}" audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo compose exact=${un1.data?.hash === preAgentHash}`);

// Agent edits existing sentence slots via SetSentence.
const editPreview = await post(`/api/projects/${projectId}/commands/preview`, {
  commands: [{ type: 'setSentence', behaviorId: savedBehavior.id, templateId: 'collect_coin', slots: { who: starNode, amount: 5 } }]
});
agentLog.push(`setSentence preview status ${editPreview.status}: fa="${editPreview.data?.preview?.diff?.summaryFa}" en="${editPreview.data?.preview?.diff?.summaryEn}"`);
const editUn = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setSentence', behaviorId: savedBehavior.id, templateId: 'collect_coin', slots: { who: starNode, amount: 5 } }],
  actor: { kind: 'agent', tool: 'sentences_compose', tokenCost: 10 }
});
agentLog.push(`agent unconfirmed setSentence status ${editUn.status}: ${editUn.data?.error?.code}`);
const editOk = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setSentence', behaviorId: savedBehavior.id, templateId: 'collect_coin', slots: { who: starNode, amount: 5 } }],
  confirmed: true,
  actor: { kind: 'agent', tool: 'sentences_compose', tokenCost: 10 }
});
const edited = editOk.data?.outcome?.project?.behaviors?.find((b) => b.id === savedBehavior.id);
agentLog.push(`agent confirmed setSentence status ${editOk.status}: amount=${edited?.cards?.[1]?.params?.value} sentenceFa="${edited?.sentenceFa}" audit tool=${editOk.data?.outcome?.audit?.tool} cost=${editOk.data?.outcome?.audit?.tokenCost}`);
const un2 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setSentence exact=${un2.data?.hash === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some(a => a.actorKind === 'agent' && a.tool === 'sentences_compose')}`);
saveLogs();

// Audit modal screenshots.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(450);
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('sentences-agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().click();
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('sentences-agent-audit-en');
await page.locator('.modal-actions .primary').click();
await browser.close();

const wanted = [
  'sentences-panel-fa', 'sentences-panel-en', 'sentences-collect-fa', 'sentences-search-fa',
  'sentences-live-fa', 'sentences-live-en', 'sentences-saved-fa', 'sentences-existing-fa',
  'sentences-card-edit-sync-fa', 'sentences-synced-fa', 'sentences-undo-fa',
  'sentences-agent-audit-fa', 'sentences-agent-audit-en'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-16-${name.replace('sentences-', '')}.png`));
}
saveLogs();
console.log('STAGE16 CAPTURE OK');
console.log(flow.slice(-10).join('\n'));
console.log(agentLog.join('\n'));
