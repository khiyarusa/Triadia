import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, rmSync, readdirSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || resolve(process.env.HOME || '', '.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64');
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43135';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s35';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-35');
mkdirSync(outDir, { recursive: true });
const flow = [], locPath = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'localisation-path.log'), locPath.join('\n') + '\n');
}

const created = await post('/api/projects', { nameFa: 'ترجمه', nameEn: 'Localisation', template: 'slice' });
const pid = created.data.project.id;
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'applyAdventureTemplate', variant: 'village', seed: 24 }], confirmed: true, actor: { kind: 'user' } });
const p0 = (await get(`/api/projects/${pid}`)).data;
flow.push(`created project ${pid}; applied village template hash=${p0.hash.slice(0, 12)} dialogues=${p0.project.adventure.dialogues.length}`);
// Add one UI string entry through the Rust core import endpoint.
await post(`/api/projects/${pid}/translations/import`, { entries: [{ key: 'strings.test.greeting', fa: 'سلام ۱۲۳', en: 'Hello 123', source: 'strings' }], actor: { kind: 'user' } });

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() !== 'error') return;
  if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; }
  consoleErrors.push(`console: ${m.text()}`);
});
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(320); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(260); }
async function waitUntil(fn, label, tries = 300, ms = 150) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
const getProject = async () => (await get(`/api/projects/${pid}`)).data;
async function openLoc(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  const label = lang === 'fa' ? 'زبان' : 'Language';
  await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  await page.waitForSelector('[data-loc-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-graph-node]').count()) > 0, 'dialogue graph loaded', 120, 150);
}
async function setText(sel, value) {
  const el = page.locator(sel).first();
  await el.evaluate((node, v) => { node.value = v; node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true })); }, value);
  await page.waitForTimeout(150);
}
async function tab(name) { await page.locator(`[data-loc-tab="${name}"]`).evaluate((el) => el.click()); await page.waitForTimeout(450); }

await openLoc('fa');
const graphText = (await page.locator('[data-loc-graph-summary]').innerText()).replace(/\s+/g, ' ');
const treeName = await page.locator('[data-loc-tree]').inputValue();
flow.push(`dialogue editor loaded (fa RTL): ${graphText} nodes=${await page.locator('[data-graph-node]').count()} treeIndex=${treeName}`);
await shot('dialogue-editor-fa');
await switchLang('en');
await shot('dialogue-editor-en');
await switchLang('fa');

// Edit the selected line's Persian text, add a condition, live preview checks.
const selLine = await page.locator('[data-loc-line-editor]').getAttribute('data-loc-line-editor');
await setText('[data-loc-text-fa]', 'سلام! به دهکده خوش اومدی. فانوس گم‌شده رو دیدی؟ ۱۲۳');
await page.locator('[data-loc-add-condition]').evaluate((el) => el.click());
await page.waitForTimeout(250);
await setText('[data-loc-box-chars]', '16');
await setText('[data-loc-box-lines]', '1');
await page.waitForTimeout(700);
const checkFa = (await page.locator('[data-loc-check-fa]').innerText()).replace(/\s+/g, ' ');
const checkEn = (await page.locator('[data-loc-check-en]').innerText()).replace(/\s+/g, ' ');
flow.push(`live preview checks line=${selLine}: fa="${checkFa.slice(0, 220)}" en="${checkEn.slice(0, 160)}"`);
await shot('preview-overflow-fa');
await switchLang('en');
await shot('preview-overflow-en');
await switchLang('fa');
await setText('[data-loc-box-chars]', '42');
await setText('[data-loc-box-lines]', '3');
await page.waitForTimeout(400);
// Apply dialogue through the Command Bus.
const hBefore = (await getProject()).hash;
await page.locator('[data-loc-apply-dialogue]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).hash !== hBefore, 'dialogue applied', 200, 150);
const pApplied = await getProject();
const condCount = pApplied.project.adventure.dialogues[0].lines.find((l) => l.id === selLine)?.conditions?.length ?? -1;
flow.push(`applied dialogue: line=${selLine} conditions=${condCount} hash=${hBefore.slice(0, 12)}->${pApplied.hash.slice(0, 12)}`);
await shot('dialogue-applied-fa');

// String table: create a missing translation and inspect the report.
await tab('strings');
await waitUntil(async () => (await page.locator('[data-loc-string]').count()) > 0, 'string rows loaded');
flow.push(`string table rows=${await page.locator('[data-loc-string]').count()}`);
await setText('[data-loc-string="game.title"] [data-loc-string-en]', '');
await page.locator('[data-loc-save-strings]').evaluate((el) => el.click());
await waitUntil(async () => {
  const p = await getProject();
  return p.project.strings.en?.['game.title'] === '';
}, 'string table saved');
await page.locator('[data-loc-tab="strings"]').evaluate((el) => el.click());
await page.waitForTimeout(400);
const missingText = (await page.locator('[data-missing-report]').innerText()).replace(/\s+/g, ' ').slice(0, 220);
flow.push(`missing report after clearing game.title en: "${missingText}" missingRows=${await page.locator('[data-loc-missing]').count()}`);
await shot('missing-report-fa');
await switchLang('en');
await shot('missing-report-en');
await switchLang('fa');
// Validate report endpoint sees the missing key.
const locAfterMissing = (await get(`/api/projects/${pid}/localisation`)).data;
locPath.push(`missing report API: checked=${locAfterMissing.report.checked} missing=${locAfterMissing.report.missing.length} hasGameTitleEn=${locAfterMissing.report.missing.some((m) => m.key === 'strings.game.title' && m.locale === 'en')}`);
await post(`/api/projects/${pid}/undo`, undefined);
await page.reload({ waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(400);
if ((await page.locator('[data-loc-panel]').count()) === 0) {
  await page.locator('button.rail-btn[aria-label="زبان"]').evaluate((el) => el.click());
}
await page.waitForSelector('[data-loc-panel]', { timeout: 9000 });
await tab('files');

// Export files via the real server and import a modified JSON through the UI.
const jsonResp = await get(`/api/projects/${pid}/translations/export?format=json`);
const csvResp = await get(`/api/projects/${pid}/translations/export?format=csv`);
const expJson = JSON.parse(jsonResp.text);
const choiceKey = expJson.entries.find((e) => e.key.startsWith('dialogue.') && e.key.includes('.choice.'))?.key;
const expMod = JSON.parse(jsonResp.text);
for (const e of expMod.entries) {
  if (e.key === 'strings.test.greeting') e.en = '';
  if (e.key === choiceKey) { e.fa = 'انتخاب ترجمه‌شده'; e.en = 'Translated choice'; }
}
locPath.push(`export JSON entries=${expJson.entries.length} format=${expJson.format}; CSV lines=${csvResp.text.trim().split('\n').length} starts=${csvResp.text.slice(0, 22)}`);
await page.locator('[data-loc-import-format]').evaluate((el) => { el.value = 'json'; el.dispatchEvent(new Event('change', { bubbles: true })); });
await setText('[data-loc-import-content]', JSON.stringify(expMod));
await page.locator('[data-loc-import]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-loc-import-result]').count()) > 0, 'translation import result', 150, 150);
const importResTxt = (await page.locator('[data-loc-import-result]').innerText()).replace(/\s+/g, ' ');
const pImported = await getProject();
const changedStringEmpty = pImported.project.strings.en?.['test.greeting'] === '';
const importedMissing = (await get(`/api/projects/${pid}/localisation`)).data.report.missing.some((m) => m.key === 'strings.test.greeting' && m.locale === 'en');
flow.push(`UI import: "${importResTxt}" testGreetingEnCleared=${changedStringEmpty} missingReportHasIt=${importedMissing} changedChoiceKey=${choiceKey} hash=${pImported.hash.slice(0, 12)}`);
await shot('translation-import-fa');
await switchLang('en');
await shot('translation-import-en');
await switchLang('fa');
const undoImp = await post(`/api/projects/${pid}/undo`, undefined);
locPath.push(`undo import status=${undoImp.status} hashRestored=${undoImp.data?.hash === pApplied.hash}`);
// API round-trip identity before Godot capture.
const hRound = (await getProject()).hash;
const csvBody = { format: 'csv', content: csvResp.text, actor: { kind: 'user' } };
const cr = await post(`/api/projects/${pid}/translations/import`, csvBody);
locPath.push(`API CSV roundtrip status=${cr.status} hashIdentity=${(await getProject()).hash === hRound}`);
const jr = await post(`/api/projects/${pid}/translations/import`, { format: 'json', content: jsonResp.text, actor: { kind: 'user' } });
locPath.push(`API JSON roundtrip status=${jr.status} hashIdentity=${(await getProject()).hash === hRound}`);
const chk1 = await post(`/api/projects/${pid}/localisation/check`, { text: 'سلام \uFE8D\uFE8E', locale: 'fa', widthChars: 20, maxLines: 2 });
const chk2 = await post(`/api/projects/${pid}/localisation/check`, { text: 'سلام دنیا ۱۲۳، خوبی؟', locale: 'fa', widthChars: 42, maxLines: 3 });
const chk3 = await post(`/api/projects/${pid}/localisation/check`, { text: 'این یک متن خیلی طولانی برای کادر کوچک است و باید سرریز تشخیص داده شود', locale: 'fa', widthChars: 12, maxLines: 1 });
locPath.push(`check presentation-form ok=${chk1.data.shaping.ok} code=${chk1.data.shaping.checks[0]?.code}`);
locPath.push(`check good fa ok=${chk2.data.shaping.ok} dir=${chk2.data.shaping.baseDirection} arabic=${chk2.data.shaping.arabicChars} overflow=${chk2.data.overflow.overflow}`);
locPath.push(`check long small box overflow=${chk3.data.overflow.overflow} lines=${chk3.data.overflow.estimatedLines}>${chk3.data.overflow.maxLines}`);
saveLogs();
flow.push(`console errors=${consoleErrors.length} expected409/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
await browser.close();
browser = null;

// Godot codegen, headless self-test, Play dialogue screenshots fa/en, export smoke.
const codegenRes = await post(`/api/projects/${pid}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
flow.push(`codegen hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length} dialogueResources=${codegenRes.data.report.files.filter((f) => f.startsWith('dialogues/')).length}`);
const genDir = resolve(dataDir, 'projects', `${pid}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--adventure-test=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
flow.push(`Godot headless selftest exit=${selftest.status} errors=${/SCRIPT ERROR|Parse Error|ERROR:/.test(stLog)} dialogue=${stLog.includes('TRIADIA_ADVENTURE_DIALOGUE')} done=${stLog.includes('TRIADIA_ADVENTURE_TEST_DONE')}`);
const xdgEn = resolve(dataDir, 'xdg-selftest-en');
rmSync(xdgEn, { recursive: true, force: true });
spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgEn } });
const selftestEn = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'en', '--', '--skip-menu=1', '--adventure-test=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgEn } });
const stEnLog = `${selftestEn.stdout || ''}${selftestEn.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest-en.log'), stEnLog + `\nexit=${selftestEn.status}\n`);
flow.push(`Godot headless selftest en exit=${selftestEn.status} errors=${/SCRIPT ERROR|Parse Error|ERROR:/.test(stEnLog)} rtlFalse=${stEnLog.includes(':rtl=false')}`);

for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `play-frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdgMovie = resolve(dataDir, `xdg-movie-${lang}`);
  rmSync(xdgMovie, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '54', '--', '--skip-menu=1', '--adventure-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
  const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-${lang}.log`), mvLog + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  flow.push(`Godot Play ${lang} frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|Parse Error/.test(mvLog)} dialogue=${mvLog.includes('TRIADIA_ADVENTURE_DIALOGUE')} choice=${mvLog.includes('TRIADIA_ADVENTURE_CHOICE')} rtl=${mvLog.includes('TRIADIA_ADVENTURE_READY')}`);
  const idx = frames[18] ? 18 : frames[Math.min(10, frames.length - 1)];
  if (frames[idx]) copyFileSync(resolve(framesDir, frames[idx]), resolve(outDir, `ingame-dialogue-${lang}.png`));
  if (frames[3]) copyFileSync(resolve(framesDir, frames[3]), resolve(outDir, `ingame-overview-${lang}.png`));
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
}
// Linux export smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'loc-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'loc-export.x86_64');
  const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 240000 });
  const size = existsSync(exe) ? statSync(exe).size : 0;
  writeFileSync(resolve(outDir, 'export-smoke.log'), `export exit=${ex.status} bytes=${size}\n${ex.stdout || ''}${ex.stderr || ''}\n`);
  const run = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', exe, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '960x540', '--language', 'fa', '--', '--skip-menu=1', '--adventure-test=1'], { encoding: 'utf8', timeout: 120000 });
  const runLog = `${run.stdout || ''}${run.stderr || ''}`;
  writeFileSync(resolve(outDir, 'export-smoke.log'), readFileSync(resolve(outDir, 'export-smoke.log'), 'utf8') + `exported run exit=${run.status} done=${runLog.includes('TRIADIA_ADVENTURE_TEST_DONE')} errors=${/SCRIPT ERROR|Parse Error/.test(runLog)}\n${runLog}\n`);
  flow.push(`export smoke exit=${ex.status} bytes=${size} runExit=${run.status} done=${runLog.includes('TRIADIA_ADVENTURE_TEST_DONE')}`);
  try { rmSync(exe, { force: true }); } catch {}
}
saveLogs();
const shots = ['dialogue-editor-fa', 'dialogue-editor-en', 'preview-overflow-fa', 'preview-overflow-en', 'dialogue-applied-fa', 'missing-report-fa', 'missing-report-en', 'translation-import-fa', 'translation-import-en', 'ingame-dialogue-fa', 'ingame-dialogue-en', 'ingame-overview-fa', 'ingame-overview-en'];
for (const s of shots) {
  if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-35-${s}.png`));
}
console.log(flow.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
