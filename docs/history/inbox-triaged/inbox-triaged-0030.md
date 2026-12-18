*Closed record — see [../README.md](../README.md). Not spec.*

# I30 — The language crate's golden fixtures hash the `Debug` text of two enums

Seen building T63, which took `Debug` out of the state hash. `crates/lang/tests/golden.rs` builds each transcript with `format!("  event {ev:?}")` for a `lang::Event` (line 266) and `{slice:?}` for a `lang::Slice` (line 292), so the four pinned transcripts and their hashes under `crates/lang/tests/golden/` move when a variant or a field of either is renamed, or a toolchain prints one differently. `crates/lang/tests/determinism.rs` lines 85 and 87 do the same for the cross-process trace, which is pinned nowhere. These are test fixtures and no part of a replay's hash. T63's own tests have no seeded defect in `scripts/lib/rust-gates.mjs`, such as two kinds of effect sharing a tag; thirteen were tried by hand.

Triaged 2026-12-17. It holds. No rule is broken, since these are
fixtures of the language's tests and no part of a replay's hash; but a
pinned hash that moves on a renamed field is the fault T63 took out of
the state hash.

## Outcome

- **Task:** [T70](../../TASKS.md) — the language's transcripts written
  field by field, and a seeded defect for an effect's tag.
