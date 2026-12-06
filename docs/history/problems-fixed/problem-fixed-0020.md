*Closed record — see [../README.md](../README.md). Not spec.*

# P20 — The code lags Q72: `pick` still takes the nearest source whatever it holds

Q72 ruled that `pick(kind)` chooses among the adjacent deposits and
depots that hold some of the kind, and `02` states it as current.
`GameHost::action_pick` still takes the first deposit, or with none the
first depot, and faults when that one is empty.

From [Q72](../questions-answered/question-answered-0072.md). The work was
[T64](../tasks-completed/task-completed-0064.md).

Fixed in `bf8970b`, the merge of #177.
