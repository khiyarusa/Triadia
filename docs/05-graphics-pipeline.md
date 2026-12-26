# 05 — Graphics Pipeline & Presets: Triadia (tentative, unconfirmed)

> Presets weak / balanced / ultra + hidden advanced. Three.js editing
> preview + Godot real Play/export, single IR, screenshot parity tests.
> Weak-device budget is a product feature, not an afterthought.
> Lively/detailed/alive visuals; never mockup, never flat grey.

## 1. Preset philosophy

- One tap, plain Persian: «سبک» weak, «متعادل» balanced, «فوق‌العاده» ultra.
- Beginner never tunes 40 knobs. Advanced «پیشرفته» hidden, collapsed,
  for power users / agent optimization, with reset-to-preset.
- Preset applies to: editor preview quality, Play run, export default.
  Per-export-target override allowed (Android weak, PC ultra same project).
- Auto-suggestion: detect device class, suggest preset with reason fa:
  «گوشیت ضعیفه، حالت سبک پیشنهاد می‌شه تا بازی روون اجرا بشه.»
  User choice always wins; suggestion never silently downgrades export.
- Changing preset = Command Bus transaction, Diff shows budget/quality
  impact, Undo restores. Agent preset change needs confirmation if
  quality loss broad (04).

## 2. Preset definitions (starting values; tune by measurement)

| Knob | Weak «سبک» | Balanced «متعادل» | Ultra «فوق‌العاده» |
|---|---|---|---|
| Target | weak Android / old PC | mid phone / normal PC | strong PC / flagship |
| Render scale | 0.75–1.0 dynamic | 1.0 | 1.0–1.25 / native+ |
| Shadows | 1 directional, low res, tight range; blob fallback | directional + few spot, med res | high res, more casters, soft |
| Lights (dynamic) | ≤ 4 | ≤ 8 | ≤ 16 |
| Texture max | 512 (hero 1024) | 1024 (hero 2048) | 2048 (hero 4096 cap) |
| Texture compression | ETC2/ASTC Android, S3TC PC | ASTC/S3TC | BC7/ASTC high |
| Mesh budget scene | ≤ 250k tris visible | ≤ 750k | ≤ 2.5M |
| Draw calls | ≤ 120 | ≤ 300 | ≤ 800 |
| Particles | ≤ 500 alive | ≤ 2,000 | ≤ 8,000 |
| Post | none / cheap fog+sky | fog, tonemap, glow light | bloom, SSAO-class, DOF optional |
| Anti-alias | FXAA or none | FXAA/MSAA 2x PC | MSAA 4x+ |
| Animation | LOD, fewer bones update far | standard | full |
| Physics visual sync | standard (06) | standard | standard + debris |
| FPS target | 30 stable weak phone | 60 mid / 30 weak fallback | 60+ PC |

Numbers are budgets to validate at slice on real weak device class,
then locked in docs + validation code together. Changing numbers
without measurement + parity screenshots is banned.

## 3. Weak-device budget (hard)

Definition: weak = low-end Android (2–3 GB RAM class, entry GPU) +
old integrated-graphics PC. Exact reference devices recorded stage 00/09.
- Template platformer on weak preset: 30 FPS stable, no thermal
  runaway in 10-min run, APK size sane, load to gameplay < 8 s cold.
- Memory: exported game peak budget recorded per template; texture/
  mesh variants generated so weak build does not ship ultra assets.
- Editor on weak PC: canvas interactive, input latency priority,
  preview quality auto-degrades before UI lags.
- Over-budget scene: validation warning fa with specific numbers +
  optimization tools (04) + one-tap «سبک کن» Diff preview. Export to
  Android weak target blocked only at hard cap; warning otherwise,
  user informed choice recorded.

## 4. Pipeline: IR → preview + Godot

```
IR material/light/environment/mesh refs
  ├─ Three.js preview mapping (PBR approx, same sky/fog/lights)
  └─ Godot codegen mapping (StandardMaterial3D, WorldEnvironment,
     DirectionalLight3D/Omni/Spot, fog, tonemap, preset settings)
Asset pipeline (Rust): import → validate → optimize variants per preset
  (texture resize/compress, mesh LOD/decimate-safe, thumbnail, hash)
```

- Material model v1: base color/texture, roughness, metalness, normal
  map optional, emissive, transparency mode, UV scale. No custom shader
  authoring v1; curated shader effects (water, glow, toon) as material
  presets with weak fallback, parity-tested.
- Lighting model: sun directional + ambient/sky + placed lights budgeted.
  Baked lighting only if stage plan proves export parity + weak benefit;
  dynamic-first for beginner editability (move sun, see result).
- Sky/environment presets: day, sunset, night, foggy, space-class;
  each fa-named, thumbnail real render, weak variant included.
- Color management: sRGB workflow documented, preview/Godot matched,
  fixture color chart in parity tests. Washed/dark export = bug.

## 5. Asset graphics pipeline

- Models: glTF/GLB preferred; FBX/OBJ import conversion where feasible,
  rig/animation preserved or typed error (06). Scale unit meters,
  origin/ground normalization, collider suggestion, LOD generation.
- Textures: PNG/JPG source, generate preset variants, mips, compression
  per platform, atlas small props where draw-call budget needs.
- Materials from CC0 packs: source+licence recorded (02/04), mapping
  to IR material, preview thumbnail rendered in Triadia not stock image.
- Procedural shapes/structures: UVs sane, material slots consistent,
  triangle counts in Diff, weak-safe by construction.
- Optimization tools: texture downscale, mesh decimation with silhouette
  check, LOD chain, light count reduction, particle cap — each preview
  Diff + visual compare + Undo. Never silent quality destruction.

## 6. Three.js preview fidelity rules

- Same camera, FOV, sky, fog, light direction/color, material colors
  as Godot export for same IR+preset. Mapping table maintained + tested.
- Shadows in preview approximate Godot; shadow absence in weak preview
  must match weak export, not show ultra shadows then export flat.
- Animation preview plays rig clips; physics debug shapes toggle shows
  colliders honestly (06).
- Preview-only embellishment banned unless labelled «فقط پیش‌نمایش»
  and off by default. Slice screenshots must be export-honest.
- Preview performance: instancing for scatter, frustum culling, LOD,
  texture variant by preset; editor FPS meter in advanced/debug.

## 7. Screenshot parity tests (graphics gate)

Fixtures: platformer template, material chart, lighting day/sunset/night,
character+rig, particles, UI fa/en in game.
Per preset weak/balanced/ultra:
1. Fixed IR, camera, resolution, seed; capture Three.js preview.
2. Codegen → Godot Play scripted capture same framing.
3. Perceptual diff + structural checks (silhouette, palette, light
   direction, object presence). Thresholds documented, failures attach
   side-by-side + heatmap.
4. Human review at slice: Amin screenshot approval includes parity pairs.
Parity failure blocks stage claiming graphics done; fix mapping, never
loosen threshold silently to pass.

## 8. In-game UI graphics (exported game)

- HUD/menus generated from IR strings fa/en, Persian font bundled,
  RTL correct, touch buttons sized for weak phones, safe-area aware.
- No vertical-letter bug in exported game UI: screenshot test Android
  aspect ratios + PC window sizes, fa HUD included.
- Menu templates lively but preset-budgeted; loading screen honest
  progress, no fake bar.

## 9. Advanced (hidden) knobs

Render scale, shadow resolution/range, texture cap, AA mode, post
toggles, particle multiplier, LOD bias, light cap, fog density override.
- Each knob: fa label, one-line effect, performance cost indicator
  (سبک/متوسط/سنگین), reset, preset-deviation badge «سفارشی».
- Agent may propose advanced changes via optimization tools with Diff;
  human advanced edits are normal undoable transactions.
- Advanced values stored in IR settings.advanced; preset switch asks
  keep-or-reset custom knobs, never silently discards.

## 10. Validation & warnings (examples fa)

- «نورهای صحنه برای حالت سبک زیاده: ۹ تا هست، حدش ۴ تاست. کم کنم؟»
- «بافت این مدل ۴K هست، برای گوشی ضعیف خودکار کوچیکش می‌کنم.»
- «سایه‌ها توی حالت سبک محدودن تا بازی روون بمونه.»
Warnings specific with numbers + fix; generic "performance may suffer" banned.

## 11. Export graphics per target

- Android APK: weak/balanced default suggestion, ASTC/ETC2, render
  scale dynamic, touch HUD, API 36 target toolchain (01), size report.
- Windows/Linux/macOS: balanced/ultra suggestion, MSAA options,
  window/fullscreen settings, icon from project thumbnail option.
- Export report: preset used, asset variants shipped, size, budget
  status, run-test screenshot. Same IR, different preset = different
  variants, never different gameplay.

## 12. Slice graphics acceptance

Platformer template looks alive in preview AND Play AND exported APK
screenshot: sky, sun shadows (preset-appropriate), colored materials,
character animation, collectible glow/particles budgeted, fa HUD correct.
Weak preset still attractive (stylized, not punished ugly). Amin visual
approval at hard stop is the gate; metrics support, never replace, his eye.

## 13. Art direction guardrails

- Cohesive palette per template (3–5 hero colors + neutrals), saturation
  controlled so collectibles/enemies read instantly at weak resolution.
- Silhouette first: hero, enemy, collectible, goal distinguishable in
  grayscale thumbnail test; color is reinforcement, never sole signal.
- Materials stylized-clean rather than noisy photoreal on weak preset;
  detail from shape/lighting/color, not 4K texture dependence.
- Sky, fog, and ground colors harmonized per environment preset;
  agent environment changes propose palette Diff, not random recolor.
- UI/HUD graphics match game palette, contrast ratio checked fa/en,
  icons drawn/labelled consistently, no emoji-as-icon in shipped HUD.
- Screenshot review checklist: focal point clear, hero readable,
  goal visible or signposted, no z-fighting, no stretched textures,
  no floating props, shadows grounding objects, HUD not covering play.
- Any graphics stage claiming done attaches weak + balanced screenshots
  from real Play/export, not editor-only beauty shots.
