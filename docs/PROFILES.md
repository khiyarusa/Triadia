# PROFILES.md — offline profiles, saves and achievements (stage 47)

Everything in this stage is local and offline: no account, no server, no
telemetry. The exported profile file explicitly carries `"telemetry": false`.

## IR model (`Project.profileSave`, skip-default)

- `profiles`: up to 8 local `ProfileDef` (`id`, `name` 1..32 chars, avatar
  fox/robot/star/rocket/cat, hex colour, locale fa/en, `settings` graphics
  preset weak/balanced/ultra, master/music/sfx volumes 0..1, reduced motion,
  subtitles, colour filter off/deuteranopia/protanopia/tritanopia, keybinds).
- `activeProfileId`: must be one of the profiles.
- `achievements`: up to 64 `AchievementDef` (`id`, fa/en name + description,
  icon, trigger kind `score` / `variable` / `graph_event` / `manual`, trigger
  key, threshold, hidden).
- `save`: `SaveSchemaConfig` — format version 2, slots 1..8, backup rotation
  1..5, atomic writes, corruption recovery, thumbnails + size 64..640,
  autosave 10..3600 s.

Validation is in Rust (`validate_profiles_saves`) with translated `PROFILE_*`,
`ACHIEVEMENT_*`, `SAVE_*` errors and Command Bus rejection.

## Save schema, migration and corruption recovery

Current save format `triadia-save-v2` (`ir::profiles_saves::SaveFile`):
`format`, `version`, `profileId`, `slot`, `savedAtUnix`, `playtimeSecs`,
`thumbnail`, `score`, `variables`, `entities`, `unlockedAchievements`,
`checksum`.

- **Migration (stage 40 rules):** `migrate_save_value`/`migrate_save_text`
  accepts legacy v1 `triadia-save-v1` and v2. v1 gets profile id `player`,
  achievements list and checksum; wrong format → `SAVE_BAD_FORMAT`; future
  version → `SAVE_TOO_NEW`; missing variables/header → `SAVE_CORRUPT`; bad
  checksum → `SAVE_CHECKSUM_MISMATCH`. Garbage never panics (32-case fuzz
  proptest).
- **Atomic writes + backup rotation:** Godot `profile_runtime.gd` writes
  `slot_<n>.json.tmp`, rotates previous primary into `.bak1..bakN`
  (`backupRotation`), renames tmp over primary, and stores timestamps /
  playtime / thumbnail colour / score. `list_slots()` returns slot, status
  ok/empty/corrupt, thumbnail, savedAtUnix, playtimeSecs, score.
- **Recovery:** `recover_save` (Rust) and `load_slot` (Godot) try primary,
  then backups `.bak1..bakN`; a corrupt primary returns
  `recoveredFromBackup: true` with a clear fa/en message ("فایل اصلی خراب بود؛
  از نسخهٔ پشتیبان …" / "The main save was corrupt; recovered from backup …").
  If all copies fail, the bilingual `SAVE_CORRUPT`/`SAVE_BAD_FORMAT`/...
  message is shown without crashing.

## Achievements

Rust `unlock_once`, `evaluate_achievements`, `achievement_toast` and Godot
`unlock_achievement`/`notify_event` share the same rules: each achievement
unlocks at most once per profile; a second trigger returns false/no toast.
Triggers: score threshold, graph variable threshold, behavior graph event
(`win` wired from graph `action_win` and variables/score polled from
`GraphRuntime.get_stats`), or manual/test. Unlock stores `unlockedAtUnix`,
emits `achievement_unlocked`, prints `TRIADIA_ACHIEVEMENT_UNLOCK` and shows a
bilingual toast (Vazirmatn font) in the exported game. Reset clears profile
state.

## Profile file export/import

`export_profile_file(profile, state, cfg, demo) -> JSON` with format
`triadia-profile-v1`, version 1, profile definition, profile state, per
achievement unlocked map, save schema and `"telemetry": false`. Deterministic
sorted JSON; `import_profile_file` validates format/version/profile/telemetry
(telemetry-bearing file rejected `PROFILE_IMPORT_TELEMETRY`) and returns the
parsed profile+state; Rust tests assert export/import identity and fuzz it.
Godot runtime has matching `export_profile_file` / `import_profile_file` and
prints the same telemetry flags.

## Godot runtime (`scripts/profile_runtime.gd`)

Autoload active when `profile_save` is non-empty. Files live under
`user://triadia_profile/` (profiles.json + saves/<profile>/slot_N.json and
.bakN), independent of host paths. UI: bottom-left profile badge and
top-right achievement toast (fa/en, autosized, Vazirmatn). Methods:
`get_active_profile`, `switch_profile`, `create_profile`,
`save_slot`, `load_slot`, `list_slots`, `unlock_achievement`,
`notify_event`, `export_profile_file`, `import_profile_file`;
`--profile-demo=1` unlocks the first achievement for visual Play capture and
`--profile-test=1` runs the headless selftest (save, backup, corrupt-recover,
unlock once, toast, slots, export round-trip, profile create/switch) printing
`TRIADIA_PROFILE_READY`, `TRIADIA_SAVE`, `TRIADIA_LOAD` (including
`recovered=true:backup=1`), `TRIADIA_ACHIEVEMENT_*` and
`TRIADIA_PROFILE_TEST:...:ok=true`.

## Maker API, commands, agent tools

Command `setProfileSaveConfig` (broad, validating, exact inverse, fa/en Diff
lines for profiles/achievements/save, confirmation, Undo).

HTTP: `GET /api/projects/{id}/profiles-saves` (config, active profile,
presets, save format/version, sample slot previews with thumbnail colour +
seed, toast fa/en, privacy note `telemetry:false`, issues, migration info);
`POST .../profiles-saves/preview|apply` (confirmed apply saves + audits);
`GET .../profiles-saves/export`; `POST .../profiles-saves/import`;
`POST .../profiles-saves/test-unlock` (achievement toast simulation, once per
profile info). Invalid config 422 translated.

Agent tools: `add_achievement` (edit tier, 12 tokens, Broad confirmation,
`setProfileSaveConfig`) and `test_unlock` (edit tier, 8 tokens, Broad
confirmation, Play toast preview) — unconfirmed agent calls return 409 with
Diff/preview, confirmed calls audit/record. See
`docs/14-agent-tool-catalogue.md`.

## UI

`ProfilePanel.svelte` (fa RTL / en LTR, all copy under `profile.*` in i18n):
presets, profile cards with avatar/name/language/colour/quality/filter/volumes/
reduced-motion/subtitles, active profile switch, save slot cards with
thumbnail swatches + slot editor (count, backup rotation), achievement editor
with trigger kind/key/threshold and "Test unlock in Play" toast preview,
export/import profile file text, Preview/Apply/Undo, Diff, privacy note and
checks. Rail tab "Profiles and saves" / «پروفایل و ذخیره».

## Privacy and honest limits

No telemetry, analytics, accounts or network calls exist in this feature;
`profile_save_report` exposes `privacy.telemetry: false` and both Rust and
Godot exports write `"telemetry": false`; imports reject `telemetry: true`.
Slot thumbnails are a simple colour swatch/seed stored in the save file, not
a full gameplay screenshot. The maker panel shows authored slot previews;
real local saves are created by the exported game runtime under
`user://triadia_profile`. Godot selftest verifies export/import semantically
while Rust tests assert byte-identical export/import identity.

## Tests

`ir/tests/profiles_saves_tests.rs` (7: presets/privacy, validation catalogue,
migration/checksum/recovery, achievements unlock once + export/import identity,
random save fuzz, achievement trigger fuzz no double-unlock, profile
export/import proptest), `command-bus/tests/stage47_tests.rs` (2 incl
undo-all proptest), `codegen/tests/stage47_tests.rs` (2 incl real headless
Godot fa/en profile selftest with corruption recovery markers),
`app-shell/tests/stage47_tests.rs` (HTTP report/preview/422/apply/undo/export/
import/test-unlock/agent gates).
