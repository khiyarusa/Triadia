# Stage 01 evidence — IR schema and versioning

- `ir-tests.log`: real `cargo test -p ir` output (10 tests: golden round-trip, every component coverage, v0→v1 migration golden, schema rejection, validation failure modes, order independence, proptest round-trip and arbitrary-byte robustness).
- `full_scene.canonical.json` + `full_scene.hash`: canonical golden and blake3 hash for a project exercising every v1 component.
- `v0_legacy.json` → `v0_legacy.migrated.json` + `v0_legacy.hash`: migration golden.
- Regenerating fixtures with `cargo run -p ir --example gen_fixtures` leaves git diff empty.
- Contract document: `docs/IR.md`. Fuzz target: `fuzz/fuzz_targets/parse_ir.rs`.
- Note: stage 01 has no UI change; screenshots from stage 00 remain the real artifact for the shell, and stage 03 replaces it with the editor.
