# Triadia manual (English) — release candidate 1.0.0-rc.1

Triadia (tentative name) is a 3D game maker: build a scene, add behaviour with
cards or a visual graph, press Play in Godot, and export Windows/Linux/Android
builds (macOS builds require a Mac). Everything stays offline by default.

## Getting started
1. Open the app and pick **Sample gallery → Open as my project** (e.g. Coin
   puzzle) or create a New game with the slice template.
2. Use the left rail for Hierarchy/Assets, the 3D stage for placing objects
   and orbit/ortho views, and the right tabs for panels. Undo/Redo always sits
   in the top bar; every mutation goes through the Command Bus with Diff.
3. Press **▶ Play** to run the game in Godot. Export from the **Export** tab.
4. Switch language (فارسی/English) top-right; Persian is RTL throughout the
   maker and exported games. Use Accessibility → UI scale/subtitles/colour
   filter/flash guard if needed.

## Tutorial 1 — collect coins and win (5 minutes)
1. New game → slice template. Find **Star 1** and **Goal flag** in Hierarchy.
2. Open **Graph**, choose the coin-collect template, check the fa/en sentences
   and Diff, press Apply (confirmation).
3. Press **▶ Play**: collect a star, see score update; reach the goal to win.
4. Open **Playtest bots**, choose CI quick, Run bots; fix any stuck spot the
   plain report marks. Open **Accessibility**, enable subtitles, apply.
5. Export → Linux or Android (APK); read UNSIGNED.txt / signed:false label.

## Tutorial 2 — a lake with rain (weather)
1. Open gallery **Stormy lake** (or Environment panel → rain_storm preset).
2. In **Environment**, preview then apply; check cost card particles/reflection
   and weak-preset warning; open Play to see rain/water/lightning.
3. In **Accessibility**, turn on photosensitivity preset to cap flashes.

## Tutorial 3 — use the in-tool agent
1. Open **Agent** tab; read permissions/token budget and confirmation prompts.
2. Ask for a small task (e.g. “make a glowing lava material on the moving
   platform”); review Diff preview, confirm; Undo is always available.
3. For asset downloads, only allowlisted sources with recorded source,
   licence and SHA-256 are accepted; unknown licences are blocked. Plugins
   are sandboxed, hash-checked and labelled unsigned.

## Export guides
- **Windows**: Export tab → Windows; produces exe/console exe/pck/README/
  LICENCE-REPORT/CREDITS/UNSIGNED/SHARE sheets; unsigned (SmartScreen may warn).
- **Linux**: Export tab → Linux; ELF64 x86_64, unsigned; chmod +x to run.
- **Android**: Export tab → Android APK (debug-signed test APK labelled
  honestly; release signing requires your own keystore + env vars; never
  committed). AAB option exists; device install/launch not tested on moz1.
- **macOS**: requires a Mac host with Godot 4.8 macOS template; not offered
  from the Linux build (honest limit).

## FAQ and troubleshooting
- **Play won’t start**: check Export/Play tab Godot path; Godot 4.8 must be
  installed or fetched by scripts/fetch-godot.sh.
- **A save is corrupt**: open the game menu; save slots recover the newest
  rotated backup and explain in fa/en.
- **Weak computer is slow**: pick weak preset, run Profiler fixes
  (lights/LOD/texture/instancing), keep weather density/reflections low.
- **Update failed**: read the plain failure catalogue in Updates; corrupt or
  unsigned files are rejected and your current version stays intact; rollback
  restores the previous version. Online update feed is not hosted; checks are
  local/opt-in.
- **Where is my data?** Projects live in the data dir; bundles exclude
  config/exports/keys; no telemetry or accounts by default.
- **Known issues**: see docs/known-issues-en.md (Mac build, physical Android
  device, strong GPU, manual feel/audio review, local signed:false update demo).

## System requirements
- Maker: Linux/Windows x86_64 with ~500 MB RAM free for weak profile (measured
  harness RSS ~15 MB; 512 MB budget), Godot 4.8-stable pinned (MIT) for Play/
  export, ~2 GB disk for tool/templates; offline usable.
- Exported games: Godot 4.8 runtime bundled by export; weak preset caps
  lights 4/triangles 250k/draw calls 120/texture 512 MB-scale per stage 37.
