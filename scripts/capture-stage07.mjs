import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, statSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME =
  process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT =
  process.env.TRIADIA_GODOT_BIN ||
  `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43113';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-07');
mkdirSync(outDir, { recursive: true });

const flow = [];
const perf = [];

async function api(path, init) {
  const res = await fetch(`${base}${path}`, init);
  const data = await res.json().catch(() => null);
  return { status: res.status, data };
}

async function post(path, body) {
  return api(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body)
  });
}

// 1) Create the slice project and generate the Godot project.
const created = await post('/api/projects', {
  nameFa: 'برش بازی سه‌بعدی',
  nameEn: 'Slice play',
  template: 'slice'
});
const projectId = created.data.project.id;
flow.push(`created slice project via core: ${projectId}`);
const gen1 = await post(`/api/projects/${projectId}/codegen`);
if (gen1.status !== 200) throw new Error(`codegen failed: ${JSON.stringify(gen1.data)}`);
flow.push(`codegen balanced: ${gen1.data.report.generatedHash.slice(0, 12)} (${gen1.data.report.files.length} files)`);
const genDir = dataDir
  ? resolve(dataDir, 'projects', `${projectId}.triadia`, 'generated', 'godot')
  : resolve('docs/evidence/stage-07/godot');

// 2) Godot headless import + automated playthrough (balanced preset).
const importRes = spawnSync(
  GODOT,
  ['--headless', '--path', genDir, '--import'],
  { encoding: 'utf8' }
);
writeFileSync(
  resolve(outDir, 'headless-import.log'),
  `${importRes.stdout || ''}${importRes.stderr || ''}\nimport-exit=${importRes.status}\n`
);
flow.push(`godot headless import exit=${importRes.status}`);
const playthroughScript = resolve(process.cwd(), 'scripts/godot-playthrough.gd');
const pt1 = spawnSync(
  GODOT,
  ['--headless', '--fixed-fps', '60', '--path', genDir, '--script', playthroughScript],
  { encoding: 'utf8', timeout: 60000 }
);
const pt1Out = `${pt1.stdout || ''}${pt1.stderr || ''}\nplaythrough-exit=${pt1.status}\n`;
writeFileSync(resolve(outDir, 'playthrough.log'), pt1Out);
const pt1Win = pt1Out.split('\n').find((l) => l.startsWith('TRIADIA_PLAYTEST_WIN'));
const pt1Jump = pt1Out.split('\n').find((l) => l.startsWith('TRIADIA_PLAYTEST_JUMP_HEIGHT'));
const pt1Speed = pt1Out.split('\n').find((l) => l.startsWith('TRIADIA_PLAYTEST_SPEED'));
flow.push(`playthrough balanced: exit=${pt1.status} ${pt1Win} ${pt1Jump} ${pt1Speed}`);
if (pt1.status !== 0) throw new Error(`playthrough failed:\n${pt1Out}`);

// 3) Weak preset through Command Bus + codegen + playthrough timing.
const setWeak = await post(`/api/projects/${projectId}/commands`, {
  commands: [{ type: 'setPreset', preset: 'weak' }],
  confirmed: true,
  actor: { kind: 'user' }
});
if (setWeak.status !== 200) throw new Error(`setPreset weak failed: ${JSON.stringify(setWeak.data)}`);
const genWeak = await post(`/api/projects/${projectId}/codegen`);
flow.push(
  `codegen weak: ${genWeak.data.report.generatedHash.slice(0, 12)} regen=${genWeak.data.report.regeneratedScenes.length} skip=${genWeak.data.report.skippedScenes.length}`
);
const weakStart = Date.now();
const ptWeak = spawnSync(
  GODOT,
  ['--headless', '--fixed-fps', '60', '--path', genDir, '--script', playthroughScript],
  { encoding: 'utf8', timeout: 60000 }
);
const weakWall = Date.now() - weakStart;
const ptWeakOut = `${ptWeak.stdout || ''}${ptWeak.stderr || ''}\nplaythrough-exit=${ptWeak.status}\n`;
writeFileSync(resolve(outDir, 'playthrough-weak.log'), ptWeakOut);
const weakWinLine = ptWeakOut.split('\n').find((l) => l.startsWith('TRIADIA_PLAYTEST_WIN'));
const weakFrames = Number((weakWinLine || '').match(/frames=(\d+)/)?.[1] || 0);
perf.push(
  `weak preset headless playthrough: exit=${ptWeak.status}, ${weakFrames} physics frames (60 Hz simulated), wall ${weakWall} ms on moz1 2 vCPU/2 GB (avg ${(weakWall / Math.max(1, weakFrames)).toFixed(2)} ms wall/physics-frame incl. headless engine overhead)`
);
flow.push(`playthrough weak: exit=${ptWeak.status} ${weakWinLine}`);

// 4) Godot rendered Play screenshots fa + en under Xvfb OpenGL3 (software llvmpipe).
const captureScript = resolve(process.cwd(), 'scripts/godot-capture.gd');
for (const lang of ['fa', 'en']) {
  const outPng = resolve(outDir, `godot-play-${lang}.png`);
  const res = spawnSync(
    'xvfb-run',
    [
      '-a',
      '-s',
      '-screen 0 1280x720x24',
      GODOT,
      '--path',
      genDir,
      '--rendering-driver',
      'opengl3',
      '--audio-driver',
      'Dummy',
      '--resolution',
      '1280x720',
      '--language',
      lang,
      '--script',
      captureScript,
      '--',
      outPng,
      '0'
    ],
    { encoding: 'utf8', timeout: 90000 }
  );
  writeFileSync(
    resolve(outDir, `godot-play-${lang}.log`),
    `${res.stdout || ''}${res.stderr || ''}\ncapture-exit=${res.status}\n`
  );
  const size = statSync(outPng).size;
  const capLine = (res.stdout || '').split('\n').find((l) => l.startsWith('TRIADIA_CAPTURE'));
  const localeLine = (res.stdout || '').split('\n').find((l) => l.startsWith('TRIADIA_LOCALE'));
  flow.push(`Godot Play ${lang}: exit=${res.status} ${localeLine} ${capLine} bytes=${size}`);
  if (res.status !== 0) throw new Error(`Godot capture ${lang} failed:\n${res.stdout}\n${res.stderr}`);
}

// 5) Weak-profile rendered frame timing in Xvfb software GL (120 fixed frames).
const renderStart = Date.now();
const renderRun = spawnSync(
  'xvfb-run',
  [
    '-a',
    '-s',
    '-screen 0 1280x720x24',
    GODOT,
    '--path',
    genDir,
    '--rendering-driver',
    'opengl3',
    '--audio-driver',
    'Dummy',
    '--resolution',
    '1280x720',
    '--fixed-fps',
    '60',
    '--quit-after',
    '120'
  ],
  { encoding: 'utf8', timeout: 120000 }
);
const renderWall = Date.now() - renderStart;
writeFileSync(
  resolve(outDir, 'godot-weak-render.log'),
  `${renderRun.stdout || ''}${renderRun.stderr || ''}\nrender-exit=${renderRun.status} wall_ms=${renderWall}\n`
);
perf.push(
  `weak preset rendered run under Xvfb OpenGL3 software llvmpipe: exit=${renderRun.status}, 120 fixed frames wall ${renderWall} ms (avg ${(renderWall / 120).toFixed(1)} ms/frame including startup; moz1 has no GPU)`
);

// 6) Editor screenshots fa/en from the real running app.
const browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
const page = await context.newPage();
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`);
});
for (const lang of ['fa', 'en']) {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, {
    waitUntil: 'networkidle'
  });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForFunction(
    () => /[0-9۰-۹]/.test(document.querySelector('[data-drawcalls]')?.textContent || ''),
    null,
    { timeout: 15000 }
  );
  await page.waitForTimeout(700);
  await page.screenshot({ path: resolve(outDir, `editor-${lang}.png`) });
  flow.push(`captured editor-${lang}.png`);
}
flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);
writeFileSync(
  resolve(outDir, 'console.log'),
  `editor page/console errors: ${consoleErrors.length}\n${consoleErrors.join('\n')}\n`
);
await browser.close();

writeFileSync(resolve(outDir, 'editor-flow.log'), flow.join('\n') + '\n');
writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');

for (const [from, to] of [
  ['editor-fa', 'stage-07-editor-fa.png'],
  ['editor-en', 'stage-07-editor-en.png'],
  ['godot-play-fa', 'stage-07-godot-play-fa.png'],
  ['godot-play-en', 'stage-07-godot-play-en.png']
]) {
  copyFileSync(resolve(outDir, `${from}.png`), resolve(process.cwd(), 'screenshots', to));
}

console.log(flow.join('\n'));
console.log(perf.join('\n'));

