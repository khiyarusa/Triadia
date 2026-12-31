# UI-POLISH.md — UI polish: lively, spacious, beginner-first (stage 57)

## Visual and motion pass

- Canvas-first layout: editor work area dominates, rails stay narrow (right
  rail 48 px, top bar 46 px), right drawer reduced from 320 px to
  `min(284px, 31vw)` max 300 px and left drawer to `min(248px, 26vw)`
  (overlay so canvas keeps full stage width). Measured on real running UI:
  canvas share of editor 92.5%/89.4% at 1280×720, 90.6%/90.1% at 1024×768,
  88.0%/87.3% at 800×600; drawer 284 px (22.2%–27.7%) and 248 px (31.0% at
  800); top bar 46 px; no horizontal overflow at any tested size.
- Lively but purposeful motion added in `app.css`: home hero/cards rise-in
  (`@keyframes tria-rise`, 0.5 s, subtle 8 px, staggered), button/card hover
  lift + press scale, drawer slide/fade (`@keyframes drawer-in`), rounded tab
  buttons, selection highlight. All non-essential animation is disabled under
  `@media (prefers-reduced-motion: reduce)` (verified computed
  `animationName=none`, `transitionDuration=0s` on home h1). No animation
  blocks input or runs on the canvas render loop.
- Home layout audited at 1280×720, 1024×768, 800×600, 390×844: no horizontal
  overflow, hero visible, two main cards, onboarding/gallery collapse to one
  column under 900/620 px.
- Loading/empty/error states: existing loading text, empty recent-projects
  text, toast errors, project panel recovery/empty states already designed in
  earlier stages; polished motion highlights them without new clutter.

## Copy pass fa/en

Audited user-visible strings in `ui/src/lib/i18n.svelte.ts` (44 files total
checked by svelte-check 0 errors): removed/checked filler claims; no
Lorem/placeholder/coming-soon/AI-generated/TODO strings
(`ui/src/lib/polish.test.ts` asserts parity, banned filler phrases and
maximum string lengths 520 en / 560 fa so nothing overflows panels). Persian
copy is natural conversational Persian consistent with earlier stages; RTL
screenshots reviewed for all final screens. Brand stays "Triadia" with
tentative-name note, no suffix.

## Icon/illustration licences

Rail/tab glyphs and small UI icons are Unicode symbols/emoji rendered by the
system/Vazirmatn fonts; no third-party icon font, SVG download or illustration
asset is bundled. Therefore no extra icon licence/hash record is added;
Vazirmatn remains OFL-1.1 in `SOURCES.md`/`docs/THIRD-PARTY-NOTICES.md`.
Generated gallery/credit visuals remain procedural (documented stage 52/53).
Per-stage authored swatches/spheres use Rust parameters, not fake images.

## Screenshot set and layout audit

`scripts/capture-stage57.mjs` captured 24 real UI screenshots (fa RTL + en LTR):
home full page, materials, environment, physics, graph, code, accessibility,
credits, updates, test matrix, security, playtest bots panels at 1280×720
(`screenshots/stage-57-final-*.png`). `layout-audit.log` records multi-viewport
home/editor checks and reduced-motion computation; `ui-flow.log` lists frames;
`console.log` 0 errors. Existing Godot Play/export screenshots from stages
44–54 cover exported/Play visuals for final review.

## Tests

`ui/src/lib/polish.test.ts` (2 tests): i18n parity (`missingKeys` empty), no
filler/banned copy, max string lengths; plus existing i18n/schema/viewport
tests total 27 UI tests. Layout/motion audit is executed against the running
UI in `scripts/capture-stage57.mjs` (multi-viewport overflow + reduced motion);
no new Command Bus command (polish is presentation only), Undo-all contract
unchanged. Existing golden/bot/CI suites stay green.

## Honest limits

Visual "beauty" and Persian reading comfort still need Amin's human sign-off
(manual checklist in stage 55); automated checks cover overflow, sizes,
reduced-motion and screenshots only. Motion is CSS-only and intentionally
light; no WebGL/canvas UI animation was added to keep weak systems smooth.
Screenshots at 390×844 cover home only; editor panels were captured at
1280×720 plus earlier stage weak/mobile evidence (touch phone Play). No icon
font/files means no new licence, but icon variety is limited to Unicode
glyphs/emoji.
