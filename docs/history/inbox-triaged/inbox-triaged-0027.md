*Closed record — see [../README.md](../README.md). Not spec.*

# I27 — The stall report names the next tick, whichever set is awaited

Seen building T59. `Driver::stall` reports `self.tick + 1` and the peers whose set for that tick is missing. Paused, a driver now waits on every tick up to the one that carries a command, so the set it is actually waiting for can be for a later tick; the report then names `tick + 1` with nobody awaited. Mending it means `stall` being told which tick.

Triaged 2026-12-17. It holds. `07` has the banner name the peer
awaited, the tick and the wait; paused, the tick it names can be one
nobody is awaited for.

## Outcome

- **Problem:** [P23](../../PROBLEMS.md) — the stall report names the
  next tick, whichever set is awaited.
- **Task:** [T67](../../TASKS.md) — the fix.
