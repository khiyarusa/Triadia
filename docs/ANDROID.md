# ANDROID.md — Android APK/AAB export wizard and signing (stage 38)

Stage 38 adds the guided Android path on top of the existing Godot 4.8-stable
export pipeline (MIT engine, pinned templates). APK is the install criterion;
AAB is an optional store upload format.

## Wizard checks (`GET /api/projects/:id/android/wizard`)

Read-only environment, identity, permissions, keystore and budget report;
no secret value is ever returned or logged (`secrets` note in response).

- **JDK 17**: detects `TRIADIA_JAVA_HOME` / `JAVA_HOME` / bundled toolchain
  `~/.cache/triadia/android-toolchain/jdk17` or PATH `java`, parses
  `java -version`, requires `17.*`; missing/wrong version shows plain fa/en
  fix.
- **Android SDK**: `TRIADIA_ANDROID_SDK` / `ANDROID_HOME` / `ANDROID_SDK_ROOT`
  / `~/Android/Sdk` / bundled toolchain `sdk`; checks `platforms/android-36`,
  `build-tools/36.1.0` and `apksigner`; fix points to sdkmanager commands or
  `scripts/setup-android-toolchain.sh`.
- **Templates**: uses `export::check_templates(templates_dir, "android")`
  (`version.txt == 4.8.stable` and `android_debug.apk` + `android_release.apk`);
  returns template error code/message and pinned `.tpz` SHA-256
  (`b8469c09…730c78`) from SOURCES.md; disk-space pre-check requires ≥1.45 GB
  free (full template set ~1.3 GB) with resumable hash-checked fetch script.
- **Identity**: validates package id (≥2 dot segments, lowercase letters/
  digits/_, starts with letter, no Java keywords) and version name; suggests
  a valid id from creator corner + game name; response includes versionCode.
- **Renderer**: weak → `gl_compatibility` (Compatibility), balanced → `mobile`
  (Mobile/Vulkan), ultra → `forward_plus` (Forward+); guidance explains weak
  phone suitability.
- **Permissions minimisation**: `ir::android::android_permissions` derives only
  permissions used: `android.permission.VIBRATE` when touch haptics is on;
  nothing else. Internet, network state, camera, microphone and storage stay
  false in every export preset; `android_permission_flags` maps them to Godot
  `permissions/*` options.
- **Keystore guidance**: explains test/debug key vs user-owned release key,
  backup warning, keytool example, and environment variables
  (`TRIADIA_ANDROID_KEYSTORE_RELEASE`, `TRIADIA_ANDROID_KEYSTORE_USER`,
  `TRIADIA_ANDROID_KEYSTORE_PASSWORD`); reports only presence/absence
  booleans, never values. Keys never enter the project, export artifacts,
  logs or reports. Test/debug signing stays honestly labelled `TEST-SIGNED`.
- **Budget**: embeds the stage-37 profiler report overall/red/amber state so
  the wizard warns about weak-phone budgets before export (does not block).

## Export behaviour

`POST /api/projects/:id/export/start` accepts optional `format` for Android:
`apk` (default) or `aab`; invalid format returns 400 `EXPORT_BAD_FORMAT`.
- APK: `--export-debug Android`, artifact `<name>-test.apk`, verified with
  `apksigner verify` + `aapt2` manifest package/version checks (debug/test
  signature `CN=Android Debug`), honesty note `TEST-SIGNED`.
- AAB: preset writes `gradle_build/use_gradle_build=true` and
  `gradle_build/export_format=1`, uses `--export-release Android`, artifact
  `<name>.aab`; verification reads the ZIP and requires AndroidManifest.xml,
  BundleConfig.pb and a META-INF signature entry; response states AAB is for
  store upload and not directly installable. AAB needs the Android build
  template (`android_source.zip` in templates) + Gradle; wizard reports
  `aabAvailable` when present.
- Permissions in `export_presets.cfg` come from the derived minimal flags.
- Failure catalogue `ir::android::android_failure_catalogue` maps JDK/SDK/
  build-tools/keystore/Gradle/template/package/APK verify/disk failures to
  plain fa/en title+fix; raw Godot log fragments are classified on failure
  (`classify_android_failure`) and exposed read-only via
  `POST /api/projects/:id/android/classify-log`.
- Export pipeline still validates IR, licences and budgets before building;
  export never mutates the project IR.

## UI: Export panel wizard («ویزارد APK / AAB اندروید» / Android wizard)

Sections: environment checks with ok/error status + fixes, app identity
validation + suggested id, renderer guidance, permissions used, keystore
guidance + backup warning, budget state, collapsible failure catalogue,
one-click APK and optional AAB buttons; the job status/log/error area shows
the classified error code and fix when export fails. fa RTL + en LTR strings
for every label.

## Verification and pins

- Local moz1 run (real pinned toolchain): JDK 17.0.21.1, SDK API 36 +
  build-tools 36.1.0, Godot 4.8.stable templates; APK built 27,885,517 bytes,
  SHA-256 `498e424dd5ef7f92ce8db84bb18fd0b87fc1bce7e26e159c78da1c99e5647ecc`,
  `apksigner verify` passed (1 signer, CN=Android Debug), `aapt2 dump badging`
  package `com.triadia.androiddemo` versionName `1.0.0` versionCode `1000000`,
  minSdk 24, targetSdk 36, `classes.dex`, `lib/arm64-v8a/libgodot_android.so`,
  manifest RSA signature entries, permissions only `android.permission.VIBRATE`.
- CI `export-slice` now verifies the slice APK artifact after export with
  `apksigner verify --verbose --print-certs`, `aapt2 dump badging`, SHA-256
  and ZIP entry listing.
- Pins verified at stage 00 in SOURCES.md: Godot 4.8-stable MIT, JDK 17
  (Eclipse Temurin 17 on CI), Android SDK API 36/build-tools 36.1.0, template
  SHA-256. No pin changes in stage 38.
