# 03 — Editor UX: Triadia (tentative name, unconfirmed)

> Near-full-page canvas, narrow bars right + top, VS Code-like.
> Behavior cards + Persian sentence builder primary; limited code
> escape hatch. fa/en, human Persian, no vertical-letter bug.
> Lively/dynamic, spacious, tidy — never small canvas, never mockup.

## 1. Layout law

```
┌──────────────────────────────────────────────────────────────┐
│ Top bar (narrow): project · Play ▶ · Undo/Redo · preset ·   │
│                   export · fa/en · creator corner (discreet) │
├──────────────────────────────────────────────────┬───────────┤
│                                                  │ Right bar │
│          3D CANVAS (near-full-page)              │ (narrow): │
│          Three.js preview, gizmos,               │ tabs:     │
│          agent live activity visible here        │ بساز/     │
│                                                  │ رفتار/    │
│  bottom overlay (collapsible): agent checklist,  │ دارایی/   │
│  sentence builder, warnings — never permanent    │ دستیار    │
│  tall panel stealing canvas                      │           │
└──────────────────────────────────────────────────┴───────────┘
```
- Canvas ≥ ~78% width, ≥ ~86% height at 1280×720; bars narrow, collapsible.
- RTL (fa): bars mirror correctly; canvas gizmo labels remain readable;
  test both fa RTL and en LTR screenshots. Right bar in en = inline-end;
  do not hardcode physical right in a way that breaks fa.
- Resizable bars with min/max; user layout persisted per project.
- Fullscreen canvas mode (hide bars, Esc returns) for inspection/Play preview.
- Small window / split screen: bars become overlay drawers, canvas stays primary.
  Vertical-letter bug regression at minimum width is a release blocker.

## 2. Home / start screen

- Lively, animated, game-like menu (Pixia lesson: loved lively menu),
  but fast on weak PC; animation budget + reduced-motion respect.
- Big actions: «بازی جدید», «ادامه بده» (recent projects with thumbnails),
  templates row (platformer first), «از فایل باز کن».
- Template cards: real screenshot, fa name, difficulty, «بازی کن» preview
  + «با این بساز». No grey placeholder art in slice screenshots.
- Discreet creator corner about Amin: small, bottom corner, opens about card.
- Agent setup entry: «دستیار هوشمند» with honest state (no key = manual
  mode fully works; key setup guided, secure storage, cost explanation).

## 3. Canvas interaction (Three.js preview)

### 3.1 Camera
- Orbit (drag), pan (middle / two-finger / space-drag), zoom (wheel/pinch),
  focus selected (F / double-tap), frame all, preset views (front/top/hero cam).
- Touch: one-finger orbit on empty, tap select, pinch zoom, two-finger pan;
  gizmo handles large enough for finger. Test on Android-sized viewport.
- Camera never clips into ground silently; soft floor + «برگرد به صحنه» rescue.
- Play camera preview toggle: «دید بازیکن» shows exported camera framing.

### 3.2 Selection & gizmos
- Click/tap select, shift multi-select, box select (desktop), hierarchy
  list in right bar for precise pick. Selected = outline + name label fa.
- Gizmo modes: move «جابه‌جا», rotate «بچرخون», scale «بزرگ/کوچیک کن»,
  with axis colors + numeric fields (meters/degrees) for precision.
- Snapping: grid (0.5 m default), angle (15°), surface snap for props;
  toggle visible, Alt temporarily inverts. Snap state never hidden.
- Duplicate (Ctrl+D), delete (Del, confirmation if broad), lock, hide,
  group — all Command Bus transactions with Undo labels fa/en.
- Drag = live preview, single Undo on release. Esc cancels drag cleanly.

### 3.3 Direct building tools (manual, offline)
- «بساز» tab: shapes (box, sphere, cylinder, ramp, platform, stairs, wall),
  ready CC0 models (bundled + installed), lights, spawn, checkpoint,
  collectible, enemy, trigger — drag into canvas or click-then-place.
- Procedural structure helpers: bridge, stairs run, platform path, fence,
  tower — parameter sliders, preview ghost, apply as one transaction.
  Same helpers exposed to agent as tools (04), same validation.
- Paint/material mode: pick material/texture, click surfaces; eyedropper;
  «همه مثل این» apply-to-similar with Diff preview.
- Terrain/ground v1: flat + raised platforms/ramps; sculpting only if
  stage plan allows, never fake terrain that exports differently.

## 4. Inspector (right bar, contextual)

- Selected node → plain-language sections, not engine jargon:
  «ظاهر» (material/color), «اندازه و جا», «برخورد و فیزیک» (06),
  «رفتارها» (cards), «صدا», «پیشرفته» (hidden by default).
- Sliders + number boxes with units, sensible ranges, reset-to-default.
  Every change undoable; scrub coalesced.
- Warnings inline with one-tap fix (missing collider, over budget, floating).
- Multi-select: common fields only, mixed values shown as «چند مقدار».
- No 40-slider wall. Advanced section collapsed, labelled honestly.

## 5. Behavior cards (primary logic UX)

Card = one understandable behavior, icon + fa title + one-line effect.
Slice core cards (expand later stages):
- «حرکت بازیکن» player move (speed, jump power, camera follow)
- «جمع‌کردنی» collectible (points, sound, disappear, respawn)
- «دشمن گشتی» patrol enemy (path points, speed, damage)
- «سکوی متحرک» moving platform (from–to, speed, pause)
- «در و کلید» door + key, «دکمه» button/switch, «نقطه شروع/چک‌پوینت»
- «برد و باخت» win/lose conditions, «تایمر», «جون/سلامتی», «پرتاب/فنر»
- «صدا پخش کن», «نمایش پیام», «دوربین رو عوض کن», «دشمن تعقیب‌کننده»

Card UX rules:
- Add card → sensible defaults → immediately testable in Play.
- Params are sliders/choices/node-pickers with fa labels + help tooltip
  one short sentence. No raw GDScript, no node-path typing.
- Card states: ok / warning / broken-ref, with fix action.
- Cards stack visibly on node; order matters only where documented,
  drag to reorder when it does.
- Duplicate card to another node, save as «رفتار من» preset (later stage).

## 6. Persian sentence builder

Structured sentence, tap slots to change; renders from card params (02).
Example:
«وقتی [بازیکن] به [ستاره] رسید ← [۱۰] امتیاز بده و [ستاره] غیب بشه»
«اگه [جون] صفر شد ← بازی رو از [چک‌پوینت] شروع کن»
- Slots: trigger, condition, action, target, amount — each a picker
  with fa options + icons. Invalid combos unselectable, explained if tried.
- Live sentence preview fa + en toggle; sentence stored as documentation
  comment in codegen, params remain truth.
- Sentence builder and cards are two views of same BehaviorDef;
  editing either updates the other instantly. No divergence possible.
- Voice input (later, optional): speech → sentence slots with confirmation,
  never auto-apply unconfirmed transcription.

## 7. Limited code escape hatch

- «کد (پیشرفته)» per node/behavior, collapsed, warning in fa:
  «این بخش برای برنامه‌نویس‌هاست؛ بقیه بازی بدون کد ساخته می‌شه.»
- Limited GDScript, declared inputs/outputs, allowlisted APIs, lint +
  error mapping to line, Play blocked with human message on error.
- Escape code never required by templates, cards, or agent default plans.
  Agent may propose snippet only with explicit user approval + Diff view.
- Removing snippet restores card behavior; snippet included in Undo/Diff.

## 8. Agent presence in editor (summary; detail 04)

- Agent tab + bottom checklist overlay: plan steps, live ticking,
  current step highlighted, canvas ghost preview of next change.
- Visible live: objects appear/move on canvas as agent works, camera
  optionally follows agent focus (user can grab camera anytime = pause follow).
- Controls always reachable: Stop «وایسا», Undo step, Undo plan,
  cost meter, confirmation cards for broad delete/replace.
- Agent never modal-blocks manual editing except during single transaction
  apply (< 1 s); user edit pauses agent at boundary (02 §9).

## 9. Play, test, export UX

- Big Play ▶ top bar + shortcut; Play launches Godot real build (01).
  Editor shows «بازی در حال اجراست» state, Stop Play, restart, logs expandable.
- Play settings: preset for this run, start at spawn / selected checkpoint,
  touch controls overlay test on PC, FPS counter toggle.
- Export wizard: target cards Android/Windows/Linux/macOS, preset suggestion
  with reason fa, size estimate, toolchain check with guided fix,
  progress steps human, result + automated run-test outcome + open folder.
- Export failure: cause fa + fix button + details; never bare code, never
  claim success without artifact + run test evidence.

## 10. fa/en, RTL, typography

- Glossary locked (examples): Play=«بازی کن», Undo=«واگرد», Redo=«دوباره»,
  Export=«خروجی بگیر», Preset weak/balanced/ultra=«سبک/متعادل/فوق‌العاده»,
  Agent=«دستیار», Behavior=«رفتار», Scene=«صحنه», Collider=«برخورد».
  Glossary file is source; UI strings only from glossary/i18n, no hardcode.
- Human Persian, warm informal where fitting, consistent verb forms.
  No AI-sounding filler. Short labels, full sentences only where helpful.
- Bundled Persian font, correct shaping/joining; line-height generous;
  **vertical-letter bug = P0**: automated screenshot checks narrow bars,
  buttons, cards, tooltips fa at min window + 200% zoom.
- Numbers: Persian digits in fa UI where natural, LTR isolation for
  file names/paths/versions; units clear (متر، ثانیه).
- en complete mirror; layout tested both directions; icons not text-dependent.

## 11. Liveliness & visual quality

- Editor chrome: modern, beautiful menus, smooth micro-animation,
  depth/shadow tasteful, theme light/dark, accent color consistent.
- Canvas scene alive: sky, lighting, shadows per preset, idle animation
  preview, particles where budget allows. Not flat grey mockup.
- Empty states teach by doing: ghost platform + «یه سکو بذار اینجا»,
  never blank void with paragraph.
- Thumbnails/screenshots real renders; no stock mockup in slice evidence.
- Performance: animation degrades before input lags; weak PC mode toggle.

## 12. Accessibility & beginner safety

- Keyboard shortcuts listed «میانبرها», remappable later; focus visible.
- Color-blind safe selection/warning (icon + text, not color only).
- Destructive actions: confirmation + Undo + backup offer for broad.
- Autosave indicator honest: «ذخیره شد ۱۲:۰۳» / saving / error with retry.
- Help: «?» per panel, 1-line fa help + short looping visual where useful;
  no manual-reading required for slice journeys (00 §6.1).

## 13. Slice UX acceptance (screenshot stop evidence)

Screenshots required fa + en: home, editor platformer (canvas dominant),
card editing, sentence builder, agent checklist mid-plan, Play window,
export result, weak preset scene. Amin approves visual quality before
stage 10+. "Functional but lifeless / small canvas / vertical letters"
= fail, fix in slice, re-screenshot.
