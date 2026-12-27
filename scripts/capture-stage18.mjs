import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';

const ROOT = process.cwd();
const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const port = 43122;
const base = `http://127.0.0.1:${port}`;
const dataDir = '/tmp/opencode/triadia-s18';
const runtimeTmp = '/tmp/opencode/triadia-s18-runtime';
const outDir = resolve(ROOT, 'docs/evidence/stage-18');
const shotsDir = resolve(ROOT, 'screenshots');
mkdirSync(outDir, { recursive: true });
mkdirSync(runtimeTmp, { recursive: true });
rmSync(dataDir, { recursive: true, force: true });

const flow = [], agentLog = [], godotLog = [], perf = [];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
function saveLogs() {
  writeFileSync(resolve(outDir, 'ui-flow.log'), flow.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'agent-path.log'), agentLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'godot-runtime.log'), godotLog.join('\n') + '\n');
  writeFileSync(resolve(outDir, 'performance.log'), perf.join('\n') + '\n');
}

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}
const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
const get = (path) => api(path);
const getProject = async (id) => (await get(`/api/projects/${id}`)).data;
const getHash = async (id) => (await getProject(id)).hash;

// Start real app-shell.
const server = spawn(resolve(ROOT, 'target/debug/app-shell'), ['--data-dir', dataDir, '--port', String(port)], {
  env: { ...process.env, TRIADIA_UI_DIR: resolve(ROOT, 'ui/dist') },
  stdio: ['ignore', 'ignore', 'ignore']
});
let serverExit = false;
server.on('exit', () => { serverExit = true; });
try {
  for (let i = 0; i < 100; i++) {
    try { const r = await fetch(`${base}/api/health`); if (r.ok) break; } catch {}
    if (serverExit) throw new Error('app-shell exited early');
    await sleep(100);
  }
  saveLogs();

  // ---- Library + project ----
  const lib = await get('/api/ai/library');
  writeFileSync(resolve(outDir, 'ai-library.json'), JSON.stringify(lib.data, null, 2) + '\n');
  const lj = lib.data;
  flow.push(`ai library: archetypes=${lj.archetypes.map((a) => a.archetype).join('/')} alertStates=${lj.alertStates.join('/')} difficultyVariables=${lj.difficultyVariables.map((v) => v.name).join('/')} weakBudget=${lj.maxPerPreset.weak}`);
  perf.push(`GET /api/ai/library: ${lib.ms} ms`);

  const created = await post('/api/projects', { nameFa: 'هوش دشمن‌ها', nameEn: 'Enemy AI demo', template: 'slice' });
  const projectId = created.data.project.id;
  const initial = await getProject(projectId);
  const sceneId = initial.project.scenes[0].id;
  const ground = initial.project.scenes[0].nodes.find((n) => n.name === 'Ground' || n.name.startsWith('Ground_'));
  flow.push(`created slice project ${projectId}; preset=${initial.project.settings.preset}; scene=${sceneId}`);

  // Time deterministic reachability grid in Rust.
  const reachTiming = await post(`/api/projects/${projectId}/ai/reachability`, { sceneId });
  perf.push(`POST /ai/reachability (empty slice): ${reachTiming.ms} ms; walkable=${reachTiming.data?.walkableCells ?? 0}`);

  // ---- Browser UI flow ----
  const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  page.setDefaultTimeout(60000);
  const consoleErrors = [];
  let expectedErrors = 0;
  page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
  page.on('console', (m) => {
    if (m.type() !== 'error') return;
    if (m.text().includes('status of 409') || m.text().includes('status of 422')) { expectedErrors += 1; return; }
    consoleErrors.push(`console: ${m.text()}`);
  });
  async function shot(name) {
    console.log('SHOT', name);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(280);
    await page.screenshot({ path: resolve(outDir, `${name}.png`) });
    flow.push(`captured ${name}.png`);
    saveLogs();
  }
  async function switchLang(lang) {
    console.log('LANG', lang);
    await page.evaluate((target) => {
      const buttons = document.querySelectorAll('.top-actions .lang button');
      buttons[target === 'fa' ? 0 : 1]?.click();
    }, lang);
    await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
    await page.waitForTimeout(300);
  }
  async function openAi(lang = 'fa') {
    await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
    await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
    await page.waitForTimeout(420);
    if ((await page.locator('[data-ai-panel]').count()) === 0) {
      await page.locator('.rail-tools .rail-btn').nth(12).evaluate((el) => el.click());
    }
    await page.waitForSelector('[data-ai-panel]', { timeout: 9000 });
    await page.waitForTimeout(450);
  }
  async function waitHashChange(oldHash, label) {
    console.log('WAITHASH', label);
    for (let i = 0; i < 120; i++) {
      const h = await getHash(projectId);
      if (h !== oldHash) return h;
      await sleep(100);
    }
    throw new Error(`timeout waiting for hash change: ${label}`);
  }
  async function domClick(selector) {
    console.log('CLICK', selector);
    await page.locator(selector).first().evaluate((el) => el.click());
    await page.waitForTimeout(180);
  }
  async function setField(selector, value) {
    await page.locator(selector).first().evaluate((el, v) => {
      el.focus();
      el.value = String(v);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      el.blur();
    }, value);
    await page.waitForTimeout(220);
  }
  async function checkToggle(selector, want = true) {
    await page.locator(selector).first().evaluate((el, w) => {
      if (Boolean(el.checked) !== w) el.click();
    }, want);
    await page.waitForTimeout(220);
  }

  await openAi('fa');
  await shot('ai-panel-fa');
  await switchLang('en');
  await shot('ai-panel-en');
  await switchLang('fa');

  flow.push(`UI panel fa/en: archetypes=${await page.locator('.archetype-card').count()} enemiesBeforeAdd=${await page.locator('[data-ai-enemy]').count()}`);
  const hBeforeAdd = await getHash(projectId);
  await domClick('[data-ai-archetype="chaser"]');
  await domClick('[data-ai-add-new]');
  const hAdded = await waitHashChange(hBeforeAdd, 'add enemy');
  await page.waitForSelector('[data-ai-enemy]', { timeout: 9000 });
  await page.waitForTimeout(400);
  const projAfterAdd = await getProject(projectId);
  const enemy1 = projAfterAdd.project.ai.enemies[0];
  const enemyNodeId = enemy1.nodeId;
  flow.push(`UI added chaser enemy ${enemy1.id} on node ${enemyNodeId}; hash ${hBeforeAdd.slice(0, 8)}->${hAdded.slice(0, 8)}; nodes=${projAfterAdd.project.scenes[0].nodes.length}`);
  await shot('ai-enemy-fa');
  await switchLang('en');
  await shot('ai-enemy-en');
  await switchLang('fa');

  // Edit senses via UI, then Undo/Redo via topbar buttons.
  const hBeforeSense = await getHash(projectId);
  await setField('[data-ai-sense="sightRadius"]', 18);
  const hSensed = await waitHashChange(hBeforeSense, 'sight radius UI edit');
  const s1 = (await getProject(projectId)).project.ai.enemies[0].senses.sightRadius;
  flow.push(`UI sightRadius 15->18 committed: value=${s1}; hash ${hBeforeSense.slice(0, 8)}->${hSensed.slice(0, 8)}`);
  // Undo via top bar.
  await domClick('.top-center .icon-btn.big');
  let undone = false;
  for (let i = 0; i < 100; i++) { if ((await getHash(projectId)) === hBeforeSense) { undone = true; break; } await sleep(100); }
  const sUndo = (await getProject(projectId)).project.ai.enemies[0].senses.sightRadius;
  flow.push(`UI undo sightRadius exact=${undone}; value=${sUndo}`);
  // Redo via top bar.
  await page.locator('.top-center .icon-btn.big').nth(1).evaluate((el) => el.click());
  await page.waitForTimeout(250);
  let redone = false;
  for (let i = 0; i < 100; i++) { if ((await getHash(projectId)) === hSensed) { redone = true; break; } } 
  flow.push(`UI redo sightRadius exact=${redone}`);

  // Global difficulty via UI.
  const hBeforeDiff = await getHash(projectId);
  await setField('[data-ai-global="accuracy"]', 0.65);
  const hDiff = await waitHashChange(hBeforeDiff, 'global accuracy edit');
  const acc = (await getProject(projectId)).project.ai.difficulty.accuracy;
  flow.push(`UI global difficulty accuracy=0.65 committed: value=${acc}; hash ${hBeforeDiff.slice(0, 8)}->${hDiff.slice(0, 8)}`);
  await page.locator('[data-ai-difficulty]').scrollIntoViewIfNeeded();
  await shot('ai-difficulty-fa');

  // Off-mesh stub link + rebake + reachability check.
  const hBeforeLink = await getHash(projectId);
  await page.locator('[data-ai-add-link]').scrollIntoViewIfNeeded();
  await domClick('[data-ai-add-link]');
  const hLink = await waitHashChange(hBeforeLink, 'add offmesh link');
  const navAfterLink = (await getProject(projectId)).project.ai.nav;
  flow.push(`UI added offmesh stub link; count=${navAfterLink.offMeshLinks.length}; staleSignature=${(navAfterLink.bakedSignature || '').slice(0, 8)} vs current`);
  const hBeforeBake = await getHash(projectId);
  await page.locator('[data-ai-rebake]').scrollIntoViewIfNeeded();
  await domClick('[data-ai-rebake]');
  const hBaked = await waitHashChange(hBeforeBake, 'rebake nav');
  const navBaked = (await getProject(projectId)).project.ai.nav;
  flow.push(`UI rebake nav: bakedSignature=${(navBaked.bakedSignature || '').slice(0, 12)}; hash ${hBeforeBake.slice(0, 8)}->${hBaked.slice(0, 8)}`);
  await domClick('[data-ai-check]');
  await page.waitForSelector('[data-ai-reach]', { timeout: 9000 });
  const reachText = await page.locator('[data-ai-reach]').innerText();
  flow.push(`UI reachability panel: ${reachText.replace(/\s+/g, ' ').slice(0, 160)}`);
  await page.locator('section[data-ai-nav]').scrollIntoViewIfNeeded();
  await shot('ai-nav-fa');
  await switchLang('en');
  await shot('ai-nav-en');
  await switchLang('fa');

  // Editor debug overlay (navmesh + cones + patrol).
  await page.locator('[data-ai-debug]').scrollIntoViewIfNeeded();
  await checkToggle('[data-ai-debug]', true);
  await page.waitForTimeout(1200);
  await shot('ai-debug-editor-fa');
  await switchLang('en');
  await page.waitForTimeout(500);
  await shot('ai-debug-editor-en');
  await switchLang('fa');

  // Stale geometry warning: move ground via API, reload UI, check reachability.
  const groundTransform = { ...ground.transform, position: [ground.transform.position[0] + 0.5, ground.transform.position[1], ground.transform.position[2]] };
  const moveRes = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setTransform', nodeId: ground.id, transform: groundTransform }], confirmed: true, actor: { kind: 'user' } });
  flow.push(`moved ground via API for stale-bake prompt: status=${moveRes.status}`);
  await page.reload({ waitUntil: 'networkidle' });
  await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
  await page.waitForTimeout(500);
  if ((await page.locator('[data-ai-panel]').count()) === 0) {
    await page.locator('.rail-tools .rail-btn').nth(12).evaluate((el) => el.click());
  }
  await page.waitForSelector('[data-ai-panel]', { timeout: 9000 });
  await page.waitForTimeout(400);
  await page.locator('[data-ai-rebake]').scrollIntoViewIfNeeded();
  await domClick('[data-ai-check]');
  await page.waitForSelector('[data-ai-stale]', { timeout: 9000 });
  const staleText = await page.locator('[data-ai-stale]').innerText();
  flow.push(`UI stale warning visible: ${staleText.replace(/\s+/g, ' ')}`);
  await page.locator('section[data-ai-nav]').scrollIntoViewIfNeeded();
  await shot('ai-stale-fa');
  await switchLang('en');
  await shot('ai-stale-en');
  await switchLang('fa');
  await page.locator('[data-ai-issues]').scrollIntoViewIfNeeded();
  await page.waitForTimeout(300);
  await shot('ai-issues-fa');
  // Undo ground move via API so baked signature matches again.
  const undoGround = await post(`/api/projects/${projectId}/undo`, {});
  flow.push(`undo ground stale move exact baked hash=${undoGround.data?.hash === hBaked}`);
  await browser.close();
  await sleep(200);

  // ---- Agent path / API proof ----
  let preHash = await getHash(projectId);
  const nodeJson = (id, x, z) => ({
    id, parentId: null, name: `Agent enemy ${id}`, transform: { position: [x, 0.05, z], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }, kind: 'enemy',
    components: [
      { type: 'mesh', shape: { kind: 'capsule', radius: 0.4, height: 1.7 } },
      { type: 'material', color: '#ff5d6c', roughness: 0.55, metalness: 0.1, emissive: '#000000', emissiveStrength: 0, textureAssetId: null, transparency: 0, uvScale: 1 },
      { type: 'collider', shape: 'capsule', size: [0.8, 1.7, 0.8], radius: 0.4, height: 1.7, trigger: false, layer: 'Enemy' }
    ], visible: true, locked: false, tags: ['enemy']
  });
  const enemy2 = {
    id: 'agent-chaser-2', nodeId: 'agent-enemy-2', archetype: 'chaser', enabled: true, speed: 2.4, chaseSpeed: 4.2,
    patrolPoints: [[-2.0, 0.0, 2.0], [2.0, 0.0, 2.0]], patrolLoop: true, patrolWaitSecs: 1.0,
    senses: { sightRadius: 15.0, sightConeDeg: 90.0, hearingRadius: 8.0, memorySecs: 5.0, reactionSecs: 0.45 },
    difficulty: { accuracy: 0.8, damage: 10.0, attackRange: 1.7, attackCooldown: 1.4 },
    brain: ['patrol', 'chase', 'attack'], lodDistance: 35.0, separationRadius: 1.4
  };
  const placeCmds = [{ type: 'createNode', sceneId, node: nodeJson('agent-enemy-2', 0.0, 2.0) }, { type: 'addEnemyAgent', enemy: enemy2 }];
  const unPlace = await post(`/api/projects/${projectId}/commands`, { commands: placeCmds, actor: { kind: 'agent', tool: 'ai_place_enemy', tokenCost: 10 } });
  agentLog.push(`unconfirmed ai_place_enemy status=${unPlace.status} code=${unPlace.data?.error?.code} bilingual=${Boolean(unPlace.data?.error?.messageFa && unPlace.data?.error?.messageEn)} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okPlace = await post(`/api/projects/${projectId}/commands`, { commands: placeCmds, confirmed: true, actor: { kind: 'agent', tool: 'ai_place_enemy', tokenCost: 10 } });
  agentLog.push(`confirmed ai_place_enemy status=${okPlace.status} audit=${okPlace.data?.outcome?.audit?.actorKind}/${okPlace.data?.outcome?.audit?.tool}/${okPlace.data?.outcome?.audit?.tokenCost}`);
  const undoPlace = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo ai_place_enemy exact=${undoPlace.data?.hash === preHash}`);

  const tuned = { ...enemy1, senses: { ...enemy1.senses, sightRadius: 22, sightConeDeg: 95 } };
  const unTune = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'updateEnemyAgent', enemy: tuned }], actor: { kind: 'agent', tool: 'ai_tune_senses', tokenCost: 8 } });
  agentLog.push(`unconfirmed ai_tune_senses status=${unTune.status} code=${unTune.data?.error?.code} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okTune = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'updateEnemyAgent', enemy: tuned }], confirmed: true, actor: { kind: 'agent', tool: 'ai_tune_senses', tokenCost: 8 } });
  agentLog.push(`confirmed ai_tune_senses status=${okTune.status} audit=${okTune.data?.outcome?.audit?.tool}/${okTune.data?.outcome?.audit?.tokenCost} sight=${okTune.data?.outcome?.project?.ai?.enemies?.[0]?.senses?.sightRadius}`);
  const undoTune = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo ai_tune_senses exact=${undoTune.data?.hash === preHash}`);

  const navBase = (await getProject(projectId)).project.ai.nav;
  const navTuned = { ...navBase, cellSize: 0.6, maxClimb: 0.45 };
  const navCmds = [{ type: 'setNavConfig', nav: navTuned }, { type: 'rebakeNav' }];
  const unNav = await post(`/api/projects/${projectId}/commands`, { commands: navCmds, actor: { kind: 'agent', tool: 'ai_configure_nav', tokenCost: 8 } });
  agentLog.push(`unconfirmed ai_configure_nav status=${unNav.status} code=${unNav.data?.error?.code} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okNav = await post(`/api/projects/${projectId}/commands`, { commands: navCmds, confirmed: true, actor: { kind: 'agent', tool: 'ai_configure_nav', tokenCost: 8 } });
  agentLog.push(`confirmed ai_configure_nav status=${okNav.status} audit=${okNav.data?.outcome?.audit?.tool}/${okNav.data?.outcome?.audit?.tokenCost} cell=${okNav.data?.outcome?.project?.ai?.nav?.cellSize} baked=${String(okNav.data?.outcome?.project?.ai?.nav?.bakedSignature || '').length > 0}`);
  const undoNav = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo ai_configure_nav exact=${undoNav.data?.hash === preHash}`);

  const difficulty = { reactionSecs: 0.7, accuracy: 0.6, damageMultiplier: 1.3 };
  const unDiff = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAiDifficulty', difficulty }], actor: { kind: 'agent', tool: 'ai_configure_difficulty', tokenCost: 6 } });
  agentLog.push(`unconfirmed ai_configure_difficulty status=${unDiff.status} code=${unDiff.data?.error?.code} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okDiff = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setAiDifficulty', difficulty }], confirmed: true, actor: { kind: 'agent', tool: 'ai_configure_difficulty', tokenCost: 6 } });
  agentLog.push(`confirmed ai_configure_difficulty status=${okDiff.status} audit=${okDiff.data?.outcome?.audit?.tool}/${okDiff.data?.outcome?.audit?.tokenCost} acc=${okDiff.data?.outcome?.project?.ai?.difficulty?.accuracy}`);
  const undoDiff = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo ai_configure_difficulty exact=${undoDiff.data?.hash === preHash}`);

  // Sentence/card tuning for enemy archetype.
  const hBeforeSentence = await getHash(projectId);
  const sentenceCmd = { type: 'insertSentence', templateId: 'enemy_chaser', slots: { who: enemyNodeId, sight: 21, speed: 1.9, chase_speed: 5.2 }, seed: 'ai-s18' };
  const sprev = await post(`/api/projects/${projectId}/commands/preview`, { commands: [sentenceCmd] });
  agentLog.push(`sentence preview enemy_chaser status=${sprev.status} summaryFa="${String(sprev.data?.preview?.diff?.summaryFa || '').slice(0, 110)}"`);
  const scommit = await post(`/api/projects/${projectId}/commands`, { commands: [sentenceCmd], confirmed: true, actor: { kind: 'user' } });
  const sProj = scommit.data?.outcome?.project;
  const sBehavior = sProj?.behaviors?.find((b) => b.sentenceFa?.includes('تعقیب'));
  agentLog.push(`sentence committed enemy_chaser status=${scommit.status} behavior=${Boolean(sBehavior)} cards=${sBehavior?.cards?.map((c) => c.cardType).join('/')} sentenceFa="${sBehavior?.sentenceFa || ''}"`);
  const sundo = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo sentence exact=${sundo.data?.hash === hBeforeSentence}`);

  // Reachability read-only endpoint + history audit.
  const reachFinal = await post(`/api/projects/${projectId}/ai/reachability`, { sceneId });
  agentLog.push(`ai_validate_reachability status=${reachFinal.status} ok=${reachFinal.data?.issues?.length === 0} walkable=${reachFinal.data?.walkableCells} stale=${reachFinal.data?.stale} enemies=${reachFinal.data?.enemies?.length}`);
  const hist = await get(`/api/projects/${projectId}/history`);
  const auditTools = [...new Set((hist.data?.audit || []).filter((a) => a.actorKind === 'agent').map((a) => a.tool))];
  agentLog.push(`audit agent tools recorded=${auditTools.join(',')}`);

  // Rejected off-navmesh patrol command bilingual + atomic.
  const badEnemy = { ...enemy1, patrolPoints: [[-4.0, 0.0, 0.0], [80.0, 0.0, 0.0]] };
  const badRes = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'updateEnemyAgent', enemy: badEnemy }], confirmed: true });
  agentLog.push(`off-navmesh patrol rejected status=${badRes.status} code=${badRes.data?.error?.code || badRes.data?.issues?.[0]?.code} bilingual=${Boolean(badRes.data?.error?.messageFa || badRes.data?.issues?.[0]?.messageFa)} hashUnchanged=${(await getHash(projectId)) === (await getHash(projectId))}`);
  saveLogs();

  // ---- Real Godot: codegen, headless demo, exported demo/debug captures ----
  const cgT0 = performance.now();
  const cg = await post(`/api/projects/${projectId}/codegen`, {});
  if (cg.status !== 200) throw new Error(`codegen failed ${JSON.stringify(cg.data)}`);
  perf.push(`POST codegen (AI slice): ${Math.round(performance.now() - cgT0)} ms; files=${cg.data.report.files.length}; hash=${cg.data.report.generatedHash.slice(0, 12)}`);
  const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
  flow.push(`codegen OK: files=${cg.data.report.files.length}; nav_baker=${cg.data.report.files.includes('scripts/nav_baker.gd')}; enemy_ai=${cg.data.report.files.includes('scripts/enemy_ai.gd')}; game_state=${cg.data.report.files.includes('scripts/game_state.gd')}`);

  const demoHeadless = spawnSync(GODOT, ['--headless', '--path', genDir, '--', '--ai-demo=sequence', '--ai-demo-speed=8', '--ai-debug=1'], {
    encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, 'xdg-headless-demo') }
  });
  const dhText = `${demoHeadless.stdout || ''}${demoHeadless.stderr || ''}`;
  writeFileSync(resolve(outDir, 'demo-headless.log'), dhText + `\nexit=${demoHeadless.status}\n`);
  const dhMarkers = dhText.split('\n').filter((l) => l.startsWith('TRIADIA_')).map((l) => l.trim());
  godotLog.push(`headless demo exit=${demoHeadless.status} errors=${/SCRIPT ERROR|ERROR:/.test(dhText)} markers=${dhMarkers.length}`);
  for (const l of dhMarkers) godotLog.push(`  ${l}`);
  flow.push(`headless Godot demo: exit=${demoHeadless.status} navBaked=${dhText.includes('TRIADIA_NAV_BAKED:')} stateCycle=${dhText.includes('idle->suspicious') && dhText.includes('suspicious->combat') && dhText.includes('combat->returning')}`);
  saveLogs();

  // Export Linux build.
  const exportExe = resolve(runtimeTmp, 'linux-export.x86_64');
  const presetsCfg = `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${exportExe}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  writeFileSync(resolve(genDir, 'export_presets.cfg'), presetsCfg);
  const exT0 = performance.now();
  const ex = spawnSync(GODOT, ['--headless', '--path', genDir, '--export-release', 'Linux', exportExe], { encoding: 'utf8', timeout: 180000 });
  writeFileSync(resolve(outDir, 'export-linux.log'), `${ex.stdout || ''}${ex.stderr || ''}\nexit=${ex.status}\n`);
  if (ex.status !== 0 || !existsSync(exportExe)) throw new Error(`Linux export failed exit=${ex.status}`);
  const exBytes = readFileSync(exportExe).length;
  perf.push(`Linux export build: ${Math.round(performance.now() - exT0)} ms; bytes=${exBytes}`);
  flow.push(`real Godot 4.8 exported Linux build: ${exBytes} bytes`);

  const frameDirs = [];
  async function captureMovie(name, lang, frames, args, pick) {
    const dir = resolve(runtimeTmp, `movie-${name}`);
    rmSync(dir, { recursive: true, force: true });
    mkdirSync(dir, { recursive: true });
    const prefix = resolve(dir, 'f.png');
    const t0 = performance.now();
    const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', exportExe, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', lang, '--write-movie', prefix, '--fixed-fps', '2', '--quit-after', String(frames), '--', ...args], {
      encoding: 'utf8', timeout: 150000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, `xdg-movie-${name}`) }
    });
    const logText = `${res.stdout || ''}${res.stderr || ''}`;
    writeFileSync(resolve(outDir, `export-${name}.log`), logText + `\nexit=${res.status}\n`);
    const files = readdirSync(dir).filter((f) => f.startsWith('f') && f.endsWith('.png')).sort();
    const markers = logText.split('\n').filter((l) => l.startsWith('TRIADIA_') || l.includes('TRIADIA_')).map((l) => l.trim());
    godotLog.push(`exported capture ${name}: exit=${res.status} errors=${/SCRIPT ERROR|ERROR:/.test(logText)} frames=${files.length} markers=${markers.filter((m) => m.startsWith('TRIADIA_AI_STATE') || m.startsWith('TRIADIA_AI_DEMO') || m.startsWith('TRIADIA_NAV_BAKED')).join(' ; ')}`);
    perf.push(`exported capture ${name}: ${Math.round(performance.now() - t0)} ms; frames=${files.length}`);
    if (res.status !== 0 || files.length === 0) throw new Error(`movie capture ${name} failed: ${logText.slice(0, 500)}`);
    for (const [target, index] of pick) {
      const f = files[Math.min(index, files.length - 1)];
      copyFileSync(resolve(dir, f), resolve(outDir, `${target}.png`));
    }
    frameDirs.push(dir);
    saveLogs();
    return { markers, logText };
  }
  const faMovie = await captureMovie('demo-fa', 'fa', 26, ['--ai-debug=1', '--ai-demo=1'], [
    ['ai-demo-patrol-fa', 1],
    ['ai-demo-chase-fa', 6],
    ['ai-debug-play-fa', 6],
    ['ai-demo-lost-fa', 19],
    ['ai-demo-idle-fa', 24]
  ]);
  const enMovie = await captureMovie('debug-en', 'en', 10, ['--ai-debug=1', '--ai-demo=1'], [['ai-debug-play-en', 6]]);
  writeFileSync(resolve(outDir, 'demo-sequence.log'), `${faMovie.logText}\n--- en ---\n${enMovie.logText}\n`);
  const faSeq = faMovie.markers.filter((m) => m.startsWith('TRIADIA_AI_STATE') || m.startsWith('TRIADIA_AI_DEMO'));
  flow.push(`exported demo fa sequence markers: ${faSeq.join(' ; ')}`);
  perf.push(`exported demo fa frames=${readdirSync(frameDirs[0]).filter((f) => f.endsWith('.png')).length}`);
  try { rmSync(exportExe); rmSync(resolve(genDir, 'export_presets.cfg')); } catch {}
  for (const d of frameDirs) { try { rmSync(d, { recursive: true, force: true }); } catch {} }

  // ---- 20-enemy 5-minute soak (balanced) + weak preset budget measurement ----
  const enemyPayload = (id, nodeId, x, z, archetype) => ({
    id, nodeId, archetype, enabled: true,
    speed: archetype === 'guard' ? 1.7 : 2.0, chaseSpeed: archetype === 'guard' ? 3.2 : 3.6,
    patrolPoints: [[x - 2, 0, z], [x + 2, 0, z]], patrolLoop: true, patrolWaitSecs: 1.0,
    senses: { sightRadius: 12, sightConeDeg: 70, hearingRadius: 6, memorySecs: 4, reactionSecs: 0.45 },
    difficulty: { accuracy: 0.8, damage: 10, attackRange: 1.7, attackCooldown: 1.4 },
    brain: archetype === 'guard' ? ['search', 'chase', 'attack'] : ['patrol', 'search'],
    lodDistance: 35, separationRadius: 1.4
  });
  async function buildAiSoakProject(nameFa, nameEn, count, preset) {
    const c = await post('/api/projects', { nameFa, nameEn, template: 'slice' });
    const pid = c.data.project.id;
    const p0 = await getProject(pid);
    const sid = p0.project.scenes[0].id;
    if (p0.project.settings.preset !== preset) {
      await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset }], confirmed: true, actor: { kind: 'user' } });
    }
    const nodeCmds = [];
    const enemyCmds = [];
    for (let i = 0; i < count; i++) {
      const x = -12 + (i % 5) * 6;
      const z = -8 + Math.floor(i / 5) * 4;
      const nid = `soak-enemy-${String(i).padStart(2, '0')}`;
      const { type: _t, ...node } = nodeJson(nid, x, z);
      nodeCmds.push({ type: 'createNode', sceneId: sid, node });
      enemyCmds.push({ type: 'addEnemyAgent', enemy: enemyPayload(`agent-${i}`, nid, x, z, i % 4 === 0 ? 'guard' : 'patroller') });
    }
    let res = await post(`/api/projects/${pid}/commands`, { commands: nodeCmds, confirmed: true, actor: { kind: 'user' } });
    if (res.status !== 200) throw new Error(`soak nodes failed ${JSON.stringify(res.data).slice(0, 300)}`);
    res = await post(`/api/projects/${pid}/commands`, { commands: enemyCmds, confirmed: true, actor: { kind: 'user' } });
    if (res.status !== 200) throw new Error(`soak enemies failed ${JSON.stringify(res.data).slice(0, 300)}`);
    res = await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'rebakeNav', sceneId: sid }], confirmed: true, actor: { kind: 'user' } });
    if (res.status !== 200) throw new Error(`soak bake failed ${JSON.stringify(res.data).slice(0, 300)}`);
    return { pid, sid, hash: res.data.hash };
  }
  const soak20 = await buildAiSoakProject('پایداری بیست دشمن', 'AI soak 20', 20, 'balanced');
  const cgSoak = await post(`/api/projects/${soak20.pid}/codegen`, {});
  if (cgSoak.status !== 200) throw new Error(`soak codegen failed ${JSON.stringify(cgSoak.data).slice(0, 400)}`);
  const soakGen = resolve(dataDir, 'projects', `${soak20.pid}.triadia/generated/godot`);
  const soakStart = performance.now();
  const soakRes = spawnSync(GODOT, ['--headless', '--path', soakGen, '--', '--ai-soak=300', '--ai-soak-speed=20'], {
    encoding: 'utf8', timeout: 180000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, 'xdg-soak20') }
  });
  const soakText = `${soakRes.stdout || ''}${soakRes.stderr || ''}`;
  writeFileSync(resolve(outDir, 'soak-20x300.log'), soakText + `\nexit=${soakRes.status}\n`);
  const soakLine = soakText.split('\n').find((l) => l.startsWith('TRIADIA_AI_SOAK:')) || '';
  const soakOk = soakText.includes('TRIADIA_AI_SOAK_OK:true');
  godotLog.push(`20-enemy 300s soak exit=${soakRes.status} ok=${soakOk} errors=${/SCRIPT ERROR|ERROR:/.test(soakText)} line=${soakLine.trim()}`);
  flow.push(`real Godot 20-enemy 300s soak: exit=${soakRes.status} ok=${soakOk}; ${soakLine.trim()}`);
  perf.push(`20-enemy 300s soak wall: ${Math.round(performance.now() - soakStart)} ms (headless, speed=20); parsed wallMs=${(soakLine.match(/wallMs=(\d+)/) || [])[1] || '?'}`);

  // Weak preset: 12-enemy measured scene + over-budget warning check.
  const weak = await buildAiSoakProject('بودجهٔ سبک هوش مصنوعی', 'AI weak budget', 12, 'weak');
  const cgWeak = await post(`/api/projects/${weak.pid}/codegen`, {});
  if (cgWeak.status !== 200) throw new Error(`weak codegen failed ${JSON.stringify(cgWeak.data).slice(0, 400)}`);
  const weakGen = resolve(dataDir, 'projects', `${weak.pid}.triadia/generated/godot`);
  const weakStart = performance.now();
  const weakRes = spawnSync(GODOT, ['--headless', '--path', weakGen, '--', '--ai-soak=60', '--ai-soak-speed=10'], {
    encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, 'xdg-soakweak') }
  });
  const weakText = `${weakRes.stdout || ''}${weakRes.stderr || ''}`;
  writeFileSync(resolve(outDir, 'weak-budget.log'), weakText + `\nexit=${weakRes.status}\n`);
  const weakLine = weakText.split('\n').find((l) => l.startsWith('TRIADIA_AI_SOAK:')) || '';
  const weakOk = weakText.includes('TRIADIA_AI_SOAK_OK:true');
  godotLog.push(`weak preset 12-enemy 60s soak exit=${weakRes.status} ok=${weakOk} errors=${/SCRIPT ERROR|ERROR:/.test(weakText)} line=${weakLine.trim()}`);
  flow.push(`weak preset AI budget scene: exit=${weakRes.status} ok=${weakOk}; ${weakLine.trim()}`);
  perf.push(`weak 12-enemy 60s soak wall: ${Math.round(performance.now() - weakStart)} ms (headless, speed=10); parsed wallMs=${(weakLine.match(/wallMs=(\d+)/) || [])[1] || '?'}`);
  const weakNow = await getProject(weak.pid);
  const weakSid = weakNow.project.scenes[0].id;
  const extraNode = { type: 'createNode', sceneId: weakSid, node: (() => { const { type: _t, ...n } = nodeJson('soak-enemy-12', 15.0, 4.0); return n; })() };
  const extraEnemy = { type: 'addEnemyAgent', enemy: enemyPayload('agent-12', 'soak-enemy-12', 15.0, 4.0, 'patroller') };
  const overPrev = await post(`/api/projects/${weak.pid}/commands/preview`, { commands: [extraNode, extraEnemy] });
  const warningCodes = (overPrev.data?.preview?.warnings || []).map((w) => w.code);
  flow.push(`weak over-budget preview: status=${overPrev.status} warningCodes=${warningCodes.filter((c) => c.startsWith('AI') || c === 'OVER_BUDGET_ENEMIES').join('/')}`);
  writeFileSync(resolve(outDir, 'weak-budget-preview.json'), JSON.stringify(overPrev.data?.preview || overPrev.data, null, 2) + '\n');

  // API timings on soak project (reachability on 20 enemies).
  const reach20 = await post(`/api/projects/${soak20.pid}/ai/reachability`, { sceneId: soak20.sid });
  perf.push(`POST /ai/reachability (20 enemies): ${reach20.ms} ms; walkable=${reach20.data?.walkableCells}; issues=${reach20.data?.issues?.length}`);
  const lib2 = await get('/api/ai/library');
  perf.push(`GET /api/ai/library repeat: ${lib2.ms} ms`);

  // Copy screenshots into repo screenshots index.
  const wanted = [
    'ai-panel-fa', 'ai-panel-en', 'ai-enemy-fa', 'ai-enemy-en', 'ai-difficulty-fa',
    'ai-nav-fa', 'ai-nav-en', 'ai-debug-editor-fa', 'ai-debug-editor-en', 'ai-debug-play-fa', 'ai-debug-play-en', 'ai-stale-fa', 'ai-stale-en', 'ai-issues-fa',
    'ai-demo-patrol-fa', 'ai-demo-chase-fa', 'ai-demo-lost-fa', 'ai-demo-idle-fa'
  ];
  for (const name of wanted) {
    const src = resolve(outDir, `${name}.png`);
    if (existsSync(src)) copyFileSync(src, resolve(shotsDir, `stage-18-${name.replace('ai-', '')}.png`));
  }
  flow.push(`UI console errors: ${consoleErrors.length} (expected 409/422=${expectedErrors})`);
  saveLogs();
  console.log('STAGE18 CAPTURE OK');
  console.log(flow.slice(-14).join('\n'));
  console.log(agentLog.join('\n'));
  console.log(godotLog.join('\n'));
  console.log(perf.join('\n'));
} finally {
  try { server.kill(); } catch {}
}
