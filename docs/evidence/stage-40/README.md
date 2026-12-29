# Stage 40 evidence — project packaging and migration

All artefacts come from the running editor/server (`app-shell` + built
`ui/dist`) and the real workspace test suite.

## What was built

- **IR versioning + migration chain** (`crates/ir/src/migrate.rs`): current
  `irVersion: 1`; `migration_chain()` reports `0 -> 1`; golden fixture
  `v0_legacy.json` migrates to `v0_legacy.migrated.json` and hash
  `v0_legacy.hash`; newer-version projects are rejected with fa/en messages.
- **Atomic saves + automatic backups** (`crates/app-shell/src/projects.rs`,
  `datadir.rs`): `pre-migration-*`, `pre-restore-*`, `pre-bundle-import-*`;
  manual backups; restore; newest 20 kept; failed atomic save leaves the
  last good project readable.
- **Integrity + safe repair**: corrupt IR detected as `PROJECT_CORRUPT`;
  repair restores newest valid backup, rebuilds missing provenance records
  from IR `AssetRef`s, removes orphaned `.tmp` files.
- **Portable bundles** (`crates/app-shell/src/bundle.rs`): whitelisted
  `triadia-bundle-v1` ZIP with IR, assets, manifest and licence reports;
  hashes verified before import; secrets/keys/logs/config/exports excluded;
  import reproduces the exact project content hash.
- **Storage audit + cache-only cleanup** (`crates/app-shell/src/storage.rs`):
  projects/backups/cache/logs/config sizes and cleanable cache folders.
- **UI**: Project rail panel (`ui/src/components/ProjectPanel.svelte`) with
  migrations info, integrity check/repair, backups/restore, bundle
  download/import, storage audit/cleanup; all copy in fa/en i18n keys
  (`proj.*`).
- Docs: `docs/PROJECTS.md`.

## Evidence files

- `ui-flow.log`, `console.log`: real project `proj-ab96fbc6` with imported
  CC0 PNG asset; panel fa/en; manual backup created; corrupt file detected
  (`ok=false`, `PROJECT_CORRUPT`, IR `—`); repair via UI restored backup
  (`restore_backup`, integrity `ok=true`); bundle import hash match
  `8e56ac849ec0 -> 8e56ac849ec0`; storage cleanable `0.01 MB -> 0 MB` while
  project file remained; console errors 0.
- `migration-report.log`: `/api/migrations` response (supported IR 1, chain
  `0->1`, fa/en downgrade honesty, backup policy) and bundle export 204,974
  bytes with secret `private.key` excluded; ZIP entries listed.
- `migration-tests.log`: golden v0 migration + proptest fuzz migration/save-
  load identity green.
- `bundle.zip`: real exported portable bundle (6 files, 204,180 bytes
  uncompressed content, no secret key).
- `screenshots/stage-40-*.png` (10 files): `project-panel-{fa,en}`,
  `integrity-error-{fa,en}`, `repaired-fa`, `bundle-imported-fa`,
  `storage-clean-{fa,en}`, `project-panel-weak-{fa,en}` (also copied into
  this folder).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green, including new `stage40_tests` HTTP test,
  `projects` unit test, `migration_tests` golden+fuzz and crash-injection
  check in the bundle/store unit test.
- `ui-check.log` 0 errors, `ui-test.log` green, `ui-build.log` OK,
  `licence.log` 120 crates/96 npm + pins OK.

## Known gaps

- No new pin/licence added in this stage (`SOURCES.md` unchanged).
- Project panel has no per-backup delete control; rotation keeps newest 20.
- No native `v1` fixture is stored separately because the current canonical
  slice fixture covers current format; future bumps must add golden
  before/after fixtures per version.
