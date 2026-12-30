import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43144';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s43';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-43');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [], perf = [];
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
  writeFileSync(resolve(outDir, 'code-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}
function assetWriter() {}

async function applyHybridGraph(pid) {
  const gr = (await get(`/api/projects/${pid}/graph`)).data;
  const hybrid = gr.templates.find((x) => x.id === 'hybrid-demo');
  const cfg = { schemaVersion: 1, activeGraphId: 'hybrid-demo', layoutRtl: false, graphs: [hybrid] };
  return post(`/api/projects/${pid}/graph/apply`, { graphConfig: cfg, confirmed: true });
}
function codeCfg(source) {
  return {
    schemaVersion: 1,
    modules: [{
      id: 'hybrid-demo-code', nameFa: 'کد نمایشی ترکیبی', nameEn: 'Hybrid demo code',
      language: 'gdscript-safe-subset', source, enabled: true, history: []
    }]
  };
}
const hybSource = 'func award_coin():\n    api_add_score(12)\n    api_set_var("coins", api_get_var("coins") + 1)\n    api_play_sound("pickup")\n    api_trigger_graph("start_timer")\n';

// --- API evidence project ---
const cApi = await post('/api/projects', { nameFa: 'کد', nameEn: 'Code API', template: 'slice' });
const apid = cApi.data.project.id;
const cr0 = (await get(`/api/projects/${apid}/code`)).data;
apiLog.push(`GET code: language=${cr0.language} snippets=${cr0.snippets.length} apiHelp=${cr0.apiHelp.length} limits=${cr0.limits.maxModules}mod/${cr0.limits.maxSourceBytes}B/${cr0.limits.maxLines}lines/${cr0.limits.maxFunctions}funcs/${cr0.limits.maxLoopSpan}loop/${cr0.limits.maxRuntimeOps}ops runtimeErrorsFa="${cr0.runtimeErrors.syntax.fa}" runtimeErrorsEn="${cr0.runtimeErrors.syntax.en}"`);
const bad = await post(`/api/projects/${apid}/code/preview`, { codeConfig: codeCfg('func on_start():\n    FileAccess.open("secret.txt")\n') });
apiLog.push(`preview unsafe code: status=${bad.status} code=${bad.data?.error?.code} line=${bad.data?.error?.line} messageFa="${bad.data?.error?.messageFa}" messageEn="${bad.data?.error?.messageEn}" hintFa="${bad.data?.error?.hintFa}" hintEn="${bad.data?.error?.hintEn}" rawCompilerText=${/Parser Error/.test(bad.text)} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === (await get(`/api/projects/${apid}`)).data.hash}`);
const gApply = await applyHybridGraph(apid);
apiLog.push(`applied hybrid graph template: status=${gApply.status} hash=${gApply.data.hash?.slice(0, 12)}`);
const hg = (await get(`/api/projects/${apid}`)).data.hash;
const cPrev = await post(`/api/projects/${apid}/code/preview`, { codeConfig: codeCfg(hybSource) });
apiLog.push(`preview hybrid code: status=${cPrev.status} diffEn="${cPrev.data.preview.diff.summaryEn}" confirmRequired=${cPrev.data.preview.confirmation.required} valid=${cPrev.data.analyses[0].analysis.valid} functions=${cPrev.data.analyses[0].analysis.functions.map((f) => f.name).join(',')} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === hg}`);
const cUn = await post(`/api/projects/${apid}/code/apply`, { codeConfig: codeCfg(hybSource) });
apiLog.push(`unconfirmed code apply: status=${cUn.status} code=${cUn.data?.error?.code} hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === hg}`);
const cOk = await post(`/api/projects/${apid}/code/apply`, { codeConfig: codeCfg(hybSource), confirmed: true });
const hc = (await get(`/api/projects/${apid}`)).data.hash;
apiLog.push(`confirmed code apply: status=${cOk.status} hash ${hg.slice(0, 12)}→${hc.slice(0, 12)} audit actor=${cOk.data.outcome.audit.actorKind} kind=${cOk.data.outcome.audit.commandKinds.join(',')} diffEn="${cOk.data.outcome.diff.summaryEn}"`);
const sim = await post(`/api/projects/${apid}/graph/simulate`, {});
apiLog.push(`hybrid simulate: status=${sim.status} summary=${JSON.stringify(sim.data.summary)} fires=${sim.data.fires.length} frames=${sim.data.frames.length}`);
const hyb2 = hybSource.replace('api_add_score(12)', 'api_add_score(15)');
const c2 = await post(`/api/projects/${apid}/code/apply`, { codeConfig: codeCfg(hyb2), confirmed: true });
apiLog.push(`changed code apply: status=${c2.status} diffEn="${c2.data.outcome.diff.summaryEn}" history=${c2.data.report.modules[0].history.length} historyFirstHas12=${c2.data.report.modules[0].history[0]?.source.includes('api_add_score(12)')}`);
const undo = await post(`/api/projects/${apid}/undo`, {});
apiLog.push(`undo code change: status=${undo.status} hashRestored=${(await get(`/api/projects/${apid}`)).data.hash === hc}`);
const agentUn = await post(`/api/projects/${apid}/code/apply`, { codeConfig: codeCfg(hyb2), confirmed: false, actor: { kind: 'agent', tool: 'code_write', tokenCost: 12 } });
const hAgent = (await get(`/api/projects/${apid}`)).data.hash;
apiLog.push(`agent code_write unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tool=${agentUn.data?.error?.tool} cost=${agentUn.data?.error?.cost} diffEn="${agentUn.data?.error?.preview?.diff?.summaryEn}" hashUnchanged=${(await get(`/api/projects/${apid}`)).data.hash === hAgent}`);
const agentOk = await post(`/api/projects/${apid}/code/apply`, { codeConfig: codeCfg(hyb2), confirmed: true, actor: { kind: 'agent', tool: 'code_write', tokenCost: 12 } });
apiLog.push(`agent code_write confirmed: status=${agentOk.status} audit actor=${agentOk.data.outcome.audit.actorKind} tool=${agentOk.data.outcome.audit.tool} cost=${agentOk.data.outcome.audit.tokenCost}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools catalogue has code_read=${tools.text.includes('code_read')} code_write=${tools.text.includes('code_write')}`);

// --- UI project ---
const cUi = await post('/api/projects', { nameFa: 'کد ترکیبی', nameEn: 'Code Hybrid', template: 'slice' });
const pid = cUi.data.project.id;
const hStart = (await get(`/api/projects/${pid}`)).data.hash;
const gu = await applyHybridGraph(pid);
flow.push(`project ${pid} slice; hybrid graph template applied via Command Bus status=${gu.status} hash ${hStart.slice(0, 12)}→${gu.data.hash.slice(0, 12)}`);
const getProj = () => get(`/api/projects/${pid}`);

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
async function shot(name, gifFrames = false) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(340);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  if (gifFrames) {
    const gd = resolve(outDir, 'gif-frames');
    mkdirSync(gd, { recursive: true });
    await page.screenshot({ path: `${gd}/${name}.png` });
  }
  flow.push(`captured ${name}.png`);
  saveLogs();
}
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(300);
}
async function waitUntil(fn, label, tries = 250, ms = 150) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openCode(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-code-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'کد' : 'Code';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-code-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-code-snippets]').count()) > 0, 'code snippets', 120, 150);
}

await openCode('fa');
flow.push(`UI code panel fa: snippets=${await page.locator('[data-code-snippet]').count()} apiHelp=${await page.locator('[data-code-api-item]').count()} modules=${await page.locator('[data-code-module]').count()} empty=${await page.locator('[data-code-empty]').count()} limits="${(await page.locator('[data-code-limits]').innerText()).replace(/\s+/g, ' ').slice(0, 150)}"`);
await shot('code-empty-fa');
await switchLang('en');
await shot('code-empty-en');
await switchLang('fa');

// Add module, starter code visible + highlighted.
await page.locator('[data-code-add-module]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-code-textarea]').count()) === 1, 'code editor', 120, 150);
await waitUntil(async () => (await page.locator('[data-code-status]').getAttribute('data-code-status')) === 'ok', 'starter code valid', 120, 150);
flow.push(`UI add module: modules=${await page.locator('[data-code-module]').count()} status=${await page.locator('[data-code-status]').innerText()} functions=${(await page.locator('[data-code-functions]').innerText()).replace(/\s+/g, ' ').slice(0, 100)}`);
await shot('code-editor-fa', true);
await switchLang('en');
await shot('code-editor-en');
await switchLang('fa');

// Autocomplete suggestions when typing an api_ prefix.
const ta = page.locator('[data-code-textarea]');
await ta.evaluate((el) => { el.value = 'func on_start():\n    api_'; el.dispatchEvent(new Event('input', { bubbles: true })); el.focus(); el.setSelectionRange(el.value.length, el.value.length); });
await waitUntil(async () => (await page.locator('[data-code-suggest-item]').count()) > 0, 'autocomplete suggestions', 60, 150);
flow.push(`autocomplete suggestions: ${await page.locator('[data-code-suggest-item]').count()} items e.g. ${await page.locator('[data-code-suggest-item]').first().getAttribute('data-code-suggest-item')}`);
await shot('code-autocomplete-fa', true);
await page.locator('[data-code-suggest-item="api_add_score"]').evaluate((el) => el.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true })));
await page.waitForTimeout(500);

// Unsafe code -> translated error fa/en with line + hint.
await ta.evaluate((el) => { el.value = 'func on_start():\n    FileAccess.open("secret.txt")\n'; el.dispatchEvent(new Event('input', { bubbles: true })); });
await waitUntil(async () => (await page.locator('[data-code-issue="CODE_BANNED_API"]').count()) > 0, 'translated error', 120, 150);
flow.push(`UI translated error fa: "${(await page.locator('[data-code-issue="CODE_BANNED_API"]').innerText()).replace(/\s+/g, ' ').slice(0, 260)}" errorLine=${await ta.getAttribute('data-code-error-line')} status=${await page.locator('[data-code-status]').innerText()}`);
await page.locator('[data-code-issues]').scrollIntoViewIfNeeded();
await page.waitForTimeout(200);
await shot('code-error-fa', true);
await switchLang('en');
flow.push(`UI translated error en: "${(await page.locator('[data-code-issue="CODE_BANNED_API"]').innerText()).replace(/\s+/g, ' ').slice(0, 220)}"`);
await page.locator('[data-code-issues]').scrollIntoViewIfNeeded();
await page.waitForTimeout(200);
await shot('code-error-en');
await page.evaluate(() => document.querySelector('[data-code-panel]')?.scrollTo(0, 0));
await switchLang('fa');

// Load bridge snippet -> valid preview Diff -> apply.
await page.locator('[data-code-snippet="graph-bridge"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-code-status]').getAttribute('data-code-status')) === 'ok' && (await page.locator('[data-code-preview]').count()) > 0, 'snippet valid preview', 120, 150);
flow.push(`UI snippet graph-bridge: preview="${(await page.locator('[data-code-preview]').innerText()).replace(/\s+/g, ' ').slice(0, 180)}" functions="${(await page.locator('[data-code-functions]').innerText()).replace(/\s+/g, ' ').slice(0, 90)}"`);
await shot('code-snippet-fa', true);
await page.locator('[data-code-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== gu.data.hash, 'code applied', 160, 150);
await waitUntil(async () => (await page.locator('[data-code-preview]').count()) === 0, 'preview cleared', 120, 150);
const hApplied = (await getProj()).data.hash;
flow.push(`UI apply code: hash ${gu.data.hash.slice(0, 12)}→${hApplied.slice(0, 12)} status=${await page.locator('[data-code-status]').innerText()} historyRows=${await page.locator('[data-code-history-row]').count()}`);
await shot('code-applied-fa');

// Test with graph -> hybrid simulation score 24 coins 2 won.
await page.locator('[data-code-test]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-code-test-result]').count()) > 0, 'hybrid test result', 120, 150);
flow.push(`UI hybrid test: "${(await page.locator('[data-code-test-result]').innerText()).replace(/\s+/g, ' ')}"`);
await shot('code-hybrid-test-fa', true);

// Edit module -> preview Diff changed -> apply captures history -> undo restores.
const hyb2Source = hybSource.replace('api_add_score(12)', 'api_add_score(15)');
await ta.evaluate((el, v) => { el.value = v; el.dispatchEvent(new Event('input', { bubbles: true })); }, hyb2Source);
await waitUntil(async () => (await page.locator('[data-code-preview]').count()) > 0, 'changed preview', 120, 150);
await page.locator('[data-code-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash !== hApplied, 'changed code applied', 160, 150);
await waitUntil(async () => (await page.locator('[data-code-history-row]').count()) === 1, 'history row', 120, 150);
flow.push(`UI history: rows=${await page.locator('[data-code-history-row]').count()} text="${(await page.locator('[data-code-history-row]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await page.locator('[data-code-history]').scrollIntoViewIfNeeded();
await shot('code-history-fa', true);
await page.locator('[data-code-undo]').evaluate((el) => el.click());
await waitUntil(async () => (await getProj()).data.hash === hApplied, 'undo code hash', 160, 150);
flow.push(`UI undo code: hash restored=${(await getProj()).data.hash === hApplied} source12=${(await getProj()).data.project.code.modules[0].source.includes('api_add_score(12)')}`);

// Play hybrid via UI button (server passes --graph-demo=1 with graph active).
await page.locator('[data-code-play]').evaluate((el) => el.click());
await waitUntil(async () => (await get(`/api/projects/${pid}/play/status`)).data.running === true, 'play running', 120, 200);
for (let i = 0; i < 100; i++) {
  const st = await get(`/api/projects/${pid}/play/status`);
  if ((st.data.lines || []).some((l) => String(l.raw || '').includes('TRIADIA_GRAPH_FIRE'))) break;
  await sleep(150);
}
await sleep(350);
const playSt = (await get(`/api/projects/${pid}/play/status`)).data;
flow.push(`UI Play hybrid: running=${playSt.running} graphFireLines=${(playSt.lines || []).filter((l) => String(l.raw || '').includes('TRIADIA_GRAPH_FIRE')).length}`);
await shot('code-play-fa');
await switchLang('en');
await shot('code-play-en');
await switchLang('fa');
await page.locator('[data-code-play]').evaluate((el) => el.click());
await waitUntil(async () => (await get(`/api/projects/${pid}/play/status`)).data.running === false, 'play stopped', 120, 200);

// Weak and ultra preset passes.
await openCode('fa', true);
await shot('code-weak-fa');
await switchLang('en');
await shot('code-weak-en');
await switchLang('fa');
const setPreset = await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openCode('fa', false);
await shot('code-ultra-fa');
await switchLang('en');
await shot('code-ultra-en');
flow.push(`preset ultra command status=${setPreset.status} preset=${(await getProj()).data.project.settings.preset}`);

flow.push(`console errors=${consoleErrors.length} expected409/400/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// --- Real Godot Play write-movie frames of hybrid graph+code demo ---
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '56', '--', '--skip-menu=1', '--graph-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s43-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [8, 27].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `hybrid-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play hybrid write-movie ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} codeReady=${text.includes('TRIADIA_CODE_READY')} fireLines=${(text.match(/TRIADIA_GRAPH_FIRE/g) || []).length}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}
const gifScript = `
import glob, os
from PIL import Image
want = ['code-editor-fa','code-autocomplete-fa','code-error-fa','code-snippet-fa','code-hybrid-test-fa','code-history-fa']
files = [f for f in sorted(glob.glob('${outDir}/gif-frames/*.png')) if os.path.basename(f)[:-4] in want]
imgs = [Image.open(f).convert('RGB').resize((640, 360)) for f in files]
if len(imgs) >= 2:
    imgs[0].save('${outDir}/code-hybrid-demo.gif', save_all=True, append_images=imgs[1:], duration=1300, loop=0, optimize=True)
    print('gif frames', len(imgs), 'bytes', os.path.getsize('${outDir}/code-hybrid-demo.gif'))
`;
const gifRes = spawnSync('python3', ['-c', gifScript], { encoding: 'utf8' });
if (gifRes.stdout) perf.push(gifRes.stdout.trim());

saveLogs();
const shots = [
  'code-empty-fa', 'code-empty-en', 'code-editor-fa', 'code-editor-en', 'code-autocomplete-fa',
  'code-error-fa', 'code-error-en', 'code-snippet-fa', 'code-applied-fa', 'code-hybrid-test-fa',
  'code-history-fa', 'code-play-fa', 'code-play-en', 'code-weak-fa', 'code-weak-en',
  'code-ultra-fa', 'code-ultra-en', 'hybrid-play-fa-1', 'hybrid-play-fa-2', 'hybrid-play-en-1', 'hybrid-play-en-2'
];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-43-${s}.png`));
console.log(flow.join('\n'));
console.log(apiLog.join('\n'));
console.log(perf.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
if (consoleErrors.length) process.exit(1);
