# TEMPLATES.md — template anatomy, FPS template and versioning (stage 22)

Product name tentative **Triadia** (no suffix, unconfirmed).

## 1. What a template is

A template is a deterministic **IR recipe** expanded through the Command Bus in
one transaction. It produces ordinary scene entities, components, barrels/behaviours,
combat/AI/state-UI/animation configuration and `fps` settings — there is no
sealed demo scene or hidden file. After creation every node, pickup, enemy,
HUD widget, menu screen and tutorial card is editable or deletable with the
normal editor/agent tools, and one Undo restores the exact pre-template project
hash.

Recipes live in Rust (`crates/ir/src/fps.rs`) and use stable UUID-shaped ids
derived from `<project-id>:fps-<variant>` so regenerating from the recipe
reproduces byte-identical IR/codegen. `create_from_template` still supports
`blank` and `slice`; the FPS template is applied through
`applyFpsTemplate` so existing projects can be converted in one undoable step.

## 2. FPS template variants

- **`waves` — Enemy waves arena / میدان موج دشمن**:
  24×24 warehouse shell (floor, four walls, roof beams, four cover crates, two
  pillars, directional sun + two warm omni lamps = 3 lights within the weak
  4-light budget), FPS player capsule/controller, three pickups (health, ammo,
  rifle) wired into `combat.pickups`, four enemy spawn points, four AI enemies
  (`chaser`/`guard` brains from stage 18, 60 HP / 6 damage), four HUD widgets
  (health bar, ammo counter, score, wave), default menus/settings/save config,
  starter combat weapons, starter animation graph, and six bilingual tutorial
  cards. Goal: reach `scoreGoal` (default 12) across `totalWaves` (3) waves of
  `waveSize` (4) enemies.
- **`range` — Target range / میدان تیراندازی هدف**:
  same warehouse/pickups/HUD/menus/controller with five static targets and no
  AI enemies, for tuning sensitivity, FOV, ADS and crosshair in safety.

Budget defaults: weak enemy cap is 12 (`ai::enemy_budget`), lights cap 4;
`validate_fps` emits `FPS_ENEMY_BUDGET` when a wave exceeds the preset cap. The
recipe uses 3 lights and 4 enemies, leaving headroom for user additions.

## 3. FPS controller and settings (`Project.fps`)

`Project.fps` (skip-default `FpsConfig`) stores:

- `controller`: mouse sensitivity (0.1–10), FOV (50–120), invert-Y, toggleable
  head-bob + amount, sprint multiplier, crouch/stand height, lean stub,
  footstep hooks, controller support, touch controls.
- `viewmodel`: sway, ADS stub + ADS FOV, muzzle flash, reload hooks, gun offset.
- `crosshair`: style (`dot`/`cross`/`ring`/`none`), size, gap, hex colour,
  opacity, hit marker.
- `waves`: mode, enabled, wave size, total waves, spawn interval, target count,
  target distance, score goal.
- `tutorialCards`: bilingual title/body, target entity, tag.

Validation codes (fa/en): `FPS_TEMPLATE_VERSION`, `FPS_TEMPLATE_VARIANT`,
`FPS_TEMPLATE_PLAYER`, `FPS_CONTROLLER_RANGE`, `FPS_VIEWMODEL_RANGE`,
`FPS_CROSSHAIR`, `FPS_WAVES_RANGE`, warning `FPS_ENEMY_BUDGET`, `FPS_TUTORIAL`.

## 4. Generated runtime (`scripts/fps_runtime.gd`, autoload `FpsRuntime`)

When the template is active codegen emits the runtime and
`mapping.json.fps`. It:

- creates/owns a first-person `Camera3D` child of the player (no third-person
  camera node in the template), captures the mouse, applies sensitivity/FOV/
  invert-Y, and handles mouse + gamepad right-stick + touch right-half drag
  look; Esc releases the mouse.
- applies crouch capsule/eye height (`C`), sprint via the existing run action,
  head-bob on/off + amount, and emits `TRIADIA_FPS_FOOTSTEP` step hooks.
- builds the weapon viewmodel (simple gun mesh) with sway, ADS rig/FOV,
  muzzle flash and reload markers; combat runtime still handles firing, hitscan,
  ammo, reload timing and feedback from stages 19 settings (shake/flash toggles).
- draws the crosshair overlay (`dot`/`cross`/`ring`/`none`, colour/opacity/gap,
  hit marker).
- builds touch buttons (sprint/crouch/reload/ADS) when touch controls are on.
- emits `TRIADIA_FPS_READY`, `TRIADIA_FPS_VIEWMODEL`, `TRIADIA_FPS_CROSSHAIR`,
  `TRIADIA_FPS_MODE`, `TRIADIA_FPS_TUTORIAL`, `TRIADIA_FPS_TOUCH` and test
  markers. `--fps-test=1` runs a deterministic look/ADS/muzzle/reload/crouch/
  crosshair/settings self-test and quits; `--fps-demo=1` drives look/fire/reload/
  crouch for Play captures (also available from server Play `fpsDemo: true`).

Known stub boundaries: lean is a config/flag stub, ADS changes FOV/viewmodel
placement (not a full animation), the gun model is a simple procedural mesh
replaceable with an imported asset, and touch input is validated by config/
self-test + runtime builder (no physical touchscreen on moz1).

## 5. Template versioning

`FPS_TEMPLATE_VERSION = 1`. `updateFpsTemplate` never replaces the scene or
resets settings: `upgrade_template_preserving_edits` bumps `templateVersion`
when older and appends only tutorial cards missing by id. Scene node names,
colours, controller values, crosshair and wave settings survive untouched;
the update itself is one Undo step.

## 6. Tutorial cards

Six cards (`tut-controller`, `tut-viewmodel`, `tut-waves`, `tut-pickups`,
`tut-hud`, `tut-accessibility`) explain each system in fa/en inside the FPS
panel. Clicking a card selects its target entity in the scene so beginners
learn by editing real IR.

## 7. Commands, API, agent tools and UI

- Commands: `applyFpsTemplate { variant }`, `setFpsConfig { fps }`,
  `updateFpsTemplate {}` — atomic, validation-gated, exact inverses, fa/en Diff;
  agent actors need Broad confirmation and are audited; preview/Diff/Undo.
- API: `GET /api/fps/library`, `GET /api/projects/:id/fps`, Play
  `fpsDemo: true` → `--fps-demo=1`.
- Agent tools: `fps_create_template` (18, Broad),
  `fps_configure_controller` (8, Broad), `fps_configure_viewmodel` (8, Broad),
  `fps_update_template` (6, Broad). Catalogue amended.
- UI: **FPS / اول‌شخص** rail panel (variant picker + one-click create, template
  version/update, controller/viewmodel/crosshair/waves editors, tutorial cards,
  validation issues).

## 8. Evidence and playtest notes

See `docs/evidence/stage-22/README.md`: real editor fa/en screenshots, Godot
headless self-test, Play frames with HUD/crosshair/viewmodel/arena, exported
Linux build smoke, weak-profile timing, agent Diff/confirmation/audit/Undo and
test logs.

Balance defaults (playtest notes): 100 HP + 25 armor, pistol 12-round magazine,
enemy 60 HP / 6 damage, 4 enemies in a 24×24 arena with cover so a wave lasts
roughly 20–30 s at normal movement; pickups restore 25 HP / 24 ammo / rifle.
Wave size 4 is below the weak cap 12; range mode has score goal 5.

Known gaps: navigation bake on the warehouse template currently reports
`TRIADIA_NAV_BAKED: polygons=0` in headless/Play on moz1, so enemy pathfinding
on that arena needs a navmesh recipe follow-up (brains/spawns/HUD/template
entities are present); wave/range progression is marker/score driven on top of
stage 18/19 systems rather than a dedicated wave-spawner manager with win
banners; lean/ADS/gun model are documented stubs; touch controls are validated
by config/self-test and button builder (no physical touchscreen on moz1).
Linux exported build smoke is included locally; CI export-slice and
windows-clean-run cover FPS Windows exe and Android APK smoke.
