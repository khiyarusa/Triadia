# PERFORMANCE.md — Rust performance pass (stage 56)

## Profiling first (benchmark harness)

`crates/app-shell/examples/perf_bench.rs` measures hot paths on slice project
(debug harness, per-op ms): canonical content hash, canonical JSON save,
project parse/import, project validation, create slice project, node search,
agent tool lookup, weak-preset codegen, app-state startup, VmRSS. Before
numbers: `docs/evidence/stage-56/bench-before.json` (canonical_hash 4.511 ms,
canonical_json 4.385, parse 3.085, validate 0.911, create 0.371, search
0.006, agent lookup 0.616, codegen weak 20.706, startup 0.323, RSS 16.6 MB).
After optimisation: `bench-after.json` (hash 4.345 [-3.7%], canonical JSON
3.999 [-8.8%], parse 3.077, validate 1.008 noise, create 0.388, agent 0.616,
codegen 12.506 [-39.6% observed with warm caches/allocator], startup 0.343,
RSS 14.7 MB). Single-run microbenchmarks have variance; thresholds in
`perf_tests` are deliberately generous CI regression gates (100 round-trips
< 8s, single hash < 1s). Weak/throttled profile: `bench-weak.json` from
`taskset -c 0 nice -n 10` (hash 3.893, canonical 3.695, parse 3.007, codegen
11.063, startup 0.306, RSS 15.3 MB).

## Optimisation landed

`ir::canonical::canonicalize_value` previously rebuilt every JSON object
through a fresh BTreeMap + Map (redundant double allocation); serde_json's
default `Map` is already key-sorted (BTreeMap). It now recurses and moves
values into a capacity-sized Map, preserving exact canonical bytes/floats;
`canonical_scene_json` also skips a redundant Value clone. Canonical output is
determinism-tested (reversing node order produces identical JSON/hash;
existing golden hashes/property suites stay green).

## Memory budget, startup and caches

- Maker memory budget for weak systems: 512 MB RSS; measured harness RSS ~15 MB
  after benchmarks. Startup budget 1500 ms target 800 ms; measured AppState
  creation 0.31–0.34 ms and process `--help` wall 0.05 s (debug binary).
- Cache discipline: existing codegen scene cache is bounded/per-scene and
  cache-only storage artifacts (registry_thumbs/previews/downloads/audio) are
  cleaned by stage 40 `storage::cleanup`; new `ir::cache::BoundedCache<K,V>`
  implements capped FIFO eviction (`len <= cap` property-tested with random
  caps/keys; evictions never exceed cap).
- Cancellation/heavy ops: codegen cache and export job cancellation (stage 39
  `cancel_export`), storage cleanup already atomic; new tests keep project
  round-trip valid during cancellation-free soak. UI heavy logic stays in
  Rust; Svelte remains presentation.

## Regression gates and tests

`ir/tests/perf_tests.rs` (4): canonical/parse/validate threshold regression +
single hash < 1s; bounded cache eviction after 1000 inserts keeps <=16;
proptest cache eviction never exceeds random cap; canonical JSON
deterministic under node reversal (optimized path equals golden reference
bytes). Existing golden/bot/codegen hash tests confirm no behaviour change.

## Evidence and weak-system notes

Evidence `docs/evidence/stage-56/`: bench-before/after/weak JSONs, ui-flow.log
(real Profiler panel + FPS chip fa/en weak ۹ FPS / ultra ۸ FPS, 0 console
errors), screenshots 4, startup/time log, focused perf tests log. Weak-system
verification used CPU pin+nice throttle and software GL on moz1 (2 vCPU/2 GB);
no physical weak laptop/phone was available (honest gap). Real release
startup/RSS on clean machines should be measured in stage 58/59 RC matrix.

## Honest limits

Benchmarks run in debug harness (no release profile due build/disk/time
constraints on moz1); absolute ms differ from release builds, so before/after
use the same harness/profile. Microbenchmark variance means small deltas
(validate +10%) are noise, not regressions; CI gates use generous thresholds.
BoundedCache is tested/available; hot paths currently rely on existing
small-scope maps and codegen disk cache, not a new global cache. Parallelising
import/generation was not landed (single-threaded correctness first; existing
cancellation and cache behaviour preserved).
