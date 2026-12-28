# Agent chat, plan and checklist (stage 30)

Stage 30 gives the in-tool assistant a visible, beginner-safe home: fa/en
chat with progressive text chunks, a readable plan card before any action,
and a live checklist that can be approved, edited, rejected, paused, resumed,
retried, cancelled and undone. **No scene mutation happens before explicit
plan approval**, and every executing step runs through the Command Bus with
Diff and Undo.

## Plan / checklist schema (`Project.agent`, skip-default in the single IR)

- `AgentConfig { schemaVersion: 1, plans[], activePlanId }`; canonical JSON
  sorts plans by id and omits the field while default so earlier fixtures
  stay byte-identical. Schema versions > 99 raise
  `AGENT_SCHEMA_VERSION`.
- `AgentPlan { id, titleFa, titleEn, goalFa, goalEn, status, approved, steps[],
  riskFlags[], estimatedCostTokens, estimatedTimeSecs, createdSeq }`.
  Statuses: `draft`, `approved`, `running`, `paused`, `done`, `failed`,
  `cancelled`, `rejected`. A plan in approved/running/paused/done/failed/
  cancelled must have `approved=true`; draft/rejected must be unapproved
  (`AGENT_APPROVAL`).
- `AgentStep { id, index, titleFa, titleEn, toolId, commandKinds[],
  commands[] (serialized Command Bus batches), status, risk,
  requiresConfirmation, estimatedCostTokens, estimatedTimeSecs, noteFa/En,
  errorFa/En, resultHash }`. Step statuses: `pending`, `running`, `done`,
  `failed`, `skipped`; risks: `none`, `broad`, `delete`, `download`.
  Internal/forbidden commands (`restore*` helpers) are rejected
  (`AGENT_COMMAND`). Risk flags must match the union of step risks
  (`AGENT_RISK`); step cap 12 and cost cap 2000 tokens warn as
  `AGENT_BUDGET`.
- Plan ids are deterministic from project id + plan sequence + lowercased
  request (`plan-<12 hex>`); step ids are `<planId>-step-<index>`; no
  timestamps in IR so same IR + request is byte-identical.

## Chat transcript

Local per-project JSON at `<data-dir>/projects/<id>.triadia/.triadia/agent_chat.json`
(`triadia-agent-chat-v1`, messages with role/locale/text/chunks/planId/kind/
seq). Endpoints: `GET/POST /api/projects/:id/agent/chat`,
`GET /api/projects/:id/agent/chat/export`, `POST /api/projects/:id/agent/chat/delete`.
Corrupt transcript returns a bilingual `CHAT_CORRUPT` error instead of
crashing; deleting it restores a clean state. Transcripts never live inside
the scene IR and export/delete never change the scene hash.

## Planner and provider states

`ir::agent::plan_from_request` is a deterministic local planner that maps
fa/en requests to Command Bus batches using catalogued tools:
platform (`add_primitive`), warm light (`lighting_place_light`),
star (`add_primitive`), weak graphics (`graphics_set_preset`), local co-op
(`coop_convert_scene`, Broad), cutscene intro (`cutscene_apply_template`,
Broad) and audio showcase (`audio_apply_showcase`, Broad). Unmatched or empty
requests return bilingual suggestions. `text_chunks` splits assistant replies
for progressive rendering in the chat bubble (the UI streams chunks).

`GET /api/agent/status` reports `ready`, `no_key`, `offline` or
`rate_limited` with plain-language fa/en recovery copy. States are driven by
`TRIADIA_AGENT_API_KEY`, `TRIADIA_AGENT_OFFLINE=1` and
`TRIADIA_AGENT_RATE_LIMITED=1`. In non-ready states chat answers with the
recovery message, creates no plan and leaves the project hash unchanged.
The stage 30 planner is local and makes no network call; wiring an external
model with the user's own API key is an honest known gap listed below.

## Approval, execution and checkbox state machine

- Saving a chat plan uses `Command::SaveAgentPlan` with actor `agent`, tool
  `agent_plan`, cost 4; only plan state changes (preview diff human text
  «برنامه‌های دستیار عوض می‌شن…» / `Assistant plans change`). The scene stays
  identical until approval.
- `POST /api/projects/:id/agent/approve` (`ApproveAgentPlan`) marks the draft
  approved; `agent/reject` rejects; `agent/edit-plan` (`UpdateAgentPlan`)
  edits title/goal/steps, skip/remove step, resets to unapproved draft and
  requires approval again.
- `POST /api/projects/:id/agent/run-step` refuses unapproved drafts
  (`409 PLAN_NOT_APPROVED`) and paused/cancelled/done/failed plans
  (`409 PLAN_NOT_RUNNING`). It executes exactly the next pending step's
  commands **plus** `UpdateAgentProgress` in one atomic Command Bus
  transaction with actor `agent`, tool = step tool id and token cost; scene,
  step status and plan status commit or roll back together. Failure marks the
  step/plan failed with bilingual error and leaves the scene at its prior
  hash.
- Pause, resume, cancel and retry-step use `agent/action`; cancel keeps
  completed steps applied (scene at last completed checkpoint). `undo-all`
  walks Undo until done steps are reverted, restoring the scene to before
  the steps ran without touching earlier human work.
- Property: approve-then-cancel at step k leaves exactly steps < k applied;
  serialise/restore is identity; fa/en render same step count and order;
  random command sequences undo/redo to the exact hash.

## UI and agent tools

Rail panel **دستیار / Assistant** (fa RTL, en LTR): service state card with
recovery message, chat bubbles with progressive chunks, example chips when
empty, send/export/delete with confirmation, plan card with status badge,
goal, estimate, risk flags, progress bar, step checklist (status glyph, tool
chip, cost, risk, command kinds, error, retry), approve/reject/edit
(edit title/goal/step titles, skip or remove steps), run next step,
pause/resume/cancel, undo-all and last-step Diff summary. Empty, no-key,
offline and rate-limited states are all real UI states.

Tools catalogued in docs/14: `agent_plan_request` (4, None — saves a draft
plan), `agent_control_plan` (4, None/approved context — approve/edit/pause/
resume/cancel/retry/undo-all via Command Bus), `agent_validate_plan`
(read-only) and `agent_chat_transcript` (local export/delete, no scene
mutation).

## Validation codes (fa/en)

`AGENT_SCHEMA_VERSION`, `AGENT_PLAN`, `AGENT_STEP`, `AGENT_COMMAND`,
`AGENT_APPROVAL`, `AGENT_RISK`, `AGENT_BUDGET`, plus runtime
`PLAN_NOT_APPROVED`, `PLAN_NOT_RUNNING`, `PLAN_NOT_CANCELLED`,
`AGENT_PLAN_EXISTS`, `AGENT_PLAN_NOT_FOUND`, `AGENT_PLAN_NOT_EDITABLE`,
`AGENT_STEP_NOT_FOUND`, `CHAT_CORRUPT`, `CHAT_EMPTY`.

## Honest known gaps

- The stage 30 planner is a deterministic local planner and makes no network
  call; external LLM provider streaming with the user's own API key is not
  wired yet (the status/no-key/offline/rate-limited states and UI are in
  place). Tool execution and approvals are real Command Bus transactions.
- Retrieval/vision steps, free-form multi-turn editing of plan commands and
  chat search are deferred to later agent stages (31+).
- Chat transcript is stored in a single local JSON file; very large
  transcripts are not paginated yet.
