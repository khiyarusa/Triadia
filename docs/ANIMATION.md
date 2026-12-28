# ANIMATION.md — animation state machine, clips and retargeting (stage 20)

Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. IR model (`Project.anim`)

`Project.anim` (`AnimConfig`, omitted from canonical JSON when default so
earlier fixtures keep identical hashes) contains:

- `clips: Vec<ClipDef>` — `id`, fa/en names, `builtin` (procedural fallback
  authored by the app, not a fake downloaded asset), `animationName` in the
  source file, optional `assetId` for imported glTF/animation assets, `looped`,
  `speed`, `duration`, `trimStart`/`trimEnd`, `rootMotion` + `rootMotionSpeed`,
  `events: [{time, eventKind: footstep|hit|death|custom, trigger}]`,
  `compression` (`auto`/`low`/`high`).
- `retargetProfiles: Vec<RetargetProfile>` — `sourceRig`, `boneMap` source→target,
  `scaleRatio`. Built-in profiles: `mixamo_to_godot` (18 Mixamo
  `mixamorig:*` bones) and `godot_humanoid`.
- `graphs: Vec<AnimGraph>` — target `nodeId`, `initialState`, `states` (clip,
  speed, loop, optional 1D/2D blend tree with clip thresholds), `transitions`
  (`from`, `to`, condition `speed_gt | speed_lt | grounded | trigger |
  variable_equals | always`, value/variable/trigger, blend duration and
  priority), `rootMotion`, `footIk`, `lookAtIk`/`lookAtTarget`, additive layers.
- `defaultRetargetProfile`.

Built-in procedural clip set (7): idle, walk, run, jump, attack, hit, death,
with footstep/hit/death events and trim/loop metadata. Imported animation
assets appear as clip entries linked to their real asset id and must exist in
the project library; a state pointing at an undefined clip is an error
(`ANIM_MISSING_CLIP`), never a silent T-pose. Starter animation installs the
built-in clips, both retarget profiles and a humanoid state graph.

## 2. Compilation to Godot

When `anim` is active, codegen emits a deterministic Godot runtime
`scripts/anim_runtime.gd` (autoload `AnimRuntime`) that evaluates the IR state
machines and records the graph in `mapping.json` (`anim.graphs` with nodes,
states, transitions, clips, profiles, sampled fps). It is a generated GDScript
state-machine runtime rather than a native Godot `AnimationTree` resource
(see known gaps below). Constants are emitted for every clip/graph/transition/
profile and the evaluator reads `speed`/`grounded` from the player controller
or GameState variables, plus `trigger(name)` for one-shot triggers.
It plays an existing `AnimationPlayer` clip when the state uses an imported
asset clip; built-in clips drive visible procedural poses on the target mesh
(bob/lean/run stride/jump stretch/attack swing/hit shake/death fall). The
runtime prints:

- `TRIADIA_ANIM_READY:graph=…` and `TRIADIA_ANIM_IK:graph=…` (IK/additive
  stubs) on start.
- `TRIADIA_ANIM_STATE:graph=g:from->to:blend=…` and
  `TRIADIA_ANIM_BLEND:…` on transitions (fed back into the editor state graph
  live highlight through Play logs).
- `TRIADIA_ANIM_TREE:graph=g:state=s:kind=1d:param=speed=…:active=…` for blend
  trees.
- `TRIADIA_ANIM_CLIP:…`, `TRIADIA_ANIM_EVENT:…:kind=…:trigger=…` for clip
  events (card trigger name included), `TRIADIA_ANIM_ERROR:…:missing_clip` if
  an asset clip is unavailable.

Root motion advances the node along its forward axis while a clip/graph with
`rootMotion` is active. Foot IK, look-at IK and additive layers are compiled
as explicit stubs with parameters and markers (documented gap: full IK solver
and additive blend implementation are later polish, not hidden).

Sampling/compression per preset (`animation_fps_for_preset`):
weak 15 fps / low compression / 6 animated characters budget; balanced 30 fps
/ auto / 16; ultra 60 fps / high / 32. Exceeding the animated-character budget
emits `OVER_BUDGET_ANIMATED` fa/en. Skeleton LOD stub: distant/limited preset
sampling uses the same deterministic fps step.

## 3. Retargeting

`retarget_pose(profile, source_pose, target_bones)` maps source bone values to
target bones with `scale_ratio`; unmapped bones or bones missing from the
target skeleton are returned as errors with the exact bone names. Validation
`ANIM_RETARGET_BONE` requires non-empty, unique targets and, for the Mixamo
profile, `mixamorig:` source prefixes, with fa/en fix suggestions. The
`POST /api/projects/:id/anim/retarget` endpoint exposes the same check (and
falls back to the built-in profiles for read-only testing before a project
installs them). The editor Retarget section lists the bone map, lets users add
or remove mappings, and tests a sample pose with fa/en mapped/unmapped results.

## 4. Validation summary

Codes (all fa/en with specific names): `ANIM_CLIP_ID`, `ANIM_CLIP_NAME`,
`ANIM_CLIP_ASSET`, `ANIM_CLIP_RANGE`, `ANIM_CLIP_EVENT`, `ANIM_RETARGET_ID`,
`ANIM_RETARGET_NAME`, `ANIM_RETARGET_EMPTY`, `ANIM_RETARGET_BONE`,
`ANIM_RETARGET_SCALE`, `ANIM_RETARGET_DEFAULT`, `ANIM_GRAPH_ID`,
`ANIM_GRAPH_NODE`, `ANIM_GRAPH_DUPLICATE_NODE`, `ANIM_GRAPH_NAME`,
`ANIM_RETARGET_MISSING`, `ANIM_IK_TARGET`, `ANIM_STATE_ID`,
`ANIM_MISSING_CLIP`, `ANIM_STATE_SPEED`, `ANIM_BLEND_TREE`,
`ANIM_INITIAL_STATE`, `ANIM_NO_IDLE`, `ANIM_TRANSITION_ID`,
`ANIM_TRANSITION_STATE`, `ANIM_TRANSITION_CONDITION`,
`ANIM_TRANSITION_BINDING`, `ANIM_TRANSITION_TRIGGER`,
`ANIM_TRANSITION_RANGE`, `ANIM_ADDITIVE_LAYER`, warning
`OVER_BUDGET_ANIMATED`.

## 5. Commands, API, agent tools and UI

- Command Bus: `setAnimConfig { anim }` with exact inverse (`SetAnimConfig` is
  atomic and validation-gated; agent actors require Broad confirmation).
  Preview Diff shows graph/clip/profile counts fa/en; Undo restores exact hash.
- API: `GET /api/anim/library`, `GET /api/projects/:id/anim`,
  `POST /api/projects/:id/anim/retarget`.
- Agent tools (names fa/en, cost, Broad/None): `anim_add_starter` (12),
  `anim_build_graph` (14), `anim_retarget` (6, read-only), `anim_validate`
  (4, read-only). Catalogue amended in `docs/14-agent-tool-catalogue.md`.
- UI: **Animation / انیمیشن** rail panel (`AnimationPanel.svelte`) with
  state-graph boxes (initial/live highlight from Play logs), state editor,
  1D/2D blend tree editor, transition builder with condition/variable/trigger
  pickers, IK/root-motion/additive controls, timeline scrub preview capsule
  with preset frame counter and simulated speed state, clip library
  (built-in/imported) with trim/loop/speed/root motion/events/compression,
  retarget profiles with bone-map editor and live test, validation issues.
  All edits go through the Command Bus with Undo.

## 6. Evidence (stage 20)

See `docs/evidence/stage-20/README.md`: real UI fa/en screenshots (state
graph, blend preview, retarget check), Play frames with live state markers,
agent preview/confirmation/audit/undo proof, retarget two-rig test through the
real API and Godot runtime, weak-profile timings and test logs.

## 7. Known gaps (stage 20)

- The generated runtime is a deterministic GDScript state-machine evaluator
  with `mapping.json`, not a native Godot `AnimationTree` resource; imported
  glTF clips call an existing `AnimationPlayer` when present, while built-in
  clips use procedural mesh poses (bob/stride/attack/hit/death). Full animated
  skeleton synthesis for downloaded rigged characters is not claimed.
- Blend trees emit `TRIADIA_ANIM_TREE` diagnostics and select the nearest clip
  threshold; continuous multi-clip bone blending and a measured foot-slide
  solver remain later polish.
- Foot IK, look-at IK and additive layers are parameterized stubs with markers,
  not IK/blend solvers.
- The built-in 7 clips are honest app-authored procedural fallbacks, not
  downloaded CC0 assets; the CC0 asset-library browser/registry download lands
  in stage 33.
- Skeleton LOD is the preset fps/budget step plus per-state updates; distance
  LOD switching is not separately implemented.
- Server Play before a `--import` run can log Godot TTF loader lines for the
  bundled Vazirmatn font; the imported Xvfb Play capture and headless runtime
  logs in evidence have zero errors.
