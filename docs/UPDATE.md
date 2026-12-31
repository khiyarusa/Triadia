# UPDATE.md — beta programme and auto-update (stage 54)

## Offline-first policy

The maker works fully offline and updating is optional. `UpdateSettings`
defaults: channel `stable`, `auto_check: false`, `allow_beta: false`,
`crash_reports_opt_in: false`, `offline_usable: true`,
`keep_project_working: true`. `check_for_update` performs **no network check**
when `auto_check` is false (returns checked=false, reason network-opt-out with
fa/en message); opt-out stops all checks. Stable is default; beta requires
explicit opt-in (`allow_beta`). No update is ever forced.

## Update package manifest and verification

`UpdatePackage` format `triadia-update-v1`: version, channel, platform,
artifactName, sha256, size, signed, signature, minFromVersion, rolloutPercent,
halted, changelogFa/En. `verify_update_package` rejects wrong format/bad
manifest, SHA-256 mismatch (`UPDATE_HASH_MISMATCH`), size mismatch
(`UPDATE_SIZE_MISMATCH`), and signed packages that cannot be verified
(`UPDATE_SIGNATURE_UNVERIFIED`/`UPDATE_SIGNATURE_INVALID`). Signed packages
require a configured trusted public key and a non-empty detached signature
containing a verifier prefix; a plain hash is never accepted as a signature.
With no Amin signing certificate configured, real packages are honestly
`signed:false` and require explicit manual confirmation for install (never
auto-install); every package/UI surfaces this label.

## Staged rollout, halt, install and rollback

- `rollout_bucket(client_id)` is a deterministic 0..100 SHA-256 bucket;
  package `rollout_percent` gates install (`UPDATE_OUTSIDE_ROLLOUT` leaves
  current version intact).
- `halted: true` is a halt switch: check returns halted, install rejects
  `UPDATE_HALTED`.
- `install_update` verifies package bytes before touching state, snapshots the
  exact previous version/artifact/signed/state_hash into `previous`, marks
  `project_backup_before_update: true` (projects backed up before first run
  of new version), updates state and returns fa/en result. Failure leaves
  state untouched (tested with corrupted packages).
- `rollback_update` restores exact previous version + artifact hash +
  state hash (`exactRestore=true` in evidence), clears snapshot; no snapshot
  gives `UPDATE_NO_ROLLBACK` with fa/en recovery.
- `update_failure_catalogue` lists 5 plain fa/en recovery messages (hash
  mismatch, signature unverified, outside rollout, halted, no rollback).

## Crash reports and feedback

Crash reports are opt-in only. `build_crash_report` returns disabled/not
uploaded when off; when on, it returns a user-previewable report (`preview:
true`, `uploaded: false`), redacts secrets via stage 51 `redact_secrets`,
replaces project paths with `[project-path]`, filters path-like actions,
truncates to 10 actions and states containsSecrets/containsProjectFiles false.
Feedback destination awaits Amin's approval: `feedback_destination(None)`
returns configured=false with fa/en note and no guessed link; an approved URL
can be supplied explicitly.

## API and UI

HTTP (data-dir config/updater-state.json + updater-settings.json):
`GET /api/updater` (report with current/installed version, channel/settings,
state/previous, rollout sample buckets, failure catalogue, fa/en changelog
sample, feedback awaiting, privacy/update policy, offline messages);
`POST /api/updater/settings` (validated channel/settings persistence);
`GET /api/updater/demo-package` (local signed:false test package with artifact
bytes/base64 and honest label); `POST /api/updater/install` (base64 artifact,
manualConfirmed, clientId; 409 with translated error on failures);
`POST /api/updater/rollback`; `POST /api/updater/crash-preview`.

`UpdatePanel.svelte` (fa RTL / en LTR, `update.*` i18n): version/previous/
signed label, install test update (signed:false) / roll back, channel select,
auto-check opt-in, beta allow, crash-reports opt-in, offline/no-network note,
fa/en changelog sample, crash preview JSON scrubbed, feedback awaiting note,
failure catalogue. Rail tab "Updates" / «به‌روزرسانی‌ها».

## Tests and evidence

`ir/tests/updater_tests.rs` (4 + proptest): opt-out/rollout/halt/beta/install
with signed:false/manual confirm/rollback exact state hash; corrupt/tampered/
size/bad format/signed-unverified rejected leaving state intact; crash reports
off/on scrubbed paths/secrets + feedback pending; proptest corrupted packages
always rejected. Evidence `docs/evidence/stage-54/`: ui-flow.log (real
Playwright fa/en weak/ultra, install demo → 0.2.0-demo signed:false previous
0.1.0 backup true, rollback message), update-api.log (GET updater version
0.1.0 autoCheck false crashOptIn false offline true feedback false; manual
unsigned install while autoCheck off works offline; corrupt package 409
UPDATE_HASH_MISMATCH; exact rollback restore true; crash preview leaks false),
screenshots 6 fa/en weak/ultra. No new pin/dependency.

## Honest limits

Real remote update feed/download is not hosted/fetched in this offline stage;
install/rollback demo uses a local signed:false package and persisted local
state. Asymmetric signature verification is a configured-key seam: no Amin
certificate is present in the repo, so signed updates are rejected until a
real trusted key + verifier are configured; unsigned packages are labelled
signed:false and never auto-install. Crash "upload" is intentionally not
implemented (preview + consent only; no endpoint); feedback URL awaits Amin's
approval. Rollback restores maker update state/version/hash; restoring project
files relies on stage 40 backups created before new-version runs.
