*Closed record — see [../README.md](../README.md). Not spec.*

# I28 — A pause that lands in the middle of a frame lets the frame run out, so two peers can pause a tick apart

Seen building T59. In `Driver::advance`'s running loop the tick's period is worked out before the loop, and a `SetSpeed(0)` that lands in one of the frame's ticks does not end it: the loop runs out the time the frame had, at the old speed. An existing test holds this ("the clock ran the rest of the second"). `06`'s driver loop reads as taking the speed again each tick. Two peers whose frames fall differently so pause on different ticks, which is why a peer's command can be for a tick earlier than one a paused driver has already sent through; T59's change allows for that and one of its tests drives it by hand, but could arrange no two real drivers a tick apart.

Triaged 2026-12-17. It holds, and it is against `06`: the driver's
loop there takes the speed afresh for every tick, so a `SetSpeed(0)`
that lands on a tick is the last tick the clock runs. The code works
out a frame's ticks from the speed the frame began with, and a test
holds it to that.

## Outcome

- **Problem:** [P24](../../PROBLEMS.md) — a change of speed takes
  effect at the end of the frame it lands in, not on its tick.
- **Task:** [T68](../../TASKS.md) — the fix.
