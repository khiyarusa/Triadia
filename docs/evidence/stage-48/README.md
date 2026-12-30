# Stage 48 evidence — accessibility

Real-artifact evidence from moz1 (2026-12-30): running Svelte UI + app-shell
HTTP server + real Godot 4.8 Play (Xvfb OpenGL3 llvmpipe) + real Linux export.

## Logs

- `ui-flow.log` — Playwright UI flow project `proj-5b5a3112` fa RTL / en LTR:
  Accessibility panel 4 presets, 7 checker rows, contrast 16.14:1; 160% UI
  scale zoom=1.6 with **horizontalOverflow=false**; colour-blind preview
  applies real canvas filter `url("#triadia-a11y-filter-deuteranopia")` +
  diff fa; low-vision preset contrast 21:1, high-contrast class active; remap
  rows 9, jump key J, touch alt jump_button, diff fa/en; cue list fa/en;
  Apply hash `f49b65e75c41→cb465a1b64b2`; Undo restored exact hash; seeded
  low-contrast violation shows translated error fa/en «کنتراست متن روی زمینه
  1.06 …»; weak preset checker 7 rows + FPS chip (۱۱ FPS) and ultra (۱۰ FPS)
  fa/en; console errors 0 (one expected 422 logged).
- `keyboard-walkthrough.log` — keyboard-only Tab walkthrough 18 stops (skip
  back, panel, Play, audit, shortcuts, theme, fa/en, hierarchy, camera views,
  tools) all visible with computed `solid 2px rgb(77, 212, 198)` focus ring;
  no mouse used; screenshot `a11y-keyboard-focus-fa.png`.
- `checker-report.json` — checker report sample: contrast ratio, 7 checker
  rows (label/detail fa/en), subtitle coverage, issues and honest limits note.
- `accessibility-api.log` — GET presets 4/actions 9/checker rows 7/contrast
  16.14/maxFlashHz 3; agent `set_accessibility` unconfirmed 409 tool/cost 8
  hash unchanged, confirmed audit actor=agent tool=set_accessibility cost 8;
  catalogue lists `accessibility_check`.
- `a11y-test.log` — real headless Godot `--a11y-test=1` fa/en exit 0:
  `TRIADIA_A11Y_READY:subtitles=true:filter=deuteranopia…:cues=5`,
  `TRIADIA_A11Y_SUBTITLE:text=[باران می‌بارد]/[Rain falls]:fontSize=24`,
  filter switches off/deuteranopia/protanopia/tritanopia,
  `TRIADIA_A11Y_TEST:subtitles=true:filter=true:remap=true:flash=true:touch=true:
  cues=5:fontSize=24:ok=true`.
- `godot-play-fa.log`, `godot-play-en.log`, `performance.log` — real Godot
  Play write-movie `--a11y-demo=1`: 30 frames 1280×720 10 FPS fa/en exit 0
  zero script/shader errors, subtitle bar shown fa/en, deuteranopia filter
  active (`TRIADIA_A11Y_FILTER:name=deuteranopia:active=true`).
- `export-smoke.log` — real Linux export `build.x86_64` 76,024,392 bytes
  sha256 `0a981e37063f…` unsigned; exported binary headless `--a11y-test=1`
  fa/en exit 0 with READY/SUBTITLE/FILTER/TEST ok=true markers and locale.
- `tests.log` — `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green incl. IR
  `accessibility_tests` 5 (presets/contrast/checker/validation, coverage/
  save-load/flash caps, random theme contrast proptest, flash limiter proptest,
  remap fuzz no-unbound-without-warning), Command Bus `stage48_tests` 2 (incl
  undo-all proptest), Codegen `stage48_tests` 2 (determinism/mapping, real
  headless Godot fa/en selftest), app-shell `stage48_tests` 1 (HTTP report/
  preview/422/apply/undo/agent gate).
- `ui-check.log` (0 errors, 175 warnings), `ui-test.log` 26/26, `ui-build.log`
  OK, `licence.log` 121 crates / 96 npm + pins OK (no new pin/dep).

## Screenshots (`screenshots/stage-48-*.png`, 22)

- `a11y-empty-fa.png`, `a11y-empty-en.png` — empty panel fa/en
- `a11y-keyboard-focus-fa.png` — keyboard focus ring
- `a11y-zoom160-fa.png` — 160% UI scale, no horizontal overflow
- `a11y-colorfilter-fa.png`, `a11y-colorfilter-en.png` — colour-blind canvas filter
- `a11y-lowvision-fa.png`, `a11y-lowvision-en.png` — high contrast + large text
- `a11y-remap-fa.png`, `a11y-remap-en.png` — remap + touch alternatives table
- `a11y-subtitles-fa.png`, `a11y-subtitles-en.png` — subtitle cue editor
- `a11y-error-fa.png`, `a11y-error-en.png` — seeded low-contrast violation error
- `a11y-weak-fa.png`, `a11y-weak-en.png` — weak preset + FPS chip
- `a11y-ultra-fa.png`, `a11y-ultra-en.png` — ultra preset
- `a11y-play-fa-1.png`, `a11y-play-fa-2.png`, `a11y-play-en-1.png`,
  `a11y-play-en-2.png` — real Godot Play subtitle bar + colour filter fa/en

## Self-review notes

- All copy fa/en under `a11y.*`; RTL grid collapses under 520 px; cue/remap
  rows stack on narrow screens; 160% scale verified no horizontal overflow.
- Checker flags seeded violations; exported game options work headless and in
  Play/export without the maker.
