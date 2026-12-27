# EXPORT.md — Windows build and Android test APK

Stage 09 exports real deliverables from the single IR through pinned Godot
4.8-stable templates. Export never mutates the project IR and never mutates
the editable project: it regenerates the disposable Godot project, exports to
`<project>/exports/<target>/<build-name>/`, writes licence/size reports, and
leaves the IR hash unchanged.

## Presets stored in IR

`project.settings.export.windows` / `.android` (`ir::types::ExportPreset`)
hold: build name, Android package id, version, default graphics preset,
Android orientation, embed-PCK option, optional icon asset id, licence report
flag. The Export panel edits them through the Command Bus
(`setExportSettings`, preview/Diff/Undo). Export writes `export_presets.cfg`
with both presets into the per-job copy of the generated project:

- **Windows Desktop** (`x86_64`): `embed_pck` from IR; product/file version
  `x.y.z.0`; product name from project English name; icon from the configured
  project asset or a deterministic generated project icon; unsigned.
- **Android**: package `unique_name`, version name/code (derived from version
  `major*1e6 + minor*1e3 + patch`), arm64-v8a (32-bit/x86 off), APK
  (`gradle_build/export_format=0`, non-gradle prebuilt template), landscape /
  portrait / sensor orientation from IR, touch enabled, internet/network/
  storage/audio/camera permissions disabled by default, test debug keystore,
  generated/project launcher icon.

## Pipeline (Rust core `crates/app-shell/src/export.rs`)

1. **Validate**: IR validation errors block with entity path fa/en; provenance
   licence gate (`asset-pipeline::budget::export_gate`) blocks missing/blocked
   licences; budgets warnings remain visible.
2. **Codegen**: regenerates Godot project from current IR (incremental cache).
3. **Template check (pinned only)**: templates directory must contain
   `version.txt == 4.8.stable` and the required files
   (`windows_release_x86_64.exe`, `windows_debug_x86_64.exe`; or
   `android_debug.apk`, `android_release.apk`). Missing → `TEMPLATES_MISSING`
   fa/en guidance (`scripts/fetch-godot.sh --templates`); version mismatch →
   `TEMPLATES_VERSION_MISMATCH` hard stop.
4. **Android setup checks**: SDK via `TRIADIA_ANDROID_SDK`/`ANDROID_HOME`/
   `ANDROID_SDK_ROOT`/`~/Android/Sdk`/`~/.cache/triadia/android-toolchain/sdk`
   requiring platform `android-36` and build-tools (36.1.0); JDK 17 via
   `TRIADIA_JAVA_HOME`/`JAVA_HOME`/`~/.cache/triadia/android-toolchain/jdk17`/
   `java`; debug/test keystore (`TRIADIA_ANDROID_KEYSTORE` or
   `~/.cache/triadia/android-toolchain/debug.keystore` or
   `~/.android/debug.keystore`, auto-generated with `keytool` if missing).
   Godot editor settings for SDK/JDK/keystore are written to a per-job temp
   folder outside the project (mode 0600) and passed via `XDG_CONFIG_HOME`;
   keystore paths/passwords are never written into the project, export folder
   or generated prompt files. Failures are `ANDROID_SDK_MISSING`,
   `ANDROID_SDK_INCOMPLETE`, `ANDROID_JDK_MISSING`, `ANDROID_KEYSTORE_FAILED`
   with fa/en fix guidance.
5. **Job execution**: `export/start` returns a job id; Godot runs in the
   background with stdout/stderr written to `export.log`; `export/status`
   streams bilingual log lines (fa+en per step + raw Godot lines); `export/cancel`
   kills the export process tree; a cancelled/failed job is reported cleanly.
   `confirmed` is required for agent-started exports (`CONFIRMATION_REQUIRED`)
   and for overwriting an existing build folder. The generated Godot project
   is copied to a per-job work folder; target-specific `project.godot`
   settings (renderer from `graphicsDefault`, version, icon, Android
   orientation, `import_etc2_astc=true`) and `export_presets.cfg` are applied
   only to that copy. A successful build atomically replaces
   `<project>/exports/<target>/<build-name>/`; a failed/cancelled export
   removes its work folder and leaves any previous build untouched.
6. **Verification & reports into every export folder**:
   - `LICENCE-REPORT.txt` + `licence-report.json` (all assets source/licence/
     author/date/hash/attribution plus engine Godot 4.8-stable MIT and
     Vazirmatn OFL-1.1, export gate status), `README-fa.txt` / `README-en.txt`
     (controls, version, target, honesty note, licence report),
     `CREDITS.txt`, `UNSIGNED.txt` for Windows or `TEST-SIGNED.txt` for
     Android, `SHA256SUMS.txt`, `export-report.json` (artefact path/bytes/
     SHA-256, files, verification notes, size report, honesty notes),
     `build-size-report.json` / `.txt`, and `export.log`.
   - Windows: PE32+ `MZ` check plus embedded UTF-16 product/version metadata
     verification (unsigned).
   - Android: `apksigner verify --verbose --print-certs` verifies the v2/v3
     debug signature and `CN=Android Debug`; `aapt dump badging` verifies
     package id, versionName and targetSdk 36; no device/emulator test is
     claimed when none is attached.
7. **Build size report**: Windows groups executable vs data pack; Android
   unzips the real APK and groups native engine libraries, game data/assets,
   Android resources, dex bytecode, signature, with fa/en optimization hints
   (e.g. resize textures for weak preset / compress audio when game data
   dominates; drop extra ABIs when native libs dominate).

## Output folder layout

```
<project>.triadia/exports/
  windows/<build-name>/
    <build-name>.exe            (embedded PCK, or .exe + .pck when embedPck=false)
    LICENCE-REPORT.txt, licence-report.json, CREDITS.txt, UNSIGNED.txt
    README-fa.txt, README-en.txt, SHA256SUMS.txt, export-report.json
    build-size-report.json/.txt, export.log
  android/<build-name>/
    <build-name>-test.apk       signed with debug/test key (arm64-v8a, targetSdk 36)
    <build-name>-test.apk.idsig
    TEST-SIGNED.txt, CREDITS.txt
    LICENCE-REPORT.txt, licence-report.json
    README-fa.txt, README-en.txt, SHA256SUMS.txt, export-report.json
    build-size-report.json/.txt, export.log
```

## Honesty notes surfaced in UI and files

- **Windows**: unsigned build; SmartScreen may warn. The UI result card shows
  the unsigned note; no code signing is faked.
- **Android**: debug/test-signed APK for local install testing, never called
  release-ready; `TEST-SIGNED.txt` and UI note say to sign with the user's own
  release key before store publishing. AAB/store publishing is later scope.
- **Standalone test**: exported Windows build runs without Godot/editor
  installed; CI job `windows-clean-run` downloads the exported Windows artifact
  on a Windows runner (no Godot installed) and runs the `.exe --headless
  --quit-after 40`, failing on non-zero exit or ERROR/SCRIPT ERROR.
- **APK verification**: evidence includes `apksigner verify --verbose
  --print-certs` and `aapt2 dump badging` output (`docs/evidence/stage-09/
  apk-verify.log`): valid signature, package `com.triadia.slice`, version
  0.1.0, minSdk 24, target/compile SDK 36.
- **Device/emulator**: moz1 has no `/dev/kvm` and no Android emulator; APK is
  signed, installable, arm64 and includes touch controls stub. Emulator
  screenshot is not available on this host (documented gap; CI export job
  uploads the APK artifact).

## Failure guidance

Every error is fa/en with a code and suggestion: invalid IR (`EXPORT_IR_INVALID`),
licence gate (`EXPORT_LICENCE_BLOCKED` / `EXPORT_PROVENANCE_MISSING` /
`EXPORT_RECORD_MISSING`), templates missing/mismatched, Android SDK/JDK/
keystore, Godot export non-zero (`EXPORT_GODOT_FAILED` with log excerpt and
hints), missing artifact, cancelled. Godot 4.8 requires
`rendering/textures/vram_compression/import_etc2_astc=true` for Android; codegen
now emits it in `project.godot` so Android export succeeds.

## CI jobs

- `export-slice` (ubuntu): caches pinned Godot binary + 4.8 templates,
  installs JDK 17 and Android API 36/build-tools via sdkmanager, runs
  `cargo run -p app-shell --example export_slice -- windows/android` and
  uploads `triadia-slice-windows` / `triadia-slice-android` artifacts.
- `windows-clean-run` (windows-latest, needs export-slice): downloads the
  Windows artifact and runs the exported exe standalone with no Godot
  installed.
