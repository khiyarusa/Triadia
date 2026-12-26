# PROGRESS.md — stage ledger 00–59

A stage is done only with a pushed commit + green CI + evidence from the real artefact recorded here. Agent claim alone never counts.
Stages 00–09 are the slice and a hard stop for Amin's visual approval before stage 10+.

| Stage | Title | Status | Commit | CI | Evidence (screenshots/tests/artefacts) |
|---|---|---|---|---|---|
| 00 | Skeleton, CI, pinned Godot and templates | done | `524f9f7` + fix `3b6c6c7` + ledger `d63a235` | [run 51967464223](https://github.com/khiyarusa/Triadia/actions/runs/51967464223) green (5/5 jobs; earlier run 51965755235 failed on stale LICENSES.md) | Evidence: `screenshots/stage-00-empty-fa.png`, `screenshots/stage-00-empty-en.png`, `docs/evidence/stage-00/README.md`, `docs/evidence/stage-00/pins-verify.log`, `docs/evidence/stage-00/ui-empty-fa.png`, `docs/evidence/stage-00/ui-empty-en.png`. Godot 4.8-stable pin verified: `4.8.stable.official.6b1d9928d`, binary zip sha256 `df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893`; export templates 1,351,038,273 bytes sha256 `b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78`; Vazirmatn + pins verified via `scripts/verify-pins.py`; headless smoke passes; `stage-00` tag pushed; local `licence-scan.py --check` and `verify-pins.py` pass. Known gaps: none for stage 00. Next: stage 01. |
| 01 | IR schema and versioning | done | `acf65f0` + fix `c47990c` + fmt fix `caf0e54` | [run 51971583908](https://github.com/khiyarusa/Triadia/actions/runs/51971583908) green (fix chain; acf65f0 green in [run 51968817959](https://github.com/khiyarusa/Triadia/actions/runs/51968817959)) | Evidence: `docs/IR.md`, `docs/evidence/stage-01/README.md`, `docs/evidence/stage-01/tests.log` (10/10 tests, wall 0.51 s on weak host, maxrss ~39 MB); golden fixtures in `crates/ir/fixtures/` (`full_scene.canonical.json`, `v0_legacy.migrated.json`, hashes); fuzz target `fuzz/fuzz_targets/parse_ir.rs`; canonical blake3 hash; v0→v1 migration; bilingual validation; app-shell persists canonical IR and smoke passes. No UI visual change this stage (editor shell is stage 03). Known gaps: none for stage 01. Next: stage 02. |
| 02 | Command Bus: transactions, undo, preview/Diff | done | `33f5bf5` + fix `a548a5b` | [run 51976882498](https://github.com/khiyarusa/Triadia/actions/runs/51976882498) green; fix green in [run 51979860750](https://github.com/khiyarusa/Triadia/actions/runs/51979860750) | Evidence: `docs/COMMANDS.md`, `docs/evidence/stage-02/README.md`, `docs/evidence/stage-02/tests.log` (20/20 command-bus tests incl. apply→inverse exact hash for every public command, confirmation/internal/corrupt/audit-failure/instant-stop checks, undo/redo property, 10k commands apply+commit+undo 0.055 s weak host), `docs/evidence/stage-02/smoke.log` (user + agent actor/tool/cost Command Bus through HTTP, audit line, undo exact hash), `ui-flow.log` (real apply/undo/redo in headless Chrome), `diff-fa.png`, `diff-en.png`. Closed Command enum with pre-state inverses, atomic staged transactions, stale-writer rejection, coalesced continuous gestures, confirmation classes, persisted JSONL audit log, human-readable fa/en diff UI, HTTP preview/commands/undo/redo routes, direct save closed. Known gaps: none for stage 02. Next: stage 03. |
| 03 | Editor shell: near-full canvas, fa/en | done | `515e010` | [run 51982782471](https://github.com/khiyarusa/Triadia/actions/runs/51982782471) green (5/5 jobs) | Evidence: `docs/EDITOR.md`, `docs/evidence/stage-03/README.md`, `layout-metrics.log` (canvas 1184×644 = 92.5%×89.4% at 1280×720; RTL rails mirrored x=1232/0; locale switch IR hash unchanged; weak blur none), `ui-flow.log` (real UI create slice → select → fa/en themes → collapse/persist/reset layout → weak → confirmation cancel hash → add/undo/redo 16→17→16→17 → agent path undo exact), `performance.log` (weak=1 interactive 329/28/18 ms, avg 125 ms < 2 s), `agent-path.log` + `agent-audit-fa.png` (actor دستیار, tool add_platform, cost 88, UI audit + UI undo exact hash), `tests.log` (11/11 IR incl. slice template, 20/20 Command Bus, app-shell smoke incl. slice HTTP), `ui-test.log` (6/6), `ui-check.log` (0 errors), `licence.log`, screenshots `home-fa-dark/en-light`, `editor-fa/en × dark/light`, `editor-fa-collapsed`, `editor-fa/en-weak`, `editor-fa-behaviors`, `agent-audit-fa` and copied `screenshots/stage-03-*.png`. Known gaps: stage-03 canvas is IR-driven iso/top 2D preview shell; Three.js viewport+gizmos in stage 04; panel tabs collapsible/remembered per project, drag-redock between rails deferred. Next: stage 04. |
| 04 | See `docs/stages/stage-04.md` | not started |  |  |  |
| 05 | See `docs/stages/stage-05.md` | not started |  |  |  |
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

