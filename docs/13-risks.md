# 13 — Risks

Status: living risk register, locked format. Product name tentative:
**Triadia** (no suffix, unconfirmed). Each risk states cause, impact,
likelihood, mitigation already in the design, trigger that tells us it is
happening, and fallback. Risks are reviewed at every band gate in
`12-roadmap.md`; a materialised risk becomes an issue with an owner, not a
surprise.

## 1. Rating scale

- Likelihood: low / medium / high, judged for the 00–59 horizon.
- Impact: low (annoyance), medium (stage delay or feature cut), high
  (product promise broken), critical (legal, safety or trust failure).
- Every high/critical risk has a mitigation in the locked design and a
  named fallback that does not violate licence, security or honesty rules.

## 2. Product and audience risks

### R01 — Beginner's brain hangs (high / critical)

- Cause: 3D is inherently spatial; panels, gizmos and concepts overwhelm.
- Mitigation: slice-first design, behavior cards, Persian sentence
  builder, presets, one obvious next action, near-full-page canvas.
- Trigger: beta users stall in first session; screenshot gate feedback.
- Fallback: cut surface area, add guided first-game path, delay advanced
  panels behind progressive disclosure. Never solve by removing power
  silently; hide depth, do not delete it.

### R02 — Looks like a mockup, not a game (medium / high)

- Cause: flat lighting, sparse scenes, placeholder assets read as fake.
- Mitigation: HDRI sky, PBR materials, tiers, style presets, screenshot
  gate at stage 09 with Amin judging real captures.
- Trigger: slice screenshots rejected; parity fixtures look empty.
- Fallback: invest stages in look presets and sample scenes before new
  mechanics; reduce scope elsewhere.

### R03 — Preview lies about Play/export (medium / critical)

- Cause: Three.js preview and Godot renderer differ; IR converter bugs.
- Mitigation: single IR, single converter for Play/export, screenshot
  parity tests with documented renderer differences.
- Trigger: parity failures beyond tolerance; user reports "it changed".
- Fallback: compensate in preview, document trait, or move preview closer
  to Godot rendering for the affected feature; never ship known lies.

### R04 — Scope explosion across 60 stages (high / high)

- Cause: every genre and feature looks one stage away.
- Mitigation: band gates, explicit non-goals, amendment-before-build rule.
- Trigger: stages slipping, half-finished bands, PROGRESS debt.
- Fallback: cut from the end of a band, protect slice/templates/export;
  a smaller complete tool beats a larger broken one.

### R05 — Name/trademark conflict (low / medium)

- Cause: "Triadia" is tentative and unconfirmed; similar products may exist.
- Mitigation: name marked tentative everywhere; check before release band.
- Trigger: search/store check finds conflict.
- Fallback: rename before public release; internal docs use the name as a
  placeholder only.

## 3. Technical risks

### R06 — Godot version or template changes break export (medium / high)

- Cause: pinned Godot 4.8-stable (2026-12-10) templates (~1.3 GB),
  Android JDK 17 / SDK API 36 requirements may shift or be mis-recorded.
- Mitigation: stage 00 verification with evidence, exact pin, hash checks,
  deliberate upgrade procedure, export launch tests.
- Trigger: stage 00 verification contradicts this package; export tests fail.
- Fallback: correct the pin before building; stay on a verified older
  stable rather than chase latest.

### R07 — Weak devices cannot run exported games (medium / critical)

- Cause: downloaded assets and effects exceed phone budgets.
- Mitigation: weak tier, texture/polygon caps, LOD/decimation, budget
  overlay, weak-device Play/export tests as gates.
- Trigger: frame-time/memory budget failures on fixture projects.
- Fallback: stricter defaults, smaller asset variants, effect cuts on weak
  tier; honesty in export report about device class.

### R08 — CSG/procedural geometry produces broken meshes (high / medium)

- Cause: boolean and generator edge cases create non-manifold geometry.
- Mitigation: contract/property tests, mesh validation, repair or refusal
  with plain message, Undo always available.
- Trigger: validation failures, parity fixture breakage, crash reports.
- Fallback: constrain parameters to safe ranges, offer primitive-based
  alternative, quarantine broken result without corrupting scene.

### R09 — Rig/animation retargeting looks wrong (medium / medium)

- Cause: skeleton differences, root motion, foot sliding.
- Mitigation: verified ready rigs, standard skeleton target, timeline
  preview, Play tests observing movement state.
- Trigger: slice character movement rejected at screenshot/video gate.
- Fallback: ship matched rig+animation sets only; limit retargeting to
  compatible skeletons with clear labelling.

### R10 — Editor performance on large projects (medium / high)

- Cause: scene size, terrain regeneration, asset library growth.
- Mitigation: Rust core, async heavy work, instancing/merging, performance
  stage 48, responsiveness tests.
- Trigger: latency regressions in editor tests; beta complaints.
- Fallback: streaming/pagination of library, lower preview fidelity toggle,
  background optimisation with progress and cancellation.

### R11 — Save/IR migration breaks old projects (medium / high)

- Cause: schema evolution across 60 stages and post-release versions.
- Mitigation: versioned IR, migration tests, save-compatibility warnings
  at export, snapshots before upgrade.
- Trigger: round-trip property failures; beta project fails to open.
- Fallback: read-only recovery mode exporting assets/scenes; never silent
  data loss.

### R12 — Blender/tool pipeline fragility (medium / medium)

- Cause: headless Blender, glTF Transform, meshoptimizer, Draco, KTX,
  FFmpeg version/licence/config differences across machines.
- Mitigation: pins with hash verification, external-tool isolation,
  exports that work without optional tools, stage 00 verification.
- Trigger: conversion failures on clean machine tests.
- Fallback: replace tool or implement narrow function in Rust core;
  never bundle an unverified binary.

## 4. Licence and legal risks

### R13 — Asset licence misread or changed (medium / critical)

- Cause: mixed sources (OpenGameArt, Sketchfab, Quaternius per-pack),
  filters wrong, pages changed after download.
- Mitigation: allow-list, per-asset record with evidence, stricter-reading
  rule, export re-validation, credits pipeline.
- Trigger: live-source check finds posture change; user dispute.
- Fallback: suspend source, refuse ambiguous assets, replace affected
  bundled content; existing verified records remain the evidence trail.

### R14 — User imports pirated/ripped assets (high / high)

- Cause: famous characters/cars/music are what beginners ask for.
- Mitigation: agent refuses by-name requests with legal alternatives,
  import warnings on suspicious metadata, plain rights reminder.
- Trigger: support/beta observation; store complaints about user games.
- Fallback: stronger warnings and education; Triadia never hosts or
  redistributes user imports, limiting exposure.

### R15 — Tool licence conflict (low / critical)

- Cause: FFmpeg build configuration, KTX components, dependency licence
  changes.
- Mitigation: licence names recorded with verify-at-doc-lock, LGPL-only
  FFmpeg rule or external-optional, dependency licence re-checks.
- Trigger: stage 00 or update audit finds conflict.
- Fallback: replace tool before the stage needing it; no workaround that
  ships conflicting binaries.

### R16 — Store policy rejection of user games (medium / medium)

- Cause: permissions, signing, content or metadata rules change.
- Mitigation: minimal permissions, AAB option, store checklists, honest
  limits, no injected trackers/ads.
- Trigger: beta users report rejections.
- Fallback: update checklists and defaults; Triadia prepares artefacts,
  stores decide — stated plainly.

## 5. Agent risks

### R17 — Agent does broad damage confidently (medium / critical)

- Cause: misread instruction, over-broad tool scope, cap-splitting.
- Mitigation: Command Bus preview/Diff/Undo, download/delete/broad
  confirmation, aggregate caps per request, stop button, history audit.
- Trigger: confirmation-bypass or cap tests fail; beta incident.
- Fallback: tighten caps and confirmation thresholds; disable agent tool
  groups until fixed. Agent is an accelerator, never a requirement.

### R18 — Prompt injection via assets/web text (high / high)

- Cause: asset descriptions and imported text crafted as instructions.
- Mitigation: data-not-instruction rule, tool-generated confirmation text,
  no shell/file/network beyond catalogue, injection fixtures in tests.
- Trigger: red-team fixture succeeds in triggering an action.
- Fallback: strip descriptions from agent context, require confirmation
  for wider action classes, ship fix before re-enabling affected tools.

### R19 — Agent cost/latency makes tool feel broken (medium / medium)

- Cause: model limits, slow tools, huge downloads.
- Mitigation: cost/size caps, progress and cancellation, local tools for
  deterministic work, agent optional for core building.
- Trigger: beta sessions wait or hit caps repeatedly.
- Fallback: narrower agent tasks, cached search results, clearer cap
  messaging in fa/en.

## 6. Delivery and resource risks

### R20 — Building-agent churn and false completion (high / high)

- Cause: long stages, stuck agents, claims ahead of artefacts.
- Mitigation: supervision checking server/session plus repo, fix-first
  red CI, stage evidence rules, screenshot gates.
- Trigger: PROGRESS debt, unlaunched exports claimed done.
- Fallback: smaller stage slices, restart/continue protocol, scope cut
  rather than quality cut.

### R21 — Server/disk constraints stall builds (medium / medium)

- Cause: template/SDK sizes, asset caches, CI artefacts.
- Mitigation: shared template cache, size discipline, cleanup rules that
  protect active projects, no extra pressure on constrained servers.
- Trigger: disk-full freezes, CI artefact failures.
- Fallback: per-target template subsets, cache eviction policy, move
  heavy verification to capable hosts.

### R22 — Single-maintainer bus factor (medium / high)

- Cause: Amin plus agents; knowledge concentrated in docs and memory.
- Mitigation: exhaustive documentation package, contracts, PROGRESS
  evidence, reproducible pins.
- Trigger: pause in development; new contributor cannot build.
- Fallback: docs-first recovery; slice remains shippable at each band gate.

### R23 — Market/platform shifts (low / medium)

- Cause: Godot direction, Android policy, asset-source terms change.
- Mitigation: pinned versions, source suspension path, export honesty,
  amendment process.
- Trigger: upstream announcements affecting pins or sources.
- Fallback: stay on verified pins while evaluating; replace source/tool;
  communicate plainly to users.

## 7. Review cadence

- Stage 00: R06, R13, R15 verified with evidence before doc lock.
- Stage 09 hard stop: R01, R02, R03, R09 judged from real screenshots.
- Each band gate: full register review; new risks appended with IDs,
  never renumbered.
- Release band: R05, R13–R16, R18 final audit before publishing.
