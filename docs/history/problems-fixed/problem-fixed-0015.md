*Closed record — see [../README.md](../README.md). Not spec.*

# P15 — A paused match between peers cannot reach a command, and the driver steps on after a desync

`06` has a paused driver run exactly the ticks up to the next one that
carries a player's command (Q32), and a desync stop the match (Q38).
Between peers the first never happens: the paused driver sends its own
sets only as far as the first tick it still waits on, so the set that
carries the command is never sent, and the other peer, which sees no
command, sends nothing either; both stand still for good (I15). And
neither loop of `Driver::advance` looks at `desync` between ticks, so a
frame that runs several goes on past the one a peer's hash already
disagreed on.

From [I15](../inbox-triaged/inbox-triaged-0015.md). The work was
[T59](../tasks-completed/task-completed-0059.md).

Fixed in `383b1bf`, the merge of #174.
