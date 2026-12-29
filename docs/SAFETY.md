# Agent safety, cost, confirmation and audit (stage 32)

Stage 32 makes agent power predictable: five permission tiers, hard budget
caps with 50/80/100% warnings enforced in the Rust core before spending,
confirmation summaries showing Diff/cost/licence impact, an append-only
hash-chained audit log with rollback-to-checkpoint, and an instant kill
switch that revokes session permissions.

## Permission tiers

`Project.agent.safety.permissions` defaults (conservative):

| Tier | Default | Covers |
|---|---|---|
| `read` | on | validate/budget/search/inspect tools, vision capture |
| `edit` | on | scene tools (place/move/rotate/scale/material/light/camera/spawn), plan control |
| `download_install` | **off** | download/import/install asset tools, chat transcript delete |
| `destructive` | on (still confirmed) | delete/remove/clear tools, `generate_terrain`, delete commands |
| `spend` | on (budgeted) | chat plan request, vision loop, paid/token-spending tools |

`ir::agent_tools::tool_tier` and `commands_tier` classify every catalogue and
scene tool and every Command Bus batch. Permission is checked in Rust before
the action runs; a disabled tier returns `403 TIER_DENIED` with fa/en labels
naming the tier. Agent actor commands on `/commands`, scene tool runs, chat
planning, plan steps and vision loops all pass the same gate.

## Budgets and warnings

`Project.agent.safety.budgets { projectTokens=2000, sessionTokens=500,
sessionSecs=300 }` (validated 1–1,000,000 tokens, 5–3600 s; session > project
warns). Usage is derived from the append-only audit log (riyal cost sums for
actor `agent`, project total and session window since the local session file
`.triadia/agent_session.json` started). The core pre-checks before any spend:
`project_used + cost > projectTokens` → `409 AGENT_BUDGET_HARD_STOP`,
`session_used + cost > sessionTokens` → `409 AGENT_SESSION_BUDGET`, elapsed
session time > cap → `409 AGENT_SESSION_TIME`; a single large call can never
exceed a cap. Warnings are emitted at 50/80/100% (`GET
/api/projects/:id/agent/safety`, shown as bars + explicit fa/en warning
lines in the Assistant panel). Session reset starts fresh caps; tokens spent
are never refunded by reset.

## Confirmations

The Command Bus already requires confirmation for destructive/broad/delete/
download actions. Preview responses now include `costEstimateTokens` and
`licenceImpact` (added asset id/source/licence/hash), and the editor confirm
modal plus the Assistant tool confirm box show the fa/en message, Diff
summary, estimated token cost and licence impact (asset source/licence/hash
when an asset changes, otherwise «بدون تغییر دارایی یا مجوز» / no licence
changes) before applying.

## Append-only audit chain and rollback

Every audit entry (`AuditEntry` in `.triadia/audit.jsonl`) records who
(user/agent/system), what (transaction/tool/commands/labels), when
(timestampMs), Diff before/after hashes, token cost, tier, source/licence/
asset hash + licence summary for installs, and a blake3 hash chain
(`prevHash`, `entryHash` computed over the canonical entry with prev bound).
`verify_chain` recomputes every chained entry and checks linkage; any edit,
reorder or truncation of a chained entry fails verification (`POST
/api/projects/:id/agent/audit/verify` returns `verified:false` and the broken
index). Legacy pre-stage-32 entries without hashes remain readable and do
not break later chained entries. Endpoints: `GET .../agent/audit`, `GET
.../agent/audit/export` (`triadia-audit-v1`), `POST .../agent/audit/verify`,
`POST .../agent/audit/rollback {entryId, confirmed:true}` which undoes until
the project hash equals the checkpoint entry's `afterHash` (unconfirmed →
`409 CONFIRMATION_REQUIRED`; unreachable after reload → `AUDIT_ROLLBACK_TARGET`);
every undo appends a new `system` audit entry so the log stays append-only.

## Kill switch

`POST /api/projects/:id/agent/kill` writes `killed=true` with a revoke
timestamp in the local session file; every agent gate (commands, tools, chat,
steps, vision loop) immediately returns `403 AGENT_KILLED` in fa/en while
manual tools and Undo keep working. `POST .../agent/session/reset` starts a
new session (new id, fresh caps, `killed=false`).

## UI and tests

Assistant panel **Safety, budgets and audit** (fa RTL / en LTR): tier
checkboxes, budget inputs, project/session/time usage bars and warning lines
(50/80/100%), kill switch with confirmation + killed banner + new session,
hash-chain badge with verify/export buttons, recent audit entries with
actor/tool/cost/tier/hash/licence and rollback button with a confirmation box
showing Diff, cost and licence impact. Tests cover default tiers, strict
agent-gate denial, project/session/time hard stops and warnings, kill switch
+ reset, preview cost/licence fields, audit chain verification and tamper
detection, rollback to checkpoint hash, proptest any-tamper detection and
random agent command undo exactness.

## Known gaps (honest)

- Rollback uses the current in-memory Undo stack; after a server reload a
  checkpoint older than the reload is rejected with a clear fa/en message
  rather than replaying inverse commands from disk.
- Session time cap is checked on each agent action (not interrupt mid-tool);
  long vision loops check the projected cost up front.
- Legacy audit entries from stages before 32 have no hash chain and are
  preserved as-is; their tampering is not retroactively detectable.
- Licence impact in generic Command previews lists added asset records;
  editing strings/credit text inside existing assets is shown via the Diff
  labels only.
