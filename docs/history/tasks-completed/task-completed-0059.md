*Closed record — see [../README.md](../README.md). Not spec.*

# T59 — A paused match between peers reaches its command, and a desync stops the driver at once

[P15](../problems-fixed/problem-fixed-0015.md). In `Driver::advance`, paused: the driver's own sets
are sent through the tick that carries the command before any of the
ticks is waited on, so the other peer learns of it. In both loops, a
tick that finds a desync is the last the frame runs. Tests, each with
two peers over a loopback: paused, one submits and both reach the
agreed tick, whichever submitted; and a peer's wrong hash already in
hand when a frame would run several ticks stops it on that tick.

Completed in `383b1bf`, the merge of #174; the task's own commit
is `ca84fe5`. In `crates/render`'s driver alone, and no
replay hash moved. Paused, the driver sends its own sets through the
command's tick before it waits on any; a set is sent once, where
`flush_local_sets` used to move back and send later sets again on
every stalled frame; and both loops stop on the tick that finds a
desync. Six tests, each failing before.

The build found a second fault under the first: with both peers
submitting while paused, each took the other's command twice and their
logs differed. The same change mends it and a test holds it.

Left as they are: the stall report names the next tick whichever set
is awaited, and a pause that lands in the middle of a frame lets the
frame run out, so two peers can pause a tick apart. `06` now says when
a paused driver sends its sets.
