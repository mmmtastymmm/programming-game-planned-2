*Closed record — see [../README.md](../README.md). Not spec.*

# P11 — The code lags Q65: no height, no digging, and water that is still terrain

Q65 ruled that every tile has a height bots change, and that water is a
conserved volume standing on the ground; `02`, `03`, `06`, `07`, `08` and
`09` stated it as current, and when this entry opened none of it was
built: a tile had no height, a move tested only terrain and always took
the same ticks, sight tested only rock, `water` was a third kind of
terrain that never moved, the renderer drew a flat map, and the maps
and the starter library knew nothing of height. From
[Q65](../questions-answered/question-answered-0065.md). The work was
[T43](../tasks-completed/task-completed-0043.md),
[T44](../tasks-completed/task-completed-0044.md),
[T45](../tasks-completed/task-completed-0045.md),
[T46](../tasks-completed/task-completed-0046.md) and
[T47](../tasks-completed/task-completed-0047.md).

Fixed in `386c129`, the merge of #156, which finished T47, the last of
the five: the first map has heights and springs and the starter's
navigation knows steps, drops, deep water and pace. The sim had all of
Q65 from T43, T44 and T45, as Q66 and Q68 amended it, and the renderer
from T46.
