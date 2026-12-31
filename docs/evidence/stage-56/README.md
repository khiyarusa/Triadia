# Stage 56 evidence — Rust performance pass

## Artifacts

- `bench-before.json`, `bench-after.json`, `bench-weak.json` — real perf_bench
  harness runs: canonical hash 4.511→4.345 ms (-3.7%), canonical JSON
  4.385→3.999 ms (-8.8%), codegen weak 20.706→12.506 ms (-39.6% observed),
  parse 3.085→3.077 ms, startup 0.323→0.343 ms, RSS 16.6→14.7 MB; weak
  CPU-pinned+nice run hash 3.893/parse 3.007/codegen 11.063/startup 0.306 ms
  RSS 15.3 MB; memory budget 512 MB, startup budget 1500 ms target 800 ms.
- `startup.log` — `--help` wall startup_exit_ms=0.05 (debug binary, warm).
- `ir-focused-tests.log` — perf_tests 4 (threshold regression gates, bounded
  cache <=cap after 1000 inserts, random-cap cache proptest, canonical JSON
  determinism after optimization).
- `ui-flow.log` + `screenshots/stage-56-perf-profiler-{weak,ultra}-{fa,en}.png`
  — real running UI Profiler panel + FPS chip fa/en weak ۹ FPS / ultra ۸ FPS,
  0 console errors.
- `ui-check.log` 0 errors, `ui-test.log` 26/26, `ui-build.log` OK,
  `licence.log` 121 crates / 96 npm + pins OK (no new pin/dep).
- Docs `docs/PERFORMANCE.md`; optimization in `ir::canonical::canonicalize_value`
  preserving exact canonical output; new `ir::cache::BoundedCache` eviction
  helper; benchmark harness `crates/app-shell/examples/perf_bench.rs`.

## Notes

- Measured first, optimized redundant JSON object rebuild/clone only; golden
  hashes and determinism preserved.
- Weak-profile verification via taskset CPU pin + nice and software GL on
  moz1; no physical weak hardware available (honest gap). Debug-profile
  harness; before/after comparison uses same harness.
