# Stage 54 evidence — beta programme and auto-update

## Artifacts

- `ui-flow.log` — real Playwright UI Updates panel fa RTL / en LTR weak (۹ FPS)
  and ultra: version 0.1.0, 5 failure rows; install demo message «به‌روزرسانی
  نصب شد؛ قبل از اجرا از پروژه‌ها پشتیبان گرفته شد.» state 0.1.0 →
  0.2.0-demo signed:false previous 0.1.0 backup true; rollback message «به
  نسخهٔ قبلی برگشت؛ پروژه‌ها دست‌نخورده می‌مونن.»; crash preview
  leaksSecret=false redacted=true; changelog fa/en; 0 console errors.
- `update-api.log` — GET /api/updater 200 version 0.1.0 channel stable
  autoCheck false crashOptIn false offlineUsable true feedbackConfigured false
  failureCodes 5 changelogFa/En 3; manual unsigned install while autoCheck off
  status 200 installed 0.2.0-demo signed=false (offline optional); corrupt
  package status 409 code UPDATE_HASH_MISMATCH translated message; install demo
  previous 0.1.0 backup true state hash `02f16691e749`; rollback restored
  0.1.0 artifact hash `cb6e790d18e5` state hash `25f35cd077c3`
  exactRestore=true; crash preview opt-in enabled true uploaded false preview
  true leaksSecret=false leaksPath=false redacted true.
- `screenshots/stage-54-{update-installed-weak,update-panel-weak,
  update-panel-ultra}-{fa,en}.png` (6) real UI fa/en weak/ultra.
- Focused logs `ir-focused-tests.log` (updater_tests 4 incl opt-out/rollout/
  halt/beta/install/rollback exact, corrupt/tampered rejected, crash scrub,
  corrupted package proptest), `ui-check.log` (0 errors 184 warnings),
  `ui-test.log` 26/26, `ui-build.log` OK, `licence.log` 121 crates / 96 npm +
  pins OK (sha2 already in workspace lock, no new external pin).
- Docs `docs/UPDATE.md`.

## Honest notes

- No remote update server/network fetch is performed; check_for_update opt-out
  returns checked=false; local signed:false demo package exercises
  verification/install/rollback/persistence.
- Signed packages require trusted key+verifier and are rejected when
  unverifiable; Amin's certificate is not in repo, so unsigned builds are
  labelled signed:false and require explicit manual confirmation (no
  auto-install).
- Crash reports never upload (preview/consent only) and are scrubbed of
  secrets/project paths; feedback URL awaits Amin's approval.
