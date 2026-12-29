# Project format, bundles and recovery

Triadia projects are a folder `<id>.triadia/` whose single source of truth is
`project.ir.json` (canonical IR JSON). Everything else in the folder — asset
files, `assets.manifest.json`, `strings/`, `generated/`, `exports/`, `backups/`
and `.triadia/` audit data — is derived or supporting data.

## Versioning and migration

- The IR header carries `irVersion` (current: `1`, `ir::IR_SCHEMA_VERSION`).
- `ir::migrate::migration_chain()` lists every known step. A new breaking
  change must bump `IR_SCHEMA_VERSION`, add a migrator arm, update the chain,
  and add before/after golden fixtures in `crates/ir/fixtures/`.
- `parse_project_bytes` migrates older files in memory. The original file is
  left untouched until the user saves; `ProjectStore::load` writes a
  `pre-migration-*.json` backup into `backups/` before migrating.
- Golden fixtures: `v0_legacy.json` → `v0_legacy.migrated.json` with content
  hash `v0_legacy.hash`. Tests: `cargo test -p ir --test migration_tests`.
- A project with a newer `irVersion` is rejected with an explicit fa/en
  message; the app never downgrades or silently rewrites it.
- Writes use `datadir::atomic_write` (write sibling temp, then rename), so a
  crash mid-save cannot destroy the last good `project.ir.json`.

## Backups and restoration

- Automatic: `pre-migration-*.json` before migrating an older file;
  `pre-restore-*.json` before restoring a backup; `pre-bundle-import-*.json`
  before overwriting an existing project from a bundle import.
- Manual: the Project panel "Back up now" button (`POST
  /api/projects/{id}/backups`). The newest 20 backups are kept.
- Restore from the Project panel backup list or `POST
  /api/projects/{id}/backups/restore` with `{"name": "..."}`. The restored
  project is parsed/migrated and checked; the previous state is backed up
  first.

## Integrity and repair

`GET /api/projects/{id}/integrity` checks:

- `project.ir.json` readable, parseable and valid (errors block "ok");
- every `AssetRef` file exists and SHA-256 matches (`ASSET_FILE_MISMATCH`);
- every asset has a provenance record in `assets.manifest.json` (warning);
- backup list and IR version are reported.

`POST /api/projects/{id}/repair` only performs safe repairs:

- if IR is corrupt, restore the newest valid backup (including a pre-restore
  snapshot of the corrupt state for inspection);
- rebuild missing provenance records from IR `AssetRef` fields;
- delete orphaned `*.tmp` files inside the project folder (never touches
  `assets/` or project data).

The Project panel shows the integrity state and per-issue fa/en messages,
offers Check / Repair, and renders the repair report.

## Portable bundles

`GET /api/projects/{id}/bundle` returns a stored ZIP (`triadia-bundle-v1`)
inside a whitelist of files:

- `bundle.json` (format, project id, `projectHash`, per-entry SHA-256 list,
  excluded-path policy);
- `project.ir.json`, `assets.manifest.json`, `licence-report.json`,
  `LICENCE-REPORT.txt`;
- each referenced asset under `assets/<sha256>.<ext>`.

Exports, generated code, logs, audit data, config, backups and any key-like
files (`*.key`, `*.pem`, `*keystore*`, `.triadia/`) are excluded by design.

`POST /api/bundles/import` (or the Project panel Import button) validates the
bundle format, rejects path traversal/forbidden paths, verifies the project
hash and every asset hash before writing anything, backs up any existing
project, merges provenance records, and checks that the imported project's
content hash matches `bundle.json` exactly. Invalid bundles return HTTP 422
and leave the existing project untouched.

## Storage audit and cleanup

`GET /api/storage/report` separates project data (including backups), cache,
logs and config, and reports which cache folders are safely cleanable
(`registry_thumbs`, `previews`, `downloads`, `registry_audio`).
`POST /api/storage/cleanup` deletes only those rebuildable cache folders and
returns the freed bytes and refreshed report. Projects, backups, logs and
config are never touched. The Project panel shows the same breakdown and
offers refresh/cleanup buttons in fa and en.

## Known limits

- `pre-migration` backups can repeat if an old project is opened repeatedly
  without saving; the newest 20 are always retained.
- Bundles are stored (uncompressed) ZIP archives; compression can be added
  later without changing the bundle format.
- The Project panel has no per-backup delete button; backups rotate
  automatically (newest 20).
