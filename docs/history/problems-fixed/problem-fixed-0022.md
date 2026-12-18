*Closed record — see [../README.md](../README.md). Not spec.*

# P22 — After a desync the driver still takes sets into the log

`06` has a desync stop the match (Q38), and the log hold every command
every peer applied and no other. `Driver::receive` leaves the batch it
is reading when it records a desync, and on the next frame takes sets
again: one for a tick not yet run enters the log, though no tick will
run it, and a replay saved from the log holds it (I26).

From [I26](../inbox-triaged/inbox-triaged-0026.md). The work was
[T66](../tasks-completed/task-completed-0066.md).

Fixed in `cca3525`, the merge of #187.
