*Closed record — see [../README.md](../README.md). Not spec.*

# I16 — `build()` does not reject wet tiles, springs or sinks before beginning

`World::buildable` (`crates/sim/src/world.rs`) rejects tiles with a spring, a sink, or `water >= wet`, matching `03`. `GameHost::build_at` (`crates/sim/src/host.rs`) only checks `terrain != Ground`, `deposit.is_some()`, and `waste > 0`. Calling `build(model, x, y)` on a wet tile, spring, or sink therefore does not raise `ValueError` before beginning (`02`, Actions): it spends battery charge, emits a `"build"` sound, and then silently fails in `Sim::finish` (`crates/sim/src/tick.rs`). If a building stands on a flooded tile with a building plan for another model, `build()` deconstructs and removes the existing building before failing `buildable` and placing nothing.

Triaged 2026-12-05. It holds: `build_at` tests the terrain, the
deposit and the waste and none of a spring, a sink or standing water,
which `03` makes part of buildable; the action begins, sounds, and
places nothing when it completes, and where a plan had it take a
building down first, the building is gone. That the call's charge is
spent was not checked. `02`'s `build` row left the same three out, and
is corrected with I23.

## Outcome

- **Problem:** [P16](../../PROBLEMS.md) — `build` begins on a tile that
  is not buildable.
- **Task:** [T60](../../TASKS.md) — the fix.
