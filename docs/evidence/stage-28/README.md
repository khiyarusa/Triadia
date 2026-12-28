# Stage 28 evidence — cutscene and camera timeline

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1, and real
Three.js preview captures.

## What was built

- **IR** `Project.cutscene` (skip-default `CutsceneConfig`): cutscenes with
  deterministic shots, six track kinds (camera, transform, animation,
  dialogue, audio, event), keyframes with graph-lite easing
  (`linear`/`easeIn`/`easeOut`/`easeInOut`/`step`), per-cutscene handoff
  in/out, triggers, end `StoryEffect`s and accessibility (subtitle size,
  letterbox + ratio, motion-sickness relief). Canonical sorting added.
- **Deterministic timeline**: `sample_cutscene` + `sample_camera` presets
  dolly/orbit/crane/static with look-at point/node resolution, shortest-arc
  orbit, crane vertical easing and shot blending; `CutscenePlayback` applies
  end effects exactly once so watch and skip end-state hashes are equal.
- **Validation**: `validate_cutscene` flags missing actors/clips/dialogues/
  triggers/effects, camera path collisions against scene mesh AABBs (0.1 s
  samples), accessibility and weak-budget overruns with fa/en messages.
  `cutscene_preload_list` lists dialogue lines, audio/anim clips and assets.
- **Template** `cutscene-intro-v1`: 12-node cinematic courtyard, 3 shots
  (dolly 0–4 s, orbit 4–8 s, crane 8–12 s), 7 tracks / 22 keyframes,
  bilingual 2-line dialogue reusing stage 24 strings, 3 audio cues from CC0
  procedural audio config, handoff/letterbox events, `setVar intro_seen=true`,
  card (`start_cutscene`) + sentence (`cutscene_intro`) triggers.
- **Generated runtime** `scripts/cutscene_runtime.gd` autoload
  `CutsceneRuntime`: parses embedded IR JSON, samples identical camera math
  in GDScript, drives Camera3D, subtitles with Vazirmatn fa RTL/en LTR,
  letterbox bars, handoff lock/HUD hide, built-in procedural animation
  markers, skip on `Esc`, effects-once guard, state hash, `--cutscene-test=1`
  and `--cutscene-demo=1`; card action `start_cutscene` compiles into card
  stacks. Added to project.godot autoloads + mapping.json.
- **API/agent/UI**: `GET /api/cutscene/library`,
  `GET /api/projects/:id/cutscene`, `POST /api/projects/:id/cutscene/validate`,
  `POST /api/projects/:id/cutscene/sample`; commands `setCutsceneConfig`,
  `applyCutsceneTemplate`, `buildCutsceneFromDescription`,
  `updateCutsceneTemplate` + internal snapshot inverse with preview/Diff/Undo
  and confirmation; agent tools `cutscene_apply_template` (16, Broad),
  `cutscene_build_shots` (14, Broad), `cutscene_place_camera` (8, Broad),
  `cutscene_tune_accessibility` (6, Broad), `cutscene_validate_targets` (4,
  read-only); **سینمایی / Cutscene** rail panel fa/en RTL with timeline
  scrub, Three.js camera preview, subtitle preview, shot cards, keyframe
  editor, accessibility, description builder, validation report.
- **Preview parity**: TS `ui/src/lib/cutscene.ts` mirrors Rust sampling and
  moves the Three.js viewport camera; capture compares TS/Rust/Godot poses.
- **Exports/CI**: `export_slice` adds `cutscene-windows/android/linux`; CI
  export-slice builds cutscene Windows/Android artifacts and windows-clean-run
  runs the exported exe with `--cutscene-test=1`.
- **Docs / FreeCAD**: `docs/CUTSCENE.md`, stage 28 tool amendment in
  `docs/14-agent-tool-catalogue.md`, and FreeCAD + `freecad-mcp` approved
  tool contract registered in docs/14 + docs/15 (headless `freecadcmd` +
  Python API, OBJ/STL/glTF asset registry with version+hash+LGPL, generator
  script kept, Blender decimate/UV, weak budgets, execution not on moz1,
  organic/character models excluded).

## Evidence files

- `ui-flow.log`, `console.log` — real UI weak slice: template apply
  `nodes 16→12` shots=3 tracks=7 keyframes=22 dialogues=1 triggers
  `card:start_cutscene,sentence:cutscene_intro` effects `setVar:intro_seen`;
  UI undo exact pre-template hash + redo exact; timeline scrub t=0..12 poses
  move Three.js camera (t=2 pose `0,1.7,7.25 → 0,2.2,-4 fov 55`) and show
  fa/en subtitle preview; keyframe numeric+easing edits (0→0.5 s,
  easeOut) exact Undo/Redo; shot FOV 50→52; accessibility subtitle size
  1.0→1.25, letterbox off→on, motion-sickness relief on; build from
  description made 3-shot cutscene `dolly/orbit/crane` targeting hero node and
  Undo restored single cutscene; validation valid + skip equal; console
  errors none.
- `cutscene-library.json`, `cutscene-validation.json` — real API responses
  (library presets/easings/budgets/parity; validation valid, skip equality,
  0 collisions, 8 preload items, within budget).
- `agent-path.log` + `cutscene-agent-audit-{fa,en}.png` — preview Diff fa/en
  «تایم‌لاین سینمایی عوض می‌شه…» / `Cutscene timeline change (version 1, `1`
  cutscene(s), 3 shot(s), 7 track(s), 22 keyframe(s), letterbox on)`;
  unconfirmed 409 `CONFIRMATION_REQUIRED` bilingual hash unchanged; confirmed
  actor=agent tool=`cutscene_place_camera` cost=8 orbit fov 53 subtitle 1.3;
  Undo exact; `cutscene_validate_targets` read-only valid/skip/collision/
  preload/stats hash unchanged; unconfirmed/confirmed
  `cutscene_build_shots` cost=14 cutscene count 1→2 valid skip equal; Undo
  exact; invalid target 400 `CUTSCENE_ACTOR` bilingual hash unchanged; audit
  modal visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--cutscene-test=1 --language fa --skip-menu=1`: READY template
  `cutscene-intro-v1` v1 weak shots=3 tracks=7 keyframes=22 dialogues=2
  locale=fa rtl=true letterbox=true subtitleSize=1.25 motionSickness=true;
  BUDGET within=true; preload count=8; deterministic sampling ok; subtitle
  fa/en same strings; accessibility motionChanged=true fovClamped=true
  ok=true; collisions=0; skip `watchHash=skipHash=73eb900e…` equal=true
  effectsAppliedOnce=true state=var:intro_seen=true; effects applied=true;
  trigger card/sentence started=true; handoff in/out markers; TEST_DONE.
- `godot-play-{fa,en}.log` + `cutscene-play-{fa,en}-{dolly,orbit,crane}.png`
  — real Xvfb Godot OpenGL3 `--write-movie` 186 frames 1280×720 at 15 fps
  with `--skip-menu=1 --cutscene-demo=1`: 3 camera shots, fa RTL/en LTR
  Vazirmatn subtitles, letterbox bars, skip hint, handoff markers, walk/run
  animation markers, finish with `var:intro_seen=true`; exit 0 zero errors.
- `parity.log` — TS/Three.js scrub preview vs Rust sampler vs Godot Play
  poses at t=0..12: max position delta 0.0003 m, max FOV delta 0.000°, both
  within 0.05 m / 0.2° tolerance.
- `export-smoke.log` — real Godot 4.8 Linux export 76,087,072 bytes exit 0 +
  exported binary headless `--cutscene-test=1`: READY + SKIP equal +
  TRIGGER ok + TEST_DONE, exit 0, zero errors.
- UI screenshots fa/en: `cutscene-panel-empty-{fa,en}`,
  `cutscene-template-{fa,en}`, `cutscene-editor-dolly-{fa,en}`,
  `cutscene-editor-orbit-{fa,en}`, `cutscene-keyframes-{fa,en}`,
  `cutscene-shots-{fa,en}`, `cutscene-access-{fa,en}`,
  `cutscene-validate-{fa,en}`, `cutscene-agent-audit-{fa,en}` and Play
  dolly/orbit/crane fa+en → `screenshots/stage-28-*.png` (24 files).
- `performance.log` — weak host: UI template apply 2,790 ms software browser;
  codegen 87 ms (20 files); headless self-test 1,919 ms exit 0; weak Xvfb
  write-movie 186 frames 1280×720 33,036 ms (fa) / 30,514 ms (en); Linux
  export 40,945 ms / 76.09 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (0 failed); stage 28: IR `cutscene_tests` 7/7
  incl. proptest watch/skip and sampling determinism, Command Bus
  `stage28_tests` 5/5 incl. proptest random command undo/redo exact, Codegen
  `stage28_tests` 4/4 (deterministic mapping + headless fa/en + card trigger
  compile), app-shell `stage28_tests` 1/1 HTTP library/template/agent/
  validate/sample/invalid/undo, UI `cutscene.test.ts` 4 tests (26 total).
- `ui-check.log` 0 errors (110 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` scan + pins OK, `console.log` editor
  errors none.

## Playtest notes

- Template shots: 0–4 s dolly in toward the gate, 4–8 s orbit around the
  beacon, 8–12 s crane up reveal. Dialogue lines at 1.0–4.2 s and 4.6–7.8 s;
  audio cues ambient_wind/music_explore/music_win; handoff in at 0 s,
  handoff out at 11.5 s.
- Watch vs skip: both leave `state=var:intro_seen=true`, hash
  `73eb900ea18a693d75e0cfb5aef1a9c139bec79a065870b11b76601e9eaf3695`; double
  skip and post-finish advance do not reapply effects.
- Motion-sickness relief switches the orbit to 35% sweep, clamps FOV
  55–65°, uses linear easing and extends blends 1.5×.

## Known gaps (honest)

- Camera path collision is a scene mesh AABB stub; terrain heightfields and
  rotated/oriented bounds are not sampled.
- `maxTurnDegPerSec` is stored, validated and exposed in UI/agent, but not
  yet enforced per frame in the runtime sampler.
- Cutscene animation clips record/emit procedural state markers for the
  built-in honest clips; blending real imported AnimationPlayer rigs during
  shots is deferred.
- Audio cues are preloaded/logged and mapped to the stage 27 audio runtime;
  cutscene playback does not add extra music crossfades itself.
- Handoff hides scene CanvasLayers and locks group `player` physics; fade is
  represented by event markers rather than a full-screen fade shader.
- FreeCAD is registered in docs/14 + docs/15 only; it is not installed on
  moz1 and no FreeCAD execution was attempted here.

Next: stage 29.
