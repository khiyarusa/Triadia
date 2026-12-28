# Audio: spatial, mixer, music (stage 27)

Stage 27 adds a complete audio layer on top of the shared IR: five mixer
buses with ducking, spatial 2D/3D emitters, adaptive music states with
crossfade and loop points, data-driven surface footsteps, SFX hooks with
subtitles/visual indicators, loudness/clipping validation, CC0 audio import
processing and weak-device voice budgets.

## Mixer (`audio.buses[]`)

Five required buses: `Master` 0 dB, `Music` -4 dB (ducked -6 dB under
`Voice`), `SFX` -2 dB (ducked -3 dB), `Voice` 0 dB, `Ambient` -8 dB (ducked
-4 dB under `Voice`). Each has mute, duck-under bus, duck dB, attack/release
seconds and limiter flag. Godot runtime creates missing buses via
`AudioServer.add_bus`, sends them to `Master`, sets volume/mute, applies
ducking while a Voice emitter/player is active and ramps back on release.
Mixer UI (fa/en RTL) has live animated meters per bus, volume sliders, mutes,
duck rules and a mono/headphone compatibility note (mono fold-down stays
under 0 dB ceiling). During Play, `--audio-demo=1` or `--audio-mixer=1` shows
a live mixer overlay with localized bus labels and dB readouts.

## Spatial emitters (`audio.emitters[]`)

Emitter: clip, bus, spatial 2D/3D, autoplay/looped, volume, pitch, max
distance 1–200 m, attenuation model (`inverse` -> Godot
`ATTENUATION_INVERSE_DISTANCE`, `linear` -> Godot 4.8
`ATTENUATION_LOGARITHMIC`, `exponential` -> `ATTENUATION_INVERSE_SQUARE_DISTANCE`),
filter cutoff, doppler/occlusion stub flags, priority 0–10, optional reverb
zone, localized subtitle and visual-indicator flag. Runtime creates
`AudioStreamPlayer3D` at the attached node (or 2D `AudioStreamPlayer`),
assigns stream/bus/volume/pitch/distance/attenuation/cutoff. Reverb zones are
spawned as positioned markers with type/wet/size; `crossfade/ducking/priority`
are honest stubs where noted below.

## Adaptive music (`audio.music`)

`MusicDirector` has enable, default state (`explore`), default crossfade and
`restart_on_event`; states `explore`, `combat`, `win`, `pause` each have
layers (clip, bus, volume, loop start/end, fade in/out), crossfade seconds,
priority and documented `enterEvents` from the fixed event list
(`explore_start`, `combat_start`, `combat_end`, `win`, `pause`, `resume`,
`player_died`, `menu_open`). Unknown events are ignored; only documented
events transition states. Runtime plays layers, crossfades target volumes
and logs `TRIADIA_AUDIO_MUSIC_TRANSITION` (e.g. explore->combat->win->explore
in `music-transitions.log`); loop points map to `AudioStreamWAV` loop
forward/begin/end.

## SFX hooks & surface footsteps (data, not code)

- 12 hooks: footstep, jump, land, impact, ui_click, ui_back, weapon_fire,
  weapon_reload, hit, enemy_alert, pickup, dialogue_blip; each maps to a clip,
  gain dB, subtitle-important and visual-indicator flags. Missing hook clips
  raise `AUDIO_MISSING_CLIP`; an active project with zero clips raises
  `AUDIO_SILENT_GAME` so a silent game never ships unnoticed.
- 6 surfaces (grass, stone, wood, metal, water, mud) map surface/tags to
  clips with volume and pitch variation. `footstep_clip_for_tags` resolves by
  terrain/material tags first and falls back to the first mapping; runtime
  resolves/plays without code branches.

## Clips, loudness and import pipeline

`AudioClip` records id, fa/en names, kind (sfx/music/ambient/voice), bus,
optional licensed project asset (must exist in `project.assets` with
source/licence) OR procedural original tone (waveform sine/square/triangle/
saw, frequency 40–4000 Hz, duration 0.02–10 s, harmonic, decay) with
`sourceUrl: procedural:triadia-audio-v1`, `licence: CC0 1.0 Universal`,
author and blake3 hash. No clip can exist without recognised provenance.
Play generates PCM16 mono 22050 Hz `AudioStreamWAV` from the procedural spec.

Loudness targets: music -18 LUFS, SFX -16, voice -16, ambient -24; max clip
peak -0.1 dBFS, mix ceiling 0 dB, tolerance 3.5 LU. `audio_loudness_report`
computes per-clip flags, bus volumes, normal mix peak and voice-ducked mix
peak using linear power sum; validation flags `AUDIO_CLIPPING`,
`AUDIO_LOUDNESS`. Import processing (`/api/audio/process` +
`asset_pipeline::audio::process_audio`) normalizes PCM WAV to 0.9 peak, trims
silence, converts 8-bit WAV to 16-bit WAV, detects loopable head/tail energy
(0.5–2.0 ratio) and flags clipping (>=0.99) with file hash/licence/source
fields; broken WAV fails with bilingual errors. Existing asset import already
records source/licence/hash and handles WAV/OGG/MP3 inspection.

## Weak-device voice budget

| Preset | Max voices | Max spatial | Max music layers | Max reverb zones |
|---|---|---|---|---|
| weak | 12 | 4 | 4 | 2 |
| balanced | 24 | 8 | 6 | 4 |
| ultra | 48 | 16 | 10 | 8 |

Priority stealing is always on: runtime sorts enabled emitters by priority
descending (id tiebreak), activates up to max voices and caps spatial
voices to max spatial; lower-priority emitters are dropped/silent. `audio_stats`
reports requested/active/spatial/music layers/reverb/within budget/schedule;
overage warns `AUDIO_BUDGET`. Template has 4 emitters (2 spatial), 1 music
layer, 2 reverb zones — inside weak.

## Accessibility and export

Subtitles toggle + size 0.5–2.5 (CanvasLayer label shows localized emitter
subtitle for important hooks and voice emitter), visual sound indicator stub
(bilingual sound cue label), mono compatibility check note/flag. Export audio
config: desktop/mobile/web bitrates 32–320 kbps, mono-for-mobile, OGG quality
0–1, compress-on-export; runtime logs the active settings.

## Template and commands

`applyAudioTemplate { variant:"showcase", seed }` builds a 10-node plaza scene
(ground, backdrop, fountain/bell/stage props, lantern, warm sun, sunset
environment) and audio config: 5 buses, 23 original CC0 procedural clips
(4 looped music/ambient), 4 emitters, 4 music states, 6 footsteps, 12 hooks,
2 reverb zones, accessibility, export compression. Undo restores exact prior
hash; Redo reapplies; `setAudioConfig` snapshot inverse; `updateAudioTemplate`
preserves edits. API: `GET /api/audio/library`, `POST /api/audio/process`,
`GET /api/projects/:id/audio`, `POST /api/projects/:id/audio/loudness`.
Agent tools: `audio_apply_showcase` (16 Broad), `audio_mix_levels` (8 Broad),
`audio_assign_hooks` (10 Broad), `audio_place_music` (10 Broad),
`audio_validate_loudness` (4 read-only). Editor panel **Audio / صدا** fa/en RTL
covers template, mixer strips with live CSS meters + mono note, loudness
report, clip provenance/gain, spatial emitter/music editor, footsteps, hooks,
reverb zones, accessibility/export and issues.

## Generated runtime and tests

`scripts/audio_runtime.gd` (autoload `AudioRuntime`) configures buses,
procedural streams, players, music crossfades, ducking, footsteps/hooks,
subtitles/indicator, mixer overlay and `--audio-test=1` / `--audio-demo=1`.
Self-test verifies exact bus dB, player/stream/loop counts, spatial settings,
documented music transitions (combat/explore/win/pause/explore), ducking
(-6 dB under Voice), all 6 footsteps, all 12 hooks + subtitle + indicator,
loudness report, weak budget, export compression and done.

## Known gaps (honest)

- Reverb zones are positioned markers/parameters; they do not yet apply
  per-zone `AudioEffectReverb` wet/dry or area re-triggering in Godot.
- Doppler/occlusion are stub flags (no raycast occlusion or Doppler tracking
  applied); plugin/audio engine limitations on moz1 Dummy driver mean real
  speaker output/headphone mono fold-down is checked by meters/config, not
  audible listening.
- Procedural tones are simple original waveforms for hooks/music loops, not
  recorded instruments; music layers are single-layer crossfades (layer
  stacking per state is stored/validated but template uses one layer each).
- Audio assets from the CC0 registry: bundled registry snapshot currently
  contains only textures/materials; audio import pipeline is verified with
  the project's original CC0 fixture tone and local WAV/OGG/MP3 import.
