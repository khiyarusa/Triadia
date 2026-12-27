<script lang="ts">
  import { onMount } from 'svelte';
  import { editor, activeScene, runCommands, toast } from '../lib/editor.svelte';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import type { CombatConfig, DeathConfig, CombatFeedback, CombatHealth, LootDropDef, PickupDef, ResistanceDef, WeaponDef } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  const scene = $derived(activeScene());
  const rawCombat = $derived(project?.combat);
  const active = $derived(rawCombat != null);

  interface Library {
    weaponKinds: string[];
    pickupKinds: string[];
    feedbackIntensities: string[];
    weaponPresets: WeaponDef[];
    damageTypes: { id: string; nameFa: string; nameEn: string; color: string }[];
    healthDefaults: CombatHealth;
    feedbackDefaults: CombatFeedback;
    deathDefaults: DeathConfig;
    starter: CombatConfig;
    ranges: Record<string, number[]>;
  }
  interface BalanceRow {
    weaponId: string;
    weaponNameFa: string;
    weaponNameEn: string;
    kind: string;
    damageType: string;
    targetId: string;
    targetNameFa: string;
    targetNameEn: string;
    expectedHitDamage: number;
    burstDps: number;
    sustainedDps: number;
    hitsToKill: number;
    ttkSecs: number;
  }
  interface BalanceSheet {
    rows: BalanceRow[];
    formulaFa: string;
    formulaEn: string;
  }

  let library = $state<Library | null>(null);
  let balance = $state<BalanceSheet | null>(null);
  let selectedWeaponId = $state('');
  let busy = $state(false);
  let libError = $state('');

  function defaultConfig(): CombatConfig {
    return {
      health: { maxHp: 100, armor: 0, regenPerSec: 0, regenDelaySecs: 5, respawnSecs: 2, respawnFullHealth: true, invulnerabilitySecs: 0.5 },
      damageTypes: library?.damageTypes ?? [],
      resistances: [],
      weapons: [],
      defaultWeaponId: '',
      feedback: { hitstopSecs: 0.04, shakeStrength: 0.35, shakeSecs: 0.18, flashSecs: 0.12, damageNumbers: true, shakeEnabled: true, flashEnabled: true, intensity: 'family' },
      death: { ragdollStub: true, deathAnimSecs: 1.2, respawnEnabled: true, lootDrops: [] },
      pickups: [],
      friendlyFire: false
    };
  }
  function normalized(): CombatConfig {
    const base = defaultConfig();
    if (!rawCombat) return base;
    return {
      health: { ...base.health, ...(rawCombat.health ?? {}) },
      damageTypes: rawCombat.damageTypes?.length ? rawCombat.damageTypes : base.damageTypes,
      resistances: rawCombat.resistances ?? [],
      weapons: rawCombat.weapons ?? [],
      defaultWeaponId: rawCombat.defaultWeaponId ?? '',
      feedback: { ...base.feedback, ...(rawCombat.feedback ?? {}) },
      death: { ...base.death, ...(rawCombat.death ?? {}), lootDrops: rawCombat.death?.lootDrops ?? [] },
      pickups: rawCombat.pickups ?? [],
      friendlyFire: rawCombat.friendlyFire ?? false
    };
  }
  const cfg = $derived(normalized());
  const selectedWeapon = $derived(cfg.weapons.find((w) => w.id === selectedWeaponId) ?? cfg.weapons[0] ?? null);
  const nodes = $derived(scene?.nodes ?? []);

  onMount(() => {
    void loadLibrary();
  });

  async function loadLibrary() {
    try {
      const res = await fetch('/api/combat/library');
      library = (await res.json()) as Library;
      libError = '';
    } catch {
      libError = i18n.locale === 'fa' ? 'کتابخانهٔ رزم بارگذاری نشد.' : 'Could not load the combat library.';
    }
  }

  $effect(() => {
    void editor.hash;
    if (editor.projectId && active) void refreshBalance();
  });

  async function refreshBalance() {
    if (!editor.projectId) return;
    try {
      const res = await fetch(`/api/projects/${editor.projectId}/combat/balance`);
      if (res.ok) balance = ((await res.json()).balance ?? null) as BalanceSheet | null;
    } catch {
      /* keep previous sheet */
    }
  }

  function newId(prefix: string): string {
    if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return `${prefix}-${crypto.randomUUID().slice(0, 8)}`;
    return `${prefix}-${Math.random().toString(36).slice(2, 10)}`;
  }
  function num(v: unknown, fallback: number): number {
    const n = Number(v);
    return Number.isFinite(n) ? n : fallback;
  }

  async function save(next: CombatConfig, quiet = false) {
    busy = true;
    const ok = await runCommands([{ type: 'setCombatConfig', combat: next }]);
    busy = false;
    if (ok) {
      if (!quiet) toast(t('combat.saved'), 'ok');
      void refreshBalance();
    }
  }
  async function enableCombat() {
    const starter = library?.starter ?? { ...defaultConfig(), weapons: library?.weaponPresets ?? [] as WeaponDef[], defaultWeaponId: 'pistol' };
    const next: CombatConfig = JSON.parse(JSON.stringify(starter));
    await save(next);
    if (next.weapons[0]) selectedWeaponId = next.defaultWeaponId || next.weapons[0].id;
    toast(t('combat.enabled'), 'ok');
  }

  function patchHealth(patch: Partial<CombatHealth>) {
    const next = normalized();
    next.health = { ...next.health, ...patch };
    void save(next, true);
  }
  function patchFeedback(patch: Partial<CombatFeedback>) {
    const next = normalized();
    next.feedback = { ...next.feedback, ...patch };
    void save(next, true);
  }
  function patchDeath(patch: Partial<DeathConfig>) {
    const next = normalized();
    next.death = { ...next.death, ...patch };
    void save(next, true);
  }
  function updateResistance(idx: number, patch: Partial<ResistanceDef>) {
    const next = normalized();
    next.resistances[idx] = { ...next.resistances[idx], ...patch };
    void save(next, true);
  }
  function addResistance() {
    const next = normalized();
    next.resistances.push({ id: newId('res'), targetTag: 'enemy', damageType: next.damageTypes[0]?.id ?? 'physical', multiplier: 1 });
    void save(next, true);
  }
  function removeResistance(idx: number) {
    const next = normalized();
    next.resistances.splice(idx, 1);
    void save(next, true);
  }
  function addPresetWeapon(presetId: string) {
    const def = library?.weaponPresets.find((w) => w.preset === presetId) ?? library?.weaponPresets.find((w) => w.id === presetId);
    if (!def) return;
    const next = normalized();
    const copy: WeaponDef = JSON.parse(JSON.stringify(def));
    const existing = next.weapons.findIndex((w) => w.preset === copy.preset || w.id === copy.id);
    if (existing >= 0) {
      next.weapons[existing] = copy;
    } else {
      next.weapons.push(copy);
    }
    if (!next.defaultWeaponId) next.defaultWeaponId = copy.id;
    selectedWeaponId = copy.id;
    void save(next, true);
  }
  function addCustomWeapon() {
    const next = normalized();
    const id = newId('weapon');
    const w: WeaponDef = {
      id, preset: 'custom', nameFa: 'سلاح تازه', nameEn: 'New weapon', kind: 'hitscan',
      damageType: next.damageTypes[0]?.id ?? 'physical', damage: 12, critChance: 0.1, critMultiplier: 1.5,
      fireRate: 3, range: 30, spreadDeg: 1, recoilPitchDeg: 1.5, recoilRecoveryDeg: 16,
      ammoCapacity: 12, reserveAmmo: 48, reloadSecs: 1.0, projectileSpeed: 28, projectileGravity: 0, swingArcDeg: 90,
      modelAssetId: null, soundAssetId: null
    };
    next.weapons.push(w);
    if (!next.defaultWeaponId) next.defaultWeaponId = id;
    selectedWeaponId = id;
    void save(next, true);
  }
  function updateWeapon(id: string, patch: Partial<WeaponDef>) {
    const next = normalized();
    const idx = next.weapons.findIndex((w) => w.id === id);
    if (idx < 0) return;
    next.weapons[idx] = { ...next.weapons[idx], ...patch };
    void save(next, true);
  }
  function removeWeapon(id: string) {
    const next = normalized();
    next.weapons = next.weapons.filter((w) => w.id !== id);
    if (next.defaultWeaponId === id) next.defaultWeaponId = next.weapons[0]?.id ?? '';
    if (selectedWeaponId === id) selectedWeaponId = next.weapons[0]?.id ?? '';
    void save(next, true);
  }
  function makeDefault(id: string) {
    const next = normalized();
    next.defaultWeaponId = id;
    void save(next, true);
  }
  function updateLoot(idx: number, patch: Partial<LootDropDef>) {
    const next = normalized();
    next.death.lootDrops[idx] = { ...next.death.lootDrops[idx], ...patch };
    void save(next, true);
  }
  function addLoot() {
    const next = normalized();
    next.death.lootDrops.push({ id: newId('loot'), targetTag: 'enemy', pickupKind: 'health', amount: 15, weaponId: '', chance: 1 });
    void save(next, true);
  }
  function removeLoot(idx: number) {
    const next = normalized();
    next.death.lootDrops.splice(idx, 1);
    void save(next, true);
  }
  function updatePickup(idx: number, patch: Partial<PickupDef>) {
    const next = normalized();
    next.pickups[idx] = { ...next.pickups[idx], ...patch };
    void save(next, true);
  }
  function addPickup() {
    const next = normalized();
    next.pickups.push({ id: newId('pickup'), nodeId: editor.selectedIds[0] ?? nodes[0]?.id ?? '', kind: 'health', amount: 25, weaponId: '', respawnSecs: 0 });
    void save(next, true);
  }
  function removePickup(idx: number) {
    const next = normalized();
    next.pickups.splice(idx, 1);
    void save(next, true);
  }
</script>

<div class="panel-body combat-panel" data-combat-panel>
  <p class="muted small">{t('combat.subtitle')}</p>
  {#if libError}<p class="warn small">{libError}</p>{/if}
  {#if !active}
    <section class="section" data-combat-enable>
      <button class="primary" data-combat-enable-btn disabled={busy || !library} onclick={enableCombat}>{t('combat.enable')}</button>
    </section>
  {:else}
    <section class="section" data-combat-health>
      <h4>{t('combat.health')}</h4>
      <div class="grid2">
        <label class="field"><span>{t('combat.maxHp')}</span><input data-combat-health="maxHp" type="number" min="1" max="100000" value={cfg.health.maxHp} onchange={(ev) => patchHealth({ maxHp: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.armor')}</span><input data-combat-health="armor" type="number" min="0" max="100000" value={cfg.health.armor} onchange={(ev) => patchHealth({ armor: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.regen')}</span><input data-combat-health="regenPerSec" type="number" min="0" max="1000" step="0.5" value={cfg.health.regenPerSec} onchange={(ev) => patchHealth({ regenPerSec: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.regenDelay')}</span><input data-combat-health="regenDelaySecs" type="number" min="0" max="3600" step="0.5" value={cfg.health.regenDelaySecs} onchange={(ev) => patchHealth({ regenDelaySecs: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.respawnSecs')}</span><input data-combat-health="respawnSecs" type="number" min="0" max="60" step="0.1" value={cfg.health.respawnSecs} onchange={(ev) => patchHealth({ respawnSecs: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.invuln')}</span><input data-combat-health="invulnerabilitySecs" type="number" min="0" max="10" step="0.1" value={cfg.health.invulnerabilitySecs} onchange={(ev) => patchHealth({ invulnerabilitySecs: Number(ev.currentTarget.value) })} /></label>
      </div>
      <label class="check-row"><input type="checkbox" checked={cfg.health.respawnFullHealth} onchange={(ev) => patchHealth({ respawnFullHealth: ev.currentTarget.checked })} /><span>{t('combat.respawnFull')}</span></label>
      <label class="check-row"><input type="checkbox" checked={cfg.friendlyFire} onchange={(ev) => { const n = normalized(); n.friendlyFire = ev.currentTarget.checked; void save(n, true); }} /><span>{t('combat.friendlyFire')}</span></label>
      <p class="muted tiny">{t('combat.friendlyFireHint')}</p>
    </section>

    <section class="section" data-combat-types>
      <h4>{t('combat.types')}</h4>
      <div class="type-row">
        {#each cfg.damageTypes as dt}
          <span class="type-chip" style={`--chip:${dt.color}`}><i></i>{i18n.locale === 'fa' ? dt.nameFa : dt.nameEn}</span>
        {/each}
      </div>
      <h5>{t('combat.resistances')}</h5>
      {#each cfg.resistances as r, idx}
        <div class="row3" data-combat-resistance={r.id}>
          <input type="text" value={r.targetTag} aria-label={t('combat.tag')} onchange={(ev) => updateResistance(idx, { targetTag: ev.currentTarget.value })} />
          <select value={r.damageType} aria-label={t('combat.type')} onchange={(ev) => updateResistance(idx, { damageType: ev.currentTarget.value })}>
            {#each cfg.damageTypes as dt}<option value={dt.id}>{i18n.locale === 'fa' ? dt.nameFa : dt.nameEn}</option>{/each}
          </select>
          <input type="number" min="0" max="10" step="0.1" value={r.multiplier} aria-label={t('combat.multiplier')} onchange={(ev) => updateResistance(idx, { multiplier: Number(ev.currentTarget.value) })} />
          <button class="mini ghost" onclick={() => removeResistance(idx)}>{t('combat.remove')}</button>
        </div>
      {/each}
      <button class="ghost mini" data-combat-add-resistance onclick={addResistance}>{t('combat.addResistance')}</button>
    </section>

    <section class="section" data-combat-weapons>
      <h4>{t('combat.weapons')}</h4>
      <div class="preset-row">
        {#each library?.weaponPresets ?? [] as p}
          <button class="ghost mini" data-combat-add-preset={p.preset} onclick={() => addPresetWeapon(p.preset)}>{i18n.locale === 'fa' ? p.nameFa : p.nameEn}</button>
        {/each}
        <button class="ghost mini" data-combat-add-custom onclick={addCustomWeapon}>{t('combat.addCustom')}</button>
      </div>
      {#each cfg.weapons as w}
        <div class="weapon-row" class:selected={selectedWeapon?.id === w.id} data-combat-weapon={w.id}>
          <button class="weapon-title" onclick={() => (selectedWeaponId = w.id)}>
            <strong>{i18n.locale === 'fa' ? w.nameFa : w.nameEn}</strong>
            <span class="muted tiny">{w.kind} · {w.damage} · {w.damageType}</span>
            {#if cfg.defaultWeaponId === w.id}<span class="pill">{t('combat.defaultWeapon')}</span>{/if}
          </button>
          <div class="row-actions">
            {#if cfg.defaultWeaponId !== w.id}<button class="mini ghost" onclick={() => makeDefault(w.id)}>{t('combat.makeDefault')}</button>{/if}
            <button class="mini danger" onclick={() => removeWeapon(w.id)}>{t('combat.remove')}</button>
          </div>
        </div>
      {/each}
      {#if selectedWeapon}
        <div class="weapon-edit" data-combat-weapon-edit={selectedWeapon.id}>
          <div class="grid2">
            <label class="field"><span>{t('combat.weaponNameFa')}</span><input data-combat-weapon-field="nameFa" type="text" value={selectedWeapon.nameFa} onchange={(ev) => updateWeapon(selectedWeapon.id, { nameFa: ev.currentTarget.value })} /></label>
            <label class="field"><span>{t('combat.weaponNameEn')}</span><input data-combat-weapon-field="nameEn" type="text" value={selectedWeapon.nameEn} onchange={(ev) => updateWeapon(selectedWeapon.id, { nameEn: ev.currentTarget.value })} /></label>
            <label class="field"><span>{t('combat.kind')}</span><select data-combat-weapon-field="kind" value={selectedWeapon.kind} onchange={(ev) => updateWeapon(selectedWeapon.id, { kind: ev.currentTarget.value })}>
              {#each library?.weaponKinds ?? ['hitscan', 'melee', 'projectile', 'bow'] as k}<option value={k}>{k}</option>{/each}
            </select></label>
            <label class="field"><span>{t('combat.type')}</span><select data-combat-weapon-field="damageType" value={selectedWeapon.damageType} onchange={(ev) => updateWeapon(selectedWeapon.id, { damageType: ev.currentTarget.value })}>
              {#each cfg.damageTypes as dt}<option value={dt.id}>{i18n.locale === 'fa' ? dt.nameFa : dt.nameEn}</option>{/each}
            </select></label>
            <label class="field"><span>{t('combat.damage')}</span><input data-combat-weapon-field="damage" type="number" min="0.01" max="100000" step="0.5" value={selectedWeapon.damage} onchange={(ev) => updateWeapon(selectedWeapon.id, { damage: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.fireRate')}</span><input data-combat-weapon-field="fireRate" type="number" min="0.05" max="100" step="0.05" value={selectedWeapon.fireRate} onchange={(ev) => updateWeapon(selectedWeapon.id, { fireRate: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.critChance')}</span><input data-combat-weapon-field="critChance" type="number" min="0" max="1" step="0.05" value={selectedWeapon.critChance} onchange={(ev) => updateWeapon(selectedWeapon.id, { critChance: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.critMultiplier')}</span><input data-combat-weapon-field="critMultiplier" type="number" min="1" max="20" step="0.05" value={selectedWeapon.critMultiplier} onchange={(ev) => updateWeapon(selectedWeapon.id, { critMultiplier: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.range')}</span><input data-combat-weapon-field="range" type="number" min="0.2" max="500" step="0.5" value={selectedWeapon.range} onchange={(ev) => updateWeapon(selectedWeapon.id, { range: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.spread')}</span><input data-combat-weapon-field="spreadDeg" type="number" min="0" max="90" step="0.1" value={selectedWeapon.spreadDeg} onchange={(ev) => updateWeapon(selectedWeapon.id, { spreadDeg: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.recoil')}</span><input data-combat-weapon-field="recoilPitchDeg" type="number" min="0" max="90" step="0.1" value={selectedWeapon.recoilPitchDeg} onchange={(ev) => updateWeapon(selectedWeapon.id, { recoilPitchDeg: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.recoilRecovery')}</span><input type="number" min="0" max="180" step="0.5" value={selectedWeapon.recoilRecoveryDeg} onchange={(ev) => updateWeapon(selectedWeapon.id, { recoilRecoveryDeg: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.ammoCap')}</span><input data-combat-weapon-field="ammoCapacity" type="number" min="0" max="500" step="1" value={selectedWeapon.ammoCapacity} onchange={(ev) => updateWeapon(selectedWeapon.id, { ammoCapacity: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.reserve')}</span><input data-combat-weapon-field="reserveAmmo" type="number" min="0" max="9999" step="1" value={selectedWeapon.reserveAmmo} onchange={(ev) => updateWeapon(selectedWeapon.id, { reserveAmmo: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.reload')}</span><input data-combat-weapon-field="reloadSecs" type="number" min="0" max="30" step="0.05" value={selectedWeapon.reloadSecs} onchange={(ev) => updateWeapon(selectedWeapon.id, { reloadSecs: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.projSpeed')}</span><input type="number" min="0" max="500" step="0.5" value={selectedWeapon.projectileSpeed} onchange={(ev) => updateWeapon(selectedWeapon.id, { projectileSpeed: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.projGravity')}</span><input type="number" min="0" max="100" step="0.1" value={selectedWeapon.projectileGravity} onchange={(ev) => updateWeapon(selectedWeapon.id, { projectileGravity: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.swingArc')}</span><input type="number" min="0" max="180" step="1" value={selectedWeapon.swingArcDeg} onchange={(ev) => updateWeapon(selectedWeapon.id, { swingArcDeg: Number(ev.currentTarget.value) })} /></label>
            <label class="field"><span>{t('combat.soundAsset')}</span><input type="text" value={selectedWeapon.soundAssetId ?? ''} onchange={(ev) => updateWeapon(selectedWeapon.id, { soundAssetId: ev.currentTarget.value || null })} /></label>
            <label class="field"><span>{t('combat.modelAsset')}</span><input type="text" value={selectedWeapon.modelAssetId ?? ''} onchange={(ev) => updateWeapon(selectedWeapon.id, { modelAssetId: ev.currentTarget.value || null })} /></label>
          </div>
        </div>
      {/if}
    </section>

    <section class="section" data-combat-feedback>
      <h4>{t('combat.feedback')}</h4>
      <div class="grid2">
        <label class="field"><span>{t('combat.intensity')}</span><select data-combat-feedback="intensity" value={cfg.feedback.intensity} onchange={(ev) => patchFeedback({ intensity: ev.currentTarget.value })}>
          {#each library?.feedbackIntensities ?? ['family', 'reduced', 'off'] as it}<option value={it}>{t(`combat.intensity.${it}` as TextKey)}</option>{/each}
        </select></label>
        <label class="field"><span>{t('combat.hitstop')}</span><input type="number" min="0" max="0.5" step="0.01" value={cfg.feedback.hitstopSecs} onchange={(ev) => patchFeedback({ hitstopSecs: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.shake')}</span><input data-combat-feedback="shakeStrength" type="number" min="0" max="5" step="0.05" value={cfg.feedback.shakeStrength} onchange={(ev) => patchFeedback({ shakeStrength: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.shakeSecs')}</span><input type="number" min="0" max="2" step="0.02" value={cfg.feedback.shakeSecs} onchange={(ev) => patchFeedback({ shakeSecs: Number(ev.currentTarget.value) })} /></label>
        <label class="field"><span>{t('combat.flash')}</span><input type="number" min="0" max="1" step="0.01" value={cfg.feedback.flashSecs} onchange={(ev) => patchFeedback({ flashSecs: Number(ev.currentTarget.value) })} /></label>
      </div>
      <label class="check-row"><input data-combat-feedback="damageNumbers" type="checkbox" checked={cfg.feedback.damageNumbers} onchange={(ev) => patchFeedback({ damageNumbers: ev.currentTarget.checked })} /><span>{t('combat.numbers')}</span></label>
      <label class="check-row"><input data-combat-feedback="shakeEnabled" type="checkbox" checked={cfg.feedback.shakeEnabled} onchange={(ev) => patchFeedback({ shakeEnabled: ev.currentTarget.checked })} /><span>{t('combat.shakeEnabled')}</span></label>
      <label class="check-row"><input data-combat-feedback="flashEnabled" type="checkbox" checked={cfg.feedback.flashEnabled} onchange={(ev) => patchFeedback({ flashEnabled: ev.currentTarget.checked })} /><span>{t('combat.flashEnabled')}</span></label>
      <p class="muted tiny">{t('combat.feedbackHint')}</p>
    </section>

    <section class="section" data-combat-death>
      <h4>{t('combat.death')}</h4>
      <label class="check-row"><input type="checkbox" checked={cfg.death.ragdollStub} onchange={(ev) => patchDeath({ ragdollStub: ev.currentTarget.checked })} /><span>{t('combat.ragdoll')}</span></label>
      <label class="check-row"><input type="checkbox" checked={cfg.death.respawnEnabled} onchange={(ev) => patchDeath({ respawnEnabled: ev.currentTarget.checked })} /><span>{t('combat.respawnEnabled')}</span></label>
      <label class="field"><span>{t('combat.deathAnim')}</span><input type="number" min="0" max="10" step="0.05" value={cfg.death.deathAnimSecs} onchange={(ev) => patchDeath({ deathAnimSecs: Number(ev.currentTarget.value) })} /></label>
      <h5>{t('combat.loot')}</h5>
      {#each cfg.death.lootDrops as l, idx}
        <div class="row3" data-combat-loot={l.id}>
          <input type="text" value={l.targetTag} aria-label={t('combat.tag')} onchange={(ev) => updateLoot(idx, { targetTag: ev.currentTarget.value })} />
          <select value={l.pickupKind} aria-label={t('combat.type')} onchange={(ev) => updateLoot(idx, { pickupKind: ev.currentTarget.value })}>
            {#each library?.pickupKinds ?? ['health', 'ammo', 'weapon'] as k}<option value={k}>{k}</option>{/each}
          </select>
          <input type="number" min="0" max="100000" step="1" value={l.amount} aria-label={t('combat.amount')} onchange={(ev) => updateLoot(idx, { amount: Number(ev.currentTarget.value) })} />
          <select value={l.weaponId} aria-label={t('combat.weaponId')} onchange={(ev) => updateLoot(idx, { weaponId: ev.currentTarget.value })}>
            <option value="">—</option>
            {#each cfg.weapons as w}<option value={w.id}>{w.id}</option>{/each}
          </select>
          <input type="number" min="0" max="1" step="0.05" value={l.chance} aria-label={t('combat.luck')} onchange={(ev) => updateLoot(idx, { chance: Number(ev.currentTarget.value) })} />
          <button class="mini ghost" onclick={() => removeLoot(idx)}>{t('combat.remove')}</button>
        </div>
      {/each}
      <button class="ghost mini" data-combat-add-loot onclick={addLoot}>{t('combat.addLoot')}</button>
    </section>

    <section class="section" data-combat-pickups>
      <h4>{t('combat.pickups')}</h4>
      {#each cfg.pickups as p, idx}
        <div class="row3" data-combat-pickup={p.id}>
          <select value={p.nodeId} aria-label={t('combat.node')} onchange={(ev) => updatePickup(idx, { nodeId: ev.currentTarget.value })}>
            {#each nodes as n}<option value={n.id}>{n.name}</option>{/each}
          </select>
          <select value={p.kind} aria-label={t('combat.type')} onchange={(ev) => updatePickup(idx, { kind: ev.currentTarget.value })}>
            {#each library?.pickupKinds ?? ['health', 'ammo', 'weapon'] as k}<option value={k}>{k}</option>{/each}
          </select>
          <input type="number" min="0" max="100000" step="1" value={p.amount} aria-label={t('combat.amount')} onchange={(ev) => updatePickup(idx, { amount: Number(ev.currentTarget.value) })} />
          <select value={p.weaponId} aria-label={t('combat.weaponId')} onchange={(ev) => updatePickup(idx, { weaponId: ev.currentTarget.value })}>
            <option value="">—</option>
            {#each cfg.weapons as w}<option value={w.id}>{w.id}</option>{/each}
          </select>
          <input type="number" min="0" max="600" step="1" value={p.respawnSecs} aria-label={t('combat.pickupRespawn')} onchange={(ev) => updatePickup(idx, { respawnSecs: Number(ev.currentTarget.value) })} />
          <button class="mini ghost" onclick={() => removePickup(idx)}>{t('combat.remove')}</button>
        </div>
      {/each}
      <button class="ghost mini" data-combat-add-pickup onclick={addPickup}>{t('combat.addPickup')}</button>
    </section>

    <section class="section" data-combat-balance>
      <div class="head-row">
        <h4>{t('combat.balance')}</h4>
        <button class="ghost mini" data-combat-refresh-balance onclick={refreshBalance}>{t('combat.refreshBalance')}</button>
      </div>
      {#if balance}
        <div class="balance-list" data-balance-list>
          {#each balance.rows as row}
            <article class="balance-row" data-balance-row={`${row.weaponId}:${row.targetId}`}>
              <div class="b-head">
                <strong>{i18n.locale === 'fa' ? row.weaponNameFa : row.weaponNameEn}</strong>
                <span class="muted tiny">{row.kind}/{row.damageType}</span>
                <span class="b-arrow" aria-hidden="true">→</span>
                <span class="b-target">{i18n.locale === 'fa' ? row.targetNameFa : row.targetNameEn}</span>
              </div>
              <div class="b-stats num">
                <span title={t('combat.hit')}><em>{t('combat.hit')}</em> {localizedNumber(row.expectedHitDamage, 1)}</span>
                <span title={t('combat.burst')}><em>{t('combat.burst')}</em> {localizedNumber(row.burstDps, 1)}</span>
                <span title={t('combat.sustained')}><em>{t('combat.sustained')}</em> {localizedNumber(row.sustainedDps, 1)}</span>
                <span title={t('combat.hits')}><em>{t('combat.hits')}</em> {localizedNumber(row.hitsToKill)}</span>
                <span title={t('combat.ttk')}><em>{t('combat.ttk')}</em> {localizedNumber(row.ttkSecs, 2)}</span>
              </div>
            </article>
          {/each}
        </div>
        <p class="muted tiny">{i18n.locale === 'fa' ? balance.formulaFa : balance.formulaEn}</p>
      {:else}
        <p class="muted small">—</p>
      {/if}
      <p class="muted tiny">{t('combat.controls')}</p>
    </section>
  {/if}
</div>

<style>
  .combat-panel { display: flex; flex-direction: column; gap: 10px; padding-bottom: 28px; }
  .section { border: 1px solid var(--line); border-radius: 8px; padding: 9px; display: flex; flex-direction: column; gap: 7px; }
  .section h4, .section h5 { margin: 0; font-size: 0.9rem; }
  .head-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.7rem; color: var(--muted); }
  .field input, .field select, .row3 input, .row3 select { width: 100%; }
  .row3 { display: grid; grid-template-columns: 1fr 1fr 64px 72px 58px auto; gap: 4px; align-items: center; }
  .type-row { display: flex; flex-wrap: wrap; gap: 5px; }
  .type-chip { display: inline-flex; align-items: center; gap: 4px; font-size: 0.7rem; border: 1px solid var(--line); border-radius: 999px; padding: 2px 7px; }
  .type-chip i { width: 8px; height: 8px; border-radius: 50%; background: var(--chip, #fff); display: inline-block; }
  .preset-row { display: flex; flex-wrap: wrap; gap: 5px; }
  .weapon-row { border: 1px solid var(--line); border-radius: 7px; padding: 6px; display: flex; justify-content: space-between; align-items: center; gap: 6px; }
  .weapon-row.selected { border-color: var(--accent); }
  .weapon-title { background: transparent; border: 0; color: inherit; display: flex; flex-direction: column; align-items: flex-start; gap: 1px; text-align: start; cursor: pointer; padding: 0; }
  .row-actions { display: flex; gap: 4px; align-items: center; }
  .pill { font-size: 0.62rem; border-radius: 999px; padding: 1px 6px; background: var(--accent); color: #06231f; font-weight: 600; }
  .weapon-edit { border-top: 1px dashed var(--line); padding-top: 7px; }
  .check-row { display: flex; align-items: center; gap: 5px; font-size: 0.76rem; }
  .check-row input { width: auto; }
  .balance-list { max-height: 300px; overflow: auto; display: flex; flex-direction: column; gap: 5px; }
  .balance-row { border: 1px solid var(--line); border-radius: 6px; padding: 5px 6px; display: flex; flex-direction: column; gap: 3px; }
  .b-head { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; font-size: 0.74rem; }
  .b-arrow { color: var(--muted); }
  .b-target { font-weight: 600; }
  .b-stats { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 2px 8px; font-size: 0.66rem; color: var(--muted); }
  .b-stats em { font-style: normal; opacity: 0.8; }
  .b-stats span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .warn { color: var(--warn, #ffb454); margin: 0; line-height: 1.55; }
</style>
