# Stage 51 evidence — security hardening

## Artifacts

- `security-report.json` — real output of `cargo run -p app-shell --example
  security_audit`: attack-surface inventory 10 rows (fa/en mitigations, status
  hardened/none-by-default/design-pending-stage54), 5 fa/en safety messages,
  redacted fuzz corpus 15 cases, privacy telemetry/accounts/network all false,
  secret redaction list + bundle exclusions, download integrity requirements,
  update design signedRequired=true/forcedUpdates=false/signed:false note.
- `fuzz-results.log` — deterministic fuzz corpus run 15 cases 0 failed
  (traversal/absolute/drive/backslash/NUL/empty/private-key paths, sk/ghp/AKIA/
  PEM secrets redacted, garbage save, telemetry profile rejected, forbidden
  bundle key blocked), release 0.1.0.
- `dependency-audit.json` — offline dependency/licence audit from
  `scripts/security-audit.py`: Cargo.lock 121 crates, bun.lock 124 entries
  (licence scan reports 96 npm packages), 5 pins verified, offline advisory
  note, licence allowlist, secrets audit, openCriticalHigh empty, fa/en triage
  notes.
- `security-api.log` — real HTTP/runtime checks: `GET /api/security` status 200
  surface 10/messages 5/corpus 15/telemetry false/accounts false/
  updateSignedRequired true/forcedUpdates false/keysInBundles false/crates 121/
  npm 96/pins true; secret leak checks all false; real project bundle export
  18,399 bytes entries `bundle.json,project.ir.json,assets.manifest.json,
  licence-report.json,LICENCE-REPORT.txt` forbiddenPath=False; invalid bundle
  import status 422 safe error; catalogue includes `security_check`.
- `ui-flow.log` — real Playwright UI Security panel fa RTL / en LTR at weak
  (11 FPS chip) and ultra (8 FPS chip): 10 attack-surface rows, 5 messages,
  0 console errors; screenshots `screenshots/stage-51-security-panel-{weak,
  ultra}-{fa,en}.png`.
- `tests.log` — full `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace
  --all-targets -- --test-threads=1` green incl. IR `security_tests` 6
  (corpus paths/secrets/download integrity/surface/messages/privacy +
  archive path fuzz proptest + parser byte fuzz proptest no panic + secret
  redaction proptest + no-op hash), Command Bus `stage51_tests` 2 (audit
  hash-chain append/verify/tamper detection + redaction + read-only hash),
  app-shell `stage51_tests` 1 (logging redaction sk/ghp/AKIA/PEM + HTTP
  security endpoint + no raw secret samples + agent catalogue + safe bundle
  import error); all prior suites green including plugin/code/graph/bundle
  fuzz and undo-all proptests.
- `ui-check.log` (0 errors), `ui-test.log` 26/26, `ui-build.log` OK,
  `licence.log` 121 crates / 96 npm + pins OK (no new pin/dep).
- Docs: `docs/SECURITY-AUDIT.md`, `docs/11-security.md` §16,
  `docs/14-agent-tool-catalogue.md` stage 51 amendment.

## Notes

- Security UI is read-only; stage 51 adds no scene-mutating command so the
  Undo-all contract is unchanged (hash test + existing command suites green).
- No secrets printed anywhere; fake secret-like corpus samples are redacted in
  the HTTP report (`[redacted-sample]`) and logs (`[redacted]`).
- Honest gaps: offline advisory DB not fetched on moz1; auto-update concrete
  verification/rollback lands stage 54; unsigned packages labelled honestly.
