# Stage 09 evidence — Windows export, test APK, HARD screenshot stop

Real artifact: Rust `app-shell` at `127.0.0.1:43126` (`/tmp/opencode/triadia-s09`),
slice project `proj-bc46f035`, pinned Godot `4.8.stable.official.6b1d9928d`,
templates `~/.local/share/godot/export_templates/4.8.stable` (`version.txt =
4.8.stable`), portable JDK 17 + Android SDK API 36 build-tools 36.1.0 under
`/tmp/opencode/andtools`.

## What shipped

- **IR export presets** (`settings.export.windows/android`) edited through the
  Command Bus (`setExportSettings`, preview/Diff/Undo) and emitted into
  `export_presets.cfg`: build name, package id, version, default graph preset,
  orientation, embed-PCK, licence report flag, icon.
- **Export driver** `crates/app-shell/src/export.rs`: validation + licence
  gate, codegen regeneration, pinned-template version check (hard mismatch
  error), Windows/Android preset generation, deterministic project icon
  generation or project icon asset, Android SDK/JDK/debug-keystore checks and
  auto-generation, Godot background export jobs with bilingual fa/en logs,
  cancel/process-tree kill, artifact SHA-256, licence/readme/test-signing files
  into every export folder, APK signature/manifest verification, and
  build-size report with fa/en optimization hints. IR hash never changes.
- **API/UI**: `/export/start|status|cancel` job routes; Export rail tab with
  preset form stored via Command Bus, one-click Windows/Android buttons,
  cancel, bilingual log console, result card (artifact, version, package,
  unsigned/test-signed/tested honesty notes, licence report path, build size
  breakdown + hints) and fa/en copy.
- **CI**: `export-slice` job (ubuntu, cached pinned Godot + templates, JDK 17,
  Android SDK API 36) builds Windows + Android artifacts; `windows-clean-run`
  job downloads the Windows artifact on windows-latest (no Godot installed)
  and runs `slice.exe --headless --quit-after 40`.
- **Agent tool** `export_build` catalogued (fa/en, cost 20, broad
  confirmation), same HTTP export jobs.
- **Docs**: `docs/EXPORT.md`.

## Real artifact results

- **Windows**: `exports/windows/slice/slice.exe` = 104,564,888 bytes
  (embedded PCK), exit 0; folder also has `LICENCE-REPORT.txt`,
  `licence-report.json`, `README-fa.txt`, `README-en.txt`,
  `build-size-report.json/.txt`, `export.log`. Unsigned honesty note shown in
  UI (`export-windows-fa/en.png`). Clean-machine standalone execution is
  verified by CI `windows-clean-run` (Windows runner, no Godot installed).
- **Android test APK**: `exports/android/slice/slice-test.apk` = 27,605,389
  bytes (+ `.idsig`), signed with generated debug/test key;
  `TEST-SIGNED.txt` states test-only; package `com.triadia.slice`, version
  0.1.0 (code 1000), arm64-v8a, minSdk 24, target/compile SDK 36, touch stub
  controls included. `apk-verify.log`: `apksigner verify` exit 0 and
  `aapt2 dump badging` output. Size report: native libs dominate (~92%),
  dex ~8%, assets small; optimization hints included.
- Both folders include licence reports listing engine Godot 4.8-stable MIT and
  Vazirmatn OFL-1.1 and assets (slice has none installed) with export gate.
- **Screenshots pack (fa + en)**: `pack-editor-fa/en.png` (editor),
  `pack-godot-play-fa/en.png` (real Godot Play render, `TRIADIA_LOCALE`
  fa/en), `export-settings-fa/en.png`, `export-windows-fa/en.png`,
  `export-android-fa/en.png`; copied to `screenshots/stage-09-*.png`.
- **Agent path** (`agent-path.log`): preview Diff fa/en «تنظیمات خروجی عوض
  می‌شه» / `Export settings change`, commit actor `agent` tool `export_build`
  cost 15, agent export job done (`slice-agent/slice-agent.exe`), IR hash
  unchanged by export, Undo restored exact pre-agent hash.
- **Tests/checks**: `tests.log` (export unit tests: version_code/sanitize,
  template missing/mismatch, preset content, size hints, licence gate +
  concurrent backend tests, codegen golden incl. ETC2/ASTC Android setting,
  all workspace suites), `ui-check.log`, `ui-test.log`, `ui-build.log`,
  `licence.log`, `console.log`.
- **Fa summary for Amin**: `docs/evidence/stage-09/SUMMARY-FA.md`.

## Hard stop

Stage 09 is complete with evidence. **Stage 10+ is NOT started** — waiting for
Amin's visual approval of the slice screenshots in `screenshots/stage-09-*.png`
(and stage 03–08 packs) before any further work.

## Known gaps (stated plainly)

- Android emulator/device screenshot: moz1 has no `/dev/kvm` and no Android
  emulator runtime, so the APK is verified by `apksigner`/`aapt2` and CI
  artifact upload rather than an on-device screenshot in this evidence set.
- Test APK is debug/test-signed, not store-ready (as required in the slice);
  AAB/store signing is later scope.
- Android APK includes arm64-v8a only (32-bit/x86 off by default, documented
  size trade-off).
