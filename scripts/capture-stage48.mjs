import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || '/tmp/triadia-tools/Godot_v4.8-stable_linux.x86_64';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43150';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s48';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-48');
mkdirSync(outDir, { recursive: true });
const flow = [], apiLog = [], perf = [], kb = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {}
  return { status: res.status, data, text };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'accessibility-api.log'), apiLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'keyboard-walkthrough.log'), kb.join('\n') + '\n');
}
const c = await post('/api/projects', { nameFa: 'دسترس‌پذیری', nameEn: 'Accessibility', template: 'slice' });
const pid = c.data.project.id;
const getProj = () => get(`/api/projects/${pid}`);
const hash = async () => (await getProj()).data.hash;
const h0 = await hash();
const rep = (await get(`/api/projects/${pid}/accessibility`)).data;
const presets = Object.fromEntries(rep.presets.map((p) => [p.id, p]));
apiLog.push(`GET accessibility presets=${rep.presets.length} actions=${rep.actions.length} contrast=${rep.contrastRatio} checkerRows=${rep.checker.length} filters=${rep.colorFilters.length} sizes=${rep.subtitleSizes.length} cues=${rep.subtitleCoverage.cuesTotal} coverage=${rep.subtitleCoverage.coverageRatio} maxFlashHz=${rep.maxFlashHz}`);
writeFileSync(resolve(outDir, 'checker-report.json'), JSON.stringify({ contrastRatio: rep.contrastRatio, checker: rep.checker, subtitleCoverage: rep.subtitleCoverage, issues: rep.issues, limits: rep.limits }, null, 2) + '\n');

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
let expectedHttp = 0;
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 422')) { expectedHttp++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(420); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) {
  await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang);
  await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 });
  await page.waitForTimeout(250);
}
async function openA11y(lang = 'fa', weak = false) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=${weak ? 1 : 0}&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  if ((await page.locator('[data-a11y-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'دسترس‌پذیری' : 'Accessibility';
    const rail = page.locator(`button.rail-btn[aria-label="${label}"]`);
    if ((await rail.count()) > 0) await rail.first().evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  if ((await page.locator('[data-a11y-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'دسترس‌پذیری' : 'Accessibility';
    const tab = page.locator('.tab-list button').filter({ hasText: label });
    if ((await tab.count()) > 0) await tab.first().evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-a11y-panel]', { timeout: 10000 });
  await page.waitForTimeout(700);
}
async function scrollTo(sel) { const loc = page.locator(sel); if (await loc.count()) await loc.first().scrollIntoViewIfNeeded(); await page.waitForTimeout(250); }
async function loadPresetUi(id) {
  await page.locator(`[data-a11y-preset="${id}"]`).evaluate((el) => el.click());
  await page.waitForTimeout(200);
  await page.locator('[data-a11y-preview]').evaluate((el) => el.click());
  await page.waitForSelector('[data-a11y-diff]', { timeout: 15000 });
  await page.waitForTimeout(250);
}

await openA11y('fa', false);
flow.push(`UI a11y panel fa: presets=${await page.locator('[data-a11y-preset]').count()} checker=${await page.locator('[data-a11y-check-row]').count()} contrast="${(await page.locator('[data-a11y-contrast]').innerText()).trim()}" cues=${await page.locator('[data-a11y-cue]').count()}`);
await shot('a11y-empty-fa');
await switchLang('en');
await shot('a11y-empty-en');
await switchLang('fa');

// Keyboard-only walkthrough: Tab through 18 controls, log active element + focus outline.
for (let i = 0; i < 18; i++) {
  await page.keyboard.press('Tab');
  await page.waitForTimeout(60);
  const info = await page.evaluate(() => {
    const el = document.activeElement;
    if (!el) return { tag: 'none', label: '', outline: '' };
    const cs = getComputedStyle(el);
    const label = el.getAttribute('aria-label') || el.textContent?.trim().replace(/\s+/g, ' ').slice(0, 40) || '';
    return { tag: el.tagName.toLowerCase(), label, outline: `${cs.outlineStyle} ${cs.outlineWidth} ${cs.outlineColor}`, visible: el.getBoundingClientRect().width > 0 };
  });
  kb.push(`tab ${i + 1}: <${info.tag}> "${info.label}" visible=${info.visible} focus=${info.outline}`);
}
await shot('a11y-keyboard-focus-fa');

// 200% UI scale test.
await scrollTo('[data-a11y-maker]');
await page.locator('[data-a11y-ui-scale]').fill('1.6');
await page.locator('[data-a11y-ui-scale]').dispatchEvent('input');
await page.waitForTimeout(350);
const zoom = await page.evaluate(() => ({ zoom: document.body.style.zoom, overflow: document.documentElement.scrollWidth > document.documentElement.clientWidth + 2 }));
flow.push(`UI 160% scale: zoom=${zoom.zoom} horizontalOverflow=${zoom.overflow}`);
await shot('a11y-zoom160-fa');
await page.locator('[data-a11y-ui-scale]').fill('1');
await page.locator('[data-a11y-ui-scale]').dispatchEvent('input');
await page.waitForTimeout(250);

// Color filter preview on the 3D canvas.
await loadPresetUi('colorblind_deutan');
const filterInfo = await page.evaluate(() => {
  const c = document.querySelector('.canvas-wrap canvas');
  return { filter: c?.style.filter ?? '', attr: c?.dataset.a11yFilter ?? '' };
});
flow.push(`UI colorblind preview: canvasFilter="${filterInfo.filter}" attr=${filterInfo.attr} diff="${(await page.locator('[data-a11y-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 120)}"`);
await shot('a11y-colorfilter-fa');
await switchLang('en');
await shot('a11y-colorfilter-en');
await switchLang('fa');

// Low vision high contrast + large subtitles.
await loadPresetUi('low_vision');
flow.push(`UI low vision: contrast="${(await page.locator('[data-a11y-contrast]').innerText()).trim()}" highContrastClass=${await page.evaluate(() => document.body.classList.contains('a11y-high-contrast'))}`);
await shot('a11y-lowvision-fa');
await switchLang('en');
await shot('a11y-lowvision-en');
await switchLang('fa');

// Remap + touch alternatives + standard preset.
await loadPresetUi('standard');
for (const action of ['jump', 'run', 'restart']) {
  await page.locator(`[data-a11y-key="${action}"]`).fill(action === 'jump' ? 'J' : action === 'run' ? 'Shift' : 'R');
  await page.locator(`[data-a11y-key="${action}"]`).dispatchEvent('change');
}
await page.locator('[data-a11y-touch="jump"]').fill('jump_button');
await page.locator('[data-a11y-touch="jump"]').dispatchEvent('change');
await page.locator('[data-a11y-preview]').evaluate((el) => el.click());
await page.waitForTimeout(500);
await scrollTo('[data-a11y-remap]');
flow.push(`UI remap rows=${await page.locator('[data-a11y-action]').count()} jumpKey="${await page.locator('[data-a11y-key="jump"]').inputValue()}" touchAlt="${await page.locator('[data-a11y-touch="jump"]').inputValue()}" diff="${(await page.locator('[data-a11y-diff]').innerText()).replace(/\s+/g, ' ').slice(0, 140)}"`);
await shot('a11y-remap-fa');
await switchLang('en');
await shot('a11y-remap-en');
await switchLang('fa');
await scrollTo('[data-a11y-cues]');
await shot('a11y-subtitles-fa');
await switchLang('en');
await shot('a11y-subtitles-en');
await switchLang('fa');

// Apply remap config via UI, verify hash change + undo restore.
const hBefore = await hash();
await page.locator('[data-a11y-apply]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) !== hBefore) break; await sleep(150); }
const hApplied = await hash();
flow.push(`UI apply remap: hash ${hBefore.slice(0, 12)}→${hApplied.slice(0, 12)} changed=${hApplied !== hBefore}`);
await sleep(700);
await page.waitForSelector('[data-a11y-undo]:not([disabled])', { timeout: 10000 });
await page.locator('[data-a11y-undo]').evaluate((el) => el.click());
for (let i = 0; i < 100; i++) { if ((await hash()) === hBefore) break; await sleep(150); }
flow.push(`UI undo remap: restored=${(await hash()) === hBefore}`);

// Seeded low-contrast violation visible as translated error.
await sleep(500);
await scrollTo('[data-a11y-maker]');
await page.locator('[data-a11y-text]').fill('#252525');
await page.locator('[data-a11y-text]').dispatchEvent('input');
await page.locator('[data-a11y-bg]').fill('#202020');
await page.locator('[data-a11y-bg]').dispatchEvent('input');
await page.locator('[data-a11y-preview]').evaluate((el) => el.click());
await page.waitForSelector('[data-a11y-error]', { timeout: 10000 });
flow.push(`UI seeded low contrast error fa="${(await page.locator('[data-a11y-error]').innerText()).replace(/\s+/g, ' ')}"`);
await shot('a11y-error-fa');
await switchLang('en');
flow.push(`UI seeded low contrast error en="${(await page.locator('[data-a11y-error]').innerText()).replace(/\s+/g, ' ')}"`);
await shot('a11y-error-en');
await switchLang('fa');
// Reload clean panel and capture weak/ultra.
await openA11y('fa', true);
flow.push(`UI weak fa checker=${await page.locator('[data-a11y-check-row]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('a11y-weak-fa');
await switchLang('en');
await shot('a11y-weak-en');
await switchLang('fa');
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await openA11y('fa', false);
flow.push(`UI ultra fa checker=${await page.locator('[data-a11y-check-row]').count()} fps="${(await page.locator('[data-fps]').innerText()).trim()}"`);
await shot('a11y-ultra-fa');
await switchLang('en');
await shot('a11y-ultra-en');
await switchLang('fa');
flow.push(`console errors=${consoleErrors.length} expected422=${expectedHttp}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// API evidence: agent gate + accessibility_check.
const hA = await hash();
const agentUn = await post(`/api/projects/${pid}/accessibility/apply`, { accessibilityConfig: presets.colorblind_deutan.config, confirmed: false, actor: { kind: 'agent', tool: 'set_accessibility', tokenCost: 8 } });
apiLog.push(`agent set_accessibility unconfirmed: status=${agentUn.status} code=${agentUn.data?.error?.code} tool=${agentUn.data?.error?.tool} cost=${agentUn.data?.error?.cost} hashUnchanged=${(await hash()) === hA}`);
const agentOk = await post(`/api/projects/${pid}/accessibility/apply`, { accessibilityConfig: presets.colorblind_deutan.config, confirmed: true, actor: { kind: 'agent', tool: 'set_accessibility', tokenCost: 8 } });
apiLog.push(`agent set_accessibility confirmed: status=${agentOk.status} audit actor=${agentOk.data?.outcome?.audit?.actorKind} tool=${agentOk.data?.outcome?.audit?.tool} cost=${agentOk.data?.outcome?.audit?.tokenCost}`);
const tools = await get('/api/agent/tools');
apiLog.push(`agent tools has accessibility_check=${tools.text.includes('accessibility_check')}`);
saveLogs();

// Godot Play demo with subtitle + colour filter fa/en.
const playCfg = { ...presets.colorblind_deutan.config };
playCfg.subtitleSize = 'large';
playCfg.subtitleBackground = 0.8;
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset: 'ultra' }], confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/accessibility/apply`, { accessibilityConfig: playCfg, confirmed: true, actor: { kind: 'user' } });
await post(`/api/projects/${pid}/codegen`, {});
const genDir = resolve(dataDir, 'projects', `${pid}.triadia`, 'generated', 'godot');
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `movie-${lang}`);
  rmSync(framesDir, { recursive: true, force: true }); mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const t0 = Date.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '10', '--quit-after', '30', '--', '--skip-menu=1', '--a11y-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s48-xdg-${lang}`) } });
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  [16, 24].forEach((idx, i) => { if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `a11y-play-${lang}-${i + 1}.png`)); });
  const text = `${mv.stdout || ''}${mv.stderr || ''}`;
  perf.push(`Godot Play a11y ${lang}: frames=${frames.length} exit=${mv.status} ${Date.now() - t0} ms wall scriptErrors=${/SCRIPT ERROR|Parse Error/.test(text)} shaderErrors=${/SHADER ERROR|shader error/i.test(text)} subtitle=${text.includes('TRIADIA_A11Y_SUBTITLE')} filter=${text.includes('TRIADIA_A11Y_FILTER:name=deuteranopia:active=true')}`);
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), text);
  rmSync(framesDir, { recursive: true, force: true });
}
const testLog = [];
for (const lang of ['fa', 'en']) {
  const run = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', lang, '--quit-after', '40', '--', '--skip-menu=1', '--a11y-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s48-xdg-test-${lang}`) } });
  const text = `${run.stdout || ''}${run.stderr || ''}`;
  testLog.push(`--- headless a11y-test ${lang} exit=${run.status} ---`);
  testLog.push(text.split('\n').filter((l) => l.includes('TRIADIA_A11Y')).join('\n'));
  perf.push(`Godot headless a11y ${lang}: exit=${run.status} ok=${text.includes('ok=true')}`);
}
writeFileSync(resolve(outDir, 'a11y-test.log'), testLog.join('\n') + '\n');
saveLogs();

// Linux export + exported binary a11y selftest.
const start = await post(`/api/projects/${pid}/export/start`, { target: 'linux', format: 'folder', confirmed: true, actor: { kind: 'user' } });
let status = start.data?.job?.status ?? start.data?.status;
for (let i = 0; i < 300 && status !== 'done' && status !== 'error'; i++) { await sleep(500); const st = (await get(`/api/projects/${pid}/export/status`)).data; status = st?.job?.status ?? status; }
const projDir = resolve(dataDir, 'projects', `${pid}.triadia`);
const exps = [];
function walk(dir) { if (!existsSync(dir)) return; for (const f of readdirSync(dir, { withFileTypes: true })) { const p = resolve(dir, f.name); if (f.isDirectory()) walk(p); else if (f.name.endsWith('.x86_64')) exps.push(p); } }
walk(resolve(projDir, 'exports', 'linux'));
const expLines = [`export start status=${start.status} final=${status} artifact=${exps[0] ?? 'none'}`];
if (exps[0]) {
  const stat = spawnSync('stat', ['-c', '%s', exps[0]], { encoding: 'utf8' }).stdout.trim();
  const sh = spawnSync('sha256sum', [exps[0]], { encoding: 'utf8' }).stdout.split(' ')[0];
  expLines.push(`artifact=${exps[0]} bytes=${stat} sha256=${sh}`);
  for (const lang of ['fa', 'en']) {
    const run = spawnSync(exps[0], ['--headless', '--language', lang, '--quit-after', '40', '--', '--skip-menu=1', '--a11y-test=1'], { encoding: 'utf8', timeout: 60000, env: { ...process.env, XDG_DATA_HOME: resolve('/tmp/opencode', `s48-xdg-exp-${lang}`) } });
    const text = `${run.stdout || ''}${run.stderr || ''}`;
    expLines.push(`--- exported binary ${lang} exit=${run.status} ---`);
    expLines.push(text.split('\n').filter((l) => l.includes('TRIADIA_A11Y') || l.includes('TRIADIA_LOCALE')).join('\n'));
  }
}
writeFileSync(resolve(outDir, 'export-smoke.log'), expLines.join('\n') + '\n');

const shots = ['a11y-empty-fa','a11y-empty-en','a11y-keyboard-focus-fa','a11y-zoom160-fa','a11y-colorfilter-fa','a11y-colorfilter-en','a11y-lowvision-fa','a11y-lowvision-en','a11y-remap-fa','a11y-remap-en','a11y-subtitles-fa','a11y-subtitles-en','a11y-error-fa','a11y-error-en','a11y-weak-fa','a11y-weak-en','a11y-ultra-fa','a11y-ultra-en','a11y-play-fa-1','a11y-play-fa-2','a11y-play-en-1','a11y-play-en-2'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-48-${s}.png`));
console.log(flow.join('\n')); console.log(apiLog.join('\n')); console.log(perf.join('\n')); console.log(expLines.join('\n'));
process.exit(consoleErrors.length ? 1 : 0);
