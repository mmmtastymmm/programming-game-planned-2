*Closed record — see [../README.md](../README.md). Not spec.*

# P16 — `build` begins on a tile that is not buildable

`03` makes a tile with a spring, a sink or standing water not
buildable, and `02` has `build` refuse such a tile with a `ValueError`
before it begins. `GameHost::build_at` tests the terrain, the deposit
and the waste and none of those three, so the action begins and
sounds, and places nothing when it completes; where the tile's plan
had it take a building down first, the building is gone (I16).

From [I16](../inbox-triaged/inbox-triaged-0016.md). The work was
[T60](../tasks-completed/task-completed-0060.md).

Fixed in `95f5be1`, the merge of #175.
