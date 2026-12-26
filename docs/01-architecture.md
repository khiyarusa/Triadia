# 01 — Architecture: Triadia (tentative name, unconfirmed)

> Locked: Godot 4.8-stable pinned (released 2026-12-10 per web check;
> verify SHA512 at stage 00), MIT engine, do not build engine from scratch,
> Rust heavy core, Svelte/TS UI only, Three.js editing preview + Godot real
> Play/export, single IR source of truth, Godot viewport NOT embedded v1,
> deterministic GDScript codegen, screenshot parity tests.

## 1. System overview

```
┌──────────────────────────────────────────────────────────────┐
│ Svelte + TypeScript UI (presentation only)                   │
│  home · editor chrome · cards · sentence builder · agent UI  │
│  Three.js editing preview (viewport, gizmos, picking)        │
└──────────────▲───────────────────────────▲───────────────────┘
               │ typed IPC (commands,       │ preview state
               │ queries, events)           │ derived from IR
┌──────────────┴───────────────────────────┴───────────────────┐
│ Rust core (heavy logic, single authority)                    │
│  IR store · Command Bus · Undo/Redo · validation · codegen  │
│  asset pipeline · CC0 install · optimization · export driver │
│  agent tool host · cost/stop/confirmation policy             │
└──────┬──────────────────┬──────────────────┬─────────────────┘
       │ deterministic    │ process control  │ files
       ▼                  ▼                  ▼
  Godot project      Godot 4.8 binary    Project folder
  (generated         (Play + export      (IR + assets +
   GDScript/scenes)   headless/CLI)       manifest, portable)
```

Rules:
- UI never mutates game state directly. Every mutation is a Command Bus
  transaction executed by Rust core (see 02).
- Three.js preview is a **view** of IR, never a second source of truth.
- Godot project on disk is **generated output**, never hand-edited truth.
  Regenerating from IR must reproduce it byte-for-byte (deterministic).
- Agent and human use the **same** Command Bus, same validation, same Undo.

## 2. Component responsibilities

### 2.1 Rust core (heavy core)
- IR model, serialization, versioning/migrations, diff/patch.
- Command Bus: transaction execution, preview/Diff, Undo/Redo, journal.
- Validation: scene graph, physics bodies, budgets, licence records.
- Deterministic GDScript + Godot scene (.tscn text) codegen.
- Asset pipeline: import, convert, optimize, thumbnail, hash, manifest.
- CC0 download/install: allowlisted sources, licence capture, cache.
- Export driver: Godot CLI invocation, template/toolchain checks, logs.
- Agent host: tool registry, policy (confirmation/cost/stop), transcripts.
- Performance: must stay light; no Electron-class bloat in core logic.
  Shell choice (Tauri-class) is stage-00 decision, must justify RAM/disk.

### 2.2 Svelte + TypeScript UI (UI only)
- Layout, theming, fa/en i18n, RTL, accessibility, animations.
- Editor chrome: narrow bars right + top, near-full-page canvas (see 03).
- Behavior cards, sentence builder, inspector sliders, agent checklist UI.
- Three.js preview rendering + gizmo interaction, emitting **intents**
  (commands) to Rust, rendering IR state pushed from Rust.
- Forbidden in TS: codegen, validation authority, asset conversion,
  export logic, agent policy. If it matters, it lives in Rust and is tested there.

### 2.3 Three.js editing preview
- Purpose: fast, embeddable, lively editing viewport in the app shell.
- Renders IR scene: meshes, materials (PBR approx), lights, sky, fog,
  skeletons/animation preview, physics debug shapes (toggle).
- Picking, transform gizmos (move/rotate/scale), orbit/pan/zoom, snapping.
- Must approximate Godot output honestly; known deltas documented (05).
- Preview-only effects that Godot export cannot reproduce are banned
  unless clearly marked «فقط پیش‌نمایش» / "preview only" and off by default.

### 2.4 Godot 4.8 (Play + export runtime)
- Real game runtime: physics, animation, rendering, input, audio.
- Play = launch generated Godot project (windowed, correct preset).
- Export = Godot export templates for Win/Linux/macOS + Android APK.
- Godot editor viewport is **NOT embedded in v1**: no embedding hacks,
  no fragile window reparenting. Play window is separate; editor stays usable.
- Generated GDScript only in v1 primary path; limited escape hatch code
  is sandboxed, validated, and clearly marked (see 02/03).

## 3. Pinned toolchain (stage 00 verification)

| Item | Pin / requirement |
|---|---|
| Godot | **4.8-stable**, released 2026-12-10 per web check |
| Godot binary | Official release asset; **SHA512 verified at stage 00**, recorded in repo |
| Export templates | Matching 4.8-stable templates, ~**1.3 GB**; checksum verified, cached, resumable download |
| Android JDK | **JDK 17** |
| Android SDK | **API 36**, build-tools **36.1.0** |
| Android setup | Godot 4.8 auto Android/Java SDK setup where it works; documented manual fallback |
| Rust | Stable toolchain pinned in `rust-toolchain.toml` at stage 00 |
| Node / Svelte / TS | Pinned via lockfile; no floating "latest" in CI |
| Three.js | Pinned version in lockfile; upgrade = parity test re-run |

Stage 00 must produce: download script (resumable), SHA512 verification
log, cache layout, disk-space precheck with human Persian message,
offline/reuse path if templates already present, CI cache strategy
that does not re-download 1.3 GB per run without need.
Never commit Godot binary/templates into git. Never use unofficial mirrors
without Amin approval. MIT licence notice for Godot shipped in app + exports
as required.

## 4. Data flow: edit → preview → Play → export

1. User drags object / agent issues tool call / card edited.
2. UI/agent sends command intent to Rust Command Bus.
3. Rust validates (requires), computes preview + Diff, applies transaction,
   pushes Undo entry, emits IR change event with changed node IDs.
4. Three.js preview applies incremental update (no full reload per drag;
   drag = coalesced transaction, see 02).
5. Play pressed → Rust codegen (deterministic) → Godot project synced →
   Godot process launched with preset + start scene → logs streamed,
   crash surfaced in human Persian with details expandable.
6. Export → validation + budget + licence check → codegen → Godot export
   CLI per target → artifact verified (exists, size sane, run test) →
   result card with path + test outcome.

Invariant: Play/export always codegen from current IR. No stale generated
project is ever run. Codegen is fast enough (< 2 s template scene) or
incremental with correctness proof; measure at slice.

## 5. IR as single source of truth (summary; detail 02)

- One IR document per project: scenes, nodes, components, behaviors,
  assets refs, settings, presets, strings fa/en.
- Stable IDs (UUID/ULID), never array-index identity.
- Versioned schema + migrations; old projects open or fail with human message.
- Human-readable serialization (JSON/TOML-class) for diff/debugging,
  canonical ordering for deterministic hashing.
- Assets referenced by content hash + manifest entry (source + licence).
- Generated Godot files carry header: "Generated by Triadia from IR — do not edit."

## 6. Deterministic codegen contract

- Same IR + same Triadia version → byte-identical GDScript/scenes/config.
- No timestamps, random IDs, HashMap iteration order, or absolute paths
  in generated output. Sort keys, use stable IDs, LF line endings.
- Property test: codegen twice, hash equal; shuffle IR insertion order
  where semantics allow, hash still equal.
- Codegen mapping table IR node/component → Godot node/script is documented
  and unit-tested per behavior card (see 02/06/07).
- Escape-hatch user code inserted verbatim in marked region, never
  reformatted silently; validation errors mapped back to card/line.

## 7. Screenshot parity tests

Purpose: Three.js preview must not lie about Godot output.

- Fixture scenes: template platformer + material/light/physics fixtures.
- Capture: editor preview screenshot (fixed camera, preset, resolution)
  vs Godot Play screenshot (same camera/preset/resolution, scripted).
- Compare: perceptual diff threshold + structural checks (silhouette,
  dominant colors, object presence). Exact pixel equality is NOT required
  (different renderers); lying about layout/material/light is failure.
- Run in CI on slice fixtures; full matrix nightly / pre-release.
- Failure output: side-by-side images + diff heatmap attached to CI/PROGRESS.
- Presets weak/balanced/ultra each have parity fixtures (see 05).
- fa/en UI screenshots also captured: RTL, no vertical-letter bug,
  narrow bars, canvas near-full-page (see 03).

## 8. Process & IPC design

- Rust core owns child processes: Godot Play, Godot export, downloads.
  UI never spawns shell commands directly.
- IPC messages typed + versioned; unknown fields tolerated, unknown
  commands rejected with structured error (see 02 error model).
- Long operations (download 1.3 GB, export, optimize) report progress
  events with Persian-ready stage keys, cancellable, resumable where sane.
- Crash recovery: IR autosaved journal; reopen restores last transaction,
  never half-applied transaction. Agent interrupted mid-plan = plan paused,
  applied transactions remain individually undoable.
- Logging: structured, no secrets, API keys never logged (see 04).

## 9. Project folder layout (portable, user-owned)

```
MyGame.triadia/            (folder; zip export for sharing project)
  project.ir.json          (single source of truth, canonical)
  assets/                  (content-hashed files)
  assets.manifest.json     (source + licence per asset, CC0 proof)
  strings/fa.json, en.json
  thumbnails/              (regenerable cache)
  generated/godot/         (regenerable; safe to delete)
  exports/                 (APK/PC builds; user-managed)
  .triadia/journal/        (undo/autosave; not required to share)
```
- Deleting `generated/` + `thumbnails/` must never lose the game.
- Copying folder to another PC must open (no absolute paths in IR).
- No hidden cloud dependency. Backup = copy folder; UI offers one-tap backup
  before destructive/broad agent operations and before update migrations.

## 10. Performance & weak-device budget (architecture duties)

- Editor idle RAM/CPU measured at slice; budget recorded, regression = bug.
- Preview frame budget on weak PC class; degrade preview quality before
  lagging input. Input latency beats pretty preview.
- Exported game budgets enforced by validation + optimization tools (05):
  triangles, textures, lights, physics bodies, draw calls per preset.
- Asset pipeline generates weak-preset variants (texture resize/compress,
  mesh LOD/decimation where safe) instead of shipping ultra assets to weak phones.

## 11. Security & trust boundaries

- User API key (agent) stored in OS secure storage / Secure Vault pattern,
  never in IR, never in project folder, never logged, never exported.
- CC0 downloads: allowlisted hosts, HTTPS, hash + licence recorded,
  archive extraction path-traversal safe, size caps, malware scan hook point.
- Escape-hatch code + imported assets treated as untrusted: validation,
  no arbitrary shell from IR, Godot sandbox settings documented.
- Exported game contains no editor/agent code, no API keys, no telemetry
  by default. Any telemetry needs Amin approval + opt-in.

## 12. Testing architecture

- Rust unit + property tests: IR, Command Bus, Undo, codegen determinism,
  validation, budget, licence manifest. Rattle-style requires/ensures
  contracts on public core APIs (see 02).
- UI component tests: cards, sentence builder fa/en, RTL snapshots.
- Integration: template IR → codegen → Godot headless import → run test.
- Automated run test: exported/Play build launches, reaches gameplay,
  scripted input moves hero, screenshot captured, exit clean. Required
  per template + per export target in CI where runner allows; Android
  emulator run test at least nightly, device test before release claim.
- Parity screenshots (§7) + fa UI screenshots as CI artifacts.
- Agent tool contract tests: every tool input/output/requires/ensures/
  errors/Undo (see 04). No tool ships without contract test.

## 13. Build & CI

- CI green required per stage; red CI = fix-first same run, read log,
  never report stage done on red.
- Cache Godot/templates/toolchain by pinned hash; verify SHA512 on cache miss.
- Artifacts per slice: editor build, template Play screenshot, export
  sample, parity report. Unsigned builds labelled unsigned honestly.
- Versioning: Triadia version + IR schema version + Godot pin shown in
  About / creator corner area; exported game metadata records them.

## 14. Explicit non-architecture (banned shortcuts)

- No custom engine, no custom physics, no embedded Godot viewport v1.
- No second truth in Three.js scene graph or Godot generated files.
- No heavy logic creeping into TypeScript "temporarily".
- No non-deterministic codegen, no hand-edited generated files as fix.
- No silent asset download from non-CC0 / unrecorded source.
- No agent bypass around Command Bus "for speed".

## 15. Stage mapping (architecture slice)

- 00: toolchain pin + SHA512 + templates cache + shell decision + CI skeleton.
- 01: IR schema v1 + Rust core skeleton + IPC.
- 02: Command Bus + Undo + Diff/preview.
- 03: Three.js preview + gizmos + near-full-page editor chrome.
- 04: Codegen platformer subset + Godot Play launch.
- 05: Behavior cards core + sentence builder fa/en.
- 06: Agent host core tools + checklist/Undo/cost/stop UI.
- 07: Asset pipeline + CC0 starter pack + manifest.
- 08: Export one PC target + Android APK path + run test.
- 09: Parity screenshots + weak preset + slice hardening → **hard stop**.
Stages 10–59 expand templates, tools, graphics, physics/animation depth,
export matrix, polish — only after Amin screenshot approval.
