# Stage 35 evidence — dialogue graph editor and fa/en localisation

All artefacts come from the running editor/server (`app-shell` + `ui/dist`),
real Command Bus edits/imports/Undo, real Godot 4.8 headless selftests and
real Godot Play frames under Xvfb (`--write-movie`).

## What was built

- **IR localisation module** (`crates/ir/src/localisation.rs`): unified
  translation export/import entries for `Project.strings` UI keys and
  adventure dialogue tree/line/speaker/choice, quest, item and NPC strings;
  `triadia-translations-v1` JSON and RFC-4180 CSV; strict parser (column
  count, duplicate key); missing-translation report; RTL shaping checks
  (Arabic presentation-form error, ZWNJ placement, script/digit/bidi/mixed-run
  warnings, logic-unicode Vazirmatn shaping); wrapped-line overflow estimator
  with box specs; graph view nodes/edges/unreachable; validation emits
  `LOC_MISSING_TRANSLATION`, `LOC_SHAPING_ERROR`, `LOC_OVERFLOW`.
- **Command Bus**: `importTranslations` (one transaction updating string table
  + adventure text, exact inverse `restoreTranslationsSnapshot`, Undo/Redo);
  existing `setStrings` + `setAdventureConfig` edits Undo exact.
- **HTTP API**: `GET /localisation` (report, graphs, variables, string rows
  with shaping/overflow), `POST /localisation/check`, `GET
  /translations/export?format=csv|json`, `POST /translations/import`
  (422 `LOC_PARSE` / bilingual `LOC_IMPORT_INVALID`).
- **UI** (`LocalisationPanel.svelte`, fa RTL + en LTR): SVG dialogue graph
  with clickable line nodes/edges/unreachable markers; line editor (speaker
  fa/en, text fa/en, portrait asset, next/ending, conditions/effects with
  variable datalist, choices with id/text/target/conditions, add/remove line &
  choice, New dialogue starter, Apply dialogue); side-by-side `dir=rtl` /
  `dir=ltr` live preview with shaping/overflow checks; string table rows with
  missing badges/overflow; translation file download links + import textarea
  with missing report.
- **Godot codegen**: `scripts/dialogue_graph.gd` (`TriadiaDialogueGraph
  Resource`) + `dialogues/<treeId>.tres` per dialogue tree and
  `mapping.json.localisation`; Vazirmatn font already bundled to Godot
  (`fonts/Vazirmatn-Regular.ttf`, OFL-1.1 recorded in SOURCES.md).

## Evidence files

- `ui-flow.log`, `console.log`: weak slice fa/en — dialogue graph loaded with
  5 nodes/6 links/0 unreachable (fa RTL); live preview with tiny box flagged
  overflow (51 chars ~4 lines > 3) and shaping OK; edited Persian text + added
  condition, Apply dialogue changed hash `f7b3686a9d66→f1f134210df8`;
  string table rows 10; cleared `game.title` en, saved through Command Bus,
  missing report showed `۱ از ۶۷ strings.game.title en` with 1 missing row and
  API report agrees; UI JSON import `۶۷ مورد بررسی شد، ۱ مورد جا افتاده`,
  `test.greeting` en cleared, missing report has it, choice key
  `dialogue.elder_dialogue.start.choice.help.text`, undo restored hash; API
  CSV and JSON export→import hash identity both true; checks:
  presentation-form ok=false `SHAPING_PRESENTATION_FORM`, good fa ok=true
  dir=rtl arabic=12 overflow=false, long small box overflow=true 7 lines > 1;
  console errors 0.
- `localisation-path.log`: API missing report, export counts (67 entries,
  `triadia-translations-v1`, CSV 68 lines), undo import, roundtrip identity,
  check results.
- `godot-selftest.log` / `godot-selftest-en.log`: real Godot 4.8 headless
  `--adventure-test=1` exit 0 zero errors; fa READY `locale=fa:rtl=true`, en
  READY `locale=en:rtl=false`; dialogue/quest/inventory/save/test done.
- `godot-play-fa.log` / `godot-play-en.log`: real Xvfb Godot OpenGL3
  `--write-movie` 54 frames 1280×720 `--adventure-demo=1`, exit 0 zero
  errors; `ingame-dialogue-{fa,en}.png` + `ingame-overview-{fa,en}.png`.
- `godot-import.log`, `export-smoke.log`: real Linux export 76,071,584 bytes
  exit 0 and exported binary `--adventure-test=1` exit 0 with
  `TRIADIA_ADVENTURE_TEST_DONE`.
- `screenshots/stage-35-*.png` (13 files): `dialogue-editor-{fa,en}`,
  `preview-overflow-{fa,en}`, `dialogue-applied-fa`,
  `missing-report-{fa,en}`, `translation-import-{fa,en}`,
  `ingame-dialogue-{fa,en}`, `ingame-overview-{fa,en}` (copied in evidence).
- `tests.log`: `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green 117 ok result lines 0 failed: IR
  `localisation_tests` export/import CSV+JSON identity incl quoting,
  unknown-key rejection, missing/shaping/overflow/graph, proptest random
  dialogue graphs unreachable match validator + locale switch no gameplay
  change; Command Bus `stage35_tests` import roundtrip/idempotent/unknown key
  rejection/undo/save-load + proptest string/dialogue edits undo exact;
  Codegen `stage35_tests` deterministic dialogue `.tres` resources +
  `mapping.json.localisation` + headless Godot loads resource with fa/en and
  locale metadata; app-shell `stage35_tests` HTTP localisation/report/check/
  export/import identity/modified import missing+overflow/undo/parse 422/
  unknown key; all prior suites green incl golden codegen unchanged.
- `ui-check.log` 0 errors (132 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK.

## Known gaps

- Shaping checks are static logical-Unicode/joining/numeral/bidi heuristics
  in Rust; actual glyph joining and bidi layout are verified visually in the
  UI preview and Godot Play (Vazirmatn), not via a HarfBuzz glyph-run dump.
- Dialogue graph layout is an automatic two-column grid (no drag-to-move
  nodes); graph editor works on `Project.adventure.dialogues` so stage-24
  adventure validation/runtime remain the single dialogue IR.
- Godot dialogue resources expose lines/conditions JSON and metadata; the
  existing adventure runtime still consumes its embedded JSON copy, and the
  `.tres` files are compiled/loaded in headless tests but not yet swapped in
  as the sole runtime source.
- Translation files cover UI strings, dialogue/quest/item/NPC text; voice
  asset metadata and accessibility labels are not translated rows.
- `--adventure-test=1` under headless fa/en both ran the same gameplay script;
  direction is verified by the READY marker and Play frames.
