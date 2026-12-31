# Stage 52 evidence — onboarding and sample gallery

Real-artifact evidence from moz1 (2026-12-30): running Svelte home UI +
app-shell server + Rust template builders + real headless Godot sample open.

## Logs

- `ui-flow.log` — Playwright home flow fa RTL / en LTR: onboarding guide
  step 1 of 6 (0%), gallery 5 samples with licence line «مجوز: procedural
  (Triadia built-in, no third-party assets)»; complete step → progress «قدم ۲
  از ۶ · ۱۷%», reload resumes exact step `place_object` with stored local
  state containing no `telemetry`; Skip guide shows skipped note fa/en;
  Resume button returns to `place_object`; Start over resets; Remix
  `platformer_hop` opens real editor project `proj-85071fd1` with canvas and
  Persian title; 0 console errors.
- `home-onboarding-gallery-{fa,en}.png` — full-page home screenshots
  onboarding + gallery fa/en (`screenshots/stage-52-*`, 6 images incl.
  skipped fa/en and remixed platformer editor fa/en).
- Gallery/onboarding API proven in app-shell `stage52_tests` (GET onboarding
  steps 6/gallery 5/licence text; remix all 5 samples 201 with new project ids
  and preserved procedural licence metadata; unknown sample 404; projects list
  shows 5 remixed samples).
- `tests.log` — full `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace
  --all-targets -- --test-threads=1` green incl. IR `gallery_tests` 4
  (onboarding resume/skip/progress/local-only/corrupt fallback, 5 samples
  build+validate+save-load+weak bot suite, fa/en licences, random-action
  onboarding resume proptest), Codegen `stage52_tests` 2 (all 5 samples
  deterministic weak generation; platformer sample opens in real headless
  Godot fa), app-shell `stage52_tests` 1 (HTTP onboarding/remix/404); all
  stage 51 and prior suites green.
- `stage51-focused-tests.log` — IR `security_tests` 6, Command Bus
  `stage51_tests` 2, app-shell `stage51_tests` 1 logs from targeted run.
- `ui-check.log` (0 errors), `ui-test.log` 26/26, `ui-build.log` OK,
  `licence.log` 121 crates / 96 npm + pins OK (no new pin/dep; samples
  procedural with no external assets).
- Docs: `docs/GALLERY.md`; i18n keys `onboard.*`/`gallery.*` fa/en parity
  (UI test `missingKeys` / check passes).

## Notes

- Onboarding completion is explicit local state in localStorage only, no
  telemetry/account/server; corrupt/old state resets safely.
- Every sample is built by maker Rust template builders with licence/source
  recorded in project meta and shown in gallery; remix preserves them.
- Weak-preset sample checks: validation + deterministic codegen + bot suite +
  real headless Godot open; no physical device benchmark claimed here.
