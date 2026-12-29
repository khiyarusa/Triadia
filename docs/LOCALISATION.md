# LOCALISATION.md — dialogue graph editor and fa/en localisation (stage 35)

Stage 35 builds on the stage-24 adventure dialogue IR and stage-17 string
table so that every user-visible string in maker and exported game has fa/en
text with RTL-correct rendering.

## Dialogue IR and graph editor

`Project.adventure.dialogues` (`DialogueTree`/`DialogueLine`/`DialogueChoice`)
is the dialogue IR: lines with fa/en speaker and text, portrait/voice asset
ids, voice stub, text speed, camera/timeline hooks, conditions
(`DialogueCondition { variable, op, value }`), effects (`StoryEffect`), next
line or choices, ending flag. Conditions/effects use the same variable/op/
effect vocabulary as the shared gameplay IR (`Project.state_ui.variables`,
items and quests), so the stage-42 visual scripting graph can consume the
same structures later.

`ir::localisation::dialogue_graph_view` exposes nodes/edges/unreachable flags.
The `Language` / «زبان» panel (fa RTL + en LTR) renders an SVG dialogue graph:
clickable line nodes, next/choice edges, start/ending/unreachable markers,
line editor (speaker fa/en, text fa/en, portrait asset, next line, ending),
conditions/effects with variable datalist, choice editor (id, fa/en text,
target, conditions), add/remove line/choice, New dialogue starter, and Apply
dialogue through Command Bus `setAdventureConfig` (Diff/Undo). A live preview
renders the selected line in both `dir="rtl"` and `dir="ltr"` boxes with
choices and live shaping/overflow checks from the Rust core.

## String table and missing report

`Project.strings` (`fa`/`en` maps) is the UI/game string table. The panel
edits key/fa/en rows, adds/removes keys, flags empty sides and saves through
one Command Bus transaction (`setStrings` for fa and en, Undo-able). Missing
translations are reported for every exported entry: UI strings
(`strings.<key>`), dialogue tree names, speaker/text/choice strings, quest
name/description/stage/objective, item name/description and NPC prompts.
`validate_localisation` emits `LOC_MISSING_TRANSLATION` warnings.

## Shaping checks (RTL)

`ir::localisation::analyze_shaping(text, locale)` checks stored logical
Unicode text before Vazirmatn shaping (bundled `ui/public/fonts/Vazirmatn-*`
OFL-1.1, licence recorded in SOURCES.md/pins):
- `SHAPING_PRESENTATION_FORM` (error): pre-shaped Arabic presentation forms
  U+FB50–FDFF / U+FE70–FEFF must not be stored; the font shapes logical letters.
- `SHAPING_ZWNJ` (error): ZWNJ (U+200C) must sit between two Arabic-script
  letters (not at edges/spaces).
- `SHAPING_NO_FA_LETTERS`, `SHAPING_FA_DIGITS`, `SHAPING_EN_DIGITS`,
  `SHAPING_BIDI_CONTROLS`, `SHAPING_MIXED_RUNS` (warnings) for wrong script,
  ASCII digits in fa, Persian digits in en, bidi controls, mixed runs.
- `SHAPING_OK` when no error; report includes baseDirection rtl/ltr and counts.
`validate_localisation` turns errors into `LOC_SHAPING_ERROR`.

## Overflow detection

`check_overflow(text, BoxSpec)` estimates wrapped lines with deterministic
character widths (Arabic 1.0, Latin 0.55–0.68) and flags oversized words,
`maxLines` overflow and optional `maxChars`. Defaults: dialogue box 42 chars ×
3 lines, choice 26 × 2, UI string 28 × 2 (max 90). Endpoint `POST
/api/projects/:id/localisation/check` accepts text/locale/widthChars/maxLines/
maxChars; validation emits `LOC_OVERFLOW` warnings. Long translations in
small boxes are caught before export.

## Translation files (CSV/JSON)

`export_translations` produces entries `{ key, fa, en, source }` for all user
strings; `export_translations_csv` (header `key,fa,en,source`, RFC-4180
quoting for commas/quotes/newlines) and `export_translations_json`
(`triadia-translations-v1`). `GET /api/projects/:id/translations/export?format=`
downloads them. `POST /api/projects/:id/translations/import` parses CSV/JSON
(strict column count, duplicate-key rejection, unknown-key bilingual error
`LOC_IMPORT_INVALID`, parse errors 422 `LOC_PARSE`) and applies one Command
Bus transaction `importTranslations` updating both string table and adventure
text; inverse `restoreTranslationsSnapshot` restores strings + adventure
exactly (Undo). Round-trip export → import is hash identity.

## Godot resources

When adventure dialogues exist, codegen emits `scripts/dialogue_graph.gd`
(`TriadiaDialogueGraph extends Resource` with tree id, fa/en names, start
line, lines JSON, conditions JSON) and `dialogues/<treeId>.tres` per tree.
`mapping.json.localisation` records format, locales, default fa, dialogue
resources, string counts, missing count and box defaults. The adventure
runtime renders dialogue with bundled Vazirmatn and `LAYOUT_DIRECTION_RTL` in
fa and LTR in en; `--adventure-test=1` verifies dialogue/quest/inventory/save/
RTL headlessly. Codegen tests load the `.tres` resources in Godot 4.8
headless and assert fa/en lines plus locale metadata.
