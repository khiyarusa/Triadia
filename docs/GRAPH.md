# Visual behaviour graph (stage 42)

The behaviour graph is the shared no-code behaviour IR (`crates/ir/src/graph.rs`,
`crates/ir/src/graph_sim.rs`). One `GraphConfig` in `Project.graph` is the source
of truth for the graph editor, sentence view, agent tools, preview/Play debug
and Godot export; dialogue (stage 35) and the code escape hatch (stage 43) reuse
the same typed pins, variable/timer model and action semantics.

## IR model

- `GraphConfig { schemaVersion: 1, graphs, activeGraphId, layoutRtl }` stored
  skip-default on `Project`, so projects without graphs stay byte-identical.
- `BehaviorGraph`: id, fa/en name and description, optional templateId,
  `nodes`, `edges`, `variables`, `timers`.
- `GraphNode`: id, catalog kind, typed params (`var`, `op`, `amount`, `flag`,
  `text`, `seconds`, `value`) and `x`/`y` layout position.
- Node kinds (18): events `event_start`, `event_tick`, `event_touch`,
  `event_key`, `event_timer`; conditions `condition_compare`,
  `condition_chance`; actions `action_score`, `action_set_var`,
  `action_sound`, `action_spawn`, `action_text`, `action_timer`,
  `action_win`, `action_restart`; value constants `value_number`,
  `value_bool`, `value_text`.
- Typed pins (`exec`, `number`, `bool`, `string`) from `node_catalog()` shared
  by validator and UI. Connections are output → input, same type, no self-link,
  one connection per input pin, acyclic exec flow. Wrong-type connections are
  refused in the UI and rejected by validation (`GRAPH_BAD_EDGE`).
- Variables: id, fa/en name, kind (`number`/`bool`/`string`), initial value,
  scope (`game`/`scene`). Timers: id, fa/en name, seconds 0.05–3600,
  repeating.
- Limits: 16 graphs, 64 nodes, 128 edges, 32 variables, 16 timers, 256 op
  analogy via graph bounds; sound actions only accept the 12 existing game SFX
  hooks (no invented audio assets).
- Validation errors block `setGraphConfig` and saving a runnable graph;
  warnings (unreachable nodes, per-frame budget) stay visible.

## Sentence view + round-trip

`graph_sentences(graph, fa)` walks events in deterministic position/id order
and emits plain Persian/English sentences, e.g.:

- fa: «وقتی بازی شروع شد، پیام mission را نشان بده.»
- en: `When the player touches "coin", if Coins is at least 2 then win the game.`

`parse_sentences(sentences, locale, …)` maps the same sentences back to a
graph (linear chains: one event, optional compare/chance condition with true
branch, sequential actions). Property tests generate random linear graphs in
both locales, parse the sentences back, assert validation passes, sentences are
identical and deterministic simulation outcomes match. Else-branches and
multiple events per sentence are not reconstructed by the parser (known gap).

## Command Bus, audit and agent tools

- `setGraphConfig { graph }` is a broad command: validating, exact inverse,
  fa/en Diff summary (`Graph nodes changed…`, RTL layout change), audit entry
  with command kind and actor, Undo/Redo. Invalid graphs are rejected with
  `GRAPH_*` codes and leave the hash unchanged.
- Agent tools in `agent-tools` catalogue: `graph_read` (read tier, 4 tokens,
  read-only report) and `graph_write` (edit tier, 12 tokens, Broad
  confirmation, `setGraphConfig`). Agent writes go through
  `/api/projects/{id}/graph/apply` with `actor.kind = "agent"`: unconfirmed
  requests return `409 CONFIRMATION_REQUIRED` with the Diff preview; confirmed
  writes record actor/tool/cost in the audit log.

## Simulation and performance guard

`graph_sim::simulate_graph` is a deterministic 60 Hz evaluator (start once,
explicit touch/key inputs, tick events each frame, timers in seconds,
deterministic chance). It enforces the active preset's per-frame node budget
(weak 24, balanced 64, ultra 128) and returns a debug timeline of
`firingNodeIds`, score, messages, sounds, spawned tags, variables and
budget-exceeded flag. The UI debug timeline and Godot `TRIADIA_GRAPH_FIRE`
live-debug lines come from the same semantics. `graph_report` exposes the
budget, estimate and bilingual over-budget warning linked to the stage 37
profiler (frame time/entity budgets).

## Godot runtime and export

- Codegen emits `scripts/graph_runtime.gd` autoload when a graph is active,
  adds `graph` to `mapping.json` (active graph, variables/timers/nodes/edges,
  fa/en sentences, localized node labels, frame budget) and writes
  `TRIADIA_GRAPH_READY` at startup.
- Runtime mirrors the Rust evaluator: start/tick/touch/key/timer events,
  compare/chance conditions, score/set-var/sound/spawn/text/timer/win/restart
  actions, typed number/text value nodes, per-frame budget cap, spawn boxes for
  `action_spawn`, and bilingual HUD with persistent recent firing-node
  highlight. In normal Play it triggers touch nodes by player proximity to
  nodes in the matching tag group and key actions via input; `--graph-demo=1`
  runs a scripted coin demo for visual evidence; `--graph-test=1` prints
  `TRIADIA_GRAPH_STATE`/`TRIADIA_GRAPH_TEST_DONE` for headless parity tests.
- Platformer/Play launch passes `--graph-demo=1` when the graph is active so
  the Graph panel's live debug poll (reading `TRIADIA_GRAPH_FIRE` lines from
  `play/status`) highlights firing nodes during real Godot Play.
- Tests compare Rust `simulate_demo` with Godot headless in fa and en and run
  the generated project; the exported Linux binary also runs `--graph-test=1`
  with the same state (see evidence).

## UI (`ui/src/components/GraphPanel.svelte`, keys `graph.*`)

Graph rail tab: 4 reusable templates, draft editing with live Diff preview and
Apply/Undo, SVG node canvas with drag, colored typed pins and local type-safe
connections, reject message for wrong types, node inspector per kind, add-node
palette, variable/timer editors, copy/paste downstream subgraph, RTL layout
toggle, expand-to-full-panel editor, fa/en sentence view, debug timeline and
Debug in Play with firing-node highlight, preset budget card, and validation
issues. All copy is localised, fa RTL and en LTR, no hard-coded strings.

## HTTP routes

- `GET /api/projects/{id}/graph` — config, active graph, sentences fa/en,
  issues, budget, node catalogue, templates, ops/kinds/keys/sound hooks,
  limits, hash.
- `POST /api/projects/{id}/graph/preview` — `{graphConfig}` → Command Bus
  preview Diff, sentences, issues, budget, hash unchanged.
- `POST /api/projects/{id}/graph/apply` — `{graphConfig, confirmed, actor?}`;
  agent path enforces edit tier and 409 confirmation with Diff preview.
- `POST /api/projects/{id}/graph/simulate` — `{graphId?, budget?}` → demo
  timeline, fires, summary, sentences.

## Known gaps

- Sentence parser round-trips linear single-event chains (condition true branch
  + sequential actions); else-branch reconstruction, chance and multi-event
  sentence parsing are not implemented (sentence generation shows them).
- Touch events in live Play use a simple proximity/tag-group trigger and key
  actions use `ui_accept`; full collision-signal wiring for arbitrary entities
  is limited to the tag group convention plus the scripted `--graph-demo=1`.
- Scripted `--graph-demo=1` touches are timed for showcase/evidence, not player
  input; headless `--graph-test=1` and Rust simulation cover deterministic
  state parity.
- Variable scope (`game`/`scene`) is stored/validated but both currently
  behave as graph-instance variables at runtime.
- Chance percentages are deterministic per tick/node id in both evaluators
  (not a random source) for reproducible tests and replays.
