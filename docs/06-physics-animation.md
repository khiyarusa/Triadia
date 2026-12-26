# 06 — Physics & Animation: Triadia (tentative name, unconfirmed)

> Godot physics + Godot animation systems. No custom physics engine.
> Beginner cards/sliders over engine bodies; agent tools same Command Bus.
> Deterministic codegen IR → Godot bodies, layers, rigs, state machines.

## 1. Principles

- Use Godot 4.8 physics (Godot Physics; Jolt only if pinned Godot build
  + export parity proven — decision recorded stage 00, never mixed per project).
- Beginner sees «برخورد» collider, «سنگینی» weight, «پرش» jump — not
  solver iterations. Advanced hidden for tuning.
- Every moving gameplay object has explicit body/collider pairing;
  missing collider = validation warning + one-tap fix, never silent fall-through.
- Physics deterministic enough for run tests: fixed timestep, seeded
  scatter, scripted input replay tolerance documented.
- Weak budget: body count, shape complexity, active rigid bodies capped
  per preset (05); sleeping enabled, far bodies simplified.

## 2. Body types (IR → Godot mapping)

| IR kind | Godot | Beginner meaning fa |
|---|---|---|
| Static platform/wall | StaticBody3D + CollisionShape3D | «ثابته، تکون نمی‌خوره» |
| Hero / NPC character | CharacterBody3D | «راه می‌ره و می‌پره» |
| Crate/ball/debris | RigidBody3D | «می‌فته و غل می‌خوره» |
| Moving platform/elevator | AnimatableBody3D | «حرکت می‌کنه، سوارش می‌شی» |
| Trigger/collectible zone | Area3D | «وقتی رسیدی یه اتفاق می‌فته» |
| Vehicle (racing later) | VehicleBody3D-class / custom card | «ماشین» (template stage) |
| No physics decoration | Mesh only, no body | «فقط ظاهریه» (labelled) |

- Collider shapes: box, sphere, capsule, cylinder, ramp/prism,
  convex hull (budgeted), trimesh only static + warning. Auto-fit from
  mesh bounds with visual debug shape; manual resize handles in editor.
- Compound colliders for structures (bridge/stairs) generated as few
  primitives, never per-triangle default.
- Layers/masks preset by role: world, player, enemy, collectible,
  trigger, projectile, decoration. Beginner sees role picker;
  advanced matrix hidden. Codegen sets Godot layers deterministically.

## 3. Character controller (platformer slice core)

Card «حرکت بازیکن» params (fa sliders, sane ranges/defaults):
- Walk/run speed (m/s), acceleration, turn speed, jump power/height,
  double-jump toggle, coyote time + jump buffer (hidden defaults on,
  feel-good), gravity scale, slope limit, step height.
- Camera rig third-person: distance, height, follow smoothness,
  collision pull-in, aim/look offset; FPS rig later template.
- Input: WASD/arrows + gamepad + Android touch joystick/buttons;
  remapping in exported game settings fa/en.
- Feel: landing squash optional, footstep SFX hooks, dust particles
  budgeted, animation state sync (§6). No sliding ice-feel default.
- Reachability math shared: jump height/distance derived from params,
  used by level validation + agent layout tool (04). Gap too wide =
  warning «این پرش نمی‌رسه» with fix (move platform / add spring).

## 4. Rigid bodies & interactions

- Props: mass «وزن», friction «اصطکاک», bounce «جهندگی», sleep toggle,
  breakable threshold later stage. Presets: crate, ball, barrel, rock.
- Pushable by hero toggle, carry/throw only if card exists (later).
- Joints v1 limited: hinge door, spring pad (impulse, not joint),
  moving platform path. Full joint editor is non-goal v1; agent tools
  expose only validated joint presets.
- Projectiles later/FPS: pooled, layer-correct, lifetime, impact SFX/
  particles budgeted; no per-frame allocation in generated GDScript.
- Water/buoyancy, cloth, soft body: non-goal v1 unless template stage
  orders; fake with trigger + animation where honest.

## 5. Triggers, collectibles, gameplay physics

- Area3D triggers: enter/exit/stay, once/repeat, target filter
  (player/enemy/any), linked behavior card sentence:
  «وقتی بازیکن وارد شد ← در باز بشه»
- Collectible: Area + spin/bob animation, magnet radius optional,
  points/health/key payload, respawn timer, pickup SFX/particles.
- Checkpoint/spawn: safe-position validation (ground below, no overlap,
  not inside collider), fall-out-of-world respawn guard always on.
- Enemy patrol: CharacterBody or Animatable path + damage Area;
  chase enemy steering simple, obstacle avoidance honest limits stated.
- Moving platform: path points editable in canvas, speed/pause/easing,
  carries character correctly (platform velocity transfer tested).

## 6. Animation system

- Godot AnimationPlayer + AnimationTree generated from IR state config.
- Character states slice: idle, run, jump-up, fall, land, collect/hurt
  reaction; transitions by speed/grounded/vertical velocity, blend times
  preset defaults, foot IK only if rig + budget allow (later).
- Rigged CC0 models: skeleton inspect, bone mapping humanoid preset,
  clip assignment idle/run/jump from same/compatible rig; incompatible
  rig = typed error + alternatives (04 rig tools). Source+licence recorded.
- Procedural animation: bob/spin/pulse for collectibles, door swing,
  platform motion, camera shake (small, toggle, motion-sickness respect),
  squash-stretch cards with sliders. No code needed.
- Animation preview in Three.js editor: play/pause/scrub clip, state
  preview run-in-place; preview vs Godot parity screenshot fixture (05).
- Root motion: off default for beginner predictability; advanced toggle
  with warning. Animation speed synced to move speed to avoid foot-slide.

## 7. Editor physics UX

- Collider debug view toggle: translucent shapes, role colors + labels fa.
- «تست فیزیک» quick drop test in preview approximation labelled as
  approximation; real truth = Godot Play/run test. Never claim preview
  physics equals export physics.
- Inspector physics section plain fa: body role, collider shape/size,
  weight/friction/bounce sliders, «برخورد داشته باشه؟» toggle with
  consequence text. Advanced: layers, damping, solver hints hidden.
- Warnings: floating dynamic body, overlapping static colliders,
  hero spawn inside geometry, platform path through wall, over-budget bodies.

## 8. Agent physics/animation tools (contracts in 04)

`physics.set_body / fit_collider / set_material_props / add_trigger /
validate_reachability / tune_jump`, `animation.assign_state_clips /
preview_clip / set_blend / procedural_motion`.
Each: input/output/requires/ensures/errors/Undo, preview Diff,
budget delta. Agent must validate reachability + spawn safety after
layout changes and run play test before claiming playable.

## 9. Performance budgets (per preset, tune by measurement)

| Budget | Weak | Balanced | Ultra |
|---|---|---|---|
| Active rigid bodies | ≤ 40 | ≤ 120 | ≤ 300 |
| Total colliders scene | ≤ 300 | ≤ 800 | ≤ 2,000 |
| Area triggers active | ≤ 60 | ≤ 150 | ≤ 400 |
| Skinned characters visible | ≤ 6 | ≤ 15 | ≤ 40 |
| Physics tick | 60 Hz fixed, interpolation on | 60 Hz | 60 Hz (120 option PC) |

Sleeping, distance activation, simplified far colliders generated by
optimization tools with Diff. Over-budget = validation warning fa +
fix offer; hard cap blocks Android weak export only.

## 10. Codegen determinism & testing

- IR body/component → Godot node/script mapping table unit-tested;
  layers, shapes, params sorted/stable; same IR byte-identical output.
- Run tests scripted: hero moves, jumps gap, lands platform, collects
  star (score changes), enemy patrols, moving platform carries hero,
  fall respawn, door/key trigger. Assert state + screenshot.
- Property tests: collider fit contains mesh bounds within tolerance;
  jump reachability formula vs simulated Godot jump fixture.
- Animation tests: state transitions idle→run→jump→fall→land via
  scripted input; clip missing = validation error before Play.
- Weak-device physics perf fixture: crate pile + platformer scene FPS.

## 11. Failure modes users see (fa)

- «بازیکن از سکو رد می‌شه چون برخورد نداره. اضافه کنم؟»
- «این فاصله برای پرش زیاده؛ سکو رو نزدیک‌تر کنم یا فنر بذارم؟»
- «این مدل اسکلت نداره، انیمیشن راه‌رفتن روش اجرا نمی‌شه. مدل دیگه‌ای بیارم؟»
- «بدن‌های فیزیکی برای گوشی ضعیف زیاده؛ چندتا رو ثابت کنم؟»
Each with one-tap fix transaction + Undo, details expandable.

## 12. Slice scope vs later

Slice: character controller, static/rigid/animatable/area bodies,
collectible/checkpoint/enemy patrol/moving platform, rigged hero
idle/run/jump, procedural collectible motion, reachability validation,
run tests. Later: FPS projectile, racing vehicle, swimming, joints
depth, IK, crowd animation LOD, destructibles — template-driven,
only after slice screenshot approval + stage docs.

## 13. Tuning & feel checklist

- Jump: press → immediate lift, apex hang brief, fall faster than rise,
  land responsive; measured jump height/time recorded per template.
- Movement: acceleration snappy, stop without ice slide, turn without
  camera whip; analog stick magnitude respected, keyboard digital smoothed.
- Camera: follow lag tuned, no jitter at physics tick, collision pull-in
  smooth, look-ahead in movement direction subtle.
- Enemy/collectible timing readable: patrol speed vs hero speed fair,
  pickup radius generous, hurt knockback/invulnerability brief + clear.
- Moving platform: boarding forgiving, edge slip protection, carry stable.
- Playtest script fa prompts for Amin/human tester: move, jump gap,
  collect, enemy hit, checkpoint respawn, win — feel verdict recorded
  separately from automated pass. Automated green + bad feel = not done.
- Tuning changes are IR params via cards/advanced, versioned in template
  budgets/run-test, never hidden constants only in generated GDScript.
