# 00 — Vision & Product: Triadia (tentative name, unconfirmed)

> Name note: **Triadia** is tentative, no suffix, unconfirmed by Amin.
> Do not rename, do not add "Studio" / "Maker" suffix in UI, repo, or exports
> until Amin confirms. Internal codename only.
> Language of this package: English technical docs; user-facing copy examples
> in Persian (fa) first, English (en) second. Human Persian, never machine-literal.

## 1. One-sentence product

Triadia lets a person with **zero programming knowledge** build a real,
playable, exportable **3D game for Android + PC** by describing, placing,
and tuning — never by coding — with a visible in-tool AI agent doing the
heavy assembly on the same tools the user has.

Persian promise (user-facing, approved tone):
«بازی سه‌بعدی بساز، بدون اینکه برنامه‌نویس باشی.»
English: "Build a 3D game without being a programmer."

## 2. Lineage: like Pixia, but 3D

- Pixia (2D game maker) proved the pattern: lively menu, near-full-page
  canvas, behavior cards, Persian sentence builder, in-tool agent, real export.
- Triadia is the 3D sibling, not a Pixia reskin and not a copy.
  - Same beginner brain test: a beginner's brain must not hang.
  - Same play-dough feel: drag, drop, see it move, press Play.
  - New hard parts are 3D-only: camera, depth, lighting, physics bodies,
    rigs/animations, performance on weak phones.
- Where Pixia and Triadia share concepts (Command Bus, IR, behavior cards),
  keep vocabulary identical so Amin's projects feel like one family.
- Where 3D differs, never force a 2D metaphor that lies (e.g. no fake
  "layers" for depth; use real height / Y and camera framing).

## 3. Who it is for

### 3.1 Primary user
- Iranian beginner, teen to adult, phone-first, weak-to-mid Android device,
  possibly a shared / low-spec PC.
- No programming, no English fluency assumed, no 3D-art skill.
- Wants a finished game to show friends / install on their own phone,
  not a tutorial, not a half-export.
- Example: «می‌خوام یه بازی بسازم که یه ربات توی شهر بدوه و سکه جمع کنه»

### 3.2 Secondary user
- Hobbyist who knows games but not engines; wants speed over control.
- Teacher / parent making a small game with a child in one sitting.

### 3.3 Explicit non-users (v1)
- Professional studios needing custom shaders / netcode / large worlds.
- Users wanting to write GDScript/C# as primary workflow (escape hatch only).
- Anyone needing multiplayer, accounts, cloud saves, or store publishing
  automation in v1. Publishing is unimportant; a working APK + PC build is.

## 4. Locked decisions (do not relitigate in implementation)

| Area | Locked |
|---|---|
| Engine | Godot **4.8-stable pinned**, released 2026-12-10 per web check; verify SHA512 at stage 00 |
| Engine licence | MIT. Do **not** build an engine from scratch. |
| Export templates | ~1.3 GB; download/verify/cache strategy is a stage-00 deliverable |
| Android toolchain | JDK 17 + Android SDK API 36 / build-tools 36.1.0; Godot 4.8 auto Android/Java SDK setup where it works, manual fallback documented |
| Heavy core | Rust (IR, Command Bus, codegen, asset pipeline, validation) |
| UI | Svelte + TypeScript, UI only. No heavy logic in TS. |
| Editing preview | Three.js in editor; Godot is real Play + export |
| Godot viewport | **NOT embedded in v1.** No embedded Godot editor viewport. |
| Source of truth | Single IR (Intermediate Representation). See 02. |
| Codegen | Deterministic GDScript generation from IR. Same IR → byte-identical output. |
| Primary logic UX | Behavior cards + Persian sentence builder. Limited code escape hatch only. |
| Physics / animation | Godot physics + Godot animation systems. No custom physics engine. |
| Graphics | Presets: weak / balanced / ultra + hidden advanced. See 05. |
| Canvas | Near-full-page, narrow bars right + top, VS Code-like. Never a small canvas. |
| Agent | In-tool AI via user's own API, same Command Bus, visible live. See 04. |
| Assets | CC0 only for downloaded/installed ready assets; source + licence recorded per asset. |
| Exports | Real export: Windows / Linux / macOS + Android APK. Automated run test required. |
| Languages | fa / en. Human Persian. No vertical-letter bug (see §9). |
| Creator corner | Discreet creator-info corner about Amin in app. See §10. |
| Stages | 00–59 total; slice 00–09; hard screenshot stop after slice. See §11. |

Any deviation needs Amin's explicit approval recorded in PROGRESS + docs.
"Agent thought it was better" is not approval.

## 5. What "done" means for the user

A game is done when all are true, verified in the real artifact:
1. Pressing Play in Triadia runs the actual Godot build, not a mock.
2. Export produces an installable Android APK that launches on a real /
   emulated device and reaches gameplay without crash.
3. PC export (at least the host OS + one other) launches to gameplay.
4. The exported game matches the editor preview within parity tolerance
   (screenshot parity tests, see 01/05) — no "looked fine in editor,
   broken in export."
5. Performance budget on weak device class is met (see 05 § weak budget).
6. No account, no server, no internet required to play the exported game.
   Internet is only for optional agent API + optional CC0 downloads.

Green CI alone is never "done". Agent claim alone is never "done".
Screenshot gate + run test + export artifact are the evidence.

## 6. Core user journeys

### 6.1 First five minutes (must succeed unaided)
1. Open Triadia → lively home, big «بازی جدید» / "New game", templates visible.
2. Pick «سکوبازی سوم‌شخص» (third-person platformer, first slice template).
3. Land in editor: full-page 3D canvas, character already standing in world.
4. Drag to orbit, scroll/pinch to zoom, tap character → simple cards appear.
5. Press big Play ▶ → Godot runs the game; WASD / touch joystick moves hero.
6. Back to editor, move a platform, Play again, see change. Undo works.
Failure of any step unaided = P0 UX bug, not user error.

### 6.2 Build by describing (agent journey)
1. User types/speaks: «یه پل بساز روی دره و آخرش یه ستاره بذار»
2. Agent shows checklist plan before touching anything.
3. Each step executes visibly on canvas via Command Bus, one transaction
   at a time, each undoable, cost meter ticking, Stop button always live.
4. Broad/destructive step (delete many, replace level) → confirmation card.
5. User presses Play, keeps / undoes / tweaks by hand. Agent never locks user out.

### 6.3 Build by hand (no AI, no internet)
- Full manual path must work offline with bundled CC0 starter assets.
- Place shapes/models, paint materials, attach behavior cards, tune numbers
  with sliders, test, export. AI is an accelerator, never a gate.

### 6.4 Export & share
1. «خروجی بگیر» → choose Android / Windows / Linux / macOS, preset auto-suggested.
2. Progress with plain Persian steps, no raw Godot log dump by default
   (details expandable for debugging).
3. Output file + "test run" result shown; share sheet / open folder.
4. Export failure explains cause in human Persian + one-tap fix where possible
   (e.g. missing JDK → guided install), never a bare error code.

## 7. Templates strategy (summary; detail in 07)

- First slice template: **third-person platformer** only. Prove depth before breadth.
- Later, in order unless Amin reorders: FPS, racing, adventure.
- A template is a complete playable mini-game + editable IR, not a grey box.
- Every template ships CC0 assets with source/licence manifest, weak-preset
  tuned, fa/en strings, and an automated run test.

## 8. Graphics promise

- Beautiful by default on balanced; still smooth on weak; ultra for strong PCs.
- Presets are one tap: «سبک / متعادل / فوق‌العاده» (weak / balanced / ultra).
- Advanced knobs hidden behind «پیشرفته» — beginners never see 40 sliders.
- Lively, detailed, alive — not mockup circles, not flat grey. Lighting,
  shadows (budgeted), sky, fog, particles where budget allows.
- Editor preview (Three.js) must honestly approximate Godot output;
  parity screenshots enforce honesty (see 05).

## 9. Persian-first quality bar

- All user-facing Persian written as a human would say it, informal-warm
  where appropriate, consistent terminology glossary (see 03).
- RTL layout correct; numbers, file names, and code identifiers LTR-isolated.
- **No vertical-letter bug:** Persian text must never render letter-under-letter.
  Regression test: screenshot fa UI at min/max window, narrow bars included.
- Font: bundled Persian-capable font with correct shaping (e.g. Vazirmatn-class),
  tested in editor UI and in exported game UI (Godot theme).
- en is complete, not an afterthought, but fa is the design language:
  if fa layout breaks, it is broken, even if en looks fine.
- No AI-written-sounding copy. Ban lines like "completely offline for
  Windows…" style filler. Short, concrete, human.

## 10. Creator corner

- Discreet creator-info corner about Amin in the app (home + about),
  matching his other apps' pattern: small, tasteful, never blocking canvas.
- Content supplied/approved by Amin; placeholder must be marked as such
  in slice screenshots, never invented biography.
- Exported games: optional tiny credit toggle, off by default? — open
  question for Amin; default must not surprise the game maker.

## 11. Delivery shape: stages 00–59, slice 00–09, hard stop

- Total plan 60 stages (00–59) across docs package (this package covers
  vision/architecture/UX/agent/graphics/physics/templates; later docs
  cover export, testing, release, etc. as assigned).
- **Slice = stages 00–09:** third-person platformer, editor canvas,
  IR + Command Bus, behavior cards (core set), agent (core tools),
  Play via Godot, one real export path, weak preset.
- **Hard screenshot stop:** after slice, agent stops and presents real
  screenshots (editor fa/en, Play, export result) for Amin's visual
  approval. No stage 10+ work before approval. No exceptions, no
  "while waiting I continued."
- Stage done = pushed commit + green CI + PROGRESS evidence + artifact
  check. Batching uncommitted stages counts as none done.

## 12. Non-goals & anti-goals

- Not a Godot clone / full engine editor. Hide engine complexity.
- Not block-only. Different sections use different building methods
  (cards, sentence builder, sliders, direct manipulation, agent).
- Not AI-required. Offline manual build + export must work.
- Not a asset store / marketplace in v1. CC0 install only, curated sources.
- Not multiplayer / live-service in v1.
- Never invent assets/data where real/CC0 source was ordered; never use
  pirated / non-CC0 downloads; never strip licence records.
- Never let agent silently delete/replace broad scope (see 04 confirmation).
- No extra RAM/pressure on Amin's servers; light Rust core, budgeted assets.

## 13. Success metrics (product, not vanity)

- Time to first Play for new user: < 2 minutes from first open (template path).
- Time to first APK: < 15 minutes including template export on mid PC,
  excluding one-time template/toolchain download (shown honestly).
- Slice screenshot approval by Amin without "mockup / lifeless" verdict.
- Weak-device frame budget met in template scene (see 05 numbers).
- Agent task success: ≥ 8/10 scripted Persian prompts complete with
  ≤ 1 user correction, all steps undoable, cost cap respected.
- Zero vertical-letter / RTL P0 bugs in fa screenshots.

## 14. Risks & mitigations (top)

| Risk | Mitigation |
|---|---|
| Three.js preview ≠ Godot output | Single IR, parity screenshots, honest material/lighting mapping (01/05) |
| 1.3 GB export templates + SDK friction | Stage-00 verify/cache/resume, guided setup, offline bundle option |
| Weak phones melt | Weak preset default on low-end detection, budgets + validation tools (05) |
| Agent makes mess / costs too much | Command Bus transactions, checklist, Undo, confirmation, cost cap, instant stop (04) |
| Scope creep to full engine | Locked non-goals, slice hard stop, template depth first |
| Persian UX feels translated | fa-first design, glossary, human copy review, screenshot tests |

## 15. Open questions for Amin (do not guess silently)

1. Final name confirmation (Triadia tentative).
2. Creator corner exact text/links + exported-game credit default.
3. Agent default provider/model guidance (user supplies own API key regardless).
4. Template order after platformer (FPS / racing / adventure assumed).
5. Minimum Android version / device floor to officially support.
Record answers here + PROGRESS when given; until then use stated defaults.
