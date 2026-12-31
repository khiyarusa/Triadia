# Stage 57 evidence — UI polish (lively, spacious, beginner-first)

## Artifacts

- `layout-audit.log` — real running UI multi-viewport checks:
  home 1280×720/1024×768/800×600/390×844 overflowX=false heroVisible=true
  cards=2; editor canvas share width/height 92.5%/89.4% (1280), 90.6%/90.1%
  (1024), 88.0%/87.3% (800), drawer 284px (22.2%–27.7%) → 248px (31.0%),
  topbar 46px, overflowX=false; reduced-motion home h1 animationName=none
  transitionDuration=0s.
- `ui-flow.log` — 24 real UI screenshots captured fa RTL/en LTR at 1280×720:
  home full page + materials/environment/physics/graph/code/accessibility/
  credits/updates/matrix/security/bots panels; console errors 0.
- `screenshots/stage-57-final-*.png` (24) — final screenshot set for visual
  review fa/en; plus earlier stage Play/export screenshots for Amin.
- `ui-check.log` (0 errors, 190 warnings), `ui-test.log` (27/27 incl
  `polish.test.ts` parity/no filler/max string length), `ui-build.log` OK,
  `licence.log` 121 crates / 96 npm + pins OK (no new icon/dep).
- Docs `docs/UI-POLISH.md`; CSS polish in `ui/src/app.css` and narrow drawers
  in `Editor.svelte`; `ui/src/lib/polish.test.ts`.

## Notes

- Copy audit: fa/en parity, natural phrasing, no filler/placeholder claims,
  lengths capped to avoid overflow; brand Triadia tentative no suffix.
- Icons are Unicode glyphs/emoji from system/Vazirmatn fonts, no downloaded
  icon assets, licences recorded honestly.
- Manual beauty/Persian reading sign-off remains for Amin (stage 55 checklist);
  automated layout/reduced-motion checks pass with 0 console errors.
