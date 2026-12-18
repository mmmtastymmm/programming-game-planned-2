*Closed record — see [../README.md](../README.md). Not spec.*

# P23 — The stall report names the next tick, whichever set is awaited

`07` has the stall's banner name the peer awaited, the tick and the
wait. `Driver::stall` reports the tick after the last one run and the
peers whose set for it is missing; a paused driver waits on every tick
up to the one that carries a command, so the set it lacks can be for a
later tick, and the report then names a tick with nobody awaited
(I27).

From [I27](../inbox-triaged/inbox-triaged-0027.md). The work was
[T67](../tasks-completed/task-completed-0067.md).

Fixed in `cca3525`, the merge of #187.
