# Asset pipeline test fixtures

All files in this folder are original test fixtures authored for Triadia and
dedicated to the public domain under **CC0 1.0 Universal** by the Triadia
project (source: "user-supplied, rights asserted by user" / test fixture).

- `rigged_anim.gltf` — minimal glTF 2.0 triangle with a 2-joint skin, one
  `Walk` animation clip, a morph target and a PBR material (embedded buffer).
- `rigged_box.gltf` — visible 1.8 m box character with a 2-joint skin, normalized weights and an `Idle` animation (embedded buffer), used by stage 21 import wizard evidence and codegen tests.
- `missing_texture.gltf` — same mesh referencing an external texture that is
  not bundled (must produce a missing-texture warning).
- `broken_accessor.gltf` — primitive references a missing POSITION accessor
  (must fail cleanly).
- `broken_truncated.glb` — truncated GLB header (must fail cleanly).
- `not_gltf.txt` — plain text (must fail cleanly).
- `material_set/` — PBR PNG maps: albedo (sRGB), normal (linear), roughness
  (linear).
- `audio/tone.wav` — 0.25 s 440 Hz mono 16-bit PCM tone.
- `audio/broken.wav` — truncated WAV header (must fail cleanly).
- `registry_snapshot.json` — curated real metadata captured from the public
  Poly Haven and ambientCG APIs on 2026-12-26 (metadata/URLs verbatim from the
  sources; both CC0 per SOURCES.md). Not invented asset data.
