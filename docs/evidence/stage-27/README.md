# Stage 27 evidence — audio: spatial, mixer, music

All artefacts were produced from the running editor/server (`app-shell` +
`ui/dist`), real Godot 4.8-stable headless/Play/export runs on moz1.

## What was built

- **IR**: skip-default `Project.audio` (`AudioConfig`) with 5 mixer buses
  (Master/Music/SFX/Voice/Ambient, volume/mute/duck-under/duck dB/attack/
  release/limiter), 23 clip schema (`AudioClip`: kind/bus/asset-or-procedural
  provenance source+licence+hash, loop points, gain, normalize, peak dB,
  LUFS), spatial emitters (`AudioEmitter`: 2D/3D, autoplay/loop, volume,
  pitch, max distance, attenuation model + cutoff, doppler/occlusion stubs,
  priority, reverb zone, localized subtitle, visual indicator), adaptive
  `MusicDirector` (explore/combat/win/pause states, layers with loop points +
  fades, crossfade, documented enter events), `ReverbZone` (type/size/wet),
  `FootstepSurface` (surface/tags/clip/volume/pitch variation) for 6 surfaces,
  12 SFX `AudioHook`s, `AudioAccessibility` (subtitles/size/visual
  indicators/mono check), `ExportAudioConfig` (desktop/mobile/web kbps,
  mono-for-mobile, OGG quality, compress). Canonicalization sorts
  clips/emitters/music states/reverb/footsteps/hooks.
- **Loudness/validation**: targets music -18 / SFX -16 / voice -16 / ambient
  -24 LUFS, clipping at peak >= -0.1 dBFS or mix peak > 0 dB, tolerance
  3.5 LU; `audio_loudness_report` computes per-clip flags, bus volumes, mix
  peak and voice-ducked peak; `audio_stats` computes priority schedule and
  weak/balanced/ultra voice budgets (12/24/48 voices, 4/8/16 spatial, 4/6/10
  music layers, 2/4/8 reverb zones). Validation codes: AUDIO_TEMPLATE_VERSION,
  AUDIO_BUS, AUDIO_CLIP, AUDIO_CLIP_LICENCE, AUDIO_EMITTER, AUDIO_MUSIC,
  AUDIO_REVERB, AUDIO_FOOTSTEP, AUDIO_HOOK, AUDIO_MISSING_CLIP,
  AUDIO_SILENT_GAME, AUDIO_ACCESSIBILITY, AUDIO_EXPORT, AUDIO_CLIPPING,
  AUDIO_LOUDNESS, AUDIO_BUDGET (fa/en).
- **Audio import pipeline**: `asset-pipeline::audio::process_audio` normalizes
  PCM WAV (peak 0.9), trims silence, converts 8-bit WAV to 16-bit, detects
  loopable head/tail energy, flags clipping, returns format/peak/duration and
  file hash/licence/source via `POST /api/audio/process`; existing asset
  import keeps source/licence/hash records.
- **One-transaction plaza template**: `applyAudioTemplate { variant:
  "showcase", seed }` builds 7-node plaza scene + audio config (5 buses, 23
  original CC0 procedural clips with source `procedural:triadia-audio-v1`,
  licence CC0, author and blake3 hash, 4 emitters incl. 2 spatial, 4 music
  states, 6 footsteps, 12 hooks, 2 reverb zones, accessibility, export
  compression). Undo exact prior hash; Redo; `setAudioConfig` inverse;
  `updateAudioTemplate` preserves edits.
- **Generated runtime**: `scripts/audio_runtime.gd` autoload `AudioRuntime`
  configures Godot `AudioServer` buses + ducking, generates Procedural
  `AudioStreamWAV` (sine/square/triangle/saw PCM16 22050 Hz with loop points),
  creates `AudioStreamPlayer3D`/`AudioStreamPlayer` emitters, music layer
  crossfades via documented events, footstep/hook lookup, subtitles + visual
  indicator stub, live mixer overlay (localized fa/en bus labels, meters, dB,
  mono note), `--audio-test=1` and `--audio-demo=1`.
- **API/agent/UI**: `GET /api/audio/library`, `POST /api/audio/process`,
  `GET /api/projects/:id/audio`, `POST /api/projects/:id/audio/loudness`;
  agent tools `audio_apply_showcase` (16, Broad), `audio_mix_levels` (8,
  Broad), `audio_assign_hooks` (10, Broad), `audio_place_music` (10, Broad),
  `audio_validate_loudness` (4, read-only); **Audio / صدا** rail panel fa/en
  RTL with template, mixer strips (animated meters, volume/mute/duck), loudness
  report, clip provenance/gain, emitter/music editor, footsteps, hooks, reverb
  zones, accessibility/export compression, issues.
- **Exports/CI**: `export_slice` adds `audio-windows/android/linux`; CI
  export-slice builds audio Windows + Android APK artifacts and
  windows-clean-run runs exported Windows exe with `--audio-test=1`.
- **Docs**: `docs/AUDIO.md`, agent catalogue stage 27 amendment.

## Evidence files

- `ui-flow.log` — real UI weak slice: library template v1, 5 buses, 12 hooks,
  weak budget 12 voices; audio process `tone.wav` status 200 normalized=true
  peak=0.9 clipping=false loopDetected=true loopEnd=0.25 trimmedFrames=1
  bits=16 hash 61f680786d7c licence CC0 1.0 Universal; template apply `nodes
  16→7`, 5 buses, 23 clips, 4 emitters, 4 music states, 6 footsteps, 12
  hooks, 2 reverb; Undo exact pre-template hash + Redo exact; loudness fa/en
  valid mixPeak -8.4 dB voice-ducked -11.6 dB clipping false mono true 23
  clips 0 flags; Music bus -4→-6 dB, SFX mute on→off verified; clip
  provenance `procedural:triadia-audio-v1 · CC0 1.0 Universal · hash
  b27625f23e`; clip gain -5 dB, emitter maxDistance 18→22, combat crossfade
  1.2→1.6; subtitle size 1.25, subtitles toggle off→on verified, desktop 192
  kbps; console errors none, expected 409/400=0.
- `audio-library.json` — `/api/audio/library` real response (buses, 12 hooks,
  6 surfaces, sound events, budgets, loudness targets, Godot mapping).
- `audio-process.json` — `/api/audio/process` real output for fixture
  tone.wav (normalize/trim/loop detect/WAV16/clipping/source/licence/hash).
- `agent-path.log` + `audio-agent-audit-fa/en.png` — `setAudioConfig` preview
  fa/en Diff (version 1, 23 clips, 4 emitters, 4 states, 5 buses);
  unconfirmed agent 409 `CONFIRMATION_REQUIRED` bilingual hash unchanged;
  confirmed actor=agent tool=`audio_mix_levels` cost=8 Music bus -7 emitter
  volume -4; Undo exact; `audio_validate_loudness` read-only valid true
  mixPeak -9.3 duckPeak -12.2 clipping false mono true 23 clips hash
  unchanged; audit visible.
- `godot-selftest.log` / `godot-runtime.log` — real Godot 4.8 headless
  `--audio-test=1 --language fa --skip-menu=1` (after UI edits): READY
  buses=5 clips=23 emitters=4 musicStates=4 footsteps=6 hooks=12 reverb=2
  locale=fa rtl=true; BUDGET weak requested 4 active 4 maxVoices 12
  maxSpatial 4 musicLayers 1/4 reverb 2 within true priorityStealing true
  clips 23 streams 23; TEST_BUS master 0 music -6 sfx -2 voice 0 ambient -8
  routed ok; TEST_PLAYERS emitters 4 spatial 2 nonSpatial 2 loops 4 ok;
  SPATIAL 2 maxDistance 18/26 attenuation inverse/linear stubs ok; MUSIC
  events combat_start,combat_end,win,pause,resume → states combat,explore,
  win,pause,explore crossfades 1.2 ok; DUCK voiceActive true musicDuckedDb
  -6.0 restored -6.0 ok; FOOTSTEPS surfaces 6 resolved 6 ok; HOOKS 12 played
  12 subtitles true indicators true ok; LOUDNESS mixPeak -9.3 duckPeak -12.2
  clipping false mono true ok; BUDGET weak within true; EXPORT desktop 192
  mobile 112 web 96 monoForMobile true compress true; TEST_DONE.
- `godot-import.log` exit 0; `godot-play-audio-{fa,en}.log` +
  `audio-play-{fa,en}-{subtitle,mixer}.png` — real Xvfb Godot OpenGL3
  `--write-movie` 54 frames 1280×720 with `--language fa/en --skip-menu=1
  --audio-demo=1`: plaza scene, live mixer overlay with localized bus labels
  and meters, localized subtitle for voice/bell, sound indicator, footsteps/
  hooks, music transitions; exit 0 zero errors, mixer+subtitle markers.
- `music-transitions.log` — real Play transition/event log: ui_click/stone/
  water footsteps, subtitle guide, pickup, `combat_start` -> explore→combat
  crossfade 1.60 (UI edit), weapon_fire, hit, enemy_alert, bell subtitle,
  `win` -> combat→win 1.20, land, `explore_start` -> win→explore 1.20.
- `export-smoke.log` — real Godot 4.8 Linux export 76,049,120 bytes exit 0 +
  exported binary headless `--audio-test=1 --language fa --skip-menu=1`:
  READY + MUSIC + DUCK + FOOTSTEPS ok + TEST_DONE, exit 0, zero errors.
- UI screenshots fa/en: `audio-panel-empty-{fa,en}`, `audio-template-{fa,en}`,
  `audio-loudness-{fa,en}`, `audio-mixer-{fa,en}`, `audio-emitters-{fa,en}`,
  `audio-access-{fa,en}`, `audio-agent-audit-{fa,en}`, Play subtitle/mixer
  fa+en → `screenshots/stage-27-*.png` (18 files).
- `performance.log` — weak host: UI template apply 2,354 ms software browser;
  codegen 20 ms (19 files); headless self-test 1,616 ms exit 0; weak Xvfb
  write-movie 54 frames 1280×720 15,129 ms (fa) / 11,491 ms (en); Linux
  export 26,383 ms / 76.05 MB.
- `tests.log` — `TRIADIA_REQUIRE_GODOT=1 cargo test --workspace --all-targets
  -- --test-threads=1` green (91 suites, 0 failed); stage 27: IR
  `audio_tests` 4/4 incl. proptest weak budget, Command Bus `stage27_tests`
  5/5 incl. proptest undo/redo, Codegen `stage27_tests` 3/3 (deterministic +
  headless fa mixer/spatial/music/duck/footsteps + en LTR), app-shell
  `stage27_tests` 1/1 HTTP library/process/apply/agent/loudness/invalid/undo,
  asset-pipeline audio process unit test; all prior suites green incl. golden
  codegen unchanged.
- `ui-check.log` 0 errors (108 warnings), `ui-test.log` 22/22,
  `ui-build.log` OK, `licence.log` 120 crates/96 npm + pins OK,
  `console.log` editor errors none.

## Playtest notes

- Template levels: Master 0 dB, Music -4 dB, SFX -2 dB, Voice 0 dB, Ambient
  -8 dB; Music/SFX/Ambient duck under Voice (-6/-3/-4 dB) while voice active.
  Loudness check reports mix peak -8.4 dB (voice-ducked -11.6 dB), no
  clipping, mono compatible across 23 clips.
- Spatial emitters: fountain ambient_water 3D inverse 18 m, bell
  sfx_enemy_alert 3D linear/logarithmic 26 m; guide voice + UI click 2D.
- Play demo runs footsteps (stone/water), hooks, voice subtitle + ducking,
  combat_start→combat 1.6 s crossfade, win→win, explore_start→explore.

## Known gaps (honest)

- Reverb zones are positioned parameter markers, not per-zone applied
  `AudioEffectReverb`/area triggers; doppler/occlusion are stub flags.
- moz1 uses Dummy/software audio; audible speaker/headphone listening and
  mono physical fold-down are verified by config/meters, not by ear.
- Procedural clips are original simple waveforms, not recorded music/SFX;
  bundled CC0 registry snapshot has no audio items (audio import verified with
  the project's original CC0 fixture tone and WAV/OGG/MP3 pipeline).
- Music states use one layer each in the template (multi-layer schema and
  runtime support exist), and `restart_on_event` is stored but not yet used.

Next: stage 28.
