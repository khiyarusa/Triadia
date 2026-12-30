# GOLDEN.md — full screenshot parity and golden tests (stage 50)

## Golden set (`docs/golden/`)

`docs/golden/manifest.json` (version 1) defines six golden scenes covering
stages 44–49 and core slice:

| Scene | System | Locales | Presets | Real artifacts |
|---|---|---|---|---|
| materials | stage 44 material/shader graph | fa, en | weak, ultra | preview vs Godot Play frames (stage 44) |
| water_weather | stage 45 water/weather | fa, en | weak, ultra | preview vs Godot Play frames (stage 45) |
| dialogue_rtl | stage 35 dialogue RTL | fa, en | weak, ultra | maker preview vs in-game dialogue fa/en |
| touch_ui | stage 36 touch controls | fa, en | weak, ultra | maker panel vs phone Play portrait/landscape |
| agent_scene | stage 31 agent-built scene | fa, en | weak, ultra | fixed orbit preview vs Play |
| slice_core | core slice stage 08/39 | fa, en | weak, ultra | clean parity pair + real Linux export launch |

Each scene records fixed camera (`orbit`, yaw 38, pitch 28, distance 24, fov
50), seed, hour, locales, presets, three renderer columns (`preview`, `play`,
`export`) with file name, bytes, width/height and SHA-256, plus honest fa/en
parity notes and per-scene documented mean limit (measured from the committed
real images + margin). Storage discipline: 18 PNGs, 3,274,399 bytes total
(3.1 MiB) tracked in `totalBytes`, hard cap 12 MiB; no auto compression loss.

## Tolerance rules

- Global pixel threshold 25% per channel mean; per-scene documented mean
  limit (26.5%–55%) reflects real cross-renderer gaps (editor chrome/panel
  framing, tone mapping, software GL) and is recorded in the manifest with
  fa/en notes rather than hidden.
- **Text/RTL regions are stricter:** default text region mean limit 12% and
  RTL region mean limit 10% (`compare_golden_pngs`); a subtle 20% change in a
  40×20 RTL region passes the global limit but fails `region_needs_review`
  (tested).
- Noise floor: identical second render / committed image max difference
  <= 0.01 (measured 0.0).
- Real parity per scene is in `docs/evidence/stage-50/parity-matrix.json`:
  measured preview-vs-Play mean diff and verdict for every scene, export cell
  linked to its evidence directory, side-by-sides committed as CI artifact
  (`golden-suite-report` from the `material-golden` job).

## Manifest gate and no-auto-bless

`app_shell::golden::verify_golden_manifest` checks version, non-empty
`approvedBy`, required scene ids, every preview/play/export file exists,
byte size and SHA-256 match, fa+en and weak+ultra coverage, total bytes recap
and 12 MiB cap. CI runs `stage50_tests` on every change; any changed golden
image without a manifest update fails the hash check. CI **never** auto-blesses
goldens: `scripts/update-goldens.sh` refuses unless `GOLDEN_APPROVED=1` and
`GOLDEN_APPROVER` are set by a human and the approval commit records
`Golden-Approved: <name>` (tested). Golden manifest approval is explicitly
recorded as Amin's slice approval plus approval-commit policy; later updates
require a new approval commit.

## Diff tooling and failure bundle

`compare_golden_pngs` wraps the shared parity sampler (160×90 perceptual
comparison), adds region checks, fa/en summaries and verdicts
(`within_documented_parity` / `needs_review` / `region_needs_review`).
`write_failure_bundle` writes side-by-side PNG, diff heatmap PNG and a JSON
report with fa/en summary. Seeded regression demo:
`docs/evidence/stage-50/failure-demo/` (inverted lighting on materials golden
→ mean 52.0% > limit 51.0%, 77.5% over threshold, verdict `needs_review`).
Also fixed the parity endpoint meanLimit handling so percent values (e.g. 64)
are converted to 0.64 fraction; earlier stage-44/45 reports showed the limit
scaled by 100 in summary text while their script enforced the percent value.

## CI gate

- Rust core job runs `stage50_tests` (manifest hashes/sizes/coverage/storage,
  noise floor, seeded visual break caught with bundle, text/RTL stricter,
  approval-gated update script).
- `material-golden` job uploads `golden-suite-report` artifact with manifest,
  parity matrix and failure-demo images (also uploaded on every run; failures
  in tests block the job).

## Honest gaps

Golden preview/Play pairs come from real runs of different screens (maker
panel vs gameplay view, different camera framing), so several mean limits are
large (up to 55%) and documented per scene with fa/en notes. They freeze
visual truth and catch regressions/breaks, not pixel-identical engine parity;
true clean-camera parity is measured in stage 44/45 golden render reports and
`docs/PREVIEW-PARITY.md`. Export column uses real exported build evidence
linked per scene (stage 39 launch capture for slice_core; export logs/artifacts
in each stage directory) rather than a separate exported-image screenshot for
every scene; only slice_core has a rendered export golden image. Goldens reuse
committed real artifacts from earlier stages to avoid duplicating megabytes.
