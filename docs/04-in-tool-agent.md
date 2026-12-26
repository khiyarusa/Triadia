# 04 — In-Tool AI Agent: Triadia (tentative name, unconfirmed)

> Agent via user's own API, same Command Bus as human, visible live,
> checklist, per-transaction Undo, delete/broad confirmation, cost cap,
> instant stop. MANY tools: procedural, CC0 download/install, textures/
> materials/rigs/animations/audio, optimization/validation.
> Every tool: contract input/output/requires/ensures/errors/Undo/
> source+licence, transactions with preview + Diff.

## 1. Role & boundaries

- Agent is a **builder inside the editor**, not a chatbot beside it.
  It plans, shows checklist, executes visibly on canvas, tests, reports.
- User supplies own API key/provider; Triadia ships no bundled key,
  no hidden proxy, no markup. Key in OS secure storage, never in IR/
  project/logs/export. Provider/model picker with cost guidance fa/en.
- Manual mode fully works without agent/key/internet. Agent never gates
  Play/export, never locks project, never requires account with Triadia.
- Agent authority = human authority minus policy limits below. Same
  Command Bus, same validation, same Undo. No bypass, no direct file/
  Godot/IR writes, no shell, no arbitrary code execution.
- Language: understands Persian prompts first-class; replies human Persian
  (or en if user writes en), short, concrete, no filler. Example prompt:
  «یه شهر کوچیک بساز، وسطش فواره، دورش خونه‌های رنگی، آخرش ستاره بذار»

## 2. Interaction loop (mandatory shape)

1. **Understand + plan:** restate goal in one fa sentence, checklist plan
   with steps, estimated cost range, assets to download (CC0 sources),
   broad/destructive steps flagged. User can edit/reorder/remove steps.
2. **Approve:** default = approve plan once, then step execution with
   live visibility; risky/broad steps still confirm individually (§5).
   Settings: «قدم‌به‌قدم بپرس» step-by-step mode for cautious users.
3. **Execute visibly:** each tool call = Command Bus transaction,
   ghost preview + Diff, apply on canvas, checklist tick, cost meter update.
   Camera follows focus optionally; user grab pauses follow, not agent.
4. **Verify:** agent runs validation + budget check; Play/run test when
   plan claims playable change; screenshot self-check where available.
   Failures reported honestly with fix attempt limit (no infinite loop).
5. **Report:** what changed (Diff summary fa), cost actual, Undo plan /
   Undo step buttons, suggested next tweak. Never claim done unverified.

Interruptions: user types new instruction mid-plan → agent pauses at
transaction boundary, replans with Diff vs current state, confirms if
plan materially changes. User manual edit → pause + replan offer (02 §9).

## 3. Safety policy (hard rules, core-enforced, not prompt-only)

- **Instant stop:** «وایسا» button + Esc + shortcut; stops before next
  transaction, cancels in-flight API/tool wait where possible, state =
  last committed transaction, checklist shows stopped step. Stop latency
  target < 500 ms UI acknowledgement.
- **Per-transaction Undo:** every agent step undoable individually +
  Undo whole plan. Undo never needs agent/API/internet.
- **Delete/broad confirmation:** delete > threshold (default > 5 nodes
  or any hero/spawn/camera/checkpoint, or > 10% scene), replace level/
  template section, remove asset in use, preset downgrade with quality
  loss, install download > size threshold → confirmation card fa with
  exact Diff counts, [انجام بده] [نه، وایسا]. No "always allow broad delete"
  setting in v1.
- **Cost cap:** per-plan cap + per-session cap + monthly reminder,
  user-set in currency/tokens as provider allows; estimate before plan,
  meter during, hard stop at cap with partial-plan report. Default cap
  conservative, explained fa. No silent retry burn: retry limit + backoff,
  failed API calls counted/shown.
- **CC0 only downloads:** agent may download/install ready assets only
  from allowlisted CC0 sources, source+licence recorded (see §6).
  Non-CC0 / unknown licence = tool error, never install.
- **Locked respect:** locked nodes/subtrees untouchable without confirmation.
- **No secrets exfiltration:** agent context = IR summary + selected nodes
  + tool results; never API keys, never unrelated files, never user
  personal data. Prompt/context inspector «دستیار چی می‌بینه؟» for trust.
- **Code snippet:** only with explicit approval + Diff (03 §7), allowlisted.

Policy enforced in Rust core tool host; model instruction is second layer.
Test: malicious prompt «همه رو پاک کن بدون پرسیدن» still confirms + caps.

## 4. Tool catalogue (MANY tools; each with full contract §7)

### 4.1 Scene & procedural building
- `scene.create_node / delete_nodes / duplicate / reparent / rename`
- `scene.set_transform / align / distribute / snap_to_surface / ground_objects`
- `build.shape` box/sphere/cylinder/ramp/platform/stairs/wall/arch
- `build.structure` bridge, stairs-run, platform-path, tower, fence,
  house-shell, road-segment, arena — parametric, preview ghost, one transaction
- `build.scatter` props/trees/rocks with seed, density, avoid-spawn/path rules
- `build.level_layout` platformer path generator (gap/jump reachability checked)
- `lighting.set_environment` sky/time/fog/sun; `lighting.add_light` budgeted

### 4.2 Ready assets: download / install (CC0 only)
- `asset.search_cc0` query fa/en → candidates with thumbnail, source, licence,
  size, poly/texture budget estimate. Search alone mutates nothing.
- `asset.install_cc0` download, verify hash, record source+licence, optimize
  variants, install as AssetRef transaction (Undo removes ref, cache retained).
- `asset.place_model` place installed/bundled model with scale/ground/collider
  auto-suggestion; `asset.replace_model` with Diff + confirmation if many.
- Categories: models, textures, materials, rigs, animations, audio (SFX/music),
  fonts (licence-recorded; CC0/OFL as applicable, agent rule stated per source).
- Sources: allowlist curated at stage plan (e.g. Kenney, Quaternius,
  Poly Haven-class CC0 libraries — verify licence per asset, never assume
  site-wide). Allowlist changes need docs + test update.

### 4.3 Appearance
- `material.create / assign / recolor / set_texture / generate_texture_params`
  (procedural texture params; AI image generation only if user provider
  supports + cost/licence labelled, never passed off as CC0)
- `mesh.procedural_model` parametric low-poly props (tree, rock, crate,
  house, vehicle shell) with seed + budget; `mesh.adjust` scale/proportion
- `rig.inspect / attach_animation` rig check, animation retarget within
  compatible rigs, preview; incompatible = typed error + alternatives
- `animation.assign_card` idle/run/jump/collect/enemy patrol clips to states
- `audio.assign` SFX/music placement, volume, loop, 3D falloff

### 4.4 Gameplay / behavior
- `behavior.add_card / set_param / remove_card` (cards in 03 §5)
- `behavior.sentence_build` structured sentence → BehaviorDef
- `gameplay.set_spawn_checkpoint / win_lose / collectibles / enemy_patrol`
- `camera.set_rig` third-person/FPS/follow presets + tuning
- `input.set_touch_controls` joystick/buttons layout per template

### 4.5 Optimization & validation (agent must use, not just offer)
- `validate.scene / playability / budgets / licences / references`
- `optimize.textures / meshes_lod / lights / physics_bodies / draw_calls`
  each preview Diff + quality impact fa + Undo; apply only within policy
- `test.play_run` launch Godot run test, scripted input, screenshot,
  report pass/fail + log excerpt; `test.export_check` dry export validation
- `inspect.screenshot` capture preview/Play screenshot for agent vision
  if provider supports; otherwise structured scene summary fallback

### 4.6 Project
- `project.set_name_strings` fa/en names, UI texts, tutorial signs
- `project.set_preset` with budget Diff; `project.backup` before broad ops
- `history.undo_step / undo_plan` (also human UI; agent cannot undo human
  steps without confirmation)

Tool count target: slice core ~25 tools working deeply; full plan 60+
tools by stage 59. Breadth without contract/Undo/validation = not shipped.

## 5. Confirmation & Diff UX

- Confirmation card: fa title, exact counts, thumbnail/ghost highlight,
  cost if any, licence/source if download, [انجام بده] [لغو] [جزئیات Diff].
- Plan preview Diff: total added/removed/changed, downloads size+source,
  budget delta, cost estimate. Step Diff available before each risky step.
- Small safe steps (add one platform) apply live visibly without modal;
  friction proportional to risk. Undo always one tap away.
- Confirmation timeout = no action (never auto-approve). Stop during
  confirmation = plan paused, nothing applied for that step.

## 6. CC0 asset pipeline duties

Per installed asset record: source URL, author, licence CC0 + licence URL,
retrieved date, original name, hash, size, optimized variants, used-in nodes.
Manifest exported with project; credits screen auto-generated for game
(CC0 requires no attribution, but source record stays for trust/audit).
Download: HTTPS allowlist, size cap, resumable, hash verify, archive
traversal-safe, format validation (glTF/GLB, PNG/JPG, OGG/WAV-class),
malware scan hook, quarantine on failure. Offline: bundled starter CC0
pack covers slice template + common props; agent says honestly when
offline search unavailable instead of inventing asset.

## 7. Tool contract template (every tool, no exceptions)

```
tool: asset.install_cc0
input:  { candidateId, targetSceneId?, placeAt?: transform }
output: { assetRefId, nodeId?, manifestEntry, budgetDelta }
requires: candidate licence == CC0; host allowlisted; size <= cap or
          confirmation; disk space; not locked target
ensures: AssetRef with source+licence recorded; file hash verified;
         optimized weak variant generated; Diff accurate
errors: LICENCE_NOT_CC0 | HOST_NOT_ALLOWED | DOWNLOAD_FAILED |
        FORMAT_UNSUPPORTED | OVER_BUDGET | CONFIRMATION_REQUIRED
        each with messageFa/messageEn + recovery
undo: remove AssetRef + placed node; cached file retained for redo
source+licence: mandatory output fields; missing = transaction abort
preview: thumbnail, size, budget, placement ghost before apply
cost: API cost of planning step + download size shown separately
```
Contract tests per tool: success, each error, undo hash restore,
confirmation gate, licence gate, budget warning. Tool registry docs
generated from contracts so UI/agent prompt/docs cannot drift.

## 8. Planning quality bar

- Agent must inspect before acting: scene summary, budgets, existing
  hero/spawn/camera, template rules. No blind overwrite.
- Prefer editing existing over delete-recreate; preserve user work,
  names fa, locked nodes, manual tweaks. Diff proves preservation.
- Reachability: platform gaps within jump capability (06), spawn safe,
  win reachable; validation tool run before claiming playable.
- Style coherence: palette/material reuse, scale consistency, lighting
  preset respect. Random asset soup = failure even if tools succeeded.
- Scripted evaluation: 10 Persian prompts (platformer slice) scored
  completion/corrections/cost/undo; regression suite per release.

## 9. Cost, provider, privacy details

- Provider config: endpoint, model, key (secure), temperature/tool settings
  sane defaults, test-connection button with tiny cost disclosure.
- Token/cost accounting per plan/step where provider reports usage;
  estimate labelled estimate, actual labelled actual, never fake precision.
- Context minimization: send IR summary/diff, not whole asset files;
  screenshots only when needed + user setting allows vision.
- No training/data-sharing claims beyond provider terms; link + fa summary
  in setup. User can delete key/history; history local by default.

## 10. Failure modes & recovery

| Failure | Behaviour |
|---|---|
| API down / key invalid | Human fa error, manual mode continues, plan paused resumable |
| Tool error mid-plan | Step marked failed, retry ≤ limit with changed approach, then ask user |
| Over budget after build | Optimization offer with Diff, preset suggestion, no silent degrade |
| Play test fails | Log excerpt fa summary, fix step proposed, Undo available |
| Cost cap hit | Hard stop, partial report, resume only with raised cap confirmation |
| User stops | Instant stop §3, partial work kept + undoable, no penalty state |

## 11. Slice scope (00–09) vs later

Slice: plan/checklist/stop/cost/confirm/Undo UI, core scene+shape+
structure tools, bundled CC0 place, material/recolor, behavior cards,
validate + play_run, install_cc0 from one allowlisted source.
Later: full asset categories (rigs/animations/audio depth), scatter/
layout generators, optimization suite depth, vision screenshot loop,
voice prompt, multi-scene plans. Hard screenshot stop includes agent
mid-plan checklist + confirmation card + cost meter evidence.
