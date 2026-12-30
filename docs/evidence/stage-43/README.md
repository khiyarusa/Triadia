# Stage 43 evidence — code escape hatch

All artefacts come from the running editor/server (`app-shell` + built `ui/dist`),
real headless/Xvfb Godot 4.8 runs, the real exported Linux binary, and the
workspace test suite.

## What was built

- **Language surface**: optional safe `gdscript-safe-subset` modules stored in
  `Project.code` (`crates/ir/src/code.rs`) with AST parser/validator,
  translated fa/en errors+hints+line numbers, 4-space indentation, bounded
  `for range` loops, no `while`/recursion/files/network/engine APIs, and
  `history` snapshots per change.
- **Interpreter** (`crates/ir/src/code_interp.rs`): same AST runs in Rust for
  deterministic simulation/parity; API calls become typed inline effects
  (`AddScore`, `SetVar`, `PlaySound`, `TriggerGraph`, `Log`, `Spawn`).
- **Graph interop**: new graph nodes `action_call_code` (graph calls code) and
  `event_code` (code `api_trigger_graph` fires graph); `hybrid-demo` template
  + `hybrid_demo_code()` reproduce graph-only `behaviour-demo` state.
- **Command Bus**: `setCodeConfig` broad validating command with history
  snapshot capture, exact inverse, audit and fa/en Diff.
- **Agent tools**: `code_read` (read, 4 tokens) and `code_write` (edit,
  12 tokens, Broad confirmation) with 409 Diff preview gate.
- **Codegen/export**: `scripts/graph_runtime.gd` autoload includes validated
  user functions and `api_*` helpers; `mapping.json.code`; `TRIADIA_CODE_READY`;
  `on_start`/`on_tick`; `--graph-test=1`/`--graph-demo=1` parity; works for
  code-only projects too.
- **HTTP routes**: `GET /code`, `POST /code/preview`, `POST /code/apply`.
- **UI**: `ui/src/components/CodePanel.svelte` + `code.*` fa/en keys + Code
  rail tab: modules, syntax-highlighted editor with error-line highlight,
  autocomplete, translated inline errors, snippets, Diff/Apply/Undo, function
  list, version history/restore, API help, limits, Test with graph, Play hybrid.
- Docs: `docs/CODE.md`, `docs/14-agent-tool-catalogue.md` stage 43 amendment,
  `docs/11-security.md` §15.

## Evidence files

- `ui-flow.log`, `console.log`: real project `proj-19fda9ee` slice hash
  `804dd26bd8bf`; hybrid graph template applied via Command Bus `→24d124a00a05`;
  code panel fa/en 3 snippets/7 API help/empty state; add module starter valid
  `func on_start()`; typing `api_` shows 7 suggestions (e.g. `api_add_score`);
  unsafe `FileAccess.open("secret.txt")` shows translated fa error on line 2
  with hint and red line, same in en (`"FileAccess" on line 2 is not allowed in
  safe code…`), no raw compiler dump; graph-bridge snippet preview
  `1 code module(s) added` function `award_coin`; Apply `24d124a00a05→2cb9abeba056`;
  Test with graph shows «امتیاز ۲۴ · سکه ۲ · برد بله · خطای کد ۰»; edit to
  `api_add_score(15)` Apply captures history row 1 (`api_add_score(12)` source);
  Undo restores hash and source `api_add_score(12)`; Play hybrid running true
  with live `TRIADIA_GRAPH_FIRE` line; weak and ultra preset screenshots;
  console errors 0 (3 expected 409/422 preview responses counted).
- `code-api.log`: GET code language/snippets 3/API 7/limits 8 mod 8 KB 320 lines
  16 funcs 256 loop 5000 ops + translated runtime errors fa/en; unsafe preview
  422 `CODE_BANNED_API` line 2 message+hints fa/en rawCompilerText=false hash
  unchanged; hybrid graph template applied `→144344c69010`; preview hybrid
  code Diff `1 code module(s) added` valid function `award_coin` hash unchanged;
  unconfirmed apply 409 `CONFIRMATION_REQUIRED`; confirmed apply hash
  `144344c69010→f54b6f6a94b2` audit actor user kind `setCodeConfig`; hybrid
  simulate summary `score=24, coins=2, won=true, sounds=2, spawned=1,
  messages=["mission"], codeErrors=[]`, 5 frames/17 fires; changed code Apply
  Diff `Code module "Hybrid demo code" changed (5 → 5 lines, history 1 revision(s))`
  history first contains `api_add_score(12)`; Undo restores hash; agent
  unconfirmed 409 tool `code_write` cost 12 with Diff preview hash unchanged;
  confirmed audit actor agent tool `code_write` cost 12; catalogue has
  `code_read`+`code_write`.
- Screenshots `screenshots/stage-43-*.png` (21 files) + copies here:
  `code-empty-{fa,en}`, `code-editor-{fa,en}`, `code-autocomplete-fa`,
  `code-error-{fa,en}` (translated error fa/en), `code-snippet-fa`,
  `code-applied-fa`, `code-hybrid-test-fa`, `code-history-fa`,
  `code-play-{fa,en}`, `code-weak-{fa,en}`, `code-ultra-{fa,en}`,
  `hybrid-play-{fa,en}-{1,2}` (real Godot Play HUD fa RTL/en LTR showing hybrid
  sentences with `award_coin`/graph event, score 24 coins 2 won true, localized
  firing-node highlight).
- `code-hybrid-demo.gif` (533,265 bytes, 6 real UI frames: editor →
  autocomplete → translated error → snippet → hybrid test → history).
- `godot-play-{fa,en}.log` + `performance.log`: real Xvfb Godot 4.8 OpenGL3
  `--write-movie` 56 frames 1280×720 15 fps `--graph-demo=1` on hybrid project,
  exit 0 zero script errors, `codeReady=true`, 6 `TRIADIA_GRAPH_FIRE` lines
  each (including touch → `n_code` → event_code timer → spawn → win),
  17.5/16.6 s wall.
- `export-smoke.log`: real Linux export of hybrid project (artifact 76,037,672
  bytes, 8 files, sha256 `2f03274d…`, unsigned); exported binary
  `--headless --graph-test=1` in en and fa exit 0:
  `TRIADIA_CODE_READY:modules=1:functions=1:language=gdscript-safe-subset`,
  `TRIADIA_GRAPH_READY:active=hybrid-demo:…:locale=fa:rtl=true`,
  `TRIADIA_GRAPH_STATE:score=24.0:coins=2:won=true:sounds=2:spawned=1:messages=1:budgetExceeded=false:maxNodesInFrame=5`,
  `TRIADIA_GRAPH_TEST_DONE` — matching the Rust simulator and graph-only demo.
- `tests.log`: `TRIADIA_GODOT_BIN=… TRIADIA_REQUIRE_GODOT=1 cargo test
  --workspace --all-targets -- --test-threads=1` green, 141 ok result lines,
  0 failed: IR `code_tests` 7/7 (snippets/hybrid valid, translated validation
  cases, interpreter functions/branch/loop/effects + ops cap, hybrid demo
  parity, save/load+history identity, 32-case graph/code parity proptest,
  fuzzed code sandbox proptest), Command Bus `stage43_tests` 2/2 (preview/
  history/Undo/Redo/invalid reject + proptest undo-all), Codegen
  `stage43_tests` 2/2 (deterministic mapping/source + real headless Godot
  hybrid fa/en parity and code-only), app-shell `stage43_tests` HTTP
  code/agent/hybrid simulate/history; all prior suites green.
- `ui-check.log` 0 errors (160 warnings), `ui-test.log` 26/26,
  `ui-build.log` OK, `licence.log` 121 crates/96 npm + pins OK (no new external
  pin/dependency; safe subset approach avoided Monaco/LSP).
- Screenshot review: fa RTL error card/hint fits without overflow; en LTR
  matches; code area LTR inside RTL panel; Godot hybrid HUD shapes fa/en
  correctly.

## Known gaps

- Language is a safe GDScript subset (functions, vars, if, bounded for range,
  allowed API); `while`, arrays/dicts, classes, lambdas and engine calls are
  unsupported by design.
- Local variables are per call; persistent state uses graph variables via
  `api_get_var`/`api_set_var`.
- Editor is a lightweight local highlighter/completion, not an LSP server.
- Automatic entries are `on_start`/`on_tick` plus graph `action_call_code`;
  `on_event` is not auto-dispatched yet.
- Runtime ops cap is enforced in generated `api_*` helpers; pure loops are
  statically bounded rather than interrupted inside GDScript.
