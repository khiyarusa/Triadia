# 07 — Templates: Triadia (tentative name, unconfirmed)

> Third-person platformer first slice; FPS / racing / adventure later.
> Template = complete playable mini-game + editable IR, CC0 assets
> source/licence recorded, weak-preset tuned, fa/en, automated run test,
> real export Win/Linux/macOS + Android APK.

## 1. Template philosophy

- Start from fun, not blank void. User presses Play in first minute,
  then remixes. Blank scene available but never the forced path.
- Template teaches by example: cards/sentences visible on objects,
  «این چطور کار می‌کنه؟» explains selected system in one fa paragraph.
- Every template fully editable via same IR/Command Bus/agent tools;
  no locked magic, no generated-code-only logic. Delete/replace with
  confirmation + Undo like any scene.
- Depth before breadth: platformer excellent first; later templates
  reuse core (camera rigs, cards, physics, agent tools) + add genre kit.
- No template ships mockup art, invented-licence assets, or
  screenshot-only scenery. What screenshot shows is what Play runs.

## 2. Template package contents (contract)

```
templates/<id>/
  template.ir.json        (canonical IR, schema versioned)
  assets/ + assets.manifest.json  (CC0 source+licence+hash per asset)
  strings/fa.json en.json
  thumbnail.png, screenshots/     (real renders, preset labelled)
  README-fa.md / README-en.md     (how to remix, controls)
  run-test.json           (scripted input + assertions + screenshot point)
  budgets.json            (weak/balanced/ultra measured, not guessed)
```
Acceptance per template: opens, Play run test passes, export APK +
one PC target launches to gameplay, parity screenshots pass, fa UI
no vertical-letter bug, licence manifest complete, weak budget met,
agent scripted prompts on template succeed (04 §8).

## 3. First slice: third-person platformer «سکوبازی سوم‌شخص»

### 3.1 Playable content (slice 00–09)
- Hero: rigged CC0 character, idle/run/jump/fall/land animation,
  third-person camera rig, WASD/gamepad/touch joystick + jump button.
- Level: start island, platform path with gaps within jump reach,
  moving platform, spring pad, checkpoint, collectible stars/coins
  (score HUD fa), patrol enemy, door+key or gate, win flag/portal,
  fall respawn. 3–5 minute complete loop, win screen, restart.
- Environment: sky/sun/fog preset day, colored platforms/materials,
  trees/props scatter budgeted, ambient + pickup/jump/win SFX, music loop
  CC0, signs/tutorial hints fa/en in world + HUD.
- Menus: start, pause, win, settings (preset, sound, language fa/en),
  creator credit toggle respecting 00 §10 decision.

### 3.2 Editable systems exposed
Cards: player move, collectible, patrol enemy, moving platform,
spring, checkpoint, win/lose, timer optional. Sentence examples on
star/door/enemy. Inspector + gizmos + material paint + shape building
+ agent prompts («یه مرحله سخت‌تر بساز», «ستاره‌ها رو دو برابر کن»
with confirmation if broad, «تم رو غروب کن»).
### 3.3 Slice evidence (hard screenshot stop)
Home, editor canvas dominant fa/en, card + sentence editing, agent
checklist mid-plan, Play screenshot, weak vs balanced parity pair,
export APK/PC result + run-test outcome. Amin approves before stage 10+.

## 4. Later template: FPS «تیراندازی اول‌شخص»

Order after platformer unless Amin reorders. Genre kit:
- First-person camera rig, mouse look + touch look/fire buttons,
  weapon viewmodel CC0, hitscan/projectile card, ammo/reload,
  target/enemy health, hit feedback, crosshair HUD fa/en.
- Level: arena/range + small map, cover props, spawn waves card,
  win by score/time, respawn. Weak budget: pooled projectiles,
  limited dynamic lights, enemy count caps.
- Safety/tone: stylized, no gore default, age-appropriate assets;
  user content responsibility note in export wizard.
- Agent tools added: `fps.place_targets, weapon.tune, wave.design`
  with contracts/Undo/validation. Run test: move, aim, fire, hit, score.

## 5. Later template: racing «مسابقه‌ای»

- Vehicle card: arcade car controller (Godot vehicle or custom
  Character/Rigid arcade model — decision by prototype + weak perf,
  recorded), chase camera, touch steering/gas/brake, gamepad.
- Track: closed loop road segments, checkpoints/lap timer, barriers,
  start lights, best lap, simple AI rival or ghost (scope by stage),
  off-track slowdown/respawn.
- Environment variants day/sunset, props scatter outside collision,
  engine/skid SFX CC0, speedometer HUD fa digits correct.
- Agent tools: `racing.build_track` parametric loop with curvature/
  width validation, `vehicle.tune` speed/grip/drift sliders Diff.
  Run test: accelerate, checkpoint pass, lap complete scripted assist.

## 6. Later template: adventure «ماجراجویی»

- Third-person exploration, NPC dialogue cards fa/en sentence builder,
  quest chain (talk → fetch → unlock), inventory simple (key/item),
  interact prompt, village/forest scene CC0, day cycle optional.
- Systems: dialogue tree structured (not code), quest state cards,
  door/key, collectible lore, save checkpoint local.
- Agent tools: `adventure.write_dialogue` (user approves text Diff),
  `quest.design` with reachability/reference validation.
  Run test: talk NPC, accept quest, collect item, unlock door, win.

## 7. Additional template candidates (backlog, not promised)

Puzzle rooms, endless runner, tower defense lite, mini-golf,
hide-and-seek arena. Each needs Amin approval + genre-kit stage plan +
weak budget proof. No template count race; quality/depth first.
Rejected shapes: block-only clones, AI-required templates, multiplayer
v1, asset-store-dependent templates, non-CC0 asset packs.

## 8. CC0 asset sourcing per template

- Curated allowlisted CC0 sources only for agent/bundled assets;
  verify licence per asset, record source/author/licence URL/hash/date
  in manifest. Site-level assumption banned.
- Prefer cohesive packs (same style/scale/palette) over random soup;
  art direction pass: palette, material consistency, silhouette readability.
- Optimize variants per preset at install/build; weak APK ships weak
  variants. Credits screen auto-generated from manifest.
- User-imported assets labelled user-owned, excluded from template
  redistribution unless licence recorded CC0/compatible.

## 9. Template creation workflow (for building agent)

1. Design doc per template: loop, controls, cards, budgets, fa strings.
2. Build IR via editor/Command Bus scripts (dogfood), never hand-write
   Godot scene as truth. Agent tools used where possible, gaps logged.
3. Asset install via CC0 pipeline, manifest complete, optimization run.
4. Validation + reachability + budgets + parity + run test + exports.
5. Screenshots real renders fa/en, weak/balanced; Amin gate for slice,
   review gate per later template before calling done.
6. PROGRESS evidence: commit, CI green, artifact paths, test outcomes.
   Stage done rules from 00/01 apply; claim alone never done.

## 10. Remix & learning UX

- «با این قالب بساز» copies template to user project (original untouched),
  backup snapshot taken, Undo history starts clean with template origin noted.
- Guided first remix missions fa: «رنگ سکو رو عوض کن», «یه ستاره اضافه کن»,
  «از دستیار بخواه پل بسازه» — optional, dismissible, never blocking.
- Template update: existing user projects never silently overwritten;
  update offer shows Diff, backup first, confirmation required.

## 11. Export & run-test matrix per template

| Target | Requirement |
|---|---|
| Android APK | Install/launch emulator + device before release claim, touch controls, weak preset |
| Windows | Launch to gameplay, keyboard/mouse, balanced preset |
| Linux | Launch to gameplay (CI/headless + screenshot where runner allows) |
| macOS | Build + launch verification path documented; unsigned labelled honestly |

Automated run test per template in CI (headless Godot scripted input
+ screenshot + assertions); Android emulator nightly; failure blocks
template-done claim. Export templates ~1.3 GB / JDK17 / SDK API36
toolchain per 01 §3, verified stage 00.

## 12. Metrics per template

Time-to-Play, time-to-APK, weak FPS, APK/build size, load time,
agent prompt success on template, fa screenshot defects zero P0.
Record measured values in budgets.json + PROGRESS; estimates labelled
estimates, never presented as measured.

## 13. Stage mapping

- Slice 00–09: platformer template complete + hard screenshot stop.
- 10–19 (proposed): platformer depth, agent tool expansion, graphics/
  physics polish, export matrix hardening.
- 20–29: FPS template + genre kit. 30–39: racing. 40–49: adventure.
- 50–59: polish, accessibility, performance, release packaging, docs.
Exact stage docs govern; this mapping is planning shape, Amin may reorder.
No stage 10+ before slice approval, regardless of mapping enthusiasm.

## 14. Template naming & presentation

- fa name primary in fa UI, en name in en UI, internal id stable ASCII
  (`platformer-3d`, `fps-arena`, `racing-loop`, `adventure-village`).
- Thumbnail/screenshots labelled with preset + real-render note in docs;
  store/home card never uses concept art implying unbuilt content.
- Difficulty/time labels honest: «آسون · ۵ دقیقه» only if playtested.
- Controls card per template fa/en before Play, touch layout pictured.
- Each template changelog: IR version, asset manifest hash, budget
  measurement date/device, known limits stated plainly.
- Amin approval recorded per template visual gate; unapproved template
  stays hidden from home or labelled آزمایشی, never presented finished.
