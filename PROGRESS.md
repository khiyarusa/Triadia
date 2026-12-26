# PROGRESS.md — stage ledger 00–59

A stage is done only with a pushed commit + green CI + evidence from the real artefact recorded here. Agent claim alone never counts.
Stages 00–09 are the slice and a hard stop for Amin's visual approval before stage 10+.

| Stage | Title | Status | Commit | CI | Evidence (screenshots/tests/artefacts) |
|---|---|---|---|---|---|
| 00 | Skeleton, CI, pinned Godot and templates | done | `524f9f7` + fix `3b6c6c7` + ledger `d63a235` | [run 51967464223](https://github.com/khiyarusa/Triadia/actions/runs/51967464223) green (5/5 jobs; earlier run 51965755235 failed on stale LICENSES.md) | Evidence: `screenshots/stage-00-empty-fa.png`, `screenshots/stage-00-empty-en.png`, `docs/evidence/stage-00/README.md`, `docs/evidence/stage-00/pins-verify.log`, `docs/evidence/stage-00/ui-empty-fa.png`, `docs/evidence/stage-00/ui-empty-en.png`. Godot 4.8-stable pin verified: `4.8.stable.official.6b1d9928d`, binary zip sha256 `df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893`; export templates 1,351,038,273 bytes sha256 `b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78`; Vazirmatn + pins verified via `scripts/verify-pins.py`; headless smoke passes; `stage-00` tag pushed; local `licence-scan.py --check` and `verify-pins.py` pass. Known gaps: none for stage 00. Next: stage 01. |
| 01 | IR schema and versioning | done | `acf65f0` + fix `c47990c` + fmt fix `caf0e54` | [run 51971583908](https://github.com/khiyarusa/Triadia/actions/runs/51971583908) green (fix chain; acf65f0 green in [run 51968817959](https://github.com/khiyarusa/Triadia/actions/runs/51968817959)) | Evidence: `docs/IR.md`, `docs/evidence/stage-01/README.md`, `docs/evidence/stage-01/tests.log` (10/10 tests, wall 0.51 s on weak host, maxrss ~39 MB); golden fixtures in `crates/ir/fixtures/` (`full_scene.canonical.json`, `v0_legacy.migrated.json`, hashes); fuzz target `fuzz/fuzz_targets/parse_ir.rs`; canonical blake3 hash; v0→v1 migration; bilingual validation; app-shell persists canonical IR and smoke passes. No UI visual change this stage (editor shell is stage 03). Known gaps: none for stage 01. Next: stage 02. |
| 02 | Command Bus: transactions, undo, preview/Diff | done | `33f5bf5` + fix `a548a5b` | [run 51976882498](https://github.com/khiyarusa/Triadia/actions/runs/51976882498) green; fix green in [run 51979860750](https://github.com/khiyarusa/Triadia/actions/runs/51979860750) | Evidence: `docs/COMMANDS.md`, `docs/evidence/stage-02/README.md`, `docs/evidence/stage-02/tests.log` (20/20 command-bus tests incl. apply→inverse exact hash for every public command, confirmation/internal/corrupt/audit-failure/instant-stop checks, undo/redo property, 10k commands apply+commit+undo 0.055 s weak host), `docs/evidence/stage-02/smoke.log` (user + agent actor/tool/cost Command Bus through HTTP, audit line, undo exact hash), `ui-flow.log` (real apply/undo/redo in headless Chrome), `diff-fa.png`, `diff-en.png`. Closed Command enum with pre-state inverses, atomic staged transactions, stale-writer rejection, coalesced continuous gestures, confirmation classes, persisted JSONL audit log, human-readable fa/en diff UI, HTTP preview/commands/undo/redo routes, direct save closed. Known gaps: none for stage 02. Next: stage 03. |
| 03 | Editor shell: near-full canvas, fa/en | done | `515e010` | [run 51982782471](https://github.com/khiyarusa/Triadia/actions/runs/51982782471) green (5/5 jobs) | Evidence: `docs/EDITOR.md`, `docs/evidence/stage-03/README.md`, `layout-metrics.log` (canvas 1184×644 = 92.5%×89.4% at 1280×720; RTL rails mirrored x=1232/0; locale switch IR hash unchanged; weak blur none), `ui-flow.log` (real UI create slice → select → fa/en themes → collapse/persist/reset layout → weak → confirmation cancel hash → add/undo/redo 16→17→16→17 → agent path undo exact), `performance.log` (weak=1 interactive 329/28/18 ms, avg 125 ms < 2 s), `agent-path.log` + `agent-audit-fa.png` (actor دستیار, tool add_platform, cost 88, UI audit + UI undo exact hash), `tests.log` (11/11 IR incl. slice template, 20/20 Command Bus, app-shell smoke incl. slice HTTP), `ui-test.log` (6/6), `ui-check.log` (0 errors), `licence.log`, screenshots `home-fa-dark/en-light`, `editor-fa/en × dark/light`, `editor-fa-collapsed`, `editor-fa/en-weak`, `editor-fa-behaviors`, `agent-audit-fa` and copied `screenshots/stage-03-*.png`. Known gaps: stage-03 canvas is IR-driven iso/top 2D preview shell; Three.js viewport+gizmos in stage 04; panel tabs collapsible/remembered per project, drag-redock between rails deferred. Next: stage 04. |
| 04 | Three.js preview: gizmos and selection | done | `fee83c5` | [run 52012302712](https://github.com/khiyarusa/Triadia/actions/runs/52012302712) green (5/5 jobs) | Evidence: `docs/PREVIEW-PARITY.md`, `docs/EDITOR.md`, `docs/DECISIONS.md` ADR-0006, `docs/evidence/stage-04/README.md`, `ui-flow.log` (fa/en viewport, locale hash unchanged, ortho top/front/side, saved viewpoint round-trip, Ctrl-drag box-select 9 entities, 3-node multi-select, real gizmo drag one transaction undoDepth +1 audit 3×setTransform equal world deltas [1.333,0,0], UI undo exact hash, isolate, screenshot command 326,386-byte PNG, WebGL fallback fa+en, console errors none), `viewport-metrics.log` (WebGL canvas sampled 117 colour buckets variance 397, not black), `agent-path.log` + `agent-audit-fa.png` (preview Diff fa/en, actor agent tool transform_entity cost 42, UI readout new position, audit visible, undo exact hash), `performance.log` (weak=1 slice headless SwiftShader 17 frames/2 s avg 121.6 ms p95 133.4 ms; blur none; software floor on moz1 no GPU), `performance-bench.log` (5k entities descriptor 20.97 ms, bucket plan 9.77 ms, world pass 11.48 ms, 1 InstancedMesh batch), `performance-stress.log` + `stress-5000-fa.png` (real 5,000-entity project renders 4–5 draw calls / 1 instanced batch / 60k triangles inside budget), `tests.log` (`ui-test.log` 22/22 vitest incl. snap, axis, YXZ round-trip, multi-select delta/centroid, BVH pick, descriptor determinism, 5k instancing plan, budgets; `ui-check.log` 0 errors; `ui-build.log`; `licence.log` 113 crates/96 npm + pins), screenshots `editor-fa/en-persp`, `ortho-top-fa`, `ortho-front-en`, `multi-select-fa`, `gizmo-drag-fa`, `isolate-fa`, `editor-fa-weak`, `agent-transform-fa`, `agent-audit-fa`, `stress-5000-fa/weak`, `webgl-fallback-fa/en` and copied `screenshots/stage-04-*.png`. Built: incremental IR→Three.js sync with geometry/material caches + InstancedMesh buckets, PBR materials from IR, sun/hemisphere/node lights, shadows by preset, sky/fog, TransformControls move/rotate/scale with world/local, grid/angle/vertex-edge snap, Alt free, X/Y/Z axis constraint, centroid multi-select pivot via applyWorldDelta, one-drag coalesced Command Bus batch, live metre/degree readout, click/Ctrl-click/Ctrl-drag box-select, hover outline, selection bounding boxes, isolate, F/Home focus, orbit/pan/zoom, ortho top/front/side, saved viewpoints, axis compass, entity/draw-call/FPS/budget meter HUD, clean viewport capture, fa/en WebGL fallback. Known gaps: preview is static IR (no physics/behaviour/animation playback until stages 07–08); textureAssetId binding lands stage 05; plane thin-slab and tone mapping/light-energy scaling documented approximations; 5k hardware-GPU 60 fps not measurable on moz1 (software WebGL 2.2–5.9 fps at 5k, structural draw-call collapse measured instead). Next: stage 05. |
| 05 | Asset import (glTF) and CC0 registry | done | `1362613` | [run 52020621267](https://github.com/khiyarusa/Triadia/actions/runs/52020621267) green (5/5 jobs) | Evidence: `docs/ASSETS.md`, `docs/EDITOR.md`, `SOURCES.md` registry snapshot note, `LICENSES.md` regenerated (120 crates/96 npm), `docs/evidence/stage-05/README.md`, `ui-flow.log` (real CC0 registry 16 items with thumbnails fa/en, search brick→1, confirm modal source/licence/size, install assets 0→1 undo +1, local rigged+animated glTF import bones=2 anim=Walk morph=1, audio tone.wav 0.25s normalized, ambientCG material bundle 13 maps PNG 1024→512 568,825→296,381 bytes, broken glTF clean fa/en error and hash unchanged, UI undo removes bundle assets 4→3 manifest 3), `licence-report.txt`/`.json` + `assets.manifest.sample.json` (4 assets, CC0, Godot 4.8-stable, Vazirmatn, Export gate clear), `agent-path.log` + `agent-installed-fa.png`/`agent-audit-fa.png` (409 CONFIRMATION_REQUIRED details, confirmed install actor=agent tool=download_install_asset cost=24, Diff fa/en, audit visible, undo exact hash + manifest records 3), `performance.log` (search 3.2 ms, details 2.9 ms, PNG 256→128 import 252.7 ms 182,667→14,649 bytes; weak=1 load+assets 4,626 ms, glTF UI import 5,487 ms, registry UI install 12,381 ms on moz1), `tests.log` (15/15 asset-pipeline incl. glTF rig/anim/morph/broken, texture resize/tags, audio normalize, safe ZIP/traversal, dedupe/thumbnails, provenance/cleanup, licence policy, registry allowlist/caps, budgets/report/export gate, manifest byte round-trip, proptest fuzz; 3/3 agent-tools; 12/12 IR incl. licence gate; 20/20 Command Bus; app-shell smoke extended with asset routes/atomicity/undo), `ui-check.log` 0 errors, `ui-test.log` 22/22, `ui-build.log`, `licence.log`, screenshots `registry-fa/en`, `confirm-install-fa`, `installed-provenance-fa/en`, `import-gltf-provenance-fa`, `material-bundle-provenance-fa`, `import-error-en/fa`, `agent-installed-fa`, `agent-audit-fa`, `weak-assets-fa` and copied `screenshots/stage-05-*.png`. Built: asset-pipeline crate (glTF/GLB inspect meshes/PBR/skins/bones/animations/morphs/bounds/warnings missing texture/non-manifold/degenerate/unsafe paths; PNG/JPG/WebP header+colour-space tag+PNG resize; WAV/OGG/MP3 inspect+WAV normalize; safe ZIP reader; SHA-256 content-addressed dedupe store; deterministic thumbnails; provenance manifest; preset budgets; licence report+export gate; Poly Haven+ambientCG CC0 registry snapshot offline cache allowlisted HTTPS downloads), central `ir::licence` policy, app-shell registry/asset/import/install/thumb/licence-report routes with confirmation gate and atomic rollback, agent-tools bilingual catalogue with cost/confirmation/input validation, Assets panel tabs (Installed provenance/budget/report/remove, CC0 registry search+thumbnails+confirm install, Import file rights+licence+optimize+bilingual errors). Known gaps: mesh decimation on import deferred to stages 37/56 (budget warnings only); texture resize PNG-only (JPG/WebP validated/tagged and pass through with warning); KTX2/Basis compression not in slice toolchain; OGG/MP3 duration not parsed (warned); Kenney returns HTTP 403 to automated fetches so browse-and-link only; registry live snapshot bundled 2026-12-26. Next: stage 06. |
| 06 | See `docs/stages/stage-06.md` | not started |  |  |  |
| 07 | See `docs/stages/stage-07.md` | not started |  |  |  |
| 08 | See `docs/stages/stage-08.md` | not started |  |  |  |
| 09 | See `docs/stages/stage-09.md` | not started |  |  |  |
| 10 | See `docs/stages/stage-10.md` | not started |  |  |  |
| 11 | See `docs/stages/stage-11.md` | not started |  |  |  |
| 12 | See `docs/stages/stage-12.md` | not started |  |  |  |
| 13 | See `docs/stages/stage-13.md` | not started |  |  |  |
| 14 | See `docs/stages/stage-14.md` | not started |  |  |  |
| 15 | See `docs/stages/stage-15.md` | not started |  |  |  |
| 16 | See `docs/stages/stage-16.md` | not started |  |  |  |
| 17 | See `docs/stages/stage-17.md` | not started |  |  |  |
| 18 | See `docs/stages/stage-18.md` | not started |  |  |  |
| 19 | See `docs/stages/stage-19.md` | not started |  |  |  |
| 20 | See `docs/stages/stage-20.md` | not started |  |  |  |
| 21 | See `docs/stages/stage-21.md` | not started |  |  |  |
| 22 | See `docs/stages/stage-22.md` | not started |  |  |  |
| 23 | See `docs/stages/stage-23.md` | not started |  |  |  |
| 24 | See `docs/stages/stage-24.md` | not started |  |  |  |
| 25 | See `docs/stages/stage-25.md` | not started |  |  |  |
| 26 | See `docs/stages/stage-26.md` | not started |  |  |  |
| 27 | See `docs/stages/stage-27.md` | not started |  |  |  |
| 28 | See `docs/stages/stage-28.md` | not started |  |  |  |
| 29 | See `docs/stages/stage-29.md` | not started |  |  |  |
| 30 | Agent chat, plan and checklist | not started |  |  |  |
| 31 | Agent scene tools and vision screenshot loop | not started |  |  |  |
| 32 | Agent safety, cost, confirmation and audit | not started |  |  |  |
| 33 | Asset library and CC0 browser | not started |  |  |  |
| 34 | Procedural generation: city, forest, rooms | not started |  |  |  |
| 35 | Dialogue and localisation with RTL | not started |  |  |  |
| 36 | Mobile touch controls | not started |  |  |  |
| 37 | Profiler and weak-system budgets | not started |  |  |  |
| 38 | Android APK/AAB export and signing wizard | not started |  |  |  |
| 39 | PC export and installers | not started |  |  |  |
| 40 | Project packaging and migration | not started |  |  |  |
| 41 | Plugin sandbox | not started |  |  |  |
| 42 | Visual scripting graph | not started |  |  |  |
| 43 | Code escape hatch | not started |  |  |  |
| 44 | Shader and material graph | not started |  |  |  |
| 45 | Water and weather | not started |  |  |  |
| 46 | Destructibles, joints and ragdoll | not started |  |  |  |
| 47 | Profiles, saves and achievements (offline) | not started |  |  |  |
| 48 | Accessibility | not started |  |  |  |
| 49 | Automated playtest bots | not started |  |  |  |
| 50 | Screenshot parity and golden tests (full) | not started |  |  |  |
| 51 | Security hardening | not started |  |  |  |
| 52 | Onboarding and sample gallery | not started |  |  |  |
| 53 | Creator corner, credits and licence report | not started |  |  |  |
| 54 | Beta programme and auto-update | not started |  |  |  |
| 55 | Mass testing matrix | not started |  |  |  |
| 56 | Rust performance pass | not started |  |  |  |
| 57 | UI polish: lively, spacious, beginner-first | not started |  |  |  |
| 58 | Release candidate and fa/en documentation | not started |  |  |  |
| 59 | Version 1.0 release | not started |  |  |  |

## Notes

- Tentative name Triadia, no suffix, unconfirmed.
- Current setup until Amin says otherwise: DeepSeek High, no subagents, server moz1.

