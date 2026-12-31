# Stage 53 evidence — creator corner, credits and licence report

## Artifacts

- `ui-flow.log` — real Playwright UI Credits panel fa RTL / en LTR weak (۱۱
  FPS chip) and ultra: ok=true, 5 pinned tools, creator corner approved text,
  licence report tab fa/en, third-party notices tab, 0 console errors.
- `credits-api.log` — GET `/api/projects/{pid}/credits` 200 ok=true creator=Amin
  assets=0 tools=5 links=0 htmlBytes=1969 textFaBytes=449
  noticesHasGodot=true htmlRtl=true htmlLtr=true (read-only).
- `export-credits.log` — real Linux export artifact `build.x86_64`
  76,011,168 bytes sha256 `8770decfde55…` unsigned; `CREDITS.html` exists 1969
  bytes inside exported folder faRtl=true enLtr=true godotMit=true vazir=true
  creatorAmin=true.
- `CREDITS.html` — copy of the real exported credits screen template (fa RTL +
  en LTR cards, creator, tools, licence badges).
- `screenshots/stage-53-*.png` (8): credits-panel-weak-fa/en,
  credits-licence-report-fa/en, credits-notices-fa, credits-panel-ultra-fa/en,
  credits-export-html (full-page screenshot of real exported CREDITS.html).
- Focused tests: `ir-focused-tests.log` (credits_tests 3 incl install/remove +
  diff proptests), `app-shell-focused-tests.log` (HTTP credits report).
- `ui-check.log` (0 errors, 183 warnings), `ui-test.log` 26/26, `ui-build.log`
  OK, `licence.log` 121 crates / 96 npm + pins OK (no new pin/dep).
- Docs: `docs/CREDITS.md`, `docs/THIRD-PARTY-NOTICES.md`.

## Notes

- Credits/licence report generated from project asset records and pinned tool
  notices; missing/unknown licence/source/hash returns CREDITS_MISSING_LICENCE
  before export; CC-BY obligations shown before export and in credits.
- No invented creator details/links (links list empty with Amin-approval note).
- Honest gap: exported credits screen is `CREDITS.html` + `CREDITS.txt` in the
  export folder, not a Godot menu scene (avoided unapproved codegen golden
  churn); docs state this explicitly.
