import { chromium } from '../ui/node_modules/playwright-core/index.mjs';
import { mkdirSync, writeFileSync, copyFileSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const CHROME =
  process.env.CHROME_PATH || '/home/doppel/.cache/ms-playwright/chromium-1260/chrome-linux64/chrome';
const base = process.env.TRIADIA_URL || 'http://127.0.0.1:43113';
const dataDir = process.env.TRIADIA_DATA_DIR || '';
const outDir = resolve(process.cwd(), 'docs/evidence/stage-05');
mkdirSync(outDir, { recursive: true });

const browser = await chromium.launch({
  executablePath: CHROME,
  args: ['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=swiftshader', '--enable-webgl']
});
const context = await browser.newContext({
  viewport: { width: 1280, height: 720 },
  deviceScaleFactor: 1,
  acceptDownloads: true
});
const page = await context.newPage();
const consoleErrors = [];
page.on('pageerror', (e) => consoleErrors.push(`pageerror: ${e.message}`));
page.on('console', (m) => {
  if (m.type() === 'error') consoleErrors.push(`console: ${m.text()}`);
});

const flow = [];
const perf = [];
const agentLog = [];

async function shot(name) {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(260);
  await page.screenshot({ path: `${outDir}/${name}.png` });
  flow.push(`captured ${name}.png`);
}

async function api(path, init) {
  const t0 = performance.now();
  const res = await fetch(`${base}${path}`, init);
  const ms = Math.round((performance.now() - t0) * 10) / 10;
  const data = await res.json().catch(() => null);
  return { status: res.status, data, ms };
}

async function openAssetsTab() {
  if (await page.locator('.assets .asset-tabs').isVisible().catch(() => false)) {
    await page.waitForTimeout(250);
    return;
  }
  const btn = page.locator('.rail-tools .rail-btn').nth(1);
  await btn.click();
  await page.waitForSelector('.assets .asset-tabs', { timeout: 8000 });
  await page.waitForTimeout(350);
}

async function switchLang(lang) {
  const idx = lang === 'fa' ? 0 : 1;
  await page.locator('.top-actions .lang button').nth(idx).click();
  await page.waitForTimeout(300);
}

async function importFileViaUi(path, { rightAck = true, maxTexture = '0', normalize = false } = {}) {
  await page.locator('.assets .asset-tabs button').nth(2).click();
  await page.waitForSelector('.assets .hidden-input', { state: 'attached' });
  await page.locator('.assets .hidden-input').setInputFiles(path);
  if (maxTexture !== '0') {
    await page.locator('.assets .field-row select').nth(1).selectOption(maxTexture);
  }
  if (normalize) {
    await page.locator('.assets .check-row input[type="checkbox"]').nth(0).check();
  }
  const rights = page.locator('[data-rights]');
  if (rightAck) await rights.check();
  else await rights.uncheck();
}

// 1) Create slice project through UI.
await page.goto(`${base}/?lang=fa&theme=dark&weak=0`, { waitUntil: 'networkidle' });
await page.waitForSelector('.create-btn');
await page.fill('.name-row input >> nth=0', 'کارگاه دارایی');
await page.fill('.name-row input >> nth=1', 'Asset workshop');
await page.locator('.template-card[data-template="slice"]').click();
await page.click('.create-btn');
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await page.waitForTimeout(700);
const projectId = await page.evaluate(() => location.hash.replace(/^#\/project\//, ''));
flow.push(`created slice project via UI: ${projectId}`);

// 2) Registry: real CC0 catalogue with thumbnails, fa + en.
await openAssetsTab();
await page.locator('.assets .asset-tabs button').nth(1).click();
await page.waitForSelector('.registry-card', { timeout: 10000 });
await page.waitForFunction(
  () => Array.from(document.querySelectorAll('.registry-card img')).some((img) => img.complete && img.naturalWidth > 0),
  null,
  { timeout: 10000 }
);
const registryCount = await page.locator('.registry-card').count();
const firstSources = await page.locator('.registry-card .muted.small').allTextContents();
flow.push(`registry items shown: ${registryCount}; first sources: ${firstSources.slice(0, 3).join(' | ')}`);
await shot('registry-fa');
await switchLang('en');
await shot('registry-en');
await switchLang('fa');

// Search filter.
await page.fill('.assets .search-row input', 'brick');
await page.locator('.assets .search-row button').click();
await page.waitForTimeout(450);
const brickCount = await page.locator('.registry-card').count();
flow.push(`registry search "brick" -> ${brickCount} item(s)`);
await page.fill('.assets .search-row input', '');
await page.locator('.assets .search-row button').click();
await page.waitForTimeout(450);

// 3) One-click install with confirmation modal (Poly Haven CC0 texture).
const brickCard = page.locator('.registry-card').filter({ hasText: 'Brick Wall 001' });
await brickCard.locator('button').click();
await page.waitForSelector('.confirm-msg', { timeout: 5000 });
const confirmText = (await page.locator('.confirm-msg').textContent())?.replace(/\s+/g, ' ').trim();
flow.push(`install confirmation shown: ${confirmText}`);
await shot('confirm-install-fa');
const beforeInstall = (await api(`/api/projects/${projectId}`)).data;
const installStart = performance.now();
await page.locator('[data-confirm-install]').click();
await page.waitForSelector('[data-confirm-install]', { state: 'detached', timeout: 20000 });
await page.locator('.assets .asset-tabs button').nth(0).click();
await page.waitForFunction(
  () => document.querySelectorAll('.asset-card').length >= 1,
  null,
  { timeout: 20000 }
);
const installMs = Math.round(performance.now() - installStart);
const afterInstall = (await api(`/api/projects/${projectId}`)).data;
flow.push(
  `registry install: assets ${beforeInstall.project.assets.length}->${afterInstall.project.assets.length}, undo +${afterInstall.history.undoDepth - beforeInstall.history.undoDepth}, real UI time ${installMs} ms`
);
perf.push(`registry install via real UI (incl. download+hash+manifest): ${installMs} ms`);
await page.waitForTimeout(500);
await shot('installed-provenance-fa');
await switchLang('en');
await shot('installed-provenance-en');
await switchLang('fa');

// 4) Import local glTF model with rig + animation + morph target.
const gltfPath = resolve(process.cwd(), 'crates/asset-pipeline/fixtures/rigged_anim.gltf');
await importFileViaUi(gltfPath);
const importGltfStart = performance.now();
await page.locator('[data-import]').click();
await page.waitForFunction(
  () => document.querySelectorAll('.asset-card').length >= 2,
  null,
  { timeout: 12000 }
);
const gltfImportMs = Math.round(performance.now() - importGltfStart);
perf.push(`local glTF rig+animation import via UI: ${gltfImportMs} ms`);
const detailsAfterGltf = (await api(`/api/projects/${projectId}/assets`)).data;
const gltfAsset = detailsAfterGltf.assets.find((a) => a.originalName === 'rigged_anim.gltf');
const gltfRecord = detailsAfterGltf.records.find((r) => r.assetId === gltfAsset?.id);
flow.push(
  `glTF import: rig bones=${gltfRecord?.rigBones}, animations=${gltfRecord?.animations?.map((a) => a.name).join(',')}, morphTargets=${gltfRecord?.morphTargets}, triangles=${gltfRecord?.triangles}, hash=${gltfAsset?.hash?.slice(0, 12)}`
);
await page.waitForTimeout(400);
await shot('import-gltf-provenance-fa');

// 5) Import local audio with normalisation.
const wavPath = resolve(process.cwd(), 'crates/asset-pipeline/fixtures/audio/tone.wav');
await importFileViaUi(wavPath, { normalize: true });
await page.locator('[data-import]').click();
await page.waitForFunction(
  () => document.querySelectorAll('.asset-card').length >= 3,
  null,
  { timeout: 12000 }
);
const detailsAfterAudio = (await api(`/api/projects/${projectId}/assets`)).data;
const audioAsset = detailsAfterAudio.assets.find((a) => a.originalName === 'tone.wav');
const audioRecord = detailsAfterAudio.records.find((r) => r.assetId === audioAsset?.id);
flow.push(
  `audio import: duration=${audioRecord?.audioDurationSecs}s sr=${audioRecord?.audioSampleRate} variants=${audioRecord?.optimizedVariants?.join(',')}`
);

// 6) Install an ambientCG material bundle (multi-map zip, resized to 512).
const acgCard = page.locator('.registry-card').filter({ hasText: 'Facade 023 A' });
await page.locator('.assets .asset-tabs button').nth(1).click();
await page.waitForSelector('.registry-card', { timeout: 8000 });
await acgCard.locator('button').click();
await page.waitForSelector('[data-confirm-install]', { timeout: 5000 });
await page.locator('.overlay .field-row select').selectOption('512');
await page.locator('[data-confirm-install]').click();
await page.waitForSelector('[data-confirm-install]', { state: 'detached', timeout: 40000 });
await page.locator('.assets .asset-tabs button').nth(0).click();
await page.waitForFunction(
  () => document.querySelectorAll('.asset-card').length >= 4,
  null,
  { timeout: 20000 }
);
await page.waitForTimeout(400);
const detailsAfterAcg = (await api(`/api/projects/${projectId}/assets`)).data;
const acgAsset = detailsAfterAcg.assets.find((a) => a.sourceUrl.includes('Facade023A'));
const acgRecord = detailsAfterAcg.records.find((r) => r.assetId === acgAsset?.id);
flow.push(
  `ambientCG material install: maps=${acgRecord?.textureMaps?.length}, texture=${acgRecord?.textureWidth}x${acgRecord?.textureHeight}, variants=${acgRecord?.optimizedVariants?.join(',')}, optimized=${acgRecord?.sizeBytes}->${acgRecord?.optimizedBytes}`
);
await page.waitForTimeout(400);
await shot('material-bundle-provenance-fa');

// 7) Broken glTF must fail cleanly fa + en, IR unchanged.
await switchLang('en');
const beforeBrokenHash = (await api(`/api/projects/${projectId}`)).data.hash;
const brokenPath = resolve(process.cwd(), 'crates/asset-pipeline/fixtures/broken_accessor.gltf');
await importFileViaUi(brokenPath);
await page.locator('[data-import]').click();
await page.waitForSelector('[data-import-error]', { timeout: 8000 });
const brokenEn = (await page.locator('[data-import-error]').textContent())?.trim();
await shot('import-error-en');
await switchLang('fa');
await page.locator('[data-import]').click();
await page.waitForSelector('[data-import-error]', { timeout: 8000 });
const brokenFa = (await page.locator('[data-import-error]').textContent())?.trim();
await shot('import-error-fa');
const afterBrokenHash = (await api(`/api/projects/${projectId}`)).data.hash;
flow.push(`broken glTF en error: ${brokenEn}`);
flow.push(`broken glTF fa error: ${brokenFa}`);
flow.push(`failed import kept exact IR hash: ${beforeBrokenHash === afterBrokenHash}`);
await page.locator('.assets .asset-tabs button').nth(0).click();
await page.waitForSelector('[data-report-txt]', { timeout: 8000 });
await page.waitForTimeout(300);

// 8) Export licence report txt + json from real project.
const reportTxtPath = `${outDir}/licence-report.txt`;
const [dlTxt] = await Promise.all([
  page.waitForEvent('download', { timeout: 8000 }),
  page.locator('[data-report-txt]').click()
]);
await dlTxt.saveAs(reportTxtPath);
const reportText = readFileSync(reportTxtPath, 'utf8');
flow.push(
  `licence report txt: ${reportText.length} chars, assets=${(reportText.match(/SHA-256:/g) || []).length}, has CC0=${reportText.includes('CC0 1.0 Universal')}, Godot=${reportText.includes('Godot Engine 4.8-stable')}, Vazirmatn=${reportText.includes('Vazirmatn')}, gate clear=${reportText.includes('Export gate: clear')}`
);
await page.waitForSelector('[data-report-json]', { timeout: 8000 });
const [dlJson] = await Promise.all([
  page.waitForEvent('download', { timeout: 8000 }),
  page.locator('[data-report-json]').click()
]);
await dlJson.saveAs(`${outDir}/licence-report.json`);

// 9) Undo removes the last installed asset cleanly from IR + manifest.
const beforeUndo = (await api(`/api/projects/${projectId}`)).data;
await page.locator('.top-center .icon-btn.big').first().click();
await page.waitForTimeout(700);
const afterUndo = (await api(`/api/projects/${projectId}/assets`)).data;
flow.push(
  `UI undo removed material bundle: assets ${beforeUndo.project.assets.length}->${afterUndo.assets.length}, manifest records=${afterUndo.records.length}, undo restored earlier asset set=${!afterUndo.assets.some((a) => a.sourceUrl.includes('Facade023A'))}`
);

// 10) Agent path: confirm gate -> install through Command Bus -> Diff/audit -> UI undo exact hash.
const agentPre = (await api(`/api/projects/${projectId}`)).data;
const gate = await api(`/api/projects/${projectId}/assets/install`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    assetId: 'polyhaven:metal_plate',
    maxTextureSize: 512,
    actor: { kind: 'agent', tool: 'download_install_asset', tokenCost: 24 }
  })
});
agentLog.push(`agent install without confirmation -> HTTP ${gate.status} code ${gate.data?.error?.code}`);
agentLog.push(`confirmation text fa: ${gate.data?.error?.messageFa}`);
agentLog.push(`confirmation text en: ${gate.data?.error?.messageEn}`);
const agentCommit = await api(`/api/projects/${projectId}/assets/install`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    assetId: 'polyhaven:metal_plate',
    confirmed: true,
    maxTextureSize: 512,
    actor: { kind: 'agent', tool: 'download_install_asset', tokenCost: 24 }
  })
});
agentLog.push(`agent confirmed install -> HTTP ${agentCommit.status}`);
if (agentCommit.status === 200) {
  const d = agentCommit.data;
  agentLog.push(`diff summary fa: ${d.outcome.diff.summaryFa}`);
  agentLog.push(`diff summary en: ${d.outcome.diff.summaryEn}`);
  agentLog.push(`added assets: ${JSON.stringify(d.outcome.diff.addedAssets)}`);
  agentLog.push(
    `audit: actor=${d.outcome.audit.actorKind} tool=${d.outcome.audit.tool} cost=${d.outcome.audit.tokenCost} commands=${JSON.stringify(d.outcome.audit.commandKinds)}`
  );
  agentLog.push(`asset record: ${d.asset.id} ${d.record.displayName} ${d.record.textureWidth}x${d.record.textureHeight} variants=${d.record.optimizedVariants.join(',')}`);
  agentLog.push(`hash before ${agentPre.hash}, after agent ${agentCommit.data.hash}`);
}
await page.reload({ waitUntil: 'networkidle' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await openAssetsTab();
await page.locator('.assets .asset-tabs button').nth(0).click();
await page.waitForTimeout(500);
const installedAfterAgent = await page.locator('.asset-card').count();
flow.push(`agent-installed asset visible in provenance panel: cards=${installedAfterAgent}`);
await shot('agent-installed-fa');
await page.locator('.top-actions .ghost').nth(0).click();
await page.waitForSelector('.audit-list li', { timeout: 5000 });
const auditTop = (await page.locator('.audit-list li').first().textContent())?.replace(/\s+/g, ' ').trim();
agentLog.push(`audit modal top: ${auditTop}`);
await shot('agent-audit-fa');
await page.locator('.modal-actions .primary').click();
await page.waitForTimeout(200);
await page.locator('.top-center .icon-btn.big').first().click();
await page.waitForTimeout(700);
const agentUndo = (await api(`/api/projects/${projectId}`)).data;
const agentUndoDetails = (await api(`/api/projects/${projectId}/assets`)).data;
agentLog.push(`UI undo restored exact pre-agent hash: ${agentUndo.hash === agentPre.hash}`);
agentLog.push(`manifest records after agent undo: ${agentUndoDetails.records.length} (assets ${agentUndoDetails.assets.length})`);
flow.push(`agent path undo exact hash: ${agentUndo.hash === agentPre.hash}`);

// 11) Weak-profile timing on the real UI (weak=1) and API operation timings.
const weakStart = Date.now();
await page.goto(`${base}/?lang=fa&theme=dark&weak=1#/project/${projectId}`, { waitUntil: 'domcontentloaded' });
await page.waitForSelector('.canvas-wrap canvas', { timeout: 15000 });
await openAssetsTab();
await page.locator('.assets .asset-tabs button').nth(0).click();
await page.waitForSelector('.asset-card', { timeout: 8000 });
await page.waitForTimeout(400);
const weakLoadMs = Date.now() - weakStart;
perf.push(`weak=1 project load + assets panel on moz1: ${weakLoadMs} ms`);
await shot('weak-assets-fa');

const searchRes = await api(`/api/projects/${projectId}/assets`);
perf.push(`GET asset details (${searchRes.status}) ${searchRes.ms} ms`);
const regSearch = await api(`/api/registry/search?q=planks`);
perf.push(`GET registry search (${regSearch.status}, ${regSearch.data?.items?.length} items) ${regSearch.ms} ms`);
// Import timing for the texture fixture through the real API.
const albedo = readFileSync(resolve(process.cwd(), 'crates/asset-pipeline/fixtures/material_set/albedo.png'));
const imp = await api(`/api/projects/${projectId}/assets/import`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({
    fileName: 'perf_albedo.png',
    contentBase64: albedo.toString('base64'),
    rightsAcknowledged: true,
    options: { maxTextureSize: 128 }
  })
});
perf.push(
  `POST import PNG 256→128 resize (${imp.status}${imp.status === 200 ? `, optimized ${imp.data.record.sizeBytes}→${imp.data.record.optimizedBytes} bytes` : ''}) ${imp.ms} ms`
);
if (imp.status === 200) {
  // Undo this final timing-only import so the project ends at its evidencing state.
  await api(`/api/projects/${projectId}/undo`, { method: 'POST' });
}

flow.push(`console errors: ${consoleErrors.length === 0 ? 'none' : consoleErrors.join(' | ')}`);

writeFileSync(`${outDir}/ui-flow.log`, flow.join('\n') + '\n');
writeFileSync(`${outDir}/performance.log`, perf.join('\n') + '\n');
writeFileSync(`${outDir}/agent-path.log`, agentLog.join('\n') + '\n');
writeFileSync(
  `${outDir}/console.log`,
  `page/console errors: ${consoleErrors.length}\n${consoleErrors.join('\n')}\n`
);

if (dataDir) {
  const manifest = resolve(dataDir, 'projects', `${projectId}.triadia`, 'assets.manifest.json');
  try {
    copyFileSync(manifest, `${outDir}/assets.manifest.sample.json`);
  } catch {
    // manifest copy is optional evidence when running without a local data dir
  }
}
for (const [from, to] of [
  ['registry-fa', 'stage-05-registry-fa.png'],
  ['registry-en', 'stage-05-registry-en.png'],
  ['confirm-install-fa', 'stage-05-confirm-install-fa.png'],
  ['installed-provenance-fa', 'stage-05-provenance-fa.png'],
  ['installed-provenance-en', 'stage-05-provenance-en.png'],
  ['import-gltf-provenance-fa', 'stage-05-gltf-import-fa.png'],
  ['import-error-fa', 'stage-05-import-error-fa.png'],
  ['import-error-en', 'stage-05-import-error-en.png'],
  ['material-bundle-provenance-fa', 'stage-05-material-bundle-fa.png']
]) {
  copyFileSync(`${outDir}/${from}.png`, resolve(process.cwd(), 'screenshots', to));
}

console.log(flow.join('\n'));
console.log(perf.join('\n'));
console.log(agentLog.join('\n'));
await browser.close();
