# 12 — Roadmap: Stages 00–59

Status: locked stage plan. Product name tentative: **Triadia** (no suffix,
unconfirmed). Triadia is a 3D game maker on the Godot engine (MIT), with a
Rust core, Svelte/TypeScript UI, Three.js preview, Godot Play/export, one
internal representation (IR), Command Bus transactions with preview and
Diff, behavior cards plus a Persian sentence builder, graphics tiers
weak/balanced/ultra plus advanced settings, a weak-device budget, and
fa/en throughout.

## 1. How stages work

- Stages are numbered 00–59. A stage is complete only with a pushed commit,
  green CI, PROGRESS evidence and artefact evidence (screenshots, Play
  test, export launch) as defined in `10-testing-contracts.md`.
- **Slice first:** stages 00–09 build a vertical slice — a third-person
  platformer a beginner can open, edit, play and export — then stop hard
  for Amin's screenshot approval. No stage 10+ work begins before that
  approval. If the slice looks wrong, it is fixed inside the slice.
- Every stage keeps fa/en, Undo, licence records and screenshot parity
  working; none of these is a later "polish" stage.
- The building agent codes; documentation and supervision follow the
  established pattern. Thinking level High; red CI is fix-first same run.
- Stage scope may be reordered within a band by documented amendment, but
  gates (slice stop, export proof, licence proof) never move later.

## 2. Band A — Slice: third-person platformer (00–09)

### Stage 00 — Doc lock and verification

- Verify every pin in `15-asset-sources-and-tools.md`: Godot 4.8-stable
  (2026-12-10) MIT and template size (~1.3 GB), Android JDK 17 / SDK API
  36, Three.js, Blender headless, glTF Transform, meshoptimizer, Draco,
  KTX, FFmpeg — exact versions and licences recorded with evidence, or
  this package corrected. No invented versions.
- Verify asset-source licence postures (Poly Haven, ambientCG, Kenney,
  Quaternius per-pack, OpenGameArt, Sketchfab CC0) and record dates.
- Freeze IR schema v1, Command Bus contract shape, catalogue tool list.

### Stage 01 — Skeleton editor

- Rust core + Svelte UI shell, project create/open/save, fa/en with RTL,
  near-full-page 3D canvas with narrow bars, creator-info corner.
- Three.js preview renders an empty scene and primitives from IR.

### Stage 02 — Command Bus and Undo

- Transactions with preview, Diff, Undo/Redo, history panel in human
  terms; property tests for invariants begin here and never stop.

### Stage 03 — Primitives and transforms

- Place/move/rotate/scale primitives, gizmos, snapping, duplicate,
  grouping; screenshot parity fixtures for primitives.

### Stage 04 — Materials, sky, lighting basics

- Procedural materials, colour palettes, sky/HDRI from a verified CC0
  asset, directional light and shadows per tier.

### Stage 05 — Ready character and animation

- One licence-verified rigged character with idle/walk/run/jump clips,
  third-person camera, ground/platform collision via Godot Play.

### Stage 06 — Behavior cards and sentence builder v1

- Cards for movement, jump, collect, checkpoint/respawn, win; Persian
  sentence builder generating the same cards; en equivalents.

### Stage 07 — Platformer level kit

- Platforms, ramps, moving platforms, collectibles, hazards; a complete
  sample level a beginner can remix; automated Play test completes it.

### Stage 08 — Play and export proof

- Godot Play from IR; Android APK and one PC export; automated launch and
  smoke tests; credits embedded; export report in fa/en.

### Stage 09 — Slice polish and HARD STOP

- Graphics tiers weak/balanced/ultra on the slice, weak-device budget
  measured, screenshots of editor/Play/exported build, Licences panel.
- **Hard stop:** Amin approves screenshots and feel before stage 10.
  Rejection loops inside 00–09 until approved.

## 3. Band B — Building the world (10–19)

- **10:** CSG add/subtract/intersect with preview, Diff and Undo; parity
  fixtures for CSG results.
- **11:** Extrude (2D profile to 3D) with bevel/taper; profile editor a
  beginner can draw in.
- **12:** Lathe/revolve for vases, pillars, wheels; profile presets.
- **13:** Parametric models: stairs, fences, bridges, houses from
  parameters, each with seed/parameter record.
- **14:** Procedural terrain: heightmap sculpting, painting, water level,
  terrain materials; weak-tier terrain budget enforced.
- **15:** Procedural buildings and city blocks from parameters and style
  palettes.
- **16:** Procedural trees, rocks and vegetation scattering with density
  budgets and wind settings per tier.
- **17:** Procedural roads and paths: spline roads, junctions, terrain
  conforming, street props.
- **18:** Asset search/download/install from approved sources with full
  records, confirmation, caps and licence refusal paths.
- **19:** Import glTF/OBJ/FBX, asset replacement (swap model, keep
  transform/behavior), library management and quarantine handling.

Gate at 19: a beginner can build a small world from primitives, procedural
tools and legal downloads, play it and export it; parity and budget tests
green.

## 4. Band C — Look and feel (20–29)

- **20:** Downloadable textures/materials (ambientCG, Poly Haven) with
  resolution caps per tier and atlas generation.
- **21:** Material editor: PBR parameters, procedural patterns, decals,
  vertex-colour painting basics.
- **22:** Palettes and style presets: whole-scene colour/style themes a
  beginner applies in one move, fully Undoable.
- **23:** Sky, weather and time-of-day: sun, fog, rain/snow presets,
  day cycle as behavior.
- **24:** Lighting depth: baked lightmaps where feasible, emissive,
  light probes/reflections per tier, night scenes.
- **25:** Particles and effects presets: fire, smoke, sparks, magic,
  trails; effect budget per tier.
- **26:** Post-processing per tier: bloom, tone mapping, vignette, depth
  of field; advanced overrides.
- **27:** Water: lakes/rivers/sea presets, reflections per tier, swimming
  behavior hook.
- **28:** Camera systems: third-person, first-person, top-down, side,
  cinematic paths; camera shake and FOV as cards.
- **29:** UI/HUD builder: health, score, menus, dialogue boxes, fa/en text,
  touch controls layout.

Gate at 29: the same slice level restyled three ways by presets alone;
screenshots approved; weak tier still inside budget.

## 5. Band D — Gameplay depth (30–39)

- **30:** Behavior card library expansion: enemies, patrol, chase, health,
  damage, doors/keys, switches, timers, spawners.
- **31:** Sentence builder depth: conditions, sequences, "when/then"
  Persian grammar, ambiguity prompts, card-sentence round-trip tests.
- **32:** Ready rigs and animation library: retargeting, blend spaces,
  animation timeline editor for cutscenes and events.
- **33:** Audio: sound library (legal sources), music loops, 3D positional
  audio, mixer, audio timeline events.
- **34:** Physics gameplay: rigid bodies, vehicles basics, ropes/chains
  presets, destructibles with budget caps.
- **35:** Inventory, currency, shop and quest cards; save-data schema and
  migration tooling.
- **36:** Dialogue and story: branching dialogue editor, quest journal,
  cutscene triggers.
- **37:** Multiple levels/scenes: level select, streaming basics, loading
  screens, scene-transition cards.
- **38:** Game templates: platformer, racer, shooter-arena, adventure,
  puzzle — each a remixable complete mini-game.
- **39:** In-tool agent v1: catalogue tools for building/editing with
  confirmation, caps, Diff and screenshot evidence.

Gate at 39: a beginner builds a complete small game with cards/sentences
and agent help, exports Android + PC, and a tester finishes it.

## 6. Band E — Optimisation and robustness (40–49)

- **40:** LOD generation and tuning, decimation with error bounds,
  impostors for distant vegetation.
- **41:** Mesh merging, instancing, texture atlasing, draw-call budgets
  with visual budget overlay.
- **42:** Validation suite: scene, asset, licence, budget and behavior
  validation with one-click fixes through the Command Bus.
- **43:** Automated Play test expansion: scripted playthroughs per
  template, regression recordings, weak-device matrix.
- **44:** Export depth: AAB option, store checklists, size tooling,
  signing guidance, delta reports.
- **45:** Agent depth: search/download/install, optimisation and test
  tools from the catalogue; cap-splitting and injection tests.
- **46:** Collaboration basics: project export/import as one file,
  asset-record portability, version snapshots.
- **47:** Accessibility: remappable input, colour-blind palettes,
  subtitle/caption support, reduced-motion options.
- **48:** Performance pass: editor responsiveness on large projects,
  Play start latency, export time, memory ceilings.
- **49:** Hardening: malformed-asset fuzzing, crash recovery drills,
  security test completion, licence re-verification sweep.

Gate at 49: budgets, security and licence suites green on the full
template set; no known blocker for public release.

## 7. Band F — Release (50–59)

- **50:** Release candidate packaging: installers for Triadia itself,
  template/SDK first-run flow, offline behaviour verified.
- **51:** Documentation for users: fa/en guides, video-script outlines,
  in-tool help tied to panels and cards.
- **52:** Sample games gallery: polished remixable games per template,
  all assets licence-verified, credits complete.
- **53:** Beta with real beginners: observed first-game sessions, friction
  log, fix loop; brain-must-not-hang is the metric.
- **54:** Localisation completion: full fa/en string audit, RTL polish,
  sentence-builder grammar freeze.
- **55:** Store presence preparation: page assets, screenshots from real
  builds, honest feature list, pricing decision support.
- **56:** Update mechanism: signed updates, template/engine upgrade path,
  project migration tests across versions.
- **57:** Support tooling: diagnostics bundle (user-approved, scrubbed),
  known-issues list, recovery guides.
- **58:** Final verification: full contract/property/parity/export/
  security suites, device matrix, licence audit of bundled content.
- **59:** Release: publish, announce, monitor, hotfix readiness; roadmap
  amendment for post-1.0 based on real user evidence.

## 8. Standing obligations every stage

- fa/en strings added with the feature, never after.
- New command/tool: contract, property tests, catalogue entry, Undo proof.
- New asset kind/source: licence doc amendment first.
- New visual feature: parity fixture and tier behaviour defined.
- PROGRESS evidence and screenshots per stage; claims match artefacts.
- Weak-device budget measured, not assumed, whenever rendering changes.

## 9. Explicit non-goals until amended

- No engine from scratch; no second IR; no block-only building.
- No iOS/console/web export promises; no multiplayer netcode in 00–59
  unless a band amendment adds it with its own gates.
- No asset source outside the allow-list; no pirated or ripped content.
- No telemetry by default; no account requirement for core use.
