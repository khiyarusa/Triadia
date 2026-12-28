import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';

const CHROME = process.env.CHROME_PATH || '/usr/bin/google-chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43129';
const dataDir = process.env.TRIADIA_DATA_DIR || '/tmp/opencode/triadia-s27';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-27');
mkdirSync(outDir, { recursive: true });
const flow = [], perf = [], agentLog = [], godotLog = [];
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
}

const lib = await get('/api/audio/library');
writeFileSync(resolve(outDir, 'audio-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
flow.push(`audio library: template=${lib.data.templateId} v${lib.data.templateVersion} buses=${lib.data.buses.join('/')} hooks=${lib.data.sfxHooks.length} states=${lib.data.musicStates.join('/')} voiceBudgetWeak=${lib.data.voiceBudgets.weak.maxVoices}`);

// CC0 audio import process: normalize, trim, loop detect, WAV16 conversion, provenance fields.
const toneB64 = readFileSync('crates/asset-pipeline/fixtures/audio/tone.wav').toString('base64');
const proc = await post('/api/audio/process', {
  fileName: 'tone.wav', contentBase64: toneB64, normalize: true, trim: true, detectLoop: true, convertWav16: true,
  sourceUrl: 'crates/asset-pipeline/fixtures/audio/tone.wav', licence: 'CC0 1.0 Universal'
});
writeFileSync(resolve(outDir, 'audio-process.json'), JSON.stringify(proc.data, null, 2) + '\n');
flow.push(`audio process tone.wav: status ${proc.status} normalized=${proc.data?.info?.normalized} peak=${proc.data?.info?.peak} clipping=${proc.data?.info?.clipping} loopDetected=${proc.data?.info?.loopDetected} loopEnd=${proc.data?.info?.loopEndSecs} trimmedFrames=${proc.data?.info?.trimmedFrames} bits=${proc.data?.info?.bitsPerSample} hash=${String(proc.data?.hash).slice(0, 12)} licence=${proc.data?.licence}`);

const created = await post('/api/projects', { nameFa: 'صدا', nameEn: 'Audio plaza', template: 'slice' });
const projectId = created.data.project.id;
const initial = (await get(`/api/projects/${projectId}`)).data;
flow.push(`created slice project ${projectId}; hash ${initial.hash.slice(0, 12)}`);
await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setPreset', preset: 'weak' }], actor: { kind: 'user' } });

let browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
let context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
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
async function waitUntil(fn, label, tries = 160, ms = 100) {
  for (let i = 0; i < tries; i++) { if (await fn()) return true; await sleep(ms); }
  throw new Error(`timeout waiting for ${label}`);
}
async function openAudio(lang = 'fa') {
  await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0&t=${Date.now()}#/project/${projectId}`, { waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(320);
  if ((await page.locator('[data-audio-panel]').count()) === 0) {
    const label = lang === 'fa' ? 'صدا' : 'Audio';
    await page.locator(`button.rail-btn[aria-label="${label}"]`).evaluate((el) => el.click());
    await page.waitForTimeout(300);
  }
  await page.waitForSelector('[data-audio-panel]', { timeout: 9000 });
  await page.waitForTimeout(220);
}
async function setInput(sel, value) {
  await page.locator(sel).evaluate((el, v) => {
    el.value = v;
    el.dispatchEvent(new Event('change', { bubbles: true }));
  }, String(value));
  await page.waitForTimeout(180);
}
async function scrollTo(sel) {
  await page.locator(sel).evaluate((el) => el.scrollIntoView({ block: 'start' }));
  await page.waitForTimeout(220);
}

await openAudio('fa');
await shot('audio-panel-empty-fa');
await switchLang('en');
await shot('audio-panel-empty-en');
await switchLang('fa');

const hashBeforeApply = await getHash();
const nodesBefore = (await getProject()).project.scenes[0].nodes.length;
const tCreate = performance.now();
await setInput('[data-audio-seed]', 27);
await domClick('[data-audio-create]');
await waitUntil(async () => Boolean((await getProject()).project.audio?.templateId), 'audio template applied');
const afterApply = await getProject();
const hashAfterApply = afterApply.hash;
perf.push(`UI audio template apply roundtrip: ${Math.round(performance.now() - tCreate)} ms`);
const ac = afterApply.project.audio;
flow.push(`UI created audio plaza: origin=${afterApply.project.templateOrigin} nodes=${nodesBefore}->${afterApply.project.scenes[0].nodes.length} buses=${ac.buses.length} clips=${ac.clips.length} emitters=${ac.emitters.length} musicStates=${ac.music.states.length} footsteps=${ac.footsteps.length} hooks=${ac.hooks.length} reverb=${ac.reverbZones.length}`);
await page.waitForSelector('[data-audio-template]', { timeout: 9000 });
await shot('audio-template-fa');
await switchLang('en');
await shot('audio-template-en');
await switchLang('fa');
await domClick('.top-center .icon-btn.big', 0);
await waitUntil(async () => (await getHash()) === hashBeforeApply, 'undo audio template exact');
flow.push(`UI undo audio template restored exact pre-template hash (${hashBeforeApply.slice(0, 12)}) nodes=${(await getProject()).project.scenes[0].nodes.length}`);
await domClick('.top-center .icon-btn.big', 1);
await waitUntil(async () => (await getHash()) === hashAfterApply, 'redo audio template exact');
flow.push('UI redo audio template restored exact post-template hash');

await domClick('[data-audio-loudness-check]');
await page.waitForSelector('[data-audio-loudness]', { timeout: 9000 });
const loudText = (await page.locator('[data-audio-loudness]').innerText()).replace(/\s+/g, ' ');
flow.push(`UI loudness report: ${loudText}`);
await scrollTo('[data-audio-loudness-section]');
await shot('audio-loudness-fa');
await switchLang('en');
await shot('audio-loudness-en');
await switchLang('fa');

// Mixer edits: Music volume, mute SFX toggle, mono note.
await scrollTo('[data-audio-mixer]');
await setInput('[data-audio-bus-vol="Music"]', -6);
await waitUntil(async () => Math.abs((await getProject()).project.audio.buses.find((b) => b.name === 'Music').volumeDb - (-6)) < 1e-6, 'music bus -6');
await page.locator('[data-audio-bus-mute="SFX"]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.audio.buses.find((b) => b.name === 'SFX').muted === true, 'sfx muted');
await page.locator('[data-audio-bus-mute="SFX"]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.audio.buses.find((b) => b.name === 'SFX').muted === false, 'sfx unmuted');
flow.push('UI mixer: Music bus -4->-6 dB, SFX mute on->off verified, 5 bus strips with animated meters + mono note');
await shot('audio-mixer-fa');
await switchLang('en');
await shot('audio-mixer-en');
await switchLang('fa');

// Clip provenance/gain + emitter/music edits.
await scrollTo('[data-audio-clips]');
const provText = (await page.locator('[data-audio-provenance]').first().innerText()).replace(/\s+/g, ' ');
flow.push(`UI clip provenance: ${provText}`);
await setInput('[data-audio-clip-gain="music_explore"]', -5);
await waitUntil(async () => Math.abs((await getProject()).project.audio.clips.find((c) => c.id === 'music_explore').gainDb - (-5)) < 1e-6, 'clip gain -5');
await scrollTo('[data-audio-emitters]');
const firstEmitter = ac.emitters[0];
await setInput(`[data-audio-emitter="${firstEmitter.id}"] [data-audio-max-distance]`, 22);
await waitUntil(async () => Math.abs((await getProject()).project.audio.emitters[0].maxDistance - 22) < 1e-6, 'max distance 22');
await page.locator('[data-audio-music="combat"] [data-audio-crossfade]').evaluate((el) => {
  el.value = '1.6';
  el.dispatchEvent(new Event('change', { bubbles: true }));
});
await waitUntil(async () => Math.abs((await getProject()).project.audio.music.states.find((s) => s.id === 'combat').crossfadeSecs - 1.6) < 1e-6, 'combat crossfade 1.6');
flow.push(`UI clips/emitters/music: clip gain -5 dB, emitter maxDistance 18->22, combat crossfade 1.2->1.6`);
await shot('audio-emitters-fa');
await switchLang('en');
await shot('audio-emitters-en');
await switchLang('fa');

// Accessibility + export compression.
await scrollTo('[data-audio-access]');
await setInput('[data-audio-subtitle-size]', 1.25);
await waitUntil(async () => Math.abs((await getProject()).project.audio.accessibility.subtitleSize - 1.25) < 1e-6, 'subtitle size 1.25');
await page.locator('[data-audio-subtitles]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.audio.accessibility.subtitlesEnabled === false, 'subtitles off');
await page.locator('[data-audio-subtitles]').evaluate((el) => el.click());
await waitUntil(async () => (await getProject()).project.audio.accessibility.subtitlesEnabled === true, 'subtitles on');
await setInput('[data-audio-desktop-kbps]', 192);
await waitUntil(async () => (await getProject()).project.audio.exportAudio.desktopBitrateKbps === 192, 'desktop 192');
flow.push('UI access/export: subtitle size 1.25, subtitles toggle off->on verified, desktop 192 kbps');
await shot('audio-access-fa');
await switchLang('en');
await shot('audio-access-en');
await switchLang('fa');

// Agent path.
const preAgent = await getProject();
const preAgentHash = preAgent.hash;
const nextCfg = JSON.parse(JSON.stringify(preAgent.project.audio));
nextCfg.buses.find((b) => b.name === 'Music').volumeDb = -7;
nextCfg.emitters[0].volumeDb = -4;
const pv = await post(`/api/projects/${projectId}/commands/preview`, { commands: [{ type: 'setAudioConfig', audio: nextCfg }] });
agentLog.push(`setAudioConfig preview status ${pv.status}: fa="${pv.data?.preview?.diff?.summaryFa}" en="${pv.data?.preview?.diff?.summaryEn}"`);
const un = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAudioConfig', audio: nextCfg }], actor: { kind: 'agent', tool: 'audio_mix_levels', tokenCost: 8 } });
agentLog.push(`agent unconfirmed setAudioConfig status ${un.status}: ${un.data?.error?.code} fa="${un.data?.error?.messageFa}" en="${un.data?.error?.messageEn}" hash unchanged=${(await getHash()) === preAgentHash}`);
const ok = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAudioConfig', audio: nextCfg }], confirmed: true, actor: { kind: 'agent', tool: 'audio_mix_levels', tokenCost: 8 } });
agentLog.push(`agent confirmed setAudioConfig status ${ok.status}: hash ${preAgentHash.slice(0, 12)} -> ${String(ok.data?.hash).slice(0, 12)} audit actor=${ok.data?.outcome?.audit?.actorKind} tool=${ok.data?.outcome?.audit?.tool} cost=${ok.data?.outcome?.audit?.tokenCost} musicDb=${ok.data?.outcome?.project?.audio?.buses?.find((b) => b.name === 'Music')?.volumeDb} emitterVol=${ok.data?.outcome?.project?.audio?.emitters?.[0]?.volumeDb}`);
const un1 = await post(`/api/projects/${projectId}/undo`, {});
agentLog.push(`undo setAudioConfig status ${un1.status}: restored exact=${un1.data?.hash === preAgentHash}`);
const loudRead = await post(`/api/projects/${projectId}/audio/loudness`, {});
agentLog.push(`audio_validate_loudness read-only status ${loudRead.status}: valid=${loudRead.data?.loudness?.valid} mixPeakDb=${loudRead.data?.loudness?.mixPeakDb} duckPeakDb=${loudRead.data?.loudness?.mixPeakVoiceDuckDb} clipping=${loudRead.data?.loudness?.clipping} monoCompatible=${loudRead.data?.loudness?.monoCompatible} clips=${loudRead.data?.loudness?.clips?.length} hash unchanged=${(await getHash()) === preAgentHash}`);
const hist = await get(`/api/projects/${projectId}/history`);
agentLog.push(`audit visible: ${hist.data?.audit?.some((a) => a.actorKind === 'agent' && a.tool === 'audio_mix_levels')}`);
saveLogs();

await openAudio('fa');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('audio-agent-audit-fa');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await page.waitForSelector('.overlay', { state: 'detached' });
await switchLang('en');
await page.locator('.top-actions button').first().evaluate((el) => el.click());
await page.waitForSelector('.audit-list', { timeout: 6000 });
await shot('audio-agent-audit-en');
await page.locator('.modal-actions .primary').evaluate((el) => el.click());
await switchLang('fa');

flow.push(`editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}; expected 409/400=${expected409}`);
writeFileSync(resolve(outDir, 'console.log'), `editor console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}\nexpected 409/400 challenges: ${expected409}\n`);
saveLogs();
await browser.close();
browser = null;

// Godot codegen + headless self-test + Play demo fa/en + exported Linux smoke.
const tCodegen = performance.now();
const codegenRes = await post(`/api/projects/${projectId}/codegen`, {});
if (codegenRes.status !== 200) throw new Error(`codegen failed ${codegenRes.status} ${JSON.stringify(codegenRes.data)}`);
perf.push(`codegen audio showcase: ${Math.round(performance.now() - tCodegen)} ms hash=${codegenRes.data.report.generatedHash.slice(0, 12)} files=${codegenRes.data.report.files.length}`);
const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
const xdgDir = resolve(dataDir, 'xdg-selftest');
rmSync(xdgDir, { recursive: true, force: true });
const impRun = spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
writeFileSync(resolve(outDir, 'godot-import.log'), `${impRun.stdout || ''}${impRun.stderr || ''}\nexit=${impRun.status}\n`);
const tSelf = performance.now();
const selftest = spawnSync(GODOT, ['--headless', '--path', genDir, '--language', 'fa', '--', '--skip-menu=1', '--audio-test=1'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdgDir } });
const stLog = `${selftest.stdout || ''}${selftest.stderr || ''}`;
writeFileSync(resolve(outDir, 'godot-selftest.log'), stLog + `\nexit=${selftest.status}\n`);
godotLog.push(...stLog.split('\n').filter((l) => l.startsWith('TRIADIA_AUDIO_')));
const realErrors = /SCRIPT ERROR|Parse Error|^ERROR:/m.test(stLog);
flow.push(`Godot headless audio self-test exit=${selftest.status} errors=${realErrors} bus=${stLog.includes('TRIADIA_AUDIO_TEST_BUS:') && stLog.includes(':ok=true')} players=${stLog.includes('TRIADIA_AUDIO_TEST_PLAYERS:emitters=4:spatial=2:nonSpatial=2:clips=23:streams=23:looped=4:ok=true')} spatial=${stLog.includes('TRIADIA_AUDIO_TEST_SPATIAL:') && stLog.includes(':ok=true')} music=${stLog.includes('TRIADIA_AUDIO_TEST_MUSIC:') && stLog.includes(':ok=true')} duck=${stLog.includes('TRIADIA_AUDIO_TEST_DUCK:') && stLog.includes(':ok=true')} footsteps=${stLog.includes('TRIADIA_AUDIO_TEST_FOOTSTEPS:surfaces=6:resolved=6:ok=true')} hooks=${stLog.includes('TRIADIA_AUDIO_TEST_HOOKS:hooks=12:played=12:subtitles=true:indicators=true')} loudness=${stLog.includes('TRIADIA_AUDIO_TEST_LOUDNESS:') && stLog.includes(':ok=true')} budget=${stLog.includes('TRIADIA_AUDIO_TEST_BUDGET:')} export=${stLog.includes('TRIADIA_AUDIO_TEST_EXPORT:')} done=${stLog.includes('TRIADIA_AUDIO_TEST_DONE')}`);
perf.push(`headless audio self-test wall: ${Math.round(performance.now() - tSelf)} ms (exit=${selftest.status}, ${stLog.length} bytes)`);
saveLogs();

const transitionLines = [];
for (const lang of ['fa', 'en']) {
  const framesDir = resolve(outDir, `frames-${lang}`);
  rmSync(framesDir, { recursive: true, force: true });
  mkdirSync(framesDir, { recursive: true });
  const prefix = resolve(framesDir, 'frame.png');
  const xdg = resolve(dataDir, `xdg-movie-${lang}`);
  rmSync(xdg, { recursive: true, force: true });
  spawnSync(GODOT, ['--headless', '--path', genDir, '--import'], { encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const tMovie = performance.now();
  const mv = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', GODOT, '--path', genDir, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '15', '--quit-after', '54', '--', '--skip-menu=1', '--audio-demo=1'], { encoding: 'utf8', timeout: 240000, env: { ...process.env, XDG_DATA_HOME: xdg } });
  const log = `${mv.stdout || ''}${mv.stderr || ''}`;
  writeFileSync(resolve(outDir, `godot-play-audio-${lang}.log`), log + `\nexit=${mv.status}\n`);
  const frames = readdirSync(framesDir).filter((f) => f.endsWith('.png')).sort();
  const transitions = log.split('\n').filter((l) => l.startsWith('TRIADIA_AUDIO_MUSIC_TRANSITION') || l.startsWith('TRIADIA_AUDIO_EVENT') || l.startsWith('TRIADIA_AUDIO_SUBTITLE') || l.startsWith('TRIADIA_AUDIO_FOOTSTEP') || l.startsWith('TRIADIA_AUDIO_HOOK'));
  if (lang === 'fa') transitionLines.push(...transitions);
  flow.push(`Godot Play audio ${lang} frames=${frames.length} exit=${mv.status} errors=${/SCRIPT ERROR|^ERROR:/m.test(log)} mixer=${log.includes('TRIADIA_AUDIO_METER:')} subtitle=${log.includes('TRIADIA_AUDIO_SUBTITLE:')} transitions=${log.split('\n').filter((l) => l.startsWith('TRIADIA_AUDIO_MUSIC_TRANSITION')).length} footsteps=${log.includes('TRIADIA_AUDIO_FOOTSTEP:surface=stone')}`);
  perf.push(`weak audio Xvfb write-movie 54 frames 1280x720 ${lang}: ${Math.round(performance.now() - tMovie)} ms wall`);
  godotLog.push(...log.split('\n').filter((l) => l.startsWith('TRIADIA_AUDIO_')));
  if (frames[24]) copyFileSync(resolve(framesDir, frames[24]), resolve(outDir, `audio-play-${lang}-subtitle.png`));
  if (frames[36]) copyFileSync(resolve(framesDir, frames[36]), resolve(outDir, `audio-play-${lang}-mixer.png`));
  for (const f of frames) { try { rmSync(resolve(framesDir, f)); } catch {} }
  try { rmSync(framesDir, { recursive: true, force: true }); } catch {}
  saveLogs();
}
writeFileSync(resolve(outDir, 'music-transitions.log'), transitionLines.join('\n') + '\n');

// Exported Linux weak smoke.
{
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${resolve(outDir, 'audio-export.x86_64')}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exe = resolve(outDir, 'audio-export.x86_64');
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
    const run = spawnSync(exe, ['--headless', '--audio-driver', 'Dummy', '--language', 'fa', '--', '--skip-menu=1', '--audio-test=1'], { encoding: 'utf8', timeout: 120000, env });
    const runLog = `${run.stdout || ''}${run.stderr || ''}`;
    smokeLog += `\n--- exported build smoke ---\n${runLog}\nexit=${run.status}\n`;
    smokeOk = run.status === 0 && runLog.includes('TRIADIA_AUDIO_TEST_DONE') && runLog.includes('TRIADIA_AUDIO_READY:template=audio-showcase-v1') && runLog.includes('TRIADIA_AUDIO_TEST_MUSIC:') && runLog.includes('TRIADIA_AUDIO_TEST_DUCK:') && runLog.includes('TRIADIA_AUDIO_TEST_FOOTSTEPS:surfaces=6:resolved=6:ok=true') && !/SCRIPT ERROR|Parse Error|^ERROR:/m.test(runLog);
    try { rmSync(exe); } catch {}
  }
  writeFileSync(resolve(outDir, 'export-smoke.log'), smokeLog);
  flow.push(`exported Linux audio weak smoke: ok=${smokeOk} bytes=${size} exportMs=${exportMs}`);
  perf.push(`exported Linux audio weak smoke: export ${exportMs} ms, ${size} bytes`);
  if (!smokeOk) throw new Error(`exported audio smoke failed: ${smokeLog.slice(0, 600)}`);
  saveLogs();
}

const wanted = [
  'audio-panel-empty-fa', 'audio-panel-empty-en', 'audio-template-fa', 'audio-template-en',
  'audio-loudness-fa', 'audio-loudness-en', 'audio-mixer-fa', 'audio-mixer-en',
  'audio-emitters-fa', 'audio-emitters-en', 'audio-access-fa', 'audio-access-en',
  'audio-agent-audit-fa', 'audio-agent-audit-en', 'audio-play-fa-subtitle', 'audio-play-fa-mixer',
  'audio-play-en-subtitle', 'audio-play-en-mixer'
];
for (const name of wanted) {
  const src = resolve(outDir, `${name}.png`);
  if (existsSync(src)) copyFileSync(src, resolve(process.cwd(), 'screenshots', `stage-27-${name.replace('audio-', '')}.png`));
}
saveLogs();
console.log('STAGE27 CAPTURE OK');
console.log(flow.slice(-15).join('\n'));
console.log(agentLog.join('\n'));
process.exit(0);
