# PC-EXPORT.md — Windows/Linux export, shareable packages and macOS honesty (stage 39)

Stage 39 extends the Godot 4.8-stable export pipeline (MIT engine, pinned
templates) to PC targets and turns a build into something a beginner can
share.

## Targets

- **Windows (.exe)**: PE32+ x86_64 build via `--export-release "Windows Desktop"`;
  verified as PE (`MZ`) with embedded product name and version metadata
  (`verify_windows_artifact`); unsigned → `UNSIGNED.txt`/SmartScreen honesty;
  CI `windows-clean-run` executes exported Windows exes on a clean runner.
- **Linux (.x86_64)**: ELF64 x86_64 build via `--export-release "Linux"`;
  `verify_linux_artifact` checks ELF64 little-endian header; `UNSIGNED.txt`
  explains `chmod +x`; launched locally under Xvfb with real frames captured
  fa/en.
- **macOS (evaluated, not offered)**: `ir::pc::pc_targets` marks macOS
  unavailable with the honest note: Gatekeeper/notarization and Apple signing
  need a macOS host with the user's own certificate; no macOS support is
  claimed from this Linux host — notarization is not bypassed.
- `ir::pc::pc_renderer_guidance`: weak → Compatibility (`gl_compatibility`);
  balanced/ultra → Forward+ (`forward_plus`) recommended with Mobile fallback
  on weak GPUs (project renderer per preset also follows docs/GRAPHICS.md).
- `ir::pc::save_locations`: Godot `user://saves/slot_*.json` and
  `user://triadia_settings.json` mapped per OS:
  - Windows `%APPDATA%\Godot\app_userdata\<Game>\saves`
  - Linux `~/.local/share/godot/app_userdata/<Game>/saves`
  - macOS `~/Library/Application Support/Godot/app_userdata/<Game>/saves`
  Saves are JSON with a format version; upgrades keep paths/filenames stable
  (migration-safe; stage 40 extends migration chain). Backup note included in
  README-fa/en.

## Packaging options and share sheet

`POST /api/projects/:id/export/start` for PC accepts `format: "folder"|"zip"`
(default folder); invalid values return 400 `EXPORT_BAD_FORMAT`.

- **folder**: build files in `exports/<target>/<build>/` (exe/x86_64, pck,
  README-fa/en, CREDITS, LICENCE-REPORT, licence-report.json, UNSIGNED.txt,
  build-info.json, SHARE-fa/en.txt, SHA256SUMS.txt, reports).
- **zip**: additionally writes `<build>-<target>.zip` (deterministic stored
  ZIP32 writer in Rust, no extra dependency) containing the executable, data,
  readmes, licences, UNSIGNED note and build-info. The zip is listed in the
  artifact list and share sheet (`packageFormat: "zip"`).
- **Share sheet** (`SHARE-fa.txt` / `SHARE-en.txt` written in output and
  returned in `ExportResult.shareFa/shareEn`): lists every file with bytes and
  SHA-256, tells the beginner exactly what to send a friend (the ZIP, or a
  zipped folder), notes unsigned/SmartScreen/`chmod +x` honesty and save paths.
  `SHA256SUMS.txt` and `build-info.json` record the same data; UI Export panel
  shows the share sheet after a build.
- Version stamping/icon/product name: Windows PE metadata via rcedit/template
  (`verify_windows_artifact` checks product/version strings), generated or
  asset icon via Godot export preset, README/build-info for every target;
  Linux uses README + build-info + project.godot metadata.
- fa/en installer/readme text is plain UTF-8 `README-fa.txt` (RTL supported) and
  `README-en.txt`; no third-party installer toolkit is pinned so Triadia does
  not ship a fake native installer/NSIS wizard — ZIP/folder are the honest
  portable packages and native installers remain optional later.
- Stage-39 tests lock PC metadata round-trip into share/info, Linux template
  checks, ELF verify, ZIP round-trip, package format and target validation.
