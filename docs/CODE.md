# Code escape hatch (stage 43)

Optional safe code for users who outgrow blocks. Zero-code games keep working
exactly as before; code is stored in the project IR with history and only
touches the game through declared `api_*` helpers shared with the stage 42
behaviour graph.

## Language decision

Chosen language: **`gdscript-safe-subset`**, a statically validated subset of
GDScript compiled into the generated Godot runtime autoload. Why:

- Godot (MIT) is the pinned engine/export runtime; user code needs zero extra
  runtime, no WASM toolchain or new dependency on moz1 (disk tight), and works
  identically in Play and export.
- A strict subset can be parsed and validated in Rust (`crates/ir/src/code.rs`)
  into an AST, translated into beginner fa/en hints, and interpreted by a
  matching Rust simulator (`crates/ir/src/code_interp.rs`) for parity tests
  without running a full compiler.
- It deliberately lacks files, network, OS/engine APIs, `while` loops,
  recursion and unbounded loops, satisfying the stage 41 sandbox rules.

No new external pin/library was added (no Monaco/LSP server); the editor is a
lightweight Svelte code area with Rust-provided analysis, suggestions and error
translation.

## IR model (`crates/ir/src/code.rs`)

- `CodeConfig { schemaVersion: 1, modules }` stored skip-default on
  `Project.code`.
- `CodeModule`: id, fa/en name, language `gdscript-safe-subset`, source,
  enabled, `history: CodeSnapshot[]` (revision, source, fa/en summary; max 20).
- Supported constructs: top-level `func name(params):` (max 16 functions,
  4 params), `var name = expr`, `name = expr`, `+= -= *= /=`, `if/elif/else`,
  bounded `for i in range(a, b):` (constant bounds, span ≤ 256, total loop
  work ≤ 2048, nesting ≤ 2), `return`, `pass`, `break`, `continue`, calls.
  Expressions: numbers, strings, booleans, null, variables, `+ - * / %`,
  comparisons, `and/or/not`, parentheses, calls.
- Only allowed calls: `api_add_score(amount)`, `api_get_var(name)`,
  `api_set_var(name, value)`, `api_play_sound(hook)` (12 SFX hooks only),
  `api_trigger_graph(event, payload="")`, `api_log(text)`, `api_spawn(tag)`,
  safe builtins (`str`, `int`, `float`, `bool`, `min`, `max`, `clamp`) and
  user functions defined in the same/other enabled module (unique names,
  acyclic call graph). Entry conventions: `on_start()`, `on_tick(delta)`.
- Limits: 8 modules, 8 KB source, 320 lines, line ≤ 200 chars, 4-space
  indentation, 5000 runtime operations per call.
- Banned identifiers (`OS`, `FileAccess`, `DirAccess`, `HTTPRequest`,
  `HTTPClient`, `StreamPeer*`, `TCPServer`, `UDPServer`, `WebSocketPeer`,
  `ResourceLoader`, `ResourceSaver`, `ProjectSettings`, `Engine`, `ClassDB`,
  `Input`, `DisplayServer`, `RenderingServer`, `PhysicsServer`,
  `NetworkedMultiplayer`, `get_tree`, `get_node`, `get_parent`, `queue_free`,
  `preload`, `load`, `print`, `while`) are rejected before parsing with
  translated fa/en `CODE_BANNED_API` messages and hints.
- Errors (`CODE_SYNTAX`, `CODE_INDENT`, `CODE_TOP_LEVEL`, `CODE_UNKNOWN_VAR`,
  `CODE_UNKNOWN_CALL`, `CODE_API_ARGS`, `CODE_LOOP_FORM`, `CODE_LOOP_LIMIT`,
  `CODE_RECURSION`, `CODE_DUPLICATE_FUNCTION`, `CODE_BAD_NAME`,
  `CODE_TOO_LONG`, `CODE_LANGUAGE`, …) carry fa/en message + beginner hint +
  line number; raw compiler dumps are never shown. Runtime errors are mapped
  by `translate_runtime_error` to the same plain-language style.
- `SetCodeConfig` Command Bus command: broad (confirmation required),
  validates, records a history snapshot of the previous source on change,
  exact inverse, audit entry; invalid code never changes the project hash.
- `code_report(project)` returns modules, per-module analysis (functions, line
  numbers, entry flags), issues, 3 validated snippets with explanations, API
  help and limits.

## Graph <-> code interop

- Graph action `action_call_code` (node text = function name) calls a user
  function from the graph; new graph event `event_code` (text = event name)
  is fired by `api_trigger_graph(event)`.
- `hybrid-demo` graph template + `hybrid_demo_code()`: coin touch triggers
  `award_coin()` in code, which adds 12 score via the connected value logic
  (code `api_add_score(12)`), increments `coins` through graph variables, plays
  `pickup` and triggers the graph event `start_timer` which starts the wave
  timer and spawns a box. Result matches graph-only `behaviour-demo`:
  score 24, coins 2, won true, 2 sounds, 1 spawn, `mission` message.
- Both directions are bounded: call depth ≤ 8, graph per-frame node budget
  still applies, API ops capped per call/tick; code errors stop effects safely
  and are reported without crashing the maker or game.

## Runtime and export (`crates/codegen/src/graph_script.rs`)

- When a graph or code module is active, codegen emits
  `scripts/graph_runtime.gd` autoload; validated user functions are injected
  with tabs normalized and `api_*` helpers implemented on the autoload:
  `api_add_score`, `api_get_var/set_var` on graph variables,
  `api_play_sound` restricted to `SFX_HOOKS`, `api_trigger_graph` firing
  `event_code` nodes, `api_log`, `api_spawn` (spawns a visible box when not
  headless).
- `on_start()` runs once at startup; `on_tick(delta)` runs each frame in the
  same order as the Rust simulator; `TRIADIA_CODE_READY` reports modules and
  function count; `--graph-test=1` checks hybrid/code-only state; `--graph-demo=1`
  drives the hybrid coin demo for Play evidence.
- `mapping.json.code` records language, runtime file, module metadata,
  function names, allowed API and limits.
- Play (server `play/start`) already passes `--graph-demo=1` when a graph is
  active; the exported Linux binary run with `--graph-test=1` reproduces the
  same `TRIADIA_GRAPH_STATE` in fa/en (see evidence).

## HTTP routes

- `GET /api/projects/{id}/code` — report + hash + graph sentences.
- `POST /api/projects/{id}/code/preview` — `{codeConfig}` → Command Bus
  preview Diff, per-module analysis or 422 translated issue(s) with hints and
  line numbers.
- `POST /api/projects/{id}/code/apply` — `{codeConfig, confirmed, actor?}`;
  applies `setCodeConfig`; agent path enforces edit tier and returns 409
  `CONFIRMATION_REQUIRED` with Diff preview until confirmed.

## Agent tools

- `code_read` (read tier, 4 tokens, read-only) and `code_write` (edit tier,
  12 tokens, Broad confirmation, `setCodeConfig`) added to the agent-tools
  catalogue; agent writes use `/code/apply` with `actor.kind = "agent"` and
  audit actor/tool/cost.

## UI (`ui/src/components/CodePanel.svelte`, keys `code.*`)

Code rail tab: module tabs with add/delete/rename/enable, syntax-highlighted
editor with line numbers, error-line highlight and synchronized overlay,
autocomplete suggestions from the allowed API/builtins/user functions,
translated inline errors with hints, snippets with explanations, Diff preview
+ Apply/Undo, function list, version history with restore, safe API help and
limits, "Test with graph" simulation result, and "Play hybrid"/stop button.
All labels are fa/en; code itself is LTR inside the RTL-aware panel.

## Known gaps

- Language is a safe GDScript subset, not full GDScript; `while`, arrays,
  dictionaries, classes, lambdas, signals and arbitrary engine calls are
  intentionally unsupported.
- Code modules store functions/variables locally per call; persistent state
  goes through graph variables (`api_get_var`/`api_set_var`) rather than
  globals.
- Syntax highlighting/autocomplete is a lightweight local editor, not an LSP
  server; suggestions cover allowed API/builtins/user functions, not full
  type inference.
- `on_event(event, payload)` is accepted as a normal function but automatic
  dispatch is only `on_start`/`on_tick` plus `action_call_code`; graph events
  fired by code go through `event_code` nodes.
- Runtime ops cap is enforced in the generated `api_*` helpers; pure loops are
  statically bounded (≤ 256 per loop, ≤ 2048 total work) instead of an
  instruction-count interrupt inside GDScript.
