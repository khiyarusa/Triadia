# Stage 09 evidence — Windows export, test APK, HARD screenshot stop

Real artifact: Rust `app-shell` at `127.0.0.1:43132` (data dir
`/tmp/opencode/triadia-s09c`), slice project `proj-37d59f48`, pinned Godot
`4.8.stable.official.6b1d9928d`, templates
`~/.local/share/godot/export_templates/4.8.stable` (`version.txt = 4.8.stable`,
SHA-256 verified by `scripts/fetch-godot.sh`), Temurin JDK 17.0.21.1 and
Android SDK API 36 / build-tools 36.1.0 under
`~/.cache/triadia/android-toolchain/{jdk17,sdk}`. UI screenshots from the
running Svelte app in headless Chromium; real Godot Play renders under Xvfb
OpenGL3.

## What shipped

- **IR export presets** (`settings.export.windows/android`) edited through the
  Command Bus (`setExportSettings`, preview/Diff/apply/Undo) and emitted into
  `export_presets.cfg`: build name, Android package id, version, default
  graphics preset, orientation, embed-PCK, licence report flag, icon.
- **Export driver** `crates/app-shell/src/export.rs`: IR validation + licence
  gate, codegen regeneration, pinned-template version check (hard mismatch
  error), Windows/Android preset generation into a per-job copy of the
  generated project, target project settings (renderer from
  `graphicsDefault`, version, generated or project icon, Android orientation,
  `import_etc2_astc=true`), Android SDK API 36 / JDK 17 / debug-keystore
  checks with auto-generated test keystore (editor settings written to a
  per-job temp folder mode 0600, never into the project or export folder),
  background Godot export jobs with bilingual fa/en logs, cancel/process-tree
  kill, atomic replacement of the output folder (failed/cancelled jobs clean
  their work dir and keep any previous build), artifact SHA-256 + embedded PE
  metadata verification (Windows) / `apksigner` + `aapt` package/version
  verification (Android), licence/credits/readme/UNSIGNED/TEST-SIGNED files and
  build-size report with fa/en optimization hints into every export folder.
  IR hash never changes.
- **Confirmation gates**: agent-started exports require `confirmed:true`
  (`CONFIRMATION_REQUIRED` 409); overwriting an existing build folder also
  requires confirmation (UI shows an inline bilingual confirm step).
- **API/UI**: `/export/start|status|cancel` job routes; Export rail tab with
  preset form stored via Command Bus preview/Diff/apply, one-click
  Windows/Android buttons, cancel, bilingual log console, result card
  (artifact path, SHA-256, verification, unsigned/test-signed/tested honesty
  notes, licence report path, build size breakdown + hints) and fa/en copy.
- **CI**: `export-slice` job (ubuntu, cached pinned Godot + templates, JDK 17,
  Android SDK API 36) builds Windows + Android artifacts; `windows-clean-run`
  job downloads the Windows artifact on windows-latest (no Godot installed)
  and runs `slice.exe --headless --quit-after 40`.
- **Agent tool** `export_build` catalogued (fa/en, cost 20, broad
  confirmation), same HTTP export jobs.
- **Docs**: `docs/EXPORT.md`, `docs/CODEGEN.md` (ETC2 setting note).

## Real artifact results

- **Windows**: `exports/windows/slice/slice.exe` = **104,564,936 bytes**
  (embedded PCK, PE32+ x86_64, embedded version `0.1.0.0` + product name
  verified, SHA-256 recorded in `export-report.json`/`SHA256SUMS.txt`); folder
  also has `LICENCE-REPORT.txt`, `licence-report.json`, `CREDITS.txt`,
  `UNSIGNED.txt`, `README-fa.txt`, `README-en.txt`, `build-size-report.json/
  .txt`, `export.log`. Unsigned honesty note shown in UI
  (`export-windows-fa/en.png`). Clean-machine standalone execution is verified
  by CI `windows-clean-run` (Windows runner, no Godot installed).
- **Android test APK**: `exports/android/slice/slice-test.apk` =
  **27,605,389 bytes** (+ `.idsig`), signed with the generated debug/test key;
  `TEST-SIGNED.txt` states test-only; package `com.triadia.slice`, version
  0.1.0 (code 1000), arm64-v8a, minSdk 24, target/compile SDK 36, minimal
  permissions (no network/storage/camera/mic), touch controls stub included.
  `apk-verify.log`: `apksigner verify --verbose --print-certs` exit 0
  (v2/v3, `CN=Android Debug`) and `aapt2 dump badging` exit 0. Size report:
  native libs ~92%, dex ~8%, assets small; optimization hints included.
- Both folders include licence reports listing engine Godot 4.8-stable MIT and
  Vazirmatn OFL-1.1 and assets (slice has none installed) with export gate.
- **Screenshots pack (fa + en)**: `pack-editor-fa/en.png` (editor),
  `pack-godot-play-fa/en.png` (real Godot Play render, `TRIADIA_LOCALE`
  fa/en), `export-settings-fa/en.png` (preview/Diff pending),
  `export-windows-fa/en.png`, `export-android-fa/en.png`; copied to
  `screenshots/stage-09-*.png`. Editor console/page errors: none.
- **Agent path** (`agent-path.log`): preview Diff fa/en «تنظیمات خروجی عوض
  می‌شه» / `Export settings change`, commit actor `agent` tool `export_build`
  cost 15 audit (`commands=["setExportSettings"]`), agent export without
  confirmation → HTTP 409 `CONFIRMATION_REQUIRED`, confirmed job done
  (`slice-agent/slice-agent.exe`), IR hash unchanged by export, Undo restored
  exact pre-agent hash.
- **Performance on moz1** (`performance.log`): Windows one-click export
  (validate + codegen + Godot export + verification + report) **99,098 ms**;
  Android test APK **41,674 ms** (software CPU, 2 vCPU/2 GB host; includes
  first import/export).
- **Tests/checks**: `tests.log` (cargo test --workspace --all-targets:
  app-shell 24/24 incl. export preset/template/atomic/PE-verify tests,
  stage08 1/1, stage09 1/1 confirmation gates + atomic failure + IR unchanged
  + Command Bus preview/Diff/Undo, agent-tools 3/3, codegen 9/9 incl. golden
  with ETC2, asset-pipeline 15/15, IR 12/12, Command Bus 20/20, smoke),
  `ui-check.log` 0 errors, `ui-test.log` 22/22, `ui-build.log`,
  `licence.log` (120 crates/96 npm + pins), `console.log`.
- **Fa summary for Amin**: `docs/evidence/stage-09/SUMMARY-FA.md`.

## Hard stop

Stage 09 is complete with evidence. **Stage 10+ is NOT started** — waiting for
Amin's visual approval of the slice screenshots in `screenshots/stage-09-*.png`
(and stage 03–08 packs) before any further work.

## Known gaps (stated plainly)

- Android emulator/device screenshot: moz1 has no `/dev/kvm`, no Android
  emulator, and the host runs Wine only partially; the APK is signed and
  verified by `apksigner`/`aapt2` and uploaded from CI, not device-tested here
  — no device test is claimed.
- Windows exe was not executed locally on Linux (Wine 9 on moz1 page-faulted
  on the Godot 4.8 PE template); standalone run without Godot/editor is tested
  by the Windows CI job `windows-clean-run`.
- Test APK is debug/test-signed, not store-ready (as required in the slice);
  AAB/store signing is later scope.
- Android APK includes arm64-v8a only (32-bit/x86 off by default, documented
  size trade-off).
- Export timings include cold import/export on a 2 vCPU/2 GB host; no hardware
  GPU is present.
