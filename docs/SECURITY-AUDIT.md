# SECURITY-AUDIT.md — security hardening (stage 51)

## Threat model update and attack-surface inventory

`ir::security::attack_surface_inventory()` returns 10 surface rows with fa/en
areas, exposure, mitigations and status (rendered read-only in the Security
panel and `GET /api/security`):

1. Project IR parser — local file, full validation/finite caps/fuzz tests.
2. Project bundle import — shared safe-path contract, per-entry SHA-256,
   pre-import backup, forbidden paths.
3. Plugins — declarative allowlist sandbox, no file/network/native, caps/kill
   switch, SHA-256 every run, labelled unsigned.
4. Asset downloads — allowlisted sources, mandatory licence, SHA-256+source
   record, unknown licence blocked.
5. Agent tools — permission tiers, confirmation for spend/download/broad edit,
   tool output treated as data, hash-chained audit.
6. Safe code/graph — restricted GDScript subset, banned file/network/print,
   ops/loop caps, translated errors.
7. Save/profile files — versioning, checksum, backup recovery, telemetry
   rejection, fuzzed invalid input.
8. Game export — no keys in bundles, honest unsigned label, output confined
   to project folder, safe paths.
9. Auto-update — hash+signature verification design before install, no forced
   updates, rollback; full implementation in stage 54 (`design-pending-stage54`).
10. Network/telemetry — none by default, no accounts; future online features
    separate and opt-in (`none-by-default`).

## Hardening helpers (`ir::security`)

- `validate_archive_path`: rejects empty/too-long/control/NUL, absolute,
  backslash, Windows drive letters, `.`/`..` traversal, empty segments, and
  secret/key files (`.key`, `.pem`, `.p12`, `.pfx`, `.ssh/`, `id_rsa`);
  bilingual `ARCHIVE_*` messages. Proptest fuzzes random path combinations and
  asserts no accepted path can escape. Bundle import keeps its own forbidden
  path checks on top (`project.ir.json`/manifest/entries, `.triadia/`,
  `config/`, `exports/`, `generated/`, keys).
- `redact_secrets`: redacts `sk-`, `sk_`, `ghp_`, `github_pat_`, `AKIA`,
  `xoxb-`, `Bearer` tokens and multi-line PEM private keys to
  `[redacted]`/`[redacted-private-key]`; `contains_secret_like` detects them.
  `app_shell::logging::redact` now calls this before the existing token/field
  redaction, so logs/errors/audit fields never store provider/AWS keys or PEM
  material.
- `validate_download_record`: requires source, clear licence (unknown/
  NOASSERTION/none rejected `DOWNLOAD_LICENCE_UNKNOWN`), 64-hex SHA-256 and
  non-empty bytes; generic for assets/templates/plugins.
- `security_messages`: 5 plain fa/en messages (blocked unknown download,
  unsigned plugin hash check, unsafe package, keys never logged, unsigned
  update). `security_report()` exposes privacy `telemetry:false`,
  `accounts:false`, `networkByDefault:false`, redaction list, download
  integrity, unsigned `signed:false` update design, fuzz corpus (secret
  samples replaced with `[redacted-sample]`), attack surface and messages.
- HTTP `GET /api/security` (top-level, read-only, no project mutation) +
  read-tier agent tool `security_check` (4 tokens); `SecurityPanel.svelte`
  fa/en RTL shows privacy, surface status pills, safety messages, corpus count,
  update honesty note and dependency audit counts. Stage 51 adds no
  scene-mutating command, so Undo-all contract is unchanged (hash test passes;
  existing command/proptest suites cover mutations).

## Fuzz corpus and parser fuzzing

`ir::security::fuzz_corpus()` has 15 deterministic cases covering traversal,
absolute/drive/backslash/NUL/empty paths, private-key/forbidden paths, secret
patterns (sk/ghp/AKIA/PEM), garbage save JSON, telemetry-bearing profile file
and forbidden bundle key. `examples/security_audit.rs` runs them and writes
`docs/evidence/stage-51/fuzz-results.log` (15 cases, 0 failed) and
`security-report.json`. Proptests: random archive entry path fuzz (no escape),
random bytes parser fuzz for save/profile/replay/IR (`migrate_save_text`,
`import_profile_file`, `parse_replay`, `parse_project_bytes`) never panic, and
secret redaction fuzz never leaks known patterns. Existing
plugin/code/graph/bundle fuzz tests remain green.

## Dependency and licence audit

`scripts/security-audit.py` parses `Cargo.lock` (121 crates), `ui/bun.lock`
(124 lock entries) and `docs/pins.json` (5 pins) offline and writes
`docs/evidence/stage-51/dependency-audit.json`. Licence policy is enforced by
`scripts/licence-scan.py --check` (121 crates / 96 npm packages allowlisted)
and `scripts/verify-pins.py`; no new pin/dependency was added in stage 51.
Honest note: moz1 has no network advisory DB access in this run (`cargo audit`
advisory fetch not performed); triage is offline version pin + licence policy
+ review, no open critical/high issue without mitigation is recorded, and the
report says so explicitly.

## Archive fuzz, bundle and export checks

- `stage51_tests` (ir): corpus paths/secrets/save/profile, download record
  validation, attack surface/messages/report privacy and unsigned honesty,
  archive path proptest, parser byte fuzz proptest, secret redaction
  proptest, no-op hash test.
- `command-bus/tests/stage51_tests.rs`: audit hash-chain 3-entry append,
  verifies clean chain, tampered label/hash breaks `verify_chain`, redaction
  check, read-only preview keeps project hash.
- `app-shell/tests/stage51_tests.rs`: logging redaction of sk/ghp/AKIA/PEM and
  secret-named fields; real HTTP `GET /api/security` counts/privacy/update
  design/corpus/licence check and no raw secret samples in response; agent
  catalogue `security_check`; invalid bundle import returns safe 4xx JSON.
- Real bundle export audit (`docs/evidence/stage-51/security-api.log`):
  entries `bundle.json, project.ir.json, assets.manifest.json,
  licence-report.json, LICENCE-REPORT.txt`, `forbiddenPath=False`, bundle
  18,399 bytes; no keys/config/exports/traversal entries.
- Real UI screenshots (`screenshots/stage-51-security-panel-*.png`) fa/en at
  weak/ultra presets, 10 rows, 5 messages, 0 console errors.

## fa/en security messages

All messages avoid jargon/scary wording and never leak internals or secrets:
see `security_messages()` (fa/en titles and bodies) rendered in the panel and
returned by `/api/security` (plus existing `ARCHIVE_*`, `DOWNLOAD_*`,
`SAVE_*`, `CODE_BANNED_API`, plugin unsigned/hash notices). Message bodies
explain what happened and what the user can do next.

## Known gaps / honest limits

- Online vulnerability database fetch (e.g. RustSec/OSV) is not run on moz1
  (offline); dependency audit is pin + licence + manual review and says so.
- Auto-update verification/rollback is a design contract here; concrete
  verification/install/rollback implementation lands in stage 54.
- Screen-reader / OS sandbox / code-signing of maker installers remain OS and
  Amin-certificate tasks (unsigned labelled honestly).
- Prompt-injection defences rely on permission tiers, confirmation classes and
  treating tool results as data; no model-level jailbreak guarantee is claimed.
