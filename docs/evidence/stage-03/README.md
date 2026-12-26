# Stage 03 evidence — Editor shell: near-full canvas, fa/en

- Real app: Rust `app-shell` serving the Svelte 5 `ui/dist` build at
  `127.0.0.1:43113`; all screenshots/logs below come from that running
  artifact via `scripts/capture-stage03.mjs` (headless Chromium, 1280×720).
- Layout: top bar 46 px, status strip 30 px, 48 px icon rails, floating
  collapsible hierarchy (left) and tabs (inspector/assets/behaviors, right)
  drawers over the canvas. Measured canvas **1184×644 px = 92.5% width ×
  89.4% height** at 1280×720 (`layout-metrics.log`), above the ≥80% budget.
- RTL: at `fa`, hierarchy rail moves to x=1232 (inline-start right) and
  tools rail to x=0; drawers mirror (`drawer-left x=968`, `drawer-right
  x=48`). Locale fa→en IR hash unchanged (`11ce3288e012`/`c8e3f9b6fad8` in
  the captured runs; `layout-metrics.log` records `true`).
- i18n: Persian-first human copy + complete English; `missingKeys()` parity
  test and schema tests in `ui/src/lib/*.test.ts` (6 tests pass, `ui-test.log`);
  fa digits localised, technical values LTR-isolated; `svelte-check` 0
  errors (`ui-check.log`), production build (`ui-build.log`).
- Home: recent projects (node count + preset), new-project form with blank and
  playable `slice-v1` template (16 nodes, 8 behavior cards, validated and
  deterministic in `crates/ir`), creator corner.
- Editor: hierarchy search, inline rename/F2, visibility/lock, drag-reparent,
  duplicate/delete with confirmation modal, schema-driven inspector for all
  ten v1 components, assets provenance panel, behavior cards panel, audit
  trail modal, shortcut overlay, layout persistence per project + reset.
- Real UI flow (`ui-flow.log`): create slice project → select entity →
  fa/en theme switching → collapse rails → reload persists layout → reset
  layout → weak mode → behavior cards → broad delete confirmation (cancelled,
  hash unchanged) → add/undo/redo rows 16→17→16→17 → agent path → console
  errors: none (one expected 409 confirmation).
- Agent path (`agent-path.log`, `agent-audit-fa.png`): HTTP Command Bus
  preview Diff fa/en, commit as `actor=agent`, tool `add_platform`, tokenCost
  88, visible in UI audit trail as «دستیار», then UI Undo restores exact
  pre-transaction hash.
- Weak-profile timing (`performance.log`, moz1 2 vCPU/2 GB, weak=1):
  interactive editor 329 ms first load, 28/18 ms warm, average 125 ms —
  budget < 2000 ms. Weak mode sets `data-weak=1` and removes drawer blur
  (`none` in `layout-metrics.log`).
- Screenshots from the real artifact (1280×720):
  - `home-fa-dark.png`, `home-en-light.png`
  - `editor-fa-dark.png`, `editor-en-dark.png`, `editor-en-light.png`,
    `editor-fa-light.png`
  - `editor-fa-collapsed.png`, `editor-fa-weak.png`, `editor-en-weak.png`
  - `editor-fa-behaviors.png`, `agent-audit-fa.png`
  - copied key fa/en shell shots to `screenshots/stage-03-*.png`.
- Tests: `tests.log` — 11/11 IR tests incl. slice template validity/
  determinism, 20/20 command-bus tests, app-shell smoke incl. slice template
  via HTTP, audit and undo; `licence.log` — licence policy ok (113 crates,
  96 npm packages) and pins verified.
- Known gaps for this stage: the stage-03 canvas is an IR-driven
  isometric/top 2D preview shell; the Three.js viewport + transform gizmos
  land in stage 04. Panel drawers are collapsible/tabbed/remembered per
  project; drag-to-redock between rails is deferred. No placeholder or mock
  surfaces: all edits go through the Command Bus.
