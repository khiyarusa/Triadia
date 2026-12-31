# CREDITS.md — creator corner, credits and licence report (stage 53)

## Creator corner (Amin-approved content policy)

`ir::credits::creator_corner()` holds the discreet creator corner shown in the
home footer/modal and Credits panel: name **Amin**, tentative product
**Triadia** (no suffix), short fa/en bio ("3D game maker that stays light on
weak computers and supports Persian and English from day one"). Links list is
empty and carries the explicit note that links are added only after Amin
approves them — no invented biography, logos, awards or guessed URLs.

## Automatic credits and licence report

`build_credits_report(project)` generates `CreditsReport` from the project's
own asset records + pinned tool notices:

- Per asset: id, kind, source URL, licence, SHA-256, author, attribution flag
  and fa/en obligation text. Missing/unknown licence (`UNKNOWN`/`NOASSERTION`),
  empty source or short hash produce `missing_licence` and `ok:false`;
  `validate_credits` returns bilingual `CREDITS_MISSING_LICENCE` so export
  obligations are surfaced before export, not after.
- Attribution-required licences (CC-BY etc.) create fa/en obligations
  (`obligationsFa/En`) shown in the Credits panel before export and printed in
  CREDITS.txt/CREDITS.html.
- `credits_text(report, fa/en)` human-readable credits; `credits_report_json`
  machine-readable stable JSON; `credits_diff(old,new)` reports exact
  added/removed/changed asset ids (property-tested against installed set).
- Pinned tool notices (`tool_notices`): Godot Engine 4.8-stable (MIT),
  Three.js 0.188.0 (MIT), Vazirmatn 33.003 (OFL-1.1), Svelte 5.63.0 (MIT),
  Rust workspace crates (locked, licences in LICENSES.md). `third_party_notices`
  generates the maker's own third-party notices bundle (also mirrored to
  `docs/THIRD-PARTY-NOTICES.md`).
- `credits_html(report)` produces a self-contained fa/en RTL-correct credits
  screen template (Persian card dir=rtl lang=fa + English card dir=ltr
  lang=en, creator, assets/obligations, tools, licence badges, Vazirmatn
  fallback, dark styling). Export writes it as `CREDITS.html` alongside
  `CREDITS.txt`, README-fa/en, LICENCE-REPORT.txt and licence-report.json;
  real Linux export evidence captured from the exported folder.

## API and UI

`GET /api/projects/{id}/credits` returns report, textFa/En, html,
creatorCorner, tools, thirdPartyNotices, licenceReportJson and project hash
(read-only, no project mutation). `CreditsPanel.svelte` (fa RTL / en LTR,
i18n `credits.*`): creator corner card, tabs Credits (assets + tools),
Licence report (human-readable text), Third-party notices; obligations box
before export; missing-record warning; rail tab "Credits" / «اعتبارنامه‌ها».
Existing home/editor creator modal already shows the same approved text.

## Tests and evidence

`ir/tests/credits_tests.rs` (3): creator corner/tools/empty report/CC0+CC-BY
obligations/missing licence error/fa/en text+HTML RTL-LTR/JSON roundtrip/
notices; proptest random install-remove report equals installed asset set;
proptest report diff additions/removals exact. `app-shell/tests/stage53_tests`
(1): real HTTP credits report/tools/html RTL+LTR/notices/json. Evidence:
`docs/evidence/stage-53/` (UI screenshots weak/ultra fa/en, licence report +
notices tabs, real Linux export `CREDITS.html` copy + screenshot from exported
folder + export-credits.log with artifact sha256/bytes). No new pin/dependency
added; licence/pin scans green.

## Honest limits

Creator corner content is limited to Amin-approved factual text; no external
links, photos or social handles are invented. Credits screen is delivered as
generated `CREDITS.html` + `CREDITS.txt` inside the export folder (opens in a
browser/readme) rather than an in-engine Godot menu scene; adding a menu
scene later requires updating codegen goldens with approval. Tool notices are
maintained constants verified against SOURCES.md/pins by the stage licence
and pin checks, not parsed from the network at build time.
