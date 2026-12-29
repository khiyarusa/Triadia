# Stage 32 evidence — agent safety, cost, confirmation and audit

All artefacts come from the running editor/server (`app-shell` + `ui/dist`) on
moz1 with real Command Bus transactions and the local per-project audit log.

## What was built

- **Permission tiers** in `Project.agent.safety.permissions`: `read`,
  `edit`, `download_install` (default **off**), `destructive`, `spend`
  (conservative defaults documented in docs/SAFETY.md). `tool_tier` /
  `commands_tier` classify every catalogue/scene tool and Command batch; all
  agent paths (`/commands` agent actor, `/agent/tools/run`, `/agent/chat`,
  `/agent/run-step`, `/agent/vision/loop`) pre-check in Rust and deny with
  bilingual `403 TIER_DENIED` naming the tier.
- **Budgets with hard stops** (`projectTokens` 2000, `sessionTokens` 500,
  `sessionSecs` 300; validated): usage derived from audit actor=agent costs
  and local session file; pre-check refuses before spending with
  `409 AGENT_BUDGET_HARD_STOP` / `AGENT_SESSION_BUDGET` / `AGENT_SESSION_TIME`
  (one large call can never exceed a cap); 50/80/100% warnings computed in
  Rust and returned by `GET /agent/safety`.
- **Confirmations** showing fa/en message, Diff summary, cost estimate and
  licence impact: preview responses add `costEstimateTokens` +
  `licenceImpact` (asset id/source/licence/hash); Editor confirm modal and
  Assistant tool confirm box display Diff/cost/licence before applying.
- **Append-only hash-chained audit**: `AuditEntry` adds `prevHash`,
  `entryHash` (blake3 over canonical entry bound to prev), `tier`,
  `licenceSummary`, `source`, `licence`, `assetHash`; `verify_chain` fails on
  any edit/reorder/truncation of chained entries; `GET /agent/audit`,
  `GET /agent/audit/export` (`triadia-audit-v1`), `POST /agent/audit/verify`,
  `POST /agent/audit/rollback {entryId, confirmed}` undoes to the checkpoint
  `afterHash` (confirmation required; undo appends system entries).
- **Kill switch** `POST /agent/kill` revokes the session instantly (`403
  AGENT_KILLED` on every agent path) while manual tools/Undo keep working;
  `POST /agent/session/reset` starts a fresh session.
- **UI/Assistant panel** Safety, budgets and audit section (tiers, budget
  inputs, usage bars + 50/80/100 warning lines, kill switch confirm/killed
  banner/new session, audit verified badge, verify/export, recent entries
  with actor/tool/cost/tier/hash/licence and rollback confirmation box);
  Editor confirm modal shows cost/licence lines. Docs: `docs/SAFETY.md`,
  docs/14 stage 32 amendment.

## Evidence files

- `ui-flow.log`, `console.log` — weak slice: default tiers read/edit/
  destructive/spend on, download_install off, budgets 2000/500/300s, warnings
  50/80/100, audit verified; place_box A nodes 16→17; generate_terrain
  confirmation box shows message + Diff + «هزینهٔ تخمینی: ۸ توکن» + «اثر
  مجوز: بدون تغییر دارایی یا مجوز», cancelled with nodes unchanged 17 hash
  unchanged; place_box B nodes 18 audit entries 2; project cap 8 spent 8
  shows usage 100% and warnings at 50/80/100%; audit verify chain intact,
  export `triadia-audit-v1` chain blake3 verified 3 entries; rollback
  confirmation shows Diff + cost + licence, confirmed rollback nodes 18→17
  hash exact checkpoint `f5c03b3228f4`; kill switch confirm → killed=true,
  tool while killed returns fa/en AGENT_KILLED and nodes stay 17, new session
  killed=false; console errors none, expected blocked=2.
- `safety-defaults-{fa,en}.png`, `safety-confirm-{fa,en}.png`,
  `safety-budget-warning-{fa,en}.png`,
  `safety-rollback-confirm-{fa,en}.png`, `safety-audit-{fa,en}.png`,
  `safety-killed-{fa,en}.png` → `screenshots/stage-32-*.png`.
- `audit-export.json` — real `triadia-audit-v1` export with chained entries.
- `agent-path.log` — API proof: defaults; tool run edit status 200 hash
  b9b09703 audit tool=place_box cost=4 tier=edit prevHash=genesis entryHash
  d80d0c980644 afterHash b9b09703; edit tier off 403 TIER_DENIED tier=edit
  fa/en; project cap 4 spent 4 → 409 AGENT_BUDGET_HARD_STOP pre-check fa/en
  hash unchanged; kill switch kill=200 killed=true then tool 403
  AGENT_KILLED fa/en; audit file tamper → verify verified=false
  brokenIndex=0 fa/en broken chain message.
- `tests.log` — full workspace green `TRIADIA_REQUIRE_GODOT=1` (107 suites,
  0 failed): Command Bus `stage32_tests` 3/3 (hash chain verifies, tamper
  label/cost/order/hash detected, real commit chain links genesis→hash,
  tier classification, safety validation, proptest any-tamper + undo exact),
  app-shell `stage32_tests` 1/1 (defaults, usage/warnings 50/80/100,
  project/session/time hard stops pre-check, tier denials edit/destructive/
  spend, kill switch + reset, preview cost/licence fields, audit export/
  verify/tamper/rollback exact checkpoint, all prior suites green).
- `ui-check.log` 0 errors (117 warnings), `ui-test.log` 26/26,
  `ui-build.log` exit 0, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Known gaps (honest)

- Rollback uses the in-memory Undo stack; after a server reload checkpoints
  older than the reload return a clear AUDIT_ROLLBACK_TARGET error instead of
  replaying inverses from disk.
- Session time cap is enforced on each agent action (not interrupting
  mid-tool); vision loop pre-checks projected cost up front.
- Legacy pre-stage-32 audit entries without hashes remain readable and do not
  break later chained entries; their tampering is not retroactively
  detectable.
- Generic previews show added-asset licence records; licence text edits on
  existing assets appear through Diff labels only.

Next: stage 33.
