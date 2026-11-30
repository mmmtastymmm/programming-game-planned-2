*Closed record — see [../README.md](../README.md). Not spec.*

# P14 — The code lags Q70: no smog, and no views of the map

Q70 ruled that buildings make smog, which spreads, thins and hurts a
bot, and that the map has views, of which smog is one; `11` and `07`,
with `02`, `03`, `06`, `08` and `10`, stated it as current, and when
this entry opened none of it was built. From
[Q70](../questions-answered/question-answered-0070.md). The work was
[T56](../tasks-completed/task-completed-0056.md),
[T57](../tasks-completed/task-completed-0057.md) and
[T58](../tasks-completed/task-completed-0058.md).

Fixed in `53e51fe`, the merge of #170, which finished T58, the
last of the three: the starter library keeps its bots out of smog. The
sim had smog from T56, and the renderer its views and the haze from
T57.
