# GALLERY.md — onboarding and sample gallery (stage 52)

## Onboarding flow

Local-only, skippable and resumable: `ir::gallery::onboarding_steps()` defines
six plain-language fa/en steps (open a fresh game, place an object, give it a
behaviour, check preview, press Play, export a build) with practical tips and
action targets. State (`OnboardingState` version 1: skipped, stepIndex,
completed ids) is stored only in browser `localStorage` under
`triadia.onboarding.v1`; no account, no telemetry, no server profile.
`complete_onboarding_step` validates ids and advances to the next unfinished
step; `onboarding_progress` returns 0..1; `parse_onboarding_state` safely
resets corrupt/unknown versions and preserves resume identity for valid JSON
(proptest random action sequences). The UI (`OnboardingGallery.svelte`) shows
progress bar/step list/current tip, Mark done, Skip guide, Resume guide, Start
over, and a note that the maker works normally without the guide.

## Sample gallery

Five complete sample mini-games built by the maker's own Rust template
builders, all procedural with no third-party assets; licence and source are
recorded in `project.meta.creatorCorner` (`sampleLicence` = "procedural
(Triadia built-in, no third-party assets)", `sampleSource` = "Triadia built-in
template builder") and preserved on remix:

| id | Title fa/en | Teaches | Template builder |
|---|---|---|---|
| puzzle_coins | معمای سکه‌ها / Coin puzzle | visual graph and goals | slice + graph/score goal scene |
| platformer_hop | پلتفرمر پرشی / Platformer hop | platformer physics and camera | platformer level-pack |
| racer_circuit | پیست مسابقه / Racer circuit | vehicles, laps, speed | racing circuit |
| story_village | داستان دهکده / Village story | dialogue, quests, RTL | adventure village |
| weather_lake | دریاچهٔ طوفانی / Stormy lake | water, weather, day-night | slice + stage45/47/48 presets |

Each sample has fa/en title, description, teaches line, weak-preset note and
licence line shown in the gallery UI. Remix posts `/api/gallery/remix`
(`sampleId`, `nameFa`, `nameEn`): Rust builds a fresh project with a new id,
saves it through the project store and opens it in the editor; the original
sample is unaffected and licence/source metadata remains intact.

## API and UI

- `GET /api/onboarding` → onboarding steps/version/storage note + gallery
  samples with licences/sources/weak notes + bilingual licence note.
- `POST /api/gallery/remix` → 201 `{project, sampleId}` or 404
  `SAMPLE_NOT_FOUND` with fa/en.
- `OnboardingGallery.svelte` integrated in the home screen below recent
  projects/new game, fa RTL/en LTR, all copy under `onboard.*`/`gallery.*`
  in i18n; narrow screens collapse to one column.

## Testing and weak-preset checks

`ir/tests/gallery_tests.rs` (4): onboarding resume/skip/progress/local-only and
corrupt fallback, all 5 samples build + validate + save/load identity + run on
weak preset with bot suite, report fa/en licences, onboarding random-action
proptest resume identity. `codegen/tests/stage52_tests.rs` (2): all sample
projects generate deterministically on weak preset; platformer sample imports
and opens in real headless Godot without script errors. `app-shell/tests/
stage52_tests.rs` (1): HTTP onboarding + remix all 5 samples preserving
licence metadata + unknown sample 404. Samples are also covered by the stage50
golden manifest core scene and stage49 bot suite templates.

## Honest limits

Onboarding completion is detected by explicit "Mark done" (plus tips/actions)
rather than automatic flow telemetry, by design (local completion only, no
analytics). Gallery samples are compact, procedural demo games built from
existing templates, not full commercial levels; their weak-preset notes are
verified by validation/bot/codegen tests and existing stage 37 profiler data,
not by a fresh physical-device benchmark in this stage.
