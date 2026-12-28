# Stage 30 evidence — agent chat, plan and checklist

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`) with a real headless Chrome session and real Command Bus
transactions on moz1. Chat transcript is local per project; plans and
checklist state live in the single IR.

## What was built

- **IR** `Project.agent` (skip-default `AgentConfig` schema v1): plans with
  deterministic ids/goals/title fa+en, status state machine (`draft`,
  `approved`, `running`, `paused`, `done`, `failed`, `cancelled`,
  `rejected`), explicit `approved` flag, steps (`pending`, `running`, `done`,
  `failed`, `skipped`) carrying tool id, command kinds, serialized Command
  Bus batches, risk (`none`/`broad`/`delete`/`download`), confirmation flag,
  cost/time estimates, notes and fa/en errors, risk flags and cost caps.
  Canonical sorting + validation codes `AGENT_SCHEMA_VERSION`, `AGENT_PLAN`,
  `AGENT_STEP`, `AGENT_COMMAND`, `AGENT_APPROVAL`, `AGENT_RISK`,
  `AGENT_BUDGET`.
- **Local deterministic planner** (`ir::agent::plan_from_request`) fa/en
  keywords → Command Bus batches for platform/light/star/weak preset/co-op/
  cutscene/audio skills; unmatched/empty requests get bilingual suggestions.
  Progressive chunk renderer (`text_chunks`) streams assistant replies.
- **Provider states** ready/no_key/offline/rate_limited with plain-language
  fa/en recovery (`GET /api/agent/status`, env gates
  `TRIADIA_AGENT_API_KEY`, `TRIADIA_AGENT_OFFLINE=1`,
  `TRIADIA_AGENT_RATE_LIMITED=1`), no plan saved and project hash unchanged
  when not ready.
- **Commands** `SetAgentConfig`, `SaveAgentPlan`, `UpdateAgentPlan`,
  `ApproveAgentPlan`, `RejectAgentPlan`, `UpdateAgentProgress`,
  `RetryAgentStep` with preview/Diff/Undo/audit; plan draft save uses actor
  agent tool `agent_plan` cost 4; step execution batches step commands +
  `UpdateAgentProgress` in one atomic transaction with actor agent, step tool
  and token cost; failure marks step/plan failed bilingually with scene hash
  unchanged.
- **Server/API**: `GET /api/agent/status`, `GET/POST
  /api/projects/:id/agent/chat`, `GET .../agent/chat/export`, `POST
  .../agent/chat/delete`, `POST .../agent/approve|reject|edit-plan|run-step`,
  `POST .../agent/action` (pause/resume/cancel/retry-step/undo-all); local
  transcript file `.triadia/agent_chat.json` (`triadia-agent-chat-v1`) with
  corrupt-file rejection, persists across restart, export/delete never touch
  scenes or plans.
- **UI** rail **دستیار / Assistant** fa/en RTL: service state card, message
  bubbles with chunk streaming, example chips, send/export/delete with
  confirm, plan card with status/estimate/risk/progress, step checklist
  (glyph, tool, cost, risk, commands, error, retry), approve/reject/edit
  (titles, goals, step titles, skip/remove step → re-approval), run next,
  pause/resume/cancel, undo-all, last-step Diff summary.
- **Docs / agent catalogue**: `docs/AGENT-CHAT.md`; stage 30 tool amendment
  in `docs/14-agent-tool-catalogue.md` and `agent-tools` catalogue:
  `agent_plan_request` (4), `agent_control_plan` (4),
  `agent_validate_plan` (4 read-only), `agent_chat_transcript` (2, Delete).

## Evidence files

- `ui-flow.log`, `console.log` — real weak slice: status ready
  (local-planner, networkCall=false); empty fa/en; fa chat prompt «یه سکو و
  یه نور اضافه کن» produced draft plan 2 steps tools
  add_primitive/lighting_place_light cost 20 risk none with scene nodes
  16→16 (no mutation before approval; streaming indicator observed during
  chunk reveal); approve leaves nodes 16; run step 1 → step done/plan
  running/nodes 17 + Diff box; pause doneSteps=1; resume + run step 2 →
  plan done steps done/done nodes 18; second plan cancel at step 1 keeps
  completed step (nodes 18→19, cancelled, steps done/pending); undo-all
  restores nodes 19→18 doneSteps 0; console errors none.
- `agent-plan-{fa,en}.png`, `agent-midrun-{fa,en}.png`,
  `agent-done-{fa,en}.png`, `agent-cancelled-fa.png`,
  `agent-undone-{fa,en}.png`, `agent-empty-{fa,en}.png`,
  `agent-delete-confirm-fa.png`, `agent-empty-after-delete-{fa,en}.png`,
  `agent-{no_key,offline,rate_limited}-{fa,en}.png` →
  `screenshots/stage-30-*.png` (21 files incl. GIF).
- `agent-approve-pause-cancel-undo.gif` — 6 real UI frames (draft, approved,
  step1 done, paused, cancelled, undone) assembled from
  `gif-frames/*.png`, 720×405, 1.1 s per frame, 579,050 bytes.
- `agent-path.log` — API proof: chat plan draft status=200 planId
  `plan-0cf175d7da74` draft approved=false steps=2 audit tool=agent_plan
  cost=4 hashBefore `b594564496ac` → hash `29ae7d5773ee` nodes 16 diffEn
  «Assistant plans change (1 plan(s), active plan with 2 step(s), 0 done)»;
  run-step before approval 409 `PLAN_NOT_APPROVED` bilingual hash unchanged;
  approve; run step 1 status=200 addedNodes=1 changedFields=1 audit
  actor=agent tool=add_primitive cost=10; pause + run blocked 409
  `PLAN_NOT_RUNNING` bilingual; resume + run step 2 plan=done steps
  done/done nodes=18 audit tool=lighting_place_light cost=10; second plan
  cancel + undo-all nodes 18→19→18 undone=2 plan approved doneSteps=0; audit
  visible agent_plan=true add_primitive=true totalAgentAudit=5.
- `state-export.log` — transcript export JSON (`triadia-agent-chat-v1`,
  4 messages, `agent-chat-export.json`), delete confirm → empty transcript
  with plans kept=2, and no_key/offline/rate_limited UI recovery replies with
  no plan saved and unchanged project hash.
- `agent-chat-export.json` — real export payload.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (102 suites ok, 0 failed): IR `agent_tests` 4/4
  incl. proptest plan serialise/restore identity + fa/en parity + provider
  states, Command Bus `stage30_tests` 3/3 incl. proptest random agent
  commands undo/redo exact and atomic step batch undo, app-shell
  `stage30_tests` 2/2 HTTP chat/plan/approve/run/pause/cancel/undo-all/
  export/delete/restart persistence + empty/no_key/offline/rate_limited
  states, agent-tools catalogue unit test, all prior suites green.
- `ui-check.log` 0 errors (113 warnings), `ui-test.log` 26/26,
  `ui-build.log` exit 0, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Playtest notes

- Approve-then-cancel at step 1 applies only step 1; undo-all keeps earlier
  human work and restores scene to before the plan steps ran.
- Empty/offline/no-key/rate-limited states do not create plans and show
  plain fa/en recovery; chat input can be cleared via delete transcript.
- Chat is stored locally at `.triadia/agent_chat.json`; restarting the
  server restores both transcript and checklist state exactly.

## Known gaps (honest)

- The stage 30 planner is deterministic and local and makes **no network
  call**; streaming from an external LLM with the user's own API key is not
  wired yet (provider states, key gating, chunk streaming and plan/checklist
  execution are in place and tested).
- Plan editing covers title/goal/step titles/skip/remove step, not free-form
  command editing in the UI.
- Chat transcript is one local JSON file without pagination/search.
- UI Diff summary after a step shows changed fields count; the real added
  node detail is in the Command Bus Diff returned by the API/Undo flow.

Next: stage 31.
