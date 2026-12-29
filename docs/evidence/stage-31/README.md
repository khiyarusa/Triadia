# Stage 31 evidence — agent scene tools and vision screenshot loop

All artefacts come from the running editor/server (`app-shell` + `ui/dist`),
real headless Chrome Three.js preview captures and real Godot 4.8 Play
captures on moz1.

## What was built

- **Typed scene tool registry** (`GET /api/projects/:id/agent/tools`,
  `tools.json`): 9 tools (`place_box`, `move_entity`, `rotate_entity`,
  `scale_entity`, `set_material`, `place_light`, `place_camera`,
  `generate_terrain`, `place_spawn`) with JSON-schema-like inputs, units
  (metres/degrees/ratio), ranges/enums/defaults, outputs, error codes,
  fa/en descriptions and examples, confirmation class and Command kinds.
  Strict Rust validation rejects out-of-range (`AGENT_TOOL_RANGE`, never
  clamped), unknown/missing/wrong type (`AGENT_TOOL_ARGS`), missing node or
  material, unknown tool; broad terrain needs confirmation. Execution
  `POST /api/projects/:id/agent/tools/run` previews or applies one atomic
  Command Bus batch with actor agent tool/cost audit + Diff + Undo.
- **Fixed viewpoints** (`top`, `front`, `player_eye`, `orbit`) computed
  deterministically from scene bounds in Rust and mirrored in
  `ui/src/lib/vision.ts`. Capture endpoint `POST .../agent/vision/capture`:
  `source:"play"` renders real Godot Play via
  `scripts/godot-vision-capture.gd` (xvfb opengl3 1280×720) and returns PNG
  base64 + blake3 hash; `source:"preview"` accepts real Three.js canvas
  capture from the UI, validates PNG and records hash/size. Fixed
  `run_godot_script` to pass the Godot binary through xvfb-run so captures
  work without DISPLAY.
- **Vision loop** `POST .../agent/vision/loop`: deterministic fa/en brief to
  tool-call recipe (small 4×4 room = floor + 4 walls + light + spawn, 7
  calls), per iteration real Play capture → hash → critique checklist
  (room parts, light, spawn, real screenshot, budget) → corrective tool
  transactions through Command Bus (capped steps/tokens) → re-capture;
  stop rules `done`/`stopped`/`max_iterations`/`budget_cap`/`failed`;
  iterations/corrections/tokens/stop reason saved as `VisionRun` in
  `Project.agent.visionRuns` via `Command::SaveVisionRun` (exact Undo
  inverse); decision JSONL with capture hashes/tool hashes in
  `.triadia/vision/decisions.jsonl`; server log events + audit entries.
- **UI**: Assistant panel adds Scene tools runner (tool select, JSON args,
  Preview, Run, Diff/audit result) and Vision loop section (brief,
  viewpoint, caps, Capture Three.js preview, Capture Godot Play, Run loop,
  image previews, iteration checklist cards, token spend, stop reason,
  tolerance note) in fa RTL / en LTR.
- **Docs**: `docs/AGENT-TOOLS.md`, stage 31 amendment in
  `docs/14-agent-tool-catalogue.md`.

## Evidence files

- `ui-flow.log`, `console.log` — weak slice: registry 9 tools + 4 viewpoints
  caps 5/20/500; UI tool preview "پیش‌نمایش: ۱ اضافه" then run `place_box`
  hash `b5700d86…`, audit tool=place_box cost=4, nodes 16→17; Undo exact
  initial hash `4beb6165…` nodes=16; Three.js preview capture before 125,525
  bytes hash `2c071b6c…`; Godot Play capture before 159,787 bytes hash
  `8b8023c1…`; vision loop run `vision-1-79ebff70` status=done iterations=2
  totalTokens=28 firstPassed=false lastPassed=true corrections=7 sceneNodes
  16→23 roomBoxes=5 lights=1 spawns=1 stop «The vision checklist passed…»;
  Three.js preview after 131,735 bytes hash `56c21e4e…`; console errors none.
- `agent-tools-{fa,en}.png`, `agent-vision-before-{fa,en}.png`,
  `agent-vision-after-{fa,en}.png`, `agent-vision-panel-fa.png`,
  `vision-before-{preview,play}-orbit.png`,
  `vision-after-{preview,play}-orbit.png` → `screenshots/stage-31-*.png`.
- `tools.json` — full typed registry with schemas/units/ranges/errors/
  examples fa+en.
- `vision-run.json` + `decisions.jsonl` — real saved VisionRun (2 iterations,
  28 tokens, 7 corrections, stop reason) and decision lines with capture
  hashes/chosen tool calls/loop_finished.
- `agent-path.log` — API proof: tool preview status 200 changed=true
  «1 entity added: Brief platform»; run status 200 hash 3b05e5e8→912450e0
  addedNodes=1 audit actor=agent tool=place_box cost=4; out-of-range 422
  `AGENT_TOOL_RANGE` fa/en rejected (never clamped); undo exact=true; broad
  terrain unconfirmed 409 `CONFIRMATION_REQUIRED`; audit place_box/light/
  spawn/agent_vision visible, total agent audit 9.
- `parity.log` — Three.js preview vs Godot Play at same IR + `orbit`
  viewpoint: before mean abs RGB diff 48.33/255, after 48.45/255 (tolerance
  ≤64/255 documented in `docs/AGENT-TOOLS.md`, software renderer/lighting
  differences, not pixel-identical); repeated Godot Play captures of same
  IR+viewpoint are byte-stable hash-equal (`tests.log` app-shell stage31).
- `tests.log` — full workspace green with `TRIADIA_REQUIRE_GODOT=1` (105
  suites ok, 0 failed): IR `agent_tools_tests` 4/4 incl. registry schema
  units/errors/examples, strict validation, fa/en brief parity,
  VisionRun round-trip + proptest ranges; Command Bus `stage31_tests` 2/2
  incl. terrain confirm + proptest random tool sequence undo exact hash;
  app-shell `stage31_tests` 2/2 HTTP registry/preview/execute/undo,
  out-of-range 422, preview capture, caps/brief/viewpoint 422, pixel-stable
  Play capture, golden room loop done (5 boxes/1 light/1 spawn, 28 tokens,
  decisions log), budget cap 5 stops at 4 tokens; all prior suites green.
- `ui-check.log` 0 errors (114 warnings), `ui-test.log` 26/26,
  `ui-build.log` exit 0, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Known gaps (honest)

- Critique is a deterministic local checklist (vision tags, screenshot
  presence/size, budget), not an external image-understanding model.
- Room recipe is one deterministic template (dimensions, light, spawn,
  optional ceiling); free-form room furniture/layouts are not generated.
- Three.js vs Godot compared with documented mean-diff tolerance (48.4/255
  measured, ≤64/255 allowed), not pixel equality; pixel stability is exact
  between Godot captures.
- `generate_terrain` creates a 32-resolution 64×64 m terrain before
  generating; higher resolutions use the terrain panel.

Next: stage 32.
