# SENTENCES.md — Persian/English sentence builder

Stage 16. Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. One stack, two views

Every sentence template compiles 1:1 to a behavior card stack stored in the
single IR (`BehaviorDef.cards`). There is no sentence-only logic: filling the
slots produces real `CardDef`s with parameters from the typed slots, and the
card compiler (`scripts/card_stacks.gd`) is the same one used by the card
editor and agent. The sentence fields `BehaviorDef.sentenceFa/sentenceEn` are
recomputed from matching templates whenever cards are edited through the
Command Bus (`ir::sentences::sync_behavior_sentences`), so:

- Editing sentence slots (`setSentence` / `insertSentence`) updates cards and
  `sentenceFa/sentenceEn`.
- Editing a card parameter (card editor `updateCard`, add/remove/reorder/
  enable) updates the sentence text in IR (and Diff/Undo restores exact
  pre-state because granular inverses use the internal exact-restore command).
- Projection detects the template from the ordered card types/params and
  extracts typed slots (`extract_sentence`); custom card stacks remain custom
  and show their existing sentence fields.
- Round-trip invariant: `slots -> sentence -> build(extract(behavior))` with
  the same seed is byte-identical; sentence-built vs card-edited IR compile to
  the identical deterministic GDScript hash (tested in codegen stage 16).

`ir::sentences::sentence_templates()` is the Rust source of truth; the API and
UI read it from `/api/sentences/catalogue`.

## 2. Template catalogue (13)

Ten templates mirror the stage-15 starter recipes 1:1; three extra templates
exercise sound/animation/variable slots. All have human Persian patterns
first, with English mirroring meaning rather than word order.

| Template ID | Mirrors recipe | Slots | Cards compiled |
|---|---|---|---|
| `collect_coin` | `collect_coin` | `who` entity · `amount` number (score) | `on_area_enter` → `collect_self` |
| `goal_win` | `goal_win` | `who` entity | `on_area_enter` → `win_game` |
| `jump_pad` | `jump_pad` | `who` entity · `power` number (m/s) | `on_area_enter` → `launch_player` |
| `damage_hazard` | `damage_hazard` | `who` entity · `amount` number (health) | `on_area_enter` → `damage_player` → `respawn_player` |
| `heal_zone` | `heal_zone` | `who` entity · `seconds` number · `below` number · `amount` number | `on_timer` → `health_below` → `heal_player` |
| `patrol_enemy` | `patrol_enemy` | `who` entity · `travel_x` number (metres) · `speed` number (m/s) | `on_start` → `patrol_entity` |
| `timer_door` | `timer_door` | `who` entity · `seconds` number | `on_timer` → `open_door` |
| `switch_toggle` | `switch_toggle` | `who` entity · `message_fa` text · `message_en` text · `seconds` number | `on_area_enter` → `toggle_switch` → `show_dialogue` |
| `dialogue_intro` | `dialogue_intro` | `who` entity · `message_fa` text · `message_en` text · `seconds` number | `on_start` → `show_dialogue` |
| `lose_trap` | `lose_trap` | `who` entity | `on_area_enter` → `lose_game` |
| `collect_with_sound` | — | `who` entity · `sound` sound (audio asset) · `amount` number | `on_area_enter` → `play_sound` → `collect_self` |
| `play_animation_on_start` | — | `who` entity · `animation` animation name | `on_start` → `play_animation` |
| `variable_timer` | — | `who` entity · `seconds` number · `variable` variable · `threshold` number · `delta` number | `on_timer` → `var_cmp` → `add_var` |

Examples (real rendered output):

- fa: «وقتی بازیکن به Star 2 رسید، امتیازش ۱۰ تا زیاد شود و Star 2 برداشته شود.»
- en: `When the player reaches Star 2, add 10 to the score and remove it.`
- fa: «وقتی بازیکن به Star 2 رسید، با قدرت ۱۲ به بالا پرتاب شود.»
- en: `When the player reaches Star 2, launch them upward with power 12.`

## 3. Slot types and pickers

`entity_ref` (scene/prefab entity id, searchable entity picker), `number`
(min/max/step, clamped selectable range), `text`, `bool`, `enum` (options),
`sound` (project audio assets only), `animation` (name with datalist),
`variable` (ASCII identifier, datalist of existing variables/known names).
Invalid combinations are impossible to pick in the UI (selects only list real
entities/audio options; numbers clamp to range; empty required slots disable
save with fa/en toast) and the Rust builder enforces the same rules with
`SLOT_MISSING`, `SLOT_TYPE`, `SLOT_RANGE`, `SLOT_ENTITY_NOT_FOUND`,
`SLOT_SOUND_REQUIRED`, `SLOT_SOUND_NOT_FOUND`, `SLOT_VARIABLE` in fa/en.

## 4. Persian grammar and typography

- Patterns are authored in plain, human Persian with correct ZWNJ (e.g.
  `جمع‌کردن`, `نمی‌شود`) and space-joined words; no machine translation.
- Verb agreement follows Persian subject order: «وقتی بازیکن به … رسید، … شود»
  with singular verbs matching «بازیکن»; English patterns use natural English
  word order (`When the player reaches …`).
- Numbers render with Persian digits in Persian (`۱۰`, `۱۲`) and Latin digits
  in English; the UI has an explicit **Persian digits in preview** toggle
  (`faDigits` in API) without changing stored IR values (slots stay numeric).
- Units are localized in patterns: «ثانیه» / `seconds`, «متر» / `metres`,
  «متر بر ثانیه» / `m/s`, «جان» / `health`, «امتیاز» / `points`.
- `{slot}` tokens are the only interpolation; free-text NLP parsing is not
  promised — users fill slots with typed pickers.

## 5. Fuzzy Persian search

`ir::sentences::search_sentence_templates(query)` normalizes Persian/Arabic
variants (`ي`/`ى`→`ی`, `ك`→`ک`, `ة`→`ه`, `أ/إ/آ`→`ا`), strips ZWNJ/ZWJ/bidi
markers/tatweel (`\u0640`) and diacritics, lowercases, and matches tokens by
substring or in-order character subsequence, boosting name/keyword hits.
`GET /api/sentences/search?q=` returns ranked templates; «سکه»، «ســکه»،
«جمعکردن»، «جمع کردن»، «صدا»، «انیمیشن»، «در» find the expected templates
(ZWNJ/tatweel-insensitive).

## 6. Commands, API and agent tools

- `insertSentence { templateId, slots, seed? }` — builds cards+sentence with
  stable behavior/card ids; inverse removes the stack.
- `setSentence { behaviorId, templateId, slots }` — rewrites an existing
  stack's cards/target/sentence preserving behavior id; inverse exact restore.
- Internal `restoreBehaviorExact` (rejected from users/agents) powers granular
  card inverses so sentence text restores byte-exactly on Undo.

API: `GET /api/sentences/catalogue`, `GET /api/sentences/search?q=`,
`GET /api/projects/:id/sentences` (per-stack analysis/projection),
`POST /api/projects/:id/sentences/preview` (live fa/en rendering).
Agent tools: `sentences_list_templates` (2, none), `sentences_search` (2,
none), `sentences_compose` (10, Broad — agent insertSentence/setSentence need
explicit confirmation; Diff shows the readable sentence; audit + Undo exact).

## 7. UI and accessibility

New **Sentences / جمله‌ساز** rail tab (`ui/src/components/SentencePanel.svelte`):
persian-first onboarding card with three steps and a one-click «با جملهٔ سکه
شروع کن», fuzzy search box, template cards, typed slot pickers (searchable
entities and sounds, number inputs with min/max and localized units, fa digits
toggle), large live Persian and English sentence previews, and a side-by-side
**same logic as cards** IR stack preview with parameters. Existing sentence-
built stacks are listed and load back into the builder for editing. Controls
have ≥44 px touch targets, native tab/enter keyboard flow, visible focus and
aria labels; all new strings exist in fa and en (i18n parity test). Changing
slots updates the preview live; saving goes through the Command Bus with
Diff/Undo; editing cards in the Behaviors tab updates the sentence live
(bidirectional sync).

## 8. Evidence (stage 16)

`docs/evidence/stage-16/README.md`: real UI fa/en screenshots (panel, collect
template, fuzzy search, live preview, saved, existing, card-edit sync, undo,
audit), `roundtrip-tests.log` (7 IR tests + 2 codegen tests), `sentences.json`
catalogue, timings on the weak host (`performance.log`: catalogue 35.5 ms,
search ~12–19 ms) and agent preview/confirmation/audit/undo log.
