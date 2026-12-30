# SHADER-GRAPH.md — material and shader graph (stage 44)

## Single source of truth

`Project.materialGraph` (`ir::shader_graph::MaterialGraphConfig`, schema v1,
skip-default) is the only material-graph model. Preview, Godot Play and export
all derive from it:

- **IR** — graphs (`id`, fa/en names + description, optional `presetId`),
  12 typed node kinds (`output`, `color`, `value`, `texture`, `normal`,
  `roughness`, `metalness`, `emission`, `fresnel`, `noise`, `time`,
  `refraction`) and typed edges (`color` / `float` / `texture` pins).
  Limits: 32 nodes, 64 edges per graph. Node coords `x`/`y` are editor layout.
- **Rust compile** — `compile_graph(graph, preset, renderer, project)` produces
  one `CompiledMaterialGraph` with `godotShader`, `threeUniforms`, `cost`,
  `issues` and fa/en sentences.
- **Codegen** — writes `shaders/mat-<id>.gdshader` (one spatial shader per
  graph), attaches `ShaderMaterial`/`material_override` to assigned mesh nodes
  in the generated scene, and records compiled cost, uniforms, sentences and
  assignments in `mapping.json.materialGraphs`. Unassigned projects emit no
  shader files.
- **Three.js preview** — the editor lineup/viewport uses `threeUniforms` from
  the same compiler for the assigned material; the Material panel renders a
  live sphere with the same uniforms and preset.

## Node catalogue (fa/en)

Every node has Persian and English names from `shader_node_catalog()`; the UI
never invents labels. Sentence summaries (`material_graph_sentences`) read
like stage 42 sentences, e.g. EN "Material surface: base colour #ff5a1f,
roughness 0.6500, metalness 0.0, emission #ff7a18 strength 3.0, procedural
noise scale 4.0 strength 0.4500, time motion speed 0.8000." with a matching fa
sentence.

## Preset library

Six presets are defined once in Rust and exposed as templates:
`metal`, `glass`, `lava`, `hologram`, `toon`, `waterish`. Selecting a template
loads its graph into the editor draft; nothing changes until Preview/Apply.

## Textures and colour space

`texture` and `normal` nodes reference `assetId` (existing asset pipeline;
KTX PNG inputs come through the same registry/manifest path with source,
licence and SHA-256). Colour textures sample as `source_color` (sRGB) and are
linearised by Godot before shader math; normal/roughness/metallic/AO/height
maps stay linear. This contract is repeated in `GET /material-graph`
(`srgbNoteFa/En`). Invalid/dangling asset ids are validation errors
(`MATERIAL_GRAPH_BAD_ASSET`).

## Cost meter and budgets

`material_cost` scores graph work (base 1, animation +2, per-node weights:
time/noise 2, texture/normal 2, fresnel/mix 1, refraction 3, emission 1) and
compares with the stage-37 preset budgets: weak 5, balanced 9, ultra 14.
Levels: low ≤ 60% of budget, medium ≤ 100%, high > budget. Over-budget
materials warn in fa/en before Apply/export (`MATERIAL_GRAPH_OVER_BUDGET`) and
export warnings include the same specific message.

## Renderer fallbacks

Renderer follows the project preset: weak → `gl_compatibility`, balanced →
`mobile`, ultra → `forward_plus`. `refraction` (glass) needs Forward+/Mobile;
on `gl_compatibility` the compiler emits a simple-transparency shader
(`surface_alpha`, no `hint_screen_texture`) plus a fa/en Compatibility
fallback warning in preview, report and export. The UI shows the warning next
to the live preview and in the cost card.

## Commands, preview, Diff, Undo

`setMaterialGraphConfig` is a broad validating Command Bus command (exact
inverse snapshot, canonical project hash, fa/en Diff lines for added/changed
graphs and assignment changes, audit trail). HTTP:

- `GET /api/projects/{id}/material-graph` — report: templates, node catalog,
  limits, renderer, mesh nodes, colour-space/renderer notes, active compiled
  graphs and cost warnings.
- `POST /api/projects/{id}/material-graph/preview` — validates a draft,
  compiles shader + uniforms + cost + sentences and returns the Diff without
  mutating the project. Invalid pins/graphs return 422 with translated
  node-level messages/hints (never raw shader logs).
- `POST /api/projects/{id}/material-graph/apply` — requires confirmation
  (409 `CONFIRMATION_REQUIRED` without it), then runs the Command Bus with
  audit (agent calls record actor/tool/token cost).

## Agent tools

- `material_graph_read` (read tier, 4 tokens, read-only): reads graphs,
  presets, fa/en sentences, cost meter, Compatibility warnings and compiled
  shader summary.
- `material_graph_write` (edit tier, 12 tokens, Broad confirmation,
  `setMaterialGraphConfig`): creates/adjusts a material graph from a
  description through preview + confirmation; pairs with the screenshot loop.
  Unconfirmed agent calls return 409 with the Diff preview; confirmed calls
  audit actor/tool/cost. The desktop tool stays available for the in-tool
  agent; `vision_loop` supplies the screenshot loop.

## UI

`MaterialGraphPanel.svelte` (fa RTL / en LTR): live preview sphere, cost card
with budget/level/fallback warning, template presets, entity assignment
dropdown, Preview/Apply/Undo, fa/en Diff, translated issues, sentence summary,
SVG node editor with draggable nodes, click-to-connect typed pins (mismatched
pins show a fa/en refusal and do not add an edge), node inspector (colour,
value, strength, scale, speed, asset id), expand view for wide screens.
All new copy lives in `i18n.svelte.ts` under `mat.*`.

## Parity and tolerances

Preview uses Three.js `MeshStandardMaterial`/compiled uniforms; Godot renders
the compiled spatial shader. Documented tolerance: material golden render
report (`docs/evidence/stage-44/golden-render-report.json`) compares the real
Three.js editor canvas against real Godot Play capture at the same orbit
viewpoint: default mean-difference limit 64% (weak software-GL hosts),
25% per-pixel threshold, verdict `within_documented_parity`. Lava preset
measured mean 35.2% / 61.0% over threshold on moz1 (CI re-run after meanLimit fraction fix); gaps come from software
llvmpipe lighting/tone mapping and are recorded in `docs/PREVIEW-PARITY.md`.
Shader and test evidence: `crates/ir/tests/shader_graph_tests.rs`,
`crates/command-bus/tests/stage44_tests.rs`,
`crates/codegen/tests/stage44_tests.rs`, `crates/app-shell/tests/stage44_tests.rs`.

## Known gaps

- No node for arbitrary GLSL/code; 12 node kinds cover the stage material
  vocabulary (colour, texture, normal, roughness, metalness, emission,
  fresnel, noise, time, refraction, output, value).
- Edge editor is click-to-connect with draggable layout; no curved wire
  auto-routing or marquee selection.
- Refraction is approximated as screen-texture distortion in Godot and a
  simplified transmission/env tint in Three.js (documented parity gap).
- KTX2 container compression/decompress tooling is not added; texture inputs
  reuse the asset pipeline's PNG/KTX registry records, and sRGB/linear slots
  are documented above.
