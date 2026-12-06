*Closed record — see [../README.md](../README.md). Not spec.*

# I22 — `state_hash` encodes an action's `Effect` via `Debug` formatting

`Sim::state_hash` (`crates/sim/src/tick.rs`) hashes `m.action.effect` with `h.write_str(&format!("{:?}", a.effect))` instead of an explicit canonical tag-and-field encoding like the rest of the state hash. While deterministic on a fixed compiler, Rust's derived `Debug` output is not guaranteed stable across toolchain releases and silently shifts replay hashes on any variant or field rename.

Triaged 2026-12-05. It holds. `06` gives the hash one canonical
encoding — every `num` its i128, every `str` its bytes with their
length, every collection its elements in order — and an action's
effect goes in as the text `Debug` prints, which the language does not
promise to keep between releases and which a renamed field changes.
It is the one place in the hash that does.

## Outcome

- **Problem:** [P19](../../PROBLEMS.md) — the state hash writes an
  action's effect as its debug text.
- **Task:** [T63](../../TASKS.md) — the fix.
