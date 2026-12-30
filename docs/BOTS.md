# BOTS.md — automated playtest bots (stage 49)

## Goal and read-only contract

Seeded bots play the project so beginners find broken levels before friends
do: wander, explore, goal-seek, random-input fuzzer and replay. Bots **never
modify the project or scene**: they only report findings, markers and replay
files; any proposed fix still goes through the Command Bus with preview, Diff
and Undo. HTTP runs return the unchanged project hash; Godot runtime prints
`readOnly=true` and `projectUnchanged=true`.

## IR (`Project.bot`, skip-default)

`BotConfig`: `runs: Vec<BotRunConfig>` (max 8), `ciEnabled` (default true),
`timeBoxSecs` (1..120). Each run: `id`, `kind`
(wander/explore/goal_seek/fuzzer/replay), `seed`, `maxSeconds` 1..300,
`timeBoxSecs` 1..120, `softlockSecs` 1..60. Validation `BOT_*` fa/en errors and
time-box clamp warnings. Presets: `ci_quick` (2 short runs) and `full_suite`
(goal-seek/explore/wander/fuzzer fixed seeds). Command `SetBotConfig` is
broad, validating, exact inverse, fa/en Diff, confirmation and Undo.

## Rust deterministic simulator (`ir::playtest_bots`)

Builds a simple collision model from scene nodes (platforms/meshes, player
spawn, goal flag, stars/coins), runs at fixed 60 Hz with a deterministic LCG
seed and records every input (`move_x`, `move_z`, `jump`). Bots:

- **goal_seek** walks toward the goal (or nearest star) and jumps on cadence.
- **explore** picks unvisited 2 m cells ring by ring.
- **wander** changes random direction every 0.5–1.3 s with occasional jumps.
- **fuzzer** randomises movement/jump every ~0.18 s.
- **replay** replays recorded inputs without decisions.

Findings: `outcome` goal_reached / soft_lock / stuck / died / timeout;
`deaths`; `collected`; `progress_cells` + `explored_ratio`; `unreachable_areas`;
`stuck_points`; `soft_lock` detected when there is no new cell, star, or death
for `softlockSecs`; markers (start/goal/star/death/soft_lock) with fa/en
labels; `fps_dips` counted against the active preset frame budget (weak 33.3
ms, balanced/ultra 16.6 ms) as a deterministic budget estimate — real Play FPS
is recorded separately in Godot logs. Summaries are plain fa/en sentences
(e.g. "goal_seek bot got stuck near (0.6, 8.0) for more than 3s without
progress…" / «ربات goal_seek نزدیک … گیر کرد»). `run_injected_softlock_bot`
seals the player in a walled room with the goal outside for regression tests.

Replay file (`BotReplay`, version 1): kind, seed, preset, inputs and
`endStateHash`; `parse_replay` rejects wrong version/corrupt JSON;
`replay_bot` requires identical seed/inputs and reproduces the same outcome,
frames, end position and end-state hash.

CI mode: `run_bot_suite` runs configured runs (or quick preset if empty);
tests run the suite on the slice and platformer templates on every CI build
(`docs/evidence/stage-49/ci-bot-template-run.log`).

## API, agent tool and UI

HTTP: `GET /api/projects/{id}/bots` (config, presets, kinds, per-run reports,
CI suite, issues, read-only note); `POST .../bots/preview|apply`
(`botConfig`, 422 translated errors, confirmed apply saves + audits);
`POST .../bots/run` (optional ad-hoc kind/seed/maxSeconds/softlockSecs/
injectedSoftlock, or configured suite; returns reports, hash, `readOnly:
true`); `POST .../bots/replay` (replay object or JSON text → report).
Agent tool `run_bots` (read tier, 4 tokens, read-only) runs the suite and
returns reports/markers/replays; see `docs/14-agent-tool-catalogue.md`.

`BotPanel.svelte` (fa RTL / en LTR, copy under `bot.*`): presets, run editor
(kind/seed/maxSeconds/softlock + CI checkbox), Preview/Apply/Undo + Diff/
issues, Run bots / Run soft-lock demo, result tabs with outcome pills, plain
fa/en summary, stats (seed/frames/deaths/stars/FPS dips/markers), SVG marker
map, replay JSON editor + Run replay, read-only limit note. Rail tab
"Playtest bots" / «ربات‌های تست».

## Real Godot Play runtime (`scripts/bot_runtime.gd`)

Autoload active when `project.bot` is non-empty. Finds the player
`CharacterBody3D`, drives real `Input.action_press` actions
(move_left/right/forward/back/jump) per seeded kind per tick, tracks visited
cells, stuck frames, fall deaths and frame-time dips, and prints:
`TRIADIA_BOT_READY:runs=…:ci=…:preset=…:player=…:readOnly=true`,
`TRIADIA_BOT_REPORT:run=…:kind=…:seed=…:frames=…:outcome=…:newCells=…:
stuckFrames=…:softlock=…:fpsDips=…:fpsBudgetMs=…:markers=…:readOnly=true`,
`TRIADIA_BOT_TEST:runs=…:expected=…:readOnly=true:projectUnchanged=true:ok=…`.
`--bot-demo=1` drives auto inputs for visual Play capture;
`--bot-test=1` runs the headless suite and quits. `mapping.json.bots` records
config/kinds/CI suite/runtime file/readOnly.

## Honest limits

The Rust simulator is a 2D/3D box approximation for fast deterministic
reports; real physics/runtime behaviour is exercised by the Godot bot runtime
and bots tolerate physics variance. `fps_dips` in Rust is a preset-budget
heuristic, not a GPU measurement; real Play logs record frame-time dips (weak
software-GL hosts in particular). The Godot bot drives standard movement/jump
input actions via simple seeded patterns, not a full navmesh pathfinder;
replay of an ad-hoc injected-softlock run differs in level layout from the
normal project (injected soft-lock is a test fixture). Reports flag stuck
spots and unreachable areas as markers for a human/agent to review; fixes are
never applied automatically.

## Tests

`ir/tests/playtest_bots_tests.rs` (6: presets/determinism/read-only,
injected soft-lock, replay end-state, save/load identity, CI template suite,
seeded run-twice/replay proptest), `command-bus/tests/stage49_tests.rs`
(2 incl undo-all proptest), `codegen/tests/stage49_tests.rs` (2 incl real
headless Godot fa/en bot-test markers), `app-shell/tests/stage49_tests.rs`
(HTTP report/preview/apply/undo/run read-only deterministic/replay/injected
softlock/bad replay/agent catalogue).
