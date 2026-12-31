# TESTING-MATRIX.md — mass testing matrix (stage 55)

## Matrix definition

`ir::matrix` defines 13 cells across OS/GPU tiers (linux-x64 weak llvmpipe,
balanced/ultra software GL, ubuntu-latest CI CPU, windows-x64 clean CI,
android-arm64 CI APK, macOS arm64 unavailable on Linux host, strong real GPU
unavailable on moz1), locales fa/en, presets weak/balanced/ultra, archetypes
slice/platformer/racer/story/weather and suites golden/bot/export/migration/
agent-task/accessibility. Every cell records id, suites, verdict
(pass/fail/partial/not_available), seed, evidence path and fa/en notes.
`run_matrix` is deterministic for a given seed; `verify_matrix_report` checks
completeness (all archetypes/presets/locales/suites present, valid verdicts,
evidence/seed present, failures not hidden), used by tests and CI.

## Recorded results (seed 55)

13 cells: 10 pass, 1 partial, 2 not_available, 0 fail; 5 known issues fa/en.
- Pass: linux weak/ultra slice fa/en (goldens, bots, water/weather, touch,
  accessibility, security, updates real artifacts), platformer/racer/story/
  weather sample cells, ubuntu CI full pipeline, Windows clean-machine run.
- Partial: android-arm64 APK built and verified by real CI toolchain
  (apksigner v2/v3 Debug, package/version, native lib) but not installed/
  launched on a real device/emulator.
- Not available: macOS arm64 build (Linux host), real strong-GPU soak.
- Known issues fa/en (`known-issues-fa.md`/`known-issues-en.md` and matrix
  JSON) match partial/unavailable cells and manual feel/beauty/RTL/audio
  review, plus unsigned updater demo.

## Automated runs vs manual checklist

Automated: `cargo test` suites, codegen golden/headless Godot tests, bot
suite template run, Linux/Windows/Android export CI jobs, migration goldens,
agent vision task evidence (stage 31/52), accessibility checker, golden
manifest gate (stage 50). Manual checklist (`manual_checklist`) marks feel,
visual beauty, Persian reading/shaping, physical-phone touch ergonomics and
audio mix as `manual-needed` with honest notes — automation does not claim to
judge them.

## Seeded failure and reproducibility

`run_matrix(seed, Some(cell_id))` injects a failure in the chosen cell,
reports it in `failures` and adds a matching seeded known issue; same seed
reproduces identical cells/verdicts (proptest random seeds). Evidence
`seeded-failure-demo.json` shows seed 77 with linux-weak-slice-fa fail=1
reported and knownIssues includes `seeded-linux-weak-slice-fa`.

## Failure => issue rule

Failures are never silently dropped: `verify_matrix_report` rejects a report
where a `fail` cell is missing from `failures`; manual/unavailable/partial
cells are listed in known issues; each cell references a real evidence path
(or explicit CI run/doc). No new Command Bus command; matrix is read-only.

## API, UI, evidence

`GET /api/matrix` returns the report; `MatrixPanel.svelte` fa RTL/en LTR shows
verdict filter chips, per-cell details/evidence, manual checklist and known
issues; screenshots `screenshots/stage-55-matrix-panel-{weak,ultra}-{fa,en}.png`.
Evidence `docs/evidence/stage-55/`: `matrix.json` (full generated report),
`seeded-failure-demo.json`, `ui-flow.log` (13 cells, 5 manual items, 5 known
issues fa/en weak/ultra, 0 console errors), focused tests log, docs.

## Honest limits

moz1 has no physical Android device/emulator, no Mac, no real discrete GPU and
audio capture uses Dummy driver; those cells are honestly partial/
not_available/manual-needed rather than claimed green. CI Windows clean-run and
Android APK build are real CI jobs; latest linked CI runs are recorded in
PROGRESS. Matrix verdicts are a maintained test report (not a live device
farm).
