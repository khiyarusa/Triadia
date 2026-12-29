# Stage 38 evidence — Android APK/AAB export and signing wizard

All artefacts come from the running editor/server (`app-shell` + `ui/dist`),
the real pinned Android toolchain on moz1 and a real Godot 4.8 Android export.

## What was built

- **IR `ir::android`**: package-id validation + suggestion from project
  metadata (no suffix), version-name validation, minimal permission derivation
  (`android.permission.VIBRATE` only when touch haptics enabled; internet/
  network/camera/mic/storage always false), renderer guidance per preset
  (weak Compatibility / balanced Mobile / ultra Forward+), keystore guidance
  with backup warning + release env variable names (no secrets), plain fa/en
  failure catalogue + `classify_android_failure` log mapping.
- **Wizard endpoint** `GET /api/projects/:id/android/wizard`: JDK 17 version
  check, Android SDK API 36 + build-tools 36.1.0 + apksigner, Godot 4.8.stable
  Android templates + ≥1.45 GB disk pre-check, identity/package/version,
  renderer, permissions, keystore mode/presence-only env flags, budget state,
  failure catalogue; never returns secret values.
- **Export**: Android preset permissions from derived flags; optional
  `format: "apk"|"aab"` in `POST /export/start` (bad format 400
  `EXPORT_BAD_FORMAT`); APK remains default `--export-debug` test-signed;
  AAB uses Gradle build + `export_format=1`, `--export-release`, ZIP structure
  + signature verification and honest "store upload only, not installable"
  note; Godot failures on Android classified into plain fa/en errors.
- **UI**: Export panel Android wizard section (environment checks + fixes,
  identity + suggested package id, renderer, permissions list, keystore
  guidance + backup warning, budget, collapsible failure catalogue), AAB
  button, error-state styling; all fa RTL + en LTR.
- **CI**: `export-slice` now runs an APK verification step after the slice
  Android export: `apksigner verify --verbose --print-certs`, `aapt2 dump
  badging`, SHA-256, ZIP entries listing.
- **Docs**: `docs/ANDROID.md`.

## Evidence files

- `ui-flow.log`, `console.log`: project with touch haptics on; API wizard on
  moz1 real toolchain: `readyForApk=true aabAvailable=true jdk=true (17.0.21.1)
  sdk=true (platform36=true,bt=true,apksigner=true) templates=true freeGB=2.73
  permissions=android.permission.VIBRATE keystore=test_debug budget=green`;
  UI wizard ready state fa/en (3 checks); invalid package id
  `Bad..Package` → wizard `ready=false` error state fa/en; fixed package
  `com.triadia.androiddemo` v1.0.0; UI one-click Android export status=done;
  artifact `/tmp/opencode/triadia-s38/projects/proj-c41382c9.triadia/exports/
  android/android-demo/android-demo-test.apk` 27,885,517 bytes SHA-256
  `498e424dd5ef7f92ce8db84bb18fd0b87fc1bce7e26e159c78da1c99e5647ecc`;
  verification `APK verified by apksigner (test signature CN=Android Debug);
  package/version verified in AndroidManifest; not device/emulator tested`;
  export done screenshots fa/en; console errors 0.
- `apk-verify.log`: real `apksigner verify --verbose --print-certs` passed
  (v2/v3 schemes true, 1 signer CN=Android Debug, cert SHA-256 `d628d62b…`);
  `aapt2 dump badging` package `com.triadia.androiddemo`, versionCode
  `1000000`, versionName `1.0.0`, minSdk 24, targetSdk 36, label
  `Android Game`; `aapt2 dump permissions` only `android.permission.VIBRATE`;
  ZIP listing shows `classes.dex`, `lib/arm64-v8a/libgodot_android.so`,
  `AndroidManifest.xml`, `META-INF/ANDROIDD.RSA/.SF`, `MANIFEST.MF`.
- `screenshots/stage-38-*.png` (6 files): `wizard-ready-{fa,en}`,
  `wizard-error-{fa,en}`, `export-done-{fa,en}` (copied in evidence).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green 126 ok result lines 0 failed: IR `android_tests`
  package/version validation, renderer/permissions/keystore guidance, failure
  catalogue, proptest random metadata yields valid package id + permission
  set equals features; App-shell `stage38_tests` HTTP wizard env/identity/
  error suggestion/permissions VIBRATE/invalid package/budget/keystore mode/
  secrets note, classify-log endpoint, bad format 400, AAB format gate;
  export unit test APK/AAB preset config + permission flags; all prior
  suites green.
- `ui-check.log` 0 errors (144 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK.

## Known gaps

- **No Android emulator/device launch on moz1 or CI**: the APK was built and
  verified with the real pinned toolchain (`apksigner`, `aapt2`, ZIP listing),
  but no emulator/device was available to install/launch it; that part of the
  acceptance evidence is honestly not claimed. Emulator/device smoke remains
  a follow-up on a machine with a system image/KVM.
- AAB path is implemented and configured (`gradle_build/use_gradle_build=true`,
  `export_format=1`, ZIP structure/signature verification, honest "not
  directly installable" verification) and wizard reports `aabAvailable=true`
  on moz1, but no full AAB Gradle build was run on moz1 in this stage due to
  disk/time (CI covers APK export).
- Release keystore signing reads presence of `TRIADIA_ANDROID_KEYSTORE_*`
  env vars and guides the user, but actual release signing wiring was not
  exercised with Amin's certificate (signing only with Amin's own cert; test
  key remains debug CN=Android Debug and is labelled TEST-SIGNED).
- Template `.tpz` SHA-256 is reported as the pinned constant and verified at
  install time by scripts/fetch-godot.sh; wizard checks installed template
  version/files, not a fresh re-hash of the unpacked folder.
