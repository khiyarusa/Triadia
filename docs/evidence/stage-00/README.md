# Stage 00 evidence — skeleton, CI, pinned Godot and templates

- Godot binary verification: `4.8.stable.official.6b1d9928d` (pinned 4.8-stable).
- SHA-256 of downloaded Linux binary zip matches docs/pins.json:
  `df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893`.
- Export templates pin verified from official GitHub release asset digest:
  1,351,038,273 bytes, SHA-256 `b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78`.
- Font hashes verified by `scripts/verify-pins.py`.
- Headless smoke: `headless_smoke` creates blank project, saves, reopens,
  compares identical, exits 0.
- Pinned tool verification log: see `pins-verify.log`.
- UI boot screenshots (fa RTL dark, en LTR light): `docs/evidence/stage-00/ui-empty-fa.png`,
  `docs/evidence/stage-00/ui-empty-en.png`.
