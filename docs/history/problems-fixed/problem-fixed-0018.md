*Closed record — see [../README.md](../README.md). Not spec.*

# P18 — A peer's set is taken twice, or for a tick already run, and the host relays a message under any sender's name

`06` has a tick's set from a sender be every command of that sender
with that tick, sent once, and the log hold every command every peer
applied and no other. `Driver::receive` gives a second set for a tick,
and a set for a tick this peer has already run, to the log all the
same, so a replay saved from it holds commands no peer applied; and
the host's relay passes on a message whoever it names as its sender
(I21). No honest peer sends either.

From [I21](../inbox-triaged/inbox-triaged-0021.md). The work was
[T62](../tasks-completed/task-completed-0062.md).

Fixed in `213ac4f`, the merge of #179.
