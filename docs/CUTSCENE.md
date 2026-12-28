# Cutscene and camera timeline (stage 28)

Stage 28 adds cinematics on top of the single IR: deterministic camera
timelines with dolly/orbit/crane/static shots, six track kinds, keyframes
with graph-lite easing, bilingual subtitles from the stage 24 dialogue
strings, skip-safe end effects, accessibility (subtitle size, letterbox,
motion-sickness relief), camera collision validation against a level-geometry
stub, a generated preload list, weak-preset budgets and an intro flythrough
template. The same IR drives the Svelte timeline editor, the Three.js scrub
preview, the generated Godot CutsceneRuntime and the agent tools.

## Data model (`Project.cutscene`, skip-default)

- `CutsceneConfig { templateId, templateVersion, variant, cutscenes[],
  accessibility, timelineSemantics }`; canonical JSON keeps the field absent
  while default so earlier fixtures stay byte-identical.
- `Cutscene { id, nameFa, nameEn, skippable, looped, letterboxOverride?,
  handoffIn, handoffOut, shots[], tracks[], effects[], triggers[] }`.
- `TimelineTrack { id, kind, targetId, channel, muted, keyframes[] }`;
  kinds: `camera`, `transform`, `animation`, `dialogue`, `audio`, `event`.
- `Keyframe { id, timeSecs, durationSecs, value, easing }`; easings:
  `linear`, `easeIn` (t²), `easeOut` (1-(1-t)²), `easeInOut`
  (t²(3-2t)), `step` (0 until 1). Keyframe interpolation uses the easing of
  the destination keyframe. Numeric entry is available for every time,
  duration, FOV, blend and keyframe value in the editor.
- `value` shapes: transform = `[x,y,z]`; animation/audio = clip id;
  dialogue = `{dialogueId, lineId}` (or `"dialogueId:lineId"`); event = one
  of `handoff_in`, `handoff_out`, `letterbox_on`, `letterbox_off`, `shake`,
  `subtitle_clear`, `music_cue`, `sfx_cue`.

## Timeline semantics (deterministic)

1. Duration = maximum of shot `endSecs` and keyframe
   `timeSecs + durationSecs`, minimum 1 s.
2. Shots are sorted by `(startSecs, id)`. At any time `t` (clamped to
   `[0, duration]`, or wrapped when `looped`), the active shot is the last
   shot with `startSecs <= t`.
3. Each shot maps progress `p = (t - start) / (end - start)` through its
   easing to a deterministic pose:
   - **dolly**: linear position interpolation `from -> to`, look at target.
   - **orbit**: spherical arc around the look-at target; radius and height
     interpolate from `from`/`to` relative to the target, angle takes the
     shortest signed sweep.
   - **crane**: horizontal motion uses the shot easing, vertical motion uses
     easeInOut so the camera rises gently.
   - **static**: fixed `from` pose, look at target.
4. Look-at targets are `point` or `node`; node targets resolve at runtime
   from the node's world position. Resolution is identical in Rust, the TS
   scrub preview and GDScript.
5. Shot blending: for the first `blendSecs` of a shot (except the first),
   the pose and FOV cross-fade from the previous shot's end pose with
   smoothstep weight. Blending never changes the shot sequence.
6. Value tracks interpolate only `transform` keyframes; cue tracks
   (dialogue/audio/event/animation) are active over
   `[timeSecs, timeSecs + durationSecs)`; zero-duration events fire at their
   exact time. Muted tracks are skipped.
7. Same IR + same time always yields the same `SampledCutscene`; the camera
   pose is rounded to 1e-6 in Rust/TS so preview and Play compare cleanly.
   The scrub preview moves the Three.js camera with this math and Play uses
   the same data; parity tolerance is 0.05 m position / 0.2° FOV.

## Dialogue and subtitles

The dialogue track references stage 24 `DialogueTree` lines; subtitles use
the same `speakerFa/speakerEn/textFa/textEn` strings, never a second copy.
Validation flags missing trees/lines and missing fa or en text. Missing
animation clips (project clips or built-in honest procedural clips), audio
clips, actors, triggers and effects are flagged with bilingual messages:
`CUTSCENE_ID`, `CUTSCENE_NAME`, `CUTSCENE_HANDOFF`, `CUTSCENE_SHOT`,
`CUTSCENE_SHOT_OVERLAP`, `CUTSCENE_ACTOR`, `CUTSCENE_TRACK`,
`CUTSCENE_KEYFRAME`, `CUTSCENE_EASING`, `CUTSCENE_CLIP`,
`CUTSCENE_DIALOGUE`, `CUTSCENE_EFFECT`, `CUTSCENE_TRIGGER`,
`CUTSCENE_CAMERA_COLLISION`, `CUTSCENE_ACCESSIBILITY`, `CUTSCENE_BUDGET`,
`CUTSCENE_TEMPLATE_VERSION`.

## Triggering

- Behavior card action `start_cutscene { cutscene_id }` compiles into the
  card stack runtime and calls the `CutsceneRuntime` autoload.
- Sentence template `cutscene_intro` compiles to `on_area_enter` +
  `start_cutscene`; cards and sentences go through the same Command Bus.
- Template triggers reference both `card:start_cutscene` and
  `sentence:cutscene_intro`; validation rejects unknown card/sentence refs or
  missing target cutscenes.
- End effects are `StoryEffect`s from stage 24 (variables, items, quests,
  reputation, cameraMove). Variables/items/quests must exist in IR.

## Skip rules (hash-equal)

`CutscenePlayback` (Rust) and `CutsceneRuntime` (GDScript) share the same
rules: effects are applied in `finish_once()` guarded by an
`effectsApplied` flag. Skipping (`Esc`/skip button/server
`skip_cutscene()`) jumps to the end, sets `skipped`, calls `finish_once()`
once, and releases the gameplay handoff. Watching to the end calls the same
guard. Calling skip twice or advancing after finish is a no-op. Therefore
skipping yields a byte-identical end state to watching; the validation report
and headless Godot test compare the state hashes (`skipHashEqual=true`).
Unskippable cutscenes refuse skip with a bilingual message. Template
effects are `setVar intro_seen=true`; the test log shows
`state=var:intro_seen=true` for both watch and skip.

## Camera collision stub

`camera_path_collisions` samples each shot every 0.1 s (including blend
poses) and measures the distance from the camera point to AABBs of scene mesh
nodes (box/sphere/cylinder/capsule/plane/ramp/cone approximations scaled by
the node transform; nodes tagged `cutscene_ignore`/`camera` are skipped).
If clearance < `collisionRadius` (default 0.3 m), validation raises
`CUTSCENE_CAMERA_COLLISION` with shot, time and node. This is a level-geometry
stub: terrain heightfields and rotated meshes are approximated by their
unrotated bounds, stated as a known gap below.

## Accessibility

`accessibility { subtitleSize 0.5–2.5, letterbox, letterboxRatio 0–0.3,
motionSickness { enabled, fixedHorizon, reduceFovSwings, steadyEasing,
maxTurnDegPerSec 10–360 } }`. When motion-sickness relief is enabled:
orbit sweep is reduced to 35% (fixed horizon), FOV swings clamp to 55–65°,
easing switches to linear, and shot blending extends 1.5×. Subtitles use
Vazirmatn in Play, RTL layout for fa and LTR for en; letterbox bars are
two black ColorRects sized from the ratio. Per-cutscene `letterboxOverride`
can force bars on/off.

## Preload list and budgets

`cutscene_preload_list` walks non-muted tracks and collects dialogue lines,
audio clips (+ assets), animation clips (+ assets) and voice assets sorted by
(kind, id). The generated runtime embeds the list and the Play loader reports
it before starting, so mid-shot asset loads do not hitch. Weak/balanced/ultra
budgets: cutscenes 4/8/16, tracks per cutscene 8/16/32, keyframes 64/160/400,
shots 4/8/16, duration 60/120/300 s, preload items 8/16/32. Exceeding a
budget raises a specific `CUTSCENE_BUDGET` warning instead of a silent pass.

## Editor, agent and template

- Rail panel **سینمایی / Cutscene** (fa RTL, en LTR): template create/update,
  timeline with shot blocks and per-kind keyframe markers, scrub range/numeric
  time/play, pose readout, subtitle preview, shot cards (preset, timing, FOV,
  easing, blend, look-at point/node, from/to), keyframe editor (numeric
  time/duration/value/easing, add/delete), accessibility controls,
  build-from-description, validate button with skip-hash, collisions,
  preload/trigger/effect lists and issues.
- Agent tools (Broad confirmation, audited cost, exact Undo):
  `cutscene_apply_template` (16), `cutscene_build_shots` (14),
  `cutscene_place_camera` (8), `cutscene_tune_accessibility` (6), and
  read-only `cutscene_validate_targets` (4).
- Commands: `setCutsceneConfig`, `applyCutsceneTemplate`,
  `buildCutsceneFromDescription`, `updateCutsceneTemplate` and the internal
  restore snapshot inverse. Every mutation goes through the Command Bus with
  preview, Diff (`تایم‌لاین سینمایی`/`Cutscene timeline change`), Undo and audit.
- Template `cutscene-intro-v1`: courtyard scene, 3 shots (dolly 0–4 s,
  orbit 4–8 s, crane 8–12 s), 7 tracks (camera, two transform, animation,
  dialogue, audio, event), 2 dialogue lines, 3 audio cues, handoff/letterbox
  events, trigger card + sentence, effects and CC0 procedural audio config.
  API: `GET /api/cutscene/library`, `GET /api/projects/:id/cutscene`,
  `POST /api/projects/:id/cutscene/validate`,
  `POST /api/projects/:id/cutscene/sample`.

## Honest known gaps

- Camera collision is a mesh-AABB stub (terrain heightfield and oriented
  bounds are not sampled yet).
- Motion-sickness relief reduces orbit sweep/FOV/easing but does not yet
  enforce the stored `maxTurnDegPerSec` dynamically (stored and validated,
  not clamped per frame).
- Built-in animation clips are honest procedural motion hooks in the
  cutscene runtime (the stage 20 AnimationPlayer graph drives real rigs when
  present); imported animation playback during cutscene shots is not blended
  yet.
- Audio cues in cutscene runtime are logged/mapped for the audio runtime;
  the cutscene runtime does not itself duck or crossfade music beyond what
  stage 27 AudioRuntime does.
- Handoff hides CanvasLayers under the current scene and locks group
  `player` physics; fade frames are represented by event markers and the
  editor/runtime overlay rather than a full-screen fade shader.
