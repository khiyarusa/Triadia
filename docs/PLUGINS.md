# Plugins and sandbox (stage 41)

Plugins are data-only definitions (manifest + declarative program) interpreted
by the Rust core. They never ship or run native code in the maker, never get
ambient file or network access, and every scene change they request is
returned as Command Bus commands and applied in one undoable transaction with
Diff and audit.

## Manifest

A plugin record (`ir::plugin::PluginManifest` + `PluginProgram`s + record
metadata) contains:

- `id` (2–48 lowercase letters/digits/dash/underscore), `version`, bilingual
  `nameFa`/`nameEn` and descriptions.
- `source`, `sourceUrl`, `licence` (allowlist: CC0 1.0 Universal, CC0-1.0,
  MIT, Apache-2.0, BSD-3-Clause, OFL-1.1), `author`, optional `licenceUrl`.
- `permissions`: subset of `read_scene`, `edit_scene`, `edit_export`,
  `panel_ui`; duplicates, undeclared grants and unknown permissions are
  rejected (`PLUGIN_PERMISSION_*`).
- `entryPoints`: 1–8 entries of kind `generator`, `exporter_tweak` or
  `panel`, each with a bilingual name.
- One program per entry point: at most 256 ops, nesting depth ≤ 4,
  `repeat` up to 100,000 iterations at parse time (runtime caps are lower).
- `sha256` of canonical `{manifest, programs}` verified before every run
  (`PLUGIN_HASH_MISMATCH` on tamper); `signature` is recorded honestly as
  `unsigned` until a certificate flow exists. Granting/revocation state and
  who installed it (`builtin`/`user`/`agent`) live in the project registry.

## Sandbox runtime and limits (`crates/plugin-sandbox/src/lib.rs`)

- Allowed scene operations are an allowlist of agent scene tools:
  `place_box`, `move_entity`, `rotate_entity`, `scale_entity`,
  `set_material`, `place_light`. Tool arguments are validated by the same
  typed schema/ranges as stage 31; anything else (delete, terrain generate,
  download/network/file tools) is denied before execution.
- Created nodes are tagged `plugin:<id>:<entry>` so the project can warn
  about missing plugins later without deleting user work.
- Default limits: 2,000 steps, 120 ms wall clock, 64 KB accounted memory,
  64 outputs, 32 export tweaks. Every tick checks the kill switch flag,
  wall clock, step count and accounted memory; hitting a limit or the kill
  switch returns `limit_exceeded`/`killed` with an empty command list so
  the scene is untouched. Panics inside the interpreter are caught and
  reported as `crashed` without touching the project.
- Exported `collect_export_tweaks` runs only enabled exporter-tweak entries
  with `edit_export` granted under the same limits and merges key/values
  into `build-info.json`, `README-fa/en.txt` and `CREDITS.txt`.
- Panel entries produce localised rows (`panelRows`) only with `panel_ui`
  (+ `read_scene` for node counts); they cannot change the scene.

## Threat model

| Threat | Mitigation |
| --- | --- |
| Malicious plugin runs native code | No native/WASM execution; programs are a closed serde enum interpreted in Rust. Unknown ops fail deserialization. |
| Plugin reads/writes files or network | The sandbox crate has no filesystem/network APIs; only Command Bus commands are returned. Export tweaks are plain strings inside build-info/README text, never paths. |
| Plugin deletes or corrupts scene | Delete/generate/broad tools are not in the allowlist; every change is a Command Bus batch with Diff, audit and Undo. Failure before commit returns no commands. |
| Plugin abuses permissions | Manifest declares permissions, user grants a subset in a fa/en prompt with source, licence, SHA-256 and unsigned badge; per-plugin revoke clears grants and disables execution immediately. |
| Tampered plugin content | SHA-256 of canonical manifest+programs is stored at install and verified on every run; mismatch stops before any command. Unknown licences are blocked at validation. |
| Runaway CPU/memory/output | Step, wall-clock, memory and output caps checked in the interpreter loop; tests cover steps, memory, time and cross-thread kill switch. |
| Agent installs plugin silently | `install_plugin` is tier `download_install` (off by default) and always requires confirmation (`409 CONFIRMATION_REQUIRED` with prompt) before the Command Bus transaction; audit records actor/tool/cost/licence/hash. |
| Crash isolation | Rust `catch_unwind` around interpreter; failed plugin runs leave the project hash unchanged. |
| Project depends on missing plugin | Entities carry `plugin:<id>:<entry>` tags; registry exposes `missingNotices` in fa/en and the project still passes integrity/validation and opens. |
| Secret leakage | Plugin records contain only declared source/licence/author strings; no secrets are accepted or stored by plugin routes. |

## Agent tool

`install_plugin` (`agent-tools` catalogue, 24 tokens, confirmation class
Download, `setPlugins` command) installs/changes the plugin registry through
`/api/projects/{id}/plugins/apply` with `actor.kind = "agent"`. The route
enforces the `download_install` tier via the stage-32 agent gate and returns
`409 CONFIRMATION_REQUIRED` with the bilingual prompt until confirmed.

## Example plugins (built in, MIT, source `Triadia built-in example plugin`)

1. `starlight-generator` — generator entry `lanterns`: four decorative boxes
   through `place_box`, tagged for the plugin, undoable.
2. `export-credit-note` — exporter tweak entry `credit_note`: adds
   `creditsLine`, `shareNoteFa`, `shareNoteEn` to build-info/README/CREDITS.
3. `scene-summary-panel` — panel entry `summary`: welcome row, entity count
   (fa digits / en) and sandbox reminder using `read_scene` + `panel_ui`.

## HTTP routes

- `GET /api/projects/{id}/plugins` — catalog, installed records, permission
  descriptions, missing notices, limits and sandbox honesty fields, hash.
- `POST /api/projects/{id}/plugins/preview` — `{action: install|enable|
  update_permissions|revoke|uninstall, pluginId, grantedPermissions?}` returns
  `{prompt, preview}` without changing the project.
- `POST /api/projects/{id}/plugins/apply` — same body plus `confirmed`,
  optional `actor`; applies `SetPlugins` through the Command Bus with preview
  contract, audit and Undo.
- `POST /api/projects/{id}/plugins/run` — `{pluginId, entryId, preview?}`
  runs the sandbox inside limits; generator commands are applied in one
  Command Bus transaction (or previewed) with actor `plugin` and audit tool
  `<pluginId>:<entryId>`; panel/export entries return rows/tweaks only.

## UI

The Plugins rail panel (`ui/src/components/PluginPanel.svelte`, keys
`plugin.*`) lists the example catalogue with licence, source, hash and
unsigned badge; install opens a fa/en permission prompt with Diff preview
and permission checkboxes; installed rows show granted permissions, run
buttons per entry point, revoke/enable and remove; panel rows, export tweaks
and Diff lines are shown inline; missing-plugin notices and sandbox limits
are visible; all copy is localised and RTL-safe.

## Known gaps

- Plugin signatures are not issued; every plugin shows `unsigned` and hash is
  verified instead. Signing waits for Amin's certificate flow.
- Plugins are declarative programs (allowlisted scene tools, panel rows,
  export tweaks), not arbitrary scripts; there is no script editor yet.
- Kill switch is a Rust core control verified by tests (cross-thread stop);
  the HTTP run route is synchronous and bounded by the 120 ms wall limit, so
  the UI does not show a separate live kill button during a run.
- Export tweak keys are fixed report/README strings; no new export targets.
- No third-party plugin registry; only the three built-in MIT examples.
