*Closed record — see [../README.md](../README.md). Not spec.*

# P24 — A change of speed takes effect at the end of the frame it lands in, not on its tick

`06`'s driver loop takes the speed afresh for each tick: after a tick
on which `SetSpeed(0)` lands, nothing more runs until a command is in
the log. `Driver::advance` works out the ticks of a frame from the
speed the frame began with and runs them all, so a pause lets the
frame run out, a test holds it to that, and two peers whose frames
fall differently pause on different ticks (I28).

From [I28](../inbox-triaged/inbox-triaged-0028.md). The work was
[T68](../tasks-completed/task-completed-0068.md).

Fixed in `cca3525`, the merge of #187.
