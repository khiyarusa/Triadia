# Stage 39 evidence — PC export and installers

All artefacts come from the running editor/server (`app-shell` + `ui/dist`),
real Godot 4.8 Linux/Windows exports on moz1 and a launched exported Linux
binary under Xvfb.

## What was built

- **Linux export target** (`--export-release "Linux"`, ELF64 verify, linux
  template check, unsigned honesty, save paths); Windows target retained with
  PE/version/product verification; macOS evaluated and documented as not
  supported on Linux host (no notarisation claims).
- **PC package options**: folder or shareable stored-ZIP archive (Rust ZIP32
  writer); permissions/target validation; UI package select + Linux button.
- **Share sheet**: `SHARE-fa.txt`/`SHARE-en.txt`, `SHA256SUMS.txt`,
  `build-info.json` with file sizes, SHA-256, what-to-send guidance, renderer
  guidance, save-data paths per OS; returned in ExportResult and shown in the
  Export panel fa/en.
- **IR `ir::pc`**: targets (windows/linux/macos honesty), package formats,
  renderer guidance, per-OS save locations, fa/en share-sheet copy; docs
  `docs/PC-EXPORT.md`.

## Evidence files

- `ui-flow.log`, `console.log`: project PC Demo v1.2.3; Export dialog fa/en
  with Linux button and package select=zip; real Linux export status=done,
  artifact `pc-demo.x86_64` 76,011,072 bytes sha256
  `3a3f9067243c934cfbc9301bb7e0f1f0479be674416fd85cc357a0c0bbdf40a5`
  `package=zip` files=9, verification `ELF64 executable verified (PC Demo
  version 1.2.3); unsigned; version info recorded in README and build-info`;
  real Windows export status=done, artifact `pc-demo.exe` 104,599,872 bytes
  sha256 `3e36ad7f595896e04f0779b8af19b94129467455b1f12e04be3d29d39fa18409`
  package=folder, verification `PE32+ executable verified; embedded version
  1.2.3.0 and product metadata present (unsigned)`; console errors 0.
- `artifact-list.log`: file-by-file sizes/SHA-256 for Linux and Windows builds;
  Linux ZIP listing (7 files including `pc-demo.x86_64` 76,011,072 bytes) and
  successful unzip extraction (7 files); ELF magic `7f454c46`, Windows PE
  magic `MZ`; real launched Linux binary fa/en: 4 frames each, exit 0, zero
  script errors.
- `linux-SHARE-fa.txt`, `linux-SHARE-en.txt`, `linux-build-info.json`,
  `linux-SHA256SUMS.txt`, `linux-README-en.txt`, `linux-UNSIGNED.txt` and
  `windows-*` equivalents: real exported share sheet, build info with save
  locations per OS, checksums and fa/en readme.
- `screenshots/stage-39-*.png` (7 files): `export-dialog-{fa,en}`,
  `linux-done-{fa,en}`, `windows-done-fa`, `launch-linux-{fa,en}`.
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (see log, all prior suites); new IR `pc_tests`
  targets/package/renderer/save/share + proptest metadata round-trip; export
  unit test Linux preset/ELF verify/ZIP roundtrip/linux templates; app-shell
  `stage39_tests` export status linux slot/package format 400/macos 400/Linux
  target accepted.
- `ui-check.log` 0 errors, `ui-test.log` 26/26, `ui-build.log` OK,
  `licence.log` 120 crates/96 npm + pins OK.

## Known gaps

- No native NSIS/MSI/AppImage installer toolkit is pinned; the honest
  installable packages are folder or ZIP with fa/en README/UNSIGNED notes.
  Native signed installers remain optional future work.
- Windows launch screenshot was not captured locally (Windows exe is verified
  as PE/version metadata and CI `windows-clean-run` executes exported Windows
  exes on a clean Windows runner); Linux launch frames fa/en were captured
  locally under Xvfb/OpenGL3.
- macOS is documented honestly as unsupported from this Linux host (needs
  macOS host + Apple signing/notarization); no macOS artifact is produced.
- ZIP writer is stored-only (uncompressed) so archives are almost the same
  size as the build; compression can be added later without changing format.
- Save-data locations are documented and Godot `user://saves` paths are
  versioned JSON; cross-version save migration is completed in stage 40.
