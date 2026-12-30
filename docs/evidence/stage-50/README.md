# Stage 50 evidence — screenshot parity and golden tests (full)

## Artifacts

- `parity-matrix.json` — full parity matrix from `cargo run -p app-shell
  --example golden_report`: manifest verification (`ok: true`, 6 scenes,
  18 files, 3,274,399 bytes), tolerance rules, every scene's cells
  (preview/Play/export with files+sha256), measured preview-vs-Play mean/max
  diff, percent over threshold, documented per-scene limit, verdict, fa/en
  summary, region diffs, same-render noise floor 0.0, fa/en notes, and
  approval policy (`ciAutoBless: false`, `GOLDEN_APPROVED=1` script).
  Measured matrix: materials 42.92% (limit 51), water_weather 23.92% (32.2),
  dialogue_rtl 46.87% (55), touch_ui 42.28% (50.4), agent_scene 18.69%
  (26.8), slice_core 18.43% (26.5) — all `within_documented_parity`.
- `failure-demo/` — caught regression demonstration: seeded visual break
  (inverted lighting) on the materials golden → `seeded_break_materials_report
  .json` mean 52.0% > limit 51.0%, 77.5% over threshold, verdict
  `needs_review`, fa/en summary, plus `seeded_break_materials_side_by_side.png`
  and `seeded_break_materials_diff_heatmap.png` (real generated bundle).
- Golden set in `docs/golden/`: manifest + 18 real screenshots from stages
  08/31/35/36/39/44/45 covering materials, water/weather, dialogue RTL, touch
  UI, agent scene and core slice, fa/en, weak/ultra, preview/Play/export
  columns; total 3,274,399 bytes tracked (cap 12 MiB).
- `scripts/update-goldens.sh` and `docs/GOLDEN.md` define approval-only update
  flow (`GOLDEN_APPROVED=1` + `GOLDEN_APPROVER`, `Golden-Approved:` commit
  trailer); CI never auto-blesses. CI `material-golden` job uploads
  `golden-suite-report` artifact (manifest + parity matrix + failure demo).
- `tests.log` — full `cargo test --workspace --all-targets -- --test-threads=1`
  with `TRIADIA_REQUIRE_GODOT=1`, green incl. `stage50_tests` 4 (manifest
  hashes/sizes/coverage/storage, noise floor + seeded break caught + bundle,
  text/RTL stricter region thresholds, update requires explicit approval).
  Includes real headless Godot tests for golden/parity stages 08/13/44/45/46/
  47/48/49 and all prior suites.
- `ui-check.log`, `ui-test.log`, `ui-build.log`, `licence.log` — 0 type
  errors, 26/26 UI tests, build OK, licence/pin check OK.
- CI gate also re-ran material golden render report job and uploaded
  `material-golden-render-report` for the committed stage-44 lava parity.

## Notes

- `stage50_tests` synthetic/real checks prove intentional visual changes fail
  manifest hashes without an approved manifest update, seeded breaks are
  caught with fa/en side-by-side/heatmap bundles, and RTL/text regions use
  stricter thresholds than global.
- Real preview/Play golden pairs are cross-screen real artifacts; their large
  documented limits and framing gaps are recorded per scene in the manifest
  fa/en notes and `docs/GOLDEN.md` honest gaps, not hidden.
