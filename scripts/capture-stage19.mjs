import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, existsSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';

const ROOT = process.cwd();
const CHROME = process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const GODOT = process.env.TRIADIA_GODOT_BIN || `${process.env.HOME}/.cache/triadia/tools/godot-4.8-stable/Godot_v4.8-stable_linux.x86_64`;
const port = 43124;
const base = `http://127.0.0.1:${port}`;
const dataDir = '/tmp/opencode/triadia-s19';
const runtimeTmp = '/tmp/opencode/triadia-s19-runtime';
const outDir = resolve(ROOT, 'docs/evidence/stage-19');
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

const server = spawn(resolve(ROOT, 'target/debug/app-shell'), ['--data-dir', dataDir, '--port', String(port)], {
  env: { ...process.env, TRIADIA_UI_DIR: resolve(ROOT, 'ui/dist') },
  stdio: ['ignore', 'ignore', 'ignore']
});
let serverExit = false;
server.on('exit', () => { serverExit = true; });

function propNode(id, name, x, y, z, color) {
  return {
    id, parentId: null, name, transform: { position: [x, y, z], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }, kind: 'prop',
    components: [
      { type: 'mesh', shape: { kind: 'sphere', radius: 0.35 } },
      { type: 'material', color, roughness: 0.45, metalness: 0.1, emissive: color, emissiveStrength: 0.5, textureAssetId: null, transparency: 0, uvScale: 1 }
    ],
    visible: true, locked: false, tags: ['pickup']
  };
}
function enemyNode(id, name, x, y, z) {
  return {
    id, parentId: null, name, transform: { position: [x, y, z], rotationEulerDeg: [0, 0, 0], scale: [1, 1, 1] }, kind: 'enemy',
    components: [
      { type: 'mesh', shape: { kind: 'capsule', radius: 0.4, height: 1.7 } },
      { type: 'material', color: '#ff5d6c', roughness: 0.55, metalness: 0.1, emissive: '#000000', emissiveStrength: 0, textureAssetId: null, transparency: 0, uvScale: 1 },
      { type: 'collider', shape: 'capsule', size: [0.8, 1.7, 0.8], radius: 0.4, height: 1.7, trigger: false, layer: 'Enemy' }
    ],
    visible: true, locked: false, tags: ['enemy', 'armored']
  };
}
function enemyConfig(id, nodeId, maxHealth, armor) {
  return {
    id, nodeId, archetype: 'chaser', enabled: true, speed: 2.4, chaseSpeed: 3.8,
    patrolPoints: [], patrolLoop: true, patrolWaitSecs: 1.0,
    senses: { sightRadius: 18.0, sightConeDeg: 95.0, hearingRadius: 8.0, memorySecs: 5.0, reactionSecs: 0.45 },
    difficulty: { accuracy: 0.75, damage: 10.0, attackRange: 1.7, attackCooldown: 1.4, damageType: 'physical', telegraphSecs: 0.3 },
    brain: ['patrol', 'chase', 'attack'], lodDistance: 35.0, separationRadius: 1.4,
    maxHealth, armor
  };
}

async function buildArena(nameFa, nameEn, preset, enemies, withHud) {
  const created = await post('/api/projects', { nameFa, nameEn, template: 'slice' });
  const pid = created.data.project.id;
  const p0 = await getProject(pid);
  if (p0.project.settings.preset !== preset) {
    await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setPreset', preset }], confirmed: true, actor: { kind: 'user' } });
  }
  const sceneId = p0.project.scenes[0].id;
  const playerNode = p0.project.scenes[0].nodes.find((n) => n.kind === 'character');
  const nodes = [
    ...enemies.map((e) => enemyNode(e.nodeId, e.name, e.x, e.y ?? 0.85, e.z)),
    propNode('pickup-health', 'Health pickup', 3.0, 0.8, 3.0, '#4cc38a'),
    propNode('pickup-ammo', 'Ammo pickup', 5.0, 0.8, 3.0, '#4fb8ea'),
    propNode('pickup-bow', 'Bow pickup', 7.0, 0.8, 3.0, '#ffd166')
  ];
  let res = await post(`/api/projects/${pid}/commands`, { commands: nodes.map((node) => ({ type: 'createNode', sceneId, node })), confirmed: true, actor: { kind: 'user' } });
  if (res.status !== 200) throw new Error(`create arena nodes failed ${JSON.stringify(res.data).slice(0, 300)}`);
  res = await post(`/api/projects/${pid}/commands`, { commands: enemies.map((e) => ({ type: 'addEnemyAgent', enemy: enemyConfig(e.id, e.nodeId, e.maxHealth, e.armor) })), confirmed: true, actor: { kind: 'user' } });
  if (res.status !== 200) throw new Error(`add arena enemies failed ${JSON.stringify(res.data).slice(0, 300)}`);
  const lib = (await get('/api/combat/library')).data;
  const cfg = JSON.parse(JSON.stringify(lib.starter));
  cfg.health = { maxHp: 100, armor: 25, regenPerSec: 5, regenDelaySecs: 2, respawnSecs: 0.6, respawnFullHealth: true, invulnerabilitySecs: 0.2 };
  cfg.resistances = [{ id: 'res-armored', targetTag: 'armored', damageType: 'physical', multiplier: 0.5 }];
  cfg.weapons.push({
    id: 'plasma', preset: 'custom', nameFa: 'پلاسما', nameEn: 'Plasma', kind: 'projectile', damageType: 'energy', damage: 22,
    critChance: 0.1, critMultiplier: 1.5, fireRate: 2.0, range: 35, spreadDeg: 0, recoilPitchDeg: 1.0, recoilRecoveryDeg: 14,
    ammoCapacity: 8, reserveAmmo: 24, reloadSecs: 1.0, projectileSpeed: 28, projectileGravity: 0, swingArcDeg: 0, modelAssetId: null, soundAssetId: null
  });
  cfg.feedback = { hitstopSecs: 0.04, shakeStrength: 0.35, shakeSecs: 0.18, flashSecs: 0.12, damageNumbers: true, shakeEnabled: true, flashEnabled: true, intensity: 'family' };
  cfg.death = { ragdollStub: true, deathAnimSecs: 0.4, respawnEnabled: true, lootDrops: [{ id: 'loot-health', targetTag: 'armored', pickupKind: 'health', amount: 10, weaponId: '', chance: 1.0 }] };
  cfg.pickups = [
    { id: 'pk-health', nodeId: 'pickup-health', kind: 'health', amount: 30, weaponId: '', respawnSecs: 3 },
    { id: 'pk-ammo', nodeId: 'pickup-ammo', kind: 'ammo', amount: 20, weaponId: '', respawnSecs: 0 },
    { id: 'pk-bow', nodeId: 'pickup-bow', kind: 'weapon', amount: 0, weaponId: 'bow', respawnSecs: 0 }
  ];
  cfg.friendlyFire = false;
  res = await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setCombatConfig', combat: cfg }], confirmed: true, actor: { kind: 'user' } });
  if (res.status !== 200) throw new Error(`set combat failed ${JSON.stringify(res.data).slice(0, 500)}`);
  if (withHud) {
    const hud = { widgets: [
      { id: 'w-hp', kind: 'bar', variable: 'player_health', labelFa: 'جان', labelEn: 'Health', anchor: 'top_left', x: 16, y: 16, width: 220, height: 44, color: '#ff5d6c', max: 100, icon: '', visible: true },
      { id: 'w-armor', kind: 'bar', variable: 'player_armor', labelFa: 'زره', labelEn: 'Armor', anchor: 'top_left', x: 16, y: 68, width: 220, height: 32, color: '#4fb8ea', max: 25, icon: '', visible: true },
      { id: 'w-ammo', kind: 'counter', variable: 'player_ammo', labelFa: 'خشاب', labelEn: 'Ammo', anchor: 'bottom_right', x: -190, y: -70, width: 170, height: 44, color: '#ffd166', max: 30, icon: '•', visible: true },
      { id: 'w-weapon', kind: 'text', variable: 'player_weapon', labelFa: 'سلاح', labelEn: 'Weapon', anchor: 'bottom_right', x: -210, y: -120, width: 190, height: 38, color: '#ffffff', max: 100, icon: '', visible: true }
    ] };
    res = await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'setHudConfig', hud }], confirmed: true, actor: { kind: 'user' } });
    if (res.status !== 200) throw new Error(`set HUD failed ${JSON.stringify(res.data).slice(0, 500)}`);
  }
  res = await post(`/api/projects/${pid}/commands`, {
    commands: [{
      type: 'addBehaviorCard',
      behavior: {
        id: 'b-shield', targetNodeId: playerNode.id, cardKind: 'card_stack', params: {},
        sentenceFa: 'وقتی بازیکن آسیب دید ۴ تا و ۱۰ درصد کم شود', sentenceEn: 'When the player is damaged mitigate 4 flat and 10 percent',
        cards: [
          { id: 'c1', cardType: 'on_damaged', params: { damage_type: '', min_amount: 0 }, enabled: true, breakpoint: false },
          { id: 'c2', cardType: 'mitigate_damage', params: { amount: 4, percent: 10 }, enabled: true, breakpoint: false }
        ], enabled: true, once: false, cooldownSecs: 0, priority: 0
      }
    }], confirmed: true, actor: { kind: 'user' }
  });
  if (res.status !== 200) throw new Error(`add shield card failed ${JSON.stringify(res.data).slice(0, 500)}`);
  res = await post(`/api/projects/${pid}/commands`, { commands: [{ type: 'rebakeNav', sceneId }], confirmed: true, actor: { kind: 'user' } });
  return { pid, sceneId, playerId: playerNode.id, hash: res.data.hash };
}

try {
  for (let i = 0; i < 100; i++) {
    try { const r = await fetch(`${base}/api/health`); if (r.ok) break; } catch {}
    if (serverExit) throw new Error('app-shell exited early');
    await sleep(100);
  }
  saveLogs();

  // ---- Library + arena project ----
  const libRes = await get('/api/combat/library');
  if (libRes.status !== 200) throw new Error('combat library failed');
  writeFileSync(resolve(outDir, 'combat-library.json'), JSON.stringify(libRes.data, null, 2) + '\n');
  perf.push(`GET /api/combat/library: ${libRes.ms} ms; presets=${libRes.data.weaponPresets.length}`);
  flow.push(`combat library: presets=${libRes.data.weaponPresets.map((w) => w.id).join('/')} kinds=${libRes.data.weaponKinds.join('/')} pickupKinds=${libRes.data.pickupKinds.join('/')} intensities=${libRes.data.feedbackIntensities.join('/')}`);

  const arena = await buildArena('میدان رزم', 'Combat arena', 'balanced', [
    { id: 'enemy-1', nodeId: 'enemy-1', name: 'Arena enemy', x: 0.0, z: 2.0, maxHealth: 60, armor: 5 }
  ], true);
  const projectId = arena.pid;
  flow.push(`arena project ${projectId}: enemy=1 pickup nodes=3 HUD widgets=4 shield card stack=on_damaged+mitigate_damage nav baked`);
  const initial = await getProject(projectId);
  const hashBeforeUi = initial.hash;

  // ---- Browser UI flow ----
  const browser = await chromium.launch({ executablePath: CHROME, args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl'] });
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  page.setDefaultTimeout(60000);
  const consoleErrors = [];
  page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`); });
  async function shot(name) {
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(280);
    await page.screenshot({ path: resolve(outDir, `${name}.png`) });
    flow.push(`captured ${name}.png`);
    saveLogs();
  }
  async function switchLang(lang) {
    await page.evaluate((target) => {
      const buttons = document.querySelectorAll('.top-actions .lang button');
      buttons[target === 'fa' ? 0 : 1]?.click();
    }, lang);
    await page.waitForFunction((target) => document.documentElement.lang === target, lang, { timeout: 60000 });
    await page.waitForTimeout(300);
  }
  async function openCombat(lang = 'fa') {
    await page.goto(`${base}/?lang=${lang}&theme=dark&weak=0#/project/${projectId}`, { waitUntil: 'networkidle' });
    await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
    await page.waitForTimeout(420);
    if ((await page.locator('[data-combat-panel]').count()) === 0) {
      await page.locator('.rail-tools .rail-btn').nth(13).evaluate((el) => el.click());
    }
    await page.waitForSelector('[data-combat-panel]', { timeout: 9000 });
    await page.waitForTimeout(400);
  }
  async function domClick(selector) {
    await page.locator(selector).first().evaluate((el) => el.click());
    await page.waitForTimeout(220);
  }
  async function setField(selector, value) {
    await page.locator(selector).first().evaluate((el, v) => {
      el.focus();
      el.value = String(v);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      el.blur();
    }, value);
    await page.waitForTimeout(240);
  }
  async function checkToggle(selector, want) {
    await page.locator(selector).first().evaluate((el, w) => { if (Boolean(el.checked) !== w) el.click(); }, want);
    await page.waitForTimeout(240);
  }
  async function waitHashChange(oldHash, label) {
    for (let i = 0; i < 120; i++) {
      const h = await getHash(projectId);
      if (h !== oldHash) return h;
      await sleep(100);
    }
    throw new Error(`timeout waiting for hash change: ${label}`);
  }
  async function uiUndo(expectedHash, label) {
    await page.locator('.top-center .icon-btn.big').first().evaluate((el) => el.click());
    let ok = false;
    for (let i = 0; i < 100; i++) { if ((await getHash(projectId)) === expectedHash) { ok = true; break; } await sleep(100); }
    flow.push(`UI undo ${label} exact=${ok}`);
    if (!ok) throw new Error(`UI undo ${label} failed`);
  }

  await openCombat('fa');
  await shot('combat-panel-fa');
  await switchLang('en');
  await shot('combat-panel-en');
  await switchLang('fa');

  // Health edit + undo.
  let h0 = await getHash(projectId);
  await setField('[data-combat-health="maxHp"]', 120);
  let h1 = await waitHashChange(h0, 'maxHp');
  let val = (await getProject(projectId)).project.combat.health.maxHp;
  flow.push(`UI health maxHp 100->120 committed: value=${val}; hash ${h0.slice(0, 8)}->${h1.slice(0, 8)}`);
  await uiUndo(h0, 'health maxHp');

  // Weapon edit + undo.
  await domClick('[data-combat-weapon="pistol"] .weapon-title');
  await page.locator('[data-combat-weapon-edit]').scrollIntoViewIfNeeded();
  await shot('combat-weapon-fa');
  h0 = await getHash(projectId);
  await setField('[data-combat-weapon-field="damage"]', 20);
  h1 = await waitHashChange(h0, 'pistol damage');
  const cfgW = (await getProject(projectId)).project.combat;
  flow.push(`UI pistol damage 16->20 committed: value=${cfgW.weapons.find((w) => w.id === 'pistol').damage}; hash ${h0.slice(0, 8)}->${h1.slice(0, 8)}`);
  await uiUndo(h0, 'pistol damage');

  // Feedback accessibility toggle + undo.
  await page.locator('[data-combat-feedback]').first().scrollIntoViewIfNeeded();
  await shot('combat-feedback-fa');
  h0 = await getHash(projectId);
  await checkToggle('[data-combat-feedback="shakeEnabled"]', false);
  h1 = await waitHashChange(h0, 'shake toggle');
  const fb = (await getProject(projectId)).project.combat.feedback;
  flow.push(`UI feedback shakeEnabled true->false committed: value=${fb.shakeEnabled}; intensity=${fb.intensity}`);
  await uiUndo(h0, 'shakeEnabled');

  // Resistance + loot + pickup rows add and undo.
  h0 = await getHash(projectId);
  await page.locator('[data-combat-types]').scrollIntoViewIfNeeded();
  await domClick('[data-combat-add-resistance]');
  h1 = await waitHashChange(h0, 'add resistance');
  flow.push(`UI added resistance row count=${(await getProject(projectId)).project.combat.resistances.length}`);
  await uiUndo(h0, 'add resistance');

  h0 = await getHash(projectId);
  await page.locator('[data-combat-death]').scrollIntoViewIfNeeded();
  await domClick('[data-combat-add-loot]');
  h1 = await waitHashChange(h0, 'add loot');
  flow.push(`UI added loot row count=${(await getProject(projectId)).project.combat.death.lootDrops.length}`);
  await uiUndo(h0, 'add loot');

  h0 = await getHash(projectId);
  await page.locator('[data-combat-pickups]').scrollIntoViewIfNeeded();
  await domClick('[data-combat-add-pickup]');
  h1 = await waitHashChange(h0, 'add pickup');
  flow.push(`UI added pickup row count=${(await getProject(projectId)).project.combat.pickups.length}`);
  await uiUndo(h0, 'add pickup');
  await page.locator('[data-combat-pickups]').scrollIntoViewIfNeeded();
  await shot('combat-pickups-fa');

  // Balance table fa/en.
  await page.locator('[data-combat-balance]').scrollIntoViewIfNeeded();
  await page.waitForSelector('[data-balance-row]', { timeout: 9000 });
  await page.waitForTimeout(500);
  const rowCount = await page.locator('[data-balance-row]').count();
  flow.push(`UI balance sheet rows=${rowCount}; pistol/standard row="${(await page.locator('[data-balance-row="pistol:standard"]').innerText()).replace(/\s+/g, ' ')}"`);
  await shot('combat-balance-fa');
  await switchLang('en');
  await page.waitForSelector('[data-balance-row]', { timeout: 9000 });
  await shot('combat-balance-en');
  await switchLang('fa');
  // Re-select pistol for weapon flow state before closing.
  await shot('combat-mobile-note-fa');
  await browser.close();
  await sleep(200);

  // ---- Agent path proof ----
  const preHash = await getHash(projectId);
  const cfg0 = (await getProject(projectId)).project.combat;
  const cfgTune = JSON.parse(JSON.stringify(cfg0));
  cfgTune.weapons.find((w) => w.id === 'pistol').damage = 22;
  const tuneCmd = { type: 'setCombatConfig', combat: cfgTune };
  const unTune = await post(`/api/projects/${projectId}/commands`, { commands: [tuneCmd], actor: { kind: 'agent', tool: 'combat_tune_weapon', tokenCost: 8 } });
  agentLog.push(`unconfirmed combat_tune_weapon status=${unTune.status} code=${unTune.data?.error?.code} bilingual=${Boolean(unTune.data?.error?.messageFa && unTune.data?.error?.messageEn)} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okTune = await post(`/api/projects/${projectId}/commands`, { commands: [tuneCmd], confirmed: true, actor: { kind: 'agent', tool: 'combat_tune_weapon', tokenCost: 8 } });
  agentLog.push(`confirmed combat_tune_weapon status=${okTune.status} audit=${okTune.data?.outcome?.audit?.actorKind}/${okTune.data?.outcome?.audit?.tool}/${okTune.data?.outcome?.audit?.tokenCost} pistolDamage=${okTune.data?.outcome?.project?.combat?.weapons?.find((w) => w.id === 'pistol')?.damage}`);
  const uTune = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo combat_tune_weapon exact=${uTune.data?.hash === preHash}`);

  const cfgEquip = JSON.parse(JSON.stringify(cfg0));
  cfgEquip.defaultWeaponId = 'rifle';
  const equipCmd = { type: 'setCombatConfig', combat: cfgEquip };
  const unEquip = await post(`/api/projects/${projectId}/commands`, { commands: [equipCmd], actor: { kind: 'agent', tool: 'combat_equip_preset', tokenCost: 10 } });
  agentLog.push(`unconfirmed combat_equip_preset status=${unEquip.status} code=${unEquip.data?.error?.code} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okEquip = await post(`/api/projects/${projectId}/commands`, { commands: [equipCmd], confirmed: true, actor: { kind: 'agent', tool: 'combat_equip_preset', tokenCost: 10 } });
  agentLog.push(`confirmed combat_equip_preset status=${okEquip.status} audit=${okEquip.data?.outcome?.audit?.tool}/${okEquip.data?.outcome?.audit?.tokenCost} default=${okEquip.data?.outcome?.project?.combat?.defaultWeaponId}`);
  const uEquip = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo combat_equip_preset exact=${uEquip.data?.hash === preHash}`);

  const cfgHealth = JSON.parse(JSON.stringify(cfg0));
  cfgHealth.health.maxHp = 140;
  cfgHealth.feedback.shakeEnabled = false;
  cfgHealth.feedback.intensity = 'reduced';
  const healthCmd = { type: 'setCombatConfig', combat: cfgHealth };
  const unHealth = await post(`/api/projects/${projectId}/commands`, { commands: [healthCmd], actor: { kind: 'agent', tool: 'combat_configure_health_feedback', tokenCost: 8 } });
  agentLog.push(`unconfirmed combat_configure_health_feedback status=${unHealth.status} code=${unHealth.data?.error?.code} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const okHealth = await post(`/api/projects/${projectId}/commands`, { commands: [healthCmd], confirmed: true, actor: { kind: 'agent', tool: 'combat_configure_health_feedback', tokenCost: 8 } });
  agentLog.push(`confirmed combat_configure_health_feedback status=${okHealth.status} audit=${okHealth.data?.outcome?.audit?.tool}/${okHealth.data?.outcome?.audit?.tokenCost} maxHp=${okHealth.data?.outcome?.project?.combat?.health?.maxHp} shake=${okHealth.data?.outcome?.project?.combat?.feedback?.shakeEnabled}`);
  const uHealth = await post(`/api/projects/${projectId}/undo`, {});
  agentLog.push(`undo combat_configure_health_feedback exact=${uHealth.data?.hash === preHash}`);

  const balRes = await get(`/api/projects/${projectId}/combat/balance`);
  writeFileSync(resolve(outDir, 'balance-sheet.json'), JSON.stringify(balRes.data, null, 2) + '\n');
  const bj = balRes.data;
  const pStd = bj.balance.rows.find((r) => r.weaponId === 'pistol' && r.targetId === 'standard');
  const pEnemy = bj.balance.rows.find((r) => r.weaponId === 'pistol' && r.targetId === 'enemy-1');
  agentLog.push(`combat_simulate_dps status=${balRes.status} hashUnchanged=${bj.hash === preHash} rows=${bj.balance.rows.length} targets=${bj.balance.targets.map((t) => t.id).join('/')} pistolStd=${pStd.expectedHitDamage}/${pStd.hitsToKill}/${pStd.ttkSecs.toFixed(3)} pistolEnemy=${pEnemy.expectedHitDamage}/${pEnemy.hitsToKill} formulaEn="${bj.balance.formulaEn.slice(0, 70)}…"`);
  perf.push(`GET /combat/balance: ${balRes.ms} ms; rows=${bj.balance.rows.length}`);

  const cfgBad = JSON.parse(JSON.stringify(cfg0));
  cfgBad.health.maxHp = 0;
  cfgBad.weapons[0].damageType = 'laser';
  const badRes = await post(`/api/projects/${projectId}/commands`, { commands: [{ type: 'setCombatConfig', combat: cfgBad }], confirmed: true });
  agentLog.push(`invalid combat config rejected status=${badRes.status} code=${badRes.data?.error?.code || badRes.data?.issues?.[0]?.code} bilingual=${Boolean(badRes.data?.error?.messageFa || badRes.data?.issues?.[0]?.messageFa)} hashUnchanged=${(await getHash(projectId)) === preHash}`);
  const hist = await get(`/api/projects/${projectId}/history`);
  const auditTools = [...new Set((hist.data?.audit || []).filter((a) => a.actorKind === 'agent').map((a) => a.tool))];
  agentLog.push(`audit agent tools recorded=${auditTools.join(',')}`);
  saveLogs();

  // ---- Real Godot runtime: headless self-test ----
  const cgT0 = performance.now();
  const cg = await post(`/api/projects/${projectId}/codegen`, {});
  if (cg.status !== 200) throw new Error(`codegen failed ${JSON.stringify(cg.data).slice(0, 500)}`);
  perf.push(`POST codegen (combat arena): ${Math.round(performance.now() - cgT0)} ms; files=${cg.data.report.files.length}; hash=${cg.data.report.generatedHash.slice(0, 12)}`);
  const genDir = resolve(dataDir, 'projects', `${projectId}.triadia/generated/godot`);
  flow.push(`codegen OK: files=${cg.data.report.files.length}; combat_runtime=${cg.data.report.files.includes('scripts/combat_runtime.gd')}; card_stacks=${cg.data.report.files.includes('scripts/card_stacks.gd')}; game_state=${cg.data.report.files.includes('scripts/game_state.gd')}`);

  const testRes = spawnSync(GODOT, ['--headless', '--path', genDir, '--', '--combat-test=1'], {
    encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, 'xdg-headless-test') }
  });
  const testText = `${testRes.stdout || ''}${testRes.stderr || ''}`;
  writeFileSync(resolve(outDir, 'combat-headless-test.log'), testText + `\nexit=${testRes.status}\n`);
  const markers = testText.split('\n').filter((l) => l.startsWith('TRIADIA_COMBAT_') || l.startsWith('TRIADIA_AI_TELEGRAPH'));
  godotLog.push(`headless combat self-test exit=${testRes.status} scriptErrors=${/SCRIPT ERROR|Parse Error/.test(testText)} markers=${markers.length}`);
  const keyMarkers = markers.filter((l) => /TRIADIA_COMBAT_(READY|CONTROLS|TEST_PIPELINE|BALANCE|SHOT|MELEE|PROJECTILE|PROJECTILE_HIT|HIT:|INTERCEPT|PICKUP|RELOAD|TEST_RELOAD|INPUT|DEATH|RESPAWN|TEST_DONE)/.test(l));
  for (const l of keyMarkers) godotLog.push(`  ${l.trim()}`);
  flow.push(`headless Godot self-test: exit=${testRes.status} pipeline=${testText.includes('TRIADIA_COMBAT_TEST_PIPELINE:afterCrit=20.00:afterResist=10.00:armorAbsorbed=5.00:healthDamage=5.00')} balance=${testText.includes('TRIADIA_COMBAT_BALANCE:weapon=pistol:target=standard:expectedHit=17.8000')} melee=${testText.includes('TRIADIA_COMBAT_MELEE:weapon=sword:hits=1')} bow=${testText.includes('TRIADIA_COMBAT_PROJECTILE_HIT:weapon=bow:')} plasma=${testText.includes('TRIADIA_COMBAT_PROJECTILE_HIT:weapon=plasma:')} reload=${testText.includes('TRIADIA_COMBAT_TEST_RELOAD:ammo=12:reserve=8')} pickup=${testText.includes('TRIADIA_COMBAT_PICKUP:')} intercept=${testText.includes('TRIADIA_COMBAT_INTERCEPT:target=player:')} inputs=${testText.includes('TRIADIA_COMBAT_INPUT:mouse:fire') && testText.includes('TRIADIA_COMBAT_INPUT:keyboard:fire') && testText.includes('TRIADIA_COMBAT_INPUT:gamepad:fire') && testText.includes('TRIADIA_COMBAT_INPUT:touch:fire')} deathRespawn=${testText.includes('TRIADIA_COMBAT_DEATH:target=player:') && testText.includes('TRIADIA_COMBAT_RESPAWN:target=player:')} done=${testText.includes('TRIADIA_COMBAT_TEST_DONE')}`);
  saveLogs();

  // ---- Exported Linux arena captures fa/en ----
  const presetsCfg = (exportExe) => `[preset.0]\n\nname="Linux"\nplatform="Linux"\nrunnable=true\nadvanced_options=false\ndedicated_server=false\ncustom_features=""\nexport_filter="all_resources"\ninclude_filter=""\nexclude_filter=""\nexport_path="${exportExe}"\nencryption_include_filters=""\nencryption_exclude_filters=""\nencrypt_pck=false\nencrypt_directory=false\nscript_export_mode=2\n\n[preset.0.options]\n\ncustom_template/debug=""\ncustom_template/release=""\ndebug/export_console_wrapper=1\nbinary_format/embed_pck=true\ntexture_format/s3tc_bptc=true\ntexture_format/etc2_astc=true\nbinary_format/architecture="x86_64"\n`;
  async function exportAndCapture(tag, gen, picks, benchSecs) {
    const exe = resolve(runtimeTmp, `linux-export-${tag}.x86_64`);
    writeFileSync(resolve(gen, 'export_presets.cfg'), presetsCfg(exe));
    const t0 = performance.now();
    const ex = spawnSync(GODOT, ['--headless', '--path', gen, '--export-release', 'Linux', exe], { encoding: 'utf8', timeout: 180000 });
    writeFileSync(resolve(outDir, `export-${tag}.log`), `${ex.stdout || ''}${ex.stderr || ''}\nexit=${ex.status}\n`);
    if (ex.status !== 0 || !existsSync(exe)) throw new Error(`export ${tag} failed exit=${ex.status}`);
    const bytes = readFileSync(exe).length;
    perf.push(`Linux export (${tag}): ${Math.round(performance.now() - t0)} ms; bytes=${bytes}`);
    flow.push(`real Godot 4.8 ${tag} Linux export: ${bytes} bytes`);
    for (const run of picks) {
      const dir = resolve(runtimeTmp, `movie-${tag}-${run.name}`);
      rmSync(dir, { recursive: true, force: true });
      mkdirSync(dir, { recursive: true });
      const prefix = resolve(dir, 'f.png');
      const m0 = performance.now();
      const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', exe, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--language', run.lang, '--write-movie', prefix, '--fixed-fps', '2', '--quit-after', String(run.frames), '--', ...run.args], {
        encoding: 'utf8', timeout: 150000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, `xdg-movie-${tag}-${run.name}`) }
      });
      const logText = `${res.stdout || ''}${res.stderr || ''}`;
      writeFileSync(resolve(outDir, `export-${tag}-${run.name}.log`), logText + `\nexit=${res.status}\n`);
      const files = readdirSync(dir).filter((f) => f.startsWith('f') && f.endsWith('.png')).sort();
      const combatMarkers = logText.split('\n').filter((l) => l.includes('TRIADIA_COMBAT_') || l.includes('TRIADIA_AI_TELEGRAPH')).map((l) => l.trim());
      godotLog.push(`exported ${tag}-${run.name} exit=${res.status} errors=${/SCRIPT ERROR|ERROR:/.test(logText)} frames=${files.length} events=${combatMarkers.length}`);
      const summary = combatMarkers.filter((l) => /COMBAT_(READY|SHOT|HIT:|FEEDBACK|INTERCEPT|DEATH|LOOT|PICKUP|DAMAGE)/.test(l)).slice(0, 16);
      for (const l of summary) godotLog.push(`  ${l}`);
      perf.push(`exported ${tag}-${run.name} capture: ${Math.round(performance.now() - m0)} ms; frames=${files.length}`);
      if (res.status !== 0 || !files.length) throw new Error(`movie ${tag}-${run.name} failed: ${logText.slice(0, 500)}`);
      for (const [target, index] of run.pick) {
        copyFileSync(resolve(dir, files[Math.min(index, files.length - 1)]), resolve(outDir, `${target}.png`));
      }
      writeFileSync(resolve(outDir, `combat-${tag}-${run.name}.log`), logText + `\nexit=${res.status}\n`);
      rmSync(dir, { recursive: true, force: true });
    }
    let benchText = '';
    if (benchSecs > 0) {
      const b0 = performance.now();
      const res = spawnSync('xvfb-run', ['-a', '-s', '-screen 0 1280x720x24', exe, '--rendering-driver', 'opengl3', '--audio-driver', 'Dummy', '--resolution', '1280x720', '--', `--combat-bench=${benchSecs}`, '--combat-demo=1'], {
        encoding: 'utf8', timeout: 120000, env: { ...process.env, XDG_DATA_HOME: resolve(runtimeTmp, `xdg-bench-${tag}`) }
      });
      benchText = `${res.stdout || ''}${res.stderr || ''}`;
      writeFileSync(resolve(outDir, `weak-bench-${tag}.log`), benchText + `\nexit=${res.status}\n`);
      const line = benchText.split('\n').find((l) => l.startsWith('TRIADIA_COMBAT_BENCH:')) || '';
      godotLog.push(`bench ${tag} exit=${res.status} scriptErrors=${/SCRIPT ERROR/.test(benchText)} line=${line.trim()}`);
      flow.push(`weak preset exported combat bench: exit=${res.status}; ${line.trim()}`);
      perf.push(`weak preset exported bench (${tag}): wall ${Math.round(performance.now() - b0)} ms; ${line.trim()}`);
    }
    try { rmSync(exe); rmSync(resolve(gen, 'export_presets.cfg')); } catch {}
    return benchText;
  }

  await exportAndCapture('arena', genDir, [
    { name: 'fa', lang: 'fa', frames: 18, args: ['--combat-demo=1'], pick: [
      ['combat-arena-approach-fa', 1],
      ['combat-arena-hit-fa', 3],
      ['combat-arena-feedback-fa', 5],
      ['combat-arena-death-fa', 10],
      ['combat-arena-late-fa', 15]
    ] },
    { name: 'en', lang: 'en', frames: 12, args: ['--combat-demo=1'], pick: [
      ['combat-arena-hit-en', 3],
      ['combat-arena-feedback-en', 5],
      ['combat-arena-death-en', 9]
    ] }
  ], 0);

  // ---- Weak preset combat scene bench + screenshot ----
  const weak = await buildArena('میدان رزم سبک', 'Combat arena weak', 'weak', [
    { id: 'enemy-1', nodeId: 'enemy-1', name: 'Arena enemy 1', x: 0.0, z: 5.3, maxHealth: 60, armor: 5 },
    { id: 'enemy-2', nodeId: 'enemy-2', name: 'Arena enemy 2', x: -2.2, z: 4.6, maxHealth: 60, armor: 5 },
    { id: 'enemy-3', nodeId: 'enemy-3', name: 'Arena enemy 3', x: 2.2, z: 4.6, maxHealth: 60, armor: 5 }
  ], true);
  const cgWeak = await post(`/api/projects/${weak.pid}/codegen`, {});
  if (cgWeak.status !== 200) throw new Error(`weak codegen failed ${JSON.stringify(cgWeak.data).slice(0, 400)}`);
  const weakGen = resolve(dataDir, 'projects', `${weak.pid}.triadia/generated/godot`);
  await exportAndCapture('weak', weakGen, [
    { name: 'fa', lang: 'fa', frames: 8, args: ['--combat-demo=1'], pick: [
      ['combat-arena-weak-fa', 1],
      ['combat-arena-weak-hit-fa', 4]
    ] }
  ], 4);

  // Reachability/validation snapshot of arena.
  const reach = await post(`/api/projects/${projectId}/ai/reachability`, { sceneId: arena.sceneId });
  perf.push(`POST /ai/reachability arena: ${reach.ms} ms; issues=${reach.data?.issues?.length}`);

  // Copy screenshots into repo screenshots index.
  const wanted = [
    'combat-panel-fa', 'combat-panel-en', 'combat-weapon-fa', 'combat-feedback-fa', 'combat-pickups-fa',
    'combat-balance-fa', 'combat-balance-en',
    'combat-arena-approach-fa', 'combat-arena-hit-fa', 'combat-arena-feedback-fa', 'combat-arena-death-fa', 'combat-arena-late-fa',
    'combat-arena-hit-en', 'combat-arena-feedback-en', 'combat-arena-death-en',
    'combat-arena-weak-fa', 'combat-arena-weak-hit-fa'
  ];
  for (const name of wanted) {
    const src = resolve(outDir, `${name}.png`);
    if (existsSync(src)) copyFileSync(src, resolve(ROOT, 'screenshots', `stage-19-${name.replace('combat-', '')}.png`));
  }
  flow.push(`UI console errors: ${consoleErrors.length}`);
  saveLogs();
  console.log('STAGE19 CAPTURE OK');
  console.log(flow.slice(-12).join('\n'));
  console.log(agentLog.join('\n'));
  console.log(godotLog.slice(0, 40).join('\n'));
  console.log(perf.join('\n'));
} finally {
  try { server.kill(); } catch {}
}
