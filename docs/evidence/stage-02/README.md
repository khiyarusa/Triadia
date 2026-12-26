# Stage 02 evidence — Command Bus: transactions, undo, preview/Diff

- Crate: `crates/command-bus` (`Command` closed enum, `CommandBus`, `Transaction`, `AuditLog`, structured `Diff`).
- Contract: `docs/COMMANDS.md` (every command, inverse, confirmation class, diff shape, undo/coalescing, audit format, HTTP surface).
- Atomic transactions: stage on clone, preview Diff, commit swaps atomically; stale transactions rejected; cancel/rollback leaves exact pre-hash.
- Undo/redo: session-only bounded stack (default 64), exact snapshot restore; continuous drags coalesce via `coalesceKey` into one undo step.
- Confirmation: bulk delete ≥3 entities, character/spawn/checkpoint/camera/subtree≥3, replace scene and bulk re-material require explicit confirmation (fa/en).
- Audit: persisted JSONL at `<project>/.triadia/audit.jsonl` with actor user/agent/system, tool name, token cost, reversible flag, before/after hashes; written before state swap.
- Tests: 11/11 command-bus tests pass including hash-equality apply+inverse, undo/redo property test, stale rejection, confirmation, coalescing, audit, and 10,000-command weak-host benchmark (~0.045 s batch apply+commit+undo). See `tests.log`.
- App shell: all mutations go through HTTP Command Bus routes; direct `/save` is closed (`405 USE_COMMAND_BUS`); smoke test creates project → command rename → reopen → undo → audit file exists.
- Screenshots from the running app (real preview dialog, fa RTL dark / en LTR light): `docs/evidence/stage-02/diff-fa.png`, `docs/evidence/stage-02/diff-en.png`.
