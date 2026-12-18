*Closed record — see [../README.md](../README.md). Not spec.*

# P25 — The code lags Q75: `pick` and `drop` return nothing

Q75 ruled that `pick` and `drop` each return the amount moved when the
action completed, and `02` states it as current. Both still return
`None`, so a program whose source was emptied, or whose store was
filled, while the action ran is told nothing.

From [Q75](../questions-answered/question-answered-0075.md). The work was
[T72](../tasks-completed/task-completed-0072.md).

Fixed in `ce7d1c8`, the merge of #189.
