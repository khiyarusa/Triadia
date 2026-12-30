# Stage 42 evidence — visual scripting graph

All artefacts come from the running editor/server (`app-shell` + built
`ui/dist`), real headless/Xvfb Godot 4.8 runs, and the real exported Linux
binary, plus the workspace test suite.

## What was built

- **Shared behaviour IR** (`crates/ir/src/graph.rs`,
  `crates/ir/src/graph_sim.rs`): `GraphConfig` skip-default on `Project`,
  behaviours with events/conditions/actions/value constants (18 node kinds),
  typed pins (`exec`, `number`, `bool`, `string`), compare/set ops, variables
  (number/bool/string, initial, scope), timers, validation with fa/en
  `GRAPH_*` errors and unreachable/budget warnings, 4 reusable templates
  (`coin-collect`, `timer-spawn`, `score-win`, `behaviour-demo`), fa/en
  sentence generation + linear sentence parser round-trip, deterministic 60 Hz
  simulator with debug timeline and per-preset per-frame node budget
  (weak 24 / balanced 64 / ultra 128) linked to profiler.
- **Command Bus**: `setGraphConfig` (broad, validating, exact inverse, fa/en
  Diff summary incl. RTL layout change, audit entry).
- **Agent tools**: `graph_read` (read, 4 tokens) and `graph_write` (edit,
  12 tokens, Broad confirmation, `setGraphConfig`); HTTP agent path returns
  409 `CONFIRMATION_REQUIRED` with Diff preview until confirmed.
- **Codegen/export**: `scripts/graph_runtime.gd` autoload when a graph is
  active, `mapping.json.graph` (graphs, sentences fa/en, localized node
  labels, variables/timers/nodes/edges, frame budget), bilingual HUD with
  firing-node highlight, `TRIADIA_GRAPH_READY/FIRE/STATE/TEST_DONE`, live
  proximity/key triggers in Play, `--graph-demo=1` scripted Play demo and
  `--graph-test=1` headless parity.
- **HTTP routes**: `GET /graph`, `POST /graph/preview`, `POST /graph/apply`,
  `POST /graph/simulate`.
- **UI**: `ui/src/components/GraphPanel.svelte` + `graph.*` fa/en i18n keys +
  Graph rail tab: templates, draft Diff/Apply/Undo, expandable SVG graph
  editor with drag, colored typed pins and local type-safe refuse, node
  inspector, add-node palette, variable/timer editors, copy/paste subgraph,
  RTL layout toggle, sentence view fa/en, debug timeline and Debug in Play
  highlighting firing nodes, budget card.
- Docs: `docs/GRAPH.md`, `docs/14-agent-tool-catalogue.md` stage 42 amendment.

## Evidence files

- `ui-flow.log`, `console.log`: real project `proj-b4703452` slice hash
  `1bbccdde0840`: empty graph panel fa/en 4 templates; template preview
  12 nodes/9 edges/3 fa sentences with Diff and hash unchanged; Apply
  `1bbccdde0840→0c266bd70229`; sentence view fa/en; typed pin rejection
  `number ← string` edges still 9; add node + exec connect preview, Apply
  `0c266bd70229→889f5d06e507` nodes 12→13 edges 9→10; UI Undo restored hash,
  nodes 12 edges 9; copy/paste subgraph nodes 12→19 edges 9→15 preview; RTL
  layout toggle preview; debug timeline fired nodes highlighted (6 nodes,
  score 24 won true); Debug in Play running=true with 6 live
  `TRIADIA_GRAPH_FIRE` lines and 3 highlighted nodes; weak and ultra preset
  budget card (ultra 128 max, estimate 2, within budget); console errors 0.
- `graph-api.log`: GET graph catalogue 18/templates 4/limits/budget 64/4 pin
  kinds/12 sound hooks; preview Diff + 3 fa/en sentences hash unchanged;
  unconfirmed apply 409; confirmed apply hash `a2798c44cef0→a035e3f23be1`
  audit actor user kind `setGraphConfig`; simulate demo summary
  `score=24, coins=2, won=true, sounds=2, spawned=1, messages=1,
  maxNodesInFrame=6, budgetExceeded=false`, 5 frames/19 fires; invalid pin
  preview 422 `GRAPH_BAD_EDGE` `Pin types do not match: number cannot connect
  to exec.` hash unchanged; undo restores hash; agent unconfirmed 409
  `CONFIRMATION_REQUIRED` tier edit cost 12 tool `graph_write` with Diff
  preview; confirmed audit actor agent tool `graph_write` cost 12; agent tool
  catalogue has both graph tools.
- Screenshots `screenshots/stage-42-*.png` (26 files) + copies here:
  `graph-empty-{fa,en}`, `graph-template-preview-{fa,en}`,
  `graph-sentences-{fa,en}`, `graph-pin-reject-fa`,
  `graph-edit-preview-fa`, `graph-applied-fa`, `graph-undone-fa`,
  `graph-paste-preview-fa`, `graph-layout-rtl-fa`,
  `graph-debug-{fa,en}`, `graph-debug-state-fa`,
  `graph-play-debug-{fa,en}`, `graph-play-debug-state-fa`,
  `graph-weak-{fa,en}`, `graph-ultra-{fa,en}`,
  `graph-play-{fa,en}-{1,2}` (real Godot Play HUD fa RTL/en LTR, firing
  localized names highlighted, win state).
- `graph-behaviour-demo.gif` (243,863 bytes, 4 real UI frames: template
  preview → sentences → debug timeline → Play live debug).
- `godot-play-{fa,en}.log` + `performance.log`: real Xvfb Godot 4.8 OpenGL3
  `--write-movie` 56 frames 1280×720 15 fps `--graph-demo=1`, exit 0 zero
  script errors, 6 `TRIADIA_GRAPH_FIRE` lines each (start, touch+score,
  timer+spawn, second touch, second spawn, third touch → win), 17.0/18.0 s
  wall; fa log shows localized firing names and score 24 coins 2 won true.
- `export-smoke.log`: real Linux export of graph project (artifact
  76,035,688 bytes, 8 files, sha256 `5c39e2b7…`, unsigned) and the exported
  binary run with `--headless --graph-test=1` (en and fa locale) exit 0 with
  `TRIADIA_GRAPH_READY … locale=fa:rtl=true` and
  `TRIADIA_GRAPH_STATE:score=24.0:coins=2:won=true:sounds=2:spawned=1:messages=1:budgetExceeded=false:maxNodesInFrame=6`
  matching the Rust simulator and generated-project headless test.
- `tests.log`: `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green, 137 ok result lines,
  0 failed: IR `graph_tests` 5/5 (templates/validation/typed pins/budget/
  save-load + 40-case proptest sentence round-trip semantics in fa/en),
  Command Bus `stage42_tests` 2/2 (preview Diff/Undo/Redo/invalid reject +
  proptest undo-all sequences hash restore), Codegen `stage42_tests` 2/2
  (deterministic mapping/script + real headless Godot fa/en selftest matching
  Rust simulation), app-shell `stage42_tests` HTTP graph API/agent gate, all
  prior stage suites including Godot/pin tests.
- `ui-check.log` 0 errors (157 warnings), `ui-test.log` 26/26,
  `ui-build.log` vite build OK, `licence.log` 121 crates/96 npm + pins OK
  (no new external pin; workspace crate list unchanged).
- Screenshot review: expanded graph editor readable at 1280×720 fa RTL/en
  LTR; weak and ultra budget passes checked; Godot Play HUD fa/en shapes
  correctly with Vazirmatn fallback.

## Known gaps

- Sentence parser round-trips linear single-event chains (condition true
  branch + sequential actions); else-branches, chance and multi-event
  sentences are generated/displayed but not reconstructed by the parser.
- Live Play touch uses tag-group proximity fallback and key via `ui_accept`;
  arbitrary collision signals are not wired yet; `--graph-demo=1` scripted
  touches are showcase/evidence only.
- Variable scope (`game`/`scene`) stored/validated but both behave as graph
  instance variables at runtime.
- Chance is deterministic per tick/node id (not random) for replayable tests.
