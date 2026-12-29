# Agent scene tools and vision loop (stage 31)

Stage 31 gives the in-tool agent a typed scene-tool registry with strict Rust
validation, fixed repeatable viewpoints, real Three.js preview + Godot Play
screenshot capture, and a bounded vision loop (capture → critique checklist →
corrective Command Bus transactions → re-capture → stop rules). Every tool
call and loop decision is recorded; no tool writes the IR directly.

## Typed scene tool registry

`GET /api/projects/:id/agent/tools` returns `ir::agent_tools::scene_tool_registry()`.
Each entry carries `id`, fa/en name and description, a JSON-Schema-like
`inputSchema` with units (`m`, `deg`, `ratio`), ranges, enums and defaults,
`outputs`, `errorCodes`, fa/en `examples`, `confirmation` and
`commandKinds`. Units are metres and degrees; out-of-range arguments are
**rejected** with `AGENT_TOOL_RANGE` (never clamped), unknown/missing/wrong
type with `AGENT_TOOL_ARGS`, missing node with `AGENT_TOOL_NODE_MISSING`,
missing material with `AGENT_TOOL_COMPONENT_MISSING`, unknown tool with
`AGENT_TOOL_UNKNOWN`, broad unconfirmed with `CONFIRMATION_REQUIRED`.

| Tool | Units / ranges | Commands | Cost | Confirm |
|---|---|---|---|---|
| `place_box` | name 1–60; position m −500..500; size m 0.1..100; `#RRGGBB`; kind platform/prop | createNode | 4 | none |
| `move_entity` | nodeId; position m −500..500 | setTransform | 4 | none |
| `rotate_entity` | rotationDeg −3600..3600 | setTransform | 4 | none |
| `scale_entity` | scale 0.05..100 | setTransform | 4 | none |
| `set_material` | `#RRGGBB`; roughness 0..1; metalness 0..1 | setComponentField ×3 | 4 | none |
| `place_light` | position m; omni/point/directional; rgb 0..1; intensity 0..50; range 0.5..200 m | createNode | 4 | none |
| `place_camera` | position m; fov 20..110° | createNode | 4 | none |
| `generate_terrain` | hills/canyon/island; seed 0..999999999; amplitude 0.5..100 m; erosion 0..8 | createTerrain + terrainGenerate | 8 | broad |
| `place_spawn` | position m | createNode | 4 | none |

`POST /api/projects/:id/agent/tools/run` accepts `{tool, args, preview?,
confirmed?}`. Preview returns the Command Bus transaction preview/Diff; run
applies one atomic Command Bus batch with actor `agent`, tool id and cost
(`audit` entry), Diff, Undo and validation issues. The UI tool runner in the
Assistant panel and the agent call the same endpoint/commands.

## Fixed vision viewpoints

`GET /api/projects/:id/agent/vision/viewpoints` and
`ir::agent_tools::vision_viewpoint` compute deterministic poses from scene
bounds (cameras/lights excluded, radius clamped 4–24 m):

- `top`: above the scene centre ((maxY + 2r + 6), look down, FOV 55).
- `front`: in front on +Z at (maxZ + 2r + 6), FOV 55.
- `player_eye`: player position + 1.4 m looking 6 m forward, FOV 70.
- `orbit`: diagonal orbit at (centre + (1.6r, 1.1r, 1.6r)), FOV 55.

The same math is mirrored in `ui/src/lib/vision.ts` for the Three.js preview.
Capture API: `POST /api/projects/:id/agent/vision/capture` with
`{source:"play", viewpoint}` renders the real Godot Play scene via
`scripts/godot-vision-capture.gd` (xvfb/opengl3, 1280×720, HUD hidden for
scene inspection), returns PNG base64 and records the SHA-256 (blake3)
screenshot hash + path; `{source:"preview", viewpoint, pngBase64}` accepts the
real Three.js canvas capture from the UI (`viewportBridge.capture(true)`),
validates PNG header/size (<5 MB) and records the same provenance. Same IR +
viewpoint in Godot is pixel-stable (identical hash across repeated captures);
Three.js vs Godot lighting/AA differs within the documented tolerance: mean
absolute RGB difference ≤ 64/255 (25%) at the same IR + viewpoint is
accepted and recorded in `docs/evidence/stage-31/parity.log`; pixel
identity is only claimed between repeated Godot Play captures of the same IR.

## Vision loop

`POST /api/projects/:id/agent/vision/loop` body `{brief, viewpoint?,
maxIterations? 1..5, maxSteps? 1..20, budgetTokens? 1..500, locale?}`.
Out-of-range caps are rejected bilingually with `AGENT_VISION_CAPS` (never
clamped). Empty brief → `AGENT_VISION_BRIEF`; bad viewpoint →
`AGENT_VISION_VIEWPOINT`.

1. `vision_brief_calls` converts the fa/en brief deterministically into typed
   tool calls. Room brief (`room`/`اتاق`, dimensions like `4x4` or `۴×۴`,
   small/large, `light`/`نور`, `spawn`/`نقطه`/`شروع`, optional
   `ceiling`/`سقف`) builds a 4×4×3 m room: floor + four walls + warm omni
   light + spawn (7 calls; optional ceiling). Other briefs map to
   platform/light/spawn/terrain calls.
2. Each iteration captures the real Play screenshot at the viewpoint, hashes
   it, runs `vision_critique` (checklist: requested parts present by vision
   tags, real non-empty screenshot, triangle budget) and writes a decision
   line to `.triadia/vision/decisions.jsonl`.
3. If the checklist fails, corrective calls run through the tool registry →
   Command Bus one transaction per tool (actor `agent`, tool id, cost 4/8,
   confirmed by the user starting the loop), capped by `maxSteps` and
   `budgetTokens`. A failed tool/command stops the loop with a bilingual
   error (scene at prior hash).
4. Loop stops on `done` (checklist passed), `stopped` (no corrections left
   and still failing), `max_iterations`, `budget_cap` or `failed`. The
   `VisionRun` (status, iterations with screenshot hash/bytes/critique/
   checks/corrections/tokens, totals, stop reason) is saved in
   `Project.agent.visionRuns` via `Command::SaveVisionRun` (exact Undo/redo
   inverse, validated by `AGENT_VISION`).
5. Every iteration returns its screenshot base64 for the UI; all corrective
   tool calls have audit entries; the final run id/hash/status is logged.

## UI

Assistant panel adds **Scene tools** (tool select, JSON args with units,
Preview, Run, result/Diff summary) and **Vision loop** (brief textarea,
viewpoint, iteration/budget caps, Capture Three.js preview, Capture Godot
Play, Run vision loop, image previews with checkpoint hash, iteration cards
with pass/fail checklist chips, critique, correction count, token spend,
stop reason and documented tolerance note) in fa RTL and en LTR.

## Validation / events

`AGENT_VISION` (unknown status, caps out of range, iterations over cap,
tokens over budget, duplicate run id), `AGENT_TOOL_*` errors above, plus
existing Command Bus validation. Server logs `agent.tool`,
`agent.vision.preview_capture`, `agent.vision.play_capture`,
`agent.vision.loop` and the per-iteration decision JSONL with screenshot
hashes and tool/command hashes (stage 32 extends the audit ledger).

## Known gaps

- The critique is a deterministic local checklist (vision-tagged parts,
  screenshot presence/size, budget) rather than an image-understanding model;
  wiring an external vision model with the user's own key is deferred.
- The room recipe is one deterministic template (dimensions, light, spawn,
  optional ceiling); free-form room layouts and furniture placement beyond
  the generic platform/light/spawn/terrain briefs are not generated yet.
- Three.js preview and Godot Play are compared with a documented image-diff
  tolerance, not pixel equality (different renderers/lighting).
- `generate_terrain` creates a 32-resolution 64×64 m terrain before
  generating; higher resolutions use the terrain panel.
