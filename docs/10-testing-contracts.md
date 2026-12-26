# 10 — Testing and Contracts

Status: locked testing contract. Product name tentative: **Triadia** (no
suffix, unconfirmed). Triadia's core is Rust, its UI is Svelte/TypeScript,
preview is Three.js, Play and export are Godot, and all four views read one
internal representation (IR). That architecture is only trustworthy if
contracts and tests prove the views agree. This document defines how.

## 1. Testing philosophy

1. **Verify the real artefact.** A stage is done when the actual editor,
   actual Play session and actual exported build behave — not when a
   document, an agent claim or green CI alone says so.
2. **Contracts before code.** Every Command Bus command and every agent
   tool states requires/ensures before implementation; tests are derived
   from those statements.
3. **Properties over examples.** Wherever an invariant can be stated, it is
   tested property-based across generated inputs, not only on hand-picked
   cases.
4. **Screenshot parity is a test, not a vibe.** Three.js preview, Godot
   Play and exported build render the same IR state and are compared.
5. **Beginner flows are tested as flows.** Creating a game, adding a
   behavior card, pressing Play and exporting are end-to-end tests, in
   Persian and English.
6. **Failures must be legible.** A failing test names the contract, the
   input, the expected and actual state, and attaches screenshots/logs a
   human can judge.

## 2. Contract style (Rattle-style requires/ensures)

Every command, tool and converter function carries a contract block in its
documentation and, where the language permits, in checked annotations:

- **Requires:** preconditions the caller must establish (valid IDs, asset
  record verified, budget headroom, confirmation obtained).
- **Ensures:** postconditions guaranteed on success (IR invariant holds,
  Undo entry created, record written, Diff matches applied change).
- **Errors:** named failure modes, each leaving state unchanged unless the
  contract explicitly says otherwise.
- **Invariants:** global rules that hold before and after every command.

Example shape (illustrative, not code): a "place model" command requires a
verified asset record and a target scene; ensures exactly one new node
exists, its transform equals the requested transform, an Undo entry exists,
and no other node changed; errors are unknown asset, unverified licence,
budget exceeded — each with zero state change.

Rules:

- A contract with no test is incomplete documentation.
- A test with no contract is allowed only for regression cases, and the
  regression test cites the bug it guards.
- Weakening a contract requires amending the document first, in the same
  change, with the reason stated.

## 3. Global IR invariants

Property tests assert these after every generated command sequence:

1. Every node ID is unique and stable across save/load.
2. Every asset reference resolves to a record; every record's hash matches
   its file or the asset is quarantined.
3. The scene graph is acyclic; transforms are finite numbers.
4. Every behavior card's parameters satisfy its card schema; every Persian
   sentence-builder sentence round-trips to the same card parameters.
5. Undo followed by Redo returns byte-identical IR; Undo of a transaction
   undoes all of it or none of it.
6. Preview Diff equals applied Diff for every Command Bus transaction.
7. Save/load round-trip is identity for IR, settings, tiers and records.
8. Graphics tier settings never alter gameplay state, only presentation.
9. fa/en locale switching never alters IR content, only chrome text.
10. No command produces a state export validation would reject without
    naming the blocking item at command time.

## 4. Property-based testing

- Generators cover: scene graphs (empty, deep, wide, cyclic attempts),
  transforms (extreme, negative, zero-scale attempts), behavior cards (all
  types, boundary parameters), asset records (missing fields, bad hashes),
  terrain/building/tree/road parameters (seed sweeps), sentence-builder
  sentences (valid, ambiguous, incomplete), and command sequences (random
  valid mixes with Undo/Redo interleaved).
- Shrinking is mandatory: a failing property reduces to a minimal case
  that is then added as a named regression test.
- Seeds are recorded in CI output; any failure reproduces locally from its
  seed without network access.
- Property suites run on every change for the Rust core; heavier sweeps
  run nightly and before stage gates.
- Numerical properties state tolerances explicitly (transform composition,
  CSG volume sanity, decimation error bounds, LOD switch stability).

## 5. Unit and integration layers

| Layer | Scope | Gate |
|---|---|---|
| Rust core unit | IR, Command Bus, converters, procedural generators | Every change |
| Contract tests | Each command/tool requires/ensures/errors | Every change |
| Property tests | Invariants in §3 across generated inputs | Every change + nightly sweep |
| UI component | Svelte panels, cards, sentence builder, fa/en RTL/LTR | Every change |
| Preview integration | Three.js renders IR fixtures; picking/transform gizmos | Every change |
| Play integration | Godot Play from IR fixtures; behavior execution | Stage gates + nightly |
| Export integration | Android APK + PC build, launch, smoke test | Stage gates |
| Asset pipeline | Download record, licence refusal, optimisation | Every change with fixtures |
| Agent tools | Catalogue contracts, confirmation, caps, Undo | Every change with fixtures |

- Network-dependent tests use recorded fixtures; live-source tests are
  separate, scheduled, and never block a stage on a third-party outage —
  but a licence-posture change found by a live test blocks release.
- Fixtures include deliberately bad assets: missing licence, wrong hash,
  oversized texture, non-manifold mesh, broken rig, silent audio, and a
  model whose page licence disagrees with its filter result.

## 6. Screenshot parity

Parity is the product's central visual promise: what the beginner sees in
preview is what Play and the exported game show.

- Fixture scenes cover: primitives, CSG results, extruded/lathed shapes,
  parametric models, procedural terrain/buildings/trees/roads, downloaded
  models, materials, sky/HDRI, rigged characters, particles/effects where
  present, and each graphics tier.
- For each fixture: render Three.js preview, Godot Play and (at stage
  gates) exported build from identical IR, camera and tier; compare with
  perceptual tolerance, not naive pixel equality, because renderers differ
  legitimately in antialiasing and tone mapping.
- Differences beyond tolerance fail with side-by-side images and a Diff
  overlay; a human judges whether the difference is a renderer trait to
  document or a bug to fix. Tolerance changes require document amendment.
- Known renderer differences are listed explicitly (shadow softness,
  specular response, fog curves) with the compensation applied in preview
  so the beginner is not misled.
- Slice gate: the third-person platformer slice screenshots are approved
  by Amin at the hard stop; parity tests then freeze those scenes as
  regression fixtures.

## 7. Automated Play tests

- Scripted input drives the real Godot Play session: move, jump, camera,
  interact, collect, fail/respawn, pause, save/load, scene change, win
  condition where present.
- Assertions read game state (position, health, score, inventory, quest
  flags), not only pixels; screenshots accompany failures.
- Behavior-card coverage: every card type has at least one Play test where
  its effect is observed in game state, in both locales' sentence forms.
- Weak-tier Play test records frame time and memory against the
  weak-device budget; exceeding budget fails the gate, not just warns.
- Long-session soak: repeated scene changes and save/load cycles to catch
  leaks, ID drift and record corruption.

## 8. Automated export tests

Per `09-export-android-pc.md`, each stage gate export must:

1. Build Android APK and one PC target from the same IR.
2. Install/launch, reach first scene, render non-blank frames.
3. Pass the Play smoke script inside the exported build.
4. Show credits with every asset's licence; contain no refused asset.
5. Report size, permissions and tier defaults matching the export Diff.
6. Compare exported screenshots against Play screenshots (parity, §6).
7. State plainly what was not tested (no device, no signing, no store).

An export that was built but not launched is reported as exactly that.
"Export works" requires launch evidence.

## 9. Agent tool tests

Every tool in `14-agent-tool-catalogue.md` has:

- Contract tests for requires/ensures/each named error.
- Confirmation tests: download, delete and broad-scope tools refuse to run
  without the specified confirmation; confirmation text includes size,
  source, licence and scope as applicable.
- Cap tests: cost/size/count caps trigger refusal or confirmation exactly
  at the documented thresholds.
- Undo tests: apply, Undo, assert IR identity; Redo, assert reapplied
  identity; partial-failure transactions leave zero change.
- Evidence tests: tools that promise screenshot evidence produce images
  from the real preview/Play, attached to the transaction record.
- Abuse tests: the agent cannot exceed caps by splitting one broad action
  into many small ones inside a single user request.

## 10. Localisation tests

- Every user-facing string exists in fa and en; missing keys fail CI.
- RTL layout tests for Persian: panels, cards, sentence builder, Diff and
  confirmation dialogs mirror correctly; numbers, IDs and licence names
  remain unaltered.
- Sentence-builder grammar tests: generated Persian sentences parse back
  to identical card parameters; ambiguous sentences ask, never guess.
- Screenshot fixtures include fa and en variants of key screens.

## 11. Performance and budget tests

- Weak-device budget is a test fixture, not a slogan: defined device class,
  frame-time ceiling, memory ceiling, texture and polygon budgets per tier.
- Editor tests: opening a large project, placing many objects, terrain
  regeneration and asset search stay responsive; heavy work is async with
  progress and cancellation.
- Export size regression: fixture project export size tracked; unexplained
  growth fails the gate.
- Startup, Play-start and export-start latencies are measured and trended.

## 12. Security tests

Cross-reference `11-security.md`: malicious asset files (path traversal in
archives, oversized decompression, script-bearing formats), prompt-injection
fixtures in asset descriptions and imported text, confirmation bypass
attempts, keystore handling, and update/template hash verification. Each
has a named test; a security regression blocks release regardless of stage.

## 13. CI and stage gates

- CI green is necessary, never sufficient. Stage completion requires:
  pushed commit, green CI, PROGRESS evidence, and artefact evidence
  (screenshots, Play recording or test report, export launch report).
- Red CI means fix-first in the same run: read the log, fix the cause,
  re-run; never merge around a red gate or weaken a test to pass.
- Flaky tests are quarantined only with an owner, a reason and an expiry;
  quarantined contract/parity/export tests block stage completion.
- Test reports are stored with the stage evidence so Amin can see what was
  actually verified, in plain language, fa/en summary on top.

## 14. What is not tested here

- Store review outcomes, third-party site availability, and hardware
  outside the defined device matrix are stated as untested, not implied.
- Aesthetic quality is judged by Amin's screenshot gate; tests guarantee
  consistency and function, not taste.
