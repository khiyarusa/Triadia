# Stage 16 evidence — Persian sentence builder

Real artifact: Rust `app-shell` at `127.0.0.1:43120` (data dir
`/tmp/opencode/triadia-s16`), slice project, Svelte UI in headless Chromium
(SwiftShader). All timings on the weak host (2 vCPU / ~1.9 GB).

## What shipped

- `crates/ir/src/sentences.rs`: 13 sentence templates (10 mirroring card
  starter recipes 1:1 + sound/animation/variable slot templates) with typed
  slots (entity_ref, number min/max, text, bool, enum, sound, animation,
  variable), placeholder-driven card templates, deterministic
  `build_sentence_behavior`, `extract_sentence`/`analyze_behavior` projection,
  `sync_behavior_sentences`, fa/en `render_sentence` with Persian digits
  toggle/units, fuzzy ZWNJ/Arabic-variant-insensitive `search_sentence_templates`,
  bilingual slot validation errors.
- Commands `insertSentence` / `setSentence` with stable ids, agent Broad
  confirmation and exact inverses; internal `restoreBehaviorExact` so
  granular card-edit inverses restore sentence text byte-exactly; all
  granular card commands sync sentence fa/en (bidirectional cards ↔ sentence ↔
  IR).
- Server `GET /api/sentences/catalogue`, `/api/sentences/search?q=`,
  `GET /api/projects/:id/sentences`, `POST /api/projects/:id/sentences/preview`;
  agent tools `sentences_list_templates`, `sentences_search`,
  `sentences_compose`.
- New Sentence rail panel fa/en: 3-step onboarding card + one-click coin
  start, fuzzy search, template cards, searchable entity/sound pickers,
  clamped number inputs with localized units, fa digits toggle, live fa/en
  sentence previews, side-by-side same-IR card stack preview, existing-sentence
  load/edit, 44 px touch targets, native keyboard flow.
- Docs: `docs/SENTENCES.md`.

## Real artifact results

- UI flow (`ui-flow.log`): 13 templates / 10 recipe mirrors; panel fa/en;
  onboarding button selected `collect_coin`; UI fuzzy search «سکه» returned
  matching templates; slot pickers set target Star 2 + amount 10 → live
  Persian `امتیازش ۱۰` and English `add 10`; same-IR card preview showed
  `on_area_enter` + `collect_self`; fa-digits toggle switched ۱۰→10; saved
  sentence entered IR as behavior cards (`collect_self value=10`, sentence
  fa/en with ۱۰/10); existing sentence loaded back; card-side edit in
  Behaviors changed value 10→7 and the IR sentence updated to ۷/7; Sentence
  panel reflected the card edit live; UI undo restored exact hash and
  amount=10; invalid slot (99999) rejected by server 400 `SLOT_RANGE` bilingual
  hash unchanged; console errors none.
- Agent path (`agent-path.log`): sentence preview Diff fa/en (added behavior
  summary includes readable sentence); unconfirmed `sentences_compose` 409
  bilingual hash unchanged; confirmed actor agent cost 10 audit with readable
  fa/en sentence; undo exact; `setSentence` preview/confirmed agent
  cost 10 updated amount to 5 and sentence ۵; undo exact; audit log visible.
- Round-trip tests (`roundtrip-tests.log`): IR sentences 7/7 (catalogue/
  recipes/slots, every template round-trips slots→sentence→cards→behavior
  byte-identically + canonical save/load, default cards mirror recipes,
  typed slot errors bilingual, localized digits/units, fuzzy Persian search,
  proptest random slots/search never panic) and codegen stage16 2/2
  (sentence-side vs card-side edits compile to the identical GDScript hash and
  tree; all templates deterministic).
- Catalogue snapshot `sentences.json`; timings `performance.log`: catalogue
  35.5 ms, fuzzy search 11.6–19.3 ms on weak host (negligible UI cost).
- Screenshots: `sentences-panel-fa/en`, `sentences-collect-fa`,
  `sentences-search-fa`, `sentences-live-fa/en`, `sentences-saved-fa`,
  `sentences-existing-fa`, `sentences-card-edit-sync-fa`,
  `sentences-synced-fa`, `sentences-undo-fa`, `sentences-agent-audit-fa/en`;
  copies in `screenshots/stage-16-*.png`.

## Known gaps

- Sentence authoring is slot/form based by design (no free-text Persian NLP
  parser), matching the stage pitfall guidance; the 13-template library covers
  the starter recipe set plus sound/animation/variable demos.
- Variable picker suggests known/existing variable names; full variable
  definitions and watchers arrive in stage 17.
- Sentence preview uses node names from IR (single `name` field); fully
  localized entity display names can be layered when localisation keys grow.
