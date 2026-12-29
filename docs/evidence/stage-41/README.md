# Stage 41 evidence — plugin sandbox

All artefacts come from the running editor/server (`app-shell` + built
`ui/dist`) and the real workspace test suite.

## What was built

- **IR plugin model** (`crates/ir/src/plugin.rs`): manifest (id, version,
  bilingual names/descriptions, source, source URL, licence allowlist,
  permissions allowlist, 1–8 entry points of kinds generator/exporter_tweak/
  panel, min maker version), `PluginProgram` op enum (CallTool, PanelRow,
  PanelNodeCount, ExportTweak, Repeat), `PluginRecord` (manifest + programs
  + SHA-256 + `signature: unsigned` + enabled + granted permissions +
  installed_by), `PluginRegistry` with validation, missing-notice generation
  from `plugin:<id>:<entry>` entity tags, `Project.plugins` skip-default.
- **Command Bus**: `setPlugins` command (broad confirmation, validating
  registry) with exact inverse, Diff summary in fa/en, licence_summary/source/
  licence/hash provenance in audit entries.
- **Sandbox runtime** (`crates/plugin-sandbox`): declarative Rust
  interpreter with permission checks (`read_scene`, `edit_scene`,
  `edit_export`, `panel_ui`), allowlisted scene tools only, step/wall-time/
  memory/output limits, cross-thread kill switch, panic isolation, SHA-256
  verification before each run, node tagging, export tweak collection.
  Three built-in MIT example plugins: generator (`starlight-generator`),
  exporter tweak (`export-credit-note`), panel (`scene-summary-panel`).
- **Agent tool**: `install_plugin` (download_install tier, 24 tokens,
  Download confirmation) in `agent-tools`; `setPlugins` classified as
  download_install; agent calls without confirmation get 409
  `CONFIRMATION_REQUIRED` with bilingual prompt.
- **HTTP routes**: `GET /plugins`, `POST /plugins/preview`,
  `POST /plugins/apply`, `POST /plugins/run` under
  `/api/projects/{id}/…`; generator runs apply through the Command Bus with
  actor `plugin`, audit, Diff and Undo.
- **Export integration**: enabled exporter tweaks add `pluginTweaks` to
  `build-info.json` and credit/note text to `README-fa/en.txt`/`CREDITS.txt`.
- **UI**: `ui/src/components/PluginPanel.svelte` + `plugin.*` fa/en i18n keys
  + Plugins rail tab: catalogue, fa/en permission prompt with Diff, installed
  rows with granted permissions, per-entry Run, revoke/enable, uninstall,
  panel rows, export tweaks, missing-plugin notices and sandbox limits.
- Docs: `docs/PLUGINS.md` (threat model), `docs/11-security.md` §14,
  `docs/14-agent-tool-catalogue.md` stage 41 amendment, `LICENSES.md` gains
  the workspace `plugin-sandbox` crate (no new external pin).

## Evidence files

- `ui-flow.log`, `console.log`: real project `proj-3005dc28` (slice template,
  16 nodes, hash `226e4fbec90a`); Plugins panel fa/en with 3 example plugins
  and limits; install prompt fa/en shows licence MIT, source URL, SHA-256
  `7f13d3e406227fbf…`, unsigned badge and 1 requested permission, cancel
  leaves installed rows 0 and hash unchanged; install → `edit_scene ✓`;
  Run generator → nodes 16→20 with 4 tagged `plugin:starlight-generator:lanterns`
  entities; panel run shows 3 rows with Persian entity count; export tweak run
  shows 3 keys; revoke prompt + confirm → disabled, run disabled, missing
  notice for `starlight-generator`; Undo restores hash exactly; weak-preset
  fa/en pass; console errors 0.
- `plugin-api.log`: `/plugins` catalog/sandbox honesty (native=false,
  file=false, network=false, scene=command-bus-only) and limits
  (2000 steps / 120 ms / 65536 B / 64 outputs); preview prompt fa/en hash
  unchanged; unconfirmed install 409; confirmed install hash
  `226e4fbec90a→0ea813f272dc` audit licence MIT + assetHash; run preview
  scene unchanged; real run 4 commands, nodes 16→20, audit actor `plugin`,
  tool `starlight-generator:lanterns`; Undo hash restored; agent install
  default 403 `TIER_DENIED` tier `download_install` hash unchanged; after
  enabling tier, unconfirmed agent install 409 `CONFIRMATION_REQUIRED`
  cost 24 prompt plugin, hash unchanged; project integrity after revoke/undo
  `ok=true`.
- `screenshots/stage-41-*.png` (15 files) + copies in this folder:
  `plugins-panel-{fa,en}`, `plugin-prompt-{fa,en}`, `plugin-installed-fa`,
  `plugin-run-{fa,en}`, `plugin-panel-rows-{fa,en}`,
  `plugin-export-tweak-fa`, `plugin-revoke-prompt-fa`,
  `plugin-revoked-missing-{fa,en}`, `plugin-panel-weak-{fa,en}`.
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green, 133 ok result lines, 0 failed, including
  `stage41_http_plugin_sandbox_install_prompt_run_undo_revoke_and_agent_gate`
  (app-shell HTTP), `plugin-sandbox` 7/7 (builtin/tamper/unknown licence,
  generator through bus Diff/audit/Undo, permissions/panel/export tweaks,
  runaway steps/memory/time + cross-thread kill switch, fuzzed
  permission-escape proptest, undo-all sequence proptest, fa/en parity), and
  all prior stage suites.
- `ui-check.log` 0 errors (144 warnings), `ui-test.log` 26/26,
  `ui-build.log` vite build OK, `licence.log` 121 crates/96 npm + pins OK
  (workspace crate added).
- Screenshot review: fa RTL prompt and panel fit without overflow at 1280×720;
  en LTR matches; weak-preset pass checked.

## Known gaps

- Plugin signatures are not issued; every plugin is labelled `unsigned` and
  SHA-256 content verification is enforced instead (signing waits for Amin's
  certificate).
- Plugins are declarative programs (allowlisted scene tools, panel rows,
  export tweaks), not arbitrary scripts; there is no plugin script editor.
- Kill switch is the Rust core control (verified by cross-thread test); the
  synchronous HTTP run route is bounded by the 120 ms wall limit and does not
  expose a live cancel endpoint.
- Only three built-in MIT example plugins; no third-party plugin registry.
