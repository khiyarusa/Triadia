import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, rmSync, readdirSync, statSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || resolve(process.env.HOME || '', '.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64');
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43136';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s36';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-36');
mkdirSync(outDir, { recursive: true });
const flow = [], phoneLog = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function api(path, init) { const res = await fetch(`${base}${path}`, init); const text = await res.text(); let data = null; try { data = JSON.parse(text); } catch {} return { status: res.status, data, text }; }
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const get = (path) => api(path);
function saveLogs() { writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n'); writeFileSync(resolve(outDir, 'phone-playtest.log'), phoneLog.join('\n') + '\n'); }

const created = await post('/api/projects', { nameFa: 'لمسی', nameEn: 'Touch', template: 'slice' });
const pid = created.data.project.id;
const p0 = (await get(`/api/projects/${pid}`)).data;
flow.push(`created slice project ${pid}; hash=${p0.hash.slice(0, 12)} actions=${((await get(`/api/projects/${pid}/touch`)).data.guidance ?? []).join(',')}`);

const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
const page = await (await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 })).newPage();
page.setDefaultTimeout(60000);
const consoleErrors = []; let expected = 0;
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => { if (m.type() !== 'error') return; if (m.text().includes('status of 409') || m.text().includes('status of 400') || m.text().includes('status of 422')) { expected++; return; } consoleErrors.push(`console: ${m.text()}`); });
async function shot(name) { await page.evaluate(() => document.fonts.ready); await page.waitForTimeout(320); await page.screenshot({ path: `${outDir}/${name}.png` }); flow.push(`captured ${name}.png`); saveLogs(); }
async function switchLang(lang) { await page.evaluate((t) => { const b = document.querySelectorAll('.top-actions .lang button'); b[t === 'fa' ? 0 : 1]?.click(); }, lang); await page.waitForFunction((t) => document.documentElement.lang === t, lang, { timeout: 30000 }); await page.waitForTimeout(260); }
async function waitUntil(fn, label, tries = 300, ms = 150) { for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); } throw new Error(`timeout waiting for ${label}`); }
const getProject = async () => (await get(`/api/projects/${pid}`)).data;
async function openTouch(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${pid}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  const label = lang === 'fa' ? 'لمسی' : 'Touch';
  await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
  await page.waitForSelector('[data-touch-panel]', { timeout: 9000 });
  await waitUntil(async () => (await page.locator('[data-touch-control]').count()) > 0, 'touch frame loaded', 120, 150);
}
async function setInput(sel, value) {
  const el = page.locator(sel).first();
  await el.evaluate((node, v) => { node.value = String(v); node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true })); }, value);
  await page.waitForTimeout(180);
}

await openTouch('fa');
const matrixRows = await page.locator('[data-touch-matrix-row]').count();
flow.push(`touch panel loaded (fa RTL): frame=${await page.locator('[data-touch-frame]').getAttribute('data-touch-frame')} controls=${await page.locator('[data-touch-control]').count()} matrixRows=${matrixRows} presets=${await page.locator('[data-touch-preset]').count()}`);
await shot('panel-fa');
await switchLang('en');
await shot('panel-en');
await switchLang('fa');

// Choose twin-stick preset, drag the joystick, check matrix safe.
await page.locator('[data-touch-preset="twin_stick"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-touch-preset="twin_stick"]').evaluate((el) => el.classList.contains('active'))), 'preset twin_stick selected');
await page.waitForTimeout(500);
const knob = page.locator('[data-touch-control="move_joystick"]');
const knobBox = await knob.boundingBox();
const frameBox = await page.locator('[data-touch-frame]').boundingBox();
if (knobBox && frameBox) {
  await page.mouse.move(knobBox.x + knobBox.width / 2, knobBox.y + knobBox.height / 2);
  await page.mouse.down();
  await page.mouse.move(frameBox.x + frameBox.width * 0.42, frameBox.y + frameBox.height * 0.78, { steps: 6 });
  await page.mouse.up();
}
await page.waitForTimeout(700);
const frameReport = await page.evaluate(() => ({
  frame: document.querySelector('[data-touch-frame]')?.getAttribute('data-touch-frame'),
  controls: [...document.querySelectorAll('[data-touch-control]')].map((e) => e.getAttribute('data-touch-control')),
  unsafe: [...document.querySelectorAll('[data-touch-matrix-row].bad')].length,
  issues: [...document.querySelectorAll('[data-touch-issue]')].map((e) => e.getAttribute('data-touch-issue'))
}));
flow.push(`twin-stick preview: frame=${frameReport.frame} controls=${frameReport.controls.join('/')} unsafeRows=${frameReport.unsafe} issues=${frameReport.issues.join(',') || 'none'}`);
await shot('twin-stick-fa');
await switchLang('en');
await shot('twin-stick-en');
await switchLang('fa');

// Left-handed mirror and tap-to-move preset.
await page.locator('[data-touch-left-handed]').evaluate((el) => el.click());
await page.waitForTimeout(600);
const leftActive = await page.locator('[data-touch-left-handed]').isChecked();
await shot('left-handed-fa');
await page.locator('[data-touch-preset="tap_to_move"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-touch-preset="tap_to_move"]').evaluate((el) => el.classList.contains('active'))), 'tap_to_move selected');
await page.waitForTimeout(500);
flow.push(`leftHanded=${leftActive} tap-to-move controls=${await page.locator('[data-touch-control]').count()} controlsList=${(await page.locator('[data-touch-control]').evaluateAll((els) => els.map((e) => e.getAttribute('data-touch-control')))).join('/')}`);
await shot('tap-to-move-fa');
await switchLang('en');
await shot('tap-to-move-en');
await switchLang('fa');

// Apply layout through Command Bus.
const hBefore = (await getProject()).hash;
await page.locator('[data-touch-left-handed]').evaluate((el) => el.click());
await page.waitForTimeout(500);
await page.locator('[data-touch-preset="joystick_buttons"]').evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-touch-preset="joystick_buttons"]').evaluate((el) => el.classList.contains('active'))), 'joystick_buttons selected');
await page.waitForTimeout(500);
await page.locator('[data-touch-apply]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).hash !== hBefore, 'touch config applied');
const pApplied = await getProject();
flow.push(`applied joystick_buttons via Command Bus hash=${hBefore.slice(0, 12)}->${pApplied.hash.slice(0, 12)} preset=${pApplied.project.touch.preset} haptics=${pApplied.project.touch.haptics}`);
// Hide jump button -> keyboard-only warning in UI.
let jumpRow = page.locator('[data-touch-control-row="btn_jump"]');
if ((await jumpRow.count()) === 0) {
  const btnId = await page.locator('[data-touch-control-row]').evaluateAll((rows) => rows.find((r) => r.textContent?.includes('jump'))?.getAttribute('data-touch-control-row'));
  if (btnId) jumpRow = page.locator(`[data-touch-control-row="${btnId}"]`);
}
await jumpRow.locator('[data-touch-select]').evaluate((el) => el.click());
await page.waitForTimeout(250);
await jumpRow.locator('input[type="checkbox"]').nth(1).evaluate((el) => el.click());
await waitUntil(async () => (await page.locator('[data-touch-issue="TOUCH_KEYBOARD_ONLY"]').count()) > 0, 'keyboard-only warning shown', 100, 150);
const warnText = (await page.locator('[data-touch-issues]').innerText()).replace(/\s+/g, ' ').slice(0, 220);
flow.push(`keyboard-only warning: "${warnText}"`);
await shot('keyboard-only-warning-fa');
await switchLang('en');
await shot('keyboard-only-warning-en');
await switchLang('fa');
// Undo applied layout via API restores pre-apply hash.
const undo = await post(`/api/projects/${pid}/undo`, undefined);
phoneLog.push(`undo applied layout status=${undo.status} hashRestored=${undo.data?.hash === hBefore}`);
// API preview matrix summary for all presets.
for (const preset of ['twin_stick', 'joystick_buttons', 'tap_to_move', 'swipe_camera']) {
  const res = await post(`/api/projects/${pid}/touch/preview`, { preset, orientation: 'auto', leftHanded: false, resetLayout: true, haptics: true, safeMarginPx: 12, controlScale: 1.0, opacity: 0.72 });
  const m = res.data.matrix ?? [];
  phoneLog.push(`matrix ${preset}: safe=${m.every((x) => x.safeAreaOk)} hudOverlap=${m.some((x) => x.hudOverlap)} minSize=${Math.min(...m.map((x) => x.minSizePx)).toFixed(0)}px cases=${m.length} uncovered=${(res.data.uncovered ?? []).length}`);
}
// Keep applied configuration for Godot capture: apply joystick_buttons final.
await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setTouchConfig', touch: (await post(`/api/projects/${pid}/touch/preview`, { preset: 'joystick_buttons', orientation: 'auto', leftHanded: false, resetLayout: true, haptics: true, safeMarginPx: 12, controlScale: 1.0, opacity: 0.72 })).data.config }], actor: { kind: 'user' } });
flow.push(`console errors=${consoleErrors.length} expected409/422=${expected}`);
writeFileSync(resolve(outDir, 'console.log'), consoleErrors.length ? consoleErrors.join('\n') + '\n' : 'console errors: 0\n');
saveLogs();
await browser.close();

// Godot codegen + headless touch selftest + phone-sized Play screenshots.
const codegenRes = await post(`/api/projects/${pid}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status}`);
const genDir = resolve(dataDir, 'projects', `${pid}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-touch');
rmSync(xdgDir, { recursive: true, force: true });
const imp = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${imp.stdout || ''}${imp.stderr || ''}\nexit=${imp.status}\n`);
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--touch-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-touch-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
phoneLog.push(`headless touch selftest exit=${selftest.status} errors=${/SCRIPT ERROR|Parse Error/.test(stLog)} ready=${stLog.includes('TRIADIA_TOUCH_READY')} map=${stLog.includes(':ok=true')} multi=${stLog.includes('TRIADIA_TOUCH_TEST_MULTI')} release=${stLog.includes('TRIADIA_TOUCH_TEST_RELEASE')} interrupt=${stLog.includes('TRIADIA_TOUCH_TEST_INTERRUPT:paused=true:resumed=true:idle=true')} safe=${stLog.includes('TRIADIA_TOUCH_TEST_SAFE:ok=true')} done=${stLog.includes('TRIADIA_TOUCH_TEST_DONE')}`);

for (const lang of ['fa', 'en']) {
  for (const [orient, W, H] of [['portrait', 390, 844], ['landscape', 844, 390]]) {
    const phoneGen = resolve(dataDir, `godot-phone-${orient}`);
    rmSync(phoneGen, { recursive: true, force: true });
    spawnSync('cp', ['-r', genDir, phoneGen]);
    const pg = resolve(phoneGen, 'project.godot');
    const pgText = readFileSync(pg, 'utf8')
      .replace(/window\/size\/viewport_width=\d+/, `window/size/viewport_width=${W}`)
      .replace(/window\/size\/viewport_height=\d+/, `window/size/viewport_height=${H}`);
    writeFileSync(pg, pgText);
    const framesDir = resolve(outDir, `frames-${orient}-${lang}`);
    rmSync(framesDir, { recursive: true, force: true });
    mkdirSync(framesDir, { recursive: true });
    const prefix = resolve(framesDir, 'frame.png');
    const xdgMovie = resolve(dataDir, `xdg-touch-${orient}-${lang}`);
    rmSync(xdgMovie, { recursive: true, force: true });
    spawnSync(GODOT, ['--headless', '--path', phoneGen, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
    const screenH = Math.max(H, 480) + 100;
    const mv = spawnSync('xvfb-run', ['-a', '-s', `-screen 0 1280x${screenH}x24`, GODOT, '--path', phoneGen, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', `${W}x${H}`, '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '6', '--', '--skip-menu=1', '--touch-demo=1'], { encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: xdgMovie } });
    const mvLog = `${mv.stdout || ''}${mv.stderr || ''}`;
    writeFileSync(resolve(outDir, `godot-phone-${orient}-${lang}.log`), mvLog + `\nexit=${mv.status}\n`);
    const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
    const pick = frames[frames.length - 1];
    if (pick) copyFileSync(resolve(framesDir, pick), resolve(outDir, `phone-${orient}-${lang}.png`));
    const dim = pick ? spawnSync('python3', ['-c', `from PIL import Image; import sys; im=Image.open(sys.argv[1]); print(f"{im.width}x{im.height}")`, resolve(framesDir, pick)], { encoding: 'utf8' }).stdout.trim() : 'none';
    phoneLog.push(`Godot Play ${orient} ${lang} ${W}x${H}: frames=${frames.length} actual=${dim} exit=${mv.status} errors=${/SCRIPT ERROR|Parse Error/.test(mvLog)} ready=${mvLog.includes('TRIADIA_TOUCH_READY')} touchDemo=${mvLog.includes('TRIADIA_TOUCH_READY')}`);
    try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  }
}
saveLogs();
const shots = ['panel-fa', 'panel-en', 'twin-stick-fa', 'twin-stick-en', 'left-handed-fa', 'tap-to-move-fa', 'tap-to-move-en', 'keyboard-only-warning-fa', 'keyboard-only-warning-en', 'phone-portrait-fa', 'phone-portrait-en', 'phone-landscape-fa', 'phone-landscape-en'];
for (const s of shots) if (existsSync(resolve(outDir, `${s}.png`))) copyFileSync(resolve(outDir, `${s}.png`), resolve('screenshots', `stage-36-${s}.png`));
console.log(flow.join('\n'));
console.log(phoneLog.join('\n'));
console.log(consoleErrors.length ? `ERRORS: ${consoleErrors.join(' | ')}` : 'no console errors');
