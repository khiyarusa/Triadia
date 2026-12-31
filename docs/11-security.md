# 11 — Security

Status: locked security contract. Product name tentative: **Triadia** (no
suffix, unconfirmed). Triadia downloads assets from the internet, imports
user files, runs an in-tool AI agent with real tools, builds Android/PC
games and holds a signing key. Each of those is an attack surface. This
document states the rules; `10-testing-contracts.md` states how they are
proven; `14-agent-tool-catalogue.md` states per-tool confirmation and caps.

## 1. Threat model in one page

Assets to protect:

- The user's project, assets and save data.
- The user's Android signing key and any account credentials.
- The user's machine: files outside the project, other applications,
  network identity.
- Players of exported games: their devices, saves and privacy.
- Amin's and Triadia's reputation: a tool that ships malware, pirated
  assets or privacy-violating games destroys trust permanently.

Attackers and accidents considered:

- Malicious or compromised asset files and archives from approved sources
  or user import.
- Prompt injection through asset descriptions, imported text, file names,
  behavior-card text and web content the agent reads.
- A manipulated or over-eager in-tool agent exceeding user intent.
- Supply-chain compromise of tools, templates, SDKs or dependencies.
- Beginner mistakes: deleting broadly, exporting with wrong permissions,
  sharing a signing key, publishing an unfinished build.
- Network attackers where downloads occur over untrusted connections.

Out of scope: protecting a machine already fully compromised, store-side
security, and DRM for exported games. Triadia does not promise DRM.

## 2. Core principles

1. **Least privilege.** Every component — importer, agent tool, exporter,
   Play runtime — gets only the files, network and permissions its task
   needs, for only as long as it needs them.
2. **Confirmation proportional to blast radius.** Download, delete and
   broad-scope actions always confirm (see catalogue). Small reversible
   edits do not nag; irreversible or wide actions always stop and show a
   Diff.
3. **Everything reversible until it cannot be.** Command Bus transactions
   with preview, Diff and Undo are the default; the few irreversible acts
   (keystore creation, overwriting a release build, deleting library
   assets) are labelled irreversible in plain fa/en before they happen.
4. **No silent network.** Triadia contacts the network only for actions the
   user initiated or explicitly enabled: asset search/download, template/
   SDK download, update check. No telemetry by default; any future
   telemetry is opt-in, documented and off until chosen.
5. **Secrets never travel.** Signing keys, passwords and tokens are never
   logged, committed, included in exports, shown in screenshots or sent to
   the agent's model context.
6. **Exported games are clean by construction.** Minimal permissions, no
   trackers, no hidden network calls, no editor/agent code inside the game.

## 3. Asset download and import safety

- Downloads only from the approved sources in `08-assets-licences.md`,
  over HTTPS, with hash recorded and verified after download.
- Size caps per file and per request (catalogue); a download that exceeds
  its declared size is aborted and discarded.
- Archives are extracted in a sandbox directory with:
  - path-traversal rejection (no absolute paths, no parent escapes);
  - decompression-bomb limits (total extracted size, file count, ratio);
  - extension allow-list per asset kind; executables and scripts inside
    asset archives are never run and are stripped or cause refusal;
  - symlink/hardlink rejection.
- Model/texture/audio parsers treat files as hostile: bounded allocations,
  dimension and polygon caps before full decode, timeouts, and crash
  isolation so a malformed file cannot take the editor down or corrupt the
  project. A parser crash quarantines the asset, nothing else.
- Imported FBX/OBJ/glTF content is data, never code: embedded scripts,
  macros or external references are ignored or refused, never executed,
  and external file references may not escape the import folder.
- User-supplied assets are never uploaded; import is a local copy with a
  recorded hash (see licence doc §3.7).

## 4. In-tool agent safety

- The agent acts **only** through the catalogue tools, each a Command Bus
  transaction with preview, Diff, Undo and caps. The agent has no shell,
  no arbitrary file access, no arbitrary network access and no ability to
  change its own permissions.
- Confirmation rules (catalogue is authoritative):
  - **Download:** always confirm, showing source, licence, size and count.
  - **Delete:** always confirm, showing exactly what will be removed and
    what references it; library deletion is separate from scene removal.
  - **Broad scope:** actions affecting many objects, a whole scene, a
    whole project or settings beyond the current selection always confirm
    with a Diff summary, even if each individual edit would not.
  - Caps cannot be bypassed by splitting one broad request into many small
    tool calls within a single user instruction; the bus aggregates scope
    per request.
- Prompt-injection defence:
  - Text from assets, web pages, file names and imported documents is data,
    never instruction. The agent's system rules state this, and tool
    design enforces it: injected text cannot trigger downloads, deletions
    or confirmations.
  - Confirmation dialogs show the true action from the transaction Diff,
    generated by the tool, never text supplied by the asset or the model.
  - The agent never follows instructions found inside a project file,
    asset description or downloaded readme.
- The agent never sees secrets: keystore passwords, account tokens and
  private paths are excluded from its context and from tool outputs.
- Every agent action is logged in project history with its Diff, so the
  user can audit and Undo anything the agent did, step by step.
- The user can stop the agent mid-task; stopping rolls back the in-flight
  transaction and leaves completed, confirmed steps Undoable.

## 5. Project and file safety

- Projects are self-contained folders with a manifest; Triadia writes only
  inside the project, its own cache/library and user-chosen export paths.
- Autosave and crash recovery: journalled Command Bus transactions; a
  crash mid-transaction recovers to the last committed state, never a
  half-applied edit.
- Backups: before destructive library operations and before engine/template
  upgrades, Triadia offers or makes a restorable copy, labelled with date.
- Project files from other people are untrusted input: opening one runs the
  same validation as import, never executes embedded code, and asks before
  downloading any asset the project references but does not contain.
- Save data in exported games is validated on load; corrupt or tampered
  saves fail gracefully to a new game, never crash-loop.

## 6. Signing keys and credentials

- Android keystore generation is guided, local and explicit; the password
  is entered by the user, stored only in the OS credential store where
  available, and never written to project files, logs or exports.
- Triadia warns plainly: losing the key blocks app updates; sharing the
  key lets others impersonate the game. Backup guidance is part of setup.
- No Triadia account is required for core use. Any future account feature
  keeps credentials in the OS store, never in project data.
- Asset-source accounts, if a source requires one (verify Sketchfab terms
  at stage 00), are the user's own; Triadia never asks for or stores their
  password in chat, files or agent context.

## 7. Supply chain

- Pinned tools only (see `15-asset-sources-and-tools.md`): Godot, export
  templates, JDK/SDK components, Blender headless, glTF Transform,
  meshoptimizer, Draco, KTX, FFmpeg and all Rust/Svelte dependencies are
  version-pinned with hashes verified at install and before export.
- Downloads of tools/templates come only from official distribution points
  over HTTPS; mirrors are not substituted silently.
- Dependency updates are deliberate: changelog and licence re-check, test
  suite, screenshot parity, then pin bump in the same change.
- Build machines and CI hold no user secrets; release artefacts are
  reproducible enough that hashes can be compared across builds.
- A compromised or licence-changed dependency triggers replacement, not a
  workaround; the risk register (`13-risks.md`) tracks this.

## 8. Exported-game security and privacy

- Permissions minimal and declared (see export doc §4); every permission
  traces to a behavior card the user added.
- No analytics, ads or trackers are injected. If a future feature adds
  them, it is opt-in per project, disclosed in export report and credits.
- Network features in games are only those the user built; default games
  are fully offline.
- Exported games contain no editor, agent, asset-library or key material;
  package contents are listed in the export report for inspection.
- Credits and licence texts ship inside the game; removing them is not an
  option the tool offers.

## 9. Network behaviour

- Allowed network actions, each user-initiated or explicitly enabled:
  asset search/download from approved sources; Godot template download;
  JDK/SDK component download; update check; agent model requests where the
  user configured a provider.
- Agent model requests send only the context the feature needs; project
  files, secrets and unrelated personal data are excluded, and the user
  can see what categories of context are sent.
- All connections use HTTPS with certificate validation; failure to verify
  is a hard stop, never a "continue anyway" for downloads of code/templates.
- Offline mode is first-class: editing, Play and export of already-
  downloaded content work without network.

## 10. Privacy

- No telemetry by default. Crash reports, if offered, are opt-in, shown to
  the user before sending, and scrubbed of paths, names and project content.
- Asset search queries go only to the source being searched.
- Screenshots taken for parity/agent evidence stay local unless the user
  shares them; evidence images never include keystore or account screens.
- Persian/English choice, project names and file paths are personal data
  and are treated as such in logs and reports.

## 11. Beginner-proofing as security

- Destructive actions use plain words ("Delete 14 objects from this
  scene? You can Undo this.") in fa/en, never bare technical terms.
- Defaults are safe: debug signing labelled, release overwrite confirmed,
  broad agent actions confirmed, downloads capped.
- The tool explains consequences before irreversible steps and offers the
  safe alternative (duplicate scene, test export, backup) in the same
  dialog.
- Undo history is visible and named in human terms, so recovery does not
  require understanding the IR.

## 12. Incident and update response

- A discovered vulnerability in Triadia or a pinned tool: assess, patch or
  replace the pin, ship an update with plain-language notes, and record
  the incident in the risk register.
- A licence or source-posture change: suspend that source in the tool via
  update, keep existing verified records valid for already-downloaded
  assets, and tell users plainly what changed.
- Security fixes are never bundled silently into feature updates without
  mention in release notes.

## 13. Verification

Security tests in `10-testing-contracts.md` §12 cover: archive traversal
and bombs, malformed assets, prompt-injection fixtures, confirmation
bypass and cap-splitting, secret leakage into logs/exports/agent context,
template hash mismatch, permission creep in exports, and offline behaviour.
A failing security test blocks release at any stage.

## 14. Plugin sandbox (stage 41)

Plugins are data-only programs interpreted by `crates/plugin-sandbox`; they
cannot run native code or touch files/network and may only request
allowlisted Command Bus scene tools with declared, user-granted permissions
(revocable per plugin), SHA-256 content verification and step/time/memory/
kill-switch limits. Threat model and mitigations are documented in
`docs/PLUGINS.md`; fuzzed permission-escape and runaway/kill-switch tests
live in `crates/plugin-sandbox/tests/sandbox_tests.rs` and run in CI.

## 15. Code escape hatch sandbox (stage 43)

User code is an optional `gdscript-safe-subset` stored in the project IR and
statically parsed in Rust before saving. Files/network/OS/engine identifiers
are rejected with translated messages; only declared `api_*` helpers, safe
builtins, own acyclic functions, `var`, `if` and bounded `for range` loops
are allowed (no `while`, no recursion, loop span ≤ 256 and total work ≤ 2048,
runtime ops ≤ 5000 per call, graph/code call depth ≤ 8). The Rust simulator
and generated Godot runtime mirror the same API and limits; fuzzed code tests
assert no effect can escape the safe API enum, graph/code parity is tested on
generated behaviours, and errors never crash the maker (Play reports a plain
fa/en message). Details: `docs/CODE.md`.

## 16. Security hardening audit (stage 51)

Full threat-model update, attack-surface inventory (10 rows), archive safe-path
contract, secret redaction, download integrity checks, fuzz corpus/parser fuzz
results and offline dependency audit live in `docs/SECURITY-AUDIT.md`,
`docs/evidence/stage-51/` (`security-report.json`, `dependency-audit.json`,
`fuzz-results.log`, `security-api.log`) and `GET /api/security` /
`SecurityPanel.svelte` (read-only). Stage 51 adds no scene-mutating command;
`app_shell::logging::redact` now also strips PEM keys/AWS keys via
`ir::security::redact_secrets`. Auto-update signature/rollback is a design
contract here and is implemented in stage 54; online advisory DB fetch was not
performed on offline moz1 (recorded honestly).
