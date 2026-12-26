# 09 — Export: Android and PC

Status: locked export contract. Product name tentative: **Triadia** (no
suffix, unconfirmed). Triadia is built on the Godot engine (MIT), not an
engine from scratch. Export means producing a real, installable, playable
game from the single internal representation (IR) — never a video, never a
"project folder only" substitute, and never a build that only the building
agent claims works.

## 1. What export must guarantee

1. The exported game is the same game the user saw in Play. Play and export
   both run through Godot from the same IR; the Three.js preview is an
   editor view, not a second game.
2. A beginner can export with one obvious action, sensible defaults and no
   account, no command line and no manual SDK installation for the default
   path.
3. Every export is preceded by validation and followed by an automated
   test run or an honest statement of what could not be tested.
4. Export never mutates the project. Optimisation for export works on a
   copy; the editable project keeps full-quality originals.
5. Licences and credits are re-validated and embedded on every export
   (see `08-assets-licences.md`).
6. Failure is plain-language, fa/en, with the exact fix or the exact asset,
   scene or setting that blocks the build. No raw stack traces as the only
   explanation.

## 2. Targets

| Target | Artefact | Notes |
|---|---|---|
| Android | Installable APK by default; AAB optional | Installable APK is the success criterion |
| Windows PC | Executable plus data, zippable as one folder | No installer required for v1 |
| Linux PC | Executable plus data | Same IR, same content as Windows |
| macOS PC | App bundle where the build host permits | Never promised from a host that cannot sign/notarise; state limits plainly |

- Android and PC are the locked targets. Web export, consoles and iOS are
  out of scope unless a later amendment adds them; the agent must not
  promise them.
- One project exports to all targets from one IR. Per-target differences
  are limited to input mapping, graphics tier defaults and packaging.
- The slice (stages 00–09, third-person platformer) must prove Android APK
  and one PC target before the hard screenshot stop is passed.

## 3. Engine and template pinning

- Engine: **Godot 4.8-stable (2026-12-10), MIT**, as recorded for this
  package. Stage 00 re-verifies the exact stable release, its licence text
  and its export template availability before doc lock; if verification
  contradicts this line, the document is corrected before building, not
  after.
- Export templates are large (approximately **1.3 GB** for the full set).
  Triadia therefore:
  - downloads templates once, on first export, with explicit user
    confirmation showing size;
  - caches them outside projects, shared across projects;
  - verifies template hash after download and before each export;
  - offers per-target template subsets where Godot permits, so a phone-only
    user does not pay the full download;
  - never bundles templates into a project or an exported game.
- Template version must match the engine version exactly. A mismatch is a
  hard stop with a one-click repair (download the matching set), never a
  silent attempt with the wrong templates.
- Upgrading Godot is a deliberate, documented event: re-verify licence,
  templates, Android requirements and screenshot parity, then bump the pin.
  The tool never auto-upgrades the engine under an existing project.

## 4. Android requirements

Recorded requirements for the pinned engine, to be re-verified at stage 00:

- **JDK 17** for Android builds.
- **Android SDK with API 36** platform/build tools as required by the
  pinned Godot version.
- A signing key: Triadia generates and stores a per-user debug/release
  keystore through a guided flow; the beginner is told in plain language
  what the key is, that losing it blocks updates, and how to back it up.
  Keys are secrets: never logged, never committed, never shown in reports.
- Package identity: a valid unique application ID derived from the game
  name with user editing; collisions with installed apps are explained
  before install testing.

Behaviour rules:

- First Android export runs a guided, resumable setup: check JDK, check
  SDK, download what is missing with size confirmation, generate keystore,
  then build. Each step shows progress and can be cancelled safely.
- If the user already has a correct JDK/SDK, Triadia uses it read-only and
  does not reinstall or modify it.
- The default artefact is a directly installable **APK**. AAB is an
  advanced option for store publishing and is never the only output.
- Architecture defaults cover modern 64-bit ARM phones; adding 32-bit or
  x86 is an advanced choice with size consequences shown.
- Permissions in the exported game are minimal by default: no network, no
  storage, no microphone unless a behavior card in the project requires it,
  in which case export lists exactly which card asked for which permission.
- The exported game must run fully offline unless the game's own design
  uses networking features the user added deliberately.

## 5. PC requirements

- Windows and Linux builds are self-contained folders: executable, data
  pack, credits file, and a short readme in fa/en.
- No administrator rights, no installer, no registry writes for the default
  build. The game writes saves to the standard per-user location.
- Graphics defaults on PC start at balanced, with weak and ultra selectable
  in-game; the same three tiers plus advanced settings exist on Android.
- Controller, keyboard/mouse and touch (where present) mappings come from
  the same input definitions in the IR; export reports any unmapped action.

## 6. The export pipeline

Export is a Command Bus transaction against a copy of the IR, with preview
and Diff shown before anything is written outside the project:

1. **Validate.** Scene graph, behavior cards, asset records, licence
   records, input mappings, save data schema, graphics tier settings.
   Blocking errors stop here with named fixes.
2. **Optimise copy.** LOD selection, mesh merging where safe, texture
   resizing/compression per tier, audio compression, unused-asset removal.
   Every optimisation is listed in the export Diff with size saved.
3. **Convert.** IR to Godot project/scene resources through the single
   converter also used by Play. No second converter for export.
4. **Package.** Godot export with pinned templates for the chosen target.
5. **Verify artefact.** File exists, size sane, hash recorded, credits
   embedded, permissions as declared, version string matches project.
6. **Automated test.** Launch the build headlessly or on a connected
   device/emulator where available; run the automated Play test suite
   (see `10-testing-contracts.md`); capture screenshots for parity check.
7. **Report.** Plain fa/en summary: target, size, what was optimised, what
   was tested, what was not tested and why, where the file is.

Rules:

- Any step failing leaves the project untouched and removes partial
  artefacts or quarantines them clearly labelled as failed.
- Export is cancellable; cancellation leaves no half-written build that
  looks finished.
- Re-exporting an unchanged project produces a build with the same content
  hash apart from documented nondeterminism (timestamps, signing), which
  the report names.

## 7. Graphics tiers at export

- **Weak:** lowest texture caps, aggressive LOD distances, shadows reduced
  or off, post-processing off, target weak Android phones and old PCs.
- **Balanced:** default; full materials, moderate shadows and effects.
- **Ultra:** highest caps the assets support, full effects; still bounded
  by the weak-device budget warnings if the project itself is heavy.
- **Advanced:** per-setting overrides (texture cap, shadow quality, MSAA,
  render scale, LOD bias, effect toggles) stored in the IR and honoured by
  both Play and export identically.
- Tier choice is a runtime setting in the exported game as well as an
  export default; changing tier in-game never requires re-export.
- First launch on an unknown device picks a tier by measured capability,
  then lets the player change it; the choice persists in save data.

## 8. Size discipline

- Export report shows total size and the largest assets by contribution.
- Size caps are warnings with fixes, not silent failures: texture resize,
  audio recompress, LOD/decimation, unused asset removal — each offered as
  a Command Bus action with preview, Diff and Undo on the project.
- Template and SDK downloads are never counted as game size; the report
  separates tool downloads from artefact size so beginners are not misled.
- Delta honesty: if a re-export grows by more than a small threshold, the
  report names what grew.

## 9. Versioning and identity

- Every export carries game title, version (user-visible), build number
  (monotonic per project), Triadia version and Godot version in metadata
  and credits.
- Save-data compatibility: export warns if the save schema changed in a way
  that breaks older saves, and offers migration or a version bump.
- Icon and splash come from project settings with generated defaults; the
  beginner is never blocked by missing artwork, and defaults never use
  another product's branding.

## 10. Signing, stores and honesty limits

- Android release signing uses the user's keystore; Triadia never holds a
  copy of the user's key outside their machine and never uploads builds.
- Store publishing (Google Play, itch.io, Steam) is guidance, not
  automation, in v1: checklists in fa/en, artefact preparation, and honest
  statements about fees, review and signing requirements.
- macOS notarisation, Windows code-signing certificates and store fees are
  the user's costs; Triadia states this plainly instead of implying free
  signed distribution everywhere.
- Unsigned builds are labelled unsigned in the report; the tool never
  claims a build is store-ready when it is not.

## 11. Automated export tests

Minimum suite per export (detail in `10-testing-contracts.md`):

- Artefact exists, installs/launches, reaches first scene, renders
  non-blank frames, accepts simulated input, survives scene change, writes
  and reloads a save, exits cleanly.
- Screenshot parity: exported build screenshots compared with Play
  screenshots from the same IR state within tolerance; differences are
  reported with images, not hidden.
- Weak-tier run: the same smoke test at weak settings, with frame-time and
  memory recorded against the weak-device budget.
- Licence check: credits present, every asset record verified, no refused
  asset inside the package.
- If no device/emulator is available for Android, the report says the APK
  was built and statically verified but not device-tested; it never claims
  a device test that did not happen.

## 12. Agent rules for export

- The in-tool agent may prepare, validate and run exports through the
  catalogue tools in `14-agent-tool-catalogue.md`, with confirmation before
  large downloads, signing-key creation and any overwrite of an existing
  build.
- The agent never exports to a target the user did not choose, never
  uploads a build anywhere, and never shares a build link without explicit
  instruction.
- Test exports are labelled test builds, use debug signing where relevant,
  and are kept separate from release artefacts.

## 13. Stage obligations

- Stage 00: verify Godot pin, template size/source, JDK/SDK requirements
  and licence texts; record evidence; correct this document if reality
  differs.
- Slice 00–09: Android APK plus one PC target from the platformer slice,
  automated smoke test, screenshot parity, hard stop for Amin's screenshot
  approval before further stages.
- Later stages: AAB option, store checklists, size tooling, tier tuning,
  device matrix expansion — each behind its own verified export test.
- No stage may mark export "done" on a build that was not launched.
